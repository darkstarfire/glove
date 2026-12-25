//! The window of the Glove Code: the file tree at the left, the tabs and the editor, the
//! find bar and the command box over it, the status bar at the bottom. It only draws and
//! reads keys; what it does lives in `crate::core` and in the code editor of the kit.

pub mod commands;
mod agent;
mod findbar;
mod trace;
mod generate;
mod ide;
mod javaview;
mod movewin;
mod serverswin;
mod storewin;
mod fontwin;
mod fileicons;
mod changesig;
mod editing;
mod newproj;
mod palette;
mod preview;
mod prefs;
mod runwin;
mod tabbar;
mod tree;

use crate::core::cli::{self, Request};
use crate::core::colorizer::{Colorizer, LineSpans, Waker};
use crate::core::find::Query;
use crate::core::highlight;
use crate::core::lang::{self, Language};
use crate::core::session::Session;
use crate::core::settings::{self, Autosave, Settings, ThemeMode};
use crate::core::watch::Watch;
use findbar::FindBar;
use glove_config::tr;
use glove_ui::code::{Change, CodeDoc, Sel};
use glove_ui::menu::{Menu, MenuItem};
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::paint::{Color, Fonts};
use glove_ui::{AlertKind, Choice, CodeColors, CodeLook, CodeViewState, Decorate, FileBrowser, LineStyle, Rect, Ui, TAB_STRIP_H};
use palette::{Mode, Outcome, Palette, Pick};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use tree::Tree;

/// The commands the window keeps while the terminal has the keyboard.
const TERM_COMMANDS: &[&str] = &["agent.toggle", "agent.stop", "palette", "quick_open", "view.terminal", "terminal.new", "view.sidebar", "view.explorer", "search.project", "tab.next", "tab.prev", "file.save_all", "app.quit", "settings", "go.line"];

/// Files bigger than this do not open (the editor would hold several copies).
const MAX_FILE: u64 = 256 * 1024 * 1024;
/// The `virt` of the tab of a picture (drawn by its preview, not as text).
const PICTURE: &str = "\u{1}picture";
const STATUS_H: f32 = 22.0;
const ROW_H: f32 = 22.0;
const BLINK: Duration = Duration::from_millis(530);

/// One open file.
struct Tab {
    id: u64,
    path: Option<PathBuf>,
    /// "Sem título-N" for a new file.
    untitled: usize,
    doc: CodeDoc,
    view: CodeViewState,
    lang: &'static Language,
    spans: LineSpans,
    colored: u64,
    asked: Option<(u64, Instant)>,
    crlf: bool,
    mtime: Option<SystemTime>,
    /// Clients of `gcode -w` waiting for this tab to close.
    waiters: Vec<UnixStream>,
    /// The file changed on disk while it had changes here (ask once).
    conflict: bool,
    /// A line to center when the editor is drawn (its height is known then).
    center: Option<usize>,
    /// The language server that follows this file, and whether it was looked for.
    lsp: Option<usize>,
    lsp_tried: bool,
    /// The extra servers of the file (ESLint, Tailwind CSS) and whether they were looked for.
    lsp_extra: Vec<usize>,
    extra_tried: bool,
    /// A class of a library opened from the server (read only): its title.
    virt: Option<String>,
    /// What the `.editorconfig` files say about it.
    ec: crate::core::editorconfig::Props,
}

impl Tab {
    /// The name of the file (or of the virtual tab), without the mark of modified.
    fn name(&self) -> String {
        match (&self.path, &self.virt) {
            (_, Some(v)) if v != PICTURE => v.clone(),
            (Some(p), _) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            (None, _) => tr!("Sem título-{}", self.untitled).to_string(),
        }
    }

    fn title(&self) -> String {
        let name = match (&self.path, &self.virt) {
            (_, Some(v)) if v != PICTURE => return v.clone(),
            (Some(p), _) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            (None, _) => tr!("Sem título-{}", self.untitled).to_string(),
        };
        if self.doc.modified() {
            format!("● {name}")
        } else {
            name
        }
    }
}

/// The colors of a theme for the parts around the editor.
#[derive(Clone, Copy)]
struct Chrome {
    side_bg: Color,
    border: Color,
    text: Color,
    dim: Color,
    row_sel: Color,
    row_hover: Color,
    status_bg: Color,
    status_text: Color,
    /// The color of the system for what is active (the line under the active tab).
    accent: Color,
    /// The background of the editor (the active tab has it).
    editor_bg: Color,
    /// The background of the strip of the tabs.
    strip_bg: Color,
}

impl Chrome {
    fn new(dark: bool, accent: Color) -> Self {
        if dark {
            Self {
                side_bg: rgba(37, 38, 41, 255),
                border: rgba(18, 18, 20, 255),
                text: rgba(208, 210, 214, 255),
                dim: rgba(130, 134, 140, 255),
                row_sel: rgba(38, 79, 120, 255),
                row_hover: rgba(255, 255, 255, 14),
                status_bg: rgba(28, 29, 31, 255),
                status_text: rgba(180, 183, 188, 255),
                accent,
                editor_bg: CodeColors::dark().bg,
                strip_bg: rgba(37, 38, 41, 255),
            }
        } else {
            Self {
                side_bg: rgba(243, 244, 246, 255),
                border: rgba(214, 216, 220, 255),
                text: rgba(36, 38, 42, 255),
                dim: rgba(118, 122, 128, 255),
                row_sel: rgba(204, 224, 250, 255),
                row_hover: rgba(0, 0, 0, 12),
                status_bg: rgba(236, 237, 240, 255),
                status_text: rgba(70, 74, 80, 255),
                accent,
                editor_bg: CodeColors::light().bg,
                strip_bg: rgba(243, 244, 246, 255),
            }
        }
    }
}

/// What the alert being shown is about.
enum Ask {
    /// Close the tab with unsaved changes.
    CloseTab(u64),
    /// Close the window: the tabs with changes, one by one.
    Quit,
    /// The file changed on disk while it had changes here.
    Reload(u64),
}

enum SheetFor {
    OpenFile,
    OpenFolder,
    AddFolder,
    SaveAs(u64, bool),
}

/// An inline name field in the tree (new file, new folder, rename).
struct Naming {
    dir: PathBuf,
    /// The item being renamed (None: a new one).
    old: Option<PathBuf>,
    folder: bool,
    name: String,
    fresh: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Files,
    Search,
    Java,
    /// The tasks of a project that is not Java (npm, cargo, make, tasks.json).
    Project,
}

/// The project search (Ctrl+Shift+F) at the left.
#[derive(Default)]
struct ProjectSearch {
    query: String,
    replace: String,
    case: bool,
    hits: Vec<crate::core::search::Hit>,
    searched: String,
    scroll: f32,
    focus: bool,
    message: Option<String>,
}

pub struct CodeApp {
    s: Settings,
    /// The projects of the window (Eclipse-like: more than one); `root` is the one of the active
    /// file.
    roots: Vec<PathBuf>,
    /// A request of another `gcode` came: the window comes to the front.
    raise: bool,
    tabbar: tabbar::TabBar,
    keymap: HashMap<String, &'static str>,
    root: Option<PathBuf>,
    tree: Tree,
    tabs: Vec<Tab>,
    active: usize,
    closed: Vec<PathBuf>,
    next_id: u64,
    untitled: usize,
    waker: Waker,
    colorizer: Colorizer,
    mono: Fonts,
    font_size: f32,
    palette: Option<Palette>,
    find: Option<FindBar>,
    side: Side,
    side_visible: bool,
    /// How much of the side bar and of the terminal is in view (0 to 1): they slide in and
    /// out from the edge, a few frames, drawn on the GPU.
    side_anim: f32,
    term_anim: f32,
    /// The panel of the agent (Claude Code), at the right.
    agent: agent::AgentPanel,
    /// A web project being created in the terminal: the file its end writes, and what then.
    web_wait: Option<(PathBuf, newproj::WebJob)>,
    /// The address of a development server each terminal shows (read at most once a second).
    term_url: HashMap<RawFd, (Instant, Option<String>)>,
    /// The name of a terminal of a compound (its part: backend, frontend).
    term_names: HashMap<RawFd, String>,
    /// The previews: of the pictures (their tab), and of the Markdown and SVG asked (Ctrl+Shift+V).
    previews: HashMap<u64, preview::Preview>,
    /// Commands that go together, each in a terminal of its own ("Rodar tudo").
    run_many: Vec<(String, PathBuf, String)>,
    anim_at: Option<Instant>,
    search: ProjectSearch,
    status: Option<(String, Instant)>,
    listener: Option<UnixListener>,
    watch: Option<Watch>,
    watched: Vec<PathBuf>,
    fds_registered: bool,
    sheet: Option<(FileBrowser, SheetFor)>,
    ask: Option<Ask>,
    naming: Option<Naming>,
    tree_menu: Option<(PathBuf, bool, (f32, f32))>,
    activity: Instant,
    tree_drag: Option<(f32, f32)>,
    history: Vec<(Option<PathBuf>, usize)>,
    future: Vec<(Option<PathBuf>, usize)>,
    /// Ctrl+D started from a word under an empty cursor (then it matches whole words).
    next_match_word: bool,
    /// The first key of a chord (Ctrl+K …), waiting for the second.
    chord: Option<(String, Instant)>,
    /// The Zen mode: only the editor, in the middle.
    zen: bool,
    /// The tag linked to its pair (renaming one renames the other).
    tag_link: Option<editing::TagLink>,
    settings_error: Option<String>,
    /// The path of the settings files, to apply them when they are saved here.
    last_edit: Option<Instant>,
    title: String,
    /// The terminal panel at the bottom (Ctrl+`): its shells, the one shown, whether the
    /// keyboard is there, and its height.
    terms: Vec<glove_term::Session>,
    term_cur: usize,
    term_open: bool,
    term_focus: bool,
    term_drag: Option<(f32, f32)>,
    quitting: bool,
    session_dirty: bool,
    /// The Preferences window, while open.
    prefs: Option<prefs::Prefs>,
    /// Commands asked from the Preferences window, run in the main one.
    run_main: Vec<&'static str>,
    redraw_main: bool,
    /// The language servers and what they show.
    ide: ide::Ide,
    newproj: Option<newproj::ProjectWin>,
    /// The terminal of Run (its fd).
    run_term: Option<RawFd>,
    run_later: Option<(RawFd, String, Instant)>,
    /// Where the last Run ran (the paths of its output are from there).
    run_dir: Option<PathBuf>,
    newfile: Option<newproj::FileWin>,
    genwin: Option<generate::GenWin>,
    runwin: Option<runwin::RunWin>,
    movewin: Option<movewin::MoveWin>,
    /// The Extensions window.
    storewin: Option<storewin::StoreWin>,
    fontwin: Option<fontwin::FontWin>,
    /// The tasks while the box shows them, and the last one run (Executar a Última Tarefa).
    task_list: Option<Vec<crate::core::tasks::Task>>,
    /// The PROJETO view: its tasks (read again every few seconds while it shows) and scroll.
    proj_tasks: Option<(Instant, Option<PathBuf>, Vec<crate::core::tasks::Task>)>,
    proj_scroll: f32,
    last_task: Option<crate::core::tasks::Task>,
    /// The Language Servers window.
    serverswin: Option<serverswin::ServersWin>,
    /// The Zed color theme in use, and the name it was read for.
    color_theme: Option<crate::core::themes::ColorTheme>,
    color_theme_name: Option<String>,
    /// The themes shown in the palette (read when it opens in that mode).
    theme_list: Option<Vec<(String, bool)>>,
    sigwin: Option<changesig::SigWin>,
    /// The JAVA view of the side bar.
    jview: javaview::JavaView,
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Guesses the indent of a file: tabs, or spaces and how many.
fn detect_indent(text: &str) -> Option<(bool, usize)> {
    let (mut tabs, mut spaces) = (0, 0);
    let mut widths: HashMap<usize, usize> = HashMap::new();
    let mut prev = 0usize;
    for line in text.lines().take(2000) {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('\t') {
            tabs += 1;
            continue;
        }
        let n = line.chars().take_while(|c| *c == ' ').count();
        if n > 0 {
            spaces += 1;
        }
        if n > prev && n - prev <= 8 {
            *widths.entry(n - prev).or_default() += 1;
        }
        prev = n;
    }
    if tabs == 0 && spaces == 0 {
        return None;
    }
    if tabs > spaces {
        return Some((true, 0));
    }
    let w = widths.into_iter().max_by_key(|(w, n)| (*n, *w)).map(|(w, _)| w).unwrap_or(4);
    Some((false, w.clamp(2, 8)))
}

/// The colors and the find places of each line.
struct Deco<'a> {
    spans: &'a LineSpans,
    dark: bool,
    /// The syntax colors of the Zed theme chosen (the Glove's where it has none).
    syntax: Option<&'a std::collections::HashMap<highlight::Kind, [u8; 4]>>,
    matches: &'a [(usize, usize)],
    match_bg: Color,
    diags: &'a [crate::core::lsp::Diagnostic],
    utf8: bool,
    /// The lines with a bookmark.
    marks: &'a [usize],
    /// The lines the agent put in (green until reviewed).
    added: &'a [usize],
    /// The code lenses of each line, and their color.
    lenses: &'a HashMap<usize, Vec<String>>,
    lens_color: Color,
    /// The problem of each line written at its end (`diagnostics.inline.enabled`).
    inline_diags: bool,
    /// The semantic colors of the server, and the plain color.
    sem: Option<&'a HashMap<usize, (u64, Vec<(usize, usize, Option<highlight::Kind>)>)>>,
    fg: Color,
}

/// Between two code lenses of a line.
const LENS_SEP: &str = "  |  ";

impl Decorate for Deco<'_> {
    fn style(&mut self, doc: &CodeDoc, line: usize) -> LineStyle {
        let mut st = LineStyle::default();
        if let Some(v) = self.lenses.get(&line) {
            st.eol = Some((v.join(LENS_SEP), self.lens_color));
        }
        if let Some(sp) = self.spans.get(line) {
            for (a, b, k) in sp {
                let c = self.syntax.and_then(|m| m.get(k).copied()).unwrap_or_else(|| highlight::color(*k, self.dark));
                st.colors.push((*a, *b, rgba(c[0], c[1], c[2], c[3])));
            }
        }
        // The server's colors, over them, while the line is as they were made for.
        if let Some((h, spans)) = self.sem.and_then(|m| m.get(&line)) {
            if *h == ide::line_hash(&doc.line_text(line).to_string()) {
                for (a, b, k) in spans {
                    let col = match k {
                        Some(k) => {
                            let c = self.syntax.and_then(|m| m.get(k).copied()).unwrap_or_else(|| highlight::color(*k, self.dark));
                            rgba(c[0], c[1], c[2], c[3])
                        }
                        None => self.fg,
                    };
                    st.colors.push((*a, *b, col));
                }
            }
        }
        if !self.matches.is_empty() {
            let ls = doc.line_start(line);
            let le = doc.line_end(line);
            let first = self.matches.partition_point(|m| m.1 <= ls);
            for &(a, b) in &self.matches[first..] {
                if a > le {
                    break;
                }
                st.backgrounds.push((a.max(ls) - ls, b.min(le) - ls, self.match_bg));
            }
        }
        if self.added.binary_search(&line).is_ok() {
            st.line_bg = Some(if self.dark { rgba(30, 70, 40, 255) } else { rgba(220, 248, 226, 255) });
        }
        if self.marks.contains(&line) {
            st.gutter_mark = Some(if self.dark { rgba(86, 156, 214, 255) } else { rgba(0, 110, 210, 255) });
        }
        if self.diags.iter().any(|d| d.start.0 as usize <= line && d.end.0 as usize >= line) {
            ide::diag_underlines(self.diags, line, &doc.line_text(line), self.utf8, self.dark, &mut st);
            // The worst problem that starts on the line, at its end (not over a code lens).
            if self.inline_diags && st.eol.is_none() {
                if let Some(d) = self.diags.iter().filter(|d| d.start.0 as usize == line).min_by_key(|d| d.severity as u8) {
                    let msg = d.message.lines().next().unwrap_or("").trim();
                    let col = match (d.severity, self.dark) {
                        (crate::core::lsp::Severity::Error, true) => rgba(240, 110, 100, 230),
                        (crate::core::lsp::Severity::Error, false) => rgba(200, 50, 40, 220),
                        (crate::core::lsp::Severity::Warning, true) => rgba(225, 180, 80, 230),
                        (crate::core::lsp::Severity::Warning, false) => rgba(170, 110, 0, 220),
                        (_, true) => rgba(120, 170, 230, 220),
                        (_, false) => rgba(40, 110, 190, 220),
                    };
                    if !msg.is_empty() {
                        st.eol = Some((msg.to_string(), col));
                        st.eol_right = true;
                    }
                }
            }
        }
        st
    }
}

/// Moves the colored lines with the edits, until the new colors arrive (no flicker).
fn shift_spans(spans: &mut LineSpans, doc_before_lines: &[(usize, usize, usize)]) {
    for &(line, removed, inserted) in doc_before_lines {
        if line >= spans.len() {
            continue;
        }
        let end = (line + 1 + removed).min(spans.len());
        if removed > 0 {
            spans.drain(line + 1..end);
        }
        for _ in 0..inserted {
            spans.insert(line + 1, Vec::new());
        }
    }
}

fn focused_view() -> CodeViewState {
    let mut v = CodeViewState::default();
    v.take_focus = true;
    v
}

/// `push_id` that gives back what the closure returns (stable ids for each region).
fn scoped<R>(ui: &mut Ui, key: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    let mut out = None;
    ui.push_id(key, |ui| out = Some(f(ui)));
    out.unwrap()
}

fn move_to_trash(p: &Path) -> Result<(), String> {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let t = base.join("Trash");
    let (files, info) = (t.join("files"), t.join("info"));
    std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&info).map_err(|e| e.to_string())?;
    let stem = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "item".into());
    let mut name = stem.clone();
    let mut n = 2;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        name = format!("{stem} {n}");
        n += 1;
    }
    let (y, mo, d, h, mi, s, _) = glove_ui::local_time();
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    std::fs::write(info.join(format!("{name}.trashinfo")), format!("[Trash Info]\nPath={}\nDeletionDate={y}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}\n", abs.display())).map_err(|e| e.to_string())?;
    std::fs::rename(p, files.join(&name)).map_err(|e| {
        let _ = std::fs::remove_file(info.join(format!("{name}.trashinfo")));
        e.to_string()
    })
}

impl CodeApp {
    pub fn new(req: Request, listener: Option<UnixListener>) -> Self {
        // The languages and servers of the installed extensions (theirs and the Zed's).
        crate::core::lang::reload_extension_languages();
        crate::core::servers::reload_extension_servers();
        let (s, settings_error) = Settings::load();
        let _ = s.ensure_file();
        let keymap = commands::keymap(&settings::load_keymap(&settings::keymap_path()));
        let waker = Waker::new().expect("pipe");
        let colorizer = Colorizer::new(waker.handle());
        let mono = Fonts::load_family(&s.font_family).or_else(Fonts::load_mono).expect("fonte monoespaçada");
        let font_size = s.font_size;
        let tree = Tree::new(s.exclude.clone());
        let mut app = Self {
            tree,
            keymap,
            root: None,
            roots: Vec::new(),
            raise: false,
            chord: None,
            zen: false,
            tag_link: None,
            tabs: Vec::new(),
            active: 0,
            closed: Vec::new(),
            next_id: 1,
            untitled: 0,
            waker,
            colorizer,
            mono,
            font_size,
            palette: None,
            find: None,
            side: Side::Files,
            jview: Default::default(),
            side_visible: true,
            side_anim: 1.0,
            term_anim: 0.0,
            agent: agent::AgentPanel::new(),
            web_wait: None,
            term_url: HashMap::new(),
            term_names: HashMap::new(),
            previews: HashMap::new(),
            run_many: Vec::new(),
            anim_at: None,
            search: ProjectSearch::default(),
            status: None,
            listener,
            watch: Watch::new().ok(),
            watched: Vec::new(),
            fds_registered: false,
            sheet: None,
            ask: None,
            naming: None,
            tree_menu: None,
            activity: Instant::now(),
            tree_drag: None,
            history: Vec::new(),
            future: Vec::new(),
            next_match_word: false,
            settings_error,
            last_edit: None,
            title: String::new(),
            terms: Vec::new(),
            term_cur: 0,
            term_open: false,
            term_focus: false,
            term_drag: None,
            quitting: false,
            session_dirty: false,
            prefs: None,
            run_main: Vec::new(),
            redraw_main: false,
            ide: ide::Ide::default(),
            newproj: None,
            run_term: None,
            run_later: None,
            run_dir: None,
            newfile: None,
            genwin: None,
            runwin: None,
            movewin: None,
            storewin: None,
            fontwin: None,
            task_list: None,
            proj_tasks: None,
            proj_scroll: 0.0,
            last_task: None,
            serverswin: None,
            color_theme: None,
            color_theme_name: None,
            theme_list: None,
            sigwin: None,
            s,
            tabbar: tabbar::TabBar::default(),
        };
        let empty = req.folder.is_none() && req.files.is_empty() && req.diff.is_none();
        // A new window (Nova Janela, or `gcode` with every window busy) starts empty.
        if empty && app.s.restore_session && !req.new_window {
            if let Some(sess) = Session::load() {
                if let Some(r) = &sess.root {
                    app.set_root(r.clone(), &sess.expanded);
                }
                for r in sess.roots.iter().skip(1) {
                    app.add_root(r.clone());
                }
                if sess.roots.len() > 1 {
                    app.tree.set_roots(&app.roots.clone(), &sess.expanded);
                }
                for f in &sess.files {
                    app.open_file(f, None);
                }
                app.active = sess.current.min(app.tabs.len().saturating_sub(1));
            }
        }
        app.handle_request(&req, None);
        if app.tabs.is_empty() && app.root.is_none() {
            app.new_file();
        }
        app
    }

    // ------------------------------------------------------------------
    // Files and tabs
    // ------------------------------------------------------------------

    fn set_root(&mut self, root: PathBuf, expanded: &[PathBuf]) {
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        self.tree.set_root(Some(&root), expanded);
        crate::core::session::remember_project(&root);
        self.roots = vec![root.clone()];
        self.root = Some(root);
        self.session_dirty = true;
        self.update_watch();
    }

    /// One more project in the window (as in the Eclipse).
    fn add_root(&mut self, root: PathBuf) {
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        if self.roots.contains(&root) {
            return;
        }
        if self.roots.is_empty() {
            self.set_root(root, &[]);
            return;
        }
        crate::core::session::remember_project(&root);
        self.tree.add_root(&root);
        self.roots.push(root.clone());
        self.root = Some(root);
        self.session_dirty = true;
        self.update_watch();
    }

    /// The project leaves the window: its tabs close (saved first), its servers stop.
    fn remove_root(&mut self, root: &Path) {
        for i in (0..self.tabs.len()).rev() {
            if self.tabs[i].path.as_ref().is_some_and(|p| p.starts_with(root)) {
                if self.tabs[i].doc.modified() && !self.save(i) {
                    return;
                }
                self.close_tab_now(i);
            }
        }
        self.stop_servers_under(root);
        self.roots.retain(|r| r != root);
        self.tree.remove_root(root);
        self.root = self.roots.first().cloned();
        if self.tabs.is_empty() {
            self.new_file();
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        self.jview = Default::default();
        self.session_dirty = true;
        self.update_watch();
    }

    /// The project of the active file is the current one (the Java panel, Run, the search).
    fn follow_project(&mut self) {
        if self.roots.len() < 2 {
            return;
        }
        let path = self.tabs.get(self.active).and_then(|t| t.path.as_ref());
        let cur = path.and_then(|p| self.roots.iter().filter(|r| p.starts_with(r)).max_by_key(|r| r.components().count())).cloned();
        if let Some(c) = cur {
            if self.root.as_ref() != Some(&c) {
                self.root = Some(c);
            }
        } else if self.root.as_ref().is_none_or(|r| !self.roots.contains(r)) {
            self.root = self.roots.first().cloned();
        }
    }

    /// Opens a window of its own (`gcode -n` with these arguments).
    fn spawn_window(&mut self, args: &[std::ffi::OsString]) {
        use std::os::unix::process::CommandExt;
        let exe = std::env::current_exe().unwrap_or_else(|_| "glove-apps".into());
        let mut c = std::process::Command::new(exe);
        c.arg0("gcode").arg("-n").args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if let Err(e) = c.spawn() {
            self.say(e.to_string());
        }
    }

    /// The project goes to a window of its own (and leaves this one).
    fn move_to_new_window(&mut self, root: &Path) {
        let files: Vec<std::ffi::OsString> = self.tabs.iter().filter_map(|t| t.path.as_ref()).filter(|p| p.starts_with(root)).map(|p| p.clone().into_os_string()).collect();
        self.remove_root(root);
        let mut args = vec![root.as_os_str().to_os_string()];
        args.extend(files);
        self.spawn_window(&args);
        self.session_dirty = true;
    }

    fn update_watch(&mut self) {
        let mut dirs = self.tree.loaded_dirs();
        for t in &self.tabs {
            if let Some(d) = t.path.as_ref().and_then(|p| p.parent()) {
                if !dirs.iter().any(|x| x == d) {
                    dirs.push(d.to_path_buf());
                }
            }
        }
        if dirs != self.watched {
            if let Some(w) = &mut self.watch {
                w.set_dirs(&dirs);
            }
            self.watched = dirs;
        }
    }

    fn new_file(&mut self) {
        self.untitled += 1;
        let mut doc = CodeDoc::new("");
        doc.tab_size = self.s.tab_size;
        doc.soft_tabs = !self.s.hard_tabs;
        doc.paste_reindent = self.s.auto_indent_on_paste;
        let tab = Tab { id: self.next_id, path: None, untitled: self.untitled, doc, view: focused_view(), lang: lang::plain(), spans: Vec::new(), colored: u64::MAX, asked: None, crlf: false, mtime: None, waiters: Vec::new(), conflict: false, center: None, lsp: None, lsp_tried: false, lsp_extra: Vec::new(), extra_tried: false, virt: None, ec: Default::default() };
        self.next_id += 1;
        let at = if self.tabs.is_empty() { 0 } else { self.active + 1 };
        self.tabs.insert(at, tab);
        self.active = at;
    }

    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// Opens (or shows) a file, with the cursor at (line, col) counted from 1.
    fn open_file(&mut self, path: &Path, pos: Option<(usize, Option<usize>)>) -> bool {
        // Opening a file gives the keyboard to it (also from the terminal).
        self.term_focus = false;
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| cli::clean(path));
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_deref() == Some(path.as_path())) {
            self.push_history();
            self.active = i;
            self.tabs[i].view.take_focus = true;
            if let Some((l, c)) = pos {
                self.goto(l, c);
            }
            return true;
        }
        let picture = preview::is_picture(&path);
        let text = if picture {
            String::new()
        } else if path.exists() {
            match std::fs::metadata(&path) {
                Ok(m) if m.len() > MAX_FILE => {
                    self.say(tr!("O arquivo é grande demais para abrir aqui ({} MB).", m.len() / 1_048_576).to_string());
                    return false;
                }
                Err(e) => {
                    self.say(e.to_string());
                    return false;
                }
                _ => {}
            }
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    self.say(tr!("Não deu para abrir {}: {}", path.display(), e).to_string());
                    return false;
                }
            };
            if bytes.iter().take(8000).any(|b| *b == 0) {
                self.say(tr!("{} é um arquivo binário.", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).to_string());
                return false;
            }
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            // A new file named on the command line: created on save.
            String::new()
        };
        let crlf = text.contains("\r\n");
        let text = if crlf { text.replace("\r\n", "\n") } else { text };
        let first = text.lines().next().unwrap_or("");
        let lang = lang::detect(&path, first);
        let mut doc = CodeDoc::new(&text);
        // The options of the language over the general ones.
        let ls = self.s.for_lang(lang.name, lang.id);
        doc.tab_size = ls.tab_size;
        doc.soft_tabs = !ls.hard_tabs;
        doc.paste_reindent = ls.auto_indent_on_paste;
        if let Some((hard, w)) = detect_indent(&text) {
            doc.soft_tabs = !hard;
            if !hard {
                doc.tab_size = w;
            }
        }
        // An untouched new tab gives way to the file.
        if self.tabs.len() == 1 && self.tabs[0].path.is_none() && !self.tabs[0].doc.modified() && self.tabs[0].doc.is_empty() {
            self.tabs.clear();
        }
        self.push_history();
        let tab = Tab { id: self.next_id, path: Some(path.clone()), untitled: 0, doc, view: focused_view(), lang, spans: Vec::new(), colored: u64::MAX, asked: None, crlf, mtime: mtime(&path), waiters: Vec::new(), conflict: false, center: None, lsp: None, lsp_tried: picture, lsp_extra: Vec::new(), extra_tried: picture, virt: picture.then(|| PICTURE.to_string()), ec: Default::default() };
        self.next_id += 1;
        let at = if self.tabs.is_empty() { 0 } else { self.active + 1 };
        self.tabs.insert(at, tab);
        self.active = at;
        self.apply_editorconfig(at);
        if let Some((l, c)) = pos {
            self.goto(l, c);
        }
        if self.root.as_ref().is_some_and(|r| path.starts_with(r)) {
            self.tree.expand_path(&path, true);
        }
        self.session_dirty = true;
        self.update_watch();
        true
    }

    fn goto(&mut self, line: usize, col: Option<usize>) {
        self.term_focus = false;
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let l = line.saturating_sub(1).min(t.doc.lines().saturating_sub(1));
        let ls = t.doc.line_start(l);
        let le = t.doc.line_end(l);
        let p = match col {
            Some(c) => (ls + c.saturating_sub(1)).min(le),
            None => {
                let text = t.doc.line_text(l);
                ls + text.chars().take_while(|c| c.is_whitespace()).count()
            }
        };
        t.doc.set_cursor(p, false);
        t.center = Some(l);
        t.view.take_focus = true;
    }

    fn push_history(&mut self) {
        if let Some(t) = self.tabs.get(self.active) {
            let entry = (t.path.clone(), t.doc.primary_sel().head);
            if self.history.last() != Some(&entry) {
                self.history.push(entry);
                if self.history.len() > 100 {
                    self.history.remove(0);
                }
            }
            self.future.clear();
        }
    }

    fn nav(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.history, &mut self.future) } else { (&mut self.future, &mut self.history) };
        let Some((path, pos)) = from.pop() else { return };
        if let Some(t) = self.tabs.get(self.active) {
            to.push((t.path.clone(), t.doc.primary_sel().head));
        }
        let idx = self.tabs.iter().position(|t| t.path == path);
        if let Some(i) = idx {
            self.active = i;
            let t = &mut self.tabs[i];
            t.doc.set_cursor(pos.min(t.doc.len()), false);
            t.view.take_focus = true;
        }
    }

    fn save(&mut self, i: usize) -> bool {
        let Some(t) = self.tabs.get_mut(i) else { return false };
        if t.virt.is_some() {
            self.say(tr!("Esta classe é de uma biblioteca: só para ler.").to_string());
            return false;
        }
        let Some(path) = t.path.clone() else {
            let id = t.id;
            self.sheet = Some((FileBrowser::save(self.root.clone(), &t.title()), SheetFor::SaveAs(id, false)));
            return false;
        };
        if t.ec.trim_trailing.unwrap_or(self.s.trim_trailing_whitespace) {
            let mut edits = Vec::new();
            for l in 0..t.doc.lines() {
                let text = t.doc.line_text(l);
                let trimmed = text.trim_end_matches([' ', '\t']).chars().count();
                if trimmed < text.chars().count() {
                    let ls = t.doc.line_start(l);
                    edits.push((ls + trimmed, ls + text.chars().count(), String::new()));
                }
            }
            t.doc.apply_edits(edits);
        }
        if t.ec.final_newline.unwrap_or(self.s.ensure_final_newline) && !t.doc.is_empty() && t.doc.rope().char(t.doc.len() - 1) != '\n' {
            let n = t.doc.len();
            let keep = t.doc.sels().to_vec();
            t.doc.apply_edits_then(vec![(n, n, "\n".into())], keep);
        }
        let text = t.doc.text();
        let out = if t.crlf { text.replace('\n', "\r\n") } else { text };
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        match crate::core::write_atomic(&path, out.as_bytes()) {
            Ok(()) => {
                t.doc.mark_saved();
                t.mtime = mtime(&path);
                t.conflict = false;
                self.sync_tab(i);
                self.lsp_saved(i);
                // The settings and the keymap count as soon as they are saved.
                if path == settings::path() || path == settings::keymap_path() {
                    self.reload_settings();
                }
                // Saved snippets or .editorconfig: read again.
                let p = path.to_string_lossy();
                if p.contains("/snippets/") || p.ends_with(".code-snippets") {
                    self.ide.snippets.clear();
                }
                if path.file_name().is_some_and(|n| n == ".editorconfig") {
                    for k in 0..self.tabs.len() {
                        self.apply_editorconfig(k);
                    }
                }
                true
            }
            Err(e) => {
                self.say(tr!("Não deu para salvar {}: {}", path.display(), e).to_string());
                false
            }
        }
    }

    fn save_as(&mut self, id: u64, path: PathBuf, then_close: bool) {
        let Some(i) = self.tab_index(id) else { return };
        self.lsp_forget(i);
        let t = &mut self.tabs[i];
        t.path = Some(path.clone());
        t.lang = lang::detect(&path, &t.doc.line_text(0));
        t.colored = u64::MAX;
        if self.save(i) && then_close {
            self.close_tab_now(i);
        }
        self.session_dirty = true;
        self.update_watch();
    }

    fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs[i].doc.modified() && self.tabs[i].virt.is_none() {
            self.active = i;
            self.ask = Some(Ask::CloseTab(self.tabs[i].id));
            return;
        }
        self.close_tab_now(i);
    }

    fn close_tab_now(&mut self, i: usize) {
        self.lsp_forget(i);
        let mut t = self.tabs.remove(i);
        for mut w in t.waiters.drain(..) {
            let _ = w.write_all(b"closed\n");
        }
        if let Some(p) = &t.path {
            self.closed.push(p.clone());
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        } else if self.active > i {
            self.active -= 1;
        }
        if let Some(t) = self.tabs.get_mut(self.active) {
            t.view.take_focus = true;
        }
        self.session_dirty = true;
        self.update_watch();
    }

    fn reload_settings(&mut self) {
        let (s, err) = Settings::load();
        self.settings_error = err.clone();
        if let Some(e) = err {
            self.say(e);
        }
        if s.font_family != self.s.font_family {
            if let Some(f) = Fonts::load_family(&s.font_family) {
                self.mono = f;
            }
        }
        self.font_size = s.font_size;
        self.tree.exclude = s.exclude.clone();
        self.keymap = commands::keymap(&settings::load_keymap(&settings::keymap_path()));
        self.reindent_tabs(&s);
        self.s = s;
    }

    /// The open tabs that follow the settings (not the file's own indent) take the new ones.
    fn reindent_tabs(&mut self, s: &Settings) {
        for t in &mut self.tabs {
            let (old, new) = (self.s.for_lang(t.lang.name, t.lang.id), s.for_lang(t.lang.name, t.lang.id));
            if t.doc.tab_size == old.tab_size && t.doc.soft_tabs == !old.hard_tabs {
                t.doc.tab_size = new.tab_size;
                t.doc.soft_tabs = !new.hard_tabs;
            }
        }
    }

    fn say(&mut self, msg: String) {
        self.status = Some((msg, Instant::now()));
    }

    // ------------------------------------------------------------------
    // The command line (the socket)
    // ------------------------------------------------------------------

    /// A request from `gcode` (this process's own, or one from the socket).
    fn handle_request(&mut self, req: &Request, mut stream: Option<UnixStream>) {
        let mine = |p: &Path| {
            let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            self.roots.iter().any(|r| p.starts_with(r))
        };
        let empty = req.folder.is_none() && req.files.is_empty() && req.diff.is_none();
        // Only the window of the project takes it (the others say "new"); `gcode` alone goes to
        // a window without a project, else to a new one.
        let decline = if req.owner_only {
            match &req.folder {
                Some(f) => !mine(f) && !(req.add && stream.is_some()),
                None if empty => !self.roots.is_empty(),
                None => !req.files.iter().all(|t| mine(&t.path)),
            }
        } else {
            req.folder.as_ref().is_some_and(|f| !mine(f) && !self.roots.is_empty() && !req.reuse_window && !req.add) && stream.is_some()
        };
        if decline {
            if let Some(s) = stream.as_mut() {
                let _ = s.write_all(b"new\n");
            }
            return;
        }
        if stream.is_some() {
            self.raise = true;
        }
        if let Some(f) = &req.folder {
            if req.add {
                self.add_root(f.clone());
            } else if !mine(f) {
                self.set_root(f.clone(), &[]);
            }
        }
        let mut last = None;
        for t in &req.files {
            if self.open_file(&t.path, t.line.map(|l| (l, t.col))) {
                last = Some(self.tabs[self.active].id);
            }
        }
        if let Some((a, b)) = &req.diff {
            // The comparison view comes with the Git (change 07); until then both files open.
            self.open_file(a, None);
            self.open_file(b, None);
            self.say(tr!("A comparação lado a lado chega com o Git; os dois arquivos estão abertos.").to_string());
        }
        if let Some(mut s) = stream {
            let _ = s.write_all(b"ok\n");
            if req.wait {
                match last.and_then(|id| self.tab_index(id)) {
                    Some(i) => self.tabs[i].waiters.push(s),
                    None => {
                        let _ = s.write_all(b"closed\n");
                    }
                }
            }
        }
    }

    fn accept_requests(&mut self) {
        let Some(l) = &self.listener else { return };
        let mut got = Vec::new();
        while let Ok((s, _)) = l.accept() {
            let _ = s.set_nonblocking(false);
            let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
            let mut line = String::new();
            if BufReader::new(s.try_clone().unwrap_or_else(|_| s.try_clone().unwrap())).read_line(&mut line).is_ok() {
                if let Ok(req) = serde_json::from_str::<Request>(line.trim()) {
                    got.push((req, s));
                }
            }
        }
        for (req, s) in got {
            self.handle_request(&req, Some(s));
        }
    }

    fn file_changes(&mut self) {
        let Some(w) = &mut self.watch else { return };
        let ch = w.read();
        for d in &ch.dirs {
            self.tree.refresh(d);
        }
        // The servers hear of the files changed by other programs (git, the build).
        let disk: Vec<(PathBuf, u8)> = ch.files.iter().filter(|f| self.tabs.iter().all(|t| t.path.as_deref() != Some(f.as_path()) || !t.doc.modified())).map(|f| (f.clone(), if f.exists() { 2 } else { 3 })).collect();
        self.files_changed(&disk);
        if disk.iter().any(|(f, _)| f.file_name().is_some_and(|n| ["pom.xml", "build.gradle", "build.gradle.kts", ".classpath"].iter().any(|b| n == *b))) {
            self.jview.libs = None;
            self.jview.libs_asked = false;
        }
        for f in &ch.files {
            let Some(i) = self.tabs.iter().position(|t| t.path.as_deref() == Some(f.as_path())) else { continue };
            let now = mtime(f);
            if now.is_none() || now == self.tabs[i].mtime {
                continue;
            }
            let t = &mut self.tabs[i];
            if t.doc.modified() {
                if !t.conflict {
                    t.conflict = true;
                    self.ask = Some(Ask::Reload(t.id));
                }
            } else if let Ok(text) = std::fs::read_to_string(f) {
                let crlf = text.contains("\r\n");
                let text = if crlf { text.replace("\r\n", "\n") } else { text };
                if text != t.doc.text() {
                    // Changed while the agent works (by its commands too): to review.
                    if self.agent.working() && self.agent.log.get(f).is_none() {
                        self.agent.log.track(f, Some(&t.doc.text()), true);
                    }
                    t.doc.replace_all(&text);
                    t.doc.mark_saved();
                }
                t.crlf = crlf;
                t.mtime = now;
            }
        }
        if !ch.dirs.is_empty() {
            self.update_watch();
        }
    }

    fn save_session(&mut self) {
        if !self.session_dirty {
            return;
        }
        self.session_dirty = false;
        let files: Vec<PathBuf> = self.tabs.iter().filter_map(|t| t.path.clone()).collect();
        let current = self.tabs.get(self.active).and_then(|t| t.path.as_ref()).and_then(|p| files.iter().position(|f| f == p)).unwrap_or(0);
        let s = Session { root: self.roots.first().cloned(), files, current, expanded: self.tree.expanded(), roots: if self.roots.len() > 1 { self.roots.clone() } else { Vec::new() } };
        let _ = s.save();
    }

    // ------------------------------------------------------------------
    // Commands
    // ------------------------------------------------------------------

    fn selected_or_word(&self) -> Option<String> {
        let t = self.tabs.get(self.active)?;
        let p = t.doc.primary_sel();
        if !p.is_empty() && t.doc.line_of(p.start()) == t.doc.line_of(p.end()) {
            return Some(t.doc.slice(p.start(), p.end()));
        }
        if p.is_empty() {
            let (a, b) = t.doc.word_at(p.head);
            let w = t.doc.slice(a, b);
            if w.chars().any(|c| c.is_alphanumeric() || c == '_') {
                return Some(w);
            }
        }
        None
    }

    fn select_next_match(&mut self, all: bool) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let p = t.doc.primary_sel();
        if p.is_empty() {
            let (a, b) = t.doc.word_at(p.head);
            if a == b {
                return;
            }
            t.doc.set_sels(vec![Sel::new(a, b)]);
            self.next_match_word = true;
            if !all {
                return;
            }
        } else if t.doc.sels().len() == 1 {
            self.next_match_word = false;
        }
        let p = t.doc.primary_sel();
        let q = Query { text: t.doc.slice(p.start(), p.end()), case: true, word: self.next_match_word, regex: false };
        let Ok(found) = q.matches(&t.doc.text()) else { return };
        if all {
            t.doc.set_sels(found.iter().map(|&(a, b)| Sel::new(a, b)).collect());
            return;
        }
        let last_end = t.doc.sels().iter().map(|s| s.end()).max().unwrap_or(0);
        let taken = |a: usize| t.doc.sels().iter().any(|s| s.start() == a);
        let next = found.iter().find(|(a, _)| *a >= last_end && !taken(*a)).or_else(|| found.iter().find(|(a, _)| !taken(*a)));
        if let Some(&(a, b)) = next {
            let mut sels = t.doc.sels().to_vec();
            sels.push(Sel::new(a, b));
            t.doc.set_sels(sels);
            t.doc.reveal = true;
        }
    }

    fn run(&mut self, ui: &mut Ui, cmd: &str) {
        let has_tab = !self.tabs.is_empty();
        if self.view_command(cmd) || self.edit_command(cmd) {
            return;
        }
        match cmd {
            "file.new" => self.new_file(),
            "markdown.preview" => self.toggle_preview(),
            "java.new_project" => {
                if self.newproj.is_none() {
                    // An empty folder open: the project goes inside it; else next to it.
                    let parent = self.root.as_ref().map(|r| if std::fs::read_dir(r).map(|mut d| d.next().is_none()).unwrap_or(false) { r.clone() } else { r.parent().map(Path::to_path_buf).unwrap_or_else(|| r.clone()) });
                    self.newproj = Some(newproj::ProjectWin::new(parent));
                }
                ui.open_dialog_window(newproj::PROJECT_WIN, newproj::project_window());
            }
            "java.new_class" => {
                let dir = self.tabs.get(self.active).and_then(|t| t.path.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| self.root.as_ref().map(|r| if r.join("src/main/java").is_dir() { r.join("src/main/java") } else { r.join("src") }));
                match dir {
                    Some(d) => self.open_new_class(ui, &d),
                    None => self.say(tr!("Abra antes a pasta de um projeto Java.").to_string()),
                }
            }
            "java.run" => self.run_any(false),
            "java.test" => self.run_any(true),
            "java.run_configs" => {
                let root = self.tabs.get(self.active).and_then(|t| t.path.as_deref()).and_then(crate::core::java::build_of).map(|(_, r)| r).or_else(|| self.root.clone());
                match root {
                    Some(root) if self.runwin.is_none() => {
                        self.jview.refresh(self.root.as_deref());
                        let mains = self.jview.mains().into_iter().map(|(c, _)| c).collect();
                        let spring = crate::core::jproject::is_spring(&root);
                        self.runwin = Some(runwin::RunWin::new(root, mains, spring));
                        ui.open_dialog_window(runwin::WIN, runwin::window());
                    }
                    Some(_) => {}
                    None => self.say(tr!("Abra a pasta de um projeto Java.").to_string()),
                }
            }
            "file.open" => self.sheet = Some((FileBrowser::open(self.root.clone(), &[]), SheetFor::OpenFile)),
            "file.open_folder" => self.sheet = Some((FileBrowser::folder(self.root.clone()), SheetFor::OpenFolder)),
            "file.save" if has_tab => {
                let i = self.active;
                if !self.format_then_save(i) {
                    self.save(i);
                }
            }
            "file.save_as" if has_tab => {
                let t = &self.tabs[self.active];
                let dir = t.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| self.root.clone());
                self.sheet = Some((FileBrowser::save(dir, &t.title().trim_start_matches("● ").to_string()), SheetFor::SaveAs(t.id, false)));
            }
            "file.save_all" => {
                for i in 0..self.tabs.len() {
                    if self.tabs[i].doc.modified() && self.tabs[i].path.is_some() {
                        self.save(i);
                    }
                }
            }
            "file.close" if has_tab => self.close_tab(self.active),
            "file.close_all" => {
                for i in (0..self.tabs.len()).rev() {
                    if !self.tabs[i].doc.modified() {
                        self.close_tab_now(i);
                    }
                }
            }
            "file.reopen" => {
                if let Some(p) = self.closed.pop() {
                    self.open_file(&p, None);
                }
            }
            "file.revert" if has_tab => {
                if let Some(p) = self.tabs[self.active].path.clone() {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        let t = &mut self.tabs[self.active];
                        t.doc.replace_all(&text.replace("\r\n", "\n"));
                        t.doc.mark_saved();
                    }
                }
            }
            "app.quit" => self.quit(ui),
            "palette" => self.palette = Some(Palette::new(Mode::Commands, self.root.as_deref())),
            "quick_open" => self.palette = Some(Palette::files_of(&self.roots)),
            "file.recent" => self.palette = Some(Palette::new(Mode::Projects, None)),
            "theme.choose" => self.palette = Some(Palette::new(Mode::Theme, None)),
            "task.spawn" => {
                self.task_list = None;
                self.palette = Some(Palette::new(Mode::Tasks, None));
            }
            "task.rerun" => match self.last_task.clone() {
                Some(t) => self.run_task(t),
                None => {
                    self.task_list = None;
                    self.palette = Some(Palette::new(Mode::Tasks, None));
                }
            },
            "go.symbol" if has_tab => self.palette = Some(Palette::new(Mode::Symbols, None)),
            "go.symbol_project" if has_tab => self.palette = Some(Palette::new(Mode::ProjectSymbols, None)),
            "file.new_window" => self.spawn_window(&[]),
            "file.add_folder" => self.sheet = Some((FileBrowser::folder(self.root.clone()), SheetFor::AddFolder)),
            "file.close_project" => match self.root.clone() {
                Some(r) => self.remove_root(&r),
                None => self.say(tr!("Nenhum projeto aberto nesta janela.").to_string()),
            },
            "go.line" if has_tab => self.palette = Some(Palette::new(Mode::Line, None)),
            "language.choose" if has_tab => self.palette = Some(Palette::new(Mode::Language, None)),
            "go.back" => self.nav(true),
            "go.forward" => self.nav(false),
            "find" | "replace" if has_tab => {
                let sel = self.selected_or_word().filter(|_| !self.tabs[self.active].doc.primary_sel().is_empty());
                match &mut self.find {
                    Some(f) => f.refocus(sel, cmd == "replace"),
                    None => self.find = Some(FindBar::new(sel.unwrap_or_default(), cmd == "replace")),
                }
            }
            "find.next" | "find.prev" if has_tab => {
                if self.find.is_none() {
                    self.find = Some(FindBar::new(self.selected_or_word().unwrap_or_default(), false));
                }
                let (id, doc) = {
                    let t = &mut self.tabs[self.active];
                    (t.id, &mut t.doc)
                };
                if let Some(f) = &mut self.find {
                    f.update(id, doc);
                    f.go(doc, cmd == "find.next");
                }
            }
            "search.project" => {
                self.side = Side::Search;
                self.side_visible = true;
                if let Some(w) = self.selected_or_word().filter(|_| self.tabs.get(self.active).is_some_and(|t| !t.doc.primary_sel().is_empty())) {
                    self.search.query = w;
                }
                self.search.focus = true;
            }
            "view.explorer" => {
                self.side = Side::Files;
                self.side_visible = true;
            }
            "view.java" => {
                if self.jview.is_java() {
                    self.side = Side::Java;
                    self.side_visible = true;
                } else {
                    self.say(tr!("A vista Java aparece num projeto Java.").to_string());
                }
            }
            "view.sidebar" => self.side_visible = !self.side_visible,
            "view.terminal" => self.toggle_terminal(ui),
            "agent.toggle" => {
                self.agent.open = !self.agent.open || !self.agent.has_focus;
                if self.agent.open {
                    self.agent.focus_input = true;
                    self.agent_start();
                } else if let Some(t) = self.tabs.get_mut(self.active) {
                    t.view.take_focus = true;
                }
            }
            "agent.new" => {
                self.agent.open = true;
                self.agent_new();
            }
            "agent.inline" => self.inline_open(),
            "agent.ask" => self.agent_ask_selection(),
            "agent.ask_problems" => self.agent_ask_mention(&tr!("problemas")),
            "agent.ask_test" => self.agent_ask_mention(&tr!("teste")),
            "agent.accept_all" => self.agent_review_all(true),
            "agent.refuse_all" => self.agent_review_all(false),
            "agent.stop" => self.agent_cancel(),
            "terminal.new" => {
                let d = self.term_dir();
                self.new_terminal(ui, d);
            }
            "terminal.kill" => {
                let i = self.term_cur;
                self.close_terminal(i);
            }
            "view.zoom_in" => self.font_size = (self.font_size + 1.0).min(48.0),
            "view.zoom_out" => self.font_size = (self.font_size - 1.0).max(7.0),
            "view.zoom_reset" => self.font_size = self.s.font_size,
            "view.whitespace" => {
                self.s.show_whitespace = !self.s.show_whitespace;
                let _ = self.s.save();
            }
            "tab.next" if has_tab => {
                self.active = (self.active + 1) % self.tabs.len();
                self.tabs[self.active].view.take_focus = true;
            }
            "tab.prev" if has_tab => {
                self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
                self.tabs[self.active].view.take_focus = true;
            }
            "settings" => self.open_settings_window(ui),
            "lsp.servers" => {
                if self.serverswin.is_none() {
                    self.serverswin = Some(serverswin::ServersWin::default());
                }
                ui.open_window(serverswin::WIN, serverswin::window());
            }
            "extensions" => {
                if self.storewin.is_none() {
                    self.storewin = Some(storewin::StoreWin::new(self.waker.handle()));
                }
                ui.open_window(storewin::WIN, storewin::window());
            }
            "settings.json" => {
                let p = self.s.ensure_file().unwrap_or_else(|_| settings::path());
                self.open_file(&p, None);
            }
            "settings.keymap" => {
                let p = settings::keymap_path();
                if !p.exists() {
                    let _ = std::fs::create_dir_all(p.parent().unwrap());
                    let _ = std::fs::write(&p, format!("// {}\n[\n  {{\n    \"context\": \"Editor\",\n    \"bindings\": {{\n    }}\n  }}\n]\n", tr!("Atalhos do Glove Code, no formato do keymap.json do Zed (ex.: \"ctrl-shift-o\": \"file_finder::Toggle\").")));
                }
                self.open_file(&p, None);
            }
            "settings.import_vscode" | "settings.import_zed" => {
                let vscode = cmd == "settings.import_vscode";
                let v = if vscode { settings::vscode_settings() } else { settings::zed_settings() };
                // The shortcuts too (the keybindings.json of the VS Code, the keymap.json of the Zed).
                let keys = if vscode { settings::vscode_keymap() } else { settings::zed_keymap() };
                let mut msg = Vec::new();
                if let Some(v) = &v {
                    match settings::import(v) {
                        Ok(_) => msg.push(tr!("Configurações importadas.").to_string()),
                        Err(e) => msg.push(e.to_string()),
                    }
                }
                if !keys.is_empty() {
                    match settings::import_keymap(&keys) {
                        Ok(1) => msg.push(tr!("1 atalho importado.").to_string()),
                        Ok(n) => msg.push(tr!("{} atalhos importados.", n)),
                        Err(e) => msg.push(e.to_string()),
                    }
                }
                if v.is_none() && keys.is_empty() {
                    self.say(tr!("Não achei as configurações para importar.").to_string());
                } else {
                    self.reload_settings();
                    self.say(msg.join(" "));
                }
            }
            "edit.comment" if has_tab => {
                let t = &mut self.tabs[self.active];
                let prefix = t.lang.comment;
                let (o, c) = editing::block_comment(t.lang.id);
                if prefix.is_empty() && !o.is_empty() {
                    t.doc.toggle_block_comment(o, c);
                } else {
                    t.doc.toggle_comment(prefix);
                }
            }
            "edit.copy_down" if has_tab => self.tabs[self.active].doc.duplicate_lines(true),
            "edit.copy_up" if has_tab => self.tabs[self.active].doc.duplicate_lines(false),
            "edit.move_down" if has_tab => self.tabs[self.active].doc.move_lines(false),
            "edit.move_up" if has_tab => self.tabs[self.active].doc.move_lines(true),
            "edit.delete_line" if has_tab => self.tabs[self.active].doc.delete_lines(),
            "edit.line_below" if has_tab => self.tabs[self.active].doc.open_line(false),
            "edit.line_above" if has_tab => self.tabs[self.active].doc.open_line(true),
            "edit.indent" if has_tab => self.tabs[self.active].doc.indent_lines(true),
            "edit.outdent" if has_tab => self.tabs[self.active].doc.indent_lines(false),
            "edit.next_match" if has_tab => self.select_next_match(false),
            "edit.all_matches" if has_tab => self.select_next_match(true),
            "edit.indentation" if has_tab => {
                let d = &mut self.tabs[self.active].doc;
                d.soft_tabs = !d.soft_tabs;
            }
            "edit.line_endings" if has_tab => {
                let t = &mut self.tabs[self.active];
                t.crlf = !t.crlf;
            }
            "help" => {
                let _ = std::process::Command::new("glove-help").arg("app-code").spawn();
            }
            c if c.starts_with("lsp.") => self.lsp_command(c),
            _ => {}
        }
    }

    fn quit(&mut self, ui: &mut Ui) {
        if self.tabs.iter().any(|t| t.doc.modified()) {
            self.ask = Some(Ask::Quit);
            self.quitting = true;
            return;
        }
        self.session_dirty = true;
        self.save_session();
        self.lsp_shutdown();
        ui.close = true;
    }

    /// The folder for a new shell: the project, or the folder of the file.
    fn term_dir(&self) -> Option<PathBuf> {
        self.root.clone().or_else(|| self.tabs.get(self.active).and_then(|t| t.path.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf)))
    }

    fn new_terminal(&mut self, ui: &mut Ui, dir: Option<PathBuf>) {
        match glove_term::Session::embedded(dir.as_deref(), self.s.terminal_font_size) {
            Ok(t) => {
                ui.watch_fd(t.fd());
                self.terms.push(t);
                self.term_cur = self.terms.len() - 1;
                self.term_open = true;
                self.term_focus = true;
            }
            Err(e) => self.say(tr!("Não deu para abrir o terminal: {}", e).to_string()),
        }
    }

    /// Ctrl+`: opens the panel (and a shell), gives it the keyboard, or hides it.
    fn toggle_terminal(&mut self, ui: &mut Ui) {
        if !self.term_open || self.terms.is_empty() {
            self.term_open = true;
            self.term_focus = true;
            if self.terms.is_empty() {
                let d = self.term_dir();
                self.new_terminal(ui, d);
            }
        } else if self.term_focus {
            self.term_open = false;
            self.focus_editor();
        } else {
            self.term_focus = true;
        }
    }

    fn focus_editor(&mut self) {
        self.term_focus = false;
        if let Some(t) = self.tabs.get_mut(self.active) {
            t.view.take_focus = true;
        }
    }

    fn close_terminal(&mut self, i: usize) {
        if i < self.terms.len() {
            self.terms.remove(i);
        }
        if self.terms.is_empty() {
            self.term_open = false;
            self.focus_editor();
        }
        self.term_cur = self.term_cur.min(self.terms.len().saturating_sub(1));
    }

    /// The panel: a header with the shells and the buttons, then the grid.
    fn terminal_panel(&mut self, ui: &mut Ui, r: Rect, ch: Chrome, taken: &[String]) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ch.side_bg));
        ui.c.hline(r.x, r.y, r.w, ch.border);
        // The top border drags.
        let grip = Rect::new(r.x, r.y - 3.0, r.w, 6.0);
        let hit = ui.hit(grip);
        if hit.hover || self.term_drag.is_some() {
            ui.set_cursor(glove_ui::Cursor::RowResize);
        }
        if hit.pressed {
            self.term_drag = Some((ui.pointer().1, self.s.terminal_height));
        }
        if let Some((y0, h0)) = self.term_drag {
            if ui.mouse_down() {
                self.s.terminal_height = (h0 - (ui.pointer().1 - y0)).max(80.0);
            } else {
                self.term_drag = None;
                let _ = self.s.save();
            }
        }
        let head_h = 26.0;
        let mut x = r.x + 10.0;
        let label = tr!("TERMINAL");
        ui.fonts.draw(ui.c, label, x, r.y + 17.0, 10.5, true, ch.dim);
        x += ui.fonts.measure(label, 10.5, true) + 14.0;
        let mut select = None;
        let mut close = None;
        for (i, t) in self.terms.iter().enumerate() {
            let title = self.term_names.get(&t.fd()).map(String::as_str).unwrap_or(t.title());
            let name = if t.exited() { format!("{title} ✓") } else { title.to_string() };
            let name = ui.fonts.ellipsize(&name, 11.5, false, 180.0);
            let tw = ui.fonts.measure(&name, 11.5, false);
            let tr_ = Rect::new(x, r.y + 3.0, tw + 34.0, head_h - 6.0);
            let h = ui.hit(tr_);
            if i == self.term_cur {
                ui.c.fill(rrect(tr_.x, tr_.y, tr_.w, tr_.h, 4.0), &solid(ch.row_sel));
            } else if h.hover {
                ui.c.fill(rrect(tr_.x, tr_.y, tr_.w, tr_.h, 4.0), &solid(ch.row_hover));
            }
            ui.fonts.draw(ui.c, &name, x + 8.0, r.y + 17.0, 11.5, false, ch.text);
            let xr = Rect::new(tr_.x + tr_.w - 20.0, tr_.y + 2.0, 16.0, tr_.h - 4.0);
            let xh = ui.hit(xr);
            ui.fonts.draw(ui.c, "×", xr.x + 4.0, r.y + 17.5, 12.0, false, if xh.hover { ch.text } else { ch.dim });
            if xh.clicked {
                close = Some(i);
            } else if h.clicked {
                select = Some(i);
            }
            x += tr_.w + 4.0;
        }
        // The address of a development server the terminal shows: Abrir no navegador.
        let url = self.terms.get(self.term_cur).and_then(|t| {
            let fd = t.fd();
            let fresh = self.term_url.get(&fd).is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(1));
            if !fresh {
                // Only while the server is up (the address stays in the text after it stops).
                let u = crate::core::web::dev_url(&t.recent_text(60)).filter(|u| crate::core::web::listening(u));
                self.term_url.insert(fd, (Instant::now(), u));
            }
            self.term_url.get(&fd).and_then(|v| v.1.clone())
        });
        // + (another shell) and ˅ (hide).
        let buttons = [("+", 0u8), ("˅", 1)];
        let mut bx = r.x + r.w - 10.0;
        if let Some(u) = url {
            let label = format!("↗ {}", tr!("Abrir {} no navegador", u.trim_start_matches("http://").trim_end_matches('/')));
            let lw = ui.fonts.measure(&label, 11.0, false) + 16.0;
            let br = Rect::new(bx - 2.0 * 22.0 - lw - 8.0, r.y + 3.0, lw, head_h - 6.0);
            if br.x > x {
                let h = ui.hit(br);
                ui.c.fill(rrect(br.x, br.y, br.w, br.h, 4.0), &solid(if h.hover { ch.row_sel } else { ch.row_hover }));
                ui.fonts.draw(ui.c, &label, br.x + 8.0, r.y + 17.0, 11.0, false, ch.text);
                if h.clicked {
                    glove_ui::links::open_url(&u);
                }
            }
        }
        for (label, what) in buttons.iter().rev() {
            bx -= 22.0;
            let br = Rect::new(bx, r.y + 3.0, 20.0, head_h - 6.0);
            let h = ui.hit(br);
            if h.hover {
                ui.c.fill(rrect(br.x, br.y, br.w, br.h, 4.0), &solid(ch.row_hover));
            }
            let lw = ui.fonts.measure(label, 13.0, false);
            ui.fonts.draw(ui.c, label, br.x + (br.w - lw) / 2.0, r.y + 18.0, 13.0, false, ch.text);
            if h.clicked {
                if *what == 0 {
                    let d = self.term_dir();
                    self.new_terminal(ui, d);
                } else {
                    self.term_open = false;
                    self.focus_editor();
                }
            }
        }
        if let Some(i) = select {
            self.term_cur = i;
            self.term_focus = true;
        }
        if let Some(i) = close {
            self.close_terminal(i);
        }
        // The colors of the editor (its theme), not those of the Terminal of the system.
        let dark = self.dark();
        let cc = self.code_colors(dark);
        let tup = |c: Color| {
            let u = c.to_color_u8();
            (u.red(), u.green(), u.blue())
        };
        let (bg, fg) = (tup(cc.bg), tup(cc.fg));
        let Some(t) = self.terms.get_mut(self.term_cur) else { return };
        t.set_colors(bg, fg, dark);
        let area = Rect::new(r.x, r.y + head_h, r.w, r.h - head_h);
        if ui.mouse_pressed() && area.contains(ui.pointer()) {
            self.term_focus = true;
        }
        let keys = self.term_focus;
        let skip = |c: &str| taken.iter().any(|t| t == c);
        scoped(ui, "gcode-term", |ui| t.ui_in(ui, area, keys, &skip));
        // Ctrl+click on a place in the code (a stack trace, an error of the compiler).
        if let Some((line, at)) = t.take_clicked() {
            self.open_source_ref(&line, at);
        }
    }

    fn open_source_ref(&mut self, line: &str, at: usize) {
        use crate::core::java;
        let Some(r) = java::source_ref(line, at) else {
            // The tools of the web (tsc, Vite, Next, ESLint): a path from the folder they ran in.
            if let Some((p, l, c)) = crate::core::web::web_source_ref(line, at) {
                let mut dirs: Vec<PathBuf> = self.run_dir.iter().cloned().collect();
                for root in self.roots.iter().chain(self.root.iter()) {
                    dirs.push(root.clone());
                    dirs.extend(crate::core::web::packages(root));
                }
                let found = if p.is_absolute() { Some(p.clone()).filter(|p| p.is_file()) } else { dirs.iter().map(|d| d.join(&p)).find(|f| f.is_file()) };
                match found {
                    Some(f) => {
                        self.open_file(&f, Some((l, c)));
                    }
                    None => self.say(tr!("{} não está no projeto.", p.display()).to_string()),
                }
            }
            return;
        };
        let mut roots: Vec<PathBuf> = self.run_dir.iter().cloned().collect();
        roots.extend(self.root.clone());
        match roots.iter().find_map(|root| java::resolve_source(&r, root)) {
            Some(p) => {
                self.open_file(&p, Some((r.line, r.col)));
            }
            None => self.say(tr!("{} não está no projeto (é de uma biblioteca?).", r.file).to_string()),
        }
    }

    /// Runs a command in the terminal of Run: the same one each time (what ran there before
    /// gets a Ctrl+C), a new one if it was closed.
    fn run_in_terminal(&mut self, ui: &mut Ui, dir: &Path, cmd: &str) {
        self.run_dir = Some(dir.to_path_buf());
        let line = format!("cd {} && {cmd}\r", crate::core::java::sh_quote(&dir.display().to_string()));
        match self.run_term.and_then(|fd| self.terms.iter().position(|t| t.fd() == fd && !t.exited())) {
            Some(i) => {
                // Ctrl+C ends what runs there; the line goes a moment later (what the terminal
                // gets with the Ctrl+C is thrown away).
                self.terms[i].send_keys(b"\x03");
                self.run_later = Some((self.terms[i].fd(), line, Instant::now()));
                self.term_cur = i;
                self.term_open = true;
            }
            None => {
                self.new_terminal(ui, Some(dir.to_path_buf()));
                if let Some(t) = self.terms.last_mut() {
                    self.run_term = Some(t.fd());
                    t.send_keys(line.as_bytes());
                }
            }
        }
        self.focus_editor();
    }

    fn open_new_class(&mut self, ui: &mut Ui, dir: &Path) {
        self.newfile = Some(newproj::FileWin::new(dir));
        ui.open_dialog_window(newproj::FILE_WIN, newproj::file_window());
    }

    /// The New Project and New Java Class windows.
    fn java_window(&mut self, ui: &mut Ui) {
        if ui.window_id() == newproj::PROJECT_WIN {
            let Some(w) = &mut self.newproj else {
                ui.close = true;
                return;
            };
            match w.ui(ui) {
                newproj::Done::None => {}
                newproj::Done::Cancel => {
                    self.newproj = None;
                    ui.close = true;
                }
                newproj::Done::Created(dir, file) => {
                    self.newproj = None;
                    ui.close = true;
                    self.set_root(dir, &[]);
                    self.open_file(&file, None);
                    self.redraw_main = true;
                }
                newproj::Done::Web(job) => {
                    self.newproj = None;
                    ui.close = true;
                    // The creator runs in the terminal; a file says when it ended (and how).
                    let (dir, cmd) = job.command();
                    let rt = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
                    let marker = rt.join(format!("glove-code-web-{}-{}.done", std::process::id(), self.next_id));
                    self.next_id += 1;
                    let _ = std::fs::remove_file(&marker);
                    let _ = std::fs::create_dir_all(&dir);
                    let line = format!("( {cmd} ) ; echo $? > {}", crate::core::java::sh_quote(&marker.display().to_string()));
                    self.ide.run_queue = Some((dir, line));
                    self.web_wait = Some((marker, job));
                    self.redraw_main = true;
                }
            }
            return;
        }
        let Some(w) = &mut self.newfile else {
            ui.close = true;
            return;
        };
        let (done, file) = w.ui(ui);
        if done {
            self.newfile = None;
            ui.close = true;
        }
        if let Some(f) = file {
            if let Some(d) = f.parent() {
                self.tree.refresh(d);
            }
            let at = std::fs::read_to_string(&f).ok().and_then(|t| crate::core::java::body_position(&t)).map(|(l, c)| (l, Some(c)));
            self.open_file(&f, at);
            self.redraw_main = true;
        }
    }

    /// The code lenses drawn this frame: the hand over them, a click runs one; then ask for
    /// the lenses of the text when it rests.
    fn lens_clicks(&mut self, ui: &mut Ui, resp: &glove_ui::CodeResponse) {
        let Some(tab) = self.tabs.get(self.active).map(|t| t.id) else { return };
        let lines = self.lens_lines(tab);
        self.ide.lens_rects.clear();
        let mut run: Option<(usize, usize)> = None;
        for (line, r) in &resp.eol_rects {
            let Some(titles) = lines.get(line) else { continue };
            self.ide.lens_rects.push(*r);
            // Each lens has its part of the text (the font is monospaced).
            let total: usize = titles.iter().map(|t| t.chars().count()).sum::<usize>() + LENS_SEP.chars().count() * titles.len().saturating_sub(1);
            let cw = r.w / total.max(1) as f32;
            let mut x = r.x;
            for (k, t) in titles.iter().enumerate() {
                let w = t.chars().count() as f32 * cw;
                let part = Rect::new(x, r.y, w, r.h);
                let hit = ui.unreserved(|ui| ui.hit(part));
                if hit.hover {
                    ui.set_cursor(glove_ui::Cursor::Hand);
                    ui.c.fill_rect(part.x, (part.y + part.h - 3.0).round(), part.w, 1.0, &solid(rgba(120, 126, 136, 255)));
                }
                if hit.clicked {
                    run = Some((*line, k));
                }
                x += w + LENS_SEP.chars().count() as f32 * cw;
            }
        }
        if let Some((line, k)) = run {
            self.run_lens(tab, line, k);
        }
        let idle = self.activity.elapsed() > Duration::from_millis(700);
        self.lens_tick(resp.visible, idle);
        self.sem_tick(idle);
    }

    /// An extension came or went: its languages, servers, grammars and snippets count now, in
    /// the tabs already open too.
    fn extensions_changed(&mut self) {
        crate::core::lang::reload_extension_languages();
        crate::core::servers::reload_extension_servers();
        self.colorizer.extensions_changed();
        self.ide.snippets.clear();
        for i in 0..self.tabs.len() {
            let t = &mut self.tabs[i];
            if t.virt.is_some() {
                continue;
            }
            if let Some(p) = t.path.clone() {
                if t.lang.id == "plaintext" {
                    let first = t.doc.line_text(0).to_string();
                    t.lang = lang::detect(&p, &first);
                }
            }
            t.lsp_tried = false;
            t.colored = u64::MAX;
            t.asked = None;
        }
        self.ide.auto_tried.clear();
        self.ide.installed.borrow_mut().clear();
        self.color_theme_name = None;
        self.redraw_main = true;
    }

    fn open_settings_window(&mut self, ui: &mut Ui) {
        if self.prefs.is_none() {
            let mut p = prefs::Prefs::new(&self.s);
            if let Some(t) = self.tabs.get(self.active) {
                p.select_lang(t.lang.name);
            }
            self.prefs = Some(p);
        }
        ui.open_window(prefs::WIN, prefs::window());
    }

    /// The Preferences window (drawn when `App::ui` runs for it).
    fn prefs_window(&mut self, ui: &mut Ui) {
        let Some(p) = &mut self.prefs else {
            ui.close = true;
            return;
        };
        let mut s = self.s.clone();
        match p.ui(ui, &mut s) {
            prefs::Ask::None => {}
            prefs::Ask::Changed => {
                if s.font_family != self.s.font_family {
                    if let Some(f) = Fonts::load_family(&s.font_family) {
                        self.mono = f;
                    }
                }
                if s.font_size != self.s.font_size {
                    self.font_size = s.font_size;
                }
                if s.terminal_font_size != self.s.terminal_font_size {
                    for t in &mut self.terms {
                        t.set_font_size(s.terminal_font_size);
                    }
                }
                self.tree.exclude = s.exclude.clone();
                self.reindent_tabs(&s);
                self.s = s;
                if let Err(e) = self.s.save() {
                    self.say(e.to_string());
                }
                self.redraw_main = true;
            }
            prefs::Ask::OpenFile(which) => {
                let path = if which == "keymap.json" {
                    self.run_main.push("settings.keymap");
                    return;
                } else {
                    self.s.ensure_file().unwrap_or_else(|_| settings::path())
                };
                self.open_file(&path, None);
                self.redraw_main = true;
            }
            prefs::Ask::Keymap => {
                self.keymap = commands::keymap(&settings::load_keymap(&settings::keymap_path()));
                self.redraw_main = true;
            }
            prefs::Ask::Run(cmd) => {
                self.run_main.push(cmd);
                self.redraw_main = true;
            }
            prefs::Ask::ChooseFont => {
                self.fontwin = Some(fontwin::FontWin::new(&self.s.font_family));
                ui.open_window(fontwin::WIN, fontwin::window());
            }
            prefs::Ask::Import(vscode) => {
                self.run_main.push(if vscode { "settings.import_vscode" } else { "settings.import_zed" });
                self.prefs = Some(prefs::Prefs::new(&self.s));
            }
        }
    }

    /// The tasks of the project of the file open now (or of the folder).
    fn project_tasks(&self) -> Vec<crate::core::tasks::Task> {
        let file = self.tabs.get(self.active).and_then(|t| t.path.clone());
        let root = file.as_deref().and_then(|f| self.roots.iter().find(|r| f.starts_with(r)).cloned()).or_else(|| self.root.clone());
        let Some(root) = root else { return Vec::new() };
        crate::core::tasks::all(&crate::core::tasks::Vars { root: &root, file: file.as_deref() })
    }

    /// Draws the preview of the tab shown (following its text) and follows its links.
    fn preview_ui(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let (id, version, path) = (t.id, t.doc.version, t.path.clone().unwrap_or_default());
        let dark = self.dark();
        let bg = self.code_colors(dark).bg;
        let Some(p) = self.previews.get_mut(&id) else { return };
        let doc = &self.tabs[self.active].doc;
        p.update(version, || doc.text());
        // A line between the text and its preview.
        if p.kind != preview::Kind::Picture {
            ui.c.fill_rect(r.x, r.y, 1.0, r.h, &solid(ch.border));
        }
        let inner = if p.kind == preview::Kind::Picture { r } else { Rect::new(r.x + 1.0, r.y, r.w - 1.0, r.h) };
        let click = p.ui(ui, inner, &path, &self.mono, dark, bg);
        match click {
            Some(preview::Click::Url(u)) => glove_ui::links::open_url(&u),
            Some(preview::Click::File(f)) => {
                if f.is_file() {
                    self.open_file(&f, None);
                } else {
                    self.say(tr!("{} não existe.", f.display()).to_string());
                }
            }
            None => {}
        }
    }

    /// Ctrl+Shift+V: the preview of the Markdown (or the SVG) beside it, or not.
    fn toggle_preview(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(path) = t.path.clone() else { return };
        let id = t.id;
        match preview::kind_of(&path) {
            Some(k @ (preview::Kind::Markdown | preview::Kind::Svg)) => {
                if self.previews.remove(&id).is_none() {
                    self.previews.insert(id, preview::Preview::new(k, &path));
                }
            }
            _ => self.say(tr!("A prévia é do Markdown, do SVG e das imagens.").to_string()),
        }
        self.redraw_main = true;
    }

    /// The web creator ended: the last touches, then the project opens.
    fn web_wait_poll(&mut self, ui: &mut Ui) {
        let Some((marker, _)) = &self.web_wait else { return };
        let Ok(st) = std::fs::read_to_string(marker) else {
            ui.wake_after(Duration::from_millis(500));
            return;
        };
        let Some((marker, job)) = self.web_wait.take() else { return };
        let _ = std::fs::remove_file(&marker);
        if st.trim() != "0" {
            self.say(tr!("O criador do projeto parou com erro ({}): veja o terminal.", st.trim()).to_string());
            return;
        }
        match job.finish() {
            Ok((dir, file)) => {
                self.set_root(dir, &[]);
                self.open_file(&file, None);
                self.redraw_main = true;
                self.say(tr!("Projeto criado.").to_string());
            }
            Err(e) => self.say(tr!("O projeto foi criado, mas faltou um passo: {}", e).to_string()),
        }
    }

    fn run_task(&mut self, t: crate::core::tasks::Task) {
        if !t.parts.is_empty() {
            self.save_all_quiet();
            for p in &t.parts {
                self.run_many.push((p.label.clone(), p.dir.clone(), p.cmd.clone()));
            }
            self.last_task = Some(t);
            return;
        }
        self.save_all_quiet();
        self.ide.run_queue = Some((t.dir.clone(), t.cmd.clone()));
        self.last_task = Some(t);
    }

    fn commands_for_palette(&self) -> Vec<(&'static str, String, String, String)> {
        commands::all().into_iter().map(|c| (c.id, c.title.to_string(), commands::shortcut_of(&self.keymap, c.id), format!("{} {}", c.id, c.zed.join(" ")))).collect()
    }

    /// The Zed theme of the mode now (read again when the name changes).
    fn refresh_color_theme(&mut self) {
        let name = if self.dark() { self.s.theme_dark.clone() } else { self.s.theme_light.clone() };
        if self.color_theme_name.as_deref() != Some(name.as_str()) {
            self.color_theme = crate::core::themes::find(&name);
            self.color_theme_name = Some(name);
        }
    }

    /// The colors of the editor: the Glove's, with the chosen theme's over them.
    fn code_colors(&self, dark: bool) -> CodeColors {
        let mut c = if dark { CodeColors::dark() } else { CodeColors::light() };
        if let Some(t) = &self.color_theme {
            let set = |dst: &mut Color, src: Option<[u8; 4]>| {
                if let Some(v) = src {
                    *dst = rgba(v[0], v[1], v[2], v[3]);
                }
            };
            set(&mut c.bg, t.background);
            set(&mut c.gutter_bg, t.gutter.or(t.background));
            set(&mut c.fg, t.foreground);
            set(&mut c.gutter_fg, t.line_number);
            set(&mut c.gutter_current, t.active_line_number.or(t.foreground));
            set(&mut c.current_line, t.active_line);
            set(&mut c.cursor, t.cursor);
            set(&mut c.match_bg, t.highlight);
            set(&mut c.guide, t.guide);
            set(&mut c.guide_active, t.guide_active);
            set(&mut c.whitespace, t.whitespace);
            if let Some(v) = t.selection {
                // The Zed's selections are see-through; the editor's are drawn under the
                // text, so they go solid over the background.
                let bg = t.background.unwrap_or(if dark { [30, 30, 30, 255] } else { [255, 255, 255, 255] });
                let a = v[3] as f32 / 255.0;
                let mix = |i: usize| (v[i] as f32 * a + bg[i] as f32 * (1.0 - a)).round() as u8;
                c.selection = rgba(mix(0), mix(1), mix(2), 255);
            }
            if let Some(b) = t.background {
                c.sticky_bg = rgba(b[0], b[1], b[2], 255);
            }
        }
        c
    }

    fn dark(&self) -> bool {
        match self.s.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => glove_ui::paint::theme::dark(),
        }
    }

    // ------------------------------------------------------------------
    // Drawing
    // ------------------------------------------------------------------

    fn clip(ui: &mut Ui, r: Rect) -> Option<[i32; 4]> {
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [(r.x * s).round() as i32, (r.y * s).round() as i32, ((r.x + r.w) * s).round() as i32, ((r.y + r.h) * s).round() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        old
    }

    fn sidebar(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        // The icon theme chosen (read again only when it changes).
        fileicons::set(&self.s.icon_theme);
        self.follow_project();
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ch.side_bg));
        // Header: the two views.
        let head = Rect::new(r.x, r.y, r.w, 30.0);
        self.jview.refresh(self.root.as_deref());
        let java = self.jview.is_java();
        if !java && self.side == Side::Java {
            self.side = Side::Files;
        }
        // The tasks of the project (not Java): again when the folder changes or after a while.
        let stale = self.proj_tasks.as_ref().is_none_or(|(at, root, _)| *root != self.root || at.elapsed() > Duration::from_secs(4));
        if !java && stale {
            let list = self.root.clone().map(|r| crate::core::tasks::all(&crate::core::tasks::Vars { root: &r, file: None })).unwrap_or_default();
            self.proj_tasks = Some((Instant::now(), self.root.clone(), list));
        }
        let has_tasks = !java && self.proj_tasks.as_ref().is_some_and(|p| !p.2.is_empty());
        if !has_tasks && self.side == Side::Project {
            self.side = Side::Files;
        }
        let mut labels = vec![(tr!("ARQUIVOS"), Side::Files), (tr!("BUSCAR"), Side::Search)];
        if java {
            labels.push((tr!("JAVA"), Side::Java));
        }
        if has_tasks {
            labels.push((tr!("PROJETO"), Side::Project));
        }
        // The views as tabs: the active one with the line in the color of the system.
        ui.c.fill_rect(head.x, head.y + head.h - 1.0, head.w, 1.0, &solid(ch.border));
        let mut x = r.x + 4.0;
        for (l, side) in labels.iter() {
            let w = ui.fonts.measure(l, 10.5, true) + 20.0;
            let hr = Rect::new(x, head.y, w, head.h - 1.0);
            let hit = ui.hit(hr);
            let on = *side == self.side;
            if hit.hover && !on {
                ui.c.fill_rect(hr.x, hr.y, hr.w, hr.h, &solid(ch.row_hover));
            }
            if on {
                ui.c.fill_rect(hr.x + 4.0, hr.y + hr.h - 1.0, hr.w - 8.0, 2.0, &solid(ch.accent));
            }
            ui.fonts.draw(ui.c, l, x + 10.0, head.y + 19.0, 10.5, true, if on { ch.text } else { ch.dim });
            if hit.clicked {
                self.side = *side;
                if *side == Side::Search {
                    self.search.focus = true;
                }
            }
            x += w;
        }
        let body = Rect::new(r.x, r.y + 30.0, r.w, r.h - 30.0);
        match self.side {
            Side::Files => scoped(ui, "gcode-tree", |ui| self.tree_ui(ui, body, ch)),
            Side::Search => scoped(ui, "gcode-search", |ui| self.search_ui(ui, body, ch)),
            Side::Project => scoped(ui, "gcode-proj", |ui| self.project_ui(ui, body, ch)),
            Side::Java => {
                let run = self.run_term.and_then(|fd| self.terms.iter().find(|t| t.fd() == fd));
                let busy = run.is_some_and(|t| t.busy());
                self.jview.probe(busy, || run.map(|t| t.recent_text(400)).unwrap_or_default());
                if let Some(a) = scoped(ui, "gcode-java", |ui| self.jview.ui(ui, body, ch)) {
                    self.java_view_act(a);
                }
            }
        }
    }

    fn java_view_act(&mut self, a: javaview::Act) {
        match a {
            javaview::Act::Run(dir, cmd) => {
                if !cmd.is_empty() {
                    self.save_all_quiet();
                    self.ide.run_queue = Some((dir, cmd));
                }
            }
            javaview::Act::Open(p, line) => {
                self.open_file(&p, Some((line + 1, None)));
            }
            javaview::Act::Launch(file) => self.java_launch_file(&file),
            javaview::Act::Stop => {
                if let Some(t) = self.run_term.and_then(|fd| self.terms.iter_mut().find(|t| t.fd() == fd)) {
                    t.send_keys(b"\x03");
                }
            }
            javaview::Act::Url(u) => glove_ui::links::open_url(&u),
            javaview::Act::AskLibs => self.ask_libraries(),
            javaview::Act::OpenClass(fqn) => self.open_library_class(&fqn),
            javaview::Act::HierExpand(i) => self.hier_expand(i),
            javaview::Act::OpenItem(item) => self.open_hier_item(&item),
            javaview::Act::HierSwitch(k) => self.hier_switch(k),
            javaview::Act::Say(s) => self.say(s),
        }
    }

    fn tree_ui(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        if self.root.is_none() {
            let msg = tr!("Nenhuma pasta aberta");
            ui.fonts.draw(ui.c, &msg, r.x + 12.0, r.y + 20.0, 12.0, false, ch.dim);
            let br = Rect::new(r.x + 12.0, r.y + 34.0, r.w - 24.0, 26.0);
            let mut open = false;
            ui.area(br, |ui| open = ui.button(&tr!("Abrir Pasta…")));
            if open {
                self.sheet = Some((FileBrowser::folder(None), SheetFor::OpenFolder));
            }
            let br = Rect::new(r.x + 12.0, r.y + 66.0, r.w - 24.0, 26.0);
            let mut new = false;
            ui.area(br, |ui| new = ui.button(&tr!("Novo Projeto…")));
            if new {
                self.run_main.push("java.new_project");
            }
            // The projects of before, a click away.
            let recent = crate::core::session::recent_projects();
            if !recent.is_empty() {
                let mut y = r.y + 112.0;
                ui.fonts.draw(ui.c, &tr!("RECENTES"), r.x + 12.0, y, 10.5, true, ch.dim);
                y += 8.0;
                for p in recent.iter().take(10) {
                    let rr = Rect::new(r.x, y, r.w, ROW_H);
                    let hit = ui.hit(rr);
                    if hit.hover {
                        ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
                        ui.tooltip(rr, &p.display().to_string());
                    }
                    fileicons::draw(ui, p, true, false, r.x + 12.0, y + 3.0, 16.0);
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let name = ui.fonts.ellipsize(&name, 12.5, false, r.w - 44.0);
                    ui.fonts.draw(ui.c, &name, r.x + 34.0, y + 15.5, 12.5, false, ch.text);
                    if hit.clicked {
                        self.set_root(p.clone(), &[]);
                    }
                    y += ROW_H;
                }
            }
            return;
        }
        let several = self.roots.len() > 1;
        let root_name = if several { tr!("PROJETOS").to_string() } else { self.tree.roots.first().map(|n| n.name.to_uppercase()).unwrap_or_default() };
        let head = Rect::new(r.x, r.y, r.w, 22.0);
        ui.fonts.draw(ui.c, &root_name, r.x + 10.0, r.y + 14.0, 10.5, true, ch.dim);
        // The header of one project is the project: its menu on the right button.
        let head_menu = !several && ui.right_clicked(head);
        let list = Rect::new(r.x, r.y + 22.0, r.w, r.h - 22.0);
        let content = (self.tree.rows.len() + 1) as f32 * ROW_H;
        let sc = ui.scroll_in(list);
        if sc != 0.0 {
            self.tree.scroll = (self.tree.scroll + sc).clamp(0.0, (content - list.h).max(0.0));
        }
        self.tree.scroll = self.tree.scroll.clamp(0.0, (content - list.h).max(0.0));
        let old = Self::clip(ui, list);
        let first = (self.tree.scroll / ROW_H) as usize;
        let count = (list.h / ROW_H) as usize + 2;
        let mut clicked: Option<(PathBuf, bool, bool)> = None;
        let mut right: Option<(PathBuf, bool)> = None;
        let rows = self.tree.rows.clone();
        let naming_row = self.naming.as_ref().map(|n| (n.dir.clone(), n.old.clone()));
        let mut naming_at: Option<Rect> = None;
        let mut extra = 0.0;
        for (i, row) in rows.iter().enumerate().skip(first).take(count) {
            let y = list.y + i as f32 * ROW_H - self.tree.scroll + extra;
            let rr = Rect::new(list.x, y, list.w, ROW_H);
            // The name field takes the row being renamed.
            if let Some((_, Some(old))) = &naming_row {
                if old == &row.path {
                    naming_at = Some(Rect::new(list.x + 28.0 + row.depth as f32 * 14.0, y + 1.0, list.w - 34.0 - row.depth as f32 * 14.0, ROW_H - 2.0));
                    continue;
                }
            }
            let hit = ui.hit(rr);
            let selected = self.tree.selected.as_deref() == Some(row.path.as_path()) || self.tabs.get(self.active).and_then(|t| t.path.as_deref()) == Some(row.path.as_path());
            if selected {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_sel));
            } else if hit.hover {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
            }
            let x = list.x + 10.0 + row.depth as f32 * 14.0;
            if row.is_dir {
                glove_ui::disclosure_triangle(ui.c, x + 4.0, y + ROW_H / 2.0, row.expanded, ch.dim);
            }
            fileicons::draw(ui, &row.path, row.is_dir, row.expanded, x + 12.0, y + 3.0, 16.0);
            // A project (with several): in bold; the current one is the one of the active file.
            let name = ui.fonts.ellipsize(&row.name, 12.5, row.is_root, (list.x + list.w - x - 36.0).max(10.0));
            ui.fonts.draw(ui.c, &name, x + 32.0, y + 15.5, 12.5, row.is_root, ch.text);
            if row.is_root && self.root.as_ref() == Some(&row.path) {
                ui.c.fill_rect(rr.x, rr.y + 3.0, 2.0, rr.h - 6.0, &solid(ch.accent));
            }
            if hit.clicked {
                clicked = Some((row.path.clone(), row.is_dir, hit.double));
            }
            if ui.right_clicked(rr) {
                right = Some((row.path.clone(), row.is_dir));
            }
            // A new item goes right below its folder.
            if let Some((dir, None)) = &naming_row {
                if dir == &row.path && row.is_dir {
                    extra += ROW_H;
                    naming_at = Some(Rect::new(list.x + 28.0 + (row.depth + 1) as f32 * 14.0, y + ROW_H + 1.0, list.w - 34.0 - (row.depth + 1) as f32 * 14.0, ROW_H - 2.0));
                }
            }
        }
        if let Some((dir, None)) = &naming_row {
            if self.roots.len() == 1 && self.roots.contains(dir) {
                naming_at = Some(Rect::new(list.x + 28.0, list.y - self.tree.scroll + 1.0 + rows.len() as f32 * ROW_H, list.w - 34.0, ROW_H - 2.0));
            }
        }
        // Right click on the empty space (or on the header): the project.
        if right.is_none() && (ui.right_clicked(list) || head_menu) {
            if let Some(r) = &self.root {
                right = Some((r.clone(), true));
            }
        }
        ui.c.set_clip(old);
        if let Some(nr) = naming_at {
            self.naming_field(ui, nr);
        }
        if let Some((p, is_dir, _double)) = clicked {
            self.tree.selected = Some(p.clone());
            if is_dir {
                self.tree.toggle(&p);
                self.session_dirty = true;
                self.update_watch();
            } else {
                self.open_file(&p, None);
            }
        }
        if let Some((p, is_dir)) = right.clone().filter(|(p, _)| self.roots.contains(p)) {
            // The menu of a project.
            let _ = is_dir;
            self.tree.selected = Some(p.clone());
            let at = ui.pointer();
            let java = crate::core::java::build_of(&p.join("x")).is_some() || p.join("src").is_dir() && p.join(".classpath").is_file();
            let mut items = vec![MenuItem::new("tree.new_file", &tr!("Novo Arquivo…"), ""), MenuItem::new("tree.new_folder", &tr!("Nova Pasta…"), "")];
            if java {
                items.push(MenuItem::new("proj.new_class", &tr!("Novo Arquivo Java…"), ""));
            }
            items.push(MenuItem::Separator);
            items.push(MenuItem::new("proj.run", &tr!("Executar"), ""));
            items.push(MenuItem::new("proj.test", &tr!("Testar"), ""));
            items.push(MenuItem::Separator);
            items.push(MenuItem::new("tree.terminal", &tr!("Abrir no Terminal"), ""));
            items.push(MenuItem::new("tree.reveal", &tr!("Mostrar no Arquivos"), ""));
            items.push(MenuItem::new("tree.copy_path", &tr!("Copiar o Caminho"), ""));
            items.push(MenuItem::Separator);
            items.push(MenuItem::new("proj.refresh", &tr!("Atualizar"), ""));
            items.push(MenuItem::new("proj.collapse", &tr!("Recolher Tudo"), ""));
            items.push(MenuItem::Separator);
            items.push(MenuItem::new("proj.add", &tr!("Adicionar Pasta ao Projeto…"), ""));
            items.push(MenuItem::new("proj.move_window", &tr!("Mover para Outra Janela"), ""));
            items.push(MenuItem::new("proj.close", &tr!("Fechar Projeto"), ""));
            ui.context_menu(at, &items);
            self.tree_menu = Some((p, true, at));
        } else if let Some((p, is_dir)) = right {
            self.tree.selected = Some(p.clone());
            let at = ui.pointer();
            let dir_items = is_dir;
            let mut items = vec![MenuItem::new("tree.new_file", &tr!("Novo Arquivo…"), ""), MenuItem::new("tree.new_folder", &tr!("Nova Pasta…"), "")];
            if p.iter().any(|c| c == "src") {
                items.push(MenuItem::new("tree.new_class", &tr!("Novo Arquivo Java…"), ""));
            }
            items.push(MenuItem::Separator);
            if Some(&p) != self.root.as_ref() {
                items.push(MenuItem::new("tree.rename", &tr!("Renomear…"), ""));
                items.push(MenuItem::new("tree.trash", &tr!("Mover para a Lixeira"), ""));
                items.push(MenuItem::Separator);
            }
            items.push(MenuItem::new("tree.copy_path", &tr!("Copiar o Caminho"), ""));
            items.push(MenuItem::new("tree.copy_rel", &tr!("Copiar o Caminho Relativo"), ""));
            items.push(MenuItem::Separator);
            items.push(MenuItem::new("tree.reveal", &tr!("Mostrar no Arquivos"), ""));
            if dir_items {
                items.push(MenuItem::new("tree.terminal", &tr!("Abrir no Terminal"), ""));
            }
            ui.context_menu(at, &items);
            self.tree_menu = Some((p, is_dir, at));
        }
    }

    fn naming_field(&mut self, ui: &mut Ui, r: Rect) {
        let Some(n) = &mut self.naming else { return };
        let fresh = std::mem::take(&mut n.fresh);
        let (_, enter) = ui.text_field_in(r, &mut n.name, fresh);
        let escape = ui.keys().iter().any(|k| k.combo == "Escape");
        if escape {
            self.naming = None;
            return;
        }
        if !enter {
            return;
        }
        let n = self.naming.take().unwrap();
        let name = n.name.trim().to_string();
        if name.is_empty() || name.contains('/') && n.old.is_some() {
            return;
        }
        let target = n.dir.join(&name);
        if target.exists() && n.old.as_ref() != Some(&target) {
            self.say(tr!("Já existe “{}” aqui.", name).to_string());
            return;
        }
        let res = match &n.old {
            Some(old) => {
                // The servers give the edits of the imports before (they come after it moved).
                self.will_rename(old, &target);
                std::fs::rename(old, &target).map(|_| self.did_rename(old, &target))
            }
            None if n.folder => std::fs::create_dir_all(&target),
            None => target.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| std::fs::write(&target, "")),
        };
        match res {
            Ok(()) => {
                self.tree.refresh(&n.dir);
                if let Some(old) = &n.old {
                    if let Some(p) = old.parent() {
                        self.tree.refresh(p);
                    }
                }
                if let Some(p) = target.parent() {
                    self.tree.refresh(p);
                }
                if n.old.is_none() && !n.folder {
                    self.open_file(&target, None);
                }
                self.tree.selected = Some(target);
                self.update_watch();
            }
            Err(e) => self.say(e.to_string()),
        }
    }

    fn tree_action(&mut self, ui: &mut Ui, id: &str) {
        let Some((p, is_dir, _)) = self.tree_menu.clone() else { return };
        let dir = if is_dir { p.clone() } else { p.parent().map(Path::to_path_buf).unwrap_or_default() };
        match id {
            "tree.new_file" | "tree.new_folder" => {
                if is_dir && !self.roots.contains(&p) && !self.tree.rows.iter().any(|r| r.path == p && r.expanded) {
                    self.tree.toggle(&p);
                }
                self.naming = Some(Naming { dir, old: None, folder: id == "tree.new_folder", name: String::new(), fresh: true });
            }
            "tree.rename" => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.naming = Some(Naming { dir: p.parent().map(Path::to_path_buf).unwrap_or_default(), old: Some(p.clone()), folder: is_dir, name, fresh: true });
            }
            "tree.trash" => {
                if self.tabs.iter().any(|t| t.path.as_ref().is_some_and(|tp| tp.starts_with(&p)) && t.doc.modified()) {
                    self.say(tr!("Salve ou feche antes os arquivos com alterações.").to_string());
                } else {
                    match move_to_trash(&p) {
                        Ok(()) => {
                            for i in (0..self.tabs.len()).rev() {
                                if self.tabs[i].path.as_ref().is_some_and(|tp| tp.starts_with(&p)) {
                                    self.close_tab_now(i);
                                }
                            }
                            if let Some(d) = p.parent() {
                                self.tree.refresh(d);
                            }
                        }
                        Err(e) => self.say(e),
                    }
                }
            }
            "tree.copy_path" => ui.copy(&p.display().to_string()),
            "tree.copy_rel" => {
                let rel = self.root.as_ref().and_then(|r| p.strip_prefix(r).ok()).unwrap_or(&p).display().to_string();
                ui.copy(&rel);
            }
            "tree.reveal" => {
                let _ = std::process::Command::new("glove-files").arg(if is_dir { &p } else { &dir }).spawn();
            }
            "tree.terminal" => self.new_terminal(ui, Some(p.clone())),
            "tree.new_class" => self.open_new_class(ui, &dir),
            "proj.new_class" => {
                let src = if p.join("src/main/java").is_dir() { p.join("src/main/java") } else { p.join("src") };
                self.open_new_class(ui, &src);
            }
            "proj.run" | "proj.test" => {
                self.root = Some(p.clone());
                self.project_run(&p, id == "proj.test");
            }
            "proj.refresh" => {
                for d in self.tree.loaded_dirs().into_iter().filter(|d| d.starts_with(&p)) {
                    self.tree.refresh(&d);
                }
                self.jview = Default::default();
            }
            "proj.collapse" => {
                self.tree.collapse(&p);
                self.session_dirty = true;
            }
            "proj.add" => self.sheet = Some((FileBrowser::folder(Some(p.clone())), SheetFor::AddFolder)),
            "proj.move_window" => self.move_to_new_window(&p),
            "proj.close" => self.remove_root(&p),
            _ => {}
        }
        self.tree_menu = None;
    }

    /// The PROJETO view: the tasks of the project by where they come from; a click runs one.
    fn project_ui(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        let Some((_, _, tasks)) = &self.proj_tasks else { return };
        let tasks = tasks.clone();
        let row = 22.0;
        let mut rows: Vec<(Option<&'static str>, Option<usize>)> = Vec::new();
        let mut last = "";
        for (i, t) in tasks.iter().enumerate() {
            if t.source != last {
                rows.push((Some(t.source), None));
                last = t.source;
            }
            rows.push((None, Some(i)));
        }
        let content = rows.len() as f32 * row + 8.0;
        self.proj_scroll = (self.proj_scroll + ui.scroll_in(r)).clamp(0.0, (content - r.h).max(0.0));
        let old = Self::clip(ui, r);
        let mut run = None;
        for (n, (head, task)) in rows.iter().enumerate() {
            let y = r.y + 4.0 + n as f32 * row - self.proj_scroll;
            if y + row < r.y || y > r.y + r.h {
                continue;
            }
            if let Some(h) = head {
                let label = match *h {
                    "tasks.json" => tr!("TAREFAS"),
                    "run.json" => tr!("EXECUTAR"),
                    "npm" => tr!("SCRIPTS"),
                    "cargo" => "CARGO",
                    "make" => "MAKE",
                    other => other,
                };
                ui.fonts.draw(ui.c, label, r.x + 10.0, y + 15.0, 10.0, true, ch.dim);
                continue;
            }
            let Some(i) = task else { continue };
            let t = &tasks[*i];
            let rr = Rect::new(r.x, y, r.w, row);
            let hit = ui.hit(rr);
            if hit.hover {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
                ui.set_cursor(glove_ui::Cursor::Hand);
            }
            // The ▶ of the row, then the name and the command in grey.
            ui.c.fill_rect(r.x + 14.0, y + 7.0, 2.0, 8.0, &solid(rgba(46, 160, 67, 255)));
            ui.c.fill_rect(r.x + 16.0, y + 8.0, 2.0, 6.0, &solid(rgba(46, 160, 67, 255)));
            ui.c.fill_rect(r.x + 18.0, y + 9.0, 2.0, 4.0, &solid(rgba(46, 160, 67, 255)));
            ui.c.fill_rect(r.x + 20.0, y + 10.0, 2.0, 2.0, &solid(rgba(46, 160, 67, 255)));
            let name = ui.fonts.ellipsize(&t.label, 12.5, false, r.w - 40.0);
            let nw = ui.fonts.measure(&name, 12.5, false);
            ui.fonts.draw(ui.c, &name, r.x + 30.0, y + 15.5, 12.5, false, ch.text);
            let rest = r.w - 40.0 - nw - 10.0;
            if rest > 30.0 && t.cmd != t.label {
                let cmd = ui.fonts.ellipsize(&t.cmd, 11.0, false, rest);
                ui.fonts.draw(ui.c, &cmd, r.x + 30.0 + nw + 10.0, y + 15.5, 11.0, false, ch.dim);
            }
            if hit.clicked {
                run = Some(t.clone());
            }
        }
        ui.c.set_clip(old);
        if let Some(t) = run {
            self.run_task(t);
        }
    }

    fn search_ui(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        let field = Rect::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, 24.0);
        let focus = std::mem::take(&mut self.search.focus);
        let before = ui.focus_token();
        let (_, enter) = ui.text_field_in(field, &mut self.search.query, focus);
        // Escape in the search (the field lets the keyboard go): back to the editor; with
        // nothing searched, the files too.
        if before.is_some() && ui.focus_token().is_none() && ui.keys().iter().any(|k| k.combo == "Escape") {
            if self.search.query.is_empty() {
                self.side = Side::Files;
            }
            if let Some(t) = self.tabs.get_mut(self.active) {
                t.view.take_focus = true;
            }
            ui.redraw = true;
        }
        let rfield = Rect::new(r.x + 8.0, r.y + 32.0, r.w - 16.0 - 70.0, 24.0);
        let (_, _) = ui.text_field_in(rfield, &mut self.search.replace, false);
        let mut do_replace = false;
        ui.area(Rect::new(r.x + r.w - 74.0, r.y + 31.0, 66.0, 26.0), |ui| do_replace = ui.small_button(&tr!("Trocar")));
        let mut case = self.search.case;
        ui.area(Rect::new(r.x + 8.0, r.y + 60.0, r.w - 16.0, 20.0), |ui| {
            ui.checkbox(&mut case, &tr!("Diferenciar maiúsculas"));
        });
        if case != self.search.case {
            self.search.case = case;
            self.search.searched.clear();
        }
        let root = self.root.clone();
        if enter && !self.search.query.is_empty() {
            if let Some(root) = &root {
                self.search.hits = crate::core::search::search(root, &self.search.query, self.search.case, 5000);
                self.search.searched = self.search.query.clone();
                self.search.scroll = 0.0;
                let files: std::collections::HashSet<&PathBuf> = self.search.hits.iter().map(|h| &h.path).collect();
                self.search.message = Some(tr!("{} resultado(s) em {} arquivo(s)", self.search.hits.len(), files.len()).to_string());
            }
        }
        if do_replace && !self.search.query.is_empty() {
            if let Some(root) = &root {
                let skip: std::collections::HashSet<PathBuf> = self.tabs.iter().filter(|t| t.doc.modified()).filter_map(|t| t.path.as_ref().and_then(|p| p.strip_prefix(root).ok().map(Path::to_path_buf))).collect();
                match crate::core::search::replace(root, &self.search.query, &self.search.replace, self.search.case, &skip) {
                    Ok((files, n)) => {
                        self.search.message = Some(tr!("{} troca(s) em {} arquivo(s)", n, files).to_string());
                        self.search.hits.clear();
                        // The open files that changed come back from the disk.
                        for t in &mut self.tabs {
                            if let Some(p) = &t.path {
                                if !t.doc.modified() {
                                    if let Ok(text) = std::fs::read_to_string(p) {
                                        let text = text.replace("\r\n", "\n");
                                        if text != t.doc.text() {
                                            t.doc.replace_all(&text);
                                            t.doc.mark_saved();
                                            t.mtime = mtime(p);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => self.search.message = Some(e.to_string()),
                }
            }
        }
        let mut y = r.y + 86.0;
        if let Some(m) = &self.search.message {
            ui.fonts.draw(ui.c, m, r.x + 10.0, y + 10.0, 11.0, false, ch.dim);
            y += 18.0;
        }
        let list = Rect::new(r.x, y, r.w, r.y + r.h - y);
        // Rows: a file header, then its lines.
        let mut rows: Vec<(bool, usize)> = Vec::new();
        let mut last: Option<&PathBuf> = None;
        for (i, h) in self.search.hits.iter().enumerate() {
            if last != Some(&h.path) {
                rows.push((true, i));
                last = Some(&h.path);
            }
            rows.push((false, i));
        }
        let content = rows.len() as f32 * ROW_H;
        let sc = ui.scroll_in(list);
        self.search.scroll = (self.search.scroll + sc).clamp(0.0, (content - list.h).max(0.0));
        let old = Self::clip(ui, list);
        let first = (self.search.scroll / ROW_H) as usize;
        let mut open: Option<(PathBuf, usize, usize)> = None;
        for (k, (header, i)) in rows.iter().enumerate().skip(first).take((list.h / ROW_H) as usize + 2) {
            let h = &self.search.hits[*i];
            let ry = list.y + k as f32 * ROW_H - self.search.scroll;
            let rr = Rect::new(list.x, ry, list.w, ROW_H);
            if *header {
                let abs = root.as_ref().map(|r| r.join(&h.path)).unwrap_or_else(|| h.path.clone());
                fileicons::draw(ui, &abs, false, false, list.x + 8.0, ry + 3.0, 16.0);
                let name = h.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.fonts.draw(ui.c, &name, list.x + 28.0, ry + 15.5, 12.0, true, ch.text);
                let nw = ui.fonts.measure(&name, 12.0, true);
                let dir = h.path.parent().map(|d| d.display().to_string()).unwrap_or_default();
                let dir = ui.fonts.ellipsize(&dir, 11.0, false, (list.w - nw - 40.0).max(0.0));
                ui.fonts.draw(ui.c, &dir, list.x + 34.0 + nw, ry + 15.5, 11.0, false, ch.dim);
                continue;
            }
            let hit = ui.hit(rr);
            if hit.hover {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
            }
            let text = ui.fonts.ellipsize(&h.text, 12.0, false, list.w - 40.0);
            ui.fonts.draw(ui.c, &text, list.x + 28.0, ry + 15.5, 12.0, false, ch.text);
            if hit.clicked {
                let abs = root.as_ref().map(|r| r.join(&h.path)).unwrap_or_else(|| h.path.clone());
                open = Some((abs, h.line, h.col));
            }
        }
        ui.c.set_clip(old);
        if let Some((p, l, c)) = open {
            self.open_file(&p, Some((l, Some(c))));
            let q = self.search.query.chars().count();
            if let Some(t) = self.tabs.get_mut(self.active) {
                let s = t.doc.primary_sel().head;
                t.doc.set_sels(vec![Sel::new(s, (s + q).min(t.doc.len()))]);
            }
        }
    }

    fn status_bar(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ch.status_bg));
        ui.c.hline(r.x, r.y, r.w, ch.border);
        let base = r.y + 15.0;
        // Left: the message, or the folder.
        let (line_problem, lsp_items) = self.lsp_status();
        let left = match &self.status {
            Some((m, t)) if t.elapsed() < Duration::from_secs(8) => m.clone(),
            _ => self.settings_error.clone().or(line_problem).unwrap_or_else(|| self.root.as_ref().map(|p| p.display().to_string()).unwrap_or_default()),
        };
        let Some(t) = self.tabs.get(self.active) else {
            ui.fonts.draw(ui.c, &left, r.x + 10.0, base, 11.5, false, ch.status_text);
            return;
        };
        let p = t.doc.primary_sel();
        let line = t.doc.line_of(p.head);
        let col = t.doc.col_of(p.head) + 1;
        let mut items: Vec<(String, &str)> = lsp_items;
        let mut pos = tr!("Ln {}, Col {}", line + 1, col).to_string();
        let selected: usize = t.doc.sels().iter().map(|s| s.end() - s.start()).sum();
        if t.doc.sels().len() > 1 {
            pos = tr!("{} cursores", t.doc.sels().len()).to_string();
        } else if selected > 0 {
            pos.push_str(&tr!(" ({} escolhidos)", selected));
        }
        items.push((pos, "go.line"));
        items.push((if t.doc.soft_tabs { tr!("Espaços: {}", t.doc.tab_size).to_string() } else { tr!("Tabulação: {}", t.doc.tab_size).to_string() }, "edit.indentation"));
        items.push(("UTF-8".into(), ""));
        items.push((if t.crlf { "CRLF".into() } else { "LF".into() }, "edit.line_endings"));
        items.push((t.lang.label().to_string(), "language.choose"));
        let mut x = r.x + r.w - 10.0;
        let mut clicked = None;
        for (label, cmd) in items.iter().rev() {
            let w = ui.fonts.measure(label, 11.5, false);
            x -= w;
            let hr = Rect::new(x - 6.0, r.y + 1.0, w + 12.0, r.h - 1.0);
            if !cmd.is_empty() {
                let hit = ui.hit(hr);
                if hit.hover {
                    ui.c.fill_rect(hr.x, hr.y, hr.w, hr.h, &solid(ch.row_hover));
                }
                if hit.clicked {
                    clicked = Some(*cmd);
                }
            }
            ui.fonts.draw(ui.c, label, x, base, 11.5, false, ch.status_text);
            x -= 18.0;
        }
        let left = ui.fonts.ellipsize(&left, 11.5, false, (x - r.x - 20.0).max(0.0));
        ui.fonts.draw(ui.c, &left, r.x + 10.0, base, 11.5, false, ch.status_text);
        if let Some(c) = clicked {
            self.run(ui, c);
        }
    }

    fn editor(&mut self, ui: &mut Ui, r: Rect, taken: &[String], modal: bool, inactive: bool) -> Option<glove_ui::CodeResponse> {
        let dark = self.dark();
        let Some(i) = (!self.tabs.is_empty()).then_some(self.active) else {
            let msg = tr!("Nenhum arquivo aberto — Ctrl+P para achar um, Ctrl+N para um novo");
            let w = ui.fonts.measure(&msg, 13.0, false);
            ui.fonts.draw(ui.c, &msg, r.x + (r.w - w) / 2.0, r.y + r.h / 2.0, 13.0, false, rgba(140, 144, 150, 255));
            return None;
        };
        // The pairs of the language and the Tab Out, as the settings say.
        {
            let t = &mut self.tabs[i];
            let pairs = if self.s.autoclose { pairs_for(t.lang.id) } else { &[] };
            if t.doc.pairs != pairs {
                t.doc.pairs = pairs.to_vec();
            }
            t.doc.tab_out = self.s.tab_out;
        }
        // The colors: ask for the new version, at most every 40 ms while typing.
        self.sync_tab(i);
        {
            let t = &mut self.tabs[i];
            // Big files wait longer between colorings while typing (all the text is colored
            // again each time; the incremental one comes with tree-sitter).
            let pause = Duration::from_millis(40 + (t.doc.len() / 50_000) as u64);
            let due = t.asked.is_none_or(|(v, at)| v != t.doc.version && at.elapsed() > pause);
            if t.colored != t.doc.version && due && t.lang.id != "plaintext" {
                self.colorizer.request(t.id, t.doc.version, t.doc.rope(), t.lang, self.s.colorize_brackets);
                t.asked = Some((t.doc.version, Instant::now()));
            }
        }
        let colors = self.code_colors(dark);
        let mut added = self.agent_review_marks(i, dark);
        added.sort_unstable();
        // The options of the language of the tab over the general ones.
        let (ws, rulers, guides, wrap) = {
            let ls = match self.tabs.get(self.active) {
                Some(t) => self.s.for_lang(t.lang.name, t.lang.id),
                None => std::borrow::Cow::Borrowed(&self.s),
            };
            (ls.show_whitespace, ls.rulers.clone(), ls.indent_guides, ls.soft_wrap)
        };
        let blink_on = !self.s.cursor_blink || (self.activity.elapsed().as_millis() / BLINK.as_millis()) % 2 == 0;
        let look = CodeLook {
            font: &self.mono,
            px: self.font_size,
            line_height: self.s.line_height,
            colors,
            line_numbers: self.s.line_numbers,
            highlight_line: self.s.highlight_line,
            show_whitespace: ws,
            cursor_on: blink_on,
            rulers,
            indent_guides: guides,
            wrap,
            minimap: self.s.minimap && !self.zen,
            sticky_scroll: self.s.sticky_scroll,
            folding: self.s.folding,
            bracket_match: self.s.match_brackets,
        };
        let match_bg = if dark { rgba(100, 80, 20, 255) } else { rgba(255, 226, 140, 255) };
        let empty: Vec<(usize, usize)> = Vec::new();
        let tab_id = self.tabs[i].id;
        let matches: &[(usize, usize)] = match &self.find {
            Some(f) if f.computed_for(tab_id) => &f.matches,
            _ => &empty,
        };
        let utf8 = self.tabs[i].lsp.and_then(|s| self.ide_utf8(s)).unwrap_or(false);
        let no_diags = Vec::new();
        let diags = self.tabs[i].path.as_ref().and_then(|p| self.ide.diags.get(p)).unwrap_or(&no_diags);
        let lenses = self.lens_lines(self.tabs[i].id);
        let t = &mut self.tabs[i];
        t.view.inactive = inactive;
        if let Some(l) = t.center.take() {
            t.view.center_line(l, (look.px * look.line_height).round(), r.h);
        }
        let marks = t.doc.mark_lines();
        let lens_color = if dark { rgba(140, 146, 156, 255) } else { rgba(120, 126, 136, 255) };
        let sem = self.ide.sem.get(&t.id).map(|s| &s.lines);
        let mut deco = Deco { lenses: &lenses, lens_color, inline_diags: self.s.inline_diagnostics, sem, fg: look.colors.fg, spans: &t.spans, dark, syntax: self.color_theme.as_ref().map(|t| &t.syntax), matches, match_bg, diags, utf8, marks: &marks, added: &added };
        let skip = |k: &glove_ui::ui::KeyPress| modal || taken.iter().any(|c| c == &k.combo);
        let resp = scoped(ui, "gcode-editor", |ui| ui.code_view(&mut t.doc, &mut t.view, &look, &mut deco, &skip, r));
        if resp.moved {
            self.activity = Instant::now();
        }
        Some(resp)
    }

    fn tabs_ui(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        if std::mem::take(&mut self.raise) {
            ui.bring_to_front();
        }
        let items: Vec<tabbar::TabItem> = self
            .tabs
            .iter()
            .map(|t| tabbar::TabItem { title: t.name(), modified: t.doc.modified(), tip: t.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default() })
            .collect();
        let act = scoped(ui, "gcode-tabs", |ui| self.tabbar.ui(ui, r, &items, self.active, ch));
        match act {
            Some(tabbar::TabAct::Select(i)) => {
                if i != self.active {
                    self.push_history();
                    self.active = i;
                    self.tabs[i].view.take_focus = true;
                    self.session_dirty = true;
                    if self.s.autosave == Autosave::OnFocusChange {
                        self.save_all_quiet();
                    }
                }
            }
            Some(tabbar::TabAct::Close(i)) => self.close_tab(i),
            Some(tabbar::TabAct::New) => self.new_file(),
            None => {}
        }
    }

    fn save_all_quiet(&mut self) {
        for i in 0..self.tabs.len() {
            if self.tabs[i].doc.modified() && self.tabs[i].path.is_some() {
                self.save(i);
            }
        }
    }

    fn asks(&mut self, ui: &mut Ui) {
        let Some(ask) = &self.ask else { return };
        match ask {
            Ask::CloseTab(id) | Ask::Reload(id) if self.tab_index(*id).is_none() => {
                self.ask = None;
            }
            Ask::CloseTab(id) => {
                let id = *id;
                let i = self.tab_index(id).unwrap();
                let name = self.tabs[i].title().trim_start_matches("● ").to_string();
                let title = tr!("Salvar as alterações de “{}”?", name);
                let text = tr!("Se não salvar, as alterações se perdem.");
                if let Some(b) = ui.alert(AlertKind::Caution, &title, &text, &[&tr!("Não Salvar"), &tr!("Cancelar"), &tr!("Salvar")]) {
                    self.ask = None;
                    match b {
                        0 => self.close_tab_now(i),
                        2 => {
                            if self.tabs[i].path.is_none() {
                                self.sheet = Some((FileBrowser::save(self.root.clone(), &name), SheetFor::SaveAs(id, true)));
                            } else if self.save(i) {
                                self.close_tab_now(i);
                            }
                        }
                        _ => self.quitting = false,
                    }
                    if self.quitting {
                        self.quit(ui);
                    }
                }
            }
            Ask::Quit => {
                let n = self.tabs.iter().filter(|t| t.doc.modified()).count();
                let title = tr!("{} arquivo(s) com alterações não salvas", n);
                let text = tr!("Salvar antes de sair?");
                if let Some(b) = ui.alert(AlertKind::Caution, &title, &text, &[&tr!("Não Salvar"), &tr!("Cancelar"), &tr!("Salvar Tudo")]) {
                    self.ask = None;
                    match b {
                        0 => {
                            for t in &mut self.tabs {
                                t.doc.mark_saved();
                            }
                            self.quit(ui);
                        }
                        2 => {
                            self.save_all_quiet();
                            // Untitled ones are asked one by one.
                            if let Some(t) = self.tabs.iter().find(|t| t.doc.modified()) {
                                self.ask = Some(Ask::CloseTab(t.id));
                            } else {
                                self.quit(ui);
                            }
                        }
                        _ => self.quitting = false,
                    }
                }
            }
            Ask::Reload(id) => {
                let id = *id;
                let i = self.tab_index(id).unwrap();
                let name = self.tabs[i].title().trim_start_matches("● ").to_string();
                let title = tr!("“{}” mudou no disco", name);
                let text = tr!("O arquivo foi mudado por outro programa, e há alterações não salvas aqui.");
                if let Some(b) = ui.alert(AlertKind::Caution, &title, &text, &[&tr!("Manter as Minhas"), &tr!("Recarregar do Disco")]) {
                    self.ask = None;
                    let t = &mut self.tabs[i];
                    if b == 1 {
                        if let Some(p) = &t.path {
                            if let Ok(text) = std::fs::read_to_string(p) {
                                t.doc.replace_all(&text.replace("\r\n", "\n"));
                                t.doc.mark_saved();
                            }
                        }
                    }
                    t.mtime = t.path.as_deref().and_then(mtime);
                }
            }
        }
    }

    fn sheets(&mut self, ui: &mut Ui) {
        let Some((fb, _)) = &mut self.sheet else { return };
        let Some(choice) = ui.file_sheet(fb) else { return };
        let (_, what) = self.sheet.take().unwrap();
        let Choice::Picked(p) = choice else { return };
        match what {
            SheetFor::OpenFile => {
                self.open_file(&p, None);
            }
            SheetFor::OpenFolder => {
                // A window with a project: the folder opens in a window of its own (Adicionar
                // Pasta ao Projeto puts it in this one).
                if self.roots.is_empty() {
                    self.set_root(p, &[]);
                } else {
                    self.spawn_window(&[p.into_os_string()]);
                }
            }
            SheetFor::AddFolder => self.add_root(p),
            SheetFor::SaveAs(id, close) => self.save_as(id, p, close),
        }
    }
}

/// Each change as (line where it starts, lines removed, lines inserted), for the colors.
fn changes_to_line_shifts(doc: &CodeDoc, changes: &[Change]) -> Vec<(usize, usize, usize)> {
    changes
        .iter()
        .filter_map(|c| {
            let removed = c.removed.matches('\n').count();
            let inserted = c.inserted.matches('\n').count();
            if removed == 0 && inserted == 0 {
                return None;
            }
            let line = doc.line_of(c.start.min(doc.len()));
            Some((line, removed, inserted))
        })
        .collect()
}

impl CodeApp {
    /// One frame of a window (`ui`, timed by `GLOVE_CODE_TRACE`).
    fn frame(&mut self, ui: &mut Ui) {
        if ui.window_id() == newproj::PROJECT_WIN || ui.window_id() == newproj::FILE_WIN {
            self.java_window(ui);
            if std::mem::take(&mut self.redraw_main) {
                ui.redraw_all_windows();
            }
            return;
        }
        if ui.window_id() == changesig::WIN {
            let Some(w) = &mut self.sigwin else {
                ui.close = true;
                return;
            };
            match w.ui(ui) {
                changesig::Done::None => {}
                changesig::Done::Cancel => {
                    self.sigwin = None;
                    ui.close = true;
                }
                changesig::Done::Change(args) => {
                    if let Some(w) = self.sigwin.take() {
                        self.refactor_edit(w.server, w.tab, "changeSignature", w.params, args);
                    }
                    ui.close = true;
                    ui.redraw_all_windows();
                }
            }
            return;
        }
        if ui.window_id() == movewin::WIN {
            let Some(w) = &mut self.movewin else {
                ui.close = true;
                return;
            };
            match w.ui(ui) {
                movewin::Done::None => {}
                movewin::Done::Cancel => {
                    self.movewin = None;
                    ui.close = true;
                }
                movewin::Done::Search(q) => self.move_search(&q),
                movewin::Done::Move(dest) => {
                    if let Some(w) = self.movewin.take() {
                        self.move_to(w, dest);
                    }
                    ui.close = true;
                    ui.redraw_all_windows();
                }
            }
            if std::mem::take(&mut self.redraw_main) {
                ui.redraw_all_windows();
            }
            return;
        }
        if ui.window_id() == runwin::WIN {
            let Some(w) = &mut self.runwin else {
                ui.close = true;
                return;
            };
            match w.ui(ui) {
                runwin::Done::None => {}
                runwin::Done::Cancel => {
                    self.runwin = None;
                    ui.close = true;
                }
                runwin::Done::Saved(run) => {
                    let class = w.chosen_class();
                    self.runwin = None;
                    ui.close = true;
                    if run {
                        match self.jview.mains().into_iter().find(|(c, _)| *c == class) {
                            Some((_, f)) => self.java_launch_file(&f),
                            None => self.java_run(false),
                        }
                    }
                    ui.redraw_all_windows();
                }
            }
            return;
        }
        if ui.window_id() == generate::WIN {
            let Some(w) = &mut self.genwin else {
                ui.close = true;
                return;
            };
            match w.ui(ui) {
                generate::Done::None => {}
                generate::Done::Cancel => {
                    self.genwin = None;
                    ui.close = true;
                }
                generate::Done::Generate(method, params) => {
                    let (s, tab) = (w.server, w.tab);
                    self.genwin = None;
                    ui.close = true;
                    self.generate_chosen(s, tab, method, params);
                    ui.redraw_all_windows();
                }
            }
            return;
        }
        if ui.window_id() == fontwin::WIN {
            let Some(w) = &mut self.fontwin else {
                ui.close = true;
                return;
            };
            match w.ui(ui) {
                fontwin::Done::None => {}
                fontwin::Done::Cancel => {
                    self.fontwin = None;
                    ui.close = true;
                }
                fontwin::Done::Pick(family) => {
                    self.fontwin = None;
                    ui.close = true;
                    if let Some(f) = Fonts::load_family(&family) {
                        self.mono = f;
                        self.s.font_family = family;
                        if let Err(e) = self.s.save() {
                            self.say(e.to_string());
                        }
                    }
                    ui.redraw_all_windows();
                }
            }
            return;
        }
        if ui.window_id() == storewin::WIN {
            let Some(w) = &mut self.storewin else {
                ui.close = true;
                return;
            };
            if let storewin::Done::Changed = w.ui(ui) {
                self.extensions_changed();
                ui.redraw_all_windows();
            }
            return;
        }
        if ui.window_id() == serverswin::WIN {
            let rows = self.server_rows();
            let Some(w) = &mut self.serverswin else {
                ui.close = true;
                return;
            };
            match w.ui(ui, &rows) {
                serverswin::Done::None => {}
                serverswin::Done::Install(id) => {
                    if let Some(spec) = crate::core::servers::by_id(id) {
                        self.ide.installed.borrow_mut().remove(spec.id);
                        self.install_spec(spec);
                    }
                }
                serverswin::Done::Restart(id) => {
                    if let Some(spec) = crate::core::servers::by_id(id) {
                        self.restart_spec(spec);
                    }
                }
            }
            // While something installs or works, the state changes by itself.
            if rows.iter().any(|r| matches!(r.state, ide::ServerState::Installing(_) | ide::ServerState::Queued) || !r.work.is_empty()) {
                ui.redraw_all_windows();
            }
            return;
        }
        if self.storewin.is_some() || self.serverswin.is_some() {
            // The answers of the store and of the servers wake the app: their windows draw them.
            ui.redraw_all_windows();
        }
        if ui.window_id() == prefs::WIN {
            self.prefs_window(ui);
            if std::mem::take(&mut self.redraw_main) || !self.run_main.is_empty() {
                ui.redraw_all_windows();
            }
            return;
        }
        for c in std::mem::take(&mut self.run_main) {
            self.run(ui, c);
        }
        self.redraw_main = false;
        if !self.fds_registered {
            self.fds_registered = true;
            ui.watch_fd(self.waker.fd());
            if let Some(l) = &self.listener {
                ui.watch_fd(l.as_raw_fd());
            }
            if let Some(w) = &self.watch {
                ui.watch_fd(w.fd());
            }
        }
        // Colors that arrived.
        for c in self.colorizer.poll() {
            if let Some(t) = self.tabs.iter_mut().find(|t| t.id == c.doc) {
                if c.version <= t.doc.version && (t.colored == u64::MAX || c.version >= t.colored || t.colored > t.doc.version) {
                    t.spans = c.lines;
                    t.colored = c.version;
                    if c.version != t.doc.version {
                        // Still behind: the edits after it move the lines.
                        t.asked = None;
                    }
                }
            }
        }
        // What the language servers said (and the edits they follow).
        self.lsp_poll();
        self.agent_poll();
        self.mcp_poll(ui);
        if self.ide.move_later.as_ref().is_some_and(|(t, _, _)| t.elapsed() >= Duration::from_millis(1500)) {
            if let Some((_, w, d)) = self.ide.move_later.take() {
                self.move_to(w, d);
            }
        }
        if std::mem::take(&mut self.ide.redraw_dialogs) {
            ui.redraw_all_windows();
        }
        if let Some(w) = self.ide.sig_new.take() {
            self.sigwin = Some(w);
            ui.open_dialog_window(changesig::WIN, changesig::window());
        }
        if let Some(w) = self.ide.move_new.take() {
            self.movewin = Some(w);
            ui.open_dialog_window(movewin::WIN, movewin::window());
        }
        if let Some(w) = self.ide.gen_new.take() {
            let kind = w.kind;
            self.genwin = Some(w);
            ui.open_dialog_window(generate::WIN, generate::window(kind));
        }
        self.run_wait_poll();
        self.web_wait_poll(ui);
        for (name, dir, cmd) in std::mem::take(&mut self.run_many) {
            self.new_terminal(ui, Some(dir.clone()));
            if let Some(t) = self.terms.last_mut() {
                self.term_names.insert(t.fd(), name);
                t.send_keys(format!("cd {} && {cmd}\r", crate::core::java::sh_quote(&dir.display().to_string())).as_bytes());
            }
            self.focus_editor();
        }
        if let Some((dir, cmd)) = self.ide.run_queue.take() {
            self.run_in_terminal(ui, &dir, &cmd);
        }
        if self.run_later.as_ref().is_some_and(|(_, _, t)| t.elapsed() >= Duration::from_millis(400)) {
            let (fd, line, _) = self.run_later.take().unwrap();
            if let Some(t) = self.terms.iter_mut().find(|t| t.fd() == fd) {
                t.send_keys(line.as_bytes());
            }
        }
        let dark = self.dark();
        self.refresh_color_theme();
        let mut ch = Chrome::new(dark, ui.theme.accent);
        ch.editor_bg = self.code_colors(dark).bg;
        let (w, h) = (ui.c.w, ui.c.h);

        // ---- Keys → commands ----
        let modal = self.sheet.is_some() || self.ask.is_some();
        let mut taken: Vec<String> = Vec::new();
        let mut acts: Vec<&'static str> = Vec::new();
        let agent_typing = (self.agent.open && self.agent.has_focus) || self.agent.inline.is_some();
        // The name of a file of the tree being typed: its Enter and Esc are not the editor's.
        if self.naming.is_some() {
            taken.extend(["Return", "KP_Enter", "Escape"].map(String::from));
        }
        if !modal && self.palette.is_none() && !self.term_focus && !agent_typing {
            self.lsp_keys(ui, &mut taken);
            self.emmet_tab(ui, &mut taken);
            // Esc in the Zen mode, with nothing else to close: back to the window.
            if self.zen && ui.keys().iter().any(|k| k.combo == "Escape") && self.find.is_none() && self.ide.completion.is_none() && self.tabs.get(self.active).is_none_or(|t| t.doc.sels().len() == 1 && t.doc.primary_sel().is_empty() && !t.doc.snippet_active()) {
                self.zen = false;
                taken.push("Escape".into());
            }
        }
        if !modal {
            for k in ui.keys().to_vec() {
                if taken.contains(&k.combo) {
                    continue;
                }
                // A chord (Ctrl+K Ctrl+D): the first key waits for the second.
                if is_modifier(&k.combo) {
                    continue;
                }
                if let Some((first, at)) = self.chord.take() {
                    if at.elapsed() < Duration::from_secs(4) {
                        taken.push(k.combo.clone());
                        self.status = None;
                        if !k.combo.contains("Ctrl+") && !k.combo.contains("Alt+") {
                            ui.drop_typed();
                        }
                        let full = format!("{first} {}", k.combo);
                        match self.keymap.get(&full).copied() {
                            Some(cmd) => acts.push(cmd),
                            None => self.say(tr!("A combinação ({}) não é um comando.", full).to_string()),
                        }
                        continue;
                    }
                }
                if !(self.term_focus && self.term_open) {
                    let prefix = format!("{} ", k.combo);
                    if self.keymap.keys().any(|c| c.starts_with(&prefix)) {
                        self.chord = Some((k.combo.clone(), Instant::now()));
                        self.say(tr!("({}) pressionado. Esperando a segunda tecla…", k.combo).to_string());
                        taken.push(k.combo.clone());
                        continue;
                    }
                }
                if let Some(cmd) = self.keymap.get(&k.combo).copied() {
                    if self.palette.is_some() && !matches!(cmd, "palette" | "quick_open" | "go.line") {
                        continue;
                    }
                    // In the terminal the shell keeps Ctrl+C, Ctrl+D, Ctrl+W…; the window only
                    // these (as the commands the VS Code skips the shell for).
                    if ((self.term_focus && self.term_open) || agent_typing) && !TERM_COMMANDS.contains(&cmd) {
                        continue;
                    }
                    taken.push(k.combo.clone());
                    acts.push(cmd);
                }
            }
        }
        let menu: Vec<String> = ui.menu_actions().to_vec();
        for a in &menu {
            if a.starts_with("tree.") || a.starts_with("proj.") {
                self.tree_action(ui, a);
            } else if let Some(c) = commands::all().iter().find(|c| c.id == a) {
                acts.push(c.id);
            }
        }
        for a in acts {
            self.run(ui, a);
        }
        // Escape closes the find bar from the editor too.
        if self.find.is_some() && self.palette.is_none() && !taken.iter().any(|k| k == "Escape") && ui.keys().iter().any(|k| k.combo == "Escape") {
            self.find = None;
            taken.push("Escape".into());
            if let Some(t) = self.tabs.get_mut(self.active) {
                t.view.take_focus = true;
            }
        }

        // ---- Layout ----
        let zen = self.zen;
        let status = Rect::new(0.0, h - STATUS_H, w, STATUS_H);
        // The side bar and the terminal slide to (and from) the edge.
        // The clock of the frame (the same in all its passes); a late frame moves on at most
        // 50 ms, so the slide keeps its time and does not jump.
        let now = glove_ui::transition::now();
        let first = self.anim_at.is_none();
        let dt = self.anim_at.map(|t| now.saturating_duration_since(t).as_secs_f32()).unwrap_or(1.0).min(0.05);
        self.anim_at = Some(now);
        // The first frame shows them where they are, without sliding.
        let animate = glove_config::window_animations() && !first;
        let side_target = if self.side_visible && !zen { 1.0 } else { 0.0 };
        let term_target = if self.term_open && !self.terms.is_empty() && !zen { 1.0 } else { 0.0 };
        self.side_anim = slide(self.side_anim, side_target, dt, animate);
        self.term_anim = slide(self.term_anim, term_target, dt, animate);
        let agent_target = if self.agent.open && !zen { 1.0 } else { 0.0 };
        self.agent.anim = slide(self.agent.anim, agent_target, dt, animate);
        if self.agent.anim != agent_target {
            ui.wake_after(Duration::from_millis(16));
        }
        let agent_full = self.agent.width().clamp(300.0, (w * 0.6).max(300.0));
        let agent_w = (agent_full * ease(self.agent.anim)).round();
        // The next frame, as the kit's transitions ask it (not `redraw`, which draws the
        // same frame again, up to three times, each moving the slide only a little).
        if self.side_anim != side_target || self.term_anim != term_target {
            ui.wake_after(Duration::from_millis(16));
        }
        let side_full = self.s.tree_width.clamp(140.0, (w * 0.6).max(140.0));
        let side_w = (side_full * ease(self.side_anim)).round();
        let main = Rect::new(side_w, 0.0, w - side_w - agent_w, h - if zen { 0.0 } else { STATUS_H });
        if side_w > 0.0 {
            let old = Self::clip(ui, Rect::new(0.0, 0.0, side_w, h - STATUS_H));
            self.sidebar(ui, Rect::new(side_w - side_full, 0.0, side_full, h - STATUS_H), ch);
            ui.c.set_clip(old);
            ui.c.fill_rect(side_w - 1.0, 0.0, 1.0, h - STATUS_H, &solid(ch.border));
        }
        if side_w > 0.0 && self.side_anim >= 1.0 {
            // The divider drags.
            let div = Rect::new(side_w - 3.0, 0.0, 6.0, h - STATUS_H);
            let hit = ui.hit(div);
            if hit.hover || self.tree_drag.is_some() {
                ui.set_cursor(glove_ui::Cursor::ColResize);
            }
            if hit.pressed {
                self.tree_drag = Some((ui.pointer().0, self.s.tree_width));
            }
            if let Some((x0, w0)) = self.tree_drag {
                if ui.mouse_down() {
                    self.s.tree_width = (w0 + ui.pointer().0 - x0).clamp(140.0, (w * 0.6).max(140.0));
                } else {
                    self.tree_drag = None;
                    let _ = self.s.save();
                }
            }
        }
        let term_full = self.s.terminal_height.clamp(80.0, (main.h - 120.0).max(80.0));
        let term_h = if self.terms.is_empty() { 0.0 } else { (term_full * ease(self.term_anim)).round() };
        let tabs_r = Rect::new(main.x, main.y, main.w, TAB_STRIP_H);
        let tab_h = if zen { 0.0 } else { TAB_STRIP_H };
        let crumbs_h = if self.s.breadcrumbs && !zen && !self.tabs.is_empty() { 24.0 } else { 0.0 };
        let crumbs_r = Rect::new(main.x, main.y + tab_h, main.w, crumbs_h);
        let mut editor_r = Rect::new(main.x, main.y + tab_h + crumbs_h, main.w, main.h - tab_h - crumbs_h - term_h);
        if zen {
            // The text in the middle, at most about 120 columns wide.
            ui.c.fill_rect(main.x, main.y, main.w, main.h, &solid(ch.editor_bg));
            let max = (self.font_size * 0.62 * 124.0).max(560.0);
            if editor_r.w > max {
                editor_r.x += (editor_r.w - max) / 2.0;
                editor_r.w = max;
            }
            editor_r.y += 12.0;
            editor_r.h -= 12.0;
        }
        // The preview beside the text (the Markdown, the SVG) or in its place (a picture).
        let shown = self.tabs.get(self.active).map(|t| (t.id, t.virt.as_deref() == Some(PICTURE), t.path.clone()));
        let mut picture = false;
        let mut prev_r = None;
        if let Some((id, pic, Some(path))) = shown {
            if pic && !self.previews.contains_key(&id) {
                self.previews.insert(id, preview::Preview::new(preview::Kind::Picture, &path));
            }
            if self.previews.contains_key(&id) {
                picture = pic;
                if pic {
                    prev_r = Some(editor_r);
                } else {
                    let w = (editor_r.w / 2.0).round();
                    prev_r = Some(Rect::new(editor_r.x + editor_r.w - w, editor_r.y, w, editor_r.h));
                    editor_r.w -= w;
                }
            }
        }
        if crumbs_h > 0.0 {
            self.breadcrumbs(ui, crumbs_r, ch);
        }
        // A click out of the box closes it before anything else, and counts where it fell.
        if ui.mouse_pressed() && self.palette.as_ref().is_some_and(|p| p.rect.is_some_and(|r| !r.contains(ui.pointer()))) {
            self.palette = None;
            ui.redraw = true;
        }
        let overlay_open = self.palette.is_some();
        // A click in the editor takes the keyboard back from the terminal.
        if self.term_focus && ui.mouse_pressed() && editor_r.contains(ui.pointer()) {
            self.term_focus = false;
        }
        let term_keys = self.term_focus && self.term_open && term_h > 0.0;
        if term_keys && !overlay_open && !modal {
            // The typing goes to the shell, not to a field or the editor.
            ui.drop_focus();
        }
        // The popups of the language servers keep the mouse where they are.
        // The box at the top keeps its clicks (a pick does not move the cursor below it).
        for r in self.ide.reserved.clone().into_iter().chain(self.agent.review_rects.clone()).chain(self.ide.gutter.rects.iter().map(|g| g.0)).chain(self.ide.lamps.clone()).chain(self.ide.color_rects.clone()).chain(self.ide.lens_rects.clone()).chain(self.palette.as_ref().and_then(|p| p.rect)) {
            ui.reserve(r);
        }
        let lsp_modal = self.lsp_modal();
        let agent_keys = (self.agent.open && self.agent.has_focus) || self.agent.inline.is_some();
        let resp = if picture { None } else { self.editor(ui, editor_r, &taken, overlay_open || modal || term_keys || lsp_modal || agent_keys, (term_keys || agent_keys) && !overlay_open && !modal) };
        ui.unreserved(|_| ());
        if let Some(pr) = prev_r {
            self.preview_ui(ui, pr, ch);
        }
        if let Some(resp) = resp.filter(|_| !overlay_open && !modal) {
            self.run_gutter(ui, editor_r, &resp);
            self.color_gutter(ui, editor_r, &resp);
            self.diag_gutter(ui, editor_r, &resp);
            self.lens_clicks(ui, &resp);
            if let (Some((a, b)), true) = (resp.pasted, self.s.format_on_paste) {
                self.format_pasted(a, b);
            }
            self.after_editor(ui, &resp, editor_r);
            self.tags_follow(&resp);
            self.agent_review_buttons(ui, editor_r, &resp, ch);
            self.inline_ui(ui, editor_r, &resp, ch);
        }
        if !zen {
            self.tabs_ui(ui, tabs_r, ch);
        }
        if term_h > 0.0 {
            // While it slides, the panel keeps its size and goes under the edge (the shell
            // is not resized at each frame).
            let tr_ = Rect::new(main.x, main.y + main.h - term_h, main.w, term_full);
            let blocked = overlay_open || modal || !self.term_open;
            let focus = self.term_focus;
            if blocked {
                self.term_focus = false;
            }
            let old = Self::clip(ui, Rect::new(main.x, main.y, main.w, main.h));
            self.terminal_panel(ui, tr_, ch, &taken);
            ui.c.set_clip(old);
            if blocked {
                self.term_focus = focus;
            }
        }
        if agent_w > 0.0 {
            let pr = Rect::new(w - agent_w, 0.0, agent_w, h - STATUS_H);
            let old = Self::clip(ui, pr);
            scoped(ui, "gcode-agent", |ui| self.agent_panel(ui, Rect::new(w - agent_w, 0.0, agent_full, h - STATUS_H), ch, dark));
            ui.c.set_clip(old);
        }

        // ---- Find bar ----
        if let (Some(f), Some(t)) = (&mut self.find, self.tabs.get_mut(self.active)) {
            match scoped(ui, "gcode-find", |ui| f.ui(ui, editor_r, t.id, &mut t.doc, dark)) {
                findbar::Action::Close => {
                    self.find = None;
                    t.view.take_focus = true;
                }
                findbar::Action::Moved | findbar::Action::Changed => {
                    let lh = (self.font_size * self.s.line_height).round();
                    let line = t.doc.line_of(t.doc.primary_sel().head);
                    t.view.reveal_line(line, lh, editor_r.h);
                }
                findbar::Action::None => {}
            }
        }

        if !overlay_open && !modal && !term_keys {
            scoped(ui, "gcode-lsp", |ui| self.lsp_popups(ui, ch, dark));
        } else {
            self.ide.reserved.clear();
        }

        // ---- The command box ----
        if self.palette.is_some() {
            let commands = self.commands_for_palette();
            let recent: Vec<PathBuf> = {
                let mut v: Vec<PathBuf> = Vec::new();
                for (i, t) in self.tabs.iter().enumerate() {
                    if i != self.active {
                        if let Some(p) = &t.path {
                            v.push(p.clone());
                        }
                    }
                }
                v
            };
            let languages: Vec<(&'static str, &'static str)> = lang::LANGUAGES.iter().chain(lang::extension_languages()).map(|l| (l.id, l.name)).collect();
            let lines = self.tabs.get(self.active).map(|t| t.doc.lines()).unwrap_or(1);
            let root = self.root.clone();
            let themes: Vec<(String, bool)> = if self.palette.as_ref().is_some_and(|p| p.mode == Mode::Theme) {
                if self.theme_list.is_none() {
                    let mut l = vec![(crate::core::themes::GLOVE.to_string(), dark)];
                    l.extend(crate::core::themes::color_themes().into_iter().map(|t| (t.name, t.dark)));
                    self.theme_list = Some(l);
                }
                self.theme_list.clone().unwrap_or_default()
            } else {
                self.theme_list = None;
                Vec::new()
            };
            let sym_mode = self.palette.as_ref().map(|p| p.effective()).filter(|(m, _)| matches!(m, Mode::Symbols | Mode::ProjectSymbols));
            if let Some((m, q)) = &sym_mode {
                self.want_symbols(*m == Mode::ProjectSymbols, q);
            }
            let symbols = if sym_mode.is_some() { self.ide.symbols.clone() } else { Vec::new() };
            if self.palette.as_ref().is_some_and(|p| p.mode == Mode::Tasks) {
                if self.task_list.is_none() {
                    self.task_list = Some(self.project_tasks());
                }
            } else {
                self.task_list = None;
            }
            let tasks: Vec<(String, String)> = self.task_list.iter().flatten().map(|t| (t.label.clone(), format!("{} · {}", t.source, t.cmd))).collect();
            let ctx = palette::Ctx { root: root.as_deref(), commands: &commands, recent: &recent, lines, languages: &languages, themes: &themes, symbols: &symbols, tasks: &tasks, dark };
            let pal = self.palette.as_mut().unwrap();
            let out = ui.unreserved(|ui| scoped(ui, "gcode-palette", |ui| pal.ui(ui, main, &ctx)));
            match out {
                Outcome::Nothing => {}
                Outcome::Close => {
                    self.palette = None;
                    if let Some(t) = self.tabs.get_mut(self.active) {
                        t.view.take_focus = true;
                    }
                }
                Outcome::Pick(p) => {
                    self.palette = None;
                    if let Some(t) = self.tabs.get_mut(self.active) {
                        t.view.take_focus = true;
                    }
                    match p {
                        Pick::File(path) => {
                            self.open_file(&path, None);
                        }
                        Pick::Command(id) => self.run(ui, id),
                        Pick::Line(l, c) => {
                            self.push_history();
                            self.goto(l, c);
                        }
                        // A recent project: here if the window has none, else a window of its own.
                        Pick::Project(p) => {
                            if self.roots.contains(&p) {
                            } else if self.roots.is_empty() {
                                self.set_root(p, &[]);
                            } else {
                                self.spawn_window(&[p.into_os_string()]);
                            }
                        }
                        Pick::Task(i) => {
                            if let Some(t) = self.task_list.take().and_then(|l| l.into_iter().nth(i)) {
                                self.run_task(t);
                            }
                        }
                        Pick::Symbol(i) => self.goto_symbol(i, sym_mode.as_ref().is_some_and(|(m, _)| *m == Mode::ProjectSymbols)),
                        Pick::Theme(name) => {
                            let glove = name == crate::core::themes::GLOVE;
                            let theme_dark = if glove { dark } else { themes.iter().find(|t| t.0 == name).is_some_and(|t| t.1) };
                            let name = if glove { String::new() } else { name };
                            if theme_dark {
                                self.s.theme_dark = name;
                            } else {
                                self.s.theme_light = name;
                            }
                            // A theme of the other mode turns the mode (as in the Zed).
                            if theme_dark != dark {
                                self.s.theme = if theme_dark { ThemeMode::Dark } else { ThemeMode::Light };
                            }
                            let _ = self.s.save();
                            self.color_theme_name = None;
                        }
                        Pick::Language(id) => {
                            let a = self.active;
                            self.lsp_forget(a);
                            if let (Some(t), Some(l)) = (self.tabs.get_mut(self.active), lang::by_id(id)) {
                                t.lang = l;
                                t.colored = u64::MAX;
                                t.asked = None;
                                t.spans.clear();
                            }
                        }
                    }
                }
            }
        }

        if !zen {
            self.status_bar(ui, status, ch);
        }
        self.asks(ui);
        self.sheets(ui);

        // Autosave after a pause.
        if let (Autosave::AfterDelay(ms), Some(at)) = (self.s.autosave, self.last_edit) {
            if at.elapsed() >= Duration::from_millis(ms) {
                self.last_edit = None;
                self.save_all_quiet();
            }
        }
        // Title: file — folder — Glove Code.
        let mut title = String::new();
        if let Some(t) = self.tabs.get(self.active) {
            title.push_str(&t.title());
            title.push_str(" — ");
        }
        if let Some(r) = &self.root {
            title.push_str(&r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            title.push_str(" — ");
        }
        title.push_str("Glove Code");
        if title != self.title {
            ui.set_title(&title);
            self.title = title;
        }
        self.save_session();
    }
}

impl glove_ui::App for CodeApp {
    fn ui(&mut self, ui: &mut Ui) {
        let t0 = trace::on().then(|| (std::time::Instant::now(), ui.c.recording()));
        self.frame(ui);
        if let Some((t0, notes)) = t0 {
            trace::frame(ui.window_id(), t0.elapsed(), notes);
        }
    }

    fn tick(&self) -> Option<Duration> {
        // Work waiting for a pause: the colors of the text typed, the autosave.
        let colors_due = self.tabs.get(self.active).is_some_and(|t| t.lang.id != "plaintext" && t.colored != t.doc.version && t.asked.is_none_or(|(v, _)| v != t.doc.version));
        if colors_due || (matches!(self.s.autosave, Autosave::AfterDelay(_)) && self.last_edit.is_some()) {
            return Some(Duration::from_millis(50));
        }
        if self.ide.waiting() || self.run_later.is_some() || self.newproj.as_ref().is_some_and(|w| w.waiting()) {
            return Some(Duration::from_millis(100));
        }
        // The JAVA view follows the tests and the application of Run.
        if self.side_visible && self.side == Side::Java {
            return Some(if self.jview.waiting() { Duration::from_millis(500) } else { Duration::from_secs(2) }.min(if self.s.cursor_blink && !self.tabs.is_empty() { BLINK } else { Duration::MAX }));
        }
        if self.s.cursor_blink && !self.tabs.is_empty() {
            return Some(BLINK);
        }
        None
    }

    fn fd_ready_on(&mut self, fd: RawFd) -> bool {
        if let Some(t) = self.terms.iter_mut().find(|t| t.fd() == fd) {
            return t.read();
        }
        if fd == self.waker.fd() {
            self.waker.drain();
        } else if self.listener.as_ref().is_some_and(|l| l.as_raw_fd() == fd) {
            self.accept_requests();
        } else if self.watch.as_ref().is_some_and(|w| w.fd() == fd) {
            self.file_changes();
        }
        true
    }

    fn window_closed(&mut self, id: u32) {
        if id == prefs::WIN {
            self.prefs = None;
        }
        if id == storewin::WIN {
            self.storewin = None;
        }
        if id == fontwin::WIN {
            self.fontwin = None;
        }
        if id == serverswin::WIN {
            self.serverswin = None;
        }
        if id == newproj::PROJECT_WIN {
            self.newproj = None;
        }
        if id == newproj::FILE_WIN {
            self.newfile = None;
        }
        if id == generate::WIN {
            self.genwin = None;
        }
        if id == runwin::WIN {
            self.runwin = None;
        }
        if id == movewin::WIN {
            self.movewin = None;
        }
        if id == changesig::WIN {
            self.sigwin = None;
        }
    }

    fn close_window(&mut self, id: u32) -> bool {
        if id == prefs::WIN || id == newproj::PROJECT_WIN || id == newproj::FILE_WIN || id == generate::WIN || id == runwin::WIN || id == movewin::WIN || id == changesig::WIN || id == storewin::WIN || id == serverswin::WIN || id == fontwin::WIN {
            return true;
        }
        self.close_requested()
    }

    fn close_requested(&mut self) -> bool {
        if self.tabs.iter().any(|t| t.doc.modified()) {
            self.ask = Some(Ask::Quit);
            self.quitting = true;
            return false;
        }
        self.session_dirty = true;
        self.save_session();
        self.lsp_shutdown();
        true
    }

    fn menus(&self) -> Vec<Menu> {
        let k = |id: &str| commands::shortcut_of(&self.keymap, id);
        let item = |id: &str, label: &str| MenuItem::new(id, &label, &k(id));
        let raw = |label: &str, combo: &str| MenuItem::new("", &label, combo);
        vec![
            Menu::new(
                &tr!("Arquivo"),
                vec![
                    item("file.new", tr!("Novo Arquivo")),
                    item("java.new_project", tr!("Novo Projeto…")),
                    item("java.new_class", tr!("Novo Arquivo Java…")),
                    MenuItem::Separator,
                    item("file.new_window", tr!("Nova Janela")),
                    MenuItem::Separator,
                    item("file.open", tr!("Abrir Arquivo…")),
                    item("file.open_folder", tr!("Abrir Pasta…")),
                    item("file.recent", tr!("Abrir Recente…")),
                    item("file.add_folder", tr!("Adicionar Pasta ao Projeto…")),
                    item("file.close_project", tr!("Fechar Projeto")),
                    MenuItem::Separator,
                    item("file.save", tr!("Salvar")),
                    item("file.save_as", tr!("Salvar Como…")),
                    item("file.save_all", tr!("Salvar Tudo")),
                    item("file.revert", tr!("Voltar ao Salvo")),
                    MenuItem::Separator,
                    item("file.close", tr!("Fechar a Aba")),
                    item("file.close_all", tr!("Fechar Todas as Abas")),
                    item("file.reopen", tr!("Reabrir a Aba Fechada")),
                    MenuItem::Separator,
                    item("settings", tr!("Preferências…")),
                    item("extensions", tr!("Extensões…")),
                    item("theme.choose", tr!("Tema de Cores…")),
                    item("lsp.servers", tr!("Servidores das Linguagens…")),
                    item("settings.keymap", tr!("Atalhos de Teclado…")),
                    item("settings.import_vscode", tr!("Importar do VS Code")),
                    item("settings.import_zed", tr!("Importar do Zed")),
                ],
            ),
            Menu::new(
                &tr!("Editar"),
                vec![
                    raw(tr!("Desfazer"), "Ctrl+Z"),
                    raw(tr!("Refazer"), "Ctrl+Shift+Z"),
                    MenuItem::Separator,
                    raw(tr!("Recortar"), "Ctrl+X"),
                    raw(tr!("Copiar"), "Ctrl+C"),
                    raw(tr!("Colar"), "Ctrl+V"),
                    MenuItem::Separator,
                    item("find", tr!("Buscar")),
                    item("replace", tr!("Substituir")),
                    item("search.project", tr!("Buscar no Projeto")),
                    MenuItem::Separator,
                    item("lsp.complete", tr!("Sugerir")),
                    item("lsp.actions", tr!("Correção Rápida…")),
                    item("lsp.rename", tr!("Renomear o Símbolo…")),
                    item("lsp.organize_imports", tr!("Organizar os Imports")),
                    item("lsp.format", tr!("Formatar o Documento")),
                    MenuItem::Separator,
                    item("edit.comment", tr!("Comentar a Linha")),
                    item("edit.indent", tr!("Recuar")),
                    item("edit.outdent", tr!("Desfazer o Recuo")),
                    item("edit.delete_line", tr!("Apagar a Linha")),
                    item("edit.block_comment", tr!("Comentário de Bloco")),
                    MenuItem::submenu(
                        &tr!("Linhas"),
                        vec![
                            item("edit.join", tr!("Juntar as Linhas")),
                            item("edit.sort_asc", tr!("Ordenar (A–Z)")),
                            item("edit.sort_desc", tr!("Ordenar (Z–A)")),
                            item("edit.sort_unique", tr!("Ordenar e Tirar as Repetidas")),
                            item("edit.trim", tr!("Tirar os Espaços do Fim")),
                        ],
                    ),
                    MenuItem::submenu(
                        &tr!("Maiúsculas e Minúsculas"),
                        vec![item("edit.upper", tr!("MAIÚSCULAS")), item("edit.lower", tr!("minúsculas")), item("edit.title", tr!("Iniciais Maiúsculas"))],
                    ),
                    MenuItem::Separator,
                    item("snippet.insert", tr!("Inserir Trecho…")),
                    item("emmet.expand", tr!("Expandir a Abreviação do Emmet")),
                    item("snippet.configure", tr!("Configurar os Trechos…")),
                ],
            ),
            Menu::new(
                &tr!("Seleção"),
                vec![
                    raw(tr!("Selecionar Tudo"), "Ctrl+A"),
                    raw(tr!("Selecionar a Linha"), "Ctrl+L"),
                    MenuItem::Separator,
                    raw(tr!("Mais um Cursor Acima"), "Ctrl+Alt+Up"),
                    raw(tr!("Mais um Cursor Abaixo"), "Ctrl+Alt+Down"),
                    item("edit.next_match", tr!("Mais um Cursor na Próxima Ocorrência")),
                    item("edit.all_matches", tr!("Cursores em Todas as Ocorrências")),
                    item("edit.skip_match", tr!("Pular para a Próxima Ocorrência")),
                    item("cursor.undo", tr!("Desfazer o Movimento do Cursor")),
                    MenuItem::Separator,
                    item("edit.expand", tr!("Expandir a Seleção")),
                    item("edit.shrink", tr!("Encolher a Seleção")),
                    MenuItem::Separator,
                    item("edit.copy_up", tr!("Copiar a Linha para Cima")),
                    item("edit.copy_down", tr!("Copiar a Linha para Baixo")),
                    item("edit.move_up", tr!("Mover a Linha para Cima")),
                    item("edit.move_down", tr!("Mover a Linha para Baixo")),
                ],
            ),
            Menu::new(
                &tr!("Visualizar"),
                vec![
                    item("palette", tr!("Todos os Comandos…")),
                    MenuItem::Separator,
                    item("view.explorer", tr!("Arquivos")),
                    item("view.sidebar", tr!("Barra Lateral")),
                    item("view.terminal", tr!("Terminal")),
                    item("lsp.problems", tr!("Problemas")),
                    MenuItem::Separator,
                    item("view.zoom_in", tr!("Aumentar a Fonte")),
                    item("view.zoom_out", tr!("Diminuir a Fonte")),
                    item("view.zoom_reset", tr!("Tamanho Normal")),
                    item("view.whitespace", tr!("Mostrar os Espaços")),
                    MenuItem::Separator,
                    item("view.wrap", tr!("Quebrar as Linhas Longas")).checked(self.s.soft_wrap.is_some()),
                    item("view.minimap", tr!("Minimapa")).checked(self.s.minimap),
                    item("view.sticky", tr!("Cabeçalhos Fixos")).checked(self.s.sticky_scroll),
                    item("view.breadcrumbs", tr!("Caminho no Alto")).checked(self.s.breadcrumbs),
                    item("view.guides", tr!("Guias de Recuo")).checked(self.s.indent_guides),
                    item("view.zen", tr!("Modo Zen")).checked(self.zen),
                    MenuItem::submenu(
                        &tr!("Dobrar"),
                        vec![
                            item("fold.toggle", tr!("Dobrar ou Desdobrar")),
                            item("fold.fold", tr!("Dobrar a Região")),
                            item("fold.unfold", tr!("Desdobrar a Região")),
                            MenuItem::Separator,
                            item("fold.all", tr!("Dobrar Tudo")),
                            item("fold.level1", tr!("Dobrar o Nível 1")),
                            item("fold.level2", tr!("Dobrar o Nível 2")),
                            item("fold.unfold_all", tr!("Desdobrar Tudo")),
                        ],
                    ),
                    MenuItem::Separator,
                    item("language.choose", tr!("Linguagem do Arquivo…")),
                ],
            ),
            Menu::new(
                &tr!("Ir"),
                vec![
                    item("quick_open", tr!("Ir para Arquivo…")),
                    item("go.line", tr!("Ir para Linha…")),
                    item("go.symbol", tr!("Ir para o Símbolo no Arquivo…")),
                    item("go.symbol_project", tr!("Ir para o Símbolo no Projeto…")),
                    MenuItem::Separator,
                    item("go.back", tr!("Voltar")),
                    item("go.forward", tr!("Avançar")),
                    item("go.bracket", tr!("Ir para o Par do Colchete")),
                    MenuItem::submenu(
                        &tr!("Marcadores"),
                        vec![
                            item("bookmark.toggle", tr!("Marcar ou Desmarcar a Linha")),
                            item("bookmark.next", tr!("Próximo Marcador")),
                            item("bookmark.prev", tr!("Marcador Anterior")),
                            item("bookmark.clear", tr!("Tirar Todos os Marcadores")),
                        ],
                    ),
                    MenuItem::Separator,
                    item("lsp.definition", tr!("Ir para a Definição")),
                    item("lsp.type_definition", tr!("Ir para a Definição do Tipo")),
                    item("lsp.implementation", tr!("Ir para as Implementações")),
                    item("lsp.references", tr!("Achar Todas as Referências")),
                    item("lsp.call_hierarchy", tr!("Hierarquia de Chamadas")),
                    item("lsp.type_hierarchy", tr!("Hierarquia de Tipos")),
                    MenuItem::Separator,
                    item("lsp.next_problem", tr!("Próximo Problema")),
                    item("lsp.prev_problem", tr!("Problema Anterior")),
                    MenuItem::Separator,
                    item("tab.next", tr!("Próxima Aba")),
                    item("tab.prev", tr!("Aba Anterior")),
                ],
            ),
            Menu::new(&tr!("Executar"), vec![item("java.run", tr!("Executar")), item("java.test", tr!("Testar")), item("java.run_configs", tr!("Configurações de Execução…")), MenuItem::Separator, item("task.spawn", tr!("Tarefa…")), item("task.rerun", tr!("Executar a Última Tarefa")), MenuItem::Separator, item("lsp.restart", tr!("Reiniciar o Servidor da Linguagem"))]),
            Menu::new(&tr!("Ajuda"), vec![item("help", tr!("Ajuda do Glove Code"))]),
        ]
    }
}

/// The pairs that close by themselves in a language: in Rust the quote is a lifetime, in plain
/// text an apostrophe; the others have the usual ones.
fn pairs_for(lang: &str) -> &'static [(char, char)] {
    const NO_QUOTE: [(char, char); 5] = [('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('`', '`')];
    const PLAIN: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')];
    match lang {
        "rust" | "markdown" | "ocaml" | "haskell" | "lisp" | "clojure" | "scheme" => &NO_QUOTE,
        "plaintext" | "text" => &PLAIN,
        _ => &glove_ui::code::DEFAULT_PAIRS,
    }
}

/// A key that only modifies (it does not end a chord).
fn is_modifier(combo: &str) -> bool {
    let key = combo.rsplit('+').next().unwrap_or(combo);
    if key.trim().is_empty() {
        return true;
    }
    matches!(key, "Control_L" | "Control_R" | "Shift_L" | "Shift_R" | "Alt_L" | "Alt_R" | "Super_L" | "Super_R" | "Meta_L" | "Meta_R" | "ISO_Level3_Shift" | "Caps_Lock" | "Num_Lock")
}

/// The way of a sliding panel: from `cur` to `target` (0 or 1) in about 180 ms.
fn slide(cur: f32, target: f32, dt: f32, animate: bool) -> f32 {
    if !animate {
        return target;
    }
    let step = dt / 0.18;
    if cur < target { (cur + step).min(target) } else { (cur - step).max(target) }
}

/// The ease of the slide (slow at both ends).
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
