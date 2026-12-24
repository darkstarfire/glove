//! Snippets: the ones that come with the Glove Code for the languages without snippets of their
//! own server, the user's (`~/.config/glove/code/snippets/<language>.json`, or `snippets.json`
//! for all of them), the Zed's (`~/.config/zed/snippets/`) and the VS Code's
//! (`~/.config/Code/User/snippets/`), in the format of the two:
//! `{ "name": { "prefix": "fn", "body": ["…"], "description": "…" } }`; and the variables a
//! snippet can use (`$TM_FILENAME`, `$CURRENT_YEAR`, `$UUID`…).

use serde_json::Value;
use std::path::{Path, PathBuf};

/// A snippet: what is typed, the text (with the marks `${1:…}`) and the description.
#[derive(Debug, Clone, PartialEq)]
pub struct Snippet {
    pub name: String,
    pub prefix: String,
    pub body: String,
    pub description: String,
}

/// Reads a file of snippets (with `//` comments and trailing commas, as the VS Code takes).
pub fn parse(text: &str) -> Vec<Snippet> {
    let Some(v) = super::jsonc::parse(text) else { return Vec::new() };
    let Some(map) = v.as_object() else { return Vec::new() };
    let mut out = Vec::new();
    for (name, s) in map {
        let body = match &s["body"] {
            Value::String(b) => b.clone(),
            Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
            _ => continue,
        };
        let prefixes: Vec<String> = match &s["prefix"] {
            Value::String(p) => vec![p.clone()],
            Value::Array(ps) => ps.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            _ => vec![name.clone()],
        };
        let description = s["description"].as_str().unwrap_or_default().to_string();
        for prefix in prefixes {
            out.push(Snippet { name: name.clone(), prefix, body: body.clone(), description: description.clone() });
        }
    }
    out.sort_by(|a, b| a.prefix.cmp(&b.prefix));
    out
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// The folder of the user's snippets.
pub fn user_dir() -> PathBuf {
    config_dir().unwrap_or_else(|| PathBuf::from(".")).join("glove/code/snippets")
}

/// The folders read, in order: the user's, the Zed's, the VS Code's, and the `snippets` of each
/// extension installed (`extra`).
fn dirs(extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut v = vec![user_dir()];
    if let Some(c) = config_dir() {
        v.push(c.join("zed/snippets"));
        v.push(c.join("Code/User/snippets"));
    }
    v.extend(extra.iter().cloned());
    v
}

/// The snippets of a language (by its id and the names the VS Code and the Zed give it), with
/// the ones for every language; the ones that come with the Glove Code last.
pub fn for_language(lang: &str, extra: &[PathBuf]) -> Vec<Snippet> {
    let names = file_names(lang);
    let wanted = |path: &Path| {
        let ok_ext = path.extension().is_some_and(|e| e == "json" || e == "code-snippets");
        ok_ext
            && path.file_stem().is_some_and(|s| {
                let s = s.to_string_lossy().to_lowercase();
                names.contains(&s) || s == "snippets" || s == "global" || path.extension().is_some_and(|e| e == "code-snippets")
            })
    };
    let mut out: Vec<Snippet> = Vec::new();
    // The extensions' own: each file is of its language ("python.json") or of all.
    for ext in super::extensions::installed() {
        for f in ext.snippet_files() {
            if !wanted(&f) {
                continue;
            }
            if let Ok(t) = std::fs::read_to_string(&f) {
                for s in parse(&t) {
                    if !out.iter().any(|o| o.prefix == s.prefix && o.body == s.body) {
                        out.push(s);
                    }
                }
            }
        }
    }
    for d in dirs(extra) {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| wanted(p)).collect();
        files.sort();
        for f in files {
            if let Ok(t) = std::fs::read_to_string(&f) {
                for s in parse(&t) {
                    if !out.iter().any(|o| o.prefix == s.prefix && o.body == s.body) {
                        out.push(s);
                    }
                }
            }
        }
    }
    for s in builtin(lang) {
        if !out.iter().any(|o| o.prefix == s.prefix) {
            out.push(s);
        }
    }
    out
}

/// The file names of the snippets of a language (its id and its other names).
fn file_names(lang: &str) -> Vec<String> {
    let mut v = vec![lang.to_string()];
    let extra: &[&str] = match lang {
        "shellscript" => &["shell", "bash", "sh", "shell script"],
        "cpp" => &["c++"],
        "csharp" => &["c#", "cs"],
        "javascript" => &["js", "javascriptreact"],
        "typescript" => &["ts", "typescriptreact", "tsx"],
        "python" => &["py"],
        "markdown" => &["md"],
        "rust" => &["rs"],
        "go" => &["golang"],
        _ => &[],
    };
    v.extend(extra.iter().map(|s| s.to_string()));
    v
}

fn sn(prefix: &str, name: &str, body: &str) -> Snippet {
    Snippet { name: name.to_string(), prefix: prefix.to_string(), body: body.to_string(), description: String::new() }
}

/// The snippets that come with the Glove Code (the servers of Java and TypeScript give their own).
pub fn builtin(lang: &str) -> Vec<Snippet> {
    match lang {
        "rust" => vec![
            sn("fn", "fn", "fn ${1:name}(${2}) ${3:-> ${4:()} }{\n\t$0\n}"),
            sn("pfn", "pub fn", "pub fn ${1:name}(${2}) ${3:-> ${4:()} }{\n\t$0\n}"),
            sn("test", "#[test]", "#[test]\nfn ${1:name}() {\n\t$0\n}"),
            sn("tests", "mod tests", "#[cfg(test)]\nmod tests {\n\tuse super::*;\n\n\t#[test]\n\tfn ${1:name}() {\n\t\t$0\n\t}\n}"),
            sn("impl", "impl", "impl ${1:Type} {\n\t$0\n}"),
            sn("struct", "struct", "#[derive(Debug, Clone)]\npub struct ${1:Name} {\n\t$0\n}"),
            sn("enum", "enum", "#[derive(Debug, Clone, PartialEq)]\npub enum ${1:Name} {\n\t$0\n}"),
            sn("match", "match", "match ${1:value} {\n\t${2:_} => $0,\n}"),
            sn("iflet", "if let", "if let ${1:Some(x)} = ${2:value} {\n\t$0\n}"),
            sn("for", "for", "for ${1:x} in ${2:iter} {\n\t$0\n}"),
            sn("main", "fn main", "fn main() {\n\t$0\n}"),
            sn("println", "println!", "println!(\"${1:{\\}}\", $2);$0"),
        ],
        "python" => vec![
            sn("def", "def", "def ${1:name}(${2}):\n\t${0:pass}"),
            sn("class", "class", "class ${1:Name}:\n\tdef __init__(self${2}):\n\t\t${0:pass}"),
            sn("ifmain", "if __name__ == \"__main__\"", "if __name__ == \"__main__\":\n\t${0:main()}"),
            sn("for", "for", "for ${1:x} in ${2:items}:\n\t${0:pass}"),
            sn("with", "with", "with ${1:open(path)} as ${2:f}:\n\t${0:pass}"),
            sn("try", "try/except", "try:\n\t${1:pass}\nexcept ${2:Exception} as ${3:e}:\n\t${0:raise}"),
            sn("pr", "print", "print(${1})$0"),
        ],
        "javascript" | "typescript" => vec![
            sn("log", "console.log", "console.log(${1});$0"),
            sn("fn", "function", "function ${1:name}(${2}) {\n\t$0\n}"),
            sn("af", "arrow function", "(${1}) => {\n\t$0\n}"),
            sn("for", "for", "for (let ${1:i} = 0; $1 < ${2:n}; $1++) {\n\t$0\n}"),
            sn("forof", "for of", "for (const ${1:x} of ${2:items}) {\n\t$0\n}"),
            sn("imp", "import", "import { $2 } from '${1:module}';$0"),
            sn("try", "try/catch", "try {\n\t$1\n} catch (${2:e}) {\n\t$0\n}"),
        ],
        "go" => vec![
            sn("func", "func", "func ${1:name}(${2}) ${3}{\n\t$0\n}"),
            sn("main", "func main", "package main\n\nfunc main() {\n\t$0\n}"),
            sn("iferr", "if err != nil", "if err != nil {\n\treturn ${1:err}\n}$0"),
            sn("for", "for range", "for ${1:_}, ${2:v} := range ${3:items} {\n\t$0\n}"),
            sn("test", "func Test", "func Test${1:Name}(t *testing.T) {\n\t$0\n}"),
            sn("pf", "fmt.Printf", "fmt.Printf(\"${1:%v}\\n\", $2)$0"),
        ],
        "c" | "cpp" => vec![
            sn("main", "main", "int main(int argc, char **argv) {\n\t$0\n\treturn 0;\n}"),
            sn("for", "for", "for (int ${1:i} = 0; $1 < ${2:n}; $1++) {\n\t$0\n}"),
            sn("inc", "#include", "#include <${1:stdio.h}>$0"),
            sn("once", "#pragma once", "#pragma once\n$0"),
            sn("pf", "printf", "printf(\"${1:%d}\\n\", $2);$0"),
        ],
        "shellscript" => vec![
            sn("bash", "#!/bin/bash", "#!/usr/bin/env bash\nset -euo pipefail\n\n$0"),
            sn("if", "if", "if [ ${1:condition} ]; then\n\t$0\nfi"),
            sn("for", "for", "for ${1:x} in ${2:items}; do\n\t$0\ndone"),
            sn("fn", "function", "${1:name}() {\n\t$0\n}"),
        ],
        "markdown" => vec![
            sn("link", "link", "[${1:text}](${2:url})$0"),
            sn("img", "image", "![${1:alt}](${2:url})$0"),
            sn("code", "code block", "```${1:lang}\n$0\n```"),
            sn("table", "table", "| ${1:A} | ${2:B} |\n| --- | --- |\n| $3 | $0 |"),
        ],
        "java" => vec![
            sn("psvm", "public static void main", "public static void main(String[] args) {\n\t$0\n}"),
            sn("sout", "System.out.println", "System.out.println(${1});$0"),
        ],
        _ => Vec::new(),
    }
}

/// What a snippet's variables know: the file, the selection, the line, the project.
pub struct Ctx<'a> {
    pub path: Option<&'a Path>,
    pub root: Option<&'a Path>,
    pub selected: String,
    pub line: String,
    pub word: String,
    pub line_index: usize,
    pub line_comment: &'a str,
}

/// The value of a variable of a snippet (None: not one the Glove Code knows).
pub fn var(name: &str, cx: &Ctx) -> Option<String> {
    let file = cx.path.and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned());
    let now = local_now();
    Some(match name {
        "TM_FILENAME" => file.unwrap_or_else(|| "Untitled".into()),
        "TM_FILENAME_BASE" => cx.path.and_then(|p| p.file_stem()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into()),
        "TM_DIRECTORY" => cx.path.and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default(),
        "TM_FILEPATH" => cx.path.map(|p| p.display().to_string()).unwrap_or_default(),
        "RELATIVE_FILEPATH" => match (cx.path, cx.root) {
            (Some(p), Some(r)) => p.strip_prefix(r).unwrap_or(p).display().to_string(),
            (Some(p), None) => p.display().to_string(),
            _ => String::new(),
        },
        "WORKSPACE_NAME" => cx.root.and_then(|r| r.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        "WORKSPACE_FOLDER" => cx.root.map(|r| r.display().to_string()).unwrap_or_default(),
        "TM_SELECTED_TEXT" | "SELECTION" => cx.selected.clone(),
        "TM_CURRENT_LINE" => cx.line.clone(),
        "TM_CURRENT_WORD" => cx.word.clone(),
        "TM_LINE_INDEX" => cx.line_index.to_string(),
        "TM_LINE_NUMBER" => (cx.line_index + 1).to_string(),
        "CURRENT_YEAR" => format!("{:04}", now.year),
        "CURRENT_YEAR_SHORT" => format!("{:02}", now.year % 100),
        "CURRENT_MONTH" => format!("{:02}", now.month),
        "CURRENT_MONTH_NAME" => MONTHS[(now.month as usize + 11) % 12].to_string(),
        "CURRENT_MONTH_NAME_SHORT" => MONTHS[(now.month as usize + 11) % 12][..3].to_string(),
        "CURRENT_DATE" => format!("{:02}", now.day),
        "CURRENT_DAY_NAME" => DAYS[now.weekday as usize % 7].to_string(),
        "CURRENT_DAY_NAME_SHORT" => DAYS[now.weekday as usize % 7][..3].to_string(),
        "CURRENT_HOUR" => format!("{:02}", now.hour),
        "CURRENT_MINUTE" => format!("{:02}", now.minute),
        "CURRENT_SECOND" => format!("{:02}", now.second),
        "CURRENT_SECONDS_UNIX" => now.unix.to_string(),
        "RANDOM" => format!("{:06}", random() % 1_000_000),
        "RANDOM_HEX" => format!("{:06x}", random() & 0xff_ffff),
        "UUID" => {
            let (a, b) = (random(), random());
            format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xfff, (b >> 48) & 0x3fff | 0x8000, b & 0xffff_ffff_ffff)
        }
        "LINE_COMMENT" => cx.line_comment.to_string(),
        "BLOCK_COMMENT_START" => "/*".into(),
        "BLOCK_COMMENT_END" => "*/".into(),
        _ => return None,
    })
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

struct Now {
    year: i32,
    month: u32,
    day: u32,
    weekday: u32,
    hour: u32,
    minute: u32,
    second: u32,
    unix: i64,
}

fn local_now() -> Now {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    Now { year: tm.tm_year + 1900, month: tm.tm_mon as u32 + 1, day: tm.tm_mday as u32, weekday: tm.tm_wday as u32, hour: tm.tm_hour as u32, minute: tm.tm_min as u32, second: tm.tm_sec as u32, unix: t }
}

/// A random number from the clock and the address space (good enough for a snippet).
fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_format_of_vscode() {
        let text = r##"{
            // a comment
            "Função": { "prefix": ["fn", "func"], "body": ["fn ${1:nome}() {", "\t$0", "}"], "description": "Uma função" },
            "Teste": { "prefix": "test", "body": "#[test]\nfn $1() {}", },
        }"##;
        let s = parse(text);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].prefix, "fn");
        assert_eq!(s[0].body, "fn ${1:nome}() {\n\t$0\n}");
        assert_eq!(s[2].prefix, "test");
    }

    #[test]
    fn variables() {
        let p = Path::new("/home/u/proj/src/main.rs");
        let cx = Ctx { path: Some(p), root: Some(Path::new("/home/u/proj")), selected: "x".into(), line: String::new(), word: String::new(), line_index: 4, line_comment: "//" };
        assert_eq!(var("TM_FILENAME", &cx).unwrap(), "main.rs");
        assert_eq!(var("TM_FILENAME_BASE", &cx).unwrap(), "main");
        assert_eq!(var("RELATIVE_FILEPATH", &cx).unwrap(), "src/main.rs");
        assert_eq!(var("TM_LINE_NUMBER", &cx).unwrap(), "5");
        assert_eq!(var("CURRENT_YEAR", &cx).unwrap().len(), 4);
        assert_eq!(var("UUID", &cx).unwrap().len(), 36);
        assert!(var("NOPE", &cx).is_none());
    }
}
