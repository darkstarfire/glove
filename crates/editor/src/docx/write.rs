//! The Editor's document to a Word package, Office Open XML Transitional (openspec/changes/
//! office-documents, tasks 6.1 and 6.2). `word/document.xml` is written again from the
//! paragraphs; what came from a DOCX and did not change goes back as it was: each paragraph and
//! table nobody edited (their markup as read), the styles, numbering, headers, footers, notes,
//! comments, settings, pictures and every other part of the package.
//!
//! Every element is written in the order the schema asks (ECMA-376 Part 1, §17); the
//! comments cite the section of each rule and, where Word reads differently, MS-OI29500.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::props::{para_props, run_props};
use super::body::{SRC_AFTER, SRC_CONT};
use super::styles::{Look, Styles, Theme};
use crate::layout::LINE_BREAK;
use crate::lists::{ListDef, NumFormat, Suffix};
use crate::office::dom::{self, Element};
use crate::office::package::{read_rels, rels_name, resolve, write_rels, ContentTypes, Package, Rel};
use crate::office::xml::{escape_attr, escape_text};
use crate::preserve::{AnnotationKind, Edge, Foreign, ForeignKind, Format};
use crate::rich::{
    Align, AnchorX, AnchorY, Border, BorderStyle, CellProps, CharStyle, Doc, FieldKind, HeaderFooter, Image, LineRule, Para, ParaBorders, ParaStyle, Section, SectionStart, Story,
    Field, TabKind, VAlign, VMerge, Wrap, NOTE_CHAR, RULE_TAB,
};
use crate::styles::{CharProps, ParaProps, StyleDef, StyleKind};

pub const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PIC_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

const CT_DOCUMENT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const CT_TEMPLATE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";
const CT_MACROS: &str = "application/vnd.ms-word.document.macroEnabled.main+xml";
const CT_TEMPLATE_MACROS: &str = "application/vnd.ms-word.template.macroEnabledTemplate.main+xml";
const CT_STYLES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml";
const CT_NUMBERING: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
const CT_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";
const CT_FONTS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml";
const CT_HEADER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
const CT_FOOTER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";
const CT_FOOTNOTES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";
const CT_ENDNOTES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml";
const CT_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";
const CT_CORE: &str = "application/vnd.openxmlformats-package.core-properties+xml";
const CT_APP: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";

// ---------------------------------------------------------------------------------------------
// The order of the children of the properties elements (§17.3.1.26 pPr, §17.3.2.28 rPr,
// §17.6.17 sectPr, §17.4.60 tblPr, §17.4.82 trPr, §17.4.70 tcPr). Elements the list does not
// name (extensions such as `w14:`) go before the trailing change-tracking element.

const PPR_ORDER: &[&str] = &[
    "w:pStyle", "w:keepNext", "w:keepLines", "w:pageBreakBefore", "w:framePr", "w:widowControl", "w:numPr", "w:suppressLineNumbers", "w:pBdr", "w:shd", "w:tabs", "w:suppressAutoHyphens", "w:kinsoku", "w:wordWrap", "w:overflowPunct", "w:topLinePunct", "w:autoSpaceDE", "w:autoSpaceDN", "w:bidi", "w:adjustRightInd", "w:snapToGrid", "w:spacing", "w:ind", "w:contextualSpacing", "w:mirrorIndents", "w:suppressOverlap", "w:jc", "w:textDirection", "w:textAlignment", "w:textboxTightWrap", "w:outlineLvl", "w:divId", "w:cnfStyle", "w:rPr", "w:sectPr", "w:pPrChange",
];
const RPR_ORDER: &[&str] = &[
    "w:ins", "w:del", "w:moveFrom", "w:moveTo", "w:rStyle", "w:rFonts", "w:b", "w:bCs", "w:i", "w:iCs", "w:caps", "w:smallCaps", "w:strike", "w:dstrike", "w:outline", "w:shadow", "w:emboss", "w:imprint", "w:noProof", "w:snapToGrid", "w:vanish", "w:webHidden", "w:color", "w:spacing", "w:w", "w:kern", "w:position", "w:sz", "w:szCs", "w:highlight", "w:u", "w:effect", "w:bdr", "w:shd", "w:fitText", "w:vertAlign", "w:rtl", "w:cs", "w:em", "w:lang", "w:eastAsianLayout", "w:specVanish", "w:oMath", "w:rPrChange",
];
const SECTPR_ORDER: &[&str] = &[
    "w:headerReference", "w:footerReference", "w:footnotePr", "w:endnotePr", "w:type", "w:pgSz", "w:pgMar", "w:paperSrc", "w:pgBorders", "w:lnNumType", "w:pgNumType", "w:cols", "w:formProt", "w:vAlign", "w:noEndnote", "w:titlePg", "w:textDirection", "w:bidi", "w:rtlGutter", "w:docGrid", "w:printerSettings", "w:sectPrChange",
];
const TBLPR_ORDER: &[&str] = &[
    "w:tblStyle", "w:tblpPr", "w:tblOverlap", "w:bidiVisual", "w:tblStyleRowBandSize", "w:tblStyleColBandSize", "w:tblW", "w:jc", "w:tblCellSpacing", "w:tblInd", "w:tblBorders", "w:shd", "w:tblLayout", "w:tblCellMar", "w:tblLook", "w:tblCaption", "w:tblDescription", "w:tblPrChange",
];
const TRPR_ORDER: &[&str] = &["w:cnfStyle", "w:divId", "w:gridBefore", "w:gridAfter", "w:wBefore", "w:wAfter", "w:cantSplit", "w:trHeight", "w:tblHeader", "w:tblCellSpacing", "w:jc", "w:hidden", "w:ins", "w:del", "w:trPrChange"];
const TCPR_ORDER: &[&str] = &["w:cnfStyle", "w:tcW", "w:gridSpan", "w:hMerge", "w:vMerge", "w:tcBorders", "w:shd", "w:noWrap", "w:tcMar", "w:textDirection", "w:tcFitText", "w:vAlign", "w:hideMark", "w:headers", "w:cellIns", "w:cellDel", "w:cellMerge", "w:tcPrChange"];

/// The name of the root element of a fragment (`<w:b w:val="0"/>` → `w:b`).
fn root_name(xml: &str) -> &str {
    let s = xml.trim_start().trim_start_matches('<');
    let end = s.find(|c: char| c.is_whitespace() || c == '/' || c == '>').unwrap_or(s.len());
    &s[..end]
}

/// Children (name, markup) in the schema's order; the same name keeps its order.
fn ordered(mut kids: Vec<(String, String)>, order: &[&str]) -> String {
    let rank = |n: &str| match order.iter().position(|o| *o == n) {
        Some(i) => i * 2,
        None if n.ends_with("Change") => order.len() * 2,
        // Unknown (an extension): after the known ones, before the change.
        None => order.len() * 2 - 3,
    };
    kids.sort_by_key(|(n, _)| rank(n));
    let mut s = String::new();
    for (_, x) in kids {
        s.push_str(&x);
    }
    s
}

fn attr(s: &mut String, k: &str, v: &str) {
    s.push(' ');
    s.push_str(k);
    s.push_str("=\"");
    escape_attr(v, s);
    s.push('"');
}

fn tw(pt: f32) -> i64 {
    (pt * 20.0).round() as i64
}

fn emu(pt: f32) -> i64 {
    (pt * 12700.0).round() as i64
}

/// A colour as VML writes it (`#rrggbb`).
fn vml_hex(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn hex(c: [u8; 4]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn on_off(name: &str, v: bool) -> (String, String) {
    (name.to_string(), if v { format!("<{name}/>") } else { format!("<{name} w:val=\"0\"/>") })
}

/// The name of a highlight colour, if the colour is one (§17.18.40).
fn highlight_name(c: [u8; 4]) -> Option<&'static str> {
    for n in ["yellow", "green", "cyan", "magenta", "blue", "red", "darkBlue", "darkCyan", "darkGreen", "darkMagenta", "darkRed", "darkYellow", "darkGray", "lightGray", "black", "white"] {
        if super::props::highlight(n) == Some(Some(c)) {
            return Some(n);
        }
    }
    None
}

/// An ODF residue says there is a page break (`fo:break-before`, `fo:break-after`).
fn odf_break(r: Option<&crate::preserve::Residue>, name: &str) -> bool {
    r.filter(|r| r.format == Some(Format::Odt)).is_some_and(|r| r.attrs.iter().any(|(k, v)| k == name && v == "page"))
}

/// In a table that keeps each cell's border (ODF's "separating" model) the lines of two
/// neighbours show side by side; Word draws one. An inner edge whose neighbour also has a line
/// gets their two widths, so it looks as thick in Word.
fn double_inner(cp: &mut crate::rich::CellProps, props: &crate::rich::TableProps, c: crate::rich::Cell) {
    // The cell that starts at or before `col` in `row`.
    let at = |row: i32, col: i32| -> Option<&crate::rich::CellProps> {
        if row < 0 || col < 0 {
            return None;
        }
        (0..=col).rev().find_map(|k| props.cell(row as u16, k as u16))
    };
    let (r, col, span) = (c.row as i32, c.col as i32, c.span.max(1) as i32);
    // (side here, the neighbour, its side): top 0, right 1, bottom 2, left 3.
    let sides = [(0, at(r - 1, col), 2), (1, props.cell(c.row, (col + span) as u16), 3), (2, at(r + 1, col), 0), (3, at(r, col - 1), 1)];
    for (i, other, j) in sides {
        let Some(o) = other.and_then(|o| o.borders[j].as_ref()) else { continue };
        if let Some(b) = cp.borders[i].as_mut() {
            if b.style == BorderStyle::Single && o.style == BorderStyle::Single && b.width > 0.0 && o.width > 0.0 {
                b.width += o.width;
            }
        }
    }
}

/// A border element (`w:top`…), width in eighths of a point (§17.3.4).
fn border_xml(name: &str, b: &Border, space: Option<f32>) -> String {
    let val = match b.style {
        BorderStyle::None => return format!("<{name} w:val=\"nil\"/>"),
        BorderStyle::Single => "single",
        BorderStyle::Double => "double",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
    };
    let mut s = format!("<{name}");
    attr(&mut s, "w:val", val);
    attr(&mut s, "w:sz", &((b.width * 8.0).round().max(2.0) as i64).to_string());
    attr(&mut s, "w:space", &(space.unwrap_or(0.0).round() as i64).to_string());
    attr(&mut s, "w:color", &if b.color[3] == 0 { "auto".to_string() } else { hex(b.color) });
    s.push_str("/>");
    s
}

/// Character properties as `w:rPr` children (§17.3.2).
fn char_kids(c: &CharProps) -> Vec<(String, String)> {
    let mut k = Vec::new();
    let scripts = c.scripts.as_ref().and_then(|s| s.as_deref());
    if c.family.is_some() || scripts.is_some_and(|s| s.east_asian.is_some() || s.complex.is_some()) {
        let mut s = String::from("<w:rFonts");
        if let Some(f) = &c.family {
            attr(&mut s, "w:ascii", f);
            attr(&mut s, "w:hAnsi", f);
        }
        if let Some(sc) = scripts {
            if let Some(f) = &sc.east_asian {
                attr(&mut s, "w:eastAsia", f);
            }
            if let Some(f) = &sc.complex {
                attr(&mut s, "w:cs", f);
            }
        }
        s.push_str("/>");
        k.push(("w:rFonts".into(), s));
    }
    if let Some(v) = c.bold {
        k.push(on_off("w:b", v));
    }
    if let Some(v) = c.italic {
        k.push(on_off("w:i", v));
    }
    if let Some(v) = c.caps {
        k.push(on_off("w:caps", v));
    }
    if let Some(v) = c.small_caps {
        k.push(on_off("w:smallCaps", v));
    }
    if let Some(v) = c.strike {
        k.push(on_off("w:strike", v));
    }
    if let Some(v) = c.hidden {
        k.push(on_off("w:vanish", v));
    }
    if let Some(v) = c.color {
        k.push(("w:color".into(), format!("<w:color w:val=\"{}\"/>", hex(v))));
    }
    if let Some(v) = c.spacing {
        k.push(("w:spacing".into(), format!("<w:spacing w:val=\"{}\"/>", tw(v))));
    }
    if let Some(v) = c.size {
        k.push(("w:sz".into(), format!("<w:sz w:val=\"{}\"/>", (v * 2.0).round() as i64)));
    }
    match c.highlight {
        Some(None) => k.push(("w:highlight".into(), "<w:highlight w:val=\"none\"/>".into())),
        Some(Some(col)) => match highlight_name(col) {
            Some(n) => k.push(("w:highlight".into(), format!("<w:highlight w:val=\"{n}\"/>"))),
            // Any other colour: character shading, which Word and LibreOffice draw the same.
            None => k.push(("w:shd".into(), format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", hex(col)))),
        },
        None => {}
    }
    if let Some(v) = c.underline {
        k.push(("w:u".into(), format!("<w:u w:val=\"{}\"/>", if v { "single" } else { "none" })));
    }
    if let Some(v) = c.script {
        let v = match v.signum() {
            1 => "superscript",
            -1 => "subscript",
            _ => "baseline",
        };
        k.push(("w:vertAlign".into(), format!("<w:vertAlign w:val=\"{v}\"/>")));
    }
    let lang = c.lang.as_ref().and_then(|l| l.as_deref());
    let (lea, lcs) = (scripts.and_then(|s| s.lang_east_asian.as_deref()), scripts.and_then(|s| s.lang_complex.as_deref()));
    if lang.is_some() || lea.is_some() || lcs.is_some() {
        let mut s = String::from("<w:lang");
        if let Some(l) = lang {
            attr(&mut s, "w:val", l);
        }
        if let Some(l) = lea {
            attr(&mut s, "w:eastAsia", l);
        }
        if let Some(l) = lcs {
            attr(&mut s, "w:bidi", l);
        }
        s.push_str("/>");
        k.push(("w:lang".into(), s));
    }
    k
}

/// Paragraph properties as `w:pPr` children (§17.3.1): `full` is the paragraph's, `base` what
/// its style gives (for the tab stops to clear).
/// `shift`: the tab stops were measured from the paragraph's indent (an ODT's), Word measures
/// them from the margin.
fn para_kids(p: &ParaProps, full: &ParaStyle, base: &ParaStyle, shift: bool) -> Vec<(String, String)> {
    let mut k = Vec::new();
    if let Some(v) = p.keep_next {
        k.push(on_off("w:keepNext", v));
    }
    if let Some(v) = p.keep_lines {
        k.push(on_off("w:keepLines", v));
    }
    if let Some(v) = p.page_break_before {
        k.push(on_off("w:pageBreakBefore", v));
    }
    if p.widows.is_some() || p.orphans.is_some() {
        k.push(on_off("w:widowControl", full.widows > 0 || full.orphans > 0));
    }
    if let Some(b) = &p.borders {
        let mut s = String::from("<w:pBdr>");
        if let Some(b) = b {
            let ParaBorders { sides, padding, between } = &**b;
            for (i, n) in [(0, "w:top"), (3, "w:left"), (2, "w:bottom"), (1, "w:right")] {
                if let Some(x) = &sides[i] {
                    s.push_str(&border_xml(n, x, Some(padding[i])));
                }
            }
            if let Some(x) = between {
                s.push_str(&border_xml("w:between", x, None));
            }
        } else {
            for n in ["w:top", "w:left", "w:bottom", "w:right"] {
                s.push_str(&format!("<{n} w:val=\"nil\"/>"));
            }
        }
        s.push_str("</w:pBdr>");
        k.push(("w:pBdr".into(), s));
    }
    if let Some(sh) = p.shading {
        let fill = sh.map(hex).unwrap_or_else(|| "auto".into());
        k.push(("w:shd".into(), format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>")));
    }
    if let Some(t) = &p.tabs {
        let mut s = String::from("<w:tabs>");
        let mut n = 0;
        let sh = if shift { full.left_indent } else { 0.0 };
        for b in &base.tabs {
            if !t.iter().any(|x| (x - b).abs() < 0.05) {
                s.push_str(&format!("<w:tab w:val=\"clear\" w:pos=\"{}\"/>", tw(*b + sh)));
                n += 1;
            }
        }
        for x in t {
            if *x > 0.0 {
                let look = crate::rich::tab_look(p.tab_looks.as_ref(), *x);
                let val = match look.map(|l| l.kind) {
                    Some(TabKind::Center) => "center",
                    Some(TabKind::Right) => "right",
                    Some(TabKind::Decimal) => "decimal",
                    _ => "left",
                };
                let leader = match look.and_then(|l| l.leader) {
                    Some('.') => " w:leader=\"dot\"",
                    Some('-') => " w:leader=\"hyphen\"",
                    Some('_') => " w:leader=\"underscore\"",
                    Some('·') => " w:leader=\"middleDot\"",
                    _ => "",
                };
                s.push_str(&format!("<w:tab w:val=\"{val}\"{leader} w:pos=\"{}\"/>", tw(*x + sh)));
                n += 1;
            }
        }
        s.push_str("</w:tabs>");
        if n > 0 {
            k.push(("w:tabs".into(), s));
        }
    }
    if p.space_before.is_some() || p.space_after.is_some() || p.line_spacing.is_some() || p.line_rule.is_some() {
        let mut s = String::from("<w:spacing");
        if let Some(v) = p.space_before {
            attr(&mut s, "w:before", &tw(v).to_string());
        }
        if let Some(v) = p.space_after {
            attr(&mut s, "w:after", &tw(v).to_string());
        }
        if p.line_spacing.is_some() || p.line_rule.is_some() {
            match full.line_rule {
                LineRule::Exact(v) => {
                    attr(&mut s, "w:line", &tw(v).to_string());
                    attr(&mut s, "w:lineRule", "exact");
                }
                LineRule::AtLeast(v) => {
                    attr(&mut s, "w:line", &tw(v).to_string());
                    attr(&mut s, "w:lineRule", "atLeast");
                }
                LineRule::Multiple => {
                    attr(&mut s, "w:line", &((full.line_spacing * 240.0).round() as i64).to_string());
                    attr(&mut s, "w:lineRule", "auto");
                }
            }
        }
        s.push_str("/>");
        k.push(("w:spacing".into(), s));
    }
    if p.left_indent.is_some() || p.right_indent.is_some() || p.first_indent.is_some() {
        let mut s = String::from("<w:ind");
        if p.left_indent.is_some() || p.first_indent.is_some() {
            attr(&mut s, "w:left", &tw(full.left_indent).to_string());
        }
        if let Some(v) = p.right_indent {
            attr(&mut s, "w:right", &tw(v).to_string());
        }
        if p.first_indent.is_some() || p.left_indent.is_some() {
            if full.first_indent < 0.0 {
                attr(&mut s, "w:hanging", &tw(-full.first_indent).to_string());
            } else {
                attr(&mut s, "w:firstLine", &tw(full.first_indent).to_string());
            }
        }
        s.push_str("/>");
        k.push(("w:ind".into(), s));
    }
    if let Some(v) = p.contextual {
        k.push(on_off("w:contextualSpacing", v));
    }
    if let Some(a) = p.align {
        let v = match a {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "both",
        };
        k.push(("w:jc".into(), format!("<w:jc w:val=\"{v}\"/>")));
    }
    k
}

macro_rules! clear_set {
    ($from:expr, $to:expr; $($f:ident),*) => { $( if $from.$f.is_some() { $to.$f = None; } )* };
}

/// The known properties as the file wrote them that still hold: they go back in place of the
/// Editor's spelling (theme colours, tab alignments, `w:beforeAutospacing`…), and what they
/// set is no longer written apart (MS-OI29500 2.1.82: Word keeps the attributes it does not
/// change).
struct Spelling {
    theme: Theme,
    chars: HashMap<String, CharProps>,
    paras: HashMap<String, ParaProps>,
}

impl Spelling {
    fn wrap(xml: &str, el: &str) -> Option<Element> {
        dom::parse(&format!(r#"<{el} xmlns:w="{W_NS}" xmlns:r="{R_NS}">{xml}</{el}>"#)).ok().map(|d| d.root)
    }

    fn chars(&mut self, orig: &[(String, String)], cd: &mut CharProps, full: &CharStyle) -> Vec<(String, String)> {
        let mut kept = Vec::new();
        for (name, xml) in orig {
            let po = match self.chars.get(xml) {
                Some(p) => p.clone(),
                None => {
                    let p = Self::wrap(xml, "w:rPr").map(|e| run_props(&e, &self.theme).0).unwrap_or_default();
                    self.chars.insert(xml.clone(), p.clone());
                    p
                }
            };
            let mut t = full.clone();
            po.apply(&mut t);
            if t == *full {
                clear_set!(po, cd; family, size, bold, italic, underline, strike, color, highlight, script, caps, small_caps, spacing, hidden, lang, scripts);
                kept.push((name.clone(), xml.clone()));
            }
        }
        kept
    }

    fn paras(&mut self, orig: &[(String, String)], pd: &mut ParaProps, full: &ParaStyle) -> Vec<(String, String)> {
        let mut kept = Vec::new();
        for (name, xml) in orig {
            let po = match self.paras.get(xml) {
                Some(p) => p.clone(),
                None => {
                    let p = Self::wrap(xml, "w:pPr").map(|e| para_props(&e, &self.theme).0).unwrap_or_default();
                    self.paras.insert(xml.clone(), p.clone());
                    p
                }
            };
            let mut t = full.clone();
            po.apply(&mut t);
            if t == *full {
                clear_set!(po, pd; align, first_indent, left_indent, right_indent, line_spacing, space_before, space_after, tabs, page_break_before, line_rule, keep_next, keep_lines, widows, orphans, contextual, borders, shading);
                kept.push((name.clone(), xml.clone()));
            }
        }
        kept
    }
}

// ---------------------------------------------------------------------------------------------
// The file the document came from.

struct Orig {
    pkg: Package,
    main: String,
    /// The root of `document.xml` (`mc:Ignorable`, `w:background`) and the namespaces the file
    /// declares.
    root: Element,
    ns: Vec<(String, String)>,
    st: Styles,
    /// The document as read, again: what did not change goes back as it was.
    model: Doc,
}

impl Orig {
    fn load(doc: &Doc) -> Option<Orig> {
        let o = doc.origin.as_ref().filter(|o| o.format == Format::Docx)?;
        let pkg = o.package.clone();
        let (main, kind) = super::main_part(&pkg).ok()?;
        // Strict parts use other namespaces: the document is written anew, Transitional.
        if kind.strict {
            return None;
        }
        let parse = |n: &str| pkg.text(n).and_then(|s| dom::parse(s.trim_start_matches('\u{FEFF}')).ok());
        let d = parse(&main)?;
        let mut ns: Vec<(String, String)> = d.ns.into_iter().collect();
        ns.sort();
        let root = d.root;
        let rels = super::rels_of(&pkg, &main);
        let part_of = |kind: &str| rels.iter().find(|r| super::rel_is(r, kind)).map(|r| resolve(&main, &r.target));
        let theme = Theme::read(part_of("theme").and_then(|p| parse(&p)).as_ref().map(|d| &d.root));
        let styles_doc = part_of("styles").and_then(|p| parse(&p));
        let mut st = Styles::read(styles_doc.as_ref().map(|d| &d.root), theme);
        let numbering_doc = part_of("numbering").and_then(|p| parse(&p));
        st.numbering = super::numbering::Numbering::read(numbering_doc.as_ref().map(|d| &d.root), &st);
        let model = super::read_package(pkg.clone()).ok()?;
        Some(Orig { pkg, main, root, ns, st, model })
    }
}

/// The list instances written for the document's list definitions.
#[derive(Default)]
struct Numbers {
    /// List definition → its abstract numbering and the instance in use now.
    abs: HashMap<u32, u32>,
    cur: HashMap<u32, u32>,
    /// New `w:abstractNum` and `w:num` elements.
    new_abs: Vec<String>,
    new_nums: Vec<String>,
    next_abs: u32,
    next_num: u32,
    /// The Editor's own lists (no definition): numbered and bullets.
    editor: [Option<u32>; 2],
    /// The last paragraph was in an Editor numbered list (they start over after any other).
    in_editor_list: bool,
}

pub struct W<'a> {
    doc: &'a Doc,
    orig: Option<&'a Orig>,
    /// The part being written and its relationships (the body's, or a new header's).
    part: String,
    rels: Vec<Rel>,
    /// The body's part and, while another part is written, its relationships.
    main: String,
    main_rels: Vec<Rel>,
    pkg: Package,
    types: ContentTypes,
    spelling: Spelling,
    nums: Numbers,
    /// Notes to add to the notes parts: (endnote, id, markup).
    new_notes: Vec<(bool, i64, String)>,
    next_note: [i64; 2],
    fonts: HashSet<String>,
    /// Namespaces the preserved markup needs on the root.
    ns: Vec<(String, String)>,
    docpr: u32,
    /// Complex fields open at this point (their result is written as text, without links).
    in_field: u32,
    /// The text width of the section being written (tables without a width).
    text_w: f32,
    /// Generated header and footer parts by story.
    hf_parts: HashMap<*const Story, String>,
    /// The markup of the Editor's simple headers and footers, by story.
    simple_xml: HashMap<*const Story, String>,
    keep: Vec<Rc<Story>>,
    /// Runs written first in the next new paragraph (a note's mark).
    lead: Option<String>,
    /// The relationships of the other parts written (headers, notes).
    part_rels: HashMap<String, Vec<Rel>>,
    /// Pictures added to the package, by their data.
    media: HashMap<u64, String>,
    /// Parts written anew: name, root element, content.
    new_parts: Vec<(String, &'static str, String)>,
    /// The ranges (comments, bookmarks, changes) whose two markers are both still in the
    /// document; a marker whose other one was deleted is left out.
    whole_pairs: HashSet<u64>,
    /// Markers already alone in the file as read (their other end sits where the Editor
    /// keeps no marker, between table rows): kept, nobody deleted their pair.
    alone_then: HashSet<String>,
    /// The last paragraph went back as it was read (a part split from it may follow it so).
    prev_verbatim: bool,
    /// The next paragraph is a changed part of this one: this one is written anew too.
    force_new: bool,
    /// What came from another format and was written in Word markup.
    conv: Converted,
    /// The file is older than Word 2013 (`compat_mode` < 15).
    old_indent: bool,
    /// The document came from an ODT whose tables keep each cell's own border (the
    /// "separating" model, LibreOffice's default): two neighbours' lines show side by side.
    separate: bool,
    /// The document came from an ODT whose tab stops are measured from the paragraph's indent
    /// (`TabsRelativeToIndent`, LibreOffice's default).
    tabs_rel: bool,
    /// The next paragraph starts a page: what came before it (an ODT's paragraph or table)
    /// had a page break after it, which Word has no markup for.
    break_next: bool,
}

/// Comments, changes and text boxes from another format, as written (task 7.1).
#[derive(Default)]
struct Converted {
    /// The next `w:id` of a comment, and of a change.
    next_comment: u32,
    next_change: u32,
    /// The comments made (`w:comment`), for the comments part.
    comments: String,
    /// A comment's pair and its id.
    ranges: HashMap<u64, u32>,
    /// The opening `w:ins` of a change still open (an ODF change may span paragraphs: it is
    /// closed at each paragraph's end and opened again in the next).
    open_ins: Option<String>,
    boxes: u32,
    /// A bookmark's pair and its id.
    marks: HashMap<u64, u32>,
}

/// The document as a Word package: `ext` is the extension it is saved with (`docx`, `docm`,
/// `dotx`, `dotm`), which decides the main part's content type and whether macros stay.
pub fn write(doc: &Doc, ext: &str) -> Result<Vec<u8>, String> {
    let orig = Orig::load(doc);
    let mut w = W::new(doc, orig.as_ref());
    let body = w.body();
    w.finish(body, ext)
}

impl<'a> W<'a> {
    fn new(doc: &'a Doc, orig: Option<&'a Orig>) -> W<'a> {
        let (pkg, main, rels, types, theme) = match orig {
            Some(o) => {
                let types = o.pkg.text("[Content_Types].xml").and_then(|x| ContentTypes::read(x).ok()).unwrap_or_default();
                (o.pkg.clone(), o.main.clone(), super::rels_of(&o.pkg, &o.main), types, o.st.theme.clone())
            }
            None => (Package::default(), "word/document.xml".to_string(), Vec::new(), ContentTypes::default(), Theme::default()),
        };
        let mut nums = Numbers { next_abs: 1, next_num: 1, ..Numbers::default() };
        if let Some(o) = orig {
            // The file's ids stay; new ones come after the highest.
            if let Some(p) = rels.iter().find(|r| super::rel_is(r, "numbering")).map(|r| resolve(&main, &r.target)) {
                if let Some(d) = o.pkg.text(&p).and_then(|x| dom::parse(x).ok()) {
                    for a in d.root.children_named("w:abstractNum") {
                        if let Some(n) = a.attr("w:abstractNumId").and_then(|v| v.parse::<u32>().ok()) {
                            nums.next_abs = nums.next_abs.max(n + 1);
                        }
                    }
                    for a in d.root.children_named("w:num") {
                        if let Some(n) = a.attr("w:numId").and_then(|v| v.parse::<u32>().ok()) {
                            nums.next_num = nums.next_num.max(n + 1);
                        }
                    }
                }
            }
            for def in &doc.lists {
                let same = o.model.lists.iter().any(|d| d == def);
                if let (true, Some((a, n))) = (same, def.source.as_deref().and_then(|s| s.split_once('/'))) {
                    if let (Ok(a), Ok(n)) = (a.parse::<u32>(), n.parse::<u32>()) {
                        nums.abs.insert(def.id, a);
                        nums.cur.insert(def.id, n);
                    }
                }
            }
        }
        let mut next_note = [1i64, 1];
        if let Some(o) = orig {
            for (i, kind) in ["footnotes", "endnotes"].iter().enumerate() {
                if let Some(p) = rels.iter().find(|r| super::rel_is(r, kind)).map(|r| resolve(&main, &r.target)) {
                    if let Some(d) = o.pkg.text(&p).and_then(|x| dom::parse(x).ok()) {
                        for n in d.root.elements() {
                            if let Some(id) = n.attr("w:id").and_then(|v| v.parse::<i64>().ok()) {
                                next_note[i] = next_note[i].max(id + 1);
                            }
                        }
                    }
                }
            }
        }
        // Comment ids after the file's.
        let mut next_comment = 0;
        if let Some(o) = orig {
            if let Some(p) = rels.iter().find(|r| super::rel_is(r, "comments")).map(|r| resolve(&main, &r.target)) {
                if let Some(d) = o.pkg.text(&p).and_then(|x| dom::parse(x).ok()) {
                    for c in d.root.elements() {
                        if let Some(id) = c.attr("w:id").and_then(|v| v.parse::<u32>().ok()) {
                            next_comment = next_comment.max(id + 1);
                        }
                    }
                }
            }
        }
        W {
            old_indent: orig.is_some_and(|o| super::compat_mode(&o.pkg, &o.main) < 15),
            break_next: false,
            tabs_rel: doc.origin.as_deref().is_some_and(|o| {
                o.format == Format::Odt && !o.package.text("settings.xml").is_some_and(|x| x.contains("\"TabsRelativeToIndent\" config:type=\"boolean\">false"))
            }),
            separate: doc.origin.as_deref().is_some_and(|o| {
                o.format == Format::Odt && !o.package.text("styles.xml").is_some_and(|x| x.contains("table:border-model=\"collapsing\""))
            }),
            conv: Converted { next_comment, next_change: 900_000, ..Converted::default() },
            doc,
            orig,
            part: main.clone(),
            main,
            main_rels: Vec::new(),
            rels,
            pkg,
            types,
            spelling: Spelling { theme, chars: HashMap::new(), paras: HashMap::new() },
            nums,
            new_notes: Vec::new(),
            next_note,
            fonts: HashSet::new(),
            ns: Vec::new(),
            docpr: 9000,
            in_field: 0,
            text_w: doc.page.width - doc.page.margin_left - doc.page.margin_right,
            hf_parts: HashMap::new(),
            simple_xml: HashMap::new(),
            keep: Vec::new(),
            lead: None,
            part_rels: HashMap::new(),
            media: HashMap::new(),
            new_parts: Vec::new(),
            whole_pairs: whole_pairs(doc),
            alone_then: orig.map(|o| alone_markers(&o.model)).unwrap_or_default(),
            prev_verbatim: false,
            force_new: false,
        }
    }

    fn need_ns(&mut self, f: &Foreign) {
        for (p, u) in &f.namespaces {
            if !self.ns.iter().any(|(q, _)| q == p) {
                self.ns.push((p.clone(), u.clone()));
            }
        }
    }

    /// A relationship from the part being written, reused when one with the same target exists.
    fn rel(&mut self, kind: &str, target: &str, external: bool) -> String {
        let full = format!("{REL}/{kind}");
        if let Some(r) = self.rels.iter().find(|r| r.kind == full && r.target == target && r.external == external) {
            return r.id.clone();
        }
        let id = crate::office::package::free_rel_id(&self.rels);
        self.rels.push(Rel { id: id.clone(), kind: full, target: target.to_string(), external });
        id
    }

    /// A marker of a range whose other marker is gone.
    fn orphan(&self, f: &Foreign) -> bool {
        f.pair.is_some_and(|(id, _)| !self.whole_pairs.contains(&id)) && !self.alone_then.contains(&f.xml)
    }

    /// A paragraph written back as it was read: same version, same markup (and no marker of
    /// a range whose other end was deleted).
    fn unchanged(&self, p: &Para) -> Option<&'a str> {
        self.orig?;
        if p.runs.iter().any(|r| r.style.foreign.as_deref().is_some_and(|f| self.orphan(f))) {
            return None;
        }
        let r = p.style.residue.as_deref()?;
        let src = r.src.as_ref()?;
        // SAFETY of the lifetime: the residue lives in the document, borrowed for 'a.
        (src.0 == p.ver).then(|| {
            let s: &str = &src.1;
            unsafe { std::mem::transmute::<&str, &'a str>(s) }
        })
    }

    /// Paragraphs as they were read: as many as the file's, each one unchanged. (Equality
    /// would not do: preserved elements and pictures get new ids at each reading.)
    fn same_paras(&self, now: &[Para], then: &[Para]) -> bool {
        let same = |a: &Para, b: &Para| match (&a.style.foreign, &b.style.foreign) {
            // A block kept as it was (a table in a cell): the same markup.
            (Some(x), Some(y)) => x.xml == y.xml && a.style.cell == b.style.cell,
            // The empty place of a cell merged with the one above, made when read.
            (None, None) if a.style.cell.is_some_and(|c| c.vmerge == VMerge::Continue) && Self::src_of(a).is_none() => a.text.is_empty() && b.text.is_empty() && a.style.cell == b.style.cell,
            (None, None) => self.unchanged(a).is_some() && a.text == b.text,
            _ => false,
        };
        now.len() == then.len() && now.iter().zip(then).all(|(a, b)| same(a, b))
    }

    /// The markup a paragraph had when read (whatever happened to it since).
    fn src_of(p: &Para) -> Option<&str> {
        p.style.residue.as_deref()?.src.as_deref().map(|s| s.1.as_str())
    }

    /// The next paragraph is the rest of this one (split at a page break) and changed.
    fn next_part_changed(&self, next: Option<&Para>) -> bool {
        next.is_some_and(|n| Self::src_of(n).is_some_and(|s| s.starts_with(SRC_CONT)) && self.unchanged(n).is_none())
    }

    /// The markup to write for a paragraph that goes back as it was read, if it does.
    fn verbatim(&self, p: &Para) -> Option<&'a str> {
        let src = self.unchanged(p)?;
        if let Some(rest) = src.strip_prefix(SRC_CONT).or_else(|| src.strip_prefix(SRC_AFTER)) {
            return self.prev_verbatim.then_some(rest);
        }
        (!self.force_new).then_some(src)
    }

    /// The same section as read (its headers and footers unchanged too).
    fn same_section(&self, a: &Section, b: &Section) -> bool {
        let story = |x: &Option<Rc<Story>>, y: &Option<Rc<Story>>| match (x, y) {
            (None, None) => true,
            (Some(x), Some(y)) => x.part == y.part && self.same_paras(&x.paras, &y.paras),
            _ => false,
        };
        let hf = |x: &crate::rich::HfStories, y: &crate::rich::HfStories| story(&x.default, &y.default) && story(&x.first, &y.first) && story(&x.even, &y.even);
        a.page == b.page
            && a.columns == b.columns
            && a.start == b.start
            && a.title_page == b.title_page
            && a.header_dist == b.header_dist
            && a.footer_dist == b.footer_dist
            && a.residue == b.residue
            && hf(&a.header, &b.header)
            && hf(&a.footer, &b.footer)
    }

    // -----------------------------------------------------------------------------------------
    // Styles the paragraphs are written against.

    /// The style id a paragraph names (its own, or its role's standard one), and whether it
    /// must be written (the default paragraph style is not).
    fn para_style_id(&self, ps: &ParaStyle) -> Option<String> {
        let sheet = &self.doc.styles;
        let id = ps.style_id();
        let default = self.orig.and_then(|o| o.st.default_para.clone()).unwrap_or_else(|| crate::styles::NORMAL.to_string());
        (sheet.get(id).is_some() && id != default).then(|| id.to_string())
    }

    /// What the paragraph's style gives it (§17.7.2: document defaults, table style, the
    /// numbering, the paragraph style); `cell` is what the table style gives its cell.
    fn para_base(&self, ps: &ParaStyle, cell: Option<&(CharProps, ParaProps)>) -> (CharStyle, ParaStyle) {
        let sheet = &self.doc.styles;
        let (mut cs, mut bp) = sheet.resolve(None, None);
        if let Some((c, p)) = cell {
            c.apply(&mut cs);
            p.apply(&mut bp);
        }
        let id = ps.style_id();
        if sheet.get(id).is_some() {
            for s in sheet.chain(id) {
                s.chars.apply(&mut cs);
                s.para.apply(&mut bp);
            }
        }
        if let Some(l) = ps.list {
            let style_ind = self.style_list(ps).is_some() && sheet.chain(id).iter().any(|s| s.para.left_indent.is_some());
            if !style_ind {
                let lv = self.level_def(l.def, l.numbered, l.level);
                bp.left_indent = lv.indent;
                bp.first_indent = -lv.hanging;
            }
        }
        (cs, bp)
    }

    fn level_def(&self, def: Option<u32>, numbered: bool, level: u8) -> crate::lists::LevelDef {
        match def.and_then(|d| self.doc.lists.iter().find(|x| x.id == d)) {
            Some(d) => d.level(level).clone(),
            None if numbered => crate::lists::LevelDef::numbered(level),
            None => crate::lists::LevelDef::bullet(level),
        }
    }

    /// The list (definition, level) a paragraph's style gives it in the file it came from.
    fn style_list(&self, ps: &ParaStyle) -> Option<(u32, u8)> {
        let o = self.orig?;
        let (num, lvl) = o.st.num_of(Some(ps.style_id()))?;
        let (def, _) = o.st.numbering.of(num)?;
        Some((def, lvl.unwrap_or(0)))
    }

    /// The character values a run's character style gives over the paragraph's.
    fn char_base(&self, id: &str, para: &ParaStyle, base: &CharStyle) -> CharStyle {
        if let Some(o) = self.orig {
            if o.st.sheet.get(id).is_some() {
                return o.st.char_style(id, Some(para.style_id()), base);
            }
        }
        let mut cs = base.clone();
        for s in self.doc.styles.chain(id) {
            s.chars.apply(&mut cs);
        }
        cs
    }

    // -----------------------------------------------------------------------------------------
    // Numbering.

    /// The abstract numbering of a list definition (a new one for a new or changed list).
    fn abs_of(&mut self, def: Option<u32>, numbered: bool) -> u32 {
        if let Some(d) = def {
            if let Some(&a) = self.nums.abs.get(&d) {
                return a;
            }
        } else if let Some(a) = self.nums.editor[usize::from(!numbered)] {
            return a;
        }
        let ld = match def.and_then(|d| self.doc.lists.iter().find(|x| x.id == d)) {
            Some(d) => d.clone(),
            None if numbered => ListDef::numbered(0),
            None => ListDef::bullets(0),
        };
        let a = self.nums.next_abs;
        self.nums.next_abs += 1;
        self.nums.new_abs.push(abstract_xml(a, &ld));
        for l in &ld.levels {
            if let Some(f) = &l.font {
                self.fonts.insert(f.clone());
            }
        }
        match def {
            Some(d) => {
                self.nums.abs.insert(d, a);
            }
            None => self.nums.editor[usize::from(!numbered)] = Some(a),
        }
        a
    }

    /// A new instance of an abstract numbering, starting a level over at `start`.
    fn new_num(&mut self, abs: u32, start: Option<(u8, u32)>) -> u32 {
        let n = self.nums.next_num;
        self.nums.next_num += 1;
        let mut s = format!("<w:num w:numId=\"{n}\"><w:abstractNumId w:val=\"{abs}\"/>");
        if let Some((lvl, v)) = start {
            s.push_str(&format!("<w:lvlOverride w:ilvl=\"{lvl}\"><w:startOverride w:val=\"{v}\"/></w:lvlOverride>"));
        }
        s.push_str("</w:num>");
        self.nums.new_nums.push(s);
        n
    }

    /// The `w:numId` of a list paragraph written anew.
    fn num_for(&mut self, l: crate::rich::List) -> u32 {
        let abs = self.abs_of(l.def, l.numbered);
        let key = l.def.unwrap_or(if l.numbered { u32::MAX } else { u32::MAX - 1 });
        let restart = match (l.def, l.start) {
            (_, Some(v)) => Some((l.level, v)),
            // The Editor's numbered lists start over after any other paragraph.
            (None, None) if l.numbered && !self.nums.in_editor_list => Some((0, 1)),
            _ => None,
        };
        if restart.is_some() || !self.nums.cur.contains_key(&key) {
            let n = self.new_num(abs, restart);
            self.nums.cur.insert(key, n);
        }
        self.nums.cur[&key]
    }

    // -----------------------------------------------------------------------------------------
    // The body.

    fn body(&mut self) -> String {
        let mut out = String::new();
        let paras = &self.doc.paras;
        self.blocks(&mut out, paras, true);
        let last = Section { page: self.doc.page.clone(), title_page: self.doc.title_page, ..self.doc.section.clone() };
        // The last section as read: its `w:sectPr` as it was.
        let raw = self.orig.and_then(|o| {
            let m = &o.model;
            let then = Section { page: m.page.clone(), title_page: m.title_page, ..m.section.clone() };
            let same = self.same_section(&last, &then) && self.doc.header == m.header && self.doc.footer == m.footer && self.doc.page_num == m.page_num;
            // (None in the file: none again, the page Word and LibreOffice assume.)
            same.then(|| o.root.child("w:body").and_then(|b| b.elements().filter(|e| e.is("w:sectPr")).last()).map(Element::to_xml).unwrap_or_default())
        });
        let sp = match raw {
            Some(x) => x,
            None => self.sect_pr(&last, true),
        };
        out.push_str(&sp);
        out
    }

    fn blocks(&mut self, out: &mut String, paras: &[Para], top: bool) {
        let mut i = 0;
        while i < paras.len() {
            let p = &paras[i];
            if let Some(c) = p.style.cell {
                let mut j = i;
                while j < paras.len() && paras[j].style.cell.is_some_and(|x| x.table == c.table) {
                    j += 1;
                }
                self.table(out, &paras[i..j], c.table);
                self.prev_verbatim = false;
                // A section that ends with a table ends on an empty paragraph after it.
                if let (true, Some(sec)) = (top, &paras[j - 1].style.section_end) {
                    let sp = self.sect_pr(sec, false);
                    out.push_str(&format!("<w:p><w:pPr>{sp}</w:pPr></w:p>"));
                }
                self.nums.in_editor_list = false;
                i = j;
                continue;
            }
            self.force_new = self.next_part_changed(paras.get(i + 1));
            self.paragraph(out, p, None, top);
            i += 1;
        }
    }

    /// A content control around blocks (its markers at the paragraph's ends): the markup
    /// before and after the paragraph.
    fn block_marks(p: &Para) -> (Option<&Foreign>, Option<&Foreign>) {
        let is_block = |f: &Foreign| f.format == Format::Docx && f.kind != ForeignKind::Control && (f.xml.starts_with("<w:sdt") || f.xml.starts_with("</w:sdtContent>"));
        // Among the markers at each end (bookmarks carried in from between paragraphs sit
        // beside it).
        fn ends<'r>(it: impl Iterator<Item = &'r crate::rich::Run>, edge: Edge, is_block: impl Fn(&Foreign) -> bool) -> Option<&'r Foreign> {
            it.filter(|r| r.len > 0).map_while(|r| r.style.foreign.as_deref().filter(|f| f.pair.is_some())).find(|f| is_block(f) && f.pair.is_some_and(|x| x.1 == edge))
        }
        let first = ends(p.runs.iter(), Edge::Start, is_block);
        let last = ends(p.runs.iter().rev(), Edge::End, is_block);
        (first, last)
    }

    fn paragraph(&mut self, out: &mut String, p: &Para, cell: Option<&(CharProps, ParaProps)>, top: bool) {
        let (pre0, post0) = Self::block_marks(p);
        let (pre, post) = (pre0.filter(|f| !self.orphan(f)), post0.filter(|f| !self.orphan(f)));
        if let Some(f) = pre {
            self.need_ns(f);
            out.push_str(&f.xml);
        }
        let list_now = p.style.list.is_some_and(|l| l.def.is_none() && l.numbered);
        if let Some(f) = p.style.foreign.as_deref() {
            if f.format == Format::Docx {
                self.need_ns(f);
                out.push_str(&f.xml);
            } else {
                out.push_str("<w:p>");
                if let Some(t) = &f.shown {
                    out.push_str("<w:r>");
                    text_runs(out, t);
                    out.push_str("</w:r>");
                }
                out.push_str("</w:p>");
            }
            if let (true, Some(sec)) = (top, &p.style.section_end) {
                let sp = self.sect_pr(sec, false);
                out.push_str(&format!("<w:p><w:pPr>{sp}</w:pPr></w:p>"));
            }
        } else if let Some(src) = self.verbatim(p) {
            out.push_str(src);
            self.prev_verbatim = true;
        } else {
            // After a paragraph written as it was, whose page break at the end this one had:
            // no second break.
            let after_break = self.prev_verbatim && p.style.page_break_before && Self::src_of(p).is_some_and(|s| s.starts_with(SRC_AFTER) || s.starts_with(SRC_CONT));
            self.prev_verbatim = false;
            let owned;
            let p = if after_break {
                let mut q = p.clone();
                q.style.page_break_before = false;
                owned = q;
                &owned
            } else {
                p
            };
            self.new_paragraph(out, p, cell, top, pre0.map(|f| f.id), post0.map(|f| f.id));
        }
        if p.style.foreign.is_some() {
            self.prev_verbatim = false;
        }
        self.nums.in_editor_list = list_now;
        if let Some(f) = post {
            out.push_str(&f.xml);
        }
    }

    fn new_paragraph(&mut self, out: &mut String, p: &Para, cell: Option<&(CharProps, ParaProps)>, top: bool, skip_first: Option<u64>, skip_last: Option<u64>) {
        let ps = &p.style;
        let (bc, bp) = self.para_base(ps, cell);
        let mut pd = ParaProps::diff(ps, &bp);
        let rule = ps.tabs.contains(&RULE_TAB);
        if rule {
            pd.tabs = None;
        }
        if std::mem::take(&mut self.break_next) {
            pd.page_break_before = Some(true);
        }
        self.break_next = odf_break(ps.residue.as_deref(), "fo:break-after");
        let res = ps.residue.as_deref().filter(|r| r.format == Some(Format::Docx));
        let mut kids: Vec<(String, String)> = Vec::new();
        if let Some(id) = self.para_style_id(ps) {
            kids.push(("w:pStyle".into(), format!("<w:pStyle w:val=\"{}\"/>", esc(&id))));
        }
        // The numbering: written when it is not what the style gives.
        let from_style = self.style_list(ps);
        match ps.list {
            Some(l) => {
                let same = from_style.is_some_and(|(d, lv)| Some(d) == l.def && lv == l.level) && l.start.is_none() && l.def.is_some_and(|d| self.nums.cur.contains_key(&d));
                if !same {
                    let n = self.num_for(l);
                    kids.push(("w:numPr".into(), format!("<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{n}\"/></w:numPr>", l.level)));
                }
            }
            None if from_style.is_some() => kids.push(("w:numPr".into(), "<w:numPr><w:numId w:val=\"0\"/></w:numPr>".into())),
            None => {}
        }
        if let Some(r) = res {
            kids.extend(self.spelling.paras(&r.orig, &mut pd, ps));
        }
        kids.extend(para_kids(&pd, ps, &bp, self.tabs_rel));
        if rule {
            kids.retain(|(n, _)| n != "w:pBdr");
            kids.push(("w:pBdr".into(), "<w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"auto\"/></w:pBdr>".into()));
        }
        if let Some(r) = res {
            for x in &r.elements {
                kids.push((root_name(x).to_string(), x.clone()));
            }
        }
        if let (true, Some(sec)) = (top, &ps.section_end) {
            kids.push(("w:sectPr".into(), self.sect_pr(sec, false)));
        }
        out.push_str("<w:p>");
        let ppr = ordered(kids, PPR_ORDER);
        if !ppr.is_empty() {
            out.push_str("<w:pPr>");
            out.push_str(&ppr);
            out.push_str("</w:pPr>");
        }
        if let Some(l) = self.lead.take() {
            out.push_str(&l);
        }
        self.runs(out, p, &bc, skip_first, skip_last);
        out.push_str("</w:p>");
    }

    /// The `w:rPr` of a run with the values `st`, in a paragraph whose style gives `bc`.
    fn rpr(&mut self, st: &CharStyle, para: &ParaStyle, bc: &CharStyle, extra: &[(&str, &str)]) -> String {
        let char_id = st.style.as_deref().filter(|id| self.doc.styles.get(id).is_some_and(|s| s.kind == StyleKind::Character));
        let base = match char_id {
            Some(id) => self.char_base(id, para, bc),
            None => bc.clone(),
        };
        let mut cd = CharProps::diff(st, &base);
        let mut kids: Vec<(String, String)> = Vec::new();
        if let Some(id) = char_id {
            kids.push(("w:rStyle".into(), format!("<w:rStyle w:val=\"{}\"/>", esc(id))));
        }
        let res = st.residue.as_deref().filter(|r| r.format == Some(Format::Docx));
        if let Some(r) = res {
            kids.extend(self.spelling.chars(&r.orig, &mut cd, st));
        }
        kids.extend(char_kids(&cd));
        if let Some(r) = res {
            for x in &r.elements {
                kids.push((root_name(x).to_string(), x.clone()));
            }
        }
        for (n, x) in extra {
            if !kids.iter().any(|(k, _)| k == n) {
                kids.push((n.to_string(), x.to_string()));
            }
        }
        self.fonts.insert(st.family.clone());
        let s = ordered(kids, RPR_ORDER);
        if s.is_empty() { s } else { format!("<w:rPr>{s}</w:rPr>") }
    }

    fn runs(&mut self, out: &mut String, p: &Para, bc: &CharStyle, skip_first: Option<u64>, skip_last: Option<u64>) {
        let mut link: Option<Rc<str>> = None;
        let close = |out: &mut String, link: &mut Option<Rc<str>>| {
            if link.take().is_some() {
                out.push_str("</w:hyperlink>");
            }
        };
        if let Some(tag) = self.conv.open_ins.clone() {
            out.push_str(&tag);
        }
        for (a, b, st) in p.spans() {
            // The content control's markers are written outside the paragraph.
            if st.foreign.as_ref().is_some_and(|f| Some(f.id) == skip_first || Some(f.id) == skip_last) {
                continue;
            }
            let text = &p.text[a..b];
            if text.is_empty() {
                continue;
            }
            let object = st.foreign.is_some() || st.image.is_some() || st.note.is_some() || st.field.is_some();
            // Markup around runs (changes, content controls, fields) never goes inside a link.
            let para_level = st.foreign.as_deref().is_some_and(|f| if f.format == Format::Docx { para_level(&f.xml) } else { matches!(f.kind, ForeignKind::Comment | ForeignKind::TrackedChange | ForeignKind::Bookmark) });
            let want = if para_level || self.in_field > 0 { None } else { st.link.clone() };
            if want != link {
                close(out, &mut link);
                if let Some(l) = &want {
                    out.push_str(&self.hyperlink_open(l));
                    link = want;
                }
            }
            if object {
                for _ in text.chars() {
                    self.object(out, st, &p.style, bc);
                }
            } else {
                let rpr = self.rpr(st, &p.style, bc, &[]);
                out.push_str("<w:r>");
                out.push_str(&rpr);
                text_runs(out, text);
                out.push_str("</w:r>");
            }
        }
        close(out, &mut link);
        if self.conv.open_ins.is_some() {
            out.push_str("</w:ins>");
        }
    }

    fn hyperlink_open(&mut self, l: &str) -> String {
        let mut s = String::from("<w:hyperlink");
        if let Some(a) = l.strip_prefix('#') {
            attr(&mut s, "w:anchor", a);
        } else {
            let (url, anchor) = match l.split_once('#') {
                Some((u, a)) if !u.is_empty() && !u.contains("://") || l.matches('#').count() == 1 && !u.is_empty() && !a.contains('/') => (u, Some(a)),
                _ => (l, None),
            };
            let id = self.rel("hyperlink", url, true);
            attr(&mut s, "r:id", &id);
            if let Some(a) = anchor {
                attr(&mut s, "w:anchor", a);
            }
            attr(&mut s, "w:history", "1");
        }
        s.push('>');
        s
    }
}

/// Text in runs: tabs, breaks and hyphens as their elements, the rest in `w:t` (§17.3.3).
fn text_runs(out: &mut String, text: &str) {
    let mut buf = String::new();
    let flush = |out: &mut String, buf: &mut String| {
        if !buf.is_empty() {
            out.push_str("<w:t xml:space=\"preserve\">");
            escape_text(buf, out);
            out.push_str("</w:t>");
            buf.clear();
        }
    };
    for c in text.chars() {
        let el = match c {
            '\t' => "<w:tab/>",
            '\u{AD}' => "<w:softHyphen/>",
            '\u{2011}' => "<w:noBreakHyphen/>",
            '\n' | '\r' => "<w:br/>",
            NOTE_CHAR => continue,
            c if c == LINE_BREAK => "<w:br/>",
            c => {
                buf.push(c);
                continue;
            }
        };
        flush(out, &mut buf);
        out.push_str(el);
    }
    flush(out, &mut buf);
}

fn esc(s: &str) -> String {
    let mut o = String::new();
    escape_attr(s, &mut o);
    o
}

/// Preserved markup that sits among the runs of a paragraph (and not inside one).
fn para_level(xml: &str) -> bool {
    let x = xml.trim_start();
    const P: &[&str] = &[
        "<w:r>", "<w:r ", "<w:bookmark", "<w:commentRange", "<w:moveFromRange", "<w:moveToRange", "<w:ins", "</w:ins", "<w:del ", "<w:del>", "</w:del", "<w:moveFrom", "</w:moveFrom", "<w:moveTo", "</w:moveTo", "<w:sdt", "</w:sdtContent", "<w:fldSimple", "<m:oMath", "<w:permStart", "<w:permEnd", "<w:proofErr", "<w:customXml", "<w:smartTag", "<w:hyperlink", "<w:subDoc", "<w:dir", "<w:bdo",
    ];
    if P.iter().any(|p| x.starts_with(p)) {
        return true;
    }
    // `mc:AlternateContent` with runs in its choice sits among runs; with a drawing, in one.
    if x.starts_with("<mc:AlternateContent") {
        if let Some(i) = x.find("<mc:Choice") {
            let rest = &x[i..];
            if let Some(j) = rest.find('>') {
                let inner = rest[j + 1..].trim_start();
                return inner.starts_with("<w:r>") || inner.starts_with("<w:r ");
            }
        }
    }
    false
}

/// A `w:abstractNum` for a list definition (§17.9.1).
fn abstract_xml(id: u32, d: &ListDef) -> String {
    let mut s = format!("<w:abstractNum w:abstractNumId=\"{id}\">");
    let mut head: Vec<(String, String)> = d.residue.as_deref().filter(|r| r.format != Some(Format::Odt)).map(|r| r.elements.iter().map(|x| (root_name(x).to_string(), x.clone())).collect()).unwrap_or_default();
    if !head.iter().any(|(n, _)| n == "w:multiLevelType") {
        head.push(("w:multiLevelType".into(), "<w:multiLevelType w:val=\"hybridMultilevel\"/>".into()));
    }
    s.push_str(&ordered(head, &["w:nsid", "w:multiLevelType", "w:tmpl", "w:name", "w:styleLink", "w:numStyleLink"]));
    for (i, l) in d.levels.iter().enumerate().take(9) {
        s.push_str(&format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"{}\"/><w:numFmt w:val=\"{}\"/>", l.start, num_format(l.format)));
        let default_restart = (i as u8).checked_sub(1);
        if l.restart_after != default_restart {
            s.push_str(&format!("<w:lvlRestart w:val=\"{}\"/>", l.restart_after.map_or(0, |k| k as u32 + 1)));
        }
        if l.legal {
            s.push_str("<w:isLgl/>");
        }
        match l.suffix {
            Suffix::Tab => {}
            Suffix::Space => s.push_str("<w:suff w:val=\"space\"/>"),
            Suffix::Nothing => s.push_str("<w:suff w:val=\"nothing\"/>"),
        }
        s.push_str(&format!("<w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/>", esc(&l.text)));
        s.push_str(&format!("<w:pPr><w:ind w:left=\"{}\" w:hanging=\"{}\"/></w:pPr>", tw(l.indent), tw(l.hanging)));
        if let Some(f) = &l.font {
            s.push_str(&format!("<w:rPr><w:rFonts w:ascii=\"{0}\" w:hAnsi=\"{0}\" w:hint=\"default\"/></w:rPr>", esc(f)));
        }
        s.push_str("</w:lvl>");
    }
    s.push_str("</w:abstractNum>");
    s
}

fn num_format(f: NumFormat) -> &'static str {
    match f {
        NumFormat::Decimal => "decimal",
        NumFormat::DecimalZero => "decimalZero",
        NumFormat::LowerLetter => "lowerLetter",
        NumFormat::UpperLetter => "upperLetter",
        NumFormat::LowerRoman => "lowerRoman",
        NumFormat::UpperRoman => "upperRoman",
        NumFormat::Bullet => "bullet",
        NumFormat::None => "none",
    }
}

// ---------------------------------------------------------------------------------------------
// Objects in the text: notes, pictures, fields, preserved elements.

impl<'a> W<'a> {
    fn object(&mut self, out: &mut String, st: &CharStyle, para: &ParaStyle, bc: &CharStyle) {
        if let Some(f) = st.foreign.as_deref() {
            self.foreign(out, f, st, para, bc);
        } else if let Some(id) = st.note {
            self.note_ref(out, id, st, para, bc);
        } else if let Some(img) = &st.image {
            let rpr = self.rpr(st, para, bc, &[]);
            let d = self.drawing(img);
            out.push_str(&format!("<w:r>{rpr}{d}</w:r>"));
        } else if let Some(f) = &st.field {
            self.field(out, f, st, para, bc);
        }
    }

    fn foreign(&mut self, out: &mut String, f: &Foreign, st: &CharStyle, para: &ParaStyle, bc: &CharStyle) {
        if f.format != Format::Docx {
            if self.converted(out, f) {
                return;
            }
            // From another format: its text, if it shows any.
            if let Some(t) = f.shown.as_deref().filter(|t| !t.is_empty()) {
                let rpr = self.rpr(&CharStyle { foreign: None, ..st.clone() }, para, bc, &[]);
                out.push_str(&format!("<w:r>{rpr}"));
                text_runs(out, t);
                out.push_str("</w:r>");
            }
            return;
        }
        if self.orphan(f) {
            return;
        }
        self.need_ns(f);
        if f.kind == ForeignKind::Field {
            match f.pair.map(|p| p.1) {
                Some(Edge::Start) => self.in_field += 1,
                Some(Edge::End) => self.in_field = self.in_field.saturating_sub(1),
                None => {}
            }
        }
        if para_level(&f.xml) {
            out.push_str(&f.xml);
        } else {
            let rpr = self.rpr(&CharStyle { foreign: None, ..st.clone() }, para, bc, &[]);
            out.push_str(&format!("<w:r>{rpr}{}</w:r>", f.xml));
        }
    }

    /// A comment, a tracked change or a text box from another format, in Word markup (task
    /// 7.1); false for anything else.
    fn converted(&mut self, out: &mut String, f: &Foreign) -> bool {
        use crate::office::convert as cv;
        let now = now_utc();
        // Word keeps comments in the body only (not in headers, footers or notes).
        if f.kind == ForeignKind::Comment && self.part != self.main {
            return true;
        }
        // A range's end says nothing but where it ends.
        if let (ForeignKind::Comment, Some((pid, Edge::End))) = (&f.kind, f.pair) {
            if let Some(id) = self.conv.ranges.get(&pid).copied() {
                out.push_str(&format!("<w:commentRangeEnd w:id=\"{id}\"/>"));
                out.push_str(&cv::docx_comment_ref(id));
            }
            return true;
        }
        match (&f.kind, f.note.as_deref()) {
            (ForeignKind::Comment, Some(a)) => {
                let whole = f.pair.is_some_and(|(pid, _)| self.whole_pairs.contains(&pid));
                match f.pair {
                    Some((pid, Edge::Start)) if whole => {
                        let id = self.conv.next_comment;
                        self.conv.next_comment += 1;
                        self.conv.comments.push_str(&cv::docx_comment(id, a, &now));
                        self.conv.ranges.insert(pid, id);
                        out.push_str(&format!("<w:commentRangeStart w:id=\"{id}\"/>"));
                    }
                    // A comment on a point.
                    _ => {
                        let id = self.conv.next_comment;
                        self.conv.next_comment += 1;
                        self.conv.comments.push_str(&cv::docx_comment(id, a, &now));
                        out.push_str(&cv::docx_comment_ref(id));
                    }
                }
                true
            }
            (ForeignKind::TrackedChange, Some(a)) => {
                match (a.kind, f.pair.map(|p| p.1)) {
                    (AnnotationKind::Insertion, Some(Edge::Start)) => {
                        let id = self.conv.next_change;
                        self.conv.next_change += 1;
                        let tag = cv::docx_ins_open(id, a, &now);
                        out.push_str(&tag);
                        self.conv.open_ins = Some(tag);
                    }
                    (AnnotationKind::Insertion, Some(Edge::End)) => {
                        if self.conv.open_ins.take().is_some() {
                            out.push_str("</w:ins>");
                        }
                    }
                    (AnnotationKind::Deletion, None) => {
                        let id = self.conv.next_change;
                        self.conv.next_change += 1;
                        out.push_str(&cv::docx_del(id, a, &now));
                    }
                    // A change of formatting has no counterpart here.
                    _ => {}
                }
                true
            }
            (ForeignKind::TrackedChange, None) => true,
            (ForeignKind::Bookmark, _) => {
                let name = cv::xml_attr(&f.xml, "text:name").unwrap_or_default().to_string();
                match f.pair {
                    Some((pid, Edge::Start)) => {
                        let id = self.conv.next_change;
                        self.conv.next_change += 1;
                        out.push_str(&format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>"));
                        self.conv.marks.insert(pid, id);
                    }
                    Some((pid, Edge::End)) => {
                        if let Some(id) = self.conv.marks.get(&pid) {
                            out.push_str(&format!("<w:bookmarkEnd w:id=\"{id}\"/>"));
                        }
                    }
                    // A bookmark on a point: an empty range.
                    None => {
                        let id = self.conv.next_change;
                        self.conv.next_change += 1;
                        out.push_str(&format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/><w:bookmarkEnd w:id=\"{id}\"/>"));
                    }
                }
                true
            }
            (ForeignKind::TextBox, _) if f.story.is_some() => {
                self.text_box(out, f);
                true
            }
            // A rectangle or an ellipse from an ODT.
            (ForeignKind::Shape, _) if f.look.is_some() && f.frame.is_some() => {
                self.text_box(out, f);
                true
            }
            _ => false,
        }
    }

    /// A text box read from an ODT: a VML rectangle (Word and LibreOffice both read it) where
    /// the box was, with its paragraphs.
    fn text_box(&mut self, out: &mut String, f: &Foreign) {
        use crate::rich::{AnchorX, AnchorY, Wrap};
        self.conv.boxes += 1;
        let n = self.conv.boxes;
        for (p, u) in [("v", "urn:schemas-microsoft-com:vml"), ("w10", "urn:schemas-microsoft-com:office:word")] {
            if !self.ns.iter().any(|(q, _)| q == p) {
                self.ns.push((p.into(), u.into()));
            }
        }
        let (w, h) = crate::office::convert::textbox_size(f);
        let anchor = f.frame.as_ref().and_then(|x| x.2.clone()).filter(|_| f.inline_size.is_none());
        let mut css = String::new();
        let mut wrap = String::new();
        if let Some(a) = &anchor {
            let hr = match a.from_x {
                AnchorX::Page => "page",
                AnchorX::Margin => "margin",
                AnchorX::Column => "text",
            };
            let vr = match a.from_y {
                AnchorY::Page => "page",
                AnchorY::Margin => "margin",
                AnchorY::Paragraph => "text",
            };
            let z = if a.wrap == Wrap::Behind { -(n as i64) } else { n as i64 };
            css = format!("position:absolute;margin-left:{:.2}pt;margin-top:{:.2}pt;mso-position-horizontal-relative:{hr};mso-position-vertical-relative:{vr};z-index:{z};", a.x, a.y);
            let t = match a.wrap {
                Wrap::Square => "square",
                Wrap::TopBottom => "topAndBottom",
                Wrap::Behind | Wrap::Front => "none",
            };
            wrap = format!("<w10:wrap type=\"{t}\"/>");
        }
        let look = f.look.as_deref().cloned().unwrap_or_default();
        let g = anchor.as_ref().map_or([0.0; 4], |a| a.dist.map(|d| d.max(0.0)));
        css.push_str(&format!("mso-wrap-distance-top:{:.2}pt;mso-wrap-distance-right:{:.2}pt;mso-wrap-distance-bottom:{:.2}pt;mso-wrap-distance-left:{:.2}pt;", g[0], g[1], g[2], g[3]));
        let mut attrs = String::new();
        match &look.line {
            Some(b) if !b.visible() => attrs.push_str(" stroked=\"f\""),
            Some(b) => attrs.push_str(&format!(" strokecolor=\"{}\" strokeweight=\"{:.2}pt\"", vml_hex(b.color), b.width)),
            None => attrs.push_str(" strokeweight=\"0.5pt\""),
        }
        match look.fill {
            Some(c) if c[3] != 0 => attrs.push_str(&format!(" fillcolor=\"{}\"", vml_hex(c))),
            _ => attrs.push_str(" filled=\"f\""),
        }
        let inset = look.inset.map(|i| format!(" inset=\"{:.2}pt,{:.2}pt,{:.2}pt,{:.2}pt\"", i[3], i[0], i[1], i[2])).unwrap_or_default();
        let shape = match look.geom {
            crate::preserve::Geom::Rect => "v:rect",
            crate::preserve::Geom::RoundRect => "v:roundrect",
            crate::preserve::Geom::Ellipse => "v:oval",
        };
        out.push_str(&format!("<w:r><w:pict><{shape} id=\"GloveTextBox{n}\" style=\"{css}width:{w:.2}pt;height:{h:.2}pt\"{attrs}>"));
        if f.story.is_none() {
            out.push_str(&format!("{wrap}</{shape}></w:pict></w:r>"));
            return;
        }
        out.push_str(&format!("<v:textbox{inset}><w:txbxContent>"));
        let paras = f.story.as_ref().map(|s| s.paras.clone()).unwrap_or_default();
        if paras.is_empty() {
            out.push_str("<w:p/>");
        } else {
            self.blocks(out, &paras, false);
        }
        out.push_str(&format!("</w:txbxContent></v:textbox>{wrap}</{shape}></w:pict></w:r>"));
    }

    fn field(&mut self, out: &mut String, f: &Field, st: &CharStyle, para: &ParaStyle, bc: &CharStyle) {
        let rpr = self.rpr(&CharStyle { field: None, ..st.clone() }, para, bc, &[]);
        if let Some(fx) = f.foreign.as_deref().filter(|x| x.format == Format::Docx && self.orig.is_some()) {
            self.need_ns(fx);
            if para_level(&fx.xml) {
                out.push_str(&fx.xml);
            } else {
                out.push_str(&format!("<w:r>{rpr}{}</w:r>", fx.xml));
            }
            return;
        }
        let docx_instr = !f.instr.is_empty() && !f.instr.contains(':');
        let instr = match f.kind {
            _ if docx_instr => f.instr.trim().to_string(),
            FieldKind::Page => "PAGE".into(),
            FieldKind::NumPages => "NUMPAGES".into(),
            FieldKind::Date => "DATE \\@ \"dd/MM/yyyy\"".into(),
            FieldKind::Title => "TITLE".into(),
            FieldKind::Other => {
                // A field of another format with no Word instruction: its result, as text.
                out.push_str(&format!("<w:r>{rpr}"));
                text_runs(out, &f.result);
                out.push_str("</w:r>");
                return;
            }
        };
        complex_field(out, &rpr, &instr, &f.result);
    }

    fn note_ref(&mut self, out: &mut String, id: u32, st: &CharStyle, para: &ParaStyle, bc: &CharStyle) {
        let Some(n) = self.doc.notes.iter().find(|n| n.id == id) else { return };
        let tag = if n.endnote { "w:endnoteReference" } else { "w:footnoteReference" };
        let rpr = self.rpr(&CharStyle { note: None, ..st.clone() }, para, bc, &[]);
        // The same note as read: it is still in the notes part, under its id.
        let same = self.orig.zip(n.orig.as_ref()).is_some_and(|(o, oid)| {
            o.model.notes.iter().any(|m| m.orig.as_ref() == Some(oid) && m.endnote == n.endnote && m.text == n.text && matches!((&n.story, &m.story), (Some(a), Some(b)) if self.same_paras(&a.paras, &b.paras)))
        });
        let nid = if same {
            n.orig.as_deref().unwrap_or("1").to_string()
        } else {
            let k = usize::from(n.endnote);
            let nid = self.next_note[k];
            self.next_note[k] += 1;
            let body = self.note_body(n);
            self.new_notes.push((n.endnote, nid, body));
            nid.to_string()
        };
        out.push_str(&format!("<w:r>{rpr}<{tag} w:id=\"{nid}\"/></w:r>"));
    }

    /// The paragraphs of a new or edited note, its mark first (§17.11.13).
    fn note_body(&mut self, n: &crate::rich::Note) -> String {
        let mark = if n.endnote { "<w:endnoteRef/>" } else { "<w:footnoteRef/>" };
        let lead = format!("<w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr>{mark}</w:r>");
        let part = if n.endnote { "word/endnotes.xml" } else { "word/footnotes.xml" };
        let part = self.notes_part(n.endnote).unwrap_or_else(|| part.to_string());
        match n.story.as_deref().filter(|s| !s.paras.is_empty()) {
            Some(story) => {
                let paras = story.paras.clone();
                self.in_part(&part, |w| {
                    let mut out = String::new();
                    w.lead = Some(lead.clone());
                    w.blocks(&mut out, &paras, false);
                    w.lead = None;
                    out
                })
            }
            None => {
                let mut out = String::new();
                for (i, line) in n.text.split('\n').enumerate() {
                    out.push_str("<w:p>");
                    if i == 0 {
                        out.push_str(&lead);
                        out.push_str("<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
                    }
                    if !line.is_empty() {
                        out.push_str("<w:r>");
                        text_runs(&mut out, line);
                        out.push_str("</w:r>");
                    }
                    out.push_str("</w:p>");
                }
                out
            }
        }
    }

    /// The notes part of the file it came from, if it has one.
    fn notes_part(&self, endnote: bool) -> Option<String> {
        let kind = if endnote { "endnotes" } else { "footnotes" };
        let o = self.orig?;
        super::rels_of(&o.pkg, &self.main).iter().find(|r| super::rel_is(r, kind)).map(|r| resolve(&self.main, &r.target))
    }

    /// Writes in another part (a header, the notes): its relationships while `f` runs.
    fn in_part(&mut self, part: &str, f: impl FnOnce(&mut Self) -> String) -> String {
        let rels = match self.part_rels.remove(part) {
            Some(r) => r,
            None => self.orig.map(|o| super::rels_of(&o.pkg, part)).unwrap_or_default(),
        };
        let saved_part = std::mem::replace(&mut self.part, part.to_string());
        let saved_rels = std::mem::replace(&mut self.rels, rels);
        let saved_field = std::mem::take(&mut self.in_field);
        let out = f(self);
        let rels = std::mem::replace(&mut self.rels, saved_rels);
        self.part = saved_part;
        self.in_field = saved_field;
        self.part_rels.insert(part.to_string(), rels);
        out
    }

    /// A picture: its frame as read while its size and place are the same, else a new one
    /// (§20.4.2.8 inline, §20.4.2.3 anchor) with the picture in the package.
    fn drawing(&mut self, img: &Image) -> String {
        if let (Some(_), Some(fr)) = (self.orig, img.frame.as_deref()) {
            let (raw, w, h, anchor) = fr;
            let docx = raw.starts_with("<w:drawing") || raw.starts_with("<mc:AlternateContent") || raw.starts_with("<w:pict") || raw.starts_with("<w:object");
            if docx && *w == img.w && *h == img.h && *anchor == img.anchor && self.part == self.main {
                return raw.clone();
            }
        }
        let target = match self.media.get(&img.data.id) {
            Some(t) => t.clone(),
            None => {
                let ext = if img.data.jpeg { "jpeg" } else { "png" };
                let mut k = self.media.len() + 1;
                let mut name = format!("word/media/glove{k}.{ext}");
                while self.pkg.has(&name) {
                    k += 1;
                    name = format!("word/media/glove{k}.{ext}");
                }
                self.pkg.set(&name, img.data.bytes.clone());
                self.types.ensure_default(ext, if img.data.jpeg { "image/jpeg" } else { "image/png" });
                let t = name.trim_start_matches("word/").to_string();
                self.media.insert(img.data.id, t.clone());
                t
            }
        };
        let rid = self.rel("image", &target, false);
        self.docpr += 1;
        let id = self.docpr;
        let (cx, cy) = (emu(img.w), emu(img.h));
        let graphic = format!(
            "<wp:docPr id=\"{id}\" name=\"Picture {id}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"{A_NS}\" noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
             <a:graphic xmlns:a=\"{A_NS}\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"{PIC_NS}\">\
             <pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"Picture {id}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"
        );
        let Some(a) = img.anchor.as_deref() else {
            return format!("<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>{graphic}</wp:inline></w:drawing>");
        };
        let rel_h = match a.from_x {
            AnchorX::Page => "page",
            AnchorX::Margin => "margin",
            AnchorX::Column => "column",
        };
        let rel_v = match a.from_y {
            AnchorY::Page => "page",
            AnchorY::Margin => "margin",
            AnchorY::Paragraph => "paragraph",
        };
        let wrap = match a.wrap {
            Wrap::Square => "<wp:wrapSquare wrapText=\"bothSides\"/>",
            Wrap::TopBottom => "<wp:wrapTopAndBottom/>",
            Wrap::Behind | Wrap::Front => "<wp:wrapNone/>",
        };
        let behind = u8::from(a.wrap == Wrap::Behind);
        let [dt, dr, db, dl] = a.dist.map(emu);
        format!(
            "<w:drawing><wp:anchor distT=\"{dt}\" distB=\"{db}\" distL=\"{dl}\" distR=\"{dr}\" simplePos=\"0\" relativeHeight=\"{}\" behindDoc=\"{behind}\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\">\
             <wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"{rel_h}\"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"{rel_v}\"><wp:posOffset>{}</wp:posOffset></wp:positionV>\
             <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>{wrap}{graphic}</wp:anchor></w:drawing>",
            251_658_240 + id,
            emu(a.x),
            emu(a.y)
        )
    }
}

/// A complex field (§17.16.18): begin, instruction, separate, result, end.
fn complex_field(out: &mut String, rpr: &str, instr: &str, result: &str) {
    out.push_str(&format!("<w:r>{rpr}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{rpr}<w:instrText xml:space=\"preserve\"> "));
    escape_text(instr, out);
    out.push_str(&format!(" </w:instrText></w:r><w:r>{rpr}<w:fldChar w:fldCharType=\"separate\"/></w:r>"));
    if !result.is_empty() {
        out.push_str(&format!("<w:r>{rpr}"));
        text_runs(out, result);
        out.push_str("</w:r>");
    }
    out.push_str(&format!("<w:r>{rpr}<w:fldChar w:fldCharType=\"end\"/></w:r>"));
}

// ---------------------------------------------------------------------------------------------
// Tables (§17.4).

impl<'a> W<'a> {
    fn table(&mut self, out: &mut String, paras: &[Para], id: u32) {
        let props = self.doc.tables.get(&id).cloned().unwrap_or_default();
        // The same table as read, with the same paragraphs: its markup as it was.
        if let (Some(o), Some(src)) = (self.orig, props.src.as_deref()) {
            // The table's paragraphs as read (in the body, a header or a note).
            let stories = all_stories(&o.model);
            let notes: Vec<&Rc<Story>> = o.model.notes.iter().filter_map(|n| n.story.as_ref()).collect();
            let all = o.model.paras.iter().chain(stories.iter().flat_map(|s| s.paras.iter())).chain(notes.iter().flat_map(|s| s.paras.iter()));
            let model: Vec<&Para> = all.filter(|p| p.style.cell.is_some_and(|c| c.table == id)).collect();
            let model: Vec<Para> = model.into_iter().cloned().collect();
            let same = o.model.tables.get(&id) == Some(&props) && self.same_paras(paras, &model) && self.part == self.main;
            if same {
                out.push_str(src);
                return;
            }
        }
        let nrows = paras.iter().filter_map(|p| p.style.cell).map(|c| c.row as usize + 1).max().unwrap_or(1);
        let ncols = props.widths.len().max(paras.iter().filter_map(|p| p.style.cell).map(|c| (c.col + c.span) as usize).max().unwrap_or(1)).max(1);
        let tres = props.props_residue.as_deref().filter(|r| r.format == Some(Format::Docx));
        // An ODT table's page break before it goes on its first paragraph.
        if odf_break(props.props_residue.as_deref(), "fo:break-before") {
            self.break_next = true;
        }
        let model = props.props_residue.as_deref().filter(|r| r.format == Some(Format::Odt)).and_then(|r| r.attrs.iter().find(|(k, _)| k == "table:border-model"));
        let separate = match model {
            Some((_, v)) => v == "separating",
            None => self.separate,
        };
        let look_el = tres.and_then(|r| r.elements.iter().find(|x| root_name(x) == "w:tblLook")).and_then(|x| Spelling::wrap(x, "w:tblPr"));
        let look = look_el.as_ref().and_then(|e| e.child("w:tblLook")).map(Look::read).unwrap_or_default();
        let tstyle = props.style.as_deref().and_then(|s| self.orig.and_then(|o| o.st.tables.get(s)));
        // w:tblPr
        let mut kids: Vec<(String, String)> = Vec::new();
        if let Some(s) = &props.style {
            if self.orig.is_some_and(|o| o.st.tables.contains_key(s)) || self.doc.styles.get(s).is_some() {
                kids.push(("w:tblStyle".into(), format!("<w:tblStyle w:val=\"{}\"/>", esc(s))));
            }
        }
        let total = props.width.unwrap_or(self.text_w);
        kids.push((
            "w:tblW".into(),
            match props.width {
                Some(w) => format!("<w:tblW w:w=\"{}\" w:type=\"dxa\"/>", tw(w)),
                // The width of the column of text: 100% (§17.4.64, fiftieths of a percent).
                None => "<w:tblW w:w=\"5000\" w:type=\"pct\"/>".into(),
            },
        ));
        match props.align {
            Align::Center => kids.push(("w:jc".into(), "<w:jc w:val=\"center\"/>".into())),
            Align::Right => kids.push(("w:jc".into(), "<w:jc w:val=\"right\"/>".into())),
            _ => {}
        }
        // A file older than Word 2013 measures the indent to the first cell's text.
        let indent = if self.old_indent { props.indent + props.indent_margin } else { props.indent };
        if tw(indent) != 0 {
            kids.push(("w:tblInd".into(), format!("<w:tblInd w:w=\"{}\" w:type=\"dxa\"/>", tw(indent))));
        }
        match tres {
            Some(r) => kids.extend(r.elements.iter().map(|x| (root_name(x).to_string(), x.clone()))),
            None => {
                // A new table: its lines as the Editor draws them, the cells' margins Word's.
                if props.borders {
                    let b = Border::thin();
                    let sides: String = ["w:top", "w:left", "w:bottom", "w:right", "w:insideH", "w:insideV"].iter().map(|n| border_xml(n, &b, None)).collect();
                    kids.push(("w:tblBorders".into(), format!("<w:tblBorders>{sides}</w:tblBorders>")));
                }
                kids.push(("w:tblLayout".into(), "<w:tblLayout w:type=\"fixed\"/>".into()));
                kids.push(("w:tblLook".into(), "<w:tblLook w:val=\"04A0\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"1\" w:lastColumn=\"0\" w:noHBand=\"0\" w:noVBand=\"1\"/>".into()));
            }
        }
        out.push_str("<w:tbl><w:tblPr>");
        out.push_str(&ordered(kids, TBLPR_ORDER));
        out.push_str("</w:tblPr>");
        if let Some(r) = props.residue.as_deref() {
            for x in r.elements.iter().filter(|x| root_name(x) == "w:tblPrEx") {
                let _ = x;
            }
        }
        let fr = props.fractions(ncols);
        out.push_str("<w:tblGrid>");
        for f in &fr {
            out.push_str(&format!("<w:gridCol w:w=\"{}\"/>", tw(f * total)));
        }
        out.push_str("</w:tblGrid>");
        let mut i = 0;
        for r in 0..nrows {
            let rp = props.row(r as u16).cloned().unwrap_or_default();
            let mut tr: Vec<(String, String)> = Vec::new();
            if let Some(h) = rp.height {
                tr.push(("w:trHeight".into(), format!("<w:trHeight w:val=\"{}\" w:hRule=\"{}\"/>", tw(h), if rp.exact { "exact" } else { "atLeast" })));
            }
            if rp.header {
                tr.push(("w:tblHeader".into(), "<w:tblHeader/>".into()));
            }
            if rp.cant_split {
                tr.push(("w:cantSplit".into(), "<w:cantSplit/>".into()));
            }
            if let Some(res) = rp.residue.as_deref().filter(|r| r.format == Some(Format::Docx)) {
                tr.extend(res.elements.iter().map(|x| (root_name(x).to_string(), x.clone())));
            }
            out.push_str("<w:tr>");
            let trpr = ordered(tr, TRPR_ORDER);
            if !trpr.is_empty() {
                out.push_str(&format!("<w:trPr>{trpr}</w:trPr>"));
            }
            while i < paras.len() && paras[i].style.cell.is_some_and(|c| c.row as usize == r) {
                let c = paras[i].style.cell.unwrap();
                let mut j = i;
                while j < paras.len() && paras[j].style.cell.is_some_and(|x| x.row == c.row && x.col == c.col) {
                    j += 1;
                }
                let mut cp = props.cell(c.row, c.col).cloned().unwrap_or_default();
                if separate {
                    double_inner(&mut cp, &props, c);
                }
                let width: f32 = fr.iter().skip(c.col as usize).take(c.span as usize).sum::<f32>() * total;
                out.push_str("<w:tc>");
                out.push_str(&self.tc_pr(&cp, c, width));
                let base = tstyle.map(|t| {
                    let (cc, cpp, _) = t.cell(look, r, c.col as usize, nrows, ncols);
                    (cc, cpp)
                });
                let mut wrote = false;
                for (k, p) in paras[i..j].iter().enumerate() {
                    self.force_new = self.next_part_changed(paras[i..j].get(k + 1));
                    self.paragraph(out, p, base.as_ref(), false);
                    wrote = true;
                }
                if !wrote {
                    out.push_str("<w:p/>");
                }
                out.push_str("</w:tc>");
                i = j;
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl>");
        self.break_next = odf_break(props.props_residue.as_deref(), "fo:break-after");
    }

    fn tc_pr(&self, cp: &CellProps, c: crate::rich::Cell, width: f32) -> String {
        let mut k: Vec<(String, String)> = vec![("w:tcW".into(), format!("<w:tcW w:w=\"{}\" w:type=\"dxa\"/>", tw(width)))];
        if c.span > 1 {
            k.push(("w:gridSpan".into(), format!("<w:gridSpan w:val=\"{}\"/>", c.span)));
        }
        match c.vmerge {
            VMerge::Start => k.push(("w:vMerge".into(), "<w:vMerge w:val=\"restart\"/>".into())),
            VMerge::Continue => k.push(("w:vMerge".into(), "<w:vMerge/>".into())),
            VMerge::None => {}
        }
        if cp.borders.iter().any(Option::is_some) {
            let mut s = String::from("<w:tcBorders>");
            for (i, n) in [(0, "w:top"), (3, "w:left"), (2, "w:bottom"), (1, "w:right")] {
                if let Some(b) = &cp.borders[i] {
                    s.push_str(&border_xml(n, b, None));
                }
            }
            s.push_str("</w:tcBorders>");
            k.push(("w:tcBorders".into(), s));
        }
        if let Some(f) = cp.shading {
            k.push(("w:shd".into(), format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", if f[3] == 0 { "auto".into() } else { hex(f) })));
        }
        if let Some(m) = cp.margins.filter(|m| *m != [0.0, 5.4, 0.0, 5.4]) {
            k.push(("w:tcMar".into(), format!("<w:tcMar><w:top w:w=\"{}\" w:type=\"dxa\"/><w:left w:w=\"{}\" w:type=\"dxa\"/><w:bottom w:w=\"{}\" w:type=\"dxa\"/><w:right w:w=\"{}\" w:type=\"dxa\"/></w:tcMar>", tw(m[0]), tw(m[3]), tw(m[2]), tw(m[1]))));
        }
        match cp.valign {
            VAlign::Middle => k.push(("w:vAlign".into(), "<w:vAlign w:val=\"center\"/>".into())),
            VAlign::Bottom => k.push(("w:vAlign".into(), "<w:vAlign w:val=\"bottom\"/>".into())),
            VAlign::Top => {}
        }
        if let Some(r) = cp.residue.as_deref().filter(|r| r.format == Some(Format::Docx)) {
            k.extend(r.elements.iter().map(|x| (root_name(x).to_string(), x.clone())));
        }
        format!("<w:tcPr>{}</w:tcPr>", ordered(k, TCPR_ORDER))
    }

    // -----------------------------------------------------------------------------------------
    // Sections, headers and footers (§17.6, §17.10).

    fn sect_pr(&mut self, sec: &Section, last: bool) -> String {
        let mut k: Vec<(String, String)> = Vec::new();
        let mut header = sec.header.clone();
        let mut footer = sec.footer.clone();
        let mut title_page = sec.title_page;
        if last && header.is_empty() && footer.is_empty() {
            // The Editor's simple header, footer and page number.
            let (h, f, t) = self.simple_hf();
            header = h;
            footer = f;
            title_page |= t;
        }
        for (tag, hf, is_header) in [("w:headerReference", &header, true), ("w:footerReference", &footer, false)] {
            for (kind, story) in [("default", &hf.default), ("first", &hf.first), ("even", &hf.even)] {
                if let Some(s) = story {
                    let id = self.hf_rel(s, is_header);
                    k.push((tag.into(), format!("<{tag} w:type=\"{kind}\" r:id=\"{id}\"/>")));
                }
            }
        }
        match sec.start {
            SectionStart::NewPage => {}
            SectionStart::Continuous => k.push(("w:type".into(), "<w:type w:val=\"continuous\"/>".into())),
            SectionStart::EvenPage => k.push(("w:type".into(), "<w:type w:val=\"evenPage\"/>".into())),
            SectionStart::OddPage => k.push(("w:type".into(), "<w:type w:val=\"oddPage\"/>".into())),
            SectionStart::NewColumn => k.push(("w:type".into(), "<w:type w:val=\"nextColumn\"/>".into())),
        }
        let p = &sec.page;
        let orient = if p.width > p.height { " w:orient=\"landscape\"" } else { "" };
        k.push(("w:pgSz".into(), format!("<w:pgSz w:w=\"{}\" w:h=\"{}\"{orient}/>", tw(p.width), tw(p.height))));
        k.push((
            "w:pgMar".into(),
            format!("<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"{}\" w:footer=\"{}\" w:gutter=\"0\"/>", tw(p.margin_top), tw(p.margin_right), tw(p.margin_bottom), tw(p.margin_left), tw(sec.header_dist), tw(sec.footer_dist)),
        ));
        let c = sec.columns;
        let mut cols = format!("<w:cols w:space=\"{}\"", tw(c.gap));
        if c.count > 1 {
            cols.push_str(&format!(" w:num=\"{}\"", c.count));
        }
        if c.separator {
            cols.push_str(" w:sep=\"1\"");
        }
        cols.push_str("/>");
        k.push(("w:cols".into(), cols));
        if title_page {
            k.push(("w:titlePg".into(), "<w:titlePg/>".into()));
        }
        if let Some(r) = sec.residue.as_deref().filter(|r| r.format == Some(Format::Docx)) {
            k.extend(r.elements.iter().map(|x| (root_name(x).to_string(), x.clone())));
        }
        if last && !k.iter().any(|(n, _)| n == "w:pgNumType") && self.doc.page_num.on && self.doc.page_num.start != 1 {
            k.push(("w:pgNumType".into(), format!("<w:pgNumType w:start=\"{}\"/>", self.doc.page_num.start)));
        }
        format!("<w:sectPr>{}</w:sectPr>", ordered(k, SECTPR_ORDER))
    }

    /// The relationship to a header or footer part: the part as read while the story is the
    /// same, else written anew.
    fn hf_rel(&mut self, s: &Rc<Story>, header: bool) -> String {
        let kind = if header { "header" } else { "footer" };
        if let (Some(o), Some(part)) = (self.orig, s.part.as_deref()) {
            let same = all_stories(&o.model).iter().any(|m| m.part.as_deref() == Some(part) && self.same_paras(&s.paras, &m.paras));
            if same {
                if let Some(r) = self.rels.iter().find(|r| !r.external && resolve(&self.main, &r.target) == part) {
                    return r.id.clone();
                }
            }
        }
        let key = Rc::as_ptr(s);
        let part = match self.hf_parts.get(&key) {
            Some(p) => p.clone(),
            None => {
                let part = match s.part.as_deref().filter(|_| self.orig.is_some()) {
                    Some(p) => p.to_string(),
                    None => {
                        let mut k = 1;
                        while self.pkg.has(&format!("word/{kind}{k}.xml")) || self.new_parts.iter().any(|(n, _, _)| *n == format!("word/{kind}{k}.xml")) {
                            k += 1;
                        }
                        format!("word/{kind}{k}.xml")
                    }
                };
                let paras = s.paras.clone();
                let simple = self.simple_xml.get(&key).cloned();
                let body = self.in_part(&part, |w| {
                    if let Some(x) = simple {
                        return x;
                    }
                    let mut out = String::new();
                    w.blocks(&mut out, &paras, false);
                    if paras.is_empty() {
                        out.push_str("<w:p/>");
                    }
                    out
                });
                self.new_parts.push((part.clone(), if header { "w:hdr" } else { "w:ftr" }, body));
                self.types.set_override(&format!("/{part}"), if header { CT_HEADER } else { CT_FOOTER });
                self.hf_parts.insert(key, part.clone());
                part
            }
        };
        // Called while the body is written: `self.rels` are the body's.
        let target = relative(&self.main, &part);
        self.rel(kind, &target, false)
    }

    /// The Editor's simple header and footer (left, centre, right; the page number) as
    /// stories of Word paragraphs, and whether the first page goes without them.
    fn simple_hf(&mut self) -> (crate::rich::HfStories, crate::rich::HfStories, bool) {
        let d = self.doc;
        let pn = &d.page_num;
        let mut out = (crate::rich::HfStories::default(), crate::rich::HfStories::default());
        let text_w = self.text_w;
        for (top, hf) in [(true, &d.header), (false, &d.footer)] {
            let num = pn.on && pn.top == top;
            if hf.is_empty() && !num {
                continue;
            }
            let mut xml = String::new();
            if !hf.is_empty() {
                xml.push_str(&simple_line(hf, text_w, d, top));
            }
            if num {
                xml.push_str(&page_number_line(pn, hf));
            }
            let story = Rc::new(Story { paras: Vec::new(), part: None });
            self.simple_xml.insert(Rc::as_ptr(&story), xml);
            if top {
                out.0.default = Some(story);
            } else {
                out.1.default = Some(story);
            }
        }
        let title = d.title_page || (pn.on && !pn.first);
        if title {
            // An empty header and footer on the first page.
            for hf in [&mut out.0, &mut out.1] {
                if hf.default.is_some() {
                    let empty = Rc::new(Story { paras: Vec::new(), part: None });
                    let mut xml = String::new();
                    if !d.title_page {
                        // Only the number is left out of the first page: the rest stays.
                        let def = hf.default.as_ref().map(Rc::as_ptr).and_then(|k| self.simple_xml.get(&k)).cloned().unwrap_or_default();
                        xml = def.split("<!--num-->").next().unwrap_or_default().to_string();
                    }
                    if xml.is_empty() {
                        xml = "<w:p/>".into();
                    }
                    self.simple_xml.insert(Rc::as_ptr(&empty), xml);
                    hf.first = Some(empty);
                }
            }
        }
        // Keep them alive while the pointers are keys.
        for s in [&out.0.default, &out.0.first, &out.1.default, &out.1.first].into_iter().flatten() {
            self.keep.push(s.clone());
        }
        (out.0, out.1, title)
    }
}

/// A part's name relative to the folder of another part (`word/document.xml`,
/// `word/header1.xml` → `header1.xml`).
fn relative(from: &str, to: &str) -> String {
    let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
    match to.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) {
        Some(r) if !dir.is_empty() => r.to_string(),
        _ => format!("/{to}"),
    }
}

/// The run properties of the Editor's simple header or footer.
fn simple_rpr(hf: &HeaderFooter) -> String {
    let mut s = String::from("<w:rPr>");
    if !hf.family.is_empty() {
        s.push_str(&format!("<w:rFonts w:ascii=\"{0}\" w:hAnsi=\"{0}\" w:cs=\"{0}\"/>", esc(&hf.family)));
    }
    if hf.bold {
        s.push_str("<w:b/>");
    }
    if hf.italic {
        s.push_str("<w:i/>");
    }
    let [r, g, b] = hf.color;
    s.push_str(&format!("<w:color w:val=\"{}\"/><w:sz w:val=\"{}\"/></w:rPr>", hex([r, g, b, 255]), (hf.size * 2.0).round() as i64));
    s
}

/// One line with the left, centre and right parts at tab stops, the fields as Word fields.
fn simple_line(hf: &HeaderFooter, text_w: f32, _d: &Doc, top: bool) -> String {
    let rpr = simple_rpr(hf);
    let w = text_w - 2.0 * hf.indent;
    let mut s = format!("<w:p><w:pPr><w:tabs><w:tab w:val=\"center\" w:pos=\"{}\"/><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs>", tw(hf.indent + w / 2.0), tw(hf.indent + w));
    if hf.line {
        let side = if top { "w:bottom" } else { "w:top" };
        s.push_str(&format!("<w:pBdr><{side} w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"auto\"/></w:pBdr>"));
    }
    if hf.indent > 0.0 {
        s.push_str(&format!("<w:ind w:left=\"{0}\" w:right=\"{0}\"/>", tw(hf.indent)));
    }
    s.push_str("</w:pPr>");
    for (i, part) in [&hf.left, &hf.center, &hf.right].iter().enumerate() {
        if i > 0 {
            s.push_str(&format!("<w:r>{rpr}<w:tab/></w:r>"));
        }
        fields_text(&mut s, &rpr, part);
    }
    s.push_str("</w:p>");
    s
}

/// Text with the simple header's fields ({página}, {páginas}, {título}, {data}).
fn fields_text(s: &mut String, rpr: &str, text: &str) {
    let mut rest = text;
    while !rest.is_empty() {
        let next = ["{página}", "{páginas}", "{título}", "{data}"].iter().filter_map(|f| rest.find(f).map(|i| (i, *f))).min();
        let (i, f) = next.unwrap_or((rest.len(), ""));
        if i > 0 {
            s.push_str(&format!("<w:r>{rpr}"));
            text_runs(s, &rest[..i]);
            s.push_str("</w:r>");
        }
        if f.is_empty() {
            break;
        }
        let instr = match f {
            "{página}" => "PAGE",
            "{páginas}" => "NUMPAGES",
            "{título}" => "TITLE",
            _ => "DATE \\@ \"dd/MM/yyyy\"",
        };
        complex_field(s, rpr, instr, "1");
        rest = &rest[i + f.len()..];
    }
}

/// The page number in its own paragraph (after a marker the first page leaves out).
fn page_number_line(pn: &crate::rich::PageNumber, hf: &HeaderFooter) -> String {
    let rpr = simple_rpr(hf);
    let jc = ["left", "center", "right"][pn.align.min(2) as usize];
    let mut s = format!("<!--num--><w:p><w:pPr><w:jc w:val=\"{jc}\"/></w:pPr>");
    let text = match pn.format {
        1 => glove_config::tr!("Página {}", "{página}"),
        2 => glove_config::tr!("Página {} de {}", "{página}", "{páginas}"),
        3 => "{página} / {páginas}".to_string(),
        4 => "– {página} –".to_string(),
        _ => "{página}".to_string(),
    };
    fields_text(&mut s, &rpr, &text);
    s.push_str("</w:p>");
    s
}

/// The markup of the markers without their other one in a document.
fn alone_markers(doc: &Doc) -> HashSet<String> {
    let whole = whole_pairs(doc);
    let mut out = HashSet::new();
    let mut scan = |paras: &[Para]| {
        for p in paras {
            for f in p.runs.iter().filter_map(|r| r.style.foreign.as_deref()).chain(p.style.foreign.as_deref()) {
                if f.pair.is_some_and(|(id, _)| !whole.contains(&id)) {
                    out.insert(f.xml.clone());
                }
            }
        }
    };
    scan(&doc.paras);
    for s in all_stories(doc) {
        scan(&s.paras);
    }
    for n in &doc.notes {
        if let Some(s) = &n.story {
            scan(&s.paras);
        }
    }
    out
}

/// The pairs of range markers with both markers in the document (body, headers, notes).
fn whole_pairs(doc: &Doc) -> HashSet<u64> {
    let mut seen: HashMap<u64, u8> = HashMap::new();
    let mut scan = |paras: &[Para]| {
        for p in paras {
            let fs = p.runs.iter().filter_map(|r| r.style.foreign.as_deref()).chain(p.style.foreign.as_deref());
            for f in fs {
                if let Some((id, e)) = f.pair {
                    *seen.entry(id).or_default() |= if e == Edge::Start { 1 } else { 2 };
                }
            }
        }
    };
    scan(&doc.paras);
    for s in all_stories(doc) {
        scan(&s.paras);
    }
    for n in &doc.notes {
        if let Some(s) = &n.story {
            scan(&s.paras);
        }
    }
    seen.into_iter().filter(|(_, v)| *v == 3).map(|(k, _)| k).collect()
}

/// Every header and footer story of the document's sections.
fn all_stories(doc: &Doc) -> Vec<Rc<Story>> {
    let mut v = Vec::new();
    let secs = doc.paras.iter().filter_map(|p| p.style.section_end.as_deref()).chain(std::iter::once(&doc.section));
    for s in secs {
        for hf in [&s.header, &s.footer] {
            v.extend([&hf.default, &hf.first, &hf.even].into_iter().flatten().cloned());
        }
    }
    v
}

/// The namespaces a part written anew declares (the ones Word declares on its parts).
const STD_NS: &[(&str, &str)] = &[
    ("w", W_NS),
    ("r", R_NS),
    ("wp", WP_NS),
    ("a", A_NS),
    ("pic", PIC_NS),
    ("mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"),
    ("w14", "http://schemas.microsoft.com/office/word/2010/wordml"),
    ("wp14", "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing"),
    ("v", "urn:schemas-microsoft-com:vml"),
    ("o", "urn:schemas-microsoft-com:office:office"),
    ("m", "http://schemas.openxmlformats.org/officeDocument/2006/math"),
];

const STYLE_ORDER: &[&str] = &[
    "w:name", "w:aliases", "w:basedOn", "w:next", "w:link", "w:autoRedefine", "w:hidden", "w:uiPriority", "w:semiHidden", "w:unhideWhenUsed", "w:qFormat", "w:locked", "w:personal", "w:personalCompose", "w:personalReply", "w:rsid", "w:pPr", "w:rPr", "w:tblPr", "w:trPr", "w:tcPr", "w:tblStylePr",
];

impl<'a> W<'a> {
    /// The root's attributes: the file's (its namespaces, `mc:Ignorable`), Word's otherwise,
    /// and the namespaces the preserved markup uses.
    fn root_attrs(&self) -> String {
        let mut have: Vec<(String, String)> = match self.orig {
            Some(o) => o.ns.iter().map(|(p, u)| (format!("xmlns:{p}"), u.clone())).collect(),
            None => STD_NS.iter().map(|(p, u)| (format!("xmlns:{p}"), u.to_string())).collect(),
        };
        let mut add = |p: &str, u: &str| {
            let k = format!("xmlns:{p}");
            if !have.iter().any(|(n, _)| *n == k) {
                have.push((k, u.to_string()));
            }
        };
        for (p, u) in STD_NS.iter().take(5) {
            add(p, u);
        }
        for (p, u) in &self.ns {
            add(p, u);
        }
        let declared: HashSet<String> = have.iter().filter_map(|(k, _)| k.strip_prefix("xmlns:").map(str::to_string)).collect();
        let others: Vec<(String, String)> = match self.orig {
            Some(o) => o.root.attrs.clone(),
            None => vec![("mc:Ignorable".into(), "w14 wp14".into())],
        };
        for (k, v) in others {
            // Only prefixes declared here may be ignorable.
            let v = if k == "mc:Ignorable" { v.split_whitespace().filter(|p| declared.contains(*p)).collect::<Vec<_>>().join(" ") } else { v };
            if !(k == "mc:Ignorable" && v.is_empty()) {
                have.push((k, v));
            }
        }
        let mut s = String::new();
        for (k, v) in &have {
            attr(&mut s, k, v);
        }
        s
    }

    fn finish(mut self, body: String, ext: &str) -> Result<Vec<u8>, String> {
        let root = self.root_attrs();
        let main = self.main.clone();
        // The body's relationships are `self.rels` while it is written.
        self.main_rels = std::mem::take(&mut self.rels);
        let background = match self.orig {
            Some(o) => o.root.child("w:background").map(Element::to_xml).unwrap_or_default(),
            None => self.doc.background.map(|c| format!("<w:background w:color=\"{}\"/>", hex(c))).unwrap_or_default(),
        };
        let doc = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document{root}>{background}<w:body>{body}</w:body></w:document>");
        self.pkg.set(&main, doc.into_bytes());
        for (name, tag, content) in std::mem::take(&mut self.new_parts) {
            let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<{tag}{root}>{content}</{tag}>");
            self.pkg.set(&name, xml.into_bytes());
        }
        self.styles_part();
        self.numbering_part();
        self.notes_parts(&root);
        self.comments_part(&root);
        if self.orig.is_none() {
            self.settings_part();
            self.fonts_part();
        }
        self.props_parts();
        // Macros stay only in a macro-enabled document or template.
        let macros = matches!(ext, "docm" | "dotm");
        if !macros {
            let gone: Vec<Rel> = self.main_rels.iter().filter(|r| r.kind.ends_with("/vbaProject") || r.kind.ends_with("/keyMapCustomizations") || r.kind.ends_with("/wordVbaData")).cloned().collect();
            for r in &gone {
                let part = resolve(&main, &r.target);
                self.pkg.remove(&part);
                self.pkg.remove(&rels_name(&part));
            }
            self.main_rels.retain(|r| !gone.iter().any(|g| g.id == r.id));
        }
        let ct = match ext {
            "dotx" => CT_TEMPLATE,
            "docm" => CT_MACROS,
            "dotm" => CT_TEMPLATE_MACROS,
            _ => CT_DOCUMENT,
        };
        self.types.set_override(&format!("/{main}"), ct);
        self.types.ensure_default("rels", "application/vnd.openxmlformats-package.relationships+xml");
        self.types.ensure_default("xml", "application/xml");
        let main_rels = std::mem::take(&mut self.main_rels);
        self.pkg.set(&rels_name(&main), write_rels(&main_rels).into_bytes());
        for (part, rels) in std::mem::take(&mut self.part_rels) {
            if rels.is_empty() {
                self.pkg.remove(&rels_name(&part));
            } else {
                self.pkg.set(&rels_name(&part), write_rels(&rels).into_bytes());
            }
        }
        // The package's own relationships (a new document's: the body and its properties).
        let mut pr = self.pkg.text("_rels/.rels").and_then(|x| read_rels(x).ok()).unwrap_or_default();
        for (kind, target) in [("officeDocument", main.as_str()), ("metadata/core-properties", "docProps/core.xml"), ("extended-properties", "docProps/app.xml")] {
            let full = if kind.starts_with("metadata") { format!("{PKG_REL}/{kind}") } else { format!("{REL}/{kind}") };
            // Any relationship to the part will do (some files spell the type otherwise).
            let exists = pr.iter().any(|r| r.kind == full || (!r.external && resolve("", &r.target) == target) || (kind == "officeDocument" && r.kind.ends_with("/officeDocument")));
            if !exists && self.pkg.has(target) {
                let id = crate::office::package::free_rel_id(&pr);
                pr.push(Rel { id, kind: full, target: target.to_string(), external: false });
            }
        }
        self.pkg.set("_rels/.rels", write_rels(&pr).into_bytes());
        self.types.retain_parts(&self.pkg);
        self.pkg.set("[Content_Types].xml", self.types.write().into_bytes());
        self.pkg.write(false)
    }

    /// A part the body points to (`styles`, `numbering`…): its name, made and pointed to if
    /// the document has none.
    fn body_part(&mut self, kind: &str, default: &str, ct: &str) -> String {
        if let Some(r) = self.main_rels.iter().find(|r| super::rel_is(r, kind)) {
            return resolve(&self.main, &r.target);
        }
        let target = relative(&self.main, default);
        let id = crate::office::package::free_rel_id(&self.main_rels);
        self.main_rels.push(Rel { id, kind: format!("{REL}/{kind}"), target, external: false });
        self.types.set_override(&format!("/{default}"), ct);
        default.to_string()
    }

    // -----------------------------------------------------------------------------------------
    // Styles (§17.7).

    fn styles_part(&mut self) {
        let sheet = &self.doc.styles;
        if let Some(o) = self.orig {
            if *sheet == o.model.styles {
                return;
            }
        }
        let part = self.body_part("styles", "word/styles.xml", CT_STYLES);
        // The file's styles: the ones that did not change go back as they were.
        let orig_doc = self.orig.and_then(|o| o.pkg.text(&part)).and_then(|x| dom::parse(x.trim_start_matches('\u{FEFF}')).ok());
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles");
        match &orig_doc {
            Some(d) => {
                let mut ns: Vec<_> = d.ns.iter().collect();
                ns.sort();
                for (p, u) in ns {
                    attr(&mut out, &format!("xmlns:{p}"), u);
                }
                for (k, v) in &d.root.attrs {
                    if k != "mc:Ignorable" || v.split_whitespace().all(|p| d.ns.contains_key(p)) {
                        attr(&mut out, k, v);
                    }
                }
            }
            None => {
                attr(&mut out, "xmlns:w", W_NS);
                attr(&mut out, "xmlns:r", R_NS);
            }
        }
        out.push('>');
        let mut written: HashSet<String> = HashSet::new();
        match &orig_doc {
            Some(d) => {
                let model = &self.orig.unwrap().model.styles;
                for e in d.root.elements() {
                    if !e.is("w:style") {
                        out.push_str(&e.to_xml());
                        continue;
                    }
                    let id = e.attr("w:styleId").unwrap_or_default();
                    match sheet.get(id) {
                        Some(s) if model.get(id) == Some(s) => out.push_str(&e.to_xml()),
                        Some(s) => out.push_str(&self.style_xml(s, Some(e))),
                        // Styles the Editor does not read (tables, numbering): as they were.
                        None if model.get(id).is_none() => out.push_str(&e.to_xml()),
                        None => continue,
                    }
                    written.insert(id.to_string());
                }
            }
            None => out.push_str(&self.doc_defaults()),
        }
        let mut defs: Vec<&StyleDef> = sheet.styles.iter().filter(|s| !written.contains(&s.id)).collect();
        defs.sort_by(|a, b| a.id.cmp(&b.id));
        for s in defs {
            out.push_str(&self.style_xml(s, None));
        }
        out.push_str("</w:styles>");
        self.pkg.set(&part, out.into_bytes());
    }

    /// `w:docDefaults` of a new document: the Editor's defaults, in full (Word's own are Times
    /// New Roman 10 pt, §17.7.5).
    fn doc_defaults(&self) -> String {
        let sheet = &self.doc.styles;
        let (cs, ps) = sheet.resolve(None, None);
        let mut c = CharProps::diff(&cs, &CharStyle { family: String::new(), size: 0.0, ..CharStyle::default() });
        c.family = Some(cs.family.clone());
        c.size = Some(cs.size);
        let mut kids = char_kids(&c);
        let dflt = &sheet.defaults;
        if dflt.kerning == Some(true) {
            kids.push(("w:kern".into(), "<w:kern w:val=\"2\"/>".into()));
        }
        let rpr = ordered(kids, RPR_ORDER);
        let pd = ParaProps::diff(&ps, &ParaStyle::default());
        let ppr = ordered(para_kids(&pd, &ps, &ParaStyle::default(), self.tabs_rel), PPR_ORDER);
        format!("<w:docDefaults><w:rPrDefault><w:rPr>{rpr}</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>{ppr}</w:pPr></w:pPrDefault></w:docDefaults>")
    }

    /// One `w:style` (§17.7.4.17); `orig` is the element it was read from.
    fn style_xml(&self, s: &StyleDef, orig: Option<&Element>) -> String {
        let sheet = &self.doc.styles;
        let kind = match s.kind {
            StyleKind::Paragraph => "paragraph",
            StyleKind::Character => "character",
            // Table and numbering styles are not edited: as they were.
            _ => return orig.map(Element::to_xml).unwrap_or_default(),
        };
        let mut out = format!("<w:style w:type=\"{kind}\"");
        let default = match self.orig {
            Some(o) => o.st.default_para.as_deref() == Some(s.id.as_str()) || o.st.default_char.as_deref() == Some(s.id.as_str()),
            None => s.id == crate::styles::NORMAL,
        };
        if default {
            attr(&mut out, "w:default", "1");
        }
        if let Some(e) = orig {
            for (k, v) in &e.attrs {
                if !matches!(k.as_str(), "w:type" | "w:styleId" | "w:default") {
                    attr(&mut out, k, v);
                }
            }
        }
        attr(&mut out, "w:styleId", &s.id);
        out.push('>');
        // A comma separates a Word style's aliases: never in the name.
        let mut kids: Vec<(String, String)> = vec![("w:name".into(), format!("<w:name w:val=\"{}\"/>", esc(&s.name.replace(',', ""))))];
        if let Some(b) = &s.based_on {
            kids.push(("w:basedOn".into(), format!("<w:basedOn w:val=\"{}\"/>", esc(b))));
        }
        if let Some(n) = &s.next {
            kids.push(("w:next".into(), format!("<w:next w:val=\"{}\"/>", esc(n))));
        }
        let res = s.residue.as_deref();
        let raw = |at: &str| -> Vec<(String, String)> { res.map(|r| r.attrs.iter().filter(|(k, _)| k == at).map(|(_, x)| (root_name(x).to_string(), x.clone())).collect()).unwrap_or_default() };
        kids.extend(raw("w:style"));
        if orig.is_none() && s.role.is_some() {
            kids.push(("w:qFormat".into(), "<w:qFormat/>".into()));
        }
        // w:pPr
        let (_, base) = match &s.based_on {
            Some(b) => sheet.resolve(Some(b), None),
            None => sheet.resolve(None, None),
        };
        let (_, full) = sheet.resolve(Some(&s.id), None);
        let mut ppr = para_kids(&s.para, &full, &base, self.tabs_rel);
        ppr.extend(raw("w:pPr"));
        if let Some(l) = s.outline.filter(|l| (1..=9).contains(l)) {
            if !ppr.iter().any(|(n, _)| n == "w:outlineLvl") {
                ppr.push(("w:outlineLvl".into(), format!("<w:outlineLvl w:val=\"{}\"/>", l - 1)));
            }
        }
        if s.kind == StyleKind::Paragraph && !ppr.is_empty() {
            kids.push(("w:pPr".into(), format!("<w:pPr>{}</w:pPr>", ordered(ppr, PPR_ORDER))));
        }
        let mut rpr = char_kids(&s.chars);
        // A style's run properties have no `w:highlight` (Office's schema): shading instead.
        if let Some(i) = rpr.iter().position(|(n, _)| n == "w:highlight") {
            rpr.remove(i);
            if let (Some(Some(col)), false) = (s.chars.highlight, rpr.iter().any(|(n, _)| n == "w:shd")) {
                rpr.push(("w:shd".into(), format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", hex(col))));
            }
        }
        rpr.extend(raw("w:rPr"));
        if !rpr.is_empty() {
            kids.push(("w:rPr".into(), format!("<w:rPr>{}</w:rPr>", ordered(rpr, RPR_ORDER))));
        }
        out.push_str(&ordered(kids, STYLE_ORDER));
        out.push_str("</w:style>");
        out
    }

    // -----------------------------------------------------------------------------------------
    // Numbering (§17.9), notes (§17.11), settings, fonts and properties.

    fn numbering_part(&mut self) {
        if self.nums.new_abs.is_empty() && self.nums.new_nums.is_empty() {
            return;
        }
        let part = self.body_part("numbering", "word/numbering.xml", CT_NUMBERING);
        let abs = self.nums.new_abs.concat();
        let nums = self.nums.new_nums.concat();
        let xml = match self.pkg.text(&part).map(str::to_string) {
            Some(x) => {
                // New definitions before the first instance, new instances at the end.
                let mut x = x;
                let at = x.find("<w:num ").or_else(|| x.find("<w:num>")).or_else(|| x.find("<w:numIdMacAtCleanup")).or_else(|| x.rfind("</w:numbering>")).unwrap_or(x.len());
                x.insert_str(at, &abs);
                let end = x.find("<w:numIdMacAtCleanup").or_else(|| x.rfind("</w:numbering>")).unwrap_or(x.len());
                x.insert_str(end, &nums);
                x
            }
            None => format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"{W_NS}\">{abs}{nums}</w:numbering>"),
        };
        self.pkg.set(&part, xml.into_bytes());
    }

    fn notes_parts(&mut self, root: &str) {
        for endnote in [false, true] {
            let notes: Vec<(i64, String)> = self.new_notes.iter().filter(|n| n.0 == endnote).map(|n| (n.1, n.2.clone())).collect();
            if notes.is_empty() {
                continue;
            }
            let (kind, tag, ct) = if endnote { ("endnotes", "w:endnote", CT_ENDNOTES) } else { ("footnotes", "w:footnote", CT_FOOTNOTES) };
            let root_tag = if endnote { "w:endnotes" } else { "w:footnotes" };
            let part = self.body_part(kind, &format!("word/{kind}.xml"), ct);
            let add: String = notes.iter().map(|(id, b)| format!("<{tag} w:id=\"{id}\">{b}</{tag}>")).collect();
            let xml = match self.pkg.text(&part).map(str::to_string) {
                Some(mut x) => {
                    let at = x.rfind(&format!("</{root_tag}>")).unwrap_or(x.len());
                    x.insert_str(at, &add);
                    x
                }
                None => format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<{root_tag}{root}><{tag} w:type=\"separator\" w:id=\"-1\"><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:separator/></w:r></w:p></{tag}><{tag} w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></{tag}>{add}</{root_tag}>"
                ),
            };
            self.pkg.set(&part, xml.into_bytes());
        }
    }

    /// The comments that came from another format: added to the file's comments part, or in
    /// a new one (§17.13.4.2).
    fn comments_part(&mut self, root: &str) {
        let add = std::mem::take(&mut self.conv.comments);
        if add.is_empty() {
            return;
        }
        let part = self.body_part("comments", "word/comments.xml", CT_COMMENTS);
        let xml = match self.pkg.text(&part).map(str::to_string) {
            Some(mut x) => {
                let at = x.rfind("</w:comments>").unwrap_or(x.len());
                x.insert_str(at, &add);
                x
            }
            None => format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:comments{root}>{add}</w:comments>"),
        };
        self.pkg.set(&part, xml.into_bytes());
    }

    /// A new document's settings: Word 2013 and later (compatibility mode 15, MS-DOCX 2.3.1).
    fn settings_part(&mut self) {
        let part = self.body_part("settings", "word/settings.xml", CT_SETTINGS);
        let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"{W_NS}\"><w:zoom w:percent=\"100\"/>");
        // The pages' colour shows (§17.15.1.25).
        if self.doc.background.is_some() {
            s.push_str("<w:displayBackgroundShape/>");
        }
        s.push_str("<w:defaultTabStop w:val=\"720\"/>");
        if self.doc.even_odd {
            s.push_str("<w:evenAndOddHeaders/>");
        }
        s.push_str("<w:characterSpacingControl w:val=\"doNotCompress\"/>");
        if self.new_notes.iter().any(|n| !n.0) {
            s.push_str("<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>");
        }
        if self.new_notes.iter().any(|n| n.0) {
            s.push_str("<w:endnotePr><w:endnote w:id=\"-1\"/><w:endnote w:id=\"0\"/></w:endnotePr>");
        }
        // The space after a paragraph and the space before the next add up, as the Editor lays
        // them out (without this, Word's and LibreOffice's "HTML" spacing keeps the larger).
        s.push_str("<w:compat><w:doNotUseHTMLParagraphAutoSpacing/><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>");
        self.pkg.set(&part, s.into_bytes());
    }

    fn fonts_part(&mut self) {
        let part = self.body_part("fontTable", "word/fontTable.xml", CT_FONTS);
        let mut fonts: Vec<&String> = self.fonts.iter().filter(|f| !f.is_empty()).collect();
        fonts.sort();
        let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:fonts xmlns:w=\"{W_NS}\">");
        for f in fonts {
            s.push_str(&format!("<w:font w:name=\"{}\"/>", esc(f)));
        }
        s.push_str("</w:fonts>");
        self.pkg.set(&part, s.into_bytes());
    }

    /// `docProps/core.xml` with the document's properties and the time it was saved; its other
    /// elements as they were. A new document also gets `docProps/app.xml`.
    fn props_parts(&mut self) {
        let p = &self.doc.props;
        let rels = self.pkg.text("_rels/.rels").and_then(|x| read_rels(x).ok()).unwrap_or_default();
        let core = rels.iter().find(|r| super::rel_is(r, "core-properties")).map(|r| resolve("", &r.target)).unwrap_or_else(|| "docProps/core.xml".into());
        let now = now_utc();
        let el = |tag: &str, v: &str| {
            let mut s = format!("<{tag}>");
            escape_text(v, &mut s);
            s.push_str(&format!("</{tag}>"));
            s
        };
        let then = self.orig.map(|o| &o.model.props);
        let mut attrs = vec![
            ("xmlns:cp".to_string(), "http://schemas.openxmlformats.org/package/2006/metadata/core-properties".to_string()),
            ("xmlns:dc".into(), "http://purl.org/dc/elements/1.1/".into()),
            ("xmlns:dcterms".into(), "http://purl.org/dc/terms/".into()),
            ("xmlns:dcmitype".into(), "http://purl.org/dc/dcmitype/".into()),
            ("xmlns:xsi".into(), "http://www.w3.org/2001/XMLSchema-instance".into()),
        ];
        // The file's elements stay as they were, in their order; what changed is replaced.
        let mut kids: Vec<(String, String)> = Vec::new();
        if let Some(d) = self.pkg.text(&core).and_then(|x| dom::parse(x.trim_start_matches('\u{FEFF}')).ok()) {
            for (k, v) in d.ns.iter().map(|(p, u)| (format!("xmlns:{p}"), u.clone())).chain(d.root.attrs.iter().cloned()) {
                if !attrs.iter().any(|(n, _)| *n == k) {
                    attrs.push((k, v));
                }
            }
            kids = d.root.elements().map(|e| (e.name.clone(), e.to_xml())).collect();
        }
        let fields = [("dc:title", &p.title, then.map(|t| &t.title)), ("dc:subject", &p.subject, then.map(|t| &t.subject)), ("dc:creator", &p.creator, then.map(|t| &t.creator)), ("cp:keywords", &p.keywords, then.map(|t| &t.keywords)), ("dc:description", &p.description, then.map(|t| &t.description))];
        for (tag, v, old) in fields {
            if old == Some(v) {
                continue;
            }
            kids.retain(|(n, _)| n != tag);
            if !v.is_empty() {
                kids.push((tag.to_string(), el(tag, v)));
            }
        }
        if !kids.iter().any(|(n, _)| n == "dcterms:created") && self.orig.is_none() {
            let created = if p.created.is_empty() { now.clone() } else { p.created.clone() };
            kids.push(("dcterms:created".into(), format!("<dcterms:created xsi:type=\"dcterms:W3CDTF\">{}</dcterms:created>", esc(&created))));
        }
        let modified = format!("<dcterms:modified xsi:type=\"dcterms:W3CDTF\">{now}</dcterms:modified>");
        match kids.iter_mut().find(|(n, _)| n == "dcterms:modified") {
            Some(k) => k.1 = modified,
            None => kids.push(("dcterms:modified".into(), modified)),
        }
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties");
        for (k, v) in &attrs {
            attr(&mut s, k, v);
        }
        s.push('>');
        for (_, x) in kids {
            s.push_str(&x);
        }
        s.push_str("</cp:coreProperties>");
        self.pkg.set(&core, s.into_bytes());
        self.types.set_override(&format!("/{core}"), CT_CORE);
        if !rels.iter().any(|r| super::rel_is(r, "extended-properties")) && !self.pkg.has("docProps/app.xml") {
            let app = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\"><Application>Glove Editor</Application></Properties>";
            self.pkg.set("docProps/app.xml", app.as_bytes().to_vec());
            self.types.set_override("/docProps/app.xml", CT_APP);
        }
    }
}

/// Now in UTC, as `dcterms:W3CDTF` asks (`2026-12-03T18:04:00Z`).
fn now_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}
