//! A small XML tree for reading the documents: elements with their attributes and children,
//! text kept as it was. Names carry the usual prefix of their namespace (`text:p`, `w:p`)
//! whatever prefix the file used, so the readers match names without resolving namespaces.
//! An element can be written back as XML (an element the Editor keeps without understanding
//! it, `Foreign`).

use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};

use super::xml::{escape_attr, escape_text};

/// The usual prefix of each namespace the readers look at.
pub const KNOWN: &[(&str, &str)] = &[
    // OpenDocument
    ("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0"),
    ("style", "urn:oasis:names:tc:opendocument:xmlns:style:1.0"),
    ("text", "urn:oasis:names:tc:opendocument:xmlns:text:1.0"),
    ("table", "urn:oasis:names:tc:opendocument:xmlns:table:1.0"),
    ("draw", "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"),
    ("fo", "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"),
    ("xlink", "http://www.w3.org/1999/xlink"),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("meta", "urn:oasis:names:tc:opendocument:xmlns:meta:1.0"),
    ("number", "urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0"),
    ("svg", "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"),
    ("chart", "urn:oasis:names:tc:opendocument:xmlns:chart:1.0"),
    ("dr3d", "urn:oasis:names:tc:opendocument:xmlns:dr3d:1.0"),
    ("math", "http://www.w3.org/1998/Math/MathML"),
    ("form", "urn:oasis:names:tc:opendocument:xmlns:form:1.0"),
    ("script", "urn:oasis:names:tc:opendocument:xmlns:script:1.0"),
    ("config", "urn:oasis:names:tc:opendocument:xmlns:config:1.0"),
    ("manifest", "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"),
    ("loext", "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0"),
    ("officeooo", "http://openoffice.org/2009/office"),
    ("xhtml", "http://www.w3.org/1999/xhtml"),
    // Office Open XML (transitional, then strict: read with the same prefixes)
    ("w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
    ("r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
    ("wp", "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"),
    ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
    ("pic", "http://schemas.openxmlformats.org/drawingml/2006/picture"),
    ("m", "http://schemas.openxmlformats.org/officeDocument/2006/math"),
    ("mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"),
    ("v", "urn:schemas-microsoft-com:vml"),
    ("o", "urn:schemas-microsoft-com:office:office"),
    ("w10", "urn:schemas-microsoft-com:office:word"),
    ("w14", "http://schemas.microsoft.com/office/word/2010/wordml"),
    ("w15", "http://schemas.microsoft.com/office/word/2012/wordml"),
    ("wps", "http://schemas.microsoft.com/office/word/2010/wordprocessingShape"),
    ("wpg", "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"),
    ("cp", "http://schemas.openxmlformats.org/package/2006/metadata/core-properties"),
    ("dcterms", "http://purl.org/dc/terms/"),
    ("w", "http://purl.oclc.org/ooxml/wordprocessingml/main"),
    ("r", "http://purl.oclc.org/ooxml/officeDocument/relationships"),
    ("wp", "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing"),
    ("a", "http://purl.oclc.org/ooxml/drawingml/main"),
    ("pic", "http://purl.oclc.org/ooxml/drawingml/picture"),
    ("m", "http://purl.oclc.org/ooxml/officeDocument/math"),
];

/// The usual prefix of a namespace, if it is one the readers know.
pub fn prefix_of(uri: &str) -> Option<&'static str> {
    KNOWN.iter().find(|(_, u)| *u == uri).map(|(p, _)| *p)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Element {
    /// `prefix:local` with the usual prefix (or the file's, for an unknown namespace).
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

/// A parsed file: the root element and every namespace it declares (prefix as used in the
/// tree → URI).
#[derive(Clone, Debug, Default)]
pub struct Document {
    pub root: Element,
    pub ns: HashMap<String, String>,
}

impl Element {
    pub fn new(name: &str) -> Element {
        Element { name: name.into(), ..Default::default() }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// The local part of the name (`p` of `text:p`).
    pub fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }

    pub fn is(&self, name: &str) -> bool {
        self.name == name
    }

    /// The child elements.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.elements().filter(move |e| e.name == name)
    }

    /// The first element with this name at any depth (this one included).
    pub fn find(&self, name: &str) -> Option<&Element> {
        if self.name == name {
            return Some(self);
        }
        self.elements().find_map(|e| e.find(name))
    }

    /// All the text inside, in order.
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.text_into(&mut s);
        s
    }

    fn text_into(&self, s: &mut String) {
        for n in &self.children {
            match n {
                Node::Text(t) => s.push_str(t),
                Node::Element(e) => e.text_into(s),
            }
        }
    }

    /// The prefixes the element and everything inside use.
    pub fn prefixes(&self, out: &mut Vec<String>) {
        let mut add = |name: &str| {
            if let Some((p, _)) = name.split_once(':') {
                if p != "xml" && p != "xmlns" && !out.iter().any(|q| q == p) {
                    out.push(p.to_string());
                }
            }
        };
        add(&self.name);
        for (k, _) in &self.attrs {
            add(k);
        }
        for e in self.elements() {
            e.prefixes(out);
        }
    }

    /// The element as XML, with no namespace declarations.
    pub fn to_xml(&self) -> String {
        let mut s = String::new();
        self.write(&mut s, &[]);
        s
    }

    /// The element as XML, declaring on it the namespaces it uses (from `ns`), so that the
    /// fragment stands on its own.
    pub fn to_xml_ns(&self, ns: &HashMap<String, String>) -> String {
        let mut used = Vec::new();
        self.prefixes(&mut used);
        let decls: Vec<(String, String)> = used.into_iter().filter_map(|p| ns.get(&p).map(|u| (format!("xmlns:{p}"), u.clone()))).collect();
        let mut s = String::new();
        self.write(&mut s, &decls);
        s
    }

    fn write(&self, s: &mut String, extra: &[(String, String)]) {
        s.push('<');
        s.push_str(&self.name);
        for (k, v) in extra.iter().chain(&self.attrs) {
            s.push(' ');
            s.push_str(k);
            s.push_str("=\"");
            escape_attr(v, s);
            s.push('"');
        }
        if self.children.is_empty() {
            s.push_str("/>");
            return;
        }
        s.push('>');
        for n in &self.children {
            match n {
                Node::Text(t) => escape_text(t, s),
                Node::Element(e) => e.write(s, &[]),
            }
        }
        s.push_str("</");
        s.push_str(&self.name);
        s.push('>');
    }
}

/// Namespaces in scope while parsing: prefix in the file → URI, innermost last.
struct Scope {
    frames: Vec<Vec<(String, String)>>,
}

impl Scope {
    fn uri(&self, prefix: &str) -> Option<&str> {
        self.frames.iter().rev().flat_map(|f| f.iter().rev()).find(|(p, _)| p == prefix).map(|(_, u)| u.as_str())
    }

    /// The name with the usual prefix of its namespace.
    fn name(&self, raw: &str, element: bool) -> String {
        let (prefix, local) = match raw.split_once(':') {
            Some((p, l)) => (p, l),
            // No prefix: attributes have no namespace; elements are in the default one.
            None if !element => return raw.to_string(),
            None => ("", raw),
        };
        if prefix == "xml" {
            return raw.to_string();
        }
        match self.uri(prefix).and_then(prefix_of) {
            Some(p) => format!("{p}:{local}"),
            None => raw.to_string(),
        }
    }
}

fn start(e: &BytesStart, scope: &mut Scope, doc_ns: &mut HashMap<String, String>) -> Result<Element, String> {
    let mut decls = Vec::new();
    let mut raw = Vec::new();
    for a in e.attributes().with_checks(false) {
        let a = a.map_err(|e| e.to_string())?;
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let value = a.normalized_value(quick_xml::XmlVersion::Explicit1_0).map_err(|e| e.to_string())?.into_owned();
        if key == "xmlns" {
            decls.push((String::new(), value));
        } else if let Some(p) = key.strip_prefix("xmlns:") {
            decls.push((p.to_string(), value));
        } else {
            raw.push((key, value));
        }
    }
    for (p, u) in &decls {
        if !p.is_empty() {
            let used = prefix_of(u).map_or(p.clone(), |k| k.to_string());
            doc_ns.entry(used).or_insert_with(|| u.clone());
        }
    }
    scope.frames.push(decls);
    let name = scope.name(&String::from_utf8_lossy(e.name().as_ref()), true);
    let attrs = raw.into_iter().map(|(k, v)| (scope.name(&k, false), v)).collect();
    Ok(Element { name, attrs, children: Vec::new() })
}

/// How deep elements may nest.
pub const MAX_DEPTH: usize = 1000;

/// Parses a whole file.
pub fn parse(xml: &str) -> Result<Document, String> {
    let mut r = quick_xml::Reader::from_str(xml);
    let mut scope = Scope { frames: Vec::new() };
    let mut ns = HashMap::new();
    let mut stack: Vec<Element> = vec![Element::default()];
    let push_text = |stack: &mut Vec<Element>, t: &str| {
        let top = stack.last_mut().unwrap();
        if let Some(Node::Text(s)) = top.children.last_mut() {
            s.push_str(t);
        } else {
            top.children.push(Node::Text(t.to_string()));
        }
    };
    loop {
        match r.read_event().map_err(|e| format!("XML at {}: {e}", r.buffer_position()))? {
            Event::Start(e) => {
                // Deeper than any real document (a stress test with thousands of nested
                // tables): refused, as reading and dropping the tree would overflow the stack.
                if stack.len() > MAX_DEPTH {
                    return Err(format!("XML nested deeper than {MAX_DEPTH} elements"));
                }
                let el = start(&e, &mut scope, &mut ns)?;
                stack.push(el);
            }
            Event::Empty(e) => {
                let el = start(&e, &mut scope, &mut ns)?;
                scope.frames.pop();
                stack.last_mut().unwrap().children.push(Node::Element(el));
            }
            Event::End(_) => {
                scope.frames.pop();
                let el = stack.pop().ok_or("unbalanced XML")?;
                stack.last_mut().ok_or("unbalanced XML")?.children.push(Node::Element(el));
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
                        other => return Err(format!("unknown entity &{other};")),
                    },
                };
                push_text(&mut stack, &s);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err("XML ends inside an element".into());
    }
    let top = stack.pop().unwrap();
    let root = top.children.into_iter().find_map(|n| match n {
        Node::Element(e) => Some(e),
        Node::Text(_) => None,
    });
    Ok(Document { root: root.ok_or("no root element")?, ns })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_get_the_usual_prefix() {
        let xml = r#"<?xml version="1.0"?><o:document-content xmlns:o="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:x="urn:example"><o:body><t:p t:style-name="P1">a &amp; <t:s t:c="2"/>b&#233;</t:p><x:thing x:k="v"/></o:body></o:document-content>"#;
        let d = parse(xml).unwrap();
        assert_eq!(d.root.name, "office:document-content");
        let p = d.root.find("text:p").unwrap();
        assert_eq!(p.attr("text:style-name"), Some("P1"));
        assert_eq!(p.text(), "a & bé");
        assert_eq!(p.child("text:s").unwrap().attr("text:c"), Some("2"));
        // An unknown namespace keeps the file's prefix and goes back with its declaration.
        let thing = d.root.find("x:thing").unwrap();
        assert_eq!(thing.to_xml_ns(&d.ns), r#"<x:thing xmlns:x="urn:example" x:k="v"/>"#);
        assert_eq!(p.to_xml_ns(&d.ns), r#"<text:p xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" text:style-name="P1">a &amp; <text:s text:c="2"/>bé</text:p>"#);
    }

    #[test]
    fn broken_xml_is_an_error() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("").is_err());
        assert!(parse("<a>&nope;</a>").is_err());
    }
}
