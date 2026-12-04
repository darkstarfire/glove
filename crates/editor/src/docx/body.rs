//! The body of a Word document to the Editor's paragraphs: paragraphs and runs, sections
//! (`w:sectPr`) with their headers and footers, notes, fields (simple and complex), links,
//! bookmarks, breaks, tables (merged cells, header rows, borders, shading), images in the line
//! and anchored, and `mc:AlternateContent` (the choice drawn, the whole block kept). What the
//! Editor does not model becomes `Foreign`, kept as XML to be written back: comments,
//! tracked changes, content controls, text boxes, shapes and VML.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::props::{border, on, para_props, run_props, shading, twips};
use super::styles::{merge_el, Look, Styles};
use super::OpenError;
use crate::layout::LINE_BREAK;
use crate::lists::NumFormat;
use crate::office::dom::{self, Element, Node};
use crate::office::package::{read_rels, rels_name, resolve, Package, Rel};
use crate::preserve::{next_id, Annotation, AnnotationKind, Edge, Foreign, ForeignKind, Format};
use crate::rich::{
    Align, Anchor, AnchorX, AnchorY, Border, Cell, CellProps, CharStyle, Columns, Field, FieldKind, HfStories, Image, List, Note, PageSetup, Para, RowProps, Run, Section, SectionStart, Story,
    TableProps, VAlign, VMerge, Wrap, NOTE_CHAR,
};
use crate::styles::{CharProps, ParaProps};

/// English Metric Units per point.
const EMU: f32 = 12700.0;

/// Where a block is: in a cell (with what the table style gives it), or at the top of the body.
#[derive(Clone, Default)]
struct Ctx {
    cell: Option<Cell>,
    table: Option<Rc<(CharProps, ParaProps)>>,
    top: bool,
}

/// A paragraph being built: its text, runs, and where page breaks fell.
struct Build {
    text: String,
    runs: Vec<Run>,
    breaks: Vec<usize>,
}

impl Build {
    fn new() -> Build {
        Build { text: String::new(), runs: Vec::new(), breaks: Vec::new() }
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

    fn object(&mut self, style: Rc<CharStyle>) {
        let mut b = [0u8; 4];
        self.push(NOTE_CHAR.encode_utf8(&mut b), &style);
    }
}

/// A complex field (`w:fldChar`) being read.
struct Fld {
    /// The runs read so far, raw: up to the separator, or all of them when the field becomes
    /// one object.
    xml: String,
    prefixes: Vec<String>,
    instr: String,
    /// Fields nested in the instruction.
    depth: u32,
    separated: bool,
    /// The field ends in the same paragraph with nothing nested: it may become one object.
    can_collapse: bool,
    /// Shown as one object computing its value (PAGE, NUMPAGES…).
    collapse: bool,
    result: String,
    style: Rc<CharStyle>,
    pid: u64,
    /// A HYPERLINK field's address, for the runs of its result.
    link: Option<Rc<str>>,
}

pub struct Reader<'a> {
    st: &'a Styles,
    pkg: &'a Package,
    ns: &'a HashMap<String, String>,
    main: String,
    /// The part being read (the body, a header, a note) and its relationships.
    part: String,
    rels: Vec<Rel>,
    pub notes: Vec<Note>,
    pub tables: HashMap<u32, TableProps>,
    next_table: u32,
    pairs: HashMap<(&'static str, String), u64>,
    pub even_odd: bool,
    /// Word before 2013: a table's indent measures to the first cell's text.
    old_indent: bool,
    /// Footnotes and endnotes by (endnote, id): the element and its part.
    note_src: HashMap<(bool, String), (Rc<Element>, String)>,
    comments: HashMap<String, Rc<Element>>,
    comments_part: String,
    /// Numbering instances already used (a start override counts at the first use).
    used_nums: HashSet<u32>,
    fields: Vec<Fld>,
    /// Markers met between paragraphs, for the next one, and their markup.
    carry: Vec<Rc<CharStyle>>,
    carry_raw: String,
    /// Headers and footers already read, by part.
    stories: HashMap<String, Rc<Story>>,
    /// The page of each section in order, and the section being read (anchored objects are
    /// placed on it before its `w:sectPr` comes).
    pages: Vec<PageSetup>,
    sect: usize,
    prev_hf: (HfStories, HfStories),
    /// A page break ended the last paragraph: the next one begins a page.
    carry_break: bool,
    pending_break: bool,
}

impl<'a> Reader<'a> {
    pub fn new(st: &'a Styles, pkg: &'a Package, main: &str, rels: &[Rel], ns: &'a HashMap<String, String>) -> Reader<'a> {
        Reader {
            st,
            pkg,
            ns,
            main: main.to_string(),
            part: main.to_string(),
            rels: rels.to_vec(),
            notes: Vec::new(),
            tables: HashMap::new(),
            next_table: 1,
            pairs: HashMap::new(),
            even_odd: false,
            old_indent: false,
            note_src: HashMap::new(),
            comments: HashMap::new(),
            comments_part: String::new(),
            used_nums: HashSet::new(),
            fields: Vec::new(),
            carry: Vec::new(),
            carry_raw: String::new(),
            stories: HashMap::new(),
            pages: Vec::new(),
            sect: 0,
            prev_hf: Default::default(),
            carry_break: false,
            pending_break: false,
        }
    }

    /// The footnotes or endnotes part: its notes, read when the body points to them.
    pub fn notes_part(&mut self, root: &Element, part: &str, endnote: bool) {
        let tag = if endnote { "w:endnote" } else { "w:footnote" };
        for n in root.children_named(tag) {
            if matches!(n.attr("w:type"), Some("separator" | "continuationSeparator" | "continuationNotice")) {
                continue;
            }
            if let Some(id) = n.attr("w:id") {
                self.note_src.insert((endnote, id.to_string()), (Rc::new(n.clone()), part.to_string()));
            }
        }
    }

    pub fn comments_part(&mut self, root: &Element, part: &str) {
        self.comments_part = part.to_string();
        for c in root.children_named("w:comment") {
            if let Some(id) = c.attr("w:id") {
                self.comments.insert(id.to_string(), Rc::new(c.clone()));
            }
        }
    }

    /// The body (`w:body`) to paragraphs, and the last section.
    pub fn body(&mut self, body: &Element) -> Result<(Vec<Para>, Section), OpenError> {
        self.old_indent = super::compat_mode(self.pkg, &self.main) < 15;
        if let Some(settings) = self.rels.iter().find(|r| super::rel_is(r, "settings")).map(|r| resolve(&self.main, &r.target)) {
            if let Some(d) = self.pkg.text(&settings).and_then(|x| dom::parse(x.trim_start_matches('\u{FEFF}')).ok()) {
                self.even_odd = d.root.child("w:evenAndOddHeaders").is_some_and(on);
            }
        }
        let mut sects = Vec::new();
        collect_sects(body, &mut sects);
        self.pages = sects.iter().map(|s| page_of(s)).collect();
        let mut out = Vec::new();
        self.blocks(body, &Ctx { top: true, ..Ctx::default() }, &mut out);
        if out.is_empty() {
            let (cs, ps) = self.st.para_style(None, None);
            out.push(Para::new("", Rc::new(cs), ps));
        }
        // Markers after the last paragraph go at its end.
        let raw = std::mem::take(&mut self.carry_raw);
        let last = out.last_mut().unwrap();
        for st in std::mem::take(&mut self.carry) {
            let at = last.text.len();
            insert_object(last, at, st);
        }
        if !raw.is_empty() {
            if last.style.cell.is_some() {
                drop_src(last);
            } else {
                append_src(last, &raw);
            }
        }
        // Without a `w:sectPr` the page is Word's own: Letter, margins of 1.25 and 1 inch.
        let last = match body.child("w:sectPr") {
            Some(sp) => self.section(sp),
            None => Section { page: page_of(&Element::new("w:sectPr")), ..Section::default() },
        };
        Ok((out, last))
    }

    fn page(&self) -> PageSetup {
        self.pages.get(self.sect).or(self.pages.last()).cloned().unwrap_or_else(|| page_of(&Element::new("w:sectPr")))
    }

    /// A `w:sectPr` as a section; header and footer kinds it does not name come from the
    /// section before, as in Word.
    fn section(&mut self, sp: &Element) -> Section {
        let mut s = Section { page: page_of(sp), header_space: 0.0, footer_space: 0.0, ..Section::default() };
        if let Some(m) = sp.child("w:pgMar") {
            let t = |n: &str| m.attr(n).and_then(twips);
            s.header_dist = t("w:header").unwrap_or(36.0);
            s.footer_dist = t("w:footer").unwrap_or(36.0);
        }
        if let Some(c) = sp.child("w:cols") {
            let cols: Vec<&Element> = c.children_named("w:col").collect();
            let count = if c.attr("w:equalWidth").is_some_and(|v| v == "0" || v == "false") && !cols.is_empty() {
                cols.len()
            } else {
                c.attr("w:num").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1)
            };
            s.columns = Columns { count: count.clamp(1, 16) as u8, gap: c.attr("w:space").and_then(twips).unwrap_or(36.0), separator: c.attr("w:sep").is_some_and(|v| v == "1" || v == "true" || v == "on") };
        }
        s.start = match sp.child("w:type").and_then(|t| t.attr("w:val")) {
            Some("continuous") => SectionStart::Continuous,
            Some("evenPage") => SectionStart::EvenPage,
            Some("oddPage") => SectionStart::OddPage,
            Some("nextColumn") => SectionStart::NewColumn,
            _ => SectionStart::NewPage,
        };
        s.title_page = sp.child("w:titlePg").is_some_and(on);
        // Kept in the residue too, so it goes back as it came.
        s.page_start = sp.child("w:pgNumType").and_then(|e| e.attr("w:start")).and_then(|v| v.parse().ok());
        let (mut header, mut footer) = self.prev_hf.clone();
        for (tag, hf) in [("w:headerReference", &mut header), ("w:footerReference", &mut footer)] {
            for r in sp.children_named(tag) {
                let story = r.attr("r:id").and_then(|id| self.hf_story(id));
                match r.attr("w:type") {
                    Some("first") => hf.first = story,
                    Some("even") => hf.even = story,
                    _ => hf.default = story,
                }
            }
        }
        self.prev_hf = (header.clone(), footer.clone());
        s.header = header;
        s.footer = footer;
        let known = ["w:headerReference", "w:footerReference", "w:pgSz", "w:pgMar", "w:cols", "w:titlePg", "w:type"];
        s.residue = super::props::residue(sp, &known);
        s
    }

    /// A header or footer part by its relationship from the body.
    fn hf_story(&mut self, rel_id: &str) -> Option<Rc<Story>> {
        let rels = rels_of(self.pkg, &self.main);
        let part = rels.iter().find(|r| r.id == rel_id && !r.external).map(|r| resolve(&self.main, &r.target))?;
        if let Some(s) = self.stories.get(&part) {
            return Some(s.clone());
        }
        let doc = self.pkg.text(&part).and_then(|x| dom::parse(x.trim_start_matches('\u{FEFF}')).ok())?;
        let mut s = self.story_in(&doc.root, &part);
        Rc::make_mut(&mut s).part = Some(Rc::from(part.as_str()));
        self.stories.insert(part, s.clone());
        Some(s)
    }

    /// The paragraphs of an element of another part (a header, a note, a comment), read with
    /// that part's relationships.
    fn story_in(&mut self, el: &Element, part: &str) -> Rc<Story> {
        let rels = if part == self.part { self.rels.clone() } else { rels_of(self.pkg, part) };
        let saved_part = std::mem::replace(&mut self.part, part.to_string());
        let saved_rels = std::mem::replace(&mut self.rels, rels);
        let saved_fields = std::mem::take(&mut self.fields);
        let saved_carry = std::mem::take(&mut self.carry);
        let saved_raw = std::mem::take(&mut self.carry_raw);
        let story = self.story(el);
        self.part = saved_part;
        self.rels = saved_rels;
        self.fields = saved_fields;
        self.carry = saved_carry;
        self.carry_raw = saved_raw;
        story
    }

    /// The paragraphs of an element of the part being read (a text box).
    fn story(&mut self, el: &Element) -> Rc<Story> {
        let mut paras = Vec::new();
        let saved = std::mem::take(&mut self.carry);
        let saved_raw = std::mem::take(&mut self.carry_raw);
        self.blocks(el, &Ctx::default(), &mut paras);
        for st in std::mem::take(&mut self.carry) {
            if let Some(last) = paras.last_mut() {
                let at = last.text.len();
                insert_object(last, at, st);
                drop_src(last);
            }
        }
        self.carry = saved;
        self.carry_raw = saved_raw;
        Rc::new(Story { paras, part: None })
    }

    fn foreign_xml(&self, kind: ForeignKind, xml: String, prefixes: &[String]) -> Foreign {
        let mut f = Foreign::new(Format::Docx, kind, xml);
        let mut seen: Vec<&str> = Vec::new();
        for p in prefixes {
            if p != "w" && !seen.contains(&p.as_str()) {
                seen.push(p);
                if let Some(u) = self.ns.get(p) {
                    f.namespaces.push((p.clone(), u.clone()));
                }
            }
        }
        f
    }

    fn foreign(&self, kind: ForeignKind, el: &Element) -> Foreign {
        let mut p = Vec::new();
        el.prefixes(&mut p);
        self.foreign_xml(kind, el.to_xml(), &p)
    }

    fn foreign_block(&self, el: &Element, kind: ForeignKind, ctx: &Ctx, out: &mut Vec<Para>) {
        let (cs, mut ps) = self.st.para_style(None, ctx.table.as_deref());
        let mut f = self.foreign(kind, el);
        let t = el.text();
        if !t.trim().is_empty() {
            f.shown = Some(t);
        }
        ps.foreign = Some(Rc::new(f));
        ps.cell = ctx.cell;
        out.push(Para::new("", Rc::new(cs), ps));
    }

    fn blocks(&mut self, parent: &Element, ctx: &Ctx, out: &mut Vec<Para>) {
        for el in parent.elements() {
            match el.name.as_str() {
                "w:p" => self.paragraph(el, ctx, out),
                "w:tbl" => self.table(el, ctx, out),
                "w:sdt" => self.block_sdt(el, ctx, out),
                "w:customXml" | "w:smartTag" => self.blocks(el, ctx, out),
                "w:ins" | "w:moveTo" | "w:del" | "w:moveFrom" if el.child("w:p").is_some() || el.child("w:tbl").is_some() => self.blocks(el, ctx, out),
                "mc:AlternateContent" => match el.child("mc:Choice").filter(|c| c.child("w:p").is_some() || c.child("w:tbl").is_some()) {
                    Some(c) => self.blocks(c, ctx, out),
                    None => match el.child("mc:Fallback") {
                        Some(f) => self.blocks(f, ctx, out),
                        None => self.foreign_block(el, ForeignKind::Other(el.name.clone()), ctx, out),
                    },
                },
                // Range markers between paragraphs: an end goes on the paragraph before, a start
                // (and what follows it) on the next one.
                "w:bookmarkStart" | "w:bookmarkEnd" | "w:commentRangeStart" | "w:commentRangeEnd" | "w:moveFromRangeStart" | "w:moveFromRangeEnd" | "w:moveToRangeStart" | "w:moveToRangeEnd" | "w:permStart" | "w:permEnd" => {
                    let (cs, _) = self.st.para_style(None, ctx.table.as_deref());
                    let mut b = Build::new();
                    self.inline_one(el, &Rc::new(cs), None, &mut b, &HashSet::new());
                    let is_end = el.name.ends_with("End");
                    let raw = el.to_xml();
                    for r in b.runs {
                        // An end after starts waiting for the next paragraph goes with them (the
                        // order stays the file's).
                        let back = is_end && self.carry.is_empty();
                        match out.last_mut().filter(|p| back && p.style.cell == ctx.cell && p.style.foreign.is_none()) {
                            Some(last) => {
                                let at = last.text.len();
                                insert_object(last, at, r.style);
                                append_src(last, &raw);
                            }
                            None => {
                                self.carry.push(r.style);
                                self.carry_raw.push_str(&raw);
                            }
                        }
                    }
                }
                "w:sectPr" | "w:tblPr" | "w:tcPr" | "w:trPr" | "w:proofErr" => {}
                _ => self.foreign_block(el, ForeignKind::Other(el.name.clone()), ctx, out),
            }
        }
    }

    /// A content control around blocks (a table of contents, a cover page): its paragraphs,
    /// between two markers holding its settings.
    fn block_sdt(&mut self, el: &Element, ctx: &Ctx, out: &mut Vec<Para>) {
        let n0 = out.len();
        if let Some(c) = el.child("w:sdtContent") {
            self.blocks(c, ctx, out);
        }
        if out.len() == n0 {
            return;
        }
        let plain = |p: &Para| p.style.cell == ctx.cell && p.style.foreign.is_none();
        if !(plain(&out[n0]) && out.last().is_some_and(plain)) {
            return;
        }
        let gallery = el.child("w:sdtPr").and_then(|p| p.find("w:docPartGallery")).and_then(|g| g.attr("w:val")).unwrap_or_default();
        let kind = if gallery.contains("Table of Contents") || gallery.contains("Bibliograph") { ForeignKind::Field } else { ForeignKind::Other("w:sdt".into()) };
        let (open, prefixes) = sdt_open(el);
        let pid = next_id();
        let mut start = self.foreign_xml(kind.clone(), open, &prefixes);
        start.pair = Some((pid, Edge::Start));
        let mut end = Foreign::new(Format::Docx, kind, "</w:sdtContent></w:sdt>");
        end.pair = Some((pid, Edge::End));
        let first = &mut out[n0];
        let st0 = Rc::new(CharStyle { foreign: Some(Rc::new(start)), ..(*first.runs[0].style).clone() });
        insert_object(first, 0, st0);
        let last = out.last_mut().unwrap();
        let st1 = Rc::new(CharStyle { foreign: Some(Rc::new(end)), ..(*last.runs.last().unwrap().style).clone() });
        let at = last.text.len();
        insert_object(last, at, st1);
    }

    fn paragraph(&mut self, el: &Element, ctx: &Ctx, out: &mut Vec<Para>) {
        let ppr = el.child("w:pPr");
        let pstyle = ppr.and_then(|p| p.child("w:pStyle")).and_then(|e| e.attr("w:val"));
        let para_id = self.st.para_id(pstyle).map(str::to_string);
        let (mut cs, mut ps) = self.st.para_style(pstyle, ctx.table.as_deref());
        let (direct, extra, residue) = ppr.map(|p| para_props(p, &self.st.theme)).unwrap_or_default();
        // Numbering: the paragraph's own, else its style's; numId 0 takes it away.
        let style_num = self.st.num_of(pstyle);
        let num = match extra.num {
            Some((id, lvl)) => {
                let id = if id == u32::MAX { style_num.map(|s| s.0).unwrap_or(0) } else { id };
                Some((id, lvl.or_else(|| style_num.and_then(|s| s.1))))
            }
            None => style_num,
        };
        if let Some((id, lvl)) = num {
            if let Some((def_id, starts)) = self.st.numbering.of(id) {
                let lvl = lvl.unwrap_or(0).min(8);
                let def = self.st.numbering.def(def_id).unwrap();
                let lv = def.level(lvl);
                let first_use = self.used_nums.insert(id);
                let start = if first_use { starts.iter().find(|(l, _)| *l == lvl).map(|x| x.1) } else { None };
                // A style that brings its numbering and sets its own indents keeps them.
                let style_ind = extra.num.is_none() && para_id.as_deref().is_some_and(|p| self.st.sheet.chain(p).iter().any(|s| s.para.left_indent.is_some()));
                if !style_ind {
                    ps.left_indent = lv.indent;
                    ps.first_indent = -lv.hanging;
                }
                ps.list = Some(List { numbered: lv.format != NumFormat::Bullet, level: lvl, def: Some(def_id), start });
            }
        }
        direct.apply(&mut ps);
        ps.residue = residue;
        ps.cell = ctx.cell;
        // The paragraph mark's own formatting: the look of an empty paragraph.
        let mark = ppr.and_then(|p| p.child("w:rPr"));
        let cs_rc = Rc::new(cs.clone());
        let mut b = Build::new();
        for st in std::mem::take(&mut self.carry) {
            b.object(st);
        }
        let prefix = std::mem::take(&mut self.carry_raw);
        let collapsible = collapsible_fields(el);
        self.inline(el, &cs_rc, para_id.as_deref(), &mut b, &collapsible);
        if b.text.is_empty() {
            if let Some(m) = mark {
                if let Some(rs) = m.child("w:rStyle").and_then(|r| r.attr("w:val")) {
                    cs = self.st.char_style(rs, para_id.as_deref(), &cs);
                }
                run_props(m, &self.st.theme).0.apply(&mut cs);
            }
        }
        let mut p = Para::new("", Rc::new(cs), ps);
        if !b.text.is_empty() {
            p.text = b.text;
            p.runs = b.runs;
        }
        // Page breaks inside: the text after each one is a paragraph on a new page.
        let mut parts = vec![p];
        for &at in b.breaks.iter().rev() {
            let head = &mut parts[0];
            if at == 0 {
                head.style.page_break_before = true;
                continue;
            }
            if at >= head.text.len() {
                // At the end: the next paragraph begins the page.
                self.carry_break = true;
                continue;
            }
            let mut tail = head.split_off(at);
            tail.style.page_break_before = true;
            tail.style.list = None;
            parts.insert(1, tail);
        }
        // The markup as read. A paragraph split at page breaks: the first part holds it, the
        // others say they go with it (`SRC_CONT`); one after a break at the end of the one
        // before holds its own, written back only after that one (`SRC_AFTER`).
        let after = std::mem::take(&mut self.pending_break);
        if after {
            parts[0].style.page_break_before = true;
        }
        if std::mem::take(&mut self.carry_break) {
            self.pending_break = true;
        }
        let xml = format!("{}{prefix}{}", if after { SRC_AFTER } else { "" }, el.to_xml());
        for (k, p) in parts.iter_mut().enumerate() {
            let mut r = p.style.residue.as_deref().cloned().unwrap_or(crate::preserve::Residue { format: Some(Format::Docx), ..Default::default() });
            r.src = Some(Rc::new((p.ver, if k == 0 { xml.clone() } else { SRC_CONT.to_string() })));
            p.style.residue = Some(Rc::new(r));
        }
        out.extend(parts);
        // The end of a section.
        if ctx.top {
            if let Some(sp) = ppr.and_then(|p| p.child("w:sectPr")) {
                let sec = self.section(sp);
                self.sect += 1;
                if let Some(last) = out.last_mut() {
                    last.style.section_end = Some(Rc::new(sec));
                }
            }
        }
    }
}

/// What a run with a complex field's character does once the borrow of the field ends.
enum FldStep {
    Nothing,
    /// The instruction ended at the separator: a start marker (the field shows its result as
    /// text) unless it became one object.
    Separated,
    Ended,
}

impl<'a> Reader<'a> {
    fn inline(&mut self, el: &Element, style: &Rc<CharStyle>, para: Option<&str>, b: &mut Build, coll: &HashSet<*const Element>) {
        for e in el.elements() {
            self.inline_one(e, style, para, b, coll);
        }
    }

    fn with(style: &Rc<CharStyle>, f: impl FnOnce(&mut CharStyle)) -> Rc<CharStyle> {
        let mut c = (**style).clone();
        f(&mut c);
        Rc::new(c)
    }

    fn object(&self, b: &mut Build, style: &Rc<CharStyle>, f: Foreign) {
        b.object(Self::with(style, |c| c.foreign = Some(Rc::new(f))));
    }

    fn inline_one(&mut self, e: &Element, style: &Rc<CharStyle>, para: Option<&str>, b: &mut Build, coll: &HashSet<*const Element>) {
        match e.name.as_str() {
            "w:pPr" | "w:proofErr" | "w:noProof" => {}
            "w:r" => self.run(e, style, para, b, coll),
            "w:hyperlink" => {
                let target = e.attr("r:id").and_then(|id| self.rels.iter().find(|r| r.id == id)).map(|r| r.target.clone());
                let link = match (target, e.attr("w:anchor")) {
                    (Some(t), Some(a)) => format!("{t}#{a}"),
                    (Some(t), None) => t,
                    (None, Some(a)) => format!("#{a}"),
                    (None, None) => String::new(),
                };
                let st = if link.is_empty() { style.clone() } else { Self::with(style, |c| c.link = Some(Rc::from(link.as_str()))) };
                self.inline(e, &st, para, b, coll);
            }
            "w:fldSimple" => {
                let instr = e.attr("w:instr").unwrap_or_default();
                let mut result = String::new();
                for r in e.children_named("w:r") {
                    for t in r.children_named("w:t") {
                        result.push_str(&t.text());
                    }
                }
                let st = e.child("w:r").map(|r| self.run_style(r, style, para)).unwrap_or_else(|| style.clone());
                let mut f = Field::new(field_kind(instr), instr.trim(), &result);
                f.foreign = Some(Rc::new(self.foreign(ForeignKind::Field, e)));
                b.object(Self::with(&st, |c| c.field = Some(Rc::new(f))));
            }
            "w:bookmarkStart" | "w:bookmarkEnd" => {
                let f = self.paired("bookmark", e.attr("w:id").unwrap_or_default(), e.is("w:bookmarkStart"), ForeignKind::Bookmark, e);
                b.object(Self::with(style, |c| c.foreign = Some(f)));
            }
            "w:commentRangeStart" | "w:commentRangeEnd" => {
                let id = e.attr("w:id").unwrap_or_default().to_string();
                let f = self.paired("comment", &id, e.is("w:commentRangeStart"), ForeignKind::Comment, e);
                let mut f = (*f).clone();
                f.author = self.comments.get(&id).and_then(|c| c.attr("w:author")).map(str::to_string);
                f.note = self.comment_note(&id);
                self.object(b, style, f);
            }
            "w:moveFromRangeStart" | "w:moveFromRangeEnd" | "w:moveToRangeStart" | "w:moveToRangeEnd" => {
                let key = if e.name.contains("From") { "movefrom" } else { "moveto" };
                let f = self.paired(key, e.attr("w:id").unwrap_or_default(), e.name.ends_with("Start"), ForeignKind::TrackedChange, e);
                b.object(Self::with(style, |c| c.foreign = Some(f)));
            }
            // Inserted text: shown, between two markers keeping the change.
            "w:ins" | "w:moveTo" => {
                let (open, prefixes) = open_tag(e);
                let close = format!("</{}>", e.name);
                let pid = next_id();
                let mut s = self.foreign_xml(ForeignKind::TrackedChange, open, &prefixes);
                s.pair = Some((pid, Edge::Start));
                s.author = e.attr("w:author").map(str::to_string);
                s.note = Some(Rc::new(Annotation { kind: AnnotationKind::Insertion, author: s.author.clone(), date: e.attr("w:date").map(str::to_string), text: vec![] }));
                let mut en = Foreign::new(Format::Docx, ForeignKind::TrackedChange, close);
                en.pair = Some((pid, Edge::End));
                en.author = s.author.clone();
                en.note = s.note.clone();
                self.object(b, style, s);
                self.inline(e, style, para, b, coll);
                self.object(b, style, en);
            }
            // Deleted text: not shown, kept whole.
            "w:del" | "w:moveFrom" => {
                let mut f = self.foreign(ForeignKind::TrackedChange, e);
                f.note = Some(Rc::new(Annotation { kind: AnnotationKind::Deletion, author: e.attr("w:author").map(str::to_string), date: e.attr("w:date").map(str::to_string), text: vec![e.text()] }));
                self.object(b, style, f);
            }
            "w:sdt" => {
                let (open, prefixes) = sdt_open(e);
                let pid = next_id();
                let mut s = self.foreign_xml(ForeignKind::Control, open, &prefixes);
                s.pair = Some((pid, Edge::Start));
                let mut en = Foreign::new(Format::Docx, ForeignKind::Control, "</w:sdtContent></w:sdt>");
                en.pair = Some((pid, Edge::End));
                self.object(b, style, s);
                if let Some(c) = e.child("w:sdtContent") {
                    self.inline(c, style, para, b, coll);
                }
                self.object(b, style, en);
            }
            "w:smartTag" | "w:customXml" | "w:dir" | "w:bdo" => self.inline(e, style, para, b, coll),
            "m:oMath" | "m:oMathPara" => {
                let mut f = self.foreign(ForeignKind::Equation, e);
                let t: String = math_text(e);
                if !t.trim().is_empty() {
                    f.shown = Some(t);
                }
                self.object(b, style, f);
            }
            "mc:AlternateContent" => self.alternate(e, style, para, b, coll),
            _ => {
                let mut f = self.foreign(ForeignKind::Other(e.name.clone()), e);
                let t = e.text();
                if !t.trim().is_empty() {
                    f.shown = Some(t);
                }
                self.object(b, style, f);
            }
        }
    }

    /// A comment of the comments part, by its id.
    fn comment_note(&self, id: &str) -> Option<Rc<Annotation>> {
        let c = self.comments.get(id)?;
        Some(Rc::new(Annotation {
            kind: AnnotationKind::Comment,
            author: c.attr("w:author").map(str::to_string),
            date: c.attr("w:date").map(str::to_string),
            text: crate::preserve::paragraph_texts(c, &["w:p"]),
        }))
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

    /// A run's character values: the paragraph's, its character style, its own properties.
    fn run_style(&self, r: &Element, base: &Rc<CharStyle>, para: Option<&str>) -> Rc<CharStyle> {
        let Some(rpr) = r.child("w:rPr") else { return base.clone() };
        let mut cs = match rpr.child("w:rStyle").and_then(|s| s.attr("w:val")) {
            Some(id) => self.st.char_style(id, para, base),
            None => (**base).clone(),
        };
        let (props, residue) = run_props(rpr, &self.st.theme);
        props.apply(&mut cs);
        cs.residue = residue;
        Rc::new(cs)
    }

    fn run(&mut self, el: &Element, base: &Rc<CharStyle>, para: Option<&str>, b: &mut Build, coll: &HashSet<*const Element>) {
        // A complex field's instruction (or a field shown as one object) takes whole runs.
        let collecting = self.fields.last().is_some_and(|f| !f.separated || f.collapse);
        if collecting {
            let mut step = FldStep::Nothing;
            {
                let f = self.fields.last_mut().unwrap();
                f.xml.push_str(&el.to_xml());
                el.prefixes(&mut f.prefixes);
                for c in el.elements() {
                    match c.name.as_str() {
                        "w:fldChar" => match c.attr("w:fldCharType") {
                            Some("begin") => f.depth += 1,
                            Some("separate") if f.depth == 0 && !f.separated => step = FldStep::Separated,
                            Some("end") if f.depth > 0 => f.depth -= 1,
                            Some("end") => step = FldStep::Ended,
                            _ => {}
                        },
                        "w:instrText" if f.depth == 0 && !f.separated => f.instr.push_str(&c.text()),
                        "w:t" if f.collapse => f.result.push_str(&c.text()),
                        _ => {}
                    }
                }
            }
            match step {
                FldStep::Separated => self.separate(b),
                FldStep::Ended => self.end_field(b, None),
                FldStep::Nothing => {}
            }
            return;
        }
        let mut style = self.run_style(el, base, para);
        if let Some(l) = self.fields.iter().rev().find_map(|f| f.link.clone()) {
            if style.link.is_none() {
                style = Self::with(&style, |c| c.link = Some(l));
            }
        }
        for c in el.elements() {
            match c.name.as_str() {
                "w:rPr" => {}
                "w:t" => b.push(&c.text().replace(['\n', '\r'], " "), &style),
                "w:tab" | "w:ptab" => b.push("\t", &style),
                "w:br" => match c.attr("w:type") {
                    Some("page") => b.breaks.push(b.text.len()),
                    _ => {
                        let mut s = [0u8; 4];
                        b.push(LINE_BREAK.encode_utf8(&mut s), &style);
                    }
                },
                "w:cr" => {
                    let mut s = [0u8; 4];
                    b.push(LINE_BREAK.encode_utf8(&mut s), &style);
                }
                "w:noBreakHyphen" => b.push("\u{2011}", &style),
                "w:softHyphen" => b.push("\u{AD}", &style),
                "w:sym" => {
                    let ch = c.attr("w:char").and_then(|v| u32::from_str_radix(v, 16).ok()).and_then(char::from_u32);
                    if let Some(ch) = ch {
                        let st = match c.attr("w:font") {
                            Some(f) => Self::with(&style, |s| s.family = f.to_string()),
                            None => style.clone(),
                        };
                        b.push(ch.encode_utf8(&mut [0u8; 4]), &st);
                    }
                }
                "w:fldChar" => match c.attr("w:fldCharType") {
                    Some("begin") => {
                        let mut prefixes = Vec::new();
                        el.prefixes(&mut prefixes);
                        self.fields.push(Fld {
                            xml: el.to_xml(),
                            prefixes,
                            instr: String::new(),
                            depth: 0,
                            separated: false,
                            can_collapse: coll.contains(&(el as *const Element)),
                            collapse: false,
                            result: String::new(),
                            style: style.clone(),
                            pid: next_id(),
                            link: None,
                        });
                        return;
                    }
                    Some("end") if !self.fields.is_empty() => {
                        self.end_field(b, Some(el));
                        return;
                    }
                    _ => {}
                },
                "w:instrText" | "w:delText" | "w:delInstrText" => {}
                "w:drawing" => self.drawing(c, &style, None, b),
                "w:pict" | "w:object" => self.vml(c, &style, None, b),
                "mc:AlternateContent" => self.alternate(c, &style, para, b, coll),
                "w:footnoteReference" | "w:endnoteReference" => self.note(c, &style, b),
                "w:footnoteRef" | "w:endnoteRef" | "w:separator" | "w:continuationSeparator" | "w:lastRenderedPageBreak" | "w:annotationRef" => {}
                "w:commentReference" => {
                    let id = c.attr("w:id").unwrap_or_default().to_string();
                    let mut f = self.foreign(ForeignKind::Comment, el);
                    if let Some(com) = self.comments.get(&id).cloned() {
                        f.author = com.attr("w:author").map(str::to_string);
                        f.note = self.comment_note(&id);
                        let part = self.comments_part.clone();
                        f.story = Some(self.story_in(&com, &part));
                    }
                    self.object(b, &style, f);
                    // The whole run is the reference.
                    return;
                }
                "w:pgNum" => {
                    let mut f = Field::new(FieldKind::Page, "PAGE", "");
                    f.foreign = Some(Rc::new(self.foreign(ForeignKind::Field, c)));
                    b.object(Self::with(&style, |s| s.field = Some(Rc::new(f))));
                }
                "w:ruby" => {
                    if let Some(rb) = c.child("w:rubyBase") {
                        self.inline(rb, &style, para, b, coll);
                    }
                }
                _ => {
                    let f = self.foreign(ForeignKind::Other(c.name.clone()), c);
                    self.object(b, &style, f);
                }
            }
        }
    }

    /// The separator of the innermost field: it becomes one object (a page number in the
    /// same paragraph) or a start marker before its result.
    fn separate(&mut self, b: &mut Build) {
        let f = self.fields.last_mut().unwrap();
        f.separated = true;
        let kind = field_kind(&f.instr);
        if f.can_collapse && kind != FieldKind::Other {
            f.collapse = true;
            return;
        }
        let instr = f.instr.trim().to_string();
        if let Some(rest) = instr.strip_prefix("HYPERLINK") {
            let mut url = String::new();
            let mut anchor = None;
            let mut words = rest.split_whitespace().peekable();
            let mut quoted = |s: &str| s.trim_matches('"').to_string();
            while let Some(w) = words.next() {
                if w == "\\l" {
                    anchor = words.next().map(&mut quoted);
                } else if !w.starts_with('\\') && url.is_empty() {
                    url = quoted(w);
                }
            }
            let link = match anchor {
                Some(a) => format!("{url}#{a}"),
                None => url,
            };
            if !link.is_empty() {
                f.link = Some(Rc::from(link.as_str()));
            }
        }
        let (xml, prefixes, style, pid) = (std::mem::take(&mut f.xml), f.prefixes.clone(), f.style.clone(), f.pid);
        let mut s = self.foreign_xml(ForeignKind::Field, xml, &prefixes);
        s.pair = Some((pid, Edge::Start));
        self.object(b, &style, s);
    }

    /// The end of the innermost field. `end_run`: the run with the end character, when the
    /// field's result was read as text (it closes the pair).
    fn end_field(&mut self, b: &mut Build, end_run: Option<&Element>) {
        let Some(f) = self.fields.pop() else { return };
        if let Some(run) = end_run {
            let mut prefixes = Vec::new();
            run.prefixes(&mut prefixes);
            let mut en = self.foreign_xml(ForeignKind::Field, run.to_xml(), &prefixes);
            en.pair = Some((f.pid, Edge::End));
            self.object(b, &f.style, en);
            return;
        }
        let kind = field_kind(&f.instr);
        if f.collapse || (f.can_collapse && kind != FieldKind::Other) {
            let mut fld = Field::new(kind, f.instr.trim(), &f.result);
            fld.foreign = Some(Rc::new(self.foreign_xml(ForeignKind::Field, f.xml, &f.prefixes)));
            b.object(Self::with(&f.style, |c| c.field = Some(Rc::new(fld))));
            return;
        }
        // A field with no result: kept whole.
        let mut fld = Field::new(FieldKind::Other, f.instr.trim(), "");
        fld.foreign = Some(Rc::new(self.foreign_xml(ForeignKind::Field, f.xml, &f.prefixes)));
        b.object(Self::with(&f.style, |c| c.field = Some(Rc::new(fld))));
    }

    fn note(&mut self, e: &Element, style: &Rc<CharStyle>, b: &mut Build) {
        let endnote = e.is("w:endnoteReference");
        let key = (endnote, e.attr("w:id").unwrap_or_default().to_string());
        let story = match self.note_src.get(&key).cloned() {
            Some((el, part)) => self.story_in(&el, &part),
            None => Rc::new(Story::default()),
        };
        let id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let text = story.plain_text().trim_start().to_string();
        self.notes.push(Note { id, text, story: Some(story), endnote, orig: Some(Rc::from(key.1.as_str())) });
        b.object(Self::with(style, |c| c.note = Some(id)));
    }

    /// The bytes of an image by its relationship from the part being read.
    fn rel_data(&self, id: &str) -> Option<Vec<u8>> {
        let r = self.rels.iter().find(|r| r.id == id && !r.external)?;
        self.pkg.data(&resolve(&self.part, &r.target)).map(<[u8]>::to_vec)
    }

    /// A DrawingML object (`w:drawing`): a picture (in the line or anchored), a text box, a
    /// shape, a chart. `raw`: the markup to keep instead of the drawing's (its
    /// `mc:AlternateContent`).
    fn drawing(&mut self, d: &Element, style: &Rc<CharStyle>, raw: Option<(String, Vec<String>)>, b: &mut Build) {
        let (raw, prefixes) = raw.unwrap_or_else(|| {
            let mut p = Vec::new();
            d.prefixes(&mut p);
            (d.to_xml(), p)
        });
        let inline = d.child("wp:inline");
        let anchor_el = d.child("wp:anchor");
        let Some(frame) = inline.or(anchor_el) else {
            self.object(b, style, self.foreign_xml(ForeignKind::Shape, raw, &prefixes));
            return;
        };
        let emu = |e: Option<&Element>, a: &str| e.and_then(|e| e.attr(a)).and_then(|v| v.parse::<f32>().ok()).map(|v| v / EMU);
        let ext = frame.child("wp:extent");
        let (w, h) = (emu(ext, "cx").unwrap_or(0.0), emu(ext, "cy").unwrap_or(0.0));
        let gd = frame.child("a:graphic").and_then(|g| g.child("a:graphicData"));
        if let Some(pic) = gd.and_then(|g| g.child("pic:pic")) {
            let data = pic.find("a:blip").and_then(|bl| bl.attr("r:embed")).and_then(|id| self.rel_data(id));
            if let Some(mut img) = data.and_then(Image::from_bytes) {
                if w > 0.0 && h > 0.0 {
                    img.w = w;
                    img.h = h;
                }
                if let Some(a) = anchor_el {
                    img.anchor = Some(Rc::new(self.anchor(a, img.w, img.h)));
                }
                img.frame = Some(Rc::new((raw, img.w, img.h, img.anchor.clone())));
                b.object(Self::with(style, |c| {
                    c.image = Some(img);
                    c.note = None;
                }));
                return;
            }
        }
        let uri = gd.and_then(|g| g.attr("uri")).unwrap_or_default();
        let txbx = gd.and_then(|g| g.find("w:txbxContent"));
        let kind = if txbx.is_some() {
            ForeignKind::TextBox
        } else if uri.contains("chart") {
            ForeignKind::Chart
        } else if uri.contains("picture") {
            ForeignKind::Other("w:drawing".into())
        } else {
            ForeignKind::Shape
        };
        let mut f = self.foreign_xml(kind, raw, &prefixes);
        if inline.is_some() && w > 0.0 && h > 0.0 {
            f.inline_size = Some((w, h));
        }
        let wsp = gd.and_then(|g| g.child("wps:wsp"));
        if let Some(t) = txbx {
            f.story = Some(self.story(t));
            f.look = wsp.map(|sp| Rc::new(dml_look(sp, &self.st.theme)));
            if w > 0.0 && h > 0.0 {
                f.frame = Some((w, h, anchor_el.map(|a| Rc::new(self.anchor(a, w, h)))));
            }
        } else if let Some(sp) = wsp.filter(|sp| dml_geom(sp).is_some() && w > 0.0 && h > 0.0) {
            // A rectangle or an ellipse without text: drawn alike in ODT.
            f.look = Some(Rc::new(dml_look(sp, &self.st.theme)));
            f.frame = Some((w, h, anchor_el.map(|a| Rc::new(self.anchor(a, w, h)))));
        }
        self.object(b, style, f);
    }

    /// Where an anchored drawing goes (`wp:anchor`), on the page of the section being read.
    fn anchor(&self, a: &Element, w: f32, h: f32) -> Anchor {
        let page = self.page();
        let text_w = page.width - page.margin_left - page.margin_right;
        let text_h = page.height - page.margin_top - page.margin_bottom;
        let emu = |v: Option<&str>| v.and_then(|v| v.trim().parse::<f32>().ok()).map(|v| v / EMU);
        let ph = a.child("wp:positionH");
        let pv = a.child("wp:positionV");
        let rel_h = ph.and_then(|p| p.attr("relativeFrom")).unwrap_or("column");
        let rel_v = pv.and_then(|p| p.attr("relativeFrom")).unwrap_or("paragraph");
        let (from_x, base_x, ref_w) = match rel_h {
            "page" => (AnchorX::Page, 0.0, page.width),
            "leftMargin" | "insideMargin" => (AnchorX::Page, 0.0, page.margin_left),
            "rightMargin" | "outsideMargin" => (AnchorX::Page, page.width - page.margin_right, page.margin_right),
            "margin" => (AnchorX::Margin, 0.0, text_w),
            _ => (AnchorX::Column, 0.0, text_w),
        };
        let (from_y, base_y, ref_h) = match rel_v {
            "page" => (AnchorY::Page, 0.0, page.height),
            "topMargin" => (AnchorY::Page, 0.0, page.margin_top),
            "bottomMargin" => (AnchorY::Page, page.height - page.margin_bottom, page.margin_bottom),
            "margin" => (AnchorY::Margin, 0.0, text_h),
            _ => (AnchorY::Paragraph, 0.0, 0.0),
        };
        let x = match ph.and_then(|p| p.child("wp:align")).map(|e| e.text()) {
            Some(al) => match al.trim() {
                "center" => (ref_w - w) / 2.0,
                "right" | "outside" => ref_w - w,
                _ => 0.0,
            },
            None => emu(ph.and_then(|p| p.child("wp:posOffset")).map(|e| e.text()).as_deref()).unwrap_or(0.0),
        } + base_x;
        let y = match pv.and_then(|p| p.child("wp:align")).map(|e| e.text()) {
            Some(al) => match al.trim() {
                "center" => (ref_h - h) / 2.0,
                "bottom" | "outside" => ref_h - h,
                _ => 0.0,
            },
            None => emu(pv.and_then(|p| p.child("wp:posOffset")).map(|e| e.text()).as_deref()).unwrap_or(0.0),
        } + base_y;
        let wrap = if a.child("wp:wrapTopAndBottom").is_some() {
            Wrap::TopBottom
        } else if a.child("wp:wrapNone").is_some() {
            if a.attr("behindDoc").is_some_and(|v| v == "1" || v == "true") {
                Wrap::Behind
            } else {
                Wrap::Front
            }
        } else {
            Wrap::Square
        };
        let d = |n: &str| emu(a.attr(n)).unwrap_or(0.0);
        Anchor { from_x, from_y, x, y, wrap, dist: [d("distT"), d("distR"), d("distB"), d("distL")], residue: None }
    }

    /// A VML object (`w:pict`, `w:object`): a picture, a text box or a shape.
    fn vml(&mut self, e: &Element, style: &Rc<CharStyle>, raw: Option<(String, Vec<String>)>, b: &mut Build) {
        let (raw, prefixes) = raw.unwrap_or_else(|| {
            let mut p = Vec::new();
            e.prefixes(&mut p);
            (e.to_xml(), p)
        });
        let shape = e.elements().find(|c| c.name.starts_with("v:") && c.attr("style").is_some());
        let css = shape.and_then(|s| s.attr("style")).unwrap_or_default();
        let size = css_len(css, "width").zip(css_len(css, "height"));
        let floating = css.contains("position:absolute");
        if e.is("w:pict") {
            if let Some(id) = e.find("v:imagedata").and_then(|i| i.attr("r:id")) {
                if let Some(mut img) = self.rel_data(id).and_then(Image::from_bytes) {
                    if let Some((w, h)) = size {
                        img.w = w;
                        img.h = h;
                    }
                    img.frame = Some(Rc::new((raw, img.w, img.h, None)));
                    b.object(Self::with(style, |c| c.image = Some(img)));
                    return;
                }
            }
        }
        let txbx = e.find("w:txbxContent");
        let kind = if txbx.is_some() {
            ForeignKind::TextBox
        } else if e.is("w:object") {
            ForeignKind::Chart
        } else {
            ForeignKind::Shape
        };
        let mut f = self.foreign_xml(kind, raw, &prefixes);
        if !floating {
            f.inline_size = size;
        }
        if let Some(t) = txbx {
            f.story = Some(self.story(t));
            f.look = shape.map(|sh| Rc::new(vml_look(sh)));
            if let Some((w, h)) = size {
                f.frame = Some((w, h, shape.and_then(vml_anchor).map(Rc::new)));
            }
        } else if let (Some(sh), Some((w, h))) = (shape.filter(|s| matches!(s.name.as_str(), "v:rect" | "v:oval" | "v:roundrect")), size) {
            // A rectangle or an ellipse without text.
            f.look = Some(Rc::new(vml_look(sh)));
            f.frame = Some((w, h, vml_anchor(sh).map(Rc::new)));
        }
        self.object(b, style, f);
    }

    /// `mc:AlternateContent`: drawn from its choice (or its fallback), kept whole.
    fn alternate(&mut self, ac: &Element, style: &Rc<CharStyle>, para: Option<&str>, b: &mut Build, coll: &HashSet<*const Element>) {
        let mut prefixes = Vec::new();
        ac.prefixes(&mut prefixes);
        let raw = (ac.to_xml(), prefixes);
        let t0 = b.text.len();
        for branch in [ac.child("mc:Choice"), ac.child("mc:Fallback")].into_iter().flatten() {
            if let Some(d) = branch.child("w:drawing") {
                self.drawing(d, style, Some(raw.clone()), b);
            } else if let Some(p) = branch.child("w:pict").or_else(|| branch.child("w:object")) {
                self.vml(p, style, Some(raw.clone()), b);
            } else if branch.child("w:r").is_some() {
                // Runs: their text shown, the block kept as one marker before it.
                let f = self.foreign_xml(ForeignKind::Other("mc:AlternateContent".into()), raw.0.clone(), &raw.1);
                let mut tmp = Build::new();
                self.inline(branch, style, para, &mut tmp, coll);
                let mut f = f;
                f.shown = Some(tmp.text.replace(NOTE_CHAR, ""));
                self.object(b, style, f);
            }
            if b.text.len() > t0 {
                return;
            }
        }
        let f = self.foreign_xml(ForeignKind::Other("mc:AlternateContent".into()), raw.0, &raw.1);
        self.object(b, style, f);
    }
}

/// The four sides and the inner lines of a table's borders (`w:tblBorders`).
#[derive(Clone, Copy, Default)]
struct TableBorders {
    top: Option<Border>,
    left: Option<Border>,
    bottom: Option<Border>,
    right: Option<Border>,
    inside_h: Option<Border>,
    inside_v: Option<Border>,
}

/// The rows of a table, through content controls and custom XML around them.
fn collect_rows<'e>(el: &'e Element, out: &mut Vec<&'e Element>) {
    for c in el.elements() {
        match c.name.as_str() {
            "w:tr" => out.push(c),
            "w:sdt" | "w:sdtContent" | "w:customXml" => collect_rows(c, out),
            _ => {}
        }
    }
}

fn collect_cells<'e>(el: &'e Element, out: &mut Vec<&'e Element>) {
    for c in el.elements() {
        match c.name.as_str() {
            "w:tc" => out.push(c),
            "w:sdt" | "w:sdtContent" | "w:customXml" => collect_cells(c, out),
            _ => {}
        }
    }
}

impl<'a> Reader<'a> {
    fn table(&mut self, el: &Element, ctx: &Ctx, out: &mut Vec<Para>) {
        // A table in a cell: the Editor has no nested tables; kept as it is, its text shown.
        if ctx.cell.is_some() {
            self.foreign_block(el, ForeignKind::Other("w:tbl".into()), ctx, out);
            let mut rows = Vec::new();
            collect_rows(el, &mut rows);
            let mut cells = Vec::new();
            for r in rows {
                let mut cs = Vec::new();
                collect_cells(r, &mut cs);
                cells.extend(cs.iter().map(|c| c.text()));
            }
            if let Some(f) = out.last_mut().and_then(|p| p.style.foreign.as_mut()) {
                Rc::make_mut(f).shown = Some(cells.join(" | "));
            }
            return;
        }
        let id = self.next_table;
        self.next_table += 1;
        // Markers before the table: in its markup as read and in its first paragraph's.
        let src: Rc<str> = Rc::from(format!("{}{}", self.carry_raw, el.to_xml()).as_str());
        let tblpr = el.child("w:tblPr");
        let style_id = tblpr.and_then(|p| p.child("w:tblStyle")).and_then(|s| s.attr("w:val")).filter(|s| self.st.tables.contains_key(*s)).or(self.st.default_table.as_deref()).map(str::to_string);
        let tstyle = style_id.as_deref().and_then(|s| self.st.tables.get(s)).cloned();
        let eff = merge_el(tstyle.as_ref().and_then(|t| t.tbl_pr.as_ref()), tblpr);
        let look = tblpr.and_then(|p| p.child("w:tblLook")).map(Look::read).unwrap_or_default();
        let mut props = TableProps { borders: false, style: style_id.clone(), src: Some(src), ..TableProps::default() };
        if let Some(p) = tblpr {
            if let Some(w) = p.child("w:tblW").filter(|w| matches!(w.attr("w:type"), Some("dxa") | None)) {
                props.width = w.attr("w:w").and_then(twips).filter(|v| *v > 0.0);
            }
            props.align = match p.child("w:jc").and_then(|j| j.attr("w:val")) {
                Some("center") => Align::Center,
                Some("right" | "end") => Align::Right,
                _ => Align::Left,
            };
            props.indent = p.child("w:tblInd").and_then(|i| i.attr("w:w")).and_then(twips).unwrap_or(0.0);
            props.props_residue = super::props::residue(p, &["w:tblStyle", "w:tblW", "w:jc", "w:tblInd"]);
        }
        // The table element's other children (w:tblPrEx…), raw.
        props.residue = super::props::residue(el, &["w:tblPr", "w:tblGrid", "w:tr", "w:sdt", "w:customXml", "w:bookmarkStart", "w:bookmarkEnd"]);
        let grid: Vec<f32> = el.child("w:tblGrid").map(|g| g.children_named("w:gridCol").filter_map(|c| c.attr("w:w").and_then(twips)).collect()).unwrap_or_default();
        let total: f32 = grid.iter().sum();
        if total > 0.0 {
            props.widths = grid.iter().map(|w| w / total).collect();
            if props.width.is_none() && tblpr.and_then(|p| p.child("w:tblW")).is_none_or(|w| w.attr("w:type") == Some("auto")) {
                props.width = Some(total);
            }
        }
        let theme = &self.st.theme;
        let tb = eff.as_ref().and_then(|p| p.child("w:tblBorders")).map(|e| {
            let side = |a: &str, b2: &str| e.child(a).or_else(|| e.child(b2)).and_then(|x| border(x, theme));
            TableBorders { top: side("w:top", "w:top"), left: side("w:left", "w:start"), bottom: side("w:bottom", "w:bottom"), right: side("w:right", "w:end"), inside_h: side("w:insideH", "w:insideH"), inside_v: side("w:insideV", "w:insideV") }
        });
        let tb = tb.unwrap_or_default();
        // Cell margins: the table's (Word's default: 5.4 pt left and right).
        let mut margins = [0.0, 5.4, 0.0, 5.4];
        if let Some(m) = eff.as_ref().and_then(|p| p.child("w:tblCellMar")) {
            read_margins(m, &mut margins);
        }
        if self.old_indent {
            props.indent_margin = margins[1];
            props.indent -= margins[1];
        }
        let mut rows = Vec::new();
        collect_rows(el, &mut rows);
        let nrows = rows.len();
        let ncols = grid.len().max(1);
        for (r, row) in rows.iter().enumerate() {
            let r16 = r as u16;
            let trpr = row.child("w:trPr");
            let mut rp = RowProps::default();
            let mut before = 0u16;
            if let Some(t) = trpr {
                if let Some(hh) = t.child("w:trHeight") {
                    rp.height = hh.attr("w:val").and_then(twips).filter(|v| *v > 0.0);
                    rp.exact = hh.attr("w:hRule") == Some("exact");
                }
                rp.header = t.child("w:tblHeader").is_some_and(on);
                rp.cant_split = t.child("w:cantSplit").is_some_and(on);
                before = t.child("w:gridBefore").and_then(|g| g.attr("w:val")).and_then(|v| v.parse().ok()).unwrap_or(0);
                rp.residue = super::props::residue(t, &["w:trHeight", "w:tblHeader", "w:cantSplit"]);
            }
            if rp != RowProps::default() {
                if props.rows.len() <= r {
                    props.rows.resize(r + 1, RowProps::default());
                }
                props.rows[r] = rp;
            }
            let mut cells = Vec::new();
            collect_cells(row, &mut cells);
            let mut c: u16 = before;
            for cell in cells {
                let tcpr = cell.child("w:tcPr");
                let span = tcpr.and_then(|p| p.child("w:gridSpan")).and_then(|g| g.attr("w:val")).and_then(|v| v.parse::<u16>().ok()).unwrap_or(1).max(1);
                let vmerge = match tcpr.and_then(|p| p.child("w:vMerge")) {
                    Some(v) if v.attr("w:val") == Some("restart") => VMerge::Start,
                    Some(_) => VMerge::Continue,
                    None => VMerge::None,
                };
                let (cchars, cpara, style_tc) = match &tstyle {
                    Some(t) => t.cell(look, r, c as usize, nrows, ncols),
                    None => Default::default(),
                };
                let tc = merge_el(style_tc.as_ref(), tcpr);
                let mut cp = CellProps::default();
                if let Some(tc) = &tc {
                    if let Some(s) = tc.child("w:shd").and_then(|s| shading(s, theme)) {
                        cp.shading = s;
                    }
                    cp.valign = match tc.child("w:vAlign").and_then(|v| v.attr("w:val")) {
                        Some("center") => VAlign::Middle,
                        Some("bottom") => VAlign::Bottom,
                        _ => VAlign::Top,
                    };
                }
                // Borders: the cell's own, else the table's outer or inner line on that side.
                let own = tc.as_ref().and_then(|t| t.child("w:tcBorders"));
                let side = |a: &str, b2: &str| own.and_then(|e| e.child(a).or_else(|| e.child(b2))).and_then(|x| border(x, theme));
                let last_col = (c + span) as usize >= ncols;
                cp.borders = [
                    side("w:top", "w:top").or(if r == 0 { tb.top } else { tb.inside_h }),
                    side("w:right", "w:end").or(if last_col { tb.right } else { tb.inside_v }),
                    side("w:bottom", "w:bottom").or(if r + 1 == nrows { tb.bottom } else { tb.inside_h }),
                    side("w:left", "w:start").or(if c == 0 { tb.left } else { tb.inside_v }),
                ];
                let mut m = margins;
                if let Some(mar) = tc.as_ref().and_then(|t| t.child("w:tcMar")) {
                    read_margins(mar, &mut m);
                }
                cp.margins = Some(m);
                if let Some(t) = tcpr {
                    cp.residue = super::props::residue(t, &["w:tcW", "w:gridSpan", "w:vMerge", "w:tcBorders", "w:shd", "w:vAlign", "w:tcMar"]);
                }
                let here = Cell { table: id, row: r16, col: c, span, vmerge };
                let n0 = out.len();
                if vmerge == VMerge::Continue {
                    let (cs, mut ps) = self.st.para_style(None, None);
                    ps.cell = Some(here);
                    out.push(Para::new("", Rc::new(cs), ps));
                } else {
                    let table = (!cchars.is_empty() || !cpara.is_empty()).then(|| Rc::new((cchars, cpara)));
                    self.blocks(cell, &Ctx { cell: Some(here), table: table.clone(), top: false }, out);
                    if out.len() == n0 {
                        let (cs, mut ps) = self.st.para_style(None, table.as_deref());
                        ps.cell = Some(here);
                        out.push(Para::new("", Rc::new(cs), ps));
                    }
                }
                if !cp.is_default() {
                    props.cells.insert((r16, c), cp);
                }
                c += span;
            }
        }
        if nrows == 0 {
            // A table with no rows: nothing to show; kept as it is.
            self.foreign_block(el, ForeignKind::Other("w:tbl".into()), ctx, out);
            return;
        }
        self.tables.insert(id, props);
    }
}

/// `w:tblCellMar` or `w:tcMar` into top, right, bottom, left.
fn read_margins(m: &Element, out: &mut [f32; 4]) {
    for (i, (a, b)) in [("w:top", "w:top"), ("w:right", "w:end"), ("w:bottom", "w:bottom"), ("w:left", "w:start")].iter().enumerate() {
        if let Some(v) = m.child(a).or_else(|| m.child(b)).filter(|e| matches!(e.attr("w:type"), Some("dxa") | None)).and_then(|e| e.attr("w:w")).and_then(twips) {
            out[i] = v;
        }
    }
}

fn rels_of(pkg: &Package, part: &str) -> Vec<Rel> {
    pkg.text(&rels_name(part)).and_then(|x| read_rels(x).ok()).unwrap_or_default()
}

/// Every `w:sectPr` of the body in order: the paragraphs' and the body's own, last.
fn collect_sects<'e>(el: &'e Element, out: &mut Vec<&'e Element>) {
    for c in el.elements() {
        match c.name.as_str() {
            "w:p" => {
                if let Some(sp) = c.child("w:pPr").and_then(|p| p.child("w:sectPr")) {
                    out.push(sp);
                }
            }
            "w:sdt" | "w:sdtContent" | "w:customXml" => collect_sects(c, out),
            "w:sectPr" => out.push(c),
            _ => {}
        }
    }
}

/// The page of a `w:sectPr`: size and margins (Word's top and bottom margins are where the
/// body begins and ends; the gutter is added to the left one).
fn page_of(sp: &Element) -> PageSetup {
    let mut p = PageSetup { width: 612.0, height: 792.0, margin_left: 90.0, margin_right: 90.0, margin_top: 72.0, margin_bottom: 72.0 };
    if let Some(s) = sp.child("w:pgSz") {
        if let Some(w) = s.attr("w:w").and_then(twips) {
            p.width = w;
        }
        if let Some(h) = s.attr("w:h").and_then(twips) {
            p.height = h;
        }
    }
    if let Some(m) = sp.child("w:pgMar") {
        let t = |a: &str| m.attr(a).and_then(twips);
        if let Some(v) = t("w:top") {
            p.margin_top = v.abs();
        }
        if let Some(v) = t("w:bottom") {
            p.margin_bottom = v.abs();
        }
        if let Some(v) = t("w:left").or_else(|| t("w:start")) {
            p.margin_left = v;
        }
        if let Some(v) = t("w:right").or_else(|| t("w:end")) {
            p.margin_right = v;
        }
        p.margin_left += t("w:gutter").unwrap_or(0.0);
    }
    p
}

/// The opening tag of an element, with its attributes, and the prefixes it uses.
fn open_tag(e: &Element) -> (String, Vec<String>) {
    let mut s = format!("<{}", e.name);
    let mut prefixes = vec![e.name.split(':').next().unwrap_or_default().to_string()];
    for (k, v) in &e.attrs {
        s.push_str(&format!(" {k}=\""));
        crate::office::xml::escape_attr(v, &mut s);
        s.push('"');
        if let Some((p, _)) = k.split_once(':') {
            prefixes.push(p.to_string());
        }
    }
    s.push('>');
    (s, prefixes)
}

/// The start of a content control up to its content: `<w:sdt>`, its properties, and
/// `<w:sdtContent>`.
fn sdt_open(e: &Element) -> (String, Vec<String>) {
    let (mut s, mut prefixes) = open_tag(e);
    for c in e.elements().filter(|c| !c.is("w:sdtContent")) {
        s.push_str(&c.to_xml());
        c.prefixes(&mut prefixes);
    }
    s.push_str("<w:sdtContent>");
    (s, prefixes)
}

/// The field an instruction computes (`PAGE \* MERGEFORMAT` → page number).
fn field_kind(instr: &str) -> FieldKind {
    match instr.split_whitespace().next().map(str::to_ascii_uppercase).as_deref() {
        Some("PAGE") => FieldKind::Page,
        Some("NUMPAGES") => FieldKind::NumPages,
        Some("DATE") => FieldKind::Date,
        Some("TITLE") => FieldKind::Title,
        _ => FieldKind::Other,
    }
}

/// The begin runs of the complex fields that end in the same paragraph with no field inside
/// them.
fn collapsible_fields(p: &Element) -> HashSet<*const Element> {
    let mut out = HashSet::new();
    let mut stack: Vec<(*const Element, bool)> = Vec::new();
    for r in p.children_named("w:r") {
        for c in r.children_named("w:fldChar") {
            match c.attr("w:fldCharType") {
                Some("begin") => {
                    if let Some(top) = stack.last_mut() {
                        top.1 = true;
                    }
                    stack.push((r as *const Element, false));
                }
                Some("end") => {
                    if let Some((ptr, nested)) = stack.pop() {
                        if !nested {
                            out.insert(ptr);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The text of an Office Math object.
fn math_text(e: &Element) -> String {
    let mut s = String::new();
    fn walk(e: &Element, s: &mut String) {
        for n in &e.children {
            if let Node::Element(c) = n {
                if c.is("m:t") {
                    s.push_str(&c.text());
                } else {
                    walk(c, s);
                }
            }
        }
    }
    walk(e, &mut s);
    s
}

/// A length in a VML style ("width:120pt;height:3.5in").
/// A DrawingML colour (`a:srgbClr`, `a:schemeClr`, `a:sysClr`) inside `el`.
fn dml_color(el: &Element, theme: &super::styles::Theme) -> Option<[u8; 4]> {
    let hex = |v: &str| u32::from_str_radix(v, 16).ok().map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255]);
    if let Some(c) = el.child("a:srgbClr") {
        return c.attr("val").and_then(hex);
    }
    if let Some(c) = el.child("a:sysClr") {
        return c.attr("lastClr").and_then(hex);
    }
    let v = el.child("a:schemeClr")?.attr("val")?;
    let name = match v {
        "tx1" => "dk1",
        "tx2" => "dk2",
        "bg1" => "lt1",
        "bg2" => "lt2",
        other => other,
    };
    theme.color(name)
}

/// A DrawingML text box's line, fill and margins (`wps:wsp`).
fn dml_look(sp: &Element, theme: &super::styles::Theme) -> crate::preserve::BoxLook {
    use crate::rich::{Border, BorderStyle};
    let emu = |e: &Element, a: &str, d: f32| e.attr(a).and_then(|v| v.parse::<f32>().ok()).map_or(d, |v| v / EMU);
    let pr = sp.child("wps:spPr");
    let style = sp.child("wps:style");
    let style_ref = |n: &str| style.and_then(|s| s.child(n)).filter(|r| r.attr("idx").is_some_and(|i| i != "0"));
    let line = match pr.and_then(|p| p.child("a:ln")) {
        Some(ln) if ln.child("a:noFill").is_some() => Some(Border::NONE),
        Some(ln) => {
            let color = ln.child("a:solidFill").and_then(|f| dml_color(f, theme)).or_else(|| style_ref("a:lnRef").and_then(|r| dml_color(r, theme)));
            match color {
                Some(color) => Some(Border { width: emu(ln, "w", 0.75).max(0.5), color, style: BorderStyle::Single }),
                None if ln.child("a:solidFill").is_none() && style_ref("a:lnRef").is_none() => Some(Border::NONE),
                None => Some(Border { width: emu(ln, "w", 0.75).max(0.5), color: [0, 0, 0, 255], style: BorderStyle::Single }),
            }
        }
        None => match style_ref("a:lnRef") {
            Some(r) => Some(Border { width: 0.75, color: dml_color(r, theme).unwrap_or([0, 0, 0, 255]), style: BorderStyle::Single }),
            None => Some(Border::NONE),
        },
    };
    let fill = if pr.is_some_and(|p| p.child("a:noFill").is_some()) {
        Some([0, 0, 0, 0])
    } else if let Some(f) = pr.and_then(|p| p.child("a:solidFill")) {
        dml_color(f, theme)
    } else {
        Some(style_ref("a:fillRef").and_then(|r| dml_color(r, theme)).unwrap_or([0, 0, 0, 0]))
    };
    let inset = sp.child("wps:bodyPr").map_or([3.6, 7.2, 3.6, 7.2], |b| [emu(b, "tIns", 45720.0), emu(b, "rIns", 91440.0), emu(b, "bIns", 45720.0), emu(b, "lIns", 91440.0)]);
    crate::preserve::BoxLook { line, fill, inset: Some(inset), geom: dml_geom(sp).unwrap_or_default() }
}

/// The outline of a DrawingML shape (`a:prstGeom`) both formats draw alike.
fn dml_geom(sp: &Element) -> Option<crate::preserve::Geom> {
    use crate::preserve::Geom;
    match sp.child("wps:spPr")?.child("a:prstGeom")?.attr("prst")? {
        "rect" | "flowChartProcess" => Some(Geom::Rect),
        "roundRect" | "flowChartAlternateProcess" => Some(Geom::RoundRect),
        "ellipse" | "flowChartConnector" => Some(Geom::Ellipse),
        _ => None,
    }
}

/// A VML text box's line, fill and margins (`v:shape`, `v:rect`… with its `v:textbox`).
fn vml_look(sh: &Element) -> crate::preserve::BoxLook {
    use crate::rich::{Border, BorderStyle};
    let off = |v: Option<&str>| matches!(v, Some("f" | "false" | "0"));
    let color = |v: &str| {
        let h = v.trim().split_whitespace().next()?.strip_prefix('#')?;
        let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
        u32::from_str_radix(&h, 16).ok().map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255])
    };
    let line = if off(sh.attr("stroked")) || sh.child("v:stroke").is_some_and(|s| off(s.attr("on"))) {
        Border::NONE
    } else {
        let width = sh.attr("strokeweight").and_then(|w| super::props::measure(w).or_else(|| w.parse::<f32>().ok().map(|x| x / EMU))).unwrap_or(0.75);
        Border { width: width.max(0.5), color: sh.attr("strokecolor").and_then(color).unwrap_or([0, 0, 0, 255]), style: BorderStyle::Single }
    };
    let fill = if off(sh.attr("filled")) || sh.child("v:fill").is_some_and(|f| off(f.attr("on"))) {
        [0, 0, 0, 0]
    } else {
        sh.attr("fillcolor").and_then(color).unwrap_or([255, 255, 255, 255])
    };
    // `inset` is "left,top,right,bottom", each defaulting to 0.1in, 0.05in.
    let mut inset = [3.6, 7.2, 3.6, 7.2];
    if let Some(v) = sh.child("v:textbox").and_then(|t| t.attr("inset")) {
        for (k, part) in v.split(',').enumerate().take(4) {
            if let Some(x) = super::props::measure(part.trim()).or_else(|| part.trim().parse::<f32>().ok().map(|x| x / EMU)) {
                inset[[3, 0, 1, 2][k]] = x;
            }
        }
    }
    let geom = match sh.name.as_str() {
        "v:oval" => crate::preserve::Geom::Ellipse,
        "v:roundrect" => crate::preserve::Geom::RoundRect,
        _ => crate::preserve::Geom::Rect,
    };
    crate::preserve::BoxLook { line: Some(line), fill: Some(fill), inset: Some(inset), geom }
}

/// Where a floating VML shape goes (`position:absolute` in its style); `None` in the line.
fn vml_anchor(sh: &Element) -> Option<Anchor> {
    let css = sh.attr("style")?;
    if !css.contains("position:absolute") {
        return None;
    }
    let val = |k: &str| css.split(';').find_map(|kv| kv.split_once(':').filter(|(a, _)| a.trim() == k).map(|(_, v)| v.trim()));
    let from_x = match val("mso-position-horizontal-relative") {
        Some("page") => AnchorX::Page,
        Some("margin") => AnchorX::Margin,
        _ => AnchorX::Column,
    };
    let from_y = match val("mso-position-vertical-relative") {
        Some("page") => AnchorY::Page,
        Some("margin") => AnchorY::Margin,
        _ => AnchorY::Paragraph,
    };
    let behind = val("z-index").and_then(|z| z.parse::<i64>().ok()).is_some_and(|z| z < 0);
    let wrap = match sh.child("w10:wrap").and_then(|w| w.attr("type")) {
        Some("square" | "tight" | "through") => Wrap::Square,
        Some("topAndBottom") => Wrap::TopBottom,
        _ if behind => Wrap::Behind,
        _ => Wrap::Front,
    };
    let d = |k: &str| css_len(css, k).unwrap_or(0.0);
    Some(Anchor {
        from_x,
        from_y,
        x: css_len(css, "margin-left").or_else(|| css_len(css, "left")).unwrap_or(0.0),
        y: css_len(css, "margin-top").or_else(|| css_len(css, "top")).unwrap_or(0.0),
        wrap,
        dist: [d("mso-wrap-distance-top"), d("mso-wrap-distance-right"), d("mso-wrap-distance-bottom"), d("mso-wrap-distance-left")],
        residue: None,
    })
}

fn css_len(css: &str, key: &str) -> Option<f32> {
    css.split(';').find_map(|kv| {
        let (k, v) = kv.split_once(':')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim();
        if let Some(px) = v.strip_suffix("px") {
            return px.trim().parse::<f32>().ok().map(|x| x * 0.75);
        }
        super::props::measure(v).or_else(|| v.parse::<f32>().ok().map(|x| x * 0.75))
    })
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

/// The markup of a paragraph that is the rest of the one before (split at a page break).
pub const SRC_CONT: &str = "\u{1}";
/// Before a paragraph's markup: written as it was only right after the paragraph before (a
/// page break at its end gave this one its page break).
pub const SRC_AFTER: &str = "\u{2}";

/// Adds markup to the end of a paragraph's markup as read (a range marker after it).
fn append_src(p: &mut Para, raw: &str) {
    if let Some(r) = p.style.residue.as_deref() {
        if let Some(src) = &r.src {
            let mut r = r.clone();
            r.src = Some(Rc::new((src.0, format!("{}{raw}", src.1))));
            p.style.residue = Some(Rc::new(r));
        }
    }
}

/// The paragraph is no longer what its markup says: written anew.
fn drop_src(p: &mut Para) {
    if let Some(r) = p.style.residue.as_deref().filter(|r| r.src.is_some()) {
        let mut r = r.clone();
        r.src = None;
        p.style.residue = Some(Rc::new(r));
    }
}
