//! The thread that owns an open PDF. The library does not allow two threads on one
//! document, so everything goes through here: the pieces of page drawn for the screen
//! (tiles), the text, the annotations and saving. The window asks and collects the answers
//! at the start of a frame; nothing of this runs inside a frame.

#![allow(unsafe_op_in_unsafe_fn)]

use super::ffi::{self, Api, PColor, PPoint, PQuad, PRect, Ptr};
use super::model::{from_pdf, to_pdf, Annot, Box4, Kind, PageText};
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

/// The side of a tile, in pixels of the screen.
pub const TILE: i32 = 512;

/// The colour of the paper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tint {
    #[default]
    White,
    Sepia,
    Night,
}

impl Tint {
    /// The colour of an empty page (what shows before its tiles).
    pub fn paper(self) -> [u8; 3] {
        match self {
            Tint::White => [255, 255, 255],
            Tint::Sepia => [248, 238, 214],
            Tint::Night => [28, 28, 28],
        }
    }

    /// One pixel of the page as drawn (black on white) in this paper.
    pub fn apply(self, [r, g, b]: [u8; 3]) -> [u8; 3] {
        match self {
            Tint::White => [r, g, b],
            Tint::Sepia => {
                let p = self.paper();
                [(r as u32 * p[0] as u32 / 255) as u8, (g as u32 * p[1] as u32 / 255) as u8, (b as u32 * p[2] as u32 / 255) as u8]
            }
            Tint::Night => {
                // Light and dark change places and the colours keep their hue (a yellow
                // mark stays yellow); then into the range of the dark paper.
                let (mx, mn) = (r.max(g).max(b) as i32, r.min(g).min(b) as i32);
                let d = 255 - mx - mn;
                let f = |c: u8| (28 + ((c as i32 + d).clamp(0, 255) * 204) / 255) as u8;
                [f(r), f(g), f(b)]
            }
        }
    }
}

/// Which piece of which page, at which size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub page: u32,
    /// Pixels per point, as the bits of an `f32`.
    pub scale: u32,
    pub tx: i32,
    pub ty: i32,
    pub tint: Tint,
    /// Grows when the annotations of the page change: the tiles of before are old.
    pub epoch: u32,
}

impl TileKey {
    pub fn scale(&self) -> f32 {
        f32::from_bits(self.scale)
    }
}

pub struct Tile {
    pub key: TileKey,
    pub w: u32,
    pub h: u32,
    /// RGBA, opaque.
    pub data: Vec<u8>,
    /// How long the library took to draw it.
    pub ms: f32,
}

#[derive(Clone, Debug, Default)]
pub struct DocInfo {
    /// The size of each page, in points.
    pub pages: Vec<(f32, f32)>,
    pub title: String,
    /// What names this document wherever the file goes (empty when it has none).
    pub id: String,
    pub can_annotate: bool,
    pub library: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineItem {
    pub title: String,
    pub level: usize,
    pub page: Option<usize>,
    /// From the top of the page, in points.
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Page(usize, f32),
    Uri(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub area: Box4,
    pub target: Target,
}

impl Op {
    fn name(&self) -> &'static str {
        match self {
            Op::Text(_) => "text",
            Op::Annots(_) => "annots",
            Op::Links(_) => "links",
            Op::Outline => "outline",
            Op::AddMarkup { .. } => "add-markup",
            Op::AddNote { .. } => "add-note",
            Op::Edit { .. } => "edit",
            Op::Remove { .. } => "remove",
            Op::Save(_) => "save",
            Op::Search { .. } => "search",
        }
    }
}

pub enum Op {
    Text(usize),
    Annots(usize),
    Links(usize),
    Outline,
    AddMarkup { page: usize, kind: Kind, color: [u8; 3], quads: Vec<Box4>, text: String },
    AddNote { page: usize, at: (f32, f32), color: [u8; 3], text: String },
    Edit { page: usize, index: usize, color: Option<[u8; 3]>, text: Option<String> },
    Remove { page: usize, index: usize },
    Save(PathBuf),
    /// Every page that has `query`, one answer per page with hits and one at the end.
    Search { query: String, serial: u64 },
}

pub enum Reply {
    Tile(Tile),
    Text(usize, PageText),
    Annots(usize, Vec<Annot>),
    Links(usize, Vec<Link>),
    Outline(Vec<OutlineItem>),
    /// The annotations of the page changed (its tiles are old).
    Changed(usize),
    Saved(Result<(), String>),
    Found { serial: u64, page: usize, hits: Vec<(std::ops::Range<usize>, Vec<Box4>)> },
    SearchDone { serial: u64 },
}

#[derive(Default)]
struct State {
    ops: VecDeque<Op>,
    /// The tiles wanted now, the most wanted first (replaced whole by the window).
    tiles: Vec<TileKey>,
    busy: Option<TileKey>,
    working: bool,
    replies: Vec<Reply>,
    quit: bool,
}

struct Shared {
    state: Mutex<State>,
    cv: Condvar,
    /// GLOVE_PROF: the time of each operation is told.
    prof: bool,
}

pub struct Engine {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub info: DocInfo,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().quit = true;
        self.shared.cv.notify_all();
        // The document is closed by its thread before this returns: the library must not
        // be closing a document while the process ends.
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Engine {
    /// Opens the PDF in a thread of its own; waits only for the sizes of the pages.
    pub fn open(path: &Path) -> Result<Self, String> {
        let api = ffi::api().map_err(str::to_string)?;
        let shared = Arc::new(Shared { state: Mutex::new(State::default()), cv: Condvar::new(), prof: std::env::var_os("GLOVE_PROF").is_some() });
        let (tx, rx) = std::sync::mpsc::channel();
        let (sh, p) = (shared.clone(), path.to_path_buf());
        let thread = std::thread::Builder::new()
            .name("pdf-engine".into())
            .spawn(move || {
                let doc = match Doc::open(api, &p) {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let _ = tx.send(Ok(doc.info()));
                run(doc, &sh);
            })
            .map_err(|e| e.to_string())?;
        let info = rx.recv().map_err(|e| e.to_string())??;
        Ok(Self { shared, thread: Some(thread), info })
    }

    pub fn push(&self, op: Op) {
        self.shared.state.lock().unwrap().ops.push_back(op);
        self.shared.cv.notify_all();
    }

    /// The tiles wanted now, the most wanted first. The one being drawn is not asked twice.
    pub fn want_tiles(&self, mut tiles: Vec<TileKey>) {
        let mut st = self.shared.state.lock().unwrap();
        if let Some(b) = st.busy {
            tiles.retain(|t| *t != b);
        }
        if st.tiles != tiles {
            st.tiles = tiles;
            self.shared.cv.notify_all();
        }
    }

    pub fn drain(&self) -> Vec<Reply> {
        std::mem::take(&mut self.shared.state.lock().unwrap().replies)
    }

    /// Something asked is still to come.
    pub fn pending(&self) -> bool {
        let st = self.shared.state.lock().unwrap();
        st.working || !st.ops.is_empty() || !st.tiles.is_empty() || !st.replies.is_empty()
    }
}

fn run(mut doc: Doc, sh: &Shared) {
    enum Job {
        Op(Op),
        Tile(TileKey),
    }
    loop {
        let job = {
            let mut st = sh.state.lock().unwrap();
            loop {
                if st.quit {
                    return;
                }
                if let Some(op) = st.ops.pop_front() {
                    st.working = true;
                    break Job::Op(op);
                }
                if !st.tiles.is_empty() {
                    let t = st.tiles.remove(0);
                    st.busy = Some(t);
                    st.working = true;
                    break Job::Tile(t);
                }
                st.working = false;
                st = sh.cv.wait(st).unwrap();
            }
        };
        let mut out = Vec::new();
        match job {
            Job::Tile(k) => {
                if let Some(t) = doc.tile(k) {
                    out.push(Reply::Tile(t));
                }
            }
            Job::Op(op) => {
                let (t0, name) = (std::time::Instant::now(), op.name());
                doc.op(op, &mut out, sh);
                if sh.prof {
                    eprintln!("glove-view: engine {name} {:.1} ms", t0.elapsed().as_secs_f32() * 1000.0);
                }
            }
        }
        let mut st = sh.state.lock().unwrap();
        st.busy = None;
        st.replies.append(&mut out);
    }
}

/// The open document (only the engine thread touches it).
struct Doc {
    a: &'static Api,
    doc: Ptr,
    path: PathBuf,
    sizes: Vec<(f32, f32)>,
    /// A few pages kept open (the last ones used).
    pages: VecDeque<(usize, Ptr)>,
    texts: HashMap<usize, PageText>,
}

impl Drop for Doc {
    fn drop(&mut self) {
        self.close();
    }
}

fn uri_of(a: &Api, path: &Path) -> Result<CString, String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) });
    let c = CString::new(abs.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    unsafe {
        let mut err = std::ptr::null_mut();
        let u = (a.g_filename_to_uri)(c.as_ptr(), std::ptr::null(), &mut err);
        if u.is_null() {
            return Err(ffi::take_error(a, err));
        }
        let s = CStr::from_ptr(u).to_owned();
        (a.g_free)(u as Ptr);
        Ok(s)
    }
}

impl Doc {
    fn open(a: &'static Api, path: &Path) -> Result<Self, String> {
        let doc = Self::load(a, path)?;
        let mut d = Self { a, doc, path: path.to_path_buf(), sizes: Vec::new(), pages: VecDeque::new(), texts: HashMap::new() };
        let n = unsafe { (a.poppler_document_get_n_pages)(doc) }.max(0) as usize;
        for i in 0..n {
            let p = d.page(i);
            let (mut w, mut h) = (0.0f64, 0.0f64);
            if !p.is_null() {
                unsafe { (a.poppler_page_get_size)(p, &mut w, &mut h) };
            }
            d.sizes.push((w.max(1.0) as f32, h.max(1.0) as f32));
        }
        Ok(d)
    }

    fn load(a: &Api, path: &Path) -> Result<Ptr, String> {
        let uri = uri_of(a, path)?;
        unsafe {
            let mut err = std::ptr::null_mut();
            let doc = (a.poppler_document_new_from_file)(uri.as_ptr(), std::ptr::null(), &mut err);
            if doc.is_null() {
                return Err(ffi::take_error(a, err));
            }
            Ok(doc)
        }
    }

    fn close(&mut self) {
        unsafe {
            for (_, p) in self.pages.drain(..) {
                (self.a.g_object_unref)(p);
            }
            if !self.doc.is_null() {
                (self.a.g_object_unref)(self.doc);
                self.doc = std::ptr::null_mut();
            }
        }
    }

    fn info(&self) -> DocInfo {
        let a = self.a;
        unsafe {
            let title = ffi::take_string(a, (a.poppler_document_get_title)(self.doc)).unwrap_or_default();
            let (mut perm, mut upd) = (std::ptr::null_mut(), std::ptr::null_mut());
            let mut id = String::new();
            if (a.poppler_document_get_id)(self.doc, &mut perm, &mut upd) != 0 {
                // 32 bytes, not ended by a zero.
                if !perm.is_null() {
                    id = std::slice::from_raw_parts(perm as *const u8, 32).iter().filter(|b| b.is_ascii_alphanumeric()).map(|b| *b as char).collect();
                    (a.g_free)(perm as Ptr);
                }
                if !upd.is_null() {
                    (a.g_free)(upd as Ptr);
                }
            }
            // POPPLER_PERMISSIONS_OK_TO_ADD_NOTES = 1 << 3.
            let can_annotate = (a.poppler_document_get_permissions)(self.doc) & (1 << 3) != 0;
            let library = CStr::from_ptr((a.poppler_get_version)()).to_string_lossy().into_owned();
            DocInfo { pages: self.sizes.clone(), title, id, can_annotate, library }
        }
    }

    fn page(&mut self, i: usize) -> Ptr {
        if let Some(k) = self.pages.iter().position(|p| p.0 == i) {
            let e = self.pages.remove(k).unwrap();
            self.pages.push_front(e);
            return e.1;
        }
        let p = unsafe { (self.a.poppler_document_get_page)(self.doc, i as i32) };
        if p.is_null() {
            return p;
        }
        self.pages.push_front((i, p));
        while self.pages.len() > 8 {
            if let Some((_, old)) = self.pages.pop_back() {
                unsafe { (self.a.g_object_unref)(old) };
            }
        }
        p
    }

    fn page_h(&self, i: usize) -> f32 {
        self.sizes.get(i).map(|s| s.1).unwrap_or(0.0)
    }

    fn tile(&mut self, k: TileKey) -> Option<Tile> {
        let (pw, ph) = *self.sizes.get(k.page as usize)?;
        let s = k.scale();
        let (full_w, full_h) = ((pw * s).ceil() as i32, (ph * s).ceil() as i32);
        let (x0, y0) = (k.tx * TILE, k.ty * TILE);
        let (w, h) = ((full_w - x0).min(TILE), (full_h - y0).min(TILE));
        if w <= 0 || h <= 0 {
            return None;
        }
        let page = self.page(k.page as usize);
        if page.is_null() {
            return None;
        }
        let a = self.a;
        let mut data = vec![0u8; (w * h * 4) as usize];
        let t0 = std::time::Instant::now();
        unsafe {
            let surf = (a.cairo_image_surface_create_for_data)(data.as_mut_ptr(), ffi::CAIRO_FORMAT_RGB24, w, h, w * 4);
            let cr = (a.cairo_create)(surf);
            (a.cairo_set_source_rgb)(cr, 1.0, 1.0, 1.0);
            (a.cairo_paint)(cr);
            (a.cairo_translate)(cr, -x0 as f64, -y0 as f64);
            (a.cairo_scale)(cr, s as f64, s as f64);
            (a.poppler_page_render)(page, cr);
            (a.cairo_destroy)(cr);
            (a.cairo_surface_flush)(surf);
            (a.cairo_surface_destroy)(surf);
        }
        // Cairo: blue, green, red, unused. The GPU: red, green, blue, opaque.
        for px in data.chunks_exact_mut(4) {
            let [r, g, b] = k.tint.apply([px[2], px[1], px[0]]);
            px.copy_from_slice(&[r, g, b, 255]);
        }
        Some(Tile { key: k, w: w as u32, h: h as u32, data, ms: t0.elapsed().as_secs_f32() * 1000.0 })
    }

    fn text(&mut self, i: usize) -> PageText {
        if let Some(t) = self.texts.get(&i) {
            return t.clone();
        }
        let page = self.page(i);
        let a = self.a;
        let mut out = PageText::default();
        if !page.is_null() {
            unsafe {
                let text = ffi::take_string(a, (a.poppler_page_get_text)(page)).unwrap_or_default();
                let (mut rects, mut n): (*mut PRect, u32) = (std::ptr::null_mut(), 0);
                if (a.poppler_page_get_text_layout)(page, &mut rects, &mut n) != 0 && !rects.is_null() {
                    let boxes = std::slice::from_raw_parts(rects, n as usize).iter().map(|r| Box4::new(r.x1 as f32, r.y1 as f32, r.x2 as f32, r.y2 as f32)).collect();
                    (a.g_free)(rects as Ptr);
                    out = PageText::new(&text, boxes);
                }
            }
        }
        self.texts.insert(i, out.clone());
        out
    }

    fn kind_of(t: i32) -> Option<Kind> {
        Some(match t {
            ffi::ANNOT_HIGHLIGHT => Kind::Highlight,
            ffi::ANNOT_UNDERLINE => Kind::Underline,
            ffi::ANNOT_STRIKE_OUT => Kind::StrikeOut,
            ffi::ANNOT_SQUIGGLY => Kind::Squiggly,
            ffi::ANNOT_TEXT => Kind::Note,
            _ => return None,
        })
    }

    /// Runs `f` on the `index`th annotation of the page (in the order of its list).
    fn with_annot(&mut self, page_i: usize, index: usize, f: impl FnOnce(&Api, Ptr, Ptr)) -> bool {
        let page = self.page(page_i);
        if page.is_null() {
            return false;
        }
        let a = self.a;
        unsafe {
            let list = (a.poppler_page_get_annot_mapping)(page);
            let mut l = list;
            let mut i = 0;
            let mut found = false;
            while !l.is_null() {
                if i == index {
                    let m = (*l).data as *mut ffi::AnnotMapping;
                    f(a, page, (*m).annot);
                    found = true;
                    break;
                }
                i += 1;
                l = (*l).next;
            }
            (a.poppler_page_free_annot_mapping)(list);
            found
        }
    }

    fn annots(&mut self, page_i: usize) -> Vec<Annot> {
        let page = self.page(page_i);
        let h = self.page_h(page_i);
        let text = self.text(page_i);
        let a = self.a;
        let mut out = Vec::new();
        if page.is_null() {
            return out;
        }
        unsafe {
            let list = (a.poppler_page_get_annot_mapping)(page);
            let mut l = list;
            let mut index = 0;
            while !l.is_null() {
                let m = &*((*l).data as *mut ffi::AnnotMapping);
                if let Some(kind) = Self::kind_of((a.poppler_annot_get_annot_type)(m.annot)) {
                    let area = from_pdf(m.area.x1, m.area.y1, m.area.x2, m.area.y2, h);
                    let c = (a.poppler_annot_get_color)(m.annot);
                    let color = if c.is_null() {
                        [255, 226, 64]
                    } else {
                        let v = [((*c).red >> 8) as u8, ((*c).green >> 8) as u8, ((*c).blue >> 8) as u8];
                        (a.g_free)(c as Ptr);
                        v
                    };
                    let mut quads = Vec::new();
                    if kind.is_markup() {
                        let arr = (a.poppler_annot_text_markup_get_quadrilaterals)(m.annot);
                        if !arr.is_null() {
                            let qs = std::slice::from_raw_parts((*arr).data as *const PQuad, (*arr).len as usize);
                            for q in qs {
                                let xs = [q.p1.x, q.p2.x, q.p3.x, q.p4.x];
                                let ys = [q.p1.y, q.p2.y, q.p3.y, q.p4.y];
                                let (x1, x2) = (xs.iter().cloned().fold(f64::MAX, f64::min), xs.iter().cloned().fold(f64::MIN, f64::max));
                                let (y1, y2) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
                                quads.push(from_pdf(x1, y1, x2, y2, h));
                            }
                            (a.g_array_unref)(arr);
                        }
                    }
                    let quote = if kind.is_markup() { super::model::quote_of(&text, &quads) } else { String::new() };
                    out.push(Annot {
                        index,
                        page: page_i,
                        kind,
                        color,
                        quads,
                        area,
                        text: ffi::take_string(a, (a.poppler_annot_get_contents)(m.annot)).unwrap_or_default(),
                        author: if kind == Kind::Note || kind.is_markup() { ffi::take_string(a, (a.poppler_annot_markup_get_label)(m.annot)).unwrap_or_default() } else { String::new() },
                        quote,
                    });
                }
                index += 1;
                l = (*l).next;
            }
            (a.poppler_page_free_annot_mapping)(list);
        }
        out
    }

    fn add_markup(&mut self, page_i: usize, kind: Kind, color: [u8; 3], quads: &[Box4], text: &str) -> bool {
        if quads.is_empty() {
            return false;
        }
        let page = self.page(page_i);
        if page.is_null() {
            return false;
        }
        let h = self.page_h(page_i);
        let a = self.a;
        unsafe {
            let arr = (a.g_array_new)(0, 0, std::mem::size_of::<PQuad>() as u32);
            let mut all = quads[0];
            for q in quads {
                all = all.union(q);
                let (x1, y1, x2, y2) = to_pdf(q, h);
                // Top left, top right, bottom left, bottom right (what the readers expect).
                let pq = PQuad { p1: PPoint { x: x1, y: y2 }, p2: PPoint { x: x2, y: y2 }, p3: PPoint { x: x1, y: y1 }, p4: PPoint { x: x2, y: y1 } };
                (a.g_array_append_vals)(arr, &pq as *const PQuad as *const c_void, 1);
            }
            let (x1, y1, x2, y2) = to_pdf(&all, h);
            let mut rect = PRect { x1, y1, x2, y2 };
            let new = match kind {
                Kind::Highlight => a.poppler_annot_text_markup_new_highlight,
                Kind::Underline => a.poppler_annot_text_markup_new_underline,
                Kind::StrikeOut => a.poppler_annot_text_markup_new_strikeout,
                Kind::Squiggly => a.poppler_annot_text_markup_new_squiggly,
                Kind::Note => {
                    (a.g_array_unref)(arr);
                    return false;
                }
            };
            let annot = new(self.doc, &mut rect, arr);
            (a.g_array_unref)(arr);
            if annot.is_null() {
                return false;
            }
            Self::set_color(a, annot, color);
            Self::set_text(a, annot, text);
            (a.poppler_page_add_annot)(page, annot);
            (a.g_object_unref)(annot);
        }
        true
    }

    unsafe fn set_color(a: &Api, annot: Ptr, c: [u8; 3]) {
        let mut pc = PColor { red: c[0] as u16 * 257, green: c[1] as u16 * 257, blue: c[2] as u16 * 257 };
        (a.poppler_annot_set_color)(annot, &mut pc);
    }

    unsafe fn set_text(a: &Api, annot: Ptr, text: &str) {
        if let Ok(c) = CString::new(text.replace('\0', "")) {
            (a.poppler_annot_set_contents)(annot, c.as_ptr());
        }
    }

    fn add_note(&mut self, page_i: usize, at: (f32, f32), color: [u8; 3], text: &str) -> bool {
        let page = self.page(page_i);
        if page.is_null() {
            return false;
        }
        let h = self.page_h(page_i);
        let a = self.a;
        let (x1, y1, x2, y2) = to_pdf(&Box4::new(at.0, at.1, at.0 + NOTE_SIDE, at.1 + NOTE_SIDE), h);
        unsafe {
            let mut rect = PRect { x1, y1, x2, y2 };
            let annot = (a.poppler_annot_text_new)(self.doc, &mut rect);
            if annot.is_null() {
                return false;
            }
            Self::set_color(a, annot, color);
            Self::set_text(a, annot, text);
            (a.poppler_page_add_annot)(page, annot);
            (a.g_object_unref)(annot);
        }
        true
    }

    /// Saves to `to` through a temporary file beside it: the file there is only replaced by
    /// a complete one. Then the document is opened again from what was written (the library
    /// refuses a second save over a file that changed since it was opened).
    fn save(&mut self, to: &Path) -> Result<(), String> {
        let dir = to.parent().filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "document.pdf".into());
        let tmp = dir.join(format!(".{name}.{}.saving", std::process::id()));
        let uri = uri_of(self.a, &tmp)?;
        let ok = unsafe {
            let mut err = std::ptr::null_mut();
            if (self.a.poppler_document_save)(self.doc, uri.as_ptr(), &mut err) == 0 {
                Err(ffi::take_error(self.a, err))
            } else {
                Ok(())
            }
        };
        // What was written has to be a PDF that opens, before it takes the place of the file.
        let checked = ok.and_then(|()| {
            let d = Self::load(self.a, &tmp)?;
            unsafe { (self.a.g_object_unref)(d) };
            Ok(())
        });
        if let Err(e) = checked {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        // The permissions of the file it replaces.
        if let Ok(m) = std::fs::metadata(to) {
            let _ = std::fs::set_permissions(&tmp, m.permissions());
        }
        if let Err(e) = std::fs::rename(&tmp, to) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.to_string());
        }
        let fresh = Self::load(self.a, to)?;
        self.close();
        self.doc = fresh;
        self.path = to.to_path_buf();
        Ok(())
    }

    unsafe fn dest_of(&self, d: *mut ffi::Dest) -> Option<(usize, f32)> {
        if d.is_null() {
            return None;
        }
        let a = self.a;
        if (*d).kind == ffi::DEST_NAMED && !(*d).named_dest.is_null() {
            let real = (a.poppler_document_find_dest)(self.doc, (*d).named_dest);
            if real.is_null() {
                return None;
            }
            let r = self.dest_of(real);
            (a.poppler_dest_free)(real);
            return r;
        }
        let page = ((*d).page_num - 1).max(0) as usize;
        let h = self.page_h(page);
        // `top` is in PDF coordinates; zero when the destination does not say where.
        let y = if (*d).top > 0.0 { (h - (*d).top as f32).clamp(0.0, h) } else { 0.0 };
        (page < self.sizes.len()).then_some((page, y))
    }

    unsafe fn target_of(&self, act: *mut ffi::Action) -> Option<Target> {
        if act.is_null() {
            return None;
        }
        match (*act).kind {
            ffi::ACTION_GOTO_DEST => self.dest_of((*act).target as *mut ffi::Dest).map(|(p, y)| Target::Page(p, y)),
            ffi::ACTION_URI if !(*act).target.is_null() => Some(Target::Uri(CStr::from_ptr((*act).target as *const _).to_string_lossy().into_owned())),
            _ => None,
        }
    }

    fn outline(&self) -> Vec<OutlineItem> {
        let mut out = Vec::new();
        unsafe {
            let it = (self.a.poppler_index_iter_new)(self.doc);
            if !it.is_null() {
                self.outline_level(it, 0, &mut out);
                (self.a.poppler_index_iter_free)(it);
            }
        }
        out
    }

    unsafe fn outline_level(&self, it: Ptr, level: usize, out: &mut Vec<OutlineItem>) {
        let a = self.a;
        loop {
            let act = (a.poppler_index_iter_get_action)(it);
            if !act.is_null() {
                let title = if (*act).title.is_null() { String::new() } else { CStr::from_ptr((*act).title).to_string_lossy().into_owned() };
                let (page, y) = match self.target_of(act) {
                    Some(Target::Page(p, y)) => (Some(p), y),
                    _ => (None, 0.0),
                };
                out.push(OutlineItem { title, level, page, y });
                (a.poppler_action_free)(act);
            }
            // A limit against a file made to loop.
            if level < 12 && out.len() < 20_000 {
                let child = (a.poppler_index_iter_get_child)(it);
                if !child.is_null() {
                    self.outline_level(child, level + 1, out);
                    (a.poppler_index_iter_free)(child);
                }
            }
            if (a.poppler_index_iter_next)(it) == 0 {
                break;
            }
        }
    }

    fn links(&mut self, page_i: usize) -> Vec<Link> {
        let page = self.page(page_i);
        let h = self.page_h(page_i);
        let mut out = Vec::new();
        if page.is_null() {
            return out;
        }
        unsafe {
            let list = (self.a.poppler_page_get_link_mapping)(page);
            let mut l = list;
            while !l.is_null() {
                let m = &*((*l).data as *mut ffi::LinkMapping);
                if let Some(target) = self.target_of(m.action) {
                    out.push(Link { area: from_pdf(m.area.x1, m.area.y1, m.area.x2, m.area.y2, h), target });
                }
                l = (*l).next;
            }
            (self.a.poppler_page_free_link_mapping)(list);
        }
        out
    }

    fn op(&mut self, op: Op, out: &mut Vec<Reply>, sh: &Shared) {
        let changed = |d: &mut Doc, page: usize, out: &mut Vec<Reply>| {
            out.push(Reply::Changed(page));
            out.push(Reply::Annots(page, d.annots(page)));
        };
        match op {
            Op::Text(p) => out.push(Reply::Text(p, self.text(p))),
            Op::Annots(p) => out.push(Reply::Annots(p, self.annots(p))),
            Op::Links(p) => out.push(Reply::Links(p, self.links(p))),
            Op::Outline => out.push(Reply::Outline(self.outline())),
            Op::AddMarkup { page, kind, color, quads, text } => {
                if self.add_markup(page, kind, color, &quads, &text) {
                    changed(self, page, out);
                }
            }
            Op::AddNote { page, at, color, text } => {
                if self.add_note(page, at, color, &text) {
                    changed(self, page, out);
                }
            }
            Op::Edit { page, index, color, text } => {
                let ok = self.with_annot(page, index, |a, _, annot| unsafe {
                    if let Some(c) = color {
                        Self::set_color(a, annot, c);
                    }
                    if let Some(t) = &text {
                        Self::set_text(a, annot, t);
                    }
                });
                if ok {
                    changed(self, page, out);
                }
            }
            Op::Remove { page, index } => {
                if self.with_annot(page, index, |a, pg, annot| unsafe { (a.poppler_page_remove_annot)(pg, annot) }) {
                    changed(self, page, out);
                }
            }
            Op::Save(to) => out.push(Reply::Saved(self.save(&to))),
            Op::Search { query, serial } => {
                for p in 0..self.sizes.len() {
                    // A newer search (or closing) ends this one.
                    {
                        let st = sh.state.lock().unwrap();
                        if st.quit || st.ops.iter().any(|o| matches!(o, Op::Search { .. })) {
                            return;
                        }
                    }
                    let t = self.text(p);
                    let hits: Vec<_> = t.find(&query).into_iter().map(|r| (r.clone(), t.line_boxes(r))).collect();
                    if !hits.is_empty() {
                        // Sent as they come: the first pages show while the rest is read.
                        sh.state.lock().unwrap().replies.push(Reply::Found { serial, page: p, hits });
                    }
                }
                out.push(Reply::SearchDone { serial });
            }
        }
    }
}

/// The side of the square a note alone takes on the page, in points.
pub const NOTE_SIDE: f32 = 18.0;

/// A PDF for the tests: `pages` pages of known text (a title and numbered lines), with an
/// outline entry per page and a link on the first one. Made by cairo, the same library the
/// reader draws with.
#[cfg(test)]
pub fn make_test_pdf(path: &Path, pages: usize) -> Vec<Vec<String>> {
    let a = ffi::api().expect("poppler and cairo");
    let c = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let mut all = Vec::new();
    unsafe {
        let surf = (a.cairo_pdf_surface_create)(c.as_ptr(), 595.0, 842.0);
        let cr = (a.cairo_create)(surf);
        for p in 0..pages {
            let title = CString::new(format!("Chapter {}", p + 1)).unwrap();
            let dest = CString::new(format!("page={} pos=[0 0]", p + 1)).unwrap();
            (a.cairo_pdf_surface_add_outline)(surf, 0, title.as_ptr(), dest.as_ptr(), 0);
            (a.cairo_set_font_size)(cr, 12.0);
            let mut lines = Vec::new();
            for i in 0..40 {
                let line = format!("Page {} line {}: the quick brown fox jumps over the lazy dog while studying.", p + 1, i + 1);
                (a.cairo_move_to)(cr, 60.0, 70.0 + i as f64 * 18.0);
                let lc = CString::new(line.clone()).unwrap();
                if p == 0 && i == 0 {
                    let (tag, attr) = (CString::new("Link").unwrap(), CString::new("uri='https://example.org/'").unwrap());
                    (a.cairo_tag_begin)(cr, tag.as_ptr(), attr.as_ptr());
                    (a.cairo_show_text)(cr, lc.as_ptr());
                    (a.cairo_tag_end)(cr, tag.as_ptr());
                } else {
                    (a.cairo_show_text)(cr, lc.as_ptr());
                }
                lines.push(line);
            }
            (a.cairo_show_page)(cr);
            all.push(lines);
        }
        (a.cairo_destroy)(cr);
        (a.cairo_surface_finish)(surf);
        (a.cairo_surface_destroy)(surf);
    }
    all
}

#[cfg(test)]
pub fn test_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("glove-view-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait<T>(e: &Engine, mut pick: impl FnMut(Reply) -> Option<T>) -> T {
        let t0 = std::time::Instant::now();
        loop {
            for r in e.drain() {
                if let Some(v) = pick(r) {
                    return v;
                }
            }
            assert!(t0.elapsed().as_secs() < 20, "the engine did not answer");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn tool(name: &str, args: &[&str]) -> Option<String> {
        let o = std::process::Command::new(name).args(args).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
    }

    #[test]
    fn opens_and_reads_the_text_as_pdftotext_does() {
        let dir = test_dir("text");
        let pdf = dir.join("t.pdf");
        let lines = make_test_pdf(&pdf, 3);
        let e = Engine::open(&pdf).unwrap();
        assert_eq!(e.info.pages, vec![(595.0, 842.0); 3]);
        e.push(Op::Text(1));
        let t = wait(&e, |r| if let Reply::Text(1, t) = r { Some(t) } else { None });
        assert_eq!(t.lines.len(), 40);
        assert_eq!(t.text(t.lines[0].clone()), lines[1][0]);
        // The judge: pdftotext of the same page.
        if let Some(judge) = tool("pdftotext", &["-f", "2", "-l", "2", "-layout", pdf.to_str().unwrap(), "-"]) {
            let ours = t.text(0..t.chars.len());
            let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(norm(&ours), norm(&judge));
        }
        // The word under a point of the first line.
        let i = t.char_at(62.0, 66.0, false).unwrap();
        assert_eq!(t.text(t.word_at(i)), "Page");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_tile_is_as_sharp_as_pdftoppm() {
        let dir = test_dir("tile");
        let pdf = dir.join("t.pdf");
        make_test_pdf(&pdf, 1);
        let e = Engine::open(&pdf).unwrap();
        // 800%: 8 pixels per point. The tile that holds the start of the first line.
        let scale = 8.0f32;
        let key = TileKey { page: 0, scale: scale.to_bits(), tx: 0, ty: 0, tint: Tint::White, epoch: 0 };
        e.want_tiles(vec![key]);
        let t = wait(&e, |r| if let Reply::Tile(t) = r { Some(t) } else { None });
        assert_eq!((t.w, t.h), (512, 512));
        // There is ink in it (the text starts at 60 pt = 480 px).
        let dark = t.data.chunks_exact(4).filter(|p| p[0] < 100).count();
        assert!(dark > 200, "the tile has no text: {dark} dark pixels");
        // The judge: the same region by pdftoppm at 576 dpi (8 × 72).
        let prefix = dir.join("judge");
        if tool("pdftoppm", &["-r", "576", "-x", "0", "-y", "0", "-W", "512", "-H", "512", "-f", "1", "-l", "1", "-singlefile", pdf.to_str().unwrap(), prefix.to_str().unwrap()]).is_some() {
            let ppm = std::fs::read(prefix.with_extension("ppm")).unwrap();
            // "P6\n512 512\n255\n" and then RGB.
            let body = &ppm[ppm.len() - 512 * 512 * 3..];
            let diff: u64 = t.data.chunks_exact(4).zip(body.chunks_exact(3)).map(|(a, b)| (0..3).map(|i| (a[i] as i64 - b[i] as i64).unsigned_abs()).sum::<u64>()).sum();
            let mean = diff as f64 / (512.0 * 512.0 * 3.0) / 255.0;
            assert!(mean < 0.02, "mean difference per channel {:.4}", mean);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_paper_colours() {
        assert_eq!(Tint::White.apply([10, 20, 30]), [10, 20, 30]);
        assert_eq!(Tint::Sepia.apply([255, 255, 255]), Tint::Sepia.paper());
        assert_eq!(Tint::Sepia.apply([0, 0, 0]), [0, 0, 0]);
        // Night: the white paper is dark, the black text is light, a yellow mark stays yellow.
        assert_eq!(Tint::Night.apply([255, 255, 255]), Tint::Night.paper());
        let ink = Tint::Night.apply([0, 0, 0]);
        assert!(ink[0] > 220 && ink[0] == ink[1] && ink[1] == ink[2]);
        let y = Tint::Night.apply([255, 226, 64]);
        assert!(y[0] > y[2] + 80 && y[1] > y[2] + 60, "{y:?}");
    }

    #[test]
    fn outline_and_links() {
        let dir = test_dir("outline");
        let pdf = dir.join("t.pdf");
        make_test_pdf(&pdf, 3);
        let e = Engine::open(&pdf).unwrap();
        e.push(Op::Outline);
        let o = wait(&e, |r| if let Reply::Outline(o) = r { Some(o) } else { None });
        assert_eq!(o.iter().map(|i| (i.title.as_str(), i.page)).collect::<Vec<_>>(), vec![("Chapter 1", Some(0)), ("Chapter 2", Some(1)), ("Chapter 3", Some(2))]);
        e.push(Op::Links(0));
        let l = wait(&e, |r| if let Reply::Links(0, l) = r { Some(l) } else { None });
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].target, Target::Uri("https://example.org/".into()));
        // The link is on the first line (around y = 70).
        assert!(l[0].area.y1 < 72.0 && l[0].area.y2 > 60.0 && l[0].area.x1 < 70.0, "{:?}", l[0].area);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn search_finds_what_pdftotext_finds() {
        let dir = test_dir("search");
        let pdf = dir.join("t.pdf");
        make_test_pdf(&pdf, 3);
        let e = Engine::open(&pdf).unwrap();
        e.push(Op::Search { query: "lazy DOG".into(), serial: 7 });
        let mut total = 0;
        let mut pages = Vec::new();
        wait(&e, |r| match r {
            Reply::Found { serial: 7, page, hits } => {
                total += hits.len();
                pages.push(page);
                None
            }
            Reply::SearchDone { serial: 7 } => Some(()),
            _ => None,
        });
        assert_eq!(pages, vec![0, 1, 2]);
        if let Some(judge) = tool("pdftotext", &[pdf.to_str().unwrap(), "-"]) {
            assert_eq!(total, judge.to_lowercase().matches("lazy dog").count());
        }
        assert_eq!(total, 120);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn annotations_are_saved_in_the_pdf_and_read_back() {
        let dir = test_dir("annot");
        let pdf = dir.join("t.pdf");
        make_test_pdf(&pdf, 2);
        let original = std::fs::read(&pdf).unwrap();
        let e = Engine::open(&pdf).unwrap();
        assert!(e.info.can_annotate);
        e.push(Op::Text(0));
        let t = wait(&e, |r| if let Reply::Text(0, t) = r { Some(t) } else { None });
        // "quick brown" of the first line, and the whole second line.
        let first = t.find("quick brown")[0].clone();
        let quads = t.line_boxes(first.clone());
        e.push(Op::AddMarkup { page: 0, kind: Kind::Highlight, color: [140, 224, 122], quads: quads.clone(), text: "um comentário".into() });
        e.push(Op::AddMarkup { page: 0, kind: Kind::Underline, color: [255, 0, 0], quads: t.line_boxes(t.lines[1].clone()), text: String::new() });
        e.push(Op::AddMarkup { page: 0, kind: Kind::StrikeOut, color: [0, 0, 255], quads: t.line_boxes(t.lines[2].clone()), text: String::new() });
        e.push(Op::AddNote { page: 1, at: (300.0, 400.0), color: [255, 226, 64], text: "nota solta".into() });
        let notes = wait(&e, |r| if let Reply::Annots(1, a) = r { Some(a) } else { None });
        assert_eq!(notes.len(), 1);
        e.push(Op::Save(pdf.clone()));
        wait(&e, |r| if let Reply::Saved(s) = r { Some(s) } else { None }).unwrap();
        // The file starts with the exact bytes of the original (an incremental update).
        let saved = std::fs::read(&pdf).unwrap();
        assert!(saved.len() > original.len() && saved[..original.len()] == original[..]);
        // The judges read it without complaint, and the text is the same.
        if let Some(info) = tool("pdfinfo", &[pdf.to_str().unwrap()]) {
            assert!(info.contains("Pages:") && info.contains('2'));
            assert!(tool("pdftotext", &[pdf.to_str().unwrap(), "-"]).unwrap().contains("Page 2 line 40"));
        }
        // No temporary file left.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        drop(e);

        // Read back by a new engine.
        let e = Engine::open(&pdf).unwrap();
        e.push(Op::Annots(0));
        let a = wait(&e, |r| if let Reply::Annots(0, a) = r { Some(a) } else { None });
        assert_eq!(a.iter().map(|x| x.kind).collect::<Vec<_>>(), vec![Kind::Highlight, Kind::Underline, Kind::StrikeOut]);
        assert_eq!(a[0].color, [140, 224, 122]);
        assert_eq!(a[0].text, "um comentário");
        assert_eq!(a[0].quote, "quick brown");
        assert_eq!(a[0].quads.len(), 1);
        let (q, w) = (a[0].quads[0], quads[0]);
        assert!((q.x1 - w.x1).abs() < 0.01 && (q.y1 - w.y1).abs() < 0.01 && (q.x2 - w.x2).abs() < 0.01 && (q.y2 - w.y2).abs() < 0.01, "{q:?} {w:?}");
        assert_eq!(a[1].quote, t.text(t.lines[1].clone()));
        e.push(Op::Annots(1));
        let n = wait(&e, |r| if let Reply::Annots(1, a) = r { Some(a) } else { None });
        assert_eq!((n[0].kind, n[0].text.as_str()), (Kind::Note, "nota solta"));
        assert!((n[0].area.x1 - 300.0).abs() < 0.5 && (n[0].area.y1 - 400.0).abs() < 0.5, "{:?}", n[0].area);

        // Change the colour and the comment, take one away, and save a second time.
        e.push(Op::Edit { page: 0, index: a[0].index, color: Some([122, 190, 255]), text: Some("outro".into()) });
        e.push(Op::Remove { page: 0, index: a[1].index });
        e.push(Op::Save(pdf.clone()));
        wait(&e, |r| if let Reply::Saved(s) = r { Some(s) } else { None }).unwrap();
        e.push(Op::Save(pdf.clone()));
        wait(&e, |r| if let Reply::Saved(s) = r { Some(s) } else { None }).unwrap();
        drop(e);
        let e = Engine::open(&pdf).unwrap();
        e.push(Op::Annots(0));
        let a = wait(&e, |r| if let Reply::Annots(0, a) = r { Some(a) } else { None });
        assert_eq!(a.iter().map(|x| x.kind).collect::<Vec<_>>(), vec![Kind::Highlight, Kind::StrikeOut]);
        assert_eq!((a[0].color, a[0].text.as_str()), ([122, 190, 255], "outro"));

        // The mark is where the text is: pdftoppm paints the green... now blue highlight
        // over "quick brown" (the pixel in the middle of the mark is not white).
        let prefix = dir.join("judge");
        if tool("pdftoppm", &["-r", "72", "-f", "1", "-l", "1", "-singlefile", pdf.to_str().unwrap(), prefix.to_str().unwrap()]).is_some() {
            let ppm = std::fs::read(prefix.with_extension("ppm")).unwrap();
            let body = &ppm[ppm.len() - 595 * 842 * 3..];
            // Just above the letters, inside the mark (the letters themselves are dark).
            let (x, y) = (((w.x1 + w.x2) / 2.0) as usize, (w.y1 + 1.5) as usize);
            let px = &body[(y * 595 + x) * 3..(y * 595 + x) * 3 + 3];
            assert!(px[2] > px[0] + 40, "the mark is not blue at ({x},{y}): {px:?}");
            let far = &body[(700 * 595 + 500) * 3..(700 * 595 + 500) * 3 + 3];
            assert_eq!(far, [255, 255, 255]);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_refused_save_leaves_the_file_as_it_was() {
        let dir = test_dir("refused");
        let pdf = dir.join("t.pdf");
        make_test_pdf(&pdf, 1);
        let original = std::fs::read(&pdf).unwrap();
        let e = Engine::open(&pdf).unwrap();
        e.push(Op::AddNote { page: 0, at: (100.0, 100.0), color: [255, 226, 64], text: "x".into() });
        // A place that cannot be written: a folder that does not exist.
        let bad = dir.join("no-such-folder").join("t.pdf");
        e.push(Op::Save(bad.clone()));
        let r = wait(&e, |r| if let Reply::Saved(s) = r { Some(s) } else { None });
        assert!(r.is_err());
        assert!(!bad.exists());
        assert_eq!(std::fs::read(&pdf).unwrap(), original);
        // And the document still works: the save to the real place goes through.
        e.push(Op::Save(pdf.clone()));
        wait(&e, |r| if let Reply::Saved(s) = r { Some(s) } else { None }).unwrap();
        assert!(std::fs::read(&pdf).unwrap().len() > original.len());
        std::fs::remove_dir_all(dir).ok();
    }
}
