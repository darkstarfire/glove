//! What the reader knows about a PDF, with no library behind it: the text of a page with
//! the box of each character, lines and words, selections, annotations, and the change
//! between the coordinates of the screen (origin at the top left, as the text comes) and
//! those of the PDF (origin at the bottom left, as annotations are stored).

/// A rectangle in points of the page, origin at the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Box4 {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Box4 {
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1: x1.min(x2), y1: y1.min(y2), x2: x1.max(x2), y2: y1.max(y2) }
    }
    pub fn w(&self) -> f32 {
        self.x2 - self.x1
    }
    pub fn h(&self) -> f32 {
        self.y2 - self.y1
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x1 && x < self.x2 && y >= self.y1 && y < self.y2
    }
    pub fn union(&self, o: &Box4) -> Box4 {
        Box4 { x1: self.x1.min(o.x1), y1: self.y1.min(o.y1), x2: self.x2.max(o.x2), y2: self.y2.max(o.y2) }
    }
    pub fn grown(&self, d: f32) -> Box4 {
        Box4 { x1: self.x1 - d, y1: self.y1 - d, x2: self.x2 + d, y2: self.y2 + d }
    }
}

/// The same rectangle in PDF coordinates (`y` up from the bottom of a page `page_h` tall),
/// as `(x1, y1, x2, y2)` with `y1 < y2`.
pub fn to_pdf(b: &Box4, page_h: f32) -> (f64, f64, f64, f64) {
    (b.x1 as f64, (page_h - b.y2) as f64, b.x2 as f64, (page_h - b.y1) as f64)
}

/// A rectangle of the PDF (`y` up) as a box of the screen (`y` down).
pub fn from_pdf(x1: f64, y1: f64, x2: f64, y2: f64, page_h: f32) -> Box4 {
    Box4::new(x1 as f32, page_h - y1 as f32, x2 as f32, page_h - y2 as f32)
}

/// The text of a page: the characters in the order of the PDF library (reading order), each
/// with its box. Line breaks are characters too (with an empty or thin box).
#[derive(Clone, Debug, Default)]
pub struct PageText {
    pub chars: Vec<char>,
    pub boxes: Vec<Box4>,
    /// The lines: ranges of `chars` (without the line break), top to bottom as read.
    pub lines: Vec<std::ops::Range<usize>>,
}

impl PageText {
    pub fn new(text: &str, boxes: Vec<Box4>) -> Self {
        let chars: Vec<char> = text.chars().collect();
        // The library gives one box per character; a mismatch (seen with odd fonts) keeps
        // what both have.
        let n = chars.len().min(boxes.len());
        let (chars, boxes) = (chars[..n].to_vec(), boxes[..n].to_vec());
        let mut lines = Vec::new();
        let mut a = 0;
        for (i, c) in chars.iter().enumerate() {
            if *c == '\n' {
                if i > a {
                    lines.push(a..i);
                }
                a = i + 1;
            }
        }
        if n > a {
            lines.push(a..n);
        }
        Self { chars, boxes, lines }
    }

    pub fn is_empty(&self) -> bool {
        self.chars.iter().all(|c| c.is_whitespace())
    }

    /// The box of a line (all its characters).
    pub fn line_box(&self, l: usize) -> Box4 {
        let r = self.lines[l].clone();
        self.span_box(r.start, r.end)
    }

    fn span_box(&self, a: usize, b: usize) -> Box4 {
        let mut it = self.boxes[a..b].iter().filter(|b| b.w() > 0.0 && b.h() > 0.0);
        let Some(first) = it.next() else { return self.boxes.get(a).copied().unwrap_or_default() };
        it.fold(*first, |acc, b| acc.union(b))
    }

    fn line_of(&self, i: usize) -> Option<usize> {
        self.lines.iter().position(|r| i >= r.start && i < r.end)
    }

    /// The character at a point of the page; with `near`, the closest one of the closest
    /// line when the point is on none (dragging past the end of a line or between lines).
    pub fn char_at(&self, x: f32, y: f32, near: bool) -> Option<usize> {
        if let Some(i) = self.boxes.iter().position(|b| b.contains(x, y)) {
            if self.chars[i] != '\n' {
                return Some(i);
            }
        }
        if !near || self.lines.is_empty() {
            return None;
        }
        // The line: the one that holds `y`, or the closest by distance to its middle.
        let l = (0..self.lines.len())
            .min_by(|&a, &b| {
                let d = |l: usize| {
                    let bx = self.line_box(l);
                    if y >= bx.y1 && y < bx.y2 { 0.0 } else { (y - (bx.y1 + bx.y2) / 2.0).abs() }
                };
                d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap();
        let r = self.lines[l].clone();
        r.clone().min_by(|&a, &b| {
            let d = |i: usize| {
                let bx = self.boxes[i];
                if x < bx.x1 { bx.x1 - x } else if x >= bx.x2 { x - bx.x2 } else { 0.0 }
            };
            d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// The word around character `i` (letters, digits, `'` and `-` inside).
    pub fn word_at(&self, i: usize) -> std::ops::Range<usize> {
        let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’' || c == '-' || c == '_';
        if i >= self.chars.len() || !is_word(self.chars[i]) {
            return i..(i + 1).min(self.chars.len());
        }
        let (mut a, mut b) = (i, i + 1);
        while a > 0 && is_word(self.chars[a - 1]) {
            a -= 1;
        }
        while b < self.chars.len() && is_word(self.chars[b]) {
            b += 1;
        }
        a..b
    }

    /// The line of character `i`, as a range of characters.
    pub fn line_range(&self, i: usize) -> std::ops::Range<usize> {
        self.line_of(i).map(|l| self.lines[l].clone()).unwrap_or(i..i)
    }

    /// The text of a range of characters, as it is copied: lines joined by a line break,
    /// no space left at the end of a line.
    pub fn text(&self, r: std::ops::Range<usize>) -> String {
        let (a, b) = (r.start.min(self.chars.len()), r.end.min(self.chars.len()));
        let s: String = self.chars[a..b].iter().collect();
        s.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim_matches('\n').to_string()
    }

    /// One box per line touched by a range of characters: what a selection or a text mark
    /// covers, following the lines of the text.
    pub fn line_boxes(&self, r: std::ops::Range<usize>) -> Vec<Box4> {
        let mut out = Vec::new();
        for l in &self.lines {
            let (a, b) = (r.start.max(l.start), r.end.min(l.end));
            if a >= b {
                continue;
            }
            // Spaces at the ends of the piece do not stretch the mark.
            let mut a2 = a;
            let mut b2 = b;
            while a2 < b2 && self.chars[a2].is_whitespace() {
                a2 += 1;
            }
            while b2 > a2 && self.chars[b2 - 1].is_whitespace() {
                b2 -= 1;
            }
            if a2 >= b2 {
                continue;
            }
            // The height of the whole line (a mark as tall as the line, not as each letter).
            let lb = self.span_box(l.start, l.end);
            let sb = self.span_box(a2, b2);
            out.push(Box4 { x1: sb.x1, y1: lb.y1, x2: sb.x2, y2: lb.y2 });
        }
        out
    }

    /// Where `needle` appears (case and accents of the text as written are kept; the match
    /// ignores case): ranges of characters.
    pub fn find(&self, needle: &str) -> Vec<std::ops::Range<usize>> {
        let n: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
        if n.is_empty() {
            return Vec::new();
        }
        // A line break inside the text counts as a space (a phrase broken by the line).
        let hay: Vec<char> = self.chars.iter().map(|c| if *c == '\n' { ' ' } else { c.to_lowercase().next().unwrap_or(*c) }).collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i + n.len() <= hay.len() {
            if hay[i..i + n.len()] == n[..] {
                out.push(i..i + n.len());
                i += n.len();
            } else {
                i += 1;
            }
        }
        out
    }
}

/// What kind of annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Highlight,
    Underline,
    StrikeOut,
    Squiggly,
    /// A note alone on the page (the "sticky note" of the PDF).
    Note,
}

impl Kind {
    pub fn is_markup(self) -> bool {
        self != Kind::Note
    }
}

/// An annotation of a page, as the reader shows and edits it.
#[derive(Clone, Debug, PartialEq)]
pub struct Annot {
    /// Its place in the list of the page (how the engine finds it again).
    pub index: usize,
    pub page: usize,
    pub kind: Kind,
    pub color: [u8; 3],
    /// The pieces of text covered (one per line), for the text marks.
    pub quads: Vec<Box4>,
    /// Everything it covers.
    pub area: Box4,
    /// The comment.
    pub text: String,
    pub author: String,
    /// The text under the mark (filled by the reader from the text of the page).
    pub quote: String,
}

/// The six marker colours offered, yellow first (the default of every reader looked at).
pub const MARKERS: [(&str, [u8; 3]); 6] = [
    ("Amarelo", [255, 226, 64]),
    ("Verde", [140, 224, 122]),
    ("Azul", [122, 190, 255]),
    ("Rosa", [255, 150, 196]),
    ("Laranja", [255, 176, 82]),
    ("Roxo", [198, 156, 255]),
];

/// The text a mark covers: the characters whose middle is inside one of its pieces.
pub fn quote_of(text: &PageText, quads: &[Box4]) -> String {
    let mut idx: Vec<usize> = Vec::new();
    for (i, b) in text.boxes.iter().enumerate() {
        let (cx, cy) = ((b.x1 + b.x2) / 2.0, (b.y1 + b.y2) / 2.0);
        if b.w() > 0.0 && quads.iter().any(|q| q.grown(0.5).contains(cx, cy)) {
            idx.push(i);
        }
    }
    let mut out = String::new();
    let mut last: Option<usize> = None;
    for i in idx {
        if let Some(l) = last {
            // A jump over characters left out (the end of a line): one space.
            if i != l + 1 && !out.ends_with(' ') {
                out.push(' ');
            }
        }
        out.push(text.chars[i]);
        last = Some(i);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two lines of monospaced text: 10 pt per character, lines 20 pt apart.
    fn sample() -> PageText {
        let text = "hello brave\nnew world";
        let mut boxes = Vec::new();
        let (mut x, mut y) = (50.0, 100.0);
        for c in text.chars() {
            if c == '\n' {
                boxes.push(Box4::new(x, y, x, y + 12.0));
                x = 50.0;
                y += 20.0;
            } else {
                boxes.push(Box4::new(x, y, x + 10.0, y + 12.0));
                x += 10.0;
            }
        }
        PageText::new(text, boxes)
    }

    #[test]
    fn pdf_coordinates_go_and_come_back() {
        let b = Box4::new(60.0, 57.0, 88.5, 73.5);
        let (x1, y1, x2, y2) = to_pdf(&b, 842.0);
        assert_eq!((x1, x2), (60.0, 88.5));
        assert!((y1 - 768.5).abs() < 1e-4 && (y2 - 785.0).abs() < 1e-4 && y1 < y2);
        assert_eq!(from_pdf(x1, y1, x2, y2, 842.0), b);
    }

    #[test]
    fn lines_words_and_points() {
        let t = sample();
        assert_eq!(t.lines, vec![0..11, 12..21]);
        // On a letter; past the end of the line; between the lines.
        assert_eq!(t.char_at(55.0, 105.0, false), Some(0));
        assert_eq!(t.char_at(400.0, 105.0, false), None);
        assert_eq!(t.char_at(400.0, 105.0, true), Some(10));
        assert_eq!(t.char_at(20.0, 125.0, true), Some(12));
        assert_eq!(t.word_at(7), 6..11);
        assert_eq!(t.text(t.word_at(7)), "brave");
        assert_eq!(t.text(t.line_range(14)), "new world");
    }

    #[test]
    fn a_selection_follows_the_lines() {
        let t = sample();
        // From "brave" to "new": one box per line, each as tall as its line.
        let boxes = t.line_boxes(6..15);
        assert_eq!(boxes, vec![Box4::new(110.0, 100.0, 160.0, 112.0), Box4::new(50.0, 120.0, 80.0, 132.0)]);
        assert_eq!(t.text(6..15), "brave\nnew");
        // The space at the end of a piece is left out of the mark.
        assert_eq!(t.line_boxes(0..6), vec![Box4::new(50.0, 100.0, 100.0, 112.0)]);
        assert_eq!(quote_of(&t, &boxes), "brave new");
    }

    #[test]
    fn search_ignores_case_and_line_breaks() {
        let t = sample();
        assert_eq!(t.find("NEW"), vec![12..15]);
        assert_eq!(t.find("brave new"), vec![6..15]);
        assert!(t.find("zzz").is_empty());
        assert!(t.find("").is_empty());
    }
}
