//! The styles of an OpenDocument: font faces, the default and named styles (to the
//! `StyleSheet`), the automatic styles of `content.xml` and of `styles.xml` (kept apart: their
//! names repeat), list styles (to `ListDef`), page layouts and master pages.
//!
//! ODF inheritance: default style → named styles (`style:parent-style-name`) → automatic
//! style (the direct formatting, with the named style as parent).

use std::collections::HashMap;
use std::rc::Rc;

use super::props::{len, para_props, text_props};
use crate::lists::{LevelDef, ListDef, NumFormat, Suffix};
use crate::office::dom::Element;
use crate::preserve::Residue;
use crate::rich::{CharStyle, Columns, PageSetup, ParaStyle, Role};
use crate::styles::{CharProps, ParaProps, StyleDef, StyleKind, StyleSheet};

/// Which set of automatic styles a part uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auto {
    /// `content.xml` (the body).
    Content,
    /// `styles.xml` (headers and footers).
    Styles,
}

/// An automatic style: its parent and properties.
#[derive(Clone, Debug, Default)]
pub struct AutoStyle {
    pub parent: Option<String>,
    pub chars: CharProps,
    pub char_res: Option<Rc<Residue>>,
    pub para: ParaProps,
    pub para_res: Option<Rc<Residue>>,
    pub master: Option<String>,
    pub list_style: Option<String>,
    /// The whole element (table, cell, row, column, graphic and section properties).
    pub el: Element,
}

/// A page layout: paper and margins (the text's, header and footer counted in), columns, and
/// where the header and footer go.
#[derive(Clone, Debug, Default)]
pub struct PageLayout {
    pub page: PageSetup,
    pub columns: Columns,
    /// Room the header takes from the top margin (its height and the space under it), and
    /// the footer from the bottom one.
    pub header_room: Option<HfRoom>,
    pub footer_room: Option<HfRoom>,
    /// The page's colour (`fo:background-color`, a solid `draw:fill`).
    pub background: Option<[u8; 4]>,
}

/// The height of a header or footer (fixed, or the least with its content growing it) and
/// the space between it and the body.
#[derive(Clone, Copy, Debug, Default)]
pub struct HfRoom {
    pub height: f32,
    pub fixed: bool,
    pub spacing: f32,
}

impl HfRoom {
    /// The room it takes from the margin with content `content_h` high.
    pub fn with(&self, content_h: f32) -> f32 {
        (if self.fixed { self.height } else { self.height.max(content_h) }) + self.spacing
    }
}

/// A master page: its layout, header and footer elements, and the master of the next page.
#[derive(Clone, Debug, Default)]
pub struct Master {
    pub name: String,
    pub layout: String,
    pub next: Option<String>,
    /// Has a first-page header or footer element, even a hidden one (a first page without).
    pub first_page: bool,
    /// The element as it was, written back when nothing in it changed.
    pub el: Element,
    pub header: Option<Element>,
    pub header_left: Option<Element>,
    pub header_first: Option<Element>,
    pub footer: Option<Element>,
    pub footer_left: Option<Element>,
    pub footer_first: Option<Element>,
}

#[derive(Clone, Debug, Default)]
pub struct Styles {
    /// `style:font-face` name → family.
    pub fonts: HashMap<String, String>,
    pub sheet: StyleSheet,
    /// Named styles' master page (a paragraph with one begins a page of that master).
    pub named_master: HashMap<String, String>,
    /// Named paragraph styles' list style.
    pub named_list: HashMap<String, String>,
    /// Named styles of other families (graphic, table…): name → element.
    pub named_other: HashMap<String, Element>,
    pub auto_content: HashMap<String, AutoStyle>,
    pub auto_styles: HashMap<String, AutoStyle>,
    /// List styles by name, with the id each got in `Doc.lists`.
    pub lists: HashMap<String, ListDef>,
    pub outline: Option<ListDef>,
    pub layouts: HashMap<String, PageLayout>,
    pub masters: Vec<Master>,
    /// The default graphic style's properties (`style:default-style` of family graphic): what
    /// a frame's or a shape's own style does not say.
    pub default_graphic: Option<Element>,
}

/// `ListDef.source` of the headings' numbering (`text:outline-style`).
pub const OUTLINE: &str = "text:outline-style";

/// The role a named ODF style plays in the Editor's Style menu.
fn role_of(name: &str) -> Option<Role> {
    Some(match name {
        "Heading_20_1" | "Heading 1" => Role::Chapter,
        "Heading_20_2" | "Heading 2" => Role::Section,
        "Heading_20_3" | "Heading 3" => Role::Subsection,
        "Title" => Role::Title,
        "Quotations" | "Quote" => Role::Quote,
        "Text_20_body" | "Text body" | "Body_20_Text" => Role::Body,
        "Contents_20_1" => Role::Toc,
        _ => return None,
    })
}

impl Styles {
    /// Reads `styles.xml` (may be missing) and the styles of `content.xml`. List ids start at
    /// `first_list`.
    pub fn read(styles: Option<&Element>, content: &Element) -> Styles {
        let mut s = Styles { sheet: StyleSheet { styles: Vec::new(), default_chars: CharProps::default(), default_para: ParaProps::default(), defaults: Default::default() }, ..Default::default() };
        for root in styles.into_iter().chain(std::iter::once(content)) {
            if let Some(decls) = root.child("office:font-face-decls") {
                for f in decls.children_named("style:font-face") {
                    if let Some(name) = f.attr("style:name") {
                        let family = f.attr("svg:font-family").map(|v| v.trim_matches(|c| c == '\'' || c == '"').to_string()).unwrap_or_else(|| name.to_string());
                        s.fonts.insert(name.to_string(), family);
                    }
                }
            }
        }
        // Defaults and named styles.
        s.sheet.default_chars.family = Some("Liberation Serif".into());
        s.sheet.default_chars.size = Some(12.0);
        let named: Vec<&Element> = styles.and_then(|r| r.child("office:styles")).map(|e| e.elements().collect()).unwrap_or_default();
        for el in &named {
            if el.is("style:default-style") && el.attr("style:family") == Some("graphic") {
                s.default_graphic = el.child("style:graphic-properties").cloned();
            }
            if el.is("style:default-style") && el.attr("style:family") == Some("paragraph") {
                if let Some(tp) = el.child("style:text-properties") {
                    let (c, _) = text_props(tp, 12.0, &s.fonts);
                    merge_chars(&mut s.sheet.default_chars, &c);
                    s.sheet.defaults.kerning = tp.attr("style:letter-kerning").map(|v| v == "true");
                }
                if let Some(pp) = el.child("style:paragraph-properties") {
                    let (p, _) = para_props(pp);
                    s.sheet.default_para = p;
                }
            }
        }
        let raw: HashMap<&str, &Element> = named.iter().filter(|e| e.is("style:style")).filter_map(|e| e.attr("style:name").map(|n| (n, *e))).collect();
        let mut order: Vec<&str> = named.iter().filter(|e| e.is("style:style")).filter_map(|e| e.attr("style:name")).collect();
        order.dedup();
        for name in order {
            s.build_named(name, &raw);
        }
        for el in &named {
            match el.name.as_str() {
                "text:list-style" => s.add_list(el),
                "text:outline-style" => {
                    let mut def = list_def(el, 0, &s.fonts);
                    def.source = Some(OUTLINE.to_string());
                    if def.levels.iter().any(|l| l.format != NumFormat::None) {
                        s.outline = Some(def);
                    }
                }
                _ => {}
            }
        }
        // Automatic styles of both parts, and their list styles.
        if let Some(a) = styles.and_then(|r| r.child("office:automatic-styles")) {
            s.auto_styles = s.read_auto(a);
        }
        if let Some(a) = content.child("office:automatic-styles") {
            s.auto_content = s.read_auto(a);
        }
        // Page layouts (styles.xml automatic styles) and master pages.
        if let Some(a) = styles.and_then(|r| r.child("office:automatic-styles")) {
            for pl in a.children_named("style:page-layout") {
                if let Some(n) = pl.attr("style:name") {
                    s.layouts.insert(n.to_string(), page_layout(pl));
                }
            }
        }
        if let Some(m) = styles.and_then(|r| r.child("office:master-styles")) {
            for mp in m.children_named("style:master-page") {
                // LibreOffice before ODF 1.3 wrote the first page's as `loext:header-first`.
                let any = |n: &str| mp.child(n).or_else(|| n.strip_prefix("style:").and_then(|l| mp.child(&format!("loext:{l}"))));
                let shown = |n: &str| any(n).filter(|e| e.attr("style:display") != Some("false")).cloned();
                s.masters.push(Master {
                    name: mp.attr("style:name").unwrap_or_default().to_string(),
                    layout: mp.attr("style:page-layout-name").unwrap_or_default().to_string(),
                    next: mp.attr("style:next-style-name").filter(|n| !n.is_empty()).map(str::to_string),
                    header: shown("style:header"),
                    header_left: shown("style:header-left"),
                    header_first: shown("style:header-first"),
                    footer: shown("style:footer"),
                    footer_left: shown("style:footer-left"),
                    footer_first: shown("style:footer-first"),
                    first_page: any("style:header-first").is_some() || any("style:footer-first").is_some(),
                    el: mp.clone(),
                });
            }
        }
        // List ids in a fixed order (by name), so a document reads the same every time.
        let mut names: Vec<String> = s.lists.keys().cloned().collect();
        names.sort();
        for (i, n) in names.iter().enumerate() {
            if let Some(d) = s.lists.get_mut(n) {
                d.id = i as u32 + 1;
            }
        }
        if let Some(o) = s.outline.as_mut() {
            o.id = names.len() as u32 + 1;
        }
        s
    }

    /// Builds a named style after its parent (a percentage size counts from the parent's).
    fn build_named(&mut self, name: &str, raw: &HashMap<&str, &Element>) {
        if self.sheet.get(name).is_some() || self.named_other.contains_key(name) {
            return;
        }
        let Some(el) = raw.get(name) else { return };
        let family = el.attr("style:family").unwrap_or("paragraph");
        if family != "paragraph" && family != "text" {
            self.named_other.insert(name.to_string(), (*el).clone());
            return;
        }
        let parent = el.attr("style:parent-style-name").map(str::to_string);
        if let Some(p) = &parent {
            if p != name {
                self.build_named(p, raw);
            }
        }
        let parent_size = {
            let (cs, _) = self.sheet.resolve(parent.as_deref().filter(|p| self.sheet.get(p).is_some()), None);
            cs.size
        };
        let kind = if family == "text" { StyleKind::Character } else { StyleKind::Paragraph };
        let mut d = StyleDef::new(name, el.attr("style:display-name").unwrap_or(name), kind);
        d.based_on = parent.filter(|p| self.sheet.get(p).is_some());
        d.next = el.attr("style:next-style-name").map(str::to_string);
        d.outline = el.attr("style:default-outline-level").and_then(|v| v.parse().ok());
        d.role = if kind == StyleKind::Paragraph { role_of(name) } else { None };
        let mut res = Residue { format: Some(crate::preserve::Format::Odt), ..Residue::default() };
        if let Some(tp) = el.child("style:text-properties") {
            let (c, r) = text_props(tp, parent_size, &self.fonts);
            d.chars = c;
            if let Some(r) = r {
                res.attrs.extend(r.attrs.iter().cloned());
            }
        }
        if let Some(pp) = el.child("style:paragraph-properties") {
            let (p, r) = para_props(pp);
            d.para = p;
            if let Some(r) = r {
                res.attrs.extend(r.attrs.iter().cloned());
            }
        }
        if !res.is_empty() {
            d.residue = Some(Rc::new(res));
        }
        if let Some(m) = el.attr("style:master-page-name").filter(|m| !m.is_empty()) {
            self.named_master.insert(name.to_string(), m.to_string());
        }
        if let Some(l) = el.attr("style:list-style-name").filter(|m| !m.is_empty()) {
            self.named_list.insert(name.to_string(), l.to_string());
        }
        self.sheet.put(d);
    }

    fn add_list(&mut self, el: &Element) {
        if let Some(n) = el.attr("style:name") {
            let mut def = list_def(el, 0, &self.fonts);
            def.source = Some(n.to_string());
            self.lists.insert(n.to_string(), def);
        }
    }

    fn read_auto(&mut self, root: &Element) -> HashMap<String, AutoStyle> {
        let mut out = HashMap::new();
        for el in root.elements() {
            match el.name.as_str() {
                "text:list-style" => self.add_list(el),
                "style:style" => {
                    let Some(name) = el.attr("style:name") else { continue };
                    let parent = el.attr("style:parent-style-name").map(str::to_string);
                    let parent_size = self.sheet.resolve(parent.as_deref().filter(|p| self.sheet.get(p).is_some()), None).0.size;
                    let (chars, char_res) = el.child("style:text-properties").map(|tp| text_props(tp, parent_size, &self.fonts)).unwrap_or_default();
                    let (para, para_res) = el.child("style:paragraph-properties").map(para_props).unwrap_or_default();
                    out.insert(
                        name.to_string(),
                        AutoStyle {
                            parent,
                            chars,
                            char_res,
                            para,
                            para_res,
                            master: el.attr("style:master-page-name").filter(|m| !m.is_empty()).map(str::to_string),
                            list_style: el.attr("style:list-style-name").filter(|m| !m.is_empty()).map(str::to_string),
                            el: el.clone(),
                        },
                    );
                }
                _ => {}
            }
        }
        out
    }

    pub fn auto(&self, set: Auto) -> &HashMap<String, AutoStyle> {
        match set {
            Auto::Content => &self.auto_content,
            Auto::Styles => &self.auto_styles,
        }
    }

    /// The character and paragraph values of a paragraph with style `name`, and the named
    /// style behind it.
    pub fn para_style(&self, name: Option<&str>, set: Auto) -> (CharStyle, ParaStyle) {
        let Some(name) = name else { return self.sheet.resolve(None, None) };
        if let Some(a) = self.auto(set).get(name) {
            let named = a.parent.as_deref().filter(|p| self.sheet.get(p).is_some());
            let (mut cs, mut ps) = self.sheet.resolve(named, None);
            a.chars.apply(&mut cs);
            a.para.apply(&mut ps);
            cs.residue = a.char_res.clone();
            let mut r = a.para_res.as_deref().cloned().unwrap_or(Residue { format: Some(crate::preserve::Format::Odt), ..Residue::default() });
            r.para_chars = Some(Rc::new((a.chars.clone(), a.char_res.clone())));
            r.style_attrs = a.el.attrs.iter().filter(|(k, _)| !matches!(k.as_str(), "style:name" | "style:family" | "style:parent-style-name" | "style:master-page-name" | "style:display-name")).cloned().collect();
            ps.residue = Some(Rc::new(r));
            return (cs, ps);
        }
        let (cs, mut ps) = self.sheet.resolve(self.sheet.get(name).map(|_| name), None);
        ps.residue = Some(Rc::new(Residue { format: Some(crate::preserve::Format::Odt), para_chars: Some(Rc::new((CharProps::default(), None))), ..Residue::default() }));
        (cs, ps)
    }

    /// The character values of a span with style `name` over the paragraph's `base`.
    pub fn char_style(&self, name: &str, set: Auto, base: &CharStyle) -> CharStyle {
        let mut cs = base.clone();
        let named = |cs: &mut CharStyle, id: &str| {
            for s in self.sheet.chain(id) {
                s.chars.apply(cs);
            }
            cs.style = Some(Rc::from(id));
        };
        if let Some(a) = self.auto(set).get(name) {
            if let Some(p) = a.parent.as_deref().filter(|p| self.sheet.get(p).is_some()) {
                named(&mut cs, p);
            }
            a.chars.apply(&mut cs);
            if a.char_res.is_some() {
                cs.residue = a.char_res.clone();
            }
        } else if self.sheet.get(name).is_some() {
            named(&mut cs, name);
        }
        cs
    }

    /// The master page a paragraph style begins, if any.
    pub fn master_of(&self, name: &str, set: Auto) -> Option<&str> {
        if let Some(a) = self.auto(set).get(name) {
            if let Some(m) = &a.master {
                return Some(m);
            }
            return a.parent.as_deref().and_then(|p| self.named_master.get(p)).map(String::as_str);
        }
        self.named_master.get(name).map(String::as_str)
    }

    /// The list style a paragraph style carries, if any.
    pub fn list_of(&self, name: &str, set: Auto) -> Option<&str> {
        if let Some(a) = self.auto(set).get(name) {
            if let Some(l) = &a.list_style {
                return Some(l);
            }
            return a.parent.as_deref().and_then(|p| self.list_of_named(p));
        }
        self.list_of_named(name)
    }

    fn list_of_named(&self, name: &str) -> Option<&str> {
        let mut cur = Some(name);
        let mut n = 0;
        while let Some(c) = cur {
            if let Some(l) = self.named_list.get(c) {
                return Some(l);
            }
            cur = self.sheet.get(c).and_then(|s| s.based_on.as_deref());
            n += 1;
            if n > 32 {
                break;
            }
        }
        None
    }

    /// The properties element `child` (`style:table-cell-properties`…) of a style of another
    /// family, automatic first, merged over its named parents.
    pub fn other_props(&self, name: &str, set: Auto, child: &str) -> Element {
        let mut chain: Vec<&Element> = Vec::new();
        let mut cur: Option<&Element> = self.auto(set).get(name).map(|a| &a.el).or_else(|| self.named_other.get(name));
        while let Some(e) = cur {
            if chain.len() > 16 {
                break;
            }
            chain.push(e);
            cur = e.attr("style:parent-style-name").and_then(|p| self.named_other.get(p));
        }
        let mut out = Element::new(child);
        for e in chain.iter().rev() {
            if let Some(c) = e.child(child) {
                for (k, v) in &c.attrs {
                    match out.attrs.iter_mut().find(|(ok, _)| ok == k) {
                        Some(slot) => slot.1 = v.clone(),
                        None => out.attrs.push((k.clone(), v.clone())),
                    }
                }
                out.children.extend(c.children.iter().cloned());
            }
        }
        out
    }

    pub fn master(&self, name: &str) -> Option<&Master> {
        self.masters.iter().find(|m| m.name == name)
    }

    pub fn layout_of(&self, master: &Master) -> PageLayout {
        self.layouts.get(&master.layout).cloned().unwrap_or_default()
    }
}

/// Character properties `b` over `a`.
fn merge_chars(a: &mut CharProps, b: &CharProps) {
    macro_rules! over {
        ($($f:ident),*) => {$(if b.$f.is_some() { a.$f = b.$f.clone(); })*};
    }
    over!(family, size, bold, italic, underline, strike, color, highlight, script, caps, small_caps, spacing, hidden, lang, scripts);
}

/// A list style to a definition with nine levels.
pub fn list_def(el: &Element, id: u32, fonts: &HashMap<String, String>) -> ListDef {
    let mut def = ListDef::numbered(id);
    let mut any_bullet = false;
    for lv in el.elements() {
        let Some(level) = lv.attr("text:level").and_then(|v| v.parse::<usize>().ok()).filter(|l| (1..=9).contains(l)) else { continue };
        let i = level - 1;
        let mut d = LevelDef::numbered(i as u8);
        match lv.name.as_str() {
            "text:list-level-style-number" | "text:outline-level-style" => {
                d.format = match lv.attr("style:num-format").unwrap_or("") {
                    "1" => NumFormat::Decimal,
                    "a" => NumFormat::LowerLetter,
                    "A" => NumFormat::UpperLetter,
                    "i" => NumFormat::LowerRoman,
                    "I" => NumFormat::UpperRoman,
                    _ => NumFormat::None,
                };
                let shown = lv.attr("text:display-levels").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, level);
                let nums: Vec<String> = (level + 1 - shown..=level).map(|k| format!("%{k}")).collect();
                let body = if d.format == NumFormat::None { String::new() } else { nums.join(".") };
                d.text = format!("{}{}{}", lv.attr("style:num-prefix").unwrap_or(""), body, lv.attr("style:num-suffix").unwrap_or(""));
                d.start = lv.attr("text:start-value").and_then(|v| v.parse().ok()).unwrap_or(1);
            }
            "text:list-level-style-bullet" | "text:list-level-style-image" => {
                any_bullet = true;
                d.format = NumFormat::Bullet;
                d.text = lv.attr("text:bullet-char").unwrap_or("•").to_string();
                d.font = lv.child("style:text-properties").and_then(|t| t.attr("style:font-name").map(|f| fonts.get(f).cloned().unwrap_or_else(|| f.to_string())).or_else(|| t.attr("fo:font-family").map(str::to_string)));
            }
            _ => continue,
        }
        if let Some(lp) = lv.child("style:list-level-properties") {
            if let Some(al) = lp.child("style:list-level-label-alignment") {
                let margin = al.attr("fo:margin-left").and_then(len).unwrap_or(0.0);
                let indent = al.attr("fo:text-indent").and_then(len).unwrap_or(0.0);
                d.indent = margin;
                d.hanging = -indent;
                d.suffix = match al.attr("text:label-followed-by") {
                    Some("space") => Suffix::Space,
                    Some("nothing") => Suffix::Nothing,
                    _ => Suffix::Tab,
                };
            } else {
                let before = lp.attr("text:space-before").and_then(len).unwrap_or(0.0);
                let width = lp.attr("text:min-label-width").and_then(len).unwrap_or(0.0);
                d.indent = before + width;
                d.hanging = width;
            }
        }
        def.levels[i] = d;
    }
    let _ = any_bullet;
    def
}

fn page_layout(pl: &Element) -> PageLayout {
    let mut out = PageLayout::default();
    let Some(p) = pl.child("style:page-layout-properties") else { return out };
    let g = |n: &str| p.attr(n).and_then(len);
    let pg = &mut out.page;
    if let Some(v) = g("fo:page-width") {
        pg.width = v;
    }
    if let Some(v) = g("fo:page-height") {
        pg.height = v;
    }
    let m = g("fo:margin");
    pg.margin_left = g("fo:margin-left").or(m).unwrap_or(pg.margin_left);
    pg.margin_right = g("fo:margin-right").or(m).unwrap_or(pg.margin_right);
    pg.margin_top = g("fo:margin-top").or(m).unwrap_or(pg.margin_top);
    pg.margin_bottom = g("fo:margin-bottom").or(m).unwrap_or(pg.margin_bottom);
    // The page's padding (inside its border, if any) keeps the text further in, as Writer
    // lays it: part of the margins here, written back as margins.
    let pad = g("fo:padding");
    pg.margin_left += g("fo:padding-left").or(pad).unwrap_or(0.0);
    pg.margin_right += g("fo:padding-right").or(pad).unwrap_or(0.0);
    pg.margin_top += g("fo:padding-top").or(pad).unwrap_or(0.0);
    pg.margin_bottom += g("fo:padding-bottom").or(pad).unwrap_or(0.0);
    if let Some(c) = p.child("style:columns") {
        out.columns = columns(c);
    }
    out.background = match p.attr("draw:fill") {
        Some("solid") => p.attr("draw:fill-color").and_then(super::props::color),
        Some("none") => None,
        _ => p.attr("fo:background-color").and_then(super::props::color),
    }
    .filter(|c| *c != [255, 255, 255, 255]);
    let room = |n: &str, spacing: &str| {
        let hf = pl.child(n)?.child("style:header-footer-properties")?;
        let fixed = hf.attr("svg:height").and_then(len);
        let h = fixed.or_else(|| hf.attr("fo:min-height").and_then(len)).unwrap_or(0.0);
        let s = hf.attr(spacing).and_then(len).unwrap_or(0.0);
        Some(HfRoom { height: h, fixed: fixed.is_some(), spacing: s })
    };
    out.header_room = room("style:header-style", "fo:margin-bottom");
    out.footer_room = room("style:footer-style", "fo:margin-top");
    out
}

/// `style:columns` to columns.
pub fn columns(c: &Element) -> Columns {
    let count = c.attr("fo:column-count").and_then(|v| v.parse::<u8>().ok()).unwrap_or(1).max(1);
    let gap = c.attr("fo:column-gap").and_then(len).unwrap_or_else(|| {
        // Gaps given per column (the first column's end space and the next one's start).
        let cols: Vec<&Element> = c.children_named("style:column").collect();
        match (cols.first(), cols.get(1)) {
            (Some(a), Some(b)) => a.attr("fo:end-indent").and_then(len).unwrap_or(0.0) + b.attr("fo:start-indent").and_then(len).unwrap_or(0.0),
            _ => 0.0,
        }
    });
    let separator = c.child("style:column-sep").is_some_and(|s| s.attr("style:style") != Some("none"));
    Columns { count, gap, separator }
}
