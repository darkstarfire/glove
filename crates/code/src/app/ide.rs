//! What makes the editor an IDE: the language servers (LSP) of each project and what they
//! give as you type: the completion list (with the `import` the item needs), the errors
//! underlined, the signature of the call, the hover, going to the definition (F12 and
//! Ctrl+click), the references (Shift+F12), the quick fixes (Ctrl+.), organizing the imports
//! (Shift+Alt+O), formatting (Ctrl+Shift+I) and renaming (F2).
//!
//! The servers start by themselves when a file of their language opens; the ones Glove Code
//! can install (jdtls for Java, the npm ones) are offered in the status bar.

use glove_config::tr;
use super::*;
use crate::core::lsp::{self, CodeAction, Completion, Diagnostic, Event, Location, Severity, Signature, WorkspaceEdit};
use crate::core::java;
use crate::core::servers::{self, Spec};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

/// The most items of a completion list on screen.
const ROWS: usize = 10;
/// The rest of the mouse before the hover is asked.
const HOVER_WAIT: Duration = Duration::from_millis(500);

pub(super) struct Server {
    spec: &'static Spec,
    root: PathBuf,
    client: lsp::Client,
    /// Work going on (token → text).
    progress: Vec<(String, String)>,
    dead: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pending {
    Hover,
    /// The edits of the files renamed in the tree (the old and new paths are in `renames`).
    FileRename,
    /// The fix-all of ESLint before formatting on save.
    FixSave,
    Definition,
    References,
    Actions { auto: bool },
    ResolveAction,
    Format,
    /// Format, then save (`format_on_save`).
    FormatSave,
    Rename,
    /// The symbols for Go to Symbol (of the file or of the project).
    Symbols,
    Lenses,
    SemanticTokens,
    /// The fold regions of a version of the tab's text.
    Folds(u64),
    /// The lens of this index of the tab's list.
    ResolveLens(usize),
    Signature,
    ClassFile,
    Classpath,
    /// The libraries for the JAVA view.
    Libs,
    /// The list of the Generate window (`java/checkToStringStatus`…).
    GenCheck,
    /// The code the Generate window asked for.
    GenEdit,
    /// A hierarchy prepared (`tab` = 0) or the children of its node `tab - 1`.
    Hier,
    /// The destinations of a Move (`java/getMoveDestinations`, `java/searchSymbols`).
    MoveDest,
    /// The edit of a Move.
    MoveEdit,
    /// What Change Signature shows (`java/getChangeSignatureInfo`).
    SigInfo,
    /// The types with a name (`workspace/symbol`), for a class of a library.
    ClassSym,
}

pub(super) struct CompletionList {
    server: usize,
    tab: u64,
    /// Where the word being completed starts.
    start: usize,
    items: Vec<Completion>,
    shown: Vec<usize>,
    sel: usize,
    top: usize,
    req: u64,
    incomplete: bool,
    /// Asked to have its documentation: (request, item).
    resolving: Option<(u64, usize)>,
    resolved: Vec<bool>,
    /// The server of each item (`usize::MAX`: the Glove Code's own, snippets and words).
    origin: Vec<usize>,
    /// The answer of each server asked (the main one first, then the extra ones).
    parts: Vec<(usize, u64, Option<Vec<Completion>>, bool)>,
}

struct Accepting {
    server: usize,
    req: u64,
    tab: u64,
    start: usize,
    item: Completion,
    at: Instant,
}

pub(super) struct HoverBox {
    tab: u64,
    /// The word under the mouse.
    range: (usize, usize),
    at: (f32, f32),
    text: String,
    /// Asked from the keyboard (Ctrl+K Ctrl+I): the mouse does not close it, only Esc, a click,
    /// typing or moving the cursor.
    pinned: bool,
    /// The request whose answer fills it (a late answer of an older one is dropped).
    req: u64,
}

pub(super) struct ActionWait {
    tab: u64,
    left: usize,
    items: Vec<(usize, CodeAction)>,
    at: Instant,
}

pub(super) struct ActionList {
    /// The server of each action.
    servers: Vec<usize>,
    tab: u64,
    items: Vec<CodeAction>,
    sel: usize,
    top: usize,
}

pub(super) struct RenameBox {
    tab: u64,
    pos: usize,
    name: String,
    fresh: bool,
}

struct Installing {
    spec: &'static Spec,
    msg: Arc<Mutex<String>>,
    done: Receiver<Result<(), String>>,
}

#[derive(Clone, Copy)]
pub(super) struct Caret {
    xy: (f32, f32),
    lh: f32,
    cw: f32,
    r: Rect,
}

pub(super) struct ColorEdit {
    tab: u64,
    server: usize,
    start: lsp::Pos,
    end: lsp::Pos,
    alpha: f32,
    panel: glove_ui::ColorPanel,
    /// The color written last, and the presentation asked (one at a time).
    written: (u8, u8, u8),
    req: Option<u64>,
    /// How the file wrote it (`#`, `rgb`, `hsl`…): the presentation kept.
    prefix: String,
}

#[derive(Default)]
pub(super) struct Ide {
    servers: Vec<Server>,
    pub diags: HashMap<PathBuf, Vec<Diagnostic>>,
    /// The problems of each file by server (the main one and the extra ones): `diags` is
    /// all of them together.
    diag_parts: HashMap<PathBuf, std::collections::BTreeMap<usize, Vec<Diagnostic>>>,
    /// The fixes asked of the servers of the file: the answers wait for all of them.
    action_wait: Option<ActionWait>,
    pending: HashMap<(usize, u64), (Pending, u64)>,
    /// The requests of the Vue server sent to the tsserver: (tsserver, request) → (Vue server, its id).
    ts_forward: HashMap<(usize, u64), (usize, serde_json::Value)>,
    /// The Prettier of each project (by its library) and the format asked: (lib, id) → (tab, save).
    prettier: HashMap<PathBuf, crate::core::prettier::Prettier>,
    prettier_wait: HashMap<(PathBuf, u64), (u64, bool)>,
    renames: HashMap<(usize, u64), Vec<(PathBuf, PathBuf)>>,
    /// The colors of the tab shown (code-06): its id and version, what each server gave, and
    /// the requests going (server, id).
    colors: Option<(u64, u64, Vec<(usize, lsp::Pos, lsp::Pos, [f32; 4])>)>,
    colors_wait: Vec<(usize, u64)>,
    colors_changed: Option<(u64, u64, Instant)>,
    /// A color being chosen in the panel Cores.
    color_edit: Option<ColorEdit>,
    /// Where the swatches were drawn (reserved before the editor, that would take the click).
    pub color_rects: Vec<Rect>,
    pub(super) completion: Option<CompletionList>,
    accepting: Option<Accepting>,
    signature: Option<(u64, Signature)>,
    /// The line of the cursor when the signature was asked (it closes when the cursor leaves it).
    sig_line: usize,
    hover: Option<HoverBox>,
    /// (tab, position, since, mouse) while the mouse rests on a word.
    hover_wait: Option<(u64, usize, Instant, (f32, f32))>,
    actions: Option<ActionList>,
    rename: Option<RenameBox>,
    installing: Option<Installing>,
    /// The servers waiting to install, after the one installing.
    install_queue: Vec<&'static servers::Spec>,
    /// The servers installed by themselves in this session (tried once).
    pub(super) auto_tried: std::collections::HashSet<&'static str>,
    /// The snippets of each language, read once (saving a snippets file reads them again).
    pub snippets: HashMap<&'static str, Vec<crate::core::snippets::Snippet>>,
    caret: Option<Caret>,
    /// Where the popups were drawn in the last frame (the editor leaves the mouse there).
    pub reserved: Vec<Rect>,
    /// A `jdt://` location being opened: its title.
    class_title: HashMap<(usize, u64), (String, Location)>,
    /// A save waiting for the format (tab, since).
    format_save: Option<(u64, Instant)>,
    /// Whether the server of each kind is installed (asked once, again after an install).
    pub(super) installed: std::cell::RefCell<HashMap<&'static str, bool>>,
    /// A run waiting for the classpath: (main class, root of the build).
    run_info: HashMap<(usize, u64), (String, PathBuf)>,
    /// A command to run in a new terminal (folder, command line).
    pub run_queue: Option<(PathBuf, String)>,
    /// A run waiting for the runtime classpath of Maven: the class, the folder, the classpath and
    /// the module path of jdtls.
    pub run_wait: Option<(std::sync::mpsc::Receiver<Option<Vec<String>>>, String, PathBuf, Vec<String>, Vec<String>)>,
    pub gutter: RunGutter,
    /// Where the lamps of the problems were drawn (the editor leaves those clicks to them).
    pub lamps: Vec<Rect>,
    /// A Generate waiting for its list: (kind, the parameters of the code action).
    gen_ctx: HashMap<(usize, u64), (super::generate::Kind, serde_json::Value)>,
    /// A Generate window to open (the app opens it, with the Ui).
    pub gen_new: Option<super::generate::GenWin>,
    /// A Move window to open, and the one open (its destinations arrive there).
    pub move_new: Option<super::movewin::MoveWin>,
    /// A Change Signature window to open, and the parameters of the action asked.
    pub sig_new: Option<super::changesig::SigWin>,
    pub sig_ctx: HashMap<(usize, u64), serde_json::Value>,
    /// The class asked by `workspace/symbol` (`org.x.Y`).
    pub class_ctx: HashMap<(usize, u64), String>,
    /// A move waiting for the server to see a new package.
    pub move_later: Option<(Instant, super::movewin::MoveWin, serde_json::Value)>,
    /// A dialog window has news from a server (it draws again).
    pub redraw_dialogs: bool,
    /// Go to Symbol: what the server gave, what it is for ("doc:<tab>:<version>" or
    /// "ws:<query>"), the request out (server, id, key) and the server it came from.
    pub symbols: Vec<lsp::Symbol>,
    pub symbols_have: String,
    symbols_asked: Option<(usize, u64, String)>,
    pub symbols_server: usize,
    /// The code lenses of each tab: the version they are of, the lenses, and the version asked.
    pub lenses: HashMap<u64, LensSet>,
    /// The semantic tokens of each tab.
    pub sem: HashMap<u64, SemSet>,
    /// The version of each tab whose fold regions were asked.
    folds_asked: HashMap<u64, u64>,
    /// Where the lenses were drawn in the last frame (the editor leaves those clicks to them).
    pub lens_rects: Vec<Rect>,
    /// The kind of each hierarchy request.
    hier_kind: HashMap<(usize, u64), super::javaview::HierKind>,
}

/// The semantic colors of a tab: by line, the hash of the text of the line they were made for
/// (a line edited since keeps the syntax colors until the next answer) and the spans (chars;
/// None: the plain color, for a name the syntax colored wrong).
#[derive(Default)]
pub(super) struct SemSet {
    asked: Option<u64>,
    pub lines: HashMap<usize, (u64, Vec<(usize, usize, Option<crate::core::highlight::Kind>)>)>,
}

pub(super) fn line_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// The kind of the syntax for a type of semantic token: None leaves the syntax's color,
/// Some(None) puts the plain one.
fn sem_kind(name: &str) -> Option<Option<crate::core::highlight::Kind>> {
    use crate::core::highlight::Kind;
    Some(match name {
        "type" | "class" | "enum" | "interface" | "struct" | "typeParameter" | "record" => Some(Kind::Type),
        "parameter" | "variable" | "recordComponent" => None,
        "property" => Some(Kind::Key),
        "enumMember" | "number" => Some(Kind::Number),
        "function" | "method" => Some(Kind::Function),
        "macro" | "decorator" | "annotation" | "annotationMember" => Some(Kind::Special),
        "keyword" | "modifier" => Some(Kind::Keyword),
        "comment" => Some(Kind::Comment),
        "string" => Some(Kind::String),
        _ => return None,
    })
}

#[derive(Default)]
pub(super) struct LensSet {
    pub items: Vec<lsp::Lens>,
    pub server: usize,
    asked: Option<u64>,
    resolving: std::collections::HashSet<usize>,
}

/// The titles the servers give in English, in the language of the Glove ("3 references").
fn lens_title(t: &str) -> String {
    let t = t.trim_start_matches(|c: char| !c.is_alphanumeric()).trim();
    if let Some((n, what)) = t.split_once(' ') {
        if let Ok(n) = n.parse::<usize>() {
            return match (what, n) {
                ("reference" | "references", 1) => tr!("1 referência").to_string(),
                ("reference" | "references", _) => tr!("{} referências", n).to_string(),
                ("implementation" | "implementations", 1) => tr!("1 implementação").to_string(),
                ("implementation" | "implementations", _) => tr!("{} implementações", n).to_string(),
                _ => t.to_string(),
            };
        }
    }
    match t {
        "Run" => tr!("Executar").to_string(),
        "Debug" => tr!("Depurar").to_string(),
        "Run Test" | "Run test" => tr!("Executar o Teste").to_string(),
        "Debug Test" | "Debug test" => tr!("Depurar o Teste").to_string(),
        "Run Tests" | "Run tests" => tr!("Executar os Testes").to_string(),
        _ => t.to_string(),
    }
}

/// A line of the Language Servers window.
pub(super) struct ServerRow {
    pub spec: &'static Spec,
    pub state: ServerState,
    /// The projects it runs for, what it is doing, and the last lines of its log.
    pub roots: Vec<String>,
    pub work: String,
    pub log: Vec<String>,
}

#[derive(PartialEq, Clone)]
pub(super) enum ServerState {
    Running,
    Installed,
    Missing,
    Installing(String),
    Queued,
    Died(String),
}

impl CodeApp {
    pub(super) fn server_rows(&self) -> Vec<ServerRow> {
        let mut rows = self.ide.server_rows();
        // The ones at work first, then the installed, then the rest.
        let rank = |s: &ServerState| match s {
            ServerState::Running => 0,
            ServerState::Installing(_) | ServerState::Queued => 1,
            ServerState::Died(_) => 2,
            ServerState::Installed => 3,
            ServerState::Missing => 4,
        };
        rows.sort_by_key(|r| rank(&r.state));
        rows
    }
}

impl Ide {
    /// The state of every server the Glove Code knows (its own and the extensions').
    pub(super) fn server_rows(&self) -> Vec<ServerRow> {
        servers::KNOWN
            .iter()
            .chain(servers::EXTRA)
            .chain(servers::extension_servers())
            .map(|spec| {
                let running: Vec<&Server> = self.servers.iter().filter(|s| s.spec.id == spec.id).collect();
                let alive: Vec<&&Server> = running.iter().filter(|s| s.dead.is_none()).collect();
                let state = if let Some(i) = self.installing.as_ref().filter(|i| i.spec.id == spec.id) {
                    ServerState::Installing(i.msg.lock().map(|m| m.clone()).unwrap_or_default())
                } else if self.install_queue.iter().any(|q| q.id == spec.id) {
                    ServerState::Queued
                } else if !alive.is_empty() {
                    ServerState::Running
                } else if let Some(d) = running.iter().filter_map(|s| s.dead.clone()).find(|d| !d.is_empty()) {
                    ServerState::Died(d)
                } else if self.installed(spec) {
                    ServerState::Installed
                } else {
                    ServerState::Missing
                };
                ServerRow {
                    spec,
                    state,
                    roots: alive.iter().map(|s| s.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect(),
                    work: alive.iter().flat_map(|s| s.progress.iter().map(|p| p.1.clone())).next().unwrap_or_default(),
                    log: running.last().map(|s| s.client.stderr_tail(4)).unwrap_or_default(),
                }
            })
            .collect()
    }

    fn installed(&self, spec: &'static Spec) -> bool {
        *self.installed.borrow_mut().entry(spec.id).or_insert_with(|| servers::installed(spec))
    }

    /// Something waits for time to pass (the hover, an answer that may not come).
    pub fn waiting(&self) -> bool {
        self.hover_wait.is_some() || self.accepting.is_some() || self.installing.is_some() || self.format_save.is_some() || self.move_later.is_some() || self.run_wait.is_some() || self.action_wait.is_some()
    }
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// A char of the word being completed: in HTML and CSS the `-` too (the classes, the
/// properties: `bg-red-500`, `font-size`).
fn word_char(c: char, lang: &str) -> bool {
    ident(c) || (c == '-' && matches!(lang, "html" | "css" | "scss" | "less" | "vue" | "svelte" | "astro"))
}

/// The language id LSP expects for a file.
fn lsp_language(path: &Path, lang: &Language) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some("tsx") => "typescriptreact".into(),
        Some("jsx") => "javascriptreact".into(),
        _ => lang.id.to_string(),
    }
}

/// The folder of the project of a file: the open folder when it is inside, else the nearest
/// folder with a build file or a Git repository, else its own folder.
fn project_root(open: Option<&Path>, file: &Path) -> PathBuf {
    if let Some(r) = open.filter(|r| file.starts_with(r)) {
        return r.to_path_buf();
    }
    const MARKS: &[&str] = &["pom.xml", "build.gradle", "build.gradle.kts", "settings.gradle", ".classpath", ".idea", "package.json", "Cargo.toml", "go.mod", "pyproject.toml", ".git"];
    let mut d = file.parent();
    while let Some(dir) = d {
        if MARKS.iter().any(|m| dir.join(m).exists()) {
            return dir.to_path_buf();
        }
        d = dir.parent();
    }
    file.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"))
}

/// Ranks the completion items for what was typed: the ones that start with it first (with
/// the same case before), then the ones that have its letters in order; the server's order
/// (`sortText`) breaks the ties.
pub(super) fn rank(items: &[Completion], prefix: &str) -> Vec<usize> {
    let p: Vec<char> = prefix.to_lowercase().chars().collect();
    let mut scored: Vec<(i32, usize)> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let f = if it.filter.is_empty() { &it.label } else { &it.filter };
        let score = if p.is_empty() {
            Some(0)
        } else if f == prefix {
            // A snippet with exactly the name typed comes before the keyword of the same name
            // (`def`, `for`): it writes the whole block.
            Some(if it.kind == 15 && it.snippet { 3600 } else { 3500 })
        } else if f.starts_with(prefix) {
            Some(3000)
        } else if f.to_lowercase().starts_with(&prefix.to_lowercase()) {
            Some(2000)
        } else {
            // Letters in order; a letter at the start of a word (camelCase, _) counts more.
            let fc: Vec<char> = f.chars().collect();
            let mut j = 0;
            let mut score = 1000;
            let mut prev_at = 0usize;
            for (k, c) in fc.iter().enumerate() {
                if j < p.len() && c.to_lowercase().next() == Some(p[j]) {
                    let hump = k == 0 || c.is_uppercase() || fc[k - 1] == '_';
                    score += if hump { 10 } else { 0 } - (k - prev_at) as i32;
                    prev_at = k;
                    j += 1;
                }
            }
            (j == p.len()).then_some(score)
        };
        if let Some(s) = score {
            scored.push((s - if it.deprecated { 500 } else { 0 }, i));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| items[a.1].sort.cmp(&items[b.1].sort)));
    scored.into_iter().map(|(_, i)| i).collect()
}

/// The lines of a documentation in Markdown: (text, is code).
pub(super) fn md_lines(text: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut code = false;
    for line in text.lines() {
        let t = line.trim_end();
        if t.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            out.push((t.replace('\t', "    "), true));
            continue;
        }
        if t.trim() == "---" || t.trim() == "* * *" {
            out.push((String::new(), false));
            continue;
        }
        // Links show their text; marks of emphasis and code go away; quotes lose their `>`.
        let mut s = String::new();
        let mut t = t;
        while let Some(rest) = t.trim_start().strip_prefix('>') {
            t = rest;
        }
        let chars: Vec<char> = t.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '[' {
                if let Some(close) = chars[i..].iter().position(|x| *x == ']') {
                    let close = i + close;
                    if chars.get(close + 1) == Some(&'(') {
                        if let Some(end) = chars[close..].iter().position(|x| *x == ')') {
                            s.extend(&chars[i + 1..close]);
                            i = close + end + 1;
                            continue;
                        }
                    }
                }
            }
            if c == '\\' && i + 1 < chars.len() && chars[i + 1].is_ascii_punctuation() {
                s.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '`' || (c == '*' && chars.get(i + 1) == Some(&'*')) {
                i += if c == '*' { 2 } else { 1 };
                continue;
            }
            s.push(c);
            i += 1;
        }
        let heading = s.starts_with('#');
        let s = s.trim_start_matches('#').trim_start().to_string();
        let s = s.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        // Single `*` or `_` around a word mark emphasis (a list item keeps its `* `).
        let item = s.starts_with("* ") || s.starts_with("- ") || s.starts_with("+ ") || s.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        let s = if item { format!("• {}", strip_emphasis(&s[2..])) } else { strip_emphasis(&s) };
        // A line that goes on the paragraph before (Markdown joins them).
        let joins = !item && !heading && !s.is_empty() && out.last().is_some_and(|p: &(String, bool)| !p.1 && !p.0.is_empty()) && !t.starts_with(' ');
        if joins {
            let last = out.last_mut().unwrap();
            last.0.push(' ');
            last.0.push_str(&s);
        } else {
            out.push((s, false));
        }
    }
    // No empty lines at the ends, nor two in a row.
    let mut clean: Vec<(String, bool)> = Vec::new();
    for l in out {
        if l.0.is_empty() && !l.1 && clean.last().is_none_or(|p: &(String, bool)| p.0.is_empty() && !p.1) {
            continue;
        }
        clean.push(l);
    }
    while clean.last().is_some_and(|l| l.0.is_empty()) {
        clean.pop();
    }
    clean
}

fn strip_emphasis(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '*' || c == '_' {
            let before = if i == 0 { ' ' } else { chars[i - 1] };
            let after = chars.get(i + 1).copied().unwrap_or(' ');
            let opens = !before.is_alphanumeric() && !after.is_whitespace();
            let closes = !before.is_whitespace() && !after.is_alphanumeric();
            if (opens || closes) && !(c == '_' && before.is_alphanumeric() && after.is_alphanumeric()) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Breaks a text in lines of at most `w` points.
pub(super) fn wrap(fonts: &Fonts, text: &str, px: f32, w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let try_ = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if fonts.measure(&try_, px, false) > w && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = try_;
        }
    }
    lines.push(cur);
    lines
}

fn severity_color(s: Severity, dark: bool) -> Color {
    match (s, dark) {
        (Severity::Error, true) => rgba(244, 90, 90, 255),
        (Severity::Error, false) => rgba(220, 40, 40, 255),
        (Severity::Warning, true) => rgba(230, 180, 60, 255),
        (Severity::Warning, false) => rgba(200, 140, 0, 255),
        (Severity::Info, _) => rgba(70, 150, 230, 255),
        (Severity::Hint, _) => rgba(140, 140, 140, 200),
    }
}

/// The underlines of the diagnostics of one line.
pub(super) fn diag_underlines(diags: &[Diagnostic], line: usize, text: &str, utf8: bool, dark: bool, st: &mut LineStyle) {
    let l = line as u32;
    let len = text.chars().count();
    for d in diags {
        if d.start.0 > l || d.end.0 < l {
            continue;
        }
        let mut a = if d.start.0 == l { lsp::col_to_char(text, d.start.1, utf8) } else { 0 };
        let mut b = if d.end.0 == l { lsp::col_to_char(text, d.end.1, utf8) } else { len };
        if a >= b {
            // An empty range: the char there (or the one before at the end of the line).
            if a >= len {
                a = len.saturating_sub(1);
            }
            b = (a + 1).min(len.max(1));
        }
        let style = if d.severity == Severity::Hint { glove_ui::Underline::Dotted } else { glove_ui::Underline::Wavy };
        st.underlines.push((a, b, severity_color(d.severity, dark), style));
    }
}

fn kind_badge(kind: u8) -> (char, Color) {
    match kind {
        2..=4 => ('m', rgba(178, 128, 230, 255)),
        5 | 10 => ('f', rgba(80, 160, 235, 255)),
        6 => ('v', rgba(70, 180, 190, 255)),
        7 | 22 => ('C', rgba(235, 150, 60, 255)),
        8 => ('I', rgba(90, 190, 140, 255)),
        9 | 19 => ('M', rgba(150, 150, 160, 255)),
        13 | 20 => ('E', rgba(220, 170, 60, 255)),
        14 => ('k', rgba(120, 140, 200, 255)),
        15 => ('s', rgba(140, 140, 150, 255)),
        21 => ('c', rgba(80, 160, 235, 255)),
        25 => ('T', rgba(235, 150, 60, 255)),
        _ => ('·', rgba(140, 140, 150, 255)),
    }
}

/// A box with a shadow and a border (the popups over the editor).
fn panel(ui: &mut Ui, r: Rect, ch: Chrome, dark: bool) {
    let bg = if dark { rgba(37, 38, 42, 252) } else { rgba(252, 252, 253, 252) };
    ui.c.fill(rrect(r.x - 1.0, r.y + 2.0, r.w + 2.0, r.h + 2.0, 6.0), &solid(rgba(0, 0, 0, 45)));
    ui.c.fill(rrect(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, 6.0), &solid(ch.border));
    ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(bg));
}

impl CodeApp {
    // ------------------------------------------------------------------
    // Servers and the text they follow
    // ------------------------------------------------------------------

    fn server(&self, i: usize) -> Option<&Server> {
        self.ide.servers.get(i).filter(|s| s.dead.is_none())
    }

    fn server_mut(&mut self, i: usize) -> Option<&mut Server> {
        self.ide.servers.get_mut(i).filter(|s| s.dead.is_none())
    }

    pub(super) fn ide_utf8(&self, i: usize) -> Option<bool> {
        self.ide.servers.get(i).map(|s| s.client.utf8)
    }

    fn utf8_of(&self, i: usize) -> bool {
        self.ide.servers.get(i).is_some_and(|s| s.client.utf8)
    }

    /// Takes the edits of a tab: the colors follow them, and its server gets them. Also
    /// starts the server of its language the first time.
    pub(super) fn sync_tab(&mut self, i: usize) {
        let Some(t) = self.tabs.get_mut(i) else { return };
        let changes = t.doc.take_changes();
        if !changes.is_empty() {
            let shifts = changes_to_line_shifts(&t.doc, &changes);
            shift_spans(&mut t.spans, &shifts);
            if t.virt.is_none() {
                self.last_edit = Some(Instant::now());
            }
            self.activity = Instant::now();
            if let Some(p) = t.path.clone() {
                for s in t.lsp.into_iter().chain(t.lsp_extra.iter().copied()) {
                    if let Some(srv) = self.ide.servers.get_mut(s).filter(|s| s.dead.is_none()) {
                        srv.client.did_change(&p, &changes);
                    }
                }
            }
        }
        self.ensure_lsp(i);
    }

    pub(super) fn sync_all(&mut self) {
        for i in 0..self.tabs.len() {
            self.sync_tab(i);
        }
    }

    fn ensure_lsp(&mut self, i: usize) {
        if !self.s.lsp {
            return;
        }
        let t = &mut self.tabs[i];
        let Some(path) = t.path.clone() else { return };
        // The extra servers (once; again after an install).
        if !t.extra_tried && t.virt.is_none() {
            t.extra_tried = true;
            let root = project_root(self.root.as_deref(), &path);
            let lang = t.lang.id;
            for spec in servers::extras_for(&path, lang, &root) {
                if self.tabs[i].lsp_extra.iter().any(|&s| self.ide.servers.get(s).is_some_and(|x| x.spec.id == spec.id && x.dead.is_none())) {
                    continue;
                }
                if let Some(idx) = self.server_for(spec, &root) {
                    let t = &mut self.tabs[i];
                    let language = lsp_language(&path, t.lang);
                    self.ide.servers[idx].client.did_open(&path, &language, t.doc.rope());
                    t.lsp_extra.push(idx);
                }
            }
        }
        let t = &mut self.tabs[i];
        if t.lsp.is_some() || t.lsp_tried {
            return;
        }
        t.lsp_tried = true;
        let Some(spec) = servers::for_file(&path, t.lang.id) else { return };
        let root = project_root(self.root.as_deref(), &path);
        let Some(idx) = self.server_for(spec, &root) else { return };
        let t = &mut self.tabs[i];
        let language = lsp_language(&path, t.lang);
        self.ide.servers[idx].client.did_open(&path, &language, t.doc.rope());
        t.lsp = Some(idx);
    }

    /// The running server of `spec` for the project, started (or installed) if needed.
    fn server_for(&mut self, spec: &'static servers::Spec, root: &Path) -> Option<usize> {
        let root = root.to_path_buf();
        let idx = match self.ide.servers.iter().position(|s| s.spec.id == spec.id && s.root == root && s.dead.is_none()) {
            Some(x) => x,
            None => {
                // A program of the settings.json for it ("lsp": {"<id>": {"binary": …}}).
                let own = self.s.lsp_binary.iter().find(|b| b.0 == spec.id || b.0 == spec.name).map(|b| (b.1.clone(), b.2.clone()));
                if own.is_none() && !self.ide.installed(spec) {
                    // Installed by itself (once per server in the session; a failure is said once).
                    if self.s.auto_install && !matches!(spec.install, servers::Install::Manual(_) | servers::Install::Builtin) && self.ide.auto_tried.insert(spec.id) {
                        self.install_spec(spec);
                    }
                    return None;
                }
                let l = match own {
                    Some((program, args)) => {
                        let mut l = servers::launch(spec, &root).unwrap_or_else(|| servers::Launch { program: PathBuf::new(), args: Vec::new(), env: Vec::new(), init: serde_json::Value::Null, settings: serde_json::Value::Null });
                        l.program = servers::expand_home(&program);
                        l.args = args;
                        l
                    }
                    None => servers::launch(spec, &root)?,
                };
                match lsp::Client::start(&l.program, &l.args, &root, &l.env, l.init, l.settings, self.waker.handle()) {
                    Ok(mut client) => {
                        // The Spring properties: the jars the Java server knows.
                        if spec.id == "spring-properties" {
                            if let Some(libs) = &self.jview.libs {
                                client.change_configuration(serde_json::json!({ "classpath": libs }));
                            }
                        }
                        self.ide.servers.push(Server { spec, root, client, progress: Vec::new(), dead: None });
                        self.ide.servers.len() - 1
                    }
                    Err(e) => {
                        self.say(tr!("Não deu para iniciar {}: {}", spec.name, e).to_string());
                        return None;
                    }
                }
            }
        };
        Some(idx)
    }

    /// The tab is going away (closed, renamed, another language).
    /// A file or folder of the tree is going to be renamed: the servers that care give the
    /// edits of the others (the imports), applied when they come.
    pub(super) fn will_rename(&mut self, old: &Path, new: &Path) {
        let files = vec![(old.to_path_buf(), new.to_path_buf())];
        for s in 0..self.ide.servers.len() {
            let srv = &mut self.ide.servers[s];
            if srv.dead.is_some() || !srv.client.ready || !old.starts_with(&srv.root) {
                continue;
            }
            if let Some(id) = srv.client.will_rename_files(&files) {
                self.ide.pending.insert((s, id), (Pending::FileRename, 0));
                self.ide.renames.insert((s, id), files.clone());
            }
        }
    }

    /// It was renamed: the servers hear it, and its open tabs are opened again by the new name.
    pub(super) fn did_rename(&mut self, old: &Path, new: &Path) {
        let files = vec![(old.to_path_buf(), new.to_path_buf())];
        for srv in &mut self.ide.servers {
            if srv.dead.is_none() && srv.client.ready && old.starts_with(&srv.root) {
                srv.client.did_rename_files(&files);
            }
        }
        for i in 0..self.tabs.len() {
            let Some(p) = self.tabs[i].path.clone() else { continue };
            let Ok(rest) = p.strip_prefix(old) else { continue };
            self.lsp_forget(i);
            let t = &mut self.tabs[i];
            t.path = Some(if rest.as_os_str().is_empty() { new.to_path_buf() } else { new.join(rest) });
            t.lsp_tried = false;
            t.extra_tried = false;
            self.ensure_lsp(i);
        }
    }

    /// The servers of a project that left the window stop.
    pub(super) fn stop_servers_under(&mut self, root: &Path) {
        for s in &mut self.ide.servers {
            if s.dead.is_none() && s.root.starts_with(root) {
                s.client.kill();
                s.dead = Some(String::new());
            }
        }
        self.ide.diags.retain(|p, _| !p.starts_with(root));
        self.ide.diag_parts.retain(|p, _| !p.starts_with(root));
    }

    pub(super) fn lsp_forget(&mut self, i: usize) {
        let Some(t) = self.tabs.get_mut(i) else { return };
        if let Some(p) = t.path.clone() {
            for s in t.lsp.take().into_iter().chain(std::mem::take(&mut t.lsp_extra)) {
                if let Some(srv) = self.ide.servers.get_mut(s) {
                    srv.client.did_close(&p);
                }
            }
        }
        t.lsp_tried = false;
        t.extra_tried = false;
        let id = t.id;
        if self.ide.completion.as_ref().is_some_and(|c| c.tab == id) {
            self.ide.completion = None;
        }
    }

    pub(super) fn lsp_saved(&mut self, i: usize) {
        let Some(t) = self.tabs.get(i) else { return };
        if let Some(p) = t.path.clone() {
            for s in t.lsp.into_iter().chain(t.lsp_extra.clone()) {
                if let Some(srv) = self.server_mut(s) {
                    srv.client.did_save(&p);
                }
            }
        }
        // The other servers of the folder hear of it as a change on the disk: the pom.xml
        // saved makes the Java one import the project again (and so the libraries change).
        if let Some(p) = self.tabs.get(i).and_then(|t| t.path.clone()) {
            self.files_changed(&[(p.clone(), 2)]);
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if ["pom.xml", "build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts", ".classpath"].contains(&name.as_str()) {
                self.jview.libs = None;
                self.jview.libs_asked = false;
            }
        }
    }

    /// Tells the servers of the folders of these files that they changed on the disk.
    pub(super) fn files_changed(&mut self, changes: &[(PathBuf, u8)]) {
        for srv in &mut self.ide.servers {
            if srv.dead.is_some() {
                continue;
            }
            let mine: Vec<(PathBuf, u8)> = changes.iter().filter(|(p, _)| p.starts_with(&srv.root)).cloned().collect();
            if !mine.is_empty() {
                srv.client.files_changed(&mine);
            }
            // A module of the IntelliJ changed: where the code and the libraries are, again.
            let idea = mine.iter().any(|(p, _)| p.extension().is_some_and(|x| x == "iml") || p.strip_prefix(&srv.root).is_ok_and(|r| r.starts_with(".idea")));
            if idea && srv.spec.id == "jdtls" && crate::core::intellij::is_intellij_only(&srv.root) {
                srv.client.change_configuration(crate::core::servers::jdtls_settings(&srv.root));
                self.jview.libs = None;
                self.jview.libs_asked = false;
            }
        }
    }

    /// Ends every server (the window closes).
    pub(super) fn lsp_shutdown(&mut self) {
        for s in &mut self.ide.servers {
            if s.dead.is_none() {
                s.client.kill();
                s.dead = Some(String::new());
            }
        }
    }

    /// The tab shown and its server, with its edits sent.
    fn current(&mut self) -> Option<(usize, usize)> {
        let i = self.active;
        if i >= self.tabs.len() {
            return None;
        }
        self.sync_tab(i);
        let s = self.tabs[i].lsp?;
        self.server(s)?;
        Some((i, s))
    }

    // ------------------------------------------------------------------
    // What the servers say
    // ------------------------------------------------------------------

    pub(super) fn lsp_poll(&mut self) {
        // The edits first: the answers count in the text the server has.
        self.sync_all();
        let mut events = Vec::new();
        for (i, s) in self.ide.servers.iter_mut().enumerate() {
            if s.dead.is_some() {
                continue;
            }
            for e in s.client.poll() {
                events.push((i, e));
            }
        }
        for (s, e) in events {
            self.lsp_event(s, e);
        }
        // A completion whose details did not come: it goes in as it is.
        if self.ide.accepting.as_ref().is_some_and(|a| a.at.elapsed() > Duration::from_millis(1500)) {
            let a = self.ide.accepting.take().unwrap();
            self.apply_completion(a.server, a.tab, a.start, &a.item);
        }
        // Fixes of a server that did not answer: the list with the others'.
        if self.ide.action_wait.as_ref().is_some_and(|w| w.at.elapsed() > Duration::from_millis(1500)) {
            self.show_actions();
        }
        // A format that did not come in time: the file is saved as it is (the first Prettier
        // of a project takes a moment to load).
        let wait = if self.ide.prettier_wait.is_empty() { 1500 } else { 4000 };
        if let Some((tab, _)) = self.ide.format_save.filter(|(_, at)| at.elapsed() > Duration::from_millis(wait)) {
            self.ide.prettier_wait.retain(|_, (t, _)| *t != tab);
            self.finish_format_save(tab);
        }
        self.prettier_poll();
        // The installer.
        let finished = self.ide.installing.as_ref().and_then(|ins| ins.done.try_recv().ok().map(|r| (ins.spec, r)));
        if let Some((spec, r)) = finished {
            self.ide.installing = None;
            self.ide.installed.borrow_mut().clear();
            match r {
                Ok(()) => {
                    self.say(tr!("{} instalado.", spec.name).to_string());
                    for t in &mut self.tabs {
                        if t.lsp.is_none() {
                            t.lsp_tried = false;
                        }
                        t.extra_tried = false;
                    }
                    self.sync_all();
                }
                Err(e) => self.say(tr!("Não deu para instalar {}: {}", spec.name, e).to_string()),
            }
            if !self.ide.install_queue.is_empty() {
                let next = self.ide.install_queue.remove(0);
                self.install_spec(next);
            }
        }
    }

    fn lsp_event(&mut self, s: usize, e: Event) {
        match e {
            Event::Ready => {}
            Event::Colors { id, items } => {
                if let Some(k) = self.ide.colors_wait.iter().position(|w| *w == (s, id)) {
                    self.ide.colors_wait.remove(k);
                    if let Some(c) = self.ide.colors.as_mut() {
                        c.2.retain(|x| x.0 != s);
                        c.2.extend(items.into_iter().map(|(a, b, k)| (s, a, b, k)));
                    }
                }
            }
            Event::ColorPresentations { id, items } => {
                let Some(e) = self.ide.color_edit.as_mut().filter(|e| e.server == s && e.req == Some(id)) else { return };
                e.req = None;
                let pre = e.prefix.clone();
                let pick = items.iter().position(|(l, _)| !pre.is_empty() && l.starts_with(&pre)).unwrap_or(0);
                let Some((label, edit)) = items.into_iter().nth(pick) else { return };
                let edit = edit.unwrap_or(lsp::TextEdit { start: e.start, end: e.end, text: label.clone() });
                let new_end = (edit.start.0, edit.start.1 + edit.text.encode_utf16().count() as u32);
                let (start, tab) = (edit.start, e.tab);
                e.start = start;
                e.end = new_end;
                let Some(path) = self.tab_index(tab).and_then(|i| self.tabs[i].path.clone()) else { return };
                self.apply_workspace_edit(s, lsp::WorkspaceEdit::of(path, vec![edit]), Some(tab));
            }
            Event::TsRequest { id, command, args } => {
                let root = self.ide.servers[s].root.clone();
                let ts = self.ide.servers.iter().position(|x| x.spec.id == "typescript" && x.root == root && x.dead.is_none());
                match ts {
                    Some(t) => {
                        let req = self.ide.servers[t].client.tsserver_request(&command, args);
                        self.ide.ts_forward.insert((t, req), (s, id));
                    }
                    None => self.ide.servers[s].client.send_notification("tsserver/response", serde_json::json!([[id, null]])),
                }
            }
            Event::Forwarded { id, value } => {
                if let Some((vue, vid)) = self.ide.ts_forward.remove(&(s, id)) {
                    // The answer of the tsserver comes whole ({ body, … }): the Vue wants the body.
                    let body = value.get("body").cloned().unwrap_or(value);
                    if let Some(v) = self.ide.servers.get_mut(vue).filter(|v| v.dead.is_none()) {
                        v.client.send_notification("tsserver/response", serde_json::json!([[vid, body]]));
                    }
                }
            }
            Event::Diagnostics { path, items } => {
                let parts = self.ide.diag_parts.entry(path.clone()).or_default();
                if items.is_empty() {
                    parts.remove(&s);
                } else {
                    parts.insert(s, items);
                }
                let all: Vec<Diagnostic> = parts.values().flatten().cloned().collect();
                if all.is_empty() {
                    self.ide.diags.remove(&path);
                    self.ide.diag_parts.remove(&path);
                } else {
                    self.ide.diags.insert(path, all);
                }
            }
            Event::Completions { id, items, incomplete } => {
                let Some(list) = self.ide.completion.as_mut() else { return };
                let Some(part) = list.parts.iter_mut().find(|p| p.0 == s && p.1 == id) else { return };
                part.2 = Some(items);
                part.3 = incomplete;
                let (tab, start) = (list.tab, list.start);
                // The servers' items in their order (the main one first), then the Glove Code's.
                let mut all = Vec::new();
                let mut origin = Vec::new();
                let mut inc = false;
                for (x, _, got, i) in &list.parts {
                    for it in got.iter().flatten() {
                        all.push(it.clone());
                        origin.push(*x);
                    }
                    inc |= *i;
                }
                let n = all.len();
                let local = self.local_items(tab, start, false);
                let Some(list) = self.ide.completion.as_mut() else { return };
                origin.resize(n + local.len(), usize::MAX);
                all.extend(local);
                let mut resolved = vec![false; n];
                resolved.resize(all.len(), true);
                list.resolved = resolved;
                list.items = all;
                list.origin = origin;
                list.incomplete = inc;
                list.resolving = None;
                self.completion_follow(true);
            }
            Event::Resolved { id, item } => {
                if let Some(a) = self.ide.accepting.take() {
                    if a.req == id && a.server == s {
                        let mut it = a.item.clone();
                        merge_resolved(&mut it, item);
                        self.apply_completion(a.server, a.tab, a.start, &it);
                        return;
                    }
                    self.ide.accepting = Some(a);
                }
                if let Some(list) = self.ide.completion.as_mut() {
                    if let Some((req, idx)) = list.resolving {
                        if req == id && list.origin.get(idx) == Some(&s) {
                            if let Some(it) = list.items.get_mut(idx) {
                                merge_resolved(it, item);
                                list.resolved[idx] = true;
                            }
                            list.resolving = None;
                        }
                    }
                }
            }
            other => {
                let id = match &other {
                    Event::Hover { id, .. } | Event::Locations { id, .. } | Event::Signature { id, .. } | Event::Actions { id, .. } | Event::ActionResolved { id, .. } | Event::Edit { id, .. } | Event::Symbols { id, .. } | Event::Lenses { id, .. } | Event::LensResolved { id, .. } | Event::SemanticTokens { id, .. } | Event::Folds { id, .. } | Event::ClassFile { id, .. } | Event::CommandResult { id, .. } => *id,
                    _ => 0,
                };
                let pending = self.ide.pending.remove(&(s, id));
                match (other, pending) {
                    (Event::Hover { text, .. }, Some((Pending::Hover, tab))) => {
                        if let Some(h) = self.ide.hover.as_mut().filter(|h| h.tab == tab && h.req == id) {
                            if !text.trim().is_empty() {
                                if !h.text.is_empty() {
                                    h.text.push_str("\n\n---\n\n");
                                }
                                h.text.push_str(&text);
                            }
                            if h.text.is_empty() {
                                self.ide.hover = None;
                            }
                        }
                    }
                    (Event::Locations { items, .. }, Some((Pending::Definition, _))) => match items.first() {
                        Some(l) => self.goto_location(s, l.clone()),
                        None => self.say(tr!("Nenhuma definição encontrada.").to_string()),
                    },
                    (Event::Locations { items, .. }, Some((Pending::References, _))) => self.show_references(s, &items),
                    (Event::SemanticTokens { data, .. }, Some((Pending::SemanticTokens, tab))) => {
                        let legend = self.ide.servers.get(s).and_then(|x| x.client.semantic_legend()).unwrap_or_default();
                        let utf8 = self.ide_utf8(s).unwrap_or(false);
                        if let Some(i) = self.tab_index(tab) {
                            let doc = &self.tabs[i].doc;
                            let mut lines: HashMap<usize, (u64, Vec<(usize, usize, Option<crate::core::highlight::Kind>)>)> = HashMap::new();
                            let (mut line, mut start) = (0usize, 0usize);
                            let mut cur: Option<(usize, Vec<char>)> = None;
                            for t in data.chunks_exact(5) {
                                if t[0] > 0 {
                                    line += t[0] as usize;
                                    start = t[1] as usize;
                                } else {
                                    start += t[1] as usize;
                                }
                                let Some(kind) = legend.get(t[3] as usize).and_then(|n| sem_kind(n)) else { continue };
                                if line >= doc.lines() {
                                    break;
                                }
                                if cur.as_ref().is_none_or(|c| c.0 != line) {
                                    let text: String = doc.line_text(line).to_string();
                                    lines.entry(line).or_insert_with(|| (line_hash(&text), Vec::new()));
                                    cur = Some((line, text.chars().collect()));
                                }
                                let chars = &cur.as_ref().unwrap().1;
                                // The columns of the server (UTF-16 units, or bytes) in chars.
                                let col = |units: usize| -> usize {
                                    let mut u = 0;
                                    for (ci, ch) in chars.iter().enumerate() {
                                        if u >= units {
                                            return ci;
                                        }
                                        u += if utf8 { ch.len_utf8() } else { ch.len_utf16() };
                                    }
                                    chars.len()
                                };
                                let (a, b) = (col(start), col(start + t[2] as usize));
                                if a < b {
                                    lines.get_mut(&line).unwrap().1.push((a, b, kind));
                                }
                            }
                            self.ide.sem.entry(tab).or_default().lines = lines;
                        }
                    }
                    (Event::Folds { ranges, .. }, Some((Pending::Folds(version), tab))) => {
                        if let Some(i) = self.tab_index(tab) {
                            let doc = &mut self.tabs[i].doc;
                            doc.fold_ranges = ranges;
                            doc.fold_ranges_version = version;
                        }
                    }
                    (Event::Lenses { items, .. }, Some((Pending::Lenses, tab))) => {
                        let set = self.ide.lenses.entry(tab).or_default();
                        set.items = items;
                        set.server = s;
                        set.resolving.clear();
                    }
                    (Event::LensResolved { lens, .. }, Some((Pending::ResolveLens(i), tab))) => {
                        if let Some(l) = self.ide.lenses.get_mut(&tab).and_then(|set| set.items.get_mut(i)) {
                            l.title = Some(lens.title.unwrap_or_default());
                            l.command = lens.command;
                        }
                    }
                    (Event::Symbols { items, .. }, Some((Pending::Symbols, _))) => {
                        if let Some((srv, _, key)) = self.ide.symbols_asked.take() {
                            self.ide.symbols = items;
                            self.ide.symbols_have = key;
                            self.ide.symbols_server = srv;
                        }
                    }
                    (Event::Signature { sig, .. }, Some((Pending::Signature, tab))) => {
                        self.ide.signature = sig.map(|g| (tab, g));
                    }
                    (Event::Actions { items, .. }, Some((Pending::Actions { auto }, tab))) => {
                        if auto {
                            match items.into_iter().next() {
                                Some(a) => self.run_action(s, tab, a),
                                None => self.say(tr!("Os imports já estão em ordem.").to_string()),
                            }
                        } else if let Some(w) = self.ide.action_wait.as_mut().filter(|w| w.tab == tab) {
                            w.items.extend(items.into_iter().map(|a| (s, a)));
                            w.left = w.left.saturating_sub(1);
                            if w.left == 0 {
                                self.show_actions();
                            }
                        }
                    }
                    (Event::ActionResolved { action, .. }, Some((Pending::ResolveAction, tab))) => {
                        if action.edit.is_some() {
                            self.run_action(s, tab, action);
                        } else if let Some(c) = action.command {
                            self.run_server_command(s, &c, tab);
                        }
                    }
                    (Event::Edit { edit, .. }, Some((Pending::Format, tab))) => self.apply_workspace_edit(s, edit, Some(tab)),
                    (Event::Actions { items, .. }, Some((Pending::FixSave, tab))) => {
                        // The fix-all (one action, with its edit).
                        for a in items {
                            if let Some(e) = a.edit {
                                self.apply_workspace_edit(s, e, Some(tab));
                            }
                        }
                        let fmt = self.tab_index(tab).is_some_and(|i| self.s.for_lang(self.tabs[i].lang.name, self.tabs[i].lang.id).format_on_save);
                        let next = self.tab_index(tab).is_some_and(|i| fmt && self.format_stage(i, true));
                        if !next {
                            self.finish_format_save(tab);
                        }
                    }
                    (Event::Edit { edit, .. }, Some((Pending::FormatSave, tab))) => {
                        self.apply_workspace_edit(s, edit, Some(tab));
                        self.finish_format_save(tab);
                    }
                    (Event::Edit { edit, .. }, Some((Pending::Rename, tab))) => self.apply_workspace_edit(s, edit, Some(tab)),
                    (Event::Edit { mut edit, .. }, Some((Pending::FileRename, _))) => {
                        // The edits name the files by their old paths: the renamed are where they went.
                        let moved = self.ide.renames.remove(&(s, id)).unwrap_or_default();
                        for (p, _) in edit.files.iter_mut() {
                            if let Some((a, b)) = moved.iter().find(|(a, _)| p.starts_with(a)) {
                                if let Ok(rest) = p.strip_prefix(a) {
                                    *p = if rest.as_os_str().is_empty() { b.clone() } else { b.join(rest) };
                                }
                            }
                        }
                        let n = edit.files.iter().filter(|(_, e)| !e.is_empty()).count();
                        self.apply_workspace_edit(s, edit, None);
                        if n > 0 {
                            self.say(tr!("Os imports de {} arquivo(s) seguiram o arquivo renomeado (não salvos ainda).", n).to_string());
                        }
                    }
                    // Edits the server sends by itself (a command it ran).
                    (Event::Edit { id: 0, edit }, None) => self.apply_workspace_edit(s, edit, None),
                    (Event::ClassFile { text, .. }, Some((Pending::ClassFile, _))) => {
                        if let Some((title, loc)) = self.ide.class_title.remove(&(s, id)) {
                            self.open_class(s, title, text, loc);
                        }
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::GenCheck, tab))) => {
                        if let Some((kind, params)) = self.ide.gen_ctx.remove(&(s, id)) {
                            match super::generate::GenWin::new(kind, s, tab, params, &value) {
                                Ok(w) => self.ide.gen_new = Some(w),
                                Err(e) => self.say(e),
                            }
                        }
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::GenEdit, tab))) => {
                        let edit = lsp::parse_workspace_edit(&value);
                        let a = CodeAction { title: "Generate".into(), kind: "source.generate".into(), preferred: false, edit: Some(edit), command: None, raw: serde_json::Value::Null };
                        self.run_action(s, tab, a);
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::Classpath, _))) => {
                        if let Some((class, root)) = self.ide.run_info.remove(&(s, id)) {
                            let list = |k: &str| value[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
                            let cp = without_test_output(list("classpaths"), &class);
                            let mp = list("modulepaths");
                            // A class of the tests kept the classes of the tests: it runs with those of jdtls.
                            let test_class = cp.iter().any(|e| is_test_output(e));
                            if cp.is_empty() {
                                self.say(tr!("O servidor do Java ainda não sabe o classpath do projeto: espere ele terminar de abrir.").to_string());
                            } else if root.join("pom.xml").is_file() && !test_class {
                                // Maven says the runtime dependencies (off the window: Maven starts).
                                let (tx, rx) = std::sync::mpsc::channel();
                                let r = root.clone();
                                let wake = self.waker.handle();
                                std::thread::spawn(move || {
                                    let _ = tx.send(java::maven_runtime_classpath(&r));
                                    wake.wake();
                                });
                                self.ide.run_wait = Some((rx, class, root, cp, mp));
                            } else {
                                self.ide.run_queue = Some((root.clone(), self.run_command_for(&class, &root, &cp, &mp)));
                            }
                        }
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::Hier, node))) => {
                        if let Some(kind) = self.ide.hier_kind.remove(&(s, id)) {
                            let items: Vec<serde_json::Value> = value.as_array().cloned().unwrap_or_default();
                            if node != 0 {
                                self.jview.hier_children(node as usize - 1, kind, &value);
                            } else if items.is_empty() {
                                self.say(tr!("Nada para mostrar aqui: ponha o cursor no nome de um método ou de uma classe.").to_string());
                            } else {
                                for idx in self.jview.hier_start(s, kind, &items) {
                                    self.hier_expand(idx);
                                }
                                self.side = Side::Java;
                                self.side_visible = true;
                            }
                        }
                    }
                    (Event::CommandResult { id, value }, Some((Pending::SigInfo, tab))) => {
                        let params = self.ide.sig_ctx.remove(&(s, id)).unwrap_or_default();
                        match super::changesig::SigWin::new(s, tab, params, &value) {
                            Ok(w) => self.ide.sig_new = Some(w),
                            Err(e) => self.say(e),
                        }
                    }
                    (Event::CommandResult { id, value }, Some((Pending::ClassSym, _))) => {
                        let fqn = self.ide.class_ctx.remove(&(s, id)).unwrap_or_default();
                        let (pkg, name) = fqn.rsplit_once('.').unwrap_or(("", &fqn));
                        let found = value.as_array().into_iter().flatten().find(|v| v["name"].as_str() == Some(name) && v["containerName"].as_str().unwrap_or("") == pkg).cloned();
                        match found {
                            Some(v) => {
                                let pos = |p: &serde_json::Value| (p["line"].as_u64().unwrap_or(0) as u32, p["character"].as_u64().unwrap_or(0) as u32);
                                let uri = v["location"]["uri"].as_str().unwrap_or("").to_string();
                                let r = &v["location"]["range"];
                                let l = Location { path: lsp::path_of(&uri), uri, start: pos(&r["start"]), end: pos(&r["end"]) };
                                self.goto_location(s, l);
                            }
                            None => self.say(tr!("Não achei a classe {}.", fqn).to_string()),
                        }
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::MoveDest, _))) => {
                        if let Some(e) = value["errorMessage"].as_str().filter(|e| !e.is_empty()) {
                            self.say(e.to_string());
                        }
                        self.move_items(&value);
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::MoveEdit, tab))) => {
                        if let Some(e) = value["errorMessage"].as_str().filter(|e| !e.is_empty()) {
                            self.say(e.to_string());
                        } else {
                            let edit = lsp::parse_workspace_edit(&value["edit"]);
                            self.apply_workspace_edit(s, edit, Some(tab));
                            // The files the move changed are saved (as the VS Code does).
                            for i in 0..self.tabs.len() {
                                if self.tabs[i].doc.modified() && self.tabs[i].path.is_some() {
                                    self.save(i);
                                }
                            }
                            if value["command"].is_object() {
                                self.run_server_command(s, &value["command"], tab);
                            }
                        }
                    }
                    (Event::CommandResult { value, .. }, Some((Pending::Libs, _))) => {
                        let list = |k: &str| value[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
                        let mut libs = list("classpaths");
                        libs.extend(list("modulepaths"));
                        // The project's own folders first, then the jars by name.
                        let root = self.root.clone().unwrap_or_default();
                        libs.sort_by_key(|l| (!Path::new(l).starts_with(&root), Path::new(l).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()));
                        libs.dedup();
                        for srv in self.ide.servers.iter_mut().filter(|x| x.spec.id == "spring-properties" && x.dead.is_none()) {
                            srv.client.change_configuration(serde_json::json!({ "classpath": libs }));
                        }
                        self.jview.libs = Some(libs);
                        self.jview.jdk = crate::core::servers::system_jdks().first().map(|(m, d)| (format!("JDK {m}"), d.display().to_string()));
                    }
                    (Event::Message { text, .. }, _) => self.say(text),
                    (Event::Progress { token, text }, _) => {
                        if let Some(srv) = self.ide.servers.get_mut(s) {
                            srv.progress.retain(|(t, _)| *t != token);
                            if let Some(t) = text.filter(|t| !t.is_empty()) {
                                srv.progress.push((token, t));
                            }
                        }
                    }
                    (Event::Exited(tail), _) => {
                        let name = self.ide.servers[s].spec.name;
                        self.ide.servers[s].dead = Some(tail.clone());
                        self.ide.servers[s].progress.clear();
                        for t in &mut self.tabs {
                            if t.lsp == Some(s) {
                                t.lsp = None;
                            }
                            t.lsp_extra.retain(|&x| x != s);
                        }
                        let msg = if tail.trim().is_empty() { tr!("O servidor {} parou.", name).to_string() } else { tr!("O servidor {} parou: {}", name, tail.trim()).to_string() };
                        self.say(msg);
                    }
                    _ => {}
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Edits from the servers
    // ------------------------------------------------------------------

    /// The tab of a file, opened behind the one shown when needed.
    fn tab_for(&mut self, path: &Path) -> Option<usize> {
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_deref() == Some(path)) {
            return Some(i);
        }
        let shown = self.tabs.get(self.active).map(|t| t.id);
        if !self.open_file(path, None) {
            return None;
        }
        let opened = self.tabs[self.active].id;
        if let Some(i) = shown.and_then(|id| self.tab_index(id)) {
            self.active = i;
            self.tabs[i].view.take_focus = true;
        }
        self.tab_index(opened)
    }

    fn apply_workspace_edit(&mut self, s: usize, edit: WorkspaceEdit, tab: Option<u64>) {
        let utf8 = self.utf8_of(s);
        let renames = edit.renames.clone();
        for (path, edits) in edit.files {
            if edits.is_empty() {
                continue;
            }
            let i = if path.as_os_str().is_empty() { tab.and_then(|id| self.tab_index(id)) } else { self.tab_for(&path) };
            let Some(i) = i else { continue };
            self.sync_tab(i);
            let t = &mut self.tabs[i];
            let ch = lsp::to_fine_edits(t.doc.rope(), &edits, utf8);
            t.doc.apply_edits(ch);
            self.sync_tab(i);
        }
        for (a, b) in renames {
            self.rename_file(&a, &b);
        }
    }

    /// A file renamed by a refactoring (the class renamed): the tab follows it, with what it
    /// has, and the servers hear of it.
    fn rename_file(&mut self, a: &Path, b: &Path) {
        if let Some(d) = b.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        match self.tabs.iter().position(|t| t.path.as_deref() == Some(a)) {
            Some(i) => {
                self.lsp_forget(i);
                if std::fs::rename(a, b).is_err() {
                    return;
                }
                self.tabs[i].path = Some(b.to_path_buf());
                // The edits of the refactoring are saved with the new name.
                self.save(i);
                self.sync_tab(i);
            }
            None => {
                let _ = std::fs::rename(a, b);
            }
        }
        self.files_changed(&[(a.to_path_buf(), 3), (b.to_path_buf(), 1)]);
        for d in [a.parent(), b.parent()].into_iter().flatten() {
            self.tree.refresh(d);
        }
        self.session_dirty = true;
    }

    fn run_server_command(&mut self, s: usize, c: &serde_json::Value, tab: u64) {
        let name = c["command"].as_str().unwrap_or("");
        // The Generate windows: the client lists, the user chooses, the server writes.
        if let Some(kind) = super::generate::Kind::of_command(name) {
            let Some(params) = super::generate::params_of(&c["arguments"]) else { return };
            if let Some(srv) = self.server_mut(s) {
                let id = srv.client.raw_request(kind.check_method(), params.clone());
                self.ide.pending.insert((s, id), (Pending::GenCheck, tab));
                self.ide.gen_ctx.insert((s, id), (kind, params));
            }
            return;
        }
        if name == "editor.action.triggerSuggest" {
            self.ide.completion = None;
            self.request_completion(None);
            return;
        }
        // Move… (jdtls with `moveRefactoringSupport`): the client asks where, the server moves.
        if name == "java.action.applyRefactoringCommand" {
            let args = c["arguments"].as_array().cloned().unwrap_or_default();
            let kind = args.first().and_then(|k| k.as_str()).unwrap_or("").to_string();
            let params = args.get(1).cloned().unwrap_or_default();
            let info = args.get(2).cloned().unwrap_or_default();
            let uri = info["uri"].as_str().map(String::from).or_else(|| params["textDocument"]["uri"].as_str().map(String::from)).unwrap_or_default();
            let (move_kind, note, search) = match kind.as_str() {
                "moveFile" => ("moveResource", tr!("Para qual pacote?").to_string(), false),
                "moveInstanceMethod" => ("moveInstanceMethod", tr!("Para o tipo de qual campo ou parâmetro?").to_string(), false),
                "moveStaticMember" => ("moveStaticMember", tr!("Para qual classe?").to_string(), true),
                "moveType" => ("moveTypeToClass", tr!("Para qual classe?").to_string(), true),
                // Change Signature: the window with the method as it is.
                "changeSignature" => {
                    if let Some(srv) = self.server_mut(s) {
                        let id = srv.client.raw_request("java/getChangeSignatureInfo", params.clone());
                        self.ide.pending.insert((s, id), (Pending::SigInfo, tab));
                        self.ide.sig_ctx.insert((s, id), params);
                    }
                    return;
                }
                // The others (inline, introduce parameter, convert to field…) need no question.
                _ => {
                    self.refactor_edit(s, tab, &kind, params, serde_json::json!([]));
                    return;
                }
            };
            let source_uris = serde_json::json!([uri]);
            let p = if move_kind == "moveResource" { serde_json::Value::Null } else { params.clone() };
            let mut w = super::movewin::MoveWin::new(s, tab, move_kind, source_uris.clone(), p.clone(), note, search);
            w.project = info["projectName"].as_str().map(String::from);
            if !search {
                if let Some(srv) = self.server_mut(s) {
                    let id = srv.client.raw_request("java/getMoveDestinations", serde_json::json!({ "moveKind": move_kind, "sourceUris": source_uris, "params": p }));
                    self.ide.pending.insert((s, id), (Pending::MoveDest, tab));
                }
            }
            self.ide.move_new = Some(w);
            return;
        }
        // After an extraction or an introduction: rename what it made (`{uri, offset, length}`).
        if name == "java.action.rename" {
            let a = &c["arguments"][0];
            let path = a["uri"].as_str().and_then(lsp::path_of).or_else(|| self.tab_index(tab).and_then(|i| self.tabs[i].path.clone()));
            if let (Some(p), Some(off)) = (path, a["offset"].as_u64()) {
                if !self.open_file(&p, None) {
                    return;
                }
                let i = self.active;
                let at = char_of_utf16(&self.tabs[i].doc.text(), off as usize);
                self.tabs[i].doc.set_sels(vec![Sel::new(at, at)]);
                self.sync_tab(i);
                self.lsp_command("lsp.rename");
            }
            return;
        }
        if name == "editor.action.triggerParameterHints" {
            self.request_signature();
            return;
        }
        if let Some(srv) = self.server_mut(s) {
            if srv.client.runs(name) {
                srv.client.execute_command(c);
            }
        }
    }

    /// The fixes of all the servers asked, in one list.
    pub(super) fn show_actions(&mut self) {
        let Some(w) = self.ide.action_wait.take() else { return };
        if w.items.is_empty() {
            self.say(tr!("Nenhuma ação aqui.").to_string());
            return;
        }
        // The same action can come twice (as a quick assist and as a source action): one is
        // enough. When an action has a window ("Generate Getters..."), that one stays and the
        // one that writes at once goes.
        let key = |t: &str| t.trim_end_matches('…').trim_end_matches("...").to_string();
        let prompt = |t: &str| t.ends_with("...") || t.ends_with('…');
        let prompts: std::collections::HashSet<String> = w.items.iter().filter(|a| prompt(&a.1.title)).map(|a| key(&a.1.title)).collect();
        let mut seen = std::collections::HashSet::new();
        let (servers, items): (Vec<usize>, Vec<CodeAction>) = w.items.into_iter().filter(|(_, a)| (prompt(&a.title) || !prompts.contains(&key(&a.title))) && seen.insert(a.title.clone())).unzip();
        self.ide.hover = None;
        self.ide.hover_wait = None;
        self.ide.actions = Some(ActionList { servers, tab: w.tab, items, sel: 0, top: 0 });
    }

    fn run_action(&mut self, s: usize, tab: u64, a: CodeAction) {
        if let Some(edit) = a.edit.clone() {
            // The code an action generates (getters, constructors, toString…) comes with the
            // spacing of its neighbors: it is formatted after (the blank lines between methods).
            let generated = a.title.starts_with("Generate") || a.kind.starts_with("source.generate");
            let span = generated.then(|| generated_lines(&edit, self.tabs.iter().find(|t| t.id == tab).and_then(|t| t.path.clone()))).flatten();
            // An extraction names the new thing by itself (`extracted`): the rename opens on it.
            let extract = a.kind.starts_with("refactor.extract") || a.kind.starts_with("refactor.introduce") || a.kind.starts_with("refactor.assign");
            let before: std::collections::HashSet<String> = if extract { self.tab_index(tab).map(|i| identifiers(&self.tabs[i].doc.text()).into_iter().map(|(_, w)| w).collect()).unwrap_or_default() } else { Default::default() };
            self.apply_workspace_edit(s, edit, Some(tab));
            if extract {
                if let Some(i) = self.tab_index(tab).filter(|i| *i == self.active) {
                    let text = self.tabs[i].doc.text();
                    if let Some((at, _)) = identifiers(&text).into_iter().find(|(_, w)| !before.contains(w)) {
                        self.tabs[i].doc.set_sels(vec![Sel::new(at, at)]);
                        self.sync_tab(i);
                        self.lsp_command("lsp.rename");
                    }
                }
            }
            if let (Some((from, to)), Some(i)) = (span, self.tab_index(tab)) {
                self.sync_tab(i);
                let t = &self.tabs[i];
                let (path, size, spaces) = (t.path.clone().unwrap_or_default(), t.doc.tab_size, t.doc.soft_tabs);
                if let Some(srv) = self.ide.servers.get_mut(s).filter(|x| x.client.can("documentRangeFormattingProvider")) {
                    let id = srv.client.range_formatting(&path, from, to, size, spaces);
                    self.ide.pending.insert((s, id), (Pending::Format, tab));
                }
            }
            if let Some(c) = a.command {
                self.run_server_command(s, &c, tab);
            }
            return;
        }
        if let Some(c) = &a.command {
            self.run_server_command(s, c, tab);
            return;
        }
        if let Some(srv) = self.server_mut(s) {
            if srv.client.can_resolve_actions() {
                let id = srv.client.resolve_action(&a.raw);
                self.ide.pending.insert((s, id), (Pending::ResolveAction, tab));
            }
        }
    }

    /// Saving with `format_on_save`: asks the format first (the save comes with its answer).
    /// False when there is nothing to format with (save now).
    pub(super) fn format_then_save(&mut self, i: usize) -> bool {
        let Some((fmt, fix)) = self.tabs.get(i).map(|t| {
            let set = self.s.for_lang(t.lang.name, t.lang.id);
            (set.format_on_save, set.code_actions_on_format.iter().find(|k| k.starts_with("source.")).cloned())
        }) else {
            return false;
        };
        if (!fmt && fix.is_none()) || self.ide.format_save.is_some() || self.tabs.get(i).is_none_or(|t| t.path.is_none() || t.virt.is_some()) {
            return false;
        }
        self.sync_tab(i);
        // First the actions (the fix-all of ESLint), by the server that has them.
        if let Some(kind) = fix {
            let t = &self.tabs[i];
            let want = if kind.ends_with(".eslint") { Some("eslint") } else { None };
            let s = t.lsp_extra.iter().copied().chain(t.lsp).find(|&s| self.server(s).is_some_and(|x| x.client.ready && x.client.can("codeActionProvider") && want.is_none_or(|w| x.spec.id == w)));
            if let Some(s) = s {
                let (tab, path, len) = (t.id, t.path.clone().unwrap_or_default(), t.doc.rope().len_chars());
                let id = self.ide.servers[s].client.code_actions(&path, 0, len, &[], Some(&kind));
                self.ide.pending.insert((s, id), (Pending::FixSave, tab));
                self.ide.format_save = Some((tab, Instant::now()));
                return true;
            }
        }
        fmt && self.format_stage(i, true)
    }

    /// The Prettier of the project of the file, started once.
    fn prettier_for(&mut self, i: usize) -> Option<PathBuf> {
        let path = self.tabs.get(i)?.path.clone()?;
        let lib = crate::core::web::prettier_of(&path)?;
        if !self.ide.prettier.get_mut(&lib).is_some_and(|p| p.alive()) {
            match crate::core::prettier::Prettier::start(&lib, self.waker.handle()) {
                Ok(p) => {
                    self.ide.prettier.insert(lib.clone(), p);
                }
                Err(e) => {
                    self.say(tr!("Não deu para iniciar o Prettier: {}", e).to_string());
                    return None;
                }
            }
        }
        Some(lib)
    }

    /// Formats the tab by the Prettier of its project; false without one.
    fn prettier_format(&mut self, i: usize, save: bool) -> bool {
        let Some(lib) = self.prettier_for(i) else { return false };
        let t = &self.tabs[i];
        let (tab, path) = (t.id, t.path.clone().unwrap_or_default());
        let root = project_root(self.root.as_deref(), &path);
        let text = t.doc.rope().to_string();
        let Some(id) = self.ide.prettier.get_mut(&lib).and_then(|p| p.format(&root, &path, &text)) else { return false };
        self.ide.prettier_wait.insert((lib, id), (tab, save));
        if save {
            self.ide.format_save = Some((tab, Instant::now()));
        }
        true
    }

    fn prettier_poll(&mut self) {
        if self.ide.prettier_wait.is_empty() {
            return;
        }
        let mut got = Vec::new();
        for (lib, p) in &mut self.ide.prettier {
            for (id, a) in p.poll() {
                got.push((lib.clone(), id, a));
            }
        }
        for (lib, id, a) in got {
            let Some((tab, save)) = self.ide.prettier_wait.remove(&(lib, id)) else { continue };
            use crate::core::prettier::Answer;
            match a {
                Answer::Text(new) => {
                    if let Some(i) = self.tab_index(tab) {
                        let edits = lsp::replace_edits(self.tabs[i].doc.rope(), &new);
                        if !edits.is_empty() {
                            self.tabs[i].doc.apply_edits(edits);
                            self.sync_tab(i);
                        }
                    }
                }
                Answer::Skip => {}
                Answer::Error(e) => self.say(format!("Prettier: {e}")),
            }
            if save {
                self.finish_format_save(tab);
            }
        }
    }

    /// The format of the save: the Prettier of the project, else the server.
    fn format_stage(&mut self, i: usize, save: bool) -> bool {
        if self.prettier_format(i, save) {
            return true;
        }
        let t = &self.tabs[i];
        let Some(s) = t.lsp.filter(|s| self.server(*s).is_some_and(|x| x.client.ready && x.client.can("documentFormattingProvider"))) else { return false };
        let (tab, path, size, spaces) = (t.id, t.path.clone().unwrap_or_default(), t.doc.tab_size, t.doc.soft_tabs);
        let id = self.ide.servers[s].client.formatting(&path, size, spaces);
        self.ide.pending.insert((s, id), (Pending::FormatSave, tab));
        self.ide.format_save = Some((tab, Instant::now()));
        true
    }

    fn finish_format_save(&mut self, tab: u64) {
        if self.ide.format_save.is_some_and(|(t, _)| t == tab) {
            self.ide.format_save = None;
            if let Some(i) = self.tab_index(tab) {
                self.save(i);
            }
        }
    }

    /// The problems of every file (Ctrl+Shift+M), in the panel at the left: errors first.
    fn show_problems(&mut self) {
        let mut hits = Vec::new();
        let mut paths: Vec<&PathBuf> = self.ide.diags.keys().collect();
        paths.sort();
        let mut all: Vec<(Severity, crate::core::search::Hit)> = Vec::new();
        for p in paths {
            let rel = self.root.as_ref().and_then(|r| p.strip_prefix(r).ok()).map(Path::to_path_buf).unwrap_or_else(|| p.clone());
            for d in &self.ide.diags[p] {
                if d.severity > Severity::Warning {
                    continue;
                }
                let kind = if d.severity == Severity::Error { tr!("Erro") } else { tr!("Aviso") };
                let text = format!("{kind}: {}", d.message.lines().next().unwrap_or(""));
                all.push((d.severity, crate::core::search::Hit { path: rel.clone(), line: d.start.0 as usize + 1, col: d.start.1 as usize + 1, text: text.chars().take(200).collect() }));
            }
        }
        all.sort_by(|a, b| a.1.path.cmp(&b.1.path).then_with(|| a.0.cmp(&b.0)).then_with(|| a.1.line.cmp(&b.1.line)));
        hits.extend(all.into_iter().map(|(_, h)| h));
        self.side = Side::Search;
        self.side_visible = true;
        self.search.query.clear();
        self.search.searched.clear();
        self.search.message = Some(if hits.is_empty() { tr!("Nenhum problema.").to_string() } else { tr!("{} problema(s)", hits.len()).to_string() });
        self.search.hits = hits;
        self.search.scroll = 0.0;
    }

    // ------------------------------------------------------------------
    // Completion
    // ------------------------------------------------------------------

    /// Asks for the completion at the cursor (Ctrl+Space, or as you type).
    fn request_completion(&mut self, trigger: Option<char>) {
        let Some((i, s)) = self.current() else { return };
        let t = &self.tabs[i];
        if t.doc.sels().len() > 1 {
            return;
        }
        let head = t.doc.primary_sel().head;
        let rope = t.doc.rope();
        let mut start = head;
        while start > 0 && word_char(rope.char(start - 1), t.lang.id) {
            start -= 1;
        }
        let (tab, path) = (t.id, t.path.clone().unwrap_or_default());
        let extras = t.lsp_extra.clone();
        let req = self.ide.servers[s].client.completion(&path, head, trigger);
        // The extra servers too (Tailwind CSS: the classes); their items join the main ones.
        let mut asked = vec![(s, req)];
        for x in extras {
            if let Some(srv) = self.ide.servers.get_mut(x).filter(|v| v.dead.is_none() && v.client.ready && v.client.can("completionProvider")) {
                asked.push((x, srv.client.completion(&path, head, trigger)));
            }
        }
        match self.ide.completion.as_mut().filter(|l| l.tab == tab && l.start == start) {
            Some(l) => {
                l.req = req;
                for (x, r) in asked {
                    match l.parts.iter_mut().find(|p| p.0 == x) {
                        Some(p) => p.1 = r,
                        None => l.parts.push((x, r, None, false)),
                    }
                }
            }
            None => {
                let parts = asked.into_iter().map(|(x, r)| (x, r, None, false)).collect();
                self.ide.completion = Some(CompletionList { server: s, tab, start, items: Vec::new(), shown: Vec::new(), sel: 0, top: 0, req, incomplete: false, resolving: None, resolved: Vec::new(), origin: Vec::new(), parts });
            }
        }
    }

    /// The completion of a file without a server (and Inserir Trecho): its snippets and words.
    pub(super) fn local_completion(&mut self, snippets_only: bool) {
        let i = self.active;
        let Some(t) = self.tabs.get(i) else { return };
        if t.doc.sels().len() > 1 {
            return;
        }
        let head = t.doc.primary_sel().head;
        let rope = t.doc.rope();
        let mut start = head;
        while start > 0 && ident(rope.char(start - 1)) {
            start -= 1;
        }
        let tab = t.id;
        let items = self.local_items(tab, start, snippets_only);
        if items.is_empty() {
            if snippets_only {
                self.say(tr!("Nenhum trecho para esta linguagem (Configurar os Trechos cria um).").to_string());
            }
            return;
        }
        let n = items.len();
        self.ide.completion = Some(CompletionList { server: usize::MAX, tab, start, items, shown: Vec::new(), sel: 0, top: 0, req: 0, incomplete: false, resolving: None, resolved: vec![true; n], origin: vec![usize::MAX; n], parts: Vec::new() });
        self.completion_follow(true);
    }

    /// What the Glove Code adds to a completion list: the snippets of the language, the Emmet
    /// abbreviation before the cursor and (without a server) the words of the file.
    pub(super) fn local_items(&mut self, tab: u64, start: usize, snippets_only: bool) -> Vec<Completion> {
        let Some(t) = self.tabs.iter().find(|t| t.id == tab) else { return Vec::new() };
        let mut out = Vec::new();
        let lang = t.lang.id;
        if self.s.snippet_completions || snippets_only {
            if !self.ide.snippets.contains_key(lang) {
                let list = crate::core::snippets::for_language(lang, &[]);
                self.ide.snippets.insert(lang, list);
            }
            for sn in &self.ide.snippets[lang] {
                let preview = glove_ui::code::parse_snippet(&sn.body, &|_| None).text;
                out.push(Completion {
                    label: sn.prefix.clone(),
                    detail: if sn.description.is_empty() { sn.name.clone() } else { sn.description.clone() },
                    insert: sn.body.clone(),
                    snippet: true,
                    kind: 15,
                    doc: format!("```\n{preview}\n```"),
                    sort: format!("~{}", sn.prefix),
                    filter: sn.prefix.clone(),
                    ..Default::default()
                });
            }
        }
        if snippets_only {
            return out;
        }
        let Some(t) = self.tabs.iter().find(|t| t.id == tab) else { return out };
        // The Emmet abbreviation before the cursor, first.
        if self.s.emmet {
            let ext = t.path.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()).unwrap_or("");
            let syn = if matches!(ext, "jsx" | "tsx") { Some(crate::core::emmet::Syntax::Jsx) } else { crate::core::emmet::syntax_of(lang) };
            if let Some(syn) = syn {
                let head = t.doc.primary_sel().head;
                let ls = t.doc.line_start(t.doc.line_of(head));
                if let Some((s0, ab)) = crate::core::emmet::abbreviation_before(&t.doc.slice(ls, head), syn) {
                    if let Some(body) = crate::core::emmet::expand(&ab, syn) {
                        let preview = glove_ui::code::parse_snippet(&body, &|_| None).text;
                        out.insert(0, Completion {
                            label: ab.clone(),
                            detail: "Emmet".into(),
                            insert: body,
                            snippet: true,
                            kind: 15,
                            doc: format!("```\n{preview}\n```"),
                            sort: "!".into(),
                            filter: ab.chars().rev().take_while(|c| ident(*c)).collect::<Vec<_>>().into_iter().rev().collect(),
                            raw: serde_json::json!({ "emmet_start": ls + s0 }),
                            ..Default::default()
                        });
                    }
                }
            }
        }
        // The words of the file (without a server).
        if self.s.word_completions && t.lsp.is_none() && t.doc.len() < 2_000_000 {
            let head = t.doc.primary_sel().head;
            let text = t.doc.text();
            let mut seen = std::collections::HashSet::new();
            let typed: String = t.doc.slice(start, head);
            let mut word = String::new();
            let mut count = 0;
            for ch in text.chars().chain(std::iter::once(' ')) {
                if ident(ch) {
                    word.push(ch);
                    continue;
                }
                if word.chars().count() >= 3 && !word.chars().next().is_some_and(|c| c.is_ascii_digit()) && word != typed && seen.insert(word.clone()) {
                    out.push(Completion { label: word.clone(), insert: word.clone(), kind: 1, sort: format!("~~{word}"), filter: word.clone(), ..Default::default() });
                    count += 1;
                    if count > 5000 {
                        break;
                    }
                }
                word.clear();
            }
        }
        out
    }

    /// The list follows the typing: filtered by the word, closed when the cursor leaves it.
    fn completion_follow(&mut self, arrived: bool) {
        let Some(list) = self.ide.completion.as_mut() else { return };
        let Some(t) = self.tabs.iter().find(|t| t.id == list.tab) else {
            self.ide.completion = None;
            return;
        };
        let head = t.doc.primary_sel().head;
        if head < list.start || t.doc.line_of(head) != t.doc.line_of(list.start.min(t.doc.len())) || t.doc.sels().len() > 1 {
            self.ide.completion = None;
            return;
        }
        let prefix: String = t.doc.rope().slice(list.start..head).to_string();
        let lang = t.lang.id;
        if !prefix.chars().all(|c| word_char(c, lang)) {
            self.ide.completion = None;
            return;
        }
        let before = list.shown.get(list.sel).copied();
        list.shown = rank(&list.items, &prefix);
        list.sel = before.and_then(|b| list.shown.iter().position(|x| *x == b)).filter(|_| !arrived).unwrap_or(0);
        list.top = list.sel.saturating_sub(ROWS - 1).min(list.top.max(list.sel.saturating_sub(ROWS - 1)));
        // Empty, and no server left to answer.
        if arrived && list.items.is_empty() && list.parts.iter().all(|p| p.2.is_some()) {
            self.ide.completion = None;
            return;
        }
        // An incomplete list is asked again as the word grows.
        if !arrived && list.incomplete {
            self.request_completion(None);
        }
    }

    fn completion_visible(&self) -> bool {
        self.ide.completion.as_ref().is_some_and(|l| !l.shown.is_empty())
    }

    fn resolve_selected(&mut self) {
        let Some(list) = self.ide.completion.as_mut() else { return };
        let Some(&idx) = list.shown.get(list.sel) else { return };
        if list.resolved.get(idx).copied().unwrap_or(true) || list.resolving.is_some() {
            return;
        }
        let raw = list.items[idx].raw.clone();
        let s = list.origin.get(idx).copied().unwrap_or(list.server);
        let Some(srv) = self.ide.servers.get_mut(s).filter(|s| s.dead.is_none()) else { return };
        if let Some(req) = srv.client.resolve(&raw) {
            let list = self.ide.completion.as_mut().unwrap();
            list.resolving = Some((req, idx));
        } else {
            let list = self.ide.completion.as_mut().unwrap();
            list.resolved[idx] = true;
        }
    }

    fn accept_completion(&mut self) {
        let Some(list) = self.ide.completion.take() else { return };
        let Some(&idx) = list.shown.get(list.sel) else { return };
        let item = list.items[idx].clone();
        let server = list.origin.get(idx).copied().unwrap_or(list.server);
        // The import and the final text may come only with the details (jdtls).
        if !list.resolved.get(idx).copied().unwrap_or(true) {
            if let Some(srv) = self.ide.servers.get_mut(server).filter(|s| s.dead.is_none()) {
                if let Some(req) = srv.client.resolve(&item.raw) {
                    self.ide.accepting = Some(Accepting { server, req, tab: list.tab, start: list.start, item, at: Instant::now() });
                    return;
                }
            }
        }
        self.apply_completion(server, list.tab, list.start, &item);
    }

    fn apply_completion(&mut self, s: usize, tab: u64, start: usize, item: &Completion) {
        let Some(i) = self.tab_index(tab) else { return };
        self.sync_tab(i);
        let utf8 = self.utf8_of(s);
        let t = &mut self.tabs[i];
        let head = t.doc.primary_sel().head;
        let rope = t.doc.rope();
        let (mut a, b) = match item.range {
            Some((rs, re)) => (lsp::char_at(rope, rs, utf8), lsp::char_at(rope, re, utf8).max(head)),
            None => (start, head),
        };
        if a > head {
            a = start.min(head);
        }
        // An Emmet abbreviation replaces from where it starts.
        if let Some(e) = item.raw.get("emmet_start").and_then(serde_json::Value::as_u64) {
            a = (e as usize).min(head);
        }
        // A snippet with fields: they are filled one by one (Tab goes to the next).
        if item.snippet && item.insert.contains('$') {
            let mut extra = Vec::new();
            let mut shift: isize = 0;
            for e in lsp::to_char_edits(rope, &item.extra, utf8) {
                if e.1 <= a {
                    shift += e.2.chars().count() as isize - (e.1 - e.0) as isize;
                    extra.push(e);
                } else if e.0 >= b {
                    extra.push(e);
                }
            }
            t.doc.break_undo();
            if !extra.is_empty() {
                let keep = t.doc.sels().to_vec();
                t.doc.apply_edits_then(extra, keep);
            }
            let (a2, b2) = ((a as isize + shift).max(0) as usize, (b as isize + shift).max(0) as usize);
            t.doc.set_sels(vec![Sel::new(a2, b2)]);
            let line = t.doc.line_of(a2);
            let cx = crate::core::snippets::Ctx { path: t.path.as_deref(), root: self.root.as_deref(), selected: String::new(), line: t.doc.line_text(line), word: String::new(), line_index: line, line_comment: t.lang.comment };
            t.doc.insert_snippet(&item.insert, &|n| crate::core::snippets::var(n, &cx));
            t.doc.break_undo();
            self.sync_tab(i);
            if let Some(c) = &item.command {
                let tab = self.tabs[i].id;
                self.run_server_command(s, c, tab);
            }
            if item.insert.contains('(') {
                self.request_signature();
            }
            return;
        }
        let (text, stop) = if item.snippet { lsp::expand_snippet(&item.insert) } else { (item.insert.clone(), None) };
        let mut edits = vec![(a, b, text.clone())];
        let mut shift: isize = 0;
        for e in lsp::to_char_edits(rope, &item.extra, utf8) {
            if e.1 <= a {
                shift += e.2.chars().count() as isize - (e.1 - e.0) as isize;
                edits.push(e);
            } else if e.0 >= b {
                edits.push(e);
            }
        }
        let base = (a as isize + shift).max(0) as usize;
        let (off, len) = stop.unwrap_or((text.chars().count(), 0));
        let sel = Sel::new(base + off, base + off + len);
        t.doc.break_undo();
        t.doc.apply_edits_then(edits, vec![sel]);
        t.doc.break_undo();
        self.sync_tab(i);
        if let Some(c) = &item.command {
            let tab = self.tabs[i].id;
            self.run_server_command(s, c, tab);
        }
        // A method call: its signature.
        if text.ends_with("()") || text.contains('(') {
            self.request_signature();
        }
    }

    // ------------------------------------------------------------------
    // Typing, the mouse, the commands
    // ------------------------------------------------------------------

    /// After the editor drew: what was typed opens or filters the list, the mouse resting
    /// asks for the hover, Ctrl+click goes to the definition.
    pub(super) fn after_editor(&mut self, ui: &mut Ui, resp: &glove_ui::CodeResponse, r: Rect) {
        self.ide.caret = Some(Caret { xy: resp.cursor_xy, lh: resp.line_h, cw: resp.char_w, r });
        let i = self.active;
        if i >= self.tabs.len() {
            return;
        }
        // A click in the text (not on a popup) closes the popups, as in the VS Code.
        let ptr = ui.pointer();
        if ui.mouse_pressed() && r.contains(ptr) && !self.ide.reserved.iter().any(|x| x.contains(ptr)) {
            self.ide.completion = None;
            self.ide.signature = None;
            self.ide.actions = None;
            self.ide.hover = None;
            self.ide.hover_wait = None;
        }
        if resp.changed {
            self.sync_tab(i);
            self.ide.hover = None;
            self.ide.hover_wait = None;
        }
        if resp.moved {
            self.ide.actions = None;
            self.ide.hover = None;
            self.completion_follow(false);
            if let Some((tab, _)) = &self.ide.signature {
                let t = &self.tabs[i];
                // Another tab, or the cursor left the line of the call.
                if *tab != t.id || t.doc.line_of(t.doc.primary_sel().head) != self.ide.sig_line {
                    self.ide.signature = None;
                }
            }
        }
        if let Some(c) = resp.typed.chars().last() {
            self.typed(c);
        }
        // The hover: the mouse rests on a word.
        let tab = self.tabs[i].id;
        // Not while a list (actions, completion, rename) is open over the text.
        let list_open = self.ide.actions.is_some() || self.ide.completion.is_some() || self.ide.rename.is_some();
        match resp.hover.filter(|_| !ui.mouse_down() && self.s.hover && !list_open) {
            Some(p) => {
                let (wa, wb) = self.tabs[i].doc.word_at(p);
                let keep = self.ide.hover.as_ref().is_some_and(|h| h.pinned || (h.tab == tab && p >= h.range.0 && p <= h.range.1));
                if !keep {
                    self.ide.hover = None;
                    let same = self.ide.hover_wait.as_ref().is_some_and(|w| w.0 == tab && w.1 >= wa && w.1 <= wb);
                    if !same {
                        self.ide.hover_wait = Some((tab, p, Instant::now(), ui.pointer()));
                    }
                }
            }
            None => {
                let over_box = self.ide.hover.as_ref().is_some_and(|h| h.pinned) || (self.ide.hover.is_some() && self.ide.reserved.iter().any(|b| b.contains(ui.pointer())));
                if !over_box {
                    self.ide.hover = None;
                }
                self.ide.hover_wait = None;
            }
        }
        if let Some((wt, p, since, at)) = self.ide.hover_wait {
            if since.elapsed() >= HOVER_WAIT {
                self.ide.hover_wait = None;
                if wt == tab {
                    self.request_hover(p, at);
                }
            }
        }
        if let Some(p) = resp.ctrl_click {
            self.request_locations("textDocument/definition", Some(p));
        }
    }

    fn typed(&mut self, c: char) {
        let Some((i, s)) = self.current() else {
            // No server: the words of the file and the snippets.
            if ident(c) && self.ide.completion.is_none() && self.s.suggest_on_type {
                self.local_completion(false);
            }
            return;
        };
        if self.tabs[i].doc.sels().len() > 1 {
            return;
        }
        let (triggers, sig_triggers) = {
            let cl = &self.ide.servers[s].client;
            (cl.completion_triggers(), cl.signature_triggers())
        };
        if triggers.contains(&c) && !c.is_whitespace() || (c == ' ' && triggers.contains(&' ') && self.word_before_is("new")) {
            self.ide.completion = None;
            self.request_completion(Some(c));
        } else if ident(c) && self.ide.completion.is_none() && self.s.suggest_on_type {
            self.request_completion(None);
        }
        if sig_triggers.contains(&c) {
            self.request_signature();
        } else if c == ')' || c == ';' {
            self.ide.signature = None;
        } else if self.ide.signature.is_some() && (c == ',' || c == '(') {
            self.request_signature();
        }
    }

    fn word_before_is(&self, w: &str) -> bool {
        let Some(t) = self.tabs.get(self.active) else { return false };
        let head = t.doc.primary_sel().head;
        let ls = t.doc.line_start(t.doc.line_of(head));
        let before: String = t.doc.rope().slice(ls..head).to_string();
        before.trim_end().rsplit(|c: char| !ident(c)).next() == Some(w)
    }

    fn request_signature(&mut self) {
        let Some((i, s)) = self.current() else { return };
        if !self.ide.servers[s].client.can("signatureHelpProvider") {
            return;
        }
        let t = &self.tabs[i];
        let (tab, path, head) = (t.id, t.path.clone().unwrap_or_default(), t.doc.primary_sel().head);
        let id = self.ide.servers[s].client.signature_help(&path, head);
        self.ide.sig_line = t.doc.line_of(head);
        self.ide.pending.insert((s, id), (Pending::Signature, tab));
    }

    fn request_hover(&mut self, p: usize, at: (f32, f32)) {
        let i = self.active;
        let Some(t) = self.tabs.get(i) else { return };
        let tab = t.id;
        let range = t.doc.word_at(p);
        // The problems there come first.
        let line = t.doc.line_of(p);
        let col = p - t.doc.line_start(line);
        let text = t.doc.line_text(line);
        let utf8 = t.lsp.map(|s| self.utf8_of(s)).unwrap_or(false);
        let mut msgs = Vec::new();
        if let Some(ds) = t.path.as_ref().and_then(|p| self.ide.diags.get(p)) {
            for d in ds {
                let (a, b) = (d.start.0 as usize, d.end.0 as usize);
                if line < a || line > b {
                    continue;
                }
                let ca = if line == a { lsp::col_to_char(&text, d.start.1, utf8) } else { 0 };
                let cb = if line == b { lsp::col_to_char(&text, d.end.1, utf8) } else { usize::MAX };
                if col >= ca && col <= cb.max(ca + 1) {
                    let src = if d.source.is_empty() { String::new() } else { format!(" ({})", d.source) };
                    msgs.push(format!("{}{src}", d.message));
                }
            }
        }
        self.ide.hover = Some(HoverBox { tab, range, at, text: msgs.join("\n\n"), pinned: false, req: 0 });
        match self.current() {
            Some((i, s)) if self.ide.servers[s].client.can("hoverProvider") => {
                let path = self.tabs[i].path.clone().unwrap_or_default();
                let id = self.ide.servers[s].client.hover(&path, p);
                self.ide.pending.insert((s, id), (Pending::Hover, tab));
                if let Some(h) = self.ide.hover.as_mut() {
                    h.req = id;
                }
            }
            _ => {
                if self.ide.hover.as_ref().is_some_and(|h| h.text.is_empty()) {
                    self.ide.hover = None;
                }
            }
        }
    }

    fn request_locations(&mut self, method: &str, at: Option<usize>) {
        let Some((i, s)) = self.current() else {
            self.no_server();
            return;
        };
        let t = &self.tabs[i];
        let (tab, path) = (t.id, t.path.clone().unwrap_or_default());
        let p = at.unwrap_or(t.doc.primary_sel().head);
        let id = self.ide.servers[s].client.locations(method, &path, p);
        let kind = if method == "textDocument/references" { Pending::References } else { Pending::Definition };
        self.ide.pending.insert((s, id), (kind, tab));
    }

    fn no_server(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let msg = match servers::for_file(t.path.as_deref().unwrap_or(Path::new("")), t.lang.id) {
            Some(spec) if !self.ide.installed(spec) => tr!("O servidor de {} não está instalado (veja a barra de status).", t.lang.label()).to_string(),
            Some(_) if t.path.is_none() => tr!("Salve o arquivo para usar o servidor da linguagem.").to_string(),
            Some(spec) => tr!("O servidor {} ainda está começando.", spec.name).to_string(),
            None => tr!("Não há servidor para {}.", t.lang.label()).to_string(),
        };
        self.say(msg);
    }

    fn goto_location(&mut self, s: usize, l: Location) {
        let Some(path) = l.path.clone() else {
            // A class of a library: its source comes from the server.
            if l.uri.starts_with("jdt://") {
                if let Some(srv) = self.server_mut(s) {
                    let id = srv.client.class_file(&l.uri);
                    let name = class_name_of_uri(&l.uri);
                    self.ide.pending.insert((s, id), (Pending::ClassFile, 0));
                    self.ide.class_title.insert((s, id), (format!("{name}.class"), l));
                }
            }
            return;
        };
        self.push_history();
        if !self.open_file(&path, None) {
            return;
        }
        let utf8 = self.utf8_of(s);
        let t = &mut self.tabs[self.active];
        let p = lsp::char_at(t.doc.rope(), l.start, utf8);
        t.doc.set_cursor(p, false);
        t.center = Some(t.doc.line_of(p));
        t.view.take_focus = true;
    }

    /// The source of a library class, in a tab of its own (read only).
    fn open_class(&mut self, s: usize, title: String, text: String, l: Location) {
        if text.is_empty() {
            self.say(tr!("O código desta classe não está disponível.").to_string());
            return;
        }
        let i = match self.tabs.iter().position(|t| t.virt.as_deref() == Some(title.as_str())) {
            Some(i) => i,
            None => {
                self.new_file();
                let i = self.active;
                let t = &mut self.tabs[i];
                t.doc.replace_all(&text);
                t.doc.take_changes();
                t.doc.mark_saved();
                t.lang = lang::by_id("java").unwrap_or(t.lang);
                t.virt = Some(title);
                t.lsp_tried = true;
                i
            }
        };
        self.push_history();
        self.active = i;
        let utf8 = self.utf8_of(s);
        let t = &mut self.tabs[i];
        let p = lsp::char_at(t.doc.rope(), l.start, utf8);
        t.doc.set_cursor(p, false);
        t.center = Some(t.doc.line_of(p));
        t.view.take_focus = true;
        // No source in the jar (nor downloaded): the decompiler wrote it.
        let head: String = t.doc.rope().slice(..t.doc.len().min(400)).to_string();
        if head.contains("decompiler") || head.contains("Decompiled") || head.contains("Fernflower") || head.contains("ource code is unavailable") {
            self.say(tr!("Fonte não encontrada: este é o código descompilado da classe.").to_string());
        }
    }

    fn show_references(&mut self, s: usize, items: &[Location]) {
        let utf8 = self.utf8_of(s);
        let mut hits = Vec::new();
        let mut cache: HashMap<PathBuf, Vec<String>> = HashMap::new();
        for l in items {
            let Some(p) = &l.path else { continue };
            let lines = cache.entry(p.clone()).or_insert_with(|| match self.tabs.iter().find(|t| t.path.as_deref() == Some(p.as_path())) {
                Some(t) => t.doc.text().lines().map(str::to_string).collect(),
                None => std::fs::read_to_string(p).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default(),
            });
            let text = lines.get(l.start.0 as usize).cloned().unwrap_or_default();
            let col = lsp::col_to_char(&text, l.start.1, utf8) + 1;
            let rel = self.root.as_ref().and_then(|r| p.strip_prefix(r).ok()).map(Path::to_path_buf).unwrap_or_else(|| p.clone());
            hits.push(crate::core::search::Hit { path: rel, line: l.start.0 as usize + 1, col, text: text.trim().chars().take(200).collect() });
        }
        let word = self.tabs.get(self.active).map(|t| {
            let (a, b) = t.doc.word_at(t.doc.primary_sel().head);
            t.doc.rope().slice(a..b).to_string()
        });
        let word = word.unwrap_or_default();
        self.side = Side::Search;
        self.side_visible = true;
        self.search.query = word.clone();
        self.search.searched = word;
        self.search.message = Some(tr!("{} referência(s)", hits.len()).to_string());
        self.search.hits = hits;
        self.search.scroll = 0.0;
    }

    pub(super) fn lsp_command(&mut self, cmd: &str) {
        match cmd {
            "lsp.complete" => {
                if self.current().is_none() {
                    self.ide.completion = None;
                    self.local_completion(false);
                    return;
                }
                self.ide.completion = None;
                self.request_completion(None);
            }
            "lsp.definition" => self.request_locations("textDocument/definition", None),
            "lsp.implementation" => self.request_locations("textDocument/implementation", None),
            "lsp.type_definition" => self.request_locations("textDocument/typeDefinition", None),
            "lsp.references" => self.request_locations("textDocument/references", None),
            "lsp.call_hierarchy" | "lsp.type_hierarchy" => {
                let Some((i, s)) = self.current() else {
                    self.no_server();
                    return;
                };
                let calls = cmd == "lsp.call_hierarchy";
                let cap = if calls { "callHierarchyProvider" } else { "typeHierarchyProvider" };
                if !self.ide.servers[s].client.can(cap) {
                    self.say(tr!("O servidor desta linguagem não dá a hierarquia.").to_string());
                    return;
                }
                let t = &self.tabs[i];
                let path = t.path.clone().unwrap_or_default();
                let utf8 = self.utf8_of(s);
                let pos = lsp::position(t.doc.rope(), t.doc.primary_sel().head, utf8);
                let method = if calls { "textDocument/prepareCallHierarchy" } else { "textDocument/prepareTypeHierarchy" };
                let id = self.ide.servers[s].client.raw_request(method, serde_json::json!({ "textDocument": { "uri": lsp::uri(&path) }, "position": { "line": pos.0, "character": pos.1 } }));
                self.ide.pending.insert((s, id), (Pending::Hier, 0));
                self.ide.hier_kind.insert((s, id), if calls { super::javaview::HierKind::Callers } else { super::javaview::HierKind::Subtypes });
            }
            "lsp.signature" => self.request_signature(),
            "lsp.hover" => {
                let (Some(t), Some(c)) = (self.tabs.get(self.active), self.ide.caret) else { return };
                let p = t.doc.primary_sel().head;
                self.request_hover(p, (c.xy.0, c.xy.1));
                if let Some(h) = self.ide.hover.as_mut() {
                    h.pinned = true;
                }
            }
            "lsp.actions" | "lsp.organize_imports" => {
                let Some((i, s)) = self.current() else {
                    self.no_server();
                    return;
                };
                let utf8 = self.utf8_of(s);
                let t = &self.tabs[i];
                let sel = t.doc.primary_sel();
                let (from, to) = if sel.is_empty() {
                    let l = t.doc.line_of(sel.head);
                    (sel.head, sel.head.max(t.doc.line_start(l)))
                } else {
                    (sel.start(), sel.end())
                };
                let line = t.doc.line_of(sel.head) as u32;
                let _ = utf8;
                let (tab, path) = (t.id, t.path.clone().unwrap_or_default());
                let organize = cmd == "lsp.organize_imports";
                // Organize the imports: the main server. The fixes: all the servers of the file,
                // each with its own problems of the line.
                let mut asked: Vec<usize> = vec![s];
                if !organize {
                    asked.extend(t.lsp_extra.iter().copied().filter(|&x| self.ide.servers.get(x).is_some_and(|v| v.dead.is_none() && v.client.ready && v.client.can("codeActionProvider"))));
                }
                let parts = self.ide.diag_parts.get(&path).cloned().unwrap_or_default();
                for &x in &asked {
                    let diags: Vec<Diagnostic> = parts.get(&x).map(|v| v.iter().filter(|d| d.start.0 <= line && d.end.0 >= line).cloned().collect()).unwrap_or_default();
                    let id = self.ide.servers[x].client.code_actions(&path, from, to, &diags, organize.then_some("source.organizeImports"));
                    self.ide.pending.insert((x, id), (Pending::Actions { auto: organize }, tab));
                }
                if !organize {
                    self.ide.action_wait = Some(ActionWait { tab, left: asked.len(), items: Vec::new(), at: Instant::now() });
                }
            }
            "lsp.format" => {
                if self.active < self.tabs.len() {
                    if self.prettier_format(self.active, false) {
                        return;
                    }
                }
                let Some((i, s)) = self.current() else {
                    self.no_server();
                    return;
                };
                if !self.ide.servers[s].client.can("documentFormattingProvider") {
                    self.say(tr!("Este servidor não formata.").to_string());
                    return;
                }
                let t = &self.tabs[i];
                let (tab, path, size, spaces) = (t.id, t.path.clone().unwrap_or_default(), t.doc.tab_size, t.doc.soft_tabs);
                let id = self.ide.servers[s].client.formatting(&path, size, spaces);
                self.ide.pending.insert((s, id), (Pending::Format, tab));
            }
            "lsp.format_selection" => {
                let Some((i, s)) = self.current() else {
                    self.no_server();
                    return;
                };
                let t = &self.tabs[i];
                let sel = t.doc.primary_sel();
                if sel.is_empty() {
                    self.lsp_command("lsp.format");
                    return;
                }
                if !self.ide.servers[s].client.can("documentRangeFormattingProvider") {
                    self.say(tr!("Este servidor não formata só uma parte do arquivo.").to_string());
                    return;
                }
                let (tab, path, size, spaces) = (t.id, t.path.clone().unwrap_or_default(), t.doc.tab_size, t.doc.soft_tabs);
                let id = self.ide.servers[s].client.range_formatting_chars(&path, sel.start(), sel.end(), size, spaces);
                self.ide.pending.insert((s, id), (Pending::Format, tab));
            }
            "lsp.rename" => {
                if self.current().is_none() {
                    self.no_server();
                    return;
                }
                let t = &self.tabs[self.active];
                let p = t.doc.primary_sel().head;
                let (a, b) = t.doc.word_at(p);
                let name: String = t.doc.rope().slice(a..b).to_string();
                if name.is_empty() {
                    return;
                }
                self.ide.rename = Some(RenameBox { tab: t.id, pos: a, name, fresh: true });
            }
            "lsp.next_problem" | "lsp.prev_problem" => {
                let Some(t) = self.tabs.get(self.active) else { return };
                let Some(ds) = t.path.as_ref().and_then(|p| self.ide.diags.get(p)) else { return };
                let mut lines: Vec<(u32, u32)> = ds.iter().map(|d| d.start).collect();
                lines.sort();
                let head = t.doc.primary_sel().head;
                let l = t.doc.line_of(head) as u32;
                let c = (head - t.doc.line_start(l as usize)) as u32;
                let next = if cmd == "lsp.next_problem" { lines.iter().find(|p| **p > (l, c)).or(lines.first()) } else { lines.iter().rev().find(|p| **p < (l, c)).or(lines.last()) };
                let utf8 = t.lsp.map(|s| self.utf8_of(s)).unwrap_or(false);
                if let Some(&(line, col)) = next {
                    self.push_history();
                    let t = &mut self.tabs[self.active];
                    let p = lsp::char_at(t.doc.rope(), (line, col), utf8);
                    t.doc.set_cursor(p, false);
                    t.center = Some(line as usize);
                }
            }
            "lsp.restart" => {
                let Some(t) = self.tabs.get(self.active) else { return };
                let Some(spec) = servers::for_file(t.path.as_deref().unwrap_or(Path::new("")), t.lang.id) else { return };
                self.restart_spec(spec);
            }
            "lsp.install" => self.install_server(),
            "lsp.problems" => self.show_problems(),
            _ => {}
        }
    }

    /// Asks the server of the tab for the symbols Go to Symbol shows (of the file, or of the
    /// project whose name matches `query`). One request at a time; a newer query waits for it.
    pub(super) fn want_symbols(&mut self, project: bool, query: &str) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(s) = t.lsp else {
            self.ide.symbols.clear();
            return;
        };
        let key = if project { format!("ws:{query}") } else { format!("doc:{}:{}", t.id, t.doc.version) };
        if self.ide.symbols_have == key || self.ide.symbols_asked.as_ref().is_some_and(|a| a.2 == key) || self.ide.symbols_asked.is_some() {
            return;
        }
        let path = t.path.clone().unwrap_or_default();
        let tab = t.id;
        let Some(srv) = self.ide.servers.get_mut(s).filter(|x| x.dead.is_none()) else { return };
        let id = if project {
            if !srv.client.can("workspaceSymbolProvider") {
                return;
            }
            srv.client.workspace_symbols(query)
        } else {
            if !srv.client.can("documentSymbolProvider") {
                return;
            }
            srv.client.document_symbols(&path)
        };
        if !key.starts_with(self.ide.symbols_have.get(..3).unwrap_or("")) {
            self.ide.symbols.clear();
        }
        self.ide.pending.insert((s, id), (Pending::Symbols, tab));
        self.ide.symbols_asked = Some((s, id, key));
    }

    /// The semantic tokens of the active tab, asked when the text rests.
    pub(super) fn sem_tick(&mut self, idle: bool) {
        if !idle {
            return;
        }
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(s) = t.lsp else { return };
        let (tab, version, path) = (t.id, t.doc.version, t.path.clone().unwrap_or_default());
        let want_sem = self.s.semantic_tokens;
        let Some(srv) = self.ide.servers.get_mut(s).filter(|x| x.dead.is_none()) else { return };
        // The regions that fold (imports, comments, blocks), for each version of the text.
        if srv.client.can("foldingRangeProvider") && self.ide.folds_asked.get(&tab) != Some(&version) {
            let id = srv.client.folding_ranges(&path);
            self.ide.folds_asked.insert(tab, version);
            self.ide.pending.insert((s, id), (Pending::Folds(version), tab));
        }
        if !want_sem || srv.client.semantic_legend().is_none() {
            return;
        }
        let set = self.ide.sem.entry(tab).or_default();
        if set.asked != Some(version) {
            let id = srv.client.semantic_tokens(&path);
            set.asked = Some(version);
            self.ide.pending.insert((s, id), (Pending::SemanticTokens, tab));
        }
    }

    /// The code lenses of the active tab: asked when the text rests, resolved when on screen.
    pub(super) fn lens_tick(&mut self, visible: (usize, usize), idle: bool) {
        if !self.s.code_lens {
            return;
        }
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(s) = t.lsp else { return };
        let (tab, version, path) = (t.id, t.doc.version, t.path.clone().unwrap_or_default());
        let Some(srv) = self.ide.servers.get_mut(s).filter(|x| x.dead.is_none() && x.client.can("codeLensProvider")) else { return };
        let set = self.ide.lenses.entry(tab).or_default();
        if idle && set.asked != Some(version) {
            let id = srv.client.code_lenses(&path);
            set.asked = Some(version);
            self.ide.pending.insert((s, id), (Pending::Lenses, tab));
            return;
        }
        let resolve = srv.client.can_resolve_lens();
        if !resolve {
            return;
        }
        let todo: Vec<usize> = set.items.iter().enumerate().filter(|(i, l)| l.title.is_none() && !set.resolving.contains(i) && (l.start.0 as usize) >= visible.0 && (l.start.0 as usize) <= visible.1).map(|(i, _)| i).take(20).collect();
        for i in todo {
            let id = srv.client.resolve_lens(&set.items[i].raw);
            set.resolving.insert(i);
            self.ide.pending.insert((s, id), (Pending::ResolveLens(i), tab));
        }
    }

    /// The text of the lenses of each line of a tab ("3 references | 1 implementation").
    pub(super) fn lens_lines(&self, tab: u64) -> HashMap<usize, Vec<String>> {
        let mut out: HashMap<usize, Vec<String>> = HashMap::new();
        if !self.s.code_lens {
            return out;
        }
        if let Some(set) = self.ide.lenses.get(&tab) {
            for l in &set.items {
                if let Some(t) = l.title.as_deref().filter(|t| !t.is_empty()) {
                    out.entry(l.start.0 as usize).or_default().push(lens_title(t));
                }
            }
        }
        out
    }

    /// A click on the `k`-th lens of a line.
    pub(super) fn run_lens(&mut self, tab: u64, line: usize, k: usize) {
        let Some(set) = self.ide.lenses.get(&tab) else { return };
        let s = set.server;
        let Some(c) = set.items.iter().filter(|l| l.start.0 as usize == line && l.title.as_deref().is_some_and(|t| !t.is_empty())).nth(k).and_then(|l| l.command.clone()) else { return };
        let name = c["command"].as_str().unwrap_or("");
        // References and implementations: the list comes in the arguments (the client shows it).
        if matches!(name, "java.show.references" | "java.show.implementations" | "editor.action.showReferences") || c["arguments"][2].is_array() {
            let items = lsp::locations(&c["arguments"][2]);
            if !items.is_empty() {
                self.show_references(s, &items);
                return;
            }
        }
        self.run_server_command(s, &c, tab);
    }

    /// Go to Symbol chose one.
    pub(super) fn goto_symbol(&mut self, i: usize, project: bool) {
        let Some(sym) = self.ide.symbols.get(i).cloned() else { return };
        let s = self.ide.symbols_server;
        self.push_history();
        if project {
            let l = Location { uri: sym.uri.clone(), path: lsp::path_of(&sym.uri), start: sym.start, end: sym.start };
            self.goto_location(s, l);
        } else if self.active < self.tabs.len() {
            let utf8 = self.ide_utf8(s).unwrap_or(false);
            let t = &mut self.tabs[self.active];
            let p = lsp::char_at(t.doc.rope(), sym.start, utf8);
            t.doc.set_cursor(p, false);
            t.center = Some(sym.start.0 as usize);
        }
    }

    /// Stops a server; the tabs of its languages start it again.
    pub(super) fn restart_spec(&mut self, spec: &'static servers::Spec) {
        {
                for s in &mut self.ide.servers {
                    if s.spec.id == spec.id && s.dead.is_none() {
                        s.client.kill();
                        s.dead = Some(String::new());
                    }
                }
                for t in &mut self.tabs {
                    if servers::for_file(t.path.as_deref().unwrap_or(Path::new("")), t.lang.id).is_some_and(|x| x.id == spec.id) {
                        t.lsp = None;
                        t.lsp_tried = false;
                    }
                    let before = t.lsp_extra.len();
                    t.lsp_extra.retain(|&x| self.ide.servers.get(x).is_some_and(|s| s.dead.is_none()));
                    if t.lsp_extra.len() != before {
                        t.extra_tried = false;
                    }
                }
                self.ide.diags.clear();
                self.ide.diag_parts.clear();
                self.say(tr!("Reiniciando {}…", spec.name).to_string());
        }
    }

    fn install_server(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(spec) = servers::for_file(t.path.as_deref().unwrap_or(Path::new("")), t.lang.id) else {
            self.say(tr!("Não há servidor para {}.", t.lang.label()).to_string());
            return;
        };
        self.install_spec(spec);
    }

    /// Installs a server in the background (one at a time; the next waits in `install_queue`).
    pub(super) fn install_spec(&mut self, spec: &'static servers::Spec) {
        if self.ide.installing.as_ref().is_some_and(|i| i.spec.id == spec.id) || self.ide.install_queue.iter().any(|s| s.id == spec.id) {
            return;
        }
        if self.ide.installing.is_some() {
            self.ide.install_queue.push(spec);
            return;
        }
        let msg = Arc::new(Mutex::new(tr!("Instalando {}…", spec.name).to_string()));
        let (tx, rx) = std::sync::mpsc::channel();
        let (m, wake) = (msg.clone(), self.waker.handle());
        std::thread::spawn(move || {
            let say = |s: String| {
                *m.lock().unwrap() = s;
                wake.wake();
            };
            let r = servers::install(spec, &say);
            let _ = tx.send(r);
            wake.wake();
        });
        self.ide.installing = Some(Installing { spec, msg, done: rx });
    }

    // ------------------------------------------------------------------
    // Keys of the popups
    // ------------------------------------------------------------------

    /// The popups take their keys before the editor (the arrows, Enter, Tab, Escape).
    pub(super) fn lsp_keys(&mut self, ui: &mut Ui, taken: &mut Vec<String>) {
        let keys: Vec<String> = ui.keys().iter().map(|k| k.combo.clone()).collect();
        for k in keys {
            if self.completion_visible() {
                let list = self.ide.completion.as_mut().unwrap();
                let n = list.shown.len();
                let took = match k.as_str() {
                    "Down" => {
                        list.sel = (list.sel + 1) % n;
                        true
                    }
                    "Up" => {
                        list.sel = (list.sel + n - 1) % n;
                        true
                    }
                    "Page_Down" | "Next" => {
                        list.sel = (list.sel + ROWS).min(n - 1);
                        true
                    }
                    "Page_Up" | "Prior" => {
                        list.sel = list.sel.saturating_sub(ROWS);
                        true
                    }
                    // Tab goes down the list and Shift+Tab up (`"completion_tab": "next"`), or
                    // Tab accepts as in the VS Code (`"accept"`).
                    "Tab" if !self.s.completion_tab_accepts => {
                        list.sel = (list.sel + 1) % n;
                        true
                    }
                    "Shift+Tab" | "Shift+ISO_Left_Tab" if !self.s.completion_tab_accepts => {
                        list.sel = (list.sel + n - 1) % n;
                        true
                    }
                    "Return" | "Tab" | "KP_Enter" => {
                        self.accept_completion();
                        true
                    }
                    "Escape" => {
                        self.ide.completion = None;
                        true
                    }
                    _ => false,
                };
                if took {
                    if let Some(list) = self.ide.completion.as_mut() {
                        if list.sel < list.top {
                            list.top = list.sel;
                        } else if list.sel >= list.top + ROWS {
                            list.top = list.sel + 1 - ROWS;
                        }
                    }
                    taken.push(k);
                    continue;
                }
            }
            if let Some(a) = self.ide.actions.as_mut() {
                let n = a.items.len();
                let took = match k.as_str() {
                    "Down" => {
                        a.sel = (a.sel + 1) % n;
                        true
                    }
                    "Up" => {
                        a.sel = (a.sel + n - 1) % n;
                        true
                    }
                    "Return" | "KP_Enter" => {
                        let a = self.ide.actions.take().unwrap();
                        let (s, tab) = (a.servers.get(a.sel).copied().unwrap_or(usize::MAX), a.tab);
                        if let Some(x) = a.items.into_iter().nth(a.sel) {
                            self.run_action(s, tab, x);
                        }
                        true
                    }
                    "Escape" => {
                        self.ide.actions = None;
                        true
                    }
                    _ => false,
                };
                if took {
                    taken.push(k);
                    continue;
                }
            }
            if k == "Escape" && (self.ide.hover.is_some() || self.ide.signature.is_some()) {
                self.ide.hover = None;
                self.ide.signature = None;
                taken.push(k);
            }
        }
    }

    // ------------------------------------------------------------------
    // Drawing
    // ------------------------------------------------------------------

    pub(super) fn lsp_popups(&mut self, ui: &mut Ui, ch: Chrome, dark: bool) {
        self.ide.reserved.clear();
        let Some(c) = self.ide.caret else { return };
        let tab = self.tabs.get(self.active).map(|t| t.id);
        if self.ide.signature.as_ref().is_some_and(|s| Some(s.0) == tab) {
            ui.unreserved(|ui| self.draw_signature(ui, c, ch, dark));
        }
        if self.ide.hover.as_ref().is_some_and(|h| Some(h.tab) == tab) {
            ui.unreserved(|ui| self.draw_hover(ui, c, ch, dark));
        }
        if self.completion_visible() && self.ide.completion.as_ref().map(|l| l.tab) == tab {
            self.resolve_selected();
            ui.unreserved(|ui| self.draw_completion(ui, c, ch, dark));
        }
        if self.ide.actions.as_ref().is_some_and(|a| Some(a.tab) == tab) {
            ui.unreserved(|ui| self.draw_actions(ui, c, ch, dark));
        }
        if self.ide.rename.is_some() {
            ui.unreserved(|ui| self.draw_rename(ui, c, ch, dark));
        }
    }

    fn draw_completion(&mut self, ui: &mut Ui, c: Caret, ch: Chrome, dark: bool) {
        let px = (self.font_size * 0.95).max(11.0);
        let row = (px * 1.65).round();
        let (head, start) = {
            let list = self.ide.completion.as_ref().unwrap();
            let t = &self.tabs[self.active];
            (t.doc.primary_sel().head, list.start)
        };
        let list = self.ide.completion.as_ref().unwrap();
        let n = list.shown.len().min(ROWS);
        let mut label_w: f32 = 0.0;
        let mut detail_w: f32 = 0.0;
        for &idx in list.shown.iter().take(60) {
            let it = &list.items[idx];
            label_w = label_w.max(self.mono.measure(&it.label, px, false));
            detail_w = detail_w.max(ui.fonts.measure(&it.detail, 11.5, false).min(220.0));
        }
        let w = (label_w + detail_w + 64.0).clamp(280.0, 640.0);
        let h = n as f32 * row + 6.0;
        let (win_w, win_h) = (ui.c.w, ui.c.h);
        let mut x = c.xy.0 - head.saturating_sub(start) as f32 * c.cw - 30.0;
        x = x.clamp(0.0, (win_w - w - 4.0).max(0.0));
        let mut y = c.xy.1 + c.lh + 2.0;
        if y + h > win_h - STATUS_H && c.xy.1 - h - 2.0 > c.r.y {
            y = c.xy.1 - h - 2.0;
        }
        let r = Rect::new(x, y, w, h);
        panel(ui, r, ch, dark);
        self.ide.reserved.push(r);
        let sel_bg = if dark { rgba(4, 57, 94, 255) } else { rgba(214, 232, 252, 255) };
        let mut clicked = None;
        let (top, sel) = (list.top, list.sel);
        let rows: Vec<(usize, Completion)> = list.shown.iter().enumerate().skip(top).take(n).map(|(k, &idx)| (k, list.items[idx].clone())).collect();
        for (row_i, (k, it)) in rows.iter().enumerate() {
            let ry = y + 3.0 + row_i as f32 * row;
            let rr = Rect::new(x + 3.0, ry, w - 6.0, row);
            let hit = ui.hit(rr);
            if *k == sel {
                ui.c.fill(rrect(rr.x, rr.y, rr.w, rr.h, 4.0), &solid(sel_bg));
            } else if hit.hover {
                ui.c.fill(rrect(rr.x, rr.y, rr.w, rr.h, 4.0), &solid(ch.row_hover));
            }
            if hit.clicked {
                clicked = Some(*k);
            }
            let (letter, color) = kind_badge(it.kind);
            let bs = (row - 6.0).min(16.0);
            let by = ry + (row - bs) / 2.0;
            ui.c.fill(rrect(x + 9.0, by, bs, bs, 3.0), &solid(color));
            let lw = ui.fonts.measure(&letter.to_string(), 10.5, true);
            ui.fonts.draw(ui.c, &letter.to_string(), x + 9.0 + (bs - lw) / 2.0, by + bs - 4.0, 10.5, true, rgba(255, 255, 255, 255));
            let base = ry + row / 2.0 + px * 0.35;
            let text_col = if it.deprecated { ch.dim } else { ch.text };
            let detail = ui.fonts.ellipsize(&it.detail, 11.5, false, (w - label_w - 70.0).clamp(0.0, 240.0));
            let dw = ui.fonts.measure(&detail, 11.5, false);
            let label = self.mono.ellipsize(&it.label, px, false, w - 44.0 - dw - 12.0);
            self.mono.draw(ui.c, &label, x + 32.0, base, px, false, text_col);
            if it.deprecated {
                let lw = self.mono.measure(&label, px, false);
                ui.c.fill_rect(x + 32.0, base - px * 0.3, lw, 1.0, &solid(ch.dim));
            }
            ui.fonts.draw(ui.c, &detail, x + w - 10.0 - dw, base, 11.5, false, ch.dim);
        }
        // The documentation of the chosen one, at its side.
        let doc = list.shown.get(sel).map(|&i| {
            let it = &list.items[i];
            let mut d = String::new();
            if !it.detail.is_empty() && it.detail.chars().count() > 30 {
                d.push_str(&format!("```\n{}\n```\n", it.detail));
            }
            d.push_str(&it.doc);
            d
        });
        if let Some(doc) = doc.filter(|d| !d.trim().is_empty()) {
            let mut dw: f32 = 380.0;
            // At the right of the list (narrower when the room is less, as in the mide); else
            // at its left, under it, or none.
            let right = win_w - (x + w + 6.0) - 8.0;
            let (dx, dy) = if right >= 220.0 {
                dw = dw.min(right);
                (x + w + 6.0, y)
            } else if x - dw - 6.0 >= 0.0 {
                (x - dw - 6.0, y)
            } else if y > c.xy.1 && y + h + 6.0 + 60.0 < win_h - STATUS_H {
                (x, y + h + 6.0)
            } else {
                (-1.0, 0.0)
            };
            // No room that leaves the list and the line free: no documentation.
            if dx >= 0.0 {
                let room = if dy > y { ((win_h - STATUS_H - dy - 14.0) / 17.0) as usize } else { 14 };
                let rect = self.draw_doc(ui, &doc, dx, dy, dw, room.clamp(2, 14), ch, dark);
                self.ide.reserved.push(rect);
            }
        }
        if let Some(k) = clicked {
            if let Some(l) = self.ide.completion.as_mut() {
                l.sel = k;
            }
            self.accept_completion();
            if let Some(t) = self.tabs.get_mut(self.active) {
                t.view.take_focus = true;
            }
        }
    }

    /// A box with a documentation in Markdown (code in the editor's font). Returns its place.
    #[allow(clippy::too_many_arguments)]
    fn draw_doc(&mut self, ui: &mut Ui, text: &str, x: f32, y: f32, w: f32, max_lines: usize, ch: Chrome, dark: bool) -> Rect {
        let px = 12.0;
        let mpx = (self.font_size * 0.9).max(11.0);
        let mut lines: Vec<(String, bool)> = Vec::new();
        for (l, code) in md_lines(text) {
            if code {
                lines.push((self.mono.ellipsize(&l, mpx, false, w - 20.0), true));
            } else if l.is_empty() {
                lines.push((String::new(), false));
            } else {
                for part in wrap(ui.fonts, &l, px, w - 20.0) {
                    lines.push((part, false));
                }
            }
            if lines.len() >= max_lines {
                break;
            }
        }
        lines.truncate(max_lines);
        let lh = 17.0;
        let h = lines.len() as f32 * lh + 14.0;
        let r = Rect::new(x, y, w, h);
        panel(ui, r, ch, dark);
        let code_col = if dark { rgba(220, 200, 150, 255) } else { rgba(120, 60, 20, 255) };
        for (k, (l, code)) in lines.iter().enumerate() {
            let base = y + 7.0 + k as f32 * lh + 12.5;
            if *code {
                self.mono.draw(ui.c, l, x + 10.0, base, mpx, false, code_col);
            } else {
                ui.fonts.draw(ui.c, l, x + 10.0, base, px, false, ch.text);
            }
        }
        r
    }

    fn draw_hover(&mut self, ui: &mut Ui, c: Caret, ch: Chrome, dark: bool) {
        let Some(h) = &self.ide.hover else { return };
        if h.text.trim().is_empty() {
            return;
        }
        let (text, at) = (h.text.clone(), h.at);
        let mpx = (self.font_size * 0.9).max(11.0);
        let natural = md_lines(&text).iter().map(|(l, code)| if *code { self.mono.measure(l, mpx, false) } else { ui.fonts.measure(l, 12.0, false) }).fold(120.0_f32, f32::max) + 22.0;
        let w = natural.min(560.0).min(ui.c.w - 8.0);
        let lines = md_lines(&text).len().min(18) as f32;
        let est_h = lines * 17.0 + 14.0;
        let line_top = c.r.y + (((at.1 - c.r.y) / c.lh).floor() * c.lh);
        let x = (at.0 - 20.0).clamp(0.0, (ui.c.w - w - 4.0).max(0.0));
        let y = if line_top - est_h - 4.0 > c.r.y { line_top - est_h - 4.0 } else { line_top + c.lh + 4.0 };
        let r = self.draw_doc(ui, &text, x, y, w, 18, ch, dark);
        self.ide.reserved.push(r);
    }

    fn draw_signature(&mut self, ui: &mut Ui, c: Caret, ch: Chrome, dark: bool) {
        let Some((_, sig)) = &self.ide.signature else { return };
        let sig = sig.clone();
        let px = (self.font_size * 0.9).max(11.0);
        let chars: Vec<char> = sig.label.chars().collect();
        let (a, b) = sig.active.unwrap_or((0, 0));
        let pre: String = chars[..a.min(chars.len())].iter().collect();
        let act: String = chars[a.min(chars.len())..b.min(chars.len())].iter().collect();
        let post: String = chars[b.min(chars.len())..].iter().collect();
        let full_w = self.mono.measure(&sig.label, px, false);
        let w = (full_w + 20.0).min(ui.c.w - 8.0);
        let doc_line = md_lines(&sig.doc).into_iter().find(|l| !l.0.is_empty()).map(|l| l.0);
        let h = if doc_line.is_some() { 46.0 } else { 26.0 };
        let x = (c.xy.0 - 20.0).clamp(0.0, (ui.c.w - w - 4.0).max(0.0));
        let y = if c.xy.1 - h - 4.0 > c.r.y { c.xy.1 - h - 4.0 } else { c.xy.1 + c.lh + 4.0 };
        let r = Rect::new(x, y, w, h);
        panel(ui, r, ch, dark);
        self.ide.reserved.push(r);
        let base = y + 17.5;
        let mut cx = x + 10.0;
        self.mono.draw(ui.c, &pre, cx, base, px, false, ch.text);
        cx += self.mono.measure(&pre, px, false);
        let accent = if dark { rgba(110, 170, 255, 255) } else { rgba(0, 92, 197, 255) };
        self.mono.draw(ui.c, &act, cx, base, px, true, accent);
        cx += self.mono.measure(&act, px, true);
        self.mono.draw(ui.c, &post, cx, base, px, false, ch.text);
        if let Some(d) = doc_line {
            let d = ui.fonts.ellipsize(&d, 11.5, false, w - 20.0);
            ui.fonts.draw(ui.c, &d, x + 10.0, y + 37.0, 11.5, false, ch.dim);
        }
    }

    fn draw_actions(&mut self, ui: &mut Ui, c: Caret, ch: Chrome, dark: bool) {
        let row = 24.0;
        // Below the line, or over it when there is more room there; never on it.
        let below = ui.c.h - STATUS_H - (c.xy.1 + c.lh + 2.0) - 4.0;
        let above = c.xy.1 - 2.0 - 4.0;
        let space = below.max(above);
        let fit = (((space - 6.0) / row) as usize).clamp(1, 14);
        let Some(a) = self.ide.actions.as_mut() else { return };
        if a.sel < a.top {
            a.top = a.sel;
        } else if a.sel >= a.top + fit {
            a.top = a.sel + 1 - fit;
        }
        let titles: Vec<(String, bool)> = a.items.iter().map(|x| (x.title.clone(), x.preferred)).collect();
        let (sel, top) = (a.sel, a.top);
        let w = titles.iter().map(|t| ui.fonts.measure(&t.0, 12.5, false)).fold(200.0_f32, f32::max).min(560.0) + 40.0;
        let n = titles.len().min(fit);
        let h = n as f32 * row + 6.0;
        let x = c.xy.0.clamp(0.0, (ui.c.w - w - 4.0).max(0.0));
        let y = if below >= h || below >= above { c.xy.1 + c.lh + 2.0 } else { c.xy.1 - h - 2.0 };
        let r = Rect::new(x, y, w, h);
        panel(ui, r, ch, dark);
        self.ide.reserved.push(r);
        let sel_bg = if dark { rgba(4, 57, 94, 255) } else { rgba(214, 232, 252, 255) };
        let mut chosen = None;
        for (k, (title, preferred)) in titles.iter().enumerate().skip(top).take(n) {
            let rr = Rect::new(x + 3.0, y + 3.0 + (k - top) as f32 * row, w - 6.0, row);
            let hit = ui.hit(rr);
            if k == sel {
                ui.c.fill(rrect(rr.x, rr.y, rr.w, rr.h, 4.0), &solid(sel_bg));
            } else if hit.hover {
                ui.c.fill(rrect(rr.x, rr.y, rr.w, rr.h, 4.0), &solid(ch.row_hover));
            }
            if hit.clicked {
                chosen = Some(k);
            }
            if *preferred {
                ui.fonts.draw(ui.c, "★", rr.x + 7.0, rr.y + 16.5, 11.0, false, rgba(230, 180, 60, 255));
            }
            let t = ui.fonts.ellipsize(title, 12.5, false, w - 40.0);
            ui.fonts.draw(ui.c, &t, rr.x + 24.0, rr.y + 16.5, 12.5, false, ch.text);
        }
        if let Some(k) = chosen {
            let a = self.ide.actions.take().unwrap();
            let (s, tab) = (a.servers.get(k).copied().unwrap_or(usize::MAX), a.tab);
            if let Some(x) = a.items.into_iter().nth(k) {
                self.run_action(s, tab, x);
            }
        }
    }

    fn draw_rename(&mut self, ui: &mut Ui, c: Caret, ch: Chrome, dark: bool) {
        let w = 300.0;
        let x = (c.xy.0 - 10.0).clamp(0.0, (ui.c.w - w - 4.0).max(0.0));
        let y = c.xy.1 + c.lh + 4.0;
        let r = Rect::new(x, y, w, 50.0);
        panel(ui, r, ch, dark);
        self.ide.reserved.push(r);
        ui.fonts.draw(ui.c, tr!("Renomear (Enter confirma, Esc cancela)"), x + 10.0, y + 15.0, 11.0, false, ch.dim);
        let Some(rb) = self.ide.rename.as_mut() else { return };
        let fresh = std::mem::take(&mut rb.fresh);
        let n = rb.name.chars().count();
        let (_, enter) = if fresh { ui.text_field_in_selected(Rect::new(x + 8.0, y + 21.0, w - 16.0, 22.0), &mut rb.name, true, 0..n) } else { ui.text_field_in(Rect::new(x + 8.0, y + 21.0, w - 16.0, 22.0), &mut rb.name, false) };
        let escape = ui.keys().iter().any(|k| k.combo == "Escape");
        if escape || enter {
            let rb = self.ide.rename.take().unwrap();
            if let Some(t) = self.tabs.get_mut(self.active) {
                t.view.take_focus = true;
            }
            if enter && !rb.name.trim().is_empty() {
                if let Some(i) = self.tab_index(rb.tab) {
                    self.sync_tab(i);
                    if let (Some(s), Some(p)) = (self.tabs[i].lsp, self.tabs[i].path.clone()) {
                        if let Some(srv) = self.server_mut(s) {
                            let id = srv.client.rename(&p, rb.pos, rb.name.trim());
                            self.ide.pending.insert((s, id), (Pending::Rename, rb.tab));
                        }
                    }
                }
            }
        }
    }

    /// The rename box has the keyboard (the editor must not take the typing).
    pub(super) fn lsp_modal(&self) -> bool {
        self.ide.rename.is_some()
    }

    // ------------------------------------------------------------------
    // Status bar
    // ------------------------------------------------------------------

    /// What the status bar shows of the servers: the problem of the cursor line (left), and
    /// the items (the problems of the file, the work of the server, the install offer).
    pub(super) fn lsp_status(&self) -> (Option<String>, Vec<(String, &'static str)>) {
        let mut items = Vec::new();
        let Some(t) = self.tabs.get(self.active) else { return (None, items) };
        let mut line_msg = None;
        if let Some(ds) = t.path.as_ref().and_then(|p| self.ide.diags.get(p)) {
            let errors = ds.iter().filter(|d| d.severity == Severity::Error).count();
            let warnings = ds.iter().filter(|d| d.severity == Severity::Warning).count();
            if errors + warnings > 0 {
                let mut parts = Vec::new();
                if errors > 0 {
                    parts.push(tr!("{} erro(s)", errors).to_string());
                }
                if warnings > 0 {
                    parts.push(tr!("{} aviso(s)", warnings).to_string());
                }
                items.push((parts.join(" · "), "lsp.next_problem"));
            }
            let line = t.doc.line_of(t.doc.primary_sel().head) as u32;
            line_msg = ds.iter().filter(|d| d.start.0 <= line && d.end.0 >= line).min_by_key(|d| d.severity).map(|d| d.message.lines().next().unwrap_or("").to_string());
        }
        if let Some(ins) = &self.ide.installing {
            items.push((ins.msg.lock().map(|m| m.clone()).unwrap_or_default(), ""));
        } else if let Some(spec) = servers::for_file(t.path.as_deref().unwrap_or(Path::new("")), t.lang.id).filter(|_| t.path.is_some() && t.virt.is_none() && self.s.lsp) {
            match t.lsp.and_then(|s| self.server(s)) {
                Some(srv) => {
                    if let Some((_, p)) = srv.progress.last() {
                        let p: String = p.chars().take(60).collect();
                        items.push((p, ""));
                    }
                }
                None if !self.ide.installed(spec) => {
                    let label = if matches!(spec.install, servers::Install::Manual(_)) { tr!("{}: sem servidor", t.lang.label()).to_string() } else { tr!("Instalar o servidor de {}", t.lang.label()).to_string() };
                    items.push((label, "lsp.install"));
                }
                None => {}
            }
        }
        (line_msg, items)
    }
}

/// The details that came with `completionItem/resolve` over the item of the list.
fn merge_resolved(it: &mut Completion, r: Completion) {
    if !r.doc.is_empty() {
        it.doc = r.doc;
    }
    if !r.detail.is_empty() {
        it.detail = r.detail;
    }
    if !r.extra.is_empty() {
        it.extra = r.extra;
    }
    if r.range.is_some() {
        it.range = r.range;
        it.insert = r.insert;
        it.snippet = r.snippet;
    } else if r.insert != r.label && !r.insert.is_empty() {
        it.insert = r.insert;
        it.snippet = r.snippet;
    }
    if r.command.is_some() {
        it.command = r.command;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(label: &str, sort: &str) -> Completion {
        Completion { label: label.into(), filter: label.into(), sort: sort.into(), insert: label.into(), ..Default::default() }
    }

    #[test]
    fn classes_of_jdt_addresses() {
        assert_eq!(class_name_of_uri("jdt://contents/java.base/java.lang/Object.class?=minha-api/%2Fusr%2Flib"), "Object");
        assert_eq!(class_name_of_uri("jdt://contents/x.jar/a.b/Outer$Inner.class?=p"), "Outer$Inner");
        assert_eq!(class_name_of_uri("jdt://contents/x?=minha-api/%3Cjava.lang%28Object.class"), "Object");
    }

    #[test]
    fn ranking() {
        let items = vec![item("toString", "3"), item("ArrayList", "2"), item("arrayCopy", "1"), item("asList", "4"), item("forEach", "5")];
        let exact = vec![item("Listener", "1"), item("List", "2")];
        assert_eq!(rank(&exact, "List"), vec![1, 0]);
        let r = rank(&items, "arr");
        assert_eq!(r, vec![2, 1]);
        let r = rank(&items, "Arr");
        assert_eq!(r, vec![1, 2]);
        // Letters in order, at the start of the words.
        let r = rank(&items, "aL");
        assert_eq!(items[r[0]].label, "asList");
        // Nothing typed (after a dot): the server's order.
        assert_eq!(rank(&items, ""), vec![2, 1, 0, 3, 4]);
    }

    #[test]
    fn markdown_of_the_docs() {
        let l = md_lines("```java\nString s\n```\n\n---\n\nReturns the **length** of [this](http://x) `string`.\n\n\n");
        assert_eq!(l, vec![("String s".into(), true), ("".into(), false), ("Returns the length of this string.".into(), false)]);
        let l = md_lines("An ordered collection. More\nformally, lists.\n\nSource: *Java 21*\n* **Parameters:**\n  item");
        assert_eq!(l[0].0, "An ordered collection. More formally, lists.");
        assert_eq!(l[2].0, "Source: Java 21");
        assert_eq!(l[3].0, "• Parameters:");
        assert_eq!(strip_emphasis("snake_case and _it_"), "snake_case and it");
    }

    #[test]
    fn roots() {
        let d = std::env::temp_dir().join(format!("glove-code-root-{}", std::process::id()));
        std::fs::create_dir_all(d.join("app/src/main/java")).unwrap();
        std::fs::write(d.join("app/pom.xml"), "").unwrap();
        let f = d.join("app/src/main/java/A.java");
        assert_eq!(project_root(None, &f), d.join("app"));
        assert_eq!(project_root(Some(&d), &f), d);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn underlines() {
        let d = Diagnostic { start: (2, 4), end: (2, 8), severity: Severity::Error, message: String::new(), source: String::new(), code: String::new(), raw: serde_json::Value::Null };
        let mut st = LineStyle::default();
        diag_underlines(&[d.clone()], 2, "    List x;", false, true, &mut st);
        assert_eq!((st.underlines[0].0, st.underlines[0].1), (4, 8));
        let mut st = LineStyle::default();
        let empty = Diagnostic { start: (0, 11), end: (0, 11), ..d };
        diag_underlines(&[empty], 0, "int x = 10;", false, true, &mut st);
        assert_eq!((st.underlines[0].0, st.underlines[0].1), (10, 11));
    }
}

#[cfg(test)]
mod edit_tests {
    use glove_ui::code::CodeDoc;

    #[test]
    fn a_rename_keeps_the_cursor_on_its_line() {
        let mut d = CodeDoc::new("String nome = 1;\nf(nome);\n");
        d.set_cursor(9, false);
        d.apply_edits(vec![(7, 11, "texto".into()), (19, 23, "texto".into())]);
        assert_eq!(d.text(), "String texto = 1;\nf(texto);\n");
        assert_eq!(d.line_of(d.primary_sel().head), 0);
    }
}

/// The identifiers of a text and where each starts (in chars), in order.
impl CodeApp {
    /// The command that runs a class with its run configuration (VM, arguments, environment, JDK).
    pub(super) fn run_command_for(&self, class: &str, root: &Path, cp: &[String], mp: &[String]) -> String {
        let confs = crate::core::runconf::RunConfigs::load(root);
        let rc = confs.for_class(class).cloned().unwrap_or_default();
        let java = rc.java().unwrap_or_else(java_program);
        format!("{}{}", rc.env_prefix(), java::run_command_with(&java, cp, mp, class, &rc.vm_words(), &rc.arg_words()))
    }

    /// The classpath of Maven arrived: with what jdtls gave (the classes of the project first).
    pub(super) fn run_wait_poll(&mut self) {
        let Some((rx, ..)) = &self.ide.run_wait else { return };
        let Ok(maven) = rx.try_recv() else { return };
        let Some((_, class, root, mut cp, mp)) = self.ide.run_wait.take() else { return };
        match maven {
            // The folders of the project from jdtls (target/classes), the jars from Maven: those of
            // jdtls have the scope test and lack the scope runtime.
            Some(jars) => {
                cp.retain(|e| Path::new(e).is_dir());
                for j in jars {
                    if !cp.contains(&j) {
                        cp.push(j);
                    }
                }
            }
            None => self.say(tr!("O Maven não disse as dependências de execução; rodando com as do servidor do Java.").to_string()),
        }
        let cmd = self.run_command_for(&class, &root, &cp, &mp);
        self.ide.run_queue = Some((root, cmd));
    }
}

/// A folder of the compiled tests (Maven, Gradle, the Eclipse of Gradle).
fn is_test_output(e: &str) -> bool {
    let e = e.trim_end_matches('/');
    e.ends_with("/target/test-classes") || e.ends_with("/build/classes/java/test") || e.ends_with("/build/classes/kotlin/test") || e.ends_with("/build/resources/test") || e.ends_with("/bin/test")
}

/// The classpath of a class of the main code without the classes of the tests: jdtls gives
/// `target/test-classes` even for the `runtime` scope, and then a configuration of the tests
/// (the `MysqlTestApplication` of the spring-petclinic) starts with the application.
fn without_test_output(cp: Vec<String>, class: &str) -> Vec<String> {
    let test_dir = is_test_output;
    let file = format!("{}.class", class.replace('.', "/"));
    // A class of the tests runs with them.
    if cp.iter().any(|e| test_dir(e) && Path::new(e).join(&file).is_file()) {
        return cp;
    }
    cp.into_iter().filter(|e| !test_dir(e)).collect()
}

/// The character at an offset in UTF-16 units (as the servers count).
fn char_of_utf16(text: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in text.chars().enumerate() {
        if n >= units {
            return i;
        }
        n += c.len_utf16();
    }
    text.chars().count()
}

fn identifiers(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut start = 0;
    for (i, c) in text.chars().enumerate() {
        if ident(c) {
            if cur.is_empty() {
                start = i;
            }
            cur.push(c);
        } else if !cur.is_empty() {
            if !cur.chars().next().is_some_and(|f| f.is_ascii_digit()) {
                out.push((start, std::mem::take(&mut cur)));
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        out.push((start, cur));
    }
    out
}

/// The lines (in the text after the edit) that an edit of a file writes.
fn generated_lines(edit: &WorkspaceEdit, path: Option<PathBuf>) -> Option<(u32, u32)> {
    let path = path?;
    let edits = &edit.files.iter().find(|(p, _)| *p == path || p.as_os_str().is_empty())?.1;
    let mut edits: Vec<&lsp::TextEdit> = edits.iter().collect();
    edits.sort_by_key(|e| e.start);
    // Each edit moves the lines of those after it.
    let (mut shift, mut from, mut to) = (0i64, u32::MAX, 0u32);
    for e in edits {
        let added = e.text.matches('\n').count() as i64;
        let removed = e.end.0 as i64 - e.start.0 as i64;
        let start = (e.start.0 as i64 + shift).max(0) as u32;
        from = from.min(start);
        to = to.max(start + added as u32);
        shift += added - removed;
    }
    (from != u32::MAX).then_some((from, to))
}

/// The ▶ of the gutter, as last drawn: (rect, line, what it runs).
#[derive(Default)]
pub(super) struct RunGutter {
    pub rects: Vec<(Rect, java::RunMark)>,
    cache: Option<(u64, u64, Vec<(usize, java::RunMark)>)>,
    /// The text changed at this version and time: the marks are made again when it rests.
    changed: Option<(u64, u64, std::time::Instant)>,
}

/// Over this size (in chars), a file has no ▶ (reading it all at each change costs frames).
const RUN_MARKS_MAX: usize = 4_000_000;

/// The `java` that runs the project: the one of JAVA_HOME, else the one in the PATH.
/// The class of a `jdt://` address: `jdt://contents/rt.jar/java.lang/Object.class?…` and the
/// handle form (`…%3Cjava.lang%28Object.class`) are both `Object`.
fn class_name_of_uri(uri: &str) -> String {
    let mut d = String::new();
    let b = uri.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&uri[i + 1..i + 3], 16) {
                d.push(x as char);
                i += 3;
                continue;
            }
        }
        d.push(b[i] as char);
        i += 1;
    }
    let end = d.rfind(".class").unwrap_or(d.len());
    let start = d[..end].rfind(['/', '(', '<', '=', '[']).map(|x| x + 1).unwrap_or(0);
    d[start..end].to_string()
}

fn java_program() -> String {
    if let Some(h) = std::env::var_os("JAVA_HOME") {
        let j = PathBuf::from(h).join("bin/java");
        if j.is_file() {
            return j.display().to_string();
        }
    }
    "java".into()
}

impl CodeApp {
    /// Run (F5 / Ctrl+F5) the class of the tab, or the class with `main` of the project; Test
    /// runs the tests of the class (or of the project) with Maven or Gradle.
    /// Run or Test of a whole project (the menu of the project in the tree). Java for now: the
    /// tests by Maven or Gradle; Run, the Spring Boot application or the main of the open file.
    pub(super) fn project_run(&mut self, root: &Path, test: bool) {
        let Some((build, broot)) = java::build_of(&root.join("x")) else {
            self.say(tr!("Executar e Testar o projeto: abra um arquivo dele e use F5 ou Ctrl+Shift+F10.").to_string());
            return;
        };
        self.save_all_quiet();
        let t = java::tool(build, &broot);
        let cmd = if test {
            java::test_command(build, &broot, None)
        } else {
            let spring = std::fs::read_to_string(broot.join("pom.xml")).or_else(|_| std::fs::read_to_string(broot.join("build.gradle"))).or_else(|_| std::fs::read_to_string(broot.join("build.gradle.kts"))).is_ok_and(|t| t.contains("spring-boot"));
            match build {
                java::Build::Maven if spring => Some(format!("{t} spring-boot:run")),
                java::Build::Gradle if spring => Some(format!("{t} bootRun")),
                java::Build::Gradle => Some(format!("{t} run")),
                _ => None,
            }
        };
        match cmd {
            Some(c) => self.ide.run_queue = Some((broot, c)),
            None if !test => self.java_run(false),
            None => self.say(tr!("Os testes rodam pelo Maven ou pelo Gradle: este projeto não usa nenhum dos dois.").to_string()),
        }
    }

    /// Executar and Testar: the Java of the project, or the file in its language (Rust, Go,
    /// Python, Node, C…).
    pub(super) fn run_any(&mut self, test: bool) {
        let i = self.active;
        if let Some(t) = self.tabs.get(i).filter(|t| t.virt.is_none()) {
            if let Some(path) = t.path.clone().filter(|p| !p.extension().is_some_and(|e| e == "java")) {
                let text = t.doc.text();
                if let Some((dir, cmd)) = crate::core::runner::command(&path, &text, t.lang.id, test) {
                    if t.doc.modified() && !self.save(i) {
                        return;
                    }
                    self.ide.run_queue = Some((dir, cmd));
                    return;
                }
                if java::build_of(&path).is_none() {
                    let msg = if test { tr!("Não sei testar arquivos de {}.", t.lang.name) } else { tr!("Não sei executar arquivos de {}.", t.lang.name) };
                    self.say(msg);
                    return;
                }
            }
        }
        self.java_run(test);
    }

    pub(super) fn java_run(&mut self, test: bool) {
        let i = self.active;
        let Some(path) = self.tabs.get(i).and_then(|t| t.path.clone()) else {
            self.say(tr!("Abra um arquivo do projeto para executar.").to_string());
            return;
        };
        if self.tabs[i].doc.modified() && !self.save(i) {
            return;
        }
        let Some((build, root)) = java::build_of(&path).or_else(|| self.root.clone().filter(|r| r.join("src").is_dir()).map(|r| (java::Build::Eclipse, r))) else {
            self.say(tr!("Não achei o projeto Java deste arquivo (pom.xml, build.gradle ou .classpath).").to_string());
            return;
        };
        let text = self.tabs[i].doc.text();
        let is_java = path.extension().is_some_and(|e| e == "java");
        if test {
            let class = (is_java && text.contains("@Test")).then(|| java::class_of(&text, &path));
            match java::test_command(build, &root, class.as_deref()) {
                Some(cmd) => self.ide.run_queue = Some((root, cmd)),
                None => self.say(tr!("Os testes rodam pelo Maven ou pelo Gradle: este projeto não usa nenhum dos dois.").to_string()),
            }
            return;
        }
        // The class to run: this one if it has main, else the first of the project.
        let (class, file) = match is_java.then(|| java::main_of(&text, &path)).flatten() {
            Some(c) => (c, path.clone()),
            None => {
                let src = if build == java::Build::Eclipse { root.join("src") } else { root.join("src/main/java") };
                match java::find_main(&src) {
                    Some(f) => {
                        let t = std::fs::read_to_string(&f).unwrap_or_default();
                        (java::class_of(&t, &f), f)
                    }
                    None => {
                        self.say(tr!("Nenhuma classe com main neste projeto.").to_string());
                        return;
                    }
                }
            }
        };
        self.java_launch(i, class, file, build, root, &text);
    }

    /// Runs `class` (whose source is `file`) of the project of the tab `i`.
    fn java_launch(&mut self, i: usize, class: String, file: PathBuf, build: java::Build, root: PathBuf, text: &str) {
        let server = self.tabs[i].lsp.or_else(|| self.java_server());
        let tab = self.tabs[i].id;
        self.java_launch_with(server, tab, class, file, build, root, text);
    }

    /// The Java language server that is ready (for the views that have no tab).
    pub(super) fn java_server(&self) -> Option<usize> {
        self.ide.servers.iter().position(|srv| srv.dead.is_none() && srv.client.ready && srv.client.runs("java.project.getClasspaths"))
    }

    /// Runs the class with `main` of `file` (the JAVA view: the Spring application).
    pub(super) fn java_launch_file(&mut self, file: &Path) {
        self.save_all_quiet();
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let Some((build, root)) = java::build_of(file) else { return };
        let class = java::class_of(&text, file);
        let server = self.java_server();
        self.java_launch_with(server, 0, class, file.to_path_buf(), build, root, &text);
    }

    /// Asks the children of a node of the hierarchy.
    pub(super) fn hier_expand(&mut self, idx: usize) {
        let Some(h) = &self.jview.hier else { return };
        let (s, kind) = (h.server, h.kind);
        let Some(item) = h.nodes.get(idx).map(|n| n.item.clone()) else { return };
        let Some(srv) = self.ide.servers.get_mut(s).filter(|x| x.dead.is_none()) else { return };
        let id = srv.client.raw_request(kind.method(), serde_json::json!({ "item": item }));
        self.ide.pending.insert((s, id), (Pending::Hier, idx as u64 + 1));
        self.ide.hier_kind.insert((s, id), kind);
    }

    /// The destinations of the Move window arrived.
    fn move_items(&mut self, v: &serde_json::Value) {
        if let Some(w) = self.ide.move_new.as_mut().or(self.movewin.as_mut()) {
            w.set_items(v);
        }
        self.ide.redraw_dialogs = true;
    }

    /// The Move window asks the classes with a name, or moves to the destination chosen.
    pub(super) fn move_search(&mut self, query: &str) {
        let Some(w) = &self.movewin else { return };
        let (s, tab) = (w.server, w.tab);
        let project = w.project.clone();
        if let Some(srv) = self.server_mut(s) {
            let id = srv.client.raw_request("java/searchSymbols", serde_json::json!({ "query": query, "projectName": project, "sourceOnly": true }));
            self.ide.pending.insert((s, id), (Pending::MoveDest, tab));
        }
    }

    /// A refactoring of jdtls (`java/getRefactorEdit`): its edit comes like a Move's.
    pub(super) fn refactor_edit(&mut self, s: usize, tab: u64, command: &str, context: serde_json::Value, arguments: serde_json::Value) {
        self.save_all_quiet();
        let (size, spaces) = self.tab_index(tab).map(|i| (self.tabs[i].doc.tab_size, self.tabs[i].doc.soft_tabs)).unwrap_or((4, true));
        if let Some(srv) = self.server_mut(s) {
            let id = srv.client.raw_request("java/getRefactorEdit", serde_json::json!({ "command": command, "context": context, "options": { "tabSize": size, "insertSpaces": spaces }, "commandArguments": arguments }));
            self.ide.pending.insert((s, id), (Pending::MoveEdit, tab));
        }
    }

    pub(super) fn move_to(&mut self, w: super::movewin::MoveWin, mut destination: serde_json::Value) {
        let (s, tab) = (w.server, w.tab);
        self.save_all_quiet();
        // A new package: its folder first; the server sees it, then the move goes.
        if destination.get("glove-new").is_some() {
            if let Some(dir) = destination["uri"].as_str().and_then(lsp::path_of) {
                let _ = std::fs::create_dir_all(&dir);
                self.files_changed(&[(dir, 1)]);
            }
            if let Some(o) = destination.as_object_mut() {
                o.remove("glove-new");
            }
            self.ide.move_later = Some((Instant::now(), w, destination));
            return;
        }
        if let Some(srv) = self.server_mut(s) {
            let id = srv.client.raw_request("java/move", serde_json::json!({ "moveKind": w.move_kind, "sourceUris": w.source_uris, "params": w.params, "destination": destination, "updateReferences": true }));
            self.ide.pending.insert((s, id), (Pending::MoveEdit, tab));
        }
    }

    /// A node of the hierarchy that is a class of a library.
    pub(super) fn open_hier_item(&mut self, item: &serde_json::Value) {
        let Some(s) = self.jview.hier.as_ref().map(|h| h.server) else { return };
        let pos = |v: &serde_json::Value| (v["line"].as_u64().unwrap_or(0) as u32, v["character"].as_u64().unwrap_or(0) as u32);
        let uri = item["uri"].as_str().unwrap_or("").to_string();
        let r = &item["selectionRange"];
        let l = Location { path: lsp::path_of(&uri), uri, start: pos(&r["start"]), end: pos(&r["end"]) };
        self.goto_location(s, l);
    }

    /// The hierarchy the other way, from its root.
    pub(super) fn hier_switch(&mut self, kind: super::javaview::HierKind) {
        let Some(h) = &mut self.jview.hier else { return };
        if h.kind == kind {
            return;
        }
        let roots: Vec<serde_json::Value> = h.nodes.iter().filter(|n| n.depth_is_root()).map(|n| n.item.clone()).collect();
        let s = h.server;
        for idx in self.jview.hier_start(s, kind, &roots) {
            self.hier_expand(idx);
        }
    }

    /// A class of a library from the JAVA view: the server says where it is (a `jdt://`).
    pub(super) fn open_library_class(&mut self, fqn: &str) {
        let Some(s) = self.java_server() else {
            self.say(tr!("O servidor do Java ainda não está pronto.").to_string());
            return;
        };
        let name = fqn.rsplit('.').next().unwrap_or(fqn).to_string();
        if let Some(srv) = self.server_mut(s) {
            let id = srv.client.raw_request("workspace/symbol", serde_json::json!({ "query": name }));
            self.ide.pending.insert((s, id), (Pending::ClassSym, 0));
            self.ide.class_ctx.insert((s, id), fqn.to_string());
        }
    }

    /// The libraries of the project, for the JAVA view.
    pub(super) fn ask_libraries(&mut self) {
        let Some(s) = self.java_server() else {
            // Again when the server is ready.
            self.jview.libs_asked = false;
            return;
        };
        let Some(root) = self.root.clone() else { return };
        let id = self.ide.servers[s].client.command("java.project.getClasspaths", serde_json::json!([lsp::uri(&root), "{\"scope\":\"test\"}"]));
        self.ide.pending.insert((s, id), (Pending::Libs, 0));
    }

    #[allow(clippy::too_many_arguments)]
    fn java_launch_with(&mut self, server: Option<usize>, tab: u64, class: String, file: PathBuf, build: java::Build, root: PathBuf, text: &str) {
        // With the language server: java with the classpath it knows (as the VS Code does).
        if let Some(s) = server.filter(|s| self.ide.servers.get(*s).is_some_and(|srv| srv.client.ready && srv.client.runs("java.project.getClasspaths"))) {
            let id = self.ide.servers[s].client.command("java.project.getClasspaths", serde_json::json!([lsp::uri(&file), "{\"scope\":\"runtime\"}"]));
            self.ide.pending.insert((s, id), (Pending::Classpath, tab));
            self.ide.run_info.insert((s, id), (class, root));
            self.say(tr!("Executando {}…", class_short(&self.ide.run_info, s, id)).to_string());
            return;
        }
        let tool = java::tool(build, &root);
        let spring = text.contains("@SpringBootApplication") || std::fs::read_to_string(&file).is_ok_and(|t| t.contains("@SpringBootApplication"));
        let confs = crate::core::runconf::RunConfigs::load(&root);
        let rc = confs.for_class(&class).cloned().unwrap_or_default();
        let (env, opts) = (rc.env_prefix(), rc.build_options(build == java::Build::Gradle));
        let cmd = match build {
            java::Build::Maven if spring => format!("{env}{tool} spring-boot:run{opts}"),
            java::Build::Maven => format!("{env}{tool} -q compile exec:java -Dexec.mainClass={class}{opts}"),
            java::Build::Gradle if spring => format!("{}{tool} bootRun{opts}", rc.gradle_env()),
            java::Build::Gradle => format!("{}{tool} run{opts}", rc.gradle_env()),
            java::Build::Eclipse => {
                let vm: String = rc.vm_words().iter().map(|v| format!(" {}", java::sh_quote(v))).collect();
                let args: String = rc.arg_words().iter().map(|v| format!(" {}", java::sh_quote(v))).collect();
                format!("mkdir -p bin && javac -d bin -cp 'lib/*' $(find src -name '*.java') && {env}{}{vm} -cp 'bin:lib/*' {class}{args}", rc.java().unwrap_or_else(java_program))
            }
        };
        self.ide.run_queue = Some((root, cmd));
    }
}

fn class_short(info: &HashMap<(usize, u64), (String, PathBuf)>, s: usize, id: u64) -> String {
    info.get(&(s, id)).map(|(c, _)| c.rsplit('.').next().unwrap_or(c).to_string()).unwrap_or_default()
}

impl CodeApp {
    /// `format_on_paste`: the server formats the text just pasted (when it formats a part of
    /// a file; quietly nothing otherwise).
    pub(super) fn format_pasted(&mut self, from: usize, to: usize) {
        let Some((i, s)) = self.current() else { return };
        if to <= from || !self.ide.servers[s].client.can("documentRangeFormattingProvider") {
            return;
        }
        let t = &self.tabs[i];
        let (tab, path, size, spaces) = (t.id, t.path.clone().unwrap_or_default(), t.doc.tab_size, t.doc.soft_tabs);
        let id = self.ide.servers[s].client.range_formatting_chars(&path, from, to, size, spaces);
        self.ide.pending.insert((s, id), (Pending::Format, tab));
    }

    /// The ▶ in the gutter of a Java file (as in the IntelliJ): beside `main`, the class with
    /// tests and each `@Test`. A click runs it.
    /// The colors of the file (the CSS, the classes of the Tailwind): a swatch in the gutter of
    /// each line that has one (as in the IntelliJ); a click opens the panel Cores, and the color
    /// chosen is written by the server the way the file writes it.
    pub(super) fn color_gutter(&mut self, ui: &mut Ui, r: Rect, resp: &glove_ui::CodeResponse) {
        self.ide.color_rects.clear();
        let i = self.active;
        let Some(t) = self.tabs.get(i) else { return };
        let Some(path) = t.path.clone() else { return };
        let (tab, version) = (t.id, t.doc.version);
        let servers: Vec<usize> = t.lsp.into_iter().chain(t.lsp_extra.iter().copied()).filter(|&s| self.server(s).is_some_and(|x| x.client.ready && x.client.can("colorProvider"))).collect();
        if servers.is_empty() {
            return;
        }
        // Asked again once the typing rests (the old swatches stay meanwhile).
        let stale = self.ide.colors.as_ref().is_none_or(|c| c.0 != tab || c.1 != version);
        if stale && self.ide.colors_wait.is_empty() {
            let rested = match self.ide.colors_changed {
                Some((t0, v0, at)) if t0 == tab && v0 == version => at.elapsed() >= Duration::from_millis(400),
                _ => {
                    self.ide.colors_changed = Some((tab, version, Instant::now()));
                    self.ide.colors.as_ref().is_none_or(|c| c.0 != tab)
                }
            };
            if rested {
                self.sync_tab(i);
                let keep = self.ide.colors.take().filter(|c| c.0 == tab).map(|c| c.2).unwrap_or_default();
                self.ide.colors = Some((tab, version, keep));
                for s in servers {
                    let id = self.ide.servers[s].client.document_color(&path);
                    self.ide.colors_wait.push((s, id));
                }
            } else {
                ui.wake_after(Duration::from_millis(420));
            }
        }
        self.ide.color_rects.clear();
        let Some((ctab, _, items)) = self.ide.colors.as_ref() else { return };
        if *ctab != tab {
            return;
        }
        let mut rects = Vec::new();
        let lh = resp.line_h;
        let old = Self::clip(ui, r);
        let mut clicked = None;
        let mut done_lines: Vec<u32> = Vec::new();
        for (s, a, b, c) in items {
            if done_lines.contains(&a.0) {
                continue;
            }
            let Some(&(_, y)) = resp.line_y.iter().find(|(l, _)| *l == a.0 as usize) else { continue };
            done_lines.push(a.0);
            let sz = (lh * 0.55).clamp(8.0, 12.0);
            let sr = Rect::new(r.x + 4.0, y + (lh - sz) / 2.0, sz, sz);
            let hr = Rect::new(r.x, y, sz + 8.0, lh);
            rects.push(hr);
            let hit = ui.unreserved(|ui| ui.hit(hr));
            let col = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            // A checkerboard under a color with alpha.
            if c[3] < 1.0 {
                ui.c.fill(rrect(sr.x, sr.y, sr.w, sr.h, 2.0), &solid(rgba(255, 255, 255, 255)));
                ui.c.fill(rrect(sr.x, sr.y, sr.w / 2.0, sr.h / 2.0, 0.0), &solid(rgba(200, 200, 200, 255)));
                ui.c.fill(rrect(sr.x + sr.w / 2.0, sr.y + sr.h / 2.0, sr.w / 2.0, sr.h / 2.0, 0.0), &solid(rgba(200, 200, 200, 255)));
            }
            ui.c.fill(rrect(sr.x, sr.y, sr.w, sr.h, 2.0), &solid(rgba(col(c[0]), col(c[1]), col(c[2]), col(c[3]))));
            ui.c.stroke(rrect(sr.x + 0.5, sr.y + 0.5, sr.w - 1.0, sr.h - 1.0, 2.0), &solid(rgba(0, 0, 0, if hit.hover { 200 } else { 90 })), 1.0);
            if hit.clicked {
                clicked = Some((*s, *a, *b, *c));
            }
        }
        ui.c.set_clip(old);
        self.ide.color_rects = rects;
        if let Some((s, a, b, c)) = clicked {
            let col = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let rgb = (col(c[0]), col(c[1]), col(c[2]));
            let mut panel = glove_ui::ColorPanel::new(rgb);
            panel.open = true;
            let utf8 = self.utf8_of(s);
            let rope = self.tabs[i].doc.rope();
            let text = rope.slice(lsp::char_at(rope, a, utf8)..lsp::char_at(rope, b, utf8).max(lsp::char_at(rope, a, utf8))).to_string();
            let prefix = if text.starts_with('#') { "#".to_string() } else { text.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().trim_end_matches('a').to_string() };
            self.ide.color_edit = Some(ColorEdit { tab, server: s, start: a, end: b, alpha: c[3], panel, written: rgb, req: None, prefix });
        }
        self.color_panel(ui);
    }

    fn color_panel(&mut self, ui: &mut Ui) {
        let Some(e) = self.ide.color_edit.as_mut() else { return };
        ui.unreserved(|ui| ui.color_panel(&mut e.panel));
        // The editor under it does not take its clicks (the next frame on).
        if let Some(pr) = e.panel.rect(ui.c.w, ui.c.h) {
            self.ide.color_rects.push(pr);
        }
        if !e.panel.open || self.tabs.get(self.active).is_none_or(|t| t.id != e.tab) {
            self.ide.color_edit = None;
            return;
        }
        if e.panel.rgb != e.written && e.req.is_none() {
            let (r, g, b) = e.panel.rgb;
            e.written = e.panel.rgb;
            let c = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, e.alpha];
            let (s, start, end) = (e.server, e.start, e.end);
            let Some(path) = self.tabs[self.active].path.clone() else { return };
            self.sync_tab(self.active);
            if let Some(srv) = self.ide.servers.get_mut(s).filter(|x| x.dead.is_none()) {
                let id = srv.client.color_presentation(&path, start, end, c);
                if let Some(e) = self.ide.color_edit.as_mut() {
                    e.req = Some(id);
                }
            }
        }
    }

    pub(super) fn run_gutter(&mut self, ui: &mut Ui, r: Rect, resp: &glove_ui::CodeResponse) {
        self.ide.gutter.rects.clear();
        let i = self.active;
        let Some(t) = self.tabs.get(i) else { return };
        let Some(path) = t.path.clone() else { return };
        if t.virt.is_some() {
            return;
        }
        let is_java = path.extension().is_some_and(|e| e == "java");
        let version = t.doc.version;
        let g = &mut self.ide.gutter;
        let stale = g.cache.as_ref().is_none_or(|(id, v, _)| *id != t.id || *v != version);
        // The same tab, changed: once the typing rests (the old marks stay until then).
        let same_tab = g.cache.as_ref().is_some_and(|(id, _, _)| *id == t.id);
        let rested = match g.changed {
            Some((id, v, at)) if id == t.id && v == version => at.elapsed() >= Duration::from_millis(350),
            _ => {
                g.changed = Some((t.id, version, std::time::Instant::now()));
                false
            }
        };
        if stale && same_tab && !rested {
            ui.wake_after(Duration::from_millis(360));
        }
        if stale && (!same_tab || rested) {
            if t.doc.len() > RUN_MARKS_MAX {
                self.ide.gutter.cache = Some((t.id, version, Vec::new()));
                return;
            }
            let text = t.doc.text();
            let marks = if is_java {
                java::run_marks(&text, &path)
            } else {
                // The other languages: the main, each test, the tests of a module.
                crate::core::runner::marks(&path, &text, t.lang.id).into_iter().map(|m| (m.line, java::RunMark::Other(m))).collect()
            };
            self.ide.gutter.cache = Some((t.id, version, marks));
        }
        let marks = self.ide.gutter.cache.as_ref().map(|c| c.2.clone()).unwrap_or_default();
        if marks.is_empty() {
            return;
        }
        let lh = resp.line_h;
        let scroll = t.view.scroll_y;
        let (first, last) = resp.visible;
        let green = rgba(46, 160, 67, 255);
        let mut clicked = None;
        let old = Self::clip(ui, r);
        let _ = (first, last, scroll);
        for (line, mark) in marks {
            // Where the view drew the line (folds and wrap move it).
            let Some(&(_, y)) = resp.line_y.iter().find(|(l, _)| *l == line) else { continue };
            let s = (lh * 0.5).clamp(8.0, 12.0);
            let hit_r = Rect::new(r.x, y, s + 6.0, lh);
            let hit = ui.unreserved(|ui| ui.hit(hit_r));
            if hit.hover {
                ui.c.fill(rrect(hit_r.x + 1.0, y + 1.0, hit_r.w - 1.0, lh - 2.0, 3.0), &solid(rgba(128, 128, 128, 50)));
            }
            let (x0, cy) = (r.x + 4.0, y + lh / 2.0);
            let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
            pb.move_to(x0, cy - s / 2.0);
            pb.line_to(x0 + s * 0.85, cy);
            pb.line_to(x0, cy + s / 2.0);
            pb.close();
            // A test that failed in the last run is red (as in the IntelliJ).
            let failed = |key: &str| matches!(self.jview.results.get(key), Some(crate::core::jproject::Outcome::Failed { .. }));
            let red = match &mark {
                java::RunMark::Test(c, m) => failed(&format!("{c}#{m}")),
                java::RunMark::Tests(c) => self.jview.results.keys().any(|k| k.strip_prefix(c.as_str()).is_some_and(|r| r.starts_with('#')) && failed(k)),
                _ => false,
            };
            let green = if red { rgba(215, 58, 73, 255) } else { green };
            ui.c.fill(pb.finish(), &solid(green));
            if matches!(&mark, java::RunMark::Tests(_)) || matches!(&mark, java::RunMark::Other(m) if m.kind == crate::core::runner::Kind::Tests) {
                // Two triangles: all the tests of the class.
                let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                pb.move_to(x0 + 3.0, cy - s / 2.0);
                pb.line_to(x0 + 3.0 + s * 0.85, cy);
                pb.line_to(x0 + 3.0, cy + s / 2.0);
                pb.close();
                ui.c.fill(pb.finish(), &solid(Color::from_rgba8((green.red() * 255.0) as u8, (green.green() * 255.0) as u8, (green.blue() * 255.0) as u8, 140)));
            }
            if hit.clicked {
                clicked = Some(mark.clone());
            }
            self.ide.gutter.rects.push((hit_r, mark));
        }
        ui.c.set_clip(old);
        if let Some(m) = clicked {
            self.run_mark(m);
        }
    }

    /// The lamp at the left of a line with problems (as in the Eclipse): its color says the
    /// worst one (error, warning, information); a click asks for the quick fixes of the line
    /// and the mouse over it shows the messages.
    pub(super) fn diag_gutter(&mut self, ui: &mut Ui, r: Rect, resp: &glove_ui::CodeResponse) {
        self.ide.lamps.clear();
        let i = self.active;
        let Some(t) = self.tabs.get(i) else { return };
        let Some(diags) = t.path.as_ref().and_then(|p| self.ide.diags.get(p)) else { return };
        if diags.is_empty() {
            return;
        }
        // The worst problem of each line on screen, and its messages.
        let mut lines: std::collections::BTreeMap<usize, (u8, Vec<String>, u32)> = std::collections::BTreeMap::new();
        for d in diags {
            let line = d.start.0 as usize;
            if !resp.line_y.iter().any(|(l, _)| *l == line) {
                continue;
            }
            let rank = match d.severity {
                lsp::Severity::Error => 3,
                lsp::Severity::Warning => 2,
                lsp::Severity::Info => 1,
                lsp::Severity::Hint => 0,
            };
            let e = lines.entry(line).or_insert((0, Vec::new(), d.start.1));
            if rank > e.0 || e.1.is_empty() {
                e.0 = e.0.max(rank);
            }
            e.1.push(d.message.lines().next().unwrap_or("").to_string());
        }
        let lh = resp.line_h;
        let old = Self::clip(ui, r);
        let mut clicked = None;
        for (line, (rank, msgs, col)) in lines {
            if rank == 0 {
                continue;
            }
            let Some(&(_, y)) = resp.line_y.iter().find(|(l, _)| *l == line) else { continue };
            // Beside the ▶ when the line has one.
            let has_run = self.ide.gutter.rects.iter().any(|(rr, _)| (rr.y - y).abs() < 0.5);
            let x = r.x + if has_run { 17.0 } else { 4.0 };
            let s = (lh * 0.75).clamp(11.0, 17.0);
            let hit_r = Rect::new(x - 2.0, y, s + 4.0, lh);
            self.ide.lamps.push(hit_r);
            let hit = ui.unreserved(|ui| ui.hit(hit_r));
            if hit.hover {
                ui.c.fill(rrect(hit_r.x, y + 1.0, hit_r.w, lh - 2.0, 3.0), &solid(rgba(128, 128, 128, 50)));
                ui.tooltip(hit_r, &msgs.join("\n"));
                ui.set_cursor(glove_ui::ui::Cursor::Hand);
            }
            let col_rgb = match rank {
                3 => rgba(215, 58, 73, 255),
                2 => rgba(214, 152, 18, 255),
                _ => rgba(52, 120, 220, 255),
            };
            // The lamp: a round bulb over a small base.
            let cx = x + s / 2.0;
            let top = y + (lh - s) / 2.0;
            let rb = s * 0.36;
            ui.c.fill(glove_ui::paint::draw::circle(cx, top + rb + 0.5, rb), &solid(col_rgb));
            ui.c.fill_rect(cx - rb * 0.55, top + rb * 1.75, rb * 1.1, s * 0.16, &solid(col_rgb));
            ui.c.fill_rect(cx - rb * 0.42, top + rb * 1.75 + s * 0.2, rb * 0.84, s * 0.12, &solid(col_rgb));
            // The shine.
            ui.c.fill(glove_ui::paint::draw::circle(cx - rb * 0.35, top + rb * 0.75, rb * 0.28), &solid(rgba(255, 255, 255, 150)));
            if hit.clicked {
                clicked = Some((line, col));
            }
        }
        ui.c.set_clip(old);
        if let Some((line, col)) = clicked {
            if let Some(t) = self.tabs.get_mut(i) {
                let ls = t.doc.line_start(line);
                let p = (ls + col as usize).min(t.doc.line_end(line));
                t.doc.set_cursor(p, false);
            }
            self.lsp_command("lsp.actions");
        }
    }

    fn run_mark(&mut self, m: java::RunMark) {
        let i = self.active;
        let Some(path) = self.tabs.get(i).and_then(|t| t.path.clone()) else { return };
        if self.tabs[i].doc.modified() && !self.save(i) {
            return;
        }
        if let java::RunMark::Other(m) = m {
            self.ide.run_queue = Some((m.dir, m.cmd));
            return;
        }
        let Some((build, root)) = java::build_of(&path).or_else(|| self.root.clone().filter(|r| r.join("src").is_dir()).map(|r| (java::Build::Eclipse, r))) else {
            self.say(tr!("Não achei o projeto Java deste arquivo (pom.xml, build.gradle ou .classpath).").to_string());
            return;
        };
        let filter = match m {
            java::RunMark::Main(class) => {
                let text = self.tabs[i].doc.text();
                self.java_launch(i, class, path, build, root, &text);
                return;
            }
            java::RunMark::Tests(c) => c,
            java::RunMark::Test(c, method) => format!("{c}#{method}"),
            java::RunMark::Other(_) => return,
        };
        match java::test_command(build, &root, Some(&filter)) {
            Some(cmd) => self.ide.run_queue = Some((root, cmd)),
            None => self.say(tr!("Os testes rodam pelo Maven ou pelo Gradle: este projeto não usa nenhum dos dois.").to_string()),
        }
    }
}

impl CodeApp {
    /// The Generate window chose: the server writes the code.
    pub(super) fn generate_chosen(&mut self, server: usize, tab: u64, method: &str, params: serde_json::Value) {
        if let Some(srv) = self.server_mut(server) {
            let id = srv.client.raw_request(method, params);
            self.ide.pending.insert((server, id), (Pending::GenEdit, tab));
        }
    }
}
