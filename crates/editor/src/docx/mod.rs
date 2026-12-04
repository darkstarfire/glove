//! Word documents, Office Open XML (openspec/changes/office-documents, group 5): reading a
//! `.docx` (or `.dotx`, `.docm`, `.dotm`) package into a `Doc`, keeping the package for saving
//! back in the same format.
//!
//! The parts are found by their relationships and content types, never by their names: the
//! package relationship `officeDocument` gives the main part, and its relationships give the
//! styles, numbering, theme, notes, headers and footers.

pub(crate) mod body;
mod numbering;
mod props;
mod styles;
mod write;

pub use write::write;

use std::rc::Rc;

use crate::office::dom::{self, Element};
use crate::office::package::{read_rels, rels_name, resolve, ContentTypes, Package, PackageError, Rel};
use crate::preserve::{Format, Origin};
use crate::rich::{Doc, DocProps};

pub use crate::odt::OpenError;

/// The main part's content types: a document, a template, and both with macros.
const MAIN_DOCUMENT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const MAIN_TEMPLATE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml";
const MAIN_MACROS: &str = "application/vnd.ms-word.document.macroEnabled.main+xml";
const MAIN_TEMPLATE_MACROS: &str = "application/vnd.ms-word.template.macroEnabledTemplate.main+xml";

/// Relationship types, transitional and strict, by their last segment.
fn rel_is(r: &Rel, kind: &str) -> bool {
    r.kind.rsplit('/').next() == Some(kind) && !r.external
}

/// What kind of Word file the main part says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// A template (`.dotx`, `.dotm`): opens as a new document.
    pub template: bool,
    /// With macros (`.docm`, `.dotm`): they stay in the package and never run.
    pub macros: bool,
    /// Strict Open XML: the Editor reads it but saves it under a new name only.
    pub strict: bool,
}

/// Whether the bytes look like an Office Open XML package with a Word document, or a Word
/// file protected with a password (an OLE file with the encryption streams).
pub fn sniff(bytes: &[u8]) -> bool {
    if is_encrypted(bytes) {
        return true;
    }
    let head = &bytes[..bytes.len().min(4096)];
    bytes.starts_with(b"PK") && head.windows(19).any(|w| w == b"[Content_Types].xml") && bytes.windows(5).any(|w| w == b"word/")
}

/// A password-protected Word document is an OLE compound file holding `EncryptionInfo`.
fn is_encrypted(bytes: &[u8]) -> bool {
    const OLE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    const INFO: &[u8] = b"E\0n\0c\0r\0y\0p\0t\0i\0o\0n\0I\0n\0f\0o\0";
    bytes.starts_with(OLE) && bytes.windows(INFO.len()).any(|w| w == INFO)
}

fn parse(pkg: &Package, name: &str) -> Result<Option<dom::Document>, OpenError> {
    match pkg.data(name) {
        None => Ok(None),
        Some(b) => {
            let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
            let s = std::str::from_utf8(b).map_err(|_| OpenError::Damaged(format!("{name}: not UTF-8")))?;
            dom::parse(s).map(Some).map_err(|e| OpenError::Damaged(format!("{name}: {e}")))
        }
    }
}

/// The Word version the document is laid out as (`w:compatSetting` "compatibilityMode"): 15
/// for Word 2013 and later, 14 and 12 for Word 2010 and 2007; 11 for an older file or one that
/// does not say.
pub fn compat_mode(pkg: &Package, main: &str) -> u32 {
    compat(pkg, main).mode
}

/// What a Word document's settings say about its layout.
pub struct Compat {
    pub mode: u32,
    /// `w:doNotUseHTMLParagraphAutoSpacing`: the spaces between paragraphs add up.
    pub add_spacing: bool,
    /// `w:adjustLineHeightInTable`: lines in tables follow the document grid.
    pub grid_in_tables: bool,
    /// `w:footnotePr/w:numRestart="eachPage"`: footnotes numbered again on each page.
    pub notes_per_page: bool,
}

pub fn compat(pkg: &Package, main: &str) -> Compat {
    let mut c = Compat { mode: 11, add_spacing: false, grid_in_tables: false, notes_per_page: false };
    let Some(part) = rels_of(pkg, main).iter().find(|r| rel_is(r, "settings")).map(|r| crate::office::package::resolve(main, &r.target)) else { return c };
    let Some(d) = pkg.text(&part).and_then(|x| crate::office::dom::parse(x.trim_start_matches('\u{FEFF}')).ok()) else { return c };
    c.notes_per_page = restarts_each_page(&d.root);
    if let Some(x) = d.root.child("w:compat") {
        c.mode = x.children_named("w:compatSetting").find(|s| s.attr("w:name") == Some("compatibilityMode")).and_then(|s| s.attr("w:val")).and_then(|v| v.parse().ok()).unwrap_or(11);
        c.add_spacing = x.child("w:doNotUseHTMLParagraphAutoSpacing").is_some();
        c.grid_in_tables = x.child("w:adjustLineHeightInTable").is_some();
    }
    c
}

/// A `w:footnotePr` under `el` numbers footnotes again on each page.
fn restarts_each_page(el: &crate::office::dom::Element) -> bool {
    el.child("w:footnotePr").and_then(|f| f.child("w:numRestart")).and_then(|r| r.attr("w:val")) == Some("eachPage")
}

fn rels_of(pkg: &Package, part: &str) -> Vec<Rel> {
    pkg.text(&rels_name(part)).and_then(|x| read_rels(x).ok()).unwrap_or_default()
}

pub fn read(bytes: &[u8]) -> Result<Doc, OpenError> {
    if is_encrypted(bytes) {
        return Err(OpenError::Encrypted);
    }
    read_package(Package::read(bytes).map_err(|e| match e {
        PackageError::NotZip => OpenError::NotDocument,
        PackageError::Damaged(m) => OpenError::Damaged(m),
        PackageError::Encrypted => OpenError::Encrypted,
    })?)
}

/// The main part of the package and what kind of Word file it is.
pub fn main_part(pkg: &Package) -> Result<(String, Kind), OpenError> {
    let types = pkg.text("[Content_Types].xml").ok_or(OpenError::NotDocument).and_then(|x| ContentTypes::read(x).map_err(OpenError::Damaged))?;
    let rels = rels_of(pkg, "");
    let main = rels.iter().find(|r| rel_is(r, "officeDocument")).map(|r| resolve("", &r.target)).ok_or(OpenError::NotDocument)?;
    if !pkg.has(&main) {
        return Err(OpenError::Damaged(format!("{main} is missing")));
    }
    let strict = rels.iter().any(|r| rel_is(r, "officeDocument") && r.kind.starts_with("http://purl.oclc.org/"));
    let kind = match types.of(&main) {
        Some(MAIN_DOCUMENT) => Kind { template: false, macros: false, strict },
        Some(MAIN_TEMPLATE) => Kind { template: true, macros: false, strict },
        Some(MAIN_MACROS) => Kind { template: false, macros: true, strict },
        Some(MAIN_TEMPLATE_MACROS) => Kind { template: true, macros: true, strict },
        // Strict packages may give the main part a generic type; the root element decides.
        _ if strict => Kind { template: false, macros: false, strict },
        _ => return Err(OpenError::NotDocument),
    };
    Ok((main, kind))
}

/// The kind of Word file a document came from, if it came from one.
pub fn kind_of(doc: &Doc) -> Option<Kind> {
    let o = doc.origin.as_ref().filter(|o| o.format == Format::Docx)?;
    main_part(&o.package).ok().map(|(_, k)| k)
}

/// A document from a package already read (the writer reads its origin again this way).
pub fn read_package(pkg: Package) -> Result<Doc, OpenError> {
    let (main, _) = main_part(&pkg)?;
    let doc = parse(&pkg, &main)?.ok_or(OpenError::NotDocument)?;
    if !doc.root.is("w:document") {
        return Err(OpenError::NotDocument);
    }
    let body_el = doc.root.child("w:body").ok_or(OpenError::NotDocument)?;
    let rels = rels_of(&pkg, &main);
    let part_of = |kind: &str| rels.iter().find(|r| rel_is(r, kind)).map(|r| resolve(&main, &r.target));
    let theme = part_of("theme").map(|p| parse(&pkg, &p)).transpose()?.flatten();
    let styles_doc = part_of("styles").map(|p| parse(&pkg, &p)).transpose()?.flatten();
    let numbering_doc = part_of("numbering").map(|p| parse(&pkg, &p)).transpose()?.flatten();
    let theme = styles::Theme::read(theme.as_ref().map(|d| &d.root));
    let mut st = styles::Styles::read(styles_doc.as_ref().map(|d| &d.root), theme);
    st.numbering = numbering::Numbering::read(numbering_doc.as_ref().map(|d| &d.root), &st);

    let mut ns = doc.ns.clone();
    for d in [&styles_doc, &numbering_doc].into_iter().flatten() {
        for (k, v) in &d.ns {
            ns.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    let mut r = body::Reader::new(&st, &pkg, &main, &rels, &ns);
    for (kind, endnote) in [("footnotes", false), ("endnotes", true)] {
        if let Some(p) = part_of(kind) {
            if let Some(d) = parse(&pkg, &p)? {
                r.notes_part(&d.root, &p, endnote);
            }
        }
    }
    if let Some(p) = part_of("comments") {
        if let Some(d) = parse(&pkg, &p)? {
            r.comments_part(&d.root, &p);
        }
    }
    let (paras, last) = r.body(body_el)?;
    let mut d = Doc::from_paras(paras);
    d.notes = std::mem::take(&mut r.notes);
    d.tables = std::mem::take(&mut r.tables);
    d.even_odd = r.even_odd;
    d.page = last.page.clone();
    d.background = doc.root.child("w:background").and_then(|b| props::color_of(b, &st.theme, "w:color"));
    // The settings', or the last section's (where Word writes it too).
    d.notes_per_page = compat(&pkg, &main).notes_per_page || body_el.child("w:sectPr").is_some_and(restarts_each_page);
    d.title_page = last.title_page;
    d.section = last;
    d.lists = st.numbering.lists();
    d.styles = st.sheet.clone();
    d.props = doc_props(&pkg)?;
    d.origin = Some(Rc::new(Origin { format: Format::Docx, package: pkg }));
    d.modified = false;
    Ok(d)
}

/// `docProps/core.xml` (title, author, dates) and `docProps/custom.xml` (the user's own),
/// found by the package relationships.
fn doc_props(pkg: &Package) -> Result<DocProps, OpenError> {
    let rels = rels_of(pkg, "");
    let mut p = DocProps::default();
    if let Some(core) = rels.iter().find(|r| rel_is(r, "core-properties")).map(|r| resolve("", &r.target)) {
        if let Some(d) = parse(pkg, &core)? {
            let t = |n: &str| d.root.child(n).map(|e| e.text()).unwrap_or_default();
            p.title = t("dc:title");
            p.subject = t("dc:subject");
            p.creator = t("dc:creator");
            p.keywords = t("cp:keywords");
            p.description = t("dc:description");
            p.created = t("dcterms:created");
            p.modified = t("dcterms:modified");
        }
    }
    if let Some(custom) = rels.iter().find(|r| rel_is(r, "custom-properties")).map(|r| resolve("", &r.target)) {
        if let Some(d) = parse(pkg, &custom)? {
            for e in d.root.elements() {
                if let Some(name) = e.attr("name") {
                    let v = e.elements().next().map(Element::text).unwrap_or_default();
                    p.other.push((name.to_string(), v));
                }
            }
        }
    }
    Ok(p)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod corpus {
    /// Reads every `.docx` under `tests/docs` and the corpus cache, and lists what fails.
    /// `cargo test docx::corpus -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn read_all() {
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let mut files = Vec::new();
        for dir in [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/docs"), home.join(".cache/glove/docs-corpus")] {
            walk(&dir, &mut files);
        }
        files.sort();
        let (mut ok, mut bad) = (0, 0);
        for f in &files {
            let bytes = std::fs::read(f).unwrap();
            if std::env::var_os("DOCX_TRACE").is_some() {
                eprintln!("reading {}", f.display());
            }
            let t = std::time::Instant::now();
            match std::panic::catch_unwind(|| super::read(&bytes).map(|d| d.paras.len())) {
                Ok(Ok(n)) => {
                    ok += 1;
                    if t.elapsed().as_millis() > 500 {
                        println!("slow {} ms {} ({n} paragraphs)", t.elapsed().as_millis(), f.display());
                    }
                }
                Ok(Err(e)) => {
                    bad += 1;
                    println!("error {}: {e:?}", f.display());
                }
                Err(_) => {
                    bad += 1;
                    println!("PANIC {}", f.display());
                }
            }
        }
        println!("{ok} read, {bad} failed");
    }

    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "docx" || x == "dotx" || x == "docm") {
                out.push(p);
            }
        }
    }
}
