//! A small rich-text area for other apps of Glove (the Notes): the Editor's own document,
//! its editing view fitted to the window and its RTF, behind a few calls. The app that uses
//! it never sees the rest of the Editor.

use std::rc::Rc;

use glove_ui::paint::draw::rgba;
use glove_ui::{Rect, Ui};

use crate::fontbook::FontBook;
use crate::rich::{CharStyle, Doc, ParaStyle};
use crate::view::{self, DocView};

/// The size of the letters of a new note (points).
const SIZE: f32 = 13.0;
/// Bigger / Smaller stop at these.
const SIZE_RANGE: (f32, f32) = (8.0, 72.0);

thread_local! {
    /// The fonts, read once for all the areas of the process.
    static FONTS: Rc<FontBook> = Rc::new(FontBook::new());
}

/// The style of the text of a new note.
fn base_style() -> Rc<CharStyle> {
    Rc::new(CharStyle { size: SIZE, ..CharStyle::default() })
}

pub struct NoteArea {
    doc: Doc,
    view: DocView,
    fonts: Rc<FontBook>,
}

impl NoteArea {
    fn with_doc(doc: Doc, layer: u64) -> Self {
        let mut view = DocView::new();
        // Each area has its own layer of tiles (several notes, one process).
        view.layer = 0x6e07e_0000 ^ layer;
        view.margin_x = 10.0;
        view.margin_y = 8.0;
        view.bare_scroll = true;
        view.live_links = true;
        Self { doc, view, fonts: FONTS.with(Rc::clone) }
    }

    /// An empty area. `layer`: a number of its own among the areas of the app.
    pub fn new(layer: u64) -> Self {
        Self::with_doc(Doc::with_style(base_style(), ParaStyle::default()), layer)
    }

    /// The area with the text of an RTF file (`None`: it could not be read).
    pub fn from_rtf(src: &[u8], layer: u64) -> Option<Self> {
        crate::rtf::read_doc(src).ok().map(|d| Self::with_doc(d, layer))
    }

    /// The area with plain text, in the style of a new note.
    pub fn from_plain(text: &str, layer: u64) -> Self {
        Self::with_doc(Doc::from_plain(text, base_style(), ParaStyle::default()), layer)
    }

    pub fn to_rtf(&self) -> String {
        crate::rtf::write(&self.doc)
    }

    pub fn plain_text(&self) -> String {
        self.doc.plain_text()
    }

    /// The first line with something written (a title for the note).
    pub fn first_line(&self) -> Option<String> {
        self.doc.paras.iter().map(|p| p.text.trim()).find(|t| !t.is_empty()).map(str::to_string)
    }

    /// The colour of the paper behind the text.
    pub fn set_paper(&mut self, (r, g, b): (u8, u8, u8)) {
        self.view.paper = Some(rgba(r, g, b, 255));
    }

    /// Edits and draws the text in `r`. True: the text or its styles changed (to save).
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, enabled: bool) -> bool {
        let before = self.doc.version;
        self.view.ui(ui, &mut self.doc, &self.fonts, r, enabled);
        // The text does not fit: a thin mark at the side shows where the view is.
        let content = self.view.content_h();
        if content > r.h + 1.0 && r.h > 24.0 {
            let len = (r.h * r.h / content).max(18.0);
            let at = (self.view.scroll / (content - r.h)).clamp(0.0, 1.0) * (r.h - len - 4.0);
            glove_ui::paint::draw::true_colors(ui.c, |c| c.fill(glove_ui::paint::draw::rrect(r.x + r.w - 5.0, r.y + 2.0 + at, 3.0, len, 1.5), &glove_ui::paint::draw::solid(rgba(0, 0, 0, 70))));
        }
        self.doc.version != before
    }

    fn toggle(&mut self, get: fn(&CharStyle) -> bool, set: fn(&mut CharStyle, bool)) {
        let on = view::common(&self.doc, get) == Some(true);
        self.doc.set_char_style(&move |s| set(s, !on));
    }

    /// A command of the Format menu (or its shortcut). True: it was one, and the text changed.
    pub fn action(&mut self, a: &str) -> bool {
        match a {
            "bold" => self.toggle(|s| s.bold, |s, v| s.bold = v),
            "italic" => self.toggle(|s| s.italic, |s, v| s.italic = v),
            "underline" => self.toggle(|s| s.underline, |s, v| s.underline = v),
            "strike" => self.toggle(|s| s.strike, |s, v| s.strike = v),
            "bigger" => self.doc.set_char_style(&|s| s.size = (s.size + 1.0).min(SIZE_RANGE.1)),
            "smaller" => self.doc.set_char_style(&|s| s.size = (s.size - 1.0).max(SIZE_RANGE.0)),
            "list" => {
                let on = view::para_style(&self.doc).list.is_some();
                self.doc.set_list(if on { None } else { Some(false) });
            }
            _ => return false,
        }
        self.doc.break_undo();
        true
    }

    /// The colour of the chosen text (or of what is typed next).
    pub fn set_text_color(&mut self, (r, g, b): (u8, u8, u8)) {
        self.doc.set_char_style(&move |s| s.color = [r, g, b, 255]);
        self.doc.break_undo();
    }

    /// The colour of the text at the cursor (the whole selection, when it is all of one colour).
    pub fn text_color(&self) -> (u8, u8, u8) {
        let c = view::common(&self.doc, |s| s.color).unwrap_or([0, 0, 0, 255]);
        (c[0], c[1], c[2])
    }

    /// For the check marks of the menu: is the text at the cursor (or all the chosen text) so?
    pub fn is(&self, what: &str) -> bool {
        match what {
            "bold" => view::common(&self.doc, |s| s.bold) == Some(true),
            "italic" => view::common(&self.doc, |s| s.italic) == Some(true),
            "underline" => view::common(&self.doc, |s| s.underline) == Some(true),
            "strike" => view::common(&self.doc, |s| s.strike) == Some(true),
            "list" => view::para_style(&self.doc).list.is_some(),
            _ => false,
        }
    }

    /// Puts plain text where the cursor is (an imported text file).
    pub fn insert_plain(&mut self, text: &str) {
        self.doc.insert_text(text);
        self.doc.break_undo();
    }

    /// Puts the text of an RTF file where the cursor is. False: it could not be read.
    pub fn insert_rtf(&mut self, src: &[u8]) -> bool {
        let Ok(d) = crate::rtf::read_doc(src) else { return false };
        let mut d = d;
        d.select_all();
        let frag = d.selected_frag();
        self.doc.insert_frag(frag);
        self.doc.break_undo();
        true
    }

    pub fn can_undo(&self) -> bool {
        self.doc.can_undo()
    }

    pub fn has_selection(&self) -> bool {
        self.doc.has_selection()
    }

    pub fn is_empty(&self) -> bool {
        self.doc.paras.iter().all(|p| p.text.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::Pos;

    /// The styles of the letter at `o` of paragraph `p`.
    fn at(a: &NoteArea, p: usize, o: usize) -> CharStyle {
        (**a.doc.paras[p].style_after(o)).clone()
    }

    fn select(a: &mut NoteArea, p: usize, from: usize, to: usize) {
        a.doc.set_cursor(Pos::new(p, from), false);
        a.doc.set_cursor(Pos::new(p, to), true);
    }

    /// What a note keeps: bold, italic, underline, strike, size, colour and a list, all
    /// through the RTF file and back.
    #[test]
    fn rtf_keeps_the_styles_of_a_note() {
        let mut a = NoteArea::from_plain("bold italic under strike big red\nitem one\nplain", 1);
        let words = [(0, 4, "bold"), (5, 11, "italic"), (12, 17, "underline"), (18, 24, "strike")];
        for (from, to, what) in words {
            select(&mut a, 0, from, to);
            assert!(a.action(what), "{what}");
        }
        select(&mut a, 0, 25, 28);
        for _ in 0..5 {
            a.action("bigger");
        }
        select(&mut a, 0, 29, 32);
        a.set_text_color((200, 30, 40));
        select(&mut a, 1, 0, 0);
        a.action("list");

        let rtf = a.to_rtf();
        let b = NoteArea::from_rtf(rtf.as_bytes(), 2).expect("the note's own RTF is read");
        assert_eq!(b.plain_text(), a.plain_text());
        assert_eq!(b.plain_text(), "bold italic under strike big red\nitem one\nplain");
        assert!(at(&b, 0, 0).bold && !at(&b, 0, 0).italic);
        assert!(at(&b, 0, 5).italic && !at(&b, 0, 5).bold);
        assert!(at(&b, 0, 12).underline);
        assert!(at(&b, 0, 18).strike);
        assert_eq!(at(&b, 0, 25).size, SIZE + 5.0);
        assert_eq!(at(&b, 0, 29).color, [200, 30, 40, 255]);
        // What was not touched stays plain, in the size of a note.
        let plain = at(&b, 2, 0);
        assert!(!plain.bold && !plain.italic && !plain.underline && !plain.strike);
        assert_eq!(plain.size, SIZE);
        assert_eq!(plain.color, [0, 0, 0, 255]);
        // The list: only the second paragraph, with bullets.
        assert!(b.doc.paras[1].style.list.is_some_and(|l| !l.numbered));
        assert!(b.doc.paras[0].style.list.is_none() && b.doc.paras[2].style.list.is_none());
        // And once more: writing what was read gives the same file.
        assert_eq!(b.to_rtf(), rtf);
    }

    #[test]
    fn the_same_command_takes_the_style_off() {
        let mut a = NoteArea::from_plain("word", 3);
        select(&mut a, 0, 0, 4);
        for what in ["bold", "italic", "underline", "strike", "list"] {
            assert!(!a.is(what));
            a.action(what);
            assert!(a.is(what), "{what} on");
            a.action(what);
            assert!(!a.is(what), "{what} off");
        }
        assert!(!a.action("no-such-command"));
    }

    #[test]
    fn plain_text_goes_in_untouched() {
        let text = "Comprar pão\n\tleite — 2 L\n\nçãõ ✓ 日本";
        let a = NoteArea::from_plain(text, 4);
        assert_eq!(a.plain_text(), text);
        let b = NoteArea::from_rtf(a.to_rtf().as_bytes(), 5).unwrap();
        assert_eq!(b.plain_text(), text);
        assert_eq!(a.first_line().as_deref(), Some("Comprar pão"));
        assert!(NoteArea::new(6).is_empty());
        assert!(NoteArea::from_rtf(b"not rtf at all", 7).is_none() || NoteArea::from_rtf(b"not rtf at all", 7).is_some_and(|n| n.plain_text() != text));
    }

    #[test]
    fn rtf_is_inserted_at_the_cursor() {
        let mut src = NoteArea::from_plain("bold", 8);
        select(&mut src, 0, 0, 4);
        src.action("bold");
        let mut a = NoteArea::from_plain("ab", 9);
        a.doc.set_cursor(Pos::new(0, 1), false);
        assert!(a.insert_rtf(src.to_rtf().as_bytes()));
        assert_eq!(a.plain_text(), "aboldb");
        assert!(at(&a, 0, 1).bold && !at(&a, 0, 0).bold);
    }
}
