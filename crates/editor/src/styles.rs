//! Named styles with inheritance (openspec/changes/office-documents, design 1): paragraph,
//! character, table and list styles, each with only the properties it sets, based on another.
//! The Editor keeps every paragraph's and character's effective values resolved (drawing never
//! looks styles up); a writer finds the direct formatting by comparing the effective values with
//! what the style alone gives, so it writes the style plus only what differs and never flattens
//! the document.
//!
//! The six roles of the Style menu are standard styles with names (Body Text, Title, Heading 1–3,
//! Quote), defined by `Role::apply`, so their look has one source.

// The readers and writers (tasks 3–6) use all of it.
#![allow(dead_code)]

use std::rc::Rc;

use crate::preserve::Residue;
use crate::rich::{Align, CharStyle, ParaStyle, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleKind {
    Paragraph,
    Character,
    Table,
    List,
}

/// Character properties a style sets (`None` = inherited).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharProps {
    pub family: Option<String>,
    pub size: Option<f32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub color: Option<[u8; 4]>,
    pub highlight: Option<Option<[u8; 4]>>,
    pub script: Option<i8>,
    pub caps: Option<bool>,
    pub small_caps: Option<bool>,
    pub spacing: Option<f32>,
    pub hidden: Option<bool>,
    pub lang: Option<Option<Rc<str>>>,
    pub scripts: Option<Option<Rc<crate::rich::ScriptFonts>>>,
}

/// Paragraph properties a style sets (`None` = inherited).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParaProps {
    pub align: Option<Align>,
    pub first_indent: Option<f32>,
    pub left_indent: Option<f32>,
    pub right_indent: Option<f32>,
    pub line_spacing: Option<f32>,
    pub space_before: Option<f32>,
    pub space_after: Option<f32>,
    pub tabs: Option<Vec<f32>>,
    /// The stops' kinds and leaders (with `tabs`).
    pub tab_looks: Option<Rc<Vec<crate::rich::TabLook>>>,
    pub page_break_before: Option<bool>,
    pub line_rule: Option<crate::rich::LineRule>,
    pub keep_next: Option<bool>,
    pub keep_lines: Option<bool>,
    pub widows: Option<u8>,
    pub orphans: Option<u8>,
    pub contextual: Option<bool>,
    pub borders: Option<Option<Rc<crate::rich::ParaBorders>>>,
    pub shading: Option<Option<[u8; 4]>>,
}

/// Lengths closer than this (points) are the same: twips and EMU round differently.
const EPS: f32 = 0.026;

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

impl CharProps {
    pub fn apply(&self, cs: &mut CharStyle) {
        if let Some(v) = &self.family {
            cs.family = v.clone();
        }
        if let Some(v) = self.size {
            cs.size = v;
        }
        if let Some(v) = self.bold {
            cs.bold = v;
        }
        if let Some(v) = self.italic {
            cs.italic = v;
        }
        if let Some(v) = self.underline {
            cs.underline = v;
        }
        if let Some(v) = self.strike {
            cs.strike = v;
        }
        if let Some(v) = self.color {
            cs.color = v;
        }
        if let Some(v) = self.highlight {
            cs.highlight = v;
        }
        if let Some(v) = self.script {
            cs.script = v;
        }
        if let Some(v) = self.caps {
            cs.caps = v;
        }
        if let Some(v) = self.small_caps {
            cs.small_caps = v;
        }
        if let Some(v) = self.spacing {
            cs.spacing = v;
        }
        if let Some(v) = self.hidden {
            cs.hidden = v;
        }
        if let Some(v) = &self.lang {
            cs.lang = v.clone();
        }
        if let Some(v) = &self.scripts {
            cs.scripts = v.clone();
        }
    }

    /// What `cs` has that `base` does not: the direct formatting over a style.
    pub fn diff(cs: &CharStyle, base: &CharStyle) -> CharProps {
        CharProps {
            family: (cs.family != base.family).then(|| cs.family.clone()),
            size: (!same(cs.size, base.size)).then_some(cs.size),
            bold: (cs.bold != base.bold).then_some(cs.bold),
            italic: (cs.italic != base.italic).then_some(cs.italic),
            underline: (cs.underline != base.underline).then_some(cs.underline),
            strike: (cs.strike != base.strike).then_some(cs.strike),
            color: (cs.color != base.color).then_some(cs.color),
            highlight: (cs.highlight != base.highlight).then_some(cs.highlight),
            script: (cs.script != base.script).then_some(cs.script),
            caps: (cs.caps != base.caps).then_some(cs.caps),
            small_caps: (cs.small_caps != base.small_caps).then_some(cs.small_caps),
            spacing: (!same(cs.spacing, base.spacing)).then_some(cs.spacing),
            hidden: (cs.hidden != base.hidden).then_some(cs.hidden),
            lang: (cs.lang != base.lang).then(|| cs.lang.clone()),
            scripts: (cs.scripts != base.scripts).then(|| cs.scripts.clone()),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == CharProps::default()
    }
}

impl ParaProps {
    pub fn apply(&self, ps: &mut ParaStyle) {
        if let Some(v) = self.align {
            ps.align = v;
        }
        if let Some(v) = self.first_indent {
            ps.first_indent = v;
        }
        if let Some(v) = self.left_indent {
            ps.left_indent = v;
        }
        if let Some(v) = self.right_indent {
            ps.right_indent = v;
        }
        if let Some(v) = self.line_spacing {
            ps.line_spacing = v;
        }
        if let Some(v) = self.space_before {
            ps.space_before = v;
        }
        if let Some(v) = self.space_after {
            ps.space_after = v;
        }
        if let Some(v) = &self.tabs {
            ps.tabs = v.clone();
            ps.tab_looks = self.tab_looks.clone();
        }
        if let Some(v) = self.page_break_before {
            ps.page_break_before = v;
        }
        if let Some(v) = self.line_rule {
            ps.line_rule = v;
        }
        if let Some(v) = self.keep_next {
            ps.keep_next = v;
        }
        if let Some(v) = self.keep_lines {
            ps.keep_lines = v;
        }
        if let Some(v) = self.widows {
            ps.widows = v;
        }
        if let Some(v) = self.orphans {
            ps.orphans = v;
        }
        if let Some(v) = self.contextual {
            ps.contextual = v;
        }
        if let Some(v) = &self.borders {
            ps.borders = v.clone();
        }
        if let Some(v) = self.shading {
            ps.shading = v;
        }
    }

    pub fn diff(ps: &ParaStyle, base: &ParaStyle) -> ParaProps {
        let tabs_same = ps.tabs.len() == base.tabs.len() && ps.tabs.iter().zip(&base.tabs).all(|(a, b)| same(*a, *b));
        ParaProps {
            align: (ps.align != base.align).then_some(ps.align),
            first_indent: (!same(ps.first_indent, base.first_indent)).then_some(ps.first_indent),
            left_indent: (!same(ps.left_indent, base.left_indent)).then_some(ps.left_indent),
            right_indent: (!same(ps.right_indent, base.right_indent)).then_some(ps.right_indent),
            line_spacing: ((ps.line_spacing - base.line_spacing).abs() > 1e-4).then_some(ps.line_spacing),
            space_before: (!same(ps.space_before, base.space_before)).then_some(ps.space_before),
            space_after: (!same(ps.space_after, base.space_after)).then_some(ps.space_after),
            tabs: (!tabs_same).then(|| ps.tabs.clone()),
            tab_looks: if tabs_same { None } else { ps.tab_looks.clone() },
            page_break_before: (ps.page_break_before != base.page_break_before).then_some(ps.page_break_before),
            line_rule: (ps.line_rule != base.line_rule).then_some(ps.line_rule),
            keep_next: (ps.keep_next != base.keep_next).then_some(ps.keep_next),
            keep_lines: (ps.keep_lines != base.keep_lines).then_some(ps.keep_lines),
            widows: (ps.widows != base.widows).then_some(ps.widows),
            orphans: (ps.orphans != base.orphans).then_some(ps.orphans),
            contextual: (ps.contextual != base.contextual).then_some(ps.contextual),
            borders: (ps.borders != base.borders).then(|| ps.borders.clone()),
            shading: (ps.shading != base.shading).then_some(ps.shading),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == ParaProps::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StyleDef {
    /// Stable id (DOCX `w:styleId`, ODF `style:name`).
    pub id: String,
    /// The name people see.
    pub name: String,
    pub kind: StyleKind,
    pub based_on: Option<String>,
    /// The style of the paragraph Enter makes after this one.
    pub next: Option<String>,
    /// The Style menu's role this style is, if any.
    pub role: Option<Role>,
    /// Heading level (1–9) for the outline and the table of contents.
    pub outline: Option<u8>,
    pub chars: CharProps,
    pub para: ParaProps,
    /// Properties the Editor does not model, written back as they came.
    pub residue: Option<Rc<Residue>>,
}

impl StyleDef {
    pub fn new(id: &str, name: &str, kind: StyleKind) -> StyleDef {
        StyleDef { id: id.into(), name: name.into(), kind, based_on: None, next: None, role: None, outline: None, chars: CharProps::default(), para: ParaProps::default(), residue: None }
    }
}

/// The document's styles and the defaults every style starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleSheet {
    pub styles: Vec<StyleDef>,
    pub default_chars: CharProps,
    pub default_para: ParaProps,
    /// Defaults the Editor does not draw but carries between formats.
    pub defaults: Defaults,
}

/// Document-wide text defaults the Editor does not model, read from the file's default style (ODF `style:default-style`,
/// Word `w:docDefaults`), written into the other format's (task 7.2).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Defaults {
    /// Pair kerning: ODF `style:letter-kerning`, Word `w:kern`.
    pub kerning: Option<bool>,
}

/// The base paragraph style every standard style is based on (Word's "Normal").
pub const NORMAL: &str = "Normal";

impl Role {
    /// The standard style of a role (Word's built-in ids; the ODT side maps them to its names).
    pub fn style_id(self) -> &'static str {
        match self {
            Role::Body => "BodyText",
            Role::Title => "Title",
            Role::Chapter => "Heading1",
            Role::Section => "Heading2",
            Role::Subsection => "Heading3",
            Role::Quote => "Quote",
            Role::Toc => "TOC1",
        }
    }

    fn style_name(self) -> &'static str {
        match self {
            Role::Body => "Body Text",
            Role::Title => "Title",
            Role::Chapter => "Heading 1",
            Role::Section => "Heading 2",
            Role::Subsection => "Heading 3",
            Role::Quote => "Quote",
            Role::Toc => "TOC 1",
        }
    }
}

impl ParaStyle {
    /// The id of the paragraph's named style: its own, or its role's standard one.
    pub fn style_id(&self) -> &str {
        self.style.as_deref().unwrap_or(self.role.style_id())
    }
}

impl Default for StyleSheet {
    fn default() -> Self {
        Self::standard()
    }
}

impl StyleSheet {
    /// Normal plus the standard style of every role, each one what `Role::apply` does to the
    /// Editor's defaults.
    pub fn standard() -> StyleSheet {
        let mut styles = vec![StyleDef::new(NORMAL, "Normal", StyleKind::Paragraph)];
        for role in [Role::Body, Role::Title, Role::Chapter, Role::Section, Role::Subsection, Role::Quote, Role::Toc] {
            let (mut cs, mut ps) = (CharStyle::default(), ParaStyle::default());
            role.apply(&mut cs, &mut ps);
            let mut d = StyleDef::new(role.style_id(), role.style_name(), StyleKind::Paragraph);
            d.based_on = Some(NORMAL.into());
            d.role = Some(role);
            d.outline = role.outline().map(|l| l as u8 + 1);
            d.chars = CharProps::diff(&cs, &CharStyle::default());
            d.para = ParaProps::diff(&ps, &ParaStyle { role, ..ParaStyle::default() });
            if role.outline().is_some() || role == Role::Title {
                d.next = Some(Role::Body.style_id().into());
            }
            styles.push(d);
        }
        StyleSheet { styles, default_chars: CharProps::default(), default_para: ParaProps::default(), defaults: Defaults::default() }
    }

    pub fn get(&self, id: &str) -> Option<&StyleDef> {
        self.styles.iter().find(|s| s.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut StyleDef> {
        self.styles.iter_mut().find(|s| s.id == id)
    }

    /// Adds a style, or replaces the one with the same id.
    pub fn put(&mut self, s: StyleDef) {
        match self.styles.iter_mut().find(|x| x.id == s.id) {
            Some(x) => *x = s,
            None => self.styles.push(s),
        }
    }

    /// The style and its ancestors, the most distant first. Stops at a loop or a missing parent.
    pub fn chain(&self, id: &str) -> Vec<&StyleDef> {
        let mut out: Vec<&StyleDef> = Vec::new();
        let mut cur = self.get(id);
        while let Some(s) = cur {
            if out.iter().any(|x| x.id == s.id) || out.len() > 64 {
                break;
            }
            out.push(s);
            cur = s.based_on.as_deref().and_then(|b| self.get(b));
        }
        out.reverse();
        out
    }

    /// The effective character and paragraph values a paragraph style (and, for characters, a
    /// character style over it) give, from the Editor's defaults through the sheet's defaults.
    pub fn resolve(&self, para_style: Option<&str>, char_style: Option<&str>) -> (CharStyle, ParaStyle) {
        let mut cs = CharStyle::default();
        let mut ps = ParaStyle::default();
        self.default_chars.apply(&mut cs);
        self.default_para.apply(&mut ps);
        if let Some(id) = para_style {
            for s in self.chain(id) {
                s.chars.apply(&mut cs);
                s.para.apply(&mut ps);
                if let Some(r) = s.role {
                    ps.role = r;
                }
            }
            if self.get(id).is_some() {
                ps.style = Some(Rc::from(id));
            }
        }
        if let Some(id) = char_style {
            for s in self.chain(id) {
                s.chars.apply(&mut cs);
            }
            cs.style = Some(Rc::from(id));
        }
        (cs, ps)
    }

    /// The direct paragraph formatting of `ps`: what differs from its named style.
    pub fn direct_para(&self, ps: &ParaStyle) -> ParaProps {
        let (_, base) = self.resolve(Some(ps.style_id()), None);
        ParaProps::diff(ps, &base)
    }

    /// The direct character formatting of `cs` in a paragraph of style `para_style`.
    pub fn direct_chars(&self, cs: &CharStyle, para_style: &str) -> CharProps {
        let (base, _) = self.resolve(Some(para_style), cs.style.as_deref());
        CharProps::diff(cs, &base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_style_chain() {
        let mut sheet = StyleSheet::standard();
        sheet.default_chars.family = Some("Liberation Serif".into());
        let mut a = StyleDef::new("Base", "Base", StyleKind::Paragraph);
        a.chars.size = Some(11.0);
        a.para.space_after = Some(6.0);
        let mut b = StyleDef::new("Middle", "Middle", StyleKind::Paragraph);
        b.based_on = Some("Base".into());
        b.chars.bold = Some(true);
        b.para.align = Some(Align::Center);
        let mut c = StyleDef::new("Leaf", "Leaf", StyleKind::Paragraph);
        c.based_on = Some("Middle".into());
        c.chars.size = Some(16.0);
        c.chars.color = Some([200, 0, 0, 255]);
        sheet.put(a);
        sheet.put(b);
        sheet.put(c);
        assert_eq!(sheet.chain("Leaf").iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["Base", "Middle", "Leaf"]);
        let (cs, ps) = sheet.resolve(Some("Leaf"), None);
        assert_eq!(cs.family, "Liberation Serif");
        assert_eq!(cs.size, 16.0);
        assert!(cs.bold);
        assert_eq!(cs.color, [200, 0, 0, 255]);
        assert_eq!(ps.align, Align::Center);
        assert_eq!(ps.space_after, 6.0);
        assert_eq!(ps.style.as_deref(), Some("Leaf"));
        // A character style over it.
        let mut e = StyleDef::new("Emphasis", "Emphasis", StyleKind::Character);
        e.chars.italic = Some(true);
        sheet.put(e);
        let (cs, _) = sheet.resolve(Some("Leaf"), Some("Emphasis"));
        assert!(cs.italic && cs.bold && cs.size == 16.0);
    }

    #[test]
    fn loops_do_not_hang() {
        let mut sheet = StyleSheet::standard();
        let mut a = StyleDef::new("A", "A", StyleKind::Paragraph);
        a.based_on = Some("B".into());
        let mut b = StyleDef::new("B", "B", StyleKind::Paragraph);
        b.based_on = Some("A".into());
        sheet.put(a);
        sheet.put(b);
        assert_eq!(sheet.chain("A").len(), 2);
    }

    #[test]
    fn standard_styles_are_the_roles() {
        let sheet = StyleSheet::standard();
        for role in Role::MENU {
            let (mut cs, mut ps) = (CharStyle::default(), ParaStyle::default());
            role.apply(&mut cs, &mut ps);
            let (rc, rp) = sheet.resolve(Some(role.style_id()), None);
            assert_eq!((rc.size, rc.bold, rc.italic), (cs.size, cs.bold, cs.italic), "{role:?}");
            assert_eq!((rp.align, rp.space_before, rp.space_after, rp.left_indent, rp.role), (ps.align, ps.space_before, ps.space_after, ps.left_indent, ps.role), "{role:?}");
        }
        assert_eq!(sheet.get("Heading2").unwrap().outline, Some(2));
        assert_eq!(sheet.get("Heading1").unwrap().next.as_deref(), Some("BodyText"));
    }

    #[test]
    fn direct_formatting_is_what_differs() {
        let sheet = StyleSheet::standard();
        let (mut cs, mut ps) = sheet.resolve(Some("Heading1"), None);
        assert!(sheet.direct_para(&ps).is_empty());
        assert!(sheet.direct_chars(&cs, "Heading1").is_empty());
        ps.align = Align::Right;
        cs.italic = true;
        cs.size += 0.01; // rounding noise is not formatting
        let dp = sheet.direct_para(&ps);
        assert_eq!(dp, ParaProps { align: Some(Align::Right), ..ParaProps::default() });
        let dc = sheet.direct_chars(&cs, "Heading1");
        assert_eq!(dc, CharProps { italic: Some(true), ..CharProps::default() });
        // A paragraph without its own style uses its role's.
        let body = ParaStyle::default();
        assert_eq!(body.style_id(), "BodyText");
    }
}
