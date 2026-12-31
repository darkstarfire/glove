//! A área de edição do documento rico: teclado, mouse, seleção, rolagem e o
//! desenho (só o que aparece na tela). Cada parágrafo guarda a sua diagramação
//! e só é refeito quando muda.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use glove_ui::paint::draw::*;
use glove_ui::ui::Key;
use glove_ui::{Rect, Ui};
use glove_ui::paint::{tiny_skia, Pixmap};

mod pdf;
pub use pdf::export_pdf;

use crate::fontbook::FontBook;
use crate::layout::{estimate_para, hit_line, layout_para, line_of, note_label, x_of, NoteNums, ParaLayout};

/// Text to lay out at once (bytes of changed paragraphs); more than this (a big paste)
/// is laid out near the screen first and the rest a slice per frame.
const BIG_CHANGE: usize = 40_000;
/// The time given each frame to the paragraphs still estimated.
const LAYOUT_SLICE: std::time::Duration = std::time::Duration::from_millis(8);
use crate::rich::{BorderStyle, CharStyle, Doc, Frag, HeaderFooter, PageSetup, Para, ParaStyle, Pos, TableProps, VAlign, VMerge};

/// Margens do texto no modo "ajustar à janela" (pontos).
const MARGIN_X: f32 = 24.0;
const MARGIN_Y: f32 = 14.0;
/// Limites do zoom e os degraus de Aumentar/Diminuir.
pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;
/// How long after the last step of a zoom (the wheel, the pinch) the document is painted
/// sharp at the new size; until then the tiles already painted are stretched.
const ZOOM_SETTLE: std::time::Duration = std::time::Duration::from_millis(160);
/// How long the width must stand still (the window resized) before the text goes back to
/// the tiles.
const RESIZE_SETTLE: std::time::Duration = std::time::Duration::from_millis(250);
pub const ZOOM_STEPS: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
/// Modo página: espaço entre as folhas e em volta delas (pontos).
const GAP: f32 = 18.0;
/// Espaço do fio que separa as notas do texto (pontos).
const NOTE_SEP: f32 = 12.0;
/// Margem interna das células e espaço depois de uma tabela (pontos).
const CELL_PAD: f32 = 4.0;
const TABLE_AFTER: f32 = 6.0;

/// Onde uma tabela ficou: colunas (x a partir da coluna de texto) e linhas.
struct TableGeo {
    id: u32,
    bounds: Vec<f32>,
    /// (topo, altura, células: (coluna, quantas colunas)).
    rows: Vec<(f32, f32, Vec<(usize, usize)>)>,
    /// Parágrafos da tabela.
    first: usize,
    end: usize,
    /// The table's properties (cell shading and borders).
    props: TableProps,
    /// Every cell drawn, with its whole height (a vertical merge spans rows).
    boxes: Vec<CellBox>,
    /// Header rows (paragraphs `first..header_end`) drawn again this far down and this far
    /// to the side (another column), on each page or column the table goes on to.
    repeats: Vec<(f32, f32)>,
    header_end: usize,
    /// How far each row is from `col_x` to the side (its column of text).
    row_dx: Vec<f32>,
}

/// A sheet in page mode: its top, its left (document points), its paper and its section.
#[derive(Clone, Debug)]
struct Sheet {
    top: f32,
    x: f32,
    setup: PageSetup,
    sec: usize,
    /// The first sheet of its section.
    first: bool,
}

/// Columns side by side on a sheet, from `y0` down to `y1` (the longest of them): the left of
/// each and their width (document points). A sheet has one band per section on it.
#[derive(Clone, Debug)]
struct Band {
    sheet: usize,
    y0: f32,
    y1: f32,
    xs: Vec<f32>,
    w: f32,
    sep: bool,
}

/// Where a line is in the flow: its band, its column and how far it is from `col_x` to the
/// side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LineAt {
    band: u32,
    col: u8,
    dx: f32,
}

/// A floating image where it is drawn: its paragraph and character, the image, its box
/// (document points) and how the text goes around it.
#[derive(Clone, Debug)]
struct Float {
    p: usize,
    o: usize,
    img: crate::rich::Image,
    rect: (f32, f32, f32, f32),
    wrap: crate::rich::Wrap,
    dist: [f32; 4],
}

/// A note laid out: what it was laid out from (to know when to redo it), the width, its
/// paragraphs and the whole height.
struct NoteLay {
    key: String,
    w: f32,
    paras: Vec<(Para, ParaLayout)>,
    h: f32,
}

/// A cell as drawn: its row and grid column (for its properties), columns spanned, top and
/// height.
#[derive(Clone, Copy, Debug)]
struct CellBox {
    row: u16,
    col: usize,
    span: usize,
    top: f32,
    h: f32,
    /// How far its column of text is from `col_x`.
    dx: f32,
}

thread_local! {
    /// O último pedaço copiado no Editor, com os estilos (os outros apps só veem o texto).
    static CLIP: std::cell::RefCell<Option<(String, Frag)>> = const { std::cell::RefCell::new(None) };
}

pub struct DocView {
    /// The key of its scrolling layer (two views in one window, as the source and the
    /// preview of the Markdown mode, each need their own).
    pub layer: u64,
    /// Rolagem (pixels da tela) e zoom (pixels por ponto).
    pub scroll: f32,
    /// Rolagem para os lados (folha mais larga que a janela).
    pub hscroll: f32,
    /// Largura do documento (pontos): a folha com a mesa em volta, ou a área.
    doc_w: f32,
    /// Enter in a table cell goes to the row below (the Markdown preview), not a new line in it.
    pub enter_next_row: bool,
    pub zoom: f32,
    /// By paragraph id (a fast hash: looked up for every paragraph at every placement).
    cache: HashMap<u64, ParaLayout, glove_ui::paint::gpu::FxBuild>,
    /// The order of the notes of the last full layout (`ensure_once`), for the frames that
    /// only go on laying out what is still estimated.
    note_order: Vec<u32>,
    /// The last placement had text wrapped around floating images (without any now, those
    /// paragraphs are laid out again once; without any before either, nothing to look at).
    had_walls: bool,
    /// While a big document is still being laid out: when the last slice was laid out and
    /// when the lines were last placed (once a frame at most, and placed again only when
    /// something near the screen changed or now and then for the scroll bar).
    last_slice: Option<Instant>,
    last_place: Option<Instant>,
    /// What the last full layout went by, for typing in one paragraph (`retype`): the
    /// width, the views and the count of paragraphs; each paragraph's id and version; and
    /// the paragraph of the cursor with its style then.
    typed: Option<Typed>,
    /// Where the flow was when each paragraph began (sheet, height in it, the longest
    /// column): a placement of a simple document can start again from any paragraph.
    starts: Vec<(u32, f32, f32)>,
    /// A placement started again (a line more or less while typing) that goes on in the
    /// next frames, from here; what follows is still where it was before.
    place_pending: Option<Resume>,
    /// The time a placement started again may take in a frame once the screen is done, and
    /// how many times one was started again and went on in a later frame (for the tests).
    place_budget: Duration,
    resumes: (u32, u32),
    /// Every paragraph before this one is laid out for real (none estimated).
    est_from: usize,
    /// The first and the last paragraph the last slice of the layout laid out.
    laid: Option<(usize, usize)>,
    /// Modo página (folhas com margens) ou ajustado à janela.
    pub page_mode: bool,
    /// Fitted to the window: the colour behind the text (white when None; a note's paper)
    /// and the margins around it (points).
    pub paper: Option<glove_ui::paint::Color>,
    pub margin_x: f32,
    pub margin_y: f32,
    /// No scroll bar of the kit (a note: the text takes the whole width; the wheel and the
    /// caret scroll it, and a thin mark shows where it is when the text does not fit).
    pub bare_scroll: bool,
    /// Links look like links and open with a plain click (a note): blue and underlined,
    /// with the hand over them. Elsewhere they keep the look of the document and open
    /// with Ctrl+click.
    pub live_links: bool,
    /// Zoom que faz a folha caber na largura da janela.
    pub fit_width: bool,
    /// Topo de cada linha de cada parágrafo (pontos, no espaço do documento).
    lys: Vec<Vec<f32>>,
    /// A zoom fitted to the window (no pages) breaks the lines again: the paragraph under
    /// the pointer, how far down it the pointer was (0..1) and the pointer's height in the
    /// view, to put it back under the pointer once the new lines are known.
    zoom_anchor: Option<(usize, f32, f32)>,
    /// When the mouse wheel (with Ctrl) or the pinch last zoomed: until it stops, the tiles
    /// already painted are shown stretched instead of painted again at every step.
    zoom_gesture: Option<std::time::Instant>,
    /// How the tiles were last painted: zoom, scroll, sideways scroll and where the text
    /// column starts (what the stretched tiles are measured from).
    painted: Option<(f32, f32, f32, f32)>,
    /// The width of the view in the last frame, and until when the text is painted straight
    /// into the window (its width changing: the window being resized).
    last_w: f32,
    direct_until: Option<Instant>,
    /// Altura total do documento (pontos), largura da coluna de texto e onde ela começa.
    total: f32,
    width: f32,
    col_x: f32,
    /// Modo página: o papel (o da última seção), quantas folhas e cada uma.
    page: PageSetup,
    pages: usize,
    sheets: Vec<Sheet>,
    /// Bands of columns on the sheets, in the order the text runs through them.
    bands: Vec<Band>,
    /// Some band has more than one column (the tops of the lines no longer grow with the
    /// text).
    multi: bool,
    /// Where each line of each paragraph is in the flow (with `lys`).
    lat: Vec<Vec<LineAt>>,
    /// The sections (page mode), and the section of each paragraph.
    secs: Vec<crate::rich::Section>,
    para_sec: Vec<usize>,
    /// Layouts of the header and footer paragraphs (by paragraph id).
    story_lays: HashMap<u64, ParaLayout>,
    /// Floating images, where they are.
    floats: Vec<Float>,
    /// The page a field being drawn is on, counting from 1 (PAGE shows it).
    page_ctx: std::cell::Cell<usize>,
    even_odd: bool,
    /// Notas: número de cada uma, a diagramação delas e quais vão em cada folha.
    nums: NoteNums,
    note_lays: HashMap<u32, NoteLay>,
    page_notes: Vec<Vec<u32>>,
    /// Notes after the text (all of them in the window view, the endnotes in page view):
    /// note id, top and how far to the side.
    endnotes: Vec<(u32, f32, f32)>,
    header: HeaderFooter,
    footer: HeaderFooter,
    title_page: bool,
    page_num: crate::rich::PageNumber,
    base_family: String,
    /// Nome do documento e a data de hoje (campos do cabeçalho e rodapé).
    pub title: String,
    date: String,
    /// Clique duplo numa marca de nota: o editor abre a nota.
    pub edit_note: Option<u32>,
    /// Clique duplo no alto (true) ou embaixo de uma folha, na terça parte `usize` (0
    /// esquerda, 1 centro, 2 direita): o editor abre o cabeçalho, o rodapé ou o número.
    pub edit_hf: Option<(bool, usize)>,
    /// Clique duplo no sumário: o editor abre as opções dele.
    pub edit_toc: bool,
    /// Marcador ou número de cada item de lista.
    labels: Vec<Option<crate::lists::Label>>,
    /// Folha em que cada parágrafo começa (modo página).
    para_page: Vec<usize>,
    /// Posição x e largura de cada parágrafo (células de tabela são mais estreitas).
    para_x: Vec<f32>,
    para_w: Vec<f32>,
    tables: Vec<TableGeo>,
    /// Arrastando a borda entre duas colunas: (tabela, qual borda).
    col_drag: Option<(u32, usize)>,
    /// Leva o cursor para dentro da área visível no próximo quadro.
    pub reveal: bool,
    want_x: Option<f32>,
    dragging: bool,
    /// Cliques seguidos: quando, onde e quantos (duplo, triplo).
    last_click: Option<(Instant, (f32, f32), u8)>,
    /// Esperando o texto colado.
    pasting: bool,
    /// Imagens abertas: a original e a reduzida para o tamanho da tela.
    pics: std::cell::RefCell<HashMap<u64, Pic>>,
    /// Conta os desenhos de imagem (para saber qual foi usada há mais tempo).
    pic_tick: std::cell::Cell<u64>,
    /// Puxando o canto de uma imagem: onde ela está e o tamanho novo (pontos).
    img_drag: Option<(Pos, f32, f32)>,
    /// Onde o documento começa na tela (pixels, já com a rolagem para os lados).
    origin: (f32, f32),
    /// Height of the visible area (points), from the last frame.
    view_h: f32,
    /// Paragraphs still estimated (a big paste being laid out over the frames).
    pub layout_pending: bool,
    /// Never estimate (PDF export: every line must be real).
    pub exact_only: bool,
    /// The key of the last `ensure` that did its work (see there).
    ensured: Option<u64>,
    /// The page, section, headers and footers the last layout used (see `ensure_once`),
    /// with their text when a value is not equal to itself (NaN).
    page_key: Option<(PageKey, Option<String>)>,
    /// Goes up when they change (it is part of the `ensure_once` key).
    page_gen: u64,
}

/// What of the page and the section the layout used: compared with `==` on every frame,
/// without building text (the images of the headers compare by pointer).
#[derive(PartialEq)]
struct PageKey {
    page: PageSetup,
    header: HeaderFooter,
    footer: HeaderFooter,
    page_num: crate::rich::PageNumber,
    section: crate::rich::Section,
    even_odd: bool,
}

impl PageKey {
    fn of(doc: &Doc) -> Self {
        Self { page: doc.page.clone(), header: doc.header.clone(), footer: doc.footer.clone(), page_num: doc.page_num.clone(), section: doc.section.clone(), even_odd: doc.even_odd }
    }

    fn same(&self, doc: &Doc) -> bool {
        self.page == doc.page && self.header == doc.header && self.footer == doc.footer && self.page_num == doc.page_num && self.section == doc.section && self.even_odd == doc.even_odd
    }
}

/// The same values as text (only when one is NaN, which `==` never finds equal).
fn page_text(doc: &Doc) -> String {
    format!("{:?}{:?}{:?}{:?}{:?}{}", doc.page, doc.header, doc.footer, doc.page_num, doc.section, doc.even_odd)
}

/// Memória máxima das imagens abertas (bytes): passou disso, as usadas há mais tempo
/// são esquecidas (e abertas de novo dos bytes do documento se voltarem à tela).
const PICS_MAX: usize = 256 << 20;

/// Uma imagem do documento já aberta.
struct Pic {
    /// A imagem do documento (morta = apagada dele: esquecida).
    data: std::rc::Weak<crate::rich::ImageData>,
    /// A original aberta (None = ainda não aberta, ou esquecida para caber no limite).
    full: Option<std::rc::Rc<Pixmap>>,
    /// Os bytes não abriram (um quadro cinza no lugar).
    failed: bool,
    /// A última metade feita da original (para o zoom não refazer as primeiras).
    base: Option<Pixmap>,
    /// Reduzida para o último tamanho desenhado (largura e altura em pixels).
    scaled: Option<(u32, u32, Pixmap)>,
    /// Quando foi desenhada pela última vez (`pic_tick`).
    used: u64,
}

impl Pic {
    /// Deixa a cópia da tela em `wp` × `hp` (true = refez algo). Afastando o zoom, a
    /// metade guardada basta e a original nem é aberta; senão, a original (aberta de
    /// novo dos bytes se foi esquecida).
    fn fit(&mut self, data: &crate::rich::ImageData, wp: u32, hp: u32) -> bool {
        if self.failed || self.scaled.as_ref().is_some_and(|(sw, sh, _)| *sw == wp && *sh == hp) {
            return false;
        }
        if let Some(b) = self.base.take_if(|b| b.width() >= wp && b.height() >= hp) {
            // Começar da metade é o mesmo que passar por ela vindo da original.
            let (scaled, base) = scale_pixmap(&b, None, wp, hp).map_or((None, None), |(p, nb)| (Some((wp, hp, p)), nb));
            self.scaled = scaled;
            self.base = Some(base.unwrap_or(b));
            return true;
        }
        if self.full.is_none() {
            self.full = glove_ui::image::decode_bytes(&data.bytes).ok().map(std::rc::Rc::new);
            self.failed = self.full.is_none();
        }
        if let Some(full) = self.full.clone() {
            let (scaled, base) = scale_pixmap(&full, self.base.take(), wp, hp).map_or((None, None), |(p, b)| (Some((wp, hp, p)), b));
            self.scaled = scaled;
            self.base = base;
        }
        true
    }

    fn bytes(&self) -> usize {
        self.full.as_ref().map_or(0, |p| p.data().len()) + self.base.as_ref().map_or(0, |p| p.data().len()) + self.scaled.as_ref().map_or(0, |s| s.2.data().len())
    }
}

/// Esquece as imagens apagadas do documento e, passado o limite, as usadas há mais
/// tempo (menos a `keep`): primeiro só a original (a metade e a cópia da tela ficam,
/// e o zoom para menos continua sem abrir nada), depois a imagem inteira.
fn trim_pics(pics: &mut HashMap<u64, Pic>, keep: u64) {
    pics.retain(|_, p| p.data.strong_count() > 0);
    let mut total: usize = pics.values().map(Pic::bytes).sum();
    while total > PICS_MAX {
        let Some(id) = pics.iter().filter(|(k, p)| **k != keep && p.full.is_some()).min_by_key(|(_, p)| p.used).map(|(k, _)| *k) else { break };
        let p = pics.get_mut(&id).unwrap();
        let before = p.bytes();
        p.full = None;
        total -= before - p.bytes();
    }
    while total > PICS_MAX {
        let Some(id) = pics.iter().filter(|(k, _)| **k != keep).min_by_key(|(_, p)| p.used).map(|(k, _)| *k) else { break };
        total -= pics.remove(&id).map_or(0, |p| p.bytes());
    }
}

/// Reduz a imagem para `w` × `h` pixels (pela metade várias vezes e depois o
/// resto, para não serrilhar uma foto grande). `base`: uma metade já feita da mesma
/// original, para começar dela; só serve se o caminho a partir da original também
/// passasse por ela (o resultado é o mesmo). Devolve a reduzida e a última metade feita.
fn scale_pixmap(src: &Pixmap, base: Option<Pixmap>, w: u32, h: u32) -> Option<(Pixmap, Option<Pixmap>)> {
    let mut cur: Option<Pixmap> = base.filter(|b| b.width() >= w && b.height() >= h);
    loop {
        let s = cur.as_ref().unwrap_or(src);
        let half = s.width() / 2 >= w && s.height() / 2 >= h;
        let (tw, th) = if half { (s.width() / 2, s.height() / 2) } else { (w, h) };
        let mut out = Pixmap::new(tw.max(1), th.max(1))?;
        let t = tiny_skia::Transform::from_scale(tw.max(1) as f32 / s.width() as f32, th.max(1) as f32 / s.height() as f32);
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        out.draw_pixmap(0, 0, s.as_ref(), &paint, t, None);
        if !half {
            return Some((out, cur));
        }
        cur = Some(out);
    }
}

impl Default for DocView {
    fn default() -> Self {
        Self::new()
    }
}

/// Uma posição na tela: x, topo da linha e altura do texto (pontos).
/// A table as it is on the screen (pixels of the window): its paragraphs, the x of the borders
/// of its columns, and the top and bottom of each row.
pub struct TableScreen {
    pub first: usize,
    pub end: usize,
    pub xs: Vec<f32>,
    pub rows: Vec<(f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Caret {
    pub x: f32,
    pub y: f32,
    pub h: f32,
}

impl DocView {
    pub fn new() -> Self {
        Self { layer: 0xd0c, enter_next_row: false, scroll: 0.0, hscroll: 0.0, doc_w: 0.0, zoom: 1.0, cache: HashMap::default(), page_mode: false, paper: None, margin_x: MARGIN_X, margin_y: MARGIN_Y, bare_scroll: false, live_links: false, fit_width: false, lys: Vec::new(), zoom_anchor: None, zoom_gesture: None, painted: None, last_w: 0.0, direct_until: None, total: 0.0, width: 0.0, col_x: MARGIN_X, page: PageSetup::default(), pages: 1, sheets: Vec::new(), bands: Vec::new(), multi: false, lat: Vec::new(), secs: Vec::new(), para_sec: Vec::new(), story_lays: HashMap::new(), floats: Vec::new(), page_ctx: std::cell::Cell::new(1), even_odd: false, nums: NoteNums::new(), note_lays: HashMap::new(), page_notes: Vec::new(), endnotes: Vec::new(), header: HeaderFooter::default(), footer: HeaderFooter::default(), title_page: false, page_num: Default::default(), base_family: String::new(), title: String::new(), date: today(), edit_note: None, edit_hf: None, edit_toc: false, labels: Vec::new(), para_page: Vec::new(), para_x: Vec::new(), para_w: Vec::new(), tables: Vec::new(), col_drag: None, reveal: false, want_x: None, dragging: false, last_click: None, pasting: false, pics: Default::default(), pic_tick: Default::default(), img_drag: None, origin: (0.0, 0.0), view_h: 800.0, layout_pending: false, exact_only: false, ensured: None, page_key: None, page_gen: 0, note_order: Vec::new(), had_walls: false, last_slice: None, last_place: None, typed: None, starts: Vec::new(), place_pending: None, place_budget: Duration::from_millis(3), resumes: (0, 0), est_from: 0, laid: None }
    }

    fn lay<'a>(&'a self, p: &Para) -> &'a ParaLayout {
        &self.cache[&p.id]
    }

    /// Topo de cada folha (pontos); past the last, where the next would be.
    fn page_top(&self, k: usize) -> f32 {
        match self.sheets.get(k) {
            Some(s) => s.top,
            None => self.sheets.last().map_or(GAP, |s| s.top + s.setup.height + GAP),
        }
    }

    /// The sheet at a height of the document (page mode).
    fn sheet_at(&self, y: f32) -> usize {
        self.sheets.partition_point(|s| s.top <= y).saturating_sub(1)
    }

    /// How far a line is from `col_x` to the side.
    fn dx(&self, p: usize, li: usize) -> f32 {
        self.lat.get(p).and_then(|v| v.get(li)).map_or(0.0, |a| a.dx)
    }

    /// Diagrama o que mudou e põe cada linha no lugar (numa coluna ou em folhas).
    /// `area_w` = largura da área em pontos.
    fn ensure(&mut self, doc: &Doc, fb: &FontBook, area_w: f32) {
        let (before, key) = (self.nums.clone(), self.ensured);
        self.ensure_once(doc, fb, area_w);
        // Footnotes numbered per page: the pages are known only after laying out; once more
        // with them when anything was laid out.
        if doc.notes_per_page && self.page_mode && (self.nums != before || self.ensured != key) {
            self.ensured = None;
            self.ensure_once(doc, fb, area_w);
        }
    }

    fn ensure_once(&mut self, doc: &Doc, fb: &FontBook, area_w: f32) {
        // Nothing it depends on changed (the document, the width, the page view): the
        // lines are where they were. Going over the whole document on every frame (all the
        // paragraphs, lists, tables and the place of every line) took most of a frame.
        // The page, section, headers and footers change without `doc.version` too: compared
        // with what the last layout used (formatting them as text on every frame wrote out
        // every byte of a header's image).
        let same = match &self.page_key {
            Some((_, Some(t))) => *t == page_text(doc),
            Some((k, None)) => k.same(doc),
            None => false,
        };
        if !same {
            let k = PageKey::of(doc);
            #[allow(clippy::eq_op)]
            let t = (k != k).then(|| page_text(doc));
            self.page_key = Some((k, t));
            self.page_gen += 1;
        }
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (doc.version, area_w.to_bits(), self.page_mode, self.exact_only, doc.paras.len(), doc.title_page, self.page_gen).hash(&mut h);
            h.finish()
        };
        if self.ensured != Some(key) && self.retype(doc, fb, area_w) {
            self.ensured = Some(key);
            return;
        }
        if self.ensured == Some(key) {
            if !self.layout_pending {
                // The rest of a placement started again: a slice more.
                if let Some(r) = self.place_pending {
                    let order = std::mem::take(&mut self.note_order);
                    self.place_from(doc, area_w, &order, r, None);
                    self.note_order = order;
                }
                return;
            }
            // Nothing changed but the layout is not finished (a big document opened or
            // pasted): the next slice only, then the lines placed again — not all the
            // preparation and a placement before it (each over the whole document, every
            // frame until the layout ends).
            // Once a frame (the noting and the painting passes both come here).
            if self.last_slice.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(8)) && !self.exact_only {
                return;
            }
            self.last_slice = Some(Instant::now());
            let order = std::mem::take(&mut self.note_order);
            let slice = if self.exact_only { None } else { Some(LAYOUT_SLICE) };
            let (changed, near) = self.finish_layout_near(doc, fb, slice);
            // A simple document: placed again only from the first paragraph laid out (until
            // the screen is done; the rest in the next frames), every slice.
            if let (true, Some((lo, hi))) = (changed && self.simple_flow(), self.laid_range()) {
                let r = match self.place_pending {
                    Some(pp) if pp.at <= lo => Some(pp),
                    _ => self.starts.get(lo).filter(|s| s.0 != u32::MAX).map(|&(k, y, band_max)| Resume { at: lo, k, y, band_max }),
                };
                if let Some(r) = r {
                    self.place_from(doc, area_w, &order, r, Some(hi));
                    self.note_order = order;
                    // Counted from the end of the slice: the other pass of the same frame
                    // does not take another one.
                    self.last_slice = Some(Instant::now());
                    return;
                }
            }
            if !changed {
                if let Some(r) = self.place_pending {
                    self.place_from(doc, area_w, &order, r, None);
                    self.note_order = order;
                    self.last_slice = Some(Instant::now());
                    return;
                }
            }
            // Far from the screen: what moves is below it; placed again now and then (the
            // scroll bar follows), and when the layout ends.
            let due = self.last_place.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(250));
            if changed && (near || due || !self.layout_pending || self.exact_only) {
                self.last_place = Some(Instant::now());
                self.place(doc, area_w, &order);
                for _ in 0..3 {
                    self.place_floats(doc);
                    if !self.wrap_around_floats(doc, fb) {
                        break;
                    }
                    self.place(doc, area_w, &order);
                }
            }
            self.note_order = order;
            self.last_slice = Some(Instant::now());
            return;
        }
        self.ensured = Some(key);
        self.page = doc.page.clone();
        self.header = doc.header.clone();
        self.footer = doc.footer.clone();
        self.title_page = doc.title_page;
        self.page_num = doc.page_num.clone();
        self.base_family = doc.paras[0].runs[0].style.family.clone();
        self.even_odd = doc.even_odd;
        // Sections: each with its paper and columns (in the window view, one column the
        // width of the window).
        self.secs = if self.page_mode { doc.sections() } else { vec![crate::rich::Section { page: doc.page.clone(), ..Default::default() }] };
        let n = doc.paras.len();
        self.para_sec = Vec::with_capacity(n);
        let mut s = 0;
        for p in &doc.paras {
            self.para_sec.push(s.min(self.secs.len() - 1));
            if p.style.section_end.is_some() && self.page_mode {
                s += 1;
            }
        }
        let page_mode = self.page_mode;
        let margin_x = self.margin_x;
        let col_w = |sec: &crate::rich::Section| {
            if !page_mode {
                return (area_w - 2.0 * margin_x).max(60.0);
            }
            let pg = &sec.page;
            let c = sec.columns.count.max(1) as f32;
            ((pg.width - pg.margin_left - pg.margin_right - (c - 1.0) * sec.columns.gap) / c).max(60.0)
        };
        let text_w = |sec: &crate::rich::Section| if page_mode { (sec.page.width - sec.page.margin_left - sec.page.margin_right).max(60.0) } else { (area_w - 2.0 * margin_x).max(60.0) };
        let widths: Vec<f32> = self.secs.iter().map(col_w).collect();
        let width = widths[0];
        self.width = width;
        // Notes go across the text of the last section.
        let note_w = text_w(self.secs.last().unwrap());
        // Números das notas (as de rodapé e as de fim, cada uma na sua conta): mudou a
        // ordem, as marcas mudam de largura.
        let order = doc.note_order();
        let is_end = |id: &u32| doc.notes.iter().any(|n| n.id == *id && n.endnote);
        let (mut fno, mut eno) = (0, 0);
        // Numbered again on each page: by the pages of the layout before (`renumber` lays
        // out once more when they change).
        let per_page = doc.notes_per_page && self.page_mode;
        let note_page = |id: &u32| doc.paras.iter().position(|p| p.runs.iter().any(|r| r.style.note == Some(*id))).and_then(|k| self.para_page.get(k).copied());
        let mut last_page = None;
        let nums: NoteNums = order
            .iter()
            .map(|id| {
                if per_page && !is_end(id) {
                    let pg = note_page(id);
                    if pg != last_page {
                        fno = 0;
                        last_page = pg;
                    }
                }
                let c = if is_end(id) { &mut eno } else { &mut fno };
                *c += 1;
                (*id, *c)
            })
            .collect();
        if nums != self.nums {
            self.nums = nums;
            self.cache.retain(|_, l| l.ver == 0);
        }
        // Tabelas: cada célula com a sua largura (as colunas pelas frações da tabela).
        self.para_x = vec![0.0; n];
        self.para_w = self.para_sec.iter().map(|&s| widths[s]).collect();
        self.tables.clear();
        let mut i = 0;
        while i < n {
            let Some(c0) = doc.paras[i].style.cell else {
                i += 1;
                continue;
            };
            let end = (i..n).find(|&k| doc.paras[k].style.cell.is_none_or(|c| c.table != c0.table)).unwrap_or(n);
            let cols = doc.paras[i..end].iter().filter_map(|p| p.style.cell.map(|c| (c.col + c.span.max(1)) as usize)).max().unwrap_or(1);
            let props = doc.tables.get(&c0.table).cloned().unwrap_or_default();
            let fr = props.fractions(cols);
            let col_w = widths[self.para_sec[i]];
            // A table narrower than the column: its own width, placed as it says.
            let width = props.width.map_or(col_w, |w| w.min(col_w));
            let start = match props.align {
                crate::rich::Align::Center => (col_w - width) / 2.0,
                crate::rich::Align::Right => col_w - width,
                _ => props.indent,
            };
            let mut bounds = vec![start];
            for f in &fr {
                let last = *bounds.last().unwrap();
                bounds.push(last + f * width);
            }
            for k in i..end {
                let c = doc.paras[k].style.cell.unwrap();
                let x0 = bounds[(c.col as usize).min(cols)];
                let x1 = bounds[((c.col + c.span.max(1)) as usize).min(cols)];
                let (ml, mr) = props.cell(c.row, c.col).and_then(|p| p.margins).map_or((CELL_PAD, CELL_PAD), |m| (m[3], m[1]));
                self.para_x[k] = x0 + ml;
                self.para_w[k] = (x1 - x0 - ml - mr).max(12.0);
            }
            self.tables.push(TableGeo { id: c0.table, bounds, rows: Vec::new(), first: i, end, props, boxes: Vec::new(), repeats: Vec::new(), header_end: i, row_dx: Vec::new() });
            i = end;
        }
        // Marcadores e números das listas (before the layout: a label wider than the hanging
        // indent pushes the first line to the next tab stop).
        self.labels = crate::lists::labels(doc);
        let leads: Vec<f32> = (0..n).map(|k| self.label_lead(doc, k, fb)).collect();
        let stale: Vec<usize> = (0..n)
            .filter(|&k| {
                let p = &doc.paras[k];
                !self.cache.get(&p.id).is_some_and(|l| l.ver == p.ver && (l.width - self.para_w[k]).abs() < 0.01 && (l.lead - leads[k]).abs() < 0.01)
            })
            .collect();
        // A big change (pasting a long text): estimated first, laid out for real below
        // (near the screen now, the rest over the next frames).
        let estimate = !self.exact_only && stale.iter().map(|&k| doc.paras[k].text.len()).sum::<usize>() > BIG_CHANGE;
        if estimate {
            if let Some(&k) = stale.first() {
                self.est_from = self.est_from.min(k);
            }
        }
        for k in stale {
            let p = &doc.paras[k];
            let w = self.para_w[k];
            let l = if estimate { estimate_para(p, w, fb) } else { crate::layout::layout_para_lead(p, w, fb, &self.nums, &[], leads[k]) };
            self.cache.insert(p.id, l);
        }
        // O texto das notas, diagramado em letra menor (a note read from a file keeps its
        // own paragraphs, the number before the first).
        let note_style = std::rc::Rc::new(CharStyle { size: 9.0, family: self.base_family.clone(), ..CharStyle::default() });
        for id in &order {
            let num = self.nums.get(id).copied().unwrap_or(0);
            let note = doc.notes.iter().find(|n| n.id == *id);
            let story = note.and_then(|n| n.story.clone());
            let key = match &story {
                Some(st) => format!("{num}#{:p}", std::rc::Rc::as_ptr(st)),
                None => format!("{num}. {}", note.map_or("", |n| n.text.as_str())),
            };
            let fresh = self.note_lays.get(id).is_some_and(|l| l.key == key && (l.w - note_w).abs() < 0.01);
            if fresh {
                continue;
            }
            let paras: Vec<Para> = match &story {
                Some(st) if !st.paras.is_empty() => {
                    let mut ps = st.paras.clone();
                    let first = &mut ps[0];
                    let mark = format!("{num} ");
                    let st0 = first.runs[0].style.clone();
                    first.runs.insert(0, crate::rich::Run { len: mark.len(), style: std::rc::Rc::new(CharStyle { note: None, script: 1, ..(*st0).clone() }) });
                    first.text.insert_str(0, &mark);
                    ps
                }
                _ => vec![Para::new(&key, note_style.clone(), ParaStyle { space_after: 2.0, ..ParaStyle::default() })],
            };
            let paras: Vec<(Para, ParaLayout)> = paras.into_iter().map(|p| {
                let l = layout_para(&p, note_w, fb, &NoteNums::new());
                (p, l)
            }).collect();
            let h = paras.iter().map(|(_, l)| l.h).sum();
            self.note_lays.insert(*id, NoteLay { key, w: note_w, paras, h });
        }
        self.note_lays.retain(|id, _| order.contains(id));
        // Headers and footers read from a file: their paragraphs at the width of the text.
        let mut keep = std::collections::HashSet::new();
        for sec in &self.secs {
            let w = text_w(sec);
            for hf in [&sec.header, &sec.footer] {
                for st in [&hf.default, &hf.first, &hf.even].into_iter().flatten() {
                    for p in &st.paras {
                        keep.insert(p.id);
                        if !self.story_lays.get(&p.id).is_some_and(|l| l.ver == p.ver && (l.width - w).abs() < 0.01) {
                            self.story_lays.insert(p.id, layout_para(p, w, fb, &self.nums));
                        }
                    }
                }
            }
        }
        self.story_lays.retain(|id, _| keep.contains(id));
        self.place(doc, area_w, &order);
        // A big paste: the paragraphs near the screen and the cursor are laid out now,
        // the rest a slice per frame (the estimates are placed meanwhile).
        let slice = if self.exact_only { None } else { Some(LAYOUT_SLICE) };
        if self.finish_layout(doc, fb, slice) {
            self.place(doc, area_w, &order);
        }
        // Floating images: placed, then the lines beside them laid out again around them,
        // and placed again (a few rounds: moving the text moves what is anchored to it).
        for _ in 0..3 {
            self.place_floats(doc);
            if !self.wrap_around_floats(doc, fb) {
                break;
            }
            self.place(doc, area_w, &order);
        }
        self.note_order = order;
        self.typed = Some(Typed::of(self, doc, area_w));
        // Esquece os parágrafos que não existem mais (de vez em quando).
        if self.cache.len() > doc.paras.len() * 2 + 64 {
            let ids: std::collections::HashSet<u64> = doc.paras.iter().map(|p| p.id).collect();
            self.cache.retain(|k, _| ids.contains(k));
        }
        // As imagens apagadas do documento (nada mais aponta para elas).
        self.pics.get_mut().retain(|_, p| p.data.strong_count() > 0);
    }

    /// Typing in one paragraph: only that one laid out again. When its lines keep their
    /// heights nothing else moves, and the placement of the whole document (most of a
    /// keystroke in a book: 75 ms for 3.6 million words) is skipped. `false`: anything
    /// else changed (another paragraph, its style, notes, floating images, tables, the
    /// paragraph count or the width), laid out as usual.
    fn retype(&mut self, doc: &Doc, fb: &FontBook, area_w: f32) -> bool {
        let Some(t) = &self.typed else { return false };
        if !self.floats.is_empty() || self.had_walls || t.n != doc.paras.len() || t.w != area_w.to_bits() || t.page_mode != self.page_mode || t.exact_only != self.exact_only || t.page_gen != self.page_gen {
            return false;
        }
        let Some((cid, cstyle)) = t.cursor.clone() else { return false };
        let mut changed = None;
        for (k, (p, &(id, ver))) in doc.paras.iter().zip(&t.vers).enumerate() {
            if p.id != id {
                return false;
            }
            if p.ver != ver {
                if changed.is_some() || id != cid {
                    return false;
                }
                changed = Some(k);
            }
        }
        let Some(k) = changed else { return false };
        let p = &doc.paras[k];
        if p.style != cstyle || p.style.cell.is_some() || p.runs.iter().any(|r| r.style.note.is_some()) {
            return false;
        }
        let Some(old) = self.cache.get(&p.id) else { return false };
        if old.estimated || !old.excl.is_empty() || old.lines.iter().any(|ln| ln.segs.iter().any(|s| s.style.note.is_some())) {
            return false;
        }
        let lead = self.label_lead(doc, k, fb);
        let new = crate::layout::layout_para_lead(p, self.para_w[k], fb, &self.nums, &[], lead);
        let same = new.h == old.h && new.lines.len() == old.lines.len() && new.lines.iter().zip(&old.lines).all(|(a, b)| a.y == b.y && a.h == b.h && a.text_h == b.text_h && a.base == b.base);
        self.cache.insert(p.id, new);
        if !same {
            // A line more or less: in a simple document, placed again from it (from the first
            // of the paragraphs kept with it, or from where a placement still going on is).
            if !self.simple_flow() {
                return false;
            }
            let mut start = k;
            while start > 0 && doc.paras[start - 1].style.keep_next {
                start -= 1;
            }
            let r = match self.place_pending {
                Some(pp) if pp.at <= start => pp,
                _ => match self.starts.get(start) {
                    Some(&(sk, y, band_max)) if sk != u32::MAX => Resume { at: start, k: sk, y, band_max },
                    _ => return false,
                },
            };
            let order = std::mem::take(&mut self.note_order);
            self.place_from(doc, area_w, &order, r, Some(k));
            self.note_order = order;
        }
        if let Some(t) = &mut self.typed {
            t.vers[k].1 = p.ver;
        }
        true
    }

    /// Where each floating image goes, from its anchor and the place of its paragraph.
    fn place_floats(&mut self, doc: &Doc) {
        use crate::rich::{AnchorX, AnchorY};
        self.floats.clear();
        for (pi, p) in doc.paras.iter().enumerate() {
            if !p.runs.iter().any(|r| r.style.image.as_ref().is_some_and(|i| i.anchor.is_some())) {
                continue;
            }
            let Some(l) = self.cache.get(&p.id) else { continue };
            if self.lys.get(pi).is_none_or(|v| v.is_empty()) {
                continue;
            }
            for (a, _, st) in p.spans() {
                let Some(img) = st.image.as_ref().filter(|i| i.anchor.is_some()) else { continue };
                let an = img.anchor.as_ref().unwrap();
                let li = line_of(l, a);
                let para_top = self.lys[pi][0] - l.lines[0].y;
                let col_left = self.col_x + self.dx(pi, li) + self.para_x[pi];
                let sheet = self.lat[pi].get(li).and_then(|at| self.bands.get(at.band as usize)).and_then(|b| self.sheets.get(b.sheet));
                let (x, y) = match sheet {
                    Some(sh) if self.page_mode => (
                        match an.from_x {
                            AnchorX::Page => sh.x + an.x,
                            AnchorX::Margin => sh.x + sh.setup.margin_left + an.x,
                            AnchorX::Column => col_left + an.x,
                        },
                        match an.from_y {
                            AnchorY::Page => sh.top + an.y,
                            AnchorY::Margin => sh.top + sh.setup.margin_top + an.y,
                            AnchorY::Paragraph => para_top + an.y,
                        },
                    ),
                    _ => (col_left + an.x.max(0.0), para_top + an.y.max(0.0)),
                };
                self.floats.push(Float { p: pi, o: a, img: img.clone(), rect: (x, y, img.w, img.h), wrap: an.wrap, dist: an.dist });
            }
        }
    }

    /// Lays out again the paragraphs a floating image takes room from (and those it no
    /// longer does). True if any changed.
    fn wrap_around_floats(&mut self, doc: &Doc, fb: &FontBook) -> bool {
        use crate::rich::Wrap;
        let walls: Vec<(f32, f32, f32, f32, bool)> = self
            .floats
            .iter()
            .filter(|f| matches!(f.wrap, Wrap::Square | Wrap::TopBottom))
            .map(|f| {
                let (x, y, w, h) = f.rect;
                (x - f.dist[3], y - f.dist[0], x + w + f.dist[1], y + h + f.dist[2], f.wrap == Wrap::TopBottom)
            })
            .collect();
        // No text around images now nor in the last placement: nothing to look at (each
        // paragraph looked up every frame).
        let had = std::mem::replace(&mut self.had_walls, !walls.is_empty());
        if walls.is_empty() && !had {
            return false;
        }
        let mut changed = false;
        for (pi, p) in doc.paras.iter().enumerate() {
            let Some(l) = self.cache.get(&p.id) else { continue };
            if l.estimated || p.style.cell.is_some() || self.lys.get(pi).is_none_or(|v| v.is_empty()) {
                continue;
            }
            if walls.is_empty() && l.excl.is_empty() {
                continue;
            }
            let top = self.lys[pi][0] - l.lines[0].y;
            let left = self.col_x + self.dx(pi, 0) + self.para_x[pi];
            let w = self.para_w[pi];
            // The height it would have without the objects, so that a paragraph pushed down
            // by one still sees it.
            let bottom = top + l.h.max(l.lines.last().map_or(0.0, |ln| ln.y + ln.h));
            let excl: Vec<crate::layout::Excl> = walls
                .iter()
                .filter(|(x0, y0, x1, y1, _)| *y0 < bottom && *y1 > top && *x1 > left && *x0 < left + w)
                .map(|&(x0, y0, x1, y1, full)| crate::layout::Excl { y0: y0 - top, y1: y1 - top, x0: x0 - left, x1: x1 - left, full })
                .collect();
            let same = excl.len() == l.excl.len() && excl.iter().zip(&l.excl).all(|(a, b)| (a.y0 - b.y0).abs() < 0.5 && (a.y1 - b.y1).abs() < 0.5 && (a.x0 - b.x0).abs() < 0.5 && (a.x1 - b.x1).abs() < 0.5 && a.full == b.full);
            if same {
                continue;
            }
            let lay = crate::layout::layout_para_lead(p, w, fb, &self.nums, &excl, l.lead);
            self.cache.insert(p.id, lay);
            changed = true;
        }
        changed
    }

    /// Lays out for real the paragraphs that are only estimated: always those near the
    /// screen and around the cursor; the others while `budget` lasts (None = all).
    /// True if something changed (the lines must be placed again).
    fn finish_layout(&mut self, doc: &Doc, fb: &FontBook, budget: Option<std::time::Duration>) -> bool {
        self.finish_layout_near(doc, fb, budget).0
    }

    /// The paragraphs `finish_layout_near` laid out: the first and the last.
    fn laid_range(&self) -> Option<(usize, usize)> {
        self.laid
    }

    /// `finish_layout`, and whether one of the paragraphs near the screen or the cursor was
    /// laid out (what shows moved).
    fn finish_layout_near(&mut self, doc: &Doc, fb: &FontBook, budget: Option<std::time::Duration>) -> (bool, bool) {
        let n = doc.paras.len();
        self.laid = None;
        let est = |v: &Self, k: usize| v.cache.get(&doc.paras[k].id).is_some_and(|l| l.estimated);
        // From the first still estimated (those before it were laid out already; looked
        // for from where the last slice stopped, not from the top every frame).
        let Some(from) = (self.est_from.min(n)..n).find(|&k| est(self, k)) else {
            self.est_from = n;
            self.layout_pending = false;
            return (false, false);
        };
        self.est_from = from;
        let t0 = Instant::now();
        let view_top = self.scroll / self.zoom.max(0.01);
        let vh = self.view_h.max(200.0);
        // Near the screen (by the current placement: the lines go down the document, so
        // found by halving)...
        let (a, b) = (view_top - vh, view_top + 2.0 * vh);
        let lo = partition(self.lys.len().min(n), |k| self.lys[k].first().is_some_and(|&y| y < a));
        let hi = partition(self.lys.len().min(n), |k| self.lys[k].first().is_some_and(|&y| y <= b));
        let mut must: Vec<usize> = (lo..hi.max(lo)).collect();
        // ...and a screen and a half around the cursor and the anchor (the view follows
        // the cursor after the paste).
        for c in [doc.cursor.p, doc.anchor.p] {
            let c = c.min(n.saturating_sub(1));
            let mut h = 0.0;
            for k in (0..=c).rev() {
                must.push(k);
                h += self.cache.get(&doc.paras[k].id).map_or(0.0, |l| l.h);
                if h > 1.5 * vh {
                    break;
                }
            }
            let mut h = 0.0;
            for k in c..n {
                must.push(k);
                h += self.cache.get(&doc.paras[k].id).map_or(0.0, |l| l.h);
                if h > 1.5 * vh {
                    break;
                }
            }
        }
        must.sort_unstable();
        must.dedup();
        let lay = |v: &mut Self, k: usize| {
            if est(v, k) {
                let p = &doc.paras[k];
                let lead = v.label_lead(doc, k, fb);
                let l = crate::layout::layout_para_lead(p, v.para_w[k], fb, &v.nums, &[], lead);
                v.cache.insert(p.id, l);
                return true;
            }
            false
        };
        let mut changed = false;
        let mut range: Option<(usize, usize)> = None;
        let note = |range: &mut Option<(usize, usize)>, k: usize| *range = Some(range.map_or((k, k), |(a, b)| (a.min(k), b.max(k))));
        for &k in &must {
            if lay(self, k) {
                changed = true;
                note(&mut range, k);
            }
        }
        let near = changed;
        let mut stop = n;
        for k in from..n {
            if budget.is_some_and(|b| t0.elapsed() >= b) {
                stop = k;
                break;
            }
            if lay(self, k) {
                changed = true;
                note(&mut range, k);
            }
        }
        // Before `stop`, all laid out; past it, the first still estimated.
        self.est_from = stop;
        self.layout_pending = (stop..n).any(|k| est(self, k));
        self.laid = range;
        (changed, near)
    }

    /// Puts every line in its place (in a column or on pages), from the layouts in the
    /// cache (exact or estimated).
    fn place(&mut self, doc: &Doc, area_w: f32, order: &[u32]) {
        self.place_pending = None;
        // Columns before a continuous section are balanced: placed once to know how much
        // they hold, then again with the height each column gets.
        let caps = self.place_pass(doc, area_w, order, &HashMap::new(), None);
        if !caps.is_empty() {
            self.place_pass(doc, area_w, order, &caps, None);
        }
    }

    /// A simple document (one section of one column, no tables, notes or floating
    /// images): its placement can start again from any paragraph (`starts`).
    fn simple_flow(&self) -> bool {
        self.secs.len() == 1
            && (!self.page_mode || self.secs[0].columns.count <= 1)
            && self.tables.is_empty()
            && self.note_order.is_empty()
            && self.floats.is_empty()
            && !self.had_walls
            && self.endnotes.is_empty()
            && self.starts.len() == self.lys.len()
            && if self.page_mode { self.bands.len() == self.sheets.len() && !self.sheets.is_empty() } else { self.bands.len() == 1 }
    }

    /// Places again from paragraph `r.at` (a simple document whose paragraphs from there
    /// changed): until the flow is again where it was at the start of a paragraph after
    /// `changed_end` (the rest is where it was; in the window view, the rest just moves by
    /// as much), or until the time is up once the screen is done (the rest goes on in the
    /// next frames, `place_pending`).
    fn place_from(&mut self, doc: &Doc, area_w: f32, order: &[u32], r: Resume, changed_end: Option<usize>) {
        // A placement still going on further down: if this one meets the last one before
        // reaching it, that one still has to go on from there.
        let before = self.place_pending.take();
        if changed_end.is_some() {
            self.resumes.0 += 1;
        } else {
            self.resumes.1 += 1;
        }
        let end = changed_end.unwrap_or(r.at);
        self.place_pass(doc, area_w, order, &HashMap::new(), Some((r, end, before)));
    }

    /// One placement; `caps` limits the height of the columns of some bands. Gives the
    /// bands that want balancing and their height.
    /// `resume`: started again (see `place_from`), with the last paragraph that changed.
    fn place_pass(&mut self, doc: &Doc, area_w: f32, order: &[u32], caps: &HashMap<u32, f32>, resume: Option<(Resume, usize, Option<Resume>)>) -> HashMap<u32, f32> {
        let n = doc.paras.len();
        let note_h = |id: &u32, lays: &HashMap<u32, NoteLay>| lays.get(id).map_or(0.0, |l| l.h);
        let is_end = |id: &u32| doc.notes.iter().any(|n| n.id == *id && n.endnote);
        if resume.is_none() {
            self.para_page.clear();
            // The lines of each paragraph go again into the vectors of the last placement
            // (no two new ones for each paragraph each time).
            self.lys.truncate(n);
            self.lat.truncate(n);
            self.lys.iter_mut().for_each(Vec::clear);
            self.lat.iter_mut().for_each(Vec::clear);
            self.starts.clear();
        }
        self.para_page.resize(n, 0);
        self.lys.resize_with(n, Vec::new);
        self.lat.resize_with(n, Vec::new);
        self.starts.resize(n, (u32::MAX, 0.0, 0.0));
        let paged = self.page_mode;
        // Folhas centralizadas; o texto corre de uma para a outra pelas linhas.
        let secs = std::mem::take(&mut self.secs);
        self.col_x = if paged { ((area_w - secs[0].page.width) / 2.0).max(GAP) + secs[0].page.margin_left } else { self.margin_x };
        let mut f = Flow::new(paged, &secs, area_w, self.col_x, caps, (self.margin_x, self.margin_y));
        let mut want = HashMap::new();
        let mut placed: Vec<u32> = Vec::new();
        let mut ti = 0usize;
        let mut i = 0usize;
        // Started again: the flow as it was at that paragraph, the sheets and bands before it
        // as they were. The last placement is kept to be joined back.
        let (old_sheets, old_bands, old_total) = (std::mem::take(&mut self.sheets), std::mem::take(&mut self.bands), self.total);
        let mut shifted: Option<f32> = None;
        let deadline = Instant::now() + self.place_budget;
        // The screen (document points), to be done in this frame.
        let screen_end = (self.scroll + self.view_h) / self.zoom.max(0.01) + 200.0;
        if let Some((r, _, _)) = resume {
            let k = r.k as usize;
            if paged {
                f.sheets = old_sheets[..=k].to_vec();
                f.bands = old_bands[..=k].to_vec();
                f.page_notes = vec![Vec::new(); k + 1];
            } else {
                f.bands = old_bands[..1].to_vec();
            }
            f.band_top = 0.0;
            f.col = 0;
            f.notes_h = 0.0;
            f.y = r.y;
            f.band_max = r.band_max;
            let y1 = f.top() + f.band_max;
            if let Some(b) = f.bands.last_mut() {
                b.y1 = y1;
            }
            i = r.at;
        }
        while i < n {
            if let Some((_, changed_end, before)) = resume {
                if i > changed_end {
                    let now = (f.k() as u32, f.y, f.band_max);
                    let old = self.starts[i];
                    let valid = old.0 != u32::MAX;
                    let k = f.k();
                    if paged && valid && now == old {
                        // Where it was: the rest too.
                        f.sheets.extend_from_slice(old_sheets.get(k + 1..).unwrap_or(&[]));
                        f.bands.truncate(k);
                        f.bands.extend_from_slice(old_bands.get(k..).unwrap_or(&[]));
                        f.page_notes.resize(f.sheets.len(), Vec::new());
                        // The last placement had not got this far yet: it goes on.
                        if let Some(b) = before.filter(|b| b.at > i) {
                            self.place_pending = Some(b);
                        }
                        break;
                    }
                    let lines_on_screen = self.lys[i].first().is_some_and(|&y| y < screen_end) || f.abs_y() < screen_end;
                    if !lines_on_screen && Instant::now() >= deadline {
                        // Time is up: the rest where it was, the next frames go on from here.
                        self.place_pending = Some(Resume { at: i, k: now.0, y: now.1, band_max: now.2 });
                        if paged {
                            f.sheets.extend_from_slice(old_sheets.get(k + 1..).unwrap_or(&[]));
                            f.bands.extend_from_slice(old_bands.get(k + 1..).unwrap_or(&[]));
                            f.page_notes.resize(f.sheets.len(), Vec::new());
                        } else {
                            // The window view: as tall as it was, plus what this part grew.
                            shifted = Some(if valid { f.y - old.1 } else { 0.0 });
                        }
                        break;
                    }
                }
            }
            self.starts[i] = (f.k() as u32, f.y, f.band_max);
            let p = &doc.paras[i];
            // A new section: a new sheet, column or band, as it says.
            if i > 0 && doc.paras[i - 1].style.section_end.is_some() && paged {
                if let Some((b, cap)) = f.start_section(self.para_sec[i]) {
                    want.insert(b, cap);
                }
            }
            // A page break before this one, or after the paragraph or table before it (ODF
            // `fo:break-after`).
            let after = i > 0 && {
                let q = &doc.paras[i - 1];
                let res = match q.style.cell {
                    Some(c) if p.style.cell.is_none_or(|pc| pc.table != c.table) => doc.tables.get(&c.table).and_then(|t| t.props_residue.as_deref()),
                    Some(_) => None,
                    None => q.style.residue.as_deref(),
                };
                res.is_some_and(|r| r.attrs.iter().any(|(k, v)| k == "fo:break-after" && v == "page"))
            };
            // A table whose style breaks the page before it (ODF).
            let table_before = p.style.cell.is_some_and(|c| {
                (i == 0 || doc.paras[i - 1].style.cell.is_none_or(|q| q.table != c.table))
                    && doc.tables.get(&c.table).and_then(|t| t.props_residue.as_deref()).is_some_and(|r| r.attrs.iter().any(|(k, v)| k == "fo:break-before" && v == "page"))
            });
            if (p.style.page_break_before || after || table_before) && !f.page_empty() && paged {
                f.new_page();
            }
            // Tabela: linha a linha (a linha inteira na mesma folha).
            if p.style.cell.is_some() && ti < self.tables.len() && self.tables[ti].first == i {
                let end = self.tables[ti].end;
                let props = self.tables[ti].props.clone();
                // Rows and their cells: (grid column, columns, paragraphs, vertical merge).
                struct RowM {
                    row: u16,
                    cells: Vec<(usize, usize, Vec<usize>, VMerge)>,
                    h: f32,
                }
                // Room above and below a cell's text: its margins and the width of its borders,
                // which LibreOffice adds to the row.
                let line_w = |row: u16, col: usize, side: usize| props.border(row, col as u16, side).filter(|b| b.style != crate::rich::BorderStyle::None).map_or(0.0, |b| b.width);
                // From a Word file a row takes only the line above it (the one below is the next
                // row's), but the last row takes both.
                let docx = doc.origin.as_ref().is_some_and(|o| o.format == crate::preserve::Format::Docx);
                let last_row = doc.paras[end - 1].style.cell.map_or(0, |c| c.row);
                let pads = |row: u16, col: usize| {
                    let (t, b) = props.cell(row, col as u16).and_then(|c| c.margins).map_or((CELL_PAD, CELL_PAD), |m| (m[0], m[2]));
                    let below = if docx && row != last_row { 0.0 } else { line_w(row, col, 2) };
                    (t + line_w(row, col, 0), b + below)
                };
                let mut rm: Vec<RowM> = Vec::new();
                let mut k = i;
                while k < end {
                    let row = doc.paras[k].style.cell.unwrap().row;
                    let rend = (k..end).find(|&q| doc.paras[q].style.cell.unwrap().row != row).unwrap_or(end);
                    let mut cells: Vec<(usize, usize, Vec<usize>, VMerge)> = Vec::new();
                    for q in k..rend {
                        let c = doc.paras[q].style.cell.unwrap();
                        match cells.last_mut() {
                            Some(cl) if cl.0 == c.col as usize => cl.2.push(q),
                            _ => cells.push((c.col as usize, c.span.max(1) as usize, vec![q], c.vmerge)),
                        }
                    }
                    rm.push(RowM { row, cells, h: 0.0 });
                    k = rend;
                }
                let content = |q: &[usize]| q.iter().map(|q| self.cache[&doc.paras[*q].id].h).sum::<f32>();
                // Natural heights: the cells that stay in their row.
                for r in rm.iter_mut() {
                    let mut h = r.cells.iter().filter(|c| c.3 == VMerge::None).map(|c| {
                        let (t, b) = pads(r.row, c.0);
                        content(&c.2) + t + b
                    }).fold(2.0 * CELL_PAD, f32::max);
                    if let Some(rp) = props.row(r.row) {
                        if let Some(min) = rp.height {
                            h = if rp.exact { min } else { h.max(min) };
                        }
                    }
                    r.h = h;
                }
                // How many rows each vertical merge spans; the last of them grows to fit it.
                let span_rows = |rm: &[RowM], ri: usize, col: usize| 1 + rm[ri + 1..].iter().take_while(|r| r.cells.iter().any(|c| c.0 == col && c.3 == VMerge::Continue)).count();
                for ri in 0..rm.len() {
                    for ci in 0..rm[ri].cells.len() {
                        let (col, _, ref q, vm) = rm[ri].cells[ci];
                        if vm != VMerge::Start {
                            continue;
                        }
                        let (t, b) = pads(rm[ri].row, col);
                        let n = span_rows(&rm, ri, col);
                        // What the cells going on from it hold is stacked under its text.
                        let below: f32 = rm[ri + 1..ri + n].iter().flat_map(|r| r.cells.iter().filter(|c| c.0 == col)).map(|c| content(&c.2)).sum();
                        let need = content(q) + below + t + b;
                        let have: f32 = rm[ri..ri + n].iter().map(|r| r.h).sum();
                        if need > have && !props.row(rm[ri + n - 1].row).is_some_and(|r| r.exact) {
                            rm[ri + n - 1].h += need - have;
                        }
                    }
                }
                // Header rows: those marked at the top, drawn again on every new page.
                let n_header = rm.iter().take_while(|r| props.row(r.row).is_some_and(|p| p.header)).count();
                let header_h: f32 = rm[..n_header].iter().map(|r| r.h).sum();
                let header_end = rm.get(n_header).and_then(|r| r.cells.first()).map_or(end, |c| c.2[0]);
                let mut header_top = 0.0f32;
                let mut header_dx = 0.0f32;
                let mut row_dx = Vec::new();
                let mut repeats = Vec::new();
                let mut rows: Vec<(f32, f32, Vec<(usize, usize)>)> = Vec::new();
                let mut boxes = Vec::new();
                // Where the text of a vertical merge has got to, by grid column.
                let mut merge_y: HashMap<usize, f32> = HashMap::new();
                for ri in 0..rm.len() {
                    let row_h = rm[ri].h;
                    // Notes in the row's cells: at the foot of the page the row lands on.
                    let mut new: Vec<u32> = Vec::new();
                    if paged {
                        for q in rm[ri].cells.iter().flat_map(|c| c.2.iter()) {
                            for s in self.cache[&doc.paras[*q].id].lines.iter().flat_map(|ln| ln.segs.iter()) {
                                if let Some(id) = s.style.note {
                                    if !placed.contains(&id) && !new.contains(&id) && !is_end(&id) {
                                        new.push(id);
                                    }
                                }
                            }
                        }
                    }
                    let add = |notes_h: f32| new.iter().map(|id| note_h(id, &self.note_lays)).sum::<f32>() + if notes_h == 0.0 && !new.is_empty() { NOTE_SEP } else { 0.0 };
                    if paged && !f.fits(row_h + f.notes_h + add(f.notes_h)) && !f.at_top() {
                        f.next_column();
                        if n_header > 0 && ri >= n_header && f.fits(header_h + row_h) {
                            repeats.push((f.abs_y() - header_top, f.dx() - header_dx));
                            f.adv(header_h);
                        }
                    }
                    let row_top = f.abs_y();
                    let at = f.at();
                    if ri == 0 {
                        header_top = row_top;
                        header_dx = at.dx;
                    }
                    for (col, span, q, vm) in &rm[ri].cells {
                        let full: f32 = if *vm == VMerge::Start { rm[ri..ri + span_rows(&rm, ri, *col)].iter().map(|r| r.h).sum() } else { row_h };
                        let (t, b) = pads(rm[ri].row, *col);
                        let free = (full - content(q) - t - b).max(0.0);
                        let below: f32 = if *vm == VMerge::Start { rm[ri + 1..ri + span_rows(&rm, ri, *col)].iter().flat_map(|r| r.cells.iter().filter(|c| c.0 == *col)).map(|c| content(&c.2)).sum() } else { 0.0 };
                        let free = (free - below).max(0.0);
                        let shift = match props.cell(rm[ri].row, *col as u16).map(|c| c.valign).unwrap_or_default() {
                            VAlign::Top => 0.0,
                            VAlign::Middle => free / 2.0,
                            VAlign::Bottom => free,
                        };
                        let mut cy = match vm {
                            VMerge::Continue => merge_y.get(col).copied().unwrap_or(row_top + t),
                            _ => row_top + t + shift,
                        };
                        for q in q {
                            let l = &self.cache[&doc.paras[*q].id];
                            self.lys[*q].extend(l.lines.iter().map(|ln| cy + ln.y));
                            self.lat[*q].extend(std::iter::repeat_n(at, l.lines.len()));
                            self.para_page[*q] = f.k();
                            cy += l.h;
                        }
                        match vm {
                            VMerge::None => {
                                merge_y.remove(col);
                            }
                            _ => {
                                merge_y.insert(*col, cy);
                            }
                        }
                        if *vm != VMerge::Continue {
                            boxes.push(CellBox { row: rm[ri].row, col: *col, span: *span, top: row_top, h: full, dx: at.dx });
                        }
                    }
                    rows.push((row_top, row_h, rm[ri].cells.iter().map(|cl| (cl.0, cl.1)).collect()));
                    row_dx.push(at.dx);
                    f.adv(row_h);
                    f.notes_h += add(f.notes_h);
                    placed.extend(new.iter().copied());
                    let k = f.k();
                    f.page_notes[k].extend(new);
                }
                self.tables[ti].rows = rows;
                self.tables[ti].boxes = boxes;
                self.tables[ti].repeats = repeats;
                self.tables[ti].header_end = if n_header > 0 { header_end } else { i };
                self.tables[ti].row_dx = row_dx;
                // The room after: the table's own in a file read (ODF `fo:margin-bottom`), the
                // Editor's in its own documents.
                let after = if doc.origin.is_some() {
                    props.props_residue.as_ref().and_then(|r| r.attrs.iter().find(|(k, _)| k == "fo:margin-bottom")).and_then(|(_, v)| crate::office::units::pt_from_odf(v)).unwrap_or(0.0)
                } else {
                    TABLE_AFTER
                };
                f.adv(after);
                ti += 1;
                i = end;
                continue;
            }
            let l = &self.cache[&p.id];
            let mut first_y = l.lines.first().map_or(0.0, |ln| ln.y);
            // No space between paragraphs of the same style that ask for it.
            if let Some(q) = (i > 0).then(|| &doc.paras[i - 1]).filter(|q| (q.style.contextual || p.style.contextual) && q.style.cell.is_none() && q.style.style == p.style.style && q.style.role == p.style.role) {
                if q.style.contextual && !f.at_top() {
                    f.y -= q.style.space_after.min(f.y - f.band_top).max(0.0);
                }
                if p.style.contextual {
                    first_y -= p.style.space_before.min(first_y);
                }
            }
            // Kept with the next: this paragraph (and the others kept on with it) and the
            // first lines of the one after go together to the next column if they do not fit.
            if paged && p.style.keep_next && !f.at_top() {
                let mut need = 0.0;
                let mut k = i;
                while k < n && doc.paras[k].style.keep_next && doc.paras[k].style.cell.is_none() && need <= f.room() {
                    need += self.cache[&doc.paras[k].id].h;
                    k += 1;
                }
                if let Some(q) = doc.paras.get(k) {
                    let lq = &self.cache[&q.id];
                    let m = (q.style.orphans.max(1) as usize).min(lq.lines.len());
                    need += lq.lines.first().map_or(0.0, |ln| ln.y) + lq.lines[..m].iter().map(|ln| ln.h).sum::<f32>();
                    // The last of them fits when its text does (see `fit_h` below).
                    if let (Some(ln), crate::rich::LineRule::Multiple) = (lq.lines[..m].last(), q.style.line_rule) {
                        need -= ln.h - ln.h.min(ln.text_h.max(ln.base));
                    }
                }
                if !f.fits(need + f.notes_h) && need <= f.room() {
                    f.next_column();
                }
            }
            // A line with proportional spacing fits at the bottom when its text does: the room
            // the spacing adds under the text may hang into the margin, as in LibreOffice.
            let multiple = matches!(p.style.line_rule, crate::rich::LineRule::Multiple);
            let fit_h = |ln: &crate::layout::Line| if multiple { ln.h.min(ln.text_h.max(ln.base)) } else { ln.h };
            // Where the paragraph breaks: all on the next page (lines kept together, or too
            // few left at the bottom), or earlier so that enough go on to the next one.
            // Only made when the page asks for it (empty: no forced break).
            let mut forced = Vec::new();
            if paged && (p.style.keep_lines || p.style.widows > 1 || p.style.orphans > 1) {
                forced = vec![false; l.lines.len()];
                let room = f.room();
                let mut cur = f.limit() - f.y - f.notes_h - if f.at_top() { 0.0 } else { first_y };
                let mut top = f.at_top();
                let mut breaks = Vec::new();
                for (li, ln) in l.lines.iter().enumerate() {
                    if fit_h(ln) > cur && !top {
                        breaks.push(li);
                        cur = room;
                    }
                    cur -= ln.h;
                    top = false;
                }
                let total: f32 = l.lines.iter().map(|ln| ln.h).sum();
                if let Some(&b1) = breaks.first() {
                    let nl = l.lines.len();
                    if (p.style.keep_lines && total <= room) || b1 < p.style.orphans as usize {
                        breaks = vec![0];
                    } else if let Some(bl) = breaks.last_mut() {
                        let w = p.style.widows as usize;
                        if nl - *bl < w {
                            let prev = if breaks.len() > 1 { breaks[breaks.len() - 2] } else { 0 };
                            let to = nl.saturating_sub(w);
                            let bl = breaks.last_mut().unwrap();
                            if to >= prev + (p.style.orphans.max(1) as usize) {
                                *bl = to;
                            }
                        }
                    }
                }
                for b in breaks {
                    forced[b] = true;
                }
                if forced[0] && !f.at_top() {
                    f.next_column();
                    forced[0] = false;
                }
            }
            // The space before a paragraph vanishes at the top of a sheet or column, except at the
            // top of the document's first page, where LibreOffice and Word keep it.
            if !f.at_top() || !paged || (f.sheets.len() <= 1 && f.page_empty()) {
                f.adv(first_y);
            }
            let mut ys = std::mem::take(&mut self.lys[i]);
            let mut ats = std::mem::take(&mut self.lat[i]);
            ys.clear();
            ats.clear();
            let mut first_page = None;
            for (li, ln) in l.lines.iter().enumerate() {
                // Notas que a linha traz: precisam caber no pé da mesma folha.
                let mut new: Vec<u32> = Vec::new();
                // (No notes in the document: none to look for in each piece of each line.)
                if paged && !order.is_empty() {
                    for s in &ln.segs {
                        if let Some(id) = s.style.note {
                            if !placed.contains(&id) && !new.contains(&id) && !is_end(&id) {
                                new.push(id);
                            }
                        }
                    }
                }
                let add = |notes_h: f32| new.iter().map(|id| note_h(id, &self.note_lays)).sum::<f32>() + if notes_h == 0.0 && !new.is_empty() { NOTE_SEP } else { 0.0 };
                if paged && (forced.get(li).copied().unwrap_or(false) || !f.fits(fit_h(ln) + f.notes_h + add(f.notes_h))) && !f.at_top() {
                    f.next_column();
                }
                ys.push(f.abs_y());
                ats.push(f.at());
                first_page.get_or_insert(f.k());
                f.adv(ln.h);
                f.notes_h += add(f.notes_h);
                placed.extend(new.iter().copied());
                let k = f.k();
                f.page_notes[k].extend(new);
            }
            let last_end = l.lines.last().map_or(0.0, |ln| ln.y + ln.h);
            f.adv((l.h - last_end).max(0.0));
            self.lys[i] = ys;
            self.lat[i] = ats;
            self.para_page[i] = first_page.unwrap_or(f.k());
            i += 1;
        }
        // As notas que vão no fim (all of them in the window view), depois de um fio.
        self.endnotes.clear();
        let ends: Vec<u32> = order.iter().copied().filter(|id| !paged || is_end(id)).collect();
        if !ends.is_empty() {
            // LibreOffice Writer puts an ODT's endnotes on a page of their own; Word goes on
            // after the text.
            let odt = doc.origin.as_deref().is_some_and(|o| o.format == crate::preserve::Format::Odt);
            if paged && odt && !f.at_top() {
                f.new_page();
            }
            f.adv(NOTE_SEP * 1.5);
            for id in ends {
                let h = note_h(&id, &self.note_lays);
                if paged && !f.fits(h) && !f.at_top() {
                    f.next_column();
                }
                self.endnotes.push((id, f.abs_y(), f.dx()));
                f.adv(h);
            }
        }
        if paged {
            self.page_notes = std::mem::take(&mut f.page_notes);
            self.sheets = std::mem::take(&mut f.sheets);
            self.pages = self.sheets.len();
            self.total = self.page_top(self.pages);
            self.doc_w = self.sheets.iter().map(|s| s.setup.width).fold(0.0, f32::max) + 2.0 * GAP;
        } else {
            self.pages = 1;
            self.page_notes.clear();
            self.sheets.clear();
            self.total = match shifted {
                Some(d) => (old_total + d).max(f.abs_y() + self.margin_y),
                None => f.abs_y() + self.margin_y,
            };
            self.doc_w = area_w;
        }
        self.bands = std::mem::take(&mut f.bands);
        self.multi = self.bands.iter().any(|b| b.xs.len() > 1);
        drop(f);
        self.secs = secs;
        want
    }

    /// Onde fica a posição (pontos, no espaço do documento).
    pub fn caret(&self, doc: &Doc, fb: &FontBook, pos: Pos) -> Caret {
        let p = &doc.paras[pos.p];
        let l = self.lay(p);
        let li = line_of(l, pos.o);
        let ln = &l.lines[li];
        Caret { x: self.col_x + self.dx(pos.p, li) + self.para_x[pos.p] + x_of(p, l, fb, li, pos.o), y: self.lys[pos.p][li], h: ln.h }
    }

    /// Posição mais perto do ponto (pontos, no espaço do documento).
    pub fn hit(&self, doc: &Doc, fb: &FontBook, x: f32, y: f32) -> Pos {
        // Numa tabela: a célula pela linha e pela coluna.
        for t in &self.tables {
            for (row_i, (top, h, cells)) in t.rows.iter().enumerate() {
                if y < *top || y >= top + h {
                    continue;
                }
                let rx = x - self.col_x - t.row_dx.get(row_i).copied().unwrap_or(0.0);
                // In columns of text, a row side by side with another column is not hit.
                if self.multi && (rx < t.bounds[0] - 18.0 || rx > t.bounds[t.bounds.len() - 1] + 18.0) {
                    continue;
                }
                let Some(&(col, span)) = cells.iter().find(|(c, sp)| rx >= t.bounds[*c] && rx < t.bounds[(c + sp).min(t.bounds.len() - 1)]).or(cells.first().filter(|_| rx < 0.0)).or(cells.last()) else { continue };
                let _ = span;
                let members: Vec<usize> = (t.first..t.end).filter(|&q| doc.paras[q].style.cell.is_some_and(|c| c.col as usize == col) && self.row_of(t, q) == row_i).collect();
                let Some(&last) = members.last() else { continue };
                // O parágrafo da célula na altura do ponto (abaixo do texto: o último).
                let q = members.iter().copied().find(|&q| self.lys[q].last().zip(self.cache[&doc.paras[q].id].lines.last()).is_some_and(|(&ly, ln)| y < ly + ln.h)).unwrap_or(last);
                let l = self.lay(&doc.paras[q]);
                let ys = &self.lys[q];
                let li = (0..l.lines.len()).find(|&i| y < ys[i] + l.lines[i].h).unwrap_or(l.lines.len() - 1);
                return Pos::new(q, hit_line(&doc.paras[q], l, fb, li, rx - self.para_x[q]));
            }
        }
        // Where the point is in the flow: the band and the column under it (in one column,
        // this is just the height).
        let (band, col) = self.flow_at(x, y);
        let key = |p: usize, li: usize| self.lat.get(p).and_then(|v| v.get(li)).map_or((0, 0), |a| (a.band, a.col));
        let before = |p: usize, li: usize, ly: f32| {
            let k = key(p, li);
            k < (band, col) || (k == (band, col) && ly <= y)
        };
        // O parágrafo: o último cuja primeira linha começa antes do ponto.
        let pi = partition(self.lys.len(), |k| self.lys[k].first().is_some_and(|&t| before(k, 0, t))).saturating_sub(1).min(doc.paras.len() - 1);
        let p = &doc.paras[pi];
        let l = self.lay(p);
        let ys = &self.lys[pi];
        let li = (0..l.lines.len()).find(|&i| key(pi, i) > (band, col) || (key(pi, i) == (band, col) && y < ys[i] + l.lines[i].h)).unwrap_or(l.lines.len() - 1);
        // Acima de tudo, no topo de uma folha: a primeira linha do parágrafo.
        Pos::new(pi, hit_line(p, l, fb, li, x - self.col_x - self.dx(pi, li) - self.para_x[pi]))
    }

    /// The paragraphs that may show between `top` and `top + h` (pixels of the document):
    /// `first..end`.
    fn visible(&self, doc: &Doc, top: f32, h: f32) -> (usize, usize) {
        let z = self.zoom;
        let n = doc.paras.len().min(self.lys.len());
        if !self.multi {
            let first = row_start(doc, self.lys.partition_point(|ys| ys.first().is_some_and(|&t| t * z - top < 0.0)).saturating_sub(1));
            let end = (first..n).find(|&k| self.lys[k].first().is_some_and(|&t| t * z - top > h)).unwrap_or(n);
            return (first, end);
        }
        // In columns the tops go up again in each column: by the sheet of the first line.
        let sheet = |k: usize| self.lat[k].first().and_then(|a| self.bands.get(a.band as usize)).and_then(|b| self.sheets.get(b.sheet));
        let first = row_start(doc, partition(n, |k| sheet(k).is_some_and(|s| (s.top + s.setup.height) * z - top < 0.0)).saturating_sub(1));
        let end = (first..n).find(|&k| sheet(k).is_some_and(|s| s.top * z - top > h)).unwrap_or(n);
        (first, end)
    }

    /// The band and the column at a point (document points).
    fn flow_at(&self, x: f32, y: f32) -> (u32, u8) {
        if !self.multi || self.bands.is_empty() {
            return (self.bands.iter().rposition(|b| b.y0 <= y).unwrap_or(0) as u32, 0);
        }
        let k = self.sheet_at(y);
        let on = |b: &Band| b.sheet == k;
        let first = self.bands.iter().position(on).unwrap_or(0);
        let bi = self.bands.iter().rposition(|b| on(b) && b.y0 <= y).unwrap_or(first);
        let b = &self.bands[bi];
        let col = (1..b.xs.len()).rev().find(|&c| x >= (b.xs[c - 1] + b.w + b.xs[c]) / 2.0).unwrap_or(0);
        (bi as u32, col as u8)
    }

    /// Muda o zoom mantendo parado o ponto `at` da área (pixels a partir do canto).
    pub fn zoom_around(&mut self, zoom: f32, at: (f32, f32)) {
        let old = self.zoom;
        let new = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        self.fit_width = false;
        if (new - old).abs() < 0.0001 {
            return;
        }
        self.zoom = new;
        if !self.page_mode && self.zoom_anchor.is_none() {
            self.zoom_anchor = self.anchor_at((self.scroll + at.1) / old).map(|(p, f)| (p, f, at.1));
        }
        self.scroll = ((self.scroll + at.1) / old * new - at.1).max(0.0);
        self.hscroll = ((self.hscroll + at.0) / old * new - at.0).max(0.0);
    }

    /// The paragraph at height `y` of the document (points) and how far down it `y` is (0..1).
    fn anchor_at(&self, y: f32) -> Option<(usize, f32)> {
        let i = self.lys.iter().rposition(|l| l.first().is_some_and(|t| *t <= y))?;
        let (top, bottom) = self.para_span(i)?;
        Some((i, if bottom > top { ((y - top) / (bottom - top)).clamp(0.0, 1.0) } else { 0.0 }))
    }

    /// After a zoom with the lines broken again: the point that was under the pointer goes
    /// back under it.
    fn apply_zoom_anchor(&mut self) {
        if let Some((p, frac, at_y)) = self.zoom_anchor.take() {
            if let Some((top, bottom)) = self.para_span(p) {
                self.scroll = ((top + frac * (bottom - top)) * self.zoom - at_y).max(0.0);
            }
        }
    }

    /// Top and bottom of paragraph `i` (points): from its first line to the next paragraph.
    fn para_span(&self, i: usize) -> Option<(f32, f32)> {
        let top = *self.lys.get(i)?.first()?;
        let bottom = self.lys[i + 1..].iter().find_map(|l| l.first().copied()).unwrap_or(self.total);
        Some((top, bottom.max(top)))
    }

    /// Quantas folhas (modo página) e em qual está o cursor.
    pub fn page_info(&self, doc: &Doc) -> (usize, usize) {
        let cur = if self.page_mode { self.caret_page(doc) } else { 0 };
        (cur + 1, self.pages.max(1))
    }

    /// Folha em que o cursor está (modo página).
    fn caret_page(&self, doc: &Doc) -> usize {
        if self.lys.len() != doc.paras.len() {
            return 0;
        }
        let p = &doc.paras[doc.cursor.p];
        let Some(l) = self.cache.get(&p.id) else { return 0 };
        let y = self.lys[doc.cursor.p][line_of(l, doc.cursor.o)];
        self.sheet_at(y).min(self.pages.saturating_sub(1))
    }

    /// Largura da coluna de texto do parágrafo (pontos).
    pub fn width_at(&self, p: usize) -> f32 {
        self.para_w.get(p).copied().unwrap_or(self.width).max(20.0)
    }

    /// The tables as they are on the screen now (after `ui`).
    pub fn tables_on_screen(&self) -> Vec<TableScreen> {
        let z = self.zoom;
        self.tables
            .iter()
            .filter(|t| !t.rows.is_empty() && t.bounds.len() >= 2)
            .map(|t| TableScreen {
                first: t.first,
                end: t.end,
                xs: t.bounds.iter().map(|b| self.origin.0 + (self.col_x + t.row_dx.first().copied().unwrap_or(0.0) + b) * z).collect(),
                rows: t.rows.iter().map(|(top, h, _)| (self.origin.1 + top * z - self.scroll, self.origin.1 + (top + h) * z - self.scroll)).collect(),
            })
            .collect()
    }

    /// Posição no documento de um ponto da janela (pixels).
    pub fn pos_at_screen(&self, doc: &Doc, fb: &FontBook, pt: (f32, f32)) -> Pos {
        if self.lys.len() != doc.paras.len() {
            return doc.cursor;
        }
        let z = self.zoom;
        self.hit(doc, fb, (pt.0 - self.origin.0) / z, (pt.1 - self.origin.1 + self.scroll) / z)
    }

    /// Retângulo da imagem que começa em `pos` (pontos: x, y, largura, altura).
    pub fn image_rect(&self, doc: &Doc, pos: Pos) -> Option<(f32, f32, f32, f32)> {
        let p = doc.paras.get(pos.p)?;
        let img = p.style_after(pos.o).image.clone()?;
        if img.anchor.is_some() {
            return self.floats.iter().find(|f| f.p == pos.p && f.o == pos.o).map(|f| f.rect);
        }
        let l = self.lay(p);
        for (li, ln) in l.lines.iter().enumerate() {
            if let Some(sg) = ln.segs.iter().find(|sg| sg.a == pos.o && sg.style.image.is_some()) {
                let h = img.h * sg.w / img.w.max(0.01);
                return Some((self.col_x + self.dx(pos.p, li) + self.para_x[pos.p] + sg.x, self.lys[pos.p][li] + ln.base - h, sg.w, h));
            }
        }
        None
    }

    /// A imagem debaixo do ponto (pontos, no espaço do documento).
    fn image_at(&self, doc: &Doc, fb: &FontBook, x: f32, y: f32) -> Option<Pos> {
        // Floating images first (the one in front: the last drawn).
        if let Some(f) = self.floats.iter().rev().find(|f| x >= f.rect.0 && x <= f.rect.0 + f.rect.2 && y >= f.rect.1 && y <= f.rect.1 + f.rect.3) {
            return Some(Pos::new(f.p, f.o));
        }
        let pos = self.hit(doc, fb, x, y);
        let p = &doc.paras[pos.p];
        let prev = p.text[..pos.o].char_indices().next_back().map(|(i, _)| Pos::new(pos.p, i));
        [Some(pos), prev].into_iter().flatten().find(|&q| self.image_rect(doc, q).is_some_and(|(rx, ry, rw, rh)| x >= rx && x <= rx + rw && y >= ry && y <= ry + rh))
    }

    /// Índice da linha da tabela em que o parágrafo está.
    fn row_of(&self, t: &TableGeo, q: usize) -> usize {
        let y = self.lys[q].first().copied().unwrap_or(0.0);
        t.rows.iter().position(|(top, h, _)| y >= *top && y < top + h).unwrap_or(0)
    }

    /// Uma linha acima ou abaixo, mantendo o x (pela geometria: serve em tabelas e folhas).
    fn vertical(&mut self, doc: &Doc, fb: &FontBook, pos: Pos, delta: i32) -> Pos {
        let c = self.caret(doc, fb, pos);
        let x = *self.want_x.get_or_insert(c.x);
        let l = self.lay(&doc.paras[pos.p]);
        let li = line_of(l, pos.o);
        // Dentro do mesmo parágrafo, a linha vizinha direto.
        let target = li as i32 + delta;
        if target >= 0 && (target as usize) < l.lines.len() {
            return Pos::new(pos.p, hit_line(&doc.paras[pos.p], l, fb, target as usize, x - self.col_x - self.dx(pos.p, target as usize) - self.para_x[pos.p]));
        }
        if delta < 0 {
            if pos.p == 0 {
                return Pos::new(0, 0);
            }
            self.hit(doc, fb, x, c.y - 1.0)
        } else {
            let p = self.hit(doc, fb, x, c.y + c.h + 1.0);
            if p.p == pos.p && p.o == pos.o || (pos.p + 1 == doc.paras.len() && li + 1 == l.lines.len()) {
                return doc.end();
            }
            // Ainda no mesmo lugar (fim da tabela, salto de folha): o próximo parágrafo.
            if p <= pos {
                let q = (pos.p + 1).min(doc.paras.len() - 1);
                return Pos::new(q, 0);
            }
            p
        }
    }

    /// Começo e fim da linha (na tela) da posição.
    fn line_bounds(&self, doc: &Doc, pos: Pos) -> (Pos, Pos) {
        let p = &doc.paras[pos.p];
        let l = self.lay(p);
        let li = line_of(l, pos.o);
        let ln = &l.lines[li];
        let end = if li + 1 == l.lines.len() {
            ln.b
        } else {
            let t = &p.text[ln.a..ln.b];
            let trimmed = t.trim_end_matches(' ').len();
            ln.a + if trimmed < t.len() { trimmed } else { t.char_indices().next_back().map_or(0, |(i, _)| i) }
        };
        (Pos::new(pos.p, ln.a), Pos::new(pos.p, end))
    }

    /// Onde começa o texto na área (pixels a partir da esquerda dela).
    pub fn text_left(&self) -> f32 {
        self.col_x * self.zoom - self.hscroll
    }

    /// Folha (contando de 1) em que o parágrafo começa, como no modo página.
    pub fn page_of(&self, pi: usize) -> usize {
        self.para_page.get(pi).copied().unwrap_or(0) + 1
    }

    /// Largura da coluna de texto (pontos).
    pub fn column_width(&self) -> f32 {
        self.width
    }

    /// Altura do documento em pixels (com as margens).
    pub fn content_h(&self) -> f32 {
        self.total * self.zoom
    }

    /// A área de edição em `r`. Devolve verdadeiro se o documento mudou.
    pub fn ui(&mut self, ui: &mut Ui, doc: &mut Doc, fb: &FontBook, r: Rect, enabled: bool) -> bool {
        let sb_w = if self.bare_scroll { 0.0 } else { glove_ui::SCROLLBAR_W };
        // Ctrl + roda do mouse: zoom em volta do ponteiro (o ponto debaixo dele fica parado).
        let wheel0 = if enabled { ui.scroll_in(r) } else { 0.0 };
        let ctrl_zoom = wheel0 != 0.0 && ui.mods().ctrl;
        // A zoom in steps (the wheel, the pinch): the painted tiles are stretched until it stops.
        let pinch0 = ui.pinch_in(r);
        if ctrl_zoom || pinch0 != 1.0 {
            self.zoom_gesture = Some(std::time::Instant::now());
        }
        let stretching = match self.zoom_gesture.map(|t| t.elapsed()) {
            Some(e) if e < ZOOM_SETTLE => {
                ui.wake_after(ZOOM_SETTLE - e + std::time::Duration::from_millis(5));
                true
            }
            _ => {
                self.zoom_gesture = None;
                false
            }
        };
        if ctrl_zoom {
            // Um dente da roda (15) = 10%.
            let k = (-wheel0 * 1.1f32.ln() / 15.0).exp();
            let pt = ui.pointer();
            self.zoom_around(self.zoom * k, (pt.0 - r.x, pt.1 - r.y));
        }
        // The pinch of two fingers on the touchpad: opening zooms in, closing zooms out.
        let pinch = pinch0;
        if pinch != 1.0 {
            let pt = ui.pointer();
            self.zoom_around(self.zoom * pinch, (pt.0 - r.x, pt.1 - r.y));
        }
        if self.page_mode && self.fit_width {
            let w = if self.doc_w > 0.0 { self.doc_w } else { doc.page.width + 2.0 * GAP };
            self.zoom = ((r.w - sb_w) / w).clamp(ZOOM_MIN, ZOOM_MAX);
        }
        let z = self.zoom;
        let width = (r.w - sb_w) / z;
        self.view_h = r.h / z;
        self.ensure(doc, fb, width);
        self.apply_zoom_anchor();
        let ver = doc.version;
        // Folha mais larga que a janela (zoom alto): barra de rolagem embaixo.
        let full = r;
        let wide = self.doc_w * z > r.w - sb_w + 0.5;
        let r = if wide { Rect::new(r.x, r.y, r.w, r.h - sb_w) } else { r };

        // Barra de rolagem (e a roda do mouse).
        let mut scroll = self.scroll;
        // Shift + roda: para os lados.
        let wheel = ui.scroll_in(r);
        let sideways = wheel != 0.0 && ui.mods().shift;
        let inner = if self.bare_scroll {
            scroll = (scroll + wheel).clamp(0.0, (self.content_h() - r.h).max(0.0));
            r
        } else {
            ui.scroll_area(r, &mut scroll, self.content_h().max(r.h), 30.0)
        };
        if ctrl_zoom {
            // A roda já virou zoom: não rola.
        } else if sideways {
            self.hscroll += wheel;
        } else {
            self.scroll = scroll;
        }
        let max_h = (self.doc_w * z - inner.w).max(0.0);
        self.hscroll = self.hscroll.clamp(0.0, max_h);
        let origin = (inner.x - self.hscroll, inner.y);
        self.origin = origin;
        let to_doc = |sx: f32, sy: f32, scroll: f32| ((sx - origin.0) / z, (sy - origin.1 + scroll) / z);

        // Mouse
        // O controle existe sempre (a numeração dos controles não pode mudar entre
        // quadros, senão um campo que pega o foco sozinho acerta o vizinho).
        let hit = ui.hit(inner);
        let resp = enabled.then_some(hit);
        // Borda entre colunas de uma tabela: arrastar muda as larguras.
        let col_at = |this: &Self, sx: f32, sy: f32| {
            let (x, y) = to_doc(sx, sy, this.scroll);
            this.tables.iter().find_map(|t| {
                let ri = t.rows.iter().position(|(top, h, _)| y >= *top && y < top + h)?;
                let rx = x - this.col_x - t.row_dx.get(ri).copied().unwrap_or(0.0);
                let k = (1..t.bounds.len() - 1).find(|&k| (t.bounds[k] - rx).abs() <= 3.0 / z)?;
                Some((t.id, k))
            })
        };
        // O canto da imagem selecionada (puxar muda o tamanho).
        let on_img_corner = |this: &Self, doc: &Doc, sx: f32, sy: f32| {
            let (x, y) = to_doc(sx, sy, this.scroll);
            doc.selected_image().and_then(|(at, _)| this.image_rect(doc, at).map(|r| (at, r))).filter(|(_, (rx, ry, rw, rh))| (x - (rx + rw)).abs() <= 6.0 / z && (y - (ry + rh)).abs() <= 6.0 / z)
        };
        // O cursor: texto sobre a página; a seta de redimensionar na borda de uma coluna e
        // no canto da imagem (também enquanto arrasta).
        if let Some(resp) = resp {
            if resp.hover || self.col_drag.is_some() || self.img_drag.is_some() {
                let pt = ui.pointer();
                let c = if self.img_drag.is_some() || (self.col_drag.is_none() && on_img_corner(self, doc, pt.0, pt.1).is_some()) {
                    glove_ui::Cursor::ResizeNwse
                } else if self.col_drag.is_some() || col_at(self, pt.0, pt.1).is_some() {
                    glove_ui::Cursor::ColResize
                } else if self.live_links && {
                    let (x, y) = to_doc(pt.0, pt.1, self.scroll);
                    self.link_under(doc, fb, x, y).is_some()
                } {
                    glove_ui::Cursor::Hand
                } else {
                    glove_ui::Cursor::Text
                };
                ui.set_cursor(c);
            }
        }
        if let Some(resp) = resp {
            if resp.pressed {
                let pt = ui.pointer();
                self.col_drag = col_at(self, pt.0, pt.1);
            }
        }
        if let Some((id, k)) = self.col_drag {
            if ui.mouse_down() {
                if ui.moved() {
                    if let Some(t) = self.tables.iter().find(|t| t.id == id) {
                        let pt = ui.pointer();
                        let (x, _) = to_doc(pt.0, pt.1, self.scroll);
                        let total = *t.bounds.last().unwrap();
                        let rx = (x - self.col_x - t.row_dx.first().copied().unwrap_or(0.0)).clamp(t.bounds[k - 1] + 12.0, t.bounds[k + 1] - 12.0);
                        let mut b = t.bounds.clone();
                        b[k] = rx;
                        let widths: Vec<f32> = b.windows(2).map(|w| (w[1] - w[0]) / total).collect();
                        doc.tables.entry(id).or_default().widths = widths;
                        doc.modified = true;
                        doc.version = doc.version.wrapping_add(1);
                    }
                }
            } else {
                self.col_drag = None;
            }
        }
        // Canto da imagem selecionada: puxar muda o tamanho (sem deformar).
        if let Some(resp) = resp.filter(|_| self.col_drag.is_none()) {
            if resp.pressed {
                let pt = ui.pointer();
                if let Some((at, (_, _, rw, rh))) = on_img_corner(self, doc, pt.0, pt.1) {
                    self.img_drag = Some((at, rw, rh));
                }
            }
        }
        if let Some((at, _, _)) = self.img_drag {
            if ui.mouse_down() {
                if let (Some((rx, ry, _, _)), Some(img)) = (self.image_rect(doc, at), doc.paras[at.p].style_after(at.o).image.clone()) {
                    let pt = ui.pointer();
                    let (x, y) = to_doc(pt.0, pt.1, self.scroll);
                    // Pela diagonal: a maior das duas proporções.
                    let k = ((x - rx) / img.w).max((y - ry) / img.h).max(12.0 / img.w.min(img.h));
                    let max_w = self.para_w[at.p];
                    let k = k.min(max_w / img.w);
                    self.img_drag = Some((at, img.w * k, img.h * k));
                }
            } else {
                if let Some((at, w, h)) = self.img_drag.take() {
                    doc.resize_image(at, w.round(), h.round());
                }
            }
        }
        if let Some(resp) = resp.filter(|_| self.col_drag.is_none() && self.img_drag.is_none()) {
            if resp.pressed {
                let pt = ui.pointer();
                let n = match self.last_click {
                    Some((t, p, n)) if t.elapsed() < Duration::from_millis(450) && (p.0 - pt.0).abs() < 5.0 && (p.1 - pt.1).abs() < 5.0 => n % 3 + 1,
                    _ => 1,
                };
                self.last_click = Some((Instant::now(), pt, n));
                let (x, y) = to_doc(pt.0, pt.1, self.scroll);
                let pos = self.hit(doc, fb, x, y);
                // Ctrl+click on a link (or on an address written out) opens it.
                let link = if ui.mods().ctrl {
                    link_at(doc, pos)
                } else if self.live_links && n == 1 && !ui.mods().shift {
                    self.link_under(doc, fb, x, y)
                } else {
                    None
                };
                let opened = link.map(|url| glove_ui::links::open_url(&url)).is_some();
                if opened {
                    self.last_click = None;
                }
                // Clique duplo numa marca de nota: abre a nota.
                let at_note = {
                    let p = &doc.paras[pos.p];
                    p.style_after(pos.o).note.filter(|_| pos.o < p.text.len()).or(p.style_at(pos.o).note.filter(|_| pos.o > 0))
                };
                // Clique numa imagem: seleciona a imagem.
                let (dx, dy) = to_doc(pt.0, pt.1, self.scroll);
                let on_img = if ui.mods().shift { None } else { self.image_at(doc, fb, dx, dy) };
                match n {
                    _ if opened => {}
                    _ if on_img.is_some() => {
                        let a = on_img.unwrap();
                        doc.set_cursor(a, false);
                        doc.set_cursor(Pos::new(a.p, a.o + crate::rich::NOTE_CHAR.len_utf8()), true);
                    }
                    2 if at_note.is_some() => {
                        self.edit_note = at_note;
                        doc.select_word(pos);
                    }
                    // Clique duplo no alto ou embaixo da folha: cabeçalho, rodapé ou número.
                    2 if self.hf_zone(dx, dy).is_some() => {
                        self.edit_hf = self.hf_zone(dx, dy);
                    }
                    2 if doc.paras[pos.p].style.role == crate::rich::Role::Toc => {
                        self.edit_toc = true;
                        doc.select_word(pos);
                    }
                    2 => doc.select_word(pos),
                    3 => doc.select_para(pos.p),
                    _ => doc.set_cursor(pos, ui.mods().shift),
                }
                self.want_x = None;
                self.dragging = !opened;
            }
        }
        if self.dragging {
            if ui.mouse_down() {
                if ui.moved() {
                    let pt = ui.pointer();
                    // Arrastando para fora: rola junto.
                    if pt.1 < inner.y {
                        self.scroll = (self.scroll - (inner.y - pt.1)).max(0.0);
                    } else if pt.1 > inner.y + inner.h {
                        self.scroll += pt.1 - inner.y - inner.h;
                    }
                    let (x, y) = to_doc(pt.0, pt.1, self.scroll);
                    let pos = self.hit(doc, fb, x, y);
                    if pos != doc.cursor {
                        doc.cursor = pos;
                        doc.typing = None;
                    }
                }
            } else {
                self.dragging = false;
            }
        }

        // Teclado (só com nenhum campo de texto com o cursor).
        if enabled && !ui.has_focus() {
            self.keyboard(ui, doc, fb, inner);
        }

        let changed = doc.version != ver;
        if changed {
            self.ensure(doc, fb, width);
        }
        // A big paste still being laid out, or a placement started again still going on:
        // another frame soon (a slice each).
        if self.layout_pending || self.place_pending.is_some() {
            ui.wake_after(std::time::Duration::from_millis(1));
        }
        // Cursor sempre à vista depois de mexer pelo teclado.
        if self.reveal {
            self.reveal = false;
            let c = self.caret(doc, fb, doc.cursor);
            let top = c.y * z;
            let bot = (c.y + c.h) * z;
            if top < self.scroll {
                // Na primeira linha de uma folha, mostra a folha desde o topo.
                self.scroll = if self.page_mode {
                    let k = self.sheet_at(c.y);
                    let pt = self.page_top(k);
                    let mt = self.sheets.get(k).map_or(self.page.margin_top, |s| s.setup.margin_top);
                    if c.y - pt <= mt + 1.0 { (pt - GAP / 2.0) * z } else { top - 30.0 }
                } else if c.y <= self.margin_y + 1.0 {
                    0.0
                } else {
                    top - 30.0
                };
            } else if bot > self.scroll + inner.h {
                self.scroll = bot - inner.h + 30.0;
            }
            // E para os lados.
            let cx = c.x * z;
            if cx < self.hscroll + 10.0 {
                self.hscroll = cx - 30.0;
            } else if cx > self.hscroll + inner.w - 10.0 {
                self.hscroll = cx - inner.w + 30.0;
            }
            self.hscroll = self.hscroll.clamp(0.0, max_h);
        }
        self.scroll = self.scroll.clamp(0.0, (self.content_h() - inner.h).max(0.0));

        // A barra de baixo (o controle existe sempre, para a numeração não mudar).
        if wide {
            let mut hs = self.hscroll;
            ui.hscrollbar(Rect::new(full.x, full.y + full.h - sb_w, full.w - sb_w, sb_w), &mut hs, self.doc_w * z, inner.w, 30.0);
            self.hscroll = hs;
            ui.c.fill_rect(full.x + full.w - sb_w, full.y + full.h - sb_w, sb_w, sb_w, &solid(rgba(232, 232, 236, 255)));
        } else {
            ui.hit(Rect::new(0.0, 0.0, 0.0, 0.0));
        }

        // Desenho
        let active = ui.window_active();
        let show_caret = enabled && !ui.has_focus();
        let scroll = self.scroll;
        let hscroll = self.hscroll;
        let me = &*self;
        let docr = &*doc;
        // The text in a retained layer of tiles (PLANO, Fase 27): scrolling copies the
        // tiles already painted and paints only the one coming in; typing repaints only the
        // tiles of the paragraph that changed. The caret goes on top, outside the layer (its
        // blinking does not repaint the text).
        let z = me.zoom;
        let base = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (z.to_bits(), hscroll.to_bits(), me.col_x.to_bits(), me.doc_w.to_bits(), inner.w.to_bits(), active, me.page_mode, me.pages, glove_ui::paint::theme::dark()).hash(&mut h);
            me.paper.map(|p| { let c = p.to_color_u8(); [c.red(), c.green(), c.blue(), c.alpha()] }).hash(&mut h);
            (me.margin_x.to_bits(), me.margin_y.to_bits()).hash(&mut h);
            // In page view, what goes on the pages (headers, notes, numbers) follows the
            // whole document.
            if me.page_mode {
                docr.version.hash(&mut h);
            }
            for t in &me.tables {
                (t.id, t.first, t.end, t.rows.len()).hash(&mut h);
                for b in &t.bounds {
                    b.to_bits().hash(&mut h);
                }
                for (top, rh, _) in &t.rows {
                    (top.to_bits(), rh.to_bits()).hash(&mut h);
                }
            }
            for (id, l) in &me.note_lays {
                (id, &l.key).hash(&mut h);
            }
            me.bands.len().hash(&mut h);
            for f in &me.floats {
                (f.rect.0.to_bits(), f.rect.1.to_bits(), f.rect.2.to_bits(), f.rect.3.to_bits()).hash(&mut h);
            }
            h.finish()
        };
        let (sel_a, sel_b) = docr.selection();
        let has_sel = docr.has_selection();
        let content_key = |top: f32, h: f32| {
            use std::hash::{Hash, Hasher};
            let mut k = std::collections::hash_map::DefaultHasher::new();
            base.hash(&mut k);
            let (first, end) = me.visible(docr, top, h);
            for pi in first..end {
                let ys = &me.lys[pi];
                let p = &docr.paras[pi];
                (p.id, p.ver, ys.first().map(|y| y.to_bits()), me.para_x.get(pi).map(|v| v.to_bits()), me.para_w.get(pi).map(|v| v.to_bits()), me.labels.get(pi)).hash(&mut k);
                me.lat.get(pi).and_then(|v| v.last()).map(|a| (a.dx.to_bits(), a.band)).hash(&mut k);
                // How many lines and where the last one is (an estimated layout replaced by
                // the real one changes them, not the paragraph: the tile was left cut).
                (ys.len(), ys.last().map(|y| y.to_bits()), me.cache.get(&p.id).map(|l| l.estimated)).hash(&mut k);
                if has_sel && pi >= sel_a.p && pi <= sel_b.p {
                    ((sel_a.p == pi).then_some(sel_a.o), (sel_b.p == pi).then_some(sel_b.o)).hash(&mut k);
                }
            }
            k.finish()
        };
        // While zooming: the tiles painted before, stretched to the new zoom (z / z0) and
        // moved so each point of the document lands where the new zoom puts it.
        // The width changing (the window being resized) or a zoom going on in the window
        // view (the text flows again at each step): the text painted straight into the
        // window, in the same frame as it. The tiles are surfaces of their own, each taking
        // its new width at its own moment: the edge of the text flickered, pieces of old
        // and new width side by side.
        let resizing = me.direct_until.is_some_and(|t| t > Instant::now());
        let direct = resizing || (stretching && !me.page_mode);
        if direct {
            ui.clipped(me.layer ^ 0xd17e_c7, inner, |c: &mut Canvas, _: &glove_ui::paint::Fonts| {
                glove_ui::paint::draw::true_colors(c, |c| me.draw(c, docr, fb, (hscroll, scroll), inner.w, inner.h, active, false));
            });
        }
        let stretched = !direct
            && stretching
            && me.painted.is_some_and(|(z0, s0, h0, col0)| {
                let k = z / z0;
                let shift = (k * h0 + (me.col_x - col0) * z - hscroll, k * s0 - scroll);
                let bg = if !me.page_mode {
                    me.paper.unwrap_or(rgba(255, 255, 255, 255))
                } else if glove_ui::paint::theme::dark() {
                    rgba(24, 24, 26, 255)
                } else {
                    rgba(150, 152, 158, 255)
                };
                ui.scroll_layer_stretched(me.layer, inner, k, shift, bg)
            });
        if !stretched && !direct {
            ui.scroll_layer(me.layer, inner, scroll, me.content_h().max(inner.h), 128, content_key, |c: &mut Canvas, _: &glove_ui::paint::Fonts, top: f32, h: f32| {
                // A folha é branca e o texto tem as cores do documento em qualquer tema; só a
                // mesa em volta acompanha o escuro (ela tem a cor própria em `draw`).
                glove_ui::paint::draw::true_colors(c, |c| me.draw(c, docr, fb, (hscroll, top), inner.w, h, active, false));
            });
        }
        let painted = (!stretched && !direct).then_some((z, scroll, hscroll, me.col_x));
        me.marker_tips(ui, docr, fb, inner, (hscroll, scroll));
        if show_caret && !has_sel {
            if let Some((x, y, h)) = me.caret_rect(docr, fb, (hscroll, scroll)) {
                if y + h > 0.0 && y < inner.h {
                    let s = ui.c.scale;
                    let old = ui.c.clip();
                    ui.c.set_clip(Some([(inner.x * s).floor() as i32, (inner.y * s).floor() as i32, ((inner.x + inner.w) * s).ceil() as i32, ((inner.y + inner.h) * s).ceil() as i32]));
                    ui.c.fill_rect(inner.x + x, inner.y + y, 1.0, h, &solid(rgba(0, 0, 0, if active { 255 } else { 120 })));
                    ui.c.set_clip(old);
                }
            }
        }
        if painted.is_some() || direct {
            self.painted = painted;
        }
        if self.last_w != 0.0 && (self.last_w - inner.w).abs() > 0.01 {
            self.direct_until = Some(Instant::now() + RESIZE_SETTLE);
        }
        self.last_w = inner.w;
        if let Some(t) = self.direct_until {
            match t.checked_duration_since(Instant::now()) {
                // Back to the tiles once the width stands still.
                Some(left) => ui.wake_after(left + Duration::from_millis(5)),
                None => self.direct_until = None,
            }
        }
        changed
    }

    /// Where the caret is drawn (relative to the view: x, y, height).
    fn caret_rect(&self, doc: &Doc, fb: &FontBook, (hscroll, scroll): (f32, f32)) -> Option<(f32, f32, f32)> {
        let z = self.zoom;
        let cpos = self.caret(doc, fb, doc.cursor);
        let p = doc.paras.get(doc.cursor.p)?;
        let l = self.lay(p);
        let ln = l.lines.get(line_of(l, doc.cursor.o))?;
        Some(((cpos.x * z - hscroll).round(), cpos.y * z - scroll, ln.text_h * z))
    }

    fn keyboard(&mut self, ui: &mut Ui, doc: &mut Doc, fb: &FontBook, inner: Rect) {
        // Texto colado que chegou.
        if self.pasting {
            if let Some(t) = ui.take_paste() {
                self.pasting = false;
                let rich = CLIP.with(|c| c.borrow().as_ref().filter(|(s, _)| *s == t).map(|(_, f)| f.clone()));
                match rich {
                    Some(f) => doc.insert_frag(f),
                    None => {
                        doc.insert_text(&t.replace("\r\n", "\n"));
                        doc.break_undo();
                    }
                }
                self.reveal = true;
            }
        }
        let typed: String = ui.typed().chars().filter(|c| !c.is_control()).collect();
        if !typed.is_empty() {
            for ch in typed.chars() {
                doc.insert_text(&ch.to_string());
            }
            self.want_x = None;
            self.reveal = true;
        }
        let keys = ui.keys().to_vec();
        for k in keys {
            let combo = k.combo.as_str();
            let shift = combo.contains("Shift+");
            let ctrl = combo.contains("Ctrl+");
            let mut moved: Option<Pos> = None;
            let mut keep_x = false;
            match k.key {
                Key::Left => {
                    moved = Some(if doc.has_selection() && !shift { doc.selection().0 } else if ctrl { doc.word_left(doc.cursor) } else { doc.prev_pos(doc.cursor) });
                }
                Key::Right => {
                    moved = Some(if doc.has_selection() && !shift { doc.selection().1 } else if ctrl { doc.word_right(doc.cursor) } else { doc.next_pos(doc.cursor) });
                }
                Key::Up => {
                    moved = Some(if ctrl { Pos::new(doc.cursor.p.saturating_sub(if doc.cursor.o == 0 { 1 } else { 0 }), 0) } else { self.vertical(doc, fb, doc.cursor, -1) });
                    keep_x = !ctrl;
                }
                Key::Down => {
                    moved = Some(if ctrl {
                        let p = (doc.cursor.p + 1).min(doc.paras.len() - 1);
                        if p == doc.cursor.p { doc.end() } else { Pos::new(p, 0) }
                    } else {
                        self.vertical(doc, fb, doc.cursor, 1)
                    });
                    keep_x = !ctrl;
                }
                Key::Home => moved = Some(if ctrl { Pos::new(0, 0) } else { self.line_bounds(doc, doc.cursor).0 }),
                Key::End => moved = Some(if ctrl { doc.end() } else { self.line_bounds(doc, doc.cursor).1 }),
                Key::PageUp | Key::PageDown => {
                    let c = self.caret(doc, fb, doc.cursor);
                    let x = *self.want_x.get_or_insert(c.x);
                    let page = (inner.h / self.zoom - 20.0).max(20.0);
                    let dy = if k.key == Key::PageUp { -page } else { page };
                    self.scroll = (self.scroll + dy * self.zoom).max(0.0);
                    moved = Some(self.hit(doc, fb, x, c.y + c.h / 2.0 + dy));
                    keep_x = true;
                }
                // Backspace no começo de uma célula (ou logo depois de uma tabela) não junta com a outra.
                Key::Backspace if !doc.has_selection() && doc.cursor.o == 0 && doc.cursor.p > 0 && doc.paras[doc.cursor.p].style.cell.map(|c| (c.table, c.row, c.col)) != doc.paras[doc.cursor.p - 1].style.cell.map(|c| (c.table, c.row, c.col)) => {
                    let p = doc.cursor.p;
                    if doc.paras[p].style.cell.is_none() && doc.paras[p].text.is_empty() {
                        // Parágrafo vazio depois da tabela: some, e o cursor vai para a última célula.
                        doc.delete_range(Pos::new(p, 0), doc.next_pos(Pos::new(p, 0)));
                        if p > 0 {
                            doc.set_cursor(Pos::new(p - 1, doc.paras[p - 1].text.len()), false);
                        }
                    } else {
                        doc.set_cursor(doc.prev_pos(doc.cursor), false);
                    }
                    self.reveal = true;
                }
                Key::Delete if !doc.has_selection() && doc.cursor.p + 1 < doc.paras.len() && doc.cursor.o == doc.paras[doc.cursor.p].text.len() && doc.paras[doc.cursor.p].style.cell.map(|c| (c.table, c.row, c.col)) != doc.paras[doc.cursor.p + 1].style.cell.map(|c| (c.table, c.row, c.col)) => {}
                Key::Backspace => {
                    if doc.has_selection() {
                        doc.delete_selection();
                    } else {
                        let to = if ctrl { doc.word_left(doc.cursor) } else { doc.prev_pos(doc.cursor) };
                        doc.delete_range(to, doc.cursor);
                    }
                    self.want_x = None;
                    self.reveal = true;
                }
                Key::Delete => {
                    if doc.has_selection() {
                        doc.delete_selection();
                    } else {
                        let to = if ctrl { doc.word_right(doc.cursor) } else { doc.next_pos(doc.cursor) };
                        doc.delete_range(doc.cursor, to);
                    }
                    self.want_x = None;
                    self.reveal = true;
                }
                // Tabela: Tab vai para a célula seguinte (na última, cria uma linha); Shift+Tab volta.
                Key::Tab if !ctrl && doc.paras[doc.cursor.p].style.cell.is_some() => {
                    match crate::table::next_cell(doc, doc.cursor.p, !shift) {
                        Some(p) => doc.set_cursor(p, false),
                        None if !shift => {
                            crate::table::add_row(doc, true);
                            if let Some(p) = crate::table::next_cell(doc, doc.cursor.p, true) {
                                doc.set_cursor(p, false);
                            }
                            let p = doc.cursor.p;
                            // O cursor fica na primeira célula da linha nova.
                            if let Some((_, a, b)) = crate::table::block(doc, p) {
                                let row = doc.paras[b - 1].style.cell.unwrap().row;
                                if let Some(q) = (a..b).find(|&q| doc.paras[q].style.cell.unwrap().row == row) {
                                    doc.set_cursor(Pos::new(q, 0), false);
                                }
                            }
                        }
                        None => {}
                    }
                    self.want_x = None;
                    self.reveal = true;
                }
                // Enter in a cell (when asked, as in a spreadsheet): the first cell of the row
                // below; on the last row, a new one.
                Key::Enter if !ctrl && !shift && self.enter_next_row && !doc.has_selection() && doc.paras[doc.cursor.p].style.cell.is_some() => {
                    let p = doc.cursor.p;
                    if let Some((_, a, b)) = crate::table::block(doc, p) {
                        let row = doc.paras[p].style.cell.unwrap().row;
                        let below = |doc: &Doc| crate::table::block(doc, doc.cursor.p).and_then(|(_, a, b)| (a..b).find(|&q| doc.paras[q].style.cell.is_some_and(|c| c.row == row + 1)));
                        let _ = (a, b);
                        if below(doc).is_none() {
                            crate::table::add_row(doc, true);
                        }
                        if let Some(q) = below(doc) {
                            doc.set_cursor(Pos::new(q, 0), false);
                        }
                    }
                    self.want_x = None;
                    self.reveal = true;
                }
                // Enter num item de lista vazio: a lista acaba.
                Key::Enter if !ctrl && !doc.has_selection() && doc.paras[doc.cursor.p].style.list.is_some() && doc.paras[doc.cursor.p].text.is_empty() => {
                    doc.set_list(None);
                    self.reveal = true;
                }
                // Tab no começo de um item: aprofunda; Shift+Tab: volta (no nível 0, sai da lista).
                Key::Tab if !ctrl && doc.paras[doc.cursor.p].style.list.is_some() && (doc.cursor.o == 0 || doc.has_selection()) => {
                    if shift {
                        if doc.paras[doc.cursor.p].style.list.is_some_and(|l| l.level == 0) {
                            doc.set_list(None);
                        } else {
                            doc.shift_list(-1);
                        }
                    } else {
                        doc.shift_list(1);
                    }
                    self.reveal = true;
                }
                Key::Enter if !ctrl => {
                    doc.insert_text("\n");
                    self.want_x = None;
                    self.reveal = true;
                }
                Key::Tab if !ctrl => {
                    doc.insert_text("\t");
                    self.want_x = None;
                    self.reveal = true;
                }
                _ => match combo {
                    "Ctrl+A" => doc.select_all(),
                    "Ctrl+C" | "Ctrl+X" => {
                        if doc.has_selection() {
                            let text = doc.selected_text();
                            let frag = doc.selected_frag();
                            ui.copy(&text);
                            CLIP.with(|c| *c.borrow_mut() = Some((text, frag)));
                            if combo == "Ctrl+X" {
                                doc.delete_selection();
                                self.reveal = true;
                            }
                        }
                    }
                    "Ctrl+V" => {
                        ui.request_paste();
                        self.pasting = true;
                    }
                    "Ctrl+Z" => {
                        doc.undo();
                        self.reveal = true;
                    }
                    "Ctrl+Shift+Z" | "Ctrl+Y" => {
                        doc.redo();
                        self.reveal = true;
                    }
                    _ => {}
                },
            }
            if let Some(p) = moved {
                // Com seleção, Shift estende; sem Shift, a seta só desfaz a seleção.
                doc.set_cursor(p, shift);
                if !keep_x {
                    self.want_x = None;
                }
                self.reveal = true;
            }
        }
    }

    /// The blue of a link over the paper of the view (lighter on a dark paper).
    fn link_color(&self) -> glove_ui::paint::Color {
        let dark = self.paper.is_some_and(|p| 0.299 * p.red() + 0.587 * p.green() + 0.114 * p.blue() < 0.45);
        if dark { rgba(120, 180, 255, 255) } else { rgba(0, 84, 204, 255) }
    }

    /// The link under the point (document coordinates): the point has to be on the line
    /// of the text, not under the last line nor past the end of the paragraph.
    fn link_under(&self, doc: &Doc, fb: &FontBook, x: f32, y: f32) -> Option<String> {
        let pos = self.hit(doc, fb, x, y);
        let c = self.caret(doc, fb, pos);
        if pos.o >= doc.paras[pos.p].text.len() || y < c.y || y > c.y + c.h {
            return None;
        }
        link_at(doc, pos)
    }

    /// Desenha uma linha (texto, marca-texto, sublinhado, tachado, marcas de nota).
    fn draw_line(&self, c: &mut Canvas, p: &Para, ln: &crate::layout::Line, offx: f32, ly: f32, fb: &FontBook) {
        let z = self.zoom;
        let base = ly + ln.base * z;
        for s in &ln.segs {
            let st = &s.style;
            let x = offx + s.x * z;
            if let Some(img) = &st.image {
                // A floating image is drawn where its anchor puts it.
                if img.anchor.is_none() {
                    let h = img.h * s.w / img.w.max(0.01);
                    self.draw_image(c, img, x, base - h * z, s.w * z, h * z);
                }
                continue;
            }
            if let Some(h) = st.highlight {
                // Da altura da própria letra (numa linha com letras maiores, não cobre tudo).
                let (asc, desc) = fb.metrics(st);
                c.fill_rect(x, base - asc * z, s.w * z, (asc + desc) * z, &solid(rgba(h[0], h[1], h[2], h[3])));
            }
            if s.tab {
                // Linha do sumário: pontilhado até o número da página.
                if p.style.role == crate::rich::Role::Toc {
                    let mut dx = x + 4.0 * z;
                    while dx < x + s.w * z - 6.0 * z {
                        c.fill_rect(dx, base - 1.0 * z, (1.2 * z).max(1.0), (1.2 * z).max(1.0), &solid(rgba(90, 90, 96, 255)));
                        dx += 4.0 * z;
                    }
                }
                continue;
            }
            // A preserved item: its marker, or the text it shows on a light ground.
            if let Some(f) = &st.foreign {
                if f.shown.is_none() {
                    draw_marker(c, f, x, ly, base, s.w * z, ln.text_h.max(ln.h * 0.8) * z, z);
                    continue;
                }
                let (asc, desc) = fb.metrics(st);
                c.fill_rect(x, base - asc * z, s.w * z, (asc + desc) * z, &solid(rgba(120, 130, 150, 34)));
            }
            // Marca de nota: o número dela, em sobrescrito; a field shows what it computes.
            let label = note_label(st, &self.nums).or_else(|| self.field_label(st)).or_else(|| foreign_label(st));
            let (st, text): (&CharStyle, &str) = match &label {
                Some((sup, t)) => (sup, t.as_str()),
                None => (st, &p.text[s.a..s.b]),
            };
            let size = FontBook::eff_size(st) * z;
            let shift = match st.script {
                1 => -st.size * 0.33 * z,
                -1 => st.size * 0.15 * z,
                _ => 0.0,
            };
            let color = rgba(st.color[0], st.color[1], st.color[2], st.color[3]);
            if st.hidden {
                continue;
            }
            let _ = size;
            // A note shows its links as links: each piece of the run in its own colour.
            if self.live_links && label.is_none() {
                let cuts = link_cuts(p, s.a, s.b);
                if cuts.iter().any(|c| c.2) {
                    let th = (st.size / 14.0 * z).max(1.0);
                    let blue = self.link_color();
                    for (a, b, link) in cuts {
                        let px = x + fb.measure(st, &p.text[s.a..a]) * z;
                        let piece = &p.text[a..b];
                        let col = if link { blue } else { color };
                        fb.draw_text(c, st, piece, px, base + shift, z, col);
                        let w = fb.measure(st, piece.trim_end_matches(' ')) * z;
                        if link || st.underline {
                            c.fill_rect(px, base + shift + 1.5 * z, w, th, &solid(col));
                        }
                        if st.strike {
                            c.fill_rect(px, base + shift - st.size * 0.3 * z, w, th, &solid(col));
                        }
                    }
                    continue;
                }
            }
            if s.w > s.nat + 0.01 && text.contains(' ') {
                // Justificado: cada palavra no seu lugar.
                fb.draw_text(c, st, text.trim_end_matches(' '), x, base + shift, z, color);
            } else {
                fb.draw_text(c, st, text, x, base + shift, z, color);
            }
            let th = (st.size / 14.0 * z).max(1.0);
            if st.underline {
                let w = if text.ends_with(' ') && s.b == ln.b { fb.measure(st, text.trim_end_matches(' ')) * z } else { s.w * z };
                c.fill_rect(x, base + shift + 1.5 * z, w, th, &solid(color));
            }
            if st.strike {
                c.fill_rect(x, base + shift - st.size * 0.3 * z, s.w * z, th, &solid(color));
            }
        }
    }

    /// The first-line lead of paragraph `k` (`layout::label_lead`), from its list label.
    fn label_lead(&self, doc: &Doc, k: usize, fb: &FontBook) -> f32 {
        let p = &doc.paras[k];
        let Some(Some(label)) = self.labels.get(k) else { return 0.0 };
        if p.style.first_indent >= 0.0 {
            return 0.0;
        }
        let st = crate::lists::style_for(&p.runs[0].style, label);
        let x = crate::lists::label_x(p.style.left_indent, p.style.first_indent);
        crate::layout::label_lead(p.style.left_indent, x, fb.measure(&st, &label.text))
    }

    /// The preserved items under the pointer: a tip saying what each one is (markers are
    /// small; the tip area is a little wider than the marker).
    fn marker_tips(&self, ui: &mut Ui, doc: &Doc, fb: &FontBook, inner: Rect, (hscroll, scroll): (f32, f32)) {
        // Every visible marker registers its area (the kit then redraws when the pointer
        // comes in); markers outside the view are skipped.
        let z = self.zoom;
        let (first, end) = self.visible(doc, scroll, inner.h);
        for pi in first..end {
            let p = &doc.paras[pi];
            if !p.runs.iter().any(|r| r.style.foreign.is_some()) {
                continue;
            }
            let l = self.lay(p);
            let mut o = 0;
            for r in &p.runs {
                if let Some(f) = &r.style.foreign {
                    for (i, _) in p.text[o..o + r.len].char_indices() {
                        let pos = Pos::new(pi, o + i);
                        let cp = self.caret(doc, fb, pos);
                        let li = line_of(l, o + i);
                        let (w, h) = l.lines.get(li).map_or((0.0, 14.0), |ln| (ln.segs.iter().find(|s| s.a == o + i).map_or(0.0, |s| s.w), ln.h));
                        let x = inner.x + cp.x * z - hscroll;
                        let y = inner.y + cp.y * z - scroll;
                        // A marker with no width has its flag to the right of the point.
                        let rect = Rect::new(x - 4.0, y - 4.0, (w * z).max(6.0 * z) + 8.0, h * z + 4.0);
                        if rect.y + rect.h > inner.y && rect.y < inner.y + inner.h && rect.x + rect.w > inner.x && rect.x < inner.x + inner.w {
                            ui.tooltip(rect, &f.tip());
                        }
                    }
                }
                o += r.len;
            }
        }
    }

    /// What a field shows where it is drawn (`page_ctx`).
    fn field_label(&self, st: &CharStyle) -> Option<(CharStyle, String)> {
        let f = st.field.as_ref()?;
        Some((CharStyle { field: None, ..st.clone() }, f.shown(self.page_ctx.get(), self.pages.max(1), &self.date, &self.title)))
    }

    /// The page (from 1) line `li` of paragraph `p` is on.
    fn page_of_line(&self, p: usize, li: usize) -> usize {
        self.lat.get(p).and_then(|v| v.get(li)).and_then(|a| self.bands.get(a.band as usize)).map_or(0, |b| b.sheet) + 1
    }

    /// The number sheet `k` shows: on from the sheet before, or the one its section starts
    /// its pages at.
    fn page_number(&self, k: usize) -> usize {
        let mut n = 0usize;
        for (i, sh) in self.sheets.iter().enumerate().take(k + 1) {
            n = match self.secs.get(sh.sec).and_then(|s| s.page_start).filter(|_| sh.first) {
                Some(s) => s as usize,
                None => n + 1,
            };
            if i == k {
                break;
            }
        }
        n.max(if self.sheets.is_empty() { k + 1 } else { 0 })
    }

    /// Background and lines around a paragraph, for each piece of it in one column: `px` the
    /// left of its column, `sy` the screen top (both pixels).
    fn draw_para_box(&self, c: &mut Canvas, pi: usize, p: &Para, l: &ParaLayout, px: f32, scroll: f32) {
        let ps = &p.style;
        if ps.shading.is_none() && ps.borders.is_none() {
            return;
        }
        let z = self.zoom;
        let ys = &self.lys[pi];
        let empty = crate::rich::ParaBorders::default();
        let b = ps.borders.as_deref().unwrap_or(&empty);
        let bw = |i: usize| b.sides[i].as_ref().map_or(0.0, |s| s.width);
        let pad = |i: usize| if b.sides[i].is_some() { b.padding[i] } else { 0.0 };
        let (b_top, b_bot) = (bw(0) + pad(0), bw(2) + pad(2));
        let mut g0 = 0;
        while g0 < l.lines.len() {
            let key = self.lat[pi].get(g0).map(|a| (a.band, a.col));
            let mut g1 = g0;
            while g1 + 1 < l.lines.len() && self.lat[pi].get(g1 + 1).map(|a| (a.band, a.col)) == key {
                g1 += 1;
            }
            let (first, last) = (g0 == 0, g1 + 1 == l.lines.len());
            let top = ys[g0] - if first { b_top } else { 0.0 };
            let bot = ys[g1] + l.lines[g1].h + if last { b_bot } else { 0.0 };
            let x = px + self.dx(pi, g0) * z;
            let x0 = x + (ps.left_indent - pad(3) - bw(3)) * z;
            let x1 = x + (self.para_w[pi] - ps.right_indent + pad(1) + bw(1)) * z;
            let (y0, y1) = (top * z - scroll, bot * z - scroll);
            if let Some(sh) = ps.shading {
                c.fill_rect(x0, y0, x1 - x0, y1 - y0, &solid(rgba(sh[0], sh[1], sh[2], sh[3])));
            }
            let line = |c: &mut Canvas, side: usize| {
                let Some(bd) = &b.sides[side] else { return };
                let w = (bd.width * z).max(1.0);
                let col = solid(rgba(bd.color[0], bd.color[1], bd.color[2], bd.color[3]));
                match side {
                    0 => c.fill_rect(x0, y0, x1 - x0, w, &col),
                    1 => c.fill_rect(x1 - w, y0, w, y1 - y0, &col),
                    2 => c.fill_rect(x0, y1 - w, x1 - x0, w, &col),
                    _ => c.fill_rect(x0, y0, w, y1 - y0, &col),
                }
            };
            if first {
                line(c, 0);
            }
            if last {
                line(c, 2);
            }
            line(c, 1);
            line(c, 3);
            g0 = g1 + 1;
        }
    }

    /// Desenha a imagem em (x, y) com `w` × `h` (lógicos; a cópia reduzida é feita
    /// em pixels do aparelho e copiada direto, sem transformação).
    fn draw_image(&self, c: &mut Canvas, img: &crate::rich::Image, x: f32, y: f32, w: f32, h: f32) {
        let sc = c.scale;
        let (wp, hp) = ((w * sc).round().max(1.0) as u32, (h * sc).round().max(1.0) as u32);
        if wp > 8000 || hp > 8000 {
            return;
        }
        let tick = self.pic_tick.get() + 1;
        self.pic_tick.set(tick);
        let id = img.data.id;
        let mut pics = self.pics.borrow_mut();
        let pic = pics.entry(id).or_insert_with(|| Pic { data: std::rc::Rc::downgrade(&img.data), full: None, failed: false, base: None, scaled: None, used: 0 });
        pic.used = tick;
        let changed = pic.fit(&img.data, wp, hp);
        if pic.failed {
            // Não abriu: um quadro cinza no lugar.
            c.fill_rect(x, y, w, h, &solid(rgba(220, 220, 224, 255)));
            c.stroke(rrect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 0.0), &solid(rgba(150, 150, 156, 255)), 1.0);
            return;
        }
        if let Some((_, _, pm)) = &pic.scaled {
            c.blit_pixmap(pm, x, y);
        }
        if changed {
            trim_pics(&mut pics, id);
        }
    }

    /// No modo página, o ponto (do documento) cai na faixa do cabeçalho (true) ou do
    /// rodapé de alguma folha? E em que terça parte (0 esquerda, 1 centro, 2 direita).
    pub fn hf_zone(&self, x: f32, y: f32) -> Option<(bool, usize)> {
        if !self.page_mode {
            return None;
        }
        let k = self.sheet_at(y);
        let sh = self.sheets.get(k)?;
        let pg = &sh.setup;
        if y < sh.top {
            return None;
        }
        let yin = y - sh.top;
        let xin = x - sh.x - pg.margin_left;
        let tw = (pg.width - pg.margin_left - pg.margin_right).max(1.0);
        if xin < -pg.margin_left || xin > tw + pg.margin_right {
            return None;
        }
        let slot = ((xin / tw) * 3.0).floor().clamp(0.0, 2.0) as usize;
        if (0.0..pg.margin_top).contains(&yin) {
            Some((true, slot))
        } else if yin > pg.height - pg.margin_bottom && yin <= pg.height {
            Some((false, slot))
        } else {
            None
        }
    }

    /// The header (`top`) or footer story of sheet `k`, with the top of its first line from
    /// the top of the sheet (points), when the section has one for the sheet.
    fn sheet_story(&self, k: usize, top: bool) -> Option<(&crate::rich::Story, f32)> {
        let sh = self.sheets.get(k)?;
        let sec = self.secs.get(sh.sec)?;
        let set = if top { &sec.header } else { &sec.footer };
        let st = set.for_page(sh.first, sec.title_page, (k + 1) % 2 == 0, self.even_odd)?;
        let h: f32 = st.paras.iter().map(|p| self.story_lays.get(&p.id).map_or(0.0, |l| l.h)).sum();
        let y = if top { sec.header_dist } else { sh.setup.height - sec.footer_dist - h };
        Some((st, y))
    }

    /// The simple header and footer (the Editor's own) are left out on this sheet: the first
    /// sheet of a section with a title page, or the section has its own stories.
    fn simple_hf_off(&self, k: usize, top: bool) -> bool {
        let Some(sh) = self.sheets.get(k) else { return false };
        let Some(sec) = self.secs.get(sh.sec) else { return false };
        let set = if top { &sec.header } else { &sec.footer };
        (sh.first && sec.title_page) || !set.is_empty() && (set.default.is_some() || (sh.first && sec.title_page) || ((k + 1) % 2 == 0 && self.even_odd))
    }

    /// Cabeçalho, rodapé e número de página de uma folha (topo da folha em `py`, pixels).
    fn draw_header_footer(&self, c: &mut Canvas, k: usize, px: f32, py: f32, fb: &FontBook) {
        let z = self.zoom;
        let Some(sh) = self.sheets.get(k) else { return };
        let pg = &sh.setup;
        let tw = (pg.width - pg.margin_left - pg.margin_right).max(20.0);
        // Stories read from a file, laid out as paragraphs.
        self.page_ctx.set(self.page_number(k));
        for top in [true, false] {
            if let Some((st, y0)) = self.sheet_story(k, top) {
                let mut y = py + y0 * z;
                for p in &st.paras {
                    let Some(l) = self.story_lays.get(&p.id) else { continue };
                    for ln in &l.lines {
                        self.draw_line(c, p, ln, px + pg.margin_left * z, y + ln.y * z, fb);
                    }
                    y += l.h * z;
                }
            }
        }
        let pn = &self.page_num;
        for (top, hf) in [(true, &self.header), (false, &self.footer)] {
            if self.simple_hf_off(k, top) {
                continue;
            }
            let pn_here = pn.on && pn.top == top && (k > 0 || pn.first);
            if hf.is_empty() && !pn_here {
                continue;
            }
            let family = if hf.family.is_empty() { self.base_family.clone() } else { hf.family.clone() };
            let [r, g, b] = hf.color;
            let st = CharStyle { size: hf.size, color: [r, g, b, 255], family, bold: hf.bold, italic: hf.italic, ..CharStyle::default() };
            let face = fb.face(&st);
            let (asc, desc) = fb.metrics(&st);
            let x0 = px + (pg.margin_left + hf.indent) * z;
            let w = (tw - 2.0 * hf.indent).max(20.0) * z;
            let base = if top {
                py + (if hf.offset > 0.0 { hf.offset } else { pg.margin_top / 2.0 + asc / 2.0 }) * z
            } else {
                py + (pg.height - if hf.offset > 0.0 { hf.offset } else { pg.margin_bottom / 2.0 - asc / 2.0 }) * z
            };
            let mut parts = hf.fill(k + 1, self.pages, &self.title, &self.date);
            if pn_here {
                let num = pn.text(k, self.pages);
                let slot = &mut parts[pn.align.min(2) as usize];
                *slot = if slot.trim().is_empty() { num } else { format!("{slot}  {num}") };
            }
            let [l, m, rt] = parts;
            let tw = |t: &str| fb.measure(&st, t) * z;
            let color = rgba(r, g, b, 255);
            let px_size = hf.size * z;
            face.draw(c, &l, x0, base, px_size, false, color);
            face.draw(c, &m, x0 + (w - tw(&m)) / 2.0, base, px_size, false, color);
            face.draw(c, &rt, x0 + w - tw(&rt), base, px_size, false, color);
            if hf.line {
                let ly = if top { base + (desc + 3.0) * z } else { base - (asc + 4.0) * z };
                c.fill_rect(x0, ly.round(), w, z.max(1.0).min(1.5), &solid(rgba(r, g, b, 160)));
            }
        }
    }

    /// Desenha o documento rolado de `scroll` pixels numa área de `view_w` × `view_h`.
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, c: &mut Canvas, doc: &Doc, fb: &FontBook, (hscroll, scroll): (f32, f32), view_w: f32, view_h: f32, active: bool, show_caret: bool) {
        let z = self.zoom;
        let off = (self.col_x * z - hscroll, -scroll);
        let (sel_a, sel_b) = doc.selection();
        let has_sel = doc.has_selection();
        let sel_color = if active { rgba(181, 213, 255, 255) } else { rgba(212, 212, 216, 255) };
        if self.page_mode {
            // Mesa cinza e as folhas brancas com sombra.
            let desk = if glove_ui::paint::theme::dark() { rgba(24, 24, 26, 255) } else { rgba(150, 152, 158, 255) };
            c.fill_rect(0.0, 0.0, view_w, view_h, &solid(desk));
            for (k, sh) in self.sheets.iter().enumerate() {
                let (pw, ph) = (sh.setup.width * z, sh.setup.height * z);
                let px = sh.x * z - hscroll;
                let py = sh.top * z - scroll;
                if py > view_h || py + ph < 0.0 {
                    continue;
                }
                // Sombra só nas beiradas que aparecem (um retângulo semitransparente do
                // tamanho da folha custava a mistura da folha inteira a cada quadro).
                let shade = solid(rgba(0, 0, 0, 50));
                c.fill_rect(px + pw, py + 3.0, 2.0, ph, &shade);
                c.fill_rect(px + 2.0, py + ph, pw, 3.0, &shade);
                c.fill_rect(px, py, pw, ph, &solid(rgba(255, 255, 255, 255)));
                // Contorno fino: quatro fios (mais barato que traçar o retângulo).
                let edge = solid(rgba(90, 90, 96, 120));
                c.fill_rect(px - 1.0, py - 1.0, pw + 2.0, 1.0, &edge);
                c.fill_rect(px - 1.0, py + ph, pw + 2.0, 1.0, &edge);
                c.fill_rect(px - 1.0, py, 1.0, ph, &edge);
                c.fill_rect(px + pw, py, 1.0, ph, &edge);
                self.draw_header_footer(c, k, px, py, fb);
                // Notas da folha, no pé, abaixo de um fio.
                if let Some(ids) = self.page_notes.get(k).filter(|v| !v.is_empty()) {
                    let total: f32 = NOTE_SEP + ids.iter().map(|id| self.note_lays.get(id).map_or(0.0, |l| l.h)).sum::<f32>();
                    let mut y = py + (sh.setup.height - sh.setup.margin_bottom - total) * z;
                    let x0 = px + sh.setup.margin_left * z;
                    c.fill_rect(x0, y + NOTE_SEP * 0.4 * z, (sh.setup.width - sh.setup.margin_left - sh.setup.margin_right) * z / 3.0, 1.0, &solid(rgba(60, 60, 66, 255)));
                    y += NOTE_SEP * z;
                    for id in ids {
                        if let Some(nl) = self.note_lays.get(id) {
                            for (para, lay) in &nl.paras {
                                for ln in &lay.lines {
                                    self.draw_line(c, para, ln, x0, y + ln.y * z, fb);
                                }
                                y += lay.h * z;
                            }
                        }
                    }
                }
            }
            // A line between columns, as long as the longest of them.
            for b in self.bands.iter().filter(|b| b.sep) {
                let (y0, y1) = (b.y0 * z - scroll, b.y1 * z - scroll);
                if y1 < 0.0 || y0 > view_h {
                    continue;
                }
                for c2 in 1..b.xs.len() {
                    let x = ((b.xs[c2 - 1] + b.w + b.xs[c2]) / 2.0) * z - hscroll;
                    c.fill_rect(x.round(), y0, 1.0, y1 - y0, &solid(rgba(60, 60, 66, 255)));
                }
            }
        } else {
            c.fill_rect(0.0, 0.0, view_w, view_h, &solid(self.paper.unwrap_or(rgba(255, 255, 255, 255))));
        }
        // Cell shading, under the text (also under the header rows drawn again).
        for t in &self.tables {
            for (n, (dy, ddx)) in std::iter::once((0.0, 0.0)).chain(t.repeats.iter().copied()).enumerate() {
                for b in t.boxes.iter().filter(|b| n == 0 || t.props.row(b.row).is_some_and(|r| r.header)) {
                    let Some(color) = t.props.cell(b.row, b.col as u16).and_then(|c| c.shading) else { continue };
                    let (y0, y1) = ((b.top + dy) * z - scroll, (b.top + dy + b.h) * z - scroll);
                    if y1 < 0.0 || y0 > view_h {
                        continue;
                    }
                    let x0 = off.0 + (b.dx + ddx + t.bounds[b.col.min(t.bounds.len() - 1)]) * z;
                    let x1 = off.0 + (b.dx + ddx + t.bounds[(b.col + b.span).min(t.bounds.len() - 1)]) * z;
                    c.fill_rect(x0, y0, x1 - x0, y1 - y0, &solid(rgba(color[0], color[1], color[2], color[3])));
                }
            }
        }
        // Floating images behind the text.
        for f in self.floats.iter().filter(|f| f.wrap == crate::rich::Wrap::Behind) {
            let (x, y, w, h) = f.rect;
            self.draw_image(c, &f.img, x * z - hscroll, y * z - scroll, w * z, h * z);
        }
        // Os parágrafos visíveis.
        let (first, end) = self.visible(doc, scroll, view_h);
        for pi in first..end {
            let ys = &self.lys[pi];
            let p = &doc.paras[pi];
            let l = self.lay(p);
            // Quebra de página no modo janela: uma linha tracejada antes do parágrafo.
            if !self.page_mode && p.style.page_break_before && pi > 0 {
                let y = (ys[0] - l.lines[0].y - 2.0) * z - scroll;
                let mut x = 0.0;
                while x < view_w {
                    c.fill_rect(x, y, 6.0, 1.0, &solid(rgba(140, 140, 150, 255)));
                    x += 10.0;
                }
            }
            let px0 = off.0 + self.para_x[pi] * z;
            let px = px0 + self.dx(pi, 0) * z;
            self.draw_para_box(c, pi, p, l, px0, scroll);
            // A divider: a thin line across the column, in the middle of its line.
            if p.style.tabs.first() == Some(&crate::rich::RULE_TAB) {
                let mid = (ys[0] + l.lines[0].h / 2.0) * z - scroll;
                let w = (self.para_w[pi] - p.style.left_indent - p.style.right_indent).max(0.0) * z;
                c.fill_rect(px + p.style.left_indent * z, mid.round(), w, (z).max(1.0).round(), &solid(rgba(206, 206, 212, 255)));
                continue;
            }
            // Marcador da lista, no recuo antes do texto (na primeira linha).
            if let Some(Some(label)) = self.labels.get(pi) {
                let ln = &l.lines[0];
                let st = crate::lists::style_for(&p.runs[0].style, label);
                let x = px + crate::lists::label_x(p.style.left_indent, p.style.first_indent) * z;
                let base = ys[0] * z - scroll + ln.base * z;
                let color = rgba(st.color[0], st.color[1], st.color[2], st.color[3]);
                fb.face(&st).draw(c, &label.text, x, base, FontBook::eff_size(&st) * z, false, color);
            }
            for (li, ln) in l.lines.iter().enumerate() {
                let ly = ys[li] * z - scroll;
                if ly > view_h || ly + ln.h * z < 0.0 {
                    continue;
                }
                let px = px0 + self.dx(pi, li) * z;
                self.page_ctx.set(self.page_number(self.page_of_line(pi, li) - 1));
                // Seleção: da posição inicial até a final; linha inteira no meio.
                if has_sel && Pos::new(pi, ln.a) <= sel_b && Pos::new(pi, ln.b) >= sel_a && !(sel_b == Pos::new(pi, ln.a) && ln.a != ln.b) {
                    let last_line = li + 1 == l.lines.len();
                    let x0 = if sel_a >= Pos::new(pi, ln.a) && sel_a.p == pi { x_of(p, l, fb, li, sel_a.o) } else { 0.0 };
                    let x1 = if sel_b.p == pi && sel_b.o <= ln.b && !(sel_b.o == ln.b && !last_line) {
                        x_of(p, l, fb, li, sel_b.o)
                    } else {
                        self.para_w[pi]
                    };
                    if x1 > x0 {
                        c.fill_rect(px + x0 * z, ly, (x1 - x0) * z, ln.h * z, &solid(sel_color));
                    }
                }
                self.draw_line(c, p, ln, px, ly, fb);
            }
        }
        // Floating images over the text, or beside it.
        for f in self.floats.iter().filter(|f| f.wrap != crate::rich::Wrap::Behind) {
            let (x, y, w, h) = f.rect;
            self.draw_image(c, &f.img, x * z - hscroll, y * z - scroll, w * z, h * z);
        }
        // Header rows again at the top of each page the table goes on to.
        for t in &self.tables {
            for (dy, ddx) in &t.repeats {
                for pi in t.first..t.header_end {
                    let p = &doc.paras[pi];
                    let l = self.lay(p);
                    let px = off.0 + (self.para_x[pi] + self.dx(pi, 0) + ddx) * z;
                    for (li, ln) in l.lines.iter().enumerate() {
                        let ly = (self.lys[pi][li] + dy) * z - scroll;
                        if ly > view_h || ly + ln.h * z < 0.0 {
                            continue;
                        }
                        self.draw_line(c, p, ln, px, ly, fb);
                    }
                }
            }
        }
        // Bordas das tabelas: each side of each cell as the cell or the table says; a table
        // without borders shows a light guide on the screen only (it does not print).
        for t in &self.tables {
            for (n, (dy, ddx)) in std::iter::once((0.0, 0.0)).chain(t.repeats.iter().copied()).enumerate() {
                for b in t.boxes.iter().filter(|b| n == 0 || t.props.row(b.row).is_some_and(|r| r.header)) {
                    let (y0, y1) = ((b.top + dy) * z - scroll, (b.top + dy + b.h) * z - scroll);
                    if y1 < 0.0 || y0 > view_h {
                        continue;
                    }
                    let x0 = off.0 + (b.dx + ddx + t.bounds[b.col.min(t.bounds.len() - 1)]) * z;
                    let x1 = off.0 + (b.dx + ddx + t.bounds[(b.col + b.span).min(t.bounds.len() - 1)]) * z;
                    let sides = [(x0, y0, x1, y0), (x1, y0, x1, y1), (x0, y1, x1, y1), (x0, y0, x0, y1)];
                    for (side, (ax, ay, bx, by)) in sides.into_iter().enumerate() {
                        let (w, color, dashed) = match t.props.border(b.row, b.col as u16, side) {
                            Some(bd) => ((bd.width * z).max(1.0), rgba(bd.color[0], bd.color[1], bd.color[2], bd.color[3]), matches!(bd.style, BorderStyle::Dashed | BorderStyle::Dotted)),
                            None if !t.props.borders && t.props.cell(b.row, b.col as u16).is_none_or(|c| c.borders[side].is_none()) => (1.0, rgba(200, 205, 215, 255), false),
                            None => continue,
                        };
                        let (ax, ay, bx, by) = (ax.round(), ay.round(), bx.round(), by.round());
                        let horizontal = ay == by;
                        let len = if horizontal { bx - ax } else { by - ay };
                        let step = if dashed { 3.0 * w.max(1.0) } else { len.max(1.0) };
                        let mut d = 0.0;
                        while d < len {
                            let seg = if dashed { (step * 0.6).min(len - d) } else { len };
                            if horizontal {
                                c.fill_rect(ax + d, ay - w / 2.0, seg, w, &solid(color));
                            } else {
                                c.fill_rect(ax - w / 2.0, ay + d, w, seg, &solid(color));
                            }
                            d += step;
                        }
                    }
                }
            }
        }
        // Modo janela: as notas no fim do texto.
        if let Some(&(_, y0, dx0)) = self.endnotes.first() {
            let y = (y0 - NOTE_SEP) * z - scroll;
            c.fill_rect(off.0 + dx0 * z, y, self.width * z / 3.0, 1.0, &solid(rgba(60, 60, 66, 255)));
            for (id, ny, dx) in &self.endnotes {
                if let Some(nl) = self.note_lays.get(id) {
                    let mut y = ny * z - scroll;
                    for (para, lay) in &nl.paras {
                        for ln in &lay.lines {
                            self.draw_line(c, para, ln, off.0 + dx * z, y + ln.y * z, fb);
                        }
                        y += lay.h * z;
                    }
                }
            }
        }
        // Imagem selecionada: moldura e o canto para puxar (ou o tamanho novo, puxando).
        if let Some((at, _)) = doc.selected_image() {
            if let Some((rx, ry, rw, rh)) = self.image_rect(doc, at) {
                let (rw, rh) = self.img_drag.filter(|d| d.0 == at).map_or((rw, rh), |d| (d.1, d.2));
                let (x, y) = ((rx * z - hscroll).round(), (ry * z - scroll).round());
                let (w, h) = ((rw * z).round(), (rh * z).round());
                let blue = rgba(56, 117, 215, 255);
                c.stroke(rrect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 0.0), &solid(blue), 1.0);
                c.fill_rect(x + w - 4.0, y + h - 4.0, 8.0, 8.0, &solid(rgba(255, 255, 255, 255)));
                c.stroke(rrect(x + w - 3.5, y + h - 3.5, 7.0, 7.0, 0.0), &solid(blue), 1.0);
            }
        }
        // Cursor
        if show_caret && !has_sel {
            let cpos = self.caret(doc, fb, doc.cursor);
            let p = &doc.paras[doc.cursor.p];
            let l = self.lay(p);
            let ln = &l.lines[line_of(l, doc.cursor.o)];
            let x = (cpos.x * z - hscroll).round();
            let y = cpos.y * z - scroll;
            let _ = view_w;
            c.fill_rect(x, y, 1.0, ln.text_h * z, &solid(rgba(0, 0, 0, if active { 255 } else { 120 })));
        }
    }
}

/// The first of `0..n` for which `pred` is false (`pred` true then false, as
/// `partition_point`).
fn partition(n: usize, pred: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if pred(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The pieces of the bytes `a..b` of a paragraph, each marked as link or not: the text
/// with a link of the document, and the addresses written out.
fn link_cuts(p: &Para, a: usize, b: usize) -> Vec<(usize, usize, bool)> {
    let stop = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '{' | '}' | '|');
    if p.style_at(a).link.as_deref().is_some_and(|u| !u.starts_with('#')) {
        return vec![(a, b, true)];
    }
    let mut out: Vec<(usize, usize, bool)> = Vec::new();
    let push = |out: &mut Vec<(usize, usize, bool)>, x: usize, y: usize, link: bool| {
        let (x, y) = (x.max(a), y.min(b));
        if x >= y {
            return;
        }
        match out.last_mut() {
            Some(l) if l.2 == link && l.1 == x => l.1 = y,
            _ => out.push((x, y, link)),
        }
    };
    // Whole words, even when the run starts or ends inside one.
    let mut i = p.text[..a].rfind(stop).map_or(0, |k| k + p.text[k..].chars().next().map_or(1, char::len_utf8));
    while i < b {
        let end = p.text[i..].find(stop).map_or(p.text.len(), |k| i + k);
        if end > i {
            let word = p.text[i..end].trim_end_matches(['.', ',', ';', ':', '!', '?']);
            let link = glove_ui::links::url_at(&p.text, i).is_some();
            push(&mut out, i, i + word.len(), link);
            push(&mut out, i + word.len(), end, false);
        }
        let next = end + p.text[end..].chars().next().map_or(1, char::len_utf8);
        push(&mut out, end, next, false);
        i = next;
    }
    out
}

/// The address of the link at `pos`: the link of the text there (a hyperlink of a Word or
/// OpenDocument file, of the Markdown preview), or a web address written out in the text.
/// Links inside the document (`#bookmark`) are not for the browser.
fn link_at(doc: &Doc, pos: Pos) -> Option<String> {
    let p = doc.paras.get(pos.p)?;
    let style = p.style_after(pos.o).link.clone().filter(|_| pos.o < p.text.len()).or_else(|| p.style_at(pos.o).link.clone());
    match style {
        Some(l) if !l.starts_with('#') && !l.is_empty() => Some(l.to_string()),
        Some(_) => None,
        None => glove_ui::links::url_at(&p.text, pos.o),
    }
}

/// Where the text has got to while the lines are placed: the sheet, the band of columns, the
/// column and the height in it, and the notes of the sheet.
struct Flow<'a> {
    paged: bool,
    /// Fitted to the window: the margins around the text.
    margin_x: f32,
    margin_y: f32,
    secs: &'a [crate::rich::Section],
    area_w: f32,
    /// Where `dx` counts from: the first column of the first sheet.
    col_x: f32,
    caps: &'a HashMap<u32, f32>,
    sheets: Vec<Sheet>,
    bands: Vec<Band>,
    sec: usize,
    col: usize,
    /// Top of the band and the height reached, from the top of the text on the sheet.
    band_top: f32,
    y: f32,
    /// The longest column of the band so far.
    band_max: f32,
    /// How much each column before the current one holds (for balancing).
    col_used: Vec<f32>,
    /// Notas de cada folha e a altura que elas ocupam na folha atual.
    notes_h: f32,
    page_notes: Vec<Vec<u32>>,
}

impl<'a> Flow<'a> {
    fn new(paged: bool, secs: &'a [crate::rich::Section], area_w: f32, col_x: f32, caps: &'a HashMap<u32, f32>, (margin_x, margin_y): (f32, f32)) -> Self {
        let mut f = Flow { paged, margin_x, margin_y, secs, area_w, col_x, caps, sheets: Vec::new(), bands: Vec::new(), sec: 0, col: 0, band_top: 0.0, y: 0.0, band_max: 0.0, col_used: Vec::new(), notes_h: 0.0, page_notes: Vec::new() };
        if paged {
            f.new_sheet(0, true);
        } else {
            f.page_notes.push(Vec::new());
            f.new_band();
        }
        f
    }

    fn k(&self) -> usize {
        self.sheets.len().saturating_sub(1)
    }

    fn cols(&self) -> usize {
        if self.paged { self.secs[self.sec].columns.count.max(1) as usize } else { 1 }
    }

    fn band_id(&self) -> u32 {
        (self.bands.len() - 1) as u32
    }

    /// The height of the text on the sheet.
    fn room(&self) -> f32 {
        match self.sheets.last() {
            Some(s) if self.paged => (s.setup.height - s.setup.margin_top - s.setup.margin_bottom).max(40.0),
            _ => f32::INFINITY,
        }
    }

    /// How far down the current column may go (a balanced column stops earlier; the last
    /// column takes what is left).
    fn limit(&self) -> f32 {
        let mut l = self.room();
        if self.col + 1 < self.cols() {
            if let Some(c) = self.caps.get(&self.band_id()) {
                l = l.min(self.band_top + c);
            }
        }
        l
    }

    fn fits(&self, h: f32) -> bool {
        self.y + h <= self.limit()
    }

    /// Nothing in the current column yet.
    fn at_top(&self) -> bool {
        self.y <= self.band_top + 0.001
    }

    /// Nothing on the sheet yet.
    fn page_empty(&self) -> bool {
        self.at_top() && self.col == 0 && self.band_top <= 0.001
    }

    /// The top of the text on the current sheet (document points).
    fn top(&self) -> f32 {
        match self.sheets.last() {
            Some(s) if self.paged => s.top + s.setup.margin_top,
            _ => self.margin_y,
        }
    }

    fn abs_y(&self) -> f32 {
        self.top() + self.y
    }

    fn dx(&self) -> f32 {
        self.bands.last().map_or(self.col_x, |b| b.xs[self.col.min(b.xs.len() - 1)]) - self.col_x
    }

    fn at(&self) -> LineAt {
        LineAt { band: self.band_id(), col: self.col as u8, dx: self.dx() }
    }

    /// Goes down `h` in the current column.
    fn adv(&mut self, h: f32) {
        self.y += h;
        self.band_max = self.band_max.max(self.y);
        let y1 = self.top() + self.band_max;
        if let Some(b) = self.bands.last_mut() {
            b.y1 = y1;
        }
    }

    fn new_band(&mut self) {
        let (xs, w, sep) = match self.sheets.last() {
            Some(s) if self.paged => {
                let sec = &self.secs[self.sec];
                let n = sec.columns.count.max(1) as usize;
                let pg = &s.setup;
                let w = ((pg.width - pg.margin_left - pg.margin_right - (n as f32 - 1.0) * sec.columns.gap) / n as f32).max(60.0);
                let xs = (0..n).map(|c| s.x + pg.margin_left + c as f32 * (w + sec.columns.gap)).collect();
                (xs, w, sec.columns.separator && n > 1)
            }
            _ => (vec![self.col_x], (self.area_w - 2.0 * self.margin_x).max(60.0), false),
        };
        let y0 = self.top() + self.band_top;
        self.bands.push(Band { sheet: self.k(), y0, y1: y0, xs, w, sep });
        self.col = 0;
        self.y = self.band_top;
        self.band_max = self.band_top;
        self.col_used.clear();
    }

    fn new_sheet(&mut self, sec: usize, first: bool) {
        let setup = self.secs[sec].page.clone();
        let top = self.sheets.last().map_or(GAP, |s| s.top + s.setup.height + GAP);
        let x = ((self.area_w - setup.width) / 2.0).max(GAP);
        self.sheets.push(Sheet { top, x, setup, sec, first });
        self.band_top = 0.0;
        self.notes_h = 0.0;
        self.page_notes.push(Vec::new());
        self.new_band();
    }

    fn new_page(&mut self) {
        self.new_sheet(self.sec, false);
    }

    /// The next column, or the next sheet after the last one.
    fn next_column(&mut self) {
        if self.col + 1 < self.cols() {
            self.col_used.push(self.y - self.band_top);
            self.col += 1;
            self.y = self.band_top;
        } else {
            self.new_page();
        }
    }

    /// Section `s` begins. Gives the band that ended, with the height of its columns
    /// balanced, when a continuous section comes after columns.
    fn start_section(&mut self, s: usize) -> Option<(u32, f32)> {
        let cols = self.cols();
        self.sec = s;
        let sec = &self.secs[s];
        match sec.start {
            crate::rich::SectionStart::Continuous => {
                let want = (cols > 1 && !self.caps.contains_key(&self.band_id())).then(|| {
                    let total: f32 = self.col_used.iter().sum::<f32>() + (self.y - self.band_top);
                    (self.band_id(), total / cols as f32 + 1.0)
                });
                self.band_top = self.band_max;
                self.new_band();
                want
            }
            crate::rich::SectionStart::NewColumn => {
                self.next_column();
                None
            }
            start => {
                self.new_sheet(s, true);
                // An even or odd page: a blank sheet before, if the number is wrong.
                let even = self.sheets.len() % 2 == 0;
                let wrong = matches!((start, even), (crate::rich::SectionStart::EvenPage, false) | (crate::rich::SectionStart::OddPage, true));
                if wrong {
                    if let Some(sh) = self.sheets.last_mut() {
                        sh.first = false;
                    }
                    self.new_sheet(s, true);
                }
                None
            }
        }
    }
}

/// Estilo comum de um pedaço do documento (para os menus marcarem Negrito etc.).
/// The first paragraph to look at from `k`: in a table, the first cell of its row (the
/// cells of a row sit side by side from the same top; only the last of them was found, and
/// the others, going down into the next tile, were left out of it: text cut in the cells).
fn row_start(doc: &Doc, mut k: usize) -> usize {
    let Some(c) = doc.paras.get(k).and_then(|p| p.style.cell) else { return k };
    while k > 0 && doc.paras[k - 1].style.cell.is_some_and(|x| x.table == c.table && x.row == c.row) {
        k -= 1;
    }
    k
}

pub fn common<T: PartialEq + Clone>(doc: &Doc, f: impl Fn(&crate::rich::CharStyle) -> T) -> Option<T> {
    if !doc.has_selection() {
        return Some(f(&doc.typing_style()));
    }
    let (a, b) = doc.selection();
    let mut out: Option<T> = None;
    for pi in a.p..=b.p {
        let p = &doc.paras[pi];
        let (s, e) = (if pi == a.p { a.o } else { 0 }, if pi == b.p { b.o } else { p.text.len() });
        for (x, y, st) in p.spans() {
            if y <= s || x >= e {
                if !(p.text.is_empty()) {
                    continue;
                }
            }
            let v = f(st);
            match &out {
                None => out = Some(v),
                Some(o) if *o != v => return None,
                _ => {}
            }
        }
    }
    out.or_else(|| Some(f(&doc.typing_style())))
}

/// Para a régua e os menus: o estilo do parágrafo do cursor.
pub fn para_style(doc: &Doc) -> &crate::rich::ParaStyle {
    &doc.paras[doc.cursor.p].style
}

/// A data de hoje (dd/mm/aaaa), para o campo {data}.
fn today() -> String {
    let (y, m, d, ..) = glove_ui::local_time();
    format!("{d:02}/{m:02}/{y}")
}


/// What a preserved item shows in place of its marker (a field's last result, a nested
/// table's text), in the run's own letter.
pub(crate) fn foreign_label(st: &CharStyle) -> Option<(CharStyle, String)> {
    let t = st.foreign.as_ref()?.shown.clone()?;
    Some((CharStyle { foreign: None, ..st.clone() }, t))
}

/// The marker of a preserved item, on screen only: a dashed frame for one that sits in the
/// line (`w` wide), a small bracket for the ends of a range, a flag over the line for the
/// rest. `ly` is the line's top, `base` its baseline, `h` its height (pixels).
#[allow(clippy::too_many_arguments)]
fn draw_marker(c: &mut Canvas, f: &crate::preserve::Foreign, x: f32, ly: f32, base: f32, w: f32, h: f32, z: f32) {
    use crate::preserve::{Edge, ForeignKind};
    let color = match f.kind {
        ForeignKind::Comment => rgba(222, 160, 20, 255),
        ForeignKind::TrackedChange => rgba(150, 70, 190, 255),
        ForeignKind::TextBox | ForeignKind::Shape | ForeignKind::Chart | ForeignKind::Equation => rgba(60, 120, 200, 255),
        _ => rgba(130, 130, 140, 255),
    };
    let t = z.max(1.0).round();
    if w > 2.0 {
        // In the line: a dashed frame as big as the object.
        let top = base - (h * 0.9).max(4.0);
        let fh = base - top;
        let dash = 4.0 * z;
        let mut d = 0.0;
        while d < w {
            let len = dash.min(w - d);
            c.fill_rect(x + d, top, len, t, &solid(color));
            c.fill_rect(x + d, base - t, len, t, &solid(color));
            d += dash * 2.0;
        }
        let mut d = 0.0;
        while d < fh {
            let len = dash.min(fh - d);
            c.fill_rect(x, top + d, t, len, &solid(color));
            c.fill_rect(x + w - t, top + d, t, len, &solid(color));
            d += dash * 2.0;
        }
        return;
    }
    let top = ly + (base - ly - h * 0.75).max(0.0);
    let arm = 3.0 * z;
    match f.pair.map(|p| p.1) {
        // The ends of a range: ⌈ at the start, ⌋ at the end.
        Some(Edge::Start) => {
            c.fill_rect(x, top, t, base - top, &solid(color));
            c.fill_rect(x, top, arm, t, &solid(color));
        }
        Some(Edge::End) => {
            c.fill_rect(x - t, top, t, base - top, &solid(color));
            c.fill_rect(x - arm, base - t, arm, t, &solid(color));
        }
        // A point: a little flag on a staff.
        None => {
            let fw = 5.0 * z;
            let fh = 4.0 * z;
            c.fill_rect(x, top, t, base - top, &solid(color));
            c.fill_rect(x, top, fw, fh, &solid(color));
        }
    }
}

#[cfg(test)]
mod zoom_tests {
    use super::*;

    #[test]
    fn the_zoom_keeps_the_text_under_the_pointer() {
        let fb = FontBook::new();
        let line = "Este é um parágrafo longo o bastante para quebrar a linha várias vezes quando a coluna fica mais estreita com o zoom maior.";
        let mut doc = Doc::new();
        doc.insert_text(&(0..60).map(|i| format!("{i} {line}")).collect::<Vec<_>>().join("\n"));
        let mut v = DocView::new();
        v.view_h = 600.0;
        let settle = |v: &mut DocView, w: f32| {
            v.ensure(&doc, &fb, w);
            while v.layout_pending {
                v.ensure(&doc, &fb, w);
            }
        };
        settle(&mut v, 600.0);
        v.scroll = v.total * 0.5;
        let at = (100.0, 300.0);
        let (p, _) = v.anchor_at(v.scroll + at.1).unwrap();
        v.zoom_around(1.6, at);
        settle(&mut v, 600.0 / 1.6);
        v.apply_zoom_anchor();
        // The same paragraph is under the pointer after the lines broke again.
        let y = (v.scroll + at.1) / v.zoom;
        assert_eq!(v.anchor_at(y).map(|a| a.0), Some(p));
    }
}

#[cfg(test)]
mod resumed_placement {
    use super::*;

    /// A simple document: paragraphs of many lengths, headings kept with the next one and a
    /// page break now and then.
    fn book(n: usize) -> Doc {
        let words = "uma duas palavras longas quebram linhas aqui e ali conforme o texto segue";
        let mut doc = Doc::new();
        let text: Vec<String> = (0..n).map(|i| words.split(' ').cycle().take(3 + (i * 37) % 90).collect::<Vec<_>>().join(" ")).collect();
        doc.insert_text(&text.join("\n"));
        for (i, p) in doc.paras.iter_mut().enumerate() {
            if i % 17 == 0 {
                p.style.keep_next = true;
            }
            if i % 23 == 22 {
                p.style.page_break_before = true;
            }
            if i % 13 == 5 {
                p.style.widows = 2;
                p.style.orphans = 2;
            }
        }
        doc.version = doc.version.wrapping_add(1);
        doc
    }

    fn settle(v: &mut DocView, doc: &Doc, fb: &FontBook) {
        v.ensure(doc, fb, 820.0);
        while v.layout_pending || v.place_pending.is_some() {
            v.ensure(doc, fb, 820.0);
        }
    }

    fn same(a: &DocView, b: &DocView) {
        assert_eq!(a.lys, b.lys, "lines");
        assert_eq!(a.lat, b.lat, "columns");
        assert_eq!(a.para_page, b.para_page, "pages of the paragraphs");
        assert_eq!(a.pages, b.pages, "pages");
        assert_eq!(a.sheets.len(), b.sheets.len(), "sheets");
        assert_eq!(a.bands.len(), b.bands.len(), "bands");
        assert_eq!(a.starts, b.starts, "starts");
        assert_eq!(a.total, b.total, "height");
    }

    /// Typing that adds and takes lines, placed again from the paragraph that changed (in
    /// slices over the next frames), ends where a placement from the start does.
    #[test]
    fn placed_again_from_a_paragraph_as_from_the_start() {
        let fb = FontBook::new();
        for page in [true, false] {
            let mut doc = book(700);
            let mut v = DocView::new();
            v.page_mode = page;
            v.view_h = 600.0;
            settle(&mut v, &doc, &fb);
            let mut seed = 12345u64;
            let mut rnd = |m: usize| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((seed >> 33) as usize) % m
            };
            for step in 0..80 {
                // Sometimes no time at all after the screen: the rest in the next frames; a
                // screen of many pages now and then.
                v.place_budget = if step % 2 == 0 { Duration::ZERO } else { Duration::from_millis(3) };
                v.view_h = if step % 5 == 1 { 4000.0 } else { 600.0 };
                let k = rnd(doc.paras.len());
                // Mostly typing on the screen; now and then somewhere else.
                v.scroll = if step % 4 == 3 { (rnd(1000) as f32 / 1000.0) * v.total.max(1.0) } else { (v.lys[k].first().copied().unwrap_or(0.0) - 100.0).max(0.0) };
                // The cursor goes to the paragraph (a placement from the start, once).
                doc.set_cursor(Pos::new(k, doc.paras[k].text.len()), false);
                doc.insert_text(" ");
                v.ensure(&doc, &fb, 820.0);
                for _ in 0..3 {
                let len = doc.paras[k].text.len();
                if step % 3 == 2 && len > 40 {
                    // Take a piece out.
                    let a = Pos::new(k, len - 30);
                    let a = Pos::new(k, (0..=a.o).rev().find(|&o| doc.paras[k].text.is_char_boundary(o)).unwrap());
                    doc.delete_range(a, Pos::new(k, len));
                } else {
                    doc.set_cursor(Pos::new(k, len), false);
                    doc.insert_text(&" mais".repeat(1 + rnd(20)));
                }
                v.ensure(&doc, &fb, 820.0);
                // A frame or two before the next key, sometimes none.
                for _ in 0..rnd(3) {
                    v.ensure(&doc, &fb, 820.0);
                }
                }
                {
                    settle(&mut v, &doc, &fb);
                    let mut fresh = DocView::new();
                    fresh.page_mode = page;
                    fresh.view_h = 600.0;
                    settle(&mut fresh, &doc, &fb);
                    same(&v, &fresh);
                }
            }
            println!("page={page}: started again {} times, went on {} times", v.resumes.0, v.resumes.1);
            assert!(v.resumes.0 > 20 && v.resumes.1 > 5, "{:?}", v.resumes);
        }
    }
}

#[cfg(test)]
mod resumed_while_laying_out {
    use super::*;

    /// A book pasted (laid out over many frames, estimated meanwhile) and typed in while it
    /// is being laid out: in the end, where a layout of all of it at once puts it.
    #[test]
    fn a_book_pasted_and_typed_in_ends_as_laid_out_at_once() {
        let fb = FontBook::new();
        let words = "uma duas palavras longas quebram linhas aqui e ali conforme o texto segue";
        let text: Vec<String> = (0..2500).map(|i| words.split(' ').cycle().take(3 + (i * 37) % 90).collect::<Vec<_>>().join(" ")).collect();
        for page in [true, false] {
            let mut doc = Doc::new();
            let mut v = DocView::new();
            v.page_mode = page;
            v.view_h = 600.0;
            v.ensure(&doc, &fb, 820.0);
            doc.insert_text(&text.join("\n"));
            v.ensure(&doc, &fb, 820.0);
            assert!(v.layout_pending, "laid out over frames");
            // In the middle, typing while it is laid out.
            let k = 1200;
            doc.set_cursor(Pos::new(k, doc.paras[k].text.len()), false);
            for i in 0..60 {
                doc.insert_text(if i % 7 == 6 { " uma palavra bem longa aqui" } else { " mais" });
                v.scroll = (v.lys[k].first().copied().unwrap_or(0.0) - 100.0).max(0.0);
                for _ in 0..3 {
                    std::thread::sleep(Duration::from_millis(3));
                    v.ensure(&doc, &fb, 820.0);
                }
            }
            while v.layout_pending || v.place_pending.is_some() {
                std::thread::sleep(Duration::from_millis(2));
                v.ensure(&doc, &fb, 820.0);
            }
            let mut fresh = DocView::new();
            fresh.page_mode = page;
            fresh.exact_only = true;
            fresh.view_h = 600.0;
            fresh.ensure(&doc, &fb, 820.0);
            assert!(!fresh.layout_pending);
            assert_eq!(v.lys, fresh.lys, "lines");
            assert_eq!(v.lat, fresh.lat, "columns");
            assert_eq!(v.para_page, fresh.para_page);
            assert_eq!(v.pages, fresh.pages);
            assert_eq!(v.total, fresh.total);
            assert_eq!(v.starts, fresh.starts);
            println!("page={page}: started again {:?}", v.resumes);
        }
    }
}

#[cfg(test)]
mod perf_probe {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn zoom_step_timing() {
        let fb = FontBook::new();
        let line = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation.";
        let mut doc = Doc::new();
        doc.insert_text(&(0..600).map(|i| format!("{i} {line}")).collect::<Vec<_>>().join("\n"));
        for page in [true, false] {
            let mut v = DocView::new();
            v.page_mode = page;
            v.view_h = 700.0;
            let settle = |v: &mut DocView, w: f32| {
                v.ensure(&doc, &fb, w);
                while v.layout_pending {
                    v.ensure(&doc, &fb, w);
                }
            };
            settle(&mut v, 900.0);
            let t = Instant::now();
            v.ensure(&doc, &fb, 900.0 / 1.1);
            let first = t.elapsed();
            settle(&mut v, 900.0 / 1.1);
            println!("page={page}: páginas {} primeiro quadro {first:?} tudo {:?}", v.pages, t.elapsed());
        }
    }

    /// One full placement of a book (80 000 paragraphs, about 3.6 million words) in pages.
    #[test]
    #[ignore]
    fn place_book_timing() {
        let fb = FontBook::new();
        let line = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud exercitation ullamco laboris nisi.";
        let mut doc = Doc::new();
        doc.insert_text(&(0..80000).map(|i| format!("{i} {line} {line}")).collect::<Vec<_>>().join("\n"));
        let mut v = DocView::new();
        v.page_mode = true;
        v.view_h = 700.0;
        v.exact_only = true;
        v.ensure(&doc, &fb, 900.0);
        let order = doc.note_order();
        for _ in 0..3 {
            let t = Instant::now();
            v.place(&doc, 900.0, &order);
            println!("páginas {} disposição {:?}", v.pages, t.elapsed());
        }
        // Typing at the middle: a line more now and then.
        v.scroll = v.lys[40000][0];
        doc.set_cursor(Pos::new(40000, 5), false);
        doc.insert_text(" ");
        v.ensure(&doc, &fb, 900.0);
        let mut worst = std::time::Duration::ZERO;
        let mut frames = 0;
        for _ in 0..40 {
            doc.insert_text("palavra ");
            let t = Instant::now();
            v.ensure(&doc, &fb, 900.0);
            worst = worst.max(t.elapsed());
            while v.place_pending.is_some() {
                let t = Instant::now();
                v.ensure(&doc, &fb, 900.0);
                worst = worst.max(t.elapsed());
                frames += 1;
            }
        }
        println!("digitando: pior quadro {worst:?}, quadros de continuação {frames}, retomadas {:?}", v.resumes);
    }

    #[test]
    #[ignore]
    fn paste_timing() {
        let fb = FontBook::new();
        let line = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore. ";
        for (name, text) in [("200 KB", (0..2000).map(|_| line).collect::<Vec<_>>().join("\n")), ("2 MB", (0..20000).map(|_| line).collect::<Vec<_>>().join("\n")), ("1 parágrafo 60k", line.repeat(600))] {
            let mut doc = Doc::new();
            let mut v = DocView::new();
            v.view_h = 600.0;
            v.ensure(&doc, &fb, 800.0);
            let t = Instant::now();
            doc.insert_text(&text);
            v.ensure(&doc, &fb, 800.0);
            let first = t.elapsed();
            let mut frames = 1;
            while v.layout_pending {
                v.ensure(&doc, &fb, 800.0);
                frames += 1;
            }
            let all = t.elapsed();
            // The caret must be on a real line after the first frame.
            println!("{name}: primeiro quadro {first:?}, pronto em {frames} quadros ({all:?}), altura {:.0}", v.total);
        }
    }
}

#[cfg(test)]
mod table_layout {
    use super::*;
    use crate::rich::{CellProps, RowProps};

    /// A table of `rows` × `cols` with the text of each cell, laid out on A4 pages.
    fn table(rows: usize, cols: usize, text: &dyn Fn(usize, usize) -> String) -> Doc {
        let mut d = Doc::new();
        crate::table::insert(&mut d, rows, cols);
        for r in (0..rows).rev() {
            for c in (0..cols).rev() {
                let t = text(r, c);
                if !t.is_empty() {
                    d.set_cursor(Pos::new(r * cols + c, 0), false);
                    d.insert_text(&t);
                }
            }
        }
        d
    }

    fn laid(d: &Doc) -> DocView {
        let fb = FontBook::new();
        let mut v = DocView::new();
        v.page_mode = true;
        v.exact_only = true;
        v.ensure(d, &fb, d.page.width + 2.0 * GAP);
        v
    }

    fn set_vmerge(d: &mut Doc, para: usize, m: VMerge) {
        d.paras[para].style.cell.as_mut().unwrap().vmerge = m;
        d.paras[para].ver += 1;
    }

    #[test]
    fn vertical_merge_spans_rows_and_grows_the_last() {
        let long = "uma linha bem comprida que quebra em várias linhas dentro da célula estreita ".repeat(4);
        let mut d = table(3, 2, &|r, c| if (r, c) == (0, 0) { long.clone() } else { format!("{r}{c}") });
        set_vmerge(&mut d, 0, VMerge::Start);
        set_vmerge(&mut d, 2, VMerge::Continue);
        let v = laid(&d);
        let t = &v.tables[0];
        let (h0, h1, h2) = (t.rows[0].1, t.rows[1].1, t.rows[2].1);
        let merged = t.boxes.iter().find(|b| b.row == 0 && b.col == 0).unwrap();
        assert!((merged.h - (h0 + h1)).abs() < 0.01, "the merged cell covers rows 0 and 1");
        assert!(!t.boxes.iter().any(|b| b.row == 1 && b.col == 0), "the cell going on from above is not drawn");
        // Its text needs more than one plain row: the second row grew to hold it.
        assert!(h1 > h2 + 1.0, "row 1 ({h1}) grew past a plain row ({h2})");
        let needed: f32 = v.cache[&d.paras[0].id].h + 2.0 * CELL_PAD;
        assert!(merged.h + 0.01 >= needed);
    }

    #[test]
    fn horizontal_merge_and_cell_look() {
        let mut d = table(2, 3, &|r, c| format!("{r}{c}"));
        // Merge the first row's three cells.
        d.anchor = Pos::new(0, 0);
        d.cursor = Pos::new(2, 1);
        crate::table::merge(&mut d);
        let id = d.paras[0].style.cell.unwrap().table;
        let p = d.tables.get_mut(&id).unwrap();
        p.cells.insert((1, 1), CellProps { shading: Some([255, 230, 150, 255]), valign: VAlign::Bottom, ..CellProps::default() });
        p.rows = vec![RowProps::default(), RowProps { height: Some(60.0), exact: true, ..RowProps::default() }];
        let v = laid(&d);
        let t = &v.tables[0];
        let wide = t.boxes.iter().find(|b| b.row == 0).unwrap();
        assert_eq!((wide.col, wide.span), (0, 3));
        assert!((t.rows[1].1 - 60.0).abs() < 0.01, "exact row height");
        // Bottom-aligned text sits low in its 60 pt row.
        let q = (0..d.paras.len()).find(|&k| d.paras[k].style.cell.is_some_and(|c| c.row == 1 && c.col == 1)).unwrap();
        let top_of_text = v.lys[q][0];
        assert!(top_of_text > t.rows[1].0 + 30.0, "bottom aligned: {top_of_text} in a row from {}", t.rows[1].0);
    }

    #[test]
    fn header_row_repeats_on_each_page() {
        let mut d = table(80, 2, &|r, c| if r == 0 { ["Número", "Descrição"][c].to_string() } else { format!("linha {r}") });
        let id = d.paras[0].style.cell.unwrap().table;
        d.tables.get_mut(&id).unwrap().rows = vec![RowProps { header: true, ..RowProps::default() }];
        let v = laid(&d);
        let t = &v.tables[0];
        assert!(v.pages >= 2);
        assert_eq!(t.repeats.len(), v.pages - 1, "once on every page after the first");
        // The first row on page 2 starts right below the repeated header.
        let header_h = t.rows[0].1;
        let page2_top = v.page_top(1) + d.page.margin_top;
        let first_on_2 = t.rows.iter().find(|r| r.0 >= page2_top - 0.5).unwrap();
        assert!((first_on_2.0 - (page2_top + header_h)).abs() < 0.01);
        assert!((t.rows[0].0 + t.repeats[0].0 - page2_top).abs() < 0.01, "the header drawn at the top of page 2");
    }

    /// The borders' width goes into the row (both lines from an ODF file or the Editor's own,
    /// only the one above from a Word file but in the last row).
    #[test]
    fn cell_borders_add_to_the_row() {
        let mut d = table(3, 1, &|r, _| format!("linha {r}"));
        let id = d.paras[0].style.cell.unwrap().table;
        let set = |d: &mut Doc, w: f32| {
            let b = crate::rich::Border { width: w, color: [0, 0, 0, 255], style: crate::rich::BorderStyle::Single };
            let t = d.tables.get_mut(&id).unwrap();
            t.borders = false;
            for r in 0..3 {
                t.cells.insert((r, 0), CellProps { borders: [Some(b); 4], margins: Some([2.0; 4]), ..CellProps::default() });
            }
        };
        set(&mut d, 0.0);
        let thin: Vec<f32> = laid(&d).tables[0].rows.iter().map(|r| r.1).collect();
        set(&mut d, 2.0);
        let rows: Vec<f32> = laid(&d).tables[0].rows.iter().map(|r| r.1).collect();
        for (a, b) in thin.iter().zip(&rows) {
            assert!((b - a - 4.0).abs() < 0.01, "{thin:?} {rows:?}");
        }
        d.origin = Some(std::rc::Rc::new(crate::preserve::Origin { format: crate::preserve::Format::Docx, package: Default::default() }));
        let word: Vec<f32> = laid(&d).tables[0].rows.iter().map(|r| r.1).collect();
        assert!((word[0] - thin[0] - 2.0).abs() < 0.01 && (word[2] - thin[2] - 4.0).abs() < 0.01, "{word:?}");
    }

    /// Writes a PDF of a table with both merges, shading and a header row to
    /// `$GLOVE_TABLE_PDF`, to look at.
    #[test]
    #[ignore]
    fn table_pdf_to_look_at() {
        let Some(out) = std::env::var_os("GLOVE_TABLE_PDF") else { return };
        let mut d = table(6, 3, &|r, c| match (r, c) {
            (0, _) => ["Produto", "Detalhe", "Preço"][c].to_string(),
            (1, 0) => "Mesclada na vertical por três linhas".into(),
            (_, 2) => format!("{},00", r * 7),
            _ => format!("linha {r} coluna {c}"),
        });
        set_vmerge(&mut d, 3, VMerge::Start);
        set_vmerge(&mut d, 6, VMerge::Continue);
        set_vmerge(&mut d, 9, VMerge::Continue);
        d.anchor = Pos::new(15, 0);
        d.cursor = Pos::new(16, 1);
        crate::table::merge(&mut d);
        let id = d.paras[0].style.cell.unwrap().table;
        let t = d.tables.get_mut(&id).unwrap();
        t.rows = vec![RowProps { header: true, ..RowProps::default() }];
        for c in 0..3u16 {
            t.cells.insert((0, c), CellProps { shading: Some([42, 96, 153, 255]), ..CellProps::default() });
            for r in [2u16, 4] {
                t.cells.insert((r, c), CellProps { shading: Some([222, 230, 239, 255]), ..CellProps::default() });
            }
        }
        t.cells.insert((1, 0), CellProps { shading: Some([255, 240, 200, 255]), valign: VAlign::Middle, ..CellProps::default() });
        let fb = FontBook::new();
        std::fs::write(out, crate::view::export_pdf(&d, &fb, "Tabela")).unwrap();
    }
}


#[cfg(test)]
mod section_layout {
    use super::*;
    use crate::rich::{Columns, PageSetup, Section, SectionStart};
    use std::rc::Rc;

    /// `n` one-line paragraphs ("p0", "p1", …) with no space between them.
    fn lines(n: usize) -> Doc {
        let text: Vec<String> = (0..n).map(|i| format!("p{i}")).collect();
        let ps = ParaStyle { space_before: 0.0, space_after: 0.0, ..ParaStyle::default() };
        Doc::from_plain(&text.join("\n"), Rc::new(CharStyle::default()), ps)
    }

    fn landscape() -> PageSetup {
        let p = PageSetup::default();
        PageSetup { width: p.height, height: p.width, ..p }
    }

    fn laid(d: &Doc) -> DocView {
        let fb = FontBook::new();
        let mut v = DocView::new();
        v.page_mode = true;
        v.exact_only = true;
        let w = d.sections().iter().map(|s| s.page.width).fold(0.0, f32::max);
        v.ensure(d, &fb, w + 2.0 * GAP);
        v
    }

    fn sheet_of(v: &DocView, p: usize) -> usize {
        v.bands[v.lat[p][0].band as usize].sheet
    }

    /// Portrait text, then a landscape section in two columns: the sheets change paper, the
    /// text runs down the first column and on into the second, and the third column's worth
    /// goes to a new landscape sheet.
    #[test]
    fn portrait_then_landscape_in_two_columns() {
        let fb = FontBook::new();
        let probe = lines(1);
        let h = layout_para(&probe.paras[0], 100.0, &fb, &NoteNums::new()).h;
        let land = landscape();
        let room = land.height - land.margin_top - land.margin_bottom;
        let per_col = (room / h).floor() as usize;
        // 3 portrait paragraphs, then two full columns and 3 lines more.
        let mut d = lines(3 + 2 * per_col + 3);
        d.paras[2].style.section_end = Some(Rc::new(Section::default()));
        d.page = land.clone();
        d.section = Section { columns: Columns { count: 2, gap: 36.0, separator: true }, start: SectionStart::NewPage, ..Section::default() };
        let v = laid(&d);
        assert_eq!(v.pages, 3, "one portrait sheet and two landscape ones");
        assert!(v.sheets[0].setup.height > v.sheets[0].setup.width, "the first sheet is portrait");
        assert!(v.sheets[1].setup.width > v.sheets[1].setup.height && v.sheets[2].setup.width > v.sheets[2].setup.height, "then landscape");
        assert!(v.sheets[1].first && !v.sheets[2].first);
        // Section 2 begins on sheet 1 at the top of its first column.
        assert_eq!(sheet_of(&v, 3), 1);
        assert_eq!(v.lat[3][0].col, 0);
        assert!((v.lys[3][0] - (v.sheets[1].top + land.margin_top)).abs() < 0.01);
        // The second column of sheet 1 starts at the top too, to the right.
        let second = 3 + per_col;
        assert_eq!((sheet_of(&v, second), v.lat[second][0].col), (1, 1), "the column after a full one");
        assert!((v.lys[second][0] - v.lys[3][0]).abs() < 0.01);
        let colw = (land.width - land.margin_left - land.margin_right - 36.0) / 2.0;
        assert!((v.lat[second][0].dx - v.lat[3][0].dx - (colw + 36.0)).abs() < 0.01);
        assert!((v.para_w[3] - colw).abs() < 0.01, "paragraphs as wide as a column");
        // The last three lines on the next sheet.
        let n = d.paras.len();
        assert!((n - 3..n).all(|p| sheet_of(&v, p) == 2 && v.lat[p][0].col == 0));
        // A click in the second column finds its paragraph.
        let c = v.caret(&d, &fb, Pos::new(second + 1, 0));
        assert_eq!(v.hit(&d, &fb, c.x + 1.0, c.y + 1.0).p, second + 1);
        // The PDF has the two papers.
        let pdf = String::from_utf8_lossy(&crate::view::export_pdf(&d, &fb, "Seções")).to_string();
        assert!(pdf.contains("/MediaBox [0 0 595.28 841.89]") && pdf.contains("/MediaBox [0 0 841.89 595.28]"), "portrait and landscape pages");
    }

    /// Two columns followed by a continuous section: the columns share the text evenly and
    /// the next section goes on below the longer of them, on the same sheet.
    #[test]
    fn columns_before_a_continuous_section_are_balanced() {
        let mut d = lines(11);
        d.paras[9].style.section_end = Some(Rc::new(Section { columns: Columns { count: 2, gap: 36.0, separator: false }, ..Section::default() }));
        d.section = Section { start: SectionStart::Continuous, ..Section::default() };
        let v = laid(&d);
        assert_eq!(v.pages, 1);
        let in_col1 = (0..10).filter(|&p| v.lat[p][0].col == 1).count();
        assert_eq!(in_col1, 5, "ten lines, five in each column");
        let bottom = (0..10).map(|p| v.lys[p][0]).fold(0.0, f32::max);
        assert!(v.lys[10][0] > bottom, "the next section below the columns");
        assert_eq!(v.lat[10][0].dx, 0.0);
    }

    /// A section that must begin on an odd page leaves a blank sheet when it would fall on
    /// an even one.
    #[test]
    fn odd_page_section_skips_a_sheet() {
        let mut d = lines(2);
        d.paras[0].style.section_end = Some(Rc::new(Section::default()));
        d.section = Section { start: SectionStart::OddPage, ..Section::default() };
        let v = laid(&d);
        assert_eq!(v.pages, 3);
        assert_eq!(sheet_of(&v, 1), 2);
    }

    /// Writes a PDF with a portrait section, a landscape one in two columns with a line
    /// between them, a header story and a note to `$GLOVE_SECTIONS_PDF`, to look at.
    #[test]
    #[ignore]
    fn sections_pdf_to_look_at() {
        let Some(out) = std::env::var_os("GLOVE_SECTIONS_PDF") else { return };
        let words = "Texto corrido para encher as colunas e ver a quebra de uma para a outra. ";
        let mut text = vec!["Seção em retrato".to_string(), words.repeat(6)];
        for i in 0..14 {
            text.push(format!("{i}. {}", words.repeat(3)));
        }
        let mut d = Doc::from_plain(&text.join("\n"), Rc::new(CharStyle::default()), ParaStyle::default());
        d.paras[1].style.section_end = Some(Rc::new(Section::default()));
        let st = Rc::new(crate::rich::Story { paras: vec![Para::new("Cabeçalho da seção em paisagem", Rc::new(CharStyle { italic: true, ..CharStyle::default() }), ParaStyle::default())], part: None });
        d.page = landscape();
        d.section = Section { columns: Columns { count: 2, gap: 36.0, separator: true }, header: crate::rich::HfStories { default: Some(st), ..Default::default() }, ..Section::default() };
        d.set_cursor(Pos::new(3, 4), false);
        d.insert_note("Uma nota no rodapé da folha em paisagem.");
        let fb = FontBook::new();
        std::fs::write(out, crate::view::export_pdf(&d, &fb, "Seções")).unwrap();
    }
}

#[cfg(test)]
mod props_layout {
    use super::*;
    use crate::rich::{Anchor, Border, BorderStyle, Field, FieldKind, Image, ImageData, LineRule, ParaBorders, Wrap, NOTE_CHAR};
    use std::rc::Rc;

    fn laid(d: &Doc) -> DocView {
        let fb = FontBook::new();
        let mut v = DocView::new();
        v.page_mode = true;
        v.exact_only = true;
        v.ensure(d, &fb, d.page.width + 2.0 * GAP);
        v
    }

    fn doc(text: &str) -> Doc {
        Doc::from_plain(text, Rc::new(CharStyle::default()), ParaStyle::default())
    }

    /// LibreOffice Writer puts an ODT's endnotes on a page of their own; a Word file's go on
    /// after the text.
    #[test]
    fn odt_endnotes_on_a_page_of_their_own() {
        let mut d = doc("Texto com nota.");
        let id = d.insert_note("A nota de fim.");
        d.notes.iter_mut().find(|n| n.id == id).unwrap().endnote = true;
        assert_eq!(laid(&d).pages, 1);
        let pkg = crate::office::package::Package::default();
        d.origin = Some(Rc::new(crate::preserve::Origin { format: crate::preserve::Format::Odt, package: pkg.clone() }));
        assert_eq!(laid(&d).pages, 2);
        d.origin = Some(Rc::new(crate::preserve::Origin { format: crate::preserve::Format::Docx, package: pkg }));
        assert_eq!(laid(&d).pages, 1);
    }

    #[test]
    fn notes_in_table_cells_go_to_the_page_foot() {
        let mut d = doc("Célula com nota.");
        let id = d.insert_note("Nota na célula.");
        let cell = crate::rich::Cell { table: 1, row: 0, col: 0, span: 1, vmerge: crate::rich::VMerge::None };
        for p in d.paras.iter_mut() {
            p.style.cell = Some(cell);
        }
        let end = d.paras.last().unwrap().clone();
        d.paras.push(Para::new("depois", end.runs[0].style.clone(), ParaStyle::default()));
        let v = laid(&d);
        assert!(v.page_notes.first().is_some_and(|n| n.contains(&id)), "{:?}", v.page_notes);
    }

    /// With proportional spacing the last line on a page fits when its text does.
    #[test]
    fn proportional_last_line_fits_by_its_text() {
        let st = Rc::new(CharStyle::default());
        let ps = ParaStyle { line_spacing: 1.5, ..ParaStyle::default() };
        let fb = FontBook::new();
        let ln = layout_para(&Para::new("x", st.clone(), ps.clone()), 300.0, &fb, &NoteNums::new()).lines[0].clone();
        let n = 10;
        let mut d = doc("x");
        d.paras = (0..2 * n).map(|_| Para::new("x", st.clone(), ps.clone())).collect();
        // Room for n lines but the last one's spacing.
        d.page.height = d.page.margin_top + d.page.margin_bottom + n as f32 * ln.h - (ln.h - ln.text_h) / 2.0;
        let v = laid(&d);
        assert_eq!((v.para_page[n - 1], v.para_page[n]), (0, 1));
    }

    /// An ODF paragraph with `fo:break-after`: the next one starts a page.
    #[test]
    fn break_after_starts_the_next_page() {
        let mut d = doc("um\ndois");
        assert_eq!(laid(&d).pages, 1);
        let res = crate::preserve::Residue { format: Some(crate::preserve::Format::Odt), attrs: vec![("fo:break-after".into(), "page".into())], ..Default::default() };
        d.paras[0].style.residue = Some(Rc::new(res));
        let v = laid(&d);
        assert_eq!((v.pages, v.para_page[1]), (2, 1));
    }

    /// Footnotes numbered again on each page.
    #[test]
    fn footnotes_numbered_per_page() {
        let mut d = doc("um\ndois");
        d.set_cursor(Pos::new(0, 2), false);
        let a = d.insert_note("primeira");
        d.set_cursor(Pos::new(1, 4), false);
        let b = d.insert_note("segunda");
        d.paras[1].style.page_break_before = true;
        let v = laid(&d);
        assert_eq!((v.nums[&a], v.nums[&b]), (1, 2));
        d.notes_per_page = true;
        let v = laid(&d);
        assert_eq!((v.nums[&a], v.nums[&b]), (1, 1));
    }

    #[test]
    fn first_page_keeps_the_space_before() {
        let st = Rc::new(CharStyle::default());
        let ps = ParaStyle { space_before: 12.0, ..ParaStyle::default() };
        let mut d = doc("um");
        d.paras = vec![Para::new("um", st.clone(), ps.clone()), Para::new("dois", st, ParaStyle { page_break_before: true, ..ps })];
        let v = laid(&d);
        let top = |k: usize| v.sheets[k].top;
        assert!((v.lys[0][0] - top(0) - v.lys[1][0] + top(1) - 12.0).abs() < 0.01, "{} {}", v.lys[0][0] - top(0), v.lys[1][0] - top(1));
    }

    #[test]
    fn capitals_spacing_and_hidden_text_measure_as_drawn() {
        let fb = FontBook::new();
        let st = CharStyle::default();
        let w = |s: &CharStyle, t: &str| fb.measure(s, t);
        assert!((w(&CharStyle { caps: true, ..st.clone() }, "abc") - w(&st, "ABC")).abs() < 0.01, "caps measure as capitals");
        let small = w(&CharStyle { small_caps: true, ..st.clone() }, "Abc");
        let expect = w(&st, "A") + w(&CharStyle { size: st.size * crate::fontbook::SMALL_CAPS, ..st.clone() }, "BC");
        assert!((small - expect).abs() < 0.01, "small letters as smaller capitals: {small} vs {expect}");
        assert!((w(&CharStyle { spacing: 2.0, ..st.clone() }, "abc") - w(&st, "abc") - 6.0).abs() < 0.01, "two points after each letter");
        assert_eq!(w(&CharStyle { hidden: true, ..st.clone() }, "abc"), 0.0);
    }

    #[test]
    fn exact_and_at_least_line_heights() {
        let fb = FontBook::new();
        let st = Rc::new(CharStyle::default());
        let lay = |rule: LineRule| layout_para(&Para::new("uma linha", st.clone(), ParaStyle { line_rule: rule, ..ParaStyle::default() }), 300.0, &fb, &NoteNums::new());
        let natural = lay(LineRule::Multiple).lines[0].h;
        assert!((lay(LineRule::Exact(30.0)).lines[0].h - 30.0).abs() < 0.01);
        assert!((lay(LineRule::Exact(8.0)).lines[0].h - 8.0).abs() < 0.01, "exact cuts taller text");
        assert!((lay(LineRule::AtLeast(30.0)).lines[0].h - 30.0).abs() < 0.01);
        assert!((lay(LineRule::AtLeast(5.0)).lines[0].h - natural).abs() < 0.01, "at least: the text when taller");
        let l = lay(LineRule::Exact(30.0));
        let (_, desc) = fb.metrics(&st);
        assert!((l.lines[0].base - (30.0 - desc)).abs() < 0.01, "the text on the bottom of the line");
    }

    #[test]
    fn borders_add_room_and_shading_does_not() {
        let fb = FontBook::new();
        let st = Rc::new(CharStyle::default());
        let plain = layout_para(&Para::new("texto", st.clone(), ParaStyle::default()), 300.0, &fb, &NoteNums::new());
        let line = Border { width: 1.5, color: [0, 0, 0, 255], style: BorderStyle::Single };
        let b = ParaBorders { sides: [Some(line), None, Some(line), None], padding: [4.0, 0.0, 6.0, 0.0], between: None };
        let boxed = layout_para(&Para::new("texto", st.clone(), ParaStyle { borders: Some(Rc::new(b)), ..ParaStyle::default() }), 300.0, &fb, &NoteNums::new());
        assert!((boxed.h - plain.h - (1.5 + 4.0 + 1.5 + 6.0)).abs() < 0.01);
        assert!((boxed.lines[0].y - 5.5).abs() < 0.01, "the text below the top line and its padding");
        let shaded = layout_para(&Para::new("texto", st, ParaStyle { shading: Some([230, 230, 230, 255]), ..ParaStyle::default() }), 300.0, &fb, &NoteNums::new());
        assert!((shaded.h - plain.h).abs() < 0.01);
    }

    #[test]
    fn contextual_spacing_drops_the_space_between_same_style_paragraphs() {
        let mut d = doc("um\ndois\ntrês");
        for p in d.paras.iter_mut() {
            p.style.space_before = 10.0;
            p.style.space_after = 10.0;
        }
        let gap = |d: &Doc| {
            let v = laid(d);
            let l0 = &v.cache[&d.paras[0].id].lines[0];
            v.lys[1][0] - (v.lys[0][0] + l0.h)
        };
        assert!((gap(&d) - 20.0).abs() < 0.01);
        for p in d.paras.iter_mut() {
            p.style.contextual = true;
        }
        assert!(gap(&d).abs() < 0.01, "no space: {}", gap(&d));
    }

    /// `n` paragraphs of one line, the page holding `per` of them: (doc, lines per page).
    fn filler(extra: &str) -> (Doc, usize) {
        let fb = FontBook::new();
        let d0 = doc("x");
        let h = layout_para(&d0.paras[0], 300.0, &fb, &NoteNums::new()).h;
        let room = d0.page.height - d0.page.margin_top - d0.page.margin_bottom;
        let per = (room / h).floor() as usize;
        let text: Vec<String> = (0..per - 1).map(|i| format!("linha {i}")).collect();
        (doc(&format!("{}\n{extra}", text.join("\n"))), per)
    }

    #[test]
    fn a_heading_kept_with_the_next_goes_to_the_next_page() {
        // The last line of the page is a heading; the paragraph after it begins the next.
        let (mut d, per) = filler("Título\nTexto depois do título.");
        let heading = per - 1;
        let v = laid(&d);
        assert_eq!(v.para_page[heading], 0, "without keeping, the heading stays at the bottom");
        d.paras[heading].style.keep_next = true;
        let v = laid(&d);
        assert_eq!((v.para_page[heading], v.para_page[heading + 1]), (1, 1), "the heading goes along");
    }

    #[test]
    fn widows_orphans_and_lines_kept_together() {
        let long = "palavra ".repeat(60);
        let (mut d, per) = filler(&long);
        let last = per - 1;
        let fb = FontBook::new();
        let n_lines = layout_para(&d.paras[last], d.page.width - d.page.margin_left - d.page.margin_right, &fb, &NoteNums::new()).lines.len();
        assert!(n_lines >= 4);
        // One line fits at the bottom: alone it would be an orphan.
        let v = laid(&d);
        assert_eq!(v.para_page[last], 0);
        d.paras[last].style.orphans = 2;
        let v = laid(&d);
        assert_eq!(v.para_page[last], 1, "a single line is not left at the bottom");
        // Kept together: all on the next page.
        d.paras[last].style.orphans = 0;
        d.paras[last].style.keep_lines = true;
        let v = laid(&d);
        let pages: Vec<usize> = (0..n_lines).map(|li| v.page_of_line(last, li)).collect();
        assert!(pages.iter().all(|&p| p == 2), "{pages:?}");
        // Widows: a paragraph that would leave one line on the next page leaves two.
        let (mut d, per) = filler("");
        let fb2 = FontBook::new();
        let w = d.page.width - d.page.margin_left - d.page.margin_right;
        // Make the second-last paragraph take two of the remaining room and spill one line.
        let mut text = String::new();
        while layout_para(&Para::new(&text, Rc::new(CharStyle::default()), ParaStyle::default()), w, &fb2, &NoteNums::new()).lines.len() < 3 {
            text.push_str("palavra ");
        }
        let target = per - 2;
        d.paras[target] = Para::new(text.trim_end(), Rc::new(CharStyle::default()), ParaStyle::default());
        let v = laid(&d);
        let lines_on = |v: &DocView, page: usize| (0..v.lys[target].len()).filter(|&li| v.page_of_line(target, li) == page).count();
        assert_eq!((lines_on(&v, 1), lines_on(&v, 2)), (2, 1), "without control one line goes on");
        d.paras[target].style.widows = 2;
        let v = laid(&d);
        assert_eq!((lines_on(&v, 1), lines_on(&v, 2)), (1, 2), "two lines go on together");
    }

    #[test]
    fn page_field_shows_the_page_it_is_on() {
        let mut d = doc("um\ndois");
        d.paras[1].style.page_break_before = true;
        let field = Rc::new(CharStyle { field: Some(Rc::new(Field::new(FieldKind::Page, "PAGE", "1"))), ..CharStyle::default() });
        let mut ch = [0u8; 4];
        d.paras[1].text.push(NOTE_CHAR);
        d.paras[1].runs.push(crate::rich::Run { len: NOTE_CHAR.encode_utf8(&mut ch).len(), style: field.clone() });
        let v = laid(&d);
        let li = v.cache[&d.paras[1].id].lines.len() - 1;
        v.page_ctx.set(v.page_of_line(1, li));
        assert_eq!(v.field_label(&field).unwrap().1, "2");
        // Pages numbered from 7 (Word `w:pgNumType w:start`).
        d.section.page_start = Some(7);
        let v7 = laid(&d);
        assert_eq!((v7.page_number(0), v7.page_number(1)), (7, 8));
        let n = Field::new(FieldKind::NumPages, "NUMPAGES", "9");
        assert_eq!(n.shown(1, v.pages, "", ""), "2");
        assert_eq!(Field::new(FieldKind::Other, "REF x", "guardado").shown(1, 2, "", ""), "guardado", "fields it does not compute show the kept result");
        assert_eq!(Field::new(FieldKind::Date, "DATE", "01/01/2000").shown(1, 2, &v.date, ""), v.date, "the date is today's");
    }

    fn floating(wrap: Wrap) -> Doc {
        let mut d = doc(&"palavra ".repeat(120));
        let data = Rc::new(ImageData { id: 77, bytes: Vec::new(), jpeg: false, px: (100, 60) });
        let an = Anchor { wrap, dist: [0.0, 9.0, 0.0, 0.0], ..Anchor::default() };
        let img = Rc::new(CharStyle { image: Some(Image { data, w: 120.0, h: 60.0, src: None, anchor: Some(Rc::new(an)), frame: None }), ..CharStyle::default() });
        let p = &mut d.paras[0];
        let base = p.runs[0].style.clone();
        p.text.insert(0, NOTE_CHAR);
        let len = NOTE_CHAR.len_utf8();
        let rest = p.runs[0].len;
        p.runs = vec![crate::rich::Run { len, style: img }, crate::rich::Run { len: rest, style: base }];
        p.ver += 1;
        d
    }

    /// A header with an image: nothing changed, nothing laid out again (the image is not
    /// written out as text on every frame); the page or a header changed straight in the
    /// document (without `version`), laid out again; a NaN measure does not lay out on
    /// every frame.
    #[test]
    fn header_image_does_not_lay_out_every_frame() {
        let mut d = doc("texto");
        let data = Rc::new(ImageData { id: 78, bytes: vec![7; 200_000], jpeg: false, px: (100, 60) });
        let img = Rc::new(CharStyle { image: Some(Image { data, w: 50.0, h: 30.0, src: None, anchor: None, frame: None }), ..CharStyle::default() });
        let mut p = d.paras[0].clone();
        p.text = NOTE_CHAR.to_string();
        p.runs = vec![crate::rich::Run { len: NOTE_CHAR.len_utf8(), style: img }];
        d.section.header.default = Some(Rc::new(crate::rich::Story { paras: vec![p], part: None }));
        let fb = FontBook::new();
        let w = d.page.width + 2.0 * GAP;
        let mut v = laid(&d);
        // Laid out again = `title_page` copied from the document again.
        let redone = |v: &mut DocView, d: &Doc| {
            v.title_page = !d.title_page;
            v.ensure(d, &fb, w);
            v.title_page == d.title_page
        };
        assert!(!redone(&mut v, &d), "nothing changed");
        d.page.margin_top += 10.0;
        assert!(redone(&mut v, &d), "the page changed");
        assert!(!redone(&mut v, &d));
        d.header.left = "x".into();
        assert!(redone(&mut v, &d), "the header changed");
        std::rc::Rc::make_mut(d.section.header.default.as_mut().unwrap()).paras.clear();
        assert!(redone(&mut v, &d), "the header story changed");
        d.page.margin_left = f32::NAN;
        assert!(redone(&mut v, &d), "NaN");
        assert!(!redone(&mut v, &d), "NaN: not on every frame");
    }

    #[test]
    fn square_wrap_puts_the_lines_beside_the_image() {
        let d = floating(Wrap::Square);
        let v = laid(&d);
        assert_eq!(v.floats.len(), 1);
        let l = &v.cache[&d.paras[0].id];
        assert!(!l.excl.is_empty(), "laid out around the image");
        let top = v.lys[0][0] - l.lines[0].y;
        for (li, ln) in l.lines.iter().enumerate() {
            let y = v.lys[0][li] - top;
            let beside = y < 60.0 - 0.5;
            let x = ln.segs.iter().find(|s| s.style.image.is_none()).map_or(ln.x0, |s| s.x);
            if beside {
                assert!(x >= 129.0 - 0.01, "line {li} beside the image starts after it: {x}");
            } else {
                assert!(x < 1.0, "line {li} below the image starts at the margin: {x}");
            }
        }
    }

    #[test]
    fn top_and_bottom_wrap_pushes_the_lines_below() {
        let d = floating(Wrap::TopBottom);
        let v = laid(&d);
        let l = &v.cache[&d.paras[0].id];
        let top = v.lys[0][0] - l.lines[0].y;
        assert!(v.lys[0][0] - top >= 60.0 - 0.01, "the first line below the image");
        // Behind: the text does not move.
        let d = floating(Wrap::Behind);
        let v = laid(&d);
        let l = &v.cache[&d.paras[0].id];
        assert!(l.excl.is_empty() && l.lines[0].y < 1.0);
    }

    /// Writes a PDF with a floating image (square wrap), a bordered and shaded paragraph,
    /// small capitals and a page field to `$GLOVE_PROPS_PDF`, to look at.
    #[test]
    #[ignore]
    fn props_pdf_to_look_at() {
        let Some(out) = std::env::var_os("GLOVE_PROPS_PDF") else { return };
        let mut pm = glove_ui::paint::Pixmap::new(120, 80).unwrap();
        pm.fill(glove_ui::paint::Color::from_rgba8(42, 96, 153, 255));
        let real = Image::from_bytes(pm.encode_png().unwrap()).unwrap();
        let mut d = floating(Wrap::Square);
        if let Some(img) = Rc::make_mut(&mut d.paras[0].runs[0].style).image.as_mut() {
            img.data = real.data.clone();
        }
        let line = Border { width: 1.0, color: [42, 96, 153, 255], style: BorderStyle::Single };
        let mut boxed = Para::new("Parágrafo com borda e fundo, em versalete: Texto De Exemplo.", Rc::new(CharStyle { small_caps: true, spacing: 0.5, ..CharStyle::default() }), ParaStyle::default());
        boxed.style.borders = Some(Rc::new(ParaBorders { sides: [Some(line); 4], padding: [4.0; 4], between: None }));
        boxed.style.shading = Some([235, 241, 248, 255]);
        boxed.style.space_before = 12.0;
        d.paras.push(boxed);
        let field = Rc::new(CharStyle { field: Some(Rc::new(Field::new(FieldKind::Page, "PAGE", "1"))), ..CharStyle::default() });
        let mut pg = Para::new("Página ", Rc::new(CharStyle::default()), ParaStyle::default());
        pg.text.push(NOTE_CHAR);
        pg.runs.push(crate::rich::Run { len: NOTE_CHAR.len_utf8(), style: field });
        d.paras.push(pg);
        let fb = FontBook::new();
        std::fs::write(out, crate::view::export_pdf(&d, &fb, "Propriedades")).unwrap();
    }
}

#[cfg(test)]
mod pics_cache {
    use super::*;
    use crate::rich::ImageData;
    use std::rc::Rc;

    fn photo(w: u32, h: u32) -> Pixmap {
        let mut pm = Pixmap::new(w, h).unwrap();
        for (i, px) in pm.data_mut().chunks_mut(4).enumerate() {
            px.copy_from_slice(&[(i * 7) as u8, (i * 13) as u8, (i * 31) as u8, 255]);
        }
        pm
    }

    /// Começar da metade guardada dá o mesmo que começar da original (zoom passo a passo).
    #[test]
    fn metade_guardada_da_o_mesmo() {
        let src = photo(1000, 700);
        let mut base = None;
        for (w, h) in [(300, 210), (270, 189), (330, 231), (120, 84), (600, 420), (110, 77)] {
            let (a, _) = scale_pixmap(&src, None, w, h).unwrap();
            let (b, nb) = scale_pixmap(&src, base.take(), w, h).unwrap();
            assert_eq!(a.data(), b.data(), "{w}×{h}");
            base = nb;
        }
    }

    /// As apagadas saem; passado o limite, as usadas há mais tempo perdem a original
    /// (a cópia da tela fica), e a que está sendo desenhada nunca sai.
    #[test]
    fn limite_e_apagadas() {
        let big = Rc::new(photo(4096, 4096)); // 64 MB
        let datas: Vec<Rc<ImageData>> = (0..6).map(|i| Rc::new(ImageData { id: i, bytes: Vec::new(), jpeg: false, px: (4096, 4096) })).collect();
        let mut pics = HashMap::new();
        for (i, d) in datas.iter().enumerate() {
            pics.insert(d.id, Pic { data: Rc::downgrade(d), full: Some(big.clone()), failed: false, base: None, scaled: Some((10, 10, photo(10, 10))), used: i as u64 });
        }
        let gone = Rc::new(ImageData { id: 99, bytes: Vec::new(), jpeg: false, px: (1, 1) });
        pics.insert(99, Pic { data: Rc::downgrade(&gone), full: None, failed: false, base: None, scaled: None, used: 100 });
        drop(gone);
        trim_pics(&mut pics, 0);
        assert!(!pics.contains_key(&99));
        assert!(pics.values().map(Pic::bytes).sum::<usize>() <= PICS_MAX);
        assert!(pics[&0].full.is_some(), "a que está sendo desenhada fica");
        assert!(pics[&1].full.is_none() && pics[&1].scaled.is_some(), "a mais antiga perde só a original");
        assert!(pics[&5].full.is_some(), "a mais recente fica");
    }

    /// Várias fotos grandes passando de 256 MB: as mais antigas perdem só a original, e o
    /// zoom para menos sai da metade guardada (sem abrir os bytes, igual pixel por pixel);
    /// para mais além dela, precisa da original.
    #[test]
    fn zoom_para_menos_usa_a_metade_guardada() {
        let big = Rc::new(photo(2048, 2048)); // 16 MB
        let (scaled, base) = scale_pixmap(&big, None, 500, 500).unwrap();
        let base = base.expect("2048 → 1024 → 512");
        // Bytes vazios: se tentar abrir, falha (e `failed` acusa).
        let datas: Vec<Rc<ImageData>> = (0..20).map(|i| Rc::new(ImageData { id: i, bytes: Vec::new(), jpeg: false, px: (2048, 2048) })).collect();
        let mut pics = HashMap::new();
        for (i, d) in datas.iter().enumerate() {
            pics.insert(d.id, Pic { data: Rc::downgrade(d), full: Some(big.clone()), failed: false, base: Some(base.clone()), scaled: Some((500, 500, scaled.clone())), used: i as u64 });
        }
        trim_pics(&mut pics, 19);
        assert!(pics.values().map(Pic::bytes).sum::<usize>() <= PICS_MAX);
        assert_eq!(pics.len(), 20, "nenhuma saiu inteira");
        let p = pics.get_mut(&0).unwrap();
        assert!(p.full.is_none() && p.base.is_some() && p.scaled.is_some(), "a mais antiga guarda a metade e a cópia");
        assert!(p.fit(&datas[0], 450, 450));
        assert!(!p.failed && p.full.is_none(), "não abriu a original");
        assert_eq!(p.scaled.as_ref().unwrap().2.data(), scale_pixmap(&big, None, 450, 450).unwrap().0.data());
        assert!(!p.fit(&datas[0], 450, 450), "mesmo tamanho: nada a refazer");
        assert!(p.fit(&datas[0], 600, 600));
        assert!(p.failed, "maior que a metade: precisou abrir a original");
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;

    #[test]
    fn written_addresses_are_cut_out_of_the_run() {
        let d = Doc::from_plain("veja https://glove.dev/a. e www.exemplo.com, fim", Default::default(), Default::default());
        let p = &d.paras[0];
        let cuts = link_cuts(p, 0, p.text.len());
        let links: Vec<&str> = cuts.iter().filter(|c| c.2).map(|c| &p.text[c.0..c.1]).collect();
        assert_eq!(links, ["https://glove.dev/a", "www.exemplo.com"]);
        // The pieces cover the run, in order, with nothing twice.
        assert_eq!(cuts.first().unwrap().0, 0);
        assert_eq!(cuts.last().unwrap().1, p.text.len());
        assert!(cuts.windows(2).all(|w| w[0].1 == w[1].0));
        // A run that starts inside an address is still a link.
        assert_eq!(link_cuts(p, 10, 20), [(10, 20, true)]);
        assert!(link_cuts(p, 0, 4).iter().all(|c| !c.2));
    }
}

/// What a full layout went by (see `DocView::retype`).
struct Typed {
    w: u32,
    page_mode: bool,
    exact_only: bool,
    page_gen: u64,
    n: usize,
    vers: Vec<(u64, u64)>,
    /// The paragraph of the cursor (its id) and its style.
    cursor: Option<(u64, ParaStyle)>,
}

impl Typed {
    fn of(v: &DocView, doc: &Doc, area_w: f32) -> Self {
        let cursor = doc.paras.get(doc.cursor.p).map(|p| (p.id, p.style.clone()));
        Typed { w: area_w.to_bits(), page_mode: v.page_mode, exact_only: v.exact_only, page_gen: v.page_gen, n: doc.paras.len(), vers: doc.paras.iter().map(|p| (p.id, p.ver)).collect(), cursor }
    }
}

/// Where a placement starts again: the paragraph, and the flow there (sheet, height in it,
/// the longest column).
#[derive(Clone, Copy, Debug)]
struct Resume {
    at: usize,
    k: u32,
    y: f32,
    band_max: f32,
}
