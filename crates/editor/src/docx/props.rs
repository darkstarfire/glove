//! Run and paragraph properties of WordprocessingML (`w:rPr`, `w:pPr`) to the Editor's
//! character and paragraph properties. What the Editor does not model stays as raw XML in a
//! `Residue`, written back in the same element.

use std::rc::Rc;

use super::styles::Theme;
use crate::office::dom::Element;
use crate::preserve::{Format, Residue};
use crate::rich::{Align, Border, BorderStyle, LineRule, ParaBorders, ScriptFonts};
use crate::styles::{CharProps, ParaProps};

/// A length in twentieths of a point (or, in Strict files, a measure with its unit) to points.
pub fn twips(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Ok(n) = v.parse::<f64>() {
        return Some((n / 20.0) as f32);
    }
    measure(v)
}

/// A universal measure ("12pt", "1in", "2.5cm", "10mm", "1pc", "1pi").
pub fn measure(v: &str) -> Option<f32> {
    let v = v.trim();
    let split = v.find(|c: char| c.is_ascii_alphabetic())?;
    let (n, u) = v.split_at(split);
    let n: f32 = n.trim().parse().ok()?;
    Some(match u {
        "pt" => n,
        "in" => n * 72.0,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "pc" | "pi" => n * 12.0,
        _ => return None,
    })
}

/// Half-points to points (font sizes).
fn half_points(v: &str) -> Option<f32> {
    v.trim().parse::<f32>().ok().map(|h| h / 2.0).or_else(|| measure(v))
}

/// An on/off property: present without a value, or "1", "true", "on" means on.
pub fn on(el: &Element) -> bool {
    !matches!(el.attr("w:val"), Some("0" | "false" | "off" | "none"))
}

/// `RRGGBB` to RGBA; `auto` to `None`.
pub fn hex(v: &str) -> Option<[u8; 4]> {
    let v = v.trim();
    if v.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(v, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8, 255])
}

/// A colour element (`w:color`, a border's colour): its value, or its theme colour with tint
/// or shade.
pub fn color_of(el: &Element, theme: &Theme, attr: &str) -> Option<[u8; 4]> {
    if let Some(t) = el.attr("w:themeColor") {
        if let Some(mut c) = theme.color(t) {
            let tint = el.attr("w:themeTint").and_then(|v| u8::from_str_radix(v, 16).ok());
            let shade = el.attr("w:themeShade").and_then(|v| u8::from_str_radix(v, 16).ok());
            for ch in c.iter_mut().take(3) {
                let x = *ch as f32;
                let mut y = x;
                if let Some(t) = tint {
                    y = x * t as f32 / 255.0 + 255.0 * (1.0 - t as f32 / 255.0);
                }
                if let Some(s) = shade {
                    y = y * s as f32 / 255.0;
                }
                *ch = y.round().clamp(0.0, 255.0) as u8;
            }
            return Some(c);
        }
    }
    el.attr(attr).and_then(hex)
}

/// The highlight colours by name.
pub fn highlight(name: &str) -> Option<Option<[u8; 4]>> {
    let rgb = |r: u8, g: u8, b: u8| Some(Some([r, g, b, 255]));
    match name {
        "none" => Some(None),
        "yellow" => rgb(255, 255, 0),
        "green" => rgb(0, 255, 0),
        "cyan" => rgb(0, 255, 255),
        "magenta" => rgb(255, 0, 255),
        "blue" => rgb(0, 0, 255),
        "red" => rgb(255, 0, 0),
        "darkBlue" => rgb(0, 0, 128),
        "darkCyan" => rgb(0, 128, 128),
        "darkGreen" => rgb(0, 128, 0),
        "darkMagenta" => rgb(128, 0, 128),
        "darkRed" => rgb(128, 0, 0),
        "darkYellow" => rgb(128, 128, 0),
        "darkGray" => rgb(128, 128, 128),
        "lightGray" => rgb(192, 192, 192),
        "black" => rgb(0, 0, 0),
        "white" => rgb(255, 255, 255),
        _ => None,
    }
}

/// A border (`w:top`, `w:bottom`… of `w:pBdr`, `w:tcBorders`): width in eighths of a point.
pub fn border(el: &Element, theme: &Theme) -> Option<Border> {
    let val = el.attr("w:val")?;
    if matches!(val, "nil" | "none") {
        return Some(Border::NONE);
    }
    let width = el.attr("w:sz").and_then(|v| v.parse::<f32>().ok()).map(|e| e / 8.0).unwrap_or(0.5);
    let style = match val {
        "double" | "triple" | "thinThickSmallGap" | "thickThinSmallGap" | "thinThickMediumGap" | "thickThinMediumGap" | "thinThickLargeGap" | "thickThinLargeGap" => BorderStyle::Double,
        "dashed" | "dashSmallGap" | "dotDash" | "dotDotDash" | "dashDotStroked" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        _ => BorderStyle::Single,
    };
    Some(Border { width, color: color_of(el, theme, "w:color").unwrap_or([0, 0, 0, 255]), style })
}

/// The fill of `w:shd`, if it has one.
pub fn shading(el: &Element, theme: &Theme) -> Option<Option<[u8; 4]>> {
    if let Some(t) = el.attr("w:themeFill") {
        return Some(theme.color(t));
    }
    match el.attr("w:fill") {
        Some("auto") | None => match el.attr("w:val") {
            Some("clear" | "nil") => Some(None),
            _ => None,
        },
        Some(v) => Some(hex(v)),
    }
}

/// The children of `w:rPr` the Editor reads (the rest go to the residue).
pub const RUN_KNOWN: &[&str] = &[
    "w:rStyle", "w:rFonts", "w:b", "w:i", "w:u", "w:strike", "w:color", "w:highlight", "w:shd", "w:vertAlign", "w:caps", "w:smallCaps", "w:spacing", "w:vanish", "w:lang", "w:sz",
];

/// `w:rPr` to character properties (the character style apart).
pub fn run_props(el: &Element, theme: &Theme) -> (CharProps, Option<Rc<Residue>>) {
    let mut c = CharProps::default();
    let mut scripts = ScriptFonts::default();
    let mut any_script = false;
    for e in el.elements() {
        match e.name.as_str() {
            "w:rFonts" => {
                let font = |a: &str, t: &str| e.attr(t).and_then(|x| theme.font(x)).or_else(|| e.attr(a).map(str::to_string));
                if let Some(f) = font("w:ascii", "w:asciiTheme").or_else(|| font("w:hAnsi", "w:hAnsiTheme")) {
                    c.family = Some(f);
                }
                if let Some(f) = font("w:eastAsia", "w:eastAsiaTheme") {
                    scripts.east_asian = Some(f);
                    any_script = true;
                }
                if let Some(f) = font("w:cs", "w:cstheme") {
                    scripts.complex = Some(f);
                    any_script = true;
                }
            }
            "w:b" => c.bold = Some(on(e)),
            "w:i" => c.italic = Some(on(e)),
            "w:u" => c.underline = Some(!matches!(e.attr("w:val"), Some("none") | None) || e.attr("w:val").is_none()),
            "w:strike" => c.strike = Some(on(e)),
            "w:color" => {
                if let Some(v) = color_of(e, theme, "w:val") {
                    c.color = Some(v);
                } else if e.attr("w:val") == Some("auto") {
                    c.color = Some([0, 0, 0, 255]);
                }
            }
            "w:highlight" => c.highlight = e.attr("w:val").and_then(highlight),
            // Character shading (LibreOffice writes its highlighting so): drawn the same.
            "w:shd" if c.highlight.is_none() => c.highlight = shading(e, theme),
            "w:vertAlign" => {
                c.script = Some(match e.attr("w:val") {
                    Some("superscript") => 1,
                    Some("subscript") => -1,
                    _ => 0,
                })
            }
            "w:caps" => c.caps = Some(on(e)),
            "w:smallCaps" => c.small_caps = Some(on(e)),
            "w:spacing" => c.spacing = e.attr("w:val").and_then(twips),
            "w:vanish" => c.hidden = Some(on(e)),
            "w:lang" => {
                if let Some(l) = e.attr("w:val") {
                    c.lang = Some(Some(Rc::from(l)));
                }
                if let Some(l) = e.attr("w:eastAsia") {
                    scripts.lang_east_asian = Some(l.to_string());
                    any_script = true;
                }
                if let Some(l) = e.attr("w:bidi") {
                    scripts.lang_complex = Some(l.to_string());
                    any_script = true;
                }
            }
            "w:sz" => c.size = e.attr("w:val").and_then(half_points),
            _ => {}
        }
    }
    if any_script {
        c.scripts = Some(Some(Rc::new(scripts)));
    }
    (c, props_residue(el, RUN_KNOWN, &["w:rStyle"]))
}

/// The children of `w:pPr` the Editor reads.
pub const PARA_KNOWN: &[&str] = &[
    "w:pStyle", "w:jc", "w:ind", "w:spacing", "w:tabs", "w:pageBreakBefore", "w:keepNext", "w:keepLines", "w:widowControl", "w:contextualSpacing", "w:pBdr", "w:shd", "w:numPr", "w:outlineLvl", "w:sectPr",
];

/// What a `w:pPr` says besides the paragraph properties: its numbering and outline level.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParaExtra {
    /// `w:numPr`: the numbering instance (0 = none) and the level.
    pub num: Option<(u32, Option<u8>)>,
    pub outline: Option<u8>,
}

/// `w:pPr` to paragraph properties (the paragraph style apart).
pub fn para_props(el: &Element, theme: &Theme) -> (ParaProps, ParaExtra, Option<Rc<Residue>>) {
    let mut p = ParaProps::default();
    let mut x = ParaExtra::default();
    for e in el.elements() {
        match e.name.as_str() {
            "w:jc" => {
                p.align = e.attr("w:val").map(|v| match v {
                    "center" => Align::Center,
                    "right" | "end" => Align::Right,
                    "both" | "distribute" | "lowKashida" | "mediumKashida" | "highKashida" | "thaiDistribute" => Align::Justify,
                    _ => Align::Left,
                })
            }
            "w:ind" => {
                if let Some(v) = e.attr("w:left").or_else(|| e.attr("w:start")).and_then(twips) {
                    p.left_indent = Some(v);
                }
                if let Some(v) = e.attr("w:right").or_else(|| e.attr("w:end")).and_then(twips) {
                    p.right_indent = Some(v);
                }
                if let Some(v) = e.attr("w:hanging").and_then(twips) {
                    p.first_indent = Some(-v);
                } else if let Some(v) = e.attr("w:firstLine").and_then(twips) {
                    p.first_indent = Some(v);
                }
            }
            "w:spacing" => {
                if e.attr("w:beforeAutospacing").is_some_and(|v| v == "1" || v == "true") {
                    p.space_before = Some(14.0);
                } else if let Some(v) = e.attr("w:before").and_then(twips) {
                    p.space_before = Some(v);
                }
                if e.attr("w:afterAutospacing").is_some_and(|v| v == "1" || v == "true") {
                    p.space_after = Some(14.0);
                } else if let Some(v) = e.attr("w:after").and_then(twips) {
                    p.space_after = Some(v);
                }
                if let Some(line) = e.attr("w:line").and_then(|v| v.trim().parse::<f32>().ok()) {
                    match e.attr("w:lineRule") {
                        Some("exact") => {
                            p.line_rule = Some(LineRule::Exact(line / 20.0));
                            p.line_spacing = Some(1.0);
                        }
                        Some("atLeast") => {
                            p.line_rule = Some(LineRule::AtLeast(line / 20.0));
                            p.line_spacing = Some(1.0);
                        }
                        _ => {
                            p.line_rule = Some(LineRule::Multiple);
                            p.line_spacing = Some(line / 240.0);
                        }
                    }
                }
            }
            "w:tabs" => {
                let mut v: Vec<f32> = e.children_named("w:tab").filter(|t| t.attr("w:val") != Some("clear")).filter_map(|t| t.attr("w:pos").and_then(twips)).collect();
                v.sort_by(f32::total_cmp);
                p.tabs = Some(v);
                let looks: Vec<crate::rich::TabLook> = e
                    .children_named("w:tab")
                    .filter(|t| t.attr("w:val") != Some("clear"))
                    .filter_map(|t| {
                        let pos = t.attr("w:pos").and_then(twips)?;
                        let kind = match t.attr("w:val") {
                            Some("center") => crate::rich::TabKind::Center,
                            Some("right" | "end") => crate::rich::TabKind::Right,
                            Some("decimal") => crate::rich::TabKind::Decimal,
                            _ => crate::rich::TabKind::Left,
                        };
                        let leader = match t.attr("w:leader") {
                            Some("dot") => Some('.'),
                            Some("hyphen") => Some('-'),
                            Some("underscore" | "heavy") => Some('_'),
                            Some("middleDot") => Some('·'),
                            _ => None,
                        };
                        Some(crate::rich::TabLook { pos, kind, leader })
                    })
                    .collect();
                if looks.iter().any(|t| t.kind != crate::rich::TabKind::Left || t.leader.is_some()) {
                    p.tab_looks = Some(std::rc::Rc::new(looks));
                }
            }
            "w:pageBreakBefore" => p.page_break_before = Some(on(e)),
            "w:keepNext" => p.keep_next = Some(on(e)),
            "w:keepLines" => p.keep_lines = Some(on(e)),
            "w:widowControl" => {
                let n = if on(e) { 2 } else { 0 };
                p.widows = Some(n);
                p.orphans = Some(n);
            }
            "w:contextualSpacing" => p.contextual = Some(on(e)),
            "w:pBdr" => {
                let side = |n: &str| e.child(n).and_then(|b| border(b, theme));
                let pad = |n: &str| e.child(n).and_then(|b| b.attr("w:space")).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let sides = [side("w:top"), side("w:right").or_else(|| side("w:end")), side("w:bottom"), side("w:left").or_else(|| side("w:start"))];
                let between = side("w:between");
                let none = sides.iter().all(|s| s.is_none_or(|b| b.style == BorderStyle::None)) && between.is_none();
                p.borders = Some((!none).then(|| Rc::new(ParaBorders { sides, padding: [pad("w:top"), pad("w:right"), pad("w:bottom"), pad("w:left")], between })));
            }
            "w:shd" => {
                if let Some(s) = shading(e, theme) {
                    p.shading = Some(s);
                }
            }
            "w:numPr" => {
                let id = e.child("w:numId").and_then(|n| n.attr("w:val")).and_then(|v| v.parse::<u32>().ok());
                let lvl = e.child("w:ilvl").and_then(|n| n.attr("w:val")).and_then(|v| v.parse::<u8>().ok()).map(|l| l.min(8));
                if id.is_some() || lvl.is_some() {
                    x.num = Some((id.unwrap_or(u32::MAX), lvl));
                }
            }
            "w:outlineLvl" => x.outline = e.attr("w:val").and_then(|v| v.parse::<u8>().ok()).filter(|l| *l < 9),
            _ => {}
        }
    }
    (p, x, props_residue(el, PARA_KNOWN, &["w:pStyle", "w:numPr", "w:sectPr", "w:outlineLvl"]))
}

/// The unknown children of `w:rPr` or `w:pPr`, raw, and the known ones as the file wrote them
/// (`orig`: name and markup), which go back in place of the Editor's spelling while they
/// still say the same thing. `apart`: known children written from elsewhere.
pub fn props_residue(el: &Element, known: &[&str], apart: &[&str]) -> Option<Rc<Residue>> {
    let elements: Vec<String> = el.elements().filter(|e| !known.contains(&e.name.as_str())).map(Element::to_xml).collect();
    let orig: Vec<(String, String)> = el.elements().filter(|e| known.contains(&e.name.as_str()) && !apart.contains(&e.name.as_str())).map(|e| (e.name.clone(), e.to_xml())).collect();
    (!elements.is_empty() || !orig.is_empty()).then(|| Rc::new(Residue { format: Some(Format::Docx), elements, orig, ..Residue::default() }))
}

/// The unknown children of a properties element, raw.
pub fn residue(el: &Element, known: &[&str]) -> Option<Rc<Residue>> {
    let elements: Vec<String> = el.elements().filter(|e| !known.contains(&e.name.as_str())).map(Element::to_xml).collect();
    (!elements.is_empty()).then(|| Rc::new(Residue { format: Some(Format::Docx), elements, ..Residue::default() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::office::dom::parse;

    fn el(xml: &str) -> Element {
        let doc = format!(r#"<w:x xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{xml}</w:x>"#);
        parse(&doc).unwrap().root.elements().next().unwrap().clone()
    }

    #[test]
    fn run_properties() {
        let t = Theme::default();
        let (c, res) = run_props(&el(r#"<w:rPr><w:rFonts w:ascii="Calibri" w:eastAsia="SimSun"/><w:b/><w:i w:val="0"/><w:u w:val="single"/><w:color w:val="FF0000"/><w:highlight w:val="yellow"/><w:vertAlign w:val="superscript"/><w:sz w:val="28"/><w:lang w:val="pt-BR"/><w:w w:val="90"/></w:rPr>"#), &t);
        assert_eq!(c.family.as_deref(), Some("Calibri"));
        assert_eq!((c.bold, c.italic, c.underline), (Some(true), Some(false), Some(true)));
        assert_eq!(c.color, Some([255, 0, 0, 255]));
        assert_eq!(c.highlight, Some(Some([255, 255, 0, 255])));
        assert_eq!(c.script, Some(1));
        assert_eq!(c.size, Some(14.0));
        assert_eq!(c.lang.unwrap().as_deref(), Some("pt-BR"));
        let res = res.unwrap();
        assert_eq!(res.elements, vec![r#"<w:w w:val="90"/>"#.to_string()]);
        assert_eq!(res.orig[1], ("w:b".to_string(), "<w:b/>".to_string()));
    }

    #[test]
    fn paragraph_properties() {
        let t = Theme::default();
        let (p, x, _) = para_props(&el(r#"<w:pPr><w:jc w:val="both"/><w:ind w:left="720" w:hanging="360"/><w:spacing w:before="120" w:after="240" w:line="360" w:lineRule="auto"/><w:numPr><w:ilvl w:val="1"/><w:numId w:val="3"/></w:numPr><w:keepNext/></w:pPr>"#), &t);
        assert_eq!(p.align, Some(Align::Justify));
        assert_eq!((p.left_indent, p.first_indent), (Some(36.0), Some(-18.0)));
        assert_eq!((p.space_before, p.space_after), (Some(6.0), Some(12.0)));
        assert_eq!(p.line_spacing, Some(1.5));
        assert_eq!(x.num, Some((3, Some(1))));
        assert_eq!(p.keep_next, Some(true));
    }

    #[test]
    fn strict_measures() {
        assert_eq!(twips("240"), Some(12.0));
        assert_eq!(twips("1in"), Some(72.0));
        assert!((twips("2.54cm").unwrap() - 72.0).abs() < 0.01);
    }
}
