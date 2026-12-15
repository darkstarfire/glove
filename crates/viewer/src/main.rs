//! Visualizador do Glove: imagens (PNG e JPEG) e PDF, com barra de
//! ferramentas e miniaturas na lateral. Nas imagens dá para desenhar por cima
//! (caneta com cor e espessura), salvar e copiar: é onde a captura de tela abre. As páginas de PDF são desenhadas pelo
//! pdftoppm (poppler) numa thread; as miniaturas também.

use glove_config::tr;
use std::path::{Path, PathBuf};

pub mod pdf;

use glove_ui::{
    paint::{
        draw::*,
        tiny_skia::{FilterQuality, LineCap, LineJoin, Path as SkPath, PathBuilder, Pixmap, PixmapPaint, Stroke as SkStroke, Transform},
        Color,
    },
    run,
    ui::Key,
    App, Choice, FileBrowser, Glyph, Menu, MenuItem, Rect, Ui, WindowOptions, SEGMENT_H, SEGMENT_W,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Barra de ferramentas e lateral de miniaturas.
const TOOLBAR_H: f32 = 52.0;
const SIDEBAR_W: f32 = 132.0;
const THUMB: u32 = 96;

/// Faixa das ferramentas de desenho (abaixo da barra, quando ligada).
const DRAW_H: f32 = 34.0;
/// Cores da caneta.
const PEN_COLORS: [(u8, u8, u8); 8] = [(230, 40, 40), (245, 140, 20), (250, 210, 30), (50, 170, 70), (40, 120, 230), (150, 70, 200), (20, 20, 20), (255, 255, 255)];
/// Espessuras da caneta, em pixels da imagem.
const PEN_WIDTHS: [f32; 4] = [2.0, 4.0, 8.0, 14.0];

/// O que a caneta desenha: à mão livre ou uma forma pronta (do ponto em que apertou
/// até onde soltou).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Free,
    Line,
    Dashed,
    Arrow,
    Rect,
    Ellipse,
}

const SHAPES: [(Shape, Glyph); 6] = [
    (Shape::Free, Glyph::ShapeFree),
    (Shape::Line, Glyph::ShapeLine),
    (Shape::Dashed, Glyph::ShapeDashed),
    (Shape::Arrow, Glyph::ShapeArrow),
    (Shape::Rect, Glyph::ShapeRect),
    (Shape::Ellipse, Glyph::ShapeEllipse),
];

/// Um traço da caneta, em pixels da imagem. Nas formas, `pts` tem o começo e o fim.
#[derive(Clone)]
struct PenStroke {
    pts: Vec<(f32, f32)>,
    color: Color,
    width: f32,
    shape: Shape,
}

impl PenStroke {
    /// O caminho do traço com cada ponto passado por `map` (um ponto só vira uma bolinha).
    /// Tudo vira linhas (o tracejado em pedaços, a seta com a ponta), para a tela e a
    /// imagem salva desenharem igual.
    fn path(&self, map: impl Fn((f32, f32)) -> (f32, f32)) -> Option<SkPath> {
        let mut pb = PathBuilder::new();
        let a = *self.pts.first()?;
        let b = *self.pts.last()?;
        let line = |pb: &mut PathBuilder, p: (f32, f32), q: (f32, f32)| {
            let (p, q) = (map(p), map(q));
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
        };
        match self.shape {
            Shape::Free => {
                let (x0, y0) = map(a);
                pb.move_to(x0, y0);
                if self.pts.len() == 1 {
                    pb.line_to(x0 + 0.01, y0);
                }
                for p in &self.pts[1..] {
                    let (x, y) = map(*p);
                    pb.line_to(x, y);
                }
            }
            Shape::Line => line(&mut pb, a, (b.0 + 0.01, b.1)),
            Shape::Dashed => {
                let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                let (dash, gap) = (self.width * 3.0 + 4.0, self.width * 2.0 + 4.0);
                if len < 0.5 {
                    line(&mut pb, a, (a.0 + 0.01, a.1));
                }
                let mut d = 0.0;
                while d < len {
                    let e = (d + dash).min(len);
                    let at = |t: f32| (a.0 + (b.0 - a.0) * t / len, a.1 + (b.1 - a.1) * t / len);
                    line(&mut pb, at(d), at(e));
                    d = e + gap;
                }
            }
            Shape::Arrow => {
                line(&mut pb, a, (b.0 + 0.01, b.1));
                let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                if len > 0.5 {
                    let head = (self.width * 4.0 + 10.0).min(len * 0.6);
                    let ang = (b.1 - a.1).atan2(b.0 - a.0);
                    for s in [0.45f32, -0.45] {
                        let t = ang + std::f32::consts::PI - s;
                        line(&mut pb, b, (b.0 + head * t.cos(), b.1 + head * t.sin()));
                    }
                }
            }
            Shape::Rect => {
                let pts = [(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)].map(&map);
                pb.move_to(pts[0].0, pts[0].1);
                for p in &pts[1..] {
                    pb.line_to(p.0, p.1);
                }
                pb.close();
            }
            Shape::Ellipse => {
                let (p, q) = (map(a), map(b));
                let (x, y, w, h) = (p.0.min(q.0), p.1.min(q.1), (q.0 - p.0).abs().max(0.5), (q.1 - p.1).abs().max(0.5));
                let r = glove_ui::paint::tiny_skia::Rect::from_xywh(x, y, w, h)?;
                pb.push_oval(r);
            }
        }
        pb.finish()
    }
}

/// Desenha os traços na própria imagem.
fn bake(base: &Pixmap, strokes: &[PenStroke]) -> Pixmap {
    let mut out = base.clone();
    for st in strokes {
        if let Some(path) = st.path(|p| p) {
            let pen = SkStroke { width: st.width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            out.stroke_path(&path, &solid(st.color), &pen, Transform::identity(), None);
        }
    }
    out
}

/// Lado máximo guardado na memória (fotos maiores são reduzidas ao abrir).
const MAX_SIDE: u32 = 4096;
const EXTS: [&str; 4] = glove_ui::image::EXTENSIONS;

fn is_pdf(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

fn decode(path: &Path) -> Result<Pixmap, String> {
    decode_ex(path).map(|(img, _)| img)
}

/// A imagem e se ela foi reduzida ao abrir (aí salvar por cima perderia pixels).
fn decode_ex(path: &Path) -> Result<(Pixmap, bool), String> {
    let img = glove_ui::image::decode(path)?;
    // Reduz fotos enormes logo na abertura.
    let (w, h) = (img.width(), img.height());
    if w.max(h) > MAX_SIDE {
        let k = MAX_SIDE as f32 / w.max(h) as f32;
        return Ok((scaled(&img, k), true));
    }
    Ok((img, false))
}

fn scaled(src: &Pixmap, k: f32) -> Pixmap {
    let (w, h) = (((src.width() as f32 * k).round() as u32).max(1), ((src.height() as f32 * k).round() as u32).max(1));
    let mut out = Pixmap::new(w, h).unwrap();
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
    out.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::from_scale(w as f32 / src.width() as f32, h as f32 / src.height() as f32), None);
    out
}

/// Gira 90° (sentido horário se `cw`).
fn rotate(src: &Pixmap, cw: bool) -> Pixmap {
    let (w, h) = (src.width(), src.height());
    let mut out = Pixmap::new(h, w).unwrap();
    let s = src.data();
    let d = out.data_mut();
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = if cw { (h - 1 - y, x) } else { (y, w - 1 - x) };
            let si = ((y * w + x) * 4) as usize;
            let di = ((ny * h + nx) * 4) as usize;
            d[di..di + 4].copy_from_slice(&s[si..si + 4]);
        }
    }
    out
}

struct Image {
    /// Níveis: original, metade, um quarto… (para reduzir com qualidade).
    levels: Vec<Pixmap>,
}

impl Image {
    fn new(base: Pixmap) -> Self {
        let mut levels = vec![base];
        while levels.last().is_some_and(|p| p.width().min(p.height()) > 128) {
            let next = scaled(levels.last().unwrap(), 0.5);
            levels.push(next);
        }
        Self { levels }
    }
    fn size(&self) -> (f32, f32) {
        (self.levels[0].width() as f32, self.levels[0].height() as f32)
    }
    /// O menor nível que ainda tem pixels suficientes para a escala pedida.
    fn level_for(&self, k: f32) -> (&Pixmap, f32) {
        let mut idx = 0;
        while idx + 1 < self.levels.len() && k * (1 << (idx + 1)) as f32 <= 1.0 {
            idx += 1;
        }
        (&self.levels[idx], (1 << idx) as f32)
    }
}

/// O que está aberto: as imagens da pasta ou as páginas de um PDF.
enum Doc {
    Images(Vec<PathBuf>),
    Pdf { path: PathBuf, pages: usize, size_pt: (f32, f32) },
}

impl Doc {
    fn len(&self) -> usize {
        match self {
            Doc::Images(l) => l.len(),
            Doc::Pdf { pages, .. } => *pages,
        }
    }
}

/// Páginas e tamanho (pontos) do PDF pelo pdfinfo.
pub fn parse_pdfinfo(t: &str) -> (usize, (f32, f32)) {
    let pages = t.lines().find_map(|l| l.strip_prefix("Pages:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let size = t
        .lines()
        .find_map(|l| l.strip_prefix("Page size:"))
        .and_then(|v| {
            let mut it = v.split_whitespace();
            let w: f32 = it.next()?.parse().ok()?;
            it.next();
            let h: f32 = it.next()?.parse().ok()?;
            Some((w, h))
        })
        .unwrap_or((612.0, 792.0));
    (pages, size)
}

/// Where the picture of a copy with drawings goes: a folder of its own that outlives the
/// Viewer (an app that pastes the file after the window closed still finds it), with only
/// the latest copy in it. Named after the image, so a chat shows a sensible name.
fn copy_path(stem: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("glove/viewer-copies");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{stem}.png"))
}

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))).unwrap_or_else(std::env::temp_dir);
    base.join("glove/viewer").join(std::process::id().to_string())
}

/// Desenha a página `n` (1…) do PDF em `dpi` e devolve o PNG.
fn render_pdf_page(pdf: &Path, n: usize, dpi: u32, tag: &str) -> Result<Pixmap, String> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let prefix = dir.join(format!("{tag}-{n}"));
    let out = std::process::Command::new("pdftoppm")
        .args(["-png", "-singlefile", "-r", &dpi.to_string(), "-f", &n.to_string(), "-l", &n.to_string()])
        .arg(pdf)
        .arg(&prefix)
        .output()
        .map_err(|e| tr!("Não foi possível usar o pdftoppm: {}", e))?;
    if !out.status.success() {
        return Err(tr!("O pdftoppm não conseguiu ler este PDF.").into());
    }
    let png = prefix.with_extension("png");
    let pm = Pixmap::load_png(&png).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&png);
    pm
}

/// A page drawn by a thread goes in only if it is still the one asked for last. A slower
/// page asked before (going through the pages fast) arriving after it used to take its
/// place, and the page asked for never showed (the spinner turned for ever).
fn deliver(jobs: &Arc<Mutex<Jobs>>, page: usize, dpi: u32, r: Result<Pixmap, String>) {
    let mut j = jobs.lock().unwrap();
    if j.want == Some((page, dpi)) {
        j.page = Some((page, dpi, r));
    }
}

/// Another document was opened (or the window closed): only the threads still hold these
/// results, and nobody will show them.
fn orphaned(jobs: &Arc<Mutex<Jobs>>) -> bool {
    Arc::strong_count(jobs) == 1
}

/// Resultados das threads: páginas desenhadas e miniaturas.
#[derive(Default)]
struct Jobs {
    /// (página, dpi) → imagem.
    page: Option<(usize, u32, Result<Pixmap, String>)>,
    /// The page (and dpi) asked for last: only its drawing is delivered.
    want: Option<(usize, u32)>,
    thumbs: HashMap<usize, Pixmap>,
    thumbs_done: bool,
}

struct Viewer {
    /// Imprimir (Ctrl+P): a folha do kit.
    print: Option<glove_ui::print::PrintSheet>,
    path: Option<PathBuf>,
    doc: Option<Doc>,
    index: usize,
    image: Option<Image>,
    error: Option<String>,
    /// None = ajustar à janela.
    zoom: Option<f32>,
    pan: (f32, f32),
    drag_from: Option<(f32, f32)>,
    last_title: String,
    /// A PDF open with the reading engine (the pages, the zoom and the rest are its own).
    reader: Option<pdf::reader::Reader>,
    /// Saving a copy of the PDF with its marks.
    copy_fb: Option<FileBrowser>,
    /// Exporting the notebook of the PDF.
    notes_fb: Option<FileBrowser>,
    /// Diálogo Abrir aberto.
    open_fb: Option<FileBrowser>,
    sidebar: bool,
    /// Giro (em quartos de volta) aplicado às páginas do PDF.
    turns: i32,
    jobs: Arc<Mutex<Jobs>>,
    /// Página de PDF sendo desenhada: (página, dpi).
    pending: Option<(usize, u32)>,
    shown_dpi: u32,
    thumbs_started: bool,
    side_scroll: f32,
    /// Menu de contexto aberto (botão direito na imagem): onde.
    ctx: Option<(f32, f32)>,
    /// Aviso curto na faixa de baixo (ex.: "Imagem copiada.").
    note: Option<(String, std::time::Instant)>,
    /// Desenhar por cima da imagem: ferramentas à mostra e o mouse vira caneta.
    draw: bool,
    strokes: Vec<PenStroke>,
    /// O traço sendo feito agora (botão apertado).
    cur: Option<PenStroke>,
    pen_color: usize,
    pen_width: usize,
    /// A forma escolhida (à mão livre, linha, tracejado, seta, retângulo, elipse).
    shape: Shape,
    /// A imagem na memória já tem desenhos que o arquivo não tem (girou depois de desenhar).
    image_dirty: bool,
    /// A imagem foi reduzida ao abrir: salvar vai para um arquivo novo.
    reduced: bool,
    /// Pediram para fechar com desenhos não salvos: pergunta.
    ask_close: bool,
}

/// Itens do menu de contexto: (ação, nome); ação vazia = divisória.
const CTX: [(&str, &str); 8] = [
    ("copy", "Copiar Imagem"),
    ("trash", "Mover para a Lixeira"),
    ("", ""),
    ("rot-left", "Girar à Esquerda"),
    ("rot-right", "Girar à Direita"),
    ("", ""),
    ("reveal", "Mostrar no Arquivos"),
    ("open", "Abrir Outra…"),
];

fn ctx_rect(w: f32, h: f32, (x, y): (f32, f32)) -> Rect {
    let mh = CTX.iter().map(|i| if i.0.is_empty() { 9.0 } else { 20.0 }).sum::<f32>() + 8.0;
    let mw = 210.0;
    Rect::new(x.min(w - mw - 4.0).max(0.0), if y + mh > h - 4.0 { (y - mh).max(0.0) } else { y }, mw, mh)
}

impl Viewer {
    fn new(path: Option<PathBuf>) -> Self {
        let mut v = Self {
            print: None,
            path: None,
            doc: None,
            index: 0,
            image: None,
            error: None,
            zoom: None,
            pan: (0.0, 0.0),
            drag_from: None,
            last_title: String::new(),
            reader: None,
            copy_fb: None,
            notes_fb: None,
            open_fb: None,
            sidebar: false,
            turns: 0,
            jobs: Arc::default(),
            pending: None,
            shown_dpi: 0,
            thumbs_started: false,
            side_scroll: 0.0,
            ctx: None,
            note: None,
            draw: false,
            strokes: Vec::new(),
            cur: None,
            pen_color: 0,
            pen_width: 1,
            shape: Shape::Free,
            image_dirty: false,
            reduced: false,
            ask_close: false,
        };
        if let Some(p) = path {
            v.load(p);
        }
        v
    }

    fn load(&mut self, p: PathBuf) {
        self.zoom = None;
        self.pan = (0.0, 0.0);
        self.turns = 0;
        self.image = None;
        self.error = None;
        self.pending = None;
        self.shown_dpi = 0;
        self.thumbs_started = false;
        self.side_scroll = 0.0;
        // New results of their own: the threads of the document before (thumbnails, a page
        // being drawn) keep the old ones, so nothing of it lands in this one (same page
        // number or thumbnail index), and its thumbnails stop (`orphaned`).
        self.jobs = Arc::default();
        self.reader = None;
        if is_pdf(&p) {
            // The reading engine; without its library the pages come from pdftoppm as before.
            match pdf::reader::Reader::open(&p) {
                Ok(r) => {
                    self.reader = Some(r);
                    self.doc = None;
                    self.path = Some(p);
                    return;
                }
                Err(e) => eprintln!("glove-view: {e}"),
            }
            let info = std::process::Command::new("pdfinfo").arg(&p).output();
            match info {
                Ok(o) if o.status.success() => {
                    let (pages, size_pt) = parse_pdfinfo(&String::from_utf8_lossy(&o.stdout));
                    self.doc = Some(Doc::Pdf { path: p.clone(), pages: pages.max(1), size_pt });
                    self.index = 0;
                    // Um PDF abre com as miniaturas à mostra (como no 10.4).
                    self.sidebar = pages > 1;
                }
                _ => {
                    self.doc = None;
                    self.error = Some(tr!("Não foi possível abrir este PDF (o pdfinfo do poppler está instalado?).").into());
                }
            }
            self.path = Some(p);
            return;
        }
        // Imagem: a lista é a das imagens da mesma pasta.
        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut list: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| is_image(q)).collect();
        list.sort_by_key(|q| q.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        if !list.contains(&p) {
            list.insert(0, p.clone());
        }
        self.index = list.iter().position(|q| *q == p).unwrap_or(0);
        self.doc = Some(Doc::Images(list));
        self.show_image(&p);
        self.path = Some(p);
    }

    fn show_image(&mut self, p: &Path) {
        self.strokes.clear();
        self.cur = None;
        self.image_dirty = false;
        self.reduced = false;
        match decode_ex(p) {
            Ok((img, reduced)) => {
                self.image = Some(Image::new(img));
                self.reduced = reduced;
                self.error = None;
            }
            Err(e) => {
                self.image = None;
                self.error = Some(e);
            }
        }
    }

    /// Vai para a página/imagem `i` do documento.
    fn go(&mut self, i: usize) {
        let Some(doc) = &self.doc else { return };
        let n = doc.len();
        if n == 0 {
            return;
        }
        let i = i.min(n - 1);
        if i == self.index && self.image.is_some() {
            return;
        }
        if self.unsaved() {
            self.note = Some((tr!("Salve ou limpe os desenhos antes de trocar de imagem.").into(), std::time::Instant::now()));
            return;
        }
        self.index = i;
        self.zoom = None;
        self.pan = (0.0, 0.0);
        match doc {
            Doc::Images(list) => {
                let p = list[i].clone();
                self.show_image(&p);
                self.path = Some(p);
            }
            Doc::Pdf { .. } => {
                self.image = None;
                self.shown_dpi = 0;
            }
        }
    }

    /// O arquivo mostrado agora (a imagem da vez, ou o PDF).
    fn current_file(&self) -> Option<PathBuf> {
        match &self.doc {
            Some(Doc::Images(l)) => l.get(self.index).cloned(),
            Some(Doc::Pdf { path, .. }) => Some(path.clone()),
            None => None,
        }
    }

    /// Manda o arquivo para a Lixeira (padrão do sistema) e mostra o próximo da pasta.
    fn trash_current(&mut self) {
        let Some(p) = self.current_file() else { return };
        let ok = std::process::Command::new("gio").arg("trash").arg(&p).status().is_ok_and(|s| s.success());
        if !ok {
            self.note = Some((tr!("Não foi possível mover para a Lixeira.").into(), std::time::Instant::now()));
            return;
        }
        let rest: Vec<PathBuf> = match &self.doc {
            Some(Doc::Images(l)) => l.iter().filter(|q| **q != p).cloned().collect(),
            _ => Vec::new(),
        };
        if rest.is_empty() {
            self.doc = None;
            self.image = None;
            self.path = None;
            self.note = Some((tr!("Movida para a Lixeira.").into(), std::time::Instant::now()));
        } else {
            let next = rest[self.index.min(rest.len() - 1)].clone();
            self.load(next);
            self.note = Some((tr!("Movida para a Lixeira.").into(), std::time::Instant::now()));
        }
    }

    fn step(&mut self, delta: isize) {
        let Some(doc) = &self.doc else { return };
        let n = doc.len() as isize;
        if n == 0 {
            return;
        }
        let next = match doc {
            // Imagens dão a volta; páginas param no começo e no fim.
            Doc::Images(_) => ((self.index as isize + delta) % n + n) % n,
            Doc::Pdf { .. } => (self.index as isize + delta).clamp(0, n - 1),
        };
        self.go(next as usize);
    }

    /// Pede a página do PDF no dpi que a tela precisa (numa thread).
    fn want_pdf_page(&mut self, area: Rect, ui_scale: f32) {
        let Some(Doc::Pdf { path, size_pt, .. }) = &self.doc else { return };
        // Ajustada à janela (ou no zoom), em pixels reais.
        let (pw, ph) = if self.turns % 2 == 0 { *size_pt } else { (size_pt.1, size_pt.0) };
        let fit = ((area.w - 24.0) / pw).min((area.h - 24.0) / ph);
        let k = self.zoom.unwrap_or(fit).max(0.1);
        let dpi = ((72.0 * k * ui_scale).round() as u32).clamp(24, 300);
        // Já tem algo próximo, ou já pediu.
        if self.image.is_some() && (self.shown_dpi as f32 - dpi as f32).abs() < dpi as f32 * 0.15 {
            return;
        }
        if self.pending == Some((self.index, dpi)) {
            return;
        }
        self.pending = Some((self.index, dpi));
        let (path, page, jobs) = (path.clone(), self.index, self.jobs.clone());
        jobs.lock().unwrap().want = Some((page, dpi));
        std::thread::spawn(move || {
            let r = render_pdf_page(&path, page + 1, dpi, "pagina");
            deliver(&jobs, page, dpi, r);
        });
    }

    /// Miniaturas numa thread: as imagens reduzidas ou as páginas a 18 dpi.
    fn start_thumbs(&mut self) {
        if self.thumbs_started {
            return;
        }
        let Some(doc) = &self.doc else { return };
        self.thumbs_started = true;
        let jobs = self.jobs.clone();
        match doc {
            Doc::Images(list) => {
                let list = list.clone();
                std::thread::spawn(move || {
                    for (i, p) in list.iter().enumerate() {
                        if orphaned(&jobs) {
                            return;
                        }
                        if let Ok(img) = decode(p) {
                            let k = THUMB as f32 / img.width().max(img.height()) as f32;
                            let t = scaled(&img, k.min(1.0));
                            jobs.lock().unwrap().thumbs.insert(i, t);
                        }
                    }
                    jobs.lock().unwrap().thumbs_done = true;
                });
            }
            Doc::Pdf { path, pages, .. } => {
                let (path, pages) = (path.clone(), *pages);
                std::thread::spawn(move || {
                    for i in 0..pages.min(500) {
                        if orphaned(&jobs) {
                            return;
                        }
                        if let Ok(t) = render_pdf_page(&path, i + 1, 14, "mini") {
                            jobs.lock().unwrap().thumbs.insert(i, t);
                        }
                    }
                    jobs.lock().unwrap().thumbs_done = true;
                });
            }
        }
    }

    /// Escala do PDF que cabe na área, em relação ao papel (100% = 72 dpi).
    fn pdf_fit(&self, area: Rect) -> Option<f32> {
        let Some(Doc::Pdf { size_pt, .. }) = &self.doc else { return None };
        let (pw, ph) = if self.turns % 2 == 0 { *size_pt } else { (size_pt.1, size_pt.0) };
        Some(((area.w - 24.0) / pw).min((area.h - 24.0) / ph))
    }

    fn fit_scale(&self, area: Rect) -> f32 {
        let Some(img) = &self.image else { return 1.0 };
        let (w, h) = img.size();
        ((area.w - 24.0) / w).min((area.h - 24.0) / h).min(1.0)
    }

    fn scale(&self, area: Rect) -> f32 {
        self.zoom.unwrap_or_else(|| self.fit_scale(area))
    }

    fn set_zoom(&mut self, z: f32) {
        self.zoom = Some(z.clamp(0.02, 16.0));
    }

    /// Há desenhos que ainda não foram para o arquivo?
    fn unsaved(&self) -> bool {
        !self.strokes.is_empty() || self.image_dirty
    }

    /// Dá para desenhar: uma imagem aberta (não página de PDF).
    fn can_draw(&self) -> bool {
        self.image.is_some() && matches!(self.doc, Some(Doc::Images(_)))
    }

    /// A imagem com os desenhos por cima.
    fn drawn(&self) -> Option<Pixmap> {
        self.image.as_ref().map(|img| bake(&img.levels[0], &self.strokes))
    }

    /// Salva a imagem com os desenhos (por cima do arquivo, se for PNG inteiro;
    /// senão num arquivo novo ao lado) e já a põe na área de transferência.
    fn save_drawing(&mut self, ui: &mut Ui) -> bool {
        let (Some(p), Some(pm)) = (self.current_file(), self.drawn()) else { return false };
        let png = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
        let mut target = if png && !self.reduced {
            p.clone()
        } else {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            p.with_file_name(format!("{stem} ({}).png", tr!("desenho")))
        };
        // Uma captura de tela editada fica na pasta das capturas (mesmo a de antes, solta em Imagens).
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if glove_ui::config::arquivos::is_screenshot_name(&name) {
            let dir = glove_ui::config::arquivos::screenshots_dir();
            if target.parent() != Some(dir.as_path()) {
                target = dir.join(&name);
            }
        }
        // Grava ao lado e troca o nome: o arquivo nunca fica pela metade.
        let tmp = target.with_extension("png.parte");
        let ok = pm.encode_png().ok().is_some_and(|data| std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, &target).is_ok());
        if !ok {
            let _ = std::fs::remove_file(&tmp);
            self.note = Some((tr!("Não foi possível salvar a imagem.").into(), std::time::Instant::now()));
            return false;
        }
        self.strokes.clear();
        self.cur = None;
        self.image_dirty = false;
        if target == p {
            self.image = Some(Image::new(pm));
        } else {
            let draw = self.draw;
            self.load(target.clone());
            self.draw = draw;
        }
        ui.copy_file_kept(&target);
        self.note = Some((tr!("Salva e copiada (Ctrl+V cola).").into(), std::time::Instant::now()));
        true
    }

    fn rotate(&mut self, cw: bool) {
        if let Some(img) = &self.image {
            // Os desenhos giram junto: passam para a imagem.
            let base = if self.strokes.is_empty() { rotate(&img.levels[0], cw) } else { rotate(&bake(&img.levels[0], &self.strokes), cw) };
            if !self.strokes.is_empty() {
                self.strokes.clear();
                self.image_dirty = true;
            }
            self.image = Some(Image::new(base));
            self.pan = (0.0, 0.0);
        }
        self.turns = (self.turns + if cw { 1 } else { 3 }) % 4;
    }

    fn action(&mut self, a: &str, ui: &mut Ui, area: Rect) {
        // No PDF o zoom é em relação ao papel; nas imagens, aos pixels.
        let k = match self.pdf_fit(area) {
            Some(fit) => self.zoom.unwrap_or(fit),
            None => self.scale(area),
        };
        match a {
            "print" => {
                if let Some(p) = self.path.clone() {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let content = if matches!(self.doc, Some(Doc::Pdf { .. })) { glove_ui::print::PrintContent::Pdf(p) } else { glove_ui::print::PrintContent::Image(p) };
                    self.print = Some(glove_ui::print::PrintSheet::new(&name, content));
                }
            }
            "open" if self.unsaved() => {
                self.note = Some((tr!("Salve ou limpe os desenhos antes de trocar de imagem.").into(), std::time::Instant::now()));
            }
            "open" => {
                let dir = self.path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()));
                self.open_fb = Some(FileBrowser::open(dir, &["png", "jpg", "jpeg", "webp", "pdf"]));
            }
            "bigger" => self.set_zoom(k * 1.25),
            "smaller" => self.set_zoom(k / 1.25),
            "actual" => {
                self.zoom = Some(1.0);
                self.pan = (0.0, 0.0);
            }
            "fit" => {
                self.zoom = None;
                self.pan = (0.0, 0.0);
            }
            "rot-left" => self.rotate(false),
            "rot-right" => self.rotate(true),
            "next" => self.step(1),
            "prev" => self.step(-1),
            "first" => self.go(0),
            "last" => self.go(usize::MAX),
            "sidebar" => self.sidebar = !self.sidebar,
            "close" if self.unsaved() => self.ask_close = true,
            "close" => ui.close = true,
            "draw" if self.can_draw() => {
                self.draw = !self.draw;
                self.cur = None;
            }
            "undo" => {
                self.strokes.pop();
            }
            "clear" => self.strokes.clear(),
            "save" if self.unsaved() => {
                self.save_drawing(ui);
            }
            "copy" if self.unsaved() => {
                // Com desenhos ainda não salvos: copia a imagem como está na tela.
                if let Some(pm) = self.drawn() {
                    let name = self.current_file().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "Imagem".into());
                    let tmp = copy_path(&name);
                    if pm.save_png(&tmp).is_ok() {
                        ui.copy_files(&[tmp], false);
                        self.note = Some((tr!("Imagem copiada com os desenhos.").into(), std::time::Instant::now()));
                    }
                }
            }
            "copy" => {
                // O arquivo de verdade: colar num chat ou editor cola a imagem.
                if let Some(p) = self.current_file() {
                    ui.copy_files(&[p], false);
                    self.note = Some((tr!("Imagem copiada.").into(), std::time::Instant::now()));
                }
            }
            "trash" if self.unsaved() => {
                self.note = Some((tr!("Salve ou limpe os desenhos antes de trocar de imagem.").into(), std::time::Instant::now()));
            }
            "trash" => self.trash_current(),
            "reveal" => {
                let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()));
                let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-files"))).filter(|p| p.is_file()).unwrap_or_else(|| "glove-files".into());
                if let Ok(mut c) = std::process::Command::new(exe).arg(dir).spawn() {
                    std::thread::spawn(move || c.wait());
                }
            }
            _ => {}
        }
    }

    /// The window of a PDF: the reader draws it; opening, printing and closing are here.
    fn reader_ui(&mut self, ui: &mut Ui) {
        let blocked = self.open_fb.is_some() || self.print.is_some() || self.copy_fb.is_some() || self.notes_fb.is_some();
        let Some(reader) = &mut self.reader else { return };
        let acts = reader.ui(ui, blocked);
        ui.set_edited(reader.unsaved());
        // The marks may have gone to a copy (the file changed outside).
        if self.path.as_deref() != Some(reader.path.as_path()) {
            self.path = Some(reader.path.clone());
        }
        for a in acts {
            match a.as_str() {
                "print" => {
                    if let Some(p) = self.path.clone() {
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.print = Some(glove_ui::print::PrintSheet::new(&name, glove_ui::print::PrintContent::Pdf(p)));
                    }
                }
                "open" => {
                    let dir = self.path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()));
                    self.open_fb = Some(FileBrowser::open(dir, &["png", "jpg", "jpeg", "webp", "pdf"]));
                }
                "reveal" => self.action("reveal", ui, Rect::new(0.0, 0.0, 1.0, 1.0)),
                "save-copy" => {
                    if let Some(p) = self.path.clone() {
                        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        self.copy_fb = Some(FileBrowser::save(p.parent().map(Path::to_path_buf), &format!("{} ({}).pdf", stem, tr!("cópia"))));
                    }
                }
                "export-notes" => {
                    if let Some(p) = self.path.clone() {
                        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        self.notes_fb = Some(FileBrowser::save(p.parent().map(Path::to_path_buf), &format!("{} — {}.md", stem, tr!("anotações"))));
                    }
                }
                "close" => ui.close = true,
                _ => {}
            }
        }
        if let Some(fb) = &mut self.notes_fb {
            if let Some(c) = ui.file_sheet(fb) {
                self.notes_fb = None;
                if let (Choice::Picked(p), Some(reader)) = (c, &mut self.reader) {
                    if let Err(e) = reader.export_notes(&p) {
                        self.error = Some(e);
                    }
                }
                ui.redraw = true;
            }
        }
        if let Some(p) = &mut self.print {
            if ui.print_sheet(p) {
                self.print = None;
                ui.redraw = true;
            }
        }
        if let Some(fb) = &mut self.open_fb {
            if let Some(c) = ui.file_sheet(fb) {
                self.open_fb = None;
                if let Choice::Picked(p) = c {
                    self.load(p);
                }
                ui.redraw = true;
            }
        }
        if let Some(fb) = &mut self.copy_fb {
            if let Some(c) = ui.file_sheet(fb) {
                self.copy_fb = None;
                if let (Choice::Picked(p), Some(reader)) = (c, &mut self.reader) {
                    if let Err(e) = reader.save_copy(&p) {
                        self.error = Some(e);
                    }
                }
                ui.redraw = true;
            }
        }
    }

    /// Barra de ferramentas em metal claro, com rótulos embaixo (como no Preview da era).
    fn toolbar(&mut self, ui: &mut Ui) -> Option<&'static str> {
        let w = ui.c.w;
        ui.c.fill_rect(0.0, 0.0, w, TOOLBAR_H, &vgrad(0.0, TOOLBAR_H, &[(0.0, rgba(236, 236, 238, 255)), (1.0, rgba(204, 204, 208, 255))]));
        ui.c.hline(0.0, TOOLBAR_H - 1.0, w, rgba(140, 140, 146, 255));
        let has = self.image.is_some() || self.pending.is_some();
        let n = self.doc.as_ref().map(Doc::len).unwrap_or(0);
        let mut act = None;
        let y = 8.0;
        let label = |ui: &mut Ui, t: &str, cx: f32| {
            let tw = ui.text_width(t, 10.0, false);
            ui.fonts.draw(ui.c, t, cx - tw / 2.0, TOOLBAR_H - 7.0, 10.0, false, rgba(40, 40, 44, 255));
        };
        let mut x = 22.0;
        // Miniaturas
        if ui.segmented_in(Rect::new(x, y, SEGMENT_W, SEGMENT_H), &[Glyph::Sidebar], self.sidebar.then_some(0), &[n > 0]).is_some() {
            act = Some("sidebar");
        }
        label(ui, tr!("Miniaturas"), x + SEGMENT_W / 2.0);
        x += SEGMENT_W + 36.0;
        // Anterior / Próxima
        let nav = [n > 1 && (matches!(self.doc, Some(Doc::Images(_))) || self.index > 0), n > 1 && (matches!(self.doc, Some(Doc::Images(_))) || self.index + 1 < n)];
        match ui.segmented_in(Rect::new(x, y, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::Back, Glyph::Forward], None, &nav) {
            Some(0) => act = Some("prev"),
            Some(_) => act = Some("next"),
            None => {}
        }
        let pg = if n > 0 { tr!("{} de {}", self.index + 1, n) } else { "Anterior/Próxima".into() };
        label(ui, &pg, x + SEGMENT_W);
        x += 2.0 * SEGMENT_W + 30.0;
        // Zoom
        match ui.segmented_in(Rect::new(x, y, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::Minus, Glyph::Plus], None, &[has, has]) {
            Some(0) => act = Some("smaller"),
            Some(_) => act = Some("bigger"),
            None => {}
        }
        label(ui, tr!("Zoom"), x + SEGMENT_W);
        x += 2.0 * SEGMENT_W + 30.0;
        // Girar
        match ui.segmented_in(Rect::new(x, y, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::RotateLeft, Glyph::RotateRight], None, &[has, has]) {
            Some(0) => act = Some("rot-left"),
            Some(_) => act = Some("rot-right"),
            None => {}
        }
        label(ui, tr!("Girar"), x + SEGMENT_W);
        x += 2.0 * SEGMENT_W + 30.0;
        // Desenhar por cima (só em imagens)
        if ui.segmented_in(Rect::new(x, y, SEGMENT_W, SEGMENT_H), &[Glyph::Pencil], self.draw.then_some(0), &[self.can_draw()]).is_some() {
            act = Some("draw");
        }
        label(ui, tr!("Desenhar"), x + SEGMENT_W / 2.0);
        // Desenhando: as formas prontas, no espaço que sobra na barra.
        if self.draw {
            x += SEGMENT_W + 30.0;
            let glyphs: Vec<Glyph> = SHAPES.iter().map(|s| s.1).collect();
            let cur = SHAPES.iter().position(|s| s.0 == self.shape);
            let on = [true; SHAPES.len()];
            if let Some(i) = ui.segmented_in(Rect::new(x, y, SHAPES.len() as f32 * SEGMENT_W, SEGMENT_H), &glyphs, cur, &on) {
                self.shape = SHAPES[i].0;
            }
            label(ui, tr!("Forma"), x + SHAPES.len() as f32 * SEGMENT_W / 2.0);
        }
        act
    }

    /// Faixa das ferramentas de desenho: cores, espessuras, Desfazer, Limpar e Salvar.
    fn draw_bar(&mut self, ui: &mut Ui) -> Option<&'static str> {
        let (w, y0) = (ui.c.w, TOOLBAR_H);
        ui.c.fill_rect(0.0, y0, w, DRAW_H, &vgrad(y0, y0 + DRAW_H, &[(0.0, rgba(226, 228, 232, 255)), (1.0, rgba(206, 208, 214, 255))]));
        ui.c.hline(0.0, y0 + DRAW_H - 1.0, w, rgba(140, 140, 146, 255));
        let ink = rgba(40, 40, 44, 255);
        let cy = y0 + DRAW_H / 2.0;
        let mut x = 14.0;
        ui.fonts.draw(ui.c, tr!("Cor:"), x, cy + 4.0, 11.0, false, ink);
        x += ui.text_width(tr!("Cor:"), 11.0, false) + 8.0;
        for (i, (r, g, b)) in PEN_COLORS.iter().enumerate() {
            let sw = Rect::new(x, cy - 9.0, 18.0, 18.0);
            if i == self.pen_color {
                ui.c.fill(rrect(sw.x - 3.0, sw.y - 3.0, sw.w + 6.0, sw.h + 6.0, 5.0), &solid(ui.theme.accent));
            }
            ui.c.fill(rrect(sw.x, sw.y, sw.w, sw.h, 3.0), &solid(rgba(*r, *g, *b, 255)));
            ui.c.stroke(rrect(sw.x + 0.5, sw.y + 0.5, sw.w - 1.0, sw.h - 1.0, 3.0), &solid(rgba(0, 0, 0, 110)), 1.0);
            if ui.hit(Rect::new(sw.x - 3.0, sw.y - 3.0, sw.w + 6.0, sw.h + 6.0)).clicked {
                self.pen_color = i;
            }
            x += 23.0;
        }
        x += 10.0;
        ui.fonts.draw(ui.c, tr!("Traço:"), x, cy + 4.0, 11.0, false, ink);
        x += ui.text_width(tr!("Traço:"), 11.0, false) + 8.0;
        let (r, g, b) = PEN_COLORS[self.pen_color];
        // Sobre a faixa clara, a caneta branca aparece em cinza.
        let dot = if (r, g, b) == (255, 255, 255) { rgba(150, 150, 156, 255) } else { rgba(r, g, b, 255) };
        for (i, pw) in PEN_WIDTHS.iter().enumerate() {
            let bx = Rect::new(x, cy - 12.0, 24.0, 24.0);
            if i == self.pen_width {
                ui.c.fill(rrect(bx.x, bx.y, bx.w, bx.h, 5.0), &solid(rgba(255, 255, 255, 230)));
                ui.c.stroke(rrect(bx.x + 0.5, bx.y + 0.5, bx.w - 1.0, bx.h - 1.0, 5.0), &solid(ui.theme.accent), 1.5);
            }
            ui.c.fill(circle(bx.x + 12.0, cy, (pw / 2.0 + 1.0).min(9.0)), &solid(dot));
            if ui.hit(bx).clicked {
                self.pen_width = i;
            }
            x += 26.0;
        }
        let mut act = None;
        let (has, unsaved) = (!self.strokes.is_empty(), self.unsaved());
        ui.area(Rect::new((x + 12.0).max(w - 296.0), cy - 10.0, 290.0, 22.0), |ui| {
            ui.horizontal(|ui| {
                ui.spacing(6.0);
                ui.set_active(has);
                if ui.small_button(tr!("Desfazer")) {
                    act = Some("undo");
                }
                if ui.small_button(tr!("Limpar|apagar")) {
                    act = Some("clear");
                }
                ui.set_active(unsaved);
                if ui.small_button(tr!("Salvar")) {
                    act = Some("save");
                }
                ui.set_active(true);
            });
        });
        act
    }

    /// Lateral com as miniaturas; clique vai para a página.
    fn side(&mut self, ui: &mut Ui, top: f32, h: f32) {
        let Some(doc) = &self.doc else { return };
        let n = doc.len();
        let names: Vec<String> = match doc {
            Doc::Images(l) => l.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect(),
            Doc::Pdf { .. } => (1..=n).map(|i| i.to_string()).collect(),
        };
        self.start_thumbs();
        let r = Rect::new(0.0, top, SIDEBAR_W, h);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(222, 226, 232, 255)));
        ui.c.vline(r.w - 0.5, r.y, r.h, rgba(150, 150, 156, 255));
        let cell = THUMB as f32 + 30.0;
        // Barra de rolagem do kit (setas, trilho, rodinha) quando não cabem todas.
        let inner = ui.scroll_area(Rect::new(r.x, r.y, r.w - 1.0, r.h), &mut self.side_scroll, n as f32 * cell + 10.0, cell);
        let side_w = inner.w;
        // Recorte: as miniaturas roladas não passam por cima da barra de ferramentas.
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [0, (top * s).floor() as i32, (side_w * s).ceil() as i32, ((top + h) * s).ceil() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        let jobs = self.jobs.lock().unwrap();
        let first = (self.side_scroll / cell) as usize;
        let mut go = None;
        for i in first..n.min(first + (h / cell) as usize + 2) {
            let y = top + 8.0 + i as f32 * cell - self.side_scroll;
            let box_r = Rect::new((side_w - THUMB as f32) / 2.0, y, THUMB as f32, THUMB as f32);
            if i == self.index {
                ui.c.fill(rrect(box_r.x - 4.0, box_r.y - 4.0, box_r.w + 8.0, box_r.h + 22.0, 5.0), &solid(rgba(160, 180, 210, 255)));
            }
            match jobs.thumbs.get(&i) {
                Some(t) => {
                    let (tw, th) = (t.width() as f32 / ui.c.scale.max(1.0), t.height() as f32 / ui.c.scale.max(1.0));
                    let k = (THUMB as f32 / t.width().max(t.height()) as f32).min(1.0);
                    let (dw, dh) = (t.width() as f32 * k, t.height() as f32 * k);
                    let _ = (tw, th);
                    let (dx, dy) = (box_r.x + (box_r.w - dw) / 2.0, box_r.y + (box_r.h - dh) / 2.0);
                    ui.c.fill_rect(dx + 1.0, dy + 2.0, dw, dh, &solid(rgba(0, 0, 0, 50)));
                    let s = ui.c.scale;
                    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
                    ui.c.draw_pixmap_t(t.as_ref(), &paint, Transform::from_row(k * s, 0.0, 0.0, k * s, dx * s, dy * s));
                }
                None => ui.c.stroke(rrect(box_r.x + 20.0, box_r.y + 10.0, box_r.w - 40.0, box_r.h - 20.0, 2.0), &solid(rgba(160, 160, 166, 255)), 1.0),
            }
            let name = ui.fonts.ellipsize(&names[i], 10.0, false, side_w - 10.0);
            let tw = ui.text_width(&name, 10.0, false);
            ui.fonts.draw(ui.c, &name, (side_w - tw) / 2.0, y + THUMB as f32 + 13.0, 10.0, false, rgba(40, 40, 44, 255));
            if ui.hit(Rect::new(0.0, y - 4.0, side_w, cell)).clicked && ui.pointer().1 >= top {
                go = Some(i);
            }
        }
        let busy = !jobs.thumbs_done;
        drop(jobs);
        ui.c.set_clip(old);
        if busy {
            ui.wake_after(Duration::from_millis(250));
        }
        if let Some(i) = go {
            self.go(i);
        }
    }
}

impl App for Viewer {
    fn ui(&mut self, ui: &mut Ui) {
        ui.set_document(self.path.as_deref());
        if self.reader.is_some() {
            self.reader_ui(ui);
            return;
        }
        let (w, h) = (ui.c.w, ui.c.h);
        let left = if self.sidebar && self.doc.is_some() { SIDEBAR_W } else { 0.0 };
        if !self.can_draw() {
            self.draw = false;
        }
        let top = TOOLBAR_H + if self.draw { DRAW_H } else { 0.0 };
        let area = Rect::new(left, top, w - left, h - 15.0 - top);

        // Menu de contexto aberto: o clique sobre ele não chega à imagem; fora, só fecha.
        if let Some(pos) = self.ctx {
            let r = ctx_rect(w, h, pos);
            ui.reserve(r);
            if ui.mouse_pressed() && !r.contains(ui.pointer()) {
                self.ctx = None;
                ui.reserve(Rect::new(0.0, 0.0, w, h));
            }
        }

        // Página de PDF pronta?
        let done = self.jobs.lock().unwrap().page.take();
        if let Some((page, dpi, r)) = done {
            if page == self.index {
                match r {
                    Ok(mut pm) => {
                        for _ in 0..self.turns {
                            pm = rotate(&pm, true);
                        }
                        // A imagem vem no dpi certo: mostra a 1:1 em pixels reais.
                        self.image = Some(Image::new(pm));
                        self.shown_dpi = dpi;
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            if self.pending.is_some_and(|p| p == (page, dpi)) {
                self.pending = None;
            }
        }
        if matches!(self.doc, Some(Doc::Pdf { .. })) {
            self.want_pdf_page(area, ui.c.scale);
        }
        if self.pending.is_some() {
            ui.wake_after(Duration::from_millis(120));
        }

        // Teclado e menus
        let mut acts: Vec<String> = Vec::new();
        for k in ui.keys() {
            let a = match k.combo.as_str() {
                "Ctrl+equal" | "Ctrl+plus" => "bigger",
                "Ctrl+minus" => "smaller",
                "Ctrl+0" => "actual",
                "Ctrl+9" => "fit",
                "Ctrl+L" => "rot-left",
                "Ctrl+R" => "rot-right",
                "Ctrl+W" => "close",
                "Ctrl+O" => "open",
                "Ctrl+P" => "print",
                "Ctrl+Shift+R" => "reveal",
                "Ctrl+Shift+M" => "sidebar",
                "Ctrl+C" => "copy",
                "Ctrl+D" => "draw",
                "Ctrl+S" => "save",
                "Ctrl+Z" => "undo",
                "Ctrl+BackSpace" | "Delete" => "trash",
                _ => match k.key {
                    Key::Right | Key::Down | Key::PageDown => "next",
                    Key::Left | Key::Up | Key::PageUp => "prev",
                    Key::Home => "first",
                    Key::End => "last",
                    _ => "",
                },
            };
            if !a.is_empty() {
                acts.push(a.into());
            }
        }
        acts.extend(ui.menu_actions().iter().cloned());
        // Com o diálogo Abrir na frente, as teclas são dele.
        if self.open_fb.is_some() || self.print.is_some() || self.ask_close {
            acts.clear();
        }
        if let Some(a) = self.toolbar(ui) {
            acts.push(a.into());
        }
        if self.draw {
            if let Some(a) = self.draw_bar(ui) {
                acts.push(a.into());
            }
        }
        for a in acts {
            self.action(&a, ui, area);
        }

        // Fundo
        ui.c.fill_rect(area.x, area.y, area.w, area.h, &solid(rgba(108, 110, 116, 255)));
        if left > 0.0 {
            self.side(ui, top, h - 15.0 - top);
        }

        // PDF: a imagem tem o dpi da tela; o zoom "real" é em relação ao papel.
        let pdf_k = match (&self.doc, self.shown_dpi) {
            (Some(Doc::Pdf { .. }), d) if d > 0 => Some(72.0 / d as f32),
            _ => None,
        };
        let k = match pdf_k {
            // Mostra a página do PDF do tamanho pedido (ajustada ou no zoom).
            Some(base) => {
                let fit = self.fit_scale(area);
                match self.zoom {
                    Some(z) => {
                        let Some(Doc::Pdf { size_pt, .. }) = &self.doc else { unreachable!() };
                        let iw = self.image.as_ref().map(|i| i.size().0).unwrap_or(1.0);
                        let pw = if self.turns % 2 == 0 { size_pt.0 } else { size_pt.1 };
                        let _ = base;
                        z * pw / iw
                    }
                    None => fit,
                }
            }
            None => self.scale(area),
        };
        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Visualizador".into());
        let title = match &self.doc {
            Some(Doc::Pdf { pages, .. }) => tr!("{} (página {} de {})", name, self.index + 1, pages),
            _ if self.image.is_some() => format!("{name} ({:.0}%)", k * 100.0),
            _ => name,
        };
        if title != self.last_title {
            ui.set_title(&title);
            self.last_title = title;
        }

        // Roda do mouse: Ctrl + roda é zoom em volta do ponteiro (a imagem cresce por igual,
        // sem deformar); sem o Ctrl, rola (com Shift, para os lados).
        let wheel = ui.scroll_in(area);
        let mut k = k;
        let mut zoomed: Option<(f32, f32)> = None;
        if wheel != 0.0 && ui.mods().ctrl && self.image.is_some() {
            let zcur = match self.pdf_fit(area) {
                Some(fit) => self.zoom.unwrap_or(fit),
                None => self.scale(area),
            };
            let znew = (zcur * (-wheel * 0.01).exp().clamp(0.5, 2.0)).clamp(0.02, 16.0);
            self.zoom = Some(znew);
            let ratio = znew / zcur;
            zoomed = Some((k, k * ratio));
            k *= ratio;
        }
        if let Some(img) = &self.image {
            let (iw, ih) = img.size();
            let (dw, dh) = (iw * k, ih * k);
            // Maior que a área: as barras de rolagem em gel (embaixo e à direita).
            let sbw = glove_ui::SCROLLBAR_W;
            let need_v = dh + 24.0 > area.h;
            let need_h = dw + 24.0 > area.w - if need_v { sbw } else { 0.0 };
            let need_v = need_v || (need_h && dh + 24.0 > area.h - sbw);
            let full = area;
            let area = Rect::new(area.x, area.y, area.w - if need_v { sbw } else { 0.0 }, area.h - if need_h { sbw } else { 0.0 });
            // O ponto embaixo do ponteiro fica no lugar ao mudar o zoom com a roda.
            if let Some((k0, k1)) = zoomed {
                let p = ui.pointer();
                let x0 = area.x + (area.w - iw * k0) / 2.0 + self.pan.0;
                let y0 = area.y + (area.h - ih * k0) / 2.0 + self.pan.1;
                let (ix, iy) = ((p.0 - x0) / k0, (p.1 - y0) / k0);
                self.pan.0 = p.0 - ix * k1 - area.x - (area.w - iw * k1) / 2.0;
                self.pan.1 = p.1 - iy * k1 - area.y - (area.h - ih * k1) / 2.0;
            }
            // Arrastar move a imagem quando ela é maior que a janela (desenhando, o
            // arrasto é da caneta; a roda continua rolando).
            let resp = ui.hit(area);
            let drawing = self.draw;
            let pos = if drawing && !resp.down && !resp.pressed && self.cur.is_none() { (0.0, 0.0) } else { ui.pointer() };
            if resp.pressed && !drawing {
                self.drag_from = Some(pos);
            }
            if resp.down && !drawing {
                if let Some((fx, fy)) = self.drag_from {
                    self.pan.0 += pos.0 - fx;
                    self.pan.1 += pos.1 - fy;
                    self.drag_from = Some(pos);
                }
            } else {
                self.drag_from = None;
            }
            if zoomed.is_none() && !ui.mods().ctrl {
                if ui.mods().shift {
                    self.pan.0 -= wheel;
                } else {
                    self.pan.1 -= wheel;
                }
            }
            let lim = |d: f32, a: f32| ((d - a) / 2.0 + 12.0).max(0.0);
            self.pan.0 = self.pan.0.clamp(-lim(dw, area.w), lim(dw, area.w));
            self.pan.1 = self.pan.1.clamp(-lim(dh, area.h), lim(dh, area.h));
            // As barras: o deslocamento delas é o mesmo `pan`, visto da borda.
            let lw = |d: f32, a: f32| (d + 24.0 - a).max(0.0);
            if need_v {
                let max = lw(dh, area.h);
                let mut off = max / 2.0 - self.pan.1;
                ui.vscrollbar_in(Rect::new(area.x + area.w, area.y, sbw, area.h), &mut off, dh + 24.0, area.h, 40.0);
                self.pan.1 = max / 2.0 - off.clamp(0.0, max);
            }
            if need_h {
                let max = lw(dw, area.w);
                let mut off = max / 2.0 - self.pan.0;
                ui.hscrollbar(Rect::new(area.x, area.y + area.h, area.w, sbw), &mut off, dw + 24.0, area.w, 40.0);
                self.pan.0 = max / 2.0 - off.clamp(0.0, max);
            }
            if need_v && need_h {
                ui.c.fill_rect(area.x + area.w, area.y + area.h, sbw, sbw, &solid(rgba(232, 232, 236, 255)));
            }
            let _ = full;
            let x = area.x + (area.w - dw) / 2.0 + self.pan.0;
            let y = area.y + (area.h - dh) / 2.0 + self.pan.1;
            // Caneta: apertar começa um traço, arrastar o continua, soltar o guarda.
            if drawing {
                let at = ((pos.0 - x) / k, (pos.1 - y) / k);
                if resp.pressed {
                    let (r, g, b) = PEN_COLORS[self.pen_color];
                    self.cur = Some(PenStroke { pts: vec![at], color: rgba(r, g, b, 255), width: PEN_WIDTHS[self.pen_width], shape: self.shape });
                } else if resp.down {
                    let shift = ui.mods().shift;
                    if let Some(c) = &mut self.cur {
                        if c.shape == Shape::Free {
                            // Pontos a menos de meio pixel da tela não mudam o traço.
                            if c.pts.last().is_none_or(|l| ((l.0 - at.0).powi(2) + (l.1 - at.1).powi(2)).sqrt() * k >= 0.5) {
                                c.pts.push(at);
                            }
                        } else {
                            // Forma: do começo até aqui. Shift: quadrado, círculo ou linha
                            // reta (na horizontal, vertical ou 45°).
                            let a = c.pts[0];
                            let mut e = at;
                            if shift {
                                let (dx, dy) = (e.0 - a.0, e.1 - a.1);
                                match c.shape {
                                    Shape::Rect | Shape::Ellipse => {
                                        let m = dx.abs().max(dy.abs());
                                        e = (a.0 + m * dx.signum(), a.1 + m * dy.signum());
                                    }
                                    _ => {
                                        let ang = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
                                        let len = (dx * dx + dy * dy).sqrt();
                                        e = (a.0 + len * ang.cos(), a.1 + len * ang.sin());
                                    }
                                }
                            }
                            c.pts.truncate(1);
                            c.pts.push(e);
                        }
                    }
                } else if let Some(c) = self.cur.take() {
                    self.strokes.push(c);
                }
            } else {
                self.cur = None;
            }

            // Só dentro da área (o zoom não passa por cima da barra nem da lateral).
            let s = ui.c.scale;
            let old = ui.c.clip();
            let mut clip = [(area.x * s).floor() as i32, (area.y * s).floor() as i32, ((area.x + area.w) * s).ceil() as i32, ((area.y + area.h) * s).ceil() as i32];
            if let Some(o) = old {
                clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
            }
            ui.c.set_clip(Some(clip));
            // Sombra suave sob a imagem
            ui.c.fill(rrect(x - 1.0, y + 2.0, dw + 2.0, dh + 2.0, 2.0), &solid(rgba(0, 0, 0, 70)));
            let (lvl, f) = img.level_for(k * s);
            let paint = PixmapPaint { quality: if k * s >= 1.0 { FilterQuality::Nearest } else { FilterQuality::Bilinear }, ..Default::default() };
            let ks = k * s * f;
            ui.c.draw_pixmap_t(lvl.as_ref(), &paint, Transform::from_row(ks, 0.0, 0.0, ks, x * s, y * s));
            // Os desenhos, por cima, na escala da tela.
            for st in self.strokes.iter().chain(self.cur.iter()) {
                ui.c.stroke_pen(st.path(|p| (x + p.0 * k, y + p.1 * k)), &solid(st.color), (st.width * k).max(1.0));
            }
            ui.c.set_clip(old);
        } else if self.pending.is_some() {
            let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
            ui.area(Rect::new(cx - 12.0, cy - 12.0, 24.0, 24.0), |ui| ui.spinner(24.0));
        } else {
            let msg = self.error.clone().unwrap_or_else(|| tr!("Abra uma imagem ou um PDF com Arquivo › Abrir… (Ctrl+O) ou pelo Arquivos.").into());
            let tw = ui.text_width(&msg, 13.0, false);
            ui.fonts.draw(ui.c, &msg, area.x + (area.w - tw) / 2.0, area.y + area.h / 2.0, 13.0, false, Color::WHITE);
        }

        // Faixa inferior (puxador de redimensionar)
        ui.c.fill_rect(0.0, h - 15.0, w, 15.0, &vgrad(h - 15.0, h, &[(0.0, rgba(232, 232, 236, 255)), (1.0, rgba(214, 214, 218, 255))]));
        ui.c.hline(0.0, h - 15.0, w, rgba(150, 150, 156, 255));
        if let Some((t, at)) = &self.note {
            if at.elapsed() < Duration::from_secs(3) {
                ui.fonts.draw(ui.c, t, 8.0, h - 4.0, 10.0, false, rgba(60, 60, 66, 255));
                ui.wake_after(Duration::from_millis(500));
            } else {
                self.note = None;
            }
        }
        // Botão direito na imagem: menu com copiar, Lixeira, girar…
        if self.ctx.is_none() && self.open_fb.is_none() && self.doc.is_some() && ui.right_clicked(area) {
            // No Glove, o menu é solto (por cima de tudo); a escolha volta como ação de menu.
            let items: Vec<MenuItem> = CTX.iter().map(|(id, label)| if id.is_empty() { MenuItem::Separator } else { MenuItem::new(id, tr(label), "") }).collect();
            if !ui.context_menu(ui.pointer(), &items) {
                self.ctx = Some(ui.pointer());
            }
        }
        if let Some(pos) = self.ctx {
            let r = ctx_rect(w, h, pos);
            let has = self.doc.is_some();
            let chosen = ui.unreserved(|ui| {
                ui.c.fill_rect(r.x + 3.0, r.y + 4.0, r.w, r.h, &solid(rgba(0, 0, 0, 50)));
                ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(246, 247, 249, 252)));
                ui.c.stroke(rrect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 0.0), &solid(rgba(0, 0, 0, 80)), 1.0);
                let mut y = r.y + 4.0;
                let mut chosen = None;
                for (id, label) in CTX {
                    let label = tr(label);
                    if id.is_empty() {
                        ui.c.hline(r.x + 1.0, y + 4.0, r.w - 2.0, rgba(214, 214, 218, 255));
                        y += 9.0;
                        continue;
                    }
                    let on = has || id == "open";
                    let row = Rect::new(r.x, y, r.w, 20.0);
                    let hit = ui.hit(row);
                    if hit.hover && on {
                        ui.c.fill_rect(row.x, row.y, row.w, row.h, &solid(ui.theme.menu_hot));
                    }
                    let col = if !on { rgba(160, 160, 160, 255) } else if hit.hover { Color::WHITE } else { rgba(20, 20, 20, 255) };
                    ui.fonts.draw(ui.c, label, r.x + 16.0, y + 14.5, 13.0, false, col);
                    if hit.clicked && on {
                        chosen = Some(id);
                    }
                    y += 20.0;
                }
                chosen
            });
            if let Some(a) = chosen {
                self.ctx = None;
                self.action(a, ui, area);
                ui.redraw = true;
            } else if ui.keys().iter().any(|k| k.key == Key::Escape) {
                self.ctx = None;
            }
        }
        ui.set_edited(self.unsaved());
        // Fechar com desenhos não salvos: pergunta antes.
        if self.ask_close {
            let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let title = tr!("Deseja salvar os desenhos feitos em “{}”?", name);
            match ui.alert(glove_ui::AlertKind::Caution, &title, tr!("Se você não salvar, os desenhos serão perdidos."), &[tr!("Não salvar"), tr!("Cancelar"), tr!("Salvar")]) {
                Some(0) => {
                    self.strokes.clear();
                    self.image_dirty = false;
                    ui.close = true;
                }
                Some(2) => {
                    self.ask_close = false;
                    if self.save_drawing(ui) {
                        ui.close = true;
                    }
                    ui.redraw = true;
                }
                Some(_) => {
                    self.ask_close = false;
                    ui.redraw = true;
                }
                None => {}
            }
        }
        // Imprimir.
        if let Some(p) = &mut self.print {
            if ui.print_sheet(p) {
                self.print = None;
                ui.redraw = true;
            }
        }
        // Diálogo Abrir.
        if let Some(fb) = &mut self.open_fb {
            if let Some(c) = ui.file_sheet(fb) {
                self.open_fb = None;
                if let Choice::Picked(p) = c {
                    self.load(p);
                }
                ui.redraw = true;
            }
        }
    }

    fn menus(&self) -> Vec<Menu> {
        if let Some(r) = &self.reader {
            return r.menus();
        }
        let has = self.image.is_some();
        let pdf = matches!(self.doc, Some(Doc::Pdf { .. }));
        vec![
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("open", tr!("Abrir…"), "Ctrl+O"),
                    MenuItem::new("reveal", tr!("Mostrar no Arquivos"), "Ctrl+Shift+R"),
                    MenuItem::new("save", tr!("Salvar"), "Ctrl+S").enabled(self.unsaved()),
                    MenuItem::new("trash", tr!("Mover para a Lixeira"), "Ctrl+BackSpace").enabled(self.doc.is_some()),
                    MenuItem::Separator,
                    MenuItem::new("print", tr!("Imprimir…"), "Ctrl+P").enabled(self.path.is_some()),
                    MenuItem::Separator,
                    MenuItem::new("close", tr!("Fechar"), "Ctrl+W"),
                ],
            ),
            Menu::new(
                tr!("Editar"),
                vec![
                    MenuItem::new("undo", tr!("Desfazer Traço"), "Ctrl+Z").enabled(!self.strokes.is_empty()),
                    MenuItem::Separator,
                    MenuItem::new("copy", tr!("Copiar Imagem"), "Ctrl+C").enabled(self.doc.is_some()),
                    MenuItem::Separator,
                    MenuItem::new("draw", tr!("Desenhar"), "Ctrl+D").enabled(self.can_draw()).checked(self.draw),
                    MenuItem::new("clear", tr!("Limpar Desenhos"), "").enabled(!self.strokes.is_empty()),
                ],
            ),
            Menu::new(
                tr!("Visualizar"),
                vec![
                    MenuItem::new("sidebar", if self.sidebar { tr!("Ocultar Miniaturas") } else { tr!("Mostrar Miniaturas") }, "Ctrl+Shift+M").enabled(self.doc.is_some()),
                    MenuItem::Separator,
                    MenuItem::new("bigger", tr!("Ampliar"), "Ctrl+equal").enabled(has),
                    MenuItem::new("smaller", tr!("Reduzir"), "Ctrl+minus").enabled(has),
                    MenuItem::Separator,
                    MenuItem::new("actual", tr!("Tamanho real"), "Ctrl+0").enabled(has).checked(self.zoom == Some(1.0)),
                    MenuItem::new("fit", tr!("Ajustar à janela"), "Ctrl+9").enabled(has).checked(self.zoom.is_none()),
                ],
            ),
            Menu::new(
                tr!("Imagem"),
                vec![
                    MenuItem::new("rot-left", tr!("Girar à esquerda"), "Ctrl+L").enabled(has),
                    MenuItem::new("rot-right", tr!("Girar à direita"), "Ctrl+R").enabled(has),
                ],
            ),
            Menu::new(
                tr!("Ir"),
                vec![
                    MenuItem::new("next", if pdf { tr!("Próxima página") } else { tr!("Próxima imagem") }, "Right"),
                    MenuItem::new("prev", if pdf { tr!("Página anterior") } else { tr!("Imagem anterior") }, "Left"),
                    MenuItem::Separator,
                    MenuItem::new("first", tr!("Primeira"), "Home"),
                    MenuItem::new("last", tr!("Última"), "End"),
                ],
            ),
        ]
    }

    fn close_requested(&mut self) -> bool {
        if self.unsaved() {
            self.ask_close = true;
            return false;
        }
        // The marks of a PDF are written before the window goes.
        if let Some(r) = &mut self.reader {
            r.finish();
        }
        let _ = std::fs::remove_dir_all(cache_dir());
        true
    }
}

pub fn main() {
    // "--draw ARQUIVO" (a captura de tela abre assim): já com a caneta na mão.
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let draw = args.first().is_some_and(|a| a == "--draw");
    if draw {
        args.remove(0);
    }
    let mut viewer = Viewer::new(args.into_iter().next().map(PathBuf::from));
    viewer.draw = draw && viewer.can_draw();
    // Janela do tamanho da imagem (dentro de limites razoáveis); PDF em formato de página.
    let (w, h) = match (&viewer.reader, &viewer.doc) {
        (Some(r), _) => (r.first_page_size().0 * 1.2, r.first_page_size().1 * 1.2),
        (_, Some(Doc::Pdf { size_pt, .. })) => (size_pt.0 * 1.2, size_pt.1 * 1.2),
        _ => viewer.image.as_ref().map(|i| i.size()).unwrap_or((640.0, 480.0)),
    };
    // Cabe com a barra de menu, a de ferramentas e o Dock numa tela pequena.
    // A book gets a taller window (the compositor keeps it inside the screen).
    let k = if viewer.reader.is_some() { (900.0 / w).min(680.0 / h).min(1.0) } else { (900.0 / w).min(520.0 / h).min(1.0) };
    let side = match &viewer.reader {
        Some(r) if r.has_sidebar() => 148 + 16,
        Some(_) => 16,
        None if viewer.sidebar => SIDEBAR_W as u32,
        None => 0,
    };
    let bar = if viewer.draw { DRAW_H as u32 } else { 0 };
    // Largura mínima: cabem a barra de ferramentas e a faixa de desenho.
    let size = (((w * k) as u32 + 24 + side).max(if viewer.draw { 740 } else if viewer.reader.is_some() { 800 } else { 480 }), ((h * k) as u32 + 24 + 15 + TOOLBAR_H as u32 + bar).max(300));
    let opts = WindowOptions { title: "Visualizador".into(), app_id: "glove.Viewer".into(), size, fixed: false, min_size: None };
    if let Err(e) = run(opts, viewer) {
        eprintln!("glove-view: {e}");
    }
    let _ = std::fs::remove_dir_all(cache_dir());
}

#[cfg(test)]
mod tests {
    /// Opening another document: the thread of the one before writes only into its own
    /// results (never in the new ones) and knows it can stop.
    #[test]
    fn outro_documento_nao_recebe_as_miniaturas_do_anterior() {
        use super::*;
        let mut jobs: Arc<Mutex<Jobs>> = Arc::default();
        let old = jobs.clone();
        assert!(!orphaned(&old));
        jobs = Arc::default();
        // A thumbnail of the old folder arriving late.
        old.lock().unwrap().thumbs.insert(0, Pixmap::new(1, 1).unwrap());
        assert!(orphaned(&old));
        assert!(jobs.lock().unwrap().thumbs.is_empty());
        assert!(!orphaned(&jobs.clone()));
    }

    /// Going through the pages fast: page 2 (asked last) is drawn first, and page 1 arrives
    /// after it; page 2 stays.
    #[test]
    fn a_pagina_atrasada_nao_toma_o_lugar_da_pedida() {
        use super::*;
        let jobs: Arc<Mutex<Jobs>> = Arc::default();
        jobs.lock().unwrap().want = Some((0, 96));
        jobs.lock().unwrap().want = Some((1, 96));
        deliver(&jobs, 1, 96, Ok(Pixmap::new(2, 1).unwrap()));
        deliver(&jobs, 0, 96, Ok(Pixmap::new(1, 1).unwrap()));
        let got = jobs.lock().unwrap().page.take();
        assert!(matches!(got, Some((1, 96, Ok(ref p))) if p.width() == 2));
    }

    #[test]
    fn le_o_pdfinfo() {
        let (n, s) = super::parse_pdfinfo("Title: x\nPages:          12\nPage size:      595.276 x 841.89 pts (A4)\n");
        assert_eq!(n, 12);
        assert!((s.0 - 595.276).abs() < 0.01 && (s.1 - 841.89).abs() < 0.01);
    }
}
