//! The Markdown mode: the source is edited as plain text (in a monospace letter) and the
//! preview is the same rich document the editor draws, made from the Markdown here. The
//! PDF comes from that document (the exporter of the editor); the HTML straight from the
//! Markdown, with its own style sheet.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::rich::{Align, Cell, CharStyle, Doc, Image, List, Para, ParaStyle, Role, Run, TableProps, LIST_INDENT, NOTE_CHAR, RULE_TAB};
use pulldown_cmark::BlockQuoteKind;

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
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_GFM | Options::ENABLE_MATH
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
    let src = boxes_apart(src);
    for ev in Parser::new_ext(&src, options()) {
        b.event(ev);
    }
    b.flush();
    // A box alone at the start of a paragraph ("[ ] text", not in a list): a checkbox.
    for p in b.paras.iter_mut() {
        if p.style.list.is_none() && p.style.cell.is_none() && !is_code_line(p) {
            for (m, on) in [("[ ] ", false), ("[] ", false), ("[x] ", true), ("[X] ", true)] {
                if p.text.starts_with(m) {
                    replace_start(p, m.len(), if on { BOX_ON } else { BOX_OFF });
                    break;
                }
            }
        }
    }
    let mut doc = Doc::new();
    if !b.paras.is_empty() {
        doc.paras = b.paras;
    }
    doc.tables = b.tables;
    doc.body = (Rc::new(body_style()), body_para());
    doc
}

/// The lines that start with a box ("[ ] text") are paragraphs of their own (a blank line
/// before them), out of the blocks of code.
fn boxes_apart(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 16);
    let mut fence: Option<&str> = None;
    let mut prev_blank = true;
    for line in src.split('\n') {
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
        } else if t.starts_with("```") {
            fence = Some("```");
        } else if t.starts_with("~~~") {
            fence = Some("~~~");
        } else if !prev_blank && line.len() - t.len() <= 3 && ["[ ] ", "[] ", "[x] ", "[X] "].iter().any(|m| t.starts_with(m)) {
            out.push('\n');
        }
        prev_blank = line.trim().is_empty();
        out.push_str(line);
        out.push('\n');
    }
    out.pop();
    out
}

/// Puts `new` in place of the first `n` bytes of the paragraph (in the style of its start).
fn replace_start(p: &mut Para, n: usize, new: &str) {
    let rest = p.text[n..].to_string();
    let mut cut = n;
    let mut runs = Vec::new();
    for r in &p.runs {
        if cut >= r.len {
            cut -= r.len;
            continue;
        }
        runs.push(Run { len: r.len - cut, style: r.style.clone() });
        cut = 0;
    }
    let first = p.runs.first().map(|r| r.style.clone()).unwrap_or_default();
    runs.insert(0, Run { len: new.len(), style: first });
    runs.retain(|r| r.len > 0);
    p.text = format!("{new}{rest}");
    p.runs = runs;
    p.restyle(0, 0, &|_| {});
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
    /// Inside <u>…</u> and <mark>…</mark>.
    underline: u32,
    mark: u32,
    /// The callout being made (`> [!NOTE]`…): its label still to go at the start of its text.
    callout: Option<BlockQuoteKind>,
    callout_label: bool,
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
        if self.underline > 0 {
            cs.underline = true;
        }
        if self.mark > 0 {
            cs.highlight = Some(MARK);
        }
        if let Some(k) = self.callout {
            cs.highlight = Some(callout_bg(k));
            cs.color = [40, 40, 44, 255];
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
                ps.list = Some(List { numbered: *self.lists.last().unwrap_or(&false), level, def: None, start: None });
            }
        }
        if let Some((t, row, col)) = self.table {
            ps.cell = Some(Cell { table: t, row, col, span: 1, vmerge: crate::rich::VMerge::None });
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
                ps.space_before = 4.0;
                ps.space_after = 10.0;
                ps.tabs = vec![RULE_TAB];
                self.start(ps);
                self.flush();
            }
            Event::TaskListMarker(done) => {
                let cs = self.char_style();
                self.push(if done { "☑ " } else { "☐ " }, cs);
            }
            Event::InlineHtml(t) if matches!(t.trim().to_ascii_lowercase().as_str(), "<u>" | "</u>" | "<mark>" | "</mark>") => {
                match t.trim().to_ascii_lowercase().as_str() {
                    "<u>" => self.underline += 1,
                    "</u>" => self.underline = self.underline.saturating_sub(1),
                    "<mark>" => self.mark += 1,
                    _ => self.mark = self.mark.saturating_sub(1),
                }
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
            Event::InlineMath(t) => {
                let cs = CharStyle { family: MONO.into(), italic: true, color: MATH, ..self.char_style() };
                self.push(&t, cs);
            }
            // An equation of its own: centered, on a paragraph of its own.
            Event::DisplayMath(t) => {
                self.flush();
                let mut ps = self.para_style();
                ps.align = Align::Center;
                ps.list = None;
                self.start(ps);
                let cs = CharStyle { family: MONO.into(), italic: true, color: MATH, size: 13.0, ..body_style() };
                self.push(t.trim(), cs);
                self.flush();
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
                    // A callout: its label (Nota, Dica…) in bold at the start of its text.
                    if let Some(k) = self.callout.filter(|_| std::mem::take(&mut self.callout_label)) {
                        let cs = CharStyle { bold: true, ..self.char_style() };
                        self.push(&format!("{} ", callout_label(k)), cs);
                    }
                }
            }
            Tag::Heading { level, .. } => {
                self.heading = Some(level);
                let mut ps = self.para_style();
                heading_para(level as usize, &mut ps);
                self.start(ps);
            }
            Tag::BlockQuote(kind) => {
                self.flush();
                self.quote += 1;
                if kind.is_some() {
                    self.callout = kind;
                    self.callout_label = true;
                }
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
                self.callout = None;
                self.callout_label = false;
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
        "md-underline" => ("<u>", "</u>", "sublinhado"),
        "md-mark" => ("<mark>", "</mark>", "destaque"),
        "md-math" => ("$", "$", "x^2"),
        "md-code" => ("`", "`", "código"),
        "md-link" => ("[", "](https://)", "texto do link"),
        "md-image" => ("![", "](imagem.png)", "descrição"),
        "md-list" => ("- ", "", "item"),
        "md-numbered" => ("1. ", "", "item"),
        "md-task" => ("- [ ] ", "", "tarefa"),
        "md-quote" => ("> ", "", "citação"),
        "md-callout" => ("> [!NOTE]\n> ", "", "texto do destaque"),
        "md-mathblock" => ("$$\n", "\n$$", "E = mc^2"),
        "md-codeblock" => ("```\n", "\n```", "código"),
        "md-table" => ("| Coluna 1 | Coluna 2 |\n| --- | --- |\n| ", " |  |", "valor"),
        "md-rule" => ("\n---\n", "", ""),
        _ => return None,
    })
}

/// The blocks that start a line: inserted at the beginning of the line when the cursor is
/// in its middle.
pub fn starts_line(id: &str) -> bool {
    matches!(id, "md-h1" | "md-h2" | "md-h3" | "md-list" | "md-numbered" | "md-task" | "md-quote" | "md-callout" | "md-mathblock" | "md-codeblock" | "md-table" | "md-rule")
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
    p.style.tabs.first() == Some(&RULE_TAB)
}

const MARK: [u8; 4] = [255, 236, 140, 255];
const MATH: [u8; 4] = [60, 60, 130, 255];

/// The kinds of callout (GitHub and Obsidian read them too): the Markdown name, the label
/// shown, and the color behind the text.
const CALLOUTS: [(BlockQuoteKind, &str, &str, [u8; 4]); 5] = [
    (BlockQuoteKind::Note, "NOTE", "Nota:", [222, 236, 255, 255]),
    (BlockQuoteKind::Tip, "TIP", "Dica:", [220, 245, 226, 255]),
    (BlockQuoteKind::Important, "IMPORTANT", "Importante:", [236, 226, 255, 255]),
    (BlockQuoteKind::Warning, "WARNING", "Atenção:", [255, 241, 210, 255]),
    (BlockQuoteKind::Caution, "CAUTION", "Cuidado:", [255, 224, 224, 255]),
];

fn callout_bg(k: BlockQuoteKind) -> [u8; 4] {
    CALLOUTS.iter().find(|c| c.0 == k).map_or(CODE_BG, |c| c.3)
}

fn callout_label(k: BlockQuoteKind) -> &'static str {
    CALLOUTS.iter().find(|c| c.0 == k).map_or("", |c| c.2)
}

fn callout_label_of(name: &str) -> &'static str {
    CALLOUTS.iter().find(|c| c.1 == name).map_or("", |c| c.2)
}

/// An equation on a paragraph of its own (centered, all of it in the letter of equations).
fn is_display_math(p: &Para) -> bool {
    p.style.align == Align::Center && p.spans().any(|s| s.1 > s.0) && p.spans().filter(|s| s.1 > s.0).all(|s| s.2.family == MONO && s.2.italic && s.2.color == MATH && (s.2.size - 13.0).abs() < 0.01)
}

/// A callout paragraph: its Markdown name and the text after its label.
fn callout_of(p: &Para) -> Option<(&'static str, usize)> {
    if p.style.role != Role::Quote {
        return None;
    }
    let first = p.spans().find(|s| s.1 > s.0)?;
    CALLOUTS.iter().find(|c| p.text.starts_with(c.2) && first.2.bold && first.2.highlight == Some(c.3)).map(|c| (c.1, (c.2.len() + 1).min(p.text.len())))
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
        // An equation: as it is between dollars.
        if st.family == MONO && st.italic && st.color == MATH && st.highlight.is_none() {
            out.push('$');
            for k in 0..text.len() {
                map[a + k] = out.len() + k;
            }
            out.push_str(text);
            out.push('$');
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
        // The marks that open (and, backwards, close) around the words.
        let mut pairs: Vec<(&str, &str)> = Vec::new();
        if st.bold && !no_bold {
            pairs.push(("**", "**"));
        }
        if st.italic && !no_italic {
            pairs.push(("*", "*"));
        }
        if st.strike {
            pairs.push(("~~", "~~"));
        }
        // Underline has no mark in Markdown: HTML, as Notion and Obsidian write it (a link is
        // underlined by itself).
        if st.underline && st.link.is_none() {
            pairs.push(("<u>", "</u>"));
        }
        if st.highlight == Some(MARK) {
            pairs.push(("<mark>", "</mark>"));
        }
        let marks: String = pairs.iter().map(|p| p.0).collect();
        let close: String = pairs.iter().rev().map(|p| p.1).collect();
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
        if is_raw(p) && !is_list_line(&raw_line(p)) {
            // The raw lines one after the other are one block (a block of code, a table being
            // written).
            let mut lines = Vec::new();
            while i < paras.len() && is_raw(&paras[i]) && !is_list_line(&raw_line(&paras[i])) {
                lines.push(shortcut_line(&raw_line(&paras[i])));
                i += 1;
            }
            let t = lines.join("\n");
            if !t.trim().is_empty() {
                blocks.push(t.trim_matches('\n').to_string());
            }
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
        let in_list = |q: &Para| q.style.cell.is_none() && (q.style.list.is_some() || (is_raw(q) && is_list_line(&raw_line(q))));
        if in_list(p) {
            let mut t = String::new();
            // The counters of the numbered items, by level.
            let mut counters = [0u32; 9];
            while i < paras.len() && in_list(&paras[i]) {
                let q = &paras[i];
                if is_raw(q) {
                    t.push_str(&raw_line(q));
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
        } else if is_display_math(p) {
            format!("$$\n{}\n$$", p.text)
        } else if let Some((name, _)) = callout_of(p) {
            // A callout: its kind on the first line, its text (without the label) after it.
            let label = format!("**{}**", callout_label_of(name));
            let body = text.strip_prefix(&label).unwrap_or(&text).trim_start().to_string();
            let mut t = format!("> [!{name}]\n> {body}");
            while paras.get(i + 1).is_some_and(|n| n.style.role == Role::Quote && callout_of(n).is_none() && n.style.list.is_none() && n.style.cell.is_none()) {
                i += 1;
                t.push_str(&format!("\n>\n> {}", inline(&paras[i])));
            }
            t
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
        } else if let Some(rest) = text.strip_prefix(BOX_OFF) {
            format!("[ ] {rest}")
        } else if let Some(rest) = text.strip_prefix(BOX_ON) {
            format!("[x] {rest}")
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
/// paragraph through Enter and is never in a real document). The stops after it keep the block
/// mark of the line ("# ", "- ", "> "…), hidden while the line is styled as its block.
const RAW_TAB: f32 = -7777.0;

/// The box of a task at the start of the text of its line (as in the rendered task).
const BOX_OFF: &str = "☐ ";
const BOX_ON: &str = "☑ ";

fn is_raw(p: &Para) -> bool {
    p.style.tabs.first() == Some(&RAW_TAB)
}

/// The hidden block mark of a raw line ("" for a plain line).
fn raw_prefix(p: &Para) -> String {
    if !is_raw(p) {
        return String::new();
    }
    p.style.tabs.iter().skip(1).filter_map(|f| char::from_u32((-f - 10000.0).round() as u32)).collect()
}

/// The box of a task line (checked or not) and its length in the text.
fn raw_box(p: &Para) -> Option<(bool, usize)> {
    let prefix = raw_prefix(p);
    if !prefix.is_empty() && !is_list_line(&prefix) {
        return None;
    }
    if p.text.starts_with(BOX_OFF) {
        Some((false, BOX_OFF.len()))
    } else if p.text.starts_with(BOX_ON) {
        Some((true, BOX_ON.len()))
    } else {
        None
    }
}

/// The whole Markdown of a raw line: its hidden mark, its box and its text.
fn raw_line(p: &Para) -> String {
    let prefix = raw_prefix(p);
    match raw_box(p) {
        Some((done, n)) => format!("{prefix}[{}] {}", if done { "x" } else { " " }, &p.text[n..]),
        None => format!("{prefix}{}", p.text),
    }
}

/// The style of a line whose block mark is `prefix` (a title, an item, a quote…): of the
/// paragraph and of its letter, as the rendered block has them.
fn block_style(prefix: &str, boxed: bool) -> (ParaStyle, CharStyle) {
    if prefix.is_empty() {
        return (body_para(), body_style());
    }
    let sample = shortcut_line(&format!("{prefix}{}x", if boxed { "[ ] " } else { "" }));
    let indent = sample.len() - sample.trim_start().len();
    let d = to_doc(sample.trim_start(), None);
    let Some(p) = d.paras.last() else { return (body_para(), body_style()) };
    let mut ps = p.style.clone();
    if let Some(l) = ps.list.as_mut() {
        l.level = (indent.div_ceil(4)).min(8) as u8;
        ps.left_indent = LIST_INDENT * (l.level as f32 + 1.0);
        ps.space_after = 3.0;
    }
    let mut cs = (**p.style_at(p.text.len())).clone();
    cs.link = None;
    cs.image = None;
    (ps, cs)
}

fn raw_para_style(prefix: &str, boxed: bool) -> ParaStyle {
    let (mut ps, _) = block_style(prefix, boxed);
    ps.tabs = std::iter::once(RAW_TAB).chain(prefix.chars().map(|c| -(10000.0 + c as u32 as f32))).collect();
    ps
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

/// The block mark at the start of a Markdown line, complete (with the space after it): a title
/// ("# "), an item ("- ", "1. ", indented for the levels), a task box after an item ("[ ] ",
/// "[x] "; "[ ] " / "[] " alone is the shortcut of Notion), a quote ("> ") and its callout
/// ("[!NOTE] "). Returns the mark (without the box), the box, and where the text starts.
fn split_prefix(line: &str) -> (String, Option<bool>, usize) {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let src = &line[indent..];
    let mut at;
    let mut prefix = String::new();
    // A title: up to six '#' and a space (at most three spaces before).
    let hashes = src.chars().take_while(|c| *c == '#').count();
    if indent <= 3 && (1..=6).contains(&hashes) && src[hashes..].starts_with(' ') {
        return (line[..indent + hashes + 1].to_string(), None, indent + hashes + 1);
    }
    let digits = src.chars().take_while(|c| c.is_ascii_digit()).count();
    if src.starts_with("- ") || src.starts_with("* ") || src.starts_with("+ ") {
        at = indent + 2;
    } else if (1..=9).contains(&digits) && (src[digits..].starts_with(". ") || src[digits..].starts_with(") ")) {
        at = indent + digits + 2;
    } else if indent <= 3 && src.starts_with("> ") {
        at = indent + 2;
        prefix.push_str(&line[..at]);
        // A callout: its kind right after the quote mark.
        if let Some(rest) = line[at..].strip_prefix("[!")
            && let Some((name, _)) = rest.split_once("] ")
            && CALLOUTS.iter().any(|c| c.1.eq_ignore_ascii_case(name))
        {
            prefix.push_str(&format!("[!{}] ", name.to_ascii_uppercase()));
            at += 2 + name.len() + 2;
        }
        return (prefix, None, at);
    } else if indent <= 3 {
        // A box alone: a checkbox (without the bullet of an item).
        for (m, done) in [("[ ] ", false), ("[] ", false), ("[x] ", true), ("[X] ", true)] {
            if src.starts_with(m) {
                return (String::new(), Some(done), indent + m.len());
            }
        }
        return (String::new(), None, 0);
    } else {
        return (String::new(), None, 0);
    }
    prefix.push_str(&line[..at]);
    for (m, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
        if line[at..].starts_with(m) {
            return (prefix, Some(done), at + m.len());
        }
    }
    (prefix, None, at)
}

/// The Markdown of one paragraph (the line it is), its length before the text, and where
/// each byte of the text went in it.
fn para_markdown(p: &Para) -> (String, Vec<usize>) {
    let level = heading_level(p);
    let (body, map) = if level > 0 { inline_map(p, true, level == 6) } else { inline_map(p, false, false) };
    let mut prefix = if level > 0 {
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
    // A plain paragraph that starts like a block mark keeps its first letter plain.
    if prefix.is_empty() && !is_rule(p) && (split_prefix(&body).2 > 0 || ["#", ">", "|", "```", "$$"].iter().any(|m| body.starts_with(m))) {
        prefix.push('\\');
    }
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
    if is_display_math(p) {
        return (format!("$${}$$", p.text), (0..=p.text.len()).map(|k| k + 2).collect());
    }
    // A callout: "> [!NOTE] text" on its line (the label is not in the Markdown).
    if let Some((name, at)) = callout_of(p) {
        let label = format!("> **{}**", callout_label_of(name));
        if let Some(rest) = line.strip_prefix(&label) {
            let head = format!("> [!{name}] ");
            let rest = rest.trim_start();
            let shift = (line.len() - rest.len()) as isize - head.len() as isize;
            let new_line = format!("{head}{rest}");
            let map = map.into_iter().enumerate().map(|(k, m)| if k < at { head.len() } else { (m as isize - shift).max(head.len() as isize) as usize }).collect();
            return (new_line, map);
        }
    }
    (line, map)
}

/// Can this paragraph be shown raw (not code, not a table cell, not the caption of code)?
fn can_be_raw(p: &Para) -> bool {
    p.style.cell.is_none() && !is_code_line(p) && !is_code_caption(p)
}

/// Puts the line `line` in the raw paragraph `k`: its block mark hidden (the paragraph styled as
/// the block), the box of a task as a box, the rest as text; the cursor at `at` in `line`.
fn set_raw_line(doc: &mut Doc, k: usize, line: &str, at: usize) {
    let (prefix, boxed, rest) = split_prefix(line);
    let boxs = match boxed {
        Some(true) => BOX_ON,
        Some(false) => BOX_OFF,
        None => "",
    };
    let text = format!("{boxs}{}", &line[rest..]);
    let o = if at <= rest { boxs.len() } else { boxs.len() + at - rest };
    let ps = raw_para_style(&prefix, boxed.is_some());
    let len = doc.paras[k].text.len();
    if doc.paras[k].text != text {
        doc.set_cursor(crate::rich::Pos::new(k, 0), false);
        doc.set_cursor(crate::rich::Pos::new(k, len), true);
        doc.replace_selection(vec![Para::new(&text, Rc::new(body_style()), ps.clone())], false);
    }
    if doc.paras[k].style != ps {
        doc.set_para_styles(k, k, vec![ps]);
    }
    doc.set_cursor(crate::rich::Pos::new(k, o.min(doc.paras[k].text.len())), false);
    doc.typing = None;
}

/// Shows paragraph `k` raw: its Markdown, with the marks (the block mark hidden, the line
/// styled as its block).
fn make_raw(doc: &mut Doc, k: usize) {
    let (line, map) = para_markdown(&doc.paras[k]);
    let cursor = doc.cursor;
    let at = if cursor.p == k { map.get(cursor.o).copied().unwrap_or(line.len()).min(line.len()) } else { 0 };
    doc.group(|d| set_raw_line(d, k, &line, at));
}

/// The shortcuts of Notion written on a line, as the Markdown they mean: "[ ]" / "[]" / "[x]" at
/// the start is a task, '" ' a quote, and "> [!NOTE] text" a callout with its text.
fn shortcut_line(t: &str) -> String {
    let indent = &t[..t.len() - t.trim_start().len()];
    let src = t.trim_start();
    for (m, done) in [("[ ]", false), ("[]", false), ("[x]", true), ("[X]", true)] {
        if let Some(rest) = src.strip_prefix(m)
            && !rest.starts_with('(')
            && !rest.starts_with('[')
        {
            return format!("{indent}[{}] {}", if done { "x" } else { " " }, rest.trim_start());
        }
    }
    if let Some(rest) = src.strip_prefix("\" ") {
        return format!("> {rest}");
    }
    if let Some(rest) = src.strip_prefix("> [!")
        && let Some((name, text)) = rest.split_once(']')
        && CALLOUTS.iter().any(|c| c.1.eq_ignore_ascii_case(name))
        && !text.trim().is_empty()
    {
        return format!("> [!{}]\n> {}", name.to_ascii_uppercase(), text.trim_start());
    }
    t.to_string()
}

/// Turns the raw paragraphs `k..=e` back into what their Markdown means. Returns how many
/// paragraphs they became.
fn render_range(doc: &mut Doc, k: usize, e: usize) -> usize {
    let cursor = doc.cursor;
    let lines: Vec<String> = (k..=e).map(|i| raw_line(&doc.paras[i])).collect();
    let single = k == e;
    let line = if single { shortcut_line(&lines[0]) } else { lines.join("\n") };
    let indent = line.len() - line.trim_start().len();
    let list = single && is_list_line(&line);
    // A list item keeps its level (by the indent); a line alone is read from its first letter
    // (four spaces would make it code).
    let src = if single { line.trim_start() } else { line.as_str() };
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
    let end_len = doc.paras[e].text.len();
    doc.set_cursor(crate::rich::Pos::new(k, 0), false);
    doc.set_cursor(crate::rich::Pos::new(e, end_len), true);
    doc.replace_selection(new, false);
    doc.set_para_styles(k, k + n - 1, styles);
    // The cursor where it was (after the paragraphs these became, if it was below).
    let p = if cursor.p > e { cursor.p + n - 1 - (e - k) } else { cursor.p.min(k + n - 1) };
    let p = p.min(doc.paras.len() - 1);
    doc.set_cursor(crate::rich::Pos::new(p, cursor.o.min(doc.paras[p].text.len())), false);
    n
}

/// A line that opens (and closes) a block of several lines: a fence of code or of an equation.
fn fence_of(line: &str) -> Option<&'static str> {
    let t = line.trim_start();
    if t.starts_with("```") {
        Some("```")
    } else if t.starts_with("~~~") {
        Some("~~~")
    } else if t.trim_end() == "$$" {
        Some("$$")
    } else {
        None
    }
}

fn is_table_line(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

/// The raw lines that go together: (first, last, kept raw, a block of code/equation). A block of
/// code or an equation goes from its fence to the one that closes it, a table is its lines one
/// after the other; anything else is a line alone. A group is kept raw while the cursor is in
/// it (or, for an open fence or a table, on the line right after it).
fn raw_groups(doc: &Doc, cur: usize, active: bool) -> Vec<(usize, usize, bool, bool)> {
    let mut out = Vec::new();
    let n = doc.paras.len();
    let mut k = 0;
    while k < n {
        if !is_raw(&doc.paras[k]) {
            k += 1;
            continue;
        }
        let line = raw_line(&doc.paras[k]);
        let mut e = k;
        if raw_prefix(&doc.paras[k]).is_empty() && let Some(f) = fence_of(&line) {
            let mut closed = false;
            while e + 1 < n && is_raw(&doc.paras[e + 1]) {
                e += 1;
                if doc.paras[e].text.trim() == f {
                    closed = true;
                    break;
                }
            }
            let keep = active && (k..=e).contains(&cur) || (!closed && active && cur == e + 1);
            out.push((k, e, keep, true));
        } else if raw_prefix(&doc.paras[k]).is_empty() && is_table_line(&line) {
            while e + 1 < n && is_raw(&doc.paras[e + 1]) && raw_prefix(&doc.paras[e + 1]).is_empty() && is_table_line(&doc.paras[e + 1].text) {
                e += 1;
            }
            let keep = active && (k..=e + 1).contains(&cur);
            out.push((k, e, keep, false));
        } else {
            out.push((k, k, active && k == cur, false));
        }
        k = e + 1;
    }
    out
}

/// The letter of a raw line as it is written: the marks of Markdown in gray, the text between
/// them already in its style (bold, italic, code, link…), as in Obsidian. `code`: a line of a
/// block of code or of an equation (all of it in the monospace letter).
fn style_raw(doc: &mut Doc, k: usize, code: bool) {
    let p = &doc.paras[k];
    let prefix = raw_prefix(p);
    let boxed = raw_box(p);
    let (_, base) = block_style(&prefix, boxed.is_some());
    let mark = CharStyle { color: [150, 150, 156, 255], bold: false, italic: false, ..base.clone() };
    let text = p.text.clone();
    let mut palette: Vec<CharStyle> = vec![base.clone(), mark.clone()];
    let mut at_style = vec![0usize; text.len()];
    let start = boxed.map_or(0, |b| b.1);
    let inline = &text[start..];
    let intern = |cs: CharStyle, palette: &mut Vec<CharStyle>| -> usize {
        palette.iter().position(|x| *x == cs).unwrap_or_else(|| {
            palette.push(cs);
            palette.len() - 1
        })
    };
    if code {
        let mono = CharStyle { family: MONO.into(), ..body_style() };
        let i = intern(mono, &mut palette);
        at_style.iter_mut().for_each(|s| *s = i);
    } else {
        let mut events = Parser::new_ext(inline, options()).into_offset_iter().peekable();
        // Only a line that is a paragraph is read for its marks (a lone "---" or "| a |" is text).
        if matches!(events.peek(), Some((Event::Start(Tag::Paragraph), _))) {
            for s in at_style.iter_mut().skip(start) {
                *s = 1;
            }
            let (mut bold, mut italic, mut strike, mut under, mut hl, mut link, mut img) = (0, 0, 0, 0, 0, 0, 0);
            for (ev, r) in events {
                let r = (r.start + start).min(text.len())..(r.end + start).min(text.len());
                let d = if matches!(ev, Event::DisplayMath(_)) { 2 } else { 1 };
                let styled = |extra: &dyn Fn(&mut CharStyle)| {
                    let mut cs = base.clone();
                    cs.bold |= bold > 0;
                    cs.italic |= italic > 0 || img > 0;
                    cs.strike |= strike > 0;
                    cs.underline |= under > 0 || link > 0;
                    if hl > 0 {
                        cs.highlight = Some(MARK);
                    }
                    if link > 0 {
                        cs.color = LINK;
                    }
                    extra(&mut cs);
                    cs
                };
                match ev {
                    Event::Start(Tag::Strong) => bold += 1,
                    Event::End(TagEnd::Strong) => bold -= 1,
                    Event::Start(Tag::Emphasis) => italic += 1,
                    Event::End(TagEnd::Emphasis) => italic -= 1,
                    Event::Start(Tag::Strikethrough) => strike += 1,
                    Event::End(TagEnd::Strikethrough) => strike -= 1,
                    Event::Start(Tag::Link { .. }) => link += 1,
                    Event::End(TagEnd::Link) => link -= 1,
                    Event::Start(Tag::Image { .. }) => img += 1,
                    Event::End(TagEnd::Image) => img -= 1,
                    Event::InlineHtml(t) => match t.trim().to_ascii_lowercase().as_str() {
                        "<u>" => under += 1,
                        "</u>" => under = (under - 1).max(0),
                        "<mark>" => hl += 1,
                        "</mark>" => hl = (hl - 1).max(0),
                        _ => {}
                    },
                    Event::Text(_) | Event::FootnoteReference(_) => {
                        let i = intern(styled(&|_| {}), &mut palette);
                        at_style[r].iter_mut().for_each(|s| *s = i);
                    }
                    Event::Code(c) => {
                        let ticks = (r.len().saturating_sub(c.len())) / 2;
                        let i = intern(styled(&|cs| {
                            cs.family = MONO.into();
                            cs.highlight = Some(CODE_BG);
                        }), &mut palette);
                        let a = (r.start + ticks).min(r.end);
                        let b = r.end.saturating_sub(ticks).max(a);
                        at_style[a..b].iter_mut().for_each(|s| *s = i);
                    }
                    Event::InlineMath(_) | Event::DisplayMath(_) => {
                        let i = intern(styled(&|cs| {
                            cs.family = MONO.into();
                            cs.italic = true;
                            cs.color = MATH;
                        }), &mut palette);
                        if r.len() >= 2 * d {
                            at_style[r.start + d..r.end - d].iter_mut().for_each(|s| *s = i);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    // The runs it should have; changed only if they differ (the paragraph is laid out again).
    let mut runs: Vec<Run> = Vec::new();
    for &s in &at_style {
        match runs.last_mut() {
            Some(r) if *r.style == palette[s] => r.len += 1,
            _ => runs.push(Run { len: 1, style: Rc::new(palette[s].clone()) }),
        }
    }
    if runs.is_empty() {
        runs.push(Run { len: 0, style: Rc::new(base) });
    }
    let p = &mut doc.paras[k];
    let same = p.runs.len() == runs.len() && p.runs.iter().zip(&runs).all(|(a, b)| a.len == b.len && *a.style == *b.style);
    if !same {
        p.runs = runs;
        p.restyle(0, 0, &|_| {});
    }
}

thread_local! {
    /// The paragraph whose Enter was already handled (the split is seen only once).
    static ENTERED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Enter on a raw line with a block mark (the line before and the new one are both raw, the
/// cursor at the start of the new one): a title ends (the new line is plain), an item goes on
/// (the next number, an empty box), an empty item or quote ends the list or the quote.
fn after_enter(doc: &mut Doc, cur: usize) -> bool {
    if cur == 0 || doc.cursor.o != 0 || !is_raw(&doc.paras[cur]) || !is_raw(&doc.paras[cur - 1]) {
        return false;
    }
    let id = doc.paras[cur].id;
    if ENTERED.with(|e| e.get()) == id {
        return false;
    }
    let (prev, now) = (raw_prefix(&doc.paras[cur - 1]), raw_prefix(&doc.paras[cur]));
    let prev_box = raw_box(&doc.paras[cur - 1]);
    if (prev.is_empty() && prev_box.is_none()) || prev != now {
        return false;
    }
    ENTERED.with(|e| e.set(id));
    let prev_empty = doc.paras[cur - 1].text[prev_box.map_or(0, |b| b.1)..].trim().is_empty();
    let now_empty = doc.paras[cur].text.trim().is_empty();
    let title = prev.trim_start().starts_with('#');
    doc.group(|d| {
        if title {
            // Enter at the start of a title: an empty line above it; anywhere else: the new
            // line is plain.
            let k = if prev_empty && !now_empty { cur - 1 } else { cur };
            let t = d.paras[k].text.clone();
            set_raw_line(d, k, &t, 0);
            d.set_cursor(crate::rich::Pos::new(cur, 0), false);
        } else if prev_empty && now_empty {
            // An empty item (or quote): the list ends there, the line is plain.
            d.set_cursor(crate::rich::Pos::new(cur - 1, d.paras[cur - 1].text.len()), false);
            d.set_cursor(crate::rich::Pos::new(cur, 0), true);
            d.delete_selection();
            set_raw_line(d, cur - 1, "", 0);
        } else {
            // The next item: the next number, an empty box.
            let digits: String = prev.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
            let next = match digits.parse::<u64>() {
                Ok(n) => prev.replacen(&digits, &(n + 1).to_string(), 1),
                Err(_) => prev.replace("[!NOTE] ", "").replace("[!TIP] ", "").replace("[!IMPORTANT] ", "").replace("[!WARNING] ", "").replace("[!CAUTION] ", ""),
            };
            let rest = d.paras[cur].text.clone();
            let line = if prev_box.is_some() { format!("{next}[ ] {rest}") } else { format!("{next}{rest}") };
            let at = line.len() - rest.len();
            set_raw_line(d, cur, &line, at);
        }
    });
    true
}

/// The line an item should be, if the view changed its level (Tab, Shift+Tab) or took it out of
/// the list (Enter on an empty item): its mark with the indent of the level.
fn list_level_changed(p: &Para) -> Option<String> {
    let prefix = raw_prefix(p);
    if !is_list_line(&prefix) {
        return None;
    }
    let level = (prefix.len() - prefix.trim_start().len()).div_ceil(4);
    let line = raw_line(p);
    let rest = &line[prefix.len()..];
    match p.style.list {
        None => Some(rest.to_string()),
        Some(l) if l.level as usize != level => Some(format!("{}{}{rest}", "    ".repeat(l.level as usize), prefix.trim_start())),
        _ => None,
    }
}

/// Clicking a checkbox (in the text or on a rendered line) marks it, or takes the mark off.
/// `pos`: where it was clicked. True if it did.
pub fn toggle_box(doc: &mut Doc, pos: crate::rich::Pos) -> bool {
    let Some(p) = doc.paras.get(pos.p) else { return false };
    let on = if p.text.starts_with(BOX_OFF) {
        false
    } else if p.text.starts_with(BOX_ON) {
        true
    } else {
        return false;
    };
    let glyph = '☐'.len_utf8();
    if pos.o > glyph {
        return false;
    }
    let cursor = doc.cursor;
    doc.group(|d| {
        d.set_cursor(crate::rich::Pos::new(pos.p, 0), false);
        d.set_cursor(crate::rich::Pos::new(pos.p, glyph), true);
        d.insert_text(if on { "☐" } else { "☑" });
        d.set_cursor(if cursor.p == pos.p { crate::rich::Pos::new(pos.p, BOX_OFF.len().max(cursor.o)) } else { cursor }, false);
    });
    true
}

/// Insert a block of several lines in the preview, at the cursor (after its line): a table
/// (ready to fill, the cursor in its first cell), a block of code or an equation (raw until the
/// cursor leaves it), a callout, a divider.
pub fn insert_block(doc: &mut Doc, id: &str) {
    let k = doc.cursor.p.min(doc.paras.len() - 1);
    if id == "md-table" {
        let len = doc.paras[k].text.len();
        doc.set_cursor(crate::rich::Pos::new(k, len), false);
        crate::table::insert(doc, 2, 2);
        // The head: the names of the columns.
        let p0 = doc.cursor.p;
        doc.group(|d| {
            for (i, name) in ["Coluna 1", "Coluna 2"].iter().enumerate() {
                d.set_cursor(crate::rich::Pos::new(p0 + i, 0), false);
                d.insert_text(name);
            }
            d.set_cursor(crate::rich::Pos::new(p0 + 2, 0), false);
        });
        return;
    }
    let (lines, at, sel): (Vec<(&str, &str)>, usize, bool) = match id {
        "md-codeblock" => (vec![("", "```"), ("", "código"), ("", "```")], 1, true),
        "md-mathblock" => (vec![("", "$$"), ("", "E = mc^2"), ("", "$$")], 1, true),
        "md-callout" => (vec![("> [!NOTE] ", "texto do destaque")], 0, true),
        "md-rule" => (vec![("", "---"), ("", "")], 1, false),
        _ => return,
    };
    let empty = doc.paras[k].text.is_empty() && raw_prefix(&doc.paras[k]).is_empty();
    doc.group(|d| {
        let first = if empty {
            k
        } else {
            let len = d.paras[k].text.len();
            d.set_cursor(crate::rich::Pos::new(k, len), false);
            d.insert_text("\n");
            k + 1
        };
        d.set_cursor(crate::rich::Pos::new(first, d.paras[first].text.len()), false);
        let text: Vec<&str> = lines.iter().map(|l| l.1).collect();
        d.insert_text(&text.join("\n"));
        let styles: Vec<ParaStyle> = lines.iter().map(|l| raw_para_style(l.0, false)).collect();
        d.set_para_styles(first, first + lines.len() - 1, styles);
        let p = first + at;
        let len = d.paras[p].text.len();
        d.set_cursor(crate::rich::Pos::new(p, 0), false);
        if sel {
            d.set_cursor(crate::rich::Pos::new(p, len), true);
        }
    });
}

/// Backspace at the start of a line styled as its block: the mark comes back as text (the
/// Backspace then takes the space after it, and the line is plain, as the Markdown it is).
/// Call before the view handles the keys. True if it did.
pub fn backspace_mark(doc: &mut Doc) -> bool {
    if doc.has_selection() || doc.paras.is_empty() {
        return false;
    }
    let k = doc.cursor.p.min(doc.paras.len() - 1);
    let p = &doc.paras[k];
    if !is_raw(p) {
        return false;
    }
    let prefix = raw_prefix(p);
    let boxed = raw_box(p);
    let o = doc.cursor.o;
    let line = raw_line(p);
    match boxed {
        // A task: its box comes back as "[ ]" (the item stays).
        Some((_, n)) if o == 0 || o == n => {
            let at = prefix.len() + 4;
            let rest = line[at..].to_string();
            let shown = format!("{}{}", &line[prefix.len()..at], rest);
            doc.group(|d| {
                let len = d.paras[k].text.len();
                d.set_cursor(crate::rich::Pos::new(k, 0), false);
                d.set_cursor(crate::rich::Pos::new(k, len), true);
                d.replace_selection(vec![Para::new(&shown, Rc::new(body_style()), raw_para_style(&prefix, false))], false);
                d.set_para_styles(k, k, vec![raw_para_style(&prefix, false)]);
                d.set_cursor(crate::rich::Pos::new(k, 4), false);
            });
            true
        }
        None if o == 0 && !prefix.is_empty() => {
            // The mark as text, plain, the cursor after its space.
            doc.group(|d| {
                let len = d.paras[k].text.len();
                d.set_cursor(crate::rich::Pos::new(k, 0), false);
                d.set_cursor(crate::rich::Pos::new(k, len), true);
                d.replace_selection(vec![Para::new(&line, Rc::new(body_style()), raw_para_style("", false))], false);
                d.set_para_styles(k, k, vec![raw_para_style("", false)]);
                d.set_cursor(crate::rich::Pos::new(k, prefix.len()), false);
            });
            true
        }
        _ => false,
    }
}

/// The live preview, as in Typora: the line of the cursor shows its Markdown, styled as it is
/// written (the block mark hidden once complete, "# " and the line is a title; the inline marks
/// in gray around the styled text); the others are what it means. `active`: the preview has
/// the keyboard (otherwise every line is shown as what it means). True if something changed.
pub fn live_preview(doc: &mut Doc, active: bool) -> bool {
    if doc.paras.is_empty() {
        return false;
    }
    let mut changed = false;
    let mut cur = doc.cursor.p.min(doc.paras.len() - 1);
    // Enter on a line with a block mark.
    if active && after_enter(doc, cur) {
        changed = true;
        cur = doc.cursor.p.min(doc.paras.len() - 1);
    }
    // The raw lines that are not the cursor's become what they mean (from the end, so the
    // indexes before stay); the blocks of several lines together, when the cursor left them.
    let groups = raw_groups(doc, cur, active);
    let in_block = groups.iter().any(|g| g.2 && (g.0..=g.1).contains(&cur) && (g.0 != g.1 || g.3));
    for &(k, e, keep, _) in groups.iter().rev() {
        if !keep {
            render_range(doc, k, e);
            changed = true;
        }
    }
    if active {
        let cur = doc.cursor.p.min(doc.paras.len() - 1);
        if !is_raw(&doc.paras[cur]) && can_be_raw(&doc.paras[cur]) {
            // The cursor's line shows its Markdown.
            make_raw(doc, cur);
            changed = true;
        } else if is_raw(&doc.paras[cur]) && !in_block && let Some(line) = list_level_changed(&doc.paras[cur]) {
            // Tab / Shift+Tab (or Enter on an empty item) changed the level of the item: its mark
            // follows (four spaces a level; out of the list, no mark).
            let p = &doc.paras[cur];
            let at = match raw_box(p) {
                Some((_, n)) if doc.cursor.o >= n => line.len() - (p.text.len() - n),
                _ => line.len() - p.text.len() + doc.cursor.o,
            };
            let at = at.min(line.len());
            doc.amend_last(|d| set_raw_line(d, cur, &line, at));
            changed = true;
        } else if is_raw(&doc.paras[cur]) && !in_block {
            // A block mark just completed (its space typed): hidden, the line styled as it.
            let p = &doc.paras[cur];
            let line = raw_line(p);
            let (prefix, boxed, rest) = split_prefix(&line);
            let old_prefix = raw_prefix(p);
            let old_box = raw_box(p);
            let at = match old_box {
                Some((_, n)) if doc.cursor.o >= n => old_prefix.len() + 4 + doc.cursor.o - n,
                Some(_) => old_prefix.len(),
                None => old_prefix.len() + doc.cursor.o,
            };
            if (prefix != old_prefix || boxed != old_box.map(|b| b.0)) && at >= rest && rest > 0 {
                doc.amend_last(|d| set_raw_line(d, cur, &line, at));
                changed = true;
            }
        }
    }
    // The letter of the raw lines: the marks in gray, the text styled.
    let groups = raw_groups(doc, doc.cursor.p.min(doc.paras.len() - 1), active);
    for (k, e, _, fenced) in groups {
        for i in k..=e {
            style_raw(doc, i, fenced);
        }
    }
    changed
}

/// Insert (the menu, the right click): the Markdown around the selection, or with a
/// placeholder, selected so that typing replaces it.
pub fn insert_snippet(doc: &mut Doc, id: &str) {
    let Some((pre, post, alone)) = snippet(id) else { return };
    // A block over a line styled as another one: its mark goes (the new one replaces it).
    let k = doc.cursor.p.min(doc.paras.len() - 1);
    if starts_line(id) && !doc.has_selection() && is_raw(&doc.paras[k]) && (!raw_prefix(&doc.paras[k]).is_empty() || raw_box(&doc.paras[k]).is_some()) {
        let n = raw_box(&doc.paras[k]).map_or(0, |b| b.1);
        let rest = doc.paras[k].text[n..].to_string();
        let o = doc.cursor.o.saturating_sub(n);
        doc.group(|d| {
            let len = d.paras[k].text.len();
            d.set_cursor(crate::rich::Pos::new(k, 0), false);
            d.set_cursor(crate::rich::Pos::new(k, len), true);
            d.replace_selection(vec![Para::new(&rest, Rc::new(body_style()), raw_para_style("", false))], false);
            d.set_para_styles(k, k, vec![raw_para_style("", false)]);
            d.set_cursor(crate::rich::Pos::new(k, o), false);
        });
    }
    let sel = doc.selected_text();
    let (a, _) = doc.selection();
    let line = doc.paras[a.p].text.clone();
    let mut lead = "";
    if starts_line(id) && !doc.has_selection() {
        if matches!(id, "md-codeblock" | "md-table" | "md-rule" | "md-callout" | "md-mathblock") {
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
        assert_eq!(d.paras[2].style.list, Some(List { numbered: false, level: 0, def: None, start: None }));
        assert_eq!(d.paras[4].style.list, Some(List { numbered: true, level: 1, def: None, start: None }));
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

    /// Types `s` letter by letter, a frame of the preview after each (as the window does).
    fn type_in(d: &mut Doc, s: &str) {
        for c in s.chars() {
            d.insert_text(&c.to_string());
            live_preview(d, true);
        }
    }

    /// Backspace as the window does it: the mark first, then the letter before the cursor.
    fn backspace(d: &mut Doc) {
        backspace_mark(d);
        let to = d.prev_pos(d.cursor);
        d.delete_range(to, d.cursor);
        live_preview(d, true);
    }

    /// The live preview, as in Typora: the mark of a block styles the line once its space is
    /// typed (and hides), Backspace brings it back; the other lines are rendered.
    #[test]
    fn live_preview_as_in_typora() {
        let mut d = to_doc("", None);
        live_preview(&mut d, true);
        assert!(is_raw(&d.paras[0]));
        type_in(&mut d, "#");
        assert_eq!((d.paras[0].text.as_str(), raw_prefix(&d.paras[0]).as_str()), ("#", ""));
        type_in(&mut d, " Oi");
        // The space after '#': a title, the mark hidden.
        assert_eq!((d.paras[0].text.as_str(), raw_prefix(&d.paras[0]).as_str()), ("Oi", "# "));
        assert_eq!(d.paras[0].style.role, Role::Chapter);
        assert!(d.paras[0].runs[0].style.size > 20.0);
        // Backspace at its start: the mark is text again, without the space, and plain.
        d.set_cursor(crate::rich::Pos::new(0, 0), false);
        backspace(&mut d);
        assert_eq!((d.paras[0].text.as_str(), raw_prefix(&d.paras[0]).as_str()), ("#Oi", ""));
        assert_eq!(d.paras[0].style.role, Role::Body);
        assert_eq!(d.cursor.o, 1);
        // The space again: the title again.
        type_in(&mut d, " ");
        assert_eq!((d.paras[0].text.as_str(), raw_prefix(&d.paras[0]).as_str()), ("Oi", "# "));
        assert_eq!(d.cursor.o, 0);
        let end = d.paras[0].text.len();
        d.set_cursor(crate::rich::Pos::new(0, end), false);
        // Enter after a title: a plain line; a list goes on, an empty item ends it.
        type_in(&mut d, "\n- um **forte**\ndois\n\nfim");
        assert_eq!(heading_level(&d.paras[0]), 1);
        assert_eq!(to_markdown(&d), "# Oi\n\n- um **forte**\n- dois\n\nfim\n");
        // The marks of the cursor's line are seen, gray, and the text between them is styled.
        type_in(&mut d, " **b**");
        let k = d.cursor.p;
        let p = &d.paras[k];
        let at = p.text.find("b**").unwrap();
        assert!(p.style_after(at).bold);
        assert!(!p.style_after(at - 1).bold && p.style_after(at - 1).color != p.style_after(0).color);
        // Going back up to the title: its text raw (the mark hidden), cursor in the same place.
        d.set_cursor(crate::rich::Pos::new(0, 1), false);
        live_preview(&mut d, true);
        assert_eq!((d.paras[0].text.as_str(), raw_prefix(&d.paras[0]).as_str()), ("Oi", "# "));
        assert_eq!(d.cursor.o, 1);
        // Without the keyboard: everything rendered.
        live_preview(&mut d, false);
        assert!(d.paras.iter().all(|p| !is_raw(p)));
        assert_eq!(to_markdown(&d), "# Oi\n\n- um **forte**\n- dois\n\nfim **b**\n");
    }

    /// The shortcuts typed on a line: a box is a task as soon as its space is typed, "---" a
    /// divider, a quote and its callout.
    #[test]
    fn line_shortcuts() {
        let mut d = to_doc("", None);
        live_preview(&mut d, true);
        // A box alone: a checkbox, without the bullet of an item.
        type_in(&mut d, "[ ] ");
        assert_eq!((d.paras[0].text.as_str(), raw_prefix(&d.paras[0]).as_str()), ("☐ ", ""));
        assert!(d.paras[0].style.list.is_none());
        type_in(&mut d, "tarefa 1\n");
        assert_eq!(d.paras[0].text, "☐ tarefa 1");
        assert!(d.paras[0].style.list.is_none());
        // Enter after it: the next checkbox.
        assert_eq!(d.paras[1].text, "☐ ");
        // Backspace after the box: "[ ]" again, without the space (plain text).
        backspace(&mut d);
        assert_eq!((d.paras[1].text.as_str(), raw_prefix(&d.paras[1]).as_str()), ("[ ]", ""));
        type_in(&mut d, " dois\n\n- [ ] item\n\n[]três\n---\n> [!tip] Use isto\n\n\" dito\n");
        live_preview(&mut d, false);
        assert_eq!(to_markdown(&d), "[ ] tarefa 1\n\n[ ] dois\n\n- [ ] item\n\n[ ] três\n\n---\n\n> [!TIP]\n> Use isto\n>\n> dito\n");
        assert!(d.paras.iter().any(is_rule));
        // A click on a box marks it.
        assert!(toggle_box(&mut d, crate::rich::Pos::new(0, 0)));
        assert!(to_markdown(&d).starts_with("[x] tarefa 1\n"));
        // Back on the callout: its text, with its kind hidden.
        let k = d.paras.iter().position(|p| callout_of(p).is_some()).unwrap();
        d.set_cursor(crate::rich::Pos::new(k, d.paras[k].text.len()), false);
        live_preview(&mut d, true);
        assert_eq!((d.paras[k].text.as_str(), raw_prefix(&d.paras[k]).as_str()), ("Use isto", "> [!TIP] "));
        assert_eq!(d.cursor.o, d.paras[k].text.len());
    }

    /// Tab on an item makes it a level deeper, and Enter keeps the level.
    #[test]
    fn nested_items_keep_their_level() {
        let mut d = to_doc("", None);
        live_preview(&mut d, true);
        type_in(&mut d, "- texto\n");
        // Tab at the start of the item (the view deepens the list).
        d.shift_list(1);
        live_preview(&mut d, true);
        assert_eq!(raw_prefix(&d.paras[1]), "    - ");
        type_in(&mut d, "texto\n");
        assert_eq!(raw_prefix(&d.paras[2]), "    - ");
        type_in(&mut d, "mais");
        live_preview(&mut d, false);
        assert_eq!(to_markdown(&d), "- texto\n    - texto\n    - mais\n");
        // A checkbox paragraph read from Markdown, between other lines.
        let d = to_doc("Lista:\n[ ] um\n[x] dois\n", None);
        assert_eq!(to_markdown(&d), "Lista:\n\n[ ] um\n\n[x] dois\n");
    }

    /// The blocks of several lines stay raw while written: code (its lines are not titles or
    /// items), tables, equations.
    #[test]
    fn blocks_of_several_lines() {
        let mut d = to_doc("", None);
        live_preview(&mut d, true);
        type_in(&mut d, "```rust\nlet a = 1;\n# não é título\n- nem item\n```\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n$$\nx^2\n$$\n\n1. um\ndois\n\nfim");
        live_preview(&mut d, false);
        assert_eq!(
            to_markdown(&d),
            "```rust\nlet a = 1;\n# não é título\n- nem item\n```\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n$$\nx^2\n$$\n\n1. um\n2. dois\n\nfim\n"
        );
    }

    #[test]
    fn empty_and_paths() {
        assert_eq!(to_doc("", None).paras.len(), 1);
        assert!(is_md_path(Path::new("a/LEIA-ME.MD")) && !is_md_path(Path::new("a.txt")));
    }
}
