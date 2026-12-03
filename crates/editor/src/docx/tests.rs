//! The package (task 5.1): parts by relationship and content type, templates, macros,
//! password-protected files, Strict; and the own documents in DOCX (tasks 5.2–5.4).

use super::*;
use crate::preserve::{Edge, ForeignKind};
use std::rc::Rc;

use crate::rich::{Align, Para, Role, SectionStart, VMerge, Wrap, NOTE_CHAR};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A package with the main part at `main` (any name) of content type `ctype`.
fn package(main: &str, ctype: &str, body: &str, extra: &[(&str, &str)], strict: bool) -> Vec<u8> {
    let rel_ns = if strict { "http://purl.oclc.org/ooxml/officeDocument/relationships" } else { R };
    let w_ns = if strict { "http://purl.oclc.org/ooxml/wordprocessingml/main" } else { W };
    let mut pkg = Package { parts: vec![] };
    let mut types = format!(r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/{main}" ContentType="{ctype}"/>"#);
    for (name, _) in extra {
        if name.ends_with("vbaProject.bin") {
            types.push_str(&format!(r#"<Override PartName="/{name}" ContentType="application/vnd.ms-office.vbaProject"/>"#));
        }
    }
    types.push_str("</Types>");
    pkg.set("[Content_Types].xml", types.into_bytes());
    pkg.set("_rels/.rels", format!(r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{rel_ns}/officeDocument" Target="{main}"/></Relationships>"#).into_bytes());
    pkg.set(main, format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="{w_ns}" xmlns:r="{rel_ns}"><w:body>{body}</w:body></w:document>"#).into_bytes());
    for (name, data) in extra {
        pkg.set(name, data.as_bytes().to_vec());
    }
    pkg.write(false).unwrap()
}

const DOC: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

#[test]
fn reads_a_plain_document() {
    let bytes = package("word/document.xml", DOC, r#"<w:p><w:r><w:t xml:space="preserve">Olá  mundo</w:t></w:r></w:p><w:p><w:r><w:t>Dois</w:t></w:r></w:p>"#, &[], false);
    assert!(sniff(&bytes));
    let d = read(&bytes).unwrap();
    assert_eq!(d.paras.len(), 2);
    assert_eq!(d.paras[0].text, "Olá  mundo");
    assert!(d.origin.as_ref().is_some_and(|o| o.format == Format::Docx));
    assert_eq!(kind_of(&d), Some(Kind { template: false, macros: false, strict: false }));
}

#[test]
fn parts_are_found_by_relationship_not_name() {
    let bytes = package("content/main-text.xml", DOC, r#"<w:p><w:r><w:t>Fora do padrão</w:t></w:r></w:p>"#, &[], false);
    let d = read(&bytes).unwrap();
    assert_eq!(d.paras[0].text, "Fora do padrão");
}

#[test]
fn template_macros_strict() {
    let t = package("word/document.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml", "<w:p/>", &[], false);
    assert!(kind_of(&read(&t).unwrap()).unwrap().template);
    let m = package("word/document.xml", "application/vnd.ms-word.document.macroEnabled.main+xml", "<w:p/>", &[("word/vbaProject.bin", "macros")], false);
    let d = read(&m).unwrap();
    let k = kind_of(&d).unwrap();
    assert!(k.macros && !k.template);
    // The macros stay in the package, never run.
    assert_eq!(d.origin.as_ref().unwrap().package.data("word/vbaProject.bin"), Some(&b"macros"[..]));
    let s = package("word/document.xml", DOC, r#"<w:p><w:r><w:t>Strict</w:t></w:r></w:p>"#, &[], true);
    let d = read(&s).unwrap();
    assert_eq!(d.paras[0].text, "Strict");
    assert!(kind_of(&d).unwrap().strict);
}

#[test]
fn encrypted_damaged_and_other_packages() {
    let mut ole = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    ole.extend(std::iter::repeat_n(0u8, 512));
    ole.extend("EncryptionInfo".encode_utf16().flat_map(|c| c.to_le_bytes()));
    assert!(sniff(&ole));
    assert!(matches!(read(&ole), Err(OpenError::Encrypted)));
    let bytes = package("word/document.xml", DOC, "<w:p/>", &[], false);
    assert!(matches!(read(&bytes[..bytes.len() / 2]), Err(OpenError::Damaged(_))));
    let broken = package("word/document.xml", DOC, "<w:p>", &[], false);
    assert!(matches!(read(&broken), Err(OpenError::Damaged(_))));
    let sheet = package("xl/workbook.xml", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml", "", &[], false);
    assert!(matches!(read(&sheet), Err(OpenError::NotDocument)));
}

#[test]
fn complex_fields_and_breaks() {
    let body = r#"<w:p><w:r><w:t xml:space="preserve">Página </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:br w:type="page"/><w:t>Depois</w:t></w:r></w:p>
      <w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>HYPERLINK "https://glove.example/"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>link</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#;
    let d = read(&package("word/document.xml", DOC, body, &[], false)).unwrap();
    assert_eq!(d.paras.len(), 3);
    let f = d.paras[0].runs.iter().find_map(|r| r.style.field.clone()).expect("PAGE as one object");
    assert_eq!((f.kind.clone(), f.result.as_str()), (crate::rich::FieldKind::Page, "3"));
    assert!(f.foreign.as_ref().unwrap().xml.contains("PAGE"));
    assert_eq!(d.paras[1].text, "Depois");
    assert!(d.paras[1].style.page_break_before);
    // A hyperlink field: its result is text with the link, between two markers.
    let p = &d.paras[2];
    assert_eq!(p.text.replace(NOTE_CHAR, ""), "link");
    assert!(p.runs.iter().any(|r| r.style.link.as_deref() == Some("https://glove.example/")));
    let edges: Vec<Edge> = p.runs.iter().filter_map(|r| r.style.foreign.as_ref().and_then(|f| f.pair.map(|x| x.1))).collect();
    assert_eq!(edges, [Edge::Start, Edge::End]);
}

fn open(name: &str) -> Doc {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs").join(name);
    read(&std::fs::read(p).unwrap()).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn para<'d>(d: &'d Doc, start: &str) -> &'d Para {
    d.paras.iter().find(|p| p.text.replace(NOTE_CHAR, "").starts_with(start)).unwrap_or_else(|| panic!("no paragraph {start:?}"))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.15
}

const CM: f32 = 72.0 / 2.54;

fn style_at<'d>(p: &'d Para, word: &str) -> &'d crate::rich::CharStyle {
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
fn own_styles_and_formatting() {
    let d = open("01-paragraph-styles.docx");
    assert!(near(d.page.width, 21.0 * CM) && near(d.page.height, 29.7 * CM), "{} {}", d.page.width, d.page.height);
    let t = para(&d, "Documento de teste");
    assert_eq!(t.style.role, Role::Title);
    assert!(t.runs[0].style.size >= 20.0 && t.style.align == Align::Center);
    let h = para(&d, "Título 1");
    assert_eq!(h.style.role, Role::Chapter);
    assert!(h.runs[0].style.bold);

    let d = open("02-character-formatting.docx");
    let p = &d.paras[0];
    assert!(style_at(p, "negrito").bold && !style_at(p, "Texto").bold);
    assert!(style_at(p, "itálico").italic);
    assert!(style_at(p, "sublinhado").underline);
    assert!(style_at(p, "riscado").strike);
    assert!(style_at(p, "2O").script < 0);
    assert_eq!(style_at(p, "vermelho").color, [0xc9, 0x21, 0x1e, 255]);
    assert!(style_at(p, "marca-texto").highlight.is_some());
    assert!(style_at(p, "versalete").small_caps);

    let d = open("03-paragraph-formatting.docx");
    assert_eq!(para(&d, "Centro").style.align, Align::Center);
    assert_eq!(para(&d, "Justificado").style.align, Align::Justify);
    let r = &para(&d, "Recuo esquerdo").style;
    assert!(near(r.left_indent, 2.0 * CM) && near(r.first_indent, 1.0 * CM), "{} {}", r.left_indent, r.first_indent);
    assert!(near(para(&d, "Entrelinha dupla").style.line_spacing, 2.0));
    assert!(para(&d, "Mantido com o próximo").style.keep_next);
}

#[test]
fn own_lists() {
    let d = open("05-bullet-list.docx");
    let l = |t: &str| para(&d, t).style.list.unwrap_or_else(|| panic!("{t} not in a list"));
    assert!(!l("Primeiro").numbered && l("Primeiro").level == 0);
    assert_eq!(l("Dentro").level, 1);
    assert!(para(&d, "Antes da lista").style.list.is_none());

    let d = open("06-numbered-multilevel.docx");
    let l = |t: &str| para(&d, t).style.list.unwrap();
    assert!(l("Escopo").numbered);
    assert_eq!(l("Definição A").level, 2);
    let labels = crate::lists::labels(&d);
    let at = d.paras.iter().position(|p| p.text.starts_with("Definição A")).unwrap();
    assert!(labels[at].as_ref().is_some_and(|x| x.text.matches('.').count() >= 2), "{:?}", labels[at]);

    let d = open("07-list-restart.docx");
    let labels = crate::lists::labels(&d);
    let at = d.paras.iter().position(|p| p.text.starts_with("Um de novo")).unwrap();
    assert!(labels[at].as_ref().is_some_and(|x| x.text.starts_with('1')), "{:?}", labels[at]);
}

#[test]
fn own_tables() {
    let d = open("08-table-simple.docx");
    let c = para(&d, "Pera").style.cell.unwrap();
    assert_eq!((c.row, c.col), (2, 0));
    assert_eq!(d.tables[&c.table].widths.len(), 3);
    let d = open("09-table-merged.docx");
    assert_eq!(para(&d, "Três colunas").style.cell.unwrap().span, 3);
    let tall = para(&d, "Duas linhas").style.cell.unwrap();
    assert_eq!(tall.vmerge, VMerge::Start);
    assert!(d.paras.iter().any(|p| p.style.cell.is_some_and(|c| c.vmerge == VMerge::Continue && c.col == tall.col)));
    let d = open("10-table-borders-shading.docx");
    let c = para(&d, "Sombreado").style.cell.unwrap();
    assert!(d.tables[&c.table].cells.get(&(c.row, c.col)).is_some_and(|p| p.shading.is_some()));
    let d = open("11-table-nested.docx");
    assert!(d.paras.iter().any(|p| p.style.foreign.as_ref().is_some_and(|f| f.xml.starts_with("<w:tbl"))));
    let d = open("33-table-repeat-header.docx");
    let c = para(&d, "Número").style.cell.unwrap();
    assert!(d.tables[&c.table].rows[0].header);
}

#[test]
fn own_sections_headers_notes() {
    let d = open("12-sections-columns.docx");
    let secs = d.sections();
    assert!(secs.iter().any(|s| s.columns.count == 2 && s.start == SectionStart::Continuous), "{:?}", secs.iter().map(|s| (s.columns.count, s.start)).collect::<Vec<_>>());
    let d = open("13-page-orientation.docx");
    assert!(d.sections().iter().any(|s| s.page.width > s.page.height));
    let d = open("15-header-footer.docx");
    assert_eq!(d.section.header.default.as_ref().expect("header").plain_text(), "Relatório do Glove");
    let f = d.section.footer.default.as_ref().expect("footer");
    let kinds: Vec<_> = f.paras.iter().flat_map(|p| p.runs.iter()).filter_map(|r| r.style.field.as_ref().map(|f| f.kind.clone())).collect();
    assert!(kinds.contains(&crate::rich::FieldKind::Page), "{kinds:?}");
    let d = open("16-header-first-page.docx");
    assert!(d.section.title_page);
    let d = open("17-header-even-odd.docx");
    assert!(d.even_odd && d.section.header.even.is_some());
    let d = open("18-footnotes.docx");
    assert_eq!(d.notes.len(), 3);
    assert!(d.notes.iter().all(|n| !n.endnote && !n.text.is_empty()));
    let d = open("19-endnotes.docx");
    assert!(d.notes.len() == 2 && d.notes.iter().all(|n| n.endnote));
}

#[test]
fn own_images_fields_preserved() {
    let d = open("20-image-inline.docx");
    let img = d.paras.iter().flat_map(objects).find_map(|s| s.image.clone()).expect("image");
    assert!(img.anchor.is_none() && img.w > 0.0);
    let d = open("21-image-floating.docx");
    let img = d.paras.iter().flat_map(objects).find_map(|s| s.image.clone()).expect("image");
    assert_eq!(img.anchor.expect("anchored").wrap, Wrap::Square);
    let d = open("22-fields.docx");
    let kinds: Vec<_> = d.paras.iter().flat_map(objects).filter_map(|s| s.field.as_ref().map(|f| f.kind.clone())).collect();
    assert!(kinds.contains(&crate::rich::FieldKind::Page) && kinds.contains(&crate::rich::FieldKind::NumPages), "{kinds:?}");
    let d = open("24-hyperlinks-bookmarks.docx");
    assert!(d.paras.iter().any(|p| p.runs.iter().any(|r| r.style.link.is_some())));
    let k = foreign_kinds(&d);
    assert!(k.contains(&(ForeignKind::Bookmark, Some(Edge::Start))) && k.contains(&(ForeignKind::Bookmark, Some(Edge::End))));
    let d = open("25-comments.docx");
    let c = crate::preserve::census(&d);
    assert_eq!(c.iter().find(|(k, _)| *k == ForeignKind::Comment).map(|x| x.1), Some(2), "{c:?}");
    let f = d.paras.iter().flat_map(objects).find_map(|s| s.foreign.clone().filter(|f| f.kind == ForeignKind::Comment && f.pair.is_none())).unwrap();
    assert!(f.author().is_some_and(|a| !a.is_empty()) && f.story.is_some());
    let d = open("26-tracked-changes.docx");
    assert!(foreign_kinds(&d).iter().filter(|(x, _)| *x == ForeignKind::TrackedChange).count() >= 3);
    let d = open("27-textbox.docx");
    let tb = d.paras.iter().flat_map(objects).find_map(|s| s.foreign.clone().filter(|f| f.kind == ForeignKind::TextBox)).expect("text box");
    assert!(tb.story.as_ref().is_some_and(|s| !s.plain_text().is_empty()));
    let d = open("29-breaks.docx");
    assert!(para(&d, "Segunda").style.page_break_before);
    let d = open("30-document-properties.docx");
    assert!(!d.props.title.is_empty());
}

// ---------------------------------------------------------------------------------------------
// The writer (tasks 6.1 and 6.2): read, write, read again.

mod writer {
    use super::*;
    use crate::odt::write::round_trip::compare;

    fn fixtures() -> Vec<std::path::PathBuf> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs");
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "docx")).collect();
        v.sort();
        v
    }

    /// `DOCX_RT_OUT=dir` keeps the files written, for the validators and LibreOffice.
    fn keep(name: &str, bytes: &[u8]) {
        if let Some(dir) = std::env::var_os("DOCX_RT_OUT") {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(std::path::Path::new(&dir).join(name), bytes);
        }
    }

    fn round(tag: &str, prep: impl Fn(&mut Doc)) {
        let mut fails = Vec::new();
        for f in fixtures() {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let mut a = read(&std::fs::read(&f).unwrap()).unwrap();
            prep(&mut a);
            let bytes = match write(&a, "docx") {
                Ok(b) => b,
                Err(e) => {
                    fails.push(format!("{tag} {name}: {e}"));
                    continue;
                }
            };
            keep(&format!("{tag}-{name}"), &bytes);
            match read(&bytes) {
                Ok(b) => fails.extend(compare(&format!("{tag} {name}"), &a, &b)),
                Err(e) => fails.push(format!("{tag} {name}: {e:?}")),
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }

    /// Saved over the file it came from, nothing changed: the same document.
    #[test]
    fn own_documents_come_back() {
        round("same", |_| {});
    }

    /// Every paragraph and table written again (as if each had been edited): the same document.
    #[test]
    fn own_documents_written_again() {
        round("edited", |d| {
            for p in &mut d.paras {
                p.ver = p.ver.wrapping_add(1_000_000_007);
            }
            for t in d.tables.values_mut() {
                t.src = None;
            }
        });
    }

    /// Written without the file it came from (every style and part made again).
    #[test]
    fn own_documents_written_from_scratch() {
        round("fresh", |d| d.origin = None);
    }

    /// The parts nobody touched go back byte for byte.
    #[test]
    fn untouched_parts_are_kept() {
        for name in ["25-comments.docx", "26-tracked-changes.docx", "15-header-footer.docx", "18-footnotes.docx", "20-image-inline.docx"] {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs").join(name);
            let src = std::fs::read(&p).unwrap();
            let a = read(&src).unwrap();
            let out = write(&a, "docx").unwrap();
            let (pa, pb) = (Package::read(&src).unwrap(), Package::read(&out).unwrap());
            for n in pa.names() {
                if n == "word/document.xml" || n == "docProps/core.xml" || n == "[Content_Types].xml" || n.ends_with(".rels") {
                    continue;
                }
                // The same bytes (and so the same SHA-256).
                assert!(pa.data(n) == pb.data(n), "{name}: {n} changed");
            }
        }
    }

    /// A paragraph split at a page break goes back whole; with one part edited, both are
    /// written again (no text or break twice).
    #[test]
    fn split_paragraphs() {
        use crate::docx::body::{SRC_AFTER, SRC_CONT};
        let a = open("29-breaks.docx");
        let src = |p: &Para| p.style.residue.as_ref().and_then(|r| r.src.as_ref()).map(|s| s.1.clone()).unwrap_or_default();
        assert!(a.paras.iter().any(|p| src(p).starts_with(SRC_CONT) || src(p).starts_with(SRC_AFTER)), "29-breaks has no page break");
        for edit_rest in [false, true] {
            let mut d = open("29-breaks.docx");
            for p in &mut d.paras {
                let s = src(p);
                if (s.starts_with(SRC_CONT) || s.starts_with(SRC_AFTER)) == edit_rest {
                    p.ver = p.ver.wrapping_add(1);
                }
            }
            let b = read(&write(&d, "docx").unwrap()).unwrap();
            let fails = compare("29-breaks", &d, &b);
            assert!(fails.is_empty(), "{}", fails.join("\n"));
        }
    }

    /// Comments and tracked changes survive an edit of the paragraphs around them.
    #[test]
    fn comments_and_changes_survive_edits() {
        for name in ["25-comments.docx", "26-tracked-changes.docx"] {
            let mut a = open(name);
            for p in &mut a.paras {
                p.ver = p.ver.wrapping_add(1);
            }
            let before = crate::preserve::census(&a);
            let b = read(&write(&a, "docx").unwrap()).unwrap();
            assert_eq!(before, crate::preserve::census(&b), "{name}");
        }
    }

    /// A document made in the Editor: Word's parts, compatibility mode 15, headings with
    /// outline levels.
    #[test]
    fn editor_document() {
        let mut d = Doc::new();
        d.paras = vec![
            Para::new("Capítulo", Rc::new(crate::rich::CharStyle::default()), crate::rich::ParaStyle { role: Role::Chapter, ..Default::default() }),
            Para::new("Texto", Rc::new(crate::rich::CharStyle { bold: true, ..Default::default() }), Default::default()),
        ];
        d.header.center = "Cabeçalho {página}".into();
        let bytes = write(&d, "docx").unwrap();
        keep("editor.docx", &bytes);
        let pkg = Package::read(&bytes).unwrap();
        let settings = pkg.text("word/settings.xml").unwrap();
        assert!(settings.contains("w:name=\"compatibilityMode\"") && settings.contains("w:val=\"15\""));
        let styles = pkg.text("word/styles.xml").unwrap();
        assert!(styles.contains("w:styleId=\"Heading1\"") && styles.contains("<w:outlineLvl w:val=\"0\"/>"), "{styles}");
        let b = read(&bytes).unwrap();
        assert_eq!(b.paras[0].style.role, Role::Chapter);
        assert!(b.paras[1].runs[0].style.bold);
        assert!(b.section.header.default.as_ref().is_some_and(|h| h.plain_text().contains("Cabeçalho")));
    }
}

// ---------------------------------------------------------------------------------------------
// The rules Word holds a document to (task 6.1). MS-OI29500 annotates ECMA-376 section by
// section; each test names the Part 1 section and what Word does there.

mod rules {
    use super::*;
    use crate::office::dom::{self, Element};
    use crate::rich::{Cell, CharStyle, Field, FieldKind, Note, ParaStyle, Run, TableProps};

    fn run(text: &str, st: CharStyle) -> Run {
        Run { len: text.len(), style: Rc::new(st) }
    }

    /// A document with a bit of everything: a heading, spaced text, a list, a table, a note
    /// and a page field, in the Editor (no file behind it).
    fn sample() -> Doc {
        let mut d = Doc::new();
        let body = || CharStyle::default();
        let mut paras = vec![Para::new("Capítulo", Rc::new(body()), ParaStyle { role: Role::Chapter, ..Default::default() })];
        let t = format!("  espaços  {NOTE_CHAR} pág. {NOTE_CHAR}");
        let mut p = Para::new(&t, Rc::new(body()), ParaStyle { align: Align::Justify, keep_next: true, space_after: 6.0, left_indent: 10.0, ..Default::default() });
        let i1 = t.find(NOTE_CHAR).unwrap();
        let i2 = t.rfind(NOTE_CHAR).unwrap();
        let n = NOTE_CHAR.len_utf8();
        p.runs = vec![
            run(&t[..i1], CharStyle { bold: true, italic: true, color: [200, 0, 0, 255], ..body() }),
            run(&t[i1..i1 + n], CharStyle { note: Some(1), script: 1, ..body() }),
            run(&t[i1 + n..i2], body()),
            run(&t[i2..], CharStyle { field: Some(Rc::new(Field::new(FieldKind::Page, "", "1"))), ..body() }),
        ];
        paras.push(p);
        for (k, s) in ["um", "dois"].iter().enumerate() {
            paras.push(Para::new(s, Rc::new(body()), ParaStyle { list: Some(crate::rich::List { numbered: true, level: k as u8, def: None, start: None }), ..Default::default() }));
        }
        for (r, c, s) in [(0, 0, "a"), (0, 1, "b"), (1, 0, "c"), (1, 1, "d")] {
            paras.push(Para::new(s, Rc::new(body()), ParaStyle { cell: Some(Cell { table: 1, row: r, col: c, span: 1, vmerge: VMerge::None }), ..Default::default() }));
        }
        paras.push(Para::new("fim", Rc::new(body()), Default::default()));
        d.paras = paras;
        d.tables.insert(1, TableProps { widths: vec![1.0, 1.0], ..Default::default() });
        d.notes.push(Note { id: 1, text: "Uma nota.".into(), story: None, endnote: false, orig: None });
        d
    }

    fn part(bytes: &[u8], name: &str) -> Element {
        let pkg = Package::read(bytes).unwrap();
        dom::parse(pkg.text(name).unwrap_or_else(|| panic!("no {name}"))).unwrap().root
    }

    fn names(e: &Element) -> Vec<String> {
        e.elements().map(|c| c.name.clone()).collect()
    }

    fn all<'e>(e: &'e Element, name: &str, out: &mut Vec<&'e Element>) {
        for c in e.elements() {
            if c.is(name) {
                out.push(c);
            }
            all(c, name, out);
        }
    }

    fn in_order(kids: &[String], order: &[&str]) -> bool {
        let pos: Vec<usize> = kids.iter().filter_map(|k| order.iter().position(|o| o == k)).collect();
        pos.windows(2).all(|w| w[0] <= w[1])
    }

    fn written() -> Vec<u8> {
        write(&sample(), "docx").unwrap()
    }

    /// Part 1 §17.3.1.26 pPr and §17.3.2.28 rPr: a sequence; Word refuses a file whose
    /// properties are out of the schema's order (MS-OI29500 on §17.3.1.26).
    #[test]
    fn properties_in_schema_order() {
        let doc = part(&written(), "word/document.xml");
        let mut v = Vec::new();
        all(&doc, "w:pPr", &mut v);
        let ppr = ["w:pStyle", "w:keepNext", "w:keepLines", "w:pageBreakBefore", "w:widowControl", "w:numPr", "w:pBdr", "w:shd", "w:tabs", "w:spacing", "w:ind", "w:contextualSpacing", "w:jc", "w:outlineLvl", "w:rPr", "w:sectPr", "w:pPrChange"];
        assert!(!v.is_empty() && v.iter().all(|e| in_order(&names(e), &ppr)), "{:?}", v.iter().map(|e| names(e)).collect::<Vec<_>>());
        let mut v = Vec::new();
        all(&doc, "w:rPr", &mut v);
        let rpr = ["w:rStyle", "w:rFonts", "w:b", "w:bCs", "w:i", "w:iCs", "w:caps", "w:smallCaps", "w:strike", "w:vanish", "w:color", "w:spacing", "w:sz", "w:szCs", "w:highlight", "w:u", "w:shd", "w:vertAlign", "w:lang"];
        assert!(!v.is_empty() && v.iter().all(|e| in_order(&names(e), &rpr)), "{:?}", v.iter().map(|e| names(e)).collect::<Vec<_>>());
    }

    /// Part 1 §17.2.2 body: the last section's `w:sectPr` is the body's last child.
    #[test]
    fn last_section_closes_the_body() {
        let doc = part(&written(), "word/document.xml");
        let body = doc.child("w:body").unwrap();
        assert_eq!(names(body).last().map(String::as_str), Some("w:sectPr"));
    }

    /// Part 1 §17.4.66 tc: a cell ends with a paragraph (Word reports the file as damaged
    /// otherwise, MS-OI29500 on §17.4.66).
    #[test]
    fn cells_end_with_a_paragraph() {
        let doc = part(&written(), "word/document.xml");
        let mut v = Vec::new();
        all(&doc, "w:tc", &mut v);
        assert_eq!(v.len(), 4);
        assert!(v.iter().all(|c| names(c).last().map(String::as_str) == Some("w:p")));
        let mut g = Vec::new();
        all(&doc, "w:gridCol", &mut g);
        assert_eq!(g.len(), 2, "§17.4.48 tblGrid: one gridCol per column");
    }

    /// Part 1 §17.3.3.31 t: spaces at the ends of a run are kept only with `xml:space`.
    #[test]
    fn spaces_are_preserved() {
        let bytes = written();
        let pkg = Package::read(&bytes).unwrap();
        let x = pkg.text("word/document.xml").unwrap();
        assert!(x.contains("<w:t xml:space=\"preserve\">  espaços  </w:t>"));
        let b = read(&bytes).unwrap();
        assert!(b.paras[1].text.starts_with("  espaços  "));
    }

    /// Part 1 §17.9.20 numbering: every `w:abstractNum` before the first `w:num`; the
    /// paragraphs point to a `w:num` that exists.
    #[test]
    fn numbering_definitions_first() {
        let bytes = written();
        let num = part(&bytes, "word/numbering.xml");
        let kids = names(&num);
        let first_num = kids.iter().position(|k| k == "w:num").unwrap();
        assert!(kids.iter().rposition(|k| k == "w:abstractNum").unwrap() < first_num);
        let ids: Vec<&str> = num.children_named("w:num").filter_map(|n| n.attr("w:numId")).collect();
        let doc = part(&bytes, "word/document.xml");
        let mut v = Vec::new();
        all(&doc, "w:numId", &mut v);
        assert!(!v.is_empty() && v.iter().all(|n| ids.contains(&n.attr("w:val").unwrap())));
        let b = read(&bytes).unwrap();
        assert_eq!(b.paras[3].style.list.map(|l| l.level), Some(1));
    }

    /// Part 1 §17.15.1.21 compat and MS-DOCX 2.3.1: a new document is in Word 2013's mode
    /// (`compatibilityMode` 15), so Word does not open it in compatibility mode.
    #[test]
    fn new_documents_in_mode_15() {
        let s = part(&written(), "word/settings.xml");
        let c = s.child("w:compat").and_then(|c| c.child("w:compatSetting")).unwrap();
        assert_eq!((c.attr("w:name"), c.attr("w:val")), (Some("compatibilityMode"), Some("15")));
        let kids = names(&s);
        assert!(in_order(&kids, &["w:zoom", "w:defaultTabStop", "w:evenAndOddHeaders", "w:characterSpacingControl", "w:footnotePr", "w:endnotePr", "w:compat"]), "§17.15.1.78 settings order: {kids:?}");
    }

    /// Part 1 §17.7.4.17 style: one default paragraph style; headings carry their outline level
    /// (§17.3.1.20), which Word's navigation pane and the table of contents read.
    #[test]
    fn styles_default_and_headings() {
        let st = part(&written(), "word/styles.xml");
        let defaults: Vec<&Element> = st.children_named("w:style").filter(|s| s.attr("w:type") == Some("paragraph") && s.attr("w:default") == Some("1")).collect();
        assert_eq!(defaults.len(), 1);
        let h1 = st.children_named("w:style").find(|s| s.attr("w:styleId") == Some("Heading1")).unwrap();
        assert_eq!(h1.child("w:pPr").and_then(|p| p.child("w:outlineLvl")).and_then(|o| o.attr("w:val")), Some("0"));
        assert!(st.child("w:docDefaults").is_some(), "§17.7.5.1 docDefaults");
    }

    /// Part 1 §17.16.18 fldChar: begin, separate and end in that order around a field.
    #[test]
    fn fields_are_balanced() {
        let doc = part(&written(), "word/document.xml");
        let mut v = Vec::new();
        all(&doc, "w:fldChar", &mut v);
        let kinds: Vec<&str> = v.iter().filter_map(|f| f.attr("w:fldCharType")).collect();
        assert_eq!(kinds, ["begin", "separate", "end"]);
        let b = read(&written()).unwrap();
        assert!(b.paras[1].runs.iter().any(|r| r.style.field.as_ref().is_some_and(|f| f.kind == FieldKind::Page)));
    }

    /// Part 1 §17.11.23 footnotes: the separators (ids -1 and 0) Word expects, named in the
    /// settings (§17.11.12 footnotePr); the note's own id after them.
    #[test]
    fn notes_with_separators() {
        let bytes = written();
        let f = part(&bytes, "word/footnotes.xml");
        let ids: Vec<&str> = f.elements().filter_map(|n| n.attr("w:id")).collect();
        assert_eq!(ids, ["-1", "0", "1"]);
        let b = read(&bytes).unwrap();
        assert_eq!(b.notes.len(), 1);
        assert_eq!(b.notes[0].text, "Uma nota.");
    }

    /// Part 2 (OPC) §10.1.2.2: every part has a content type; relationships point to parts
    /// that exist.
    #[test]
    fn package_is_whole() {
        let bytes = written();
        let pkg = Package::read(&bytes).unwrap();
        let types = crate::office::package::ContentTypes::read(pkg.text("[Content_Types].xml").unwrap()).unwrap();
        for n in pkg.names() {
            if n != "[Content_Types].xml" {
                assert!(types.of(n).is_some(), "{n} has no content type");
            }
        }
        for n in pkg.names().filter(|n| n.ends_with(".rels")) {
            let source = n.replace("_rels/", "").trim_end_matches(".rels").to_string();
            for r in crate::office::package::read_rels(pkg.text(n).unwrap()).unwrap().iter().filter(|r| !r.external) {
                let t = crate::office::package::resolve(&source, &r.target);
                assert!(pkg.has(&t), "{n}: {t} is missing");
            }
        }
    }

    /// A range whose other marker was deleted is not written (it would leave Word's
    /// `w:commentRangeStart` without its end).
    #[test]
    fn orphan_markers_are_dropped() {
        let mut d = open("25-comments.docx");
        let at = d.paras.iter().position(|p| p.runs.iter().any(|r| r.style.foreign.as_ref().is_some_and(|f| f.kind == ForeignKind::Comment && f.pair.is_some_and(|x| x.1 == Edge::End)))).unwrap();
        let p = &mut d.paras[at];
        let mut pos = 0;
        let mut cut = None;
        for r in &p.runs {
            if r.style.foreign.as_ref().is_some_and(|f| f.kind == ForeignKind::Comment && f.pair.is_some_and(|x| x.1 == Edge::End)) {
                cut = Some((pos, r.len));
            }
            pos += r.len;
        }
        let (a, n) = cut.unwrap();
        p.text.replace_range(a..a + n, "");
        let k = p.runs.iter().position(|r| r.style.foreign.as_ref().is_some_and(|f| f.kind == ForeignKind::Comment && f.pair.is_some_and(|x| x.1 == Edge::End))).unwrap();
        p.runs.remove(k);
        p.ver = p.ver.wrapping_add(1);
        let bytes = write(&d, "docx").unwrap();
        let doc = part(&bytes, "word/document.xml");
        let (mut s, mut e) = (Vec::new(), Vec::new());
        all(&doc, "w:commentRangeStart", &mut s);
        all(&doc, "w:commentRangeEnd", &mut e);
        let ids = |v: &[&Element]| {
            let mut x: Vec<String> = v.iter().filter_map(|e| e.attr("w:id").map(str::to_string)).collect();
            x.sort();
            x
        };
        assert_eq!(ids(&s), ids(&e));
    }
}

/// `DOCX_RESAVE="in.docx out.docx"` reads a file and writes it again (to look at what the
/// writer does with it); nothing without it.
#[test]
fn resave_from_env() {
    let Ok(v) = std::env::var("DOCX_RESAVE") else { return };
    let mut it = v.split_whitespace();
    let (a, b) = (it.next().unwrap(), it.next().unwrap());
    let d = read(&std::fs::read(a).unwrap()).unwrap();
    if std::env::var_os("DOCX_DUMP").is_some() {
        for (i, p) in d.paras.iter().enumerate() {
            let fs: Vec<String> = p.runs.iter().map(|r| match r.style.foreign.as_deref() {
                Some(f) => format!("[{}:{:?}:{}]", r.len, f.pair.map(|x| x.1), &f.xml[..f.xml.len().min(30)]),
                None => format!("{}", r.len),
            }).collect();
            eprintln!("{i} {:?} {:?} {}", p.style.cell.map(|c| c.table), p.style.foreign.as_ref().map(|f| f.xml[..f.xml.len().min(30)].to_string()), fs.join(" "));
        }
    }
    std::fs::write(b, write(&d, "docx").unwrap()).unwrap();
}
