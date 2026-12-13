//! The book as something to study on: the notebook (every mark, comment and page marker
//! of the book in one list, exported as text), the page markers, the place where the
//! reading stopped, the colour of the page, and the card that looks a word up.

use super::engine::{Op, Tint};
use super::lookup::{self, Definition};
use super::marks::Bar;
use super::model::{Annot, Box4, Kind, MARKERS};
use super::reader::{Placed, Reader, Zoom};
use super::store;
use glove_config::tr;
use glove_ui::{paint::draw::*, Rect, Ui};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The place of the reading is written this long after it last changed.
const PLACE_AFTER: Duration = Duration::from_secs(2);

pub(super) enum Translation {
    /// The user has not agreed yet to send text to the service.
    Ask,
    Waiting,
    Done(Vec<String>),
    Failed(String),
}

pub(super) struct Card {
    pub text: String,
    pub page: usize,
    pub at: Box4,
    /// 0 the dictionaries, 1 the translation.
    pub tab: usize,
    /// The lines of the definitions, wrapped to the card (made on the first frame).
    pub defs: Option<Vec<(String, bool)>>,
    pub translation: Option<Translation>,
    pub answer: Arc<Mutex<Option<Result<String, String>>>>,
    pub scroll: f32,
}

/// One line of the notebook.
pub(super) struct Item {
    pub page: usize,
    pub y: f32,
    pub color: Option<[u8; 3]>,
    pub index: Option<usize>,
    pub head: String,
    pub body: String,
    pub is_comment: bool,
    pub is_bookmark: bool,
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Highlight => tr!("Marca-texto"),
        Kind::Underline => tr!("Sublinhado"),
        Kind::StrikeOut => tr!("Riscado"),
        Kind::Squiggly => tr!("Ondulado"),
        Kind::Note => tr!("Nota"),
    }
}

/// The notebook as text: every mark with its page, what it marks and its comment, the
/// page markers and the words looked up. `markdown` or plain text.
pub fn export_text(title: &str, annots: &[(usize, &Annot)], bookmarks: &[usize], words: &[String], markdown: bool) -> String {
    let one_line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    out.push_str(&if markdown { format!("# {title}\n") } else { format!("{title}\n{}\n", "=".repeat(title.chars().count().max(3))) });
    let mut last = usize::MAX;
    for (page, a) in annots {
        if *page != last {
            last = *page;
            let head = tr!("Página {}", page + 1);
            out.push_str(&if markdown { format!("\n## {head}\n") } else { format!("\n{head}\n{}\n", "-".repeat(head.chars().count())) });
        }
        out.push('\n');
        let quote = one_line(&a.quote);
        if a.kind == Kind::Note {
            out.push_str(&if markdown { format!("- **{}:** {}\n", kind_name(a.kind), one_line(&a.text)) } else { format!("[{}] {}\n", kind_name(a.kind), one_line(&a.text)) });
            continue;
        }
        if !quote.is_empty() {
            out.push_str(&if markdown { format!("> {quote}\n") } else { format!("“{quote}”\n") });
        }
        if a.kind != Kind::Highlight {
            out.push_str(&if markdown { format!("\n*{}*\n", kind_name(a.kind)) } else { format!("({})\n", kind_name(a.kind)) });
        }
        if !a.text.trim().is_empty() {
            out.push_str(&if markdown { format!("\n{}\n", a.text.trim()) } else { format!("  {}\n", one_line(&a.text)) });
        }
    }
    if !bookmarks.is_empty() {
        let head = tr!("Marcadores de página");
        let pages: Vec<String> = bookmarks.iter().map(|p| (p + 1).to_string()).collect();
        out.push_str(&if markdown { format!("\n## {head}\n\n{}\n", pages.join(", ")) } else { format!("\n{head}: {}\n", pages.join(", ")) });
    }
    if !words.is_empty() {
        let head = tr!("Vocabulário");
        out.push_str(&if markdown { format!("\n## {head}\n\n") } else { format!("\n{head}\n") });
        for w in words {
            out.push_str(&format!("- {w}\n"));
        }
    }
    out
}

/// `text` broken into lines no wider than `max_w` (`width` measures one).
pub fn wrap(text: &str, max_w: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if width(&trial) <= max_w || line.is_empty() {
                line = trial;
            } else {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        out.push(line);
    }
    out
}

/// `text` cut with "…" to fit `max_w`.
fn fit(ui: &Ui, text: &str, px: f32, bold: bool, max_w: f32) -> String {
    if ui.text_width(text, px, bold) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let t: String = chars[..mid].iter().collect::<String>() + "…";
        if ui.text_width(&t, px, bold) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

impl Reader {
    // ---- the place of the reading and what else is remembered of the book

    /// What was remembered of this book takes effect (called once, when it opens).
    pub(super) fn restore_book(&mut self) {
        self.book_id = store::id_for(&self.eng.info.id, &self.path);
        self.book = store::load(&store::home(), &self.book_id);
        self.zoom = match self.book.zoom.as_str() {
            "width" => Zoom::FitWidth,
            "page" => Zoom::FitPage,
            z => z.parse::<f32>().ok().filter(|z| z.is_finite() && *z > 0.0).map_or(Zoom::FitWidth, Zoom::Custom),
        };
        self.tint = match self.book.tint.as_str() {
            "sepia" => Tint::Sepia,
            "night" => Tint::Night,
            _ => Tint::White,
        };
        self.color = self.book.color;
        if self.book.page > 0 || self.book.y > 0.0 {
            self.restore_place = Some((self.book.page.min(self.pages() - 1), self.book.y));
        }
    }

    /// Notes where the reading is; writes it a moment after it stops changing.
    pub(super) fn remember(&mut self, ui: &mut Ui) {
        if self.restore_place.is_some() {
            return;
        }
        let lay = self.layout();
        let page = lay.page_at(self.scroll.1);
        let y = ((self.scroll.1 - lay.tops[page]) / lay.z).max(0.0);
        let zoom = match self.zoom {
            Zoom::FitWidth => "width".to_string(),
            Zoom::FitPage => "page".to_string(),
            Zoom::Custom(z) => format!("{z:.3}"),
        };
        let tint = match self.tint {
            Tint::White => "white",
            Tint::Sepia => "sepia",
            Tint::Night => "night",
        };
        let b = &mut self.book;
        if b.page != page || (b.y - y).abs() > 0.5 || b.zoom != zoom || b.tint != tint || b.color != self.color {
            b.page = page;
            b.y = y;
            b.zoom = zoom;
            b.tint = tint.to_string();
            b.color = self.color;
            self.book_dirty.get_or_insert_with(Instant::now);
        }
        if let Some(t) = self.book_dirty {
            if t.elapsed() >= PLACE_AFTER {
                self.write_book();
            } else {
                ui.wake_after(PLACE_AFTER.saturating_sub(t.elapsed()) + Duration::from_millis(10));
            }
        }
    }

    pub(super) fn write_book(&mut self) {
        if self.book_dirty.take().is_some() {
            if let Err(e) = store::save(&store::home(), &self.book_id, &self.book) {
                eprintln!("glove-view: {e}");
            }
        }
    }

    /// How far into the book the reading is, 0–100.
    pub fn progress(&self) -> u32 {
        let lay = self.layout();
        let max = (lay.total_h - self.view.h).max(1.0);
        ((self.scroll.1 / max).clamp(0.0, 1.0) * 100.0).round() as u32
    }

    // ---- page markers

    pub(super) fn toggle_bookmark(&mut self) {
        let p = self.current_page();
        if let Some(i) = self.book.bookmarks.iter().position(|b| *b == p) {
            self.book.bookmarks.remove(i);
        } else {
            self.book.bookmarks.push(p);
            self.book.bookmarks.sort_unstable();
        }
        self.book_dirty = Some(Instant::now() - PLACE_AFTER);
    }

    pub(super) fn next_bookmark(&mut self) {
        let p = self.current_page();
        let next = self.book.bookmarks.iter().find(|b| **b > p).or(self.book.bookmarks.first()).copied();
        if let Some(n) = next {
            self.go_to(n, 0.0);
        }
    }

    /// The ribbon at the corner of a page that has a marker.
    pub(super) fn ribbons(&self, ui: &mut Ui, placed: &[Placed]) {
        true_colors(ui.c, |c| {
            for pl in placed.iter().filter(|pl| self.book.bookmarks.contains(&pl.page)) {
                let w = self.sizes()[pl.page].0 * self.z;
                let (x, y) = (pl.x + w - 34.0, pl.y);
                c.fill_rect(x, y, 16.0, 20.0, &solid(rgba(214, 40, 40, 255)));
                // The cut at the end of the ribbon.
                for i in 0..8 {
                    let d = i as f32;
                    c.fill_rect(x, y + 20.0 + d, 8.0 - d, 1.0, &solid(rgba(214, 40, 40, 255)));
                    c.fill_rect(x + 8.0 + d, y + 20.0 + d, 8.0 - d, 1.0, &solid(rgba(214, 40, 40, 255)));
                }
            }
        });
    }

    // ---- the notebook

    /// Every page's marks are asked for, a few a frame. True when all are there.
    fn all_annots(&mut self) -> bool {
        let mut asked = 0;
        for p in 0..self.pages() {
            if !self.annots.contains_key(&p) {
                if asked < 24 && self.asked.insert((1, p)) {
                    self.eng.push(Op::Annots(p));
                }
                asked += 1;
            }
        }
        asked == 0
    }

    fn items(&self) -> Vec<Item> {
        let mut out = Vec::new();
        let mut pages: Vec<&usize> = self.annots.keys().collect();
        pages.sort();
        let mut marks = self.book.bookmarks.iter().peekable();
        for p in pages {
            while let Some(b) = marks.next_if(|b| **b <= *p) {
                out.push(Item { page: *b, y: 0.0, color: None, index: None, head: tr!("Marcador de página").to_string(), body: String::new(), is_comment: false, is_bookmark: true });
            }
            let mut list: Vec<&Annot> = self.annots[p].iter().collect();
            list.sort_by(|a, b| a.area.y1.partial_cmp(&b.area.y1).unwrap_or(std::cmp::Ordering::Equal));
            for a in list {
                let quote = a.quote.split_whitespace().collect::<Vec<_>>().join(" ");
                let text = a.text.split_whitespace().collect::<Vec<_>>().join(" ");
                let (head, body) = if a.kind == Kind::Note || quote.is_empty() { (if text.is_empty() { kind_name(a.kind).to_string() } else { text }, kind_name(a.kind).to_string()) } else { (quote, text) };
                out.push(Item { page: *p, y: a.area.y1, color: Some(a.color), index: Some(a.index), head, body, is_comment: !a.text.trim().is_empty(), is_bookmark: false });
            }
        }
        for b in marks {
            out.push(Item { page: *b, y: 0.0, color: None, index: None, head: tr!("Marcador de página").to_string(), body: String::new(), is_comment: false, is_bookmark: true });
        }
        out
    }

    pub(super) fn notebook(&mut self, ui: &mut Ui, r: Rect) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(222, 226, 232, 255)));
        ui.c.vline(r.x + r.w - 0.5, r.y, r.h, rgba(150, 150, 156, 255));
        let complete = self.all_annots();
        // What to show: everything, what has a comment, the page markers; and one colour.
        let kinds = [tr!("Tudo"), tr!("Comentários"), tr!("Marcadores")];
        let fw = ui.segmented_text_width(&kinds);
        if let Some(i) = ui.segmented_text_in(Rect::new(r.x + ((r.w - fw) / 2.0).max(2.0), r.y + 4.0, fw, glove_ui::SEGMENT_H), &kinds, &[true, true, true]) {
            self.notes_kind = i;
        }
        let hint = kinds[self.notes_kind.min(2)];
        let hw = ui.text_width(hint, 10.0, true);
        ui.fonts.draw(ui.c, hint, r.x + (r.w - hw) / 2.0, r.y + 41.0, 10.0, true, rgba(70, 70, 76, 255));
        let x0 = r.x + (r.w - MARKERS.len() as f32 * 20.0) / 2.0;
        for (i, (_, rgb)) in MARKERS.iter().enumerate() {
            let (cx, cy) = (x0 + 10.0 + i as f32 * 20.0, r.y + 56.0);
            let on = self.notes_color == Some(*rgb);
            let hit = ui.hit(Rect::new(cx - 9.0, cy - 9.0, 18.0, 18.0));
            true_colors(ui.c, |c| {
                if on {
                    c.fill(circle(cx, cy, 9.0), &solid(rgba(60, 60, 66, 255)));
                }
                c.fill(circle(cx, cy, 6.5), &solid(rgba(rgb[0], rgb[1], rgb[2], 255)));
            });
            if hit.clicked {
                self.notes_color = if on { None } else { Some(*rgb) };
            }
        }
        ui.c.hline(r.x, r.y + 69.5, r.w, rgba(170, 172, 178, 255));
        let list = Rect::new(r.x, r.y + 70.0, r.w, r.h - 70.0);

        let (kind, color) = (self.notes_kind, self.notes_color);
        let items: Vec<Item> = self.items().into_iter().filter(|it| match kind {
            1 => it.is_comment,
            2 => it.is_bookmark,
            _ => true,
        } && (color.is_none() || it.color == color)).collect();
        const ROW: f32 = 46.0;
        let words = if kind == 0 && color.is_none() { self.book.words.clone() } else { Vec::new() };
        let words_h = if words.is_empty() { 0.0 } else { 26.0 + words.len() as f32 * 18.0 };
        let inner = ui.scroll_area(Rect::new(list.x, list.y, list.w - 1.0, list.h), &mut self.notes_scroll, items.len() as f32 * ROW + words_h + 8.0, ROW);
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [(list.x * s).floor() as i32, (list.y * s).floor() as i32, ((list.x + inner.w) * s).ceil() as i32, ((list.y + list.h) * s).ceil() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        if items.is_empty() && words.is_empty() {
            let t = if !complete { tr!("Lendo as anotações…") } else { tr!("Nada por aqui ainda.") };
            let tw = ui.text_width(t, 11.0, false);
            ui.fonts.draw(ui.c, t, list.x + (inner.w - tw) / 2.0, list.y + 30.0, 11.0, false, rgba(90, 90, 96, 255));
        }
        let first = (self.notes_scroll / ROW) as usize;
        let mut go: Option<(usize, f32, Option<usize>)> = None;
        let text_w = inner.w - 22.0;
        for (i, it) in items.iter().enumerate().skip(first).take((list.h / ROW) as usize + 2) {
            let y = list.y + i as f32 * ROW - self.notes_scroll;
            let row = Rect::new(list.x, y, inner.w, ROW);
            let hit = ui.hit(row);
            if hit.hover && ui.pointer().1 >= list.y {
                ui.c.fill_rect(row.x, row.y, row.w, row.h, &solid(rgba(206, 212, 222, 255)));
            }
            true_colors(ui.c, |c| match it.color {
                Some(rgb) => c.fill(rrect(row.x + 6.0, y + 7.0, 5.0, ROW - 14.0, 2.0), &solid(rgba(rgb[0], rgb[1], rgb[2], 255))),
                None => c.fill_rect(row.x + 5.0, y + 8.0, 7.0, 12.0, &solid(rgba(214, 40, 40, 255))),
            });
            let page = tr!("p. {}", it.page + 1);
            let pw = ui.text_width(&page, 10.0, false);
            ui.fonts.draw(ui.c, &page, row.x + inner.w - pw - 5.0, y + 15.0, 10.0, false, rgba(100, 100, 106, 255));
            let head = fit(ui, &it.head, 11.0, false, text_w - pw - 6.0);
            ui.fonts.draw(ui.c, &head, row.x + 17.0, y + 15.0, 11.0, false, rgba(24, 24, 28, 255));
            if !it.body.is_empty() {
                let body = fit(ui, &it.body, 11.0, false, text_w);
                ui.fonts.draw(ui.c, &body, row.x + 17.0, y + 31.0, 11.0, false, rgba(70, 86, 120, 255));
            }
            ui.c.hline(row.x + 6.0, y + ROW - 0.5, inner.w - 12.0, rgba(196, 200, 208, 255));
            if hit.clicked && ui.pointer().1 >= list.y {
                go = Some((it.page, it.y, it.index));
            }
        }
        if !words.is_empty() {
            let mut y = list.y + items.len() as f32 * ROW - self.notes_scroll + 18.0;
            ui.fonts.draw(ui.c, tr!("Vocabulário"), list.x + 8.0, y, 10.0, true, rgba(70, 70, 76, 255));
            for w in words.iter().rev() {
                y += 18.0;
                ui.fonts.draw(ui.c, w, list.x + 17.0, y, 11.0, false, rgba(24, 24, 28, 255));
            }
        }
        ui.c.set_clip(old);
        if let Some((page, y, index)) = go {
            self.go_to(page, (y - 60.0 / self.z).max(0.0));
            self.bar = index.map(|index| Bar::Annot { page, index });
        }
    }

    /// Writes the notebook to `to` (Markdown, or plain text for a `.txt`).
    pub fn export_notes(&mut self, to: &std::path::Path) -> Result<(), String> {
        let t0 = Instant::now();
        while !self.all_annots() && t0.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(3));
            self.collect();
        }
        let mut pages: Vec<usize> = self.annots.keys().copied().collect();
        pages.sort_unstable();
        let mut all: Vec<(usize, &Annot)> = Vec::new();
        for p in pages {
            let mut list: Vec<&Annot> = self.annots[&p].iter().collect();
            list.sort_by(|a, b| a.area.y1.partial_cmp(&b.area.y1).unwrap_or(std::cmp::Ordering::Equal));
            all.extend(list.into_iter().map(|a| (p, a)));
        }
        let title = if self.eng.info.title.trim().is_empty() { self.name.clone() } else { self.eng.info.title.trim().to_string() };
        let markdown = !to.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"));
        std::fs::write(to, export_text(&title, &all, &self.book.bookmarks, &self.book.words, markdown)).map_err(|e| e.to_string())
    }

    // ---- looking something up

    pub(super) fn open_card(&mut self, tab: usize) {
        let Some(sel) = &self.sel else { return };
        let Some(t) = self.texts.get(&sel.page) else { return };
        let text = t.text(sel.range.clone()).split_whitespace().collect::<Vec<_>>().join(" ");
        let Some(at) = t.line_boxes(sel.range.clone()).last().copied() else { return };
        if text.is_empty() {
            return;
        }
        // One word (or two): it goes to the vocabulary of the book.
        if text.split(' ').count() <= 2 {
            self.book.learn(&text);
            self.book_dirty.get_or_insert_with(Instant::now);
        }
        self.bar = None;
        self.card = Some(Card { text, page: sel.page, at, tab, defs: None, translation: None, answer: Arc::default(), scroll: 0.0 });
    }

    fn start_translation(card: &mut Card) {
        let (text, _) = lookup::clip(&card.text, 480);
        let answer = card.answer.clone();
        card.translation = Some(Translation::Waiting);
        // Only ever reached after the user agreed (the caller checks the stored agreement).
        std::thread::spawn(move || {
            let r = lookup::translate(&text, lookup::target_language(), true);
            *answer.lock().unwrap() = Some(r);
        });
    }

    pub(super) fn card_ui(&mut self, ui: &mut Ui, view: Rect, placed: &[Placed]) {
        let Some(mut card) = self.card.take() else { return };
        let (w, h) = (ui.c.w, ui.c.h);
        let (cw, ch) = (340.0f32.min(w - 16.0), 236.0f32);
        let at = placed.iter().find(|pl| pl.page == card.page).map(|pl| Rect::new(pl.x + card.at.x1 * self.z, pl.y + card.at.y1 * self.z, card.at.w() * self.z, card.at.h() * self.z)).unwrap_or(Rect::new(view.x + view.w / 2.0, view.y + 40.0, 1.0, 1.0));
        let cx = (at.x + at.w / 2.0 - cw / 2.0).clamp(4.0, (w - cw - 4.0).max(4.0));
        let mut cy = at.y + at.h + 8.0;
        if cy + ch > h - 18.0 {
            cy = (at.y - ch - 8.0).max(super::reader::TOOLBAR_H + 4.0);
        }
        let r = Rect::new(cx, cy, cw, ch);
        self.popup_rects.push(r);
        ui.c.fill(rrect(r.x - 1.0, r.y + 2.0, r.w + 2.0, r.h + 2.0, 8.0), &solid(rgba(0, 0, 0, 70)));
        ui.c.fill(rrect(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, 8.0), &solid(rgba(120, 120, 126, 255)));
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 7.0), &solid(rgba(244, 244, 246, 255)));
        let head = fit(ui, &card.text, 13.0, true, r.w - 20.0);
        ui.fonts.draw(ui.c, &head, r.x + 10.0, r.y + 20.0, 13.0, true, rgba(24, 24, 28, 255));
        let tabs = [tr!("Dicionário"), tr!("Traduzir")];
        let tw = ui.segmented_text_width(&tabs);
        if let Some(i) = ui.segmented_text_in(Rect::new(r.x + 10.0, r.y + 30.0, tw, glove_ui::SEGMENT_H), &tabs, &[true, true]) {
            card.tab = i;
            card.scroll = 0.0;
        }
        let wk = (ui.text_width(tr!("Wikipédia"), 12.0, false) + 22.0).round();
        if ui.key_button(Rect::new(r.x + r.w - 10.0 - wk, r.y + 30.0, wk, glove_ui::SEGMENT_H), tr!("Wikipédia"), 12.0, false) {
            // Opens the browser, as any link the user clicks.
            glove_ui::links::open_url(&lookup::wikipedia_url(&card.text));
        }
        // The tab in use is underlined.
        let tx: f32 = r.x + 10.0 + if card.tab == 0 { 0.0 } else { ui.segmented_text_width(&tabs[..1]) };
        let one = ui.segmented_text_width(&tabs[card.tab..card.tab + 1]);
        ui.c.fill_rect(tx + 6.0, r.y + 30.0 + glove_ui::SEGMENT_H + 2.0, one - 12.0, 2.0, &solid(rgba(60, 120, 220, 255)));
        let body = Rect::new(r.x + 10.0, r.y + 64.0, r.w - 20.0, r.h - 64.0 - 34.0);
        let mut close = false;
        let bw = (ui.text_width(tr!("Fechar"), 12.0, false) + 22.0).round();
        if ui.key_button(Rect::new(r.x + r.w - 10.0 - bw, r.y + r.h - 29.0, bw, 22.0), tr!("Fechar"), 12.0, false) {
            close = true;
        }

        let width = |t: &str| ui.text_width(t, 12.0, false);
        let lines: Vec<(String, bool)> = if card.tab == 0 {
            if card.defs.is_none() {
                let dicts = self.dicts.get_or_insert_with(|| glove_dictionary::dict::load_all(&glove_dictionary::dict::dirs()));
                let found: Vec<Definition> = lookup::define(dicts, &card.text);
                let mut l = Vec::new();
                if dicts.is_empty() {
                    for s in wrap(tr!("Nenhum dicionário instalado. Instale dicionários no formato dictd ou StarDict — por exemplo os pacotes dict-freedict-eng-por e dict-freedict-por-eng — e eles aparecem aqui."), body.w - 24.0, width) {
                        l.push((s, false));
                    }
                } else if found.is_empty() {
                    for s in wrap(&tr!("“{}” não está nos dicionários instalados.", card.text), body.w - 24.0, width) {
                        l.push((s, false));
                    }
                }
                for d in found {
                    l.push((format!("{} — {}", d.word, d.dict), true));
                    for s in wrap(d.text.trim(), body.w - 24.0, width) {
                        l.push((s, false));
                    }
                    l.push((String::new(), false));
                }
                card.defs = Some(l);
            }
            card.defs.clone().unwrap_or_default()
        } else {
            if card.translation.is_none() {
                if store::translate_allowed(&store::home()) {
                    Self::start_translation(&mut card);
                } else {
                    card.translation = Some(Translation::Ask);
                }
            }
            if let Some(a) = card.answer.lock().unwrap().take() {
                card.translation = Some(match a {
                    Ok(t) => Translation::Done(wrap(&t, body.w - 24.0, width)),
                    Err(e) => Translation::Failed(e),
                });
            }
            match card.translation.as_ref().unwrap() {
                Translation::Ask => wrap(tr!("Para traduzir, o trecho selecionado é enviado pela internet ao serviço MyMemory (mymemory.translated.net). Só o trecho vai; nada é enviado sem a sua permissão. Permitir a tradução?"), body.w - 24.0, width).into_iter().map(|s| (s, false)).collect(),
                Translation::Waiting => {
                    ui.wake_after(Duration::from_millis(80));
                    vec![(tr!("Traduzindo…").to_string(), false)]
                }
                Translation::Done(l) => l.iter().map(|s| (s.clone(), false)).collect(),
                Translation::Failed(e) => wrap(e, body.w - 24.0, width).into_iter().map(|s| (s, false)).collect(),
            }
        };
        if matches!(card.translation, Some(Translation::Ask)) && card.tab == 1 {
            let aw = (ui.text_width(tr!("Permitir"), 12.0, false) + 22.0).round();
            if ui.key_button(Rect::new(r.x + 10.0, r.y + r.h - 29.0, aw, 22.0), tr!("Permitir"), 12.0, true) {
                match store::allow_translate(&store::home()) {
                    Ok(()) => Self::start_translation(&mut card),
                    Err(e) => card.translation = Some(Translation::Failed(e.to_string())),
                }
                ui.redraw = true;
            }
        }
        const LINE: f32 = 16.0;
        let inner = ui.scroll_area(body, &mut card.scroll, lines.len() as f32 * LINE + 6.0, LINE);
        let s = ui.c.scale;
        let old = ui.c.clip();
        let mut clip = [(body.x * s).floor() as i32, (body.y * s).floor() as i32, ((body.x + inner.w) * s).ceil() as i32, ((body.y + body.h) * s).ceil() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        for (i, (t, bold)) in lines.iter().enumerate() {
            let y = body.y + 12.0 + i as f32 * LINE - card.scroll;
            if y > body.y - LINE && y < body.y + body.h + LINE {
                ui.fonts.draw(ui.c, t, body.x, y, 12.0, *bold, if *bold { rgba(40, 70, 130, 255) } else { rgba(30, 30, 34, 255) });
            }
        }
        ui.c.set_clip(old);
        if ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) {
            close = true;
        }
        if ui.mouse_pressed() && !r.contains(ui.pointer()) {
            close = true;
        }
        if !close {
            self.card = Some(card);
        } else {
            ui.redraw = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annot(kind: Kind, quote: &str, text: &str) -> Annot {
        Annot { index: 0, page: 0, kind, color: [255, 226, 64], quads: vec![], area: Box4::new(0.0, 0.0, 1.0, 1.0), text: text.into(), author: String::new(), quote: quote.into() }
    }

    #[test]
    fn the_notebook_as_text() {
        let a = annot(Kind::Highlight, "the quick\nbrown fox", "why a fox?");
        let b = annot(Kind::Note, "", "read again");
        let c = annot(Kind::Underline, "lazy dog", "");
        let all = vec![(2usize, &a), (2, &b), (6, &c)];
        let md = export_text("Book", &all, &[0, 4], &["fox".to_string()], true);
        assert!(md.starts_with("# Book\n"));
        // Each marked passage with its page and its comment.
        let p3 = md.find("## Página 3").or(md.find("## Page 3")).unwrap();
        let quote = md.find("> the quick brown fox").unwrap();
        let comment = md.find("why a fox?").unwrap();
        let p7 = md.find("## Página 7").or(md.find("## Page 7")).unwrap();
        assert!(p3 < quote && quote < comment && comment < p7);
        assert!(md.contains("read again") && md.contains("> lazy dog"));
        assert!(md.contains("1, 5") && md.contains("- fox"));
        let txt = export_text("Book", &all, &[], &[], false);
        assert!(txt.starts_with("Book\n====\n") && txt.contains("“the quick brown fox”\n  why a fox?"));
        assert!(!txt.contains('#') && !txt.contains("> "));
    }

    #[test]
    fn text_wraps_by_words() {
        let w = |t: &str| t.chars().count() as f32;
        assert_eq!(wrap("the quick brown fox", 9.0, w), vec!["the quick", "brown fox"]);
        assert_eq!(wrap("a\n\nb", 9.0, w), vec!["a", "", "b"]);
        // A word longer than the line stays whole on its own.
        assert_eq!(wrap("x extraordinarily y", 5.0, w), vec!["x", "extraordinarily", "y"]);
    }
}

#[cfg(test)]
mod gpu_tests {
    use super::super::engine::{make_test_pdf, test_dir};
    use super::super::marks::{Comment, CommentFor, Search, Sel};
    use super::super::reader::Side;
    use super::*;
    use glove_ui::paint::gpu::GCmd;
    use glove_ui::ui::{headless_gpu_frame, Input, Memory};

    /// Everything the reader draws goes to the GPU as rectangles, shapes, letters and the
    /// tiles it keeps: in no state is anything painted on the CPU.
    #[test]
    fn the_reader_is_drawn_by_the_gpu() {
        let dir = test_dir("gpu");
        // Nothing of this test goes to the user's own data.
        unsafe { std::env::set_var("XDG_DATA_HOME", dir.join("data")) };
        let pdf = dir.join("book.pdf");
        make_test_pdf(&pdf, 3);
        let Ok(mut r) = Reader::open(&pdf) else { return };
        let mut mem = Memory::default();
        let input = Input { inside: true, pos: (500.0, 300.0), ..Default::default() };
        use glove_ui::paint::Variant;
        let mut frame = |r: &mut Reader, variant: Variant, scale: f32, what: &str| -> bool {
            let mut sprites = 0;
            for _ in 0..400 {
                let Some(cmds) = headless_gpu_frame(variant, 900.0, 640.0, scale, &input, &mut mem, |ui| {
                    r.ui(ui, false);
                }) else {
                    return false;
                };
                let images: usize = cmds.iter().filter_map(|c| match c { GCmd::Image { w, h, .. } => Some((*w * *h) as usize), _ => None }).sum();
                let where_: Vec<(i32, i32, u32, u32)> = cmds.iter().filter_map(|c| match c { GCmd::Image { x, y, w, h, .. } => Some((*x as i32, *y as i32, *w, *h)), _ => None }).collect();
                assert_eq!(images, 0, "{what}, {variant:?}, scale {scale}: nothing painted on the CPU ({where_:?})");
                sprites = cmds.iter().filter(|c| matches!(c, GCmd::Sprite { .. })).count();
                if !r.busy() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(sprites > 0, "{what}: the pages are tiles kept by the GPU");
            true
        };
        for (variant, scale) in [(Variant::Moderno, 1.0), (Variant::Moderno, 1.25), (Variant::ModernoEscuro, 2.0), (Variant::Claro, 1.0), (Variant::Grafite, 1.25), (Variant::Listras, 2.0)] {
            if !frame(&mut r, variant, scale, "pages") {
                return;
            }
            // A selection with its bar, the hits of a search, a page marker.
            r.sel = Some(Sel { page: 0, range: 4..30 });
            r.bar = Some(Bar::Selection);
            r.search = Some(Search { field: "fox".into(), query: "fox".into(), hits: vec![(0, vec![Box4::new(80.0, 100.0, 120.0, 112.0)])], cur: Some(0), done: true, ..Default::default() });
            r.book.bookmarks = vec![0];
            frame(&mut r, variant, scale, "selection, bar, search, marker");
            // The comment box.
            r.bar = None;
            r.comment = Some(Comment { target: CommentFor::Note { page: 0, at: (100.0, 100.0) }, buf: glove_ui::TextBuffer::new("why a fox?"), page: 0, at: Box4::new(100.0, 100.0, 101.0, 101.0), fresh: true });
            frame(&mut r, variant, scale, "comment box");
            r.comment = None;
            // The card that looks a word up, on both tabs (nobody agreed: nothing is sent).
            for tab in [0, 1] {
                r.card = Some(Card { text: "fox".into(), page: 0, at: Box4::new(80.0, 100.0, 120.0, 112.0), tab, defs: None, translation: None, answer: Arc::default(), scroll: 0.0 });
                frame(&mut r, variant, scale, "card");
                assert!(!matches!(r.card.as_ref().and_then(|c| c.translation.as_ref()), Some(Translation::Waiting | Translation::Done(_))));
            }
            r.card = None;
            // The sidebars.
            for side in [Side::Outline, Side::Notes, Side::Thumbs, Side::None] {
                r.side = side;
                frame(&mut r, variant, scale, "sidebar");
            }
            r.side = Side::Thumbs;
            r.sel = None;
            r.search = None;
        }
        r.book_dirty = None;
        drop(r);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
