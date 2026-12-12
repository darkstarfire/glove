//! Lembretes: notas adesivas na mesa, com texto rico, salvas sozinhas.
//!
//! Um processo só para todos os lembretes: cada um é uma janela do mesmo app, sem a barra
//! de título do Glove (a folha é a janela inteira; o Glove arredonda os cantos e põe a
//! sombra). O Glove reconhece cada lembrete pelo `app_id` da janela (`glove.Notes.<n>`):
//! deixa-o na camada da mesa, embaixo das outras janelas, e guarda o lugar onde ficou.
//!
//! Em `~/.local/share/glove/notes/`, de cada lembrete `<n>`:
//! - `<n>.rtf`: o texto, com os estilos (o mesmo RTF do Glove Writer);
//! - `<n>.color`: a cor do papel (uma das seis, ou `#rrggbb`);
//! - `<n>.meta`: se está na mesa, o tamanho e se está recolhido.
//!
//! Abrir o app de novo só pede ao processo que já está rodando (por um socket):
//! `glove-notes` traz todos os lembretes guardados para a mesa, `glove-notes new` cria um e
//! `glove-notes restore` (o Glove, no início da sessão) abre os que estavam na mesa.

use glove_config::tr;
use glove_edit::note_area::NoteArea;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use glove_ui::paint::draw::*;
use glove_ui::paint::{Color, Fonts};
use glove_ui::{run, AlertKind, App, Choice, ColorPanel, FileBrowser, Menu, MenuItem, Rect, Ui, WindowOptions};

const COLORS: [(&str, &str, (u8, u8, u8)); 6] = [
    ("yellow", "Amarelo", (255, 240, 150)),
    ("blue", "Azul", (186, 220, 255)),
    ("green", "Verde", (196, 240, 186)),
    ("pink", "Rosa", (255, 202, 222)),
    ("purple", "Roxo", (222, 208, 255)),
    ("gray", "Cinza", (230, 230, 232)),
];

/// The colour ids an older version wrote in a note's colour file, and today's.
const OLD_COLORS: [(&str, &str); 6] = [("amarelo", "yellow"), ("azul", "blue"), ("verde", "green"), ("rosa", "pink"), ("roxo", "purple"), ("cinza", "gray")];

/// The app id of the note `n`: Glove tells the notes apart by it (see the compositor's
/// `stickies`), and counts them all as the app `glove.Notes`.
fn app_id(n: u32) -> String {
    format!("glove.Notes.{n}")
}

/// Altura do cabeçalho da folha (por onde ela é arrastada).
const HEADER: f32 = 22.0;
const SIZE: (u32, u32) = (260, 220);
const MIN_W: u32 = 170;

/// The user's data folder (`~/.local/share`).
fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"))
}

fn dir() -> PathBuf {
    data_home().join("glove/notes")
}

fn socket_path() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("glove-notes.sock")
}

/// Today's content of a colour file an older version wrote: the six colour ids changed name;
/// anything else (the "#rrggbb" of the Colour Panel, an id of today) stays as it is.
fn current_color(stored: &str) -> &str {
    let c = stored.trim();
    OLD_COLORS.iter().find(|(old, _)| *old == c).map(|(_, new)| *new).unwrap_or(c)
}

/// Moves what an older version stored under `data` (the data folder): the folder
/// `glove/lembretes` becomes `glove/notes` and, inside it, each colour file `<n>.cor` becomes
/// `<n>.color` with today's colour id. Runs once: afterwards nothing is left under the old names.
fn migrate_old_names(data: &Path) {
    let dir = data.join("glove/notes");
    glove_config::move_stored(&data.join("glove/lembretes"), &dir);
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let old = e.path();
        if old.extension().is_none_or(|x| x != "cor") {
            continue;
        }
        let new = old.with_extension("color");
        // A colour file of today wins; the old one only goes away once the new one is there.
        if !new.exists() {
            let Ok(stored) = std::fs::read_to_string(&old) else { continue };
            if std::fs::write(&new, current_color(&stored)).is_err() {
                continue;
            }
        }
        let _ = std::fs::remove_file(&old);
    }
}

/// Writes a file whole or not at all (a temporary file, then renamed). True: written.
fn write_whole(p: &Path, t: &str) -> bool {
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, t).is_ok() && std::fs::rename(&tmp, p).is_ok()
}

/// The text of a note of an older version (`<n>.txt`, plain) becomes `<n>.rtf`. The text
/// file only goes away once the RTF is written; a note that already has its RTF is left alone.
fn migrate_text(dir: &Path, id: u32) {
    let (txt, rtf) = (dir.join(format!("{id}.txt")), dir.join(format!("{id}.rtf")));
    if rtf.exists() {
        // Both there (a migration cut short after the RTF was written): the RTF is the note.
        let _ = std::fs::remove_file(&txt);
        return;
    }
    let Ok(text) = std::fs::read_to_string(&txt) else { return };
    if write_whole(&rtf, &NoteArea::from_plain(&text, 0).to_rtf()) {
        let _ = std::fs::remove_file(&txt);
    }
}

/// The notes kept in `dir` (the ones of an older version too), in order.
fn existing_in(dir: &Path) -> Vec<u32> {
    let mut v: Vec<u32> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let ext = p.extension()?.to_str()?;
            if ext != "rtf" && ext != "txt" {
                return None;
            }
            p.file_stem()?.to_str()?.parse().ok()
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

fn existing() -> Vec<u32> {
    existing_in(&dir())
}

fn next_id(open: &[u32]) -> u32 {
    existing().into_iter().chain(open.iter().copied()).max().map(|n| n + 1).unwrap_or(1)
}

/// What is kept of a note besides its text and colour.
#[derive(Clone, Debug, PartialEq)]
struct Meta {
    /// On the desk (closing it with the × keeps the note, off the desk).
    visible: bool,
    /// The size of the sheet, open (points).
    size: (u32, u32),
    /// Collapsed: only the header shows.
    collapsed: bool,
}

impl Default for Meta {
    fn default() -> Self {
        // A note with no meta file (of an older version): it opened with the app, so it is on the desk.
        Self { visible: true, size: SIZE, collapsed: false }
    }
}

impl Meta {
    fn parse(text: &str) -> Self {
        let mut m = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "visible" => m.visible = v != "0",
                "width" => m.size.0 = v.parse().ok().filter(|w| (MIN_W..=4000).contains(w)).unwrap_or(m.size.0),
                "height" => m.size.1 = v.parse().ok().filter(|h| (60..=4000).contains(h)).unwrap_or(m.size.1),
                "collapsed" => m.collapsed = v == "1",
                _ => {}
            }
        }
        m
    }

    fn format(&self) -> String {
        format!("visible={}\nwidth={}\nheight={}\ncollapsed={}\n", u8::from(self.visible), self.size.0, self.size.1, u8::from(self.collapsed))
    }

    fn load(dir: &Path, id: u32) -> Self {
        std::fs::read_to_string(dir.join(format!("{id}.meta"))).map(|t| Self::parse(&t)).unwrap_or_default()
    }
}

struct Note {
    id: u32,
    area: NoteArea,
    color: usize,
    deleted: bool,
    meta: Meta,
    /// Cor escolhida no Painel de Cores (em vez das seis de sempre).
    custom: Option<(u8, u8, u8)>,
}

impl Note {
    fn path(&self, ext: &str) -> PathBuf {
        dir().join(format!("{}.{ext}", self.id))
    }

    fn load(id: u32) -> Self {
        let d = dir();
        migrate_text(&d, id);
        let area = std::fs::read(d.join(format!("{id}.rtf"))).ok().and_then(|b| NoteArea::from_rtf(&b, id as u64)).unwrap_or_else(|| NoteArea::new(id as u64));
        let mut n = Self { id, area, color: 0, deleted: false, meta: Meta::load(&d, id), custom: None };
        if let Ok(c) = std::fs::read_to_string(n.path("color")) {
            let c = c.trim();
            n.color = COLORS.iter().position(|(id, _, _)| *id == c).unwrap_or(0);
            // "#rrggbb": cor do Painel de Cores.
            if let Some(hex) = c.strip_prefix('#').filter(|h| h.len() == 6) {
                let v = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
                if let (Some(r), Some(g), Some(b)) = (v(0), v(2), v(4)) {
                    n.custom = Some((r, g, b));
                }
            }
        }
        n.area.set_paper(n.paper());
        n
    }

    /// Grava o texto, a cor e o estado (cada arquivo inteiro ou nada).
    fn save(&mut self) {
        if self.deleted {
            return;
        }
        let _ = std::fs::create_dir_all(dir());
        write_whole(&self.path("rtf"), &self.area.to_rtf());
        self.save_look();
    }

    /// Only the colour and the state (the text did not change).
    fn save_look(&mut self) {
        if self.deleted {
            return;
        }
        let _ = std::fs::create_dir_all(dir());
        let cor = match self.custom {
            Some((r, g, b)) => format!("#{r:02x}{g:02x}{b:02x}"),
            None => COLORS[self.color].0.to_string(),
        };
        write_whole(&self.path("color"), &cor);
        write_whole(&self.path("meta"), &self.meta.format());
    }

    fn set_color(&mut self, color: usize, custom: Option<(u8, u8, u8)>) {
        self.color = color;
        self.custom = custom;
        self.area.set_paper(self.paper());
        self.save_look();
    }

    /// Off the desk, kept (the × of the sheet).
    fn put_away(&mut self) {
        self.save();
        self.meta.visible = false;
        self.save_look();
    }

    fn delete(&mut self) {
        for ext in ["rtf", "txt", "color", "meta"] {
            let _ = std::fs::remove_file(self.path(ext));
        }
        self.deleted = true;
    }

    fn paper(&self) -> (u8, u8, u8) {
        self.custom.unwrap_or(COLORS[self.color].2)
    }

    fn title(&self) -> String {
        self.area.first_line().map(|l| l.chars().take(40).collect()).unwrap_or_else(|| tr!("Lembrete").to_string())
    }

    fn options(&self) -> WindowOptions {
        let h = if self.meta.collapsed { HEADER as u32 } else { self.meta.size.1 };
        WindowOptions { title: self.title(), app_id: app_id(self.id), size: (self.meta.size.0, h), fixed: false, min_size: Some((MIN_W, HEADER as u32)) }
    }
}

// ---------------------------------------------------------------------------
// The sheet's header: drawn apart from the clicks, all of it by the GPU.
// ---------------------------------------------------------------------------

/// What of the header is under the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hot {
    Close,
    Fold,
    /// One of the six colours, or the seventh dot: another colour.
    Dot(usize),
}

fn close_rect() -> Rect {
    Rect::new(5.0, 4.0, 14.0, 14.0)
}

fn fold_rect(w: f32) -> Rect {
    Rect::new(w - 19.0, 4.0, 14.0, 14.0)
}

/// The dot of the colour `i` (the seventh, `COLORS.len()`, is "another colour").
fn dot_rect(i: usize) -> Rect {
    Rect::new(28.0 + i as f32 * 16.0, 5.0, 12.0, 12.0)
}

/// The ink of the header's marks over `paper`: dark on a light paper, light on a dark one.
fn ink_over(paper: Color, strength: f32) -> Color {
    let lum = 0.299 * paper.red() + 0.587 * paper.green() + 0.114 * paper.blue();
    if lum > 0.45 { darken(paper, strength) } else { lighten(paper, strength) }
}

struct Header<'a> {
    w: f32,
    paper: (u8, u8, u8),
    /// The window with the keyboard.
    active: bool,
    /// The mouse is over the note: the buttons show.
    hover: bool,
    collapsed: bool,
    /// Collapsed: the first line of the note, in the header.
    title: &'a str,
    hot: Option<Hot>,
    /// The colour in use (`None`: one of the Colour Panel).
    color: Option<usize>,
}

/// Two thin bands crossing in `r` (the × of the close button), filled by the GPU.
fn cross(c: &mut Canvas, r: Rect, pad: f32, ink: Color) {
    let (x0, y0, x1, y1) = (r.x + pad, r.y + pad, r.x + r.w - pad, r.y + r.h - pad);
    let d = 0.75;
    c.fill_strip(&[(x0, y0 - d), (x1, y1 - d)], &[(x0, y0 + d), (x1, y1 + d)], None, &solid(ink));
    c.fill_strip(&[(x0, y1 - d), (x1, y0 - d)], &[(x0, y1 + d), (x1, y0 + d)], None, &solid(ink));
}

/// The header of the sheet: the paper a little lighter at the top; with the mouse over the
/// note, the close button, the colour dots and the fold button; collapsed, the first line.
fn draw_header(c: &mut Canvas, f: &Fonts, h: &Header) {
    let (r, g, b) = h.paper;
    let paper = rgba(r, g, b, 255);
    let top = lighten(paper, if h.active { 0.22 } else { 0.12 });
    c.fill_rect(0.0, 0.0, h.w, HEADER, &vgrad(0.0, HEADER, &[(0.0, top), (1.0, paper)]));
    let ink = ink_over(paper, if h.active { 0.58 } else { 0.42 });
    if h.collapsed {
        let room = h.w - 52.0;
        if room > 20.0 {
            let t = f.ellipsize(h.title, 12.0, true, room);
            f.draw(c, &t, 26.0, 15.5, 12.0, true, ink);
        }
    }
    if !h.hover {
        return;
    }
    // Close and fold: a soft disc under the mouse, the mark on it.
    for (rect, what) in [(close_rect(), Hot::Close), (fold_rect(h.w), Hot::Fold)] {
        if h.hot == Some(what) {
            c.fill(circle(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0, rect.w / 2.0), &solid(with_alpha(ink, 0.2)));
        }
    }
    cross(c, close_rect(), 4.0, ink);
    let fr = fold_rect(h.w);
    c.fill_rect(fr.x + 4.0, fr.y + 6.25, 6.0, 1.5, &solid(ink));
    if h.collapsed {
        c.fill_rect(fr.x + 6.25, fr.y + 4.0, 1.5, 6.0, &solid(ink));
        return;
    }
    // The colours: a dot each (the one in use with a ring), and "+" for another colour.
    if h.w < dot_rect(COLORS.len()).x + 12.0 + 24.0 {
        return;
    }
    for (i, (_, _, (r, g, b))) in COLORS.iter().enumerate() {
        let d = dot_rect(i);
        let (cx, cy) = (d.x + 6.0, d.y + 6.0);
        let grow = if h.hot == Some(Hot::Dot(i)) { 1.0 } else { 0.0 };
        c.fill(circle(cx, cy, 5.0 + grow), &solid(rgba(*r, *g, *b, 255)));
        let ring = if h.color == Some(i) { ink } else { with_alpha(ink, 0.45) };
        c.stroke(circle(cx, cy, 5.0 + grow), &solid(ring), if h.color == Some(i) { 1.6 } else { 1.0 });
    }
    let d = dot_rect(COLORS.len());
    let (cx, cy) = (d.x + 6.0, d.y + 6.0);
    let grow = if h.hot == Some(Hot::Dot(COLORS.len())) { 1.0 } else { 0.0 };
    c.fill(circle(cx, cy, 5.0 + grow), &solid(rgba(255, 255, 255, 235)));
    c.stroke(circle(cx, cy, 5.0 + grow), &solid(if h.color.is_none() { ink } else { with_alpha(ink, 0.45) }), if h.color.is_none() { 1.6 } else { 1.0 });
    let plus = rgba(70, 70, 76, 255);
    c.fill_rect(cx - 3.0, cy - 0.75, 6.0, 1.5, &solid(plus));
    c.fill_rect(cx - 0.75, cy - 3.0, 1.5, 6.0, &solid(plus));
}

/// What the Colour Panel of a note is choosing.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Paper,
    Text,
}

struct Notes {
    notes: Vec<Note>,
    /// Janela → lembrete (a primeira janela do kit é a 0; as outras usam o id do lembrete).
    windows: HashMap<u32, u32>,
    /// Lembretes abertos no começo que ainda faltam abrir.
    to_open: Vec<u32>,
    /// Pedidos de outros "glove-notes": "new", "all", "restore" ou um número.
    requests: Vec<String>,
    listener: Option<UnixListener>,
    /// Lembrete da janela com o foco (para os menus).
    active: u32,
    /// Exportar/Importar: (janela, diálogo, é exportar, tamanho antes).
    file: Option<(u32, FileBrowser, bool, (f32, f32))>,
    titles: HashMap<u32, String>,
    /// Painel de Cores: (janela, painel, o que escolhe, tamanho da janela antes).
    colors: Option<(u32, ColorPanel, Target, (f32, f32))>,
    /// "Apagar lembrete" espera a confirmação nesta janela.
    deleting: Option<u32>,
}

impl Notes {
    fn note_mut(&mut self, id: u32) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == id)
    }

    /// Abre (ou cria) o lembrete numa janela nova: ele passa a estar na mesa.
    fn open(&mut self, ui: &mut Ui, id: u32) {
        if self.windows.values().any(|n| *n == id) {
            return;
        }
        if self.note_mut(id).is_none() {
            self.notes.push(Note::load(id));
        }
        let Some(n) = self.note_mut(id) else { return };
        n.meta.visible = true;
        n.save();
        let opts = n.options();
        self.windows.insert(id, id);
        ui.open_window(id, opts);
    }

    fn new_note(&mut self, ui: &mut Ui) {
        let open: Vec<u32> = self.notes.iter().map(|n| n.id).collect();
        let id = next_id(&open);
        self.open(ui, id);
    }

    fn handle_requests(&mut self, ui: &mut Ui) {
        for id in std::mem::take(&mut self.to_open) {
            self.open(ui, id);
        }
        for r in std::mem::take(&mut self.requests) {
            match r.as_str() {
                "new" => self.new_note(ui),
                "all" => {
                    let all = existing();
                    if all.is_empty() {
                        self.new_note(ui);
                    }
                    for id in all {
                        self.open(ui, id);
                    }
                }
                // The session started with the app already running: the ones on the desk.
                "restore" => {
                    let d = dir();
                    for id in existing().into_iter().filter(|id| Meta::load(&d, *id).visible) {
                        self.open(ui, id);
                    }
                }
                n => {
                    if let Ok(id) = n.parse() {
                        self.open(ui, id);
                    }
                }
            }
        }
    }

    /// The header: its buttons and colours, and the rest of it drags the sheet. What was
    /// clicked: (close, fold, a colour dot).
    fn header(ui: &mut Ui, note: &Note, active: bool) -> (bool, bool, Option<usize>) {
        let w = ui.c.w;
        let hover = ui.pointer_inside();
        let collapsed = note.meta.collapsed;
        let dots = hover && !collapsed && w >= dot_rect(COLORS.len()).x + 12.0 + 24.0;
        let hc = ui.hit(close_rect());
        let hf = ui.hit(fold_rect(w));
        let mut hot = None;
        if hc.hover {
            hot = Some(Hot::Close);
        } else if hf.hover {
            hot = Some(Hot::Fold);
        }
        let mut picked = None;
        if dots {
            for i in 0..=COLORS.len() {
                let d = dot_rect(i);
                let r = ui.hit(Rect::new(d.x - 2.0, 0.0, d.w + 4.0, HEADER));
                if r.hover {
                    hot = Some(Hot::Dot(i));
                }
                if r.clicked {
                    picked = Some(i);
                }
            }
        }
        // O resto do cabeçalho arrasta a folha; clique duplo recolhe.
        let left = if dots { dot_rect(COLORS.len()).x + 16.0 } else { 22.0 };
        let hd = ui.hit(Rect::new(left, 0.0, (w - 22.0 - left).max(0.0), HEADER));
        let mut fold = hf.clicked;
        if hd.double {
            fold = true;
        } else if hd.pressed {
            ui.start_move();
        }
        let title = note.title();
        let look = Header { w, paper: note.paper(), active, hover, collapsed, title: &title, hot, color: note.custom.is_none().then_some(note.color) };
        let fonts = ui.fonts;
        // The paper keeps its colours in every theme.
        true_colors(ui.c, |c| draw_header(c, fonts, &look));
        (hc.clicked, fold, picked)
    }

    /// Opens the Colour Panel of this window (the window grows to hold it and comes back).
    fn open_colors(&mut self, ui: &mut Ui, win: u32, target: Target, rgb: (u8, u8, u8)) {
        if self.colors.is_some() {
            return;
        }
        let mut p = ColorPanel::new(rgb);
        p.open = true;
        self.colors = Some((win, p, target, (ui.c.w, ui.c.h)));
        ui.set_window_size(280.0, 340.0, true);
    }
}

impl App for Notes {
    fn ui(&mut self, ui: &mut Ui) {
        self.handle_requests(ui);
        let win = ui.window_id();
        let Some(&id) = self.windows.get(&win) else { return };
        let active = ui.window_active();
        if active {
            self.active = id;
        }
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        for k in ui.keys() {
            let a = match k.combo.as_str() {
                "Ctrl+N" => "new",
                "Ctrl+W" => "close",
                "Ctrl+Shift+E" => "export",
                "Ctrl+Shift+I" => "import",
                "Ctrl+Shift+C" => "color-other",
                "Ctrl+B" => "bold",
                "Ctrl+I" => "italic",
                "Ctrl+U" => "underline",
                "Ctrl+Shift+X" => "strike",
                "Ctrl+equal" | "Ctrl+plus" => "bigger",
                "Ctrl+minus" => "smaller",
                "Ctrl+Shift+L" => "list",
                "Ctrl+Shift+T" => "text-color",
                _ => continue,
            };
            acts.push(a.into());
        }
        for a in acts {
            match a.as_str() {
                "new" => self.new_note(ui),
                "close" => {
                    if let Some(n) = self.note_mut(id) {
                        n.put_away();
                    }
                    ui.close = true;
                }
                "delete" => self.deleting = Some(win),
                // A janela cresce enquanto o diálogo está aberto e volta depois.
                "export" | "import" if self.file.is_none() && self.colors.is_none() => {
                    let size = (ui.c.w, ui.c.h);
                    let title = self.note_mut(id).map(|n| n.title()).unwrap_or_default();
                    let fb = if a == "export" {
                        let name: String = title.chars().filter(|c| *c != '/').collect();
                        FileBrowser::save(None, &format!("{}.rtf", name.trim()))
                    } else {
                        FileBrowser::open(None, &["rtf", "txt", "md"])
                    };
                    self.file = Some((win, fb, a == "export", size));
                    ui.set_window_size(560.0, 420.0, true);
                }
                "color-other" => {
                    let rgb = self.note_mut(id).map(|n| n.paper()).unwrap_or(COLORS[0].2);
                    self.open_colors(ui, win, Target::Paper, rgb);
                }
                "text-color" => {
                    let rgb = self.note_mut(id).map(|n| n.area.text_color()).unwrap_or((0, 0, 0));
                    self.open_colors(ui, win, Target::Text, rgb);
                }
                c if c.starts_with("color-") => {
                    if let (Some(i), Some(n)) = (COLORS.iter().position(|(cid, _, _)| c["color-".len()..] == **cid), self.note_mut(id)) {
                        n.set_color(i, None);
                    }
                }
                other => {
                    if let Some(n) = self.note_mut(id) {
                        if n.area.action(other) {
                            n.save();
                        }
                    }
                }
            }
        }
        if ui.close {
            return;
        }

        let (w, h) = (ui.c.w, ui.c.h);
        let busy = self.file.as_ref().is_some_and(|f| f.0 == win) || self.colors.as_ref().is_some_and(|c| c.0 == win);
        let Some(note) = self.notes.iter_mut().find(|n| n.id == id) else { return };
        let body = Rect::new(0.0, HEADER, w, (h - HEADER).max(0.0));
        // "Apagar lembrete": pergunta antes (o texto some de vez).
        if self.deleting == Some(win) {
            ui.set_enabled(false);
            if !note.meta.collapsed {
                note.area.ui(ui, body, false);
            }
            Self::header(ui, note, active);
            let answer = ui.alert(AlertKind::Caution, tr!("Apagar este lembrete?"), tr!("O texto dele será apagado e não poderá ser recuperado."), &[tr!("Cancelar"), tr!("Apagar")]);
            ui.set_enabled(true);
            if let Some(i) = answer {
                self.deleting = None;
                if i == 1 {
                    note.delete();
                    ui.close = true;
                }
            }
            return;
        }
        // Diálogo de Exportar/Importar desta janela.
        if let Some((fw, fb, export, size)) = &mut self.file {
            if *fw == win {
                let (export, size) = (*export, *size);
                ui.set_enabled(false);
                note.area.ui(ui, body, false);
                if let Some(c) = ui.file_sheet(fb) {
                    self.file = None;
                    ui.set_window_size(size.0, size.1, true);
                    if let Choice::Picked(p) = c {
                        let plain = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt") || x.eq_ignore_ascii_case("md"));
                        if export {
                            let _ = std::fs::write(&p, if plain { note.area.plain_text() } else { note.area.to_rtf() });
                        } else if let Ok(bytes) = std::fs::read(&p) {
                            if plain || !note.area.insert_rtf(&bytes) {
                                note.area.insert_plain(&String::from_utf8_lossy(&bytes));
                            }
                            note.save();
                        }
                    }
                }
                ui.set_enabled(true);
                return;
            }
        }
        // The size of the sheet is kept (not while a dialog makes the window bigger).
        if !busy {
            let now = (w.round() as u32, h.round() as u32);
            let kept = if note.meta.collapsed { (now.0, note.meta.size.1) } else { now };
            if kept != note.meta.size && kept.0 >= MIN_W && kept.1 > HEADER as u32 + 20 {
                note.meta.size = kept;
                note.save_look();
            }
        }
        if !note.meta.collapsed && note.area.ui(ui, body, true) {
            // Salva a cada mudança: arquivos minúsculos, nada se perde.
            note.save();
        }
        // The sheet is resized by its edges (no grip drawn over the text).
        ui.hide_resize_grip();
        let (close, fold, picked) = Self::header(ui, note, active);
        // Painel de Cores desta nota (do papel ou do texto).
        if let Some((cw, panel, target, size)) = &mut self.colors {
            if *cw == win {
                if ui.color_panel(panel) {
                    match target {
                        Target::Paper => note.set_color(note.color, Some(panel.rgb)),
                        Target::Text => {
                            note.area.set_text_color(panel.rgb);
                            note.save();
                        }
                    }
                }
                if !panel.open {
                    ui.set_window_size(size.0, size.1, true);
                    self.colors = None;
                }
            }
        }
        match picked {
            Some(i) if i < COLORS.len() => note.set_color(i, None),
            Some(_) => {
                let rgb = note.paper();
                self.open_colors(ui, win, Target::Paper, rgb);
            }
            None => {}
        }
        let Some(note) = self.notes.iter_mut().find(|n| n.id == id) else { return };
        if close {
            note.put_away();
            ui.close = true;
        }
        if fold && self.colors.is_none() {
            note.meta.collapsed = !note.meta.collapsed;
            let to_h = if note.meta.collapsed { HEADER } else { note.meta.size.1 as f32 };
            note.save_look();
            ui.set_window_size(w, to_h, true);
        }
        let t = note.title();
        if self.titles.get(&win) != Some(&t) {
            ui.set_title(&t);
            self.titles.insert(win, t);
        }
    }

    fn menus(&self) -> Vec<Menu> {
        let note = self.notes.iter().find(|n| n.id == self.active);
        let color = note.map(|n| n.color).unwrap_or(0);
        let custom = note.is_some_and(|n| n.custom.is_some());
        let is = |what: &str| note.is_some_and(|n| n.area.is(what));
        let mut cores: Vec<MenuItem> = COLORS.iter().enumerate().map(|(i, (id, name, _))| MenuItem::new(&format!("color-{id}"), tr(name), "").checked(i == color && !custom)).collect();
        cores.push(MenuItem::Separator);
        cores.push(MenuItem::new("color-other", tr!("Outra Cor…"), "Ctrl+Shift+C").checked(custom));
        vec![
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("new", tr!("Novo lembrete"), "Ctrl+N"),
                    MenuItem::Separator,
                    MenuItem::new("import", tr!("Importar texto…"), "Ctrl+Shift+I"),
                    MenuItem::new("export", tr!("Exportar…"), "Ctrl+Shift+E"),
                    MenuItem::Separator,
                    MenuItem::new("close", tr!("Tirar da mesa"), "Ctrl+W"),
                    MenuItem::new("delete", tr!("Apagar lembrete…"), ""),
                ],
            ),
            Menu::new(
                tr!("Editar"),
                vec![
                    MenuItem::new("undo", tr!("Desfazer"), "Ctrl+Z"),
                    MenuItem::new("redo", tr!("Refazer"), "Ctrl+Shift+Z"),
                    MenuItem::Separator,
                    MenuItem::new("cut", tr!("Recortar"), "Ctrl+X"),
                    MenuItem::new("copy", tr!("Copiar"), "Ctrl+C"),
                    MenuItem::new("paste", tr!("Colar"), "Ctrl+V"),
                    MenuItem::new("select-all", tr!("Selecionar tudo"), "Ctrl+A"),
                ],
            ),
            Menu::new(
                tr!("Formatar"),
                vec![
                    MenuItem::new("bold", tr!("Negrito"), "Ctrl+B").checked(is("bold")),
                    MenuItem::new("italic", tr!("Itálico"), "Ctrl+I").checked(is("italic")),
                    MenuItem::new("underline", tr!("Sublinhado"), "Ctrl+U").checked(is("underline")),
                    MenuItem::new("strike", tr!("Tachado"), "Ctrl+Shift+X").checked(is("strike")),
                    MenuItem::Separator,
                    MenuItem::new("bigger", tr!("Maior"), "Ctrl+equal"),
                    MenuItem::new("smaller", tr!("Menor"), "Ctrl+minus"),
                    MenuItem::Separator,
                    MenuItem::new("text-color", tr!("Cor do Texto…"), "Ctrl+Shift+T"),
                    MenuItem::new("list", tr!("Lista com Marcadores"), "Ctrl+Shift+L").checked(is("list")),
                ],
            ),
            Menu::new(tr!("Cor"), cores),
        ]
    }

    /// The window is closing without the × of the sheet (the session ending, the app
    /// quitting): the note is saved and stays on the desk for the next session.
    fn close_window(&mut self, win: u32) -> bool {
        if let Some(n) = self.windows.get(&win).copied().and_then(|id| self.note_mut(id)) {
            n.save();
        }
        true
    }

    fn window_closed(&mut self, win: u32) {
        if let Some(id) = self.windows.remove(&win) {
            self.notes.retain(|n| n.id != id);
            self.titles.remove(&win);
        }
    }

    fn watch_fd(&self) -> Option<RawFd> {
        // O socket vive enquanto o app existir.
        self.listener.as_ref().map(|l| l.as_raw_fd())
    }

    /// Outro "glove-notes" pediu algo: lê os pedidos (o próximo quadro atende).
    fn fd_ready(&mut self) -> bool {
        let Some(l) = &self.listener else { return false };
        while let Ok((mut s, _)) = l.accept() {
            let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(200)));
            let mut buf = String::new();
            let _ = s.read_to_string(&mut buf);
            self.requests.extend(buf.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()));
        }
        true
    }
}

/// Which notes a fresh process opens for the request `req`, given the ones kept (`all`) and
/// which of them are on the desk. `None`: nothing to open, the process ends (a "restore"
/// with no note on the desk).
fn first_notes(req: &str, all: &[u32], visible: impl Fn(u32) -> bool) -> Option<Vec<u32>> {
    let next = all.iter().max().map(|n| n + 1).unwrap_or(1);
    let ids: Vec<u32> = match req {
        "new" => vec![next],
        "restore" => all.iter().copied().filter(|id| visible(*id)).collect(),
        "all" => all.to_vec(),
        n => vec![n.parse().unwrap_or(next)],
    };
    match (ids.is_empty(), req) {
        (true, "restore") => None,
        (true, _) => Some(vec![next]),
        _ => Some(ids),
    }
}

pub fn main() {
    let req = match std::env::args().nth(1).as_deref() {
        Some("new") => "new".to_string(),
        Some("restore") => "restore".to_string(),
        Some(n) if n.parse::<u32>().is_ok() => n.to_string(),
        _ => "all".to_string(),
    };
    // Já tem um Lembretes rodando: só pede a ele e sai.
    let sock = socket_path();
    if let Ok(mut s) = UnixStream::connect(&sock) {
        let _ = s.write_all(format!("{req}\n").as_bytes());
        return;
    }
    // This is the one process that reads the notes: what an older version stored moves first.
    migrate_old_names(&data_home());
    let d = dir();
    let Some(mut ids) = first_notes(&req, &existing(), |id| Meta::load(&d, id).visible) else { return };
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).ok();
    if let Some(l) = &listener {
        let _ = l.set_nonblocking(true);
    }
    // Lembretes desta abertura: o primeiro vai na janela 0; os outros abrem no primeiro quadro.
    let first = ids.remove(0);
    let mut note = Note::load(first);
    note.meta.visible = true;
    note.save();
    let opts = note.options();
    let mut windows = HashMap::new();
    windows.insert(0, first);
    glove_ui::use_own_frame();
    let app = Notes { notes: vec![note], windows, to_open: ids, requests: Vec::new(), listener, active: first, file: None, titles: HashMap::new(), colors: None, deleting: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-notes: {e}");
    }
    let _ = std::fs::remove_file(&sock);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder for one test, under the system's temporary folder.
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-notes-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The files of a folder with their content, in order.
    fn listing(dir: &Path) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap()))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn old_color_ids() {
        for (old, new) in [("amarelo", "yellow"), ("azul", "blue"), ("verde", "green"), ("rosa", "pink"), ("roxo", "purple"), ("cinza", "gray")] {
            assert_eq!(current_color(old), new);
            // Today's id is one of the six colours and is left as it is.
            assert!(COLORS.iter().any(|(id, _, _)| *id == new));
            assert_eq!(current_color(new), new);
        }
        assert_eq!(current_color("azul\n"), "blue");
        assert_eq!(current_color("#ffcc00"), "#ffcc00");
        assert_eq!(current_color(""), "");
    }

    #[test]
    fn old_notes_are_moved_once() {
        let data = temp("moved");
        let old = data.join("glove/lembretes");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("1.txt"), "milk").unwrap();
        std::fs::write(old.join("1.cor"), "azul").unwrap();
        std::fs::write(old.join("2.txt"), "bread").unwrap();
        std::fs::write(old.join("2.cor"), "#12ab34").unwrap();
        std::fs::write(old.join("3.txt"), "no colour file").unwrap();
        migrate_old_names(&data);
        assert!(!old.exists());
        let expected: Vec<(String, String)> = [("1.color", "blue"), ("1.txt", "milk"), ("2.color", "#12ab34"), ("2.txt", "bread"), ("3.txt", "no colour file")]
            .iter()
            .map(|(n, t)| (n.to_string(), t.to_string()))
            .collect();
        assert_eq!(listing(&data.join("glove/notes")), expected);
        // A second run finds nothing to do.
        migrate_old_names(&data);
        assert!(!old.exists());
        assert_eq!(listing(&data.join("glove/notes")), expected);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn new_notes_are_left_untouched() {
        let data = temp("untouched");
        let (old, new) = (data.join("glove/lembretes"), data.join("glove/notes"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("1.txt"), "old").unwrap();
        std::fs::write(old.join("1.cor"), "rosa").unwrap();
        std::fs::write(new.join("1.txt"), "new").unwrap();
        std::fs::write(new.join("1.color"), "green").unwrap();
        // A leftover of the old name beside today's file: today's wins and the leftover goes.
        std::fs::write(new.join("1.cor"), "roxo").unwrap();
        migrate_old_names(&data);
        let expected: Vec<(String, String)> = [("1.color", "green"), ("1.txt", "new")].iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();
        assert_eq!(listing(&new), expected);
        // The new folder is the one in use: the old one is not merged into it.
        assert_eq!(std::fs::read_to_string(old.join("1.cor")).unwrap(), "rosa");
        // Nothing stored at all: nothing is created.
        let empty = temp("empty");
        migrate_old_names(&empty);
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&empty);
    }

    /// A note of an older version: its text goes into the RTF untouched, and the text file
    /// only goes away once the RTF is there.
    #[test]
    fn old_text_becomes_rtf() {
        let d = temp("text");
        let text = "Comprar pão\n\tleite — 2 L\n\nçãõ ✓ 日本 {chaves} \\barra";
        std::fs::write(d.join("4.txt"), text).unwrap();
        assert_eq!(existing_in(&d), [4]);
        migrate_text(&d, 4);
        assert!(!d.join("4.txt").exists());
        let rtf = std::fs::read(d.join("4.rtf")).unwrap();
        let back = NoteArea::from_rtf(&rtf, 1).unwrap().plain_text();
        assert_eq!(back.as_bytes(), text.as_bytes());
        assert_eq!(existing_in(&d), [4]);
        // A second run changes nothing.
        migrate_text(&d, 4);
        assert_eq!(std::fs::read(d.join("4.rtf")).unwrap(), rtf);
        // A note that already has its RTF keeps it: a text file left beside it goes.
        std::fs::write(d.join("4.txt"), "stale").unwrap();
        migrate_text(&d, 4);
        assert!(!d.join("4.txt").exists());
        assert_eq!(std::fs::read(d.join("4.rtf")).unwrap(), rtf);
        // Nothing stored: nothing is created.
        migrate_text(&d, 9);
        assert!(!d.join("9.rtf").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn meta_is_kept() {
        let m = Meta { visible: false, size: (300, 180), collapsed: true };
        assert_eq!(m.format(), "visible=0\nwidth=300\nheight=180\ncollapsed=1\n");
        assert_eq!(Meta::parse(&m.format()), m);
        // No file (a note of an older version): on the desk, in the usual size.
        assert_eq!(Meta::parse(""), Meta { visible: true, size: SIZE, collapsed: false });
        // What cannot be read is skipped, and a size out of bounds is not taken.
        let odd = Meta::parse("garbage\nwidth=3\nheight=abc\nvisible=1\ncollapsed=0\nextra=9");
        assert_eq!(odd, Meta::default());
        let d = temp("meta");
        assert_eq!(Meta::load(&d, 1), Meta::default());
        std::fs::write(d.join("1.meta"), m.format()).unwrap();
        assert_eq!(Meta::load(&d, 1), m);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// What a fresh process opens: the session's start brings back only the notes on the desk.
    #[test]
    fn which_notes_open() {
        let on_desk = |id: u32| id != 2;
        assert_eq!(first_notes("restore", &[1, 2, 3], on_desk), Some(vec![1, 3]));
        // No note on the desk: the process ends, no empty note is made.
        assert_eq!(first_notes("restore", &[2], on_desk), None);
        assert_eq!(first_notes("restore", &[], on_desk), None);
        // The app opened by the user: every note kept, the ones put away too; none, a new one.
        assert_eq!(first_notes("all", &[1, 2, 3], on_desk), Some(vec![1, 2, 3]));
        assert_eq!(first_notes("all", &[], on_desk), Some(vec![1]));
        assert_eq!(first_notes("new", &[1, 2, 5], on_desk), Some(vec![6]));
        assert_eq!(first_notes("2", &[1, 2], on_desk), Some(vec![2]));
    }

    /// The header goes to the GPU as rectangles, shapes, meshes and letters: nothing painted
    /// on the CPU, in every state and scale.
    #[test]
    fn header_is_drawn_by_the_gpu() {
        use glove_ui::paint::gpu::GCmd;
        let Some(f) = Fonts::load_system() else { return };
        let states = [(false, false, None), (true, true, Some(Hot::Close)), (true, true, Some(Hot::Dot(2))), (true, true, Some(Hot::Dot(COLORS.len()))), (false, true, Some(Hot::Fold))];
        for sc in [1.0, 1.25, 2.0] {
            for collapsed in [false, true] {
                for (active, hover, hot) in states {
                    for (paper, color) in [(COLORS[0].2, Some(0)), ((40, 44, 60), None)] {
                        glove_ui::paint::chrome::set_chrome_gpu(true);
                        let mut c = glove_ui::paint::chrome::gpu_canvas(260.0, HEADER, sc).unwrap();
                        let look = Header { w: 260.0, paper, active, hover, collapsed, title: "Comprar pão", hot, color };
                        draw_header(&mut c, &f, &look);
                        glove_ui::paint::chrome::set_chrome_gpu(false);
                        let cmds = c.take_gpu();
                        let images: usize = cmds.iter().filter_map(|c| match c { GCmd::Image { w, h, .. } => Some((*w * *h) as usize), _ => None }).sum();
                        assert!(!cmds.is_empty());
                        assert_eq!(images, 0, "scale {sc}, collapsed {collapsed}, hover {hover}, {hot:?}: nothing painted on the CPU");
                    }
                }
            }
        }
    }

    /// The buttons of the header do not overlap, down to the narrowest sheet that shows the dots.
    #[test]
    fn header_buttons_fit() {
        let w = MIN_W as f32;
        let last = dot_rect(COLORS.len());
        assert!(close_rect().x + close_rect().w <= dot_rect(0).x);
        assert!(last.x + last.w + 24.0 <= w, "the dots and the fold button fit in {w}");
        assert!(last.x + last.w < fold_rect(w).x);
        // The ink is readable on a light and on a dark paper.
        let light = ink_over(rgba(255, 240, 150, 255), 0.58);
        let dark = ink_over(rgba(30, 30, 40, 255), 0.58);
        assert!(light.red() < 0.6 && dark.red() > 0.5);
    }
}
