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

/// The marks the Markdown would mean here, escaped (only where they would be read).
fn escape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '~') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The text of a paragraph with the inline marks: bold, italic, struck, code, links, images.
fn inline(p: &Para) -> String {
    inline_with(p, false, false)
}

/// As `inline`, without the bold (or the italic) that is the style of the block itself (a
/// title, the head of a table).
fn inline_with(p: &Para, no_bold: bool, no_italic: bool) -> String {
    let mut out = String::new();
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
            out.push_str(&format!("![]({src})"));
            continue;
        }
        if st.family == MONO && st.highlight.is_some() {
            let ticks = if text.contains('`') { "``" } else { "`" };
            out.push_str(&format!("{ticks}{text}{ticks}"));
            continue;
        }
        // The marks go around the words, not the spaces at the ends.
        let core = text.trim();
        if core.is_empty() {
            out.push_str(text);
            continue;
        }
        let (lead, trail) = (&text[..text.len() - text.trim_start().len()], &text[text.trim_end().len()..]);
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
        out.push_str(lead);
        out.push_str(&marks);
        out.push_str(&escape(core));
        out.push_str(&close);
        out.push_str(trail);
    }
    if let Some(url) = open_link {
        out.push_str(&format!("]({url})"));
    }
    out
}

/// The rich document of the preview written back as Markdown (what the visual editing
/// changed goes to the source).
pub fn to_markdown(doc: &Doc) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let paras = &doc.paras;
    let mut i = 0;
    while i < paras.len() {
        let p = &paras[i];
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
        // A list: its items one after the other (no empty line between them).
        if p.style.list.is_some() {
            let mut t = String::new();
            // The counters of the numbered items, by level.
            let mut counters = [0u32; 9];
            while i < paras.len() && paras[i].style.list.is_some() && paras[i].style.cell.is_none() {
                let q = &paras[i];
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

/// The shortcuts of Markdown while writing in the preview (as in Notion): "# " at the start
/// of a line makes a title, "- " a list, "1. " a numbered one, "[] " a task, "> " a quote,
/// "``` " a line of code; "**word**", "*word*", "~~word~~" and "`word`" style themselves
/// when closed. True if one was applied.
pub fn apply_shortcuts(doc: &mut Doc) -> bool {
    if doc.has_selection() {
        return false;
    }
    let mut any = false;
    // A mark at the start of the line (typed slowly or fast: the paragraph starts with it).
    if line_shortcut(doc) {
        any = true;
    }
    // Marks closed inside the paragraph (several, if typed at once).
    for _ in 0..8 {
        if !inline_shortcut(doc) {
            break;
        }
        any = true;
    }
    any
}

/// "# ", "- ", "1. ", "[] ", "> ", "``` " at the start of the paragraph being written.
fn line_shortcut(doc: &mut Doc) -> bool {
    let pos = doc.cursor;
    let Some(p) = doc.paras.get(pos.p) else { return false };
    let plain_para = p.style.list.is_none() && p.style.cell.is_none() && heading_level(p) == 0 && p.style.role != Role::Quote && !is_code_line(p);
    if !plain_para {
        return false;
    }
    let text = p.text.clone();
    // The mark goes; the cursor keeps its place in the text.
    let strip = |doc: &mut Doc, n: usize| {
        doc.delete_range(crate::rich::Pos::new(pos.p, 0), crate::rich::Pos::new(pos.p, n));
        doc.set_cursor(crate::rich::Pos::new(pos.p, pos.o.saturating_sub(n)), false);
    };
    for level in (1..=6).rev() {
        let mark = format!("{} ", "#".repeat(level));
        if text.starts_with(&mark) && pos.o >= mark.len() {
            strip(doc, mark.len());
            let (size, italic) = heading_letter(level);
            doc.set_para_style(&|ps| heading_para(level, ps));
            set_whole_para_letter(doc, pos.p, &|s| {
                s.size = size;
                s.bold = true;
                s.italic = italic;
            });
            return true;
        }
    }
    let marks: [(&str, u8); 11] = [("- [ ] ", 2), ("- [] ", 2), ("[ ] ", 2), ("[] ", 2), ("- ", 0), ("* ", 0), ("+ ", 0), ("1. ", 1), ("1) ", 1), ("> ", 3), ("``` ", 4)];
    for (mark, kind) in marks {
        if !text.starts_with(mark) || pos.o < mark.len() {
            continue;
        }
        strip(doc, mark.len());
        match kind {
            0 => doc.set_list(Some(false)),
            1 => doc.set_list(Some(true)),
            2 => {
                doc.set_list(Some(false));
                let keep = doc.cursor;
                doc.set_cursor(crate::rich::Pos::new(pos.p, 0), false);
                doc.insert_text("☐ ");
                doc.set_cursor(crate::rich::Pos::new(pos.p, keep.o + "☐ ".len()), false);
            }
            3 => {
                doc.set_para_style(&|ps| {
                    ps.role = Role::Quote;
                    ps.left_indent = 22.0;
                });
                set_whole_para_letter(doc, pos.p, &|s| s.color = GRAY);
            }
            _ => {
                doc.set_para_style(&|ps| {
                    ps.space_after = 0.0;
                    ps.line_spacing = 1.0;
                });
                set_whole_para_letter(doc, pos.p, &|s| {
                    s.family = MONO.into();
                    s.size = 10.5;
                    s.highlight = Some(CODE_BG);
                });
            }
        }
        return true;
    }
    false
}

/// One pair of marks closed in the paragraph being written ("**x**", "~~x~~", "`x`", "*x*"):
/// the marks go and the inside gets the style.
fn inline_shortcut(doc: &mut Doc) -> bool {
    let pos = doc.cursor;
    let Some(p) = doc.paras.get(pos.p) else { return false };
    if is_code_line(p) {
        return false;
    }
    let text = p.text.clone();
    for (mark, apply) in [("**", 0u8), ("~~", 2), ("`", 3), ("*", 1)] {
        let mut from = 0;
        while let Some(rel) = text[from..].find(mark) {
            let open = from + rel;
            let inner_start = open + mark.len();
            let Some(rel2) = text[inner_start..].find(mark) else { break };
            let close = inner_start + rel2;
            let inner = &text[inner_start..close];
            // "*" that is half of "**" does not count, and the inside is words (no empty, no
            // spaces at its ends).
            let half_bold = mark == "*" && (text[..open].ends_with('*') || text[close + 1..].starts_with('*') || inner.starts_with('*'));
            if inner.is_empty() || inner.starts_with(' ') || inner.ends_with(' ') || half_bold {
                from = open + mark.len();
                continue;
            }
            // Already in the style (a literal mark of the text, written back escaped): skip.
            let a = crate::rich::Pos::new(pos.p, open);
            doc.delete_range(crate::rich::Pos::new(pos.p, close), crate::rich::Pos::new(pos.p, close + mark.len()));
            doc.delete_range(a, crate::rich::Pos::new(pos.p, inner_start));
            let b = crate::rich::Pos::new(pos.p, open + inner.len());
            doc.set_cursor(a, false);
            doc.set_cursor(b, true);
            doc.set_char_style(&|s| match apply {
                0 => s.bold = true,
                1 => s.italic = true,
                2 => s.strike = true,
                _ => {
                    s.family = MONO.into();
                    s.highlight = Some(CODE_BG);
                }
            });
            // The cursor back where it was (minus the marks taken before it).
            let removed = if pos.o >= close + mark.len() { 2 * mark.len() } else if pos.o > inner_start { mark.len() } else { 0 };
            let o = pos.o.saturating_sub(removed).min(doc.paras[pos.p].text.len());
            doc.set_cursor(crate::rich::Pos::new(pos.p, o), false);
            // What is typed next, right after the styled word, is plain again.
            if o == open + inner.len() {
                doc.typing = Some(Rc::new(CharStyle { link: None, ..body_style() }));
            }
            return true;
        }
    }
    false
}

/// The letter of a whole paragraph changed (and of what is typed in it).
fn set_whole_para_letter(doc: &mut Doc, p: usize, f: &dyn Fn(&mut CharStyle)) {
    let end = doc.paras[p].text.len();
    let keep = doc.cursor;
    doc.set_cursor(crate::rich::Pos::new(p, 0), false);
    doc.set_cursor(crate::rich::Pos::new(p, end), true);
    if end == 0 {
        // Nothing written yet: what is typed next gets the letter.
        doc.set_cursor(keep, false);
        let mut cs = (*doc.typing_style()).clone();
        f(&mut cs);
        doc.typing = Some(Rc::new(cs));
        return;
    }
    doc.set_char_style(f);
    doc.set_cursor(keep, false);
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

    /// The shortcuts while writing in the preview.
    #[test]
    fn shortcuts_as_in_notion() {
        let typed = |text: &str| {
            let mut d = to_doc("", None);
            for ch in text.chars() {
                d.insert_text(&ch.to_string());
                apply_shortcuts(&mut d);
            }
            d
        };
        let d = typed("# Oi");
        assert_eq!(d.paras[0].text, "Oi");
        assert_eq!(heading_level(&d.paras[0]), 1);
        let d = typed("- item");
        assert_eq!((d.paras[0].text.as_str(), d.paras[0].style.list.map(|l| l.numbered)), ("item", Some(false)));
        let d = typed("1. um");
        assert_eq!(d.paras[0].style.list.map(|l| l.numbered), Some(true));
        let d = typed("[] tarefa");
        assert_eq!(d.paras[0].text, "☐ tarefa");
        let d = typed("bem **forte** aqui");
        let p = &d.paras[0];
        assert_eq!(p.text, "bem forte aqui");
        let bold: String = p.spans().filter(|s| s.2.bold).map(|s| p.text[s.0..s.1].to_string()).collect();
        assert_eq!(bold, "forte");
        let d = typed("um *leve* e `cod` fim");
        assert_eq!(d.paras[0].text, "um leve e cod fim");
        assert_eq!(to_markdown(&d), "um *leve* e `cod` fim\n");
        // Markdown out of what was written visually.
        assert_eq!(to_markdown(&typed("# Oi")), "# Oi\n");
        // Typed at once (fast, or pasted): the same.
        let mut d = to_doc("", None);
        d.insert_text("- item com **forte** e *leve* aqui");
        apply_shortcuts(&mut d);
        assert_eq!(to_markdown(&d), "- item com **forte** e *leve* aqui\n");
        assert_eq!(d.paras[0].text, "item com forte e leve aqui");
    }

    #[test]
    fn empty_and_paths() {
        assert_eq!(to_doc("", None).paras.len(), 1);
        assert!(is_md_path(Path::new("a/LEIA-ME.MD")) && !is_md_path(Path::new("a.txt")));
    }
}
