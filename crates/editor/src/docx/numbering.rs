//! The numbering part (`numbering.xml`): abstract definitions (`w:abstractNum`, nine levels
//! each) and the instances paragraphs point to (`w:num`, with `w:lvlOverride` and
//! `w:startOverride`), as the Editor's list definitions.
//!
//! Instances of one abstract definition without overrides count together, as in Word: they
//! become one list definition. An instance with a start override is a list of its own that
//! starts over where it is first used.

use std::collections::HashMap;
use std::rc::Rc;

use super::props::twips;
use super::styles::Styles;
use crate::lists::{LevelDef, ListDef, NumFormat, Suffix};
use crate::office::dom::Element;
use crate::preserve::{Format, Residue};

#[derive(Clone, Debug, Default)]
pub struct Numbering {
    defs: Vec<ListDef>,
    /// `w:numId` → (list definition, the start value of each overridden level).
    nums: HashMap<u32, (u32, Vec<(u8, u32)>)>,
}

/// The format of a level from `w:numFmt` (formats the Editor does not number in yet count in
/// decimals).
fn format_of(v: &str) -> NumFormat {
    match v {
        "decimal" | "decimalHalfWidth" | "decimalFullWidth" | "decimalFullWidth2" | "decimalEnclosedCircle" | "decimalEnclosedFullstop" | "decimalEnclosedParen" | "ordinal" | "cardinalText" | "ordinalText" => NumFormat::Decimal,
        "decimalZero" => NumFormat::DecimalZero,
        "lowerLetter" => NumFormat::LowerLetter,
        "upperLetter" => NumFormat::UpperLetter,
        "lowerRoman" => NumFormat::LowerRoman,
        "upperRoman" => NumFormat::UpperRoman,
        "bullet" => NumFormat::Bullet,
        "none" => NumFormat::None,
        _ => NumFormat::Decimal,
    }
}

/// One `w:lvl` over a default level.
fn level(el: &Element, base: &LevelDef) -> LevelDef {
    let mut l = base.clone();
    let val = |n: &str| el.child(n).and_then(|e| e.attr("w:val"));
    if let Some(v) = val("w:start").and_then(|v| v.parse().ok()) {
        l.start = v;
    }
    if let Some(v) = val("w:numFmt") {
        l.format = format_of(v);
    }
    if let Some(v) = val("w:lvlText") {
        l.text = v.to_string();
    } else if el.child("w:lvlText").is_some() {
        l.text = String::new();
    }
    if let Some(v) = val("w:lvlRestart").and_then(|v| v.parse::<u8>().ok()) {
        l.restart_after = v.checked_sub(1);
    }
    if let Some(e) = el.child("w:isLgl") {
        l.legal = super::props::on(e);
    }
    if let Some(v) = val("w:suff") {
        l.suffix = match v {
            "space" => Suffix::Space,
            "nothing" => Suffix::Nothing,
            _ => Suffix::Tab,
        };
    }
    if let Some(ind) = el.child("w:pPr").and_then(|p| p.child("w:ind")) {
        if let Some(v) = ind.attr("w:left").or_else(|| ind.attr("w:start")).and_then(twips) {
            l.indent = v;
        }
        if let Some(v) = ind.attr("w:hanging").and_then(twips) {
            l.hanging = v;
        } else if let Some(v) = ind.attr("w:firstLine").and_then(twips) {
            l.hanging = -v;
        }
    }
    if let Some(f) = el.child("w:rPr").and_then(|r| r.child("w:rFonts")) {
        l.font = f.attr("w:ascii").or_else(|| f.attr("w:hAnsi")).map(str::to_string);
    }
    l
}

/// The nine levels of a `w:abstractNum` (missing levels: plain numbers).
fn levels(el: &Element) -> Vec<LevelDef> {
    let mut out: Vec<LevelDef> = (0..9).map(|i| LevelDef { indent: 36.0 * (i as f32 + 1.0), hanging: 18.0, ..LevelDef::numbered(i) }).collect();
    for lv in el.children_named("w:lvl") {
        if let Some(i) = lv.attr("w:ilvl").and_then(|v| v.parse::<usize>().ok()).filter(|i| *i < 9) {
            out[i] = level(lv, &out[i]);
        }
    }
    out
}

impl Numbering {
    pub fn read(root: Option<&Element>, st: &Styles) -> Numbering {
        let mut n = Numbering::default();
        let Some(root) = root else { return n };
        let abstracts: HashMap<&str, &Element> = root.children_named("w:abstractNum").filter_map(|a| a.attr("w:abstractNumId").map(|id| (id, a))).collect();
        let num_abs: HashMap<u32, &str> = root.children_named("w:num").filter_map(|e| Some((e.attr("w:numId")?.parse().ok()?, e.child("w:abstractNumId")?.attr("w:val")?))).collect();
        // An abstract definition that only links to a numbering style takes the definition
        // of that style's instance.
        let real = |id: &str| -> Option<&Element> {
            let mut cur = *abstracts.get(id)?;
            for _ in 0..4 {
                let Some(link) = cur.child("w:numStyleLink").and_then(|l| l.attr("w:val")) else { break };
                let Some((num, _)) = st.style_num.get(link).and_then(|x| x.num) else { break };
                match num_abs.get(&num).and_then(|a| abstracts.get(a)) {
                    Some(a) if !std::ptr::eq(*a, cur) => cur = a,
                    _ => break,
                }
            }
            Some(cur)
        };
        let mut shared: HashMap<String, u32> = HashMap::new();
        let mut next_id = 1u32;
        for num in root.children_named("w:num") {
            let Some(num_id) = num.attr("w:numId").and_then(|v| v.parse::<u32>().ok()) else { continue };
            let Some(abs_id) = num.child("w:abstractNumId").and_then(|a| a.attr("w:val")) else { continue };
            let Some(abs) = real(abs_id) else { continue };
            let overrides: Vec<&Element> = num.children_named("w:lvlOverride").collect();
            let def_id = if overrides.is_empty() {
                if let Some(&d) = shared.get(abs_id) {
                    n.nums.insert(num_id, (d, Vec::new()));
                    continue;
                }
                let d = next_id;
                shared.insert(abs_id.to_string(), d);
                d
            } else {
                next_id
            };
            next_id += 1;
            let mut lv = levels(abs);
            let mut starts = Vec::new();
            for o in &overrides {
                let Some(i) = o.attr("w:ilvl").and_then(|v| v.parse::<usize>().ok()).filter(|i| *i < 9) else { continue };
                if let Some(l) = o.child("w:lvl") {
                    lv[i] = level(l, &lv[i]);
                }
                if let Some(s) = o.child("w:startOverride").and_then(|s| s.attr("w:val")).and_then(|v| v.parse::<u32>().ok()) {
                    lv[i].start = s;
                    starts.push((i as u8, s));
                }
            }
            // The definition's own settings (w:multiLevelType, w:nsid, w:tmpl…), raw.
            let raw: Vec<String> = abs.elements().filter(|e| !e.is("w:lvl")).map(Element::to_xml).collect();
            let residue = (!raw.is_empty()).then(|| Rc::new(Residue { format: Some(Format::Docx), elements: raw, ..Residue::default() }));
            n.defs.push(ListDef { id: def_id, levels: lv, source: Some(format!("{abs_id}/{num_id}")), residue });
            n.nums.insert(num_id, (def_id, starts));
        }
        n
    }

    /// The list definitions, for `Doc.lists`.
    pub fn lists(&self) -> Vec<ListDef> {
        self.defs.clone()
    }

    pub fn def(&self, id: u32) -> Option<&ListDef> {
        self.defs.iter().find(|d| d.id == id)
    }

    /// The list definition of an instance and its start overrides (`w:numId` 0 is "no list").
    pub fn of(&self, num_id: u32) -> Option<(u32, &[(u8, u32)])> {
        self.nums.get(&num_id).map(|(d, s)| (*d, s.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::label_text;
    use crate::office::dom::parse;

    const XML: &str = r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
      <w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="multilevel"/>
        <w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>
        <w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2."/><w:pPr><w:ind w:left="792" w:hanging="432"/></w:pPr></w:lvl>
        <w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%1.%2.%3)"/><w:isLgl/></w:lvl>
      </w:abstractNum>
      <w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="&#61623;"/><w:rPr><w:rFonts w:ascii="Symbol" w:hAnsi="Symbol"/></w:rPr></w:lvl></w:abstractNum>
      <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
      <w:num w:numId="2"><w:abstractNumId w:val="0"/></w:num>
      <w:num w:numId="3"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride></w:num>
      <w:num w:numId="4"><w:abstractNumId w:val="1"/></w:num>
    </w:numbering>"#;

    fn read() -> Numbering {
        let st = Styles::read(None, Default::default());
        Numbering::read(Some(&parse(XML).unwrap().root), &st)
    }

    #[test]
    fn levels_and_labels() {
        let n = read();
        let (d, _) = n.of(1).unwrap();
        let def = n.def(d).unwrap();
        assert_eq!(label_text(def, 1, &[2, 3, 0, 0, 0, 0, 0, 0, 0]), "2.3.");
        assert_eq!(label_text(def, 2, &[1, 1, 2, 0, 0, 0, 0, 0, 0]), "1.1.b)");
        assert!(def.levels[2].legal);
        assert_eq!((def.levels[1].indent, def.levels[1].hanging), (39.6, 21.6));
        let (b, _) = n.of(4).unwrap();
        let bullet = n.def(b).unwrap().level(0);
        assert_eq!((bullet.format, bullet.font.as_deref()), (NumFormat::Bullet, Some("Symbol")));
    }

    #[test]
    fn instances_share_or_restart() {
        let n = read();
        assert_eq!(n.of(1).unwrap().0, n.of(2).unwrap().0, "same abstract, no override: one list");
        let (d3, starts) = n.of(3).unwrap();
        assert_ne!(d3, n.of(1).unwrap().0);
        assert_eq!(starts, &[(0, 5)]);
        assert_eq!(n.def(d3).unwrap().levels[0].start, 5);
        assert!(n.of(0).is_none());
        assert_eq!(n.lists().len(), 3);
    }
}
