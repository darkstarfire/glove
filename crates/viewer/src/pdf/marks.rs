//! What is done on the pages of the book: selecting text, marking it, commenting, notes,
//! the search, the contents — and writing the marks to the file by itself.

use super::engine::{Op, Target};
use super::model::{Annot, Box4, Kind, MARKERS};
use super::reader::{Placed, Reader, Side};
use glove_config::tr;
use glove_ui::{
    paint::draw::*,
    ui::{Cursor, Key},
    ColorPanel, MenuItem, Rect, TextBuffer, Ui,
};
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Marks are written this long after the last change.
const SAVE_AFTER: Duration = Duration::from_millis(1200);

/// A mark the user just made: the window draws it at once, and stops when the page comes
/// back from the engine with the mark in it.
pub(super) struct FreshMark {
    pub page: usize,
    pub kind: Kind,
    pub color: [u8; 3],
    pub quads: Vec<Box4>,
    pub at: Instant,
    /// The engine has put it in the document (its tiles are on the way).
    pub applied: bool,
}

pub(super) struct Sel {
    pub page: usize,
    pub range: Range<usize>,
}

/// The little bar in front of the pages: for the selection or for a mark that was clicked.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Bar {
    Selection,
    Annot { page: usize, index: usize },
}

pub(super) enum CommentFor {
    /// A new mark over these lines, with the comment.
    Selection { page: usize, quads: Vec<Box4> },
    /// A new note at this point of the page.
    Note { page: usize, at: (f32, f32) },
    Existing { page: usize, index: usize },
}

pub(super) struct Comment {
    pub target: CommentFor,
    pub buf: TextBuffer,
    /// Where it is about: the page and the place on it.
    pub page: usize,
    pub at: Box4,
    /// Just opened: the cursor goes to it.
    pub fresh: bool,
}

#[derive(Default)]
pub(super) struct Search {
    pub field: String,
    /// What was last asked of the engine.
    pub query: String,
    pub serial: u64,
    /// The page and the boxes of each hit, in the order of the book.
    pub hits: Vec<(usize, Vec<Box4>)>,
    pub cur: Option<usize>,
    pub done: bool,
    /// Put the cursor in the field on the next frame.
    pub focus: bool,
}

fn mtime(p: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// The name of a copy of `p` beside it: "book (anotado).pdf", "book (anotado 2).pdf"…
pub(super) fn copy_beside(p: &std::path::Path, word: &str) -> PathBuf {
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem} ({word}).pdf") } else { format!("{stem} ({word} {n}).pdf") };
        let c = dir.join(name);
        if !c.exists() {
            return c;
        }
        n += 1;
    }
}

/// The union of two ranges.
fn span(a: Range<usize>, b: Range<usize>) -> Range<usize> {
    a.start.min(b.start)..a.end.max(b.end)
}

impl Reader {
    fn on_screen(&self, pl: &Placed, b: &Box4) -> Rect {
        Rect::new(pl.x + b.x1 * self.z, pl.y + b.y1 * self.z, b.w() * self.z, b.h() * self.z)
    }

    /// The page under `p` and the point of it (in points of the page).
    fn page_point(&self, placed: &[Placed], p: (f32, f32)) -> Option<(usize, f32, f32)> {
        placed.iter().find_map(|pl| {
            let (w, h) = self.sizes()[pl.page];
            let (x, y) = ((p.0 - pl.x) / self.z, (p.1 - pl.y) / self.z);
            (x >= 0.0 && y >= 0.0 && x <= w && y <= h).then_some((pl.page, x, y))
        })
    }

    fn annot(&self, page: usize, index: usize) -> Option<&Annot> {
        self.annots.get(&page)?.iter().find(|a| a.index == index)
    }

    fn annot_at(&self, page: usize, x: f32, y: f32) -> Option<usize> {
        // The last one made is in front.
        self.annots.get(&page)?.iter().rev().find(|a| if a.kind == Kind::Note { a.area.grown(2.0).contains(x, y) } else { a.quads.iter().any(|q| q.grown(1.0).contains(x, y)) }).map(|a| a.index)
    }

    /// Asks the engine for the text, the marks and the links of the pages on screen.
    pub(super) fn ask_page_data(&mut self, placed: &[Placed]) {
        for pl in placed {
            let p = pl.page;
            if !self.texts.contains_key(&p) && self.asked.insert((0, p)) {
                self.eng.push(Op::Text(p));
            }
            if !self.annots.contains_key(&p) && self.asked.insert((1, p)) {
                self.eng.push(Op::Annots(p));
            }
            if !self.links.contains_key(&p) && self.asked.insert((2, p)) {
                self.eng.push(Op::Links(p));
            }
        }
    }

    /// The selection and the hits of the search, over the pages (by the GPU).
    pub(super) fn overlays(&mut self, ui: &mut Ui, view: Rect, placed: &[Placed]) {
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [(view.x * s).floor() as i32, (view.y * s).floor() as i32, ((view.x + view.w) * s).ceil() as i32, ((view.y + view.h) * s).ceil() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        true_colors(ui.c, |c| {
            if let Some(sr) = &self.search {
                for (n, (page, boxes)) in sr.hits.iter().enumerate() {
                    let Some(pl) = placed.iter().find(|pl| pl.page == *page) else { continue };
                    let col = if sr.cur == Some(n) { rgba(255, 138, 0, 130) } else { rgba(255, 214, 0, 100) };
                    for b in boxes {
                        let r = self.on_screen(pl, b);
                        c.fill_rect(r.x, r.y, r.w, r.h, &solid(col));
                    }
                }
            }
            // The marks just made, until the page comes back with them.
            for m in &self.fresh_marks {
                let Some(pl) = placed.iter().find(|pl| pl.page == m.page) else { continue };
                let [cr, cg, cb] = m.color;
                for q in &m.quads {
                    let r = self.on_screen(pl, q);
                    match m.kind {
                        Kind::Underline => c.fill_rect(r.x, r.y + r.h - 1.5, r.w, 1.5, &solid(rgba(cr, cg, cb, 255))),
                        Kind::StrikeOut => c.fill_rect(r.x, r.y + r.h / 2.0 - 0.75, r.w, 1.5, &solid(rgba(cr, cg, cb, 255))),
                        _ => c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(cr, cg, cb, 110))),
                    }
                }
            }
            // A mark with a comment shows it: a little balloon at its end.
            for pl in placed {
                for an in self.annots.get(&pl.page).into_iter().flatten().filter(|a| a.kind != Kind::Note && !a.text.is_empty()) {
                    let Some(q) = an.quads.last() else { continue };
                    let r = self.on_screen(pl, q);
                    let d = (r.h * 0.62).clamp(7.0, 16.0);
                    let (x, y) = (r.x + r.w + 1.0, r.y - d * 0.35);
                    let ink = rgba((an.color[0] as f32 * 0.55) as u8, (an.color[1] as f32 * 0.55) as u8, (an.color[2] as f32 * 0.55) as u8, 255);
                    c.fill(rrect(x, y, d, d * 0.78, d * 0.22), &solid(ink));
                    c.fill_rect(x + d * 0.2, y + d * 0.24, d * 0.6, d * 0.09, &solid(rgba(255, 255, 255, 235)));
                    c.fill_rect(x + d * 0.2, y + d * 0.46, d * 0.42, d * 0.09, &solid(rgba(255, 255, 255, 235)));
                }
            }
            if let Some(sel) = &self.sel {
                if let (Some(pl), Some(t)) = (placed.iter().find(|pl| pl.page == sel.page), self.texts.get(&sel.page)) {
                    for b in t.line_boxes(sel.range.clone()) {
                        let r = self.on_screen(pl, &b);
                        c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(56, 128, 255, 84)));
                    }
                }
            }
        });
        ui.c.set_clip(old);
    }

    /// The pointer on the pages: selecting, clicking a link or a mark, the context menu.
    pub(super) fn pointer(&mut self, ui: &mut Ui, view: Rect, placed: &[Placed]) {
        let p = ui.pointer();
        let free = view.contains(p) && !self.popup_rects.iter().any(|r| r.contains(p)) && self.comment.is_none() && self.card.is_none();
        let resp = ui.hit(view);
        let here = self.page_point(placed, p);

        // What the pointer is over.
        if free && self.selecting.is_none() {
            if let Some((page, x, y)) = here {
                let link = self.links.get(&page).and_then(|l| l.iter().find(|l| l.area.contains(x, y)));
                if let Some(l) = link {
                    ui.set_cursor(Cursor::Hand);
                    if let Target::Uri(u) = &l.target {
                        let pl = placed.iter().find(|pl| pl.page == page).unwrap();
                        ui.tooltip(self.on_screen(pl, &l.area), u);
                    }
                } else if let Some(i) = self.annot_at(page, x, y) {
                    ui.set_cursor(Cursor::Hand);
                    if let Some(a) = self.annot(page, i).filter(|a| !a.text.is_empty()) {
                        let pl = placed.iter().find(|pl| pl.page == page).unwrap();
                        let b = if a.kind == Kind::Note { a.area } else { a.quads.iter().find(|q| q.grown(1.0).contains(x, y)).copied().unwrap_or(a.area) };
                        ui.tooltip(self.on_screen(pl, &b), &a.text);
                    }
                } else if self.texts.get(&page).is_some_and(|t| t.char_at(x, y, false).is_some()) {
                    ui.set_cursor(Cursor::Text);
                }
            }
        }

        if resp.pressed && free {
            self.bar = None;
            self.sel = None;
            self.selecting = None;
            if let Some((page, x, y)) = here {
                if self.placing_note {
                    self.placing_note = false;
                    self.open_comment(CommentFor::Note { page, at: (x, y) }, page, Box4::new(x, y, x + 1.0, y + 1.0), "");
                    return;
                }
                self.press = Some(p);
                let grain = ui.click_count().clamp(1, 3);
                if let Some(t) = self.texts.get(&page) {
                    if let Some(i) = t.char_at(x, y, true) {
                        self.selecting = Some((page, i, grain));
                        self.sel = match grain {
                            1 => None,
                            2 => Some(Sel { page, range: t.word_at(i) }),
                            _ => Some(Sel { page, range: t.line_range(i) }),
                        };
                    }
                }
            }
        }

        // Dragging: the selection follows the pointer (the page scrolls at the edges).
        if ui.mouse_down() {
            if let (Some((page, anchor, grain)), Some(press)) = (self.selecting, self.press) {
                let moved = (p.0 - press.0).abs() + (p.1 - press.1).abs() > 3.0;
                if let (true, Some(pl), Some(t)) = (moved || grain > 1, placed.iter().find(|pl| pl.page == page), self.texts.get(&page)) {
                    let (w, h) = self.sizes()[page];
                    let (x, y) = (((p.0 - pl.x) / self.z).clamp(0.0, w), ((p.1 - pl.y) / self.z).clamp(0.0, h));
                    if let Some(head) = t.char_at(x, y, true) {
                        let range = match grain {
                            1 => anchor.min(head)..anchor.max(head) + 1,
                            2 => span(t.word_at(anchor), t.word_at(head)),
                            _ => span(t.line_range(anchor), t.line_range(head)),
                        };
                        self.sel = Some(Sel { page, range });
                    }
                }
                if p.1 < view.y + 12.0 {
                    self.scroll.1 -= 14.0;
                    ui.wake_after(Duration::from_millis(16));
                } else if p.1 > view.y + view.h - 12.0 {
                    self.scroll.1 += 14.0;
                    ui.wake_after(Duration::from_millis(16));
                }
            }
        }

        if ui.mouse_released() {
            if let Some(press) = self.press.take() {
                let moved = (p.0 - press.0).abs() + (p.1 - press.1).abs() > 3.0;
                let grain = self.selecting.take().map_or(1, |s| s.2);
                if !moved && grain == 1 {
                    // A click: a link is followed, a mark shows its bar.
                    self.sel = None;
                    if let Some((page, x, y)) = here.filter(|_| free) {
                        let link = self.links.get(&page).and_then(|l| l.iter().find(|l| l.area.contains(x, y))).map(|l| l.target.clone());
                        match link {
                            Some(Target::Page(n, y)) => self.go_to(n, y),
                            Some(Target::Uri(u)) => glove_ui::links::open_url(&u),
                            None => {
                                if let Some(index) = self.annot_at(page, x, y) {
                                    self.bar = Some(Bar::Annot { page, index });
                                }
                            }
                        }
                    }
                } else if self.sel.as_ref().is_some_and(|s| !s.range.is_empty()) {
                    if self.marker {
                        self.mark(Kind::Highlight, String::new());
                    } else {
                        self.bar = Some(Bar::Selection);
                    }
                }
            }
        }

        if free && ui.right_clicked(view) {
            self.ctx_at = here;
            let has_sel = self.sel.is_some();
            let can = self.eng.info.can_annotate;
            let on_mark = here.and_then(|(page, x, y)| self.annot_at(page, x, y).map(|i| (page, i)));
            let mut items = vec![MenuItem::new("copy", tr!("Copiar"), "").enabled(has_sel), MenuItem::Separator, MenuItem::new("mark", tr!("Marcar"), "").enabled(has_sel && can), MenuItem::new("comment", tr!("Comentar…"), "").enabled(has_sel && can), MenuItem::new("note-here", tr!("Adicionar Nota Aqui…"), "").enabled(here.is_some() && can), MenuItem::Separator, MenuItem::new("lookup", tr!("Consultar no Dicionário"), "").enabled(has_sel), MenuItem::new("translate", tr!("Traduzir"), "").enabled(has_sel)];
            if let Some((page, index)) = on_mark {
                self.bar = Some(Bar::Annot { page, index });
                items.push(MenuItem::Separator);
                items.push(MenuItem::new("mark-comment", tr!("Editar o Comentário…"), ""));
                items.push(MenuItem::new("mark-remove", tr!("Apagar a Marcação"), ""));
            }
            ui.context_menu(p, &items);
        }
    }

    fn can_annotate(&mut self) -> bool {
        if !self.eng.info.can_annotate {
            self.note = Some((tr!("Este PDF não permite anotações.").into(), Instant::now()));
        }
        self.eng.info.can_annotate
    }

    /// Sends the engine something that changes how a page looks, noting where on the page:
    /// only the tiles that touch that place are drawn again.
    fn change(&mut self, op: Op) {
        let of_mark = |r: &Reader, page: usize, index: usize| r.annot(page, index).map(|a| if a.kind == Kind::Note { a.area.grown(6.0) } else { a.quads.iter().fold(a.area, |u, q| u.union(q)).grown(4.0) });
        let (page, area) = match &op {
            Op::AddMarkup { page, quads, .. } => (*page, quads.first().map(|f| quads.iter().fold(*f, |u, q| u.union(q)).grown(4.0))),
            Op::AddNote { page, at, .. } => (*page, Some(Box4::new(at.0 - 6.0, at.1 - 6.0, at.0 + 30.0, at.1 + 30.0))),
            Op::Edit { page, index, .. } | Op::Remove { page, index } => (*page, of_mark(self, *page, *index)),
            _ => {
                self.eng.push(op);
                return;
            }
        };
        self.changing.push_back((page, area));
        self.eng.push(op);
    }

    fn touched(&mut self) {
        self.dirty_at = Some(Instant::now());
    }

    /// Marks the selection with the colour in hand.
    fn mark(&mut self, kind: Kind, text: String) {
        if !self.can_annotate() {
            return;
        }
        let Some(sel) = self.sel.take() else { return };
        self.bar = None;
        let Some(t) = self.texts.get(&sel.page) else { return };
        let quads = t.line_boxes(sel.range);
        if quads.is_empty() {
            return;
        }
        self.fresh_marks.push(FreshMark { page: sel.page, kind, color: self.color, quads: quads.clone(), at: Instant::now(), applied: false });
        self.change(Op::AddMarkup { page: sel.page, kind, color: self.color, quads, text });
        self.touched();
    }

    /// A mark just made stops being drawn by the window when the page shows it itself.
    pub(super) fn settle_marks(&mut self) {
        let stale = &self.stale;
        let prof = std::env::var_os("GLOVE_PROF").is_some();
        self.fresh_marks.retain(|m| {
            let done = (m.applied && !stale.contains(&m.page)) || m.at.elapsed() > Duration::from_secs(6);
            if done && prof {
                eprintln!("glove-view: mark in the page {:.0} ms after it was made (shown at once by the window)", m.at.elapsed().as_secs_f32() * 1000.0);
            }
            !done
        });
    }

    fn open_comment(&mut self, target: CommentFor, page: usize, at: Box4, text: &str) {
        if !self.can_annotate() {
            return;
        }
        self.bar = None;
        self.comment = Some(Comment { target, buf: TextBuffer::new(text), page, at, fresh: true });
    }

    fn comment_selection(&mut self) {
        let Some(sel) = &self.sel else { return };
        let Some(t) = self.texts.get(&sel.page) else { return };
        let quads = t.line_boxes(sel.range.clone());
        let Some(first) = quads.first().copied() else { return };
        let page = sel.page;
        self.open_comment(CommentFor::Selection { page, quads }, page, first, "");
    }

    fn comment_mark(&mut self, page: usize, index: usize) {
        let Some(a) = self.annot(page, index) else { return };
        let (at, text) = (if a.kind == Kind::Note { a.area } else { a.quads.first().copied().unwrap_or(a.area) }, a.text.clone());
        self.open_comment(CommentFor::Existing { page, index }, page, at, &text);
    }

    fn remove_mark(&mut self, page: usize, index: usize) {
        self.change(Op::Remove { page, index });
        // Until the engine tells what is left, nothing of the page can be clicked by number.
        self.annots.remove(&page);
        self.bar = None;
        self.touched();
    }

    fn set_color(&mut self, c: [u8; 3]) {
        self.color = c;
        match self.bar {
            Some(Bar::Annot { page, index }) => {
                self.change(Op::Edit { page, index, color: Some(c), text: None });
                self.touched();
            }
            Some(Bar::Selection) => self.mark(Kind::Highlight, String::new()),
            None => {}
        }
    }

    /// What the menus, the keys and the bars ask for.
    pub(super) fn act(&mut self, a: &str, ui: &mut Ui) {
        match a {
            "copy" => {
                if let Some(text) = self.sel.as_ref().and_then(|s| self.texts.get(&s.page).map(|t| t.text(s.range.clone()))) {
                    ui.copy(&text);
                }
            }
            "marker" => {
                if self.can_annotate() {
                    self.marker = !self.marker;
                    self.placing_note = false;
                    // What is selected when the marker is picked up is marked.
                    if self.marker && self.sel.is_some() {
                        self.mark(Kind::Highlight, String::new());
                    }
                }
            }
            "mark" => self.mark(Kind::Highlight, String::new()),
            "underline" => self.mark(Kind::Underline, String::new()),
            "strike" => self.mark(Kind::StrikeOut, String::new()),
            "comment" => self.comment_selection(),
            "note" => {
                if self.can_annotate() {
                    self.placing_note = !self.placing_note;
                    self.marker = false;
                    if self.placing_note {
                        self.note = Some((tr!("Clique na página onde a nota deve ficar.").into(), Instant::now()));
                    }
                }
            }
            "note-here" => {
                if let Some((page, x, y)) = self.ctx_at.take() {
                    self.open_comment(CommentFor::Note { page, at: (x, y) }, page, Box4::new(x, y, x + 1.0, y + 1.0), "");
                }
            }
            "mark-comment" => {
                if let Some(Bar::Annot { page, index }) = self.bar {
                    self.comment_mark(page, index);
                }
            }
            "mark-remove" => {
                if let Some(Bar::Annot { page, index }) = self.bar {
                    self.remove_mark(page, index);
                }
            }
            "color-other" => {
                let mut p = ColorPanel::new((self.color[0], self.color[1], self.color[2]));
                p.open = true;
                self.colors = Some(p);
            }
            "find" => self.search.get_or_insert_with(Search::default).focus = true,
            "find-next" => self.search_step(1),
            "find-prev" => self.search_step(-1),
            "escape" => {
                if self.bar.is_some() || self.sel.is_some() {
                    self.bar = None;
                    self.sel = None;
                } else if self.placing_note || self.marker {
                    self.placing_note = false;
                    self.marker = false;
                } else {
                    self.search = None;
                }
            }
            c if c.starts_with("color-") => {
                if let Some((_, rgb)) = c[6..].parse::<usize>().ok().and_then(|i| MARKERS.get(i)) {
                    self.set_color(*rgb);
                }
            }
            _ => {}
        }
    }

    /// The bar of the selection or of a mark, the comment box and the Colour Panel.
    pub(super) fn popups(&mut self, ui: &mut Ui, view: Rect, placed: &[Placed], blocked: bool) {
        self.popup_rects.clear();
        let (w, h) = (ui.c.w, ui.c.h);

        // ---- the bar
        let anchor = match self.bar {
            Some(Bar::Selection) => self.sel.as_ref().and_then(|s| {
                let pl = placed.iter().find(|pl| pl.page == s.page)?;
                let boxes = self.texts.get(&s.page)?.line_boxes(s.range.clone());
                Some((self.on_screen(pl, boxes.first()?), self.on_screen(pl, boxes.last()?)))
            }),
            Some(Bar::Annot { page, index }) => self.annot(page, index).and_then(|a| {
                let pl = placed.iter().find(|pl| pl.page == page)?;
                let (first, last) = if a.kind == Kind::Note { (a.area, a.area) } else { (*a.quads.first()?, *a.quads.last()?) };
                Some((self.on_screen(pl, &first), self.on_screen(pl, &last)))
            }),
            None => None,
        };
        if let (Some(bar), Some((first, last)), false) = (self.bar, anchor, blocked || self.comment.is_some()) {
            let actions: Vec<(&str, &str)> = match bar {
                Bar::Selection => vec![("underline", tr!("Sublinhar")), ("strike", tr!("Riscar")), ("comment", tr!("Comentar")), ("copy", tr!("Copiar")), ("lookup", tr!("Consultar"))],
                Bar::Annot { page, index } => {
                    let has = self.annot(page, index).is_some_and(|a| !a.text.is_empty());
                    vec![("mark-comment", if has { tr!("Editar Comentário") } else { tr!("Comentar") }), ("mark-remove", tr!("Apagar"))]
                }
            };
            let widths: Vec<f32> = actions.iter().map(|a| (ui.text_width(a.1, 12.0, false) + 18.0).round()).collect();
            let dots = (MARKERS.len() + 1) as f32 * 26.0;
            let bw = widths.iter().sum::<f32>().max(dots) + 12.0;
            let bh = 62.0;
            let bx = (first.x + first.w / 2.0 - bw / 2.0).clamp(view.x + 4.0, (view.x + view.w - bw - 4.0).max(view.x + 4.0));
            let mut by = first.y - bh - 8.0;
            if by < view.y + 2.0 {
                by = (last.y + last.h + 8.0).min(view.y + view.h - bh - 2.0);
            }
            let r = Rect::new(bx, by, bw, bh);
            self.popup_rects.push(r);
            let current = match bar {
                Bar::Annot { page, index } => self.annot(page, index).map(|a| a.color),
                Bar::Selection => Some(self.color),
            };
            let p = ui.pointer();
            let mut chosen: Option<String> = None;
            true_colors(ui.c, |c| {
                c.fill(rrect(r.x, r.y + 2.0, r.w, r.h, 9.0), &solid(rgba(0, 0, 0, 70)));
                c.fill(rrect(r.x, r.y, r.w, r.h, 9.0), &solid(rgba(46, 46, 50, 250)));
                c.fill_rect(r.x + 8.0, r.y + 33.0, r.w - 16.0, 1.0, &solid(rgba(255, 255, 255, 36)));
            });
            // The colours.
            let x0 = r.x + (bw - dots) / 2.0;
            for i in 0..=MARKERS.len() {
                let (cx, cy) = (x0 + 13.0 + i as f32 * 26.0, r.y + 17.0);
                let hit = ui.hit(Rect::new(cx - 12.0, cy - 12.0, 24.0, 24.0));
                true_colors(ui.c, |c| {
                    if let Some((_, rgb)) = MARKERS.get(i) {
                        if current == Some(*rgb) {
                            c.fill(circle(cx, cy, 11.0), &solid(rgba(255, 255, 255, 235)));
                        } else if hit.hover {
                            c.fill(circle(cx, cy, 11.0), &solid(rgba(255, 255, 255, 110)));
                        }
                        c.fill(circle(cx, cy, 8.5), &solid(rgba(rgb[0], rgb[1], rgb[2], 255)));
                    } else {
                        // Another colour: the Colour Panel.
                        c.fill(circle(cx, cy, 9.0), &solid(rgba(255, 255, 255, if hit.hover { 110 } else { 50 })));
                        c.fill_rect(cx - 4.5, cy - 0.75, 9.0, 1.5, &solid(rgba(255, 255, 255, 255)));
                        c.fill_rect(cx - 0.75, cy - 4.5, 1.5, 9.0, &solid(rgba(255, 255, 255, 255)));
                    }
                });
                if hit.clicked {
                    chosen = Some(if i < MARKERS.len() { format!("color-{i}") } else { "color-other".into() });
                }
            }
            // What to do with it.
            let mut x = r.x + (bw - widths.iter().sum::<f32>()) / 2.0;
            for (a, wd) in actions.iter().zip(&widths) {
                let ar = Rect::new(x, r.y + 37.0, *wd, 21.0);
                let hit = ui.hit(ar);
                let tw = ui.text_width(a.1, 12.0, false);
                true_colors(ui.c, |c| {
                    if hit.hover {
                        c.fill(rrect(ar.x, ar.y, ar.w, ar.h, 5.0), &solid(rgba(255, 255, 255, if hit.down { 70 } else { 40 })));
                    }
                });
                true_colors(ui.c, |c| ui.fonts.draw(c, a.1, ar.x + (ar.w - tw) / 2.0, ar.y + 15.0, 12.0, false, rgba(255, 255, 255, 255)));
                if hit.clicked {
                    chosen = Some(a.0.to_string());
                }
                x += wd;
            }
            let _ = p;
            if let Some(a) = chosen {
                let keep_sel = a == "copy";
                match a.as_str() {
                    "lookup" => self.open_card(0),
                    _ => self.act(&a, ui),
                }
                if keep_sel {
                    self.bar = None;
                }
                ui.redraw = true;
            }
        }

        // ---- the comment box
        if let Some(mut cm) = self.comment.take() {
            let (bw, bh) = (300.0f32.min(w - 16.0), 176.0f32);
            let at = placed.iter().find(|pl| pl.page == cm.page).map(|pl| self.on_screen(pl, &cm.at)).unwrap_or(Rect::new(view.x + view.w / 2.0, view.y + 40.0, 1.0, 1.0));
            let bx = (at.x + at.w / 2.0 - bw / 2.0).clamp(4.0, (w - bw - 4.0).max(4.0));
            let mut by = at.y + at.h + 8.0;
            if by + bh > h - 18.0 {
                by = (at.y - bh - 8.0).max(super::reader::TOOLBAR_H + 4.0);
            }
            let r = Rect::new(bx, by, bw, bh);
            self.popup_rects.push(r);
            ui.c.fill(rrect(r.x - 1.0, r.y + 2.0, r.w + 2.0, r.h + 2.0, 8.0), &solid(rgba(0, 0, 0, 70)));
            ui.c.fill(rrect(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, 8.0), &solid(rgba(120, 120, 126, 255)));
            ui.c.fill(rrect(r.x, r.y, r.w, r.h, 7.0), &solid(rgba(236, 236, 238, 255)));
            let existing = matches!(cm.target, CommentFor::Existing { .. });
            let title = match cm.target {
                CommentFor::Note { .. } => tr!("Nota — página {}", cm.page + 1),
                _ => tr!("Comentário — página {}", cm.page + 1),
            };
            ui.fonts.draw(ui.c, &title, r.x + 10.0, r.y + 17.0, 11.0, true, rgba(60, 60, 66, 255));
            if std::mem::take(&mut cm.fresh) {
                ui.drop_focus();
            }
            ui.text_area(&mut cm.buf, Rect::new(r.x + 8.0, r.y + 26.0, r.w - 16.0, r.h - 26.0 - 38.0));
            let by2 = r.y + r.h - 30.0;
            let mut done: Option<&str> = None;
            let lw = |ui: &Ui, t: &str| (ui.text_width(t, 12.0, false) + 22.0).round();
            let (sw, cw) = (lw(ui, tr!("Salvar")), lw(ui, tr!("Cancelar")));
            if ui.key_button(Rect::new(r.x + r.w - 8.0 - sw, by2, sw, 22.0), tr!("Salvar"), 12.0, true) {
                done = Some("save");
            }
            if ui.key_button(Rect::new(r.x + r.w - 8.0 - sw - 6.0 - cw, by2, cw, 22.0), tr!("Cancelar"), 12.0, false) {
                done = Some("cancel");
            }
            if existing {
                let dw = lw(ui, tr!("Apagar"));
                if ui.key_button(Rect::new(r.x + 8.0, by2, dw, 22.0), tr!("Apagar"), 12.0, false) {
                    done = Some("remove");
                }
            }
            for k in ui.keys() {
                match (k.key.clone(), k.combo.as_str()) {
                    (Key::Escape, _) => done = Some("cancel"),
                    (_, "Ctrl+Enter" | "Ctrl+Return" | "Ctrl+S") => done = Some("save"),
                    _ => {}
                }
            }
            match done {
                Some("save") => {
                    let text = cm.buf.text().trim().to_string();
                    match cm.target {
                        CommentFor::Selection { page, quads } => {
                            self.fresh_marks.push(FreshMark { page, kind: Kind::Highlight, color: self.color, quads: quads.clone(), at: Instant::now(), applied: false });
                            self.change(Op::AddMarkup { page, kind: Kind::Highlight, color: self.color, quads, text });
                            self.sel = None;
                            self.touched();
                        }
                        CommentFor::Note { page, at } => {
                            if !text.is_empty() {
                                self.change(Op::AddNote { page, at, color: self.color, text });
                                self.touched();
                            }
                        }
                        CommentFor::Existing { page, index } => {
                            self.change(Op::Edit { page, index, color: None, text: Some(text) });
                            self.touched();
                        }
                    }
                    ui.redraw = true;
                }
                Some("remove") => {
                    if let CommentFor::Existing { page, index } = cm.target {
                        self.remove_mark(page, index);
                    }
                    ui.redraw = true;
                }
                Some(_) => ui.redraw = true,
                None => self.comment = Some(cm),
            }
        }

        // ---- another colour
        if let Some(mut panel) = self.colors.take() {
            if ui.color_panel(&mut panel) {
                // The marker takes the colour; a mark that was clicked takes it too.
                self.color = [panel.rgb.0, panel.rgb.1, panel.rgb.2];
                if let Some(Bar::Annot { page, index }) = self.bar {
                    self.change(Op::Edit { page, index, color: Some(self.color), text: None });
                    self.touched();
                }
            }
            if let Some(r) = panel.rect(w, h) {
                self.popup_rects.push(r);
            }
            if panel.open {
                self.colors = Some(panel);
            } else if self.bar == Some(Bar::Selection) {
                // The panel was for the selection: it is marked with the colour chosen.
                self.mark(Kind::Highlight, String::new());
            }
        }
    }

    // ---- writing

    /// Writes the marks a moment after the last change, without asking.
    pub(super) fn autosave(&mut self, ui: &mut Ui) {
        if self.saving {
            ui.wake_after(Duration::from_millis(40));
        } else if let Some(t) = self.dirty_at {
            if t.elapsed() >= SAVE_AFTER {
                self.start_save();
            } else {
                ui.wake_after(SAVE_AFTER.saturating_sub(t.elapsed()) + Duration::from_millis(5));
            }
        }
    }

    /// Writes the marks now, without waiting for the pause (Ctrl+S).
    pub(super) fn save_now(&mut self) {
        if self.dirty_at.is_some() && !self.saving {
            self.start_save();
        }
    }

    fn start_save(&mut self) {
        // Somebody else wrote the file since this window read it: the marks go to a copy
        // beside it, and nothing of theirs is lost.
        if self.file_mtime.is_some() && mtime(&self.path) != self.file_mtime {
            let copy = copy_beside(&self.path, tr!("anotado"));
            let name = copy.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            self.note = Some((tr!("O arquivo mudou por fora; as marcações vão para “{}”.", name), Instant::now()));
            self.name = name;
            self.path = copy;
        }
        self.eng.push(Op::Save(self.path.clone()));
        self.saving = true;
        self.dirty_at = None;
    }

    pub(super) fn saved(&mut self, r: Result<(), String>) {
        self.saving = false;
        match r {
            Ok(()) => {
                self.wrote = true;
                self.file_mtime = mtime(&self.path);
                // The document was read again: the marks are numbered anew.
                self.annots.clear();
                self.asked.retain(|k| k.0 != 1);
            }
            Err(e) => self.note = Some((tr!("Não foi possível gravar as marcações: {}", e), Instant::now())),
        }
    }

    /// Writes a copy of the book with its marks to `to` (the window stays with its file).
    pub fn save_copy(&mut self, to: &std::path::Path) -> Result<(), String> {
        self.finish();
        std::fs::copy(&self.path, to).map(|_| ()).map_err(|e| e.to_string())
    }

    /// Marks changed and not written yet?
    pub fn unsaved(&self) -> bool {
        self.dirty_at.is_some() || self.saving
    }

    /// Writes what is not written and waits for it (closing the window, another file).
    pub fn finish(&mut self) {
        if self.dirty_at.is_some() && !self.saving {
            self.start_save();
        }
        let t0 = Instant::now();
        while self.saving && t0.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(4));
            self.collect();
        }
        self.write_book();
    }

    // ---- the search

    pub(super) fn search_field(&mut self, ui: &mut Ui, r: Rect) {
        let mut sr = self.search.take().unwrap_or_default();
        let focus = std::mem::take(&mut sr.focus);
        let enter = ui.search_field_focus(r, &mut sr.field, tr!("Buscar"), focus);
        let typed = sr.field.trim().to_string();
        let empty = typed.is_empty();
        if empty && !sr.query.is_empty() {
            sr = Search { field: sr.field, ..Default::default() };
        }
        let fresh = enter && !empty && typed != sr.query;
        if fresh {
            self.search_serial += 1;
            sr = Search { field: sr.field, query: typed.clone(), serial: self.search_serial, ..Default::default() };
            self.eng.push(Op::Search { query: typed, serial: self.search_serial });
        }
        let step = enter && !fresh && !empty;
        let back = ui.mods().shift;
        self.search = (!sr.field.is_empty() || !sr.query.is_empty() || focus || ui.has_focus()).then_some(sr);
        if step {
            self.search_step(if back { -1 } else { 1 });
        }
    }

    pub(super) fn found(&mut self, serial: u64, page: usize, hits: Vec<(Range<usize>, Vec<Box4>)>) {
        let cur_page = self.current_page();
        let Some(sr) = &mut self.search else { return };
        if sr.serial != serial {
            return;
        }
        for (_, boxes) in hits {
            sr.hits.push((page, boxes));
        }
        // The first hit from where the reader is.
        if sr.cur.is_none() && page >= cur_page {
            let n = sr.hits.iter().position(|h| h.0 >= cur_page);
            self.show_hit(n);
        }
    }

    pub(super) fn search_done(&mut self, serial: u64) {
        let Some(sr) = &mut self.search else { return };
        if sr.serial != serial {
            return;
        }
        sr.done = true;
        if sr.cur.is_none() && !sr.hits.is_empty() {
            self.show_hit(Some(0));
        }
    }

    fn search_step(&mut self, d: isize) {
        let Some(sr) = &self.search else { return };
        let n = sr.hits.len() as isize;
        if n == 0 {
            return;
        }
        let next = match sr.cur {
            Some(c) => (c as isize + d).rem_euclid(n),
            None => 0,
        };
        self.show_hit(Some(next as usize));
    }

    fn show_hit(&mut self, n: Option<usize>) {
        let Some(sr) = &mut self.search else { return };
        sr.cur = n;
        let Some((page, y)) = n.and_then(|n| sr.hits.get(n)).and_then(|h| Some((h.0, h.1.first()?.y1))) else { return };
        let lay = self.layout();
        let top = lay.tops[page] + y * lay.z;
        // Only moves when the hit is not in sight.
        if top < self.scroll.1 + 10.0 || top > self.scroll.1 + self.view.h - 40.0 {
            self.scroll.1 = (top - self.view.h / 3.0).max(0.0);
        }
    }

    /// "3 de 12" at the right of the status strip.
    pub(super) fn search_status(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(sr) = &self.search else { return };
        if sr.query.is_empty() {
            return;
        }
        let t = match (sr.hits.len(), sr.cur, sr.done) {
            (0, _, true) => tr!("Nenhum resultado para “{}”", sr.query),
            (0, _, false) => tr!("Buscando…").to_string(),
            (n, Some(c), _) => tr!("{} de {} resultados", c + 1, n),
            (n, None, _) => tr!("{} resultados", n),
        };
        let tw = ui.text_width(&t, 10.0, false);
        ui.fonts.draw(ui.c, &t, w - tw - 22.0, h - 4.0, 10.0, false, rgba(60, 60, 66, 255));
    }

    // ---- the contents of the book

    pub(super) fn outline_panel(&mut self, ui: &mut Ui, r: Rect) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(222, 226, 232, 255)));
        ui.c.vline(r.x + r.w - 0.5, r.y, r.h, rgba(150, 150, 156, 255));
        const ROW: f32 = 20.0;
        let n = self.outline.len();
        let cur = self.current_page();
        // The chapter the reader is in: the last entry at or before the page.
        let here = self.outline.iter().rposition(|o| o.page.is_some_and(|p| p <= cur));
        let inner = ui.scroll_area(Rect::new(r.x, r.y, r.w - 1.0, r.h), &mut self.outline_scroll, n as f32 * ROW + 8.0, ROW);
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [(r.x * s).floor() as i32, (r.y * s).floor() as i32, ((r.x + inner.w) * s).ceil() as i32, ((r.y + r.h) * s).ceil() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        let first = (self.outline_scroll / ROW) as usize;
        let mut go = None;
        for i in first..n.min(first + (r.h / ROW) as usize + 2) {
            let o = &self.outline[i];
            let y = r.y + 4.0 + i as f32 * ROW - self.outline_scroll;
            let row = Rect::new(r.x, y, inner.w, ROW);
            let hit = ui.hit(row);
            if here == Some(i) {
                ui.c.fill_rect(row.x, row.y, row.w, row.h, &solid(rgba(160, 180, 210, 255)));
            }
            let x = r.x + 8.0 + o.level.min(4) as f32 * 10.0;
            ui.fonts.draw(ui.c, &o.title, x, y + 14.0, 11.0, o.level == 0, rgba(30, 30, 34, 255));
            ui.tooltip_if_cut(row, &o.title, 11.0, o.level == 0, inner.w - (x - r.x) - 4.0);
            if hit.clicked && ui.pointer().1 >= r.y {
                go = o.page.map(|p| (p, o.y));
            }
        }
        ui.c.set_clip(old);
        if let Some((p, y)) = go {
            self.go_to(p, y);
        }
        let _ = Side::Outline;
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_never_takes_the_place_of_a_file() {
        let dir = std::env::temp_dir().join(format!("glove-view-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let book = dir.join("book.pdf");
        let a = copy_beside(&book, "anotado");
        assert_eq!(a, dir.join("book (anotado).pdf"));
        std::fs::write(&a, b"x").unwrap();
        assert_eq!(copy_beside(&book, "anotado"), dir.join("book (anotado 2).pdf"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ranges_join() {
        assert_eq!(span(3..5, 9..12), 3..12);
        assert_eq!(span(9..12, 3..5), 3..12);
    }
}
