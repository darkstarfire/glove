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
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// A fresh id for a `Foreign` or a pair.
pub fn next_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Foreign {
    pub fn new(format: Format, kind: ForeignKind, xml: impl Into<String>) -> Foreign {
        Foreign { id: next_id(), format, kind, xml: xml.into(), namespaces: vec![], pair: None, shown: None, story: None }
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
}

impl Residue {
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty() && self.attrs.is_empty()
    }
}
