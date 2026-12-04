//! OpenDocument Text (openspec/changes/office-documents, group 3): reading a `.odt` (or
//! `.ott`) package into a `Doc`, keeping the package for saving back in the same format.

mod body;
mod props;
mod styles;
pub(crate) mod write;

pub use write::write;

use std::rc::Rc;

use crate::office::dom::{self, Element};
use crate::office::package::{Package, PackageError};
use crate::preserve::{Format, Origin};
use crate::rich::{Doc, DocProps};

/// Why a file could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// Cut short, or a part that is not well-formed XML.
    Damaged(String),
    /// Protected with a password.
    Encrypted,
    /// Not an OpenDocument text (a spreadsheet, a presentation, another zip).
    NotDocument,
}

impl From<PackageError> for OpenError {
    fn from(e: PackageError) -> OpenError {
        match e {
            PackageError::NotZip => OpenError::NotDocument,
            PackageError::Damaged(m) => OpenError::Damaged(m),
            PackageError::Encrypted => OpenError::Encrypted,
        }
    }
}

const MIME_TEXT: &str = "application/vnd.oasis.opendocument.text";
const MIME_TEMPLATE: &str = "application/vnd.oasis.opendocument.text-template";

/// Whether the bytes look like an OpenDocument package (the `mimetype` entry comes first, so
/// its value is near the start of the zip).
pub fn sniff(bytes: &[u8]) -> bool {
    const NEEDLE: &[u8] = b"application/vnd.oasis.opendocument.text";
    bytes.starts_with(b"PK") && bytes[..bytes.len().min(200)].windows(NEEDLE.len()).any(|w| w == NEEDLE)
}

fn parse(pkg: &Package, name: &str) -> Result<Option<dom::Document>, OpenError> {
    match pkg.data(name) {
        None => Ok(None),
        Some(b) => {
            let s = std::str::from_utf8(b).map_err(|_| OpenError::Damaged(format!("{name}: not UTF-8")))?;
            dom::parse(s).map(Some).map_err(|e| OpenError::Damaged(format!("{name}: {e}")))
        }
    }
}

pub fn read(bytes: &[u8]) -> Result<Doc, OpenError> {
    read_package(Package::read(bytes)?)
}

/// A document from a package already read (the writer reads its origin again this way).
pub fn read_package(pkg: Package) -> Result<Doc, OpenError> {
    let mime = pkg.text("mimetype").map(str::trim);
    match mime {
        Some(MIME_TEXT | MIME_TEMPLATE) => {}
        Some(_) => return Err(OpenError::NotDocument),
        // No `mimetype`: a text document only if the manifest says so.
        None => {
            let ok = pkg.text("META-INF/manifest.xml").is_some_and(|m| m.contains(MIME_TEXT));
            if !ok {
                return Err(OpenError::NotDocument);
            }
        }
    }
    if let Some(m) = parse(&pkg, "META-INF/manifest.xml")? {
        if m.root.find("manifest:encryption-data").is_some() {
            return Err(OpenError::Encrypted);
        }
    }
    let content = parse(&pkg, "content.xml")?.ok_or_else(|| OpenError::Damaged("content.xml is missing".into()))?;
    let styles_doc = parse(&pkg, "styles.xml")?;
    let st = styles::Styles::read(styles_doc.as_ref().map(|d| &d.root), &content.root);
    let text = content.root.child("office:body").and_then(|b| b.child("office:text")).ok_or(OpenError::NotDocument)?;

    let mut ns = content.ns.clone();
    if let Some(s) = &styles_doc {
        for (k, v) in &s.ns {
            ns.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    let mut r = body::Reader::new(&st, &pkg, &ns);
    let (paras, last) = r.body(text);
    let mut d = Doc::from_paras(paras);
    d.notes = std::mem::take(&mut r.notes);
    d.tables = std::mem::take(&mut r.tables);
    d.even_odd = r.even_odd;
    d.page = last.page.clone();
    // Footnotes numbered again on each page (`text:notes-configuration`).
    d.notes_per_page = styles_doc.as_ref().and_then(|s| s.root.child("office:styles")).is_some_and(|o| {
        o.children_named("text:notes-configuration").any(|c| c.attr("text:note-class") != Some("endnote") && c.attr("text:start-numbering-at") == Some("page"))
    });
    d.background = last.name.as_deref().and_then(|n| st.master(n)).and_then(|m| st.layout_of(m).background);
    d.title_page = last.title_page;
    d.section = last;
    let mut lists: Vec<_> = st.lists.values().cloned().chain(st.outline.clone()).collect();
    lists.sort_by_key(|l| l.id);
    d.lists = lists;
    d.styles = st.sheet.clone();
    if let Some(m) = parse(&pkg, "meta.xml")? {
        if let Some(meta) = m.root.child("office:meta") {
            d.props = doc_props(meta);
        }
    }
    d.origin = Some(Rc::new(Origin { format: Format::Odt, package: pkg }));
    d.modified = false;
    Ok(d)
}

/// `office:meta` to title, author, dates.
fn doc_props(meta: &Element) -> DocProps {
    let t = |n: &str| meta.child(n).map(|e| e.text()).unwrap_or_default();
    let keywords: Vec<String> = meta.children_named("meta:keyword").map(|e| e.text()).collect();
    DocProps {
        title: t("dc:title"),
        subject: t("dc:subject"),
        creator: if meta.child("meta:initial-creator").is_some() { t("meta:initial-creator") } else { t("dc:creator") },
        keywords: keywords.join(", "),
        description: t("dc:description"),
        created: t("meta:creation-date"),
        modified: t("dc:date"),
        other: meta.children_named("meta:user-defined").map(|e| (e.attr("meta:name").unwrap_or_default().to_string(), e.text())).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::office::package::Part;

    fn package(content: &str, meta: Option<&str>, manifest_extra: &str) -> Vec<u8> {
        let mut pkg = Package { parts: vec![Part { name: "mimetype".into(), data: MIME_TEXT.as_bytes().to_vec(), compressed: false }] };
        pkg.set("content.xml", content.as_bytes().to_vec());
        if let Some(m) = meta {
            pkg.set("meta.xml", m.as_bytes().to_vec());
        }
        let manifest = format!(r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="{MIME_TEXT}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml">{manifest_extra}</manifest:file-entry></manifest:manifest>"#);
        pkg.set("META-INF/manifest.xml", manifest.into_bytes());
        pkg.write(true).unwrap()
    }

    const CONTENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3"><office:body><office:text><text:p>Olá   <text:s text:c="2"/>mundo</text:p><text:h text:outline-level="1">Título</text:h></office:text></office:body></office:document-content>"#;

    #[test]
    fn reads_text_and_title() {
        let meta = r#"<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0"><office:meta><dc:title>Relatório</dc:title><meta:initial-creator>Ana</meta:initial-creator></office:meta></office:document-meta>"#;
        let bytes = package(CONTENT, Some(meta), "");
        assert!(sniff(&bytes));
        let d = read(&bytes).unwrap();
        assert_eq!(d.paras[0].text, "Olá   mundo");
        assert_eq!(d.paras[1].text, "Título");
        assert_eq!(d.props.title, "Relatório");
        assert_eq!(d.props.creator, "Ana");
        assert!(d.origin.as_ref().is_some_and(|o| o.format == Format::Odt));
    }

    #[test]
    fn cut_file_is_damaged() {
        let bytes = package(CONTENT, None, "");
        let cut = &bytes[..bytes.len() / 2];
        assert!(matches!(read(cut), Err(OpenError::Damaged(_))));
        let broken = package("<office:document-content><office:body>", None, "");
        assert!(matches!(read(&broken), Err(OpenError::Damaged(_))));
    }

    #[test]
    fn encrypted_file_is_refused() {
        let enc = r#"<manifest:encryption-data manifest:checksum-type="SHA1/1K" manifest:checksum="x"/>"#;
        let bytes = package(CONTENT, None, enc);
        assert!(matches!(read(&bytes), Err(OpenError::Encrypted)));
    }
}

#[cfg(test)]
mod corpus {
    /// Reads every `.odt` under `tests/docs` and the corpus cache, and lists what fails.
    /// `cargo test odt::corpus -- --ignored --nocapture`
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
            match std::panic::catch_unwind(|| super::read(&bytes).map(|d| d.paras.len())) {
                Ok(Ok(_)) => {
                    ok += 1;
                    if let Some(dir) = std::env::var_os("ODT_DUMP") {
                        let d = super::read(&bytes).unwrap();
                        let name = f.with_extension("txt");
                        let _ = std::fs::write(std::path::Path::new(&dir).join(name.file_name().unwrap()), d.plain_text());
                    }
                }
                Ok(Err(e)) => {
                    bad += 1;
                    println!("ERR {}: {e:?}", f.display());
                }
                Err(_) => {
                    bad += 1;
                    println!("PANIC {}", f.display());
                }
            }
        }
        println!("{ok} read, {bad} failed of {}", files.len());
    }

    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "odt") {
                out.push(p);
            }
        }
    }
}

/// The own documents (`tests/docs`, made by LibreOffice from `tests/docs/src/*.fodt`): the
/// effective properties read match what the sources say.
#[cfg(test)]
mod fixtures {
    use crate::rich::{Align, Doc, Role, SectionStart};

    fn open(name: &str) -> Doc {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs").join(name);
        super::read(&std::fs::read(p).unwrap()).unwrap()
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.15
    }

    fn para<'d>(d: &'d Doc, start: &str) -> &'d crate::rich::Para {
        d.paras.iter().find(|p| p.text.starts_with(start)).unwrap_or_else(|| panic!("no paragraph {start:?}"))
    }

    const CM: f32 = 72.0 / 2.54;

    #[test]
    fn paragraph_styles() {
        let d = open("01-paragraph-styles.odt");
        // Page: A4, 2 cm margins.
        assert!(near(d.page.width, 21.001 * CM) && near(d.page.height, 29.7 * CM));
        assert!(near(d.page.margin_left, 2.0 * CM) && near(d.page.margin_top, 2.0 * CM));
        // Title: Heading (Liberation Sans) at 28 pt bold, centred.
        let t = para(&d, "Documento de teste");
        let c = &t.runs[0].style;
        assert_eq!((c.family.as_str(), c.size, c.bold, t.style.align), ("Liberation Sans", 28.0, true, Align::Center));
        assert_eq!(t.style.role, Role::Title);
        // Heading 1: 130% of 14 pt, bold, kept with the next.
        let h = para(&d, "Título 1");
        assert!(near(h.runs[0].style.size, 18.2) && h.runs[0].style.bold && h.style.keep_next);
        assert_eq!(h.style.role, Role::Chapter);
        // Text body: 0.247 cm after, 115% lines, Liberation Serif 12 pt (the default).
        let b = para(&d, "O Glove guarda");
        assert!(near(b.style.space_after, 0.247 * CM) && near(b.style.line_spacing, 1.15));
        assert_eq!((b.runs[0].style.family.as_str(), b.runs[0].style.size), ("Liberation Serif", 12.0));
        assert_eq!((b.style.widows, b.style.orphans), (2, 2));
        // A style based on Quote: its indents and italic, and its own colour.
        if let Some(q) = d.paras.iter().find(|p| p.style.style.as_deref() == Some("Destaque")) {
            assert!(near(q.style.left_indent, 1.0 * CM) && q.runs[0].style.italic);
            assert_eq!(q.runs[0].style.color, [0xc9, 0x21, 0x1e, 255]);
        }
        // Named styles kept with inheritance.
        let s = d.styles.get("Destaque").expect("style Destaque");
        assert_eq!(s.based_on.as_deref(), Some("Quote"));
    }

    #[test]
    fn sections_and_columns() {
        let d = open("12-sections-columns.odt");
        let secs = d.sections();
        assert_eq!(secs.len(), 3, "one column, two columns, one again");
        assert_eq!(secs[0].columns.count, 1);
        assert_eq!((secs[1].columns.count, secs[1].start), (2, SectionStart::Continuous));
        assert!(near(secs[1].columns.gap, 0.8 * CM) && secs[1].columns.separator);
        assert_eq!((secs[2].columns.count, secs[2].start), (1, SectionStart::Continuous));
        let end = d.paras.iter().position(|p| p.style.section_end.is_some()).unwrap();
        assert!(d.paras[end + 1].text.starts_with("1. O Glove"));
    }

    #[test]
    fn page_orientation() {
        let d = open("13-page-orientation.odt");
        let secs = d.sections();
        assert_eq!(secs.len(), 2);
        assert!(secs[0].page.width < secs[0].page.height);
        assert!(near(secs[1].page.width, 29.7 * CM) && near(secs[1].page.height, 21.001 * CM));
        assert_eq!(secs[1].start, SectionStart::NewPage);
        assert!(para(&d, "Página paisagem").style.section_end.is_none());
        assert!(para(&d, "Página retrato").style.section_end.is_some());
    }

    /// The style of the run holding `word`.
    fn style_at<'d>(p: &'d crate::rich::Para, word: &str) -> &'d crate::rich::CharStyle {
        let at = p.text.find(word).unwrap_or_else(|| panic!("no {word:?}"));
        let mut pos = 0;
        for r in &p.runs {
            if at < pos + r.len {
                return &r.style;
            }
            pos += r.len;
        }
        panic!("no run at {at}")
    }

    #[test]
    fn character_formatting() {
        let d = open("02-character-formatting.odt");
        let p = &d.paras[0];
        assert!(style_at(p, "negrito").bold && !style_at(p, "Texto").bold);
        assert!(style_at(p, "itálico").italic);
        assert!(style_at(p, "sublinhado").underline);
        assert!(style_at(p, "riscado").strike);
        assert!(style_at(p, "2, H").script > 0);
        assert!(style_at(p, "2O").script < 0);
        assert_eq!(style_at(p, "vermelho").color, [0xc9, 0x21, 0x1e, 255]);
        assert_eq!(style_at(p, "marca-texto").highlight, Some([0xff, 0xff, 0x00, 255]));
        let mono = style_at(p, "Liberation Mono");
        assert_eq!((mono.family.as_str(), mono.size), ("Liberation Mono", 9.0));
        assert!(style_at(p, "versalete").small_caps);
        assert!(near(style_at(p, "espaçado").spacing, 0.0398 * 72.0));
        assert!(style_at(p, "ênfase forte").bold);
        assert!(style_at(p, "ênfase.").italic);
    }

    #[test]
    fn paragraph_formatting() {
        use crate::rich::LineRule;
        let d = open("03-paragraph-formatting.odt");
        assert_eq!(para(&d, "Centro").style.align, Align::Center);
        assert_eq!(para(&d, "Direita").style.align, Align::Right);
        assert_eq!(para(&d, "Justificado").style.align, Align::Justify);
        let r = &para(&d, "Recuo esquerdo").style;
        assert!(near(r.left_indent, 2.0 * CM) && near(r.first_indent, 1.0 * CM), "{} {}", r.left_indent, r.first_indent);
        let h = &para(&d, "Recuo deslocado").style;
        assert!(near(h.left_indent, 0.5902 * 72.0) && near(h.first_indent, -0.5902 * 72.0));
        let s = &para(&d, "Espaço antes").style;
        assert!(near(s.space_before, 1.0 * CM) && near(s.space_after, 0.5 * CM), "{} {}", s.space_before, s.space_after);
        assert!(near(para(&d, "Entrelinha dupla").style.line_spacing, 2.0));
        match para(&d, "Entrelinha exata").style.line_rule {
            LineRule::Exact(v) => assert!(near(v, 20.0), "{v}"),
            other => panic!("{other:?}"),
        }
        assert!(para(&d, "Mantido com o próximo").style.keep_next);
    }

    #[test]
    fn headers_and_footers() {
        use crate::rich::FieldKind;
        let d = open("15-header-footer.odt");
        let h = d.section.header.default.as_ref().expect("header");
        assert_eq!(h.plain_text(), "Relatório do Glove");
        let f = d.section.footer.default.as_ref().expect("footer");
        let kinds: Vec<FieldKind> = f.paras[0].runs.iter().filter_map(|r| r.style.field.as_ref().map(|f| f.kind.clone())).collect();
        assert_eq!(kinds, [FieldKind::Page, FieldKind::NumPages]);
        // The header's room is taken out of the top margin, as Word counts it.
        assert!(d.page.margin_top > d.section.header_dist);
        assert!(!d.section.title_page && !d.even_odd);

        let d = open("16-header-first-page.odt");
        assert!(d.section.title_page);
        assert_eq!(d.section.header.first.as_ref().map(|s| s.plain_text()), Some(String::new()));
        assert_eq!(d.section.header.default.as_ref().map(|s| s.plain_text()).as_deref(), Some("Cabeçalho comum"));

        let d = open("17-header-even-odd.odt");
        assert!(d.even_odd);
        assert!(d.section.header.even.as_ref().unwrap().plain_text().starts_with("Par"));
        assert!(d.section.header.default.as_ref().unwrap().plain_text().starts_with("Ímpar"));
    }
}

/// The body of the own documents: lists, tables, notes, images, fields, preserved elements.
#[cfg(test)]
mod body_fixtures {
    use crate::preserve::{Edge, ForeignKind};
    use crate::rich::{Doc, Para, VMerge, Wrap, NOTE_CHAR};

    fn open(name: &str) -> Doc {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs").join(name);
        super::read(&std::fs::read(p).unwrap()).unwrap()
    }

    fn para<'d>(d: &'d Doc, start: &str) -> &'d Para {
        d.paras.iter().find(|p| p.text.starts_with(start)).unwrap_or_else(|| panic!("no paragraph {start:?}"))
    }

    /// The styles of the object characters of a paragraph.
    fn objects(p: &Para) -> Vec<&crate::rich::CharStyle> {
        let mut out = Vec::new();
        let mut pos = 0;
        for r in &p.runs {
            if p.text[pos..pos + r.len].contains(NOTE_CHAR) {
                out.push(&*r.style);
            }
            pos += r.len;
        }
        out
    }

    fn foreign_kinds(d: &Doc) -> Vec<(ForeignKind, Option<Edge>)> {
        d.paras.iter().flat_map(objects).filter_map(|s| s.foreign.as_ref().map(|f| (f.kind.clone(), f.pair.map(|p| p.1)))).collect()
    }

    #[test]
    fn lists() {
        let d = open("05-bullet-list.odt");
        let l = |t: &str| para(&d, t).style.list.clone().unwrap_or_else(|| panic!("{t} not in a list"));
        assert!(!l("Primeiro").numbered && l("Primeiro").level == 0);
        assert_eq!(l("Dentro").level, 1);
        assert_eq!(l("Terceiro nível").level, 2);
        assert!(para(&d, "Antes da lista").style.list.is_none());
        assert!(para(&d, "Primeiro").style.left_indent > 0.0);

        let d = open("06-numbered-multilevel.odt");
        let l = |t: &str| para(&d, t).style.list.clone().unwrap();
        assert!(l("Escopo").numbered);
        assert_eq!(l("Definição A").level, 2);
        let def = d.lists.iter().find(|x| Some(x.id) == l("Escopo").def).expect("list definition");
        assert_eq!(def.levels.len(), 9);

        let d = open("07-list-restart.odt");
        assert_eq!(para(&d, "Um de novo").style.list.as_ref().unwrap().start, Some(1));
        assert_eq!(para(&d, "Três").style.list.as_ref().unwrap().start, None, "continues");
    }

    #[test]
    fn tables() {
        let d = open("08-table-simple.odt");
        let c = para(&d, "Pera").style.cell.unwrap();
        assert_eq!((c.row, c.col), (2, 0));
        let t = &d.tables[&c.table];
        assert_eq!(t.widths.len(), 3);
        assert!((t.widths.iter().sum::<f32>() - 1.0).abs() < 0.01);

        let d = open("09-table-merged.odt");
        let wide = para(&d, "Três colunas").style.cell.unwrap();
        assert_eq!(wide.span, 3);
        let tall = para(&d, "Duas linhas").style.cell.unwrap();
        assert_eq!(tall.vmerge, VMerge::Start);
        assert!(d.paras.iter().any(|p| p.style.cell.is_some_and(|c| c.vmerge == VMerge::Continue && c.col == tall.col)));

        let d = open("10-table-borders-shading.odt");
        let c = para(&d, "Sombreado").style.cell.unwrap();
        let t = &d.tables[&c.table];
        assert!(t.cells.get(&(c.row, c.col)).is_some_and(|p| p.shading.is_some()));
        let b = para(&d, "Borda grossa").style.cell.unwrap();
        assert!(t.cells.get(&(b.row, b.col)).is_some_and(|p| p.borders[2].is_some_and(|x| x.width > 1.0)));

        let d = open("11-table-nested.odt");
        let nested = d.paras.iter().find_map(|p| p.style.foreign.as_ref()).expect("nested table kept");
        assert!(nested.xml.starts_with("<table:table") && nested.shown.as_deref().is_some_and(|s| s.contains('a')));

        let d = open("33-table-repeat-header.odt");
        let c = para(&d, "Número").style.cell.unwrap();
        assert!(d.tables[&c.table].rows[0].header);
    }

    #[test]
    fn notes() {
        let d = open("18-footnotes.odt");
        assert_eq!(d.notes.len(), 3);
        assert!(d.notes.iter().all(|n| !n.endnote && n.story.is_some() && !n.text.is_empty()));
        assert_eq!(objects(para(&d, "Primeira")).iter().filter(|s| s.note.is_some()).count(), 2);
        let d = open("19-endnotes.odt");
        assert!(d.notes.len() == 2 && d.notes.iter().all(|n| n.endnote));
    }

    #[test]
    fn images() {
        let d = open("20-image-inline.odt");
        let img = objects(para(&d, "Antes"))[0].image.clone().expect("image");
        assert!(img.anchor.is_none() && img.w > 0.0);
        let d = open("21-image-floating.odt");
        let img = d.paras.iter().flat_map(objects).find_map(|s| s.image.clone()).expect("image");
        let a = img.anchor.expect("anchored");
        assert_eq!(a.wrap, Wrap::Square);
    }

    #[test]
    fn fields() {
        use crate::rich::FieldKind;
        let d = open("22-fields.odt");
        let kinds: Vec<FieldKind> = d.paras.iter().flat_map(objects).filter_map(|s| s.field.as_ref().map(|f| f.kind.clone())).collect();
        assert_eq!(&kinds[..2], &[FieldKind::Page, FieldKind::NumPages]);
        assert!(kinds.contains(&FieldKind::Title));
        assert!(kinds.contains(&FieldKind::Other), "fixed date, author, word count");
        assert!(d.paras.iter().flat_map(objects).filter_map(|s| s.field.as_ref()).all(|f| f.foreign.is_some()));
    }

    #[test]
    fn preserved() {
        // Table of contents: its lines, between two markers.
        let d = open("23-table-of-contents.odt");
        let k = foreign_kinds(&d);
        assert_eq!(k.iter().filter(|(_, e)| e.is_some()).count(), 2);
        assert!(para(&d, "\u{FFFC}Sumário").text.len() > 3 || para(&d, "\u{FFFC}").text.contains("Sumário"));

        let d = open("24-hyperlinks-bookmarks.odt");
        assert!(d.paras.iter().any(|p| p.runs.iter().any(|r| r.style.link.as_deref().is_some_and(|l| l.contains("oasis")))));
        let k = foreign_kinds(&d);
        assert!(k.contains(&(ForeignKind::Bookmark, Some(Edge::Start))) && k.contains(&(ForeignKind::Bookmark, Some(Edge::End))));

        let d = open("25-comments.odt");
        let k = foreign_kinds(&d);
        assert!(k.contains(&(ForeignKind::Comment, Some(Edge::Start))) && k.contains(&(ForeignKind::Comment, Some(Edge::End))));
        assert!(k.contains(&(ForeignKind::Comment, None)), "a comment at a point");

        let d = open("26-tracked-changes.odt");
        let k = foreign_kinds(&d);
        assert!(k.iter().filter(|(x, _)| *x == ForeignKind::TrackedChange).count() >= 3);

        let d = open("27-textbox.odt");
        let tb = d.paras.iter().flat_map(objects).find_map(|s| s.foreign.clone().filter(|f| f.kind == ForeignKind::TextBox)).expect("text box");
        assert!(tb.story.as_ref().is_some_and(|s| !s.plain_text().is_empty()));

        let d = open("28-shape.odt");
        assert!(foreign_kinds(&d).iter().any(|(k, _)| *k == ForeignKind::Shape));
    }

    #[test]
    fn breaks() {
        let d = open("29-breaks.odt");
        assert!(para(&d, "Primeira").text.contains(crate::layout::LINE_BREAK));
        assert!(para(&d, "Segunda").style.page_break_before);
    }

    #[test]
    fn census_and_tips() {
        use crate::preserve::{census, ForeignKind};
        let d = open("25-comments.odt");
        let c = census(&d);
        assert_eq!(c.iter().find(|(k, _)| *k == ForeignKind::Comment).map(|x| x.1), Some(2), "a range and a point: {c:?}");
        let f = d.paras.iter().flat_map(objects).find_map(|s| s.foreign.clone()).unwrap();
        assert!(f.author().is_some_and(|a| !a.is_empty()));
        assert!(f.tip().contains(&f.author().unwrap()));
        let d = open("27-textbox.odt");
        assert_eq!(census(&d), vec![(ForeignKind::TextBox, 1)]);
    }

    /// PDFs of the documents with preserved items, to look at (`ODT_PDF_DIR=dir cargo test
    /// pdfs_to_look_at -- --ignored`): no marker may show in them.
    #[test]
    #[ignore]
    fn pdfs_to_look_at() {
        let Some(dir) = std::env::var_os("ODT_PDF_DIR") else { return };
        let fb = crate::fontbook::FontBook::new();
        for name in ["25-comments", "27-textbox", "24-hyperlinks-bookmarks", "26-tracked-changes"] {
            let d = open(&format!("{name}.odt"));
            let pdf = crate::view::export_pdf(&d, &fb, name);
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.pdf")), pdf).unwrap();
        }
    }
}
