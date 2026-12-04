//! Between the formats (task 7.1): a comment or a tracked change read from one format written in
//! the other's markup. Both readers fill `Foreign::note` (who, when, what); these functions only
//! need that. Text boxes are written by each writer (`text_box`), with their paragraphs and
//! where they go (`Foreign::frame`).

use crate::office::xml::{escape_attr, escape_text};
use crate::preserve::{Annotation, Foreign};
use crate::rich::Story;

fn attr(s: &str) -> String {
    let mut o = String::new();
    escape_attr(s, &mut o);
    o
}

fn text(s: &str) -> String {
    let mut o = String::new();
    escape_text(s, &mut o);
    o
}

/// The paragraphs of a story as plain text (objects left out).
pub fn story_texts(story: &Story) -> Vec<String> {
    story.paras.iter().map(|p| p.text.chars().filter(|&c| c != '\u{FFFC}').collect()).collect()
}

/// An attribute's value in a fragment of XML (`name="value"`), not unescaped.
pub fn xml_attr<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = xml.find(&key)? + key.len();
    let j = xml[i..].find('"')?;
    Some(&xml[i..i + j])
}

/// A text box's width and height in points: its size in the line, or the size the markup
/// gives (`wp:extent`, VML `style`, `svg:width`), or two inches by one.
pub fn textbox_size(f: &Foreign) -> (f32, f32) {
    if let Some(s) = f.inline_size {
        return s;
    }
    if let Some((w, h, _)) = f.frame {
        return (w, h);
    }
    let emu = |n: &str| xml_attr(&f.xml, n).and_then(|v| v.parse::<f32>().ok()).map(|v| v / 12_700.0);
    if let (Some(w), Some(h)) = (emu("cx"), emu("cy")) {
        return (w, h);
    }
    let len = |v: &str| crate::office::units::pt_from_odf(v);
    if let (Some(w), Some(h)) = (xml_attr(&f.xml, "svg:width").and_then(len), xml_attr(&f.xml, "svg:height").and_then(len)) {
        return (w, h);
    }
    if let Some(style) = xml_attr(&f.xml, "style") {
        let get = |k: &str| style.split(';').find_map(|d| d.trim().strip_prefix(k)?.trim_start().strip_prefix(':').and_then(|v| len(v.trim())));
        if let (Some(w), Some(h)) = (get("width"), get("height")) {
            return (w, h);
        }
    }
    (144.0, 72.0)
}

/// A date for DOCX: no fraction of a second.
fn docx_date(d: &str) -> String {
    match d.find('.') {
        Some(i) => {
            let zone = d[i..].find(['Z', '+', '-']).map(|j| &d[i + j..]).unwrap_or("");
            format!("{}{zone}", &d[..i])
        }
        None => d.to_string(),
    }
}

// ---- To ODF ----

/// `office:annotation`: the comment where it starts (`name` when it covers a range).
pub fn odf_annotation(name: Option<&str>, a: &Annotation, now: &str) -> String {
    let mut s = String::from("<office:annotation");
    if let Some(n) = name {
        s.push_str(&format!(" office:name=\"{}\"", attr(n)));
    }
    s.push('>');
    if let Some(au) = &a.author {
        s.push_str(&format!("<dc:creator>{}</dc:creator>", text(au)));
    }
    s.push_str(&format!("<dc:date>{}</dc:date>", text(a.date.as_deref().unwrap_or(now))));
    paras_odf(&mut s, &a.text);
    s.push_str("</office:annotation>");
    s
}

fn paras_odf(s: &mut String, paras: &[String]) {
    if paras.is_empty() {
        s.push_str("<text:p/>");
    }
    for p in paras {
        s.push_str(&format!("<text:p>{}</text:p>", text(p)));
    }
}

/// `text:changed-region` for `text:tracked-changes`.
pub fn odf_region(id: &str, a: &Annotation, now: &str) -> String {
    let kind = match a.kind {
        crate::preserve::AnnotationKind::Deletion => "text:deletion",
        _ => "text:insertion",
    };
    let mut s = format!("<text:changed-region xml:id=\"{id}\" text:id=\"{id}\"><{kind}><office:change-info>");
    s.push_str(&format!("<dc:creator>{}</dc:creator>", text(a.author.as_deref().unwrap_or(""))));
    s.push_str(&format!("<dc:date>{}</dc:date>", text(a.date.as_deref().unwrap_or(now))));
    s.push_str("</office:change-info>");
    if kind == "text:deletion" {
        paras_odf(&mut s, &a.text);
    }
    s.push_str(&format!("</{kind}></text:changed-region>"));
    s
}

// ---- To DOCX ----

/// `w:comment` for the comments part.
pub fn docx_comment(id: u32, a: &Annotation, now: &str) -> String {
    let author = a.author.as_deref().unwrap_or("");
    let initials: String = author.split_whitespace().filter_map(|w| w.chars().next()).collect();
    let mut s = format!("<w:comment w:id=\"{id}\" w:author=\"{}\" w:date=\"{}\"", attr(author), attr(&docx_date(a.date.as_deref().unwrap_or(now))));
    if !initials.is_empty() {
        s.push_str(&format!(" w:initials=\"{}\"", attr(&initials)));
    }
    s.push('>');
    let paras = if a.text.is_empty() { vec![String::new()] } else { a.text.clone() };
    for p in &paras {
        s.push_str("<w:p><w:pPr><w:pStyle w:val=\"CommentText\"/></w:pPr><w:r>");
        s.push_str(&format!("<w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", text(p)));
    }
    s.push_str("</w:comment>");
    s
}

/// A comment's reference: the run that anchors it.
pub fn docx_comment_ref(id: u32) -> String {
    format!("<w:r><w:rPr><w:rStyle w:val=\"CommentReference\"/></w:rPr><w:commentReference w:id=\"{id}\"/></w:r>")
}

/// The opening tag of `w:ins`.
pub fn docx_ins_open(id: u32, a: &Annotation, now: &str) -> String {
    format!("<w:ins w:id=\"{id}\" w:author=\"{}\" w:date=\"{}\">", attr(a.author.as_deref().unwrap_or("")), attr(&docx_date(a.date.as_deref().unwrap_or(now))))
}

/// `w:del` with the deleted text.
pub fn docx_del(id: u32, a: &Annotation, now: &str) -> String {
    let t = a.text.join(" ");
    format!(
        "<w:del w:id=\"{id}\" w:author=\"{}\" w:date=\"{}\"><w:r><w:delText xml:space=\"preserve\">{}</w:delText></w:r></w:del>",
        attr(a.author.as_deref().unwrap_or("")),
        attr(&docx_date(a.date.as_deref().unwrap_or(now))),
        text(&t)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_lose_the_fraction() {
        assert_eq!(docx_date("2024-01-02T03:04:05.123456789"), "2024-01-02T03:04:05");
        assert_eq!(docx_date("2024-01-02T03:04:05.5Z"), "2024-01-02T03:04:05Z");
        assert_eq!(docx_date("2024-01-02T03:04:05Z"), "2024-01-02T03:04:05Z");
    }

    #[test]
    fn attributes_in_fragments() {
        assert_eq!(xml_attr("<w:commentReference w:id=\"7\"/>", "w:id"), Some("7"));
        assert_eq!(xml_attr("<a b=\"1\"/>", "c"), None);
    }
}

/// Between the formats, on the project's own documents (spec scenario "DOCX para ODT" and
/// its reverse): comments, tracked changes and text boxes come out in the other format's
/// markup and are read back. `CONVERT_OUT=dir` keeps the files written.
#[cfg(test)]
mod formats {
    use crate::preserve::{AnnotationKind, Foreign, ForeignKind};
    use crate::rich::Doc;

    fn bytes(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs").join(name)).unwrap()
    }

    fn keep(name: &str, b: &[u8]) {
        if let Some(dir) = std::env::var_os("CONVERT_OUT") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(name), b).unwrap();
        }
    }

    fn foreigns(d: &Doc) -> Vec<Foreign> {
        d.paras.iter().flat_map(|p| p.runs.iter().filter_map(|r| r.style.foreign.as_deref().cloned())).collect()
    }

    fn notes(d: &Doc, kind: AnnotationKind) -> Vec<crate::preserve::Annotation> {
        let mut v: Vec<_> = foreigns(d).into_iter().filter_map(|f| f.note.as_deref().cloned()).filter(|a| a.kind == kind).collect();
        v.dedup();
        v
    }

    fn comments(d: &Doc) -> Vec<(Option<String>, Vec<String>)> {
        let mut v: Vec<_> = notes(d, AnnotationKind::Comment).into_iter().filter(|a| !a.text.is_empty()).map(|a| (a.author, a.text)).collect();
        v.sort();
        v.dedup();
        v
    }

    /// The text without the objects (each format marks a comment with its own markers).
    fn words(d: &Doc) -> String {
        d.plain_text().replace('\u{FFFC}', "")
    }

    /// The text each comment range covers.
    fn ranges(d: &Doc) -> Vec<String> {
        let mut out = Vec::new();
        for p in &d.paras {
            let mut open: Vec<(u64, usize)> = Vec::new();
            let mut at = 0;
            for r in &p.runs {
                if let Some(f) = r.style.foreign.as_deref().filter(|f| f.kind == ForeignKind::Comment) {
                    match f.pair {
                        Some((id, crate::preserve::Edge::Start)) => open.push((id, at + r.len)),
                        Some((id, crate::preserve::Edge::End)) => {
                            if let Some(&(_, a)) = open.iter().find(|o| o.0 == id) {
                                out.push(p.text[a..at].replace('\u{FFFC}', ""));
                            }
                        }
                        None => {}
                    }
                }
                at += r.len;
            }
        }
        out
    }

    fn odt_from_docx(name: &str) -> (Doc, Doc) {
        let d = crate::docx::read(&bytes(&format!("{name}.docx"))).unwrap();
        let out = crate::odt::write::write(&d).unwrap();
        keep(&format!("{name}.odt"), &out);
        (d, crate::odt::read(&out).unwrap())
    }

    fn docx_from_odt(name: &str) -> (Doc, Doc) {
        let d = crate::odt::read(&bytes(&format!("{name}.odt"))).unwrap();
        let out = crate::docx::write(&d, "docx").unwrap();
        keep(&format!("{name}.docx"), &out);
        (d, crate::docx::read(&out).unwrap())
    }

    #[test]
    fn docx_comments_to_odt() {
        let (a, b) = odt_from_docx("25-comments");
        assert!(!comments(&a).is_empty());
        assert_eq!(comments(&a), comments(&b));
        assert!(!ranges(&a).is_empty());
        assert_eq!(ranges(&a), ranges(&b));
        assert_eq!(words(&a), words(&b));
    }

    #[test]
    fn odt_comments_to_docx() {
        let (a, b) = docx_from_odt("25-comments");
        assert!(!comments(&a).is_empty());
        assert_eq!(comments(&a), comments(&b));
        assert!(!ranges(&a).is_empty());
        assert_eq!(ranges(&a), ranges(&b));
        assert_eq!(words(&a), words(&b));
    }

    #[test]
    fn docx_changes_to_odt() {
        let (a, b) = odt_from_docx("26-tracked-changes");
        for k in [AnnotationKind::Insertion, AnnotationKind::Deletion] {
            let (x, y) = (notes(&a, k), notes(&b, k));
            assert!(!x.is_empty(), "{k:?}");
            assert_eq!(x.iter().map(|n| (&n.author, &n.text)).collect::<Vec<_>>(), y.iter().map(|n| (&n.author, &n.text)).collect::<Vec<_>>(), "{k:?}");
        }
        assert_eq!(words(&a), words(&b));
    }

    #[test]
    fn odt_changes_to_docx() {
        let (a, b) = docx_from_odt("26-tracked-changes");
        for k in [AnnotationKind::Insertion, AnnotationKind::Deletion] {
            let (x, y) = (notes(&a, k), notes(&b, k));
            assert!(!x.is_empty(), "{k:?}");
            assert_eq!(x.iter().map(|n| (&n.author, &n.text)).collect::<Vec<_>>(), y.iter().map(|n| (&n.author, &n.text)).collect::<Vec<_>>(), "{k:?}");
        }
        assert_eq!(words(&a), words(&b));
    }

    fn box_texts(d: &Doc) -> Vec<Vec<String>> {
        foreigns(d).into_iter().filter(|f| f.kind == ForeignKind::TextBox).filter_map(|f| f.story.as_deref().map(super::story_texts)).collect()
    }

    #[test]
    fn text_boxes_both_ways() {
        let (a, b) = odt_from_docx("27-textbox");
        assert!(!box_texts(&a).is_empty());
        assert_eq!(box_texts(&a), box_texts(&b));
        let (a, b) = docx_from_odt("27-textbox");
        assert!(!box_texts(&a).is_empty());
        assert_eq!(box_texts(&a), box_texts(&b));
    }

    fn bookmarks(d: &Doc) -> Vec<String> {
        let mut v: Vec<String> = foreigns(d)
            .into_iter()
            .filter(|f| f.kind == ForeignKind::Bookmark && f.pair.is_none_or(|p| p.1 == crate::preserve::Edge::Start))
            .filter_map(|f| super::xml_attr(&f.xml, "w:name").or(super::xml_attr(&f.xml, "text:name")).map(str::to_string))
            .filter(|n| n != "_GoBack")
            .collect();
        v.sort();
        v
    }

    #[test]
    fn bookmarks_both_ways() {
        let (a, b) = odt_from_docx("24-hyperlinks-bookmarks");
        assert!(!bookmarks(&a).is_empty());
        assert_eq!(bookmarks(&a), bookmarks(&b));
        let (a, b) = docx_from_odt("24-hyperlinks-bookmarks");
        assert!(!bookmarks(&a).is_empty());
        assert_eq!(bookmarks(&a), bookmarks(&b));
    }

    /// Spec scenario "DOCX para RTF": the comments are on the list of what does not go.
    #[test]
    fn docx_to_rtf_warns_of_comments() {
        let d = crate::docx::read(&bytes("25-comments.docx")).unwrap();
        let lost = crate::preserve::lost_in(&d, None);
        assert!(lost.iter().any(|(k, n)| *k == ForeignKind::Comment && *n == 2), "{lost:?}");
    }

    /// Spec scenario "DOCX para ODT": comments and the inserted text go; nothing to warn of.
    #[test]
    fn docx_to_odt_keeps_comments_and_changes() {
        for name in ["25-comments.docx", "26-tracked-changes.docx", "27-textbox.docx", "24-hyperlinks-bookmarks.docx"] {
            let d = crate::docx::read(&bytes(name)).unwrap();
            let lost = crate::preserve::lost_in(&d, Some(crate::preserve::Format::Odt));
            assert!(!lost.iter().any(|(k, _)| matches!(k, ForeignKind::Comment | ForeignKind::TextBox | ForeignKind::Bookmark)), "{name}: {lost:?}");
            // The same format loses nothing.
            assert!(crate::preserve::lost_in(&d, Some(crate::preserve::Format::Docx)).is_empty(), "{name}");
        }
    }

    /// Markdown exported as ODT and DOCX (PLANO 28.5): the preview's text and its headings.
    #[test]
    fn markdown_as_odt_and_docx() {
        let src = "# Título\n\nUm parágrafo com **negrito** e *itálico*.\n\n- um\n- dois\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        let d = crate::md::to_doc(src, None);
        let odt = crate::odt::write::write(&d).unwrap();
        let docx = crate::docx::write(&d, "docx").unwrap();
        keep("markdown.odt", &odt);
        keep("markdown.docx", &docx);
        for back in [crate::odt::read(&odt).unwrap(), crate::docx::read(&docx).unwrap()] {
            assert_eq!(words(&back), words(&d));
            let h = back.paras.iter().find(|p| p.text == "Título").unwrap();
            // A heading in the other program's outline.
            let id = h.style.style.as_deref().unwrap_or_default().to_string();
            assert!(id.contains("Heading") || id.contains("heading"), "{id}");
        }
    }

    /// The table of contents' stops: right-aligned, with dots, measured as each format does.
    #[test]
    fn tab_kinds_and_leaders_both_ways() {
        let right_dots = |d: &Doc| {
            d.paras.iter().filter(|p| p.text.contains('\t')).any(|p| {
                p.style.tabs.iter().any(|x| crate::rich::tab_look(p.style.tab_looks.as_ref(), *x).is_some_and(|l| l.kind == crate::rich::TabKind::Right && l.leader == Some('.')))
            })
        };
        for (a, b) in [odt_from_docx("23-table-of-contents"), docx_from_odt("23-table-of-contents")] {
            assert!(right_dots(&a));
            assert!(right_dots(&b));
        }
    }

    fn looks(d: &Doc, kind: ForeignKind) -> Vec<crate::preserve::BoxLook> {
        foreigns(d).into_iter().filter(|f| f.kind == kind).filter_map(|f| f.look.as_deref().cloned()).collect()
    }

    /// A text box keeps its line colour and its fill (none) between the formats.
    #[test]
    fn text_box_look_both_ways() {
        let (a, b) = docx_from_odt("27-textbox");
        let (la, lb) = (looks(&a, ForeignKind::TextBox), looks(&b, ForeignKind::TextBox));
        assert_eq!(la.len(), 1);
        assert_eq!(la[0].line.map(|l| l.color), lb[0].line.map(|l| l.color));
        assert_eq!(lb[0].fill.map(|f| f[3]), Some(0));
    }

    /// A custom shape that is a rectangle or an ellipse goes to DOCX as one, and back.
    #[test]
    fn simple_shapes_both_ways() {
        let (a, b) = docx_from_odt("28-shape");
        let la = looks(&a, ForeignKind::Shape);
        assert!(!la.is_empty());
        // A shape with text comes back as a text box of the same outline.
        let geoms = |v: &[crate::preserve::BoxLook]| v.iter().map(|l| l.geom).collect::<Vec<_>>();
        let both = |d: &Doc| [looks(d, ForeignKind::Shape), looks(d, ForeignKind::TextBox)].concat();
        assert_eq!(geoms(&la), geoms(&both(&b)));
        let d = crate::odt::read(&crate::odt::write::write(&b).unwrap()).unwrap();
        assert_eq!(geoms(&both(&b)), geoms(&both(&d)));
    }

    /// The pages' colour of a new document, in both formats.
    #[test]
    fn page_colour_both_ways() {
        let mut d = Doc::new();
        d.background = Some([0x92, 0xd0, 0x50, 255]);
        let x = crate::docx::read(&crate::docx::write(&d, "docx").unwrap()).unwrap();
        assert_eq!(x.background, d.background);
        let o = crate::odt::read(&crate::odt::write::write(&d).unwrap()).unwrap();
        assert_eq!(o.background, d.background);
    }

    /// An ODT paragraph's page break after it starts the next paragraph's page in DOCX.
    #[test]
    fn break_after_becomes_break_before() {
        let mut d = Doc::new();
        d.paras = vec![crate::rich::Para::new("one", d.body.0.clone(), d.body.1.clone()), crate::rich::Para::new("two", d.body.0.clone(), d.body.1.clone())];
        let res = crate::preserve::Residue { format: Some(crate::preserve::Format::Odt), attrs: vec![("fo:break-after".into(), "page".into())], ..Default::default() };
        d.paras[0].style.residue = Some(std::rc::Rc::new(res));
        let x = crate::docx::read(&crate::docx::write(&d, "docx").unwrap()).unwrap();
        let two = x.paras.iter().find(|p| p.text == "two").unwrap();
        assert!(two.style.page_break_before);
        assert!(!x.paras.iter().find(|p| p.text == "one").unwrap().style.page_break_before);
    }
}
