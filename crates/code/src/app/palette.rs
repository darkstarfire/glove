//! The box at the top of the editor (as in the VS Code): Go to File (Ctrl+P), the command
//! palette (Ctrl+Shift+P, or ">" in the box), Go to Line (Ctrl+G, or ":") and the language
//! of the file. Up and Down choose, Enter opens, Escape closes.

use crate::core::project;
use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::paint::Color;
use glove_ui::ui::Key;
use glove_ui::{Rect, Ui};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Files,
    Commands,
    Line,
    Language,
    /// The projects opened before (Abrir Recente).
    Projects,
    /// The color themes (Glove's and the Zed's of the extensions).
    Theme,
    /// The symbols of the file ("@", Ctrl+Shift+O) and of the project ("#", Ctrl+T).
    Symbols,
    ProjectSymbols,
    /// The tasks of the project (tasks.json, npm, cargo, make).
    Tasks,
}

pub enum Pick {
    File(PathBuf),
    Command(&'static str),
    Line(usize, Option<usize>),
    Language(&'static str),
    Project(PathBuf),
    Theme(String),
    Symbol(usize),
    Task(usize),
}

pub enum Outcome {
    Nothing,
    Close,
    Pick(Pick),
}

/// One row of the list.
pub struct Item {
    pub label: String,
    pub detail: String,
    pub key: String,
    pick: PickKey,
}

#[derive(Clone)]
enum PickKey {
    Project(PathBuf),
    File(PathBuf),
    Command(&'static str),
    Language(&'static str),
    Theme(String),
    Symbol(usize),
    Task(usize),
}

pub struct Palette {
    pub mode: Mode,
    pub query: String,
    sel: usize,
    first: usize,
    fresh: bool,
    /// The files of the project (relative), read when the box opens.
    files: Vec<PathBuf>,
    /// Where the box was drawn (a click out of it closes it, and counts where it fell).
    pub rect: Option<Rect>,
    /// With more than one project: the projects (the files are `name-of-the-project/path`).
    roots: Vec<PathBuf>,
}

/// What the box needs from the app.
pub struct Ctx<'a> {
    pub root: Option<&'a std::path::Path>,
    /// Commands: (id, title, shortcut, words to find it by: the id and the Zed names).
    pub commands: &'a [(&'static str, String, String, String)],
    /// The open files first when nothing is typed (relative to the root when inside it).
    pub recent: &'a [PathBuf],
    pub lines: usize,
    pub languages: &'a [(&'static str, &'static str)],
    /// The themes: name and whether dark.
    pub themes: &'a [(String, bool)],
    /// The symbols the server gave (of the file or of the project).
    pub symbols: &'a [crate::core::lsp::Symbol],
    /// The tasks: name and command.
    pub tasks: &'a [(String, String)],
    pub dark: bool,
}

const ROWS: usize = 12;
const ROW_H: f32 = 26.0;

impl Palette {
    pub fn new(mode: Mode, root: Option<&std::path::Path>) -> Self {
        let files = match (mode, root) {
            (Mode::Files, Some(r)) => project::files(r, 50_000),
            _ => Vec::new(),
        };
        let query = match mode {
            Mode::Commands => ">".into(),
            Mode::Line => ":".into(),
            Mode::Symbols => "@".into(),
            Mode::ProjectSymbols => "#".into(),
            _ => String::new(),
        };
        Self { mode, query, sel: 0, first: 0, fresh: true, files, rect: None, roots: Vec::new() }
    }

    /// Go to File over every project of the window: the files carry the project name in front.
    pub fn files_of(roots: &[PathBuf]) -> Self {
        if roots.len() <= 1 {
            return Self::new(Mode::Files, roots.first().map(PathBuf::as_path));
        }
        let mut p = Self::new(Mode::Files, None);
        for r in roots {
            let name = r.file_name().map(PathBuf::from).unwrap_or_default();
            p.files.extend(project::files(r, 50_000 / roots.len()).into_iter().map(|f| name.join(f)));
        }
        p.roots = roots.to_vec();
        p
    }

    /// The file of a row (with several projects, the first part is the project).
    fn resolve(&self, p: &std::path::Path) -> Option<PathBuf> {
        let mut parts = p.components();
        let first = parts.next()?.as_os_str().to_os_string();
        let root = self.roots.iter().find(|r| r.file_name() == Some(first.as_os_str()))?;
        Some(root.join(parts.as_path()))
    }

    /// The mode by the first letter typed (">" commands, ":" line), as in the VS Code.
    pub fn effective(&self) -> (Mode, String) {
        if self.mode == Mode::Language || self.mode == Mode::Projects || self.mode == Mode::Theme || self.mode == Mode::Tasks {
            return (self.mode, self.query.clone());
        }
        if let Some(q) = self.query.strip_prefix('>') {
            return (Mode::Commands, q.trim_start().to_string());
        }
        if let Some(q) = self.query.strip_prefix(':') {
            return (Mode::Line, q.trim().to_string());
        }
        if let Some(q) = self.query.strip_prefix('@') {
            return (Mode::Symbols, q.trim().to_string());
        }
        if let Some(q) = self.query.strip_prefix('#') {
            return (Mode::ProjectSymbols, q.trim().to_string());
        }
        (Mode::Files, self.query.trim().to_string())
    }

    pub fn items(&mut self, ctx: &Ctx) -> Vec<Item> {
        let (mode, q) = self.effective();
        match mode {
            Mode::Files => {
                if self.files.is_empty() && self.roots.is_empty() {
                    if let Some(r) = ctx.root {
                        self.files = project::files(r, 50_000);
                    }
                }
                let mut out: Vec<Item> = Vec::new();
                let item = |p: &std::path::Path| match self.resolve(p) {
                    Some(abs) => {
                        let mut it = file_item(p, None);
                        it.pick = PickKey::File(abs);
                        it
                    }
                    None => file_item(p, ctx.root),
                };
                if q.is_empty() {
                    for p in ctx.recent.iter().take(ROWS * 2) {
                        out.push(file_item(p, ctx.root));
                    }
                    for p in self.files.iter().filter(|p| !ctx.recent.iter().any(|r| r.ends_with(p))).take(200) {
                        out.push(item(p));
                    }
                    return out;
                }
                project::best(&q, &self.files, 200).into_iter().map(|p| item(p)).collect()
            }
            Mode::Commands => {
                let mut scored: Vec<(i64, &(&'static str, String, String, String))> = ctx
                    .commands
                    .iter()
                    .filter_map(|c| match (project::score(&q, &c.1), project::score(&q, &c.3)) {
                        (Some(a), Some(b)) => Some((a.max(b - 500), c)),
                        (a, b) => a.or(b.map(|b| b - 500)).map(|s| (s, c)),
                    })
                    .collect();
                if !q.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                scored.into_iter().map(|(_, (id, title, key, _))| Item { label: title.clone(), detail: String::new(), key: key.clone(), pick: PickKey::Command(id) }).collect()
            }
            Mode::Projects => {
                if self.files.is_empty() {
                    self.files = crate::core::session::recent_projects();
                }
                let home = std::env::var("HOME").unwrap_or_default();
                let mut scored: Vec<(i64, &PathBuf)> = self.files.iter().filter_map(|p| project::score(&q, &p.to_string_lossy()).map(|s| (s, p))).collect();
                if !q.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                scored
                    .into_iter()
                    .map(|(_, p)| {
                        let shown = p.display().to_string();
                        let detail = if !home.is_empty() && shown.starts_with(&home) { format!("~{}", &shown[home.len()..]) } else { shown };
                        Item { label: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), detail, key: String::new(), pick: PickKey::Project(p.clone()) }
                    })
                    .collect()
            }
            Mode::Language => {
                let mut scored: Vec<(i64, &(&'static str, &'static str))> = ctx.languages.iter().filter_map(|l| project::score(&q, l.1).map(|s| (s, l))).collect();
                if !q.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                scored.into_iter().map(|(_, (id, name))| Item { label: name.to_string(), detail: id.to_string(), key: String::new(), pick: PickKey::Language(id) }).collect()
            }
            Mode::Tasks => {
                let mut scored: Vec<(i64, usize)> = ctx.tasks.iter().enumerate().filter_map(|(i, t)| if q.is_empty() { Some((0, i)) } else { project::score(&q, &t.0).map(|s| (s, i)) }).collect();
                if !q.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                scored.into_iter().map(|(_, i)| Item { label: ctx.tasks[i].0.clone(), detail: ctx.tasks[i].1.clone(), key: String::new(), pick: PickKey::Task(i) }).collect()
            }
            Mode::Theme => {
                let mut scored: Vec<(i64, &(String, bool))> = ctx.themes.iter().filter_map(|t| project::score(&q, &t.0).map(|s| (s, t))).collect();
                if !q.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                scored.into_iter().map(|(_, (name, dark))| Item { label: name.clone(), detail: if *dark { tr!("escuro").to_string() } else { tr!("claro").to_string() }, key: String::new(), pick: PickKey::Theme(name.clone()) }).collect()
            }
            Mode::Symbols | Mode::ProjectSymbols => {
                let project = mode == Mode::ProjectSymbols;
                let mut scored: Vec<(i64, usize)> = ctx.symbols.iter().enumerate().filter_map(|(i, s)| if q.is_empty() { Some((0, i)) } else { project::score(&q, &s.name).map(|sc| (sc, i)) }).collect();
                if !q.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                scored
                    .into_iter()
                    .map(|(_, i)| {
                        let s = &ctx.symbols[i];
                        let indent = if project || !q.is_empty() { String::new() } else { "  ".repeat(s.depth) };
                        let where_ = if project {
                            let file = crate::core::lsp::path_of(&s.uri).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
                            if s.container.is_empty() { file } else { format!("{} · {file}", s.container) }
                        } else {
                            s.detail.trim().trim_start_matches(':').trim().to_string()
                        };
                        let kind = symbol_kind(s.kind);
                        let detail = if where_.is_empty() { kind.to_string() } else { format!("{kind} · {where_}") };
                        Item { label: format!("{indent}{}", s.name), detail, key: String::new(), pick: PickKey::Symbol(i) }
                    })
                    .collect()
            }
            Mode::Line => Vec::new(),
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, area: Rect, ctx: &Ctx) -> Outcome {
        let w = (area.w - 40.0).clamp(240.0, 640.0);
        let x = area.x + (area.w - w) / 2.0;
        let y = area.y + 6.0;
        let items = self.items(ctx);
        let (mode, q) = self.effective();
        let shown = items.len().min(ROWS);
        let h = 40.0 + if mode == Mode::Line { 24.0 } else { shown as f32 * ROW_H + if items.is_empty() { 26.0 } else { 4.0 } };
        let (bg, border, text, dim, sel_bg) = if ctx.dark {
            (rgba(44, 46, 50, 255), rgba(70, 72, 78, 255), rgba(220, 222, 226, 255), rgba(140, 144, 150, 255), rgba(38, 79, 120, 255))
        } else {
            (rgba(252, 252, 253, 255), rgba(200, 202, 208, 255), rgba(30, 32, 36, 255), rgba(120, 124, 130, 255), rgba(214, 230, 250, 255))
        };
        self.rect = Some(Rect::new(x - 1.0, y - 1.0, w + 2.0, h + 4.0));
        // Shadow, panel and frame.
        ui.c.fill(rrect(x - 1.0, y + 2.0, w + 2.0, h + 2.0, 8.0), &solid(rgba(0, 0, 0, 40)));
        ui.c.fill(rrect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 8.0), &solid(border));
        ui.c.fill(rrect(x, y, w, h, 7.0), &solid(bg));
        // Keys of the list (the field takes the typing).
        let mut out = Outcome::Nothing;
        let count = items.len();
        for k in ui.keys().to_vec() {
            match (k.key, k.combo.as_str()) {
                (Key::Escape, _) => out = Outcome::Close,
                (Key::Down, _) | (_, "Ctrl+N") | (_, "Ctrl+J") if count > 0 => self.sel = (self.sel + 1) % count,
                (Key::Up, _) | (_, "Ctrl+K") if count > 0 => self.sel = (self.sel + count - 1) % count,
                (Key::PageDown, _) if count > 0 => self.sel = (self.sel + ROWS).min(count - 1),
                (Key::PageUp, _) => self.sel = self.sel.saturating_sub(ROWS),
                _ => {}
            }
        }
        let field = Rect::new(x + 8.0, y + 7.0, w - 16.0, 26.0);
        let fresh = std::mem::take(&mut self.fresh);
        let before = self.query.clone();
        let (_, enter) = ui.text_field_in(field, &mut self.query, fresh);
        if self.query != before {
            self.sel = 0;
            self.first = 0;
        }
        if mode == Mode::Line {
            let total = ctx.lines;
            let hint = match parse_line(&q) {
                Some((l, Some(c))) => glove_config::tr!("Ir para a linha {}, coluna {} (de {} linhas)", l, c, total),
                Some((l, None)) => glove_config::tr!("Ir para a linha {} (de {} linhas)", l, total),
                None => glove_config::tr!("Digite um número de linha entre 1 e {}", total),
            };
            ui.fonts.draw(ui.c, &hint, x + 14.0, y + 52.0, 12.0, false, dim);
            if enter {
                if let Some((l, c)) = parse_line(&q) {
                    return Outcome::Pick(Pick::Line(l, c));
                }
            }
            return out;
        }
        if count == 0 {
            let msg = glove_config::tr!("Nada encontrado");
            ui.fonts.draw(ui.c, &msg, x + 14.0, y + 56.0, 12.0, false, dim);
            return out;
        }
        self.sel = self.sel.min(count - 1);
        if self.sel < self.first {
            self.first = self.sel;
        } else if self.sel >= self.first + ROWS {
            self.first = self.sel + 1 - ROWS;
        }
        let scroll = ui.scroll_in(Rect::new(x, y + 38.0, w, shown as f32 * ROW_H));
        if scroll != 0.0 {
            let max_first = count.saturating_sub(ROWS);
            self.first = if scroll > 0.0 { (self.first + 1).min(max_first) } else { self.first.saturating_sub(1) };
        }
        for (i, item) in items.iter().enumerate().skip(self.first).take(ROWS) {
            let ry = y + 38.0 + (i - self.first) as f32 * ROW_H;
            let r = Rect::new(x + 4.0, ry, w - 8.0, ROW_H);
            let hit = ui.hit(r);
            if hit.hover && ui.mouse_pressed() {
                self.sel = i;
            }
            if hit.clicked {
                return Outcome::Pick(pick_of(item));
            }
            if i == self.sel {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(sel_bg));
            }
            let base = ry + ROW_H / 2.0 + 4.5;
            ui.fonts.draw(ui.c, &item.label, x + 14.0, base, 13.0, false, text);
            let lw = ui.fonts.measure(&item.label, 13.0, false);
            if !item.detail.is_empty() {
                let room = w - 40.0 - lw - ui.fonts.measure(&item.key, 11.5, false);
                let d = ui.fonts.ellipsize(&item.detail, 11.5, false, room.max(0.0));
                ui.fonts.draw(ui.c, &d, x + 22.0 + lw, base, 11.5, false, dim);
            }
            if !item.key.is_empty() {
                let k = super::commands::pretty(&item.key);
                let kw = ui.fonts.measure(&k, 11.5, false);
                ui.fonts.draw(ui.c, &k, x + w - 14.0 - kw, base, 11.5, false, dim);
            }
        }
        if enter {
            return Outcome::Pick(pick_of(&items[self.sel]));
        }
        out
    }
}

fn pick_of(item: &Item) -> Pick {
    match &item.pick {
        PickKey::File(p) => Pick::File(p.clone()),
        PickKey::Project(p) => Pick::Project(p.clone()),
        PickKey::Command(id) => Pick::Command(id),
        PickKey::Language(id) => Pick::Language(id),
        PickKey::Theme(n) => Pick::Theme(n.clone()),
        PickKey::Symbol(i) => Pick::Symbol(*i),
        PickKey::Task(i) => Pick::Task(*i),
    }
}

fn file_item(p: &std::path::Path, root: Option<&std::path::Path>) -> Item {
    let abs = match root {
        Some(r) if p.is_relative() => r.join(p),
        _ => p.to_path_buf(),
    };
    let rel = root.and_then(|r| abs.strip_prefix(r).ok()).unwrap_or(&abs);
    let label = rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let detail = rel.parent().map(|d| d.display().to_string()).unwrap_or_default();
    Item { label, detail, key: String::new(), pick: PickKey::File(abs) }
}

/// "42", "42:7" or "42,7".
pub fn parse_line(q: &str) -> Option<(usize, Option<usize>)> {
    let q = q.trim();
    let mut it = q.split([':', ',']);
    let l = it.next()?.trim().parse::<usize>().ok().filter(|l| *l > 0)?;
    let c = it.next().and_then(|c| c.trim().parse::<usize>().ok()).filter(|c| *c > 0);
    Some((l, c))
}

#[allow(dead_code)]
fn _unused(_: Color) {}

/// The name of a kind of symbol of the LSP.
fn symbol_kind(k: u8) -> &'static str {
    match k {
        1 => tr!("arquivo"),
        2 => tr!("módulo"),
        3 => tr!("namespace"),
        4 => tr!("pacote"),
        5 => tr!("classe"),
        6 => tr!("método"),
        7 => tr!("propriedade"),
        8 => tr!("campo"),
        9 => tr!("construtor"),
        10 => tr!("enum"),
        11 => tr!("interface"),
        12 => tr!("função"),
        13 => tr!("variável"),
        14 => tr!("constante"),
        22 => tr!("valor do enum"),
        23 => tr!("struct"),
        26 => tr!("parâmetro de tipo"),
        _ => tr!("símbolo"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_numbers() {
        assert_eq!(parse_line("42"), Some((42, None)));
        assert_eq!(parse_line("42:7"), Some((42, Some(7))));
        assert_eq!(parse_line("0"), None);
        assert_eq!(parse_line("x"), None);
    }

    #[test]
    fn the_first_letter_changes_the_mode() {
        let mut p = Palette::new(Mode::Files, None);
        p.query = "> sal".into();
        assert_eq!(p.effective(), (Mode::Commands, "sal".into()));
        p.query = ":12".into();
        assert_eq!(p.effective(), (Mode::Line, "12".into()));
        let cmds = vec![("file.save", "Arquivo: Salvar".to_string(), "Ctrl+S".to_string(), "file.save workspace::Save".to_string()), ("edit.copy_down", "Editar: Copiar a Linha para Baixo".to_string(), String::new(), "edit.copy_down editor::DuplicateLineDown".to_string())];
        p.query = ">salvar".into();
        let ctx = Ctx { root: None, commands: &cmds, recent: &[], lines: 1, languages: &[], themes: &[], symbols: &[], tasks: &[], dark: false };
        let items = p.items(&ctx);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "Arquivo: Salvar");
        p.query = ">dupl".into();
        assert_eq!(p.items(&ctx)[0].label, "Editar: Copiar a Linha para Baixo");
    }

    #[test]
    fn finds_user_controller() {
        let dir = std::env::temp_dir().join(format!("glove-code-pal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/main/java/app")).unwrap();
        for f in ["UserController.java", "UserService.java", "Utils.java", "ControllerAdvice.java"] {
            std::fs::write(dir.join("src/main/java/app").join(f), "").unwrap();
        }
        let mut p = Palette::new(Mode::Files, Some(&dir));
        p.query = "usrctl".into();
        let ctx = Ctx { root: Some(&dir), commands: &[], recent: &[], lines: 1, languages: &[], themes: &[], symbols: &[], tasks: &[], dark: false };
        let items = p.items(&ctx);
        assert_eq!(items[0].label, "UserController.java");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
