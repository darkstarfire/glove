//! The language server of the Spring Boot properties (`application*.properties` and
//! `application*.yml`), built in: the Glove Code starts itself as it (`GLOVE_CODE_SERVER`).
//! It reads the metadata the jars of Spring carry (`META-INF/spring-configuration-metadata.json`)
//! and gives the keys and their values as you type, their documentation on the mouse, and a
//! warning on the keys no jar knows.
//!
//! The jars: those of Spring Boot of the version of the project (in the Maven and Gradle
//! caches), and the classpath the Java server gives (the app sends it as `classpath` in
//! `workspace/didChangeConfiguration`).

use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use glove_config::tr;
use serde_json::{json, Value};

use super::lsp::{frame, path_of, read_message};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prop {
    pub name: String,
    pub typ: String,
    pub doc: String,
    pub default: Option<String>,
    pub deprecated: bool,
    pub replacement: Option<String>,
}

#[derive(Default)]
pub struct Metadata {
    pub props: Vec<Prop>,
    /// The values a key takes (value, description).
    pub hints: HashMap<String, Vec<(String, String)>>,
    /// Keys whose type is a map or a list: anything below them is fine.
    open: Vec<String>,
    names: HashSet<String>,
    read: HashSet<PathBuf>,
}

/// A key as Spring binds it: no dashes, no case (`server.servlet.contextPath` =
/// `server.servlet.context-path`), no indexes.
fn relaxed(k: &str) -> String {
    let mut out = String::with_capacity(k.len());
    let mut depth = 0;
    for c in k.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            '-' | '_' if depth == 0 => {}
            _ if depth == 0 => out.extend(c.to_lowercase()),
            _ => {}
        }
    }
    out
}

fn value_text(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => Some(a.iter().filter_map(value_text).collect::<Vec<_>>().join(",")),
        v => Some(v.to_string()),
    }
}

impl Metadata {
    pub fn add_json(&mut self, v: &Value) {
        for p in v["properties"].as_array().into_iter().flatten() {
            let Some(name) = p["name"].as_str() else { continue };
            let r = relaxed(name);
            if !self.names.insert(r) {
                continue;
            }
            let typ = p["type"].as_str().unwrap_or("").to_string();
            if typ.starts_with("java.util.Map") || typ.starts_with("java.util.List") || typ.starts_with("java.util.Set") || typ.starts_with("java.util.Collection") || typ.ends_with("[]") {
                self.open.push(relaxed(name));
            }
            let dep = &p["deprecation"];
            self.props.push(Prop {
                name: name.to_string(),
                typ,
                doc: p["description"].as_str().unwrap_or("").to_string(),
                default: value_text(&p["defaultValue"]),
                deprecated: p["deprecated"].as_bool().unwrap_or(false) || dep.is_object(),
                replacement: dep["replacement"].as_str().map(String::from),
            });
        }
        for h in v["hints"].as_array().into_iter().flatten() {
            let Some(name) = h["name"].as_str() else { continue };
            let values: Vec<(String, String)> = h["values"].as_array().into_iter().flatten().filter_map(|x| Some((value_text(&x["value"])?, x["description"].as_str().unwrap_or("").to_string()))).collect();
            if !values.is_empty() {
                self.hints.entry(name.trim_end_matches(".keys").trim_end_matches(".values").to_string()).or_default().extend(values);
            }
        }
    }

    /// Reads the metadata of a jar (or of a folder of classes), once.
    pub fn add_path(&mut self, p: &Path) {
        if !self.read.insert(p.to_path_buf()) {
            return;
        }
        let files = ["META-INF/spring-configuration-metadata.json", "META-INF/additional-spring-configuration-metadata.json"];
        if p.is_dir() {
            for f in files {
                if let Ok(t) = std::fs::read_to_string(p.join(f)) {
                    if let Ok(v) = serde_json::from_str::<Value>(&t) {
                        self.add_json(&v);
                    }
                }
            }
            return;
        }
        let Ok(file) = std::fs::File::open(p) else { return };
        let Ok(mut zip) = zip::ZipArchive::new(file) else { return };
        for f in files {
            let Ok(mut e) = zip.by_name(f) else { continue };
            let mut t = String::new();
            if e.read_to_string(&mut t).is_ok() {
                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    self.add_json(&v);
                }
            }
        }
    }

    pub fn find(&self, key: &str) -> Option<&Prop> {
        let r = relaxed(key);
        self.props.iter().find(|p| relaxed(&p.name) == r)
    }

    /// No jar knows the key (and it is not below a map or a list).
    pub fn unknown(&self, key: &str) -> bool {
        let r = relaxed(key);
        if self.props.is_empty() || self.names.contains(&r) {
            return false;
        }
        !self.open.iter().any(|o| r.starts_with(o.as_str()) && r[o.len()..].starts_with('.'))
    }

    /// The values a key takes: its hints, true/false, the levels of the log.
    pub fn values_of(&self, key: &str) -> Vec<(String, String)> {
        let p = self.find(key);
        let name = p.map(|p| p.name.clone()).unwrap_or_else(|| key.to_string());
        if let Some(h) = self.hints.get(&name) {
            return h.clone();
        }
        // logging.level.<anything>
        for (k, h) in &self.hints {
            if relaxed(key).starts_with(&relaxed(k)) && self.open.contains(&relaxed(k)) {
                return h.clone();
            }
        }
        match p.map(|p| p.typ.as_str()) {
            Some("java.lang.Boolean" | "boolean") => vec![("true".into(), String::new()), ("false".into(), String::new())],
            _ => Vec::new(),
        }
    }
}

/// The version of Spring Boot of a project (its parent, its plugin or its BOM).
pub fn boot_version(root: &Path) -> Option<String> {
    let pom = std::fs::read_to_string(root.join("pom.xml")).unwrap_or_default();
    if let Some(i) = pom.find("<artifactId>spring-boot-starter-parent</artifactId>").or_else(|| pom.find("<artifactId>spring-boot-dependencies</artifactId>")) {
        let rest = &pom[i..];
        if let Some(a) = rest.find("<version>") {
            let v = &rest[a + 9..];
            if let Some(b) = v.find('<') {
                return Some(v[..b].trim().to_string());
            }
        }
    }
    for f in ["build.gradle", "build.gradle.kts"] {
        let g = std::fs::read_to_string(root.join(f)).unwrap_or_default();
        if let Some(i) = g.find("org.springframework.boot") {
            let rest = &g[i..g.len().min(i + 120)];
            if let Some(v) = rest.split("version").nth(1) {
                let v: String = v.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// The jars of Spring Boot in the caches of Maven and Gradle (of `version`, else the newest).
/// The home folders where Maven and Gradle keep their caches: `HOME`, and the one of the user
/// in the system (Java takes `user.home` from there).
fn homes() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("HOME").map(PathBuf::from).into_iter().collect();
    let pw = unsafe { libc::getpwuid(libc::getuid()) };
    if !pw.is_null() {
        let dir = unsafe { std::ffi::CStr::from_ptr((*pw).pw_dir) };
        let d = PathBuf::from(dir.to_string_lossy().into_owned());
        if !v.contains(&d) {
            v.push(d);
        }
    }
    v
}

pub fn boot_jars(version: Option<&str>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for home in homes() {
        out.extend(boot_jars_in(&home, version));
    }
    out
}

fn boot_jars_in(home: &Path, version: Option<&str>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let m2 = home.join(".m2/repository/org/springframework/boot");
    let gradle = home.join(".gradle/caches/modules-2/files-2.1/org.springframework.boot");
    let newest = |dir: &Path| -> Option<String> {
        let mut vs: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        vs.sort_by_key(|v| v.split(['.', '-']).map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>());
        vs.pop()
    };
    for (base, gradle_layout) in [(m2, false), (gradle, true)] {
        for a in std::fs::read_dir(&base).into_iter().flatten().flatten() {
            let dir = a.path();
            let Some(v) = version.map(String::from).filter(|v| dir.join(v).is_dir()).or_else(|| newest(&dir)) else { continue };
            let vdir = dir.join(&v);
            let jars: Vec<PathBuf> = if gradle_layout {
                std::fs::read_dir(&vdir).into_iter().flatten().flatten().flat_map(|h| std::fs::read_dir(h.path()).into_iter().flatten().flatten().map(|e| e.path())).collect()
            } else {
                std::fs::read_dir(&vdir).into_iter().flatten().flatten().map(|e| e.path()).collect()
            };
            out.extend(jars.into_iter().filter(|p| p.extension().is_some_and(|e| e == "jar") && !p.to_string_lossy().ends_with("-sources.jar") && !p.to_string_lossy().ends_with("-javadoc.jar")));
        }
    }
    out
}

// ----------------------------------------------------------------------
// The keys of a document
// ----------------------------------------------------------------------

/// Where a key is written: its line, the columns of the key and of the value.
#[derive(Debug, PartialEq)]
pub struct KeyAt {
    pub key: String,
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

/// The keys of a `.properties` file.
pub fn properties_keys(text: &str) -> Vec<KeyAt> {
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let t = l.trim_start();
        if t.is_empty() || t.starts_with('#') || t.starts_with('!') {
            continue;
        }
        let start = l.len() - t.len();
        // A key still being typed (no value yet) is not checked.
        let Some(end_rel) = t.find(['=', ':']) else { continue };
        let key = t[..end_rel].trim_end();
        if !key.is_empty() {
            out.push(KeyAt { key: key.to_string(), line: i, start: l[..start].chars().count(), end: l[..start].chars().count() + key.chars().count() });
        }
    }
    out
}

/// The full keys of a YAML file (the nested keys joined with dots), at their leaves.
pub fn yaml_keys(text: &str) -> Vec<KeyAt> {
    let mut out = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut block: Option<usize> = None;
    for (i, l) in text.lines().enumerate() {
        let t = l.trim_start();
        let indent = l.len() - t.len();
        if let Some(b) = block {
            if t.is_empty() || indent > b {
                continue;
            }
            block = None;
        }
        if t.is_empty() || t.starts_with('#') || t.starts_with("---") || t.starts_with("- ") || t == "-" {
            continue;
        }
        let Some(colon) = t.find(':').filter(|c| t[c + 1..].is_empty() || t[c + 1..].starts_with(' ')) else { continue };
        let name = t[..colon].trim().trim_matches(['"', '\'']);
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        let full = stack.iter().map(|(_, k)| k.as_str()).chain([name]).collect::<Vec<_>>().join(".");
        let value = t[colon + 1..].trim();
        if value.is_empty() || value.starts_with('#') {
            stack.push((indent, name.to_string()));
        } else {
            if value == "|" || value == ">" || value.starts_with("|") || value.starts_with('>') {
                block = Some(indent);
            }
            let col = l[..indent].chars().count();
            out.push(KeyAt { key: full, line: i, start: col, end: col + name.chars().count() });
        }
    }
    out
}

/// The parents of the line `line` in a YAML file (the key path above it) and its indent.
fn yaml_parent(text: &str, line: usize, indent: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut path: Vec<String> = Vec::new();
    let mut want = indent;
    for l in lines[..line.min(lines.len())].iter().rev() {
        let t = l.trim_start();
        let ind = l.len() - t.len();
        if t.is_empty() || t.starts_with('#') || ind >= want {
            continue;
        }
        if let Some(c) = t.find(':') {
            if t[c + 1..].trim().is_empty() {
                path.push(t[..c].trim().to_string());
                want = ind;
                if ind == 0 {
                    break;
                }
            }
        }
    }
    path.reverse();
    path.join(".")
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn doc_of(p: &Prop) -> String {
    let mut d = format!("**{}**\n\n`{}`", p.name, short_type(&p.typ));
    if !p.doc.is_empty() {
        d.push_str("\n\n");
        d.push_str(&p.doc);
    }
    if let Some(v) = &p.default {
        d.push_str(&format!("\n\n{} `{v}`", tr!("Padrão:")));
    }
    if p.deprecated {
        d.push_str(&format!("\n\n{}", tr!("Obsoleta.")));
        if let Some(r) = &p.replacement {
            d.push_str(&format!(" {} `{r}`", tr!("Use")));
        }
    }
    d
}

fn short_type(t: &str) -> String {
    // java.util.Map<java.lang.String,java.lang.String> → Map<String,String>
    let mut out = String::new();
    let mut word = String::new();
    for c in t.chars().chain(['\0']) {
        if c.is_alphanumeric() || c == '.' || c == '$' || c == '_' {
            word.push(c);
        } else {
            out.push_str(word.rsplit(['.', '$']).next().unwrap_or(&word));
            word.clear();
            if c != '\0' {
                out.push(c);
            }
        }
    }
    out
}

/// The completion items at `(line, col)` (in chars) of a document.
pub fn complete(meta: &Metadata, text: &str, yaml: bool, line: usize, col: usize) -> Vec<Value> {
    let l = text.lines().nth(line).unwrap_or("");
    let before: String = l.chars().take(col).collect();
    let t = before.trim_start();
    let key_start = before.chars().count() - t.chars().count();
    let range = |a: usize| json!({ "start": { "line": line, "character": a }, "end": { "line": line, "character": col } });
    // A value: after `=` (or `: ` in YAML).
    let sep = if yaml { t.find(": ").map(|i| (i, 2)).or_else(|| t.strip_suffix(':').map(|s| (s.len(), 1))) } else { t.find(['=', ':']).map(|i| (i, 1)) };
    if let Some((i, n)) = sep {
        let key_local = t[..i].trim();
        let key = if yaml {
            let parent = yaml_parent(text, line, key_start);
            if parent.is_empty() { key_local.to_string() } else { format!("{parent}.{key_local}") }
        } else {
            key_local.to_string()
        };
        let typed = t[i + n..].trim_start();
        let vstart = col - typed.chars().count();
        let word_start = col - typed.chars().rev().take_while(|c| ident(*c)).count();
        return meta
            .values_of(&key)
            .into_iter()
            .enumerate()
            .map(|(k, (v, d))| {
                json!({ "label": v, "kind": 12, "detail": d, "sortText": format!("{k:04}"), "filterText": v.chars().skip(word_start - vstart).collect::<String>(), "textEdit": { "range": range(vstart), "newText": v } })
            })
            .collect();
    }
    // A key.
    let typed = t;
    let parent = if yaml { yaml_parent(text, line, key_start) } else { String::new() };
    let full_typed = if parent.is_empty() { typed.to_string() } else { format!("{parent}.{typed}") };
    // The word the editor filters with starts after the last dot or dash.
    let word = typed.chars().rev().take_while(|c| ident(*c)).count();
    let head = &full_typed[..full_typed.len() - typed.chars().rev().take(word).map(char::len_utf8).sum::<usize>()];
    let head_r = relaxed(head);
    let mut items = Vec::new();
    for (k, p) in meta.props.iter().enumerate() {
        // The part typed before the word must be the start of the key (the editor filters by
        // the word), or nothing typed but the word (then any key with it).
        let name_r = relaxed(&p.name);
        let (filter, ok) = if head.is_empty() {
            (p.name.clone(), parent.is_empty() || name_r.starts_with(&format!("{}.", relaxed(&parent))))
        } else if name_r.starts_with(&head_r) {
            // The rest of the name after the dots typed.
            let dots = head.matches('.').count();
            let rest: String = p.name.splitn(dots + 1, '.').nth(dots).unwrap_or("").to_string();
            (rest, true)
        } else {
            (String::new(), false)
        };
        if !ok {
            continue;
        }
        let new_text = if yaml {
            // The rest of the path nested below the parent.
            let rel = if parent.is_empty() { p.name.clone() } else { p.name[parent.len().min(p.name.len())..].trim_start_matches('.').to_string() };
            let parts: Vec<&str> = rel.split('.').collect();
            let mut s = String::new();
            for (d, part) in parts.iter().enumerate() {
                if d > 0 {
                    s.push('\n');
                    s.push_str(&" ".repeat(key_start + d * 2));
                }
                s.push_str(part);
                s.push(':');
            }
            s.push(' ');
            s
        } else {
            format!("{}=", p.name)
        };
        let filter = if yaml && !parent.is_empty() && head.is_empty() { p.name[parent.len().min(p.name.len())..].trim_start_matches('.').to_string() } else { filter };
        // A key with known values: its values come right after.
        let then = (!meta.values_of(&p.name).is_empty()).then(|| json!({ "title": "", "command": "editor.action.triggerSuggest" }));
        items.push(json!({
            "command": then,
            "label": p.name,
            "kind": 10,
            "detail": short_type(&p.typ),
            "documentation": { "kind": "markdown", "value": doc_of(p) },
            "sortText": format!("{}{:05}", p.deprecated as u8, k),
            "filterText": filter,
            "deprecated": p.deprecated,
            "textEdit": { "range": range(key_start), "newText": new_text },
        }));
        if items.len() >= 400 {
            break;
        }
    }
    items
}

/// The key under `(line, col)`, for the hover.
pub fn key_at(text: &str, yaml: bool, line: usize, col: usize) -> Option<String> {
    let keys = if yaml { yaml_keys(text) } else { properties_keys(text) };
    if let Some(k) = keys.into_iter().find(|k| k.line == line && col >= k.start && col <= k.end) {
        return Some(k.key);
    }
    // A parent key of YAML: its path.
    if yaml {
        let l = text.lines().nth(line)?;
        let t = l.trim_start();
        let ind = l.len() - t.len();
        let name = t.split(':').next()?.trim();
        let parent = yaml_parent(text, line, ind);
        return Some(if parent.is_empty() { name.to_string() } else { format!("{parent}.{name}") });
    }
    None
}

pub fn diagnostics(meta: &Metadata, text: &str, yaml: bool) -> Vec<Value> {
    let keys = if yaml { yaml_keys(text) } else { properties_keys(text) };
    let mut out = Vec::new();
    for k in keys {
        let range = json!({ "start": { "line": k.line, "character": k.start }, "end": { "line": k.line, "character": k.end } });
        if meta.unknown(&k.key) {
            out.push(json!({ "range": range, "severity": 2, "source": "spring", "message": tr!("Propriedade desconhecida: {}", k.key).to_string() }));
        } else if let Some(p) = meta.find(&k.key).filter(|p| p.deprecated) {
            let msg = match &p.replacement {
                Some(r) => tr!("{} está obsoleta: use {}", p.name, r).to_string(),
                None => tr!("{} está obsoleta", p.name).to_string(),
            };
            out.push(json!({ "range": range, "severity": 2, "source": "spring", "message": msg, "tags": [2] }));
        }
    }
    out
}

// ----------------------------------------------------------------------
// The server
// ----------------------------------------------------------------------

/// Answers on the standard input and output until `exit`.
pub fn serve() {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut stdout = std::io::stdout();
    let mut meta = Metadata::default();
    let mut docs: HashMap<String, String> = HashMap::new();
    let send = |out: &mut std::io::Stdout, v: Value| {
        let _ = out.write_all(&frame(&v));
        let _ = out.flush();
    };
    let is_yaml = |u: &str| u.ends_with(".yml") || u.ends_with(".yaml");
    while let Some(msg) = read_message(&mut reader) {
        let method = msg["method"].as_str().unwrap_or("");
        let id = msg.get("id").cloned();
        let p = &msg["params"];
        let publish = |out: &mut std::io::Stdout, meta: &Metadata, u: &str, text: &str| {
            let d = diagnostics(meta, text, is_yaml(u));
            send(out, json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": u, "diagnostics": d } }));
        };
        match method {
            "initialize" => {
                let root = p["rootUri"].as_str().and_then(path_of).or_else(|| p["workspaceFolders"][0]["uri"].as_str().and_then(path_of));
                if let Some(r) = &root {
                    for j in boot_jars(boot_version(r).as_deref()) {
                        meta.add_path(&j);
                    }
                    for d in ["target/classes", "build/classes/java/main", "build/resources/main"] {
                        meta.add_path(&r.join(d));
                    }
                }
                send(
                    &mut stdout,
                    json!({ "jsonrpc": "2.0", "id": id, "result": { "capabilities": {
                        "textDocumentSync": 1,
                        "completionProvider": { "triggerCharacters": [".", "=", ":", "-", " "] },
                        "hoverProvider": true
                    }, "serverInfo": { "name": "glove-spring-properties" } } }),
                );
            }
            "workspace/didChangeConfiguration" => {
                let before = meta.props.len();
                for c in p["settings"]["classpath"].as_array().into_iter().flatten() {
                    if let Some(s) = c.as_str() {
                        meta.add_path(Path::new(s));
                    }
                }
                if meta.props.len() != before {
                    for (u, t) in &docs {
                        publish(&mut stdout, &meta, u, t);
                    }
                }
            }
            "textDocument/didOpen" => {
                let u = p["textDocument"]["uri"].as_str().unwrap_or("").to_string();
                let t = p["textDocument"]["text"].as_str().unwrap_or("").to_string();
                publish(&mut stdout, &meta, &u, &t);
                docs.insert(u, t);
            }
            "textDocument/didChange" => {
                let u = p["textDocument"]["uri"].as_str().unwrap_or("").to_string();
                if let Some(t) = p["contentChanges"].as_array().and_then(|a| a.last()).and_then(|c| c["text"].as_str()) {
                    publish(&mut stdout, &meta, &u, t);
                    docs.insert(u, t.to_string());
                }
            }
            "textDocument/didClose" => {
                docs.remove(p["textDocument"]["uri"].as_str().unwrap_or(""));
            }
            "textDocument/completion" => {
                let u = p["textDocument"]["uri"].as_str().unwrap_or("");
                let text = docs.get(u).cloned().unwrap_or_default();
                let (line, col) = (p["position"]["line"].as_u64().unwrap_or(0) as usize, p["position"]["character"].as_u64().unwrap_or(0) as usize);
                let items = complete(&meta, &text, is_yaml(u), line, col);
                send(&mut stdout, json!({ "jsonrpc": "2.0", "id": id, "result": { "isIncomplete": false, "items": items } }));
            }
            "textDocument/hover" => {
                let u = p["textDocument"]["uri"].as_str().unwrap_or("");
                let text = docs.get(u).cloned().unwrap_or_default();
                let (line, col) = (p["position"]["line"].as_u64().unwrap_or(0) as usize, p["position"]["character"].as_u64().unwrap_or(0) as usize);
                let r = key_at(&text, is_yaml(u), line, col).and_then(|k| meta.find(&k).cloned()).map(|p| json!({ "contents": { "kind": "markdown", "value": doc_of(&p) } }));
                send(&mut stdout, json!({ "jsonrpc": "2.0", "id": id, "result": r }));
            }
            "shutdown" => send(&mut stdout, json!({ "jsonrpc": "2.0", "id": id, "result": null })),
            "exit" => break,
            _ => {
                if let Some(id) = id.filter(|_| !method.is_empty()) {
                    send(&mut stdout, json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "method not found" } }));
                }
            }
        }
    }
}

/// The file is one of the Spring Boot properties.
pub fn is_spring_config(path: &Path) -> bool {
    let n = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (n.starts_with("application") || n.starts_with("bootstrap")) && (n.ends_with(".properties") || n.ends_with(".yml") || n.ends_with(".yaml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> Metadata {
        let mut m = Metadata::default();
        m.add_json(&json!({
            "properties": [
                { "name": "server.port", "type": "java.lang.Integer", "description": "Server HTTP port.", "defaultValue": 8080 },
                { "name": "server.servlet.context-path", "type": "java.lang.String", "description": "Context path." },
                { "name": "spring.datasource.url", "type": "java.lang.String" },
                { "name": "spring.jpa.show-sql", "type": "java.lang.Boolean", "defaultValue": false },
                { "name": "logging.level", "type": "java.util.Map<java.lang.String,java.lang.String>" },
                { "name": "server.max-http-header-size", "type": "org.springframework.util.unit.DataSize", "deprecation": { "replacement": "server.max-http-request-header-size" } }
            ],
            "hints": [{ "name": "logging.level.values", "values": [{ "value": "info" }, { "value": "debug" }] }]
        }));
        m
    }

    fn labels(v: &[Value]) -> Vec<String> {
        v.iter().map(|i| i["label"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn keys_and_values_of_properties() {
        let m = meta();
        let items = complete(&m, "server.po", false, 0, 9);
        assert!(labels(&items).contains(&"server.port".to_string()));
        let port = items.iter().find(|i| i["label"] == "server.port").unwrap();
        assert_eq!(port["filterText"], "port");
        assert_eq!(port["textEdit"]["newText"], "server.port=");
        assert_eq!(port["textEdit"]["range"]["start"]["character"], 0);
        assert!(!labels(&items).contains(&"spring.datasource.url".to_string()));
        // Only a word typed: every key, filtered by the editor.
        assert_eq!(complete(&m, "sql", false, 0, 3).len(), 6);
        let v = complete(&m, "spring.jpa.show-sql=t", false, 0, 21);
        assert_eq!(labels(&v), vec!["true", "false"]);
        assert_eq!(v[0]["textEdit"]["range"]["start"]["character"], 20);
        assert_eq!(labels(&complete(&m, "logging.level.com.exemplo=", false, 0, 26)), vec!["info", "debug"]);
        // Relaxed names, maps, indexes.
        assert!(!m.unknown("server.servlet.contextPath"));
        assert!(!m.unknown("logging.level.org.hibernate"));
        assert!(m.unknown("server.portt"));
        let d = diagnostics(&m, "server.portt=1\n# x\nserver.max-http-header-size=1KB\nserver.port = 9000\n", false);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0]["range"]["start"]["line"], 0);
        assert!(d[1]["message"].as_str().unwrap().contains("server.max-http-request-header-size"));
    }

    #[test]
    fn keys_of_yaml() {
        let y = "server:\n  port: 8080\n  servlet:\n    context-path: /api\nspring:\n  jpa:\n    show-sql: true\n  descricao: |\n    linha: x\n";
        let k: Vec<String> = yaml_keys(y).into_iter().map(|k| k.key).collect();
        assert_eq!(k, vec!["server.port", "server.servlet.context-path", "spring.jpa.show-sql", "spring.descricao"]);
        let m = meta();
        // Below `server:`, typing `po`.
        let y2 = "server:\n  po";
        let items = complete(&m, y2, true, 1, 4);
        let port = items.iter().find(|i| i["label"] == "server.port").unwrap();
        assert_eq!(port["textEdit"]["newText"], "port: ");
        assert!(!labels(&items).contains(&"spring.datasource.url".to_string()));
        // At the root: the path nested.
        let items = complete(&m, "spring.da", true, 0, 9);
        let url = items.iter().find(|i| i["label"] == "spring.datasource.url").unwrap();
        assert_eq!(url["textEdit"]["newText"], "spring:\n  datasource:\n    url: ");
        assert_eq!(labels(&complete(&m, "spring:\n  jpa:\n    show-sql: ", true, 2, 14)), vec!["true", "false"]);
        assert_eq!(key_at(y, true, 1, 3).as_deref(), Some("server.port"));
        assert_eq!(key_at(y, true, 0, 2).as_deref(), Some("server"));
        assert_eq!(short_type("java.util.Map<java.lang.String,java.lang.String>"), "Map<String,String>");
    }

    #[test]
    fn versions_of_boot() {
        let d = std::env::temp_dir().join(format!("glove-boot-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("pom.xml"), "<parent>\n<groupId>org.springframework.boot</groupId>\n<artifactId>spring-boot-starter-parent</artifactId>\n<version>4.2.1</version>\n</parent>").unwrap();
        assert_eq!(boot_version(&d).as_deref(), Some("4.2.1"));
        std::fs::remove_file(d.join("pom.xml")).unwrap();
        std::fs::write(d.join("build.gradle"), "plugins {\n\tid 'java'\n\tid 'org.springframework.boot' version '3.5.0'\n}").unwrap();
        assert_eq!(boot_version(&d).as_deref(), Some("3.5.0"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
