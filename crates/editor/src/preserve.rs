//! What the Editor keeps without understanding it (openspec/changes/office-documents, design 2):
//! the original package (`Origin`), elements it does not model (`Foreign`, inline as the object
//! character U+FFFC or as a whole paragraph), and loose properties (`Residue`). Saved in the same
//! format, they go back as they came.

// The readers and writers (tasks 3–6) use all of it.
#![allow(dead_code)]

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::office::package::Package;

/// The formats with preservation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Odt,
    Docx,
}

/// The file a document was opened from: its format and every part with the original bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Origin {
    pub format: Format,
    pub package: Package,
}

/// What a preserved element is, for the marker's tip and the list in the status bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForeignKind {
    Comment,
    TrackedChange,
    Bookmark,
    Field,
    TextBox,
    Shape,
    Chart,
    Equation,
    Control,
    Other(String),
}

impl ForeignKind {
    /// The English name; the interface translates it.
    pub fn name(&self) -> &str {
        match self {
            ForeignKind::Comment => "Comment",
            ForeignKind::TrackedChange => "Tracked change",
            ForeignKind::Bookmark => "Bookmark",
            ForeignKind::Field => "Field",
            ForeignKind::TextBox => "Text box",
            ForeignKind::Shape => "Shape",
            ForeignKind::Chart => "Chart",
            ForeignKind::Equation => "Equation",
            ForeignKind::Control => "Form control",
            ForeignKind::Other(s) => s,
        }
    }
}

/// Which marker of a pair (comment range, bookmark, tracked change around text).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Start,
    End,
}

impl Edge {
    pub fn other(self) -> Edge {
        match self {
            Edge::Start => Edge::End,
            Edge::End => Edge::Start,
        }
    }
}

/// An element kept as raw XML. Inline it is the character U+FFFC with `CharStyle.foreign`; as a
/// block it is a paragraph with `ParaStyle.foreign`.
#[derive(Clone, Debug, PartialEq)]
pub struct Foreign {
    /// Unique in the program.
    pub id: u64,
    pub format: Format,
    pub kind: ForeignKind,
    /// The element exactly as it was (well-formed XML, its namespaces declared on the element
    /// or listed in `namespaces`).
    pub xml: String,
    /// Namespace declarations (prefix, URI) the fragment uses but does not carry itself.
    pub namespaces: Vec<(String, String)>,
    /// For a marker that opens or closes a range: the pair's id (shared by both) and the edge.
    pub pair: Option<(u64, Edge)>,
    /// Text it shows, if any (a field's last result), drawn in place of the marker.
    pub shown: Option<String>,
    /// The paragraphs inside it (a text box), for drawing.
    pub story: Option<Rc<crate::rich::Story>>,
    /// Width and height when it sits in the line like a letter (an ODF frame anchored
    /// `as-char`, a DOCX `wp:inline`); `None` when it floats or has no size (a marker).
    pub inline_size: Option<(f32, f32)>,
    /// Who wrote it, when the element itself does not say (a DOCX comment's reference: the
    /// author is in the comments part).
    pub author: Option<String>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// A fresh id for a `Foreign` or a pair.
pub fn next_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Foreign {
    /// The tip shown over its marker: what it is ("Comentário de Ana").
    pub fn tip(&self) -> String {
        use glove_config::tr;
        match &self.kind {
            ForeignKind::Comment => match self.author() {
                Some(a) => tr!("Comentário de {}", a),
                None => tr!("Comentário").to_string(),
            },
            ForeignKind::TrackedChange => match self.author() {
                Some(a) => tr!("Alteração de {}", a),
                None => tr!("Alteração controlada").to_string(),
            },
            ForeignKind::Bookmark => tr!("Indicador").to_string(),
            ForeignKind::Field => tr!("Campo").to_string(),
            ForeignKind::TextBox => tr!("Caixa de texto").to_string(),
            ForeignKind::Shape => tr!("Forma").to_string(),
            ForeignKind::Chart => tr!("Objeto").to_string(),
            ForeignKind::Equation => tr!("Equação").to_string(),
            ForeignKind::Control => tr!("Controle de formulário").to_string(),
            ForeignKind::Other(n) => tr!("Elemento “{}”", n),
        }
    }

    /// The author written in the element (`dc:creator`, `w:author`), if any.
    pub fn author(&self) -> Option<String> {
        if self.author.is_some() {
            return self.author.clone();
        }
        if let Some(i) = self.xml.find("w:author=\"") {
            let rest = &self.xml[i + 10..];
            return rest.find('"').map(|j| unescape(&rest[..j]));
        }
        let i = self.xml.find("<dc:creator>")? + 12;
        let j = self.xml[i..].find("</dc:creator>")?;
        Some(unescape(&self.xml[i..i + j]))
    }

    pub fn new(format: Format, kind: ForeignKind, xml: impl Into<String>) -> Foreign {
        Foreign { id: next_id(), format, kind, xml: xml.into(), namespaces: vec![], pair: None, shown: None, story: None, inline_size: None, author: None }
    }

    /// The two markers of a range: (start, end), sharing a pair id.
    pub fn pair(format: Format, kind: ForeignKind, start_xml: impl Into<String>, end_xml: impl Into<String>) -> (Rc<Foreign>, Rc<Foreign>) {
        let pid = next_id();
        let mut s = Foreign::new(format, kind.clone(), start_xml);
        s.pair = Some((pid, Edge::Start));
        let mut e = Foreign::new(format, kind, end_xml);
        e.pair = Some((pid, Edge::End));
        (Rc::new(s), Rc::new(e))
    }
}

/// Properties the Editor does not model, kept to be written back in the same element:
/// unknown children of `w:pPr`/`w:rPr` (raw XML) or unknown attributes of an ODF properties
/// element (name, value). Written only when the Editor has no property of the same name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residue {
    pub format: Option<Format>,
    /// Raw child elements (DOCX), in order.
    pub elements: Vec<String>,
    /// Attributes (ODF): qualified name and value.
    pub attrs: Vec<(String, String)>,
    /// The attributes the Editor reads, as the file wrote them (ODF): they go back in place of
    /// the Editor's spelling while they still say the same thing.
    pub orig: Vec<(String, String)>,
    /// A paragraph's (ODF): the characters its own style gave, and their residue; they go
    /// back on the paragraph, the rest of the text in spans.
    pub para_chars: Option<Rc<(crate::styles::CharProps, Option<Rc<Residue>>)>>,
    /// A paragraph's (ODF): `text:h` and its level, or `text:p` (`None`), under the named
    /// style it had; written the same while the style is the same.
    pub outline: Option<(Option<Rc<str>>, Option<u8>)>,
    /// A paragraph's (ODF) in a list with no label of its own: the list definition, the
    /// level and whether it is the list's header (else it goes on an item).
    pub in_list: Option<(u32, u8, bool)>,
    /// A paragraph's (ODF): the other attributes of its automatic style (its list style…).
    pub style_attrs: Vec<(String, String)>,
    /// A paragraph's (DOCX): its markup as read (with the range markers between paragraphs
    /// that came into it) and the paragraph's version then; written back as it was while the
    /// version is the same.
    pub src: Option<Rc<(u64, String)>>,
}

impl Residue {
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty() && self.attrs.is_empty()
    }
}

/// The five XML entities back to their characters.
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The kinds of preserved items in a document and how many of each, for the notice in the
/// status bar ("Comentários: 3"). A pair of markers counts once.
pub fn census(doc: &crate::rich::Doc) -> Vec<(ForeignKind, usize)> {
    let mut out: Vec<(ForeignKind, usize)> = Vec::new();
    let mut add = |k: &ForeignKind| match out.iter_mut().find(|(x, _)| x == k) {
        Some(e) => e.1 += 1,
        None => out.push((k.clone(), 1)),
    };
    for p in &doc.paras {
        if let Some(f) = &p.style.foreign {
            add(&f.kind);
        }
        for r in &p.runs {
            if let Some(f) = &r.style.foreign {
                // A Word comment counts by its reference; its range markers are extra.
                let docx_range = f.format == Format::Docx && f.kind == ForeignKind::Comment && f.pair.is_some();
                if f.pair.is_none_or(|(_, e)| e == Edge::Start) && !docx_range {
                    add(&f.kind);
                }
            }
        }
    }
    out
}

/// "Comentários: 3", in the interface's language.
pub fn census_line(kind: &ForeignKind, n: usize) -> String {
    use glove_config::tr;
    let name = match kind {
        ForeignKind::Comment => tr!("Comentários").to_string(),
        ForeignKind::TrackedChange => tr!("Alterações controladas").to_string(),
        ForeignKind::Bookmark => tr!("Indicadores").to_string(),
        ForeignKind::Field => tr!("Campos e sumários").to_string(),
        ForeignKind::TextBox => tr!("Caixas de texto").to_string(),
        ForeignKind::Shape => tr!("Formas").to_string(),
        ForeignKind::Chart => tr!("Objetos").to_string(),
        ForeignKind::Equation => tr!("Equações").to_string(),
        ForeignKind::Control => tr!("Controles de formulário").to_string(),
        ForeignKind::Other(n) => tr!("Elementos “{}”", n),
    };
    format!("{name}: {n}")
}
