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
const LAYOUT_SLICE: std::time::Duration = std::time::Duration::from_millis(12);
use crate::rich::{BorderStyle, CharStyle, Doc, Frag, HeaderFooter, PageSetup, Para, ParaStyle, Pos, TableProps, VAlign, VMerge};

/// Margens do texto no modo "ajustar à janela" (pontos).
const MARGIN_X: f32 = 24.0;
const MARGIN_Y: f32 = 14.0;
/// Limites do zoom e os degraus de Aumentar/Diminuir.
pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;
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
    /// Header rows (paragraphs `first..header_end`) drawn again this far down, on each page
    /// the table goes on to.
    repeats: Vec<f32>,
    header_end: usize,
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
    cache: HashMap<u64, ParaLayout>,
    /// Modo página (folhas com margens) ou ajustado à janela.
    pub page_mode: bool,
    /// Zoom que faz a folha caber na largura da janela.
    pub fit_width: bool,
    /// Topo de cada linha de cada parágrafo (pontos, no espaço do documento).
    lys: Vec<Vec<f32>>,
    /// Altura total do documento (pontos), largura da coluna de texto e onde ela começa.
    total: f32,
    width: f32,
    col_x: f32,
    /// Modo página: o papel, quantas folhas e onde fica a folha (x, pontos).
    page: PageSetup,
    pages: usize,
    page_x: f32,
    /// Notas: número de cada uma, a diagramação delas e quais vão em cada folha.
    nums: NoteNums,
    note_lays: HashMap<u32, (String, f32, Para, ParaLayout)>,
    page_notes: Vec<Vec<u32>>,
    /// Modo janela: as notas no fim do texto (número interno e topo).
    endnotes: Vec<(u32, f32)>,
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
}

/// Uma imagem do documento já aberta.
struct Pic {
    full: Option<std::rc::Rc<Pixmap>>,
    /// Reduzida para o último tamanho desenhado (largura e altura em pixels).
    scaled: Option<(u32, u32, Pixmap)>,
}

/// Reduz a imagem para `w` × `h` pixels (pela metade várias vezes e depois o
/// resto, para não serrilhar uma foto grande).
fn scale_pixmap(src: &Pixmap, w: u32, h: u32) -> Option<Pixmap> {
    let mut cur: Option<Pixmap> = None;
    loop {
        let s = cur.as_ref().unwrap_or(src);
        let half = s.width() / 2 >= w && s.height() / 2 >= h;
        let (tw, th) = if half { (s.width() / 2, s.height() / 2) } else { (w, h) };
        let mut out = Pixmap::new(tw.max(1), th.max(1))?;
        let t = tiny_skia::Transform::from_scale(tw.max(1) as f32 / s.width() as f32, th.max(1) as f32 / s.height() as f32);
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        out.draw_pixmap(0, 0, s.as_ref(), &paint, t, None);
        cur = Some(out);
        if !half {
            return cur;
        }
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
        Self { layer: 0xd0c, enter_next_row: false, scroll: 0.0, hscroll: 0.0, doc_w: 0.0, zoom: 1.0, cache: HashMap::new(), page_mode: false, fit_width: false, lys: Vec::new(), total: 0.0, width: 0.0, col_x: MARGIN_X, page: PageSetup::default(), pages: 1, page_x: GAP, nums: NoteNums::new(), note_lays: HashMap::new(), page_notes: Vec::new(), endnotes: Vec::new(), header: HeaderFooter::default(), footer: HeaderFooter::default(), title_page: false, page_num: Default::default(), base_family: String::new(), title: String::new(), date: today(), edit_note: None, edit_hf: None, edit_toc: false, labels: Vec::new(), para_page: Vec::new(), para_x: Vec::new(), para_w: Vec::new(), tables: Vec::new(), col_drag: None, reveal: false, want_x: None, dragging: false, last_click: None, pasting: false, pics: Default::default(), img_drag: None, origin: (0.0, 0.0), view_h: 800.0, layout_pending: false, exact_only: false, ensured: None }
    }

    fn lay<'a>(&'a self, p: &Para) -> &'a ParaLayout {
        &self.cache[&p.id]
    }

    /// Topo de cada folha (pontos).
    fn page_top(&self, k: usize) -> f32 {
        GAP + k as f32 * (self.page.height + GAP)
    }

    /// Diagrama o que mudou e põe cada linha no lugar (numa coluna ou em folhas).
    /// `area_w` = largura da área em pontos.
    fn ensure(&mut self, doc: &Doc, fb: &FontBook, area_w: f32) {
        // Nothing it depends on changed (the document, the width, the page view): the
        // lines are where they were. Going over the whole document on every frame (all the
        // paragraphs, lists, tables and the place of every line) took most of a frame.
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (doc.version, area_w.to_bits(), self.page_mode, self.exact_only, doc.paras.len(), doc.title_page).hash(&mut h);
            format!("{:?}{:?}{:?}{:?}", doc.page, doc.header, doc.footer, doc.page_num).hash(&mut h);
            h.finish()
        };
        if !self.layout_pending && self.ensured == Some(key) {
            return;
        }
        self.ensured = Some(key);
        self.page = doc.page.clone();
        self.header = doc.header.clone();
        self.footer = doc.footer.clone();
        self.title_page = doc.title_page;
        self.page_num = doc.page_num.clone();
        self.base_family = doc.paras[0].runs[0].style.family.clone();
        let pg = &self.page;
        let width = if self.page_mode { pg.width - pg.margin_left - pg.margin_right } else { area_w - 2.0 * MARGIN_X }.max(60.0);
        self.width = width;
        // Números das notas: mudou a ordem, as marcas mudam de largura.
        let order = doc.note_order();
        let nums: NoteNums = order.iter().enumerate().map(|(i, id)| (*id, i + 1)).collect();
        if nums != self.nums {
            self.nums = nums;
            self.cache.retain(|_, l| l.ver == 0);
        }
        // Tabelas: cada célula com a sua largura (as colunas pelas frações da tabela).
        let n = doc.paras.len();
        self.para_x = vec![0.0; n];
        self.para_w = vec![width; n];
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
            let mut bounds = vec![props.indent];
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
            self.tables.push(TableGeo { id: c0.table, bounds, rows: Vec::new(), first: i, end, props, boxes: Vec::new(), repeats: Vec::new(), header_end: i });
            i = end;
        }
        let stale: Vec<usize> = (0..n)
            .filter(|&k| {
                let p = &doc.paras[k];
                !self.cache.get(&p.id).is_some_and(|l| l.ver == p.ver && (l.width - self.para_w[k]).abs() < 0.01)
            })
            .collect();
        // A big change (pasting a long text): estimated first, laid out for real below
        // (near the screen now, the rest over the next frames).
        let estimate = !self.exact_only && stale.iter().map(|&k| doc.paras[k].text.len()).sum::<usize>() > BIG_CHANGE;
        for k in stale {
            let p = &doc.paras[k];
            let w = self.para_w[k];
            let l = if estimate { estimate_para(p, w, fb) } else { layout_para(p, w, fb, &self.nums) };
            self.cache.insert(p.id, l);
        }
        // O texto das notas, diagramado em letra menor.
        let note_style = std::rc::Rc::new(CharStyle { size: 9.0, family: self.base_family.clone(), ..CharStyle::default() });
        for (i, id) in order.iter().enumerate() {
            let text = format!("{}. {}", i + 1, doc.note_text(*id).unwrap_or(""));
            let fresh = self.note_lays.get(id).is_some_and(|(t, w, _, _)| *t == text && (*w - width).abs() < 0.01);
            if !fresh {
                let para = Para::new(&text, note_style.clone(), ParaStyle { space_after: 2.0, ..ParaStyle::default() });
                let lay = layout_para(&para, width, fb, &NoteNums::new());
                self.note_lays.insert(*id, (text, width, para, lay));
            }
        }
        self.note_lays.retain(|id, _| order.contains(id));
        // Marcadores e números das listas.
        self.labels = crate::lists::labels(doc);
        self.place(doc, area_w, &order);
        // A big paste: the paragraphs near the screen and the cursor are laid out now,
        // the rest a slice per frame (the estimates are placed meanwhile).
        let slice = if self.exact_only { None } else { Some(LAYOUT_SLICE) };
        if self.finish_layout(doc, fb, slice) {
            self.place(doc, area_w, &order);
        }
        // Esquece os parágrafos que não existem mais (de vez em quando).
        if self.cache.len() > doc.paras.len() * 2 + 64 {
            let ids: std::collections::HashSet<u64> = doc.paras.iter().map(|p| p.id).collect();
            self.cache.retain(|k, _| ids.contains(k));
        }
    }

    /// Lays out for real the paragraphs that are only estimated: always those near the
    /// screen and around the cursor; the others while `budget` lasts (None = all).
    /// True if something changed (the lines must be placed again).
    fn finish_layout(&mut self, doc: &Doc, fb: &FontBook, budget: Option<std::time::Duration>) -> bool {
        let n = doc.paras.len();
        let est = |v: &Self, k: usize| v.cache.get(&doc.paras[k].id).is_some_and(|l| l.estimated);
        if !(0..n).any(|k| est(self, k)) {
            self.layout_pending = false;
            return false;
        }
        let t0 = Instant::now();
        let view_top = self.scroll / self.zoom.max(0.01);
        let vh = self.view_h.max(200.0);
        // Near the screen (by the current placement)...
        let mut must: Vec<usize> = (0..n).filter(|&k| self.lys.get(k).and_then(|ys| ys.first()).is_some_and(|&y| y >= view_top - vh && y <= view_top + 2.0 * vh)).collect();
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
        let mut changed = false;
        let mut lay = |v: &mut Self, k: usize| {
            if est(v, k) {
                let p = &doc.paras[k];
                let l = layout_para(p, v.para_w[k], fb, &v.nums);
                v.cache.insert(p.id, l);
                changed = true;
            }
        };
        for &k in &must {
            lay(self, k);
        }
        for k in 0..n {
            if budget.is_some_and(|b| t0.elapsed() >= b) {
                break;
            }
            lay(self, k);
        }
        self.layout_pending = (0..n).any(|k| est(self, k));
        changed
    }

    /// Puts every line in its place (in a column or on pages), from the layouts in the
    /// cache (exact or estimated).
    fn place(&mut self, doc: &Doc, area_w: f32, order: &[u32]) {
        let n = doc.paras.len();
        let pg = self.page.clone();
        let pg = &pg;
        let note_h = |id: &u32, lays: &HashMap<u32, (String, f32, Para, ParaLayout)>| lays.get(id).map_or(0.0, |l| l.3.h);
        self.para_page = vec![0; n];
        self.lys = vec![Vec::new(); n];
        let paged = self.page_mode;
        if paged {
            // Folhas centralizadas; o texto corre de uma para a outra pelas linhas.
            self.page_x = ((area_w - pg.width) / 2.0).max(GAP);
            self.col_x = self.page_x + pg.margin_left;
        } else {
            self.col_x = MARGIN_X;
        }
        let room = if paged { (pg.height - pg.margin_top - pg.margin_bottom).max(40.0) } else { f32::INFINITY };
        let (mt, ph) = (pg.margin_top, pg.height);
        let top = |k: usize| if paged { GAP + k as f32 * (ph + GAP) + mt } else { MARGIN_Y };
        let (mut page, mut y) = (0usize, 0.0f32);
        // Notas de cada folha e a altura que elas ocupam na folha atual.
        let mut page_notes: Vec<Vec<u32>> = vec![Vec::new()];
        let mut notes_h = 0.0f32;
        let mut placed: Vec<u32> = Vec::new();
        let mut ti = 0usize;
        let mut i = 0usize;
        while i < n {
            let p = &doc.paras[i];
            if p.style.page_break_before && y > 0.0 && paged {
                page += 1;
                y = 0.0;
                notes_h = 0.0;
                page_notes.push(Vec::new());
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
                let pads = |row: u16, col: usize| props.cell(row, col as u16).and_then(|c| c.margins).map_or((CELL_PAD, CELL_PAD), |m| (m[0], m[2]));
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
                let mut repeats = Vec::new();
                let mut rows: Vec<(f32, f32, Vec<(usize, usize)>)> = Vec::new();
                let mut boxes = Vec::new();
                // Where the text of a vertical merge has got to, by grid column.
                let mut merge_y: HashMap<usize, f32> = HashMap::new();
                for ri in 0..rm.len() {
                    let row_h = rm[ri].h;
                    if paged && y + row_h > room && y > 0.0 {
                        page += 1;
                        y = 0.0;
                        notes_h = 0.0;
                        page_notes.push(Vec::new());
                        if n_header > 0 && ri >= n_header && header_h + row_h <= room {
                            repeats.push(top(page) - header_top);
                            y += header_h;
                        }
                    }
                    let row_top = top(page) + y;
                    if ri == 0 {
                        header_top = row_top;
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
                            self.lys[*q] = l.lines.iter().map(|ln| cy + ln.y).collect();
                            self.para_page[*q] = page;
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
                            boxes.push(CellBox { row: rm[ri].row, col: *col, span: *span, top: row_top, h: full });
                        }
                    }
                    rows.push((row_top, row_h, rm[ri].cells.iter().map(|cl| (cl.0, cl.1)).collect()));
                    y += row_h;
                }
                self.tables[ti].rows = rows;
                self.tables[ti].boxes = boxes;
                self.tables[ti].repeats = repeats;
                self.tables[ti].header_end = if n_header > 0 { header_end } else { i };
                y += TABLE_AFTER;
                ti += 1;
                i = end;
                continue;
            }
            let l = &self.cache[&p.id];
            let first_y = l.lines.first().map_or(0.0, |ln| ln.y);
            // O espaço antes do parágrafo some no topo da folha.
            if y > 0.0 || !paged {
                y += first_y;
            }
            let mut ys = Vec::with_capacity(l.lines.len());
            let mut first_page = None;
            for ln in &l.lines {
                // Notas que a linha traz: precisam caber no pé da mesma folha.
                let mut new: Vec<u32> = Vec::new();
                if paged {
                    for s in &ln.segs {
                        if let Some(id) = s.style.note {
                            if !placed.contains(&id) && !new.contains(&id) {
                                new.push(id);
                            }
                        }
                    }
                }
                let add = |notes_h: f32| new.iter().map(|id| note_h(id, &self.note_lays)).sum::<f32>() + if notes_h == 0.0 && !new.is_empty() { NOTE_SEP } else { 0.0 };
                if paged && y + ln.h + notes_h + add(notes_h) > room && y > 0.0 {
                    page += 1;
                    y = 0.0;
                    notes_h = 0.0;
                    page_notes.push(Vec::new());
                }
                ys.push(top(page) + y);
                first_page.get_or_insert(page);
                y += ln.h;
                notes_h += add(notes_h);
                placed.extend(new.iter().copied());
                page_notes[page].extend(new);
            }
            let last_end = l.lines.last().map_or(0.0, |ln| ln.y + ln.h);
            y += (l.h - last_end).max(0.0);
            self.lys[i] = ys;
            self.para_page[i] = first_page.unwrap_or(page);
            i += 1;
        }
        if paged {
            self.pages = page + 1;
            self.page_notes = page_notes;
            self.endnotes.clear();
            self.total = self.page_top(self.pages);
            self.doc_w = self.page.width + 2.0 * GAP;
        } else {
            self.pages = 1;
            self.page_notes.clear();
            // As notas vão no fim, depois de um fio.
            self.endnotes.clear();
            let mut y = MARGIN_Y + y;
            if !order.is_empty() {
                y += NOTE_SEP * 1.5;
                for id in order {
                    self.endnotes.push((*id, y));
                    y += note_h(id, &self.note_lays);
                }
            }
            self.total = y + MARGIN_Y;
            self.doc_w = area_w;
        }
    }

    /// Onde fica a posição (pontos, no espaço do documento).
    pub fn caret(&self, doc: &Doc, fb: &FontBook, pos: Pos) -> Caret {
        let p = &doc.paras[pos.p];
        let l = self.lay(p);
        let li = line_of(l, pos.o);
        let ln = &l.lines[li];
        Caret { x: self.col_x + self.para_x[pos.p] + x_of(p, l, fb, li, pos.o), y: self.lys[pos.p][li], h: ln.h }
    }

    /// Posição mais perto do ponto (pontos, no espaço do documento).
    pub fn hit(&self, doc: &Doc, fb: &FontBook, x: f32, y: f32) -> Pos {
        // Numa tabela: a célula pela linha e pela coluna.
        let rx = x - self.col_x;
        for t in &self.tables {
            for (row_i, (top, h, cells)) in t.rows.iter().enumerate() {
                if y < *top || y >= top + h {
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
        // O parágrafo: o último cuja primeira linha começa acima do ponto.
        let pi = self.lys.partition_point(|ys| ys.first().is_some_and(|&t| t <= y)).saturating_sub(1).min(doc.paras.len() - 1);
        let p = &doc.paras[pi];
        let l = self.lay(p);
        let ys = &self.lys[pi];
        let li = (0..l.lines.len()).find(|&i| y < ys[i] + l.lines[i].h).unwrap_or(l.lines.len() - 1);
        // Acima de tudo, no topo de uma folha: a primeira linha do parágrafo.
        Pos::new(pi, hit_line(p, l, fb, li, x - self.col_x - self.para_x[pi]))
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
        self.scroll = ((self.scroll + at.1) / old * new - at.1).max(0.0);
        self.hscroll = ((self.hscroll + at.0) / old * new - at.0).max(0.0);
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
        (((y - GAP) / (self.page.height + GAP)).floor().max(0.0) as usize).min(self.pages.saturating_sub(1))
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
                xs: t.bounds.iter().map(|b| self.origin.0 + (self.col_x + b) * z).collect(),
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
        let l = self.lay(p);
        for (li, ln) in l.lines.iter().enumerate() {
            if let Some(sg) = ln.segs.iter().find(|sg| sg.a == pos.o && sg.style.image.is_some()) {
                let h = img.h * sg.w / img.w.max(0.01);
                return Some((self.col_x + self.para_x[pos.p] + sg.x, self.lys[pos.p][li] + ln.base - h, sg.w, h));
            }
        }
        None
    }

    /// A imagem debaixo do ponto (pontos, no espaço do documento).
    fn image_at(&self, doc: &Doc, fb: &FontBook, x: f32, y: f32) -> Option<Pos> {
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
            return Pos::new(pos.p, hit_line(&doc.paras[pos.p], l, fb, target as usize, x - self.col_x - self.para_x[pos.p]));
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
        let sb_w = glove_ui::SCROLLBAR_W;
        // Ctrl + roda do mouse: zoom em volta do ponteiro (o ponto debaixo dele fica parado).
        let wheel0 = if enabled { ui.scroll_in(r) } else { 0.0 };
        let ctrl_zoom = wheel0 != 0.0 && ui.mods().ctrl;
        if ctrl_zoom {
            // Um dente da roda (15) = 10%.
            let k = (-wheel0 * 1.1f32.ln() / 15.0).exp();
            let pt = ui.pointer();
            self.zoom_around(self.zoom * k, (pt.0 - r.x, pt.1 - r.y));
        }
        // The pinch of two fingers on the touchpad: opening zooms in, closing zooms out.
        let pinch = ui.pinch_in(r);
        if pinch != 1.0 {
            let pt = ui.pointer();
            self.zoom_around(self.zoom * pinch, (pt.0 - r.x, pt.1 - r.y));
        }
        if self.page_mode && self.fit_width {
            self.zoom = ((r.w - sb_w) / (doc.page.width + 2.0 * GAP)).clamp(ZOOM_MIN, ZOOM_MAX);
        }
        let z = self.zoom;
        let width = (r.w - sb_w) / z;
        self.view_h = r.h / z;
        self.ensure(doc, fb, width);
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
        let inner = ui.scroll_area(r, &mut scroll, self.content_h().max(r.h), 30.0);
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
        if let Some(resp) = resp {
            if resp.pressed {
                let pt = ui.pointer();
                let (x, y) = to_doc(pt.0, pt.1, self.scroll);
                let rx = x - self.col_x;
                self.col_drag = self.tables.iter().find_map(|t| {
                    let inside = t.rows.iter().any(|(top, h, _)| y >= *top && y < top + h);
                    let k = (1..t.bounds.len() - 1).find(|&k| (t.bounds[k] - rx).abs() <= 3.0 / z)?;
                    inside.then_some((t.id, k))
                });
            }
        }
        if let Some((id, k)) = self.col_drag {
            if ui.mouse_down() {
                if ui.moved() {
                    if let Some(t) = self.tables.iter().find(|t| t.id == id) {
                        let pt = ui.pointer();
                        let (x, _) = to_doc(pt.0, pt.1, self.scroll);
                        let total = *t.bounds.last().unwrap();
                        let rx = (x - self.col_x).clamp(t.bounds[k - 1] + 12.0, t.bounds[k + 1] - 12.0);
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
                let (x, y) = to_doc(pt.0, pt.1, self.scroll);
                if let Some((at, img)) = doc.selected_image() {
                    if let Some((rx, ry, rw, rh)) = self.image_rect(doc, at) {
                        if (x - (rx + rw)).abs() <= 6.0 / z && (y - (ry + rh)).abs() <= 6.0 / z {
                            let _ = img;
                            self.img_drag = Some((at, rw, rh));
                        }
                    }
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
                // Clique duplo numa marca de nota: abre a nota.
                let at_note = {
                    let p = &doc.paras[pos.p];
                    p.style_after(pos.o).note.filter(|_| pos.o < p.text.len()).or(p.style_at(pos.o).note.filter(|_| pos.o > 0))
                };
                // Clique numa imagem: seleciona a imagem.
                let (dx, dy) = to_doc(pt.0, pt.1, self.scroll);
                let on_img = if ui.mods().shift { None } else { self.image_at(doc, fb, dx, dy) };
                match n {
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
                self.dragging = true;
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
        // A big paste still being laid out: another frame soon (a slice each).
        if self.layout_pending {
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
                    let k = ((c.y - GAP) / (self.page.height + GAP)).floor().max(0.0) as usize;
                    let pt = self.page_top(k);
                    if c.y - pt <= self.page.margin_top + 1.0 { (pt - GAP / 2.0) * z } else { top - 30.0 }
                } else if c.y <= MARGIN_Y + 1.0 {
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
            (z.to_bits(), hscroll.to_bits(), me.col_x.to_bits(), me.page_x.to_bits(), inner.w.to_bits(), active, me.page_mode, me.pages, glove_ui::paint::theme::dark()).hash(&mut h);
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
            for (id, (text, _, _, _)) in &me.note_lays {
                (id, text).hash(&mut h);
            }
            h.finish()
        };
        let (sel_a, sel_b) = docr.selection();
        let has_sel = docr.has_selection();
        let content_key = |top: f32, h: f32| {
            use std::hash::{Hash, Hasher};
            let mut k = std::collections::hash_map::DefaultHasher::new();
            base.hash(&mut k);
            let first = row_start(docr, me.lys.partition_point(|ys| ys.first().is_some_and(|&t| t * z - top < 0.0)).saturating_sub(1));
            for pi in first..docr.paras.len().min(me.lys.len()) {
                let ys = &me.lys[pi];
                if ys.first().is_some_and(|&t| t * z - top > h) {
                    break;
                }
                let p = &docr.paras[pi];
                (p.id, p.ver, ys.first().map(|y| y.to_bits()), me.para_x.get(pi).map(|v| v.to_bits()), me.para_w.get(pi).map(|v| v.to_bits()), me.labels.get(pi)).hash(&mut k);
                // How many lines and where the last one is (an estimated layout replaced by
                // the real one changes them, not the paragraph: the tile was left cut).
                (ys.len(), ys.last().map(|y| y.to_bits()), me.cache.get(&p.id).map(|l| l.estimated)).hash(&mut k);
                if has_sel && pi >= sel_a.p && pi <= sel_b.p {
                    ((sel_a.p == pi).then_some(sel_a.o), (sel_b.p == pi).then_some(sel_b.o)).hash(&mut k);
                }
            }
            k.finish()
        };
        ui.scroll_layer(me.layer, inner, scroll, me.content_h().max(inner.h), 128, content_key, |c: &mut Canvas, _: &glove_ui::paint::Fonts, top: f32, h: f32| {
            me.draw(c, docr, fb, (hscroll, top), inner.w, h, active, false);
        });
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

    /// Desenha uma linha (texto, marca-texto, sublinhado, tachado, marcas de nota).
    fn draw_line(&self, c: &mut Canvas, p: &Para, ln: &crate::layout::Line, offx: f32, ly: f32, fb: &FontBook) {
        let z = self.zoom;
        let base = ly + ln.base * z;
        for s in &ln.segs {
            let st = &s.style;
            let x = offx + s.x * z;
            if let Some(img) = &st.image {
                let h = img.h * s.w / img.w.max(0.01);
                self.draw_image(c, img, x, base - h * z, s.w * z, h * z);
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
            // Marca de nota: o número dela, em sobrescrito.
            let label = note_label(st, &self.nums);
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
            let face = fb.face(st);
            if s.w > s.nat + 0.01 && text.contains(' ') {
                // Justificado: cada palavra no seu lugar.
                face.draw(c, text.trim_end_matches(' '), x, base + shift, size, false, color);
            } else {
                face.draw(c, text, x, base + shift, size, false, color);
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

    /// Desenha a imagem em (x, y) com `w` × `h` (lógicos; a cópia reduzida é feita
    /// em pixels do aparelho e copiada direto, sem transformação).
    fn draw_image(&self, c: &mut Canvas, img: &crate::rich::Image, x: f32, y: f32, w: f32, h: f32) {
        let sc = c.scale;
        let (wp, hp) = ((w * sc).round().max(1.0) as u32, (h * sc).round().max(1.0) as u32);
        if wp > 8000 || hp > 8000 {
            return;
        }
        let mut pics = self.pics.borrow_mut();
        let pic = pics.entry(img.data.id).or_insert_with(|| Pic { full: glove_ui::image::decode_bytes(&img.data.bytes).ok().map(std::rc::Rc::new), scaled: None });
        let Some(full) = pic.full.clone() else {
            // Não abriu: um quadro cinza no lugar.
            c.fill_rect(x, y, w, h, &solid(rgba(220, 220, 224, 255)));
            c.stroke(rrect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 0.0), &solid(rgba(150, 150, 156, 255)), 1.0);
            return;
        };
        if !pic.scaled.as_ref().is_some_and(|(sw, sh, _)| *sw == wp && *sh == hp) {
            pic.scaled = scale_pixmap(&full, wp, hp).map(|p| (wp, hp, p));
        }
        if let Some((_, _, pm)) = &pic.scaled {
            c.blit_pixmap(pm, x, y);
        }
    }

    /// No modo página, o ponto (do documento) cai na faixa do cabeçalho (true) ou do
    /// rodapé de alguma folha? E em que terça parte (0 esquerda, 1 centro, 2 direita).
    pub fn hf_zone(&self, x: f32, y: f32) -> Option<(bool, usize)> {
        if !self.page_mode {
            return None;
        }
        let pg = &self.page;
        let k = ((y - GAP) / (pg.height + GAP)).floor();
        if k < 0.0 || k as usize >= self.pages {
            return None;
        }
        let yin = y - self.page_top(k as usize);
        let xin = x - self.page_x - pg.margin_left;
        if xin < -pg.margin_left || xin > self.width + pg.margin_right {
            return None;
        }
        let slot = ((xin / self.width.max(1.0)) * 3.0).floor().clamp(0.0, 2.0) as usize;
        if (0.0..pg.margin_top).contains(&yin) {
            Some((true, slot))
        } else if yin > pg.height - pg.margin_bottom && yin <= pg.height {
            Some((false, slot))
        } else {
            None
        }
    }

    /// Cabeçalho, rodapé e número de página de uma folha (topo da folha em `py`, pixels).
    fn draw_header_footer(&self, c: &mut Canvas, k: usize, px: f32, py: f32, fb: &FontBook) {
        if k == 0 && self.title_page {
            return;
        }
        let z = self.zoom;
        let pn = &self.page_num;
        for (top, hf) in [(true, &self.header), (false, &self.footer)] {
            let pn_here = pn.on && pn.top == top && (k > 0 || pn.first);
            if hf.is_empty() && !pn_here {
                continue;
            }
            let family = if hf.family.is_empty() { self.base_family.clone() } else { hf.family.clone() };
            let [r, g, b] = hf.color;
            let st = CharStyle { size: hf.size, color: [r, g, b, 255], family, bold: hf.bold, italic: hf.italic, ..CharStyle::default() };
            let face = fb.face(&st);
            let (asc, desc) = fb.metrics(&st);
            let x0 = px + (self.page.margin_left + hf.indent) * z;
            let w = (self.width - 2.0 * hf.indent).max(20.0) * z;
            let base = if top {
                py + (if hf.offset > 0.0 { hf.offset } else { self.page.margin_top / 2.0 + asc / 2.0 }) * z
            } else {
                py + (self.page.height - if hf.offset > 0.0 { hf.offset } else { self.page.margin_bottom / 2.0 - asc / 2.0 }) * z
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
            let (pw, ph) = (self.page.width * z, self.page.height * z);
            let px = self.page_x * z - hscroll;
            for k in 0..self.pages {
                let py = self.page_top(k) * z - scroll;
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
                    let total: f32 = NOTE_SEP + ids.iter().map(|id| self.note_lays.get(id).map_or(0.0, |l| l.3.h)).sum::<f32>();
                    let mut y = py + (self.page.height - self.page.margin_bottom - total) * z;
                    let x0 = px + self.page.margin_left * z;
                    c.fill_rect(x0, y + NOTE_SEP * 0.4 * z, self.width * z / 3.0, 1.0, &solid(rgba(60, 60, 66, 255)));
                    y += NOTE_SEP * z;
                    for id in ids {
                        if let Some((_, _, para, lay)) = self.note_lays.get(id) {
                            for ln in &lay.lines {
                                self.draw_line(c, para, ln, x0, y + ln.y * z, fb);
                            }
                            y += lay.h * z;
                        }
                    }
                }
            }
        } else {
            c.fill_rect(0.0, 0.0, view_w, view_h, &solid(rgba(255, 255, 255, 255)));
        }
        // Cell shading, under the text (also under the header rows drawn again).
        for t in &self.tables {
            for dy in std::iter::once(0.0).chain(t.repeats.iter().copied()) {
                for b in t.boxes.iter().filter(|b| dy == 0.0 || t.props.row(b.row).is_some_and(|r| r.header)) {
                    let Some(color) = t.props.cell(b.row, b.col as u16).and_then(|c| c.shading) else { continue };
                    let (y0, y1) = ((b.top + dy) * z - scroll, (b.top + dy + b.h) * z - scroll);
                    if y1 < 0.0 || y0 > view_h {
                        continue;
                    }
                    let x0 = off.0 + t.bounds[b.col.min(t.bounds.len() - 1)] * z;
                    let x1 = off.0 + t.bounds[(b.col + b.span).min(t.bounds.len() - 1)] * z;
                    c.fill_rect(x0, y0, x1 - x0, y1 - y0, &solid(rgba(color[0], color[1], color[2], color[3])));
                }
            }
        }
        // Primeiro parágrafo visível.
        let first = row_start(doc, self.lys.partition_point(|ys| ys.first().is_some_and(|&t| t * z - scroll < 0.0)).saturating_sub(1));
        for pi in first..doc.paras.len() {
            let ys = &self.lys[pi];
            if ys.first().is_some_and(|&t| t * z - scroll > view_h) {
                break;
            }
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
            let px = off.0 + self.para_x[pi] * z;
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
        // Header rows again at the top of each page the table goes on to.
        for t in &self.tables {
            for dy in &t.repeats {
                for pi in t.first..t.header_end {
                    let p = &doc.paras[pi];
                    let l = self.lay(p);
                    let px = off.0 + self.para_x[pi] * z;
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
            for dy in std::iter::once(0.0).chain(t.repeats.iter().copied()) {
                for b in t.boxes.iter().filter(|b| dy == 0.0 || t.props.row(b.row).is_some_and(|r| r.header)) {
                    let (y0, y1) = ((b.top + dy) * z - scroll, (b.top + dy + b.h) * z - scroll);
                    if y1 < 0.0 || y0 > view_h {
                        continue;
                    }
                    let x0 = off.0 + t.bounds[b.col.min(t.bounds.len() - 1)] * z;
                    let x1 = off.0 + t.bounds[(b.col + b.span).min(t.bounds.len() - 1)] * z;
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
        if let Some(&(_, y0)) = self.endnotes.first() {
            let y = (y0 - NOTE_SEP) * z - scroll;
            c.fill_rect(off.0, y, self.width * z / 3.0, 1.0, &solid(rgba(60, 60, 66, 255)));
            for (id, ny) in &self.endnotes {
                if let Some((_, _, para, lay)) = self.note_lays.get(id) {
                    for ln in &lay.lines {
                        self.draw_line(c, para, ln, off.0, ny * z - scroll + ln.y * z, fb);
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

#[cfg(test)]
mod perf_probe {
    use super::*;
    use std::time::Instant;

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
        assert!((t.rows[0].0 + t.repeats[0] - page2_top).abs() < 0.01, "the header drawn at the top of page 2");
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

