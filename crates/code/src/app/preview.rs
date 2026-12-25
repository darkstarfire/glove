//! The previews (code-06): the Markdown beside its text (Ctrl+Shift+V), following each change,
//! the SVG drawn, and the pictures (PNG, JPEG, WebP, GIF) opened in a tab of their own. All
//! drawn on the GPU (the text by the fonts, the pictures as sprites).

use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::paint::{Color, Pixmap};
use glove_ui::{Rect, Ui};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Markdown,
    Svg,
    Picture,
}

/// The pictures that open as a picture (not as text).
pub fn is_picture(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico"))
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("md" | "markdown" | "mdown" | "mdx") => Some(Kind::Markdown),
        Some("svg") => Some(Kind::Svg),
        _ if is_picture(path) => Some(Kind::Picture),
        _ => None,
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Look {
    bold: bool,
    code: bool,
    italic: bool,
}

#[derive(Clone)]
struct Span {
    text: String,
    look: Look,
    link: Option<String>,
}

enum Block {
    Heading(u8, Vec<Span>),
    Para(Vec<Span>),
    /// Depth, the mark (• or 1.) and the text.
    Item(usize, String, Vec<Span>),
    Quote(Vec<Span>),
    Code(String),
    Rule,
    Image(String, String),
    Table(Vec<Vec<String>>),
}

fn parse(text: &str) -> Vec<Block> {
    use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
    let mut out = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut look = Look::default();
    let mut link: Option<String> = None;
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut item_mark: Option<String> = None;
    let mut quote = 0usize;
    let mut code: Option<String> = None;
    let mut heading: Option<u8> = None;
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut cell = String::new();
    let mut image: Option<(String, String)> = None;
    let flush = |spans: &mut Vec<Span>, out: &mut Vec<Block>, heading: Option<u8>, item: &mut Option<String>, depth: usize, quote: usize| {
        if spans.iter().all(|s| s.text.trim().is_empty()) {
            spans.clear();
            return;
        }
        let s = std::mem::take(spans);
        out.push(match (heading, item.take()) {
            (Some(h), _) => Block::Heading(h, s),
            (None, Some(m)) => Block::Item(depth, m, s),
            _ if quote > 0 => Block::Quote(s),
            _ => Block::Para(s),
        });
    };
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    for ev in Parser::new_ext(text, opts) {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                })
            }
            Event::End(TagEnd::Heading(_)) => {
                flush(&mut spans, &mut out, heading, &mut item_mark, lists.len(), quote);
                heading = None;
            }
            Event::End(TagEnd::Paragraph) => flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote),
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => {
                flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote);
                quote = quote.saturating_sub(1);
            }
            Event::Start(Tag::List(first)) => {
                flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote);
                lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote);
                item_mark = Some(match lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        format!("{}.", *n - 1)
                    }
                    _ => "•".into(),
                });
            }
            Event::End(TagEnd::Item) => flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote),
            Event::TaskListMarker(done) => spans.push(Span { text: if done { "☑ ".into() } else { "☐ ".into() }, look, link: None }),
            Event::Start(Tag::CodeBlock(_)) => code = Some(String::new()),
            Event::End(TagEnd::CodeBlock) => {
                if let Some(c) = code.take() {
                    out.push(Block::Code(c.trim_end_matches('\n').to_string()));
                }
            }
            Event::Start(Tag::Strong) => look.bold = true,
            Event::End(TagEnd::Strong) => look.bold = false,
            Event::Start(Tag::Emphasis) => look.italic = true,
            Event::End(TagEnd::Emphasis) => look.italic = false,
            Event::Start(Tag::Link { dest_url, .. }) => link = Some(dest_url.to_string()),
            Event::End(TagEnd::Link) => link = None,
            Event::Start(Tag::Image { dest_url, .. }) => image = Some((dest_url.to_string(), String::new())),
            Event::End(TagEnd::Image) => {
                if let Some((u, alt)) = image.take() {
                    flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote);
                    out.push(Block::Image(u, alt));
                }
            }
            Event::Start(Tag::Table(_)) => table = Some(Vec::new()),
            Event::End(TagEnd::Table) => {
                if let Some(t) = table.take() {
                    out.push(Block::Table(t));
                }
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => {
                if let Some(t) = table.as_mut() {
                    t.push(Vec::new());
                }
            }
            Event::End(TagEnd::TableCell) => {
                if let Some(row) = table.as_mut().and_then(|t| t.last_mut()) {
                    row.push(std::mem::take(&mut cell).trim().to_string());
                }
            }
            Event::Rule => out.push(Block::Rule),
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                if let Some(c) = code.as_mut() {
                    c.push_str(&t);
                } else if let Some(img) = image.as_mut() {
                    img.1.push_str(&t);
                } else if table.is_some() {
                    cell.push_str(&t);
                } else {
                    spans.push(Span { text: t.to_string(), look, link: link.clone() });
                }
            }
            Event::Code(t) => {
                if table.is_some() {
                    cell.push_str(&t);
                } else {
                    spans.push(Span { text: t.to_string(), look: Look { code: true, ..look }, link: link.clone() });
                }
            }
            Event::SoftBreak => spans.push(Span { text: " ".into(), look, link: None }),
            Event::HardBreak => spans.push(Span { text: "\n".into(), look, link: None }),
            _ => {}
        }
    }
    flush(&mut spans, &mut out, None, &mut item_mark, lists.len(), quote);
    out
}

/// A word placed: x, y (relative to the top of the document), the text and how.
struct Placed {
    x: f32,
    y: f32,
    text: String,
    px: f32,
    look: Look,
    link: Option<String>,
    dim: bool,
}

enum Item {
    Text(Placed),
    /// A background (code block, quote bar, rule): rect relative to the top, its color kind.
    Rect(Rect, u8),
    Image(Rect, String),
}

pub struct Preview {
    pub kind: Kind,
    version: Option<u64>,
    blocks: Vec<Block>,
    lay: Option<(u32, f32, Vec<Item>)>,
    pub scroll: f32,
    pics: HashMap<(PathBuf, u32), Option<(Rc<Pixmap>, Rc<Vec<u8>>, u64)>>,
    pub base: PathBuf,
    svg_text: Option<String>,
}

/// Where a click on a link of the preview goes.
pub enum Click {
    Url(String),
    File(PathBuf),
}

impl Preview {
    pub fn new(kind: Kind, path: &Path) -> Self {
        Preview { kind, version: None, blocks: Vec::new(), lay: None, scroll: 0.0, pics: HashMap::new(), base: path.parent().map(Path::to_path_buf).unwrap_or_default(), svg_text: None }
    }

    /// The text changed (the Markdown is read again).
    pub fn update(&mut self, version: u64, text: impl FnOnce() -> String) {
        if self.version == Some(version) || self.kind == Kind::Picture {
            return;
        }
        self.version = Some(version);
        let t = text();
        if self.kind == Kind::Markdown {
            self.blocks = parse(&t);
        }
        self.lay = None;
        if self.kind == Kind::Svg {
            self.pics.clear();
            self.svg_text = Some(t);
        }
    }

    fn layout(&mut self, fonts: &glove_ui::paint::Fonts, mono: &glove_ui::paint::Fonts, w: f32, base_px: f32) {
        let wq = w.round() as u32;
        if self.lay.as_ref().is_some_and(|l| l.0 == wq) {
            return;
        }
        let pad = 18.0;
        let mut items = Vec::new();
        let mut y = pad;
        let maxw = (w - 2.0 * pad).max(80.0);
        let lh = |px: f32| (px * 1.5).round();
        let place = |items: &mut Vec<Item>, spans: &[Span], x0: f32, y: &mut f32, px: f32, bold: bool, dim: bool| {
            let mut x = x0;
            let line_h = lh(px);
            for s in spans {
                let look = Look { bold: s.look.bold || bold, ..s.look };
                for (k, part) in s.text.split('\n').enumerate() {
                    if k > 0 {
                        x = x0;
                        *y += line_h;
                    }
                    // Words with their space after, so a line breaks between them.
                    let mut rest = part;
                    while !rest.is_empty() {
                        let cut = rest.find(' ').map(|i| i + 1).unwrap_or(rest.len());
                        let word = &rest[..cut];
                        rest = &rest[cut..];
                        let f = if look.code { mono } else { fonts };
                        let ww = f.measure(word, if look.code { px * 0.92 } else { px }, look.bold);
                        if x + ww > x0 + maxw - (x0 - pad) && x > x0 {
                            x = x0;
                            *y += line_h;
                            if word.trim().is_empty() {
                                continue;
                            }
                        }
                        items.push(Item::Text(Placed { x, y: *y, text: word.to_string(), px, look, link: s.link.clone(), dim }));
                        x += ww;
                    }
                }
            }
            *y += line_h;
        };
        for b in &self.blocks {
            match b {
                Block::Heading(h, s) => {
                    let px = base_px * [0.0, 1.9, 1.5, 1.25, 1.1][*h as usize];
                    y += px * 0.4;
                    place(&mut items, s, pad, &mut y, px, true, false);
                    if *h <= 2 {
                        items.push(Item::Rect(Rect::new(pad, y - 4.0, maxw, 1.0), 2));
                        y += 6.0;
                    }
                }
                Block::Para(s) => {
                    place(&mut items, s, pad, &mut y, base_px, false, false);
                    y += base_px * 0.5;
                }
                Block::Item(depth, mark, s) => {
                    let x0 = pad + 22.0 * *depth as f32;
                    items.push(Item::Text(Placed { x: x0 - 14.0, y, text: mark.clone(), px: base_px, look: Look::default(), link: None, dim: false }));
                    place(&mut items, s, x0 + 4.0, &mut y, base_px, false, false);
                    y += 2.0;
                }
                Block::Quote(s) => {
                    let top = y;
                    place(&mut items, s, pad + 14.0, &mut y, base_px, false, true);
                    items.push(Item::Rect(Rect::new(pad, top, 3.0, y - top), 1));
                    y += base_px * 0.5;
                }
                Block::Code(c) => {
                    let px = base_px * 0.9;
                    let top = y;
                    let lines: Vec<&str> = c.lines().collect();
                    items.push(Item::Rect(Rect::new(pad, top, maxw, lines.len() as f32 * lh(px) + 16.0), 0));
                    y += 8.0;
                    for l in lines {
                        items.push(Item::Text(Placed { x: pad + 10.0, y, text: l.replace('\t', "    "), px, look: Look { code: true, ..Look::default() }, link: None, dim: false }));
                        y += lh(px);
                    }
                    y += 8.0 + base_px * 0.5;
                }
                Block::Rule => {
                    items.push(Item::Rect(Rect::new(pad, y + 6.0, maxw, 1.0), 2));
                    y += 16.0;
                }
                Block::Image(u, alt) => {
                    if u.starts_with("http://") || u.starts_with("https://") || u.starts_with("data:") {
                        items.push(Item::Text(Placed { x: pad, y, text: format!("🖼 {}", if alt.is_empty() { u } else { alt }), px: base_px, look: Look::default(), link: Some(u.clone()), dim: true }));
                        y += lh(base_px);
                    } else {
                        let h = (maxw * 0.5).min(320.0);
                        items.push(Item::Image(Rect::new(pad, y, maxw, h), u.clone()));
                        y += h + 8.0;
                    }
                }
                Block::Table(rows) => {
                    let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
                    let cw = maxw / cols as f32;
                    for (k, row) in rows.iter().enumerate() {
                        for (j, c) in row.iter().enumerate() {
                            let t = fonts.ellipsize(c, base_px, k == 0, cw - 10.0);
                            items.push(Item::Text(Placed { x: pad + j as f32 * cw + 6.0, y, text: t, px: base_px, look: Look { bold: k == 0, ..Look::default() }, link: None, dim: false }));
                        }
                        y += lh(base_px);
                        items.push(Item::Rect(Rect::new(pad, y - 2.0, maxw, 1.0), 2));
                    }
                    y += base_px * 0.5;
                }
            }
        }
        self.lay = Some((wq, y + pad, items));
    }

    fn pic(&mut self, path: &Path, px: u32, svg: Option<&str>) -> Option<(Rc<Pixmap>, Rc<Vec<u8>>, u64)> {
        let key = (path.to_path_buf(), px);
        if let Some(p) = self.pics.get(&key) {
            return p.clone();
        }
        let img = match svg {
            Some(text) => rasterize_svg(text.as_bytes(), px),
            None if path.extension().is_some_and(|e| e == "svg") => std::fs::read(path).ok().and_then(|d| rasterize_svg(&d, px)),
            None => glove_ui::paint::image::decode(path).ok(),
        };
        let v = img.map(|img| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            ("gcode-preview", path, px, self.version, svg.map(str::len)).hash(&mut h);
            let data = Rc::new(img.data().to_vec());
            (Rc::new(img), data, h.finish())
        });
        self.pics.insert(key, v.clone());
        v
    }

    /// Draws the preview in `r`; a link clicked is given back.
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, path: &Path, mono: &glove_ui::paint::Fonts, dark: bool, bg: Color) -> Option<Click> {
        let fg = if dark { rgba(220, 222, 226, 255) } else { rgba(30, 32, 36, 255) };
        let dimc = if dark { rgba(150, 154, 160, 255) } else { rgba(100, 104, 110, 255) };
        let linkc = if dark { rgba(110, 175, 255, 255) } else { rgba(0, 102, 214, 255) };
        let codebg = if dark { rgba(255, 255, 255, 16) } else { rgba(0, 0, 0, 12) };
        let line = if dark { rgba(255, 255, 255, 30) } else { rgba(0, 0, 0, 30) };
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 0.0), &solid(bg));
        let old = ui.c.clip();
        let sc = ui.c.scale;
        let mut clip = [(r.x * sc).round() as i32, (r.y * sc).round() as i32, ((r.x + r.w) * sc).round() as i32, ((r.y + r.h) * sc).round() as i32];
        if let Some(o) = old {
            clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
        }
        ui.c.set_clip(Some(clip));
        let mut click = None;
        match self.kind {
            Kind::Picture | Kind::Svg => {
                // As big as fits (no bigger than twice its size), in the middle.
                let k = ui.c.scale;
                let px = ((r.w.min(r.h) - 40.0).max(16.0) * k) as u32;
                let svg = self.svg_text.clone();
                let pic = if self.kind == Kind::Svg { self.pic(path, px, svg.as_deref()) } else { self.pic(path, 0, None) };
                match pic {
                    Some((img, data, id)) => {
                        let (iw, ih) = (img.width() as f32 / k, img.height() as f32 / k);
                        let f = if self.kind == Kind::Svg { 1.0 } else { ((r.w - 40.0) / iw).min((r.h - 60.0) / ih).min(2.0).max(0.01) };
                        let (dw, dh) = (iw * f, ih * f);
                        let (x, y) = (r.x + (r.w - dw) / 2.0, r.y + (r.h - 20.0 - dh) / 2.0);
                        ui.c.draw_sprite(id, img.as_ref().as_ref(), &data, (x * k).round() / k, (y * k).round() / k, f);
                        if self.kind == Kind::Picture {
                            let info = format!("{} × {} px", img.width(), img.height());
                            let tw = ui.fonts.measure(&info, 11.5, false);
                            ui.fonts.draw(ui.c, &info, r.x + (r.w - tw) / 2.0, r.y + r.h - 14.0, 11.5, false, dimc);
                        }
                    }
                    None => {
                        let msg = glove_config::tr!("Não deu para desenhar esta imagem.");
                        let tw = ui.fonts.measure(msg, 13.0, false);
                        ui.fonts.draw(ui.c, msg, r.x + (r.w - tw) / 2.0, r.y + r.h / 2.0, 13.0, false, dimc);
                    }
                }
            }
            Kind::Markdown => {
                let px = 14.0;
                self.layout(ui.fonts, mono, r.w, px);
                let total = self.lay.as_ref().map(|l| l.1).unwrap_or(0.0);
                let wheel = ui.scroll_in(r);
                self.scroll = (self.scroll + wheel).clamp(0.0, (total - r.h).max(0.0));
                let top = r.y - self.scroll;
                let hover = ui.hit(r);
                let (mx, my) = ui.pointer();
                let mut imgs = Vec::new();
                if let Some((_, _, items)) = &self.lay {
                    for it in items {
                        match it {
                            Item::Rect(b, kind) => {
                                let rr = Rect::new(r.x + b.x, top + b.y, b.w, b.h);
                                if rr.y > r.y + r.h || rr.y + rr.h < r.y {
                                    continue;
                                }
                                let c = match kind {
                                    0 => codebg,
                                    1 => dimc,
                                    _ => line,
                                };
                                ui.c.fill(rrect(rr.x, rr.y, rr.w, rr.h, if *kind == 0 { 4.0 } else { 0.0 }), &solid(c));
                            }
                            Item::Text(p) => {
                                let y = top + p.y;
                                if y > r.y + r.h || y + p.px * 2.0 < r.y {
                                    continue;
                                }
                                let f = if p.look.code { mono } else { ui.fonts };
                                let tpx = if p.look.code { p.px * 0.92 } else { p.px };
                                let c = if p.link.is_some() { linkc } else if p.dim || p.look.italic { dimc } else { fg };
                                let x = r.x + p.x;
                                if p.look.code && p.text.trim().len() == p.text.len() || p.look.code && !p.text.trim().is_empty() {
                                    let tw = f.measure(p.text.trim_end(), tpx, false);
                                    ui.c.fill(rrect(x - 1.0, y + 2.0, tw + 2.0, p.px * 1.35, 3.0), &solid(codebg));
                                }
                                f.draw(ui.c, &p.text, x, y + p.px * 1.1, tpx, p.look.bold, c);
                                if let Some(l) = &p.link {
                                    let tw = f.measure(&p.text, tpx, p.look.bold);
                                    let inside = mx >= x && mx <= x + tw && my >= y && my <= y + p.px * 1.5;
                                    if inside {
                                        ui.c.fill(rrect(x, y + p.px * 1.3, tw, 1.0, 0.0), &solid(linkc));
                                        if hover.clicked {
                                            click = Some(l.clone());
                                        }
                                    }
                                }
                            }
                            Item::Image(b, u) => imgs.push((Rect::new(r.x + b.x, top + b.y, b.w, b.h), u.clone())),
                        }
                    }
                }
                for (b, u) in imgs {
                    if b.y > r.y + r.h || b.y + b.h < r.y {
                        continue;
                    }
                    let p = self.base.join(u.split(['#', '?']).next().unwrap_or(&u));
                    let k = ui.c.scale;
                    match self.pic(&p, 0, None) {
                        Some((img, data, id)) => {
                            let (iw, ih) = (img.width() as f32 / k, img.height() as f32 / k);
                            let f = (b.w / iw).min(b.h / ih).min(1.0);
                            ui.c.draw_sprite(id, img.as_ref().as_ref(), &data, (b.x * k).round() / k, (b.y * k).round() / k, f);
                        }
                        None => ui.fonts.draw(ui.c, &format!("🖼 {u}"), b.x, b.y + 16.0, 13.0, false, dimc),
                    }
                }
            }
        }
        ui.c.set_clip(old);
        let base = self.base.clone();
        click.map(|l| {
            if l.contains("://") || l.starts_with("mailto:") {
                Click::Url(l)
            } else {
                Click::File(base.join(l.split('#').next().unwrap_or(&l)))
            }
        })
    }
}

fn rasterize_svg(data: &[u8], px: u32) -> Option<Pixmap> {
    // The SVG drawn by the icons of the system (resvg), square, then trimmed of nothing.
    let dir = std::env::temp_dir().join(format!("glove-code-svg-{}.svg", std::process::id()));
    std::fs::write(&dir, data).ok()?;
    let img = glove_ui::paint::sysicons::rasterize_file(&dir, px.max(1));
    let _ = std::fs::remove_file(&dir);
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_markdown_in_blocks() {
        let b = parse("# Título\n\nUm **forte** e `código` com [link](https://x.org).\n\n- um\n- dois\n\n1. a\n2. b\n\n```rs\nfn x() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n> citação\n");
        assert!(matches!(&b[0], Block::Heading(1, s) if s[0].text == "Título"));
        assert!(matches!(&b[1], Block::Para(s) if s.iter().any(|x| x.look.bold && x.text == "forte") && s.iter().any(|x| x.look.code) && s.iter().any(|x| x.link.as_deref() == Some("https://x.org"))));
        assert!(matches!(&b[2], Block::Item(1, m, _) if m == "•"));
        assert!(matches!(&b[5], Block::Item(1, m, _) if m == "2."));
        assert!(b.iter().any(|x| matches!(x, Block::Code(c) if c == "fn x() {}")));
        assert!(b.iter().any(|x| matches!(x, Block::Table(t) if t.len() == 2 && t[1] == vec!["1", "2"])));
        assert!(b.iter().any(|x| matches!(x, Block::Quote(_))));
    }
}
