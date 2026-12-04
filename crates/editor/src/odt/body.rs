//! The text of an OpenDocument to the Editor's paragraphs: paragraphs and headings, spans,
//! lists, tables (covered cells included), notes, fields, bookmarks, links, frames (images in
//! the line and anchored, text boxes) and breaks. What the Editor does not model becomes
//! `Foreign`, kept as XML to be written back.

use std::collections::HashMap;
use std::rc::Rc;

use super::props::{borders, color, len, paddings};
use super::styles::{columns, Auto, Styles};
use crate::layout::LINE_BREAK;
use crate::lists::NumFormat;
use crate::office::dom::{Element, Node};
use crate::office::package::Package;
use crate::preserve::{next_id, Annotation, AnnotationKind, Edge, Foreign, ForeignKind, Format};
use crate::rich::{
    Align, Anchor, AnchorX, AnchorY, Cell, CellProps, CharStyle, Columns, Field, FieldKind, HfStories, Image, List, Note, Para, RowProps, Run, Section, SectionStart, Story, TableProps,
    VAlign, VMerge, Wrap, NOTE_CHAR,
};

/// Where a block is: in a list item (style, level, the number it restarts at, a label or a
/// continuation paragraph), in a cell, or at the top of the body (where sections begin).
#[derive(Clone, Default)]
struct Ctx {
    list: Option<ListCtx>,
    cell: Option<Cell>,
    top: bool,
}

#[derive(Clone)]
struct ListCtx {
    style: Option<String>,
    level: u8,
    start: Option<u32>,
    label: bool,
    header: bool,
}

/// A paragraph being built: its text and runs, and whether the last thing added was white
/// space (ODF collapses runs of it).
struct Build {
    text: String,
    runs: Vec<Run>,
    space: bool,
}

impl Build {
    fn new() -> Build {
        Build { text: String::new(), runs: Vec::new(), space: true }
    }

    fn push(&mut self, s: &str, style: &Rc<CharStyle>) {
        if s.is_empty() {
            return;
        }
        self.text.push_str(s);
        match self.runs.last_mut() {
            Some(r) if Rc::ptr_eq(&r.style, style) || *r.style == **style => r.len += s.len(),
            _ => self.runs.push(Run { len: s.len(), style: style.clone() }),
        }
    }

    /// Text from the file: white space collapsed to one space, none at the start.
    fn text(&mut self, t: &str, style: &Rc<CharStyle>) {
        let mut s = String::with_capacity(t.len());
        for c in t.chars() {
            if matches!(c, ' ' | '\t' | '\n' | '\r') {
                if !self.space {
                    s.push(' ');
                    self.space = true;
                }
            } else {
                s.push(c);
                self.space = false;
            }
        }
        self.push(&s, style);
    }

    fn object(&mut self, style: Rc<CharStyle>) {
        let mut b = [0u8; 4];
        self.push(NOTE_CHAR.encode_utf8(&mut b), &style);
        self.space = false;
    }
}

/// The section being read and what makes the next one.
struct Sections {
    cur: Section,
    /// Columns of the current page layout (where a `text:section` with columns returns to).
    page_columns: Columns,
    started: bool,
}

pub struct Reader<'a> {
    st: &'a Styles,
    pkg: &'a Package,
    ns: &'a HashMap<String, String>,
    pub notes: Vec<Note>,
    pub tables: HashMap<u32, TableProps>,
    next_table: u32,
    /// Pairs of markers by the name in the file (bookmarks, comments, changes).
    pairs: HashMap<(&'static str, String), u64>,
    secs: Sections,
    /// Objects anchored to the page, waiting for the next paragraph.
    carry: Vec<Rc<CharStyle>>,
    pub even_odd: bool,
    /// The tracked changes (`text:changed-region`) by id.
    changes: HashMap<String, Rc<Annotation>>,
}

impl<'a> Reader<'a> {
    pub fn new(st: &'a Styles, pkg: &'a Package, ns: &'a HashMap<String, String>) -> Reader<'a> {
        Reader { st, pkg, ns, notes: Vec::new(), tables: HashMap::new(), next_table: 1, pairs: HashMap::new(), secs: Sections { cur: Section::default(), page_columns: Columns::default(), started: false }, carry: Vec::new(), even_odd: false, changes: HashMap::new() }
    }

    /// The body (`office:text`) to paragraphs, and the last section.
    pub fn body(&mut self, text: &Element) -> (Vec<Para>, Section) {
        if let Some(tc) = text.child("text:tracked-changes") {
            for r in tc.children_named("text:changed-region") {
                let Some(id) = r.attr("text:id").or(r.attr("xml:id")) else { continue };
                let Some(c) = r.elements().next() else { continue };
                let kind = match c.name.as_str() {
                    "text:insertion" => AnnotationKind::Insertion,
                    "text:deletion" => AnnotationKind::Deletion,
                    _ => AnnotationKind::Format,
                };
                let info = c.child("office:change-info");
                let text = if kind == AnnotationKind::Deletion { crate::preserve::paragraph_texts(c, &["text:p", "text:h"]) } else { vec![] };
                let a = Annotation { kind, author: info.and_then(|i| i.child("dc:creator")).map(Element::text), date: info.and_then(|i| i.child("dc:date")).map(Element::text), text };
                self.changes.insert(id.to_string(), Rc::new(a));
            }
        }
        // The first page's master: the first paragraph's, or "Standard", or the first one.
        let first_master = first_para(text)
            .and_then(|p| p.attr("text:style-name"))
            .and_then(|n| self.st.master_of(n, Auto::Content))
            .map(str::to_string)
            .or_else(|| self.st.master("Standard").map(|m| m.name.clone()))
            .or_else(|| self.st.masters.first().map(|m| m.name.clone()));
        if let Some(m) = first_master {
            self.secs.cur = self.master_section(&m, SectionStart::NewPage);
            self.secs.page_columns = self.secs.cur.columns;
        }
        self.secs.started = true;
        let mut out = Vec::new();
        self.blocks(text, Auto::Content, &Ctx { top: true, ..Ctx::default() }, &mut out);
        if out.is_empty() {
            let (cs, ps) = self.st.para_style(None, Auto::Content);
            out.push(Para::new("", Rc::new(cs), ps));
        }
        let last = std::mem::take(&mut self.secs.cur);
        (out, last)
    }

    /// A master page as a section: its page (the header and footer taken out of the
    /// margins, as Word counts them), columns and headers and footers.
    fn master_section(&mut self, name: &str, start: SectionStart) -> Section {
        let Some(m) = self.st.master(name).cloned() else { return Section { start, ..Section::default() } };
        // A master whose next page has another master ("First Page" → "Default"): the
        // first page's headers, then the next master's.
        let next = m.next.as_deref().filter(|n| *n != name).and_then(|n| self.st.master(n)).cloned();
        let body = next.as_ref().unwrap_or(&m);
        let layout = self.st.layout_of(body);
        let mut sec = Section { page: layout.page.clone(), columns: layout.columns, start, name: Some(Rc::from(m.name.as_str())), ..Section::default() };
        let story = |r: &mut Self, e: &Option<Element>| e.as_ref().map(|e| r.story(e, Auto::Styles));
        let header = HfStories { default: story(self, &body.header), first: None, even: story(self, &body.header_left) };
        let footer = HfStories { default: story(self, &body.footer), first: None, even: story(self, &body.footer_left) };
        // The header's room (its height and the space under it) comes out of the top margin
        // and the body starts below it, as in Word; the footer's likewise.
        if let (Some(h), Some(room)) = (&header.default, layout.header_room) {
            sec.header_dist = sec.page.margin_top;
            sec.header_space = room.spacing;
            sec.page.margin_top += room.with(story_height(h));
        }
        if let (Some(f), Some(room)) = (&footer.default, layout.footer_room) {
            sec.footer_dist = sec.page.margin_bottom;
            sec.footer_space = room.spacing;
            sec.page.margin_bottom += room.with(story_height(f));
        }
        sec.header = header;
        sec.footer = footer;
        if body.header_left.is_some() || body.footer_left.is_some() {
            self.even_odd = true;
        }
        // First-page headers: the master's own (`style:header-first`), or the first
        // master's when the next page has another.
        let (hf, ff) = if next.is_some() { (m.header.clone(), m.footer.clone()) } else { (m.header_first.clone(), m.footer_first.clone()) };
        if next.is_some() || m.first_page {
            sec.title_page = true;
            sec.header.first = story(self, &hf);
            sec.footer.first = story(self, &ff);
        }
        sec
    }

    /// A paragraph or table whose style names a master page: a new section with that page
    /// (an empty name is only a page break, which the paragraph's style already carries).
    fn begin_master(&mut self, m: &str, out: &mut [Para]) -> bool {
        if m.is_empty() || self.st.master(m).is_none() {
            return false;
        }
        let next = self.master_section(m, SectionStart::NewPage);
        self.secs.page_columns = next.columns;
        self.new_section(out, next);
        true
    }

    /// Ends the current section on the last paragraph read and starts `next`.
    fn new_section(&mut self, out: &mut [Para], next: Section) {
        if let Some(last) = out.last_mut() {
            if last.style.section_end.is_none() {
                last.style.section_end = Some(Rc::new(std::mem::replace(&mut self.secs.cur, next)));
                return;
            }
        }
        // Nothing read yet (or a section just ended there): the new one replaces it.
        let start = self.secs.cur.start;
        self.secs.cur = Section { start: if out.is_empty() { start } else { next.start }, ..next };
    }

    pub fn story(&mut self, el: &Element, set: Auto) -> Rc<Story> {
        let mut paras = Vec::new();
        self.blocks(el, set, &Ctx::default(), &mut paras);
        Rc::new(Story { paras, part: None })
    }

    fn foreign(&self, kind: ForeignKind, el: &Element) -> Foreign {
        Foreign::new(Format::Odt, kind, el.to_xml_ns(self.ns))
    }

    /// A paragraph standing for a block the Editor does not model.
    fn foreign_block(&self, el: &Element, kind: ForeignKind, ctx: &Ctx, set: Auto, out: &mut Vec<Para>) {
        let (cs, mut ps) = self.st.para_style(None, set);
        ps.foreign = Some(Rc::new(self.foreign(kind, el)));
        ps.cell = ctx.cell;
        out.push(Para::new("", Rc::new(cs), ps));
    }

    fn blocks(&mut self, parent: &Element, set: Auto, ctx: &Ctx, out: &mut Vec<Para>) {
        for el in parent.elements() {
            match el.name.as_str() {
                "text:p" | "text:h" => self.paragraph(el, set, ctx, out),
                "text:list" => self.list(el, set, ctx, 0, None, out),
                "table:table" => self.table(el, set, ctx, out),
                "text:section" => self.section(el, set, ctx, out),
                "text:table-of-content" | "text:alphabetical-index" | "text:illustration-index" | "text:table-index" | "text:object-index" | "text:user-index" | "text:bibliography" => self.index(el, set, ctx, out),
                "draw:frame" | "draw:a" | "draw:custom-shape" | "draw:rect" | "draw:ellipse" | "draw:line" | "draw:polygon" | "draw:polyline" | "draw:path" | "draw:g" | "draw:connector" => {
                    // Anchored to the page: goes with the next paragraph.
                    let (cs, _) = self.st.para_style(None, set);
                    let mut b = Build::new();
                    // Not into the paragraphs of its own text box.
                    let held = std::mem::take(&mut self.carry);
                    self.inline_one(el, set, &Rc::new(cs), &mut b);
                    self.carry = held;
                    for r in b.runs {
                        self.carry.push(r.style);
                    }
                }
                // Declarations and settings: written back from the original file.
                "text:soft-page-break" | "text:sequence-decls" | "text:variable-decls" | "text:user-field-decls" | "text:dde-connection-decls" | "office:forms" | "text:tracked-changes" | "table:calculation-settings" | "table:content-validations" | "table:label-ranges" | "text:alphabetical-index-auto-mark-file" | "office:text" => {}
                "text:index-body" | "text:index-title" | "text:note-body" | "draw:text-box" | "style:header" | "style:footer" | "style:header-left" | "style:footer-left" | "style:header-first" | "style:footer-first" | "office:annotation" => self.blocks(el, set, ctx, out),
                _ => self.foreign_block(el, ForeignKind::Other(el.name.clone()), ctx, set, out),
            }
        }
    }

    /// A `text:section`: its columns as a continuous section, and back after it.
    fn section(&mut self, el: &Element, set: Auto, ctx: &Ctx, out: &mut Vec<Para>) {
        let cols = el.attr("text:style-name").map(|n| self.st.other_props(n, set, "style:section-properties")).and_then(|p| p.child("style:columns").map(columns));
        let change = ctx.top && cols.is_some_and(|c| c != self.secs.cur.columns && (c.count > 1 || self.secs.cur.columns.count > 1));
        if change {
            // The section's own attributes (its name) go back with it.
            let attrs: Vec<(String, String)> = el.attrs.iter().filter(|(k, _)| k != "text:style-name").cloned().collect();
            let residue = (!attrs.is_empty()).then(|| Rc::new(crate::preserve::Residue { format: Some(crate::preserve::Format::Odt), attrs, ..Default::default() }));
            let next = Section { columns: cols.unwrap(), start: SectionStart::Continuous, residue, ..self.secs.cur.clone() };
            self.new_section(out, next);
        }
        let n0 = out.len();
        self.blocks(el, set, ctx, out);
        if change && out.len() > n0 {
            let back = Section { columns: self.secs.page_columns, start: SectionStart::Continuous, residue: None, ..self.secs.cur.clone() };
            self.new_section(out, back);
        }
        // Otherwise (one column, protected, hidden…): two markers keep the element around its
        // paragraphs.
        let plain = |p: &Para| p.style.cell.is_none() && p.style.foreign.is_none();
        if !change && ctx.cell.is_none() && out.len() > n0 && plain(&out[n0]) && out.last().is_some_and(plain) {
            let mut tag = String::from("<text:section");
            for (k, v) in &el.attrs {
                tag.push_str(&format!(" {k}=\""));
                crate::office::xml::escape_attr(v, &mut tag);
                tag.push('"');
            }
            tag.push('>');
            let kind = ForeignKind::Other("text:section".into());
            let (start, end) = Foreign::pair(Format::Odt, kind, tag, "</text:section>");
            let first = &mut out[n0];
            let st0 = Rc::new(CharStyle { foreign: Some(start), ..(*first.runs[0].style).clone() });
            insert_object(first, 0, st0);
            let last = out.last_mut().unwrap();
            let st1 = Rc::new(CharStyle { foreign: Some(end), ..(*last.runs.last().unwrap().style).clone() });
            let at = last.text.len();
            insert_object(last, at, st1);
        }
    }

    /// A table of contents or another index: its paragraphs, between two markers that keep
    /// the whole element (its settings are written back as they came).
    fn index(&mut self, el: &Element, set: Auto, ctx: &Ctx, out: &mut Vec<Para>) {
        let n0 = out.len();
        if let Some(body) = el.child("text:index-body") {
            self.blocks(body, set, ctx, out);
        }
        if out.len() == n0 {
            let (cs, mut ps) = self.st.para_style(None, set);
            ps.cell = ctx.cell;
            out.push(Para::new("", Rc::new(cs), ps));
        }
        let pid = next_id();
        let mut start = self.foreign(ForeignKind::Field, el);
        start.pair = Some((pid, Edge::Start));
        let mut end = Foreign::new(Format::Odt, ForeignKind::Field, String::new());
        end.pair = Some((pid, Edge::End));
        let first = &mut out[n0];
        let st0 = Rc::new(CharStyle { foreign: Some(Rc::new(start)), ..(*first.runs[0].style).clone() });
        insert_object(first, 0, st0);
        let last = out.last_mut().unwrap();
        let st1 = Rc::new(CharStyle { foreign: Some(Rc::new(end)), ..(*last.runs.last().unwrap().style).clone() });
        let at = last.text.len();
        insert_object(last, at, st1);
    }

    fn list(&mut self, el: &Element, set: Auto, ctx: &Ctx, level: u8, inherited: Option<String>, out: &mut Vec<Para>) {
        let style = el.attr("text:style-name").map(str::to_string).or(inherited);
        let continued = el.attr("text:continue-numbering") == Some("true") || el.attr("text:continue-list").is_some();
        let mut first_item = true;
        for item in el.elements() {
            let header = item.is("text:list-header");
            if !item.is("text:list-item") && !header {
                continue;
            }
            let mut start = item.attr("text:start-value").and_then(|v| v.parse().ok());
            if first_item && !continued && level == 0 && start.is_none() {
                start = style.as_deref().and_then(|s| self.st.lists.get(s)).map(|d| d.levels[0].start);
            }
            first_item = false;
            let mut label = !header;
            // Only the header's first paragraph opens it; the others go on in it.
            let mut opens = header;
            for child in item.elements() {
                match child.name.as_str() {
                    "text:list" => self.list(child, set, ctx, level + 1, style.clone(), out),
                    "text:p" | "text:h" => {
                        let c = Ctx { list: Some(ListCtx { style: style.clone(), level, start: start.take(), label, header: opens }), ..ctx.clone() };
                        self.paragraph(child, set, &c, out);
                        label = false;
                        opens = false;
                    }
                    _ => self.blocks(&Element { children: vec![Node::Element(child.clone())], ..Element::default() }, set, ctx, out),
                }
            }
        }
    }

    fn paragraph(&mut self, el: &Element, set: Auto, ctx: &Ctx, out: &mut Vec<Para>) {
        let sname = el.attr("text:style-name");
        // A paragraph whose style begins a master page begins a section.
        let mut new_page = false;
        if ctx.top && set == Auto::Content && self.secs.started && !out.is_empty() {
            if let Some(m) = sname.and_then(|n| self.st.master_of(n, set)).map(str::to_string) {
                new_page = self.begin_master(&m, out);
            }
        }
        let (cs, mut ps) = self.st.para_style(sname, set);
        // The number the page it begins takes (`style:page-number`, not "auto").
        if ctx.top && set == Auto::Content && (new_page || out.is_empty()) {
            if let Some(n) = ps.residue.as_ref().and_then(|r| r.attrs.iter().find(|(k, _)| k == "style:page-number")).and_then(|(_, v)| v.parse::<u32>().ok()) {
                self.secs.cur.page_start = Some(n);
            }
        }
        if new_page {
            // The section begins the page already.
            ps.page_break_before = false;
        }
        {
            let level = el.is("text:h").then(|| el.attr("text:outline-level").and_then(|v| v.parse::<u8>().ok()).unwrap_or(1).clamp(1, 10));
            let mut r = ps.residue.as_deref().cloned().unwrap_or(crate::preserve::Residue { format: Some(Format::Odt), ..Default::default() });
            r.outline = Some((ps.style.clone(), level));
            ps.residue = Some(Rc::new(r));
        }
        if el.is("text:h") {
            let level = el.attr("text:outline-level").and_then(|v| v.parse::<u8>().ok()).unwrap_or(1).clamp(1, 10);
            if ctx.list.is_none() && el.attr("text:is-list-header") != Some("true") {
                if let Some(o) = &self.st.outline {
                    let lv = o.level(level - 1);
                    if lv.format != NumFormat::None {
                        ps.list = Some(List { numbered: true, level: level - 1, def: Some(o.id), start: el.attr("text:start-value").and_then(|v| v.parse().ok()) });
                        ps.left_indent = lv.indent;
                        ps.first_indent = -lv.hanging;
                    }
                }
            }
        }
        if let Some(l) = &ctx.list {
            // A list without a style takes its paragraph style's.
            let style = l.style.as_deref().or_else(|| sname.and_then(|n| self.st.list_of(n, set)));
            let def = style.and_then(|s| self.st.lists.get(s));
            if let Some(def) = def {
                let lv = def.level(l.level);
                // The paragraph's own indents (in its automatic style) win over the level's.
                let direct = sname.and_then(|n| self.st.auto(set).get(n)).map(|a| (a.para.left_indent.is_some(), a.para.first_indent.is_some())).unwrap_or((false, false));
                if !direct.0 {
                    ps.left_indent = lv.indent;
                }
                if !direct.1 {
                    ps.first_indent = if l.label { -lv.hanging } else { 0.0 };
                }
                if !l.label {
                    let mut r = ps.residue.as_deref().cloned().unwrap_or(crate::preserve::Residue { format: Some(Format::Odt), ..Default::default() });
                    r.in_list = Some((def.id, l.level, l.header));
                    ps.residue = Some(Rc::new(r));
                }
                if l.label {
                    ps.list = Some(List { numbered: !matches!(lv.format, NumFormat::Bullet), level: l.level, def: Some(def.id), start: l.start });
                }
            }
        }
        ps.cell = ctx.cell;
        let cs = Rc::new(cs);
        let mut b = Build::new();
        for st in std::mem::take(&mut self.carry) {
            b.object(st);
        }
        self.inline(el, set, &cs, &mut b);
        let mut p = Para::new("", cs.clone(), ps);
        if !b.text.is_empty() {
            p.text = b.text;
            p.runs = b.runs;
        }
        out.push(p);
    }

    fn inline(&mut self, el: &Element, set: Auto, style: &Rc<CharStyle>, b: &mut Build) {
        for n in &el.children {
            match n {
                Node::Text(t) => b.text(t, style),
                Node::Element(e) => self.inline_one(e, set, style, b),
            }
        }
    }

    fn inline_one(&mut self, e: &Element, set: Auto, style: &Rc<CharStyle>, b: &mut Build) {
        let with = |f: &dyn Fn(&mut CharStyle)| {
            let mut c = (**style).clone();
            f(&mut c);
            Rc::new(c)
        };
        match e.name.as_str() {
            "text:span" => {
                let st = match e.attr("text:style-name") {
                    Some(n) => Rc::new(self.st.char_style(n, set, style)),
                    None => style.clone(),
                };
                self.inline(e, set, &st, b);
            }
            "text:a" => {
                let href = e.attr("xlink:href").unwrap_or_default();
                let st = with(&|c| c.link = Some(Rc::from(href)));
                self.inline(e, set, &st, b);
            }
            "text:s" => {
                let n = e.attr("text:c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(1000);
                b.push(&" ".repeat(n), style);
                b.space = false;
            }
            "text:tab" => {
                b.push("\t", style);
                b.space = false;
            }
            "text:line-break" => {
                let mut c = [0u8; 4];
                b.push(LINE_BREAK.encode_utf8(&mut c), style);
                b.space = true;
            }
            "text:soft-page-break" => {}
            "text:note" => self.note(e, set, style, b),
            "text:bookmark" | "text:reference-mark" => b.object(with(&|c| c.foreign = Some(Rc::new(self.foreign(ForeignKind::Bookmark, e))))),
            "text:bookmark-start" | "text:bookmark-end" | "text:reference-mark-start" | "text:reference-mark-end" => {
                let key = if e.name.starts_with("text:bookmark") { "bookmark" } else { "reference" };
                let start = e.name.ends_with("-start");
                let f = self.paired(key, e.attr("text:name").unwrap_or_default(), start, ForeignKind::Bookmark, e);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
            "office:annotation" => {
                let name = e.attr("office:name").map(str::to_string);
                let mut f = match name {
                    Some(n) => (*self.paired("comment", &n, true, ForeignKind::Comment, e)).clone(),
                    None => self.foreign(ForeignKind::Comment, e),
                };
                f.author = e.child("dc:creator").map(Element::text);
                f.note = Some(Rc::new(Annotation {
                    kind: AnnotationKind::Comment,
                    author: f.author.clone(),
                    date: e.child("dc:date").map(Element::text),
                    text: crate::preserve::paragraph_texts(e, &["text:p", "text:h"]),
                }));
                let f = Rc::new(f);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
            "office:annotation-end" => {
                let f = self.paired("comment", e.attr("office:name").unwrap_or_default(), false, ForeignKind::Comment, e);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
            "text:change-start" | "text:change-end" => {
                let id = e.attr("text:change-id").unwrap_or_default();
                let mut f = (*self.paired("change", id, e.is("text:change-start"), ForeignKind::TrackedChange, e)).clone();
                f.note = self.changes.get(id).cloned();
                f.author = f.note.as_ref().and_then(|n| n.author.clone());
                let f = Rc::new(f);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
            "text:change" => {
                let mut f = self.foreign(ForeignKind::TrackedChange, e);
                f.note = self.changes.get(e.attr("text:change-id").unwrap_or_default()).cloned();
                f.author = f.note.as_ref().and_then(|n| n.author.clone());
                let f = Rc::new(f);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
            "draw:frame" => self.frame(e, set, style, b),
            "draw:a" => {
                // A link around a frame: the frame, with the whole kept for writing back.
                if let Some(f) = e.child("draw:frame") {
                    let n0 = b.runs.len();
                    self.frame(f, set, style, b);
                    // A frame kept raw goes back inside its link.
                    let whole = e.to_xml_ns(self.ns);
                    for r in &mut b.runs[n0..] {
                        if let Some(fo) = r.style.foreign.as_ref().filter(|fo| fo.xml.starts_with("<draw:frame")) {
                            let mut fo = (**fo).clone();
                            fo.xml = whole.clone();
                            let mut c = (*r.style).clone();
                            c.foreign = Some(Rc::new(fo));
                            r.style = Rc::new(c);
                        }
                    }
                } else {
                    b.object(with(&|c| c.foreign = Some(Rc::new(self.foreign(ForeignKind::Other("draw:a".into()), e)))));
                }
            }
            "draw:control" => b.object(with(&|c| c.foreign = Some(Rc::new(self.foreign(ForeignKind::Control, e))))),
            n if n.starts_with("draw:") || n.starts_with("dr3d:") => {
                let mut f = self.foreign(ForeignKind::Shape, e);
                if e.attr("text:anchor-type") == Some("as-char") {
                    f.inline_size = e.attr("svg:width").and_then(len).zip(e.attr("svg:height").and_then(len));
                }
                // A rectangle or an ellipse: its look, size and place, to draw it in DOCX.
                if let (Some(geom), Some(w), Some(h)) = (shape_geom(e), e.attr("svg:width").and_then(len), e.attr("svg:height").and_then(len)) {
                    let anchor_type = e.attr("text:anchor-type").unwrap_or("paragraph");
                    let mut look = self.box_look(e, set);
                    look.geom = geom;
                    // What a shape's style does not say is LibreOffice's default graphic style.
                    look.fill = look.fill.or(Some([0x72, 0x9f, 0xcf, 255]));
                    look.line = look.line.or(Some(crate::rich::Border { width: 0.5, color: [0x34, 0x65, 0xa4, 255], style: crate::rich::BorderStyle::Single }));
                    f.look = Some(Rc::new(look));
                    f.frame = Some((w, h, (anchor_type != "as-char").then(|| Rc::new(self.anchor(e, set, w, h, anchor_type)))));
                    if e.child("text:p").is_some() || e.child("text:list").is_some() {
                        f.story = Some(self.story(e, set));
                    }
                }
                let f = Rc::new(f);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
            "text:ruby" => {
                if let Some(base) = e.child("text:ruby-base") {
                    self.inline(base, set, style, b);
                }
            }
            "text:meta" | "text:meta-field" => self.inline(e, set, style, b),
            n if n.starts_with("text:") && field_kind(n).is_some() => {
                let kind = field_kind(n).unwrap();
                let kind = if kind == FieldKind::Date && e.attr("text:fixed") == Some("true") { FieldKind::Other } else { kind };
                let kind = if kind == FieldKind::Page && matches!(e.attr("text:select-page"), Some("previous" | "next")) { FieldKind::Other } else { kind };
                let mut f = Field::new(kind, n, &e.text());
                f.foreign = Some(Rc::new(self.foreign(ForeignKind::Field, e)));
                let f = Rc::new(f);
                b.object(with(&|c| c.field = Some(f.clone())));
            }
            _ => {
                let mut f = self.foreign(ForeignKind::Other(e.name.clone()), e);
                let t = e.text();
                if !t.trim().is_empty() {
                    f.shown = Some(t);
                }
                let f = Rc::new(f);
                b.object(with(&|c| c.foreign = Some(f.clone())));
            }
        }
    }

    /// One marker of a pair met in the file: the start makes the pair, the end finds it.
    fn paired(&mut self, key: &'static str, name: &str, start: bool, kind: ForeignKind, e: &Element) -> Rc<Foreign> {
        let k = (key, name.to_string());
        let pid = if start {
            let p = next_id();
            self.pairs.insert(k, p);
            p
        } else {
            self.pairs.remove(&k).unwrap_or_else(next_id)
        };
        let mut f = self.foreign(kind, e);
        f.pair = Some((pid, if start { Edge::Start } else { Edge::End }));
        Rc::new(f)
    }

    fn note(&mut self, e: &Element, set: Auto, style: &Rc<CharStyle>, b: &mut Build) {
        let id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let endnote = e.attr("text:note-class") == Some("endnote");
        let story = e.child("text:note-body").map(|nb| self.story(nb, set)).unwrap_or_default();
        let text = story.plain_text();
        self.notes.push(Note { id, text, story: Some(story), endnote, orig: None });
        let st = Rc::new(CharStyle { note: Some(id), ..(**style).clone() });
        b.object(st);
    }

    /// A frame: an image (in the line or anchored), a text box, or an object kept as it is.
    fn frame(&mut self, e: &Element, set: Auto, style: &Rc<CharStyle>, b: &mut Build) {
        let w = e.attr("svg:width").and_then(len);
        let h = e.attr("svg:height").or(e.attr("fo:min-height")).and_then(len);
        let anchor_type = e.attr("text:anchor-type").unwrap_or("paragraph");
        // The first image the Editor can show: a frame may hold an SVG and its PNG after it.
        let pick = e.children_named("draw:image").find_map(|img_el| {
            let href = img_el.attr("xlink:href").unwrap_or_default();
            self.pkg.data(href.trim_start_matches("./")).map(<[u8]>::to_vec).and_then(Image::from_bytes)
        });
        if e.child("draw:image").is_some() {
            if let Some(mut img) = pick {
                if let (Some(w), Some(h)) = (w, h) {
                    img.w = w;
                    img.h = h;
                }
                if anchor_type != "as-char" {
                    img.anchor = Some(Rc::new(self.anchor(e, set, img.w, img.h, anchor_type)));
                }
                img.frame = Some(Rc::new((e.to_xml_ns(self.ns), img.w, img.h, img.anchor.clone())));
                let st = Rc::new(CharStyle { image: Some(img), note: None, link: None, ..(**style).clone() });
                b.object(st);
                return;
            }
        }
        let inline_size = if anchor_type == "as-char" { w.zip(h) } else { None };
        if let Some(tb) = e.child("draw:text-box") {
            let mut f = self.foreign(ForeignKind::TextBox, e);
            f.inline_size = inline_size;
            f.story = Some(self.story(tb, set));
            f.look = Some(Rc::new(self.box_look(e, set)));
            if let (Some(w), Some(h)) = (w, h) {
                let anchor = (anchor_type != "as-char").then(|| Rc::new(self.anchor(e, set, w, h, anchor_type)));
                f.frame = Some((w, h, anchor));
            }
            b.object(Rc::new(CharStyle { foreign: Some(Rc::new(f)), ..(**style).clone() }));
            return;
        }
        let kind = if e.child("draw:object").is_some_and(|o| o.find("math:math").is_some()) {
            ForeignKind::Equation
        } else if e.child("draw:object").is_some() || e.child("draw:object-ole").is_some() {
            ForeignKind::Chart
        } else {
            ForeignKind::Other("draw:frame".into())
        };
        let mut f = self.foreign(kind, e);
        f.inline_size = inline_size;
        b.object(Rc::new(CharStyle { foreign: Some(Rc::new(f)), ..(**style).clone() }));
    }

    /// A text box's or a shape's line, fill and margins, from its graphic style.
    fn box_look(&self, e: &Element, set: Auto) -> crate::preserve::BoxLook {
        use super::props::{border, color, len};
        let g = e.attr("draw:style-name").map(|n| self.st.other_props(n, set, "style:graphic-properties")).unwrap_or_default();
        let side = |base: &str, f: &dyn Fn(&str) -> Option<f32>| -> Option<[f32; 4]> {
            let all = g.attr(base).and_then(f);
            let one = |s: &str| g.attr(&format!("{base}-{s}")).and_then(f).or(all);
            let v = [one("top"), one("right"), one("bottom"), one("left")];
            v.iter().any(Option::is_some).then(|| v.map(|x| x.unwrap_or(0.0)))
        };
        // What the style does not say: the default graphic style's, then ODF's (a solid line).
        let dflt = self.st.default_graphic.as_ref();
        let stroke = |n: &str| g.attr(n).or_else(|| dflt.and_then(|d| d.attr(n)));
        let line = g.attr("fo:border").or(g.attr("fo:border-top")).and_then(border).or_else(|| match stroke("draw:stroke") {
            Some("none") => Some(crate::rich::Border::NONE),
            Some(_) => Some(crate::rich::Border {
                width: stroke("svg:stroke-width").and_then(len).unwrap_or(0.5).max(0.5),
                color: stroke("svg:stroke-color").and_then(color).unwrap_or([0, 0, 0, 255]),
                style: crate::rich::BorderStyle::Single,
            }),
            None if dflt.is_some_and(|d| d.attr("svg:stroke-color").is_some()) => Some(crate::rich::Border {
                width: stroke("svg:stroke-width").and_then(len).unwrap_or(0.5).max(0.5),
                color: stroke("svg:stroke-color").and_then(color).unwrap_or([0, 0, 0, 255]),
                style: crate::rich::BorderStyle::Single,
            }),
            None => None,
        });
        let fill = match g.attr("draw:fill") {
            Some("none") => Some([0, 0, 0, 0]),
            Some("solid") => g.attr("draw:fill-color").and_then(color).or(Some([0x72, 0x9f, 0xcf, 255])),
            _ => match g.attr("fo:background-color") {
                Some("transparent") => Some([0, 0, 0, 0]),
                Some(c) => color(c),
                None => None,
            },
        };
        crate::preserve::BoxLook { line, fill, inset: side("fo:padding", &len), geom: Default::default() }
    }

    /// Where an anchored frame goes, from its position and its graphic style.
    fn anchor(&self, e: &Element, set: Auto, w: f32, h: f32, anchor_type: &str) -> Anchor {
        let g = e.attr("draw:style-name").map(|n| self.st.other_props(n, set, "style:graphic-properties")).unwrap_or_default();
        let a = |n: &str| g.attr(n);
        let page = &self.secs.cur.page;
        let text_w = page.width - page.margin_left - page.margin_right;
        let text_h = page.height - page.margin_top - page.margin_bottom;
        let on_page = anchor_type == "page";
        let from_x = match a("style:horizontal-rel") {
            Some("page" | "page-start-margin" | "page-end-margin") => AnchorX::Page,
            Some("page-content") => AnchorX::Margin,
            _ if on_page => AnchorX::Page,
            _ => AnchorX::Column,
        };
        let from_y = match a("style:vertical-rel") {
            Some("page") => AnchorY::Page,
            Some("page-content") => AnchorY::Margin,
            _ if on_page => AnchorY::Page,
            _ => AnchorY::Paragraph,
        };
        let (ref_w, ref_h) = match (from_x, from_y) {
            (AnchorX::Page, _) => (page.width, page.height),
            _ => (text_w, text_h),
        };
        let svg_x = e.attr("svg:x").and_then(len).unwrap_or(0.0);
        let svg_y = e.attr("svg:y").and_then(len).unwrap_or(0.0);
        let x = match a("style:horizontal-pos") {
            Some("left" | "inside") => 0.0,
            Some("center") => (ref_w - w) / 2.0,
            Some("right" | "outside") => ref_w - w,
            _ => svg_x,
        };
        let y = match a("style:vertical-pos") {
            Some("top") => 0.0,
            Some("middle" | "center") => (ref_h - h) / 2.0,
            Some("bottom") => ref_h - h,
            _ => svg_y,
        };
        let wrap = match a("style:wrap") {
            Some("none") => Wrap::TopBottom,
            Some("run-through") => {
                if a("style:run-through") == Some("background") {
                    Wrap::Behind
                } else {
                    Wrap::Front
                }
            }
            _ => Wrap::Square,
        };
        let m = |n: &str| a(n).and_then(len).unwrap_or(0.0);
        Anchor { from_x, from_y, x, y, wrap, dist: [m("fo:margin-top"), m("fo:margin-right"), m("fo:margin-bottom"), m("fo:margin-left")], residue: None }
    }

    fn table(&mut self, el: &Element, set: Auto, ctx: &Ctx, out: &mut Vec<Para>) {
        // A table in a cell: the Editor has no nested tables; kept as it is.
        if ctx.cell.is_some() {
            self.foreign_block(el, ForeignKind::Other("table:table".into()), ctx, set, out);
            // Its text, shown in place of the marker.
            let mut cells = Vec::new();
            let mut rows = Vec::new();
            collect_rows(el, false, &mut rows);
            for (row, _) in rows {
                for c in row.children_named("table:table-cell") {
                    cells.push(c.text());
                }
            }
            if let Some(f) = out.last_mut().and_then(|p| p.style.foreign.as_mut()) {
                Rc::make_mut(f).shown = Some(cells.join(" | "));
            }
            return;
        }
        let id = self.next_table;
        self.next_table += 1;
        let mut props = TableProps { borders: false, ..TableProps::default() };
        // The table's own attributes (its name), written back as they came.
        let attrs: Vec<(String, String)> = el.attrs.iter().filter(|(k, _)| k != "table:style-name").cloned().collect();
        if !attrs.is_empty() {
            props.residue = Some(Rc::new(crate::preserve::Residue { format: Some(crate::preserve::Format::Odt), attrs, ..Default::default() }));
        }
        if let Some(n) = el.attr("table:style-name") {
            if ctx.top && set == Auto::Content && !out.is_empty() {
                let style = self.st.auto(set).get(n).map(|a| &a.el).or_else(|| self.st.named_other.get(n));
                if let Some(m) = style.and_then(|e| e.attr("style:master-page-name")).map(str::to_string) {
                    let _ = self.begin_master(&m, out);
                }
            }
            let tp = self.st.other_props(n, set, "style:table-properties");
            props.width = tp.attr("style:width").and_then(len);
            props.align = match tp.attr("table:align") {
                Some("center") => Align::Center,
                Some("right") => Align::Right,
                _ => Align::Left,
            };
            props.indent = tp.attr("fo:margin-left").and_then(len).unwrap_or(0.0);
            props.props_residue = super::props::residue(&tp, &["style:width", "table:align", "fo:margin-left"]);
            if props.align == Align::Left && tp.attr("table:align") == Some("margins") {
                props.width = None;
            }
        }
        // Columns: absolute widths or relative ones ("1234*"), as fractions.
        let mut cols: Vec<f32> = Vec::new();
        collect_columns(el, &mut |c: &Element| {
            let rep = c.attr("table:number-columns-repeated").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(1024);
            let p = c.attr("table:style-name").map(|n| self.st.other_props(n, set, "style:table-column-properties")).unwrap_or_default();
            let w = p.attr("style:rel-column-width").and_then(|v| v.trim_end_matches('*').parse::<f32>().ok()).or_else(|| p.attr("style:column-width").and_then(len)).unwrap_or(1.0);
            cols.extend(std::iter::repeat_n(w, rep));
        });
        let total: f32 = cols.iter().sum();
        if total > 0.0 {
            props.widths = cols.iter().map(|w| w / total).collect();
        }
        // Rows, with the header rows marked.
        let mut rows: Vec<(&Element, bool)> = Vec::new();
        collect_rows(el, false, &mut rows);
        let mut pending: HashMap<u16, (u16, u16)> = HashMap::new();
        for (r, (row, header)) in rows.iter().enumerate() {
            let r = r as u16;
            let mut rp = RowProps { header: *header, ..RowProps::default() };
            if let Some(n) = row.attr("table:style-name") {
                let p = self.st.other_props(n, set, "style:table-row-properties");
                if let Some(h) = p.attr("style:row-height").and_then(len) {
                    rp.height = Some(h);
                    rp.exact = true;
                } else if let Some(h) = p.attr("style:min-row-height").and_then(len) {
                    rp.height = Some(h);
                }
                rp.cant_split = p.attr("fo:keep-together") == Some("always");
                rp.residue = super::props::residue(&p, &["style:row-height", "style:min-row-height", "fo:keep-together"]);
            }
            if rp != RowProps::default() {
                if props.rows.len() <= r as usize {
                    props.rows.resize(r as usize + 1, RowProps::default());
                }
                props.rows[r as usize] = rp;
            }
            let mut c: u16 = 0;
            for cell in row.elements() {
                let covered = cell.is("table:covered-table-cell");
                if !covered && !cell.is("table:table-cell") {
                    continue;
                }
                let rep = cell.attr("table:number-columns-repeated").and_then(|v| v.parse::<u16>().ok()).unwrap_or(1).clamp(1, 1024);
                for _ in 0..rep {
                    if covered {
                        // Below a cell merged down: an empty cell going on with it.
                        if let Some(&(left, span)) = pending.get(&c) {
                            if left > 0 {
                                let (cs, mut ps) = self.st.para_style(None, set);
                                ps.cell = Some(Cell { table: id, row: r, col: c, span, vmerge: VMerge::Continue });
                                out.push(Para::new("", Rc::new(cs), ps));
                                if left == 1 {
                                    pending.remove(&c);
                                } else {
                                    pending.insert(c, (left - 1, span));
                                }
                            }
                        }
                        c += 1;
                        continue;
                    }
                    let span = cell.attr("table:number-columns-spanned").and_then(|v| v.parse::<u16>().ok()).unwrap_or(1).max(1);
                    let rspan = cell.attr("table:number-rows-spanned").and_then(|v| v.parse::<u16>().ok()).unwrap_or(1).max(1);
                    let vmerge = if rspan > 1 { VMerge::Start } else { VMerge::None };
                    if rspan > 1 {
                        pending.insert(c, (rspan - 1, span));
                    }
                    let here = Cell { table: id, row: r, col: c, span, vmerge };
                    let n0 = out.len();
                    self.blocks(cell, set, &Ctx { cell: Some(here), list: None, top: false }, out);
                    if out.len() == n0 {
                        let (cs, mut ps) = self.st.para_style(None, set);
                        ps.cell = Some(here);
                        out.push(Para::new("", Rc::new(cs), ps));
                    }
                    let mut cp = cell.attr("table:style-name").map(|n| cell_props(&self.st.other_props(n, set, "style:table-cell-properties"))).unwrap_or_default();
                    if let Some(e) = cell.attr("table:style-name").and_then(|n| self.st.auto(set).get(n).map(|a| &a.el).or_else(|| self.st.named_other.get(n))) {
                        let attrs: Vec<(String, String)> = e.attrs.iter().filter(|(k, _)| !matches!(k.as_str(), "style:name" | "style:family" | "style:display-name")).cloned().collect();
                        let kids: String = e.elements().filter(|c| !c.is("style:table-cell-properties")).map(Element::to_xml).collect();
                        if !attrs.is_empty() || !kids.is_empty() {
                            cp.extra = Some(Rc::new((attrs, kids)));
                        }
                    }
                    let skip = ["table:style-name", "table:number-columns-spanned", "table:number-rows-spanned", "table:number-columns-repeated"];
                    let attrs: Vec<(String, String)> = cell.attrs.iter().filter(|(k, _)| !skip.contains(&k.as_str())).cloned().collect();
                    if !attrs.is_empty() && attrs != [("office:value-type".to_string(), "string".to_string())] {
                        cp.value = Some(Rc::new((cell_text(&out[n0..]), attrs)));
                    }
                    if !cp.is_default() {
                        props.cells.insert((r, c), cp);
                    }
                    c += 1;
                }
            }
        }
        self.tables.insert(id, props);
    }
}

/// About how high a header or footer is: each paragraph's lines at its largest letter.
fn story_height(s: &Story) -> f32 {
    s.paras
        .iter()
        .map(|p| {
            let size = p.runs.iter().map(|r| r.style.size).fold(0.0f32, f32::max);
            let lines = 1 + p.text.matches(LINE_BREAK).count();
            p.style.space_before + p.style.space_after + lines as f32 * size * 1.15 * p.style.line_spacing.max(1.0)
        })
        .sum()
}

/// The text of a cell's paragraphs, a line each.
pub fn cell_text(paras: &[Para]) -> String {
    paras.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// A cell's look from `style:table-cell-properties`.
fn cell_props(p: &Element) -> CellProps {
    let mut cp = CellProps { shading: p.attr("fo:background-color").and_then(color), borders: borders(p), ..CellProps::default() };
    let pads = paddings(p);
    if pads.iter().any(Option::is_some) {
        cp.margins = Some(pads.map(|v| v.unwrap_or(0.0)));
    }
    cp.valign = match p.attr("style:vertical-align") {
        Some("middle") => VAlign::Middle,
        Some("bottom") => VAlign::Bottom,
        _ => VAlign::Top,
    };
    cp.residue = super::props::residue(p, CELL_KNOWN);
    cp
}

/// The attributes of `style:table-cell-properties` the Editor reads.
pub const CELL_KNOWN: &[&str] = &[
    "fo:background-color",
    "fo:border",
    "fo:border-top",
    "fo:border-right",
    "fo:border-bottom",
    "fo:border-left",
    "fo:padding",
    "fo:padding-top",
    "fo:padding-right",
    "fo:padding-bottom",
    "fo:padding-left",
    "style:vertical-align",
];

fn collect_columns(el: &Element, f: &mut dyn FnMut(&Element)) {
    for c in el.elements() {
        match c.name.as_str() {
            "table:table-column" => f(c),
            "table:table-columns" | "table:table-header-columns" | "table:table-column-group" => collect_columns(c, f),
            _ => {}
        }
    }
}

fn collect_rows<'e>(el: &'e Element, header: bool, out: &mut Vec<(&'e Element, bool)>) {
    for c in el.elements() {
        match c.name.as_str() {
            "table:table-row" => out.push((c, header)),
            "table:table-header-rows" => collect_rows(c, true, out),
            "table:table-rows" | "table:table-row-group" => collect_rows(c, header, out),
            _ => {}
        }
    }
}

/// The field a `text:` element computes or shows, if it is a field.
fn field_kind(name: &str) -> Option<FieldKind> {
    Some(match name {
        "text:page-number" => FieldKind::Page,
        "text:page-count" => FieldKind::NumPages,
        "text:date" => FieldKind::Date,
        "text:title" => FieldKind::Title,
        "text:time" | "text:author-name" | "text:author-initials" | "text:subject" | "text:description" | "text:keywords" | "text:file-name" | "text:chapter" | "text:sequence" | "text:bookmark-ref" | "text:reference-ref" | "text:note-ref" | "text:sequence-ref" | "text:user-defined" | "text:variable-get" | "text:variable-set" | "text:variable-input" | "text:expression" | "text:template-name" | "text:word-count" | "text:character-count" | "text:paragraph-count" | "text:image-count" | "text:table-count" | "text:object-count" | "text:creation-date" | "text:creation-time" | "text:modification-date" | "text:modification-time" | "text:print-date" | "text:print-time" | "text:initial-creator" | "text:creator" | "text:printed-by" | "text:editing-duration" | "text:editing-cycles" | "text:page-variable-get" | "text:page-variable-set" | "text:database-display" | "text:database-name" | "text:placeholder" | "text:conditional-text" | "text:hidden-text" | "text:drop-down" | "text:sender-firstname" | "text:sender-lastname" | "text:sender-company" | "text:sender-email" | "text:script" | "text:execute-macro" | "text:table-formula" | "text:user-field-get" | "text:user-field-input" | "text:sequence-ref-get" | "text:page-continuation" | "text:bibliography-mark" | "text:alphabetical-index-mark" | "text:toc-mark" => FieldKind::Other,
        _ => return None,
    })
}

/// The first paragraph of the body, through lists, sections and tables.
fn first_para(el: &Element) -> Option<&Element> {
    for c in el.elements() {
        match c.name.as_str() {
            "text:p" | "text:h" => return Some(c),
            "text:list" | "text:list-item" | "text:section" | "table:table" | "table:table-row" | "table:table-cell" | "table:table-header-rows" => {
                if let Some(p) = first_para(c) {
                    return Some(p);
                }
            }
            _ => {}
        }
    }
    None
}

/// Puts the object character with style `st` at byte `at` of the paragraph.
fn insert_object(p: &mut Para, at: usize, st: Rc<CharStyle>) {
    let len = NOTE_CHAR.len_utf8();
    let mut runs = Vec::with_capacity(p.runs.len() + 2);
    let mut pos = 0;
    let mut done = false;
    for r in p.runs.drain(..) {
        if !done && at < pos + r.len.max(1) {
            let head = at - pos;
            if head > 0 {
                runs.push(Run { len: head, style: r.style.clone() });
            }
            runs.push(Run { len, style: st.clone() });
            if r.len > head {
                runs.push(Run { len: r.len - head, style: r.style.clone() });
            }
            done = true;
        } else {
            runs.push(Run { len: r.len, style: r.style.clone() });
        }
        pos += r.len;
    }
    if !done {
        runs.push(Run { len, style: st });
    }
    runs.retain(|r| r.len > 0);
    p.text.insert(at, NOTE_CHAR);
    p.runs = runs;
}

/// The outline of a simple shape (`draw:rect`, `draw:ellipse`, a `draw:custom-shape` of those
/// kinds); `None` for any other.
fn shape_geom(e: &Element) -> Option<crate::preserve::Geom> {
    use crate::preserve::Geom;
    let round = |e: &Element| e.attr("draw:corner-radius").and_then(len).is_some_and(|r| r > 0.0);
    match e.name.as_str() {
        "draw:rect" if round(e) => Some(Geom::RoundRect),
        "draw:rect" => Some(Geom::Rect),
        "draw:ellipse" | "draw:circle" if e.attr("draw:kind").is_none_or(|k| k == "full") => Some(Geom::Ellipse),
        "draw:custom-shape" => match e.child("draw:enhanced-geometry")?.attr("draw:type")? {
            "rectangle" | "flowchart-process" => Some(Geom::Rect),
            "round-rectangle" | "flowchart-alternate-process" => Some(Geom::RoundRect),
            "ellipse" | "circle" | "flowchart-connector" => Some(Geom::Ellipse),
            _ => None,
        },
        _ => None,
    }
}

