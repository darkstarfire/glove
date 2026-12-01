//! The Markdown mode: the source is edited as plain text (in a monospace letter) and the
//! preview is the same rich document the editor draws, made from the Markdown here. The
//! PDF comes from that document (the exporter of the editor); the HTML straight from the
//! Markdown, with its own style sheet.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::rich::{Align, Cell, CharStyle, Doc, Image, List, Para, ParaStyle, Role, Run, TableProps, LIST_INDENT, NOTE_CHAR};

/// What the window shows: the source, the source and the preview side by side, or the preview.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    Source,
    Split,
    Preview,
}

/// The letter of the source and of the code.
pub const MONO: &str = "monospace";

fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

/// The file is Markdown (by its name).
pub fn is_md_path(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("md" | "markdown" | "mdown" | "mkd"))
}

/// The letter of the source: monospace, 11 points.
pub fn source_style() -> CharStyle {
    CharStyle { family: MONO.into(), size: 11.0, ..CharStyle::default() }
}

/// The document of the source (plain text, all in the monospace letter).
pub fn source_doc(text: &str) -> Doc {
    let ps = ParaStyle { line_spacing: 1.2, ..ParaStyle::default() };
    Doc::from_plain(text, Rc::new(source_style()), ps)
}

const CODE_BG: [u8; 4] = [238, 238, 241, 255];
const LINK: [u8; 4] = [0, 102, 204, 255];
const GRAY: [u8; 4] = [100, 100, 106, 255];

/// The Markdown made a rich document. `base`: the folder of the file (images by a relative
/// path come from there).
pub fn to_doc(src: &str, base: Option<&Path>) -> Doc {
    let mut b = Builder { base: base.map(Path::to_path_buf), ..Builder::default() };
    for ev in Parser::new_ext(src, options()) {
        b.event(ev);
    }
    b.flush();
    let mut doc = Doc::new();
    if !b.paras.is_empty() {
        doc.paras = b.paras;
    }
    doc.tables = b.tables;
    doc.body = (Rc::new(body_style()), body_para());
    doc
}

fn body_style() -> CharStyle {
    CharStyle::default()
}

fn body_para() -> ParaStyle {
    ParaStyle { space_after: 8.0, line_spacing: 1.15, ..ParaStyle::default() }
}

#[derive(Default)]
struct Builder {
    paras: Vec<Para>,
    text: String,
    runs: Vec<(usize, CharStyle)>,
    pstyle: ParaStyle,
    open: bool,
    bold: u32,
    italic: u32,
    strike: u32,
    /// The addresses of the open links (the innermost last).
    links: Vec<Rc<str>>,
    heading: Option<HeadingLevel>,
    quote: u32,
    /// The open lists: numbered or not.
    lists: Vec<bool>,
    /// Inside a list item: the first paragraph gets the marker, the next ones only the indent.
    item_marker: bool,
    code_block: bool,
    /// The table being made: its number, the row and the column.
    table: Option<(u32, u16, u16)>,
    table_head: bool,
    tables: HashMap<u32, TableProps>,
    next_table: u32,
    /// Inside an image: its alt text is not written as text.
    image: u32,
    base: Option<PathBuf>,
}

impl Builder {
    fn char_style(&self) -> CharStyle {
        let mut cs = body_style();
        if let Some(h) = self.heading {
            let (size, italic) = heading_letter(h as usize);
            cs.size = size;
            cs.bold = true;
            cs.italic = italic;
        }
        if self.bold > 0 {
            cs.bold = true;
        }
        if self.italic > 0 {
            cs.italic = true;
        }
        if self.strike > 0 {
            cs.strike = true;
        }
        if self.quote > 0 {
            cs.color = GRAY;
        }
        if let Some(url) = self.links.last() {
            cs.color = LINK;
            cs.underline = true;
            cs.link = Some(url.clone());
        }
        if self.table_head {
            cs.bold = true;
        }
        cs
    }

    /// The style of a new paragraph here (in a quote, a list, a table…).
    fn para_style(&self) -> ParaStyle {
        let mut ps = body_para();
        ps.left_indent = 22.0 * self.quote as f32;
        if self.quote > 0 {
            ps.role = Role::Quote;
        }
        if !self.lists.is_empty() {
            let level = (self.lists.len() - 1) as u8;
            ps.left_indent += LIST_INDENT * (level as f32 + 1.0);
            ps.space_after = 3.0;
            if self.item_marker {
                ps.list = Some(List { numbered: *self.lists.last().unwrap_or(&false), level });
            }
        }
        if let Some((t, row, col)) = self.table {
            ps.cell = Some(Cell { table: t, row, col, span: 1 });
            ps.space_after = 2.0;
            ps.left_indent = 0.0;
        }
        ps
    }

    fn start(&mut self, ps: ParaStyle) {
        self.flush();
        self.pstyle = ps;
        self.open = true;
    }

    fn push(&mut self, t: &str, cs: CharStyle) {
        if !self.open {
            let ps = self.para_style();
            self.start(ps);
            self.item_marker = false;
        }
        self.text.push_str(t);
        self.runs.push((t.len(), cs));
    }

    fn flush(&mut self) {
        if !self.open {
            return;
        }
        self.open = false;
        let text = std::mem::take(&mut self.text);
        let runs = std::mem::take(&mut self.runs);
        let first = runs.first().map(|r| r.1.clone()).unwrap_or_else(|| self.char_style());
        let mut p = Para::new(&text, Rc::new(first), std::mem::take(&mut self.pstyle));
        if !text.is_empty() {
            p.runs = runs.into_iter().filter(|r| r.0 > 0).map(|(len, style)| Run { len, style: Rc::new(style) }).collect();
        }
        self.paras.push(p);
    }

    fn event(&mut self, ev: Event) {
        match ev {
            Event::Start(tag) => self.open_tag(tag),
            Event::End(tag) => self.close_tag(tag),
            Event::Text(t) => {
                if self.image > 0 {
                    return;
                }
                if self.code_block {
                    // Each line of the code is a paragraph of its own (on the gray band).
                    let mut lines = t.split('\n').peekable();
                    while let Some(line) = lines.next() {
                        if line.is_empty() && lines.peek().is_none() {
                            break;
                        }
                        let mut ps = self.para_style();
                        ps.list = None;
                        ps.space_after = 0.0;
                        ps.line_spacing = 1.0;
                        self.start(ps);
                        let cs = CharStyle { family: MONO.into(), size: 10.5, highlight: Some(CODE_BG), ..body_style() };
                        // An empty line of code still gets its band.
                        self.push(if line.is_empty() { " " } else { line }, cs);
                        self.flush();
                    }
                } else {
                    let cs = self.char_style();
                    self.push(&t, cs);
                }
            }
            Event::Code(t) => {
                let cs = CharStyle { family: MONO.into(), size: 11.0, highlight: Some(CODE_BG), ..self.char_style() };
                self.push(&t, cs);
            }
            Event::SoftBreak => {
                let cs = self.char_style();
                self.push(" ", cs);
            }
            Event::HardBreak => {
                // A new line inside the same block: a paragraph with the same style, without
                // the list marker and the space between paragraphs.
                let mut ps = self.pstyle.clone();
                ps.list = None;
                if let Some(last) = Some(&mut self.pstyle) {
                    last.space_after = 0.0;
                }
                self.start(ps);
            }
            Event::Rule => {
                let mut ps = self.para_style();
                ps.align = Align::Center;
                ps.space_before = 6.0;
                self.start(ps);
                let cs = CharStyle { color: [170, 170, 176, 255], ..body_style() };
                self.push("— — —", cs);
                self.flush();
            }
            Event::TaskListMarker(done) => {
                let cs = self.char_style();
                self.push(if done { "☑ " } else { "☐ " }, cs);
            }
            Event::Html(t) | Event::InlineHtml(t) => {
                let cs = CharStyle { family: MONO.into(), color: GRAY, ..self.char_style() };
                let t = t.trim_end_matches('\n');
                if !t.is_empty() {
                    self.push(t, cs);
                }
            }
            Event::FootnoteReference(n) => {
                let cs = CharStyle { script: 1, ..self.char_style() };
                self.push(&n, cs);
            }
            Event::InlineMath(t) | Event::DisplayMath(t) => {
                let cs = CharStyle { family: MONO.into(), ..self.char_style() };
                self.push(&t, cs);
            }
        }
    }

    fn open_tag(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                if self.table.is_none() {
                    let ps = self.para_style();
                    self.start(ps);
                    self.item_marker = false;
                }
            }
            Tag::Heading { level, .. } => {
                self.heading = Some(level);
                let mut ps = self.para_style();
                heading_para(level as usize, &mut ps);
                self.start(ps);
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quote += 1;
            }
            Tag::CodeBlock(kind) => {
                self.flush();
                self.code_block = true;
                // A small gap before the code (and the language, gray, as a caption).
                if let CodeBlockKind::Fenced(lang) = kind
                    && !lang.is_empty()
                {
                    let mut ps = self.para_style();
                    ps.list = None;
                    ps.space_after = 1.0;
                    self.start(ps);
                    let cs = CharStyle { family: MONO.into(), size: 9.0, color: GRAY, ..body_style() };
                    self.push(&lang, cs);
                    self.flush();
                }
            }
            Tag::List(start) => {
                self.flush();
                self.lists.push(start.is_some());
            }
            Tag::Item => {
                self.flush();
                self.item_marker = true;
            }
            Tag::Table(_) => {
                self.flush();
                self.next_table += 1;
                self.tables.insert(self.next_table, TableProps::default());
                self.table = Some((self.next_table, 0, 0));
            }
            Tag::TableHead => {
                self.table_head = true;
                if let Some(t) = self.table.as_mut() {
                    t.2 = 0;
                }
            }
            Tag::TableRow => {
                if let Some(t) = self.table.as_mut() {
                    t.2 = 0;
                }
            }
            Tag::TableCell => {
                let ps = self.para_style();
                self.start(ps);
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self.links.push(Rc::from(dest_url.as_ref())),
            Tag::Image { dest_url, title, .. } => {
                self.image += 1;
                match self.load_image(&dest_url) {
                    Some(img) => {
                        let cs = CharStyle { image: Some(img), ..body_style() };
                        let mut c = [0u8; 4];
                        self.push(NOTE_CHAR.encode_utf8(&mut c), cs);
                    }
                    // A picture from the internet (or missing): its name, in brackets.
                    None => {
                        let name = if title.is_empty() { dest_url.to_string() } else { title.to_string() };
                        let cs = CharStyle { color: GRAY, italic: true, ..self.char_style() };
                        self.push(&format!("[{name}]"), cs);
                    }
                }
            }
            _ => {}
        }
    }

    fn close_tag(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                if self.table.is_none() {
                    self.flush();
                }
            }
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = None;
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quote = self.quote.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                self.code_block = false;
                // The space after the last line of code.
                if let Some(p) = self.paras.last_mut() {
                    p.style.space_after = 8.0;
                }
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
                // The space after the whole list.
                if self.lists.is_empty()
                    && let Some(p) = self.paras.last_mut()
                {
                    p.style.space_after = 8.0;
                }
            }
            TagEnd::Item => {
                // An item with no text (only a sublist) still opened its marker line.
                if self.item_marker {
                    let ps = self.para_style();
                    self.start(ps);
                }
                self.flush();
                self.item_marker = false;
            }
            TagEnd::Table => {
                self.flush();
                self.table = None;
                if let Some(p) = self.paras.last_mut() {
                    p.style.space_after = 8.0;
                }
            }
            TagEnd::TableHead => {
                self.flush();
                self.table_head = false;
                if let Some(t) = self.table.as_mut() {
                    t.1 += 1;
                }
            }
            TagEnd::TableRow => {
                self.flush();
                if let Some(t) = self.table.as_mut() {
                    t.1 += 1;
                }
            }
            TagEnd::TableCell => {
                // An empty cell still has its paragraph.
                if !self.open {
                    let ps = self.para_style();
                    self.start(ps);
                }
                self.flush();
                if let Some(t) = self.table.as_mut() {
                    t.2 += 1;
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => self.image = self.image.saturating_sub(1),
            _ => {}
        }
    }

    /// A picture of the computer (a path, or `file://`); the ones from the internet are not
    /// fetched.
    fn load_image(&self, url: &str) -> Option<Image> {
        if url.contains("://") && !url.starts_with("file://") {
            return None;
        }
        let path = PathBuf::from(url.strip_prefix("file://").unwrap_or(url));
        let path = if path.is_absolute() { path } else { self.base.as_ref()?.join(path) };
        let img = Image::from_bytes(std::fs::read(path).ok()?)?;
        // At most the width of a page column (about 16 cm).
        let (w, h) = img.fit(450.0, 600.0);
        Some(Image { w, h, src: Some(Rc::from(url)), ..img })
    }
}

/// The Markdown as a whole HTML page (one file, with its style sheet inside).
pub fn to_html(src: &str, title: &str) -> String {
    let mut body = String::new();
    pulldown_cmark::html::push_html(&mut body, Parser::new_ext(src, options()));
    let title = title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>\n{CSS}</style>\n</head>\n<body>\n<main>\n{body}</main>\n</body>\n</html>\n"
    )
}

const CSS: &str = "body { margin: 0; background: #fff; color: #1d1d1f; font: 16px/1.6 -apple-system, \"Helvetica Neue\", Helvetica, Arial, sans-serif; }
main { max-width: 760px; margin: 0 auto; padding: 40px 24px; }
h1, h2, h3, h4, h5, h6 { line-height: 1.25; margin: 1.4em 0 0.5em; }
h1 { font-size: 2em; } h2 { font-size: 1.55em; } h3 { font-size: 1.25em; }
a { color: #0066cc; }
code, pre { font-family: \"DejaVu Sans Mono\", Menlo, Consolas, monospace; font-size: 0.9em; }
code { background: #eeeef1; padding: 0.1em 0.3em; border-radius: 4px; }
pre { background: #eeeef1; padding: 12px 14px; border-radius: 6px; overflow-x: auto; }
pre code { background: none; padding: 0; }
blockquote { margin: 1em 0; padding: 0 1em; color: #646468; border-left: 3px solid #d0d0d6; }
table { border-collapse: collapse; margin: 1em 0; }
th, td { border: 1px solid #c8c8ce; padding: 6px 10px; text-align: left; }
th { background: #f4f4f6; }
img { max-width: 100%; }
hr { border: 0; border-top: 1px solid #d0d0d6; margin: 2em 0; }
li > input[type=checkbox] { margin-right: 0.4em; }
@media (prefers-color-scheme: dark) {
  body { background: #1e1e20; color: #e8e8ea; }
  a { color: #4ea3ff; }
  code, pre { background: #2c2c30; }
  blockquote { color: #a0a0a6; border-color: #48484e; }
  th, td { border-color: #48484e; } th { background: #2a2a2e; }
}
";

/// What Insert puts in the source: (text before the selection, text after it, what goes
/// alone when nothing is selected). The selection, if any, goes in the middle.
pub fn snippet(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match id {
        "md-h1" => ("# ", "", "Título"),
        "md-h2" => ("## ", "", "Título"),
        "md-h3" => ("### ", "", "Título"),
        "md-bold" => ("**", "**", "negrito"),
        "md-italic" => ("*", "*", "itálico"),
        "md-strike" => ("~~", "~~", "riscado"),
        "md-code" => ("`", "`", "código"),
        "md-link" => ("[", "](https://)", "texto do link"),
        "md-image" => ("![", "](imagem.png)", "descrição"),
        "md-list" => ("- ", "", "item"),
        "md-numbered" => ("1. ", "", "item"),
        "md-task" => ("- [ ] ", "", "tarefa"),
        "md-quote" => ("> ", "", "citação"),
        "md-codeblock" => ("```\n", "\n```", "código"),
        "md-table" => ("| Coluna 1 | Coluna 2 |\n| --- | --- |\n| ", " |  |", "valor"),
        "md-rule" => ("\n---\n", "", ""),
        _ => return None,
    })
}

/// The blocks that start a line: inserted at the beginning of the line when the cursor is
/// in its middle.
pub fn starts_line(id: &str) -> bool {
    matches!(id, "md-h1" | "md-h2" | "md-h3" | "md-list" | "md-numbered" | "md-task" | "md-quote" | "md-codeblock" | "md-table" | "md-rule")
}

/// The letter of a title of `level` (1 to 6): size and italic (always bold).
fn heading_letter(level: usize) -> (f32, bool) {
    match level {
        1 => (24.0, false),
        2 => (19.0, false),
        3 => (15.0, false),
        4 => (13.0, false),
        5 => (12.5, false),
        _ => (12.0, true),
    }
}

/// The paragraph of a title of `level`: the space around it and its role (the outline).
fn heading_para(level: usize, ps: &mut ParaStyle) {
    let (before, after, role) = match level {
        1 => (18.0, 8.0, Role::Chapter),
        2 => (16.0, 6.0, Role::Section),
        3 => (12.0, 4.0, Role::Subsection),
        _ => (10.0, 4.0, Role::Body),
    };
    ps.space_before = before;
    ps.space_after = after;
    ps.role = role;
}

/// The level of a title paragraph (0 = not a title): by its role, or a whole bold
/// paragraph of the sizes of the titles 4 to 6.
fn heading_level(p: &Para) -> usize {
    match p.style.role {
        Role::Chapter => return 1,
        Role::Section => return 2,
        Role::Subsection => return 3,
        _ => {}
    }
    let st: Vec<&CharStyle> = p.spans().filter(|s| s.1 > s.0).map(|s| s.2.as_ref()).collect();
    if p.style.list.is_some() || p.style.cell.is_some() || st.is_empty() || !st.iter().all(|s| s.bold) {
        return 0;
    }
    match st[0].size {
        x if (x - 13.0).abs() < 0.01 => 4,
        x if (x - 12.5).abs() < 0.01 => 5,
        x if (x - 12.0).abs() < 0.01 && st.iter().all(|s| s.italic) => 6,
        _ => 0,
    }
}

/// A line of code (all of it in the monospace letter on the gray band).
fn is_code_line(p: &Para) -> bool {
    p.style.cell.is_none() && p.spans().filter(|s| s.1 > s.0).all(|s| s.2.family == MONO && s.2.highlight.is_some()) && p.spans().any(|s| s.1 > s.0)
}

/// The small gray caption with the language of a code block.
fn is_code_caption(p: &Para) -> bool {
    let st: Vec<&CharStyle> = p.spans().filter(|s| s.1 > s.0).map(|s| s.2.as_ref()).collect();
    !st.is_empty() && st.iter().all(|s| s.family == MONO && s.highlight.is_none() && (s.size - 9.0).abs() < 0.01)
}

fn is_rule(p: &Para) -> bool {
    p.text == "— — —" && p.style.align == Align::Center
}

/// The text of a paragraph with the inline marks: bold, italic, struck, code, links, images.
fn inline(p: &Para) -> String {
    inline_with(p, false, false)
}

/// As `inline`, without the bold (or the italic) that is the style of the block itself (a
/// title, the head of a table).
fn inline_with(p: &Para, no_bold: bool, no_italic: bool) -> String {
    inline_map(p, no_bold, no_italic).0
}

/// `inline_with`, and where each byte of the paragraph's text went in the Markdown (to keep
/// the cursor in its place when a line is shown raw).
fn inline_map(p: &Para, no_bold: bool, no_italic: bool) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut map = vec![0usize; p.text.len() + 1];
    let mut open_link: Option<Rc<str>> = None;
    let spans: Vec<(usize, usize, Rc<CharStyle>)> = p.spans().filter(|s| s.1 > s.0).map(|s| (s.0, s.1, s.2.clone())).collect();
    for (a, b, st) in spans {
        let text = &p.text[a..b];
        if open_link.as_deref() != st.link.as_deref() {
            if let Some(url) = open_link.take() {
                out.push_str(&format!("]({url})"));
            }
            if let Some(url) = &st.link {
                out.push('[');
                open_link = Some(url.clone());
            }
        }
        if let Some(img) = &st.image {
            let src = img.src.as_deref().unwrap_or("imagem.png");
            for m in map.iter_mut().take(b).skip(a) {
                *m = out.len();
            }
            out.push_str(&format!("![]({src})"));
            continue;
        }
        if st.family == MONO && st.highlight.is_some() {
            let ticks = if text.contains('`') { "``" } else { "`" };
            out.push_str(ticks);
            for k in 0..text.len() {
                map[a + k] = out.len() + k;
            }
            out.push_str(text);
            out.push_str(ticks);
            continue;
        }
        // The marks go around the words, not the spaces at the ends.
        let core = text.trim();
        if core.is_empty() {
            for k in 0..text.len() {
                map[a + k] = out.len() + k;
            }
            out.push_str(text);
            continue;
        }
        let lead_len = text.len() - text.trim_start().len();
        let (lead, trail) = (&text[..lead_len], &text[text.trim_end().len()..]);
        let mut marks = String::new();
        if st.bold && !no_bold {
            marks.push_str("**");
        }
        if st.italic && !no_italic {
            marks.push('*');
        }
        if st.strike {
            marks.push_str("~~");
        }
        let close: String = marks.chars().rev().collect();
        for k in 0..lead.len() {
            map[a + k] = out.len() + k;
        }
        out.push_str(lead);
        out.push_str(&marks);
        let core_at = a + lead_len;
        for (k, c) in core.char_indices() {
            if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '~') {
                out.push('\\');
            }
            for j in 0..c.len_utf8() {
                map[core_at + k + j] = out.len() + j;
            }
            out.push(c);
        }
        let trail_at = core_at + core.len();
        out.push_str(&close);
        for k in 0..trail.len() {
            map[trail_at + k] = out.len() + k;
        }
        out.push_str(trail);
    }
    if let Some(url) = open_link {
        out.push_str(&format!("]({url})"));
    }
    map[p.text.len()] = out.len();
    (out, map)
}

/// The rich document of the preview written back as Markdown (what the visual editing
/// changed goes to the source).
pub fn to_markdown(doc: &Doc) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let paras = &doc.paras;
    let mut i = 0;
    while i < paras.len() {
        let p = &paras[i];
        // The line being written in the preview: as it is (unless it is part of a list).
        if is_raw(p) && !is_list_line(&p.text) {
            if !p.text.trim().is_empty() {
                blocks.push(p.text.clone());
            }
            i += 1;
            continue;
        }
        // A table: its cells by row and column.
        if let Some(c) = p.style.cell {
            let mut grid: Vec<Vec<String>> = Vec::new();
            while i < paras.len() && paras[i].style.cell.is_some_and(|x| x.table == c.table) {
                let cell = paras[i].style.cell.unwrap();
                let (r, col) = (cell.row as usize, cell.col as usize);
                while grid.len() <= r {
                    grid.push(Vec::new());
                }
                while grid[r].len() <= col {
                    grid[r].push(String::new());
                }
                let t = inline_with(&paras[i], r == 0, false).replace('|', "\\|");
                let cell_text = &mut grid[r][col];
                if !cell_text.is_empty() {
                    cell_text.push(' ');
                }
                cell_text.push_str(t.trim());
                i += 1;
            }
            let cols = grid.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let mut t = String::new();
            for (r, row) in grid.iter().enumerate() {
                let cells: Vec<String> = (0..cols).map(|k| row.get(k).cloned().unwrap_or_default()).collect();
                t.push_str(&format!("| {} |\n", cells.join(" | ")));
                if r == 0 {
                    t.push_str(&format!("|{}\n", " --- |".repeat(cols)));
                }
            }
            blocks.push(t.trim_end().to_string());
            continue;
        }
        // A block of code (with the caption of its language, if any).
        if is_code_caption(p) && paras.get(i + 1).is_some_and(is_code_line) || is_code_line(p) {
            let lang = if is_code_caption(p) {
                i += 1;
                p.text.clone()
            } else {
                String::new()
            };
            let mut t = format!("```{lang}\n");
            while i < paras.len() && is_code_line(&paras[i]) {
                let line = &paras[i].text;
                t.push_str(if line == " " { "" } else { line });
                t.push('\n');
                i += 1;
            }
            t.push_str("```");
            blocks.push(t);
            continue;
        }
        // A list: its items one after the other (no empty line between them); the item being
        // written in the preview goes in it as it is.
        let in_list = |q: &Para| q.style.cell.is_none() && (q.style.list.is_some() || (is_raw(q) && is_list_line(&q.text)));
        if in_list(p) {
            let mut t = String::new();
            // The counters of the numbered items, by level.
            let mut counters = [0u32; 9];
            while i < paras.len() && in_list(&paras[i]) {
                let q = &paras[i];
                if is_raw(q) {
                    t.push_str(&q.text);
                    t.push('\n');
                    i += 1;
                    continue;
                }
                let l = q.style.list.unwrap();
                let lv = (l.level as usize).min(8);
                for c in counters.iter_mut().skip(lv + 1) {
                    *c = 0;
                }
                let indent = "    ".repeat(lv);
                let mut text = inline(q);
                let task = if let Some(rest) = text.strip_prefix("☑ ") {
                    text = rest.to_string();
                    "[x] "
                } else if let Some(rest) = text.strip_prefix("☐ ") {
                    text = rest.to_string();
                    "[ ] "
                } else {
                    ""
                };
                let marker = if l.numbered {
                    counters[lv] += 1;
                    format!("{}. ", counters[lv])
                } else {
                    "- ".to_string()
                };
                t.push_str(&format!("{indent}{marker}{task}{text}\n"));
                i += 1;
            }
            blocks.push(t.trim_end().to_string());
            continue;
        }
        let level = heading_level(p);
        let text = if level > 0 { inline_with(p, true, level == 6) } else { inline(p) };
        let line = if level > 0 {
            format!("{} {}", "#".repeat(level), text.trim())
        } else if is_rule(p) {
            "---".to_string()
        } else if p.style.role == Role::Quote {
            // The quotes one after the other make one quote.
            let mut t = format!("> {text}");
            while paras.get(i + 1).is_some_and(|n| n.style.role == Role::Quote && n.style.list.is_none() && n.style.cell.is_none()) {
                i += 1;
                t.push_str(&format!("\n>\n> {}", inline(&paras[i])));
            }
            t
        } else if text.trim().is_empty() {
            i += 1;
            continue;
        } else {
            // A paragraph that would start like a mark of Markdown keeps its first letter plain.
            let starts = ["#", "-", "+", ">", "|"];
            if starts.iter().any(|m| text.starts_with(m)) || text.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
                format!("\\{text}")
            } else {
                text
            }
        };
        blocks.push(line);
        i += 1;
    }
    let mut out = blocks.join("\n\n");
    out.push('\n');
    out
}

/// The mark of the line shown raw in the preview (an impossible tab stop: it goes with the
/// paragraph through Enter and is never in a real document).
const RAW_TAB: f32 = -7777.0;

fn is_raw(p: &Para) -> bool {
    p.style.tabs.first() == Some(&RAW_TAB)
}

fn raw_para_style() -> ParaStyle {
    ParaStyle { tabs: vec![RAW_TAB], ..body_para() }
}

/// A line of a list item in Markdown ("- ", "* ", "+ ", "1. ", after its indent).
fn is_list_line(t: &str) -> bool {
    let t = t.trim_start();
    if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") || t == "-" {
        return true;
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ") || &t[digits..] == ".")
}

/// The Markdown of one paragraph (the line it is), its length before the text, and where
/// each byte of the text went in it.
fn para_markdown(p: &Para) -> (String, Vec<usize>) {
    let level = heading_level(p);
    let (body, map) = if level > 0 { inline_map(p, true, level == 6) } else { inline_map(p, false, false) };
    let prefix = if level > 0 {
        format!("{} ", "#".repeat(level))
    } else if let Some(l) = p.style.list {
        let indent = "    ".repeat(l.level as usize);
        let marker = if l.numbered { "1. " } else { "- " };
        // A task: its box written as "[ ]" / "[x]" (the box is the start of the text).
        format!("{indent}{marker}")
    } else if p.style.role == Role::Quote {
        "> ".to_string()
    } else {
        String::new()
    };
    let mut line = format!("{prefix}{body}");
    let mut map: Vec<usize> = map.into_iter().map(|m| m + prefix.len()).collect();
    if let Some(rest) = line.strip_prefix(&format!("{prefix}☑ ")) {
        let shift = "☑ ".len() as isize - "[x] ".len() as isize;
        line = format!("{prefix}[x] {rest}");
        map = map.into_iter().map(|m| (m as isize - shift).max(prefix.len() as isize) as usize).collect();
    } else if let Some(rest) = line.strip_prefix(&format!("{prefix}☐ ")) {
        let shift = "☐ ".len() as isize - "[ ] ".len() as isize;
        line = format!("{prefix}[ ] {rest}");
        map = map.into_iter().map(|m| (m as isize - shift).max(prefix.len() as isize) as usize).collect();
    }
    if is_rule(p) {
        return ("---".into(), vec![0; p.text.len() + 1]);
    }
    (line, map)
}

/// Can this paragraph be shown raw (not code, not a table cell, not the caption of code)?
fn can_be_raw(p: &Para) -> bool {
    p.style.cell.is_none() && !is_code_line(p) && !is_code_caption(p)
}

/// Shows paragraph `k` raw: its Markdown, with the marks, in the plain letter.
fn make_raw(doc: &mut Doc, k: usize) {
    let (line, map) = para_markdown(&doc.paras[k]);
    let cursor = doc.cursor;
    let at = if cursor.p == k { map.get(cursor.o).copied().unwrap_or(line.len()).min(line.len()) } else { 0 };
    let len = doc.paras[k].text.len();
    doc.set_cursor(crate::rich::Pos::new(k, 0), false);
    doc.set_cursor(crate::rich::Pos::new(k, len), true);
    doc.replace_selection(vec![Para::new(&line, Rc::new(body_style()), raw_para_style())], false);
    doc.set_para_styles(k, k, vec![raw_para_style()]);
    doc.set_cursor(crate::rich::Pos::new(k, at), false);
    doc.typing = None;
}

/// Turns the raw paragraph `k` back into what its Markdown means. Returns how many
/// paragraphs it became.
fn render_raw(doc: &mut Doc, k: usize) -> usize {
    let text = doc.paras[k].text.clone();
    let cursor = doc.cursor;
    let indent = text.len() - text.trim_start().len();
    let list = is_list_line(&text);
    // A list item keeps its level (by the indent); anything else is read from its first letter
    // (four spaces would make it code).
    let src = text.trim_start();
    let mut new: Vec<Para> = if src.trim().is_empty() { vec![Para::new("", Rc::new(body_style()), body_para())] } else { to_doc(src, None).paras };
    if new.is_empty() {
        new.push(Para::new("", Rc::new(body_style()), body_para()));
    }
    if list {
        let level = (indent.div_ceil(4)).min(8) as u8;
        for p in new.iter_mut() {
            if let Some(l) = p.style.list.as_mut() {
                l.level = level;
                p.style.left_indent = LIST_INDENT * (level as f32 + 1.0);
            }
        }
        if let Some(last) = new.last_mut() {
            last.style.space_after = 3.0;
        }
    }
    let styles: Vec<ParaStyle> = new.iter().map(|p| p.style.clone()).collect();
    let n = new.len();
    doc.set_cursor(crate::rich::Pos::new(k, 0), false);
    doc.set_cursor(crate::rich::Pos::new(k, text.len()), true);
    doc.replace_selection(new, false);
    doc.set_para_styles(k, k + n - 1, styles);
    // The cursor where it was (after the paragraphs this one became, if it was below).
    let p = if cursor.p > k { cursor.p + n - 1 } else { cursor.p };
    let p = p.min(doc.paras.len() - 1);
    doc.set_cursor(crate::rich::Pos::new(p, cursor.o.min(doc.paras[p].text.len())), false);
    n
}

/// The live preview, as in Obsidian and Typora: the line of the cursor shows its Markdown (to
/// see and edit the marks); the others are what it means. `active`: the preview has the
/// keyboard (otherwise every line is shown as what it means). True if something changed.
pub fn live_preview(doc: &mut Doc, active: bool) -> bool {
    if doc.paras.is_empty() {
        return false;
    }
    let mut changed = false;
    let mut cur = doc.cursor.p.min(doc.paras.len() - 1);
    // Enter in a list item: the next one starts with its marker; Enter in an empty one ends
    // the list.
    if active && cur > 0 && is_raw(&doc.paras[cur]) && is_raw(&doc.paras[cur - 1]) && doc.paras[cur].text.is_empty() && doc.cursor.o == 0 {
        let prev = doc.paras[cur - 1].text.clone();
        if is_list_line(&prev) {
            let indent: String = prev.chars().take_while(|c| *c == ' ').collect();
            let t = prev.trim_start();
            let (marker, rest) = match t.split_once(' ') {
                Some((m, r)) => (m.to_string(), r),
                None => (t.to_string(), ""),
            };
            let task = rest.starts_with("[ ] ") || rest.starts_with("[x] ") || rest == "[ ]" || rest == "[x]";
            let content = if task { rest.get(4..).unwrap_or("") } else { rest };
            if content.trim().is_empty() {
                // An empty item: it goes, and the line is plain.
                doc.set_cursor(crate::rich::Pos::new(cur - 1, 0), false);
                doc.set_cursor(crate::rich::Pos::new(cur, 0), true);
                doc.delete_selection();
                cur -= 1;
            } else {
                let next = match marker.trim_end_matches(['.', ')']).parse::<u32>() {
                    Ok(n) => format!("{}{}", n + 1, &marker[marker.len() - 1..]),
                    Err(_) => marker,
                };
                let mark = format!("{indent}{next} {}", if task { "[ ] " } else { "" });
                doc.insert_text(&mark);
            }
            changed = true;
        }
    }
    // The raw lines that are not the cursor's become what they mean (from the end, so the
    // indexes before stay).
    for k in (0..doc.paras.len()).rev() {
        if is_raw(&doc.paras[k]) && !(active && k == cur) {
            let n = render_raw(doc, k);
            if k < cur {
                cur += n - 1;
            }
            changed = true;
        }
    }
    // The cursor's line shows its Markdown.
    if active {
        let cur = doc.cursor.p.min(doc.paras.len() - 1);
        if !is_raw(&doc.paras[cur]) && can_be_raw(&doc.paras[cur]) {
            make_raw(doc, cur);
            changed = true;
        }
    }
    changed
}

/// Insert (the menu, the right click): the Markdown around the selection, or with a
/// placeholder, selected so that typing replaces it.
pub fn insert_snippet(doc: &mut Doc, id: &str) {
    let Some((pre, post, alone)) = snippet(id) else { return };
    let sel = doc.selected_text();
    let (a, _) = doc.selection();
    let line = doc.paras[a.p].text.clone();
    let mut lead = "";
    if starts_line(id) && !doc.has_selection() {
        if matches!(id, "md-codeblock" | "md-table" | "md-rule") {
            if !line.trim().is_empty() {
                let end = crate::rich::Pos::new(a.p, line.len());
                doc.set_cursor(end, false);
                lead = "\n\n";
            }
        } else if !line.is_empty() {
            doc.set_cursor(crate::rich::Pos::new(a.p, 0), false);
            doc.insert_text(pre);
            return;
        }
    }
    let middle = if sel.is_empty() { alone } else { sel.as_str() };
    let start = doc.offset_of(doc.selection().0) + lead.len() + pre.len();
    let text = format!("{lead}{pre}{middle}{post}");
    doc.insert_text(&text);
    if sel.is_empty() && !alone.is_empty() {
        let a = doc.pos_of_offset(start);
        let b = doc.pos_of_offset(start + alone.len());
        doc.set_cursor(a, false);
        doc.set_cursor(b, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(d: &Doc) -> Vec<String> {
        d.paras.iter().map(|p| p.text.clone()).collect()
    }

    #[test]
    fn headings_lists_and_styles() {
        let d = to_doc("# Título\n\nUm **forte** e *leve* com `x`.\n\n- um\n- dois\n  1. sub\n\n> dito\n", None);
        assert_eq!(texts(&d), ["Título", "Um forte e leve com x.", "um", "dois", "sub", "dito"]);
        assert_eq!(d.paras[0].style.role, Role::Chapter);
        assert!(d.paras[0].runs[0].style.bold && d.paras[0].runs[0].style.size == 24.0);
        let p = &d.paras[1];
        let bold: String = p.spans().filter(|s| s.2.bold).map(|s| p.text[s.0..s.1].to_string()).collect();
        assert_eq!(bold, "forte");
        let mono: String = p.spans().filter(|s| s.2.family == MONO).map(|s| p.text[s.0..s.1].to_string()).collect();
        assert_eq!(mono, "x");
        assert_eq!(d.paras[2].style.list, Some(List { numbered: false, level: 0 }));
        assert_eq!(d.paras[4].style.list, Some(List { numbered: true, level: 1 }));
        assert!(d.paras[5].style.left_indent > 0.0 && d.paras[5].runs[0].style.color == GRAY);
    }

    #[test]
    fn code_blocks_and_tables() {
        let d = to_doc("```rust\nfn main() {}\n\nlet x;\n```\n\n| A | B |\n|---|---|\n| 1 |  |\n", None);
        assert_eq!(texts(&d), ["rust", "fn main() {}", " ", "let x;", "A", "B", "1", ""]);
        assert!(d.paras[1].runs[0].style.family == MONO && d.paras[1].runs[0].style.highlight.is_some());
        let cells: Vec<(u16, u16)> = d.paras[4..].iter().map(|p| p.style.cell.map(|c| (c.row, c.col)).unwrap()).collect();
        assert_eq!(cells, [(0, 0), (0, 1), (1, 0), (1, 1)]);
        assert!(d.paras[4].runs[0].style.bold && !d.paras[6].runs[0].style.bold);
        assert!(d.tables.contains_key(&d.paras[4].style.cell.unwrap().table));
    }

    #[test]
    fn tasks_links_and_html() {
        let d = to_doc("- [x] feita\n- [ ] não\n\nVeja [o site](https://a.b).\n", None);
        assert_eq!(texts(&d)[..2], ["☑ feita".to_string(), "☐ não".to_string()]);
        let p = &d.paras[2];
        let link: String = p.spans().filter(|s| s.2.underline).map(|s| p.text[s.0..s.1].to_string()).collect();
        assert_eq!(link, "o site");
        let html = to_html("# Oi\n\n| a |\n|---|\n| b |\n", "Doc <1>");
        assert!(html.contains("<h1>Oi</h1>") && html.contains("<table>") && html.contains("<title>Doc &lt;1&gt;</title>"));
    }

    /// The PDF comes out of the preview (with the letters embedded).
    #[test]
    fn pdf_from_markdown() {
        let d = to_doc("# Relatório\n\nTexto com **negrito** e `código`.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\nfn x() {}\n```\n\n1. um\n2. dois\n", None);
        let fb = crate::fontbook::FontBook::new();
        let pdf = crate::view::export_pdf(&d, &fb, "Relatório");
        assert!(pdf.starts_with(b"%PDF") && pdf.len() > 2000, "{} bytes", pdf.len());
    }

    /// Markdown → preview → Markdown keeps what was written.
    #[test]
    fn round_trip() {
        let src = "# Título\n\nUm **forte**, *leve*, ~~fora~~, `x` e [link](https://a.b).\n\n## Lista\n\n- um\n- [x] feita\n    1. sub\n    2. sub2\n\n> dito\n\n```rust\nfn a() {}\n\nlet b;\n```\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n---\n\nFim.\n";
        let back = to_markdown(&to_doc(src, None));
        assert_eq!(back, src, "\n--- got ---\n{back}");
        // And again: the same.
        assert_eq!(to_markdown(&to_doc(&back, None)), back);
    }

    /// The live preview: the cursor's line raw, the others rendered.
    #[test]
    fn live_preview_as_in_obsidian() {
        let mut d = to_doc("", None);
        live_preview(&mut d, true);
        assert!(is_raw(&d.paras[0]));
        d.insert_text("# Oi");
        live_preview(&mut d, true);
        // Still the cursor's line: the marks are seen.
        assert_eq!(d.paras[0].text, "# Oi");
        d.insert_text("\n");
        live_preview(&mut d, true);
        // Out of it: a title.
        assert_eq!(d.paras[0].text, "Oi");
        assert_eq!(heading_level(&d.paras[0]), 1);
        assert!(is_raw(&d.paras[1]));
        // A list: Enter starts the next item, Enter on an empty one ends the list.
        d.insert_text("- um **forte**");
        live_preview(&mut d, true);
        d.insert_text("\n");
        live_preview(&mut d, true);
        assert_eq!(d.paras[2].text, "- ");
        d.insert_text("dois");
        d.insert_text("\n");
        live_preview(&mut d, true);
        d.insert_text("\n");
        live_preview(&mut d, true);
        d.insert_text("fim");
        assert_eq!(to_markdown(&d), "# Oi\n\n- um **forte**\n- dois\n\nfim\n");
        // Going back up to the title: it shows its Markdown again, cursor in the same word.
        d.set_cursor(crate::rich::Pos::new(0, 1), false);
        live_preview(&mut d, true);
        assert_eq!(d.paras[0].text, "# Oi");
        assert_eq!(d.cursor.o, 3);
        // Without the keyboard: everything rendered.
        live_preview(&mut d, false);
        assert!(d.paras.iter().all(|p| !is_raw(p)));
        assert_eq!(to_markdown(&d), "# Oi\n\n- um **forte**\n- dois\n\nfim\n");
    }

    #[test]
    fn empty_and_paths() {
        assert_eq!(to_doc("", None).paras.len(), 1);
        assert!(is_md_path(Path::new("a/LEIA-ME.MD")) && !is_md_path(Path::new("a.txt")));
    }
}
