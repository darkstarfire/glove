//! The theme (`theme1.xml`: major and minor fonts, colours) and the styles part (`styles.xml`:
//! `w:docDefaults`, paragraph, character and table styles with `w:basedOn`) of a Word document,
//! as the Editor's style sheet. Word applies, in order: the document defaults, the table
//! style, the numbering, the paragraph style, the character style, then the direct formatting.

use std::collections::HashMap;
use std::rc::Rc;

use super::numbering::Numbering;
use super::props::{para_props, residue, run_props, ParaExtra};
use crate::office::dom::Element;
use crate::preserve::{Format, Residue};
use crate::rich::{CharStyle, ParaStyle, Role};
use crate::styles::{CharProps, ParaProps, StyleDef, StyleKind, StyleSheet};

/// The fonts and colours of the document's theme.
#[derive(Clone, Debug, Default)]
pub struct Theme {
    /// Major (headings) and minor (body) fonts: Latin, East Asian, complex scripts.
    pub major: [Option<String>; 3],
    pub minor: [Option<String>; 3],
    pub colors: HashMap<String, [u8; 4]>,
}

impl Theme {
    pub fn read(root: Option<&Element>) -> Theme {
        let mut t = Theme::default();
        let Some(el) = root.and_then(|r| r.child("a:themeElements")) else { return t };
        if let Some(cs) = el.child("a:clrScheme") {
            for c in cs.elements() {
                let rgb = c.child("a:srgbClr").and_then(|x| x.attr("val")).or_else(|| c.child("a:sysClr").and_then(|x| x.attr("lastClr")));
                if let Some(v) = rgb.and_then(super::props::hex) {
                    t.colors.insert(c.local().to_string(), v);
                }
            }
        }
        if let Some(fs) = el.child("a:fontScheme") {
            let read = |n: &str| -> [Option<String>; 3] {
                let f = fs.child(n);
                let face = |k: &str| f.and_then(|f| f.child(k)).and_then(|x| x.attr("typeface")).filter(|v| !v.is_empty()).map(str::to_string);
                [face("a:latin"), face("a:ea"), face("a:cs")]
            };
            t.major = read("a:majorFont");
            t.minor = read("a:minorFont");
        }
        t
    }

    /// A theme colour by the name WordprocessingML gives it (`accent1`, `text1`, `background2`…).
    pub fn color(&self, name: &str) -> Option<[u8; 4]> {
        let key = match name {
            "text1" | "dark1" => "dk1",
            "text2" | "dark2" => "dk2",
            "background1" | "light1" => "lt1",
            "background2" | "light2" => "lt2",
            "hyperlink" => "hlink",
            "followedHyperlink" => "folHlink",
            other => other,
        };
        self.colors.get(key).copied()
    }

    /// A theme font (`majorHAnsi`, `minorEastAsia`, `majorBidi`…).
    pub fn font(&self, name: &str) -> Option<String> {
        let set = if name.starts_with("major") { &self.major } else { &self.minor };
        let i = if name.ends_with("EastAsia") {
            1
        } else if name.ends_with("Bidi") {
            2
        } else {
            0
        };
        set[i].clone()
    }
}

/// A table style: what it gives the whole table's paragraphs, and the raw style for the rest
/// (its bands, borders and shading are written back as they came).
#[derive(Clone, Debug, Default)]
pub struct TableStyle {
    pub chars: CharProps,
    pub para: ParaProps,
    /// `w:tblPr` of the style (borders, cell margins), with its ancestors'.
    pub tbl_pr: Option<Element>,
    pub tc_pr: Option<Element>,
    /// Conditional formatting (`w:tblStylePr`) by type: `firstRow`, `band1Horz`…
    pub conds: Vec<Cond>,
}

/// One `w:tblStylePr`: what a part of the table (first row, odd bands…) gets.
#[derive(Clone, Debug, Default)]
pub struct Cond {
    pub kind: String,
    pub chars: CharProps,
    pub para: ParaProps,
    pub tc_pr: Option<Element>,
}

/// Which conditional parts a table uses (`w:tblLook`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub first_row: bool,
    pub last_row: bool,
    pub first_col: bool,
    pub last_col: bool,
    pub h_band: bool,
    pub v_band: bool,
}

impl Default for Look {
    /// Word's default when a table says nothing: first row, first column, row bands.
    fn default() -> Self {
        Look { first_row: true, last_row: false, first_col: true, last_col: false, h_band: true, v_band: false }
    }
}

impl Look {
    pub fn read(el: &Element) -> Look {
        let mut l = Look::default();
        if let Some(v) = el.attr("w:val").and_then(|v| u32::from_str_radix(v, 16).ok()) {
            l = Look { first_row: v & 0x20 != 0, last_row: v & 0x40 != 0, first_col: v & 0x80 != 0, last_col: v & 0x100 != 0, h_band: v & 0x200 == 0, v_band: v & 0x400 == 0 };
        }
        let flag = |n: &str| el.attr(n).map(|v| v == "1" || v == "true");
        if let Some(b) = flag("w:firstRow") {
            l.first_row = b;
        }
        if let Some(b) = flag("w:lastRow") {
            l.last_row = b;
        }
        if let Some(b) = flag("w:firstColumn") {
            l.first_col = b;
        }
        if let Some(b) = flag("w:lastColumn") {
            l.last_col = b;
        }
        if let Some(b) = flag("w:noHBand") {
            l.h_band = !b;
        }
        if let Some(b) = flag("w:noVBand") {
            l.v_band = !b;
        }
        l
    }
}

impl TableStyle {
    /// What the style gives the cell at (`row`, `col`) of a table of `rows` × `cols`: the
    /// whole table's, then the bands', the first and last columns', the first and last rows'.
    pub fn cell(&self, look: Look, row: usize, col: usize, rows: usize, cols: usize) -> (CharProps, ParaProps, Option<Element>) {
        let (mut c, mut p, mut tc) = (self.chars.clone(), self.para.clone(), self.tc_pr.clone());
        let first_row = look.first_row && row == 0;
        let last_row = look.last_row && row + 1 == rows && rows > 1;
        let first_col = look.first_col && col == 0;
        let last_col = look.last_col && col + 1 == cols && cols > 1;
        let mut kinds: Vec<&str> = Vec::new();
        let data_row = row - usize::from(look.first_row).min(row);
        let data_col = col - usize::from(look.first_col).min(col);
        if look.v_band && !first_col && !last_col {
            kinds.push(if data_col % 2 == 0 { "band1Vert" } else { "band2Vert" });
        }
        if look.h_band && !first_row && !last_row {
            kinds.push(if data_row % 2 == 0 { "band1Horz" } else { "band2Horz" });
        }
        if first_col {
            kinds.push("firstCol");
        }
        if last_col {
            kinds.push("lastCol");
        }
        if first_row {
            kinds.push("firstRow");
        }
        if last_row {
            kinds.push("lastRow");
        }
        let corner = match (first_row, last_row, first_col, last_col) {
            (true, _, true, _) => Some("nwCell"),
            (true, _, _, true) => Some("neCell"),
            (_, true, true, _) => Some("swCell"),
            (_, true, _, true) => Some("seCell"),
            _ => None,
        };
        kinds.extend(corner);
        for k in kinds {
            if let Some(x) = self.conds.iter().find(|x| x.kind == k) {
                merge_chars(&mut c, &x.chars);
                merge_para(&mut p, &x.para);
                tc = merge_el(tc.as_ref(), x.tc_pr.as_ref());
            }
        }
        (c, p, tc)
    }
}

pub struct Styles {
    pub theme: Theme,
    pub sheet: StyleSheet,
    pub numbering: Numbering,
    /// The default paragraph and character styles (`w:default="1"`).
    pub default_para: Option<String>,
    pub default_char: Option<String>,
    pub default_table: Option<String>,
    /// A paragraph style's numbering (`w:numPr` in its `w:pPr`), with its ancestors'.
    pub style_num: HashMap<String, ParaExtra>,
    pub tables: HashMap<String, TableStyle>,
}

/// The role a Word style plays in the Editor's Style menu, by its name.
fn role_of(name: &str) -> Option<Role> {
    Some(match name.to_ascii_lowercase().as_str() {
        "heading 1" => Role::Chapter,
        "heading 2" => Role::Section,
        "heading 3" => Role::Subsection,
        "title" => Role::Title,
        "quote" => Role::Quote,
        "body text" => Role::Body,
        "toc 1" => Role::Toc,
        _ => return None,
    })
}

impl Styles {
    pub fn read(root: Option<&Element>, theme: Theme) -> Styles {
        let mut s = Styles {
            theme,
            sheet: StyleSheet { styles: Vec::new(), default_chars: CharProps::default(), default_para: ParaProps::default(), defaults: Default::default() },
            numbering: Numbering::default(),
            default_para: None,
            default_char: None,
            default_table: None,
            style_num: HashMap::new(),
            tables: HashMap::new(),
        };
        // Word's own defaults when the file says nothing: Times New Roman 10 pt, no spacing.
        s.sheet.default_chars.family = Some("Times New Roman".into());
        s.sheet.default_chars.size = Some(10.0);
        let Some(root) = root else { return s };
        if let Some(dd) = root.child("w:docDefaults") {
            if let Some(rpr) = dd.child("w:rPrDefault").and_then(|e| e.child("w:rPr")) {
                let (c, _) = run_props(rpr, &s.theme);
                merge_chars(&mut s.sheet.default_chars, &c);
                // Word kerns only from the size `w:kern` gives.
                s.sheet.defaults.kerning = Some(rpr.child("w:kern").and_then(|k| k.attr("w:val")).and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v > 0));
            }
            if let Some(ppr) = dd.child("w:pPrDefault").and_then(|e| e.child("w:pPr")) {
                let (p, _, _) = para_props(ppr, &s.theme);
                s.sheet.default_para = p;
            }
        }
        // Word's widow control is on unless a style turns it off.
        if s.sheet.default_para.widows.is_none() {
            s.sheet.default_para.widows = Some(0);
            s.sheet.default_para.orphans = Some(0);
        }
        let raw: Vec<&Element> = root.children_named("w:style").collect();
        let by_id: HashMap<&str, &Element> = raw.iter().filter_map(|e| e.attr("w:styleId").map(|id| (id, *e))).collect();
        for el in &raw {
            if let Some(id) = el.attr("w:styleId") {
                s.build(id, &by_id, 0);
            }
        }
        s
    }

    fn build(&mut self, id: &str, by_id: &HashMap<&str, &Element>, depth: usize) {
        if self.sheet.get(id).is_some() || self.tables.contains_key(id) || depth > 32 {
            return;
        }
        let Some(el) = by_id.get(id).copied() else { return };
        let kind = el.attr("w:type").unwrap_or("paragraph");
        let based_on = el.child("w:basedOn").and_then(|b| b.attr("w:val")).filter(|b| *b != id && by_id.contains_key(b)).map(str::to_string);
        if let Some(b) = &based_on {
            self.build(b, by_id, depth + 1);
        }
        let is_default = el.attr("w:default").is_some_and(|v| v == "1" || v == "true");
        let name = el.child("w:name").and_then(|n| n.attr("w:val")).unwrap_or(id).to_string();
        let (chars, char_res) = el.child("w:rPr").map(|r| run_props(r, &self.theme)).unwrap_or_default();
        let (para, extra, para_res) = el.child("w:pPr").map(|p| para_props(p, &self.theme)).unwrap_or_default();
        match kind {
            "table" => {
                if is_default {
                    self.default_table = Some(id.to_string());
                }
                let parent = based_on.as_deref().and_then(|b| self.tables.get(b)).cloned();
                let conds = el
                    .children_named("w:tblStylePr")
                    .map(|x| Cond {
                        kind: x.attr("w:type").unwrap_or_default().to_string(),
                        chars: x.child("w:rPr").map(|r| run_props(r, &self.theme).0).unwrap_or_default(),
                        para: x.child("w:pPr").map(|r| para_props(r, &self.theme).0).unwrap_or_default(),
                        tc_pr: x.child("w:tcPr").cloned(),
                    })
                    .collect();
                let mut t = TableStyle { chars, para, tbl_pr: el.child("w:tblPr").cloned(), tc_pr: el.child("w:tcPr").cloned(), conds };
                if let Some(p) = parent {
                    let mut c = p.chars.clone();
                    merge_chars(&mut c, &t.chars);
                    t.chars = c;
                    let mut pp = p.para.clone();
                    merge_para(&mut pp, &t.para);
                    t.para = pp;
                    t.tbl_pr = merge_el(p.tbl_pr.as_ref(), t.tbl_pr.as_ref());
                    t.tc_pr = merge_el(p.tc_pr.as_ref(), t.tc_pr.as_ref());
                    for pc in p.conds {
                        match t.conds.iter_mut().find(|c| c.kind == pc.kind) {
                            Some(c) => {
                                let mut ch = pc.chars.clone();
                                merge_chars(&mut ch, &c.chars);
                                c.chars = ch;
                                let mut pp = pc.para.clone();
                                merge_para(&mut pp, &c.para);
                                c.para = pp;
                                c.tc_pr = merge_el(pc.tc_pr.as_ref(), c.tc_pr.as_ref());
                            }
                            None => t.conds.push(pc),
                        }
                    }
                }
                self.tables.insert(id.to_string(), t);
                return;
            }
            // A numbering style: its instance, for abstract definitions that link to it.
            "numbering" => {
                if extra.num.is_some() {
                    self.style_num.insert(id.to_string(), extra);
                }
                return;
            }
            _ => {}
        }
        let kind = if kind == "character" { StyleKind::Character } else { StyleKind::Paragraph };
        if is_default {
            match kind {
                StyleKind::Character => self.default_char = Some(id.to_string()),
                _ => self.default_para = Some(id.to_string()),
            }
        }
        let mut d = StyleDef::new(id, &name, kind);
        d.based_on = based_on.filter(|b| self.sheet.get(b).is_some_and(|p| p.kind == kind));
        d.next = el.child("w:next").and_then(|n| n.attr("w:val")).map(str::to_string);
        d.chars = chars;
        d.para = para;
        if kind == StyleKind::Paragraph {
            d.role = role_of(&name);
            // Heading levels: the style's own outline level, or its ancestors'.
            d.outline = extra.outline.map(|l| l + 1).or_else(|| d.based_on.as_deref().and_then(|b| self.sheet.get(b)).and_then(|p| p.outline));
            let mut num = d.based_on.as_deref().and_then(|b| self.style_num.get(b)).cloned().unwrap_or_default();
            if let Some(n) = extra.num {
                num.num = Some(n);
            }
            if num.num.is_some() {
                self.style_num.insert(id.to_string(), num);
            }
        }
        // The unknown properties and the style element's other children (w:qFormat,
        // w:uiPriority, w:rsid…), raw, by where they go: ("w:rPr" | "w:pPr" | "w:style", xml).
        let mut res = Residue { format: Some(Format::Docx), ..Residue::default() };
        let other = residue(el, &["w:name", "w:basedOn", "w:next", "w:rPr", "w:pPr"]);
        for (at, r) in [("w:rPr", &char_res), ("w:pPr", &para_res), ("w:style", &other)] {
            if let Some(r) = r {
                res.attrs.extend(r.elements.iter().map(|x| (at.to_string(), x.clone())));
                // The known properties as the file wrote them, by where they go ("w:rPr/w:b").
                res.orig.extend(r.orig.iter().map(|(n, x)| (format!("{at}/{n}"), x.clone())));
            }
        }
        // The style's list (read into `style_num`), raw: a style written again keeps it.
        if let Some(n) = el.child("w:pPr").and_then(|p| p.child("w:numPr")) {
            res.attrs.push(("w:pPr".into(), n.to_xml()));
        }
        if !res.is_empty() || !res.orig.is_empty() {
            d.residue = Some(Rc::new(res));
        }
        self.sheet.put(d);
    }

    /// The paragraph style a paragraph with `id` (or none) has: the default one when it names
    /// none or one that does not exist.
    pub fn para_id<'s>(&'s self, id: Option<&'s str>) -> Option<&'s str> {
        id.filter(|i| self.sheet.get(i).is_some_and(|s| s.kind == StyleKind::Paragraph)).or(self.default_para.as_deref())
    }

    /// The character and paragraph values a paragraph style gives, over what the table style
    /// gives its cell.
    pub fn para_style(&self, id: Option<&str>, table: Option<&(CharProps, ParaProps)>) -> (CharStyle, ParaStyle) {
        let id = self.para_id(id);
        let (mut cs, mut ps) = self.sheet.resolve(None, None);
        if let Some((c, p)) = table {
            c.apply(&mut cs);
            p.apply(&mut ps);
        }
        if let Some(id) = id {
            for s in self.sheet.chain(id) {
                s.chars.apply(&mut cs);
                s.para.apply(&mut ps);
                if let Some(r) = s.role {
                    ps.role = r;
                }
            }
            ps.style = Some(Rc::from(id));
        }
        (cs, ps)
    }

    /// A character style over the paragraph's characters. Bold, italic, capitals and the like
    /// toggle: set in both the paragraph's and the character's style, they cancel out.
    pub fn char_style(&self, id: &str, para_id: Option<&str>, base: &CharStyle) -> CharStyle {
        let mut cs = base.clone();
        if self.sheet.get(id).is_none_or(|s| s.kind != StyleKind::Character) {
            return cs;
        }
        let mut own = CharProps::default();
        for s in self.sheet.chain(id) {
            merge_chars(&mut own, &s.chars);
        }
        let mut from_para = CharProps::default();
        if let Some(p) = self.para_id(para_id) {
            for s in self.sheet.chain(p) {
                merge_chars(&mut from_para, &s.chars);
            }
        }
        let toggle = |o: &mut Option<bool>, p: Option<bool>| {
            if *o == Some(true) && p == Some(true) {
                *o = Some(false);
            }
        };
        toggle(&mut own.bold, from_para.bold);
        toggle(&mut own.italic, from_para.italic);
        toggle(&mut own.caps, from_para.caps);
        toggle(&mut own.small_caps, from_para.small_caps);
        toggle(&mut own.strike, from_para.strike);
        toggle(&mut own.hidden, from_para.hidden);
        own.apply(&mut cs);
        cs.style = Some(Rc::from(id));
        cs
    }

    /// The numbering a paragraph style gives its paragraphs.
    pub fn num_of(&self, id: Option<&str>) -> Option<(u32, Option<u8>)> {
        self.para_id(id).and_then(|i| self.style_num.get(i)).and_then(|x| x.num)
    }
}

pub fn merge_chars(a: &mut CharProps, b: &CharProps) {
    let mut out = a.clone();
    macro_rules! m {
        ($($f:ident),*) => { $( if b.$f.is_some() { out.$f = b.$f.clone(); } )* };
    }
    m!(family, size, bold, italic, underline, strike, color, highlight, script, caps, small_caps, spacing, hidden, lang, scripts);
    *a = out;
}

pub fn merge_para(a: &mut ParaProps, b: &ParaProps) {
    let mut out = a.clone();
    macro_rules! m {
        ($($f:ident),*) => { $( if b.$f.is_some() { out.$f = b.$f.clone(); } )* };
    }
    m!(align, first_indent, left_indent, right_indent, line_spacing, space_before, space_after, tabs, page_break_before, line_rule, keep_next, keep_lines, widows, orphans, contextual, borders, shading);
    *a = out;
}

/// A properties element over its parent's: the child's children replace the parent's of the
/// same name.
pub fn merge_el(parent: Option<&Element>, child: Option<&Element>) -> Option<Element> {
    match (parent, child) {
        (None, c) => c.cloned(),
        (Some(p), None) => Some(p.clone()),
        (Some(p), Some(c)) => {
            let mut out = c.clone();
            for pe in p.elements() {
                if c.child(&pe.name).is_none() {
                    out.children.push(crate::office::dom::Node::Element(pe.clone()));
                }
            }
            Some(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::office::dom::parse;

    const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

    #[test]
    fn theme_fonts_and_colours() {
        let xml = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:accent1><a:srgbClr val="4472C4"/></a:accent1></a:clrScheme><a:fontScheme name="Office"><a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#;
        let t = Theme::read(Some(&parse(xml).unwrap().root));
        assert_eq!(t.font("majorHAnsi").as_deref(), Some("Calibri Light"));
        assert_eq!(t.font("minorAscii").as_deref(), Some("Calibri"));
        assert_eq!(t.font("majorEastAsia"), None);
        assert_eq!(t.color("accent1"), Some([0x44, 0x72, 0xC4, 255]));
        assert_eq!(t.color("text1"), Some([0, 0, 0, 255]));
        // Tint and shade.
        let el = parse(&format!(r#"<w:color {W} w:val="4472C4" w:themeColor="accent1" w:themeShade="BF"/>"#)).unwrap().root;
        let c = super::super::props::color_of(&el, &t, "w:val").unwrap();
        assert_eq!(c, [0x33, 0x55, 0x93, 255]);
    }

    #[test]
    fn chains_defaults_and_toggles() {
        let xml = format!(
            r#"<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
            <w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>
            <w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style>
            <w:style w:type="paragraph" w:styleId="Sub"><w:name w:val="Sub"/><w:basedOn w:val="Heading1"/><w:rPr><w:i/></w:rPr></w:style>
            <w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>
            <w:style w:type="paragraph" w:styleId="List"><w:name w:val="List Paragraph"/><w:pPr><w:numPr><w:numId w:val="4"/></w:numPr></w:pPr></w:style>
            </w:styles>"#
        );
        let mut theme = Theme::default();
        theme.minor[0] = Some("Calibri".into());
        let s = Styles::read(Some(&parse(&xml).unwrap().root), theme);
        let (cs, ps) = s.para_style(None, None);
        assert_eq!((cs.family.as_str(), cs.size), ("Calibri", 11.0));
        assert_eq!(ps.space_after, 8.0);
        assert!((ps.line_spacing - 259.0 / 240.0).abs() < 1e-4);
        assert_eq!(ps.style.as_deref(), Some("Normal"));
        let (cs, ps) = s.para_style(Some("Sub"), None);
        assert!(cs.bold && cs.italic && cs.size == 16.0 && ps.keep_next);
        assert_eq!(ps.role, Role::Chapter, "inherits the heading's role");
        assert_eq!(s.sheet.get("Sub").unwrap().outline, Some(1));
        // Strong over a bold heading: bold toggles off.
        let (h, _) = s.para_style(Some("Heading1"), None);
        assert!(!s.char_style("Strong", Some("Heading1"), &h).bold);
        let (n, _) = s.para_style(None, None);
        assert!(s.char_style("Strong", None, &n).bold);
        assert_eq!(s.num_of(Some("List")), Some((4, None)));
        assert_eq!(s.para_id(Some("Missing")), Some("Normal"));
    }
}
