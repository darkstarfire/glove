//! The semantic judge (spec "format-conformance"): two documents, both turned into flat ODT by
//! LibreOffice, read into the same normalized form (automatic styles resolved into effective
//! properties, lengths in points, attributes sorted, generated values left out) and compared in
//! text, structure and properties. "Equivalent" means no difference at all.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use quick_xml::events::Event;

// ---------------------------------------------------------------------------------------------
// A small XML tree.

#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Kid>,
}

#[derive(Debug)]
pub enum Kid {
    El(Node),
    Text(String),
}

impl Node {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    pub fn els(&self) -> impl Iterator<Item = &Node> {
        self.kids.iter().filter_map(|k| if let Kid::El(n) = k { Some(n) } else { None })
    }
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.els().find(|n| n.name == name)
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        for k in &self.kids {
            match k {
                Kid::Text(t) => s.push_str(t),
                Kid::El(n) => s.push_str(&n.text()),
            }
        }
        s
    }
}

pub fn parse(xml: &str) -> Result<Node, String> {
    let mut r = quick_xml::Reader::from_str(xml);
    let mut stack = vec![Node::default()];
    let attrs = |e: &quick_xml::events::BytesStart| -> Result<Vec<(String, String)>, String> {
        e.attributes()
            .map(|a| {
                let a = a.map_err(|e| e.to_string())?;
                Ok((String::from_utf8_lossy(a.key.as_ref()).into_owned(), a.normalized_value(quick_xml::XmlVersion::Explicit1_0).map_err(|e| e.to_string())?.into_owned()))
            })
            .collect()
    };
    let push_text = |stack: &mut Vec<Node>, t: &str| {
        let top = stack.last_mut().unwrap();
        if let Some(Kid::Text(s)) = top.kids.last_mut() {
            s.push_str(t);
        } else {
            top.kids.push(Kid::Text(t.to_string()));
        }
    };
    loop {
        match r.read_event().map_err(|e| format!("XML at {}: {e}", r.buffer_position()))? {
            Event::Start(e) => {
                let n = Node { name: String::from_utf8_lossy(e.name().as_ref()).into_owned(), attrs: attrs(&e)?, kids: vec![] };
                stack.push(n);
            }
            Event::Empty(e) => {
                let n = Node { name: String::from_utf8_lossy(e.name().as_ref()).into_owned(), attrs: attrs(&e)?, kids: vec![] };
                stack.last_mut().unwrap().kids.push(Kid::El(n));
            }
            Event::End(_) => {
                let n = stack.pop().ok_or("unbalanced XML")?;
                stack.last_mut().ok_or("unbalanced XML")?.kids.push(Kid::El(n));
            }
            Event::Text(t) => push_text(&mut stack, &t.xml10_content().map_err(|e| e.to_string())?),
            Event::CData(t) => push_text(&mut stack, &String::from_utf8_lossy(&t)),
            Event::GeneralRef(g) => {
                let s = match g.resolve_char_ref().map_err(|e| e.to_string())? {
                    Some(c) => c.to_string(),
                    None => match g.decode().map_err(|e| e.to_string())?.as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        other => format!("&{other};"),
                    },
                };
                push_text(&mut stack, &s);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut root = stack.pop().ok_or("empty XML")?;
    root.els().next().ok_or("no root element")?;
    let Some(Kid::El(doc)) = root.kids.drain(..).find(|k| matches!(k, Kid::El(_))) else { unreachable!() };
    Ok(doc)
}

// ---------------------------------------------------------------------------------------------
// Values.

type Props = BTreeMap<String, String>;

/// Properties that say nothing about the document's look or content: revision ids, generator
/// details, hyphenation tuning LibreOffice adds on its own.
fn ignored_prop(k: &str) -> bool {
    k.starts_with("officeooo:")
        || k.starts_with("style:font-charset")
        || k == "style:font-pitch"
        || k == "style:font-family-generic"
        || k.starts_with("fo:hyphenation")
        || k.starts_with("loext:hyphenation")
        || k == "style:join-border"
}

/// A length in points, rounded to a quarter point (twips and EMUs round differently).
pub fn length_pt(v: &str) -> Option<f64> {
    let v = v.trim();
    let split = v.find(|c: char| c.is_ascii_alphabetic())?;
    let (num, unit) = v.split_at(split);
    let n: f64 = num.parse().ok()?;
    let pt = match unit {
        "pt" => n,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "in" | "inch" => n * 72.0,
        "pc" => n * 12.0,
        "px" => n * 0.75,
        _ => return None,
    };
    Some((pt * 4.0).round() / 4.0)
}

fn norm_value(v: &str) -> String {
    if let Some(pt) = length_pt(v) {
        return format!("{pt}pt");
    }
    // Borders: "0.5pt solid #000000" → lengths and colours normalized word by word.
    if v.contains(' ') {
        return v.split_whitespace().map(norm_value).collect::<Vec<_>>().join(" ");
    }
    if v.starts_with('#') {
        return v.to_ascii_lowercase();
    }
    v.to_string()
}

// ---------------------------------------------------------------------------------------------
// Styles.

#[derive(Default)]
struct Styles {
    /// (family, name) → (parent, own properties, list style, master page, display name)
    map: HashMap<(String, String), StyleDef>,
    defaults: HashMap<String, Props>,
    lists: HashMap<String, Node>,
    layouts: HashMap<String, Props>,
    /// Font declaration name → family (`Liberation Serif1` → `Liberation Serif`).
    fonts: HashMap<String, String>,
}

#[derive(Default, Clone)]
struct StyleDef {
    parent: Option<String>,
    props: Props,
    list: Option<String>,
    master: Option<String>,
    display: String,
    automatic: bool,
}

fn own_props(n: &Node) -> Props {
    let mut p = Props::new();
    for c in n.els() {
        if c.name.ends_with("-properties") {
            for (k, v) in &c.attrs {
                if ignored_prop(k) {
                    continue;
                }
                // Shorthands become their four sides: writers differ in which they use.
                match k.as_str() {
                    "fo:padding" | "fo:border" | "fo:margin" | "style:border-line-width" => {
                        for side in ["top", "bottom", "left", "right"] {
                            p.insert(format!("{k}-{side}"), v.clone());
                        }
                    }
                    _ => {
                        p.insert(k.clone(), v.clone());
                    }
                }
            }
            for g in c.els() {
                // Tab stops, columns, borders of header/footer: kept as one value each.
                p.insert(format!("{}", g.name), describe(g));
            }
        }
    }
    p
}

/// A compact, order-independent text for a sub-element (tab stops, columns, list levels).
fn describe(n: &Node) -> String {
    let mut attrs: Vec<String> = n.attrs.iter().filter(|(k, _)| !ignored_prop(k)).map(|(k, v)| format!("{k}={}", norm_value(v))).collect();
    attrs.sort();
    let kids: Vec<String> = n.els().map(describe).collect();
    let mut s = format!("{}[{}]", n.name.rsplit(':').next().unwrap_or(""), attrs.join(" "));
    if !kids.is_empty() {
        s.push_str(&format!("{{{}}}", kids.join(", ")));
    }
    s
}

impl Styles {
    fn read(doc: &Node) -> Styles {
        let mut s = Styles::default();
        if let Some(decls) = doc.child("office:font-face-decls") {
            for f in decls.els() {
                if let (Some(n), Some(fam)) = (f.attr("style:name"), f.attr("svg:font-family")) {
                    s.fonts.insert(n.to_string(), fam.trim_matches(['\'', '"']).to_string());
                }
            }
        }
        for (sect, automatic) in [("office:styles", false), ("office:automatic-styles", true)] {
            let Some(sec) = doc.child(sect) else { continue };
            for st in sec.els() {
                match st.name.as_str() {
                    "style:style" => {
                        let fam = st.attr("style:family").unwrap_or("").to_string();
                        let name = st.attr("style:name").unwrap_or("").to_string();
                        let def = StyleDef {
                            parent: st.attr("style:parent-style-name").map(str::to_string),
                            props: own_props(st),
                            list: st.attr("style:list-style-name").map(str::to_string),
                            master: st.attr("style:master-page-name").filter(|m| !m.is_empty()).map(str::to_string),
                            display: st.attr("style:display-name").unwrap_or(&name).replace("_20_", " "),
                            automatic,
                        };
                        s.map.insert((fam, name), def);
                    }
                    "style:default-style" => {
                        s.defaults.insert(st.attr("style:family").unwrap_or("").to_string(), own_props(st));
                    }
                    "text:list-style" => {
                        if let Some(n) = st.attr("style:name") {
                            s.lists.insert(n.to_string(), clone_node(st));
                        }
                    }
                    "style:page-layout" => {
                        if let Some(n) = st.attr("style:name") {
                            let mut p = own_props(st);
                            for hf in st.els().filter(|c| c.name == "style:header-style" || c.name == "style:footer-style") {
                                for (k, v) in own_props(hf) {
                                    p.insert(format!("{}/{k}", hf.name), v);
                                }
                            }
                            s.layouts.insert(n.to_string(), p);
                        }
                    }
                    _ => {}
                }
            }
        }
        s
    }

    /// The effective properties of a style: the family's default, then each ancestor down to it.
    /// Percent font sizes become absolute against what they inherit.
    fn effective(&self, family: &str, name: Option<&str>) -> Props {
        let mut chain = Vec::new();
        let mut cur = name.map(str::to_string);
        let mut guard = 0;
        while let Some(n) = cur {
            guard += 1;
            if guard > 50 {
                break;
            }
            let Some(d) = self.map.get(&(family.to_string(), n)) else { break };
            chain.push(d);
            cur = d.parent.clone();
        }
        let mut p = self.defaults.get(family).cloned().unwrap_or_default();
        for d in chain.iter().rev() {
            merge(&mut p, &d.props);
        }
        self.fonts_resolved(&mut p);
        p
    }

    fn def(&self, family: &str, name: &str) -> Option<&StyleDef> {
        self.map.get(&(family.to_string(), name.to_string()))
    }

    /// The first non-automatic style in the chain: what the user sees as the paragraph's style.
    fn named(&self, family: &str, name: &str) -> String {
        let mut cur = Some(name.to_string());
        while let Some(n) = cur {
            match self.def(family, &n) {
                Some(d) if d.automatic => cur = d.parent.clone(),
                // Case differs between writers ("Frame contents", "Frame Contents").
                Some(d) => return d.display.to_lowercase(),
                None => return n.replace("_20_", " ").to_lowercase(),
            }
        }
        String::new()
    }

    fn list_of(&self, para_style: &str) -> Option<String> {
        let mut cur = Some(para_style.to_string());
        while let Some(n) = cur {
            let d = self.def("paragraph", &n)?;
            if d.list.is_some() {
                return d.list.clone();
            }
            cur = d.parent.clone();
        }
        None
    }

    fn master_of(&self, para_style: &str) -> Option<String> {
        self.def("paragraph", para_style).and_then(|d| d.master.clone())
    }

    /// One list level, described without the list style's (automatic, varying) name.
    fn list_level(&self, list: &str, level: usize) -> String {
        let Some(l) = self.lists.get(list) else { return format!("list?{level}") };
        let lv = l.els().find(|c| c.attr("text:level").and_then(|v| v.parse::<usize>().ok()) == Some(level));
        lv.map(|n| {
            // The label's character style is an automatic name (ListLabel_20_37): left out.
            let mut n = clone_node(n);
            n.attrs.retain(|(k, _)| k != "text:style-name");
            let mut d = describe(&n);
            d = d.replace(&format!("text:level={level} "), "").replace(&format!("text:level={level}]"), "]");
            d
        })
        .unwrap_or_else(|| format!("level{level}"))
    }
}

fn clone_node(n: &Node) -> Node {
    Node {
        name: n.name.clone(),
        attrs: n.attrs.clone(),
        kids: n
            .kids
            .iter()
            .map(|k| match k {
                Kid::El(e) => Kid::El(clone_node(e)),
                Kid::Text(t) => Kid::Text(t.clone()),
            })
            .collect(),
    }
}

fn merge(into: &mut Props, over: &Props) {
    for (k, v) in over {
        if k.ends_with("font-size") && v.ends_with('%') {
            let base = into.get(k).and_then(|b| length_pt(b)).unwrap_or(12.0);
            if let Ok(pc) = v.trim_end_matches('%').parse::<f64>() {
                into.insert(k.clone(), format!("{}pt", (base * pc / 100.0 * 4.0).round() / 4.0));
                continue;
            }
        }
        into.insert(k.clone(), v.clone());
    }
}

fn normalized(p: &Props) -> Props {
    p.iter().map(|(k, v)| (k.clone(), norm_value(v))).collect()
}

impl Styles {
    /// `style:font-name*` names a font declaration; what counts is the family it declares.
    fn fonts_resolved(&self, p: &mut Props) {
        for (k, v) in p.iter_mut() {
            if k.starts_with("style:font-name") {
                if let Some(f) = self.fonts.get(v.as_str()) {
                    *v = f.clone();
                }
            }
        }
    }
}

/// Paragraph-level keys out of a merged property set (the rest are character properties).
fn is_para_key(k: &str) -> bool {
    const PARA: &[&str] = &[
        "fo:text-align", "fo:margin-left", "fo:margin-right", "fo:margin-top", "fo:margin-bottom", "fo:text-indent", "fo:line-height",
        "style:line-height-at-least", "style:line-spacing", "fo:break-before", "fo:break-after", "fo:keep-with-next", "fo:keep-together",
        "fo:orphans", "fo:widows", "style:writing-mode", "fo:background-color", "fo:border", "fo:border-left", "fo:border-right",
        "fo:border-top", "fo:border-bottom", "fo:padding", "style:tab-stops", "style:page-number", "style:tab-stop-distance",
        "style:contextual-spacing", "fo:text-align-last", "style:vertical-align", "style:justify-single-word", "text:number-lines",
    ];
    PARA.contains(&k) || k.starts_with("fo:padding") || k.starts_with("fo:border")
}

// ---------------------------------------------------------------------------------------------
// The normalized document.

/// One paragraph (or structural item): where it is, what kind, its text, and the effective
/// character properties of every character (as runs).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub ctx: String,
    pub head: String,
    pub text: String,
    pub runs: Vec<(usize, Props)>,
}

#[derive(Debug, Default)]
pub struct Norm {
    pub items: Vec<Item>,
}

struct Walker<'a> {
    st: &'a Styles,
    items: Vec<Item>,
    notes: usize,
    frames: usize,
    tables: usize,
    comments: usize,
    changes: HashMap<String, usize>,
}

/// Fields: the token stands for the field; its displayed text is computed, so not compared.
const FIELDS: &[&str] = &[
    "text:page-number", "text:page-count", "text:date", "text:time", "text:title", "text:subject", "text:initial-creator", "text:creator",
    "text:author-name", "text:author-initials", "text:word-count", "text:character-count", "text:paragraph-count", "text:chapter",
    "text:file-name", "text:sequence", "text:sequence-ref", "text:bookmark-ref", "text:reference-ref", "text:note-ref", "text:description",
    "text:keywords", "text:creation-date", "text:modification-date", "text:print-date", "text:editing-duration", "text:page-continuation",
    "text:user-defined", "text:variable-get", "text:variable-set", "text:expression", "text:text-input", "text:drop-down",
    "text:database-display", "text:template-name", "text:sender-firstname", "text:hidden-text", "text:conditional-text",
];

impl<'a> Walker<'a> {
    fn new(st: &'a Styles) -> Self {
        Walker { st, items: vec![], notes: 0, frames: 0, tables: 0, comments: 0, changes: HashMap::new() }
    }

    fn push(&mut self, ctx: &str, head: String) {
        self.items.push(Item { ctx: ctx.to_string(), head, text: String::new(), runs: vec![] });
    }

    /// Block content: paragraphs, headings, lists, tables, sections, indexes.
    fn blocks(&mut self, parent: &Node, ctx: &str, list: Option<(&str, usize)>) {
        for n in parent.els() {
            self.block(n, ctx, list);
        }
    }

    fn block(&mut self, n: &Node, ctx: &str, list: Option<(&str, usize)>) {
        match n.name.as_str() {
            "text:p" | "text:h" => self.paragraph(n, ctx, list, None),
            "text:list" => {
                let style = n.attr("text:style-name").map(str::to_string).or_else(|| list.map(|l| l.0.to_string()));
                let level = list.map_or(1, |l| l.1 + 1);
                let cont = n.attr("text:continue-numbering") == Some("true") || n.attr("text:continue-list").is_some();
                let mut first = true;
                for item in n.els() {
                    let start = item.attr("text:start-value");
                    for c in item.els() {
                        let mut extra = Vec::new();
                        if first && cont && level == 1 {
                            extra.push("continue".to_string());
                        }
                        if let Some(s) = start {
                            extra.push(format!("start={s}"));
                        }
                        let l = (style.as_deref().unwrap_or(""), level);
                        if c.name == "text:p" || c.name == "text:h" {
                            self.paragraph(c, ctx, Some(l), Some(extra.join(" ")).filter(|s| !s.is_empty()));
                        } else {
                            self.block(c, ctx, Some(l));
                        }
                        first = false;
                    }
                }
            }
            "table:table" => self.table(n, ctx),
            "text:section" => {
                let p = normalized(&self.st.effective("section", n.attr("text:style-name")));
                self.push(ctx, format!("SECTION {} {:?}", n.attr("text:name").unwrap_or(""), p));
                self.blocks(n, &format!("{ctx}/section"), list);
            }
            "text:table-of-content" | "text:alphabetical-index" | "text:illustration-index" | "text:table-index" | "text:bibliography" | "text:user-index" | "text:object-index" => {
                let kind = n.name.trim_start_matches("text:");
                self.push(ctx, format!("INDEX {kind}"));
                if let Some(body) = n.child("text:index-body") {
                    for c in body.els() {
                        if c.name == "text:index-title" {
                            self.blocks(c, &format!("{ctx}/{kind}"), None);
                        } else {
                            self.block(c, &format!("{ctx}/{kind}"), None);
                        }
                    }
                }
            }
            "text:tracked-changes" => {
                for (i, r) in n.els().enumerate() {
                    if let Some(id) = r.attr("text:id").or(r.attr("xml:id")) {
                        self.changes.insert(id.to_string(), i + 1);
                    }
                    let Some(kind) = r.els().next() else { continue };
                    let info = kind.child("office:change-info");
                    let who = info.and_then(|i| i.child("dc:creator")).map(|c| c.text()).unwrap_or_default();
                    let when = info.and_then(|i| i.child("dc:date")).map(|c| c.text()).unwrap_or_default();
                    self.push(ctx, format!("CHANGE #{} {} by {who} at {}", i + 1, kind.name.trim_start_matches("text:"), when.trim_end_matches('Z')));
                    let inner: Vec<&Node> = kind.els().filter(|c| c.name != "office:change-info").collect();
                    for c in inner {
                        self.block(c, &format!("{ctx}/change#{}", i + 1), None);
                    }
                }
            }
            "text:sequence-decls" | "text:variable-decls" | "text:user-field-decls" | "office:forms" | "text:soft-page-break" | "table:named-expressions" => {}
            _ => self.push(ctx, format!("ELEMENT {}", n.name)),
        }
    }

    fn table(&mut self, t: &Node, ctx: &str) {
        self.tables += 1;
        let k = self.tables;
        let tp = normalized(&self.st.effective("table", t.attr("table:style-name")));
        let mut widths = Vec::new();
        let mut rows: Vec<(&Node, bool)> = Vec::new();
        fn collect<'n>(n: &'n Node, widths: &mut Vec<String>, rows: &mut Vec<(&'n Node, bool)>, st: &Styles, header: bool) {
            for c in n.els() {
                match c.name.as_str() {
                    "table:table-column" => {
                        let rep = c.attr("table:number-columns-repeated").and_then(|v| v.parse().ok()).unwrap_or(1usize);
                        let w = st.effective("table-column", c.attr("table:style-name")).get("style:column-width").map(|v| norm_value(v)).unwrap_or_default();
                        for _ in 0..rep {
                            widths.push(w.clone());
                        }
                    }
                    "table:table-row" => rows.push((c, header)),
                    "table:table-header-rows" => collect(c, widths, rows, st, true),
                    "table:table-rows" | "table:table-row-group" | "table:table-columns" | "table:table-column-group" | "table:table-header-columns" => collect(c, widths, rows, st, header),
                    _ => {}
                }
            }
        }
        collect(t, &mut widths, &mut rows, self.st, false);
        // The table's width changes with column rounding; its columns are what count.
        let tp: Props = tp.into_iter().filter(|(k, _)| k != "style:width" && k != "style:rel-width").collect();
        self.push(ctx, format!("TABLE #{k} {:?} columns {:?}", tp, widths));
        for (r, (row, header)) in rows.iter().enumerate() {
            let rp = normalized(&self.st.effective("table-row", row.attr("table:style-name")));
            if *header || !rp.is_empty() {
                self.push(ctx, format!("ROW #{k}[{r}]{} {:?}", if *header { " header" } else { "" }, rp));
            }
            let mut col = 0;
            for cell in row.els() {
                let rep = cell.attr("table:number-columns-repeated").and_then(|v| v.parse().ok()).unwrap_or(1usize);
                if cell.name == "table:covered-table-cell" {
                    col += rep;
                    continue;
                }
                if cell.name != "table:table-cell" {
                    continue;
                }
                for _ in 0..rep {
                    let span = format!("{}x{}", cell.attr("table:number-columns-spanned").unwrap_or("1"), cell.attr("table:number-rows-spanned").unwrap_or("1"));
                    let cp = normalized(&self.st.effective("table-cell", cell.attr("table:style-name")));
                    let cctx = format!("{ctx}/table#{k}[{r},{col}]");
                    self.push(&cctx, format!("CELL span {span} {:?}", cp));
                    self.blocks(cell, &cctx, None);
                    col += 1;
                }
            }
        }
    }

    fn paragraph(&mut self, n: &Node, ctx: &str, list: Option<(&str, usize)>, extra: Option<String>) {
        let style = n.attr("text:style-name").unwrap_or("Standard");
        let eff = self.st.effective("paragraph", Some(style));
        let mut para: Props = eff.iter().filter(|(k, _)| is_para_key(k)).map(|(k, v)| (k.clone(), norm_value(v))).collect();
        let chars: Props = eff.iter().filter(|(k, _)| !is_para_key(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut head = format!("{} [{}]", if n.name == "text:h" { "H" } else { "P" }, self.st.named("paragraph", style));
        if let Some(lv) = n.attr("text:outline-level").or_else(|| eff.get("style:default-outline-level").map(|s| s.as_str())) {
            if n.name == "text:h" {
                head.push_str(&format!(" outline={lv}"));
            }
        }
        // A list paragraph: by its `text:list`, or by a list style on its paragraph style.
        let list = list.map(|(l, lv)| (l.to_string(), lv)).or_else(|| self.st.list_of(style).map(|l| (l, 1)));
        if let Some((l, lv)) = &list {
            head.push_str(&format!(" list[{}]", self.st.list_level(l, *lv)));
        }
        if let Some(e) = extra {
            head.push_str(&format!(" {e}"));
        }
        if let Some(m) = self.st.master_of(style) {
            head.push_str(&format!(" page={m}"));
        }
        para.remove("style:page-number");
        head.push_str(&format!(" {:?}", para));
        let idx = self.items.len();
        self.push(ctx, head);
        let mut later: Vec<(String, &Node)> = Vec::new();
        self.inline(n, &chars, idx, ctx, &mut later);
        for (c, node) in later {
            self.blocks(node, &c, None);
        }
    }

    fn put(&mut self, idx: usize, s: &str, props: &Props) {
        if s.is_empty() {
            return;
        }
        let it = &mut self.items[idx];
        it.text.push_str(s);
        let n = s.chars().count();
        let np = normalized(props);
        match it.runs.last_mut() {
            Some((len, p)) if *p == np => *len += n,
            _ => it.runs.push((n, np)),
        }
    }

    fn inline<'n>(&mut self, n: &'n Node, props: &Props, idx: usize, ctx: &str, later: &mut Vec<(String, &'n Node)>) {
        for k in &n.kids {
            match k {
                Kid::Text(t) => {
                    // ODF white space: any run of space, tab or newline in the source is one
                    // space, and none at the start of a paragraph or after another space.
                    let mut s = String::with_capacity(t.len());
                    let mut last_space = self.items[idx].text.is_empty() || self.items[idx].text.ends_with(' ');
                    for c in t.chars() {
                        if matches!(c, ' ' | '\t' | '\n' | '\r') {
                            if !last_space {
                                s.push(' ');
                            }
                            last_space = true;
                        } else {
                            s.push(c);
                            last_space = false;
                        }
                    }
                    self.put(idx, &s, props)
                }
                Kid::El(e) => match e.name.as_str() {
                    "text:span" => {
                        let mut p = props.clone();
                        merge(&mut p, &self.st.effective("text", e.attr("text:style-name")));
                        self.inline(e, &p, idx, ctx, later);
                    }
                    "text:a" => {
                        let mut p = props.clone();
                        if let Some(sn) = e.attr("text:style-name") {
                            merge(&mut p, &self.st.effective("text", Some(sn)));
                        }
                        p.insert("link".into(), link_key(e.attr("xlink:href").unwrap_or("")));
                        self.inline(e, &p, idx, ctx, later);
                    }
                    "text:s" => {
                        let c: usize = e.attr("text:c").and_then(|v| v.parse().ok()).unwrap_or(1);
                        self.put(idx, &" ".repeat(c), props);
                    }
                    "text:tab" => self.put(idx, "\t", props),
                    "text:line-break" => self.put(idx, "\n", props),
                    "text:soft-page-break" | "text:bookmark-end" | "text:reference-mark-end" | "office:annotation-end" => {
                        if e.name == "office:annotation-end" {
                            self.put(idx, "⟦comment-end⟧", props);
                        }
                    }
                    "text:bookmark" | "text:bookmark-start" => self.put(idx, &format!("⟦bookmark {}⟧", bookmark_key(e.attr("text:name").unwrap_or(""))), props),
                    "text:reference-mark" | "text:reference-mark-start" => self.put(idx, &format!("⟦reference {}⟧", e.attr("text:name").unwrap_or("")), props),
                    "text:note" => {
                        self.notes += 1;
                        let class = e.attr("text:note-class").unwrap_or("footnote");
                        self.put(idx, &format!("⟦{class}⟧"), props);
                        if let Some(body) = e.child("text:note-body") {
                            later.push((format!("{ctx}/{class}#{}", self.notes), body));
                        }
                    }
                    "office:annotation" => {
                        self.comments += 1;
                        let who = e.child("dc:creator").map(|c| c.text()).unwrap_or_default();
                        self.put(idx, &format!("⟦comment by {who}⟧"), props);
                        later.push((format!("{ctx}/comment#{}", self.comments), e));
                    }
                    "text:change" | "text:change-start" | "text:change-end" => {
                        let id = e.attr("text:change-id").unwrap_or("");
                        let k = self.changes.get(id).copied().unwrap_or(0);
                        self.put(idx, &format!("⟦{} #{k}⟧", e.name.trim_start_matches("text:")), props);
                    }
                    "draw:frame" | "draw:custom-shape" | "draw:line" | "draw:rect" | "draw:ellipse" | "draw:g" | "draw:polygon" | "draw:polyline" | "draw:path" | "draw:connector" | "draw:a" => {
                        self.frames += 1;
                        let k = self.frames;
                        self.put(idx, &format!("⟦{} #{k}⟧", e.name), props);
                        let fctx = format!("{ctx}/frame#{k}");
                        let desc = self.drawing(e);
                        later.push((fctx.clone(), e));
                        self.items.push(Item { ctx: fctx, head: desc, text: String::new(), runs: vec![] });
                    }
                    "text:ruby" => {
                        if let Some(b) = e.child("text:ruby-base") {
                            self.inline(b, props, idx, ctx, later);
                        }
                    }
                    "text:meta" | "text:meta-field" | "text:hidden-paragraph" => self.inline(e, props, idx, ctx, later),
                    name if FIELDS.contains(&name) => {
                        let what = e.attr("text:ref-name").or(e.attr("text:name")).or(e.attr("text:select-page")).map(|s| format!(" {s}")).unwrap_or_default();
                        let fixed = if e.attr("text:fixed") == Some("true") { format!(" fixed={}", e.text()) } else { String::new() };
                        self.put(idx, &format!("⟦{}{what}{fixed}⟧", name.trim_start_matches("text:")), props);
                    }
                    other => self.put(idx, &format!("⟦{other}⟧"), props),
                },
            }
        }
    }

    /// A drawing object: kind, anchor, size, position, wrap and the graphic style; images by hash.
    fn drawing(&self, e: &Node) -> String {
        let mut a = Props::new();
        for (k, v) in &e.attrs {
            if matches!(k.as_str(), "draw:name" | "draw:z-index" | "draw:style-name" | "draw:text-style-name" | "xml:id" | "draw:id") {
                continue;
            }
            a.insert(k.clone(), norm_value(v));
        }
        let g = normalized(&self.st.effective("graphic", e.attr("draw:style-name")));
        let mut extra = String::new();
        for c in e.els() {
            match c.name.as_str() {
                "draw:image" => {
                    let data = c.child("office:binary-data").map(|b| b.text().split_whitespace().collect::<String>()).unwrap_or_default();
                    extra.push_str(&format!(" image[{} b64 chars, hash {:016x}]", data.len(), fnv(&data)));
                }
                "draw:enhanced-geometry" => extra.push_str(&format!(" geometry[{}]", c.attr("draw:type").unwrap_or(""))),
                "draw:text-box" => extra.push_str(" text-box"),
                "svg:desc" | "svg:title" => extra.push_str(&format!(" {}={:?}", c.name, c.text())),
                _ => {}
            }
        }
        format!("DRAW {} {:?} {:?}{extra}", e.name, a, g)
    }

    fn masters(&mut self, doc: &Node) {
        let Some(ms) = doc.child("office:master-styles") else { return };
        for m in ms.els().filter(|m| m.name == "style:master-page") {
            let name = m.attr("style:display-name").or(m.attr("style:name")).unwrap_or("").replace("_20_", " ");
            let layout = m.attr("style:page-layout-name").and_then(|l| self.st.layouts.get(l)).cloned().unwrap_or_default();
            self.push("pages", format!("PAGE {name} next={} {:?}", m.attr("style:next-style-name").unwrap_or(""), normalized(&layout)));
            for hf in m.els() {
                if hf.attr("style:display") == Some("false") {
                    continue;
                }
                let part = hf.name.trim_start_matches("style:");
                self.blocks(hf, &format!("page {name}/{part}"), None);
            }
        }
    }
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Today's date (UTC), `YYYY-MM-DD`.
fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Reads a flat ODT document into its normalized form.
pub fn normalize(fodt: &str) -> Result<Norm, String> {
    let doc = parse(&strip_pretty(fodt))?;
    let st = Styles::read(&doc);
    let mut w = Walker::new(&st);
    if let Some(meta) = doc.child("office:meta") {
        let mut m: Vec<String> = meta
            .els()
            .filter(|e| matches!(e.name.as_str(), "dc:title" | "dc:subject" | "dc:description" | "meta:keyword" | "meta:initial-creator" | "dc:creator" | "meta:creation-date" | "dc:language" | "meta:user-defined"))
            .map(|e| {
                // A document without a creation date gets the moment LibreOffice opened it.
                let v = e.text().trim().to_string();
                let v = if e.name == "meta:creation-date" && v.starts_with(&today()) { "(when converted)".to_string() } else { v };
                format!("{}{}={}", e.name, e.attr("meta:name").map(|n| format!("[{n}]")).unwrap_or_default(), v)
            })
            .collect();
        m.sort();
        for line in m {
            w.push("meta", format!("META {line}"));
        }
    }
    w.masters(&doc);
    if let Some(text) = doc.child("office:body").and_then(|b| b.child("office:text")) {
        w.blocks(text, "body", None);
    }
    Ok(Norm { items: w.items })
}

/// LibreOffice's flat ODT is pretty-printed only between elements that hold no text; inside
/// paragraphs it never adds white space. Drop the white-space-only text between tags outside
/// paragraphs, so indentation never counts as content.
fn strip_pretty(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut depth_p = 0usize;
    let mut i = 0;
    let b = xml.as_bytes();
    while i < b.len() {
        if b[i] == b'<' {
            let end = xml[i..].find('>').map_or(b.len(), |e| i + e + 1);
            let tag = &xml[i..end];
            let is_para = tag.starts_with("<text:p") && tag[7..].starts_with([' ', '>', '/']) || tag.starts_with("<text:h") && tag[7..].starts_with([' ', '>', '/']);
            let is_para_end = tag == "</text:p>" || tag == "</text:h>";
            if is_para && !tag.ends_with("/>") {
                depth_p += 1;
            } else if is_para_end {
                depth_p = depth_p.saturating_sub(1);
            }
            out.push_str(tag);
            i = end;
        } else {
            let end = xml[i..].find('<').map_or(b.len(), |e| i + e);
            let t = &xml[i..end];
            if depth_p > 0 || !t.trim().is_empty() {
                out.push_str(t);
            }
            i = end;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Comparison.

/// Aligns the two item lists by their context, kind and text (Myers' diff), then reports text
/// and structure changes, and character property changes inside aligned paragraphs.
pub fn compare(a: &Norm, b: &Norm) -> Vec<String> {
    let ka: Vec<String> = a.items.iter().map(|i| format!("{}\u{1}{}\u{1}{}", i.ctx, i.head, i.text)).collect();
    let kb: Vec<String> = b.items.iter().map(|i| format!("{}\u{1}{}\u{1}{}", i.ctx, i.head, i.text)).collect();
    let ops = diff(&ka, &kb);
    let mut out = Vec::new();
    let mut del: Vec<usize> = Vec::new();
    let mut ins: Vec<usize> = Vec::new();
    let flush = |del: &mut Vec<usize>, ins: &mut Vec<usize>, out: &mut Vec<String>| {
        let pairs = del.len().min(ins.len());
        for k in 0..pairs {
            out.extend(changed(&a.items[del[k]], &b.items[ins[k]]));
        }
        for &d in &del[pairs..] {
            out.push(format!("removed {}", show(&a.items[d])));
        }
        for &i in &ins[pairs..] {
            out.push(format!("added   {}", show(&b.items[i])));
        }
        del.clear();
        ins.clear();
    };
    for op in ops {
        match op {
            Op::Same(i, j) => {
                flush(&mut del, &mut ins, &mut out);
                out.extend(char_props(&a.items[i], &b.items[j]));
            }
            Op::Del(i) => del.push(i),
            Op::Ins(j) => ins.push(j),
        }
    }
    flush(&mut del, &mut ins, &mut out);
    out
}

fn short(t: &str) -> String {
    let s: String = t.chars().take(40).collect();
    if t.chars().count() > 40 { format!("{s}…") } else { s }
}

fn show(i: &Item) -> String {
    format!("{} {} {:?}", i.ctx, i.head, short(&i.text))
}

fn changed(x: &Item, y: &Item) -> Vec<String> {
    let mut v = Vec::new();
    let place = format!("{} {:?}", x.ctx, short(&x.text));
    if x.ctx != y.ctx {
        v.push(format!("moved   {place}: {} → {}", x.ctx, y.ctx));
    }
    if x.head != y.head {
        let (a, b) = middle(&x.head, &y.head);
        v.push(format!("format  {place}: {a} → {b}"));
    }
    if x.text != y.text {
        v.push(format!("text    {place}: {:?} → {:?}", x.text, y.text));
    } else {
        v.extend(char_props(x, y));
    }
    v
}

/// The part of two descriptions that differs, cut at word boundaries, with a little context.
fn middle(a: &str, b: &str) -> (String, String) {
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut pre = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    let max_suf = ac.len().min(bc.len()) - pre;
    let suf = ac.iter().rev().zip(bc.iter().rev()).take(max_suf).take_while(|(x, y)| x == y).count();
    while pre > 0 && !matches!(ac[pre - 1], ' ' | '{' | '[' | ',') {
        pre -= 1;
    }
    let cut = |c: &[char], end: usize| -> String {
        let mut e = end;
        while e < c.len() && !matches!(c[e], ',' | '}' | ']') {
            e += 1;
        }
        let s: String = c[pre..e.min(c.len())].iter().collect();
        if pre > 0 { format!("…{s}") } else { s }
    };
    (cut(&ac, ac.len() - suf), cut(&bc, bc.len() - suf))
}

fn per_char(i: &Item) -> Vec<&Props> {
    let mut v = Vec::new();
    for (n, p) in &i.runs {
        for _ in 0..*n {
            v.push(p);
        }
    }
    v
}

/// The character property changes between two paragraphs with the same text, grouped into
/// ranges: `'word' fo:font-weight: (none) → bold`.
fn char_props(x: &Item, y: &Item) -> Vec<String> {
    if x.runs == y.runs {
        return vec![];
    }
    let chars: Vec<char> = x.text.chars().collect();
    let (px, py) = (per_char(x), per_char(y));
    let n = chars.len().min(px.len()).min(py.len());
    // (key, before, after) → ranges
    let mut found: Vec<(String, Option<String>, Option<String>, usize, usize)> = Vec::new();
    for c in 0..n {
        let keys: std::collections::BTreeSet<&String> = px[c].keys().chain(py[c].keys()).collect();
        for k in keys {
            let (bx, by) = (px[c].get(k).cloned(), py[c].get(k).cloned());
            if bx == by {
                continue;
            }
            match found.iter_mut().rev().find(|f| f.0 == *k && f.1 == bx && f.2 == by && f.4 == c) {
                Some(f) => f.4 = c + 1,
                None => found.push((k.clone(), bx, by, c, c + 1)),
            }
        }
    }
    found
        .into_iter()
        .map(|(k, b, a, s, e)| {
            let word: String = chars[s..e].iter().collect();
            format!("chars   {} {:?}: {:?} {k}: {} → {}", x.ctx, short(&x.text), word, b.as_deref().unwrap_or("(none)"), a.as_deref().unwrap_or("(none)"))
        })
        .collect()
}

#[derive(Debug, PartialEq)]
enum Op {
    Same(usize, usize),
    Del(usize),
    Ins(usize),
}

/// Myers' O(ND) diff.
fn diff(a: &[String], b: &[String]) -> Vec<Op> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m) as usize;
    let off = max as isize;
    let mut v = vec![0isize; 2 * max + 2];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    'outer: for d in 0..=max as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let mut x = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) { v[(off + k + 1) as usize] } else { v[(off + k - 1) as usize] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(off + k) as usize] = x;
            if x >= n && y >= m {
                trace.push(v.clone());
                break 'outer;
            }
            k += 2;
        }
    }
    // Backtrack.
    let mut ops = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (1..trace.len() as isize - 1).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let prev_k = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) { k + 1 } else { k - 1 };
        let px = v[(off + prev_k) as usize];
        let py = px - prev_k;
        while x > px && y > py {
            ops.push(Op::Same((x - 1) as usize, (y - 1) as usize));
            x -= 1;
            y -= 1;
        }
        if x == px {
            ops.push(Op::Ins((y - 1) as usize));
        } else {
            ops.push(Op::Del((x - 1) as usize));
        }
        x = px;
        y = py;
    }
    while x > 0 && y > 0 {
        ops.push(Op::Same((x - 1) as usize, (y - 1) as usize));
        x -= 1;
        y -= 1;
    }
    ops.reverse();
    ops
}

// ---------------------------------------------------------------------------------------------
// The command.

/// Both files through LibreOffice to flat ODT, then compared. Empty = equivalent.
pub fn judge(a: &Path, b: &Path, work: &Path) -> Result<Vec<String>, String> {
    let fa = crate::soffice::convert(&[a.to_path_buf()], "fodt", "fodt", &work.join("a"))?;
    let fb = crate::soffice::convert(&[b.to_path_buf()], "fodt", "fodt", &work.join("b"))?;
    let read = |p: &PathBuf| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    Ok(compare(&normalize(&read(&fa[0])?)?, &normalize(&read(&fb[0])?)?))
}

/// `compare <a> <b>`: prints the differences; exit code 0 when equivalent.
pub fn command(a: &Path, b: &Path) -> i32 {
    let work = std::env::temp_dir().join(format!("glove-semantic-{}", std::process::id()));
    let r = judge(a, b, &work);
    let _ = std::fs::remove_dir_all(&work);
    match r {
        Ok(d) if d.is_empty() => {
            println!("equivalent");
            0
        }
        Ok(d) => {
            for l in &d {
                println!("{l}");
            }
            println!("{} differences", d.len());
            1
        }
        Err(e) => {
            eprintln!("error   {e}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fodt(auto: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:officeooo="http://openoffice.org/2009/office" office:version="1.3">
 <office:styles>
  <style:default-style style:family="paragraph"><style:text-properties fo:font-size="12pt"/></style:default-style>
  <style:style style:name="Standard" style:family="paragraph"/>
  <style:style style:name="Heading_20_1" style:display-name="Heading 1" style:family="paragraph" style:parent-style-name="Standard"><style:text-properties fo:font-size="130%" fo:font-weight="bold"/></style:style>
 </office:styles>
 <office:automatic-styles>{auto}</office:automatic-styles>
 <office:body>
  <office:text>
   {body}
  </office:text>
 </office:body>
</office:document>"#
        )
    }

    const BASE_AUTO: &str = r#"<style:style style:name="P1" style:family="paragraph" style:parent-style-name="Standard"><style:paragraph-properties fo:margin-top="0.5cm" officeooo:rsid="0001"/></style:style>"#;

    #[test]
    fn same_file_is_equivalent() {
        let d = fodt(BASE_AUTO, r#"<text:h text:style-name="Heading_20_1" text:outline-level="1">Título</text:h><text:p text:style-name="P1">Uma frase normal aqui.</text:p>"#);
        let n = normalize(&d).unwrap();
        assert_eq!(n.items.len(), 2);
        assert!(compare(&n, &normalize(&d).unwrap()).is_empty());
    }

    #[test]
    fn one_bold_word_is_exactly_that_difference() {
        let a = fodt(BASE_AUTO, r#"<text:p text:style-name="P1">Uma frase normal aqui.</text:p>"#);
        let b = fodt(
            &format!(r#"{BASE_AUTO}<style:style style:name="T7" style:family="text"><style:text-properties fo:font-weight="bold" officeooo:rsid="0002"/></style:style>"#),
            r#"<text:p text:style-name="P1">Uma frase <text:span text:style-name="T7">normal</text:span> aqui.</text:p>"#,
        );
        let d = compare(&normalize(&a).unwrap(), &normalize(&b).unwrap());
        assert_eq!(d, vec![r#"chars   body "Uma frase normal aqui.": "normal" fo:font-weight: (none) → bold"#]);
    }

    #[test]
    fn automatic_style_names_and_units_do_not_count() {
        let a = fodt(BASE_AUTO, r#"<text:p text:style-name="P1">Texto</text:p>"#);
        let b = fodt(r#"<style:style style:name="P9" style:family="paragraph" style:parent-style-name="Standard"><style:paragraph-properties fo:margin-top="0.1969in"/></style:style>"#, r#"<text:p text:style-name="P9">Texto</text:p>"#);
        assert!(compare(&normalize(&a).unwrap(), &normalize(&b).unwrap()).is_empty());
    }

    #[test]
    fn text_and_structure_changes() {
        let a = fodt(BASE_AUTO, r#"<text:p text:style-name="P1">Um</text:p><text:p text:style-name="P1">Dois</text:p>"#);
        let b = fodt(BASE_AUTO, r#"<text:p text:style-name="P1">Um</text:p><text:p text:style-name="P1">Doze</text:p><text:p text:style-name="P1">Três</text:p>"#);
        let d = compare(&normalize(&a).unwrap(), &normalize(&b).unwrap());
        assert_eq!(d.len(), 2, "{d:#?}");
        assert!(d[0].starts_with("text ") && d[0].contains("\"Dois\" → \"Doze\""));
        assert!(d[1].starts_with("added") && d[1].contains("Três"));
    }

    #[test]
    fn percent_font_size_is_resolved() {
        let d = fodt("", r#"<text:h text:style-name="Heading_20_1" text:outline-level="1">T</text:h>"#);
        let n = normalize(&d).unwrap();
        assert_eq!(n.items[0].runs[0].1.get("fo:font-size").map(String::as_str), Some("15.5pt"));
    }

    #[test]
    fn myers_diff() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let ops = diff(&s(&["a", "b", "c"]), &s(&["a", "x", "c", "d"]));
        assert_eq!(ops, vec![Op::Same(0, 0), Op::Del(1), Op::Ins(1), Op::Same(2, 2), Op::Ins(3)]);
        assert!(diff(&[], &[]).is_empty());
    }
}

/// A link as compared: a relative link to a file counts from the document's folder, which is
/// not the same for the original and the saved copy (`../in/a.jpg`, `../saved/a.jpg`).
fn link_key(href: &str) -> String {
    match href.strip_prefix("../") {
        Some(rest) if !href.contains("://") => rest.split_once('/').map_or(rest, |(_, f)| f).to_string(),
        _ => href.to_string(),
    }
}

/// A bookmark's name as compared: LibreOffice names the bookmark of a comment's range with a
/// random number at each import (`__Annotation__412_2391474985____`).
fn bookmark_key(name: &str) -> String {
    match name.strip_prefix("__Annotation__") {
        Some(rest) => format!("__Annotation__{}", rest.split(['_', ' ']).next().unwrap_or("")) + &name[name.find("____").unwrap_or(name.len())..],
        None => name.to_string(),
    }
}
