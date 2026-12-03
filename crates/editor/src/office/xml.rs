//! Writing XML: elements, attributes and text with correct escaping, and characters XML 1.0
//! cannot carry left out (a document never fails to open over a stray control character).

/// Text content: `&`, `<` and `>` escaped; characters not allowed in XML 1.0 dropped.
pub fn escape_text(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if allowed(c) => out.push(c),
            _ => {}
        }
    }
}

/// An attribute value in double quotes: also `"`, and tab and newline kept as references
/// (attribute normalization would turn them into spaces).
pub fn escape_attr(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c if allowed(c) => out.push(c),
            _ => {}
        }
    }
}

/// XML 1.0 Char: #x9 | #xA | #xD | [#x20-#xD7FF] | [#xE000-#xFFFD] | [#x10000-#x10FFFF].
pub fn allowed(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

/// A streaming XML writer. Start tags stay open until content or the end comes, so an element
/// with no content is written as `<a/>`.
pub struct XmlWriter {
    out: String,
    stack: Vec<String>,
    open: bool,
}

impl Default for XmlWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl XmlWriter {
    /// A document with the XML declaration (UTF-8, standalone like Word and LibreOffice write).
    pub fn new() -> Self {
        XmlWriter { out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"), stack: vec![], open: false }
    }

    /// A fragment, without declaration.
    pub fn fragment() -> Self {
        XmlWriter { out: String::new(), stack: vec![], open: false }
    }

    fn close_start(&mut self) {
        if self.open {
            self.out.push('>');
            self.open = false;
        }
    }

    pub fn start(&mut self, name: &str) -> &mut Self {
        self.close_start();
        self.out.push('<');
        self.out.push_str(name);
        self.stack.push(name.to_string());
        self.open = true;
        self
    }

    /// An attribute of the element just started.
    pub fn attr(&mut self, name: &str, value: &str) -> &mut Self {
        debug_assert!(self.open, "attribute {name} outside a start tag");
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        escape_attr(value, &mut self.out);
        self.out.push('"');
        self
    }

    pub fn attrs(&mut self, list: &[(&str, &str)]) -> &mut Self {
        for (k, v) in list {
            self.attr(k, v);
        }
        self
    }

    pub fn text(&mut self, t: &str) -> &mut Self {
        if t.is_empty() {
            return self;
        }
        self.close_start();
        escape_text(t, &mut self.out);
        self
    }

    /// Markup copied as it is (preserved fragments, already well-formed).
    pub fn raw(&mut self, xml: &str) -> &mut Self {
        self.close_start();
        self.out.push_str(xml);
        self
    }

    pub fn end(&mut self) -> &mut Self {
        let name = self.stack.pop().expect("end without start");
        if self.open {
            self.out.push_str("/>");
            self.open = false;
        } else {
            self.out.push_str("</");
            self.out.push_str(&name);
            self.out.push('>');
        }
        self
    }

    /// `<name a="v"/>` in one call.
    pub fn empty(&mut self, name: &str, attrs: &[(&str, &str)]) -> &mut Self {
        self.start(name).attrs(attrs).end()
    }

    /// `<name a="v">text</name>` in one call.
    pub fn leaf(&mut self, name: &str, attrs: &[(&str, &str)], text: &str) -> &mut Self {
        self.start(name).attrs(attrs).text(text).end()
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn finish(mut self) -> String {
        while !self.stack.is_empty() {
            self.end();
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        let mut s = String::new();
        escape_text("a < b & c > d \"e\" 'f'\u{1}\u{FFFE}ç", &mut s);
        assert_eq!(s, "a &lt; b &amp; c &gt; d \"e\" 'f'ç");
        let mut a = String::new();
        escape_attr("x\"y\tz\n&", &mut a);
        assert_eq!(a, "x&quot;y&#9;z&#10;&amp;");
    }

    #[test]
    fn writer_nesting() {
        let mut w = XmlWriter::fragment();
        w.start("w:p").start("w:r").empty("w:b", &[]).leaf("w:t", &[("xml:space", "preserve")], " a&b ").end().end();
        assert_eq!(w.finish(), r#"<w:p><w:r><w:b/><w:t xml:space="preserve"> a&amp;b </w:t></w:r></w:p>"#);
        let mut w = XmlWriter::new();
        w.start("root").attr("v", "1<2");
        let out = w.finish();
        assert!(out.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"));
        assert!(out.ends_with(r#"<root v="1&lt;2"/>"#));
    }

    #[test]
    fn written_xml_parses_back() {
        let mut w = XmlWriter::new();
        w.start("a").attr("t", "tab\there\n\"q\"").text("x < y & \u{0}z").end();
        let xml = w.finish();
        let mut r = quick_xml::Reader::from_str(&xml);
        let mut text = String::new();
        let mut attr = String::new();
        loop {
            match r.read_event().unwrap() {
                quick_xml::events::Event::Start(e) => {
                    attr = e.attributes().next().unwrap().unwrap().normalized_value(quick_xml::XmlVersion::Explicit1_0).unwrap().into_owned();
                }
                quick_xml::events::Event::Text(t) => text.push_str(&t.xml10_content().unwrap()),
                quick_xml::events::Event::GeneralRef(g) => {
                    let s = match g.decode().unwrap().as_ref() {
                        "lt" => "<",
                        "amp" => "&",
                        _ => "?",
                    };
                    text.push_str(s);
                }
                quick_xml::events::Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(text.trim_start(), "x < y & z");
        assert_eq!(attr, "tab\there\n\"q\"");
    }
}
