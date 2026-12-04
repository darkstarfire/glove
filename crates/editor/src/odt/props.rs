//! ODF formatting properties to the Editor's: `style:text-properties` to `CharProps`,
//! `style:paragraph-properties` to `ParaProps`, lengths, colours and borders. Attributes the
//! Editor does not model go to a `Residue`, to be written back.

use std::collections::HashMap;
use std::rc::Rc;

use crate::office::dom::Element;
use crate::office::units::pt_from_odf;
use crate::preserve::{Format, Residue};
use crate::rich::{Align, Border, BorderStyle, LineRule, ParaBorders, ScriptFonts};
use crate::styles::{CharProps, ParaProps};

/// `#rrggbb` to RGBA; `transparent` and anything else to `None`.
pub fn color(v: &str) -> Option<[u8; 4]> {
    let h = v.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8, 255])
}

/// A length to points (also a bare 0).
pub fn len(v: &str) -> Option<f32> {
    let v = v.trim();
    if v == "0" {
        return Some(0.0);
    }
    pt_from_odf(v)
}

/// A percentage ("120%") as a fraction.
pub fn percent(v: &str) -> Option<f32> {
    v.trim().strip_suffix('%')?.trim().parse::<f32>().ok().map(|p| p / 100.0)
}

/// `fo:border` ("0.06pt solid #000000") to a border; `none` and `hidden` to a border of style
/// none.
pub fn border(v: &str) -> Option<Border> {
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    if v == "none" || v == "hidden" {
        return Some(Border::NONE);
    }
    let mut b = Border::thin();
    for t in v.split_whitespace() {
        if let Some(w) = len(t) {
            b.width = w;
        } else if let Some(c) = color(t) {
            b.color = c;
        } else {
            b.style = match t {
                "none" | "hidden" => BorderStyle::None,
                "double" | "double-thin" => BorderStyle::Double,
                "dashed" | "dash-dot" | "dash-dot-dot" | "long-dash" => BorderStyle::Dashed,
                "dotted" | "fine-dashed" => BorderStyle::Dotted,
                _ => BorderStyle::Single,
            };
        }
    }
    Some(b)
}

/// The four sides of a border set (`fo:border`, then `fo:border-top`…), top, right, bottom,
/// left.
pub fn borders(el: &Element) -> [Option<Border>; 4] {
    let all = el.attr("fo:border").and_then(border);
    let side = |n: &str| el.attr(n).and_then(border).or(all);
    [side("fo:border-top"), side("fo:border-right"), side("fo:border-bottom"), side("fo:border-left")]
}

/// The four paddings (top, right, bottom, left), points; `None` where not given.
pub fn paddings(el: &Element) -> [Option<f32>; 4] {
    let all = el.attr("fo:padding").and_then(len);
    let side = |n: &str| el.attr(n).and_then(len).or(all);
    [side("fo:padding-top"), side("fo:padding-right"), side("fo:padding-bottom"), side("fo:padding-left")]
}

/// The attributes of `style:text-properties` the Editor reads (the rest go to the residue).
pub const TEXT_KNOWN: &[&str] = &[
    "fo:font-size",
    "style:font-name",
    "fo:font-family",
    "fo:font-weight",
    "fo:font-style",
    "style:text-underline-style",
    "style:text-underline-width",
    "style:text-underline-color",
    "style:text-line-through-style",
    "style:text-line-through-type",
    "fo:color",
    "fo:background-color",
    "style:text-position",
    "fo:font-variant",
    "fo:text-transform",
    "fo:letter-spacing",
    "text:display",
    "fo:language",
    "fo:country",
    "style:font-name-asian",
    "style:font-name-complex",
    "style:language-asian",
    "style:country-asian",
    "style:language-complex",
    "style:country-complex",
];

/// `style:text-properties` to character properties. `parent_size` is the size a percentage
/// counts from; `fonts` maps `style:font-face` names to family names.
pub fn text_props(el: &Element, parent_size: f32, fonts: &HashMap<String, String>) -> (CharProps, Option<Rc<Residue>>) {
    let mut c = CharProps::default();
    let a = |n: &str| el.attr(n);
    if let Some(v) = a("fo:font-size") {
        c.size = len(v).or_else(|| percent(v).map(|p| parent_size * p));
    }
    if let Some(v) = a("style:font-name") {
        c.family = Some(fonts.get(v).cloned().unwrap_or_else(|| v.to_string()));
    } else if let Some(v) = a("fo:font-family") {
        c.family = Some(v.trim_matches(|ch| ch == '\'' || ch == '"').to_string());
    }
    if let Some(v) = a("fo:font-weight") {
        c.bold = Some(v == "bold" || v.parse::<u32>().is_ok_and(|w| w >= 600));
    }
    if let Some(v) = a("fo:font-style") {
        c.italic = Some(v == "italic" || v == "oblique");
    }
    if let Some(v) = a("style:text-underline-style") {
        c.underline = Some(v != "none");
    }
    if let Some(v) = a("style:text-line-through-style") {
        c.strike = Some(v != "none");
    }
    if let Some(v) = a("fo:color").and_then(color) {
        c.color = Some(v);
    }
    if let Some(v) = a("fo:background-color") {
        c.highlight = Some(color(v));
    }
    if let Some(v) = a("style:text-position") {
        let first = v.split_whitespace().next().unwrap_or("0%");
        c.script = Some(match first {
            "super" => 1,
            "sub" => -1,
            p => match percent(p) {
                Some(f) if f > 0.0 => 1,
                Some(f) if f < 0.0 => -1,
                _ => 0,
            },
        });
    }
    if let Some(v) = a("fo:font-variant") {
        c.small_caps = Some(v == "small-caps");
    }
    if let Some(v) = a("fo:text-transform") {
        c.caps = Some(v == "uppercase");
    }
    if let Some(v) = a("fo:letter-spacing") {
        c.spacing = Some(if v == "normal" { 0.0 } else { len(v).unwrap_or(0.0) });
    }
    if let Some(v) = a("text:display") {
        c.hidden = Some(v == "none");
    }
    if let Some(l) = a("fo:language") {
        c.lang = Some(match (l, a("fo:country")) {
            ("none" | "zxx", _) => None,
            (l, Some(cn)) if cn != "none" => Some(Rc::from(format!("{l}-{cn}"))),
            (l, _) => Some(Rc::from(l)),
        });
    }
    let lang = |l: Option<&str>, cn: Option<&str>| match (l, cn) {
        (Some(l), Some(c)) if c != "none" => Some(format!("{l}-{c}")),
        (Some(l), _) => Some(l.to_string()),
        _ => None,
    };
    let sf = ScriptFonts {
        east_asian: a("style:font-name-asian").map(|v| fonts.get(v).cloned().unwrap_or_else(|| v.to_string())),
        complex: a("style:font-name-complex").map(|v| fonts.get(v).cloned().unwrap_or_else(|| v.to_string())),
        lang_east_asian: lang(a("style:language-asian"), a("style:country-asian")),
        lang_complex: lang(a("style:language-complex"), a("style:country-complex")),
    };
    if sf != ScriptFonts::default() {
        c.scripts = Some(Some(Rc::new(sf)));
    }
    (c, residue(el, TEXT_KNOWN))
}

pub const PARA_KNOWN: &[&str] = &[
    "fo:text-align",
    "fo:margin-left",
    "fo:margin-right",
    "fo:text-indent",
    "fo:margin-top",
    "fo:margin-bottom",
    "fo:margin",
    "fo:line-height",
    "style:line-height-at-least",
    "fo:break-before",
    "fo:keep-with-next",
    "fo:keep-together",
    "fo:widows",
    "fo:orphans",
    "style:contextual-spacing",
    "fo:border",
    "fo:border-top",
    "fo:border-right",
    "fo:border-bottom",
    "fo:border-left",
    "fo:padding",
    "fo:padding-top",
    "fo:padding-right",
    "fo:padding-bottom",
    "fo:padding-left",
    "fo:background-color",
];

/// `style:paragraph-properties` to paragraph properties. `parent` gives the inherited
/// left indent and the like for percentages (rare) and the line height base.
pub fn para_props(el: &Element) -> (ParaProps, Option<Rc<Residue>>) {
    let mut p = ParaProps::default();
    let a = |n: &str| el.attr(n);
    if let Some(v) = a("fo:text-align") {
        p.align = Some(match v {
            "center" => Align::Center,
            "end" | "right" => Align::Right,
            "justify" => Align::Justify,
            _ => Align::Left,
        });
    }
    let margin = a("fo:margin").and_then(len);
    if let Some(v) = a("fo:margin-left").and_then(len).or(margin) {
        p.left_indent = Some(v);
    }
    if let Some(v) = a("fo:margin-right").and_then(len).or(margin) {
        p.right_indent = Some(v);
    }
    if let Some(v) = a("fo:text-indent").and_then(len) {
        p.first_indent = Some(v);
    }
    if let Some(v) = a("fo:margin-top").and_then(len).or(margin) {
        p.space_before = Some(v);
    }
    if let Some(v) = a("fo:margin-bottom").and_then(len).or(margin) {
        p.space_after = Some(v);
    }
    if let Some(v) = a("fo:line-height") {
        if let Some(f) = percent(v) {
            p.line_spacing = Some(f);
            p.line_rule = Some(LineRule::Multiple);
        } else if v == "normal" {
            p.line_spacing = Some(1.0);
            p.line_rule = Some(LineRule::Multiple);
        } else if let Some(l) = len(v) {
            p.line_rule = Some(LineRule::Exact(l));
        }
    }
    if let Some(l) = a("style:line-height-at-least").and_then(len) {
        p.line_rule = Some(LineRule::AtLeast(l));
    }
    if let Some(v) = a("fo:break-before") {
        p.page_break_before = Some(v == "page");
    }
    if let Some(v) = a("fo:keep-with-next") {
        p.keep_next = Some(v == "always");
    }
    if let Some(v) = a("fo:keep-together") {
        p.keep_lines = Some(v == "always");
    }
    if let Some(v) = a("fo:widows").and_then(|v| v.parse().ok()) {
        p.widows = Some(v);
    }
    if let Some(v) = a("fo:orphans").and_then(|v| v.parse().ok()) {
        p.orphans = Some(v);
    }
    if let Some(v) = a("style:contextual-spacing") {
        p.contextual = Some(v == "true");
    }
    let sides = borders(el);
    if sides.iter().any(Option::is_some) {
        let pads = paddings(el);
        let sides = sides.map(|b| b.filter(Border::visible));
        p.borders = Some(if sides.iter().any(Option::is_some) {
            Some(Rc::new(ParaBorders { sides, padding: pads.map(|v| v.unwrap_or(0.0)), between: None }))
        } else {
            None
        });
    }
    if let Some(v) = a("fo:background-color") {
        p.shading = Some(color(v));
    }
    if let Some(stops) = el.child("style:tab-stops") {
        p.tabs = Some(stops.children_named("style:tab-stop").filter_map(|t| t.attr("style:position").and_then(len)).collect());
        let looks: Vec<crate::rich::TabLook> = stops
            .children_named("style:tab-stop")
            .filter_map(|t| {
                let pos = t.attr("style:position").and_then(len)?;
                let kind = match t.attr("style:type") {
                    Some("center") => crate::rich::TabKind::Center,
                    Some("right") => crate::rich::TabKind::Right,
                    Some("char") => crate::rich::TabKind::Decimal,
                    _ => crate::rich::TabKind::Left,
                };
                let leader = match t.attr("style:leader-text").and_then(|x| x.chars().next()) {
                    Some(c) if c != ' ' => Some(c),
                    _ => match t.attr("style:leader-style") {
                        Some("dotted") => Some('.'),
                        Some("dash" | "long-dash") => Some('-'),
                        Some("solid") => Some('_'),
                        _ => None,
                    },
                };
                Some(crate::rich::TabLook { pos, kind, leader })
            })
            .collect();
        if looks.iter().any(|t| t.kind != crate::rich::TabKind::Left || t.leader.is_some()) {
            p.tab_looks = Some(std::rc::Rc::new(looks));
        }
    }
    (p, residue(el, PARA_KNOWN))
}

/// The attributes of `el` not in `known`, as a residue.
/// One attribute alone, read as character properties.
pub fn text_attr(k: &str, v: &str) -> CharProps {
    let mut e = Element::new("style:text-properties");
    e.attrs.push((k.to_string(), v.to_string()));
    text_props(&e, 12.0, &HashMap::new()).0
}

/// One attribute alone, read as paragraph properties.
pub fn para_attr(k: &str, v: &str) -> ParaProps {
    let mut e = Element::new("style:paragraph-properties");
    e.attrs.push((k.to_string(), v.to_string()));
    para_props(&e).0
}

pub fn residue(el: &Element, known: &[&str]) -> Option<Rc<Residue>> {
    let attrs: Vec<(String, String)> = el.attrs.iter().filter(|(k, _)| !known.contains(&k.as_str())).cloned().collect();
    // The known ones as written.
    let orig: Vec<(String, String)> = el.attrs.iter().filter(|(k, _)| known.contains(&k.as_str())).cloned().collect();
    // Tab stops are read into the Editor's positions; the element is kept too, so their kinds
    // (centre, right, decimal, leaders) go back while the positions do not change.
    let elements: Vec<String> = el.elements().map(Element::to_xml).collect();
    (!attrs.is_empty() || !elements.is_empty() || !orig.is_empty()).then(|| Rc::new(Residue { format: Some(Format::Odt), elements, attrs, orig, para_chars: None, outline: None, in_list: None, style_attrs: Vec::new(), src: None }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::office::dom::parse;

    fn el(xml: &str) -> Element {
        let doc = format!(r#"<style:x xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:loext="urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0">{xml}</style:x>"#);
        parse(&doc).unwrap().root.elements().next().unwrap().clone()
    }

    #[test]
    fn text_properties() {
        let fonts = HashMap::from([("Liberation Serif".to_string(), "Liberation Serif".to_string())]);
        let (c, res) = text_props(&el(r##"<style:text-properties style:font-name="Liberation Serif" fo:font-size="150%" fo:font-weight="bold" fo:font-style="italic" style:text-underline-style="solid" fo:color="#ff0000" fo:background-color="#ffff00" style:text-position="super 58%" fo:font-variant="small-caps" fo:letter-spacing="0.05cm" fo:language="pt" fo:country="BR" loext:opacity="50%"/>"##), 12.0, &fonts);
        assert_eq!(c.family.as_deref(), Some("Liberation Serif"));
        assert_eq!(c.size, Some(18.0));
        assert_eq!((c.bold, c.italic, c.underline), (Some(true), Some(true), Some(true)));
        assert_eq!(c.color, Some([255, 0, 0, 255]));
        assert_eq!(c.highlight, Some(Some([255, 255, 0, 255])));
        assert_eq!(c.script, Some(1));
        assert_eq!(c.small_caps, Some(true));
        assert!((c.spacing.unwrap() - 1.4173).abs() < 0.001);
        assert_eq!(c.lang.unwrap().as_deref(), Some("pt-BR"));
        assert_eq!(res.unwrap().attrs, vec![("loext:opacity".to_string(), "50%".to_string())]);
    }

    #[test]
    fn paragraph_properties() {
        let (p, _) = para_props(&el(r##"<style:paragraph-properties fo:text-align="justify" fo:margin-left="1cm" fo:text-indent="-0.5cm" fo:margin-top="0.2cm" fo:line-height="150%" fo:keep-with-next="always" fo:border="0.5pt solid #0000ff" fo:padding="0.1cm"><style:tab-stops><style:tab-stop style:position="2cm"/></style:tab-stops></style:paragraph-properties>"##));
        assert_eq!(p.align, Some(Align::Justify));
        assert!((p.left_indent.unwrap() - 28.3465).abs() < 0.001);
        assert!((p.first_indent.unwrap() + 14.1732).abs() < 0.001);
        assert_eq!(p.line_spacing, Some(1.5));
        assert_eq!(p.keep_next, Some(true));
        let b = p.borders.unwrap().unwrap();
        assert_eq!(b.sides[0].unwrap().color, [0, 0, 255, 255]);
        assert!((b.padding[3] - 2.8346).abs() < 0.001);
        assert_eq!(p.tabs.unwrap().len(), 1);
        let (p, _) = para_props(&el(r#"<style:paragraph-properties fo:line-height="0.6cm"/>"#));
        assert!(matches!(p.line_rule, Some(LineRule::Exact(v)) if (v - 17.0079).abs() < 0.001));
    }
}
