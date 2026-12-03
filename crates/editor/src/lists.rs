//! List definitions (openspec/changes/office-documents, design 1): nine levels, each with its
//! number format, number text ("%1.%2."), indents, start value and bullet font, and the
//! numbering of a document's list paragraphs into labels.
//!
//! Lists the Editor makes (no definition) keep their behaviour: "1." or a bullet per level, and
//! the numbering starts over when the list stops. Lists read from a file (with a definition)
//! number as Word and Writer do: they go on after a plain paragraph, and start over only where
//! the file says so (`List.start`).

// Formats and suffixes come from the readers (tasks 3 and 5).
#![allow(dead_code)]

use std::rc::Rc;

use crate::preserve::Residue;
use crate::rich::{Doc, List, LIST_INDENT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumFormat {
    Decimal,
    /// 01, 02… 10.
    DecimalZero,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
    Bullet,
    /// No number (the level text alone).
    None,
}

/// What follows the number: a tab (to the text indent), a space, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Suffix {
    #[default]
    Tab,
    Space,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LevelDef {
    pub format: NumFormat,
    /// The label: `%1`…`%9` stand for the levels' numbers ("%1.%2."); for a bullet, its
    /// character.
    pub text: String,
    /// The bullet's or number's own font (Symbol, Wingdings…), if any.
    pub font: Option<String>,
    /// Text indent (the left edge of the text) and hanging indent (how far left of it the
    /// label starts; positive), in points.
    pub indent: f32,
    pub hanging: f32,
    pub start: u32,
    /// This level starts over after an item of this level or a shallower one (`Some(k)`, zero
    /// based); `None` = never. Default: the level just above.
    pub restart_after: Option<u8>,
    pub suffix: Suffix,
    /// Numbers of the levels above shown as decimals (Word's "legal" numbering).
    pub legal: bool,
}

impl LevelDef {
    pub fn numbered(level: u8) -> LevelDef {
        LevelDef {
            format: NumFormat::Decimal,
            text: format!("%{}.", level + 1),
            font: None,
            indent: LIST_INDENT * (level as f32 + 1.0),
            hanging: LIST_INDENT,
            start: 1,
            restart_after: level.checked_sub(1),
            suffix: Suffix::Tab,
            legal: false,
        }
    }

    pub fn bullet(level: u8) -> LevelDef {
        LevelDef { format: NumFormat::Bullet, text: ["•", "◦", "▪"][level as usize % 3].into(), ..LevelDef::numbered(level) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListDef {
    /// Unique in the document; `List.def` points here.
    pub id: u32,
    /// Always nine.
    pub levels: Vec<LevelDef>,
    /// The name or id it had in the file (DOCX abstract numbering, ODF list style), to write
    /// it back under the same one.
    pub source: Option<String>,
    pub residue: Option<Rc<Residue>>,
}

impl ListDef {
    pub fn numbered(id: u32) -> ListDef {
        ListDef { id, levels: (0..9).map(LevelDef::numbered).collect(), source: None, residue: None }
    }

    pub fn bullets(id: u32) -> ListDef {
        ListDef { id, levels: (0..9).map(LevelDef::bullet).collect(), source: None, residue: None }
    }

    pub fn level(&self, l: u8) -> &LevelDef {
        &self.levels[(l as usize).min(self.levels.len().saturating_sub(1))]
    }
}

/// A list paragraph's label as drawn: its text and the font to draw it in (`None` = the
/// paragraph's).
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Label {
    pub text: String,
    pub font: Option<String>,
}

/// A number in a format: 3 → "3", "03", "c", "C", "iii", "III".
pub fn format_number(n: u32, f: NumFormat) -> String {
    match f {
        NumFormat::Decimal => n.to_string(),
        NumFormat::DecimalZero => format!("{n:02}"),
        NumFormat::LowerLetter => letters(n),
        NumFormat::UpperLetter => letters(n).to_uppercase(),
        NumFormat::LowerRoman => roman(n).to_lowercase(),
        NumFormat::UpperRoman => roman(n),
        NumFormat::Bullet | NumFormat::None => String::new(),
    }
}

/// a…z, then aa…zz, aaa… (Word's and Writer's way, not base 26).
fn letters(n: u32) -> String {
    if n == 0 {
        return String::new();
    }
    let c = (b'a' + ((n - 1) % 26) as u8) as char;
    std::iter::repeat_n(c, ((n - 1) / 26 + 1) as usize).collect()
}

fn roman(mut n: u32) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    let mut s = String::new();
    for (v, r) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// The label of a level with the current counters.
pub fn label_text(def: &ListDef, level: u8, counters: &[u32; 9]) -> String {
    let lv = def.level(level);
    if lv.format == NumFormat::Bullet {
        return lv.text.clone();
    }
    let mut out = String::new();
    let mut chars = lv.text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some(d) = chars.peek().and_then(|d| d.to_digit(10)).filter(|d| (1..=9).contains(d)) {
                chars.next();
                let k = d as usize - 1;
                let f = if lv.legal && k < level as usize { NumFormat::Decimal } else { def.level(k as u8).format };
                out.push_str(&format_number(counters[k], f));
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Symbol and Wingdings bullets are private-use characters (U+F0xx) that only those fonts
/// draw: shown as the Unicode character they look like, in the paragraph's font.
fn shown(text: String, font: Option<&str>) -> Label {
    let symbolic = font.is_some_and(|f| {
        let f = f.to_ascii_lowercase();
        f.starts_with("symbol") || f.starts_with("wingdings") || f.starts_with("webdings") || f == "opensymbol"
    });
    if !symbolic {
        return Label { text, font: font.map(str::to_string) };
    }
    let text = text
        .chars()
        .map(|c| match c as u32 {
            0xF0B7 | 0xF09F | 0xF06C => '•',
            0xF0A7 | 0xF06E => '▪',
            0xF0FC => '✓',
            0xF0D8 => '➢',
            0xF0E8 => '➔',
            0xF076 => '❖',
            0xF06F => '○',
            0xF0A8 => '□',
            0xF000..=0xF0FF => char::from_u32(c as u32 - 0xF000).filter(|c| !c.is_control()).unwrap_or('•'),
            _ => c,
        })
        .collect();
    Label { text, font: None }
}

/// The character style a label is drawn in: the paragraph's first, in the label's own font.
pub fn style_for(base: &crate::rich::CharStyle, label: &Label) -> crate::rich::CharStyle {
    let mut s = crate::rich::CharStyle { note: None, image: None, foreign: None, underline: false, strike: false, highlight: None, ..base.clone() };
    if let Some(f) = &label.font {
        s.family = f.clone();
    }
    s
}

/// Where the label of a list paragraph starts, from the paragraph's left edge: at the hanging
/// indent when it has one, otherwise a list indent to the left of the text (the Editor's own
/// lists).
pub fn label_x(left_indent: f32, first_indent: f32) -> f32 {
    if first_indent < 0.0 { left_indent + first_indent } else { left_indent - LIST_INDENT + 4.0 }
}

/// Every paragraph's label (`None` outside lists).
pub fn labels(doc: &Doc) -> Vec<Option<Label>> {
    let builtin_num = ListDef::numbered(0);
    let builtin_bul = ListDef::bullets(0);
    // Counters per list: Editor lists share one (they stop at any plain paragraph); defined
    // lists each keep their own across the document.
    let mut editor = [0u32; 9];
    let mut started_editor = [false; 9];
    let mut by_def: std::collections::HashMap<u32, ([u32; 9], [bool; 9])> = Default::default();
    let mut out = Vec::with_capacity(doc.paras.len());
    for p in &doc.paras {
        let Some(l) = p.style.list else {
            editor = [0; 9];
            started_editor = [false; 9];
            out.push(None);
            continue;
        };
        let lv = l.level.min(8);
        let def: &ListDef = match l.def.and_then(|id| doc.lists.iter().find(|d| d.id == id)) {
            Some(d) => d,
            None if l.numbered => &builtin_num,
            None => &builtin_bul,
        };
        let (counters, started) = match l.def {
            Some(id) if doc.lists.iter().any(|d| d.id == id) => {
                let e = by_def.entry(id).or_insert(([0; 9], [false; 9]));
                (&mut e.0, &mut e.1)
            }
            _ => (&mut editor, &mut started_editor),
        };
        step(def, lv, l, counters, started);
        let level = def.level(lv);
        out.push(Some(shown(label_text(def, lv, counters), level.font.as_deref())));
    }
    out
}

/// Counts one item at `lv`: deeper levels that restart after it start over.
fn step(def: &ListDef, lv: u8, l: List, counters: &mut [u32; 9], started: &mut [bool; 9]) {
    let lvu = lv as usize;
    match l.start {
        Some(v) => counters[lvu] = v,
        None if !started[lvu] => counters[lvu] = def.level(lv).start,
        None => counters[lvu] += 1,
    }
    started[lvu] = true;
    // Levels above that never had an item show their start value.
    for k in 0..lvu {
        if !started[k] {
            counters[k] = def.level(k as u8).start;
        }
    }
    for k in lvu + 1..9 {
        if def.levels[k].restart_after.is_some_and(|r| r as usize >= lvu) {
            started[k] = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::{CharStyle, Para, ParaStyle};

    fn item(text: &str, l: Option<List>) -> Para {
        Para::new(text, Rc::new(CharStyle::default()), ParaStyle { list: l, ..ParaStyle::default() })
    }

    fn at(def: u32, level: u8) -> Option<List> {
        Some(List { numbered: true, level, def: Some(def), start: None })
    }

    fn texts(d: &Doc) -> Vec<String> {
        labels(d).into_iter().map(|l| l.map(|l| l.text).unwrap_or_default()).collect()
    }

    #[test]
    fn number_formats() {
        assert_eq!(format_number(3, NumFormat::Decimal), "3");
        assert_eq!(format_number(3, NumFormat::DecimalZero), "03");
        assert_eq!(format_number(3, NumFormat::LowerLetter), "c");
        assert_eq!(format_number(27, NumFormat::LowerLetter), "aa");
        assert_eq!(format_number(28, NumFormat::UpperLetter), "BB");
        assert_eq!(format_number(4, NumFormat::LowerRoman), "iv");
        assert_eq!(format_number(1994, NumFormat::UpperRoman), "MCMXCIV");
    }

    fn multilevel(id: u32) -> ListDef {
        let mut d = ListDef::numbered(id);
        d.levels[0].text = "%1.".into();
        d.levels[1].text = "%1.%2.".into();
        d.levels[2].text = "%1.%2.%3.".into();
        d.levels[3] = LevelDef { format: NumFormat::LowerLetter, text: "%4)".into(), ..LevelDef::numbered(3) };
        d.levels[4] = LevelDef { format: NumFormat::LowerRoman, text: "%5.".into(), ..LevelDef::numbered(4) };
        d.levels[5] = LevelDef { format: NumFormat::UpperRoman, text: "%6.".into(), ..LevelDef::numbered(5) };
        d
    }

    #[test]
    fn formats_per_level_and_outline_numbers() {
        let mut d = Doc::new();
        d.lists.push(multilevel(7));
        d.paras = vec![item("a", at(7, 0)), item("b", at(7, 1)), item("c", at(7, 2)), item("d", at(7, 2)), item("e", at(7, 1)), item("f", at(7, 3)), item("g", at(7, 4)), item("h", at(7, 5)), item("i", at(7, 0))];
        assert_eq!(texts(&d), ["1.", "1.1.", "1.1.1.", "1.1.2.", "1.2.", "a)", "i.", "I.", "2."]);
    }

    #[test]
    fn bullets_with_their_own_font() {
        let mut d = Doc::new();
        let mut def = ListDef::bullets(3);
        def.levels[0].text = "\u{F0B7}".into();
        def.levels[0].font = Some("Symbol".into());
        d.lists.push(def);
        d.paras = vec![item("x", Some(List { numbered: false, level: 0, def: Some(3), start: None })), item("y", Some(List { numbered: false, level: 1, def: Some(3), start: None }))];
        d.lists[0].levels[2].text = "o".into();
        d.lists[0].levels[2].font = Some("Courier New".into());
        d.paras.push(item("z", Some(List { numbered: false, level: 2, def: Some(3), start: None })));
        let l = labels(&d);
        // Symbol's private-use bullet is drawn as the bullet it is.
        assert_eq!(l[0], Some(Label { text: "•".into(), font: None }));
        assert_eq!(l[1], Some(Label { text: "◦".into(), font: None }));
        assert_eq!(l[2], Some(Label { text: "o".into(), font: Some("Courier New".into()) }));
    }

    #[test]
    fn restart_in_the_middle_and_go_on_after_a_plain_paragraph() {
        let mut d = Doc::new();
        d.lists.push(ListDef::numbered(1));
        let mut restart = at(1, 0);
        restart.as_mut().unwrap().start = Some(1);
        let mut five = at(1, 0);
        five.as_mut().unwrap().start = Some(5);
        d.paras = vec![item("um", at(1, 0)), item("dois", at(1, 0)), item("texto", None), item("três", at(1, 0)), item("de novo", restart), item("dois", at(1, 0)), item("cinco", five), item("seis", at(1, 0))];
        assert_eq!(texts(&d), ["1.", "2.", "", "3.", "1.", "2.", "5.", "6."]);
    }

    #[test]
    fn start_value_and_deeper_levels_restart() {
        let mut d = Doc::new();
        let mut def = ListDef::numbered(2);
        def.levels[0].start = 3;
        def.levels[0].format = NumFormat::UpperLetter;
        def.levels[0].text = "%1.".into();
        d.lists.push(def);
        d.paras = vec![item("C", at(2, 0)), item("1", at(2, 1)), item("2", at(2, 1)), item("D", at(2, 0)), item("1 again", at(2, 1))];
        assert_eq!(texts(&d), ["C.", "1.", "2.", "D.", "1."]);
    }

    #[test]
    fn editor_lists_unchanged() {
        let mut d = Doc::new();
        let n = |lv| Some(List { numbered: true, level: lv, def: None, start: None });
        d.paras = vec![item("a", n(0)), item("b", n(0)), item("c", n(1)), item("p", None), item("d", n(0)), item("•", Some(List { numbered: false, level: 1, def: None, start: None }))];
        assert_eq!(texts(&d), ["1.", "2.", "1.", "", "1.", "◦"]);
    }

    #[test]
    fn label_position() {
        assert_eq!(label_x(36.0, -18.0), 18.0);
        assert_eq!(label_x(44.0, 0.0), 44.0 - LIST_INDENT + 4.0);
    }
}
