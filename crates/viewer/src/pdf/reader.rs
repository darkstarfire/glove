//! The window of a PDF: the pages one under the other, kept by the GPU in tiles. A zoom
//! stretches the tiles there are at once, and the visible part is drawn sharp again when
//! the zoom stops.

use super::engine::{Engine, Link, Op, OutlineItem, Reply, Tile, TileKey, Tint, TILE};
use super::marks::{Bar, Comment, Search, Sel};
use super::model::{Annot, PageText};
use glove_config::tr;
use glove_ui::{
    paint::{draw::*, tiny_skia::PixmapRef},
    ui::Key,
    Glyph, Menu, MenuItem, Rect, Ui, SEGMENT_H, SEGMENT_W,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const TOOLBAR_H: f32 = 52.0;
const STATUS_H: f32 = 15.0;
const SIDE_W: f32 = 148.0;
/// Space around and between the pages, in points of the screen.
const GAP: f32 = 12.0;
/// A zoom counts as stopped after this long without changing.
const SETTLE: Duration = Duration::from_millis(80);
/// Tiles kept (about 1 MB each).
const MAX_TILES: usize = 240;
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 32.0;

/// Where the pages are at a zoom: `z` points of the screen per point of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub z: f32,
    /// The top of each page, from the top of everything.
    pub tops: Vec<f32>,
    pub sizes: Vec<(f32, f32)>,
    pub total_h: f32,
    /// The widest page plus the space around it.
    pub content_w: f32,
}

impl Layout {
    pub fn new(sizes: &[(f32, f32)], z: f32) -> Self {
        let mut tops = Vec::with_capacity(sizes.len());
        let mut y = GAP;
        let mut widest = 0.0f32;
        for (w, h) in sizes {
            tops.push(y);
            y += h * z + GAP;
            widest = widest.max(w * z);
        }
        Self { z, tops, sizes: sizes.to_vec(), total_h: y, content_w: widest + 2.0 * GAP }
    }

    /// The left of page `i` in a view `view_w` wide (pages are centred).
    pub fn page_x(&self, i: usize, view_w: f32) -> f32 {
        (self.content_w.max(view_w) - self.sizes[i].0 * self.z) / 2.0
    }

    /// The page at height `y` (the one that holds it, or the one after the gap it is in).
    pub fn page_at(&self, y: f32) -> usize {
        match self.tops.iter().position(|t| *t > y) {
            Some(0) => 0,
            Some(i) => {
                let prev = i - 1;
                if y < self.tops[prev] + self.sizes[prev].1 * self.z + GAP / 2.0 { prev } else { i }
            }
            None => self.tops.len().saturating_sub(1),
        }
    }

    /// The zoom that makes the widest page fill `view_w`.
    pub fn fit_width(sizes: &[(f32, f32)], view_w: f32) -> f32 {
        let widest = sizes.iter().map(|s| s.0).fold(1.0f32, f32::max);
        ((view_w - 2.0 * GAP) / widest).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// The zoom that shows the whole of page `i`.
    pub fn fit_page(sizes: &[(f32, f32)], i: usize, view_w: f32, view_h: f32) -> f32 {
        let (w, h) = sizes.get(i).copied().unwrap_or((1.0, 1.0));
        ((view_w - 2.0 * GAP) / w).min((view_h - 2.0 * GAP) / h).clamp(MIN_ZOOM, MAX_ZOOM)
    }
}

/// The scroll that keeps the same point of the same page under `anchor` (a point of the
/// view) when the zoom goes from `old` to `new`.
pub fn rezoom(old: &Layout, new: &Layout, scroll: (f32, f32), anchor: (f32, f32), view_w: f32) -> (f32, f32) {
    if old.sizes.is_empty() {
        return scroll;
    }
    let (cx, cy) = (scroll.0 + anchor.0, scroll.1 + anchor.1);
    let i = old.page_at(cy);
    let (px, py) = ((cx - old.page_x(i, view_w)) / old.z, (cy - old.tops[i]) / old.z);
    (new.page_x(i, view_w) + px * new.z - anchor.0, new.tops[i] + py * new.z - anchor.1)
}

/// The tiles (column, row) of a page drawn `px_w` × `px_h` pixels that touch the pixels
/// `x0..x1` × `y0..y1` of it, with `margin` tiles more above and below.
pub fn tiles_for(px_w: i32, px_h: i32, (x0, y0, x1, y1): (f32, f32, f32, f32), margin: i32) -> Vec<(i32, i32)> {
    if px_w <= 0 || px_h <= 0 || x1 <= 0.0 || y1 <= 0.0 || x0 >= px_w as f32 || y0 >= px_h as f32 || x1 <= x0 || y1 <= y0 {
        return Vec::new();
    }
    let (last_x, last_y) = ((px_w - 1) / TILE, (px_h - 1) / TILE);
    let tx0 = ((x0.max(0.0)) as i32 / TILE).min(last_x);
    let tx1 = (((x1 - 0.001).max(0.0)) as i32 / TILE).min(last_x);
    let ty0 = ((y0.max(0.0)) as i32 / TILE - margin).max(0);
    let ty1 = ((((y1 - 0.001).max(0.0)) as i32 / TILE) + margin).min(last_y);
    let mut out = Vec::new();
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            out.push((tx, ty));
        }
    }
    out
}

/// Did any change after `epoch` touch the tile (`tx`, `ty`) drawn at `scale` pixels a point?
/// A mark on one line leaves the other tiles of the page as they are.
pub fn changed_since(list: &[(u32, Option<super::model::Box4>)], epoch: u32, scale: f32, tx: i32, ty: i32) -> bool {
    let t = TILE as f32 / scale;
    let (x0, y0) = (tx as f32 * t, ty as f32 * t);
    list.iter().filter(|c| c.0 > epoch).any(|c| match &c.1 {
        None => true,
        Some(a) => a.x1 < x0 + t && a.x2 > x0 && a.y1 < y0 + t && a.y2 > y0,
    })
}

/// The size at which a whole page fits one tile: what shows at once at any zoom, and the
/// thumbnail.
pub fn base_scale((w, h): (f32, f32)) -> f32 {
    (TILE as f32 - 1.0) / w.max(h).max(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zoom {
    FitWidth,
    FitPage,
    Custom(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    None,
    Thumbs,
    Outline,
    Notes,
}

/// A page on the screen in this frame: its number and its top left corner.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    pub page: usize,
    pub x: f32,
    pub y: f32,
}

/// A tile as the GPU keeps it.
pub(super) struct Kept {
    id: u64,
    w: u32,
    h: u32,
    data: Rc<Vec<u8>>,
    epoch: u32,
    used: u64,
}

/// A tile without its epoch: where it goes.
type Slot = (u32, u32, i32, i32, Tint);

fn slot(k: &TileKey) -> Slot {
    (k.page, k.scale, k.tx, k.ty, k.tint)
}

pub struct Reader {
    pub(super) eng: Engine,
    pub path: PathBuf,
    pub(super) name: String,
    pub(super) zoom: Zoom,
    /// The zoom of the last frame (points of the screen per point of the page).
    pub(super) z: f32,
    pub(super) scroll: (f32, f32),
    /// Pixels per point of the tiles asked for now, and of the ones before the last zoom.
    pub(super) sharp: f32,
    pub(super) before: Option<f32>,
    /// When the zoom last changed (until it settles).
    pub(super) zoom_at: Option<Instant>,
    /// When the zoom settled, until every visible tile is sharp (for the measure).
    pub(super) settled_at: Option<Instant>,
    pub(super) tiles: HashMap<Slot, Kept>,
    pub(super) epochs: Vec<u32>,
    pub(super) tint: Tint,
    pub(super) frame: u64,
    pub(super) side: Side,
    pub(super) side_scroll: f32,
    /// Typing a page number in the toolbar.
    pub(super) page_edit: Option<String>,
    pub(super) last_title: String,
    /// Draw times of the tiles since the last report.
    pub(super) tile_ms: Vec<f32>,
    pub(super) note: Option<(String, Instant)>,
    /// The view of the last frame (for actions that come before it is laid out).
    pub(super) view: Rect,
    pub(super) texts: HashMap<usize, Rc<PageText>>,
    pub(super) annots: HashMap<usize, Vec<Annot>>,
    pub(super) links: HashMap<usize, Vec<Link>>,
    /// What was asked of the engine and has not come (text, annotations, links of a page).
    pub(super) asked: HashSet<(u8, usize)>,
    pub(super) outline: Vec<OutlineItem>,
    pub(super) outline_scroll: f32,
    pub(super) sel: Option<Sel>,
    /// A selection being dragged: the page, the character it started on and its grain
    /// (1 characters, 2 words, 3 lines).
    pub(super) selecting: Option<(usize, usize, u8)>,
    /// Where the button went down on the pages (a click or the start of a drag).
    pub(super) press: Option<(f32, f32)>,
    pub(super) bar: Option<Bar>,
    /// The colour of the next mark (the last one used).
    pub(super) color: [u8; 3],
    /// Marker in hand: what is selected is marked at once.
    pub(super) marker: bool,
    /// The next click on a page puts a note there.
    pub(super) placing_note: bool,
    pub(super) comment: Option<Comment>,
    pub(super) colors: Option<glove_ui::ColorPanel>,
    /// Where the context menu was asked (page, point).
    pub(super) ctx_at: Option<(usize, f32, f32)>,
    /// Marks changed and not written yet, since when.
    pub(super) dirty_at: Option<Instant>,
    /// Marks were written to the file in this window.
    pub(super) wrote: bool,
    pub(super) saving: bool,
    /// The file as this window last read or wrote it.
    pub(super) file_mtime: Option<std::time::SystemTime>,
    pub(super) search: Option<Search>,
    pub(super) search_serial: u64,
    /// Where the things in front of the pages were in the last frame.
    pub(super) popup_rects: Vec<Rect>,
    /// Marks just made, drawn by the window itself until the page comes back with them.
    pub(super) fresh_marks: Vec<super::marks::FreshMark>,
    /// The pages on screen that still show a tile older than their marks.
    pub(super) stale: HashSet<usize>,
    /// Changes sent to the engine and not answered yet, in order: the page and where on it
    /// (`None`: anywhere).
    pub(super) changing: std::collections::VecDeque<(usize, Option<super::model::Box4>)>,
    /// What changed on each page since its first tiles: the epoch the change made and where.
    pub(super) changes: HashMap<usize, Vec<(u32, Option<super::model::Box4>)>>,
    /// What is remembered of this book outside the PDF, and the name of its file.
    pub(super) book: super::store::Book,
    pub(super) book_id: String,
    pub(super) book_dirty: Option<Instant>,
    /// Where the reading stopped last time (applied once the zoom is known).
    pub(super) restore_place: Option<(usize, f32)>,
    pub(super) notes_kind: usize,
    pub(super) notes_color: Option<[u8; 3]>,
    pub(super) notes_scroll: f32,
    pub(super) card: Option<super::study::Card>,
    pub(super) dicts: Option<Vec<glove_dictionary::dict::Dict>>,
}

impl Reader {
    pub fn open(path: &Path) -> Result<Self, String> {
        let eng = Engine::open(path)?;
        if eng.info.pages.is_empty() {
            return Err(tr!("Este PDF não tem páginas.").into());
        }
        let n = eng.info.pages.len();
        eng.push(Op::Outline);
        let mut r = Self {
            name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: path.to_path_buf(),
            zoom: Zoom::FitWidth,
            z: 0.0,
            scroll: (0.0, 0.0),
            sharp: 0.0,
            before: None,
            zoom_at: None,
            settled_at: None,
            tiles: HashMap::new(),
            epochs: vec![0; n],
            tint: Tint::White,
            frame: 0,
            side: if n > 1 { Side::Thumbs } else { Side::None },
            side_scroll: 0.0,
            page_edit: None,
            last_title: String::new(),
            tile_ms: Vec::new(),
            note: None,
            view: Rect::new(0.0, 0.0, 800.0, 600.0),
            texts: HashMap::new(),
            annots: HashMap::new(),
            links: HashMap::new(),
            asked: HashSet::new(),
            outline: Vec::new(),
            outline_scroll: 0.0,
            sel: None,
            selecting: None,
            press: None,
            bar: None,
            color: super::model::MARKERS[0].1,
            marker: false,
            placing_note: false,
            comment: None,
            colors: None,
            ctx_at: None,
            dirty_at: None,
            wrote: false,
            saving: false,
            file_mtime: std::fs::metadata(path).and_then(|m| m.modified()).ok(),
            search: None,
            search_serial: 0,
            popup_rects: Vec::new(),
            fresh_marks: Vec::new(),
            stale: HashSet::new(),
            changing: Default::default(),
            changes: HashMap::new(),
            book: Default::default(),
            book_id: String::new(),
            book_dirty: None,
            restore_place: None,
            notes_kind: 0,
            notes_color: None,
            notes_scroll: 0.0,
            card: None,
            dicts: None,
            eng,
        };
        r.restore_book();
        Ok(r)
    }

    pub fn pages(&self) -> usize {
        self.eng.info.pages.len()
    }

    /// The size of the first page, in points (for the size of a new window).
    pub fn first_page_size(&self) -> (f32, f32) {
        self.eng.info.pages[0]
    }

    pub fn has_sidebar(&self) -> bool {
        self.side != Side::None
    }

    pub(super) fn sizes(&self) -> &[(f32, f32)] {
        &self.eng.info.pages
    }

    pub(super) fn layout(&self) -> Layout {
        Layout::new(self.sizes(), self.z.max(MIN_ZOOM))
    }

    /// The page the reader is on: the one a third of the way down the view.
    pub fn current_page(&self) -> usize {
        self.layout().page_at(self.scroll.1 + self.view.h / 3.0)
    }

    pub(super) fn go_to(&mut self, page: usize, y_pt: f32) {
        let lay = self.layout();
        let p = page.min(self.pages() - 1);
        self.scroll.1 = lay.tops[p] + y_pt * lay.z - if y_pt > 0.0 { GAP } else { GAP / 2.0 };
    }

    fn set_zoom(&mut self, z: f32) {
        self.zoom = Zoom::Custom(z.clamp(MIN_ZOOM, MAX_ZOOM));
    }

    pub(super) fn collect(&mut self) {
        for r in self.eng.drain() {
            match r {
                Reply::Tile(t) => self.keep(t),
                Reply::Changed(p) => {
                    if let Some(e) = self.epochs.get_mut(p) {
                        *e += 1;
                        let area = self.changing.iter().position(|c| c.0 == p).and_then(|i| self.changing.remove(i)).and_then(|c| c.1);
                        let list = self.changes.entry(p).or_default();
                        list.push((*e, area));
                        // A long list is cut: what is older than it counts as changed everywhere.
                        if list.len() > 64 {
                            list.remove(0);
                            list[0].1 = None;
                        }
                    }
                    // The engine sends the marks of the page right after.
                    self.asked.insert((1, p));
                    if let Some(m) = self.fresh_marks.iter_mut().find(|m| m.page == p && !m.applied) {
                        m.applied = true;
                    }
                }
                Reply::Text(p, t) => {
                    self.texts.insert(p, Rc::new(t));
                }
                Reply::Annots(p, a) => {
                    self.asked.remove(&(1, p));
                    self.annots.insert(p, a);
                }
                Reply::Links(p, l) => {
                    self.links.insert(p, l);
                }
                Reply::Outline(o) => self.outline = o,
                Reply::Saved(r) => self.saved(r),
                Reply::Found { serial, page, hits } => self.found(serial, page, hits),
                Reply::SearchDone { serial } => self.search_done(serial),
            }
        }
    }

    fn keep(&mut self, t: Tile) {
        self.tile_ms.push(t.ms);
        let k = Kept { id: glove_ui::paint::gpu::new_picture_id(), w: t.w, h: t.h, data: Rc::new(t.data), epoch: t.key.epoch, used: self.frame };
        self.tiles.insert(slot(&t.key), k);
    }

    fn key(&self, page: usize, scale: f32, tx: i32, ty: i32) -> TileKey {
        TileKey { page: page as u32, scale: scale.to_bits(), tx, ty, tint: self.tint, epoch: self.epochs[page] }
    }

    /// The tile there, if it is of now (the annotations of the page did not change since).
    fn fresh(&self, k: &TileKey) -> bool {
        self.tiles.get(&slot(k)).is_some_and(|t| t.epoch == k.epoch || !self.changes.get(&(k.page as usize)).is_some_and(|list| changed_since(list, t.epoch, f32::from_bits(k.scale), k.tx, k.ty)))
    }

    /// Draws what there is of page `i` at tile size `scale`: the tiles that touch the view.
    /// Returns the ones wanted and not there (or old).
    #[allow(clippy::too_many_arguments)]
    fn draw_level(&mut self, ui: &mut Ui, i: usize, scale: f32, origin: (f32, f32), view: Rect, margin: i32, want: bool) -> Vec<(TileKey, f32)> {
        let (pw, ph) = self.sizes()[i];
        let z = self.z;
        let s = ui.c.scale;
        let (px_w, px_h) = ((pw * scale).ceil() as i32, (ph * scale).ceil() as i32);
        // The part of the page in the view, in pixels of this level.
        let k = scale / z;
        let vis = ((view.x - origin.0) * k, (view.y - origin.1) * k, (view.x + view.w - origin.0) * k, (view.y + view.h - origin.1) * k);
        let f = z * s / scale;
        let mut missing = Vec::new();
        let centre = (view.x + view.w / 2.0, view.y + view.h / 2.0);
        for (tx, ty) in tiles_for(px_w, px_h, vis, margin) {
            let key = self.key(i, scale, tx, ty);
            let (x, y) = (origin.0 + (tx * TILE) as f32 / k, origin.1 + (ty * TILE) as f32 / k);
            let frame = self.frame;
            if let Some(t) = self.tiles.get_mut(&slot(&key)) {
                t.used = frame;
                if let Some(pm) = PixmapRef::from_bytes(&t.data, t.w, t.h) {
                    ui.c.draw_sprite(t.id, pm, &t.data, x, y, f);
                }
            }
            if want && !self.fresh(&key) {
                let (cx, cy) = (x + TILE as f32 / k / 2.0, y + TILE as f32 / k / 2.0);
                missing.push((key, (cx - centre.0).abs() + (cy - centre.1).abs()));
            }
        }
        missing
    }

    /// Lets go of the tiles of sizes no longer shown, and of the least used past the limit.
    fn evict(&mut self) {
        let (sharp, before) = (self.sharp.to_bits(), self.before.map(f32::to_bits));
        let sizes = self.eng.info.pages.clone();
        self.tiles.retain(|k, _| k.1 == sharp || Some(k.1) == before || k.1 == base_scale(sizes[k.0 as usize]).to_bits());
        if self.tiles.len() > MAX_TILES {
            // The whole-page pictures stay (they are what shows at once).
            let mut v: Vec<(Slot, u64)> = self.tiles.iter().filter(|(k, _)| k.1 != base_scale(sizes[k.0 as usize]).to_bits()).map(|(k, t)| (*k, t.used)).collect();
            v.sort_by_key(|e| e.1);
            let over = self.tiles.len() - MAX_TILES;
            for (k, _) in v.into_iter().take(over) {
                self.tiles.remove(&k);
            }
        }
    }

    pub fn menus(&self) -> Vec<Menu> {
        let side = self.side != Side::None;
        let sel = self.sel.is_some();
        let can = self.eng.info.can_annotate;
        let mut colors: Vec<MenuItem> = super::model::MARKERS.iter().enumerate().map(|(i, (name, c))| MenuItem::new(&format!("color-{i}"), &glove_config::tr_dyn(name), "").swatch((c[0], c[1], c[2])).checked(self.color == *c)).collect();
        colors.push(MenuItem::Separator);
        colors.push(MenuItem::new("color-other", tr!("Outra Cor…"), ""));
        vec![
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("open", tr!("Abrir…"), "Ctrl+O"),
                    MenuItem::new("save", tr!("Salvar"), "Ctrl+S").enabled(self.unsaved()),
                    MenuItem::new("save-copy", tr!("Salvar uma Cópia…"), "Ctrl+Shift+S"),
                    MenuItem::new("export-notes", tr!("Exportar as Anotações…"), "Ctrl+Shift+E"),
                    MenuItem::new("reveal", tr!("Mostrar no Arquivos"), "Ctrl+Shift+R"),
                    MenuItem::Separator,
                    MenuItem::new("print", tr!("Imprimir…"), "Ctrl+P"),
                    MenuItem::Separator,
                    MenuItem::new("close", tr!("Fechar"), "Ctrl+W"),
                ],
            ),
            Menu::new(
                tr!("Editar"),
                vec![
                    MenuItem::new("copy", tr!("Copiar"), "Ctrl+C").enabled(sel),
                    MenuItem::Separator,
                    MenuItem::new("lookup", tr!("Consultar no Dicionário"), "Ctrl+L").enabled(sel),
                    MenuItem::new("translate", tr!("Traduzir"), "Ctrl+T").enabled(sel),
                    MenuItem::Separator,
                    MenuItem::new("find", tr!("Buscar…"), "Ctrl+F"),
                    MenuItem::new("find-next", tr!("Buscar Próximo"), "Ctrl+G").enabled(self.search.is_some()),
                    MenuItem::new("find-prev", tr!("Buscar Anterior"), "Ctrl+Shift+G").enabled(self.search.is_some()),
                ],
            ),
            Menu::new(
                tr!("Marcações"),
                vec![
                    MenuItem::new("marker", tr!("Marca-texto"), "Ctrl+M").checked(self.marker).enabled(can),
                    MenuItem::Separator,
                    MenuItem::new("mark", tr!("Marcar a Seleção"), "Ctrl+H").enabled(sel && can),
                    MenuItem::new("underline", tr!("Sublinhar a Seleção"), "Ctrl+U").enabled(sel && can),
                    MenuItem::new("strike", tr!("Riscar a Seleção"), "Ctrl+Shift+X").enabled(sel && can),
                    MenuItem::new("comment", tr!("Comentar a Seleção…"), "Ctrl+Shift+C").enabled(sel && can),
                    MenuItem::Separator,
                    MenuItem::new("note", tr!("Adicionar Nota…"), "Ctrl+Shift+N").enabled(can),
                    MenuItem::Separator,
                    MenuItem::submenu(tr!("Cor"), colors),
                ],
            ),
            Menu::new(
                tr!("Visualizar"),
                vec![
                    MenuItem::new("sidebar", if side { tr!("Ocultar a Barra Lateral") } else { tr!("Mostrar a Barra Lateral") }, "Ctrl+Shift+M"),
                    MenuItem::new("thumbs", tr!("Miniaturas"), "").checked(self.side == Side::Thumbs),
                    MenuItem::new("outline", tr!("Sumário"), "").checked(self.side == Side::Outline).enabled(!self.outline.is_empty()),
                    MenuItem::new("notes", tr!("Caderno de Anotações"), "").checked(self.side == Side::Notes),
                    MenuItem::Separator,
                    MenuItem::submenu(
                        tr!("Cor da Página"),
                        vec![
                            MenuItem::new("tint-white", tr!("Branca"), "").checked(self.tint == Tint::White),
                            MenuItem::new("tint-sepia", tr!("Sépia"), "").checked(self.tint == Tint::Sepia),
                            MenuItem::new("tint-night", tr!("Noite"), "").checked(self.tint == Tint::Night),
                        ],
                    ),
                    MenuItem::Separator,
                    MenuItem::new("bigger", tr!("Ampliar"), "Ctrl+equal"),
                    MenuItem::new("smaller", tr!("Reduzir"), "Ctrl+minus"),
                    MenuItem::Separator,
                    MenuItem::new("actual", tr!("Tamanho real"), "Ctrl+0").checked(self.zoom == Zoom::Custom(1.0)),
                    MenuItem::new("fit-width", tr!("Ajustar à Largura"), "Ctrl+9").checked(self.zoom == Zoom::FitWidth),
                    MenuItem::new("fit-page", tr!("Ajustar à Página"), "Ctrl+8").checked(self.zoom == Zoom::FitPage),
                ],
            ),
            Menu::new(
                tr!("Ir"),
                vec![
                    MenuItem::new("next", tr!("Próxima página"), "Ctrl+Right"),
                    MenuItem::new("prev", tr!("Página anterior"), "Ctrl+Left"),
                    MenuItem::Separator,
                    MenuItem::new("first", tr!("Primeira"), "Ctrl+Home"),
                    MenuItem::new("last", tr!("Última"), "Ctrl+End"),
                    MenuItem::Separator,
                    MenuItem::new("goto", tr!("Ir para a Página…"), "Ctrl+Alt+G"),
                    MenuItem::Separator,
                    MenuItem::new("bookmark", if self.book.bookmarks.contains(&self.current_page()) { tr!("Tirar o Marcador da Página") } else { tr!("Pôr um Marcador na Página") }, "Ctrl+D"),
                    MenuItem::new("next-bookmark", tr!("Próximo Marcador"), "Ctrl+Shift+D").enabled(!self.book.bookmarks.is_empty()),
                ],
            ),
        ]
    }

    fn toolbar(&mut self, ui: &mut Ui, acts: &mut Vec<String>) {
        let w = ui.c.w;
        ui.c.fill_rect(0.0, 0.0, w, TOOLBAR_H, &vgrad(0.0, TOOLBAR_H, &[(0.0, rgba(236, 236, 238, 255)), (1.0, rgba(204, 204, 208, 255))]));
        ui.c.hline(0.0, TOOLBAR_H - 1.0, w, rgba(140, 140, 146, 255));
        let y = 8.0;
        let label = |ui: &mut Ui, t: &str, cx: f32| {
            let tw = ui.text_width(t, 10.0, false);
            ui.fonts.draw(ui.c, t, cx - tw / 2.0, TOOLBAR_H - 7.0, 10.0, false, rgba(40, 40, 44, 255));
        };
        let n = self.pages();
        let cur = self.current_page();
        let mut x = 22.0;
        if ui.segmented_in(Rect::new(x, y, SEGMENT_W, SEGMENT_H), &[Glyph::Sidebar], (self.side != Side::None).then_some(0), &[true]).is_some() {
            acts.push("sidebar".into());
        }
        label(ui, tr!("Miniaturas"), x + SEGMENT_W / 2.0);
        x += SEGMENT_W + 30.0;
        match ui.segmented_in(Rect::new(x, y, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::Back, Glyph::Forward], None, &[cur > 0, cur + 1 < n]) {
            Some(0) => acts.push("prev".into()),
            Some(_) => acts.push("next".into()),
            None => {}
        }
        label(ui, tr!("Página"), x + SEGMENT_W);
        x += 2.0 * SEGMENT_W + 12.0;
        // The page number: a field to go to a page, and the total beside it.
        let field = Rect::new(x, y + 1.0, 46.0, SEGMENT_H - 2.0);
        let mut text = self.page_edit.clone().unwrap_or_else(|| (cur + 1).to_string());
        let (changed, enter) = ui.text_field_in(field, &mut text, false);
        if changed {
            self.page_edit = Some(text.clone());
        }
        if enter {
            if let Ok(p) = text.trim().parse::<usize>() {
                self.go_to(p.clamp(1, n) - 1, 0.0);
            }
            self.page_edit = None;
        }
        let of = tr!("de {}", n);
        ui.fonts.draw(ui.c, &of, x + 52.0, y + 16.0, 12.0, false, rgba(40, 40, 44, 255));
        x += 52.0 + ui.text_width(&of, 12.0, false) + 24.0;
        match ui.segmented_in(Rect::new(x, y, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::Minus, Glyph::Plus], None, &[self.z > MIN_ZOOM, self.z < MAX_ZOOM]) {
            Some(0) => acts.push("smaller".into()),
            Some(_) => acts.push("bigger".into()),
            None => {}
        }
        label(ui, &format!("{:.0}%", self.z * 100.0), x + SEGMENT_W);
        x += 2.0 * SEGMENT_W + 24.0;
        // The marker (lit while in hand, with its colour) and the note.
        let can = self.eng.info.can_annotate;
        let mw = (ui.text_width(tr!("Marcar"), 12.0, false) + 34.0).round();
        let mr = Rect::new(x, y, mw, SEGMENT_H);
        if ui.key_button(mr, "", 12.0, self.marker) && can {
            acts.push("marker".into());
        }
        let [cr, cg, cb] = self.color;
        true_colors(ui.c, |c| c.fill(rrect(mr.x + 8.0, mr.y + 6.0, 10.0, SEGMENT_H - 12.0, 2.0), &solid(rgba(cr, cg, cb, 255))));
        ui.fonts.draw(ui.c, tr!("Marcar"), mr.x + 24.0, mr.y + 16.0, 12.0, false, rgba(30, 30, 34, 255));
        x += mw + 6.0;
        let nw = (ui.text_width(tr!("Nota"), 12.0, false) + 20.0).round();
        if ui.key_button(Rect::new(x, y, nw, SEGMENT_H), tr!("Nota"), 12.0, self.placing_note) && can {
            acts.push("note".into());
        }
        label(ui, tr!("Anotar"), x - 3.0 - (mw - nw) / 2.0);
        // The search, at the right.
        let sw = 170.0f32.min(w - x - nw - 30.0);
        if sw >= 90.0 {
            let r = Rect::new(w - sw - 14.0, y + (SEGMENT_H - glove_ui::SEARCH_H) / 2.0, sw, glove_ui::SEARCH_H);
            self.search_field(ui, r);
            label(ui, tr!("Buscar"), r.x + r.w / 2.0);
        }
    }

    fn thumbs(&mut self, ui: &mut Ui, r: Rect, wanted: &mut Vec<(TileKey, f32)>) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(222, 226, 232, 255)));
        ui.c.vline(r.x + r.w - 0.5, r.y, r.h, rgba(150, 150, 156, 255));
        let n = self.pages();
        let cur = self.current_page();
        let side = 96.0f32;
        let cell = side + 30.0;
        let inner = ui.scroll_area(Rect::new(r.x, r.y, r.w - 1.0, r.h), &mut self.side_scroll, n as f32 * cell + 10.0, cell);
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [(r.x * s).floor() as i32, (r.y * s).floor() as i32, ((r.x + inner.w) * s).ceil() as i32, ((r.y + r.h) * s).ceil() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        let first = (self.side_scroll / cell) as usize;
        let mut go = None;
        for i in first..n.min(first + (r.h / cell) as usize + 2) {
            let y = r.y + 8.0 + i as f32 * cell - self.side_scroll;
            let (pw, ph) = self.sizes()[i];
            let k = side / pw.max(ph);
            let (dw, dh) = (pw * k, ph * k);
            let (dx, dy) = (r.x + (inner.w - dw) / 2.0, y + (side - dh) / 2.0);
            if i == cur {
                ui.c.fill(rrect(r.x + (inner.w - side) / 2.0 - 4.0, y - 4.0, side + 8.0, side + 22.0, 5.0), &solid(rgba(160, 180, 210, 255)));
            }
            ui.c.fill_rect(dx + 1.0, dy + 2.0, dw, dh, &solid(rgba(0, 0, 0, 50)));
            let [pr, pg, pb] = self.tint.paper();
            true_colors(ui.c, |c| c.fill_rect(dx, dy, dw, dh, &solid(rgba(pr, pg, pb, 255))));
            let bs = base_scale((pw, ph));
            let key = self.key(i, bs, 0, 0);
            let frame = self.frame;
            if let Some(t) = self.tiles.get_mut(&slot(&key)) {
                t.used = frame;
                if let Some(pm) = PixmapRef::from_bytes(&t.data, t.w, t.h) {
                    ui.c.draw_sprite(t.id, pm, &t.data, dx, dy, k * s / bs);
                }
            }
            if !self.fresh(&key) {
                wanted.push((key, 1.0e6 + i as f32));
            }
            let name = (i + 1).to_string();
            let tw = ui.text_width(&name, 10.0, false);
            ui.fonts.draw(ui.c, &name, r.x + (inner.w - tw) / 2.0, y + side + 13.0, 10.0, false, rgba(40, 40, 44, 255));
            if ui.hit(Rect::new(r.x, y - 4.0, inner.w, cell)).clicked && ui.pointer().1 >= r.y {
                go = Some(i);
            }
        }
        ui.c.set_clip(old);
        if let Some(i) = go {
            self.go_to(i, 0.0);
        }
    }

    /// One frame of the reader. `blocked`: a sheet of the window is in front (keys and menu
    /// actions are not for the pages). Returns the actions that belong to the window (open,
    /// print, close, show in Files).
    pub fn ui(&mut self, ui: &mut Ui, blocked: bool) -> Vec<String> {
        self.frame += 1;
        self.collect();
        let (w, h) = (ui.c.w, ui.c.h);
        let s = ui.c.scale;
        let side_w = match self.side {
            Side::None => 0.0,
            Side::Thumbs => SIDE_W,
            Side::Outline => SIDE_W + 80.0,
            Side::Notes => SIDE_W + 112.0,
        };
        let sbw = glove_ui::SCROLLBAR_W;
        let area = Rect::new(side_w, TOOLBAR_H, w - side_w, h - TOOLBAR_H - STATUS_H);

        // Keys, menus and the toolbar.
        let mut acts: Vec<String> = Vec::new();
        if !blocked {
            for k in ui.keys() {
                let a = match k.combo.as_str() {
                    "Ctrl+equal" | "Ctrl+plus" => "bigger",
                    "Ctrl+minus" => "smaller",
                    "Ctrl+0" => "actual",
                    "Ctrl+9" => "fit-width",
                    "Ctrl+8" => "fit-page",
                    "Ctrl+W" => "close",
                    "Ctrl+O" => "open",
                    "Ctrl+P" => "print",
                    "Ctrl+Shift+R" => "reveal",
                    "Ctrl+Shift+M" => "sidebar",
                    "Ctrl+Alt+G" => "goto",
                    "Ctrl+G" => "find-next",
                    "Ctrl+Shift+G" => "find-prev",
                    "Ctrl+F" => "find",
                    "Ctrl+C" if !ui.has_focus() => "copy",
                    "Ctrl+M" => "marker",
                    "Ctrl+H" => "mark",
                    "Ctrl+U" => "underline",
                    "Ctrl+Shift+X" => "strike",
                    "Ctrl+Shift+C" => "comment",
                    "Ctrl+Shift+N" => "note",
                    "Ctrl+S" => "save",
                    "Ctrl+Shift+S" => "save-copy",
                    "Ctrl+D" => "bookmark",
                    "Ctrl+Shift+D" => "next-bookmark",
                    "Ctrl+L" => "lookup",
                    "Ctrl+T" => "translate",
                    "Ctrl+Shift+E" => "export-notes",
                    "Ctrl+Right" => "next",
                    "Ctrl+Left" => "prev",
                    "Ctrl+Home" => "first",
                    "Ctrl+End" => "last",
                    _ if ui.has_focus() || self.comment.is_some() || self.card.is_some() => "",
                    _ => match k.key {
                        Key::PageDown => "page-down",
                        Key::PageUp => "page-up",
                        Key::Down => "line-down",
                        Key::Up => "line-up",
                        Key::Right => "next",
                        Key::Left => "prev",
                        Key::Home => "first",
                        Key::End => "last",
                        Key::Escape => "escape",
                        Key::Enter if self.search.is_some() => if ui.mods().shift { "find-prev" } else { "find-next" },
                        _ => "",
                    },
                };
                if !a.is_empty() {
                    acts.push(a.into());
                }
            }
            acts.extend(ui.menu_actions().iter().cloned());
        }
        self.toolbar(ui, &mut acts);

        // The zoom of this frame.
        let mut view = Rect::new(area.x, area.y, area.w - sbw, area.h);
        let sizes = self.eng.info.pages.clone();
        let fit = |zoom: Zoom, view: Rect, cur: usize| match zoom {
            Zoom::FitWidth => Layout::fit_width(&sizes, view.w),
            Zoom::FitPage => Layout::fit_page(&sizes, cur, view.w, view.h),
            Zoom::Custom(z) => z,
        };
        let first_frame = self.z == 0.0;
        if first_frame {
            self.z = fit(self.zoom, view, 0);
            self.sharp = self.z * s;
            if let Some((page, y)) = self.restore_place.take() {
                let lay = self.layout();
                self.scroll.1 = lay.tops[page] + y * lay.z;
            }
        }
        self.view = view;
        let cur = self.current_page();
        let mut outer = Vec::new();
        // The anchor of a zoom: the pointer for the wheel and the pinch, else the top middle.
        let mut anchor = (view.w / 2.0, 0.0);
        for a in acts {
            let step = view.h - 40.0;
            match a.as_str() {
                "open" | "print" | "close" | "reveal" | "save-copy" | "export-notes" => outer.push(a),
                "save" => self.save_now(),
                "notes" => self.side = Side::Notes,
                "bookmark" => self.toggle_bookmark(),
                "next-bookmark" => self.next_bookmark(),
                "lookup" => self.open_card(0),
                "translate" => self.open_card(1),
                "tint-white" => self.tint = Tint::White,
                "tint-sepia" => self.tint = Tint::Sepia,
                "tint-night" => self.tint = Tint::Night,
                "sidebar" => self.side = if self.side == Side::None { Side::Thumbs } else { Side::None },
                "thumbs" => self.side = Side::Thumbs,
                "outline" => self.side = Side::Outline,
                "bigger" => self.set_zoom(self.z * 1.25),
                "smaller" => self.set_zoom(self.z / 1.25),
                "actual" => self.set_zoom(1.0),
                "fit-width" => self.zoom = Zoom::FitWidth,
                "fit-page" => self.zoom = Zoom::FitPage,
                "next" => self.go_to((cur + 1).min(self.pages() - 1), 0.0),
                "prev" => self.go_to(cur.saturating_sub(1), 0.0),
                "first" => self.scroll.1 = 0.0,
                "last" => self.scroll.1 = f32::MAX,
                "page-down" => self.scroll.1 += step,
                "page-up" => self.scroll.1 -= step,
                "line-down" => self.scroll.1 += 40.0,
                "line-up" => self.scroll.1 -= 40.0,
                "goto" => self.page_edit = Some(String::new()),
                other => self.act(other, ui),
            }
        }
        if let Some((px, steps)) = ui.take_ctrl_scroll_in(area) {
            // A click of the wheel is a step; two fingers on the touchpad zoom smoothly.
            let k = if steps != 0.0 { -steps * 0.12 } else { -px * 0.004 };
            let z = (self.z * k.exp()).clamp(MIN_ZOOM, MAX_ZOOM);
            self.set_zoom(z);
            let p = ui.pointer();
            anchor = (p.0 - view.x, p.1 - view.y);
        }
        let pinch = ui.pinch_in(area);
        if pinch != 1.0 {
            self.set_zoom(self.z * pinch);
            let p = ui.pointer();
            anchor = (p.0 - view.x, p.1 - view.y);
        }
        let z_new = fit(self.zoom, view, cur);
        if (z_new - self.z).abs() > self.z * 1e-4 {
            let (old, new) = (self.layout(), Layout::new(&sizes, z_new));
            self.scroll = rezoom(&old, &new, self.scroll, anchor, view.w);
            self.z = z_new;
            self.zoom_at = Some(Instant::now());
        }
        // Stopped: the tiles are asked at the new size, and the ones there stay until then.
        if let Some(t) = self.zoom_at {
            if t.elapsed() >= SETTLE {
                self.zoom_at = None;
                if (self.z * s - self.sharp).abs() > 1e-4 {
                    self.before = Some(self.sharp);
                    self.sharp = self.z * s;
                    self.settled_at = Some(Instant::now());
                    self.tile_ms.clear();
                }
            } else {
                ui.wake_after(SETTLE.saturating_sub(t.elapsed()) + Duration::from_millis(2));
            }
        }

        // Scrolling.
        let lay = self.layout();
        let need_h = lay.content_w > view.w + 0.5;
        if need_h {
            view.h -= sbw;
        }
        let wheel = ui.scroll_in(area);
        if wheel != 0.0 {
            if ui.mods().shift {
                self.scroll.0 += wheel;
            } else {
                self.scroll.1 += wheel;
            }
        }
        self.scroll.0 += ui.scroll_x_in(area);
        let (max_x, max_y) = ((lay.content_w - view.w).max(0.0), (lay.total_h - view.h).max(0.0));
        self.scroll = (self.scroll.0.clamp(0.0, max_x), self.scroll.1.clamp(0.0, max_y));
        ui.vscrollbar_in(Rect::new(view.x + view.w, view.y, sbw, view.h), &mut self.scroll.1, lay.total_h, view.h, 40.0);
        if need_h {
            ui.hscrollbar(Rect::new(view.x, view.y + view.h, view.w, sbw), &mut self.scroll.0, lay.content_w, view.w, 40.0);
            ui.c.fill_rect(view.x + view.w, view.y + view.h, sbw, sbw, &solid(rgba(232, 232, 236, 255)));
        }
        self.scroll = (self.scroll.0.clamp(0.0, max_x), self.scroll.1.clamp(0.0, max_y));
        self.view = view;

        // The pages.
        ui.c.fill_rect(view.x, view.y, view.w, view.h, &solid(rgba(108, 110, 116, 255)));
        let old_clip = ui.c.clip();
        let mut clip = [(view.x * s).floor() as i32, (view.y * s).floor() as i32, ((view.x + view.w) * s).ceil() as i32, ((view.y + view.h) * s).ceil() as i32];
        if let Some(o) = old_clip {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        let settled = self.zoom_at.is_none() && (self.z * s - self.sharp).abs() <= 1e-4;
        let mut wanted: Vec<(TileKey, f32)> = Vec::new();
        let mut sharp_missing = 0;
        let first = lay.page_at(self.scroll.1);
        let mut placed: Vec<Placed> = Vec::new();
        self.stale.clear();
        for i in first..self.pages() {
            let (pw, ph) = sizes[i];
            // The corner of the page on a whole pixel: sharp tiles are copied 1:1.
            let x = ((view.x + lay.page_x(i, view.w) - self.scroll.0) * s).round() / s;
            let y = ((view.y + lay.tops[i] - self.scroll.1) * s).round() / s;
            if y > view.y + view.h {
                break;
            }
            placed.push(Placed { page: i, x, y });
            let (dw, dh) = (pw * lay.z, ph * lay.z);
            ui.c.fill_rect(x + 1.0, y + 2.0, dw, dh, &solid(rgba(0, 0, 0, 60)));
            let [pr, pg, pb] = self.tint.paper();
            true_colors(ui.c, |c| c.fill_rect(x, y, dw, dh, &solid(rgba(pr, pg, pb, 255))));
            // The whole page small, then the tiles of before the zoom, then the sharp ones.
            let base = base_scale((pw, ph));
            let mut miss = self.draw_level(ui, i, base, (x, y), view, 0, true);
            for m in &mut miss {
                m.1 = -1.0;
            }
            wanted.append(&mut miss);
            if let Some(b) = self.before {
                self.draw_level(ui, i, b, (x, y), view, 0, false);
            }
            let sharp = self.sharp;
            let visible = self.draw_level(ui, i, sharp, (x, y), view, 0, settled);
            sharp_missing += visible.len();
            if !settled || !visible.is_empty() {
                self.stale.insert(i);
            }
            if settled {
                // One row more above and below, after what is on screen.
                let mut around = self.draw_level(ui, i, sharp, (x, y), view, 1, true);
                around.retain(|a| !visible.iter().any(|v| v.0 == a.0));
                for a in &mut around {
                    a.1 += 1.0e5;
                }
                wanted.extend(visible);
                wanted.append(&mut around);
            }
        }
        ui.c.set_clip(old_clip);

        // What is in front of the pages, then the pointer on them.
        self.ask_page_data(&placed);
        self.settle_marks();
        self.overlays(ui, view, &placed);
        self.ribbons(ui, &placed);
        if !blocked {
            self.pointer(ui, view, &placed);
        }
        if side_w > 0.0 {
            let mut r = Rect::new(0.0, TOOLBAR_H, side_w, h - TOOLBAR_H - STATUS_H);
            // Thumbnails, the contents of the book or the notebook.
            ui.c.fill_rect(r.x, r.y, r.w, 30.0, &solid(rgba(222, 226, 232, 255)));
            ui.c.vline(r.x + r.w - 0.5, r.y, 30.0, rgba(150, 150, 156, 255));
            let sel = match self.side {
                Side::Outline => 1,
                Side::Notes => 2,
                _ => 0,
            };
            let sr = Rect::new(r.x + (r.w - 3.0 * SEGMENT_W) / 2.0, r.y + 4.0, 3.0 * SEGMENT_W, SEGMENT_H);
            match ui.segmented_in(sr, &[Glyph::ViewIcons, Glyph::ViewList, Glyph::Pencil], Some(sel), &[true, !self.outline.is_empty(), true]) {
                Some(0) => self.side = Side::Thumbs,
                Some(1) => self.side = Side::Outline,
                Some(_) => self.side = Side::Notes,
                None => {}
            }
            r = Rect::new(r.x, r.y + 30.0, r.w, r.h - 30.0);
            match self.side {
                Side::Outline => self.outline_panel(ui, r),
                Side::Notes => self.notebook(ui, r),
                _ => self.thumbs(ui, r, &mut wanted),
            }
        }
        self.popups(ui, view, &placed, blocked);
        if !blocked {
            self.card_ui(ui, view, &placed);
        }
        self.autosave(ui);
        self.remember(ui);

        // Everything sharp: the tiles of before the zoom can go, and the time is told.
        if settled && sharp_missing == 0 {
            self.before = None;
            if let Some(t) = self.settled_at.take() {
                if std::env::var_os("GLOVE_PROF").is_some() && !self.tile_ms.is_empty() {
                    let n = self.tile_ms.len();
                    let avg = self.tile_ms.iter().sum::<f32>() / n as f32;
                    eprintln!("glove-view: sharp {:.0} ms after the zoom stopped ({} tiles, {:.1} ms each, zoom {:.0}%)", t.elapsed().as_secs_f32() * 1000.0, n, avg, self.z * 100.0);
                }
                self.tile_ms.clear();
            }
        }
        wanted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        wanted.dedup_by(|a, b| a.0 == b.0);
        self.eng.want_tiles(wanted.into_iter().map(|w| w.0).collect());
        self.evict();
        if self.eng.pending() {
            ui.wake_after(Duration::from_millis(8));
        }

        // The status strip and the title.
        ui.c.fill_rect(0.0, h - STATUS_H, w, STATUS_H, &solid(rgba(232, 232, 236, 255)));
        ui.c.hline(0.0, h - STATUS_H, w, rgba(150, 150, 156, 255));
        if let Some((t, at)) = &self.note {
            if at.elapsed() < Duration::from_secs(7) {
                ui.fonts.draw(ui.c, t, 8.0, h - 4.0, 10.0, false, rgba(60, 60, 66, 255));
                ui.wake_after(Duration::from_millis(500));
            } else {
                self.note = None;
            }
        } else {
            let mut t = tr!("Página {} de {} · {} % lido", self.current_page() + 1, self.pages(), self.progress());
            // The marks are written by themselves: the strip says so, or nobody would know.
            if self.unsaved() {
                t = format!("{t} · {}", tr!("salvando as marcações…"));
            } else if self.wrote {
                t = format!("{t} · {}", tr!("marcações salvas no arquivo"));
            }
            ui.fonts.draw(ui.c, &t, 8.0, h - 4.0, 10.0, false, rgba(60, 60, 66, 255));
        }
        self.search_status(ui, w, h);
        let cur = self.current_page();
        let title = tr!("{} (página {} de {})", self.name, cur + 1, self.pages());
        if title != self.last_title {
            ui.set_title(&title);
            self.last_title = title;
        }
        outer
    }

    /// Something asked of the engine has not come yet.
    pub fn busy(&self) -> bool {
        self.eng.pending()
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: (f32, f32) = (595.0, 842.0);

    #[test]
    fn pages_one_under_the_other() {
        let lay = Layout::new(&[A4, A4, (842.0, 595.0)], 1.0);
        assert_eq!(lay.tops, vec![GAP, GAP + 842.0 + GAP, GAP + 2.0 * (842.0 + GAP)]);
        assert_eq!(lay.content_w, 842.0 + 2.0 * GAP);
        assert_eq!(lay.total_h, GAP + 2.0 * (842.0 + GAP) + 595.0 + GAP);
        // Centred in a wide view; the narrow pages centred under the widest in a narrow one.
        assert_eq!(lay.page_x(0, 1000.0), (1000.0 - 595.0) / 2.0);
        assert_eq!(lay.page_x(0, 300.0), (842.0 + 2.0 * GAP - 595.0) / 2.0);
        assert_eq!(lay.page_at(0.0), 0);
        assert_eq!(lay.page_at(GAP + 800.0), 0);
        assert_eq!(lay.page_at(GAP + 842.0 + GAP + 1.0), 1);
        assert_eq!(lay.page_at(1.0e9), 2);
    }

    #[test]
    fn fits() {
        let z = Layout::fit_width(&[A4], 595.0 * 2.0 + 2.0 * GAP);
        assert!((z - 2.0).abs() < 1e-5);
        let z = Layout::fit_page(&[A4], 0, 5000.0, 421.0 + 2.0 * GAP);
        assert!((z - 0.5).abs() < 1e-5);
    }

    #[test]
    fn the_point_under_the_pointer_stays_when_zooming() {
        let sizes = [A4, A4, A4];
        let (old, new) = (Layout::new(&sizes, 1.0), Layout::new(&sizes, 4.0));
        let view_w = 900.0;
        let scroll = (0.0, 1000.0);
        let anchor = (500.0, 300.0);
        // The point of the page under the anchor before.
        let i = old.page_at(scroll.1 + anchor.1);
        let pt = ((scroll.0 + anchor.0 - old.page_x(i, view_w)) / old.z, (scroll.1 + anchor.1 - old.tops[i]) / old.z);
        let s2 = rezoom(&old, &new, scroll, anchor, view_w);
        let pt2 = ((s2.0 + anchor.0 - new.page_x(i, view_w)) / new.z, (s2.1 + anchor.1 - new.tops[i]) / new.z);
        assert_eq!(i, 1);
        assert!((pt.0 - pt2.0).abs() < 1e-3 && (pt.1 - pt2.1).abs() < 1e-3, "{pt:?} {pt2:?}");
    }

    #[test]
    fn only_the_tiles_in_view() {
        // A page 2000 × 3000 pixels; the view shows x 600..1500, y 1000..1700.
        let t = tiles_for(2000, 3000, (600.0, 1000.0, 1500.0, 1700.0), 0);
        assert_eq!(t, vec![(1, 1), (2, 1), (1, 2), (2, 2), (1, 3), (2, 3)]);
        // With a row more above and below.
        assert_eq!(tiles_for(2000, 3000, (600.0, 1000.0, 1500.0, 1700.0), 1).len(), 10);
        // Nothing of the page in view; a view past the edges takes what exists.
        assert!(tiles_for(2000, 3000, (2100.0, 0.0, 2500.0, 100.0), 1).is_empty());
        assert!(tiles_for(2000, 3000, (0.0, -500.0, 100.0, -10.0), 0).is_empty());
        assert_eq!(tiles_for(600, 600, (-50.0, -50.0, 5000.0, 5000.0), 3), vec![(0, 0), (1, 0), (0, 1), (1, 1)]);
        // A page that ends exactly at a tile: no empty tile after it.
        assert_eq!(tiles_for(512, 512, (0.0, 0.0, 512.0, 512.0), 0), vec![(0, 0)]);
    }

    #[test]
    fn a_mark_only_touches_its_tiles() {
        use super::super::model::Box4;
        // Tiles of 512 px at 2 px a point: 256 points each. A mark on the second row.
        let list = vec![(1, Some(Box4::new(100.0, 300.0, 400.0, 320.0)))];
        assert!(!changed_since(&list, 0, 2.0, 0, 0));
        assert!(changed_since(&list, 0, 2.0, 0, 1));
        assert!(changed_since(&list, 0, 2.0, 1, 1));
        assert!(!changed_since(&list, 0, 2.0, 2, 1));
        // A tile drawn after the change has it; the whole page small is always touched.
        assert!(!changed_since(&list, 1, 2.0, 0, 1));
        assert!(changed_since(&list, 0, 0.6, 0, 0));
        // A change without a place touches everything.
        assert!(changed_since(&[(2, None)], 1, 2.0, 5, 5));
        assert!(!changed_since(&[], 0, 2.0, 0, 0));
    }

    #[test]
    fn the_whole_page_fits_one_tile() {
        for size in [A4, (842.0, 595.0), (100.0, 4000.0)] {
            let b = base_scale(size);
            assert!((size.0 * b).ceil() as i32 <= TILE && (size.1 * b).ceil() as i32 <= TILE);
        }
    }
}
