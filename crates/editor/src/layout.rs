//! Diagramação de um parágrafo: quebra em linhas com fontes misturadas,
//! recuos, tabulações e alinhamento (inclusive justificado). Tudo em pontos;
//! o zoom só entra no desenho.

use std::collections::HashMap;
use std::rc::Rc;

use crate::fontbook::FontBook;
use crate::rich::{Align, CharStyle, Para};

/// Número de cada nota de rodapé (pela ordem no texto).
pub type NoteNums = HashMap<u32, usize>;

/// Como a marca de uma nota aparece: o número, em sobrescrito.
pub fn note_label(st: &CharStyle, nums: &NoteNums) -> Option<(CharStyle, String)> {
    let id = st.note?;
    let n = nums.get(&id).copied().unwrap_or(0);
    Some((CharStyle { script: 1, note: None, image: None, ..st.clone() }, if n > 0 { n.to_string() } else { "*".into() }))
}

/// Distância entre as tabulações padrão (meia polegada, como no TextEdit).
pub const DEFAULT_TAB: f32 = 36.0;

/// Pedaço de uma linha desenhado de uma vez (mesmo estilo).
#[derive(Clone, Debug)]
pub struct Seg {
    pub a: usize,
    pub b: usize,
    /// Posição e largura na linha (a partir da margem esquerda do texto).
    pub x: f32,
    pub w: f32,
    /// Largura natural (sem o esticado da justificação).
    pub nat: f32,
    pub style: Rc<CharStyle>,
    pub tab: bool,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub a: usize,
    pub b: usize,
    /// Topo da linha (a partir do topo do parágrafo, já com o espaço antes) e altura.
    pub y: f32,
    pub h: f32,
    /// Linha de base (a partir do topo da linha) e altura do texto (sem o entrelinha).
    pub base: f32,
    pub text_h: f32,
    /// Onde a linha começa e termina (para o cursor numa linha vazia).
    pub x0: f32,
    pub x1: f32,
    pub segs: Vec<Seg>,
}

#[derive(Clone, Debug)]
pub struct ParaLayout {
    pub lines: Vec<Line>,
    /// Altura total (espaço antes + linhas + espaço depois).
    pub h: f32,
    pub ver: u64,
    pub width: f32,
    /// Only an estimate (heights, no segments): a paragraph far from the screen while a
    /// big paste is laid out over the next frames (`estimate_para`).
    pub estimated: bool,
    /// The floating objects it was laid out around.
    pub excl: Vec<Excl>,
    /// Where the first line of a list item starts past the left indent, when its label is
    /// wider than the hanging indent (the tab after it goes to the next stop).
    pub lead: f32,
}

/// Room a floating object takes from the lines: from `y0` to `y1` below the top of the
/// paragraph and from `x0` to `x1` from the left of the column (points). `full` = no text
/// beside it (top and bottom wrapping).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Excl {
    pub y0: f32,
    pub y1: f32,
    pub x0: f32,
    pub x1: f32,
    pub full: bool,
}

/// Where each line goes when floating objects take room: its start, its right end and the
/// lowest top it may have (pushed below an object). Lines are worked out in order, each one
/// line height below the last.
struct Geo<'a> {
    excl: &'a [Excl],
    left: f32,
    first: f32,
    right: f32,
    est_h: f32,
    y: f32,
    at: Vec<(f32, f32, f32)>,
}

impl Geo<'_> {
    fn at(&mut self, n: usize) -> (f32, f32, f32) {
        while self.at.len() <= n {
            let k = self.at.len();
            let s0 = self.left + if k == 0 { self.first } else { 0.0 };
            let (mut start, mut right, mut y) = (s0, self.right, self.y);
            for _ in 0..16 {
                let hits = |e: &&Excl| e.y0 < y + self.est_h && e.y1 > y;
                // Nothing beside a top-and-bottom object: below it.
                if let Some(e) = self.excl.iter().filter(|e| e.full).filter(hits).max_by(|a, b| a.y1.total_cmp(&b.y1)) {
                    y = e.y1;
                    continue;
                }
                (start, right) = (s0, self.right);
                for e in self.excl.iter().filter(|e| !e.full).filter(hits) {
                    // Beside it, on the side with more room.
                    if right - e.x1 >= e.x0 - start {
                        start = start.max(e.x1);
                    } else {
                        right = right.min(e.x0);
                    }
                }
                if right - start >= 20.0 {
                    break;
                }
                // No room beside: below the lowest object in the way.
                y = self.excl.iter().filter(hits).map(|e| e.y1).fold(y, f32::max);
                (start, right) = (s0, self.right);
            }
            self.at.push((start, right, y));
            self.y = y + self.est_h;
        }
        self.at[n]
    }
}

/// The height of a line whose text is `text_h` tall, by the paragraph's rule.
fn line_h(ps: &crate::rich::ParaStyle, text_h: f32) -> f32 {
    match ps.line_rule {
        // In whole twips, as Writer counts: the text's height rounded, the spaced line cut down.
        crate::rich::LineRule::Multiple => {
            let tw = (text_h * 20.0).round();
            ((tw * ps.line_spacing.max(0.5) + 0.001).floor() / 20.0).max(0.05)
        }
        crate::rich::LineRule::Exact(v) => v.max(1.0),
        crate::rich::LineRule::AtLeast(v) => text_h.max(v),
    }
}

/// Room the borders take above and below the text (line and padding).
fn border_room(ps: &crate::rich::ParaStyle) -> (f32, f32) {
    let Some(b) = &ps.borders else { return (0.0, 0.0) };
    let side = |i: usize| b.sides[i].as_ref().map_or(0.0, |s| s.width + b.padding[i]);
    (side(0), side(2))
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Space,
    Tab,
    /// A line break inside the paragraph (`LINE_BREAK`).
    Break,
}

/// A line break inside a paragraph (ODF `text:line-break`, Word `w:br`).
pub const LINE_BREAK: char = '\u{2028}';

struct Tok {
    a: usize,
    b: usize,
    kind: Kind,
    w: f32,
    style: Rc<CharStyle>,
}

/// Próxima parada de tabulação depois de `x` (medida da margem esquerda).
fn next_tab(tabs: &[f32], x: f32) -> f32 {
    if let Some(t) = tabs.iter().copied().find(|&t| t > x + 0.5) {
        return t;
    }
    ((x + 0.5) / DEFAULT_TAB).floor() * DEFAULT_TAB + DEFAULT_TAB
}

fn tokens(p: &Para, fb: &FontBook, nums: &NoteNums) -> Vec<Tok> {
    let mut out = Vec::new();
    for (a, b, st) in p.spans() {
        // Imagem: cada caractere é uma imagem inteira (a floating one takes no room in the
        // line).
        if let Some(img) = &st.image {
            let w = if img.anchor.is_some() { 0.0 } else { img.w };
            for (i, c) in p.text[a..b].char_indices() {
                out.push(Tok { a: a + i, b: a + i + c.len_utf8(), kind: Kind::Word, w, style: st.clone() });
            }
            continue;
        }
        // A field: as wide as its result (the page number is known only when drawn).
        if let Some(f) = &st.field {
            let plain = CharStyle { field: None, ..(**st).clone() };
            for (i, c) in p.text[a..b].char_indices() {
                out.push(Tok { a: a + i, b: a + i + c.len_utf8(), kind: Kind::Word, w: fb.measure(&plain, &f.sample()), style: st.clone() });
            }
            continue;
        }
        // A preserved item: as wide as the text it shows, or as its frame when it sits in
        // the line; a marker otherwise (no room, drawn over the line on screen only).
        if let Some(f) = &st.foreign {
            let w = match (&f.shown, f.inline_size) {
                (Some(t), _) => fb.measure(&CharStyle { foreign: None, ..(**st).clone() }, t),
                (None, Some((w, _))) => w,
                _ => 0.0,
            };
            for (i, c) in p.text[a..b].char_indices() {
                out.push(Tok { a: a + i, b: a + i + c.len_utf8(), kind: Kind::Word, w, style: st.clone() });
            }
            continue;
        }
        // Marca de nota: ocupa o lugar do número dela.
        if let Some((sup, label)) = note_label(st, nums) {
            if a < b {
                out.push(Tok { a, b, kind: Kind::Word, w: fb.measure(&sup, &label), style: st.clone() });
            }
            continue;
        }
        let s = &p.text[a..b];
        let mut start = 0;
        let mut kind: Option<Kind> = None;
        let kind_of = |c: char| match c {
            '\t' => Kind::Tab,
            LINE_BREAK => Kind::Break,
            ' ' => Kind::Space,
            _ => Kind::Word,
        };
        let push = |out: &mut Vec<Tok>, from: usize, to: usize, k: Kind| {
            if from < to {
                // Cada tabulação é um token sozinho (and each line break).
                if k == Kind::Tab || k == Kind::Break {
                    let mut i = from;
                    while i < to {
                        let n = s[i..].chars().next().map_or(1, char::len_utf8);
                        out.push(Tok { a: a + i, b: a + i + n, kind: k, w: 0.0, style: st.clone() });
                        i += n;
                    }
                } else {
                    let w = fb.measure(st, &s[from..to]);
                    out.push(Tok { a: a + from, b: a + to, kind: k, w, style: st.clone() });
                }
            }
        };
        for (i, c) in s.char_indices() {
            let k = kind_of(c);
            if kind != Some(k) {
                if let Some(pk) = kind {
                    push(&mut out, start, i, pk);
                }
                start = i;
                kind = Some(k);
            }
        }
        if let Some(pk) = kind {
            push(&mut out, start, s.len(), pk);
        }
    }
    out
}

/// How far past the left indent the text of a list item's first line starts: 0 when the
/// label (`label_w` wide, starting at `label_x`) fits before the indent with a little room;
/// otherwise the next tab stop after the label, as Word and Writer do.
pub fn label_lead(left_indent: f32, label_x: f32, label_w: f32) -> f32 {
    let end = label_x + label_w + 2.0;
    if end <= left_indent {
        return 0.0;
    }
    next_tab(&[], end) - left_indent
}

/// Diagrama o parágrafo numa coluna de `width` pontos.
pub fn layout_para(p: &Para, width: f32, fb: &FontBook, nums: &NoteNums) -> ParaLayout {
    layout_para_ex(p, width, fb, nums, &[])
}

/// Lays out the paragraph around floating objects (`excl`).
pub fn layout_para_ex(p: &Para, width: f32, fb: &FontBook, nums: &NoteNums, excl: &[Excl]) -> ParaLayout {
    layout_para_lead(p, width, fb, nums, excl, 0.0)
}

/// Lays out the paragraph with its first line `lead` points past the left indent (a list
/// item whose label does not fit in the hanging indent; see `label_lead`).
pub fn layout_para_lead(p: &Para, width: f32, fb: &FontBook, nums: &NoteNums, excl: &[Excl], lead: f32) -> ParaLayout {
    let ps = &p.style;
    let toks = tokens(p, fb, nums);
    let left = ps.left_indent;
    let right = (width - ps.right_indent).max(left + 20.0);
    let (b_top, b_bottom) = border_room(ps);
    let mut lines: Vec<Vec<Tok>> = Vec::new();
    let mut cur: Vec<Tok> = Vec::new();
    // Largura usada na linha atual (a partir do começo dela).
    let mut x = 0.0f32;
    // A list item's hanging indent holds its label (drawn apart): the text of the first line
    // starts at the left indent, where the tab after the label goes.
    let first = if ps.list.is_some() && ps.first_indent < 0.0 { lead } else { ps.first_indent };
    let est_h = {
        let (a, d) = fb.metrics(&p.runs[0].style);
        line_h(ps, a + d)
    };
    let mut geo = Geo { excl, left, first, right, est_h, y: ps.space_before + b_top, at: Vec::new() };
    let has_word = |cur: &Vec<Tok>| cur.iter().any(|t| t.kind != Kind::Space);
    // Room on line `n`.
    macro_rules! avail {
        ($n:expr) => {{
            let n = $n;
            let (a, b, _) = geo.at(n);
            b - a
        }};
    }
    for mut t in toks {
        let n = lines.len();
        match t.kind {
            Kind::Tab => {
                let abs = geo.at(n).0 + x;
                t.w = (next_tab(&ps.tabs, abs) - abs).max(1.0);
                if x + t.w > avail!(n) && has_word(&cur) {
                    lines.push(std::mem::take(&mut cur));
                    x = 0.0;
                    let abs = geo.at(lines.len()).0;
                    t.w = (next_tab(&ps.tabs, abs) - abs).max(1.0);
                }
                x += t.w;
                cur.push(t);
            }
            Kind::Space => {
                x += t.w;
                cur.push(t);
            }
            Kind::Break => {
                cur.push(t);
                lines.push(std::mem::take(&mut cur));
                x = 0.0;
            }
            Kind::Word => {
                // Imagem mais larga que a coluna: diminui até caber.
                if t.style.image.is_some() {
                    t.w = t.w.min(avail!(n)).max(1.0);
                    if x + t.w > avail!(n) && has_word(&cur) {
                        lines.push(std::mem::take(&mut cur));
                        x = 0.0;
                        t.w = t.w.min(avail!(lines.len())).max(1.0);
                    }
                    x += t.w;
                    cur.push(t);
                    continue;
                }
                if x + t.w > avail!(n) && has_word(&cur) {
                    lines.push(std::mem::take(&mut cur));
                    x = 0.0;
                }
                let n = lines.len();
                // Palavra maior que a linha: quebra entre as letras.
                if t.w > avail!(n) && x == 0.0 {
                    let s = &p.text[t.a..t.b];
                    let mut from = 0;
                    let mut acc = String::new();
                    for (i, c) in s.char_indices() {
                        acc.push(c);
                        let w = fb.measure(&t.style, &acc);
                        if w > avail!(lines.len()) && i > from {
                            let piece = &s[from..i];
                            let pw = fb.measure(&t.style, piece);
                            cur.push(Tok { a: t.a + from, b: t.a + i, kind: Kind::Word, w: pw, style: t.style.clone() });
                            lines.push(std::mem::take(&mut cur));
                            from = i;
                            acc.clear();
                            acc.push(c);
                        }
                    }
                    let piece = &s[from..];
                    let pw = fb.measure(&t.style, piece);
                    cur.push(Tok { a: t.a + from, b: t.b, kind: Kind::Word, w: pw, style: t.style.clone() });
                    x = pw;
                } else {
                    x += t.w;
                    cur.push(t);
                }
            }
        }
    }
    lines.push(cur);

    // Medidas e posições de cada linha.
    let empty_style = p.runs[0].style.clone();
    let n_lines = lines.len();
    let mut out = Vec::with_capacity(n_lines);
    let mut y = ps.space_before + b_top;
    let mut pos = 0usize;
    for (i, toks) in lines.into_iter().enumerate() {
        let (start, right, min_y) = geo.at(i);
        y = y.max(min_y);
        let (mut asc, mut desc) = (0.0f32, 0.0f32);
        // A imagem mais alta da linha (fica em pé na linha de base).
        let mut img_h = 0.0f32;
        let mut texts = 0;
        for t in &toks {
            if let Some(img) = &t.style.image {
                if img.anchor.is_none() {
                    img_h = img_h.max(img.h * t.w / img.w.max(0.01));
                }
                continue;
            }
            if let Some((_, h)) = t.style.foreign.as_ref().filter(|f| f.shown.is_none()).and_then(|f| f.inline_size) {
                img_h = img_h.max(h);
                continue;
            }
            texts += 1;
            let (a, d) = fb.metrics(&t.style);
            asc = asc.max(a);
            desc = desc.max(d);
        }
        if texts == 0 {
            let (a, d) = fb.metrics(toks.first().map_or(&empty_style, |t| &t.style));
            asc = a;
            desc = d;
        }
        let mut text_h = asc + desc;
        let mut h = line_h(ps, text_h);
        let exact = matches!(ps.line_rule, crate::rich::LineRule::Exact(_));
        if img_h > asc && !exact {
            // A line the picture makes taller: the picture and the text under the baseline,
            // the proportional spacing left out (as Writer lays it).
            h = if matches!(ps.line_rule, crate::rich::LineRule::Multiple) { (img_h + desc).max(h) } else { h + img_h - asc };
            text_h += img_h - asc;
            asc = img_h;
        }
        // Exact and "at least" lines: the room over the text goes above it (the text sits
        // on the bottom of the line), as Word and Writer do.
        if !matches!(ps.line_rule, crate::rich::LineRule::Multiple) {
            asc = h - desc;
        }
        // Sumário: a tabulação empurra o número da página para a margem direita.
        let mut toks = toks;
        if ps.role == crate::rich::Role::Toc {
            if let Some(ti) = toks.iter().rposition(|t| t.kind == Kind::Tab) {
                let rest: f32 = toks.iter().enumerate().filter(|(k, _)| *k != ti).map(|(_, t)| t.w).sum();
                toks[ti].w = (right - start - rest).max(6.0);
            }
        }
        // Largura sem os espaços do fim.
        let trail = toks.iter().rev().take_while(|t| t.kind == Kind::Space).count();
        let content: f32 = toks[..toks.len() - trail].iter().map(|t| t.w).sum();
        let room = right - start;
        let last = i + 1 == n_lines;
        let spaces = toks[..toks.len() - trail].iter().filter(|t| t.kind == Kind::Space).count();
        let justify = ps.align == Align::Justify && !last && spaces > 0 && !toks.iter().any(|t| matches!(t.kind, Kind::Tab | Kind::Break));
        let extra = if justify { ((room - content) / spaces as f32).max(0.0) } else { 0.0 };
        let offset = match ps.align {
            Align::Center => ((room - content) / 2.0).max(0.0),
            Align::Right => (room - content).max(0.0),
            _ => 0.0,
        };
        let a = toks.first().map_or(pos, |t| t.a);
        let b = toks.last().map_or(pos, |t| t.b);
        let mut segs: Vec<Seg> = Vec::new();
        let mut cx = start + offset;
        let inner = toks.len() - trail;
        for (k, t) in toks.into_iter().enumerate() {
            // Só os espaços do meio esticam (os do fim da linha não contam).
            let stretch = if t.kind == Kind::Space && k < inner && extra > 0.0 { extra } else { 0.0 };
            let w = t.w + stretch;
            // Junta com o anterior se tiver o mesmo estilo (desenha de uma vez, com kerning).
            let merge = !justify && !matches!(t.kind, Kind::Tab | Kind::Break) && t.style.image.is_none() && t.style.field.is_none() && t.style.foreign.is_none() && segs.last().is_some_and(|s: &Seg| !s.tab && s.b == t.a && (Rc::ptr_eq(&s.style, &t.style) || *s.style == *t.style));
            if merge {
                let s = segs.last_mut().unwrap();
                s.b = t.b;
                s.w += w;
                s.nat += t.w;
            } else {
                segs.push(Seg { a: t.a, b: t.b, x: cx, w, nat: t.w, style: t.style, tab: matches!(t.kind, Kind::Tab | Kind::Break) });
            }
            cx += w;
        }
        // Mede de novo os pedaços juntados (o kerning entre tokens muda um pouco).
        if !justify {
            for s in segs.iter_mut().filter(|s| !s.tab && s.style.note.is_none() && s.style.image.is_none() && s.style.field.is_none() && s.style.foreign.is_none()) {
                let w = fb.measure(&s.style, &p.text[s.a..s.b]);
                s.w = w;
                s.nat = w;
            }
            let mut cx = start + offset;
            for s in segs.iter_mut() {
                s.x = cx;
                cx += s.w;
            }
        }
        let x1 = segs.last().map_or(start + offset, |s| s.x + s.w);
        out.push(Line { a, b, y, h, base: asc, text_h, x0: start + offset, x1, segs });
        y += h;
        pos = b;
    }
    // A última linha vai até o fim do texto (linha vazia depois de espaços etc.).
    if let Some(l) = out.last_mut() {
        l.b = p.text.len();
    }
    // As linhas cobrem o texto todo, sem buracos.
    for i in 1..out.len() {
        let prev_b = out[i - 1].b;
        out[i].a = prev_b;
    }
    if let Some(l) = out.first_mut() {
        l.a = 0;
    }
    ParaLayout { lines: out, h: y + b_bottom + ps.space_after, ver: p.ver, width, estimated: false, excl: excl.to_vec(), lead }
}

/// A quick estimate of a paragraph's layout: as many lines as its text needs at an
/// average letter width, with the right line height, and no segments (nothing drawn).
/// For the paragraphs far from the screen when a big text is pasted; they are laid out
/// for real over the next frames. About a hundred times faster than `layout_para`.
pub fn estimate_para(p: &Para, width: f32, fb: &FontBook) -> ParaLayout {
    let ps = &p.style;
    let st = p.runs.first().map(|r| r.style.clone()).unwrap_or_default();
    let (asc, desc) = fb.metrics(&st);
    let text_h = asc + desc;
    let h = line_h(ps, text_h);
    let left = ps.left_indent;
    let avail = ((width - ps.right_indent).max(left + 20.0) - left).max(20.0);
    // The average width of a letter in this style (a sample with spaces, as in text).
    let avg = fb.avg_char_width(&st);
    let chars = p.text.chars().count();
    let n = ((chars as f32 * avg.max(0.5)) / avail).ceil().max(1.0) as usize;
    // Lines over the text in equal pieces (at character boundaries).
    let per = chars.div_ceil(n).max(1);
    let bounds: Vec<usize> = p.text.char_indices().map(|(i, _)| i).step_by(per).chain(std::iter::once(p.text.len())).collect();
    let mut lines = Vec::with_capacity(n);
    let mut y = ps.space_before;
    for w in bounds.windows(2) {
        lines.push(Line { a: w[0], b: w[1], y, h, base: asc, text_h, x0: left, x1: left, segs: Vec::new() });
        y += h;
    }
    if lines.is_empty() {
        lines.push(Line { a: 0, b: p.text.len(), y, h, base: asc, text_h, x0: left, x1: left, segs: Vec::new() });
        y += h;
    }
    if let Some(l) = lines.last_mut() {
        l.b = p.text.len();
    }
    ParaLayout { lines, h: y + ps.space_after, ver: p.ver, width, estimated: true, excl: Vec::new(), lead: 0.0 }
}

/// Linha que contém a posição `o` (no ponto de quebra, a linha de baixo).
pub fn line_of(l: &ParaLayout, o: usize) -> usize {
    l.lines.iter().position(|ln| o < ln.b).unwrap_or(l.lines.len() - 1).min(l.lines.len() - 1)
}

/// x (pontos) da posição `o` na linha `li`.
pub fn x_of(p: &Para, l: &ParaLayout, fb: &FontBook, li: usize, o: usize) -> f32 {
    let ln = &l.lines[li];
    for s in &ln.segs {
        if o >= s.a && o <= s.b {
            if o == s.a {
                return s.x;
            }
            if o == s.b {
                return s.x + s.w;
            }
            if s.tab {
                return s.x + s.w;
            }
            let w = fb.measure(&s.style, &p.text[s.a..o]);
            let k = if s.nat > 0.0 { s.w / s.nat } else { 1.0 };
            return s.x + w * k;
        }
    }
    if o <= ln.a { ln.x0 } else { ln.x1 }
}

/// Posição (byte) mais perto de x na linha `li`.
pub fn hit_line(p: &Para, l: &ParaLayout, fb: &FontBook, li: usize, x: f32) -> usize {
    let ln = &l.lines[li];
    let last = li + 1 == l.lines.len();
    // No fim de uma linha quebrada, o cursor fica antes do espaço do fim
    // (a posição depois dele já é o começo da linha de baixo).
    let line_end = if last {
        ln.b
    } else {
        let t = &p.text[ln.a..ln.b];
        let trimmed = t.trim_end_matches(' ').len();
        // Com espaço no fim: antes dele; palavra quebrada no meio: antes da última letra.
        ln.a + if trimmed < t.len() { trimmed } else { t.char_indices().next_back().map_or(0, |(i, _)| i) }
    };
    if x <= ln.x0 {
        return ln.a;
    }
    for s in &ln.segs {
        if x > s.x + s.w {
            continue;
        }
        if s.tab || s.style.note.is_some() || s.style.image.is_some() || s.style.field.is_some() || s.style.foreign.is_some() {
            return if x < s.x + s.w / 2.0 { s.a } else { s.b.min(line_end) };
        }
        let k = if s.nat > 0.0 { s.w / s.nat } else { 1.0 };
        let text = &p.text[s.a..s.b];
        let mut prev = 0.0;
        let mut acc = String::new();
        for (i, c) in text.char_indices() {
            acc.push(c);
            let w = fb.measure(&s.style, &acc) * k;
            if x < s.x + (prev + w) / 2.0 {
                return (s.a + i).min(line_end);
            }
            prev = w;
        }
        return s.b.min(line_end);
    }
    line_end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::{Image, ImageData, ParaStyle, NOTE_CHAR};

    #[test]
    fn wide_list_label_pushes_the_first_line_to_the_next_tab() {
        // Label at 50 pt, text at 76 pt: a 20 pt label fits; a 30 pt one goes to the stop at 108.
        assert_eq!(label_lead(76.0, 50.0, 20.0), 0.0);
        assert_eq!(label_lead(76.0, 50.0, 30.0), 108.0 - 76.0);
    }

    #[test]
    fn imagem_na_linha() {
        let fb = FontBook::new();
        let data = Rc::new(ImageData { id: 1, bytes: Vec::new(), jpeg: false, px: (100, 50) });
        let base = Rc::new(CharStyle::default());
        let img = Rc::new(CharStyle { image: Some(Image { data, w: 400.0, h: 200.0, src: None, anchor: None, frame: None }), ..CharStyle::default() });
        let mut p = Para::new("a", base.clone(), ParaStyle::default());
        p.text.push(NOTE_CHAR);
        p.text.push('b');
        p.runs = vec![crate::rich::Run { len: 1, style: base.clone() }, crate::rich::Run { len: 3, style: img }, crate::rich::Run { len: 1, style: base }];
        let l = layout_para(&p, 200.0, &fb, &NoteNums::new());
        // Mais larga que a coluna: diminui (e vai para a linha de baixo).
        let seg = l.lines.iter().flat_map(|ln| ln.segs.iter()).find(|s| s.style.image.is_some()).unwrap();
        assert!((seg.w - 200.0).abs() < 0.01);
        let ln = l.lines.iter().find(|ln| ln.segs.iter().any(|s| s.style.image.is_some())).unwrap();
        assert!(ln.base >= 100.0 - 0.01);
        assert!(ln.h >= 100.0);
    }

    /// Proportional spacing in whole twips, as Writer counts it.
    #[test]
    fn proportional_lines_in_whole_twips() {
        let fb = FontBook::new();
        let st = Rc::new(CharStyle::default());
        let l = layout_para(&Para::new("linha", st, ParaStyle { line_spacing: 1.15, ..ParaStyle::default() }), 300.0, &fb, &NoteNums::new());
        let ln = &l.lines[0];
        let tw = ln.h * 20.0;
        assert!((tw - tw.round()).abs() < 0.01, "{}", ln.h);
        assert_eq!(tw.round(), ((ln.text_h * 20.0).round() * 1.15 + 0.001).floor());
    }

    /// A picture taller than the letters: the line is the picture and the descent, without
    /// the proportional spacing.
    #[test]
    fn picture_line_leaves_out_the_proportional_spacing() {
        let fb = FontBook::new();
        let data = Rc::new(ImageData { id: 1, bytes: Vec::new(), jpeg: false, px: (100, 50) });
        let base = Rc::new(CharStyle::default());
        let img = Rc::new(CharStyle { image: Some(Image { data, w: 100.0, h: 50.0, src: None, anchor: None, frame: None }), ..CharStyle::default() });
        let mut p = Para::new("", img, ParaStyle { line_spacing: 1.5, ..ParaStyle::default() });
        p.text.push(NOTE_CHAR);
        p.runs[0].len = NOTE_CHAR.len_utf8();
        let (_, desc) = fb.metrics(&base);
        let ln = &layout_para(&p, 300.0, &fb, &NoteNums::new()).lines[0];
        assert!((ln.h - (50.0 + desc)).abs() < 0.01, "{} vs {}", ln.h, 50.0 + desc);
    }

    #[test]
    fn hanging_list_item_text_starts_at_the_indent() {
        let fb = FontBook::new();
        let st = Rc::new(CharStyle::default());
        let list = Some(crate::rich::List { numbered: true, level: 0, def: Some(1), start: None });
        let item = Para::new("item", st.clone(), ParaStyle { left_indent: 36.0, first_indent: -18.0, list, ..ParaStyle::default() });
        let plain = Para::new("texto", st, ParaStyle { left_indent: 36.0, first_indent: -18.0, ..ParaStyle::default() });
        let x0 = |p: &Para| layout_para(p, 300.0, &fb, &NoteNums::new()).lines[0].segs[0].x;
        assert!((x0(&item) - 36.0).abs() < 0.01, "list text at the indent: {}", x0(&item));
        assert!((x0(&plain) - 18.0).abs() < 0.01, "plain paragraph keeps its hanging first line");
    }
}
