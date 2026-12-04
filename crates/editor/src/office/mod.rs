//! OpenDocument Text and Office Open XML documents (openspec/changes/office-documents): the
//! parts both formats share. `package` reads and writes the zip with its parts, relationships,
//! content types and manifest; `xml` writes XML with correct escaping; `units` converts between
//! the formats' units and the Editor's points.

// Parts are used as the readers and writers arrive (tasks 3–6).
#![allow(dead_code)]

pub mod dom;
pub mod package;
pub mod convert;
pub mod units;
pub mod xml;
