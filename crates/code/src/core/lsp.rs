//! The language server client (LSP): runs the server of a language (jdtls, the TypeScript
//! one, rust-analyzer…) as a child and talks JSON-RPC to it over its standard input and
//! output (`Content-Length` headers).
//!
//! The text goes to the server change by change (`TextDocumentSyncKind::Incremental`): the
//! client keeps the text as the server knows it (a rope: copying one is cheap) and turns each
//! edit of the editor into a range of that text. Answers arrive in a thread, which wakes the
//! window; the window takes them with [`Client::poll`].
//!
//! Positions: LSP counts columns in UTF-16 by default; the client asks for UTF-8
//! (`positionEncodings`) and converts when the server does not take it.

use super::colorizer::WakeHandle;
use glove_ui::code::Change;
use ropey::Rope;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

/// A position as LSP gives it: line and column (in the encoding of the server).
pub type Pos = (u32, u32);

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub start: Pos,
    pub end: Pos,
    pub severity: Severity,
    pub message: String,
    pub source: String,
    pub code: String,
    /// As the server sent it (to ask for its code actions).
    pub raw: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextEdit {
    pub start: Pos,
    pub end: Pos,
    pub text: String,
}

/// Edits by file (a rename, a format, the import of a completion, an action).
/// The edits of files (an empty path is the document asked about) and the files to rename after
/// them (a class renamed renames its file).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorkspaceEdit {
    pub files: Vec<(PathBuf, Vec<TextEdit>)>,
    pub renames: Vec<(PathBuf, PathBuf)>,
}

impl WorkspaceEdit {
    pub fn of(path: PathBuf, edits: Vec<TextEdit>) -> Self {
        WorkspaceEdit { files: vec![(path, edits)], renames: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Completion {
    pub label: String,
    pub detail: String,
    /// What goes in (`textEdit.newText`, `insertText` or the label).
    pub insert: String,
    /// The range it replaces, when the server gave one.
    pub range: Option<(Pos, Pos)>,
    /// `insert` has snippet marks (`${1:name}`, `$0`).
    pub snippet: bool,
    /// `CompletionItemKind` of LSP (2 method, 3 function, 5 field, 6 variable, 7 class…).
    pub kind: u8,
    pub doc: String,
    /// Other edits, such as the `import` the item needs (Java, TypeScript).
    pub extra: Vec<TextEdit>,
    pub sort: String,
    pub filter: String,
    /// A command to run after it goes in.
    pub command: Option<Value>,
    pub deprecated: bool,
    pub raw: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    pub label: String,
    /// The active parameter, as (start, end) chars in `label`.
    pub active: Option<(usize, usize)>,
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CodeAction {
    pub title: String,
    pub kind: String,
    pub preferred: bool,
    pub edit: Option<WorkspaceEdit>,
    pub command: Option<Value>,
    /// Needs `codeAction/resolve` to get its edit.
    pub raw: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    /// The address (`file://`, or `jdt://` for a class of a library in Java).
    pub uri: String,
    /// The file, for a `file://` address.
    pub path: Option<PathBuf>,
    pub start: Pos,
    pub end: Pos,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub name: String,
    pub detail: String,
    pub kind: u8,
    pub start: Pos,
    pub depth: usize,
    /// For a symbol of the project (`workspace/symbol`): where it is and what holds it.
    pub uri: String,
    pub container: String,
}

/// What a request was, to read its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Initialize,
    /// A request made for another server (the tsserver of the Vue): the answer goes back.
    Forward,
    Colors,
    ColorPresentation,
    Completion,
    Resolve,
    Hover,
    Definition,
    Signature,
    Actions,
    ResolveAction,
    Format,
    Rename,
    Symbols,
    ClassFile,
    Command,
    Lenses,
    ResolveLens,
    SemanticTokens,
    Folding,
    /// `textDocument/diagnostic` (the servers that give the problems only when asked).
    PullDiagnostics,
    Other,
}

/// A code lens: a line of the file, and the command (with its title) once resolved; the raw
/// lens is kept to resolve it.
#[derive(Debug, Clone)]
pub struct Lens {
    pub start: Pos,
    pub title: Option<String>,
    pub command: Option<Value>,
    pub raw: Value,
}

fn diagnostic_of(d: &Value) -> Diagnostic {
    let (start, end) = range_of(&d["range"]);
    let code = match &d["code"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    Diagnostic { start, end, severity: severity(&d["severity"]), message: d["message"].as_str().unwrap_or("").to_string(), source: d["source"].as_str().unwrap_or("").to_string(), code, raw: d.clone() }
}

fn lens_of(v: &Value) -> Lens {
    let title = v["command"]["title"].as_str().map(str::to_string);
    Lens { start: pos_of(&v["range"]["start"]), title, command: v.get("command").filter(|c| c.is_object()).cloned(), raw: v.clone() }
}

#[derive(Debug, Clone)]
pub enum Event {
    Ready,
    Diagnostics { path: PathBuf, items: Vec<Diagnostic> },
    Completions { id: u64, items: Vec<Completion>, incomplete: bool },
    Resolved { id: u64, item: Completion },
    Hover { id: u64, text: String },
    Locations { id: u64, items: Vec<Location> },
    Signature { id: u64, sig: Option<Signature> },
    Actions { id: u64, items: Vec<CodeAction> },
    ActionResolved { id: u64, action: CodeAction },
    /// Edits asked (format, rename: `id`) or sent by the server (`applyEdit`: id 0).
    Edit { id: u64, edit: WorkspaceEdit },
    Symbols { id: u64, items: Vec<Symbol> },
    Lenses { id: u64, items: Vec<Lens> },
    /// The semantic tokens of a file: the raw numbers (5 for each token, relative).
    SemanticTokens { id: u64, data: Vec<u32> },
    /// The regions that fold (first line, last line).
    Folds { id: u64, ranges: Vec<(usize, usize)> },
    LensResolved { id: u64, lens: Lens },
    /// The source of a class of a library (jdtls decompiles it).
    ClassFile { id: u64, text: String },
    CommandResult { id: u64, value: Value },
    /// The Vue server asks the tsserver (`tsserver/request`: its id, command and arguments).
    TsRequest { id: Value, command: String, args: Value },
    /// The colors written in a document (CSS, the classes of the Tailwind): where and which (r, g, b, a in 0..1).
    Colors { id: u64, items: Vec<(Pos, Pos, [f32; 4])> },
    /// How a color can be written: the label and the edit (None: the label replaces the range).
    ColorPresentations { id: u64, items: Vec<(String, Option<TextEdit>)> },
    /// The answer to a `forward` (Null when it failed).
    Forwarded { id: u64, value: Value },
    /// A message to show (`window/showMessage`, a failed request), and whether it is an error.
    Message { text: String, error: bool },
    /// Work going on (jdtls importing the project): the text, or None when it ended.
    Progress { token: String, text: Option<String> },
    /// The server ended (or could not start).
    Exited(String),
}

/// The text the server has of one document.
struct Synced {
    rope: Rope,
    version: i32,
}

pub struct Client {
    child: Child,
    outbox: Sender<Vec<u8>>,
    rx: Receiver<Value>,
    next_id: u64,
    pending: HashMap<u64, Method>,
    pub utf8: bool,
    pub ready: bool,
    queued: Vec<Value>,
    pub name: String,
    pub caps: Value,
    pub settings: Value,
    docs: HashMap<PathBuf, Synced>,
    exited: bool,
    /// The last lines the server wrote to its error output (shown when it dies).
    stderr: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    /// The pulled problems: the file of each request, the files being asked and the ones
    /// changed meanwhile (asked again when the answer comes).
    pulls: HashMap<u64, PathBuf>,
    pull_again: std::collections::HashSet<PathBuf>,
    /// The problems of each file by the two ways (sent and asked), given together.
    pushed: HashMap<PathBuf, Vec<Diagnostic>>,
    pulled: HashMap<PathBuf, Vec<Diagnostic>>,
}

/// `file://` address of a path (with the `%XX` LSP expects).
pub fn uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The path of a `file://` address (None for others, like `jdt://`).
pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
}

pub fn read_message(reader: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            if length.is_some() {
                break;
            }
            continue;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            length = v.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0u8; length?];
    reader.read_exact(&mut body).ok()?;
    trace("<-", &body);
    serde_json::from_slice(&body).ok()
}

/// `GLOVE_CODE_LSP_TRACE=file`: every message to and from the servers, one per line.
fn trace(dir: &str, body: &[u8]) {
    static FILE: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> = std::sync::OnceLock::new();
    let f = FILE.get_or_init(|| std::env::var_os("GLOVE_CODE_LSP_TRACE").and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(std::sync::Mutex::new));
    if let Some(m) = f {
        if let Ok(mut f) = m.lock() {
            use std::io::Write;
            let _ = writeln!(f, "{dir} {}", String::from_utf8_lossy(&body[..body.len().min(4000)]));
        }
    }
}

pub fn frame(msg: &Value) -> Vec<u8> {
    let body = msg.to_string();
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend_from_slice(body.as_bytes());
    out
}

/// LSP position of a char of the rope.
pub fn position(rope: &Rope, ch: usize, utf8: bool) -> Pos {
    let ch = ch.min(rope.len_chars());
    let line = rope.char_to_line(ch);
    let start = rope.line_to_char(line);
    let piece = rope.slice(start..ch);
    let col = if utf8 { piece.len_bytes() } else { piece.chars().map(char::len_utf16).sum() };
    (line as u32, col as u32)
}

/// Char of the rope at an LSP position (the end of the line when the column passes it).
pub fn char_at(rope: &Rope, pos: Pos, utf8: bool) -> usize {
    let (line, col) = (pos.0 as usize, pos.1 as usize);
    if line >= rope.len_lines() {
        return rope.len_chars();
    }
    let start = rope.line_to_char(line);
    let l = rope.line(line);
    let mut units = 0usize;
    for (i, c) in l.chars().enumerate() {
        if units >= col || c == '\n' || c == '\r' {
            return start + i;
        }
        units += if utf8 { c.len_utf8() } else { c.len_utf16() };
    }
    start + l.len_chars()
}

/// The char index in a line of an LSP column.
pub fn col_to_char(line: &str, col: u32, utf8: bool) -> usize {
    let mut units = 0usize;
    for (i, c) in line.chars().enumerate() {
        if units >= col as usize {
            return i;
        }
        units += if utf8 { c.len_utf8() } else { c.len_utf16() };
    }
    line.chars().count()
}

fn pos_of(v: &Value) -> Pos {
    (v["line"].as_u64().unwrap_or(0) as u32, v["character"].as_u64().unwrap_or(0) as u32)
}

fn range_of(v: &Value) -> (Pos, Pos) {
    (pos_of(&v["start"]), pos_of(&v["end"]))
}

pub fn text_edit(v: &Value) -> Option<TextEdit> {
    // `range`, or the `insert` range of an `InsertReplaceEdit`.
    let r = if v["range"].is_object() { &v["range"] } else { &v["insert"] };
    let (start, end) = range_of(r);
    Some(TextEdit { start, end, text: v["newText"].as_str()?.to_string() })
}

pub fn parse_workspace_edit(v: &Value) -> WorkspaceEdit {
    let mut out = WorkspaceEdit::default();
    // The renames wait for the edits: an edit of the new name is one of the file as it is now.
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut push = |uri: &str, edits: &Value, moved: &[(PathBuf, PathBuf)]| {
        let Some(mut p) = path_of(uri) else { return };
        for (a, b) in moved.iter().rev() {
            if p == *b {
                p = a.clone();
            }
        }
        let list: Vec<TextEdit> = edits.as_array().map(|a| a.iter().filter_map(text_edit).collect()).unwrap_or_default();
        match out.files.iter_mut().find(|(q, _)| *q == p) {
            Some((_, l)) => l.extend(list),
            None => out.files.push((p, list)),
        }
    };
    if let Some(changes) = v["documentChanges"].as_array() {
        for c in changes {
            match c["kind"].as_str() {
                Some("create") => {
                    if let Some(p) = c["uri"].as_str().and_then(path_of) {
                        if !p.exists() {
                            if let Some(d) = p.parent() {
                                let _ = std::fs::create_dir_all(d);
                            }
                            let _ = std::fs::write(&p, "");
                        }
                    }
                }
                Some("rename") => {
                    if let (Some(a), Some(b)) = (c["oldUri"].as_str().and_then(path_of), c["newUri"].as_str().and_then(path_of)) {
                        // A file renamed twice: from where it is now.
                        let a = moved.iter().rev().find(|(_, x)| *x == a).map(|(o, _)| o.clone()).unwrap_or(a);
                        moved.push((a, b));
                    }
                }
                Some("delete") => {}
                _ => {
                    if let Some(u) = c["textDocument"]["uri"].as_str() {
                        push(u, &c["edits"], &moved);
                    }
                }
            }
        }
    } else if let Some(map) = v["changes"].as_object() {
        for (u, edits) in map {
            push(u, edits, &[]);
        }
    }
    out.renames = moved;
    out
}

/// Edits as (start, end, text) chars of the rope (for `CodeDoc::apply_edits`).
pub fn to_char_edits(rope: &Rope, edits: &[TextEdit], utf8: bool) -> Vec<(usize, usize, String)> {
    edits.iter().map(|e| (char_at(rope, e.start, utf8), char_at(rope, e.end, utf8), e.text.replace("\r\n", "\n"))).collect()
}

/// The pieces that really change in an edit (`old` → `new`): the servers send a whole range
/// replaced (jdtls renames two lines as one edit) and the cursors inside it would jump to
/// its end. Offsets in chars of `old`; big edits stay whole.
pub fn refine(old: &str, new: &str) -> Vec<(usize, usize, String)> {
    let a: Vec<char> = old.chars().collect();
    let b: Vec<char> = new.chars().collect();
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let (x, y) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    if x.is_empty() && y.is_empty() {
        return Vec::new();
    }
    if x.is_empty() || y.is_empty() || x.len() * y.len() > 4_000_000 {
        return vec![(pre, pre + x.len(), y.iter().collect())];
    }
    // The longest common subsequence, then the runs between the common chars.
    let (n, m) = (x.len(), y.len());
    let mut t = vec![0u16; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i * (m + 1) + j] = if x[i] == y[j] { t[(i + 1) * (m + 1) + j + 1] + 1 } else { t[(i + 1) * (m + 1) + j].max(t[i * (m + 1) + j + 1]) };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let mut start: Option<(usize, usize)> = None;
    let flush = |start: &mut Option<(usize, usize)>, i: usize, j: usize, out: &mut Vec<(usize, usize, String)>| {
        if let Some((si, sj)) = start.take() {
            out.push((pre + si, pre + i, y[sj..j].iter().collect()));
        }
    };
    while i < n || j < m {
        if i < n && j < m && x[i] == y[j] {
            flush(&mut start, i, j, &mut out);
            i += 1;
            j += 1;
        } else {
            if start.is_none() {
                start = Some((i, j));
            }
            if j < m && (i == n || t[i * (m + 1) + j + 1] >= t[(i + 1) * (m + 1) + j]) {
                j += 1;
            } else {
                i += 1;
            }
        }
    }
    flush(&mut start, i, j, &mut out);
    out
}

/// Edits as chars of the rope, each one reduced to what changes ([`refine`]).
/// The text of a document made `new` (a formatter that gives the whole text back): only the
/// pieces that changed (so the cursor and the marks stay).
pub fn replace_edits(rope: &Rope, new: &str) -> Vec<(usize, usize, String)> {
    refine(&rope.to_string(), new)
}

pub fn to_fine_edits(rope: &Rope, edits: &[TextEdit], utf8: bool) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for (a, b, t) in to_char_edits(rope, edits, utf8) {
        let old = rope.slice(a..b.max(a)).to_string();
        for (x, y, s) in refine(&old, &t) {
            out.push((a + x, a + y, s));
        }
    }
    out
}

/// The text of a documentation (plain, `MarkupContent`, `MarkedString` or a list).
pub fn markup_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(markup_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"),
        Value::Object(o) => {
            let value = o.get("value").and_then(Value::as_str).unwrap_or("");
            match o.get("language").and_then(Value::as_str) {
                Some(l) if !l.is_empty() => format!("```{l}\n{value}\n```"),
                _ => value.to_string(),
            }
        }
        _ => String::new(),
    }
}

/// A snippet (`${1:name}`, `$0`, `\$`) as plain text and where the cursor goes after it
/// (the first stop, as chars, with the length of its placeholder).
pub fn expand_snippet(s: &str) -> (String, Option<(usize, usize)>) {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut n = 0usize;
    // (stop number, start, length) of each stop.
    let mut stops: Vec<(u32, usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            n += 1;
            i += 2;
            continue;
        }
        if c == '$' && i + 1 < chars.len() {
            if chars[i + 1].is_ascii_digit() {
                let mut j = i + 1;
                let mut num = 0u32;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    num = num * 10 + chars[j].to_digit(10).unwrap();
                    j += 1;
                }
                // A mirror of a stop with a placeholder repeats its text.
                let text: Option<String> = stops.iter().find(|s| s.0 == num && s.2 > 0).map(|s| out.chars().skip(s.1).take(s.2).collect());
                match text {
                    Some(t) => {
                        n += t.chars().count();
                        out.push_str(&t);
                    }
                    None => stops.push((num, n, 0)),
                }
                i = j;
                continue;
            }
            if chars[i + 1] == '{' {
                let mut j = i + 2;
                let mut num = 0u32;
                let mut digits = false;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    num = num * 10 + chars[j].to_digit(10).unwrap();
                    j += 1;
                    digits = true;
                }
                if digits {
                    // ${1:placeholder} or ${1|a,b|}: the placeholder (nested ones flattened).
                    let mut depth = 1;
                    let mut k = j;
                    if k < chars.len() && (chars[k] == ':' || chars[k] == '|') {
                        k += 1;
                    }
                    let start = n;
                    let choice = j < chars.len() && chars[j] == '|';
                    let mut first_choice_done = false;
                    while k < chars.len() && depth > 0 {
                        match chars[k] {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            '\\' if k + 1 < chars.len() => {
                                k += 1;
                                out.push(chars[k]);
                                n += 1;
                                k += 1;
                                continue;
                            }
                            '$' => {
                                k += 1;
                                continue;
                            }
                            '|' | ',' if choice => {
                                first_choice_done = true;
                                k += 1;
                                continue;
                            }
                            _ => {}
                        }
                        if !(choice && first_choice_done) && chars[k] != '{' {
                            out.push(chars[k]);
                            n += 1;
                        }
                        k += 1;
                    }
                    stops.push((num, start, n - start));
                    i = k + 1;
                    continue;
                }
            }
        }
        out.push(c);
        n += 1;
        i += 1;
    }
    // The first stop: $1 (the lowest), else $0.
    let first = stops.iter().filter(|s| s.0 > 0).min_by_key(|s| s.0).or_else(|| stops.iter().find(|s| s.0 == 0));
    (out, first.map(|s| (s.1, s.2)))
}

fn severity(v: &Value) -> Severity {
    match v.as_u64() {
        Some(1) => Severity::Error,
        Some(2) => Severity::Warning,
        Some(3) => Severity::Info,
        Some(4) => Severity::Hint,
        _ => Severity::Error,
    }
}

fn completion(v: &Value) -> Option<Completion> {
    let label = v["label"].as_str()?.to_string();
    let mut c = Completion { label: label.clone(), ..Default::default() };
    c.detail = v["detail"].as_str().unwrap_or("").to_string();
    if c.detail.is_empty() {
        c.detail = v["labelDetails"]["description"].as_str().unwrap_or("").to_string();
    }
    c.kind = v["kind"].as_u64().unwrap_or(0) as u8;
    c.doc = markup_text(&v["documentation"]);
    c.snippet = v["insertTextFormat"].as_u64() == Some(2);
    if let Some(te) = v["textEdit"].as_object() {
        let te = Value::Object(te.clone());
        if let Some(e) = text_edit(&te) {
            c.insert = e.text;
            c.range = Some((e.start, e.end));
        }
    }
    if c.insert.is_empty() {
        c.insert = v["insertText"].as_str().map(str::to_string).unwrap_or_else(|| label.clone());
    }
    c.extra = v["additionalTextEdits"].as_array().map(|a| a.iter().filter_map(text_edit).collect()).unwrap_or_default();
    c.sort = v["sortText"].as_str().unwrap_or(&label).to_string();
    c.filter = v["filterText"].as_str().unwrap_or(&label).to_string();
    c.command = v.get("command").filter(|c| c.is_object()).cloned();
    c.deprecated = v["deprecated"].as_bool().unwrap_or(false) || v["tags"].as_array().is_some_and(|t| t.iter().any(|x| x.as_u64() == Some(1)));
    c.raw = v.clone();
    Some(c)
}

fn code_action(v: &Value) -> Option<CodeAction> {
    let title = v["title"].as_str()?.to_string();
    // A bare `Command` (title + command + arguments).
    if v["command"].is_string() {
        return Some(CodeAction { title, kind: String::new(), preferred: false, edit: None, command: Some(v.clone()), raw: v.clone() });
    }
    Some(CodeAction {
        title,
        kind: v["kind"].as_str().unwrap_or("").to_string(),
        preferred: v["isPreferred"].as_bool().unwrap_or(false),
        edit: v.get("edit").filter(|e| e.is_object()).map(parse_workspace_edit),
        command: v.get("command").filter(|c| c.is_object()).cloned(),
        raw: v.clone(),
    })
}

pub fn locations(v: &Value) -> Vec<Location> {
    let one = |l: &Value| -> Option<Location> {
        let (u, r) = if l["targetUri"].is_string() { (l["targetUri"].as_str()?, &l["targetSelectionRange"]) } else { (l["uri"].as_str()?, &l["range"]) };
        let (start, end) = range_of(r);
        Some(Location { uri: u.to_string(), path: path_of(u), start, end })
    };
    match v {
        Value::Array(a) => a.iter().filter_map(one).collect(),
        Value::Object(_) => one(v).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn symbols(v: &Value, depth: usize, out: &mut Vec<Symbol>) {
    let Some(a) = v.as_array() else { return };
    for s in a {
        let r = if s["selectionRange"].is_object() { &s["selectionRange"] } else if s["location"].is_object() { &s["location"]["range"] } else { &s["range"] };
        let uri = s["location"]["uri"].as_str().unwrap_or("").to_string();
        out.push(Symbol { name: s["name"].as_str().unwrap_or("").to_string(), detail: s["detail"].as_str().unwrap_or("").to_string(), kind: s["kind"].as_u64().unwrap_or(0) as u8, start: pos_of(&r["start"]), depth, uri, container: s["containerName"].as_str().unwrap_or("").to_string() });
        symbols(&s["children"], depth + 1, out);
    }
}

fn signature(v: &Value) -> Option<Signature> {
    let sigs = v["signatures"].as_array()?;
    let i = v["activeSignature"].as_u64().unwrap_or(0) as usize;
    let s = sigs.get(i).or(sigs.first())?;
    let label = s["label"].as_str()?.to_string();
    let p = s["activeParameter"].as_u64().or(v["activeParameter"].as_u64()).unwrap_or(0) as usize;
    let active = s["parameters"].as_array().and_then(|ps| ps.get(p)).and_then(|param| match &param["label"] {
        Value::String(t) => label.find(t.as_str()).map(|b| {
            let a = label[..b].chars().count();
            (a, a + t.chars().count())
        }),
        Value::Array(r) => {
            // UTF-16 offsets in the label.
            let (a, b) = (r.first()?.as_u64()? as usize, r.get(1)?.as_u64()? as usize);
            let mut units = 0;
            let (mut ca, mut cb) = (None, None);
            for (ci, ch) in label.chars().enumerate() {
                if units == a {
                    ca = Some(ci);
                }
                if units == b {
                    cb = Some(ci);
                }
                units += ch.len_utf16();
            }
            Some((ca?, cb.unwrap_or(label.chars().count())))
        }
        _ => None,
    });
    Some(Signature { label, active, doc: markup_text(&s["documentation"]) })
}

impl Client {
    /// Starts the server (`command` with `args`) in the folder of the project and sends the
    /// `initialize`. `wake` is called whenever a message arrives.
    pub fn start(command: &Path, args: &[String], root: &Path, env: &[(String, String)], init_options: Value, settings: Value, wake: WakeHandle) -> std::io::Result<Self> {
        let mut cmd = Command::new(command);
        // A built-in server is the Glove Code itself (one program for every app: the name says which).
        if env.iter().any(|(k, _)| k == "GLOVE_CODE_SERVER") {
            use std::os::unix::process::CommandExt;
            cmd.arg0("gcode");
        }
        let mut child = cmd.args(args).envs(env.iter().map(|(k, v)| (k, v))).current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| std::io::Error::other("no stdout"))?;
        let stderr = child.stderr.take();
        let (tx, rx) = mpsc::channel();
        // GLOVE_CODE_LSP_TRACE=file: every message, both ways (to see what a server does).
        let trace: Option<std::sync::Arc<std::sync::Mutex<std::fs::File>>> = std::env::var_os("GLOVE_CODE_LSP_TRACE").and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(|f| std::sync::Arc::new(std::sync::Mutex::new(f)));
        let trace_in = trace.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Some(msg) = read_message(&mut reader) {
                if let Some(t) = &trace_in {
                    let _ = writeln!(t.lock().unwrap(), "<- {msg}");
                }
                if tx.send(msg).is_err() {
                    break;
                }
                wake.wake();
            }
            // The end: an empty object says it.
            let _ = tx.send(Value::Null);
            wake.wake();
        });
        let errs = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        if let Some(e) = stderr {
            let errs = errs.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(e).lines().map_while(Result::ok) {
                    let mut v = errs.lock().unwrap();
                    v.push(line);
                    if v.len() > 40 {
                        v.remove(0);
                    }
                }
            });
        }
        let (outbox, to_write) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || write_messages(stdin, to_write, trace));
        let name = command.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut client = Self { child, outbox, rx, next_id: 1, pending: HashMap::new(), utf8: false, ready: false, queued: Vec::new(), name, caps: Value::Null, settings, docs: HashMap::new(), exited: false, stderr: errs, pulls: HashMap::new(), pull_again: Default::default(), pushed: HashMap::new(), pulled: HashMap::new() };
        let root_name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let params = json!({
            "processId": std::process::id(),
            "rootUri": uri(root),
            "rootPath": root,
            "workspaceFolders": [{ "uri": uri(root), "name": root_name }],
            "clientInfo": { "name": "Glove Code", "version": env!("CARGO_PKG_VERSION") },
            "locale": "pt-br",
            "initializationOptions": init_options,
            "capabilities": {
                "general": { "positionEncodings": ["utf-8", "utf-16"] },
                "window": { "workDoneProgress": true, "showMessage": {} },
                "textDocument": {
                    "synchronization": { "didSave": true, "willSave": false, "dynamicRegistration": false },
                    "publishDiagnostics": { "relatedInformation": false, "tagSupport": { "valueSet": [1, 2] } },
                    "diagnostic": { "dynamicRegistration": false, "relatedDocumentSupport": false },
                    "completion": {
                        "completionItem": {
                            "snippetSupport": true,
                            "insertReplaceSupport": false,
                            "deprecatedSupport": true,
                            "tagSupport": { "valueSet": [1] },
                            "labelDetailsSupport": true,
                            "documentationFormat": ["markdown", "plaintext"],
                            "resolveSupport": { "properties": ["documentation", "detail", "additionalTextEdits"] }
                        },
                        "completionItemKind": { "valueSet": (1..=25).collect::<Vec<u32>>() },
                        "contextSupport": true
                    },
                    "hover": { "contentFormat": ["markdown", "plaintext"] },
                    "signatureHelp": { "signatureInformation": { "documentationFormat": ["markdown", "plaintext"], "parameterInformation": { "labelOffsetSupport": true }, "activeParameterSupport": true } },
                    "definition": { "linkSupport": true },
                    "typeDefinition": { "linkSupport": true },
                    "implementation": { "linkSupport": true },
                    "references": {},
                    "documentSymbol": { "hierarchicalDocumentSymbolSupport": true },
                    "formatting": {},
                    "rangeFormatting": {},
                    "rename": { "prepareSupport": false },
                    "codeLens": {},
                    "foldingRange": { "lineFoldingOnly": true },
                    "semanticTokens": {
                        "requests": { "full": true, "range": false },
                        "tokenTypes": ["namespace", "type", "class", "enum", "interface", "struct", "typeParameter", "parameter", "variable", "property", "enumMember", "event", "function", "method", "macro", "keyword", "modifier", "comment", "string", "number", "regexp", "operator", "decorator", "annotation", "record", "recordComponent"],
                        "tokenModifiers": ["declaration", "definition", "readonly", "static", "deprecated", "abstract", "async", "modification", "documentation", "defaultLibrary"],
                        "formats": ["relative"],
                        "overlappingTokenSupport": false,
                        "multilineTokenSupport": false
                    },
                    "codeAction": {
                        "codeActionLiteralSupport": { "codeActionKind": { "valueSet": ["", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports", "source.generate"] } },
                        "isPreferredSupport": true,
                        "dataSupport": true,
                        "resolveSupport": { "properties": ["edit"] }
                    }
                },
                "workspace": {
                    "applyEdit": true,
                    "configuration": true,
                    "workspaceFolders": true,
                    "fileOperations": { "willRename": true, "didRename": true },
                    "didChangeConfiguration": { "dynamicRegistration": false },
                    "workspaceEdit": { "documentChanges": true, "resourceOperations": ["create", "rename", "delete"] },
                    "executeCommand": {},
                    "symbol": {}
                }
            }
        });
        client.request(Method::Initialize, "initialize", params);
        Ok(client)
    }

    fn send(&mut self, msg: &Value) {
        trace("->", msg.to_string().as_bytes());
        let _ = self.outbox.send(frame(msg));
    }

    fn request(&mut self, kind: Method, method: &str, params: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.pending.insert(id, kind);
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        if self.ready || kind == Method::Initialize {
            self.send(&msg);
        } else {
            self.queued.push(msg);
        }
        id
    }

    fn notify(&mut self, method: &str, params: Value) {
        let msg = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        if self.ready {
            self.send(&msg);
        } else {
            self.queued.push(msg);
        }
    }

    fn reply(&mut self, id: &Value, result: Value) {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "result": result });
        self.send(&msg);
    }

    /// The server can do it (`capabilities.<name>`, present and not false).
    pub fn can(&self, cap: &str) -> bool {
        let v = &self.caps[cap];
        !(v.is_null() || v == &Value::Bool(false))
    }

    pub fn exited(&self) -> bool {
        self.exited
    }

    pub fn has(&self, path: &Path) -> bool {
        self.docs.contains_key(path)
    }

    /// The text the server has of a document (positions of the answers count in it).
    pub fn synced(&self, path: &Path) -> Option<&Rope> {
        self.docs.get(path).map(|d| &d.rope)
    }

    pub fn did_open(&mut self, path: &Path, language: &str, rope: &Rope) {
        let s = Synced { rope: rope.clone(), version: 1 };
        self.notify("textDocument/didOpen", json!({ "textDocument": { "uri": uri(path), "languageId": language, "version": 1, "text": rope.to_string() } }));
        self.docs.insert(path.to_path_buf(), s);
        self.pull(path);
    }

    /// The edits of the editor, in the order they were made.
    pub fn did_change(&mut self, path: &Path, changes: &[Change]) {
        let utf8 = self.utf8;
        // Before the answer to `initialize` the kind is not known: the whole text is always valid.
        let incremental = self.ready && match &self.caps["textDocumentSync"] {
            Value::Number(n) => n.as_u64() == Some(2),
            Value::Object(o) => o.get("change").and_then(Value::as_u64) == Some(2),
            _ => false,
        };
        let Some(d) = self.docs.get_mut(path) else { return };
        let mut content = Vec::new();
        for c in changes {
            let removed = c.removed.chars().count();
            let a = c.start.min(d.rope.len_chars());
            let b = (a + removed).min(d.rope.len_chars());
            if incremental {
                let start = position(&d.rope, a, utf8);
                let end = position(&d.rope, b, utf8);
                content.push(json!({ "range": { "start": { "line": start.0, "character": start.1 }, "end": { "line": end.0, "character": end.1 } }, "text": c.inserted }));
            }
            if b > a {
                d.rope.remove(a..b);
            }
            if !c.inserted.is_empty() {
                d.rope.insert(a, &c.inserted);
            }
        }
        if !incremental {
            content = vec![json!({ "text": d.rope.to_string() })];
        }
        if content.is_empty() {
            return;
        }
        d.version += 1;
        let v = d.version;
        self.notify("textDocument/didChange", json!({ "textDocument": { "uri": uri(path), "version": v }, "contentChanges": content }));
        self.pull(path);
    }

    /// Asks the problems of the file, if the server gives them only when asked (the
    /// TypeScript 7 one, for example): one request at a time per file; a change meanwhile
    /// asks again when the answer comes.
    fn pull(&mut self, path: &Path) {
        // Before `initialize` answers the server is not known: asked when it does.
        if self.ready && self.caps.get("diagnosticProvider").is_none_or(Value::is_null) {
            return;
        }
        if self.pulls.values().any(|p| p == path) {
            self.pull_again.insert(path.to_path_buf());
            return;
        }
        let id = self.request(Method::PullDiagnostics, "textDocument/diagnostic", json!({ "textDocument": { "uri": uri(path) } }));
        self.pulls.insert(id, path.to_path_buf());
    }

    /// The problems of a file: the sent ones and the asked ones.
    fn diagnostics_of(&self, path: PathBuf) -> Event {
        let mut items = self.pushed.get(&path).cloned().unwrap_or_default();
        items.extend(self.pulled.get(&path).into_iter().flatten().cloned());
        Event::Diagnostics { path, items }
    }

    fn pull_done(&mut self, id: u64) -> Option<PathBuf> {
        let path = self.pulls.remove(&id)?;
        if self.pull_again.remove(&path) && self.docs.contains_key(&path) {
            self.pull(&path);
        }
        Some(path)
    }

    /// The document now has `rope` (a reload): sent whole.
    pub fn replace(&mut self, path: &Path, rope: &Rope) {
        let Some(d) = self.docs.get_mut(path) else { return };
        d.rope = rope.clone();
        d.version += 1;
        let v = d.version;
        self.notify("textDocument/didChange", json!({ "textDocument": { "uri": uri(path), "version": v }, "contentChanges": [{ "text": rope.to_string() }] }));
        self.pull(&path.to_path_buf());
    }

    pub fn did_save(&mut self, path: &Path) {
        if self.docs.contains_key(path) {
            self.notify("textDocument/didSave", json!({ "textDocument": { "uri": uri(path) } }));
        }
    }

    /// Files that changed on the disk and are not open here (the build files, new files):
    /// 1 created, 2 changed, 3 deleted.
    pub fn files_changed(&mut self, changes: &[(PathBuf, u8)]) {
        let list: Vec<Value> = changes.iter().filter(|(p, _)| !self.docs.contains_key(p)).map(|(p, t)| json!({ "uri": uri(p), "type": t })).collect();
        if !list.is_empty() {
            self.notify("workspace/didChangeWatchedFiles", json!({ "changes": list }));
        }
    }

    pub fn did_close(&mut self, path: &Path) {
        if self.docs.remove(path).is_some() {
            self.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri(path) } }));
        }
    }

    fn at(&self, path: &Path, ch: usize) -> Value {
        let p = self.docs.get(path).map(|d| position(&d.rope, ch, self.utf8)).unwrap_or((0, 0));
        json!({ "textDocument": { "uri": uri(path) }, "position": { "line": p.0, "character": p.1 } })
    }

    pub fn completion(&mut self, path: &Path, ch: usize, trigger: Option<char>) -> u64 {
        let mut p = self.at(path, ch);
        p["context"] = match trigger {
            Some(c) => json!({ "triggerKind": 2, "triggerCharacter": c.to_string() }),
            None => json!({ "triggerKind": 1 }),
        };
        self.request(Method::Completion, "textDocument/completion", p)
    }

    /// The characters that open the completion list by themselves (`.` in Java).
    pub fn completion_triggers(&self) -> Vec<char> {
        self.caps["completionProvider"]["triggerCharacters"].as_array().map(|a| a.iter().filter_map(|c| c.as_str()?.chars().next()).collect()).unwrap_or_default()
    }

    pub fn signature_triggers(&self) -> Vec<char> {
        let p = &self.caps["signatureHelpProvider"];
        let mut v: Vec<char> = p["triggerCharacters"].as_array().map(|a| a.iter().filter_map(|c| c.as_str()?.chars().next()).collect()).unwrap_or_default();
        v.extend(p["retriggerCharacters"].as_array().map(|a| a.iter().filter_map(|c| c.as_str()?.chars().next()).collect::<Vec<_>>()).unwrap_or_default());
        v
    }

    pub fn resolve(&mut self, item: &Value) -> Option<u64> {
        let resolvable = self.caps["completionProvider"]["resolveProvider"].as_bool().unwrap_or(false);
        resolvable.then(|| self.request(Method::Resolve, "completionItem/resolve", item.clone()))
    }

    pub fn hover(&mut self, path: &Path, ch: usize) -> u64 {
        let p = self.at(path, ch);
        self.request(Method::Hover, "textDocument/hover", p)
    }

    /// `textDocument/definition`, `typeDefinition`, `implementation` or `references`.
    pub fn locations(&mut self, method: &str, path: &Path, ch: usize) -> u64 {
        let mut p = self.at(path, ch);
        if method == "textDocument/references" {
            p["context"] = json!({ "includeDeclaration": true });
        }
        self.request(Method::Definition, method, p)
    }

    pub fn signature_help(&mut self, path: &Path, ch: usize) -> u64 {
        let p = self.at(path, ch);
        self.request(Method::Signature, "textDocument/signatureHelp", p)
    }

    /// Code actions for the range (with the diagnostics there). `only`: a kind such as
    /// `source.organizeImports`.
    pub fn code_actions(&mut self, path: &Path, from: usize, to: usize, diags: &[Diagnostic], only: Option<&str>) -> u64 {
        let (a, b) = self.docs.get(path).map(|d| (position(&d.rope, from, self.utf8), position(&d.rope, to, self.utf8))).unwrap_or(((0, 0), (0, 0)));
        let mut context = json!({ "diagnostics": diags.iter().map(|d| d.raw.clone()).collect::<Vec<_>>(), "triggerKind": 1 });
        if let Some(k) = only {
            context["only"] = json!([k]);
        }
        let params = json!({ "textDocument": { "uri": uri(path) }, "range": { "start": { "line": a.0, "character": a.1 }, "end": { "line": b.0, "character": b.1 } }, "context": context });
        self.request(Method::Actions, "textDocument/codeAction", params)
    }

    pub fn resolve_action(&mut self, raw: &Value) -> u64 {
        self.request(Method::ResolveAction, "codeAction/resolve", raw.clone())
    }

    pub fn can_resolve_actions(&self) -> bool {
        self.caps["codeActionProvider"]["resolveProvider"].as_bool().unwrap_or(false)
    }

    pub fn document_color(&mut self, path: &Path) -> u64 {
        self.request(Method::Colors, "textDocument/documentColor", json!({ "textDocument": { "uri": uri(path) } }))
    }

    pub fn color_presentation(&mut self, path: &Path, start: Pos, end: Pos, c: [f32; 4]) -> u64 {
        let params = json!({ "textDocument": { "uri": uri(path) }, "color": { "red": c[0], "green": c[1], "blue": c[2], "alpha": c[3] }, "range": { "start": { "line": start.0, "character": start.1 }, "end": { "line": end.0, "character": end.1 } } });
        self.request(Method::ColorPresentation, "textDocument/colorPresentation", params)
    }

    /// A request of the tsserver for the Vue server (`typescript.tsserverRequest`).
    pub fn tsserver_request(&mut self, command: &str, args: Value) -> u64 {
        self.request(Method::Forward, "workspace/executeCommand", json!({ "command": "typescript.tsserverRequest", "arguments": [command, args, { "isAsync": true, "lowPriority": true }] }))
    }

    /// A notification to the server (the `tsserver/response` of the Vue).
    pub fn send_notification(&mut self, method: &str, params: Value) {
        self.notify(method, params);
    }

    pub fn execute_command(&mut self, command: &Value) {
        let params = json!({ "command": command["command"], "arguments": command.get("arguments").cloned().unwrap_or(json!([])) });
        self.request(Method::Other, "workspace/executeCommand", params);
    }

    /// A request of the server's own (`java/checkToStringStatus`…); the answer comes as
    /// `Event::CommandResult`.
    pub fn raw_request(&mut self, method: &str, params: Value) -> u64 {
        self.request(Method::Command, method, params)
    }

    /// A command of the server whose answer is wanted (`Event::CommandResult`).
    pub fn command(&mut self, command: &str, arguments: Value) -> u64 {
        self.request(Method::Command, "workspace/executeCommand", json!({ "command": command, "arguments": arguments }))
    }

    /// Formats only the lines `from..=to` (the code an action generated).
    pub fn range_formatting(&mut self, path: &Path, from: u32, to: u32, tab_size: usize, spaces: bool) -> u64 {
        let params = json!({ "textDocument": { "uri": uri(path) }, "range": { "start": { "line": from, "character": 0 }, "end": { "line": to + 1, "character": 0 } }, "options": { "tabSize": tab_size, "insertSpaces": spaces, "trimTrailingWhitespace": true } });
        self.request(Method::Format, "textDocument/rangeFormatting", params)
    }

    pub fn formatting(&mut self, path: &Path, tab_size: usize, spaces: bool) -> u64 {
        let params = json!({ "textDocument": { "uri": uri(path) }, "options": { "tabSize": tab_size, "insertSpaces": spaces, "trimTrailingWhitespace": true, "insertFinalNewline": true } });
        self.request(Method::Format, "textDocument/formatting", params)
    }

    /// Formats a part of the file (`textDocument/rangeFormatting`), from and to char positions.
    pub fn range_formatting_chars(&mut self, path: &Path, from: usize, to: usize, tab_size: usize, spaces: bool) -> u64 {
        let (a, b) = self.docs.get(path).map(|d| (position(&d.rope, from, self.utf8), position(&d.rope, to, self.utf8))).unwrap_or(((0, 0), (0, 0)));
        let params = json!({ "textDocument": { "uri": uri(path) }, "range": { "start": { "line": a.0, "character": a.1 }, "end": { "line": b.0, "character": b.1 } }, "options": { "tabSize": tab_size, "insertSpaces": spaces } });
        self.request(Method::Format, "textDocument/rangeFormatting", params)
    }

    /// Files about to be renamed (moved): the edits the server wants for them (the imports of
    /// the others), as `Event::Edit`. None when it does not care.
    pub fn will_rename_files(&mut self, files: &[(PathBuf, PathBuf)]) -> Option<u64> {
        self.caps["workspace"]["fileOperations"].get("willRename")?;
        let list: Vec<Value> = files.iter().map(|(a, b)| json!({ "oldUri": uri(a), "newUri": uri(b) })).collect();
        Some(self.request(Method::Rename, "workspace/willRenameFiles", json!({ "files": list })))
    }

    pub fn did_rename_files(&mut self, files: &[(PathBuf, PathBuf)]) {
        if self.caps["workspace"]["fileOperations"].get("didRename").is_none() {
            return;
        }
        let list: Vec<Value> = files.iter().map(|(a, b)| json!({ "oldUri": uri(a), "newUri": uri(b) })).collect();
        self.notify("workspace/didRenameFiles", json!({ "files": list }));
    }

    pub fn rename(&mut self, path: &Path, ch: usize, new_name: &str) -> u64 {
        let mut p = self.at(path, ch);
        p["newName"] = json!(new_name);
        self.request(Method::Rename, "textDocument/rename", p)
    }

    /// The regions of a file that fold (`textDocument/foldingRange`).
    pub fn folding_ranges(&mut self, path: &Path) -> u64 {
        self.request(Method::Folding, "textDocument/foldingRange", json!({ "textDocument": { "uri": uri(path) } }))
    }

    /// The semantic tokens of a file (`textDocument/semanticTokens/full`).
    pub fn semantic_tokens(&mut self, path: &Path) -> u64 {
        self.request(Method::SemanticTokens, "textDocument/semanticTokens/full", json!({ "textDocument": { "uri": uri(path) } }))
    }

    /// The server gives the semantic tokens of a whole file, and the names of their types.
    pub fn semantic_legend(&self) -> Option<Vec<String>> {
        let p = &self.caps["semanticTokensProvider"];
        if p["full"].is_null() || p["full"] == Value::Bool(false) {
            return None;
        }
        Some(p["legend"]["tokenTypes"].as_array()?.iter().map(|t| t.as_str().unwrap_or("").to_string()).collect())
    }

    /// The code lenses of a file (`textDocument/codeLens`).
    pub fn code_lenses(&mut self, path: &Path) -> u64 {
        self.request(Method::Lenses, "textDocument/codeLens", json!({ "textDocument": { "uri": uri(path) } }))
    }

    /// The command of a lens that came without it (`codeLens/resolve`).
    pub fn resolve_lens(&mut self, raw: &Value) -> u64 {
        self.request(Method::ResolveLens, "codeLens/resolve", raw.clone())
    }

    /// The symbols of the project whose name matches (`workspace/symbol`).
    pub fn workspace_symbols(&mut self, query: &str) -> u64 {
        self.request(Method::Symbols, "workspace/symbol", json!({ "query": query }))
    }

    pub fn document_symbols(&mut self, path: &Path) -> u64 {
        self.request(Method::Symbols, "textDocument/documentSymbol", json!({ "textDocument": { "uri": uri(path) } }))
    }

    /// The text of a `jdt://` class (jdtls: `java/classFileContents`).
    pub fn class_file(&mut self, uri: &str) -> u64 {
        self.request(Method::ClassFile, "java/classFileContents", json!({ "uri": uri }))
    }

    /// The server resolves the lenses that come without their command.
    pub fn can_resolve_lens(&self) -> bool {
        self.caps["codeLensProvider"]["resolveProvider"].as_bool() == Some(true)
    }

    /// The server runs the command (`executeCommandProvider`).
    pub fn runs(&self, command: &str) -> bool {
        self.caps["executeCommandProvider"]["commands"].as_array().is_some_and(|a| a.iter().any(|c| c.as_str() == Some(command)))
    }

    /// The last lines the server wrote to its error output (its log).
    pub fn stderr_tail(&self, n: usize) -> Vec<String> {
        self.stderr.lock().map(|v| v.iter().rev().take(n).rev().cloned().collect()).unwrap_or_default()
    }

    /// Ends the server now (the window is closing: no time to wait).
    pub fn kill(&mut self) {
        self.shutdown();
        self.exited = true;
        let pid = self.child.id() as i32;
        std::thread::sleep(std::time::Duration::from_millis(150));
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        let _ = self.child.try_wait();
    }

    /// The configuration changed (sent whole, as `settings`).
    pub fn change_configuration(&mut self, settings: Value) {
        self.settings = settings.clone();
        self.notify("workspace/didChangeConfiguration", json!({ "settings": settings }));
    }

    /// The messages that arrived: answers, diagnostics, requests of the server (answered here).
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            if msg.is_null() {
                if !self.exited {
                    self.exited = true;
                    let _ = self.child.try_wait();
                    let tail = self.stderr.lock().map(|v| v.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" ")).unwrap_or_default();
                    out.push(Event::Exited(tail));
                }
                continue;
            }
            let method = msg["method"].as_str().map(str::to_string);
            let id = msg.get("id").cloned();
            match (method, id) {
                // A request of the server.
                (Some(m), Some(id)) => self.server_request(&m, &id, &msg["params"], &mut out),
                // A notification.
                (Some(m), None) => self.notification(&m, &msg["params"], &mut out),
                // An answer.
                (None, Some(id)) => {
                    let Some(n) = id.as_u64() else { continue };
                    let Some(kind) = self.pending.remove(&n) else { continue };
                    if let Some(err) = msg.get("error") {
                        let mut text = err["message"].as_str().unwrap_or("").to_string();
                        // "Internal error." says nothing: the cause is in the data (the Java one).
                        let data = err["data"].as_str().unwrap_or("");
                        if data.contains("did not find original element") {
                            text = glove_config::tr!("o projeto ainda está sendo indexado; tente de novo em alguns segundos.").to_string();
                        } else if text == "Internal error." {
                            if let Some(cause) = data.lines().next().and_then(|l| l.rsplit("Exception: ").next()).filter(|c| !c.is_empty() && c.len() < 200) {
                                text = cause.to_string();
                            }
                        }
                        // Cancelled or stale requests are not news.
                        let code = err["code"].as_i64().unwrap_or(0);
                        if code != -32800 && code != -32801 && !text.is_empty() && kind != Method::Resolve && kind != Method::Forward {
                            out.push(Event::Message { text: format!("{}: {text}", self.name), error: true });
                        }
                        if kind == Method::Initialize {
                            out.push(Event::Exited(text));
                        }
                        if kind == Method::Forward {
                            out.push(Event::Forwarded { id: n, value: Value::Null });
                        }
                        if kind == Method::PullDiagnostics {
                            // Cancelled (the server asks to ask again): asked again.
                            if let Some(path) = self.pulls.remove(&n) {
                                if (code == -32802 || code == -32800 || self.pull_again.remove(&path)) && self.docs.contains_key(&path) {
                                    self.pull(&path);
                                }
                            }
                        }
                        continue;
                    }
                    self.answer(kind, n, &msg["result"], &mut out);
                }
                _ => {}
            }
        }
        out
    }

    fn answer(&mut self, kind: Method, id: u64, r: &Value, out: &mut Vec<Event>) {
        match kind {
            Method::Initialize => {
                self.caps = r["capabilities"].clone();
                self.utf8 = self.caps["positionEncoding"].as_str() == Some("utf-8");
                self.ready = true;
                self.send(&json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
                if !self.settings.is_null() {
                    let s = self.settings.clone();
                    self.send(&json!({ "jsonrpc": "2.0", "method": "workspace/didChangeConfiguration", "params": { "settings": s } }));
                }
                // Without the problems on request, the queued ones go away.
                if self.caps.get("diagnosticProvider").is_none_or(Value::is_null) {
                    let ids: Vec<u64> = self.pulls.drain().map(|(id, _)| id).collect();
                    self.queued.retain(|m| !m["id"].as_u64().is_some_and(|i| ids.contains(&i)));
                    for i in ids {
                        self.pending.remove(&i);
                    }
                    self.pull_again.clear();
                }
                for m in std::mem::take(&mut self.queued) {
                    self.send(&m);
                }
                out.push(Event::Ready);
            }
            Method::Completion => {
                let (list, incomplete) = match r {
                    Value::Array(a) => (a.clone(), false),
                    Value::Object(o) => (o.get("items").and_then(Value::as_array).cloned().unwrap_or_default(), o.get("isIncomplete").and_then(Value::as_bool).unwrap_or(false)),
                    _ => (Vec::new(), false),
                };
                out.push(Event::Completions { id, items: list.iter().filter_map(completion).collect(), incomplete });
            }
            Method::Resolve => {
                if let Some(item) = completion(r) {
                    out.push(Event::Resolved { id, item });
                }
            }
            Method::Hover => out.push(Event::Hover { id, text: markup_text(&r["contents"]) }),
            Method::Definition => out.push(Event::Locations { id, items: locations(r) }),
            Method::Signature => out.push(Event::Signature { id, sig: signature(r) }),
            Method::Actions => out.push(Event::Actions { id, items: r.as_array().map(|a| a.iter().filter_map(code_action).collect()).unwrap_or_default() }),
            Method::ResolveAction => {
                if let Some(a) = code_action(r) {
                    out.push(Event::ActionResolved { id, action: a });
                }
            }
            Method::Format => {
                let edits: Vec<TextEdit> = r.as_array().map(|a| a.iter().filter_map(text_edit).collect()).unwrap_or_default();
                out.push(Event::Edit { id, edit: WorkspaceEdit::of(PathBuf::new(), edits) });
            }
            Method::Rename => out.push(Event::Edit { id, edit: parse_workspace_edit(r) }),
            Method::Symbols => {
                let mut v = Vec::new();
                symbols(r, 0, &mut v);
                out.push(Event::Symbols { id, items: v });
            }
            Method::ClassFile => out.push(Event::ClassFile { id, text: r.as_str().unwrap_or("").to_string() }),
            Method::Command => out.push(Event::CommandResult { id, value: r.clone() }),
            Method::Forward => out.push(Event::Forwarded { id, value: r.clone() }),
            Method::Colors => {
                let items = r
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| {
                        let (a, b) = range_of(&c["range"]);
                        let k = &c["color"];
                        let f = |n: &str| k[n].as_f64().unwrap_or(0.0) as f32;
                        Some((a, b, [f("red"), f("green"), f("blue"), f("alpha")]))
                    })
                    .collect();
                out.push(Event::Colors { id, items });
            }
            Method::ColorPresentation => {
                let items = r.as_array().into_iter().flatten().filter_map(|p| Some((p["label"].as_str()?.to_string(), text_edit(&p["textEdit"])))).collect();
                out.push(Event::ColorPresentations { id, items });
            }
            Method::Lenses => out.push(Event::Lenses { id, items: r.as_array().map(|a| a.iter().map(lens_of).collect()).unwrap_or_default() }),
            Method::ResolveLens => out.push(Event::LensResolved { id, lens: lens_of(r) }),
            Method::PullDiagnostics => {
                let Some(path) = self.pull_done(id) else { return };
                // "unchanged": the ones given before stay.
                if r["kind"].as_str() == Some("full") || r["items"].is_array() {
                    let items = r["items"].as_array().map(|a| a.iter().map(diagnostic_of).collect()).unwrap_or_default();
                    self.pulled.insert(path.clone(), items);
                    out.push(self.diagnostics_of(path));
                }
            }
            Method::Folding => out.push(Event::Folds { id, ranges: r.as_array().map(|a| a.iter().filter_map(|f| Some((f["startLine"].as_u64()? as usize, f["endLine"].as_u64()? as usize))).collect()).unwrap_or_default() }),
            Method::SemanticTokens => out.push(Event::SemanticTokens { id, data: r["data"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0) as u32).collect()).unwrap_or_default() }),
            Method::Other => {}
        }
    }

    fn notification(&mut self, m: &str, p: &Value, out: &mut Vec<Event>) {
        match m {
            // The Vue server (3.x) does the TypeScript of a .vue through the tsserver.
            "tsserver/request" => {
                let a = if p[0].is_array() { &p[0] } else { p };
                if let Some(command) = a[1].as_str() {
                    out.push(Event::TsRequest { id: a[0].clone(), command: command.to_string(), args: a[2].clone() });
                }
            }
            "textDocument/publishDiagnostics" => {
                let Some(path) = p["uri"].as_str().and_then(path_of) else { return };
                let items = p["diagnostics"].as_array().map(|a| a.iter().map(diagnostic_of).collect()).unwrap_or_default();
                self.pushed.insert(path.clone(), items);
                out.push(self.diagnostics_of(path));
            }
            "window/showMessage" => {
                let t = p["type"].as_u64().unwrap_or(3);
                if t <= 2 {
                    out.push(Event::Message { text: format!("{}: {}", self.name, p["message"].as_str().unwrap_or("")), error: t == 1 });
                }
            }
            "$/progress" => {
                let token = match &p["token"] {
                    Value::String(s) => s.clone(),
                    v => v.to_string(),
                };
                let v = &p["value"];
                match v["kind"].as_str() {
                    Some("end") => out.push(Event::Progress { token, text: None }),
                    _ => {
                        let mut text = v["title"].as_str().map(str::to_string).unwrap_or_default();
                        if let Some(msg) = v["message"].as_str() {
                            if !text.is_empty() {
                                text.push_str(": ");
                            }
                            text.push_str(msg);
                        }
                        if let Some(pc) = v["percentage"].as_u64() {
                            text.push_str(&format!(" ({pc}%)"));
                        }
                        out.push(Event::Progress { token, text: Some(text) });
                    }
                }
            }
            // jdtls: the state of the language server (Starting, Started, ServiceReady…).
            "language/status" => {
                let msg = p["message"].as_str().unwrap_or("").to_string();
                let done = matches!(p["type"].as_str(), Some("Started") | Some("ServiceReady"));
                out.push(Event::Progress { token: "language/status".into(), text: if done { None } else { Some(msg) } });
            }
            _ => {}
        }
    }

    fn server_request(&mut self, m: &str, id: &Value, p: &Value, out: &mut Vec<Event>) {
        match m {
            "workspace/configuration" => {
                let items = p["items"].as_array().cloned().unwrap_or_default();
                let res: Vec<Value> = items.iter().map(|it| config_section(&self.settings, it["section"].as_str())).collect();
                self.reply(id, Value::Array(res));
            }
            "workspace/applyEdit" => {
                out.push(Event::Edit { id: 0, edit: parse_workspace_edit(&p["edit"]) });
                self.reply(id, json!({ "applied": true }));
            }
            "workspace/workspaceFolders" => {
                self.reply(id, Value::Null);
            }
            "window/showMessageRequest" => {
                if let Some(msg) = p["message"].as_str() {
                    out.push(Event::Message { text: format!("{}: {msg}", self.name), error: false });
                }
                self.reply(id, Value::Null);
            }
            // ESLint asks before running the library of the project: approved (4).
            "eslint/confirmESLintExecution" => self.reply(id, json!(4)),
            "eslint/openDoc" => self.reply(id, json!({})),
            // window/workDoneProgress/create, client/registerCapability and the others.
            _ => self.reply(id, Value::Null),
        }
    }

    pub fn shutdown(&mut self) {
        if self.exited {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": "shutdown", "params": null }));
        self.send(&json!({ "jsonrpc": "2.0", "method": "exit", "params": null }));
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if self.exited {
            let _ = self.child.try_wait();
            return;
        }
        self.shutdown();
        let pid = self.child.id();
        // A little time to exit by itself, then the end.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            unsafe {
                libc::kill(pid as i32, libc::SIGTERM);
            }
        });
        let _ = self.child.try_wait();
    }
}

fn write_messages(mut stdin: ChildStdin, messages: mpsc::Receiver<Vec<u8>>, trace: Option<std::sync::Arc<std::sync::Mutex<std::fs::File>>>) {
    for msg in messages {
        if let Some(t) = &trace {
            if let Some(body) = msg.windows(4).position(|w| w == b"\r\n\r\n") {
                let _ = writeln!(t.lock().unwrap(), "-> {}", String::from_utf8_lossy(&msg[body + 4..]));
            }
        }
        if stdin.write_all(&msg).and_then(|_| stdin.flush()).is_err() {
            break;
        }
    }
}

/// The part of the settings a `workspace/configuration` item asks for ("java.format" →
/// settings.java.format).
pub fn config_section(settings: &Value, section: Option<&str>) -> Value {
    let Some(s) = section.filter(|s| !s.is_empty()) else { return settings.clone() };
    let mut v = settings;
    for part in s.split('.') {
        v = &v[part];
    }
    v.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_in_utf8_and_utf16() {
        let r = Rope::from_str("ação 😀x\nb");
        // "😀" is 2 UTF-16 units and 4 bytes.
        assert_eq!(position(&r, 6, false), (0, 7));
        assert_eq!(position(&r, 6, true), (0, 11));
        assert_eq!(char_at(&r, (0, 7), false), 6);
        assert_eq!(char_at(&r, (0, 11), true), 6);
        assert_eq!(char_at(&r, (0, 99), false), 7);
        assert_eq!(char_at(&r, (1, 0), false), 8);
        assert_eq!(char_at(&r, (5, 0), false), r.len_chars());
    }

    #[test]
    fn edits_reduced_to_what_changes() {
        let old = "nome = \"Glove\";\n        System.out.println(nome";
        let new = "texto = \"Glove\";\n        System.out.println(texto";
        let r = refine(old, new);
        let mut text = old.to_string();
        let mut chars: Vec<char> = text.chars().collect();
        for (a, b, t) in r.iter().rev() {
            chars.splice(*a..*b, t.chars());
        }
        text = chars.into_iter().collect();
        assert_eq!(text, new);
        // Two places, each one small (the first inside "nome").
        assert!(r.len() >= 2 && r[0].1 <= 4, "{r:?}");
        assert_eq!(refine("abc", "abc"), vec![]);
        assert_eq!(refine("ab", "aXb"), vec![(1, 1, "X".to_string())]);
    }

    #[test]
    fn uris() {
        let p = Path::new("/home/ana/Área de trabalho/Main.java");
        let u = uri(p);
        assert_eq!(u, "file:///home/ana/%C3%81rea%20de%20trabalho/Main.java");
        assert_eq!(path_of(&u).unwrap(), p);
        assert!(path_of("jdt://contents/x").is_none());
    }

    #[test]
    fn snippets() {
        assert_eq!(expand_snippet("println(${1:x});$0"), ("println(x);".into(), Some((8, 1))));
        assert_eq!(expand_snippet("for (${1:int} ${2:i} = 0; $2 < ${3:n}; $2++) {\n\t$0\n}").0, "for (int i = 0; i < n; i++) {\n\t\n}");
        assert_eq!(expand_snippet("a\\$b"), ("a$b".into(), None));
        assert_eq!(expand_snippet("${1|public,private|} x"), ("public x".into(), Some((0, 6))));
    }

    #[test]
    fn a_completion_with_its_import() {
        let v = json!({
            "label": "List<E> - java.util",
            "kind": 8,
            "insertTextFormat": 2,
            "textEdit": { "range": { "start": { "line": 3, "character": 8 }, "end": { "line": 3, "character": 10 } }, "newText": "List" },
            "additionalTextEdits": [{ "range": { "start": { "line": 1, "character": 0 }, "end": { "line": 1, "character": 0 } }, "newText": "import java.util.List;\n" }],
            "sortText": "0001"
        });
        let c = completion(&v).unwrap();
        assert_eq!(c.insert, "List");
        assert_eq!(c.range, Some(((3, 8), (3, 10))));
        assert_eq!(c.extra.len(), 1);
        assert_eq!(c.extra[0].text, "import java.util.List;\n");
    }

    #[test]
    fn workspace_edits() {
        let v = json!({ "documentChanges": [{ "textDocument": { "uri": "file:///a/B.java", "version": 3 }, "edits": [{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } }, "newText": "x" }] }] });
        let e = parse_workspace_edit(&v);
        assert_eq!(e.files[0].0, PathBuf::from("/a/B.java"));
        assert_eq!(e.files[0].1[0].text, "x");
        // A class renamed: the edits go to the file as it is, the rename after them (an edit of the
        // new name is one of the old file).
        let r = |a: u32| json!({ "range": { "start": { "line": a, "character": 0 }, "end": { "line": a, "character": 1 } }, "newText": "y" });
        let v = json!({ "documentChanges": [
            { "textDocument": { "uri": "file:///a/B.java" }, "edits": [r(1)] },
            { "kind": "rename", "oldUri": "file:///a/B.java", "newUri": "file:///a/C.java" },
            { "textDocument": { "uri": "file:///a/C.java" }, "edits": [r(2)] }
        ] });
        let e = parse_workspace_edit(&v);
        assert_eq!(e.files.len(), 1);
        assert_eq!(e.files[0].1.len(), 2);
        assert_eq!(e.renames, vec![(PathBuf::from("/a/B.java"), PathBuf::from("/a/C.java"))]);
        assert_eq!(config_section(&json!({ "java": { "format": { "enabled": true } } }), Some("java.format")), json!({ "enabled": true }));
    }

    /// A fake server (a shell script) answers `initialize` and `completion`: the client
    /// follows the protocol and the incremental changes are right.
    #[test]
    fn talks_to_a_server() {
        let dir = std::env::temp_dir().join(format!("glove-code-lsp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("fake.py");
        std::fs::write(
            &script,
            r#"import sys, json
def read():
    n = 0
    while True:
        l = sys.stdin.buffer.readline()
        if not l: sys.exit(0)
        l = l.strip()
        if not l: break
        if l.lower().startswith(b"content-length:"): n = int(l.split(b":")[1])
    return json.loads(sys.stdin.buffer.read(n))
def send(m):
    b = json.dumps(m).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); sys.stdout.buffer.flush()
text = ""
while True:
    m = read()
    meth = m.get("method")
    if meth == "initialize":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"capabilities": {"textDocumentSync": 2, "positionEncoding": "utf-16", "completionProvider": {"triggerCharacters": ["."]}}}})
    elif meth == "textDocument/didOpen":
        text = m["params"]["textDocument"]["text"]
    elif meth == "textDocument/didChange":
        for c in m["params"]["contentChanges"]:
            if "range" not in c:
                text = c["text"]; continue
            r = c["range"]; lines = text.split("\n")
            def off(p): return sum(len(x) + 1 for x in lines[:p["line"]]) + p["character"]
            a, b = off(r["start"]), off(r["end"])
            text = text[:a] + c["text"] + text[b:]
        send({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": m["params"]["textDocument"]["uri"], "diagnostics": [{"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}}, "severity": 1, "message": text}]}})
    elif meth == "textDocument/completion":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"isIncomplete": False, "items": [{"label": "length"}]}})
    elif meth == "workspace/executeCommand" or meth == "shutdown":
        send({"jsonrpc": "2.0", "id": m["id"], "result": None})
"#,
        )
        .unwrap();
        let w = super::super::colorizer::Waker::new().unwrap();
        let mut c = Client::start(Path::new("python3"), &[script.to_string_lossy().into_owned()], &dir, &[], Value::Null, Value::Null, w.handle()).unwrap();
        let path = dir.join("A.java");
        let rope = Rope::from_str("ab\ncd");
        c.did_open(&path, "java", &rope);
        // "ab\ncd" → "aXb\ncd" → "aXb\nc"
        c.did_change(&path, &[Change { start: 1, removed: String::new(), inserted: "X".into() }, Change { start: 5, removed: "d".into(), inserted: String::new() }]);
        let id = c.completion(&path, 1, Some('.'));
        let mut got_diag = None;
        let mut got_items = None;
        let start = std::time::Instant::now();
        while (got_diag.is_none() || got_items.is_none()) && start.elapsed().as_secs() < 10 {
            for e in c.poll() {
                match e {
                    Event::Diagnostics { items, .. } => got_diag = Some(items[0].message.clone()),
                    Event::Completions { id: i, items, .. } if i == id => got_items = Some(items),
                    _ => {}
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(got_diag.as_deref(), Some("aXb\nc"));
        assert_eq!(got_items.unwrap()[0].label, "length");
        assert_eq!(c.synced(&path).unwrap().to_string(), "aXb\nc");
        assert_eq!(c.completion_triggers(), vec!['.']);
        // Now with the server ready: a range.
        c.did_change(&path, &[Change { start: 0, removed: "a".into(), inserted: "ZZ".into() }, Change { start: 4, removed: "\n".into(), inserted: "\n\n".into() }]);
        let mut last = String::new();
        let start = std::time::Instant::now();
        while last != "ZZXb\n\nc" && start.elapsed().as_secs() < 10 {
            for e in c.poll() {
                if let Event::Diagnostics { items, .. } = e {
                    last = items[0].message.clone();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(last, "ZZXb\n\nc");
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A server that gives the problems only when asked (as the TypeScript 7), and sends
    /// others too: the client asks after each change and gives the two together.
    #[test]
    fn asks_the_problems_of_a_server_that_does_not_send_them() {
        let dir = std::env::temp_dir().join(format!("glove-code-pull-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("fake.py");
        std::fs::write(
            &script,
            r#"import sys, json
def read():
    n = 0
    while True:
        l = sys.stdin.buffer.readline()
        if not l: sys.exit(0)
        l = l.strip()
        if not l: break
        if l.lower().startswith(b"content-length:"): n = int(l.split(b":")[1])
    return json.loads(sys.stdin.buffer.read(n))
def send(m):
    b = json.dumps(m).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); sys.stdout.buffer.flush()
def diag(msg): return {"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}}, "severity": 1, "message": msg}
text = ""
while True:
    m = read()
    meth = m.get("method")
    if meth == "initialize":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"capabilities": {"textDocumentSync": 1, "diagnosticProvider": {"interFileDependencies": False, "workspaceDiagnostics": False}}}})
    elif meth == "textDocument/didOpen":
        text = m["params"]["textDocument"]["text"]
        send({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": m["params"]["textDocument"]["uri"], "diagnostics": [diag("enviado")]}})
    elif meth == "textDocument/didChange":
        text = m["params"]["contentChanges"][-1]["text"]
    elif meth == "textDocument/diagnostic":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"kind": "full", "items": [diag("pedido: " + text)]}})
    elif meth == "shutdown":
        send({"jsonrpc": "2.0", "id": m["id"], "result": None})
"#,
        )
        .unwrap();
        let w = super::super::colorizer::Waker::new().unwrap();
        let mut c = Client::start(Path::new("python3"), &[script.to_string_lossy().into_owned()], &dir, &[], Value::Null, Value::Null, w.handle()).unwrap();
        let path = dir.join("a.ts");
        c.did_open(&path, "typescript", &Rope::from_str("um"));
        let wait = |c: &mut Client, want: &[&str]| {
            let mut last = Vec::new();
            let start = std::time::Instant::now();
            while last != want && start.elapsed().as_secs() < 10 {
                for e in c.poll() {
                    if let Event::Diagnostics { items, .. } = e {
                        last = items.iter().map(|d| d.message.clone()).collect::<Vec<_>>();
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            last
        };
        assert_eq!(wait(&mut c, &["enviado", "pedido: um"]), vec!["enviado", "pedido: um"]);
        c.did_change(&path, &[Change { start: 2, removed: String::new(), inserted: " dois".into() }]);
        assert_eq!(wait(&mut c, &["enviado", "pedido: um dois"]), vec!["enviado", "pedido: um dois"]);
        drop(c);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod rename_files_tests {
    use super::*;

    #[test]
    fn the_edit_of_a_renamed_file_goes_where_it_says() {
        let v: Value = serde_json::from_str(r#"{"documentChanges":[{"textDocument":{"uri":"file:///tmp/x/use.ts","version":null},"edits":[{"range":{"start":{"line":0,"character":19},"end":{"line":0,"character":26}},"newText":"./helpers"}]}]}"#).unwrap();
        let e = parse_workspace_edit(&v);
        let rope = Rope::from_str("import { z } from './extra'\nexport const w = z()\n");
        let ch = to_fine_edits(&rope, &e.files[0].1, false);
        let mut r = rope.clone();
        for (a, b, t) in ch.into_iter().rev() {
            r.remove(a..b);
            r.insert(a, &t);
        }
        assert_eq!(r.to_string(), "import { z } from './helpers'\nexport const w = z()\n");
    }
}
