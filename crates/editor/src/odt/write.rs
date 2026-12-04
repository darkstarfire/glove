//! The Editor's document to an OpenDocument Text package, ODF 1.3 (openspec/changes/
//! office-documents, task 4.1). `content.xml` is written again from the paragraphs; what came
//! from an ODT and did not change goes back as it was: the automatic styles the preserved
//! items use, the named styles, list styles and master pages nobody edited, the declarations
//! of the body, the settings, the pictures and the other parts of the package.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::props::{para_attr, text_attr, PARA_KNOWN, TEXT_KNOWN};
use super::styles::{Styles, OUTLINE};
use super::{MIME_TEMPLATE, MIME_TEXT};
use crate::layout::LINE_BREAK;
use crate::lists::{ListDef, NumFormat, Suffix};
use crate::office::dom::{self, Element, Node};
use crate::office::package::{read_manifest, write_manifest, ManifestEntry, Package, Part};
use crate::office::units::{odf_cm, odf_pt};
use crate::office::xml::{escape_attr, escape_text};
use crate::preserve::{Edge, Foreign, Format, Residue};
use crate::rich::{
    Align, AnchorX, AnchorY, Border, BorderStyle, CellProps, CharStyle, Doc, FieldKind, HeaderFooter, Image, LineRule, ParaBorders, ParaStyle, Para, Role, RowProps, Section,
    SectionStart, Story, TableProps, VAlign, VMerge, Wrap, NOTE_CHAR, RULE_TAB,
};
use crate::styles::{CharProps, ParaProps, StyleDef, StyleKind, StyleSheet};

/// The prefixes of the OpenDocument namespaces, declared on every root.
const ODF_PREFIXES: &[&str] = &["office", "style", "text", "table", "draw", "fo", "xlink", "dc", "meta", "number", "svg", "chart", "dr3d", "math", "form", "script", "config", "loext", "officeooo", "xhtml"];

/// The index elements kept whole by the reader (the start marker of a pair holds them).
const INDEXES: &[&str] = &["<text:table-of-content", "<text:alphabetical-index", "<text:illustration-index", "<text:table-index", "<text:object-index", "<text:user-index", "<text:bibliography"];

/// The document as an `.odt` (or `.ott`, when it came from a template) package.
pub fn write(doc: &Doc) -> Result<Vec<u8>, String> {
    let orig = Orig::load(doc);
    let mut w = W::new(doc, orig.as_ref());
    let body = w.body();
    w.finish(body)
}

// ---------------------------------------------------------------------------------------------
// The file the document came from.

struct Orig {
    pkg: Package,
    content: dom::Document,
    styles: Option<dom::Document>,
    meta: Option<dom::Document>,
    st: Styles,
    /// The sections the file gives, by the name of their master page, as fingerprints.
    sections: HashMap<String, String>,
    /// The file's first paragraph or table names its master page (even the default one).
    first_master: bool,
}

impl Orig {
    fn load(doc: &Doc) -> Option<Orig> {
        let o = doc.origin.as_ref().filter(|o| o.format == Format::Odt)?;
        let pkg = o.package.clone();
        let parse = |n: &str| pkg.text(n).and_then(|s| dom::parse(s).ok());
        let content = parse("content.xml")?;
        let styles = parse("styles.xml");
        let meta = parse("meta.xml");
        let st = Styles::read(styles.as_ref().map(|d| &d.root), &content.root);
        let mut sections = HashMap::new();
        if let Ok(d) = super::read_package(pkg.clone()) {
            for s in section_list(&d) {
                if let Some(n) = &s.0.name {
                    sections.entry(n.to_string()).or_insert_with(|| fingerprint(&s.0, false));
                }
            }
        }
        fn first_block(e: &Element) -> Option<&Element> {
            e.elements().find_map(|c| match c.name.as_str() {
                "text:p" | "text:h" | "table:table" => Some(c),
                "text:list" | "text:list-item" | "text:list-header" | "text:section" => first_block(c),
                _ => None,
            })
        }
        let first = content.root.child("office:body").and_then(|b| b.child("office:text")).and_then(first_block);
        let has_master = |name: &str| {
            let find = |root: &Element, holder: &str| root.child(holder).is_some_and(|h| h.elements().any(|x| x.attr("style:name") == Some(name) && x.attr("style:master-page-name").is_some_and(|m| !m.is_empty())));
            find(&content.root, "office:automatic-styles") || styles.as_ref().is_some_and(|d| find(&d.root, "office:styles"))
        };
        let first_master = first.and_then(|e| e.attr("text:style-name").or_else(|| e.attr("table:style-name"))).is_some_and(has_master);
        Some(Orig { pkg, content, styles, meta, st, sections, first_master })
    }

    fn master(&self, name: &str) -> Option<&super::styles::Master> {
        self.st.master(name)
    }
}

/// `text:h` and its level, or `text:p`, as the file had the paragraph, while its style is the
/// same.
fn file_heading(ps: &ParaStyle) -> Option<Option<u8>> {
    let (st, level) = ps.residue.as_ref()?.outline.clone()?;
    (st == ps.style).then_some(level)
}

/// The characters a paragraph's style carries (and their residue), if any.
type Dom = Option<(CharProps, Option<Rc<Residue>>)>;

/// A point the text only marks (a tracked change's or a bookmark's end): never in a span.
fn is_marker(st: &CharStyle) -> bool {
    st.foreign.as_ref().is_some_and(|f| matches!(f.kind, crate::preserve::ForeignKind::TrackedChange | crate::preserve::ForeignKind::Bookmark)) || section_mark(st).is_some()
}

/// A `text:section` the paragraphs are in: the end of it a marker stands for, and its tag.
fn section_mark(st: &CharStyle) -> Option<(u64, Edge, &str)> {
    let f = st.foreign.as_ref()?;
    let (pid, edge) = f.pair?;
    (f.kind == crate::preserve::ForeignKind::Other("text:section".into())).then_some((pid, edge, f.xml.as_str()))
}

/// The sections of a document with the paragraphs of each (the last one is the document's).
fn section_list(doc: &Doc) -> Vec<(Section, std::ops::Range<usize>)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, p) in doc.paras.iter().enumerate() {
        if let Some(s) = &p.style.section_end {
            out.push(((**s).clone(), start..i + 1));
            start = i + 1;
        }
    }
    let last = Section { page: doc.page.clone(), title_page: doc.title_page, ..doc.section.clone() };
    out.push((last, start..doc.paras.len()));
    out
}

/// What makes two sections the same page style: paper, margins, columns, headers and footers
/// (by their text). Ids of paragraphs and preserved items are left out (they change on every
/// reading).
fn fingerprint(s: &Section, simple_hf: bool) -> String {
    let st = |x: &Option<Rc<Story>>| x.as_ref().map(|s| s.plain_text()).unwrap_or_else(|| "\u{0}".into());
    let p = &s.page;
    format!(
        "{:.1}|{:.1}|{:.1}|{:.1}|{:.1}|{:.1}|{}|{:.1}|{}|{}|{:.1}|{:.1}|{:.1}|{:.1}|{}|{}|{}|{}|{}|{}|{}",
        p.width,
        p.height,
        p.margin_left,
        p.margin_right,
        p.margin_top,
        p.margin_bottom,
        s.columns.count,
        s.columns.gap,
        s.columns.separator,
        s.title_page,
        s.header_dist,
        s.footer_dist,
        s.header_space,
        s.footer_space,
        st(&s.header.default),
        st(&s.header.first),
        st(&s.header.even),
        st(&s.footer.default),
        st(&s.footer.first),
        st(&s.footer.even),
        simple_hf
    )
}

// ---------------------------------------------------------------------------------------------
// Small writing helpers.

fn at(s: &mut String, k: &str, v: &str) {
    s.push(' ');
    s.push_str(k);
    s.push_str("=\"");
    escape_attr(v, s);
    s.push('"');
}

fn hex(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn border(b: &Border) -> String {
    if !b.visible() {
        return "none".into();
    }
    let style = match b.style {
        BorderStyle::Double => "double",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        _ => "solid",
    };
    format!("{} {style} {}", odf_pt(b.width.max(0.05)), hex(b.color))
}

/// A style name as ODF writes it (an XML name: spaces as `_20_`); the Editor's standard ids
/// to LibreOffice's names.
fn odf_name(id: &str, mapped: bool) -> String {
    match id {
        _ if !mapped && id.starts_with(|c: char| c.is_alphabetic() || c == '_') && id.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')) => id.to_string(),
        "Normal" => "Standard".into(),
        "BodyText" => "Text_20_body".into(),
        "Heading1" => "Heading_20_1".into(),
        "Heading2" => "Heading_20_2".into(),
        "Heading3" => "Heading_20_3".into(),
        "Quote" => "Quotations".into(),
        "TOC1" => "Contents_20_1".into(),
        _ => {
            let mut s = String::new();
            for (i, c) in id.chars().enumerate() {
                // An NCName: no digit, `-` or `.` first.
                if c.is_alphabetic() || c == '_' || (i > 0 && (c.is_alphanumeric() || c == '-' || c == '.')) {
                    s.push(c);
                } else {
                    s.push_str(&format!("_{:x}_", c as u32));
                }
            }
            if s.is_empty() {
                s.push_str("Style");
            }
            s
        }
    }
}

/// Text-properties attributes: the Editor's character properties (and the font faces they
/// need, through `face`).
fn text_attrs(c: &CharProps, face: &mut dyn FnMut(&str) -> String) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut put = |k: &str, val: String| v.push((k.to_string(), val));
    if let Some(f) = &c.family {
        put("style:font-name", face(f));
    }
    // ODF sizes are positive (a Word style may say 0).
    if let Some(s) = c.size.filter(|s| *s > 0.0) {
        put("fo:font-size", odf_pt(s));
    }
    if let Some(b) = c.bold {
        put("fo:font-weight", if b { "bold" } else { "normal" }.into());
    }
    if let Some(i) = c.italic {
        put("fo:font-style", if i { "italic" } else { "normal" }.into());
    }
    if let Some(u) = c.underline {
        if u {
            put("style:text-underline-style", "solid".into());
            put("style:text-underline-width", "auto".into());
            put("style:text-underline-color", "font-color".into());
        } else {
            put("style:text-underline-style", "none".into());
        }
    }
    if let Some(s) = c.strike {
        if s {
            put("style:text-line-through-style", "solid".into());
            put("style:text-line-through-type", "single".into());
        } else {
            put("style:text-line-through-style", "none".into());
        }
    }
    if let Some(col) = c.color {
        put("fo:color", hex(col));
    }
    if let Some(h) = c.highlight {
        put("fo:background-color", h.map(hex).unwrap_or_else(|| "transparent".into()));
    }
    if let Some(s) = c.script {
        put("style:text-position", match s.signum() { 1 => "super 58%", -1 => "sub 58%", _ => "0% 100%" }.into());
    }
    if let Some(sc) = c.small_caps {
        put("fo:font-variant", if sc { "small-caps" } else { "normal" }.into());
    }
    if let Some(cp) = c.caps {
        put("fo:text-transform", if cp { "uppercase" } else { "none" }.into());
    }
    if let Some(sp) = c.spacing {
        put("fo:letter-spacing", if sp.abs() < 0.001 { "normal".into() } else { odf_cm(sp) });
    }
    if let Some(h) = c.hidden {
        put("text:display", if h { "none" } else { "true" }.into());
    }
    let lang = |l: &str| match l.split_once('-') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (l.to_string(), "none".to_string()),
    };
    if let Some(l) = &c.lang {
        let (a, b) = l.as_deref().map(lang).unwrap_or(("zxx".into(), "none".into()));
        put("fo:language", a);
        put("fo:country", b);
    }
    if let Some(Some(sf)) = &c.scripts {
        if let Some(f) = &sf.east_asian {
            put("style:font-name-asian", face(f));
        }
        if let Some(f) = &sf.complex {
            put("style:font-name-complex", face(f));
        }
        if let Some(l) = &sf.lang_east_asian {
            let (a, b) = lang(l);
            put("style:language-asian", a);
            put("style:country-asian", b);
        }
        if let Some(l) = &sf.lang_complex {
            let (a, b) = lang(l);
            put("style:language-complex", a);
            put("style:country-complex", b);
        }
    }
    v
}

/// Paragraph-properties attributes, and the tab stops (a child element). `full` gives the
/// values a property set only in part needs (the line height's rule and amount).
fn para_attrs(p: &ParaProps, full: &ParaStyle) -> (Vec<(String, String)>, Option<Vec<f32>>) {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut put = |k: &str, val: String| v.push((k.to_string(), val));
    if let Some(a) = p.align {
        put("fo:text-align", match a { Align::Left => "start", Align::Center => "center", Align::Right => "end", Align::Justify => "justify" }.into());
    }
    if let Some(x) = p.left_indent {
        put("fo:margin-left", odf_cm(x));
    }
    if let Some(x) = p.right_indent {
        put("fo:margin-right", odf_cm(x));
    }
    if let Some(x) = p.first_indent {
        put("fo:text-indent", odf_cm(x));
    }
    if let Some(x) = p.space_before {
        put("fo:margin-top", odf_cm(x.max(0.0)));
    }
    if let Some(x) = p.space_after {
        put("fo:margin-bottom", odf_cm(x.max(0.0)));
    }
    if p.line_rule.is_some() || p.line_spacing.is_some() {
        match full.line_rule {
            LineRule::Multiple => put("fo:line-height", format!("{}%", (full.line_spacing * 100.0).round().max(1.0) as i64)),
            LineRule::Exact(l) => put("fo:line-height", odf_cm(l.max(0.5))),
            LineRule::AtLeast(l) => put("style:line-height-at-least", odf_cm(l.max(0.0))),
        }
    }
    if let Some(b) = p.page_break_before {
        put("fo:break-before", if b { "page" } else { "auto" }.into());
    }
    if let Some(k) = p.keep_next {
        put("fo:keep-with-next", if k { "always" } else { "auto" }.into());
    }
    if let Some(k) = p.keep_lines {
        put("fo:keep-together", if k { "always" } else { "auto" }.into());
    }
    if let Some(n) = p.widows {
        put("fo:widows", n.to_string());
    }
    if let Some(n) = p.orphans {
        put("fo:orphans", n.to_string());
    }
    if let Some(c) = p.contextual {
        put("style:contextual-spacing", if c { "true" } else { "false" }.into());
    }
    if let Some(b) = &p.borders {
        match b {
            Some(b) => {
                let names = ["top", "right", "bottom", "left"];
                for (i, side) in b.sides.iter().enumerate() {
                    put(&format!("fo:border-{}", names[i]), side.as_ref().map(border).unwrap_or_else(|| "none".into()));
                    put(&format!("fo:padding-{}", names[i]), odf_cm(b.padding[i].max(0.0)));
                }
            }
            None => put("fo:border", "none".into()),
        }
    }
    if let Some(s) = p.shading {
        put("fo:background-color", s.map(hex).unwrap_or_else(|| "transparent".into()));
    }
    (v, p.tabs.as_ref().map(|t| t.iter().copied().filter(|x| *x >= 0.0).collect()))
}

/// `style:tab-stops` at these positions, with the kinds and leaders the file said (left
/// stops otherwise).
fn tabs_el(t: &[f32], looks: Option<&Rc<Vec<crate::rich::TabLook>>>) -> Element {
    use crate::rich::TabKind;
    let mut e = Element::new("style:tab-stops");
    for x in t {
        let mut s = Element::new("style:tab-stop");
        s.attrs.push(("style:position".into(), odf_cm(*x)));
        if let Some(l) = crate::rich::tab_look(looks, *x) {
            match l.kind {
                TabKind::Left => {}
                TabKind::Center => s.attrs.push(("style:type".into(), "center".into())),
                TabKind::Right => s.attrs.push(("style:type".into(), "right".into())),
                TabKind::Decimal => {
                    s.attrs.push(("style:type".into(), "char".into()));
                    s.attrs.push(("style:char".into(), ",".into()));
                }
            }
            if let Some(c) = l.leader {
                s.attrs.push(("style:leader-style".into(), if c == '_' { "solid" } else if c == '-' { "dash" } else { "dotted" }.into()));
                s.attrs.push(("style:leader-text".into(), c.to_string()));
            }
        }
        e.children.push(Node::Element(s));
    }
    e
}

/// A residue read from an ODF file (another format's markup never goes into ODF).
fn odf(r: Option<&Rc<Residue>>) -> Option<&Rc<Residue>> {
    r.filter(|r| r.format.is_none_or(|f| f == Format::Odt))
}

/// The residue, and the file's own spelling of the attributes the Editor writes: in place of
/// the Editor's while `same` says they mean the same, and where the Editor writes none while
/// `holds` says the value still holds (an explicit "normal" the style would give anyway).
fn with_residue_as(attrs: &mut Vec<(String, String)>, inner: &mut String, r: Option<&Rc<Residue>>, same: &dyn Fn(&str, &str, &str) -> bool, holds: &dyn Fn(&str, &str) -> bool) {
    let Some(r) = odf(r) else { return };
    for (k, v) in &r.attrs {
        if !attrs.iter().any(|(x, _)| x == k) {
            attrs.push((k.clone(), v.clone()));
        }
    }
    for (k, v) in &r.orig {
        match attrs.iter_mut().find(|(x, _)| x == k) {
            Some(a) => {
                if a.1 != *v && same(k, &a.1, v) {
                    a.1 = v.clone();
                }
            }
            None => {
                // A shorthand (fo:border…) for the four sides the Editor writes.
                let sides: Vec<String> = ["top", "right", "bottom", "left"].iter().map(|s| format!("{k}-{s}")).collect();
                let short = matches!(k.as_str(), "fo:border" | "fo:padding" | "fo:margin");
                if short && sides.iter().all(|n| attrs.iter().any(|(x, y)| x == n && (y == v || same(n, y, v)))) {
                    attrs.retain(|(x, _)| !sides.contains(x));
                    attrs.push((k.clone(), v.clone()));
                } else if short && sides.iter().any(|n| attrs.iter().any(|(x, _)| x == n)) {
                    // Some sides written another way: the shorthand would undo them.
                } else if holds(k, v) {
                    attrs.push((k.clone(), v.clone()));
                }
            }
        }
    }
    for e in &r.elements {
        inner.push_str(e);
    }
}

/// `<name a="v" …>inner</name>`, or nothing when it would be empty.
fn props_el(name: &str, attrs: &[(String, String)], inner: &str) -> String {
    if attrs.is_empty() && inner.is_empty() {
        return String::new();
    }
    let mut s = format!("<{name}");
    for (k, v) in attrs {
        at(&mut s, k, v);
    }
    if inner.is_empty() {
        s.push_str("/>");
    } else {
        s.push('>');
        s.push_str(inner);
        s.push_str(&format!("</{name}>"));
    }
    s
}

/// Whether an attribute of an ODF properties element belongs to the text properties (for
/// the residue of a named style, kept as one list).
fn is_text_attr(k: &str) -> bool {
    TEXT_KNOWN.contains(&k)
        || ["style:font", "fo:font", "style:text-", "style:language", "style:country", "style:letter-kerning", "fo:hyphenat", "style:use-window-font-color", "fo:text-shadow", "style:script-type", "style:rfc-language", "loext:char", "officeooo:rsid", "style:font-relief", "style:text-emphasize", "style:text-combine", "style:text-scale", "style:text-rotation", "fo:script"]
            .iter()
            .any(|p| k.starts_with(p))
}

// ---------------------------------------------------------------------------------------------
// Automatic styles, numbered under a prefix and shared when equal.

#[derive(Default)]
struct Autos {
    /// Names already used (in the original file).
    taken: HashSet<String>,
    out: Vec<String>,
    keys: HashMap<String, String>,
    count: HashMap<&'static str, u32>,
}

impl Autos {
    fn fresh(&mut self, prefix: &'static str) -> String {
        loop {
            let n = self.count.entry(prefix).or_insert(0);
            *n += 1;
            let name = format!("{prefix}{n}");
            if !self.taken.contains(&name) {
                self.taken.insert(name.clone());
                return name;
            }
        }
    }

    /// A `style:style` with these attributes (after name and family) and properties.
    fn style(&mut self, prefix: &'static str, family: &str, attrs: &str, inner: &str) -> String {
        let key = format!("{family}\u{1}{attrs}\u{1}{inner}");
        if let Some(n) = self.keys.get(&key) {
            return n.clone();
        }
        let name = self.fresh(prefix);
        let mut s = String::from("<style:style");
        at(&mut s, "style:name", &name);
        at(&mut s, "style:family", family);
        s.push_str(attrs);
        if inner.is_empty() {
            s.push_str("/>");
        } else {
            s.push('>');
            s.push_str(inner);
            s.push_str("</style:style>");
        }
        self.out.push(s);
        self.keys.insert(key, name.clone());
        name
    }

    /// Any other element, made by `make` with the name it gets.
    fn other(&mut self, prefix: &'static str, key: String, make: impl FnOnce(&str) -> String) -> String {
        if let Some(n) = self.keys.get(&key) {
            return n.clone();
        }
        let name = self.fresh(prefix);
        self.out.push(make(&name));
        self.keys.insert(key, name.clone());
        name
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Set {
    Content,
    Styles,
}

/// A master page the body uses.
struct MasterOut {
    name: String,
    fp: String,
    section: Section,
    /// Written as it was in the file.
    raw: bool,
}

/// What the paragraph being written adds to its style.
#[derive(Default)]
struct Extra {
    master: Option<String>,
    /// Left indent and first-line indent the list level gives.
    list_indent: Option<(f32, f32)>,
    heading: Option<u8>,
    list_header: bool,
    page_number: Option<u32>,
    /// The list style of the list the paragraph is in.
    list_name: Option<String>,
}

/// Lists open while writing: their style and how deep.
#[derive(Default)]
struct ListState {
    style: Option<String>,
    /// The item open at each depth: `text:list-item` or `text:list-header`.
    items: Vec<&'static str>,
}

impl ListState {
    /// Down to `depth` lists open, closing the deeper ones.
    fn close_to(&mut self, out: &mut String, depth: usize) {
        while self.items.len() > depth {
            let it = self.items.pop().unwrap();
            out.push_str(&format!("</{it}></text:list>"));
        }
    }

    /// Up to `depth` lists open: the new ones with an item each, the last one `last`.
    fn open_to(&mut self, out: &mut String, depth: usize, style: &str, fresh_continue: bool, last: &'static str) {
        while self.items.len() < depth {
            out.push_str("<text:list");
            if self.items.is_empty() {
                at(out, "text:style-name", style);
                if fresh_continue {
                    at(out, "text:continue-numbering", "true");
                }
            }
            out.push('>');
            let it = if self.items.len() + 1 < depth { "text:list-item" } else { last };
            out.push_str(&format!("<{it}"));
            if self.items.len() + 1 < depth {
                out.push('>');
            }
            self.items.push(it);
        }
    }
}

struct W<'a> {
    doc: &'a Doc,
    sheet: &'a StyleSheet,
    orig: Option<&'a Orig>,
    set: Set,
    content: Autos,
    styles: Autos,
    /// Named styles and list styles made for this file (`office:styles`).
    named_new: Vec<String>,
    named_taken: HashSet<String>,
    /// Font face name by family, and the faces to declare.
    faces: HashMap<String, String>,
    new_faces: Vec<(String, String)>,
    /// List style name by list definition id (`u32::MAX - 1` and `u32::MAX`: the Editor's
    /// own numbers and bullets).
    list_names: HashMap<u32, String>,
    masters: Vec<MasterOut>,
    /// Pictures: the part name of each image already written; new parts.
    pics: HashMap<u64, String>,
    new_pics: Vec<(String, Vec<u8>)>,
    notes: (u32, u32),
    frames: u32,
    sections: u32,
    tables: u32,
    /// The page of the section being written (for table widths).
    page_w: f32,
    /// The Editor's standard style ids become LibreOffice's names (a file not from an ODT).
    map_names: bool,
    /// The first page's number, for the first paragraph written.
    page_number: Option<u32>,
    /// The ends each pair of markers still has (start, end): one alone is not written.
    pairs: HashMap<u64, (bool, bool)>,
    /// Text sections opened (from the file) and not closed yet.
    sect_open: usize,
    /// The style of the last list written.
    last_list: Option<String>,
    /// What came from another format and was written in ODF markup.
    conv: Converted,
}

/// Comments and changes from another format, as written (task 7.1).
#[derive(Default)]
struct Converted {
    n: u32,
    /// The DOCX comment id and the `office:name` given to its range.
    comments: HashMap<String, String>,
    /// A change's pair and its `text:change-id`.
    changes: HashMap<u64, String>,
    /// `text:changed-region` elements for `text:tracked-changes`.
    regions: String,
    /// A bookmark's pair and its name.
    marks: HashMap<u64, String>,
}

impl<'a> W<'a> {
    fn new(doc: &'a Doc, orig: Option<&'a Orig>) -> W<'a> {
        let mut w = W {
            doc,
            sheet: &doc.styles,
            orig,
            set: Set::Content,
            content: Autos::default(),
            styles: Autos::default(),
            named_new: Vec::new(),
            named_taken: HashSet::new(),
            faces: HashMap::new(),
            new_faces: Vec::new(),
            list_names: HashMap::new(),
            masters: Vec::new(),
            pics: HashMap::new(),
            new_pics: Vec::new(),
            notes: (0, 0),
            frames: 0,
            sections: 0,
            tables: 0,
            page_w: doc.page.width - doc.page.margin_left - doc.page.margin_right,
            map_names: orig.is_none(),
            page_number: (doc.page_num.start != 1).then_some(doc.page_num.start),
            pairs: HashMap::new(),
            sect_open: 0,
            last_list: None,
            conv: Converted::default(),
        };
        let mut pairs = HashMap::new();
        scan_pairs(&doc.paras, &mut pairs);
        for n in &doc.notes {
            if let Some(st) = &n.story {
                scan_pairs(&st.paras, &mut pairs);
            }
        }
        for (sec, _) in section_list(doc) {
            for st in [&sec.header.default, &sec.header.first, &sec.header.even, &sec.footer.default, &sec.footer.first, &sec.footer.even].into_iter().flatten() {
                scan_pairs(&st.paras, &mut pairs);
            }
        }
        w.pairs = pairs;
        if let Some(o) = orig {
            // Names already in the file's automatic styles stay theirs.
            let names = |root: Option<&Element>, out: &mut HashSet<String>| {
                if let Some(a) = root.and_then(|r| r.child("office:automatic-styles")) {
                    for e in a.elements() {
                        if let Some(n) = e.attr("style:name") {
                            out.insert(n.to_string());
                        }
                    }
                }
            };
            names(Some(&o.content.root), &mut w.content.taken);
            names(o.styles.as_ref().map(|d| &d.root), &mut w.styles.taken);
            // Named styles and list styles: one namespace with the automatic ones of both.
            for root in [Some(&o.content.root), o.styles.as_ref().map(|d| &d.root)].into_iter().flatten() {
                for part in ["office:styles", "office:automatic-styles"] {
                    if let Some(a) = root.child(part) {
                        for e in a.elements() {
                            if let Some(n) = e.attr("style:name") {
                                w.named_taken.insert(n.to_string());
                            }
                        }
                    }
                }
            }
            w.content.taken.extend(w.named_taken.iter().cloned());
            w.styles.taken.extend(w.named_taken.iter().cloned());
            for (name, family) in &o.st.fonts {
                w.faces.entry(family.clone()).or_insert_with(|| name.clone());
            }
            // List styles of the file keep their names.
            for d in &doc.lists {
                if let Some(s) = &d.source {
                    w.list_names.insert(d.id, if s == OUTLINE { OUTLINE.to_string() } else { s.clone() });
                }
            }
        }
        w
    }

    /// The ODF version written: 1.3, or the original's when it is newer (what came from it,
    /// kept as it was, may use that version's attributes).
    /// Raw XML from a file older than ODF 1.3, as 1.3 wants it: every `draw:id` with the
    /// `xml:id` that must go with it.
    fn upgraded<'x>(&self, xml: &'x str) -> std::borrow::Cow<'x, str> {
        let old = self.orig.is_some_and(|o| !matches!(o.content.root.attr("office:version"), Some("1.3" | "1.4")));
        if !old || !xml.contains(" draw:id=\"") {
            return std::borrow::Cow::Borrowed(xml);
        }
        let mut out = String::with_capacity(xml.len() + 32);
        let mut rest = xml;
        while let Some(i) = rest.find('<') {
            out.push_str(&rest[..i]);
            let end = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
            let tag = &rest[i..end];
            match tag.find(" draw:id=\"") {
                Some(a) if !tag.contains(" xml:id=\"") => {
                    let vs = a + 10;
                    let ve = tag[vs..].find('"').map(|e| vs + e).unwrap_or(vs);
                    out.push_str(&tag[..ve + 1]);
                    out.push_str(&format!(" xml:id=\"{}\"", &tag[vs..ve]));
                    out.push_str(&tag[ve + 1..]);
                }
                _ => out.push_str(tag),
            }
            rest = &rest[end..];
        }
        out.push_str(rest);
        std::borrow::Cow::Owned(out)
    }

    fn version(&self) -> &'static str {
        match self.orig.and_then(|o| o.content.root.attr("office:version")) {
            Some("1.4") => "1.4",
            _ => "1.3",
        }
    }

    fn autos(&mut self) -> &mut Autos {
        match self.set {
            Set::Content => &mut self.content,
            Set::Styles => &mut self.styles,
        }
    }

    /// The font face of a family, declared once.
    fn face(&mut self, family: &str) -> String {
        if let Some(n) = self.faces.get(family) {
            return n.clone();
        }
        let mut name = family.to_string();
        let used: HashSet<&String> = self.faces.values().collect();
        let mut k = 2;
        while used.contains(&name) {
            name = format!("{family}{k}");
            k += 1;
        }
        self.faces.insert(family.to_string(), name.clone());
        self.new_faces.push((name.clone(), family.to_string()));
        name
    }

    fn text_props(&mut self, c: &CharProps, residue: Option<&Rc<Residue>>, full: Option<&CharStyle>) -> String {
        let mut faces: Vec<String> = Vec::new();
        let mut attrs = text_attrs(c, &mut |f: &str| {
            faces.push(f.to_string());
            String::new()
        });
        // The faces, now that the closure no longer borrows.
        let mut fi = faces.into_iter();
        // A family the file gave by name (fo:font-family…) rather than by face goes back so.
        let direct = |k: &str, fam: &str| {
            let d = match k {
                "style:font-name" => "fo:font-family",
                "style:font-name-asian" => "style:font-family-asian",
                _ => "style:font-family-complex",
            };
            residue.and_then(|r| r.orig.iter().chain(&r.attrs).find(|(x, v)| x == d && v.trim_matches(|c| c == '\'' || c == '"') == fam).cloned())
        };
        let mut drop: Vec<String> = Vec::new();
        let mut by_name: Vec<(String, String)> = Vec::new();
        for (k, v) in attrs.iter_mut() {
            if k == "style:font-name" || k == "style:font-name-asian" || k == "style:font-name-complex" {
                if let Some(f) = fi.next() {
                    // The file's own face while it is of the same family.
                    let own = residue.and_then(|r| r.orig.iter().find(|(x, _)| x == k)).map(|(_, n)| n.clone()).filter(|n| self.orig.is_some_and(|o| o.st.fonts.get(n) == Some(&f)));
                    match (direct(k, &f), own) {
                        (Some(a), _) => {
                            drop.push(k.clone());
                            by_name.push(a);
                        }
                        (None, Some(n)) => *v = n,
                        (None, None) => *v = self.face(&f),
                    }
                }
            }
        }
        attrs.retain(|(k, _)| !drop.contains(k));
        attrs.extend(by_name);
        let mut inner = String::new();
        let pct = |k: &str, v: &str| k == "fo:font-size" && v.contains('%');
        let same = |k: &str, a: &str, b: &str| !pct(k, a) && !pct(k, b) && { let x = text_attr(k, a); !x.is_empty() && x == text_attr(k, b) };
        let holds = |k: &str, v: &str| {
            full.is_some_and(|f| {
                let x = text_attr(k, v);
                let mut g = f.clone();
                x.apply(&mut g);
                !pct(k, v) && !x.is_empty() && g == *f
            })
        };
        with_residue_as(&mut attrs, &mut inner, residue, &same, &holds);
        props_el("style:text-properties", &attrs, &inner)
    }

    fn para_props(&mut self, p: &ParaProps, full: &ParaStyle, residue: Option<&Rc<Residue>>, page_number: Option<u32>) -> String {
        let (mut attrs, tabs) = para_attrs(p, full);
        // The file's tab stops (with their kinds) while the positions are the same.
        let residue = odf(residue);
        let raw_tabs = residue.and_then(|r| r.elements.iter().find(|e| e.starts_with("<style:tab-stops")));
        let raw_pos = raw_tabs.and_then(|x| dom::parse(&format!("<x xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\">{x}</x>")).ok()).map(|d| {
            let mut v = Vec::new();
            if let Some(ts) = d.root.child("style:tab-stops") {
                for t in ts.children_named("style:tab-stop") {
                    v.push(t.attr("style:position").and_then(super::props::len).unwrap_or(0.0));
                }
            }
            v
        });
        let same = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.05);
        let mut inner = match (&tabs, raw_tabs, &raw_pos) {
            (Some(t), Some(raw), Some(rp)) if same(t, rp) => raw.clone(),
            (None, Some(raw), _) => raw.clone(),
            (Some(t), _, _) => tabs_el(t, p.tab_looks.as_ref()).to_xml(),
            _ => String::new(),
        };
        if let Some(n) = page_number {
            attrs.push(("style:page-number".into(), n.to_string()));
        }
        let res = residue.map(|r| Rc::new(Residue { elements: r.elements.iter().filter(|e| !e.starts_with("<style:tab-stops")).cloned().collect(), ..(**r).clone() }));
        let same = |k: &str, a: &str, b: &str| {
            let x = para_attr(k, a);
            !x.is_empty() && x == para_attr(k, b)
        };
        let holds = |k: &str, v: &str| {
            let x = para_attr(k, v);
            let mut g = full.clone();
            x.apply(&mut g);
            !x.is_empty() && g == *full
        };
        with_residue_as(&mut attrs, &mut inner, res.as_ref(), &same, &holds);
        props_el("style:paragraph-properties", &attrs, &inner)
    }

    // -----------------------------------------------------------------------------------------
    // Styles of paragraphs and characters.

    /// The named style a paragraph is written under: its own, or its role's.
    fn base_style(&self, ps: &ParaStyle) -> Option<String> {
        if let Some(s) = ps.style.as_deref() {
            if self.sheet.get(s).is_some() {
                return Some(s.to_string());
            }
        }
        let id = ps.role.style_id();
        if self.sheet.get(id).is_some() {
            return Some(id.to_string());
        }
        if ps.role != Role::Body && ps.style.is_none() {
            return self.sheet.styles.iter().find(|s| s.role == Some(ps.role) && s.kind == StyleKind::Paragraph).map(|s| s.id.clone());
        }
        None
    }

    /// The heading level of a paragraph (its style's outline level, or its role's).
    /// The list a paragraph with no label is in, as the file had it.
    fn in_list(&self, ps: &ParaStyle) -> Option<(u32, u8, bool)> {
        let (def, level, header) = ps.residue.as_ref()?.in_list?;
        self.doc.lists.iter().any(|l| l.id == def).then_some((def, level, header))
    }

    fn heading_level(&self, ps: &ParaStyle, base: Option<&str>) -> Option<u8> {
        if let Some(level) = file_heading(ps) {
            return level;
        }
        if let Some(b) = base {
            for s in self.sheet.chain(b).iter().rev() {
                if let Some(l) = s.outline {
                    return Some(l.clamp(1, 10));
                }
            }
        }
        ps.role.outline().map(|l| l as u8 + 1)
    }

    /// Opens a paragraph: `<text:p>` or `<text:h>` with its automatic style. Returns the
    /// element name, the named style and whether the characters' formatting went in the
    /// paragraph's style.
    fn para_open(&mut self, out: &mut String, p: &Para, ex: &Extra) -> (&'static str, Option<String>, Dom) {
        let mut ps = p.style.clone();
        // A divider (the impossible tab) becomes a line under an empty paragraph.
        if ps.tabs.contains(&RULE_TAB) {
            ps.tabs.retain(|t| *t != RULE_TAB);
            ps.borders = Some(Rc::new(ParaBorders { sides: [None, None, Some(Border::thin()), None], padding: [0.0; 4], between: None }));
        }
        let base = self.base_style(&ps);
        let (_, mut bps) = self.sheet.resolve(base.as_deref(), None);
        if let Some((l, f)) = ex.list_indent {
            bps.left_indent = l;
            bps.first_indent = f;
        }
        let pp = ParaProps::diff(&ps, &bps);
        // The characters: the most of the text's (with no character style) in the paragraph's
        // style, the others in spans.
        let mut groups: Vec<(CharProps, Option<Rc<Residue>>, usize, usize)> = Vec::new();
        let (cb0, _) = self.sheet.resolve(base.as_deref(), None);
        for (i, r) in p.runs.iter().enumerate() {
            if r.style.style.is_some() || is_marker(&r.style) {
                continue;
            }
            let d = CharProps::diff(&r.style, &cb0);
            match groups.iter_mut().find(|g| g.0 == d && g.1 == r.style.residue) {
                Some(g) => g.2 += r.len,
                None => groups.push((d, r.style.residue.clone(), r.len, i)),
            }
        }
        let mut dom = groups.into_iter().enumerate().max_by_key(|(k, g)| (g.2, usize::MAX - k)).map(|(_, g)| g);
        // The file's paragraph: its own characters, whatever the text has.
        if let Some(pc) = ps.residue.as_ref().and_then(|r| r.para_chars.clone()) {
            let i = p.runs.iter().position(|r| r.style.style.is_none() && !is_marker(&r.style) && r.style.residue == pc.1 && CharProps::diff(&r.style, &cb0) == pc.0);
            dom = match i {
                Some(i) => Some((pc.0.clone(), pc.1.clone(), 0, i)),
                None if pc.0.is_empty() && pc.1.is_none() => None,
                None => Some((pc.0.clone(), pc.1.clone(), 0, usize::MAX)),
            };
        }
        let mut inner = self.para_props(&pp, &ps, ps.residue.as_ref(), ex.page_number);
        if let Some((c, r, _, i)) = &dom {
            let full = match p.runs.get(*i) {
                Some(run) => run.style.clone(),
                None => {
                    let mut f = cb0.clone();
                    c.apply(&mut f);
                    Rc::new(f)
                }
            };
            inner.push_str(&self.text_props(c, r.as_ref(), Some(&full)));
        }
        let dom = dom.map(|(c, r, _, _)| (c, r));
        let parent = base.as_deref().map(|x| odf_name(x, self.map_names));
        // The file's other attributes; its list style only while in that list.
        let mut extra = String::new();
        if let Some(r) = odf(ps.residue.as_ref()) {
            for (k, v) in &r.style_attrs {
                if k != "style:list-style-name" || ex.list_name.as_deref() == Some(v.as_str()) {
                    at(&mut extra, k, v);
                }
            }
        }
        let style = if inner.is_empty() && ex.master.is_none() && extra.is_empty() {
            parent.clone()
        } else {
            let mut a = String::new();
            if let Some(pn) = &parent {
                at(&mut a, "style:parent-style-name", pn);
            }
            if let Some(m) = &ex.master {
                at(&mut a, "style:master-page-name", m);
            }
            a.push_str(&extra);
            let prefix = if self.set == Set::Content { "GP" } else { "GMP" };
            Some(self.autos().style(prefix, "paragraph", &a, &inner))
        };
        let name = if ex.heading.is_some() { "text:h" } else { "text:p" };
        out.push('<');
        out.push_str(name);
        if let Some(s) = &style {
            at(out, "text:style-name", s);
        }
        if let Some(l) = ex.heading {
            at(out, "text:outline-level", &l.to_string());
            if ex.list_header {
                at(out, "text:is-list-header", "true");
            }
        }
        out.push('>');
        (name, base, dom)
    }

    /// A whole paragraph.
    fn paragraph(&mut self, out: &mut String, p: &Para, ex: &Extra) {
        let (name, base, dom) = self.para_open(out, p, ex);
        self.inline(out, p, base.as_deref(), &dom);
        out.push_str("</");
        out.push_str(name);
        out.push('>');
    }

    /// The text of a paragraph: spans, links, white space, notes, fields, frames and the
    /// preserved items.
    fn inline(&mut self, out: &mut String, p: &Para, base: Option<&str>, dom: &Dom) {
        let (cb0, _) = self.sheet.resolve(base, None);
        let mut space = true;
        let mut link: Option<Rc<str>> = None;
        let mut pos = 0;
        for r in &p.runs {
            let text = &p.text[pos..(pos + r.len).min(p.text.len())];
            pos += r.len;
            if text.is_empty() {
                continue;
            }
            let st = &r.style;
            if st.link != link {
                if link.is_some() {
                    out.push_str("</text:a>");
                }
                if let Some(h) = &st.link {
                    out.push_str("<text:a xlink:type=\"simple\"");
                    at(out, "xlink:href", h);
                    out.push('>');
                }
                link = st.link.clone();
            }
            let mine = st.style.is_none() && dom.as_ref().is_some_and(|(c, r)| *r == st.residue && CharProps::diff(st, &cb0) == *c);
            let span = if mine || (is_marker(st) && text.chars().all(|c| c == NOTE_CHAR)) { None } else { self.span_style(st, base, dom.as_ref().map(|d| &d.0)) };
            if let Some(s) = &span {
                out.push_str("<text:span");
                at(out, "text:style-name", s);
                out.push('>');
            }
            let mut spaces = 0usize;
            let flush = |out: &mut String, spaces: &mut usize, space: &mut bool| {
                if *spaces == 0 {
                    return;
                }
                let mut n = *spaces;
                if !*space {
                    out.push(' ');
                    n -= 1;
                    *space = true;
                }
                if n > 0 {
                    out.push_str("<text:s");
                    if n > 1 {
                        at(out, "text:c", &n.to_string());
                    }
                    out.push_str("/>");
                    *space = false;
                }
                *spaces = 0;
            };
            let mut plain = String::new();
            for c in text.chars() {
                if c == ' ' {
                    escape_text(&plain, out);
                    plain.clear();
                    spaces += 1;
                    continue;
                }
                if spaces > 0 {
                    escape_text(&plain, out);
                    plain.clear();
                    flush(out, &mut spaces, &mut space);
                }
                match c {
                    '\t' => {
                        escape_text(&plain, out);
                        plain.clear();
                        out.push_str("<text:tab/>");
                        space = false;
                    }
                    LINE_BREAK | '\n' | '\r' => {
                        escape_text(&plain, out);
                        plain.clear();
                        out.push_str("<text:line-break/>");
                        space = true;
                    }
                    NOTE_CHAR => {
                        escape_text(&plain, out);
                        plain.clear();
                        self.object(out, st);
                        space = false;
                    }
                    _ => {
                        plain.push(c);
                        space = false;
                    }
                }
            }
            escape_text(&plain, out);
            flush(out, &mut spaces, &mut space);
            if span.is_some() {
                out.push_str("</text:span>");
            }
        }
        if link.is_some() {
            out.push_str("</text:a>");
        }
    }

    /// The style of a span: none, its named character style, or an automatic one.
    fn span_style(&mut self, st: &CharStyle, base: Option<&str>, para: Option<&CharProps>) -> Option<String> {
        let (mut cb, _) = self.sheet.resolve(base, st.style.as_deref());
        // Over the paragraph's own characters, then the character style's.
        if let Some(pc) = para.filter(|c| !c.is_empty()) {
            cb = self.sheet.resolve(base, None).0;
            pc.apply(&mut cb);
            if let Some(cs) = st.style.as_deref() {
                for d in self.sheet.chain(cs) {
                    d.chars.apply(&mut cb);
                }
            }
        }
        let d = CharProps::diff(st, &cb);
        let named = st.style.as_deref().filter(|s| self.sheet.get(s).is_some()).map(|x| odf_name(x, self.map_names));
        if d.is_empty() && st.residue.is_none() {
            return named;
        }
        let inner = self.text_props(&d, st.residue.as_ref(), Some(st));
        if inner.is_empty() {
            return named;
        }
        let mut a = String::new();
        if let Some(n) = &named {
            at(&mut a, "style:parent-style-name", n);
        }
        let prefix = if self.set == Set::Content { "GT" } else { "GMT" };
        Some(self.autos().style(prefix, "text", &a, &inner))
    }

    /// What an object character stands for.
    fn object(&mut self, out: &mut String, st: &CharStyle) {
        if let Some(id) = st.note {
            self.note(out, id);
        } else if let Some(img) = &st.image {
            self.image(out, img);
        } else if let Some(f) = &st.field {
            match &f.foreign {
                Some(x) if !x.xml.is_empty() && x.format == Format::Odt => out.push_str(&x.xml),
                _ => match f.kind {
                    FieldKind::Page => {
                        out.push_str("<text:page-number text:select-page=\"current\">");
                        escape_text(if f.result.is_empty() { "1" } else { &f.result }, out);
                        out.push_str("</text:page-number>");
                    }
                    FieldKind::NumPages => {
                        out.push_str("<text:page-count>");
                        escape_text(if f.result.is_empty() { "1" } else { &f.result }, out);
                        out.push_str("</text:page-count>");
                    }
                    FieldKind::Date => {
                        out.push_str("<text:date>");
                        escape_text(&f.result, out);
                        out.push_str("</text:date>");
                    }
                    FieldKind::Title => {
                        out.push_str("<text:title>");
                        escape_text(&f.result, out);
                        out.push_str("</text:title>");
                    }
                    FieldKind::Other => escape_text(&f.result, out),
                },
            }
        } else if section_mark(st).is_some() {
            // Written around the blocks.
        } else if let Some(f) = &st.foreign {
            // A marker whose other end was deleted goes too (a comment stays, on its point).
            if let Some((pid, edge)) = f.pair {
                let (s, e) = self.pairs.get(&pid).copied().unwrap_or((false, false));
                let alone = match edge {
                    Edge::Start => !e && f.kind != crate::preserve::ForeignKind::Comment,
                    Edge::End => !s,
                };
                if alone {
                    return;
                }
            }
            if f.format != Format::Odt {
                self.converted(out, f);
                return;
            }
            // The ends of an index belong to the block written whole; never in a line.
            if !f.xml.is_empty() && !INDEXES.iter().any(|i| f.xml.starts_with(i)) {
                out.push_str(&self.upgraded(&f.xml));
            }
        }
    }

    /// Something read from another format: a comment, a tracked change or a text box in ODF
    /// markup; anything else as the text it shows (task 7.1).
    fn converted(&mut self, out: &mut String, f: &Foreign) {
        use crate::office::convert as cv;
        use crate::preserve::{AnnotationKind, ForeignKind};
        let now = now_iso();
        // The list of changes is in content.xml: a change in a header or footer stays as its
        // text (an insertion) or goes (a deletion).
        if f.kind == ForeignKind::TrackedChange && self.set != Set::Content {
            return;
        }
        match (&f.kind, f.note.as_deref()) {
            (ForeignKind::Comment, Some(a)) => {
                let key = cv::xml_attr(&f.xml, "w:id").unwrap_or_default().to_string();
                match f.pair.map(|p| p.1) {
                    Some(Edge::Start) => {
                        self.conv.n += 1;
                        let name = format!("__Glove_Comment_{}", self.conv.n);
                        out.push_str(&cv::odf_annotation(Some(&name), a, &now));
                        self.conv.comments.insert(key, name);
                    }
                    Some(Edge::End) => {
                        if let Some(name) = self.conv.comments.get(&key) {
                            out.push_str(&format!("<office:annotation-end office:name=\"{name}\"/>"));
                        }
                    }
                    // The reference: the comment itself unless its range already gave it.
                    None => {
                        if !self.conv.comments.contains_key(&key) {
                            out.push_str(&cv::odf_annotation(None, a, &now));
                        }
                    }
                }
            }
            (ForeignKind::TrackedChange, Some(a)) if a.kind == AnnotationKind::Insertion => match f.pair {
                Some((pid, Edge::Start)) => {
                    self.conv.n += 1;
                    let id = format!("ctGlove{}", self.conv.n);
                    self.conv.regions.push_str(&cv::odf_region(&id, a, &now));
                    out.push_str(&format!("<text:change-start text:change-id=\"{id}\"/>"));
                    self.conv.changes.insert(pid, id);
                }
                Some((pid, Edge::End)) => {
                    if let Some(id) = self.conv.changes.get(&pid) {
                        out.push_str(&format!("<text:change-end text:change-id=\"{id}\"/>"));
                    }
                }
                None => {}
            },
            (ForeignKind::TrackedChange, Some(a)) if a.kind == AnnotationKind::Deletion => {
                self.conv.n += 1;
                let id = format!("ctGlove{}", self.conv.n);
                self.conv.regions.push_str(&cv::odf_region(&id, a, &now));
                out.push_str(&format!("<text:change text:change-id=\"{id}\"/>"));
            }
            (ForeignKind::Bookmark, _) => match f.pair {
                Some((pid, Edge::Start)) => {
                    if let Some(name) = cv::xml_attr(&f.xml, "w:name") {
                        out.push_str(&format!("<text:bookmark-start text:name=\"{name}\"/>"));
                        self.conv.marks.insert(pid, name.to_string());
                    }
                }
                Some((pid, Edge::End)) => {
                    if let Some(name) = self.conv.marks.get(&pid) {
                        out.push_str(&format!("<text:bookmark-end text:name=\"{name}\"/>"));
                    }
                }
                None => {}
            },
            (ForeignKind::TextBox, _) if f.story.is_some() => self.text_box(out, f),
            // A rectangle or an ellipse from a DOCX.
            (ForeignKind::Shape, _) if f.look.is_some() && f.frame.is_some() => self.text_box(out, f),
            _ => {
                if let Some(t) = f.shown.as_deref().filter(|t| !t.is_empty()) {
                    escape_text(t, out);
                }
            }
        }
    }

    fn note(&mut self, out: &mut String, id: u32) {
        let doc = self.doc;
        let Some(n) = doc.notes.iter().find(|n| n.id == id) else { return };
        let k = if n.endnote {
            self.notes.1 += 1;
            self.notes.1
        } else {
            self.notes.0 += 1;
            self.notes.0
        };
        let (class, prefix, style) = if n.endnote { ("endnote", "edn", "Endnote") } else { ("footnote", "ftn", "Footnote") };
        out.push_str("<text:note");
        at(out, "text:id", &format!("{prefix}{k}"));
        at(out, "text:note-class", class);
        out.push_str("><text:note-citation>");
        out.push_str(&k.to_string());
        out.push_str("</text:note-citation><text:note-body>");
        match n.story.as_ref().filter(|s| s.plain_text() == n.text) {
            Some(s) => {
                let paras = s.paras.clone();
                self.blocks(out, &paras, None, None);
            }
            None => {
                let st = self.sheet.get(style).map(|_| odf_name(style, self.map_names));
                for line in n.text.split('\n') {
                    out.push_str("<text:p");
                    if let Some(s) = &st {
                        at(out, "text:style-name", s);
                    }
                    out.push('>');
                    escape_text(line, out);
                    out.push_str("</text:p>");
                }
            }
        }
        out.push_str("</text:note-body></text:note>");
    }

    fn picture(&mut self, img: &Image) -> String {
        if let Some(n) = self.pics.get(&img.data.id) {
            return n.clone();
        }
        let bytes = &img.data.bytes;
        let found = self.orig.and_then(|o| o.pkg.parts.iter().find(|p| p.name.starts_with("Pictures/") && p.data == *bytes).map(|p| p.name.clone()));
        let name = found.unwrap_or_else(|| {
            let n = format!("Pictures/glove-{}.{}", img.data.id, if img.data.jpeg { "jpg" } else { "png" });
            self.new_pics.push((n.clone(), bytes.clone()));
            n
        });
        self.pics.insert(img.data.id, name.clone());
        name
    }

    fn image(&mut self, out: &mut String, img: &Image) {
        let href = self.picture(img);
        // Unchanged since it was read: the frame as it was (its name, description, style).
        if let Some(f) = &img.frame {
            if (f.1 - img.w).abs() < 0.01 && (f.2 - img.h).abs() < 0.01 && f.3 == img.anchor && f.0.contains(&format!("\"{href}\"")) {
                out.push_str(&f.0);
                return;
            }
        }
        self.frames += 1;
        let (g, anchor_type) = frame_props(&img.anchor, "");
        let style = self.autos().style("GFr", "graphic", "", &g);
        out.push_str("<draw:frame");
        at(out, "draw:style-name", &style);
        at(out, "draw:name", &format!("Glove Image {}", self.frames));
        at(out, "text:anchor-type", anchor_type);
        if let Some(a) = &img.anchor {
            at(out, "svg:x", &odf_cm(a.x));
            at(out, "svg:y", &odf_cm(a.y));
        }
        at(out, "svg:width", &odf_cm(img.w));
        at(out, "svg:height", &odf_cm(img.h));
        at(out, "draw:z-index", &self.frames.to_string());
        out.push_str("><draw:image xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"");
        at(out, "xlink:href", &href);
        at(out, "draw:mime-type", if img.data.jpeg { "image/jpeg" } else { "image/png" });
        out.push_str("/></draw:frame>");
    }

    /// A text box read from a DOCX: a frame with its paragraphs, where the box was.
    fn text_box(&mut self, out: &mut String, f: &Foreign) {
        self.frames += 1;
        let (w, h) = crate::office::convert::textbox_size(f);
        let anchor = f.frame.as_ref().and_then(|x| x.2.clone()).filter(|_| f.inline_size.is_none());
        let look = f.look.as_deref().cloned().unwrap_or_default();
        let mut extra = format!(" fo:border=\"{}\"", look.line.as_ref().map_or("0.5pt solid #000000".into(), border));
        match look.fill {
            Some(c) if c[3] != 0 => extra.push_str(&format!(" draw:fill=\"solid\" draw:fill-color=\"{0}\" fo:background-color=\"{0}\"", hex(c))),
            _ => extra.push_str(" draw:fill=\"none\" fo:background-color=\"transparent\""),
        }
        match look.inset {
            Some(i) => {
                for (k, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                    extra.push_str(&format!(" fo:padding-{side}=\"{}\"", odf_cm(i[k])));
                }
            }
            None => extra.push_str(" fo:padding=\"0.1cm\""),
        }
        // A shape, or a box that is not a rectangle: a custom shape, with its line as a stroke.
        let geom = match look.geom {
            _ if f.kind == crate::preserve::ForeignKind::TextBox && look.geom == crate::preserve::Geom::Rect => None,
            crate::preserve::Geom::Rect => Some("rectangle"),
            crate::preserve::Geom::RoundRect => Some("round-rectangle"),
            crate::preserve::Geom::Ellipse => Some("ellipse"),
        };
        if let Some(kind) = geom {
            let mut extra = match &look.line {
                Some(b) if b.visible() => format!(" draw:stroke=\"solid\" svg:stroke-width=\"{}\" svg:stroke-color=\"{}\"", odf_cm(b.width), hex(b.color)),
                Some(_) => " draw:stroke=\"none\"".to_string(),
                None => " draw:stroke=\"solid\" svg:stroke-color=\"#000000\"".to_string(),
            };
            match look.fill {
                Some(c) if c[3] != 0 => extra.push_str(&format!(" draw:fill=\"solid\" draw:fill-color=\"{}\"", hex(c))),
                _ => extra.push_str(" draw:fill=\"none\""),
            }
            if let Some(i) = look.inset {
                for (k, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                    extra.push_str(&format!(" fo:padding-{side}=\"{}\"", odf_cm(i[k])));
                }
            }
            extra.push_str(" draw:textarea-vertical-align=\"top\"");
            let (g, anchor_type) = frame_props(&anchor, &extra);
            let style = self.autos().style("GSh", "graphic", "", &g);
            out.push_str("<draw:custom-shape");
            at(out, "draw:style-name", &style);
            at(out, "draw:name", &format!("Glove Shape {}", self.frames));
            at(out, "text:anchor-type", anchor_type);
            if let Some(a) = &anchor {
                at(out, "svg:x", &odf_cm(a.x));
                at(out, "svg:y", &odf_cm(a.y));
            }
            at(out, "svg:width", &odf_cm(w));
            at(out, "svg:height", &odf_cm(h));
            at(out, "draw:z-index", &self.frames.to_string());
            out.push('>');
            let paras = f.story.as_ref().map(|s| s.paras.clone()).unwrap_or_default();
            if !paras.is_empty() {
                self.blocks(out, &paras, None, None);
            }
            out.push_str(&format!("<draw:enhanced-geometry svg:viewBox=\"0 0 21600 21600\" draw:type=\"{kind}\"/></draw:custom-shape>"));
            return;
        }
        let (g, anchor_type) = frame_props(&anchor, &extra);
        let style = self.autos().style("GFr", "graphic", "", &g);
        out.push_str("<draw:frame");
        at(out, "draw:style-name", &style);
        at(out, "draw:name", &format!("Glove Text Box {}", self.frames));
        at(out, "text:anchor-type", anchor_type);
        if let Some(a) = &anchor {
            at(out, "svg:x", &odf_cm(a.x));
            at(out, "svg:y", &odf_cm(a.y));
        }
        at(out, "svg:width", &odf_cm(w));
        at(out, "svg:height", &odf_cm(h));
        at(out, "draw:z-index", &self.frames.to_string());
        out.push_str("><draw:text-box>");
        let paras = f.story.as_ref().map(|s| s.paras.clone()).unwrap_or_default();
        if paras.is_empty() {
            out.push_str("<text:p/>");
        } else {
            self.blocks(out, &paras, None, None);
        }
        out.push_str("</draw:text-box></draw:frame>");
    }

    // -----------------------------------------------------------------------------------------
    // Blocks: paragraphs, lists, tables, indexes and preserved blocks.

    /// The list style of a list definition (the Editor's own lists: `None`).
    fn list_style(&mut self, def: Option<u32>, numbered: bool) -> (String, ListDef) {
        let key = def.unwrap_or(if numbered { u32::MAX } else { u32::MAX - 1 });
        let d = match def.and_then(|id| self.doc.lists.iter().find(|l| l.id == id)) {
            Some(d) => d.clone(),
            None if numbered => ListDef::numbered(0),
            None => ListDef::bullets(0),
        };
        if let Some(n) = self.list_names.get(&key) {
            return (n.clone(), d);
        }
        let mut name = String::from("GL1");
        let mut k = 1;
        while self.named_taken.contains(&name) {
            k += 1;
            name = format!("GL{k}");
        }
        self.named_taken.insert(name.clone());
        let xml = self.list_xml(&name, &d, false);
        self.named_new.push(xml);
        self.list_names.insert(key, name.clone());
        (name, d)
    }

    /// A list definition as `text:list-style` (or the headings' `text:outline-style`).
    fn list_xml(&mut self, name: &str, d: &ListDef, outline: bool) -> String {
        let (root, number_el) = if outline { ("text:outline-style", "text:outline-level-style") } else { ("text:list-style", "text:list-level-style-number") };
        let mut s = format!("<{root}");
        at(&mut s, "style:name", name);
        s.push('>');
        for (i, lv) in d.levels.iter().enumerate().take(10) {
            let level = (i + 1).to_string();
            let bullet = lv.format == NumFormat::Bullet && !outline;
            if bullet {
                s.push_str("<text:list-level-style-bullet");
                at(&mut s, "text:level", &level);
                at(&mut s, "text:bullet-char", lv.text.chars().next().map(String::from).as_deref().unwrap_or("•"));
                s.push('>');
            } else {
                s.push('<');
                s.push_str(number_el);
                at(&mut s, "text:level", &level);
                let (prefix, shown, suffix) = split_label(&lv.text);
                if !prefix.is_empty() {
                    at(&mut s, "style:num-prefix", &prefix);
                }
                if !suffix.is_empty() {
                    at(&mut s, "style:num-suffix", &suffix);
                }
                at(&mut s, "style:num-format", num_format(lv.format));
                if shown > 1 {
                    at(&mut s, "text:display-levels", &shown.to_string());
                }
                if lv.start != 1 {
                    at(&mut s, "text:start-value", &lv.start.to_string());
                }
                s.push('>');
            }
            s.push_str("<style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment");
            at(&mut s, "text:label-followed-by", match lv.suffix { Suffix::Tab => "listtab", Suffix::Space => "space", Suffix::Nothing => "nothing" });
            if lv.suffix == Suffix::Tab {
                at(&mut s, "text:list-tab-stop-position", &odf_cm(lv.indent));
            }
            at(&mut s, "fo:text-indent", &odf_cm(-lv.hanging));
            at(&mut s, "fo:margin-left", &odf_cm(lv.indent));
            s.push_str("/></style:list-level-properties>");
            if bullet {
                if let Some(f) = &lv.font {
                    let face = self.face(f);
                    s.push_str("<style:text-properties");
                    at(&mut s, "style:font-name", &face);
                    s.push_str("/>");
                }
                s.push_str("</text:list-level-style-bullet>");
            } else {
                s.push_str(&format!("</{number_el}>"));
            }
        }
        s.push_str(&format!("</{root}>"));
        s
    }

    /// Paragraphs as blocks. `in_table`: the table whose cell they are in (its paragraphs make
    /// sections). `master`: the master page the first block begins.
    fn blocks(&mut self, out: &mut String, paras: &[Para], in_table: Option<u32>, mut master: Option<String>) {
        let doc = self.doc;
        let mut lists = ListState::default();
        let mut i = 0;
        // The ends of text sections, written before the next block.
        let mut ends: Vec<String> = Vec::new();
        while i < paras.len() {
            let p = &paras[i];
            if !ends.is_empty() {
                close_lists(out, &mut lists);
                for e in ends.drain(..) {
                    if self.sect_open > 0 {
                        self.sect_open -= 1;
                        out.push_str(&e);
                    }
                }
            }
            if in_table.is_none() && p.style.cell.is_none() {
                for r in &p.runs {
                    if let Some((pid, Edge::Start, xml)) = section_mark(&r.style) {
                        if self.pairs.get(&pid).is_some_and(|e| e.0 && e.1) {
                            close_lists(out, &mut lists);
                            out.push_str(xml);
                            self.sect_open += 1;
                        }
                    }
                }
            }
            // This paragraph's (or the index's last one's) section ends.
            let last = index_start(p).and_then(|(pid, _)| (i..paras.len()).find(|&j| has_end(&paras[j], pid))).unwrap_or(i);
            if in_table.is_none() && paras[last].style.cell.is_none() {
                for r in &paras[last].runs {
                    if let Some((pid, Edge::End, xml)) = section_mark(&r.style) {
                        if self.pairs.get(&pid).is_some_and(|e| e.0 && e.1) {
                            ends.push(xml.to_string());
                        }
                    }
                }
            }
            // A table: every paragraph of its cells.
            if let Some(c) = p.style.cell.filter(|c| Some(c.table) != in_table) {
                close_lists(out, &mut lists);
                let mut j = i;
                while j < paras.len() && paras[j].style.cell.is_some_and(|x| x.table == c.table) {
                    j += 1;
                }
                self.table(out, &paras[i..j], c.table, master.take());
                i = j;
                continue;
            }
            // An index, written whole as it came.
            if let Some((pid, xml)) = index_start(p) {
                if let Some(j) = (i..paras.len()).find(|&j| has_end(&paras[j], pid)) {
                    close_lists(out, &mut lists);
                    out.push_str(xml);
                    i = j + 1;
                    continue;
                }
            }
            if let Some(f) = &p.style.foreign {
                close_lists(out, &mut lists);
                if f.format == Format::Odt {
                    out.push_str(&self.upgraded(&f.xml));
                } else if let Some(t) = f.shown.as_deref().filter(|t| !t.is_empty()) {
                    // A block from another format: the text it shows, if any.
                    out.push_str("<text:p>");
                    escape_text(t, out);
                    out.push_str("</text:p>");
                }
                i += 1;
                continue;
            }
            let page_number = if self.set == Set::Content && in_table.is_none() { self.page_number.take() } else { None };
            let mut ex = Extra { master: master.take(), page_number, ..Extra::default() };
            let base = self.base_style(&p.style);
            let outline_def = doc.lists.iter().find(|l| l.source.as_deref() == Some(OUTLINE));
            match p.style.list {
                Some(l) if l.def.is_some() && l.def == outline_def.map(|d| d.id) => {
                    // A numbered heading: the outline gives the number.
                    close_lists(out, &mut lists);
                    let lv = outline_def.unwrap().level(l.level);
                    ex.heading = Some(l.level + 1);
                    ex.list_indent = Some((lv.indent, -lv.hanging));
                    self.paragraph(out, p, &ex);
                }
                Some(l) => {
                    let (name, def) = self.list_style(l.def, l.numbered);
                    let lv = def.level(l.level);
                    ex.list_indent = Some((lv.indent, -lv.hanging));
                    ex.list_name = Some(name.clone());
                    ex.heading = match file_heading(&p.style) {
                        Some(level) => level,
                        None => self.heading_level(&p.style, base.as_deref()).filter(|_| matches!(p.style.role, Role::Chapter | Role::Section | Role::Subsection)),
                    };
                    let level = l.level as usize;
                    let def_start = def.levels.first().map(|l| l.start).unwrap_or(1);
                    if lists.style.as_deref() != Some(name.as_str()) {
                        close_lists(out, &mut lists);
                    }
                    let fresh = lists.items.is_empty();
                    lists.close_to(out, level + 1);
                    let start_value;
                    if lists.items.len() == level + 1 {
                        let it = lists.items[level];
                        out.push_str(&format!("</{it}><text:list-item"));
                        lists.items[level] = "text:list-item";
                        start_value = l.start;
                    } else {
                        lists.open_to(out, level + 1, &name, fresh && l.start.is_none(), "text:list-item");
                        // A list that starts over right after one of the same style says so.
                        let restart = self.last_list.as_deref() == Some(name.as_str());
                        start_value = if fresh && level == 0 { l.start.filter(|s| *s != def_start || restart) } else { l.start };
                    }
                    if let Some(s) = start_value {
                        at(out, "text:start-value", &s.to_string());
                    }
                    out.push('>');
                    self.last_list = Some(name.clone());
                    lists.style = Some(name);
                    self.paragraph(out, p, &ex);
                }
                None if self.in_list(&p.style).is_some() => {
                    // In a list with no label: its header, or more of an item.
                    let (def, level, header) = p.style.residue.as_ref().and_then(|r| r.in_list).unwrap();
                    let (name, d) = self.list_style(Some(def), true);
                    let level = level as usize;
                    ex.list_indent = Some((d.level(level as u8).indent, 0.0));
                    ex.list_name = Some(name.clone());
                    ex.heading = file_heading(&p.style).flatten();
                    if lists.style.as_deref() != Some(name.as_str()) {
                        close_lists(out, &mut lists);
                    }
                    lists.close_to(out, level + 1);
                    if lists.items.len() == level + 1 {
                        // A header only begins a list: after an item, it goes on in it.
                    } else {
                        let fresh = lists.items.is_empty();
                        lists.open_to(out, level + 1, &name, fresh, if header { "text:list-header" } else { "text:list-item" });
                        out.push('>');
                    }
                    lists.style = Some(name);
                    self.paragraph(out, p, &ex);
                }
                None => {
                    close_lists(out, &mut lists);
                    if let Some(level) = self.heading_level(&p.style, base.as_deref()) {
                        ex.heading = Some(level);
                        // Not numbered here though the outline numbers its level.
                        ex.list_header = outline_def.is_some_and(|d| d.level(level - 1).format != NumFormat::None);
                    }
                    self.paragraph(out, p, &ex);
                }
            }
            i += 1;
        }
        close_lists(out, &mut lists);
        for e in ends {
            if self.sect_open > 0 {
                self.sect_open -= 1;
                out.push_str(&e);
            }
        }
    }

    fn table(&mut self, out: &mut String, paras: &[Para], id: u32, master: Option<String>) {
        let props: TableProps = self.doc.tables.get(&id).cloned().unwrap_or_default();
        self.tables += 1;
        // The cells, in order, with their paragraphs.
        let mut cells: Vec<(crate::rich::Cell, Vec<Para>)> = Vec::new();
        for p in paras {
            let c = p.style.cell.unwrap();
            match cells.iter_mut().find(|(x, _)| x.row == c.row && x.col == c.col) {
                Some((_, v)) => v.push(p.clone()),
                None => cells.push((c, vec![p.clone()])),
            }
        }
        let rows = cells.iter().map(|(c, _)| c.row as usize + 1).max().unwrap_or(1);
        let cols = cells.iter().map(|(c, _)| c.col as usize + c.span.max(1) as usize).max().unwrap_or(1).max(props.widths.len());
        // The table's style.
        let width = props.width.unwrap_or(self.page_w).max(10.0);
        let mut ta: Vec<(String, String)> = Vec::new();
        match props.width {
            None => ta.push(("table:align".into(), "margins".into())),
            Some(w) => {
                ta.push(("style:width".into(), odf_cm(w)));
                ta.push(("table:align".into(), match props.align { Align::Center => "center", Align::Right => "right", _ => "left" }.into()));
                if props.align == Align::Left && props.indent.abs() > 0.01 {
                    ta.push(("fo:margin-left".into(), odf_cm(props.indent)));
                }
            }
        }
        let mut tin = String::new();
        let same = |k: &str, a: &str, b: &str| k != "table:align" && super::props::len(a).zip(super::props::len(b)).is_some_and(|(x, y)| (x - y).abs() < 0.05);
        with_residue_as(&mut ta, &mut tin, props.props_residue.as_ref(), &same, &|_, _| false);
        let tp = props_el("style:table-properties", &ta, &tin);
        let mut a = String::new();
        if let Some(m) = &master {
            at(&mut a, "style:master-page-name", m);
        }
        let tstyle = self.autos().style("GTab", "table", &a, &tp);
        out.push_str("<table:table");
        let mut named = false;
        if let Some(r) = odf(props.residue.as_ref()) {
            for (k, v) in &r.attrs {
                named |= k == "table:name";
                at(out, k, v);
            }
        }
        if !named {
            at(out, "table:name", &format!("Table{}", self.tables));
        }
        at(out, "table:style-name", &tstyle);
        out.push('>');
        for c in 0..cols {
            let frac = props.widths.get(c).copied().unwrap_or(1.0 / cols as f32);
            let mut cp = String::from("<style:table-column-properties");
            at(&mut cp, "style:column-width", &odf_cm(width * frac));
            if props.width.is_none() {
                at(&mut cp, "style:rel-column-width", &format!("{}*", (frac * 65535.0).round().max(1.0) as i64));
            }
            cp.push_str("/>");
            let cs = self.autos().style("GTab", "table-column", "", &cp);
            out.push_str("<table:table-column");
            at(out, "table:style-name", &cs);
            out.push_str("/>");
        }
        let get = |r: usize, c: usize| cells.iter().find(|(x, _)| x.row as usize == r && x.col as usize == c);
        let mut in_header = false;
        for r in 0..rows {
            let rp: RowProps = props.rows.get(r).cloned().unwrap_or_default();
            if rp.header && r == 0 {
                out.push_str("<table:table-header-rows>");
                in_header = true;
            } else if in_header && !rp.header {
                out.push_str("</table:table-header-rows>");
                in_header = false;
            }
            out.push_str("<table:table-row");
            let mut ra: Vec<(String, String)> = Vec::new();
            if let Some(h) = rp.height {
                ra.push((if rp.exact { "style:row-height" } else { "style:min-row-height" }.into(), odf_cm(h)));
            }
            if rp.cant_split {
                ra.push(("fo:keep-together".into(), "always".into()));
            }
            let mut rin = String::new();
            let same = |_: &str, a: &str, b: &str| super::props::len(a).zip(super::props::len(b)).is_some_and(|(x, y)| (x - y).abs() < 0.05);
            let cant = rp.cant_split;
            with_residue_as(&mut ra, &mut rin, rp.residue.as_ref(), &same, &|k, v| k == "fo:keep-together" && (v == "always") == cant);
            if !ra.is_empty() || !rin.is_empty() {
                let s = props_el("style:table-row-properties", &ra, &rin);
                let rs = self.autos().style("GTab", "table-row", "", &s);
                at(out, "table:style-name", &rs);
            }
            out.push('>');
            let mut c = 0;
            while c < cols {
                match get(r, c) {
                    Some((cell, _)) if cell.vmerge == VMerge::Continue => {
                        for _ in 0..cell.span.max(1) {
                            out.push_str("<table:covered-table-cell/>");
                        }
                        c += cell.span.max(1) as usize;
                    }
                    Some((cell, ps)) => {
                        let span = cell.span.max(1) as usize;
                        let mut rspan = 1;
                        if cell.vmerge == VMerge::Start {
                            while get(r + rspan, c).is_some_and(|(x, _)| x.vmerge == VMerge::Continue) {
                                rspan += 1;
                            }
                        }
                        let cp = props.cells.get(&(r as u16, c as u16)).cloned().unwrap_or_default();
                        let style = self.cell_style(&cp, props.borders);
                        out.push_str("<table:table-cell");
                        if let Some(s) = &style {
                            at(out, "table:style-name", s);
                        }
                        if span > 1 {
                            at(out, "table:number-columns-spanned", &span.to_string());
                        }
                        if rspan > 1 {
                            at(out, "table:number-rows-spanned", &rspan.to_string());
                        }
                        match cp.value.as_ref().filter(|v| v.0 == super::body::cell_text(ps)) {
                            Some(v) => {
                                for (k, x) in &v.1 {
                                    at(out, k, x);
                                }
                            }
                            None => at(out, "office:value-type", "string"),
                        }
                        out.push('>');
                        let ps = ps.clone();
                        self.blocks(out, &ps, Some(id), None);
                        out.push_str("</table:table-cell>");
                        for _ in 1..span {
                            out.push_str("<table:covered-table-cell/>");
                        }
                        c += span;
                    }
                    None => {
                        let style = self.cell_style(&CellProps::default(), props.borders);
                        out.push_str("<table:table-cell");
                        if let Some(s) = &style {
                            at(out, "table:style-name", s);
                        }
                        out.push_str(" office:value-type=\"string\"><text:p/></table:table-cell>");
                        c += 1;
                    }
                }
            }
            out.push_str("</table:table-row>");
        }
        if in_header {
            out.push_str("</table:table-header-rows>");
        }
        out.push_str("</table:table>");
    }

    fn cell_style(&mut self, cp: &CellProps, table_borders: bool) -> Option<String> {
        use super::props::{border as rb, color as rc, len as rl};
        let names = ["top", "right", "bottom", "left"];
        let mut a: Vec<(String, String)> = Vec::new();
        if let Some(c) = cp.shading {
            a.push(("fo:background-color".into(), hex(c)));
        }
        let sides: [Option<Border>; 4] = std::array::from_fn(|i| cp.borders[i].or_else(|| table_borders.then(Border::thin)));
        for (i, b) in sides.iter().enumerate() {
            if let Some(b) = b {
                a.push((format!("fo:border-{}", names[i]), border(b)));
            }
        }
        if let Some(m) = cp.margins {
            for (i, n) in names.iter().enumerate() {
                a.push((format!("fo:padding-{n}"), odf_cm(m[i].max(0.0))));
            }
        }
        if cp.valign != VAlign::Top {
            a.push(("style:vertical-align".into(), match cp.valign { VAlign::Middle => "middle", VAlign::Bottom => "bottom", VAlign::Top => "top" }.into()));
        }
        let side = |k: &str| names.iter().position(|n| k.ends_with(n));
        let same = |k: &str, x: &str, y: &str| {
            if k.starts_with("fo:border") {
                rb(x).is_some() && rb(x) == rb(y)
            } else if k.starts_with("fo:padding") {
                rl(x).zip(rl(y)).is_some_and(|(p, q)| (p - q).abs() < 0.05)
            } else if k == "fo:background-color" {
                rc(x).is_some() && rc(x) == rc(y)
            } else {
                false
            }
        };
        let holds = |k: &str, v: &str| {
            if k == "fo:background-color" {
                rc(v) == cp.shading
            } else if k == "style:vertical-align" {
                cp.valign == VAlign::Top && (v == "top" || v == "automatic")
            } else if k.starts_with("fo:border") {
                let b = rb(v);
                match side(k) {
                    Some(i) => b.is_some() && sides[i] == b,
                    None => b.is_some() && sides.iter().all(|s| *s == b),
                }
            } else if k.starts_with("fo:padding") {
                let p = rl(v);
                match (side(k), cp.margins) {
                    (Some(i), Some(m)) => p.is_some_and(|p| (p - m[i]).abs() < 0.05),
                    (None, Some(m)) => p.is_some_and(|p| m.iter().all(|x| (p - x).abs() < 0.05)),
                    _ => false,
                }
            } else {
                false
            }
        };
        let mut inner = String::new();
        with_residue_as(&mut a, &mut inner, cp.residue.as_ref(), &same, &holds);
        if a.is_empty() && inner.is_empty() && cp.extra.is_none() {
            return None;
        }
        let mut s = props_el("style:table-cell-properties", &a, &inner);
        let mut sa = String::new();
        if let Some((attrs, kids)) = cp.extra.as_deref() {
            for (k, v) in attrs {
                at(&mut sa, k, v);
            }
            s.push_str(kids);
        }
        Some(self.autos().style("GTab", "table-cell", &sa, &s))
    }

    // -----------------------------------------------------------------------------------------
    // The body, section by section.

    fn body(&mut self) -> String {
        let mut out = String::new();
        let simple = !self.doc.header.left.is_empty() || !self.doc.header.center.is_empty() || !self.doc.header.right.is_empty() || !self.doc.footer.left.is_empty() || !self.doc.footer.center.is_empty() || !self.doc.footer.right.is_empty() || self.doc.page_num.on;
        let mut page_master: Option<(String, Section)> = None;
        let doc = self.doc;
        for (k, (sec, range)) in section_list(doc).into_iter().enumerate() {
            let paras = &doc.paras[range];
            let same_page = page_master.as_ref().is_some_and(|(_, s)| s.page == sec.page);
            let new_page = k == 0 || !same_page || matches!(sec.start, SectionStart::NewPage | SectionStart::EvenPage | SectionStart::OddPage);
            self.page_w = sec.page.width - sec.page.margin_left - sec.page.margin_right;
            if new_page {
                let name = self.master_for(&sec, simple);
                page_master = Some((name.clone(), sec.clone()));
                let keep = k == 0 && self.orig.is_some_and(|o| o.first_master);
                let master = if k == 0 && name == "Standard" && !keep { None } else { Some(name) };
                let master = master.or_else(|| (k == 0 && self.doc.page_num.start != 1).then(|| "Standard".to_string()));
                self.blocks(&mut out, paras, None, master);
            } else if sec.columns.count > 1 {
                // Columns on the same page: a text section.
                self.sections += 1;
                let mut cols = String::new();
                columns_xml(&mut cols, &sec.columns);
                let props = format!("<style:section-properties text:dont-balance-text-columns=\"false\">{cols}</style:section-properties>");
                let style = self.autos().style("GSect", "section", "", &props);
                out.push_str("<text:section");
                at(&mut out, "text:style-name", &style);
                let mut named = false;
                if let Some(r) = odf(sec.residue.as_ref()) {
                    for (k, v) in &r.attrs {
                        named |= k == "text:name";
                        at(&mut out, k, v);
                    }
                }
                if !named {
                    at(&mut out, "text:name", &format!("Section{}", self.sections));
                }
                out.push('>');
                self.blocks(&mut out, paras, None, None);
                out.push_str("</text:section>");
            } else {
                self.blocks(&mut out, paras, None, None);
            }
            if k == 0 {
                self.sections = self.sections.max(1);
            }
        }
        // A text section whose end went where it cannot close (into a table).
        while self.sect_open > 0 {
            self.sect_open -= 1;
            out.push_str("</text:section>");
        }
        out
    }

    /// The master page of a section: one already made for an equal section, the file's own
    /// when nothing changed, or a new one.
    fn master_for(&mut self, sec: &Section, simple: bool) -> String {
        let fp = fingerprint(sec, simple && sec.header.default.is_none() && sec.footer.default.is_none());
        let base = sec.name.as_deref().unwrap_or("Standard").to_string();
        let mut name = base.clone();
        let mut k = 1;
        loop {
            match self.masters.iter().find(|m| m.name == name) {
                Some(m) if m.fp == fp => return name,
                Some(_) => {
                    k += 1;
                    name = format!("{base}_{k}");
                }
                None => break,
            }
        }
        let raw = self.orig.is_some_and(|o| o.master(&name).is_some() && o.sections.get(&name) == Some(&fp));
        self.masters.push(MasterOut { name: name.clone(), fp, section: sec.clone(), raw });
        name
    }

    // -----------------------------------------------------------------------------------------
    // styles.xml: page layouts, master pages and their headers and footers.

    fn masters_xml(&mut self) -> String {
        self.set = Set::Styles;
        let mut out = String::new();
        let mut written: HashSet<String> = HashSet::new();
        let masters = std::mem::take(&mut self.masters);
        let mut made: Vec<(String, String)> = Vec::new();
        for m in &masters {
            written.insert(m.name.clone());
            let raw = if m.raw { self.orig.and_then(|o| o.master(&m.name)).map(|om| om.el.to_xml()) } else { None };
            let xml = match raw {
                Some(x) => x,
                None => self.master_xml(&m.name, &m.section),
            };
            made.push((m.name.clone(), xml));
        }
        // In the file's order, with its other master pages (paragraph styles may name them),
        // then the new ones.
        if let Some(o) = self.orig {
            for om in &o.st.masters {
                match made.iter().position(|(n, _)| *n == om.name) {
                    Some(i) => out.push_str(&made.remove(i).1),
                    None => out.push_str(&om.el.to_xml()),
                }
            }
        }
        for (_, x) in made {
            out.push_str(&x);
        }
        if out.is_empty() || !written.contains("Standard") && self.orig.is_none_or(|o| o.master("Standard").is_none()) {
            let sec = Section { page: self.doc.page.clone(), ..Section::default() };
            out.push_str(&self.master_xml("Standard", &sec));
        }
        self.masters = masters;
        self.set = Set::Content;
        out
    }

    fn master_xml(&mut self, name: &str, sec: &Section) -> String {
        let doc = self.doc;
        self.page_w = sec.page.width - sec.page.margin_left - sec.page.margin_right;
        // Headers and footers: the section's stories, or the simple ones of the document.
        let simple_h = sec.header.default.is_none() && (!doc.header.is_empty() || doc.page_num.on && doc.page_num.top);
        let simple_f = sec.footer.default.is_none() && (!doc.footer.is_empty() || doc.page_num.on && !doc.page_num.top);
        let has_h = sec.header.default.is_some() || simple_h;
        let has_f = sec.footer.default.is_some() || simple_f;
        let title_page = sec.title_page || (simple_h || simple_f) && (doc.title_page || doc.page_num.on && !doc.page_num.first);
        let page = &sec.page;
        let hf_dist = |hf: &HeaderFooter, d: f32| if hf.offset > 0.0 { hf.offset } else { d };
        let header_dist = if simple_h { hf_dist(&doc.header, sec.header_dist) } else { sec.header_dist };
        let footer_dist = if simple_f { hf_dist(&doc.footer, sec.footer_dist) } else { sec.footer_dist };
        // The page layout.
        let mut pl = String::from("<style:page-layout-properties");
        at(&mut pl, "fo:page-width", &odf_cm(page.width));
        at(&mut pl, "fo:page-height", &odf_cm(page.height));
        at(&mut pl, "style:print-orientation", if page.width > page.height { "landscape" } else { "portrait" });
        at(&mut pl, "fo:margin-top", &odf_cm(if has_h { header_dist.min(page.margin_top) } else { page.margin_top }));
        at(&mut pl, "fo:margin-bottom", &odf_cm(if has_f { footer_dist.min(page.margin_bottom) } else { page.margin_bottom }));
        at(&mut pl, "fo:margin-left", &odf_cm(page.margin_left));
        at(&mut pl, "fo:margin-right", &odf_cm(page.margin_right));
        at(&mut pl, "style:writing-mode", "lr-tb");
        // The pages' colour of a document from another format (an ODT's stays in its styles).
        if let Some(c) = doc.background.filter(|_| doc.origin.as_deref().is_none_or(|o| o.format != Format::Odt)) {
            at(&mut pl, "fo:background-color", &hex(c));
        }
        pl.push('>');
        columns_xml(&mut pl, &sec.columns);
        pl.push_str("</style:page-layout-properties>");
        let hf_style = |el: &str, on: bool, margin: f32, dist: f32, space: f32, line: bool, below: bool| {
            if !on {
                return format!("<{el}/>");
            }
            let mut s = format!("<{el}><style:header-footer-properties");
            at(&mut s, "fo:min-height", &odf_cm((margin - dist.min(margin) - space).max(0.0)));
            at(&mut s, if below { "fo:margin-bottom" } else { "fo:margin-top" }, &odf_cm(space.max(0.0)));
            at(&mut s, "style:dynamic-spacing", "false");
            if line {
                at(&mut s, if below { "fo:border-bottom" } else { "fo:border-top" }, "0.5pt solid #000000");
                at(&mut s, if below { "fo:padding-bottom" } else { "fo:padding-top" }, "0.05cm");
            }
            s.push_str(&format!("/></{el}>"));
            s
        };
        pl.push_str(&hf_style("style:header-style", has_h, page.margin_top, header_dist, sec.header_space, simple_h && doc.header.line, true));
        pl.push_str(&hf_style("style:footer-style", has_f, page.margin_bottom, footer_dist, sec.footer_space, simple_f && doc.footer.line, false));
        let key = pl.clone();
        let layout = self.styles.other("Gpm", key, |n| {
            let mut s = String::from("<style:page-layout");
            at(&mut s, "style:name", n);
            s.push('>');
            s.push_str(&pl);
            s.push_str("</style:page-layout>");
            s
        });
        let mut s = String::from("<style:master-page");
        at(&mut s, "style:name", name);
        at(&mut s, "style:page-layout-name", &layout);
        s.push('>');
        let orig_master = self.orig.and_then(|o| o.master(name)).cloned();
        for (footer, on, simple) in [(false, has_h, simple_h), (true, has_f, simple_f)] {
            if !on {
                continue;
            }
            let tag = if footer { "style:footer" } else { "style:header" };
            let stories = if footer { &sec.footer } else { &sec.header };
            let orig_el = |which: u8| {
                orig_master.as_ref().and_then(|m| match (footer, which) {
                    (false, 0) => m.header.clone(),
                    (false, 1) => m.header_left.clone(),
                    (false, _) => m.header_first.clone(),
                    (true, 0) => m.footer.clone(),
                    (true, 1) => m.footer_left.clone(),
                    (true, _) => m.footer_first.clone(),
                })
            };
            // Every page.
            s.push_str(&format!("<{tag}>"));
            if simple {
                s.push_str(&self.simple_hf(footer, false));
            } else if let Some(st) = &stories.default {
                s.push_str(&self.story_xml(st, orig_el(0)));
            }
            s.push_str(&format!("</{tag}>"));
            // Even pages.
            if doc.even_odd && !simple {
                if let Some(st) = &stories.even {
                    s.push_str(&format!("<{tag}-left>"));
                    s.push_str(&self.story_xml(st, orig_el(1)));
                    s.push_str(&format!("</{tag}-left>"));
                }
            }
            // The first page.
            if title_page {
                let first = if simple { (!doc.title_page).then(|| self.simple_hf(footer, true)) } else { stories.first.as_ref().map(|st| self.story_xml(st, orig_el(2))) };
                match first {
                    Some(x) if !x.is_empty() => s.push_str(&format!("<{tag}-first>{x}</{tag}-first>")),
                    _ => s.push_str(&format!("<{tag}-first style:display=\"false\"/>")),
                }
            }
        }
        s.push_str("</style:master-page>");
        s
    }

    /// A header or footer story: as it was in the file when its text did not change, or
    /// written again.
    fn story_xml(&mut self, st: &Story, orig: Option<Element>) -> String {
        if let Some(e) = orig {
            if story_text_of(&e) == st.plain_text() {
                return e.children.iter().map(|n| match n {
                    Node::Element(x) => x.to_xml(),
                    Node::Text(t) => {
                        let mut s = String::new();
                        escape_text(t, &mut s);
                        s
                    }
                }).collect();
            }
        }
        let mut out = String::new();
        let paras = st.paras.clone();
        self.blocks(&mut out, &paras, None, None);
        out
    }

    /// The Editor's simple header or footer (left, centre and right, with the page number)
    /// as a paragraph with centre and right tab stops. `first`: the first page's (without the
    /// page number when it does not go there).
    fn simple_hf(&mut self, footer: bool, first: bool) -> String {
        let doc = self.doc;
        let hf = if footer { &doc.footer } else { &doc.header };
        let pn = &doc.page_num;
        let number_here = pn.on && pn.top != footer && (!first || pn.first);
        let w = self.page_w;
        let mut tabs = String::from("<style:tab-stops>");
        for (pos, kind) in [(w / 2.0, "center"), (w, "right")] {
            tabs.push_str("<style:tab-stop");
            at(&mut tabs, "style:position", &odf_cm(pos));
            at(&mut tabs, "style:type", kind);
            tabs.push_str("/>");
        }
        tabs.push_str("</style:tab-stops>");
        let mut pp = String::from("<style:paragraph-properties");
        if hf.indent > 0.0 {
            at(&mut pp, "fo:margin-left", &odf_cm(hf.indent));
            at(&mut pp, "fo:margin-right", &odf_cm(hf.indent));
        }
        pp.push('>');
        pp.push_str(&tabs);
        pp.push_str("</style:paragraph-properties>");
        let c = CharProps {
            family: (!hf.family.is_empty()).then(|| hf.family.clone()),
            size: Some(hf.size),
            bold: Some(hf.bold),
            italic: Some(hf.italic),
            color: Some([hf.color[0], hf.color[1], hf.color[2], 255]),
            ..CharProps::default()
        };
        let tprops = self.text_props(&c, None, None);
        let style = self.styles.style("GMP", "paragraph", "", &format!("{pp}{tprops}"));
        let mut out = String::new();
        let has_text = !hf.left.is_empty() || !hf.center.is_empty() || !hf.right.is_empty();
        if has_text {
            out.push_str("<text:p");
            at(&mut out, "text:style-name", &style);
            out.push('>');
            hf_text(&mut out, &hf.left);
            out.push_str("<text:tab/>");
            hf_text(&mut out, &hf.center);
            out.push_str("<text:tab/>");
            hf_text(&mut out, &hf.right);
            out.push_str("</text:p>");
        }
        if number_here {
            let align = match pn.align { 0 => "start", 2 => "end", _ => "center" };
            let pstyle = self.styles.style("GMP", "paragraph", "", &format!("<style:paragraph-properties fo:text-align=\"{align}\"/>{tprops}"));
            out.push_str("<text:p");
            at(&mut out, "text:style-name", &pstyle);
            out.push('>');
            let text = match pn.format {
                1 => glove_config::tr!("Página {}", "{página}"),
                2 => glove_config::tr!("Página {} de {}", "{página}", "{páginas}"),
                3 => "{página} / {páginas}".to_string(),
                4 => "– {página} –".to_string(),
                _ => "{página}".to_string(),
            };
            hf_text(&mut out, &text);
            out.push_str("</text:p>");
        }
        if out.is_empty() {
            out.push_str("<text:p/>");
        }
        out
    }

    // -----------------------------------------------------------------------------------------
    // Putting the package together.

    fn finish(&mut self, body: String) -> Result<Vec<u8>, String> {
        let masters = self.masters_xml();
        let orig = self.orig;
        // office:styles: the file's, with the styles that changed written again, and the new.
        let named = self.named_styles();
        // The automatic styles of both parts: the file's (those still used) and the new.
        let content_autos = self.copied_autos(orig.map(|o| &o.content.root));
        let styles_autos = self.copied_autos(orig.and_then(|o| o.styles.as_ref()).map(|d| &d.root));
        let text_attrs: Vec<(String, String)> = orig.and_then(|o| o.content.root.child("office:body")).and_then(|b| b.child("office:text")).map(|t| t.attrs.clone()).unwrap_or_default();
        let decls: String = orig
            .and_then(|o| o.content.root.child("office:body"))
            .and_then(|b| b.child("office:text"))
            .map(|t| {
                t.elements()
                    .filter(|e| matches!(e.name.as_str(), "office:forms" | "text:tracked-changes" | "text:variable-decls" | "text:sequence-decls" | "text:user-field-decls" | "text:dde-connection-decls" | "text:alphabetical-index-auto-mark-file" | "table:calculation-settings" | "table:content-validations" | "table:label-ranges"))
                    .map(Element::to_xml)
                    .collect()
            })
            .unwrap_or_default();
        let scripts: String = orig.and_then(|o| o.content.root.child("office:scripts")).map(Element::to_xml).unwrap_or_default();
        // Changes from another format: in the file's list, or in a new one.
        let regions = std::mem::take(&mut self.conv.regions);
        let decls = if regions.is_empty() {
            decls
        } else if let Some(i) = decls.find("</text:tracked-changes>") {
            format!("{}{regions}{}", &decls[..i], &decls[i..])
        } else {
            // After the forms, if any (the order of the prelude).
            let at = if decls.starts_with("<office:forms") {
                decls.find("</office:forms>").map(|i| i + "</office:forms>".len()).or_else(|| decls.find("/>").map(|i| i + 2)).unwrap_or(0)
            } else {
                0
            };
            format!("{}<text:tracked-changes>{regions}</text:tracked-changes>{}", &decls[..at], &decls[at..])
        };
        let body_all = format!("{decls}{body}");
        // Keep the file's automatic styles that something still names.
        let new_content = std::mem::take(&mut self.content.out).concat();
        let content_kept = prune(content_autos, &format!("{new_content}{body_all}{named}"));
        let new_styles = std::mem::take(&mut self.styles.out).concat();
        let styles_kept = prune(styles_autos, &format!("{new_styles}{masters}{named}"));
        let faces = self.faces_xml();
        let ns = self.ns_decls(&[orig.map(|o| &o.content.ns), orig.and_then(|o| o.styles.as_ref()).map(|d| &d.ns)]);

        let mut content = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content");
        content.push_str(&ns);
        content.push_str(&format!(" office:version=\"{}\">", self.version()));
        content.push_str(&scripts);
        content.push_str(&faces);
        content.push_str("<office:automatic-styles>");
        content.push_str(&content_kept);
        content.push_str(&new_content);
        content.push_str("</office:automatic-styles><office:body><office:text");
        for (k, v) in &text_attrs {
            at(&mut content, k, v);
        }
        content.push('>');
        content.push_str(&body_all);
        content.push_str("</office:text></office:body></office:document-content>");

        let mut styles = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-styles");
        styles.push_str(&ns);
        styles.push_str(&format!(" office:version=\"{}\">", self.version()));
        styles.push_str(&faces);
        styles.push_str("<office:styles>");
        styles.push_str(&named);
        styles.push_str("</office:styles><office:automatic-styles>");
        styles.push_str(&styles_kept);
        styles.push_str(&new_styles);
        styles.push_str("</office:automatic-styles><office:master-styles>");
        styles.push_str(&masters);
        styles.push_str("</office:master-styles></office:document-styles>");

        let meta = self.meta_xml();
        // The package: the file's parts, the new ones written over them.
        let mut pkg = orig.map(|o| o.pkg.clone()).unwrap_or_default();
        let template = pkg.text("mimetype").is_some_and(|m| m.trim() == MIME_TEMPLATE);
        let mime = if template { MIME_TEMPLATE } else { MIME_TEXT };
        pkg.parts.retain(|p| !p.name.starts_with("Thumbnails/") && p.name != "META-INF/manifest.xml" && !p.name.starts_with("META-INF/documentsignatures") && p.name != "META-INF/macrosignatures.xml");
        match pkg.parts.iter_mut().find(|p| p.name == "mimetype") {
            Some(p) => p.data = mime.as_bytes().to_vec(),
            None => pkg.parts.insert(0, Part { name: "mimetype".into(), data: mime.as_bytes().to_vec(), compressed: false }),
        }
        pkg.set("content.xml", content.into_bytes());
        pkg.set("styles.xml", styles.into_bytes());
        pkg.set("meta.xml", meta.into_bytes());
        // The settings go back as they were, under the version this file declares.
        if let Some(t) = pkg.text("settings.xml").map(str::to_string) {
            if let Some(i) = t.find("office:version=\"") {
                let j = i + 16;
                if let Some(k) = t[j..].find('"') {
                    let fixed = format!("{}{}{}", &t[..j], self.version(), &t[j + k..]);
                    pkg.set("settings.xml", fixed.into_bytes());
                }
            }
        }
        // A Word document written as ODT for the first time: LibreOffice's Word compatibility,
        // as it keeps it when it opens the DOCX (otherwise tables, endnotes, tabs and frames
        // come out as Writer lays them, not as Word does).
        if orig.is_none() && self.doc.origin.as_ref().is_some_and(|o| o.format == Format::Docx) && !pkg.has("settings.xml") {
            let o = self.doc.origin.as_ref().unwrap();
            let c = crate::docx::main_part(&o.package).map(|(m, _)| crate::docx::compat(&o.package, &m)).ok();
            pkg.set("settings.xml", word_settings(self.version(), c.as_ref()).into_bytes());
        }
        for (n, b) in std::mem::take(&mut self.new_pics) {
            pkg.set(&n, b);
        }
        // Pictures nothing names any more go.
        let used = |name: &str, pkg: &Package| ["content.xml", "styles.xml"].iter().any(|x| pkg.text(x).is_some_and(|t| t.contains(name)));
        let gone: Vec<String> = pkg.parts.iter().filter(|p| p.name.starts_with("Pictures/") && !used(&p.name, &pkg)).map(|p| p.name.clone()).collect();
        for g in gone {
            pkg.remove(&g);
        }
        // The manifest.
        let old: Vec<ManifestEntry> = orig.and_then(|o| o.pkg.text("META-INF/manifest.xml")).and_then(|m| read_manifest(m).ok()).unwrap_or_default();
        let mut entries = vec![ManifestEntry { path: "/".into(), media_type: mime.into(), version: Some(self.version().into()), encrypted: false }];
        for e in old.iter().filter(|e| e.path.ends_with('/') && e.path != "/" && pkg.parts.iter().any(|p| p.name.starts_with(&e.path))) {
            entries.push(ManifestEntry { version: None, ..e.clone() });
        }
        for p in &pkg.parts {
            if p.name == "mimetype" || p.name.ends_with('/') {
                continue;
            }
            let media = old.iter().find(|e| e.path == p.name).map(|e| e.media_type.clone()).unwrap_or_else(|| media_type(&p.name).into());
            entries.push(ManifestEntry { path: p.name.clone(), media_type: media, version: None, encrypted: false });
        }
        pkg.set("META-INF/manifest.xml", write_manifest(&entries, self.version()).into_bytes());
        pkg.write(true)
    }

    /// `office:styles`: the default style, named styles, list styles and the rest.
    fn named_styles(&mut self) -> String {
        let mut out = String::new();
        let mut done: HashSet<String> = HashSet::new();
        let orig = self.orig;
        let sheet = self.sheet;
        if let Some(o) = orig {
            let root = o.styles.as_ref().and_then(|d| d.root.child("office:styles"));
            for e in root.map(|r| r.elements().collect::<Vec<_>>()).unwrap_or_default() {
                match e.name.as_str() {
                    "style:default-style" if e.attr("style:family") == Some("paragraph") => {
                        if sheet.default_chars == o.st.sheet.default_chars && sheet.default_para == o.st.sheet.default_para {
                            out.push_str(&e.to_xml());
                        } else {
                            let (_, ps) = sheet.resolve(None, None);
                            out.push_str(&self.merge_style(e, &sheet.default_chars, &sheet.default_para, &ps, None));
                        }
                    }
                    "style:style" => {
                        let name = e.attr("style:name").unwrap_or_default();
                        match sheet.get(name) {
                            Some(d) if o.st.sheet.get(name) != Some(d) => {
                                let (_, full) = sheet.resolve(Some(&d.id), None);
                                out.push_str(&self.merge_style(e, &d.chars, &d.para, &full, Some(d)));
                            }
                            _ => out.push_str(&e.to_xml()),
                        }
                        done.insert(name.to_string());
                    }
                    "text:list-style" => {
                        let name = e.attr("style:name").unwrap_or_default();
                        match (self.doc.lists.iter().find(|l| l.source.as_deref() == Some(name)), o.st.lists.get(name)) {
                            (Some(d), Some(od)) if !same_list(d, od) => {
                                let d = d.clone();
                                out.push_str(&self.list_xml(name, &d, false));
                            }
                            _ => out.push_str(&e.to_xml()),
                        }
                    }
                    "text:outline-style" => {
                        let d = self.doc.lists.iter().find(|l| l.source.as_deref() == Some(OUTLINE)).cloned();
                        match (d, &o.st.outline) {
                            (Some(d), Some(od)) if !same_list(&d, od) => out.push_str(&self.list_xml(e.attr("style:name").unwrap_or("Outline"), &d, true)),
                            _ => out.push_str(&e.to_xml()),
                        }
                    }
                    _ => out.push_str(&e.to_xml()),
                }
            }
        } else {
            // A new file: the defaults and every style of the sheet.
            let mut tp = self.sheet.default_chars.clone();
            if tp.family.is_none() {
                tp.family = Some(CharStyle::default().family);
            }
            if tp.size.is_none() {
                tp.size = Some(CharStyle::default().size);
            }
            let (_, full) = self.sheet.resolve(None, None);
            let mut inner = self.para_props(&self.sheet.default_para.clone(), &full, None, None);
            let mut text = self.text_props(&tp, None, None);
            // Defaults read from another format (kerning, language).
            let mut extra = String::new();
            let dflt = &self.sheet.defaults;
            if let Some(k) = dflt.kerning {
                at(&mut extra, "style:letter-kerning", if k { "true" } else { "false" });
            }
            if !extra.is_empty() {
                text = if text.is_empty() { format!("<style:text-properties{extra}/>") } else { text.replacen("<style:text-properties", &format!("<style:text-properties{extra}"), 1) };
            }
            inner.push_str(&text);
            out.push_str("<style:default-style style:family=\"paragraph\">");
            out.push_str(&inner);
            out.push_str("</style:default-style>");
            // Adjacent cells share one border, as the Editor and Word draw them (Writer's own
            // model draws both).
            out.push_str("<style:default-style style:family=\"table\"><style:table-properties table:border-model=\"collapsing\"/></style:default-style>");
        }
        // Styles the file did not have.
        let sheet_styles: Vec<StyleDef> = self.sheet.styles.iter().filter(|s| !done.contains(&s.id) && !(orig.is_some() && done.contains(&odf_name(&s.id, self.map_names)))).cloned().collect();
        for d in sheet_styles {
            if orig.is_some_and(|o| o.st.named_other.contains_key(&d.id)) {
                continue;
            }
            out.push_str(&self.new_style(&d));
        }
        out.push_str(&self.named_new.concat());
        out
    }

    /// A named style written from scratch.
    fn new_style(&mut self, d: &StyleDef) -> String {
        let (_, full) = self.sheet.resolve(Some(&d.id), None);
        let mut s = String::from("<style:style");
        at(&mut s, "style:name", &odf_name(&d.id, self.map_names));
        if d.name != d.id && !d.name.is_empty() {
            at(&mut s, "style:display-name", &d.name);
        }
        at(&mut s, "style:family", if d.kind == StyleKind::Character { "text" } else { "paragraph" });
        if let Some(b) = &d.based_on {
            at(&mut s, "style:parent-style-name", &odf_name(b, self.map_names));
        }
        if let Some(n) = &d.next {
            at(&mut s, "style:next-style-name", &odf_name(n, self.map_names));
        }
        if let Some(l) = d.outline {
            at(&mut s, "style:default-outline-level", &l.to_string());
        }
        if d.kind == StyleKind::Paragraph {
            at(&mut s, "style:class", "text");
        }
        s.push('>');
        let (mut pa, tabs) = para_attrs(&d.para, &full);
        let pinner = tabs.map(|t| tabs_el(&t, d.para.tab_looks.as_ref()).to_xml()).unwrap_or_default();
        let mut ta_res: Vec<(String, String)> = Vec::new();
        if let Some(r) = odf(d.residue.as_ref()) {
            for (k, v) in &r.attrs {
                if is_text_attr(k) {
                    ta_res.push((k.clone(), v.clone()));
                } else if !pa.iter().any(|(x, _)| x == k) {
                    pa.push((k.clone(), v.clone()));
                }
            }
        }
        if d.kind == StyleKind::Paragraph {
            s.push_str(&props_el("style:paragraph-properties", &pa, &pinner));
        }
        let res = (!ta_res.is_empty()).then(|| Rc::new(Residue { format: Some(Format::Odt), attrs: ta_res, ..Residue::default() }));
        s.push_str(&self.text_props(&d.chars, res.as_ref(), None));
        s.push_str("</style:style>");
        s
    }

    /// The file's element of a style that changed, with its properties written again: the
    /// properties the Editor knows are replaced, the others stay where they were.
    fn merge_style(&mut self, e: &Element, chars: &CharProps, para: &ParaProps, full: &ParaStyle, def: Option<&StyleDef>) -> String {
        let mut el = e.clone();
        if let Some(d) = def {
            let mapped = self.map_names;
            let mut set = |k: &str, v: Option<String>| {
                el.attrs.retain(|(x, _)| x != k);
                if let Some(v) = v {
                    el.attrs.push((k.to_string(), v));
                }
            };
            set("style:parent-style-name", d.based_on.as_deref().map(|b| odf_name(b, mapped)));
            set("style:next-style-name", d.next.as_deref().map(|b| odf_name(b, mapped)));
            set("style:default-outline-level", d.outline.map(|l| l.to_string()));
        }
        let mut faces: Vec<String> = Vec::new();
        let tattrs = text_attrs(chars, &mut |f: &str| {
            faces.push(f.to_string());
            String::new()
        });
        let mut fi = faces.into_iter();
        let tattrs: Vec<(String, String)> = tattrs
            .into_iter()
            .map(|(k, v)| {
                if k.starts_with("style:font-name") {
                    let f = fi.next().unwrap_or_default();
                    (k, self.face(&f))
                } else {
                    (k, v)
                }
            })
            .collect();
        let (pattrs, tabs) = para_attrs(para, full);
        let replace = |el: &mut Element, child: &str, known: &[&str], attrs: Vec<(String, String)>, tabs: Option<Vec<f32>>| {
            let idx = el.children.iter().position(|n| matches!(n, Node::Element(x) if x.name == child));
            let mut c = match idx.map(|i| &el.children[i]) {
                Some(Node::Element(x)) => x.clone(),
                _ => Element::new(child),
            };
            let align = c.attr("fo:text-align").map(str::to_string);
            c.attrs.retain(|(k, _)| !known.contains(&k.as_str()));
            c.attrs.extend(attrs);
            if let (Some(old), Some(a)) = (align, c.attrs.iter_mut().find(|(k, _)| k == "fo:text-align")) {
                if (a.1 == "start" && old == "left") || (a.1 == "end" && old == "right") {
                    a.1 = old;
                }
            }
            c.children.retain(|n| !matches!(n, Node::Element(x) if x.name == "style:tab-stops"));
            if let Some(t) = tabs {
                c.children.insert(0, Node::Element(tabs_el(&t, para.tab_looks.as_ref())));
            }
            if c.attrs.is_empty() && c.children.is_empty() {
                if let Some(i) = idx {
                    el.children.remove(i);
                }
                return;
            }
            match idx {
                Some(i) => el.children[i] = Node::Element(c),
                None => el.children.push(Node::Element(c)),
            }
        };
        if el.attr("style:family") != Some("text") {
            replace(&mut el, "style:paragraph-properties", PARA_KNOWN, pattrs, tabs);
        }
        replace(&mut el, "style:text-properties", TEXT_KNOWN, tattrs, None);
        // ODF wants paragraph properties before text properties.
        el.children.sort_by_key(|n| match n {
            Node::Element(x) if x.name == "style:paragraph-properties" => 0,
            Node::Element(x) if x.name == "style:text-properties" => 1,
            _ => 2,
        });
        el.to_xml()
    }

    /// The file's automatic styles of one part, as (name, XML), with the list styles that
    /// changed written again.
    fn copied_autos(&mut self, root: Option<&Element>) -> Vec<(String, String)> {
        let Some(a) = root.and_then(|r| r.child("office:automatic-styles")) else { return Vec::new() };
        let mut out = Vec::new();
        for e in a.elements() {
            let name = e.attr("style:name").unwrap_or_default().to_string();
            let xml = match e.name.as_str() {
                "text:list-style" => match (self.doc.lists.iter().find(|l| l.source.as_deref() == Some(name.as_str())).cloned(), self.orig.and_then(|o| o.st.lists.get(&name)).cloned()) {
                    (Some(d), Some(od)) if !same_list(&d, &od) => self.list_xml(&name, &d, false),
                    _ => e.to_xml(),
                },
                _ => e.to_xml(),
            };
            out.push((name, xml));
        }
        out
    }

    fn faces_xml(&self) -> String {
        let mut s = String::from("<office:font-face-decls>");
        let mut seen: HashSet<String> = HashSet::new();
        if let Some(o) = self.orig {
            for root in [o.styles.as_ref().map(|d| &d.root), Some(&o.content.root)].into_iter().flatten() {
                if let Some(d) = root.child("office:font-face-decls") {
                    for f in d.children_named("style:font-face") {
                        let n = f.attr("style:name").unwrap_or_default().to_string();
                        if seen.insert(n) {
                            s.push_str(&f.to_xml());
                        }
                    }
                }
            }
        }
        for (name, family) in &self.new_faces {
            if seen.insert(name.clone()) {
                s.push_str("<style:font-face");
                at(&mut s, "style:name", name);
                let fam = if family.contains(' ') { format!("'{family}'") } else { family.clone() };
                at(&mut s, "svg:font-family", &fam);
                s.push_str("/>");
            }
        }
        s.push_str("</office:font-face-decls>");
        s
    }

    fn ns_decls(&self, extra: &[Option<&HashMap<String, String>>]) -> String {
        let mut s = String::new();
        let mut seen: HashSet<String> = HashSet::new();
        for p in ODF_PREFIXES {
            if let Some((_, uri)) = dom::KNOWN.iter().find(|(q, _)| q == p) {
                at(&mut s, &format!("xmlns:{p}"), uri);
                seen.insert(p.to_string());
            }
        }
        let mut more: Vec<(String, String)> = extra.iter().flatten().flat_map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone()))).collect();
        more.sort();
        for (p, uri) in more {
            if !p.is_empty() && seen.insert(p.clone()) {
                at(&mut s, &format!("xmlns:{p}"), &uri);
            }
        }
        s
    }

    fn meta_xml(&self) -> String {
        let p = &self.doc.props;
        let meta_ns = self.orig.and_then(|o| o.meta.as_ref()).map(|m| &m.ns);
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-meta");
        s.push_str(&self.ns_decls(&[meta_ns]));
        s.push_str(&format!(" office:version=\"{}\"><office:meta>", self.version()));
        let leaf = |s: &mut String, name: &str, v: &str| {
            if !v.is_empty() {
                s.push_str(&format!("<{name}>"));
                escape_text(v, s);
                s.push_str(&format!("</{name}>"));
            }
        };
        // The program that made the file stays: LibreOffice sets its compatibility options
        // (how list labels align, start and end…) from it, and the styles kept are its own.
        let om = self.orig.and_then(|o| o.meta.as_ref()).and_then(|m| m.root.child("office:meta"));
        let made_by = om.and_then(|m| m.child("meta:generator")).map(|e| e.text()).filter(|g| !g.trim().is_empty() && !g.starts_with("GloveEditor/"));
        leaf(&mut s, "meta:generator", &made_by.unwrap_or_else(|| format!("GloveEditor/{}", env!("CARGO_PKG_VERSION"))));
        leaf(&mut s, "dc:title", &p.title);
        leaf(&mut s, "dc:description", &p.description);
        leaf(&mut s, "dc:subject", &p.subject);
        for k in p.keywords.split(',').map(str::trim).filter(|k| !k.is_empty()) {
            leaf(&mut s, "meta:keyword", k);
        }
        // The reader takes the author from `dc:creator` when there is no initial creator:
        // written as initial creator only when it was one or it changed.
        let was_initial = om.is_none_or(|m| m.child("meta:initial-creator").is_some());
        let last = om.and_then(|m| m.child("dc:creator")).map(|e| e.text()).unwrap_or_default();
        if was_initial || p.creator != last {
            leaf(&mut s, "meta:initial-creator", &p.creator);
        }
        let now = now_iso();
        if !p.created.is_empty() || self.orig.is_none() {
            leaf(&mut s, "meta:creation-date", if p.created.is_empty() { &now } else { &p.created });
        }
        leaf(&mut s, "dc:date", &now);
        for (k, v) in &p.other {
            // As the file had it (with its type) while the value is the same.
            let raw = om.and_then(|m| m.children_named("meta:user-defined").find(|e| e.attr("meta:name") == Some(k.as_str()) && e.text() == *v));
            if let Some(e) = raw {
                s.push_str(&e.to_xml());
                continue;
            }
            s.push_str("<meta:user-defined");
            at(&mut s, "meta:name", k);
            s.push('>');
            escape_text(v, &mut s);
            s.push_str("</meta:user-defined>");
        }
        // What the Editor does not know goes back as it was.
        if let Some(m) = self.orig.and_then(|o| o.meta.as_ref()).and_then(|m| m.root.child("office:meta")) {
            for e in m.elements() {
                if !matches!(e.name.as_str(), "meta:generator" | "dc:title" | "dc:description" | "dc:subject" | "meta:keyword" | "meta:initial-creator" | "meta:creation-date" | "dc:date" | "meta:user-defined" | "meta:document-statistic") {
                    s.push_str(&e.to_xml());
                }
            }
        }
        s.push_str("</office:meta></office:document-meta>");
        s
    }
}

/// Closes the lists open.
fn close_lists(out: &mut String, l: &mut ListState) {
    l.close_to(out, 0);
    l.style = None;
}

/// The start marker of an index at the beginning of a paragraph: its pair and the element.
fn index_start(p: &Para) -> Option<(u64, &str)> {
    p.runs.iter().find_map(|r| {
        let f = r.style.foreign.as_ref()?;
        match f.pair {
            Some((pid, Edge::Start)) if INDEXES.iter().any(|i| f.xml.starts_with(i)) => Some((pid, f.xml.as_str())),
            _ => None,
        }
    })
}

/// The ends of every pair of markers in the paragraphs, and in the text boxes inside them.
fn scan_pairs(paras: &[Para], out: &mut HashMap<u64, (bool, bool)>) {
    for p in paras {
        for r in &p.runs {
            if let Some(f) = &r.style.foreign {
                if let Some((pid, edge)) = f.pair {
                    let e = out.entry(pid).or_insert((false, false));
                    match edge {
                        Edge::Start => e.0 = true,
                        Edge::End => e.1 = true,
                    }
                }
                if let Some(st) = &f.story {
                    scan_pairs(&st.paras, out);
                }
            }
        }
    }
}

fn has_end(p: &Para, pid: u64) -> bool {
    p.runs.iter().any(|r| r.style.foreign.as_ref().is_some_and(|f| f.pair == Some((pid, Edge::End))))
}

/// The text of a header or footer element as the reader makes it (paragraphs joined by line
/// ends), to tell whether the story changed.
fn story_text_of(e: &Element) -> String {
    let mut paras = Vec::new();
    collect_paras(e, &mut paras);
    paras.join("\n")
}

fn collect_paras(e: &Element, out: &mut Vec<String>) {
    for c in e.elements() {
        match c.name.as_str() {
            "text:p" | "text:h" => out.push(para_text(c)),
            _ => collect_paras(c, out),
        }
    }
}

/// A paragraph's text as the reader collapses it (enough to compare).
fn para_text(e: &Element) -> String {
    let mut s = String::new();
    fn walk(e: &Element, s: &mut String) {
        for n in &e.children {
            match n {
                Node::Text(t) => {
                    for c in t.chars() {
                        if matches!(c, ' ' | '\t' | '\n' | '\r') {
                            if !s.ends_with(' ') && !s.is_empty() {
                                s.push(' ');
                            }
                        } else {
                            s.push(c);
                        }
                    }
                }
                Node::Element(x) => match x.name.as_str() {
                    "text:s" => {
                        let n = x.attr("text:c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(1000);
                        s.push_str(&" ".repeat(n));
                    }
                    "text:tab" => s.push('\t'),
                    "text:line-break" => s.push(LINE_BREAK),
                    "text:span" | "text:a" | "text:meta" => walk(x, s),
                    "text:note" => s.push(NOTE_CHAR),
                    _ => {
                        s.push(NOTE_CHAR);
                    }
                },
            }
        }
    }
    walk(e, &mut s);
    s
}

/// Text of a simple header with the Editor's fields in braces.
fn hf_text(out: &mut String, t: &str) {
    let mut rest = t;
    while !rest.is_empty() {
        let next = ["{página}", "{páginas}", "{título}", "{data}"].iter().filter_map(|k| rest.find(k).map(|i| (i, *k))).min();
        match next {
            Some((i, k)) => {
                escape_text(&rest[..i], out);
                out.push_str(match k {
                    "{página}" => "<text:page-number text:select-page=\"current\">1</text:page-number>",
                    "{páginas}" => "<text:page-count>1</text:page-count>",
                    "{título}" => "<text:title/>",
                    _ => "<text:date/>",
                });
                rest = &rest[i + k.len()..];
            }
            None => {
                escape_text(rest, out);
                break;
            }
        }
    }
}

fn columns_xml(s: &mut String, c: &crate::rich::Columns) {
    if c.count <= 1 {
        return;
    }
    s.push_str("<style:columns");
    at(s, "fo:column-count", &c.count.to_string());
    at(s, "fo:column-gap", &odf_cm(c.gap));
    s.push('>');
    if c.separator {
        s.push_str("<style:column-sep style:width=\"0.5pt\" style:color=\"#000000\" style:height=\"100%\" style:vertical-align=\"top\"/>");
    }
    s.push_str("</style:columns>");
}

/// A level's label text ("(%1.%2)") as prefix, how many levels it shows and suffix.
fn split_label(t: &str) -> (String, usize, String) {
    let Some(first) = t.find('%') else { return (t.to_string(), 1, String::new()) };
    let mut last_end = first;
    let b = t.as_bytes();
    let mut i = first;
    let mut n = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            n += 1;
            i += 2;
            last_end = i;
        } else {
            i += 1;
        }
    }
    (t[..first].to_string(), n.max(1), t[last_end..].to_string())
}

fn num_format(f: NumFormat) -> &'static str {
    match f {
        NumFormat::Decimal | NumFormat::DecimalZero => "1",
        NumFormat::LowerLetter => "a",
        NumFormat::UpperLetter => "A",
        NumFormat::LowerRoman => "i",
        NumFormat::UpperRoman => "I",
        NumFormat::Bullet | NumFormat::None => "",
    }
}

/// Two list definitions with the same levels (ids aside).
fn same_list(a: &ListDef, b: &ListDef) -> bool {
    a.levels == b.levels
}

/// Keeps the copied automatic styles something names (`="name"`), in `used` or in the other
/// kept ones, until nothing changes.
fn prune(autos: Vec<(String, String)>, used: &str) -> String {
    let mut keep: Vec<bool> = autos.iter().map(|(n, _)| n.is_empty()).collect();
    let quoted = |n: &str| {
        let mut e = String::new();
        escape_attr(n, &mut e);
        format!("=\"{e}\"")
    };
    loop {
        let mut changed = false;
        for i in 0..autos.len() {
            if keep[i] {
                continue;
            }
            let q = quoted(&autos[i].0);
            let named = used.contains(&q) || autos.iter().enumerate().any(|(j, (_, x))| j != i && keep[j] && x.contains(&q));
            if named {
                keep[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    autos.into_iter().zip(keep).filter(|(_, k)| *k).map(|((_, x), _)| x).collect()
}

fn media_type(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "xml" => "text/xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "rdf" => "application/rdf+xml",
        _ => "application/octet-stream",
    }
}

/// The graphic properties of a frame (`extra`: more attributes, such as a border) and its
/// anchor type: in the line, or anchored where `anchor` says.
fn frame_props(anchor: &Option<Rc<crate::rich::Anchor>>, extra: &str) -> (String, &'static str) {
    let mut g = String::from("<style:graphic-properties");
    g.push_str(extra);
    let anchor_type = match anchor {
        None => {
            g.push_str(" style:vertical-pos=\"top\" style:vertical-rel=\"baseline\"");
            "as-char"
        }
        Some(a) => {
            let (wrap, through) = match a.wrap {
                Wrap::Square => ("parallel", None),
                Wrap::TopBottom => ("none", None),
                Wrap::Behind => ("run-through", Some("background")),
                Wrap::Front => ("run-through", Some("foreground")),
            };
            at(&mut g, "style:wrap", wrap);
            if wrap == "parallel" {
                at(&mut g, "style:number-wrapped-paragraphs", "no-limit");
            }
            if let Some(t) = through {
                at(&mut g, "style:run-through", t);
            }
            at(&mut g, "style:horizontal-pos", "from-left");
            at(&mut g, "style:horizontal-rel", match a.from_x { AnchorX::Page => "page", AnchorX::Margin => "page-content", AnchorX::Column => "paragraph" });
            at(&mut g, "style:vertical-pos", "from-top");
            at(&mut g, "style:vertical-rel", match a.from_y { AnchorY::Page => "page", AnchorY::Margin => "page-content", AnchorY::Paragraph => "paragraph" });
            for (i, n) in ["fo:margin-top", "fo:margin-right", "fo:margin-bottom", "fo:margin-left"].iter().enumerate() {
                at(&mut g, n, &odf_cm(a.dist[i].max(0.0)));
            }
            "paragraph"
        }
    };
    g.push_str("/>");
    (g, anchor_type)
}

/// LibreOffice's layout options for a document from Word, as it sets them when it opens a DOCX
/// (an option a file leaves out takes the value of old Writer files, not Word's).
const WORD_COMPAT: &[(&str, bool)] = &[
    ("AddExternalLeading", true),
    ("AddFrameOffsets", true),
    ("AddParaLineSpacingToTableCells", true),
    ("AddParaSpacingToTableCells", true),
    ("AddParaTableSpacing", true),
    ("AddParaTableSpacingAtStart", true),
    ("AddVerticalFrameOffsets", true),
    ("AdjustTableLineHeightsToGridHeight", true),
    ("AlignTabStopPosition", true),
    ("ApplyParagraphMarkFormatToEmptyLineAtEndOfParagraph", true),
    ("ApplyParagraphMarkFormatToNumbering", true),
    ("ApplyTextAttrToEmptyLineAtEndOfParagraph", false),
    ("AutoFirstLineIndentDisregardLineSpace", true),
    ("BackgroundParaOverDrawings", true),
    ("BalanceSpacesAndIdeographicSpaces", false),
    ("ClipAsCharacterAnchoredWriterFlyFrames", false),
    ("ClippedPictures", true),
    ("CollapseEmptyCellPara", true),
    ("ConsiderTextWrapOnObjPos", true),
    ("ContinuousEndnotes", true),
    ("DisableOffPagePositioning", true),
    ("DoNotCaptureDrawObjsOnPage", true),
    ("DoNotJustifyLinesWithManualBreak", false),
    ("DoNotMirrorRtlDrawObjs", true),
    ("DoNotResetParaAttrsForNumFont", false),
    ("DropCapPunctuation", true),
    ("EmptyDbFieldHidesPara", true),
    ("FootnoteInColumnToPageEnd", true),
    ("ForceTopAlignmentInCellWithFloatingAnchor", false),
    ("FrameAutowidthWithMorePara", true),
    ("GutterAtTop", false),
    ("HeaderSpacingBelowLastPara", true),
    ("HiddenParagraphMarkPerLineProperties", true),
    ("HyphenateURLs", false),
    ("IgnoreFirstLineIndentInNumbering", false),
    ("IgnoreHiddenCharsForLineCalculation", true),
    ("IgnoreTabsAndBlanksForLineCalculation", true),
    ("InvertBorderSpacing", true),
    ("IsKernAsianPunctuation", false),
    ("JustifyLinesWithShrinking", false),
    ("ListLabelAlignmentIgnoresDirection", false),
    ("MathBaselineAlignment", true),
    ("MinRowHeightInclBorder", true),
    ("MsWordCompGridMetrics", true),
    ("MsWordCompMinLineHeightByFly", true),
    ("MsWordCompTrailingBlanks", true),
    ("MsWordUlTrailSpace", false),
    ("NoClippingWithWrapPolygon", true),
    ("NoGapAfterNoteNumber", true),
    ("NoNumberingShowFollowBy", true),
    ("OutlineLevelYieldsNumbering", false),
    ("PaintHellOverHeaderFooter", true),
    ("PropLineSpacingShrinksFirstLine", true),
    ("SmallCapsPercentage66", false),
    ("StylesNoDefault", false),
    ("SubtractFlysAnchoredAtFlys", false),
    ("SurroundTextWrapSmall", true),
    ("TabAtLeftIndentForParagraphsInList", true),
    ("TabOverMargin", true),
    ("TabOverSpacing", true),
    ("TabOverflow", true),
    ("TableRowKeep", true),
    ("TabsRelativeToIndent", false),
    ("TreatSingleColumnBreakAsPageBreak", true),
    ("UnbreakableNumberings", true),
    ("UnxForceZeroExtLeading", false),
    ("UseFormerLineSpacing", false),
    ("UseFormerObjectPositioning", false),
    ("UseFormerTextWrapping", false),
    ("UseOldNumbering", false),
    ("UseOldPrinterMetrics", false),
    ("UseVariableWidthNBSP", false),
];

/// `settings.xml` with Word's compatibility. LibreOffice resolves the `ooo:` of the set's name:
/// without `xmlns:ooo` it ignores the whole set.
fn word_settings(version: &str, c: Option<&crate::docx::Compat>) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-settings xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:config=\"urn:oasis:names:tc:opendocument:xmlns:config:1.0\" xmlns:ooo=\"http://openoffice.org/2004/office\" office:version=\"{version}\"><office:settings><config:config-item-set config:name=\"ooo:configuration-settings\">"
    );
    // Without it LibreOffice lays the text out with the printer's metrics, as in old files.
    s.push_str("<config:config-item config:name=\"PrinterIndependentLayout\" config:type=\"string\">high-resolution</config:config-item>");
    for (k, v) in WORD_COMPAT {
        // Three follow the document's own settings, as LibreOffice reads them.
        let v = match (*k, c) {
            ("AddParaTableSpacing", Some(c)) => c.add_spacing,
            ("AdjustTableLineHeightsToGridHeight", Some(c)) => c.grid_in_tables,
            ("DoNotCaptureDrawObjsOnPage", Some(c)) => c.mode >= 12,
            _ => *v,
        };
        s.push_str(&format!("<config:config-item config:name=\"{k}\" config:type=\"boolean\">{v}</config:config-item>"));
    }
    s.push_str("</config:config-item-set></office:settings></office:document-settings>");
    s
}

/// Now, as ODF dates are written (local time, no zone).
fn now_iso() -> String {
    let (y, mo, d, _, h, mi, s) = glove_ui::local_time();
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}")
}


/// Read, write, read again: the documents come back the same (task 3.3's round trip and
/// 4.1). `ODT_RT_OUT=dir` keeps the files written, for the validators and LibreOffice.
#[cfg(test)]
pub(crate) mod round_trip {
    use std::rc::Rc;

    use crate::rich::{Doc, Para};

    fn r1(x: f32) -> String {
        format!("{:.1}", x + 0.0)
    }

    fn para_line(p: &Para) -> String {
        let s = &p.style;
        let mut l = format!(
            "{:?} al={:?} li={} ri={} fi={} sb={} sa={} ls={:.2} rule={:?} role={:?} list={:?} cell={:?} pb={} kn={} kl={} sh={:?} bd={:?} fg={:?}",
            p.text,
            s.align,
            r1(s.left_indent),
            r1(s.right_indent),
            r1(s.first_indent),
            r1(s.space_before),
            r1(s.space_after),
            s.line_spacing,
            match s.line_rule {
                crate::rich::LineRule::Multiple => "multiple".to_string(),
                crate::rich::LineRule::Exact(x) => format!("exact {}", r1(x)),
                crate::rich::LineRule::AtLeast(x) => format!("at least {}", r1(x)),
            },
            s.role,
            s.list.map(|l| (l.numbered, l.level, l.start)),
            s.cell.map(|c| (c.row, c.col, c.span, c.vmerge)),
            s.page_break_before,
            s.keep_next,
            s.keep_lines,
            s.shading,
            s.borders.as_ref().map(|b| b.sides.map(|x| x.map(|x| (r1(x.width), x.color)))),
            s.foreign.as_ref().map(|f| f.kind.clone()),
        );
        let mut pos = 0;
        for r in &p.runs {
            let c = &r.style;
            l.push_str(&format!(
                "\n    [{}] {} {} b{} i{} u{} s{} {:?} {:?} sc{} caps{} smc{} sp{} hid{} {:?} n{:?} img{:?} fld{:?} fg{:?}",
                &p.text[pos..pos + r.len],
                c.family,
                r1(c.size),
                c.bold as u8,
                c.italic as u8,
                c.underline as u8,
                c.strike as u8,
                c.color,
                c.highlight,
                c.script,
                c.caps as u8,
                c.small_caps as u8,
                r1(c.spacing),
                c.hidden as u8,
                c.link,
                c.note,
                c.image.as_ref().map(|i| (r1(i.w), r1(i.h), i.anchor.as_ref().map(|a| (a.from_x, a.from_y, r1(a.x), r1(a.y), a.wrap)))),
                c.field.as_ref().map(|f| f.kind.clone()),
                c.foreign.as_ref().map(|f| (f.kind.clone(), f.pair.map(|p| p.1))),
            ));
            pos += r.len;
        }
        l
    }

    /// Everything a reader of the document sees, ids left out.
    fn summary(d: &Doc) -> Vec<String> {
        let mut v: Vec<String> = d.paras.iter().map(para_line).collect();
        for (s, range) in super::section_list(d) {
            v.push(format!("section {range:?} {:?} {}", s.start, super::fingerprint(&s, false)));
        }
        for n in &d.notes {
            v.push(format!("note {} {:?} {}", n.id, n.text, n.endnote));
        }
        let mut ids: Vec<&u32> = d.tables.keys().collect();
        ids.sort();
        for id in ids {
            let t = &d.tables[id];
            let mut cells: Vec<_> = t.cells.iter().map(|(k, c)| format!("{k:?}={:?}/{:?}/{:?}", c.shading, c.valign, c.borders.map(|b| b.map(|b| (r1(b.width), b.color, b.style))))).collect();
            cells.sort();
            v.push(format!(
                "table {id} w={:?} al={:?} in={} widths={:?} rows={:?} cells={cells:?}",
                t.width.map(r1),
                t.align,
                r1(t.indent),
                t.widths.iter().map(|w| format!("{w:.3}")).collect::<Vec<_>>(),
                t.rows.iter().map(|r| (r.height.map(r1), r.exact, r.header, r.cant_split)).collect::<Vec<_>>()
            ));
        }
        v.push(format!("props {:?} {:?} {:?}", d.props.title, d.props.creator, d.props.keywords));
        v
    }

    pub(crate) fn compare(name: &str, a: &Doc, b: &Doc) -> Vec<String> {
        let (sa, sb) = (summary(a), summary(b));
        let mut out = Vec::new();
        if sa.len() != sb.len() {
            out.push(format!("{name}: {} lines, then {}", sa.len(), sb.len()));
        }
        for (x, y) in sa.iter().zip(&sb) {
            if x != y {
                out.push(format!("{name}:\n  before: {x}\n  after:  {y}"));
                if out.len() > 6 {
                    break;
                }
            }
        }
        out
    }

    fn fixtures() -> Vec<std::path::PathBuf> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs");
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "odt")).collect();
        v.sort();
        v
    }

    fn keep(name: &str, bytes: &[u8]) {
        if let Some(dir) = std::env::var_os("ODT_RT_OUT") {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(std::path::Path::new(&dir).join(name), bytes);
        }
    }

    /// Saved over the file it came from: the same document.
    #[test]
    fn own_documents_come_back() {
        let mut fails = Vec::new();
        for f in fixtures() {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let a = super::super::read(&std::fs::read(&f).unwrap()).unwrap();
            let bytes = super::write(&a).unwrap();
            keep(&name, &bytes);
            match super::super::read(&bytes) {
                Ok(b) => fails.extend(compare(&name, &a, &b)),
                Err(e) => fails.push(format!("{name}: {e:?}")),
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }

    /// Written without the file it came from (every style made again): the same document,
    /// what the Editor keeps as XML aside.
    #[test]
    fn own_documents_written_from_scratch() {
        let mut fails = Vec::new();
        for f in fixtures() {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let mut a = super::super::read(&std::fs::read(&f).unwrap()).unwrap();
            a.origin = None;
            let bytes = super::write(&a).unwrap();
            keep(&format!("fresh-{name}"), &bytes);
            match super::super::read(&bytes) {
                Ok(b) => fails.extend(compare(&format!("fresh {name}"), &a, &b)),
                Err(e) => fails.push(format!("fresh {name}: {e:?}")),
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }

    fn part<'p>(pkg: &'p crate::office::package::Package, name: &str) -> crate::office::dom::Element {
        crate::office::dom::parse(pkg.text(name).unwrap()).unwrap().root
    }

    fn find_all<'e>(e: &'e crate::office::dom::Element, name: &str, out: &mut Vec<&'e crate::office::dom::Element>) {
        for c in e.elements() {
            if c.name == name {
                out.push(c);
            }
            find_all(c, name, out);
        }
    }

    /// Edits a paragraph with no preserved item: appends text to it.
    fn edit_plain_paragraph(d: &mut Doc) {
        match d.paras.iter_mut().find(|p| !p.text.is_empty() && !p.text.contains(crate::rich::NOTE_CHAR) && p.style.foreign.is_none() && p.style.cell.is_none()) {
            Some(p) => {
                p.text.push_str(" editado");
                p.runs.last_mut().unwrap().len += " editado".len();
            }
            None => {
                let style = Rc::new(crate::rich::CharStyle::default());
                d.paras.push(Para::new("editado", style, crate::rich::ParaStyle::default()));
            }
        }
    }

    /// Task 4.2: a text box and a shape come back as they were after another paragraph is
    /// edited; the parts the Editor does not write keep their bytes (the same SHA-256).
    #[test]
    fn preserved_items_and_parts_intact() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs");
        for (file, el) in [("27-textbox.odt", "draw:frame"), ("28-shape.odt", "draw:custom-shape"), ("20-image-inline.odt", "draw:image")] {
            let bytes = std::fs::read(dir.join(file)).unwrap();
            let mut d = super::super::read(&bytes).unwrap();
            edit_plain_paragraph(&mut d);
            let out = super::write(&d).unwrap();
            keep(&format!("edited-{file}"), &out);
            let a = crate::office::package::Package::read(&bytes).unwrap();
            let b = crate::office::package::Package::read(&out).unwrap();
            let (mut ea, mut eb) = (Vec::new(), Vec::new());
            let (ra, rb) = (part(&a, "content.xml"), part(&b, "content.xml"));
            find_all(&ra, el, &mut ea);
            find_all(&rb, el, &mut eb);
            assert!(!ea.is_empty(), "{file}: no {el}");
            if el != "draw:image" {
                assert_eq!(ea, eb, "{file}: {el} changed");
            } else {
                // The picture keeps its part, with the same bytes.
                let href = ea[0].attr("xlink:href").unwrap();
                assert_eq!(eb[0].attr("xlink:href"), Some(href));
            }
            assert!(b.text("content.xml").unwrap().contains("editado"));
            for p in &a.parts {
                if matches!(p.name.as_str(), "content.xml" | "styles.xml" | "meta.xml" | "settings.xml" | "META-INF/manifest.xml" | "mimetype") || p.name.starts_with("Thumbnails/") {
                    continue;
                }
                let q = b.get(&p.name).unwrap_or_else(|| panic!("{file}: {} is gone", p.name));
                assert_eq!(q.data, p.data, "{file}: {} changed", p.name);
            }
        }
    }

    /// A bookmark whose end was deleted is not written half.
    #[test]
    fn orphan_markers_are_dropped() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs");
        let mut d = super::super::read(&std::fs::read(dir.join("24-hyperlinks-bookmarks.odt")).unwrap()).unwrap();
        let mut removed = false;
        for p in d.paras.iter_mut() {
            let mut pos = 0;
            let mut cut = None;
            for (i, r) in p.runs.iter().enumerate() {
                if r.style.foreign.as_ref().is_some_and(|f| f.pair.is_some_and(|x| x.1 == crate::preserve::Edge::End) && f.kind == crate::preserve::ForeignKind::Bookmark) {
                    cut = Some((i, pos, r.len));
                }
                pos += r.len;
            }
            if let Some((i, at, len)) = cut {
                p.runs.remove(i);
                p.text.replace_range(at..at + len, "");
                removed = true;
                break;
            }
        }
        assert!(removed);
        let out = super::write(&d).unwrap();
        let pkg = crate::office::package::Package::read(&out).unwrap();
        let c = pkg.text("content.xml").unwrap();
        assert!(!c.contains("text:bookmark-start") && !c.contains("text:bookmark-end"), "half a bookmark was written");
        super::super::read(&out).unwrap();
    }

    /// A document made in the Editor: styles, a list, a table, a note and a header.
    #[test]
    fn editor_document() {
        use crate::rich::{CharStyle, HeaderFooter, List, ParaStyle, Role};
        let mut d = Doc::new();
        let cs = Rc::new(CharStyle::default());
        let bold = Rc::new(CharStyle { bold: true, ..CharStyle::default() });
        let mut title = Para::new("Relatório", cs.clone(), ParaStyle::default());
        let mut tc = CharStyle::default();
        Role::Title.apply(&mut tc, &mut title.style);
        title.runs[0].style = Rc::new(tc);
        let mut p = Para::new("Texto  com espaços e negrito", cs.clone(), ParaStyle::default());
        let cut = p.text.find("negrito").unwrap();
        p.runs = vec![crate::rich::Run { len: cut, style: cs.clone() }, crate::rich::Run { len: p.text.len() - cut, style: bold }];
        let item = |t: &str, level: u8| Para::new(t, cs.clone(), ParaStyle { list: Some(List { numbered: true, level, def: None, start: if t == "um" { Some(1) } else { None } }), left_indent: crate::rich::LIST_INDENT * (level as f32 + 1.0), first_indent: -crate::rich::LIST_INDENT, ..ParaStyle::default() });
        d.paras = vec![title, p, item("um", 0), item("dois", 0), item("dois.um", 1), item("três", 0)];
        d.header = HeaderFooter { center: "Cabeçalho {página}".into(), ..HeaderFooter::default() };
        d.props.title = "Relatório".into();
        let bytes = super::write(&d).unwrap();
        keep("editor-document.odt", &bytes);
        let b = super::super::read(&bytes).unwrap();
        let texts: Vec<&str> = b.paras.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts, ["Relatório", "Texto  com espaços e negrito", "um", "dois", "dois.um", "três"]);
        assert_eq!(b.paras[0].style.role, Role::Title);
        assert!(b.paras[1].runs.last().unwrap().style.bold);
        assert_eq!(b.paras[4].style.list.map(|l| l.level), Some(1));
        assert!(b.section.header.default.as_ref().is_some_and(|h| h.plain_text().contains("Cabeçalho")));
        assert_eq!(b.props.title, "Relatório");
    }
}
