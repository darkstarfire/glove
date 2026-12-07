//! PDF vetorial do documento: as mesmas folhas da tela (quebras, cabeçalho,
//! rodapé, notas, tabelas, listas), com as fontes embutidas. O texto fica nítido
//! em qualquer zoom e pode ser selecionado e copiado.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use ab_glyph::{Font, FontVec, GlyphId};

use super::{DocView, CELL_PAD, NOTE_SEP};
use crate::fontbook::FontBook;
use crate::layout::{note_label, Line};
use super::foreign_label;
use crate::rich::{CharStyle, Doc, Para, Role};

/// Uma face usada no PDF: o arquivo, a fonte lida e os glifos usados (para as
/// larguras e para copiar o texto).
struct PdfFont {
    key: (String, bool, bool),
    font: FontVec,
    data: Vec<u8>,
    cff: bool,
    name: String,
    used: BTreeMap<u16, char>,
}

struct Writer<'a> {
    fb: &'a FontBook,
    fonts: Vec<PdfFont>,
    /// Imagens usadas: os dados e o maior tamanho em que aparecem (pontos).
    images: Vec<(std::rc::Rc<crate::rich::ImageData>, f32, f32)>,
}

/// Quantos componentes de cor tem o JPEG (1 cinza, 3 RGB, 4 CMYK).
fn jpeg_components(b: &[u8]) -> Option<u8> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        if m == 0xFF {
            i += 1;
            continue;
        }
        if matches!(m, 0xD0..=0xD9 | 0x01) {
            i += 2;
            continue;
        }
        if matches!(m, 0xC0..=0xCF) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            return Some(b[i + 9]);
        }
        i += 2 + u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
    }
    None
}

/// Os objetos de uma imagem: a imagem e, se tiver transparência, a máscara.
/// JPEG vai como está; PNG vira RGB comprimido (reduzido a ~200 pontos por polegada).
fn image_objects(d: &crate::rich::ImageData, w: f32, h: f32, id: usize) -> Vec<Vec<u8>> {
    if d.jpeg {
        let cs = match jpeg_components(&d.bytes) {
            Some(1) => "/DeviceGray",
            Some(4) => "/DeviceCMYK /Decode [1 0 1 0 1 0 1 0]",
            _ => "/DeviceRGB",
        };
        let mut v = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {cs} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", d.px.0, d.px.1, d.bytes.len()).into_bytes();
        v.extend_from_slice(&d.bytes);
        v.extend_from_slice(b"\nendstream");
        return vec![v];
    }
    let Ok(full) = glove_ui::image::decode_bytes(&d.bytes) else {
        return vec![stream("/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", &[255])];
    };
    let (tw, th) = (((w / 72.0 * 200.0).ceil() as u32).clamp(1, full.width()), ((h / 72.0 * 200.0).ceil() as u32).clamp(1, full.height()));
    let pm = if tw < full.width() { super::scale_pixmap(&full, None, tw, th).map_or(full, |(p, _)| p) } else { full };
    let mut rgb = Vec::with_capacity((pm.width() * pm.height() * 3) as usize);
    let mut alpha = Vec::with_capacity((pm.width() * pm.height()) as usize);
    for px in pm.pixels() {
        let c = px.demultiply();
        rgb.extend_from_slice(&[c.red(), c.green(), c.blue()]);
        alpha.push(c.alpha());
    }
    let mask = alpha.iter().any(|&a| a < 255);
    let smask = if mask { format!(" /SMask {} 0 R", id + 1) } else { String::new() };
    let mut out = vec![stream(&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8{smask}", pm.width(), pm.height()), &rgb)];
    if mask {
        out.push(stream(&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8", pm.width(), pm.height()), &alpha));
    }
    out
}

fn num(v: f32) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn rgb(c: [u8; 4]) -> String {
    format!("{} {} {}", num(c[0] as f32 / 255.0), num(c[1] as f32 / 255.0), num(c[2] as f32 / 255.0))
}

impl Writer<'_> {
    /// Índice da face do estilo (lê e guarda na primeira vez).
    fn font(&mut self, st: &CharStyle) -> Option<usize> {
        let key = (st.family.clone(), st.bold, st.italic);
        if let Some(i) = self.fonts.iter().position(|f| f.key == key) {
            return Some(i);
        }
        let (path, index) = self.fb.file(st).or_else(|| fallback_file(st))?;
        let mut data = std::fs::read(&path).ok()?;
        // Coleção (.ttc): o PDF não aceita; usa a Liberation equivalente.
        let (path, index) = if data.starts_with(b"ttcf") {
            let (p, i) = fallback_file(st)?;
            data = std::fs::read(&p).ok()?;
            (p, i)
        } else {
            (path, index)
        };
        let font = FontVec::try_from_vec_and_index(data.clone(), index).ok()?;
        let cff = data.starts_with(b"OTTO");
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Fonte".into());
        let name: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
        self.fonts.push(PdfFont { key, font, data, cff, name, used: BTreeMap::new() });
        Some(self.fonts.len() - 1)
    }

    /// Texto na posição (x, linha de base) em pontos do PDF.
    /// Text as the Editor draws it: not at all when hidden, in capitals or small capitals,
    /// with the letter spacing.
    fn text(&mut self, out: &mut String, st: &CharStyle, x: f32, base: f32, s: &str) {
        if st.hidden {
            return;
        }
        let size = FontBook::eff_size(st);
        let mut x = x;
        for (t, k) in crate::fontbook::cased(st, s) {
            self.text_raw(out, st, size * k, x, base, &t);
            let face = self.fb.face(st);
            x += face.measure(&t, size * k, false) + st.spacing * t.chars().count() as f32;
        }
    }

    fn text_raw(&mut self, out: &mut String, st: &CharStyle, size: f32, x: f32, base: f32, s: &str) {
        if s.trim().is_empty() {
            return;
        }
        let Some(fi) = self.font(st) else { return };
        let f = &mut self.fonts[fi];
        let upem = f.font.units_per_em().unwrap_or(1000.0);
        let tc = if st.spacing != 0.0 { format!("{} Tc ", num(st.spacing)) } else { String::new() };
        let _ = write!(out, "BT {} rg /F{} {} Tf {tc}{} {} Td [<", rgb(st.color), fi + 1, num(size), num(x), num(base));
        let mut prev: Option<GlyphId> = None;
        for c in s.chars() {
            let g = f.font.glyph_id(c);
            if let Some(p) = prev {
                let k = f.font.kern_unscaled(p, g);
                if k != 0.0 {
                    let _ = write!(out, "> {} <", num(-k * 1000.0 / upem));
                }
            }
            let _ = write!(out, "{:04X}", g.0);
            f.used.entry(g.0).or_insert(c);
            prev = Some(g);
        }
        out.push_str(">] TJ ET\n");
    }

    fn rect(out: &mut String, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
        let _ = writeln!(out, "{} rg {} {} {} {} re f", rgb(c), num(x), num(y), num(w), num(h));
    }
}

/// An image with its bottom left corner at (`x`, `y`) in PDF points.
fn pdf_image(w: &mut Writer, out: &mut String, img: &crate::rich::Image, x: f32, y: f32, iw: f32, ih: f32) {
    let k = match w.images.iter().position(|(d, _, _)| std::rc::Rc::ptr_eq(d, &img.data)) {
        Some(k) => {
            let e = &mut w.images[k];
            e.1 = e.1.max(iw);
            e.2 = e.2.max(ih);
            k
        }
        None => {
            w.images.push((img.data.clone(), iw, ih));
            w.images.len() - 1
        }
    };
    let _ = writeln!(out, "q {} 0 0 {} {} {} cm /Im{} Do Q", num(iw), num(ih), num(x), num(y), k + 1);
}

/// Fonte de reserva (Liberation) para quando a face não pode ser embutida.
fn fallback_file(st: &CharStyle) -> Option<(PathBuf, u32)> {
    let fam = st.family.to_ascii_lowercase();
    let base = if fam.contains("times") || fam.contains("serif") && !fam.contains("sans") { "LiberationSerif" } else if fam.contains("mono") || fam.contains("courier") { "LiberationMono" } else { "LiberationSans" };
    let style = match (st.bold, st.italic) {
        (true, true) => "BoldItalic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        _ => "Regular",
    };
    let p = PathBuf::from(format!("/usr/share/fonts/truetype/liberation/{base}-{style}.ttf"));
    if p.is_file() {
        return Some((p, 0));
    }
    // Noutras distribuições a pasta é outra: o fontconfig diz onde está.
    let family = match base {
        "LiberationSerif" => "Liberation Serif,serif",
        "LiberationMono" => "Liberation Mono,monospace",
        _ => "Liberation Sans,sans-serif",
    };
    let pattern = format!("{family}{}{}", if st.bold { ":bold" } else { "" }, if st.italic { ":italic" } else { "" });
    // Só arquivo de uma fonte só (o PDF não aceita coleção .ttc).
    glove_ui::paint::font::font_file(&pattern).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))).map(|p| (p, 0))
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
    let mut v = format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
    v.extend_from_slice(&z);
    v.extend_from_slice(b"\nendstream");
    v
}

fn assemble(objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"%PDF-1.6\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = Vec::with_capacity(objects.len());
    for (i, o) in objects.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

impl DocView {
    /// Desenha uma linha no PDF (`x0` = começo da linha, `top` = topo da linha;
    /// `y` converte a altura do documento para a do PDF).
    fn pdf_line(&self, w: &mut Writer, out: &mut String, p: &Para, ln: &Line, x0: f32, top: f32, y: &dyn Fn(f32) -> f32) {
        let base = top + ln.base;
        for s in &ln.segs {
            let st = &s.style;
            let x = x0 + s.x;
            // Imagem: em pé na linha de base (a floating one is drawn where its anchor puts
            // it).
            if let Some(img) = &st.image {
                if img.anchor.is_none() {
                    let h = img.h * s.w / img.w.max(0.01);
                    pdf_image(w, out, img, x, y(base), s.w, h);
                }
                continue;
            }
            if let Some(h) = st.highlight {
                let (asc, desc) = w.fb.metrics(st);
                Writer::rect(out, x, y(base + desc), s.w, asc + desc, h);
            }
            if s.tab {
                // Linha do sumário: pontilhado.
                if p.style.role == Role::Toc {
                    let mut dx = x + 4.0;
                    while dx < x + s.w - 6.0 {
                        Writer::rect(out, dx, y(base), 1.0, 1.0, [90, 90, 96, 255]);
                        dx += 4.0;
                    }
                }
                continue;
            }
            // A preserved item: the text it shows, never its marker (screen only).
            if st.foreign.as_ref().is_some_and(|f| f.shown.is_none()) {
                continue;
            }
            let label = note_label(st, &self.nums).or_else(|| self.field_label(st)).or_else(|| foreign_label(st));
            let (st, text): (&CharStyle, &str) = match &label {
                Some((sup, t)) => (sup, t.as_str()),
                None => (st, &p.text[s.a..s.b]),
            };
            let shift = match st.script {
                1 => -st.size * 0.33,
                -1 => st.size * 0.15,
                _ => 0.0,
            };
            w.text(out, st, x, y(base + shift), text.trim_end_matches(' '));
            let th = (st.size / 14.0).max(0.5);
            let tw = w.fb.measure(st, text.trim_end_matches(' '));
            if st.underline {
                Writer::rect(out, x, y(base + shift + 1.5 + th), tw, th, st.color);
            }
            if st.strike {
                Writer::rect(out, x, y(base + shift - st.size * 0.3 + th), tw, th, st.color);
            }
        }
    }

    /// Background and lines around a paragraph, for each piece of it in one column on this
    /// page.
    #[allow(clippy::too_many_arguments)]
    fn pdf_para_box(&self, out: &mut String, pi: usize, p: &Para, l: &crate::layout::ParaLayout, x00: f32, on_page: &dyn Fn(f32) -> bool, y: &dyn Fn(f32) -> f32) {
        let ps = &p.style;
        if ps.shading.is_none() && ps.borders.is_none() {
            return;
        }
        let ys = &self.lys[pi];
        let empty = crate::rich::ParaBorders::default();
        let b = ps.borders.as_deref().unwrap_or(&empty);
        let bw = |i: usize| b.sides[i].as_ref().map_or(0.0, |s| s.width);
        let pad = |i: usize| if b.sides[i].is_some() { b.padding[i] } else { 0.0 };
        let mut g0 = 0;
        while g0 < l.lines.len() {
            let key = self.lat[pi].get(g0).map(|a| (a.band, a.col));
            let mut g1 = g0;
            while g1 + 1 < l.lines.len() && self.lat[pi].get(g1 + 1).map(|a| (a.band, a.col)) == key {
                g1 += 1;
            }
            if on_page(ys[g0]) {
                let (first, last) = (g0 == 0, g1 + 1 == l.lines.len());
                let top = ys[g0] - if first { bw(0) + pad(0) } else { 0.0 };
                let bot = ys[g1] + l.lines[g1].h + if last { bw(2) + pad(2) } else { 0.0 };
                let x = x00 + self.dx(pi, g0);
                let x0 = x + ps.left_indent - pad(3) - bw(3);
                let x1 = x + self.para_w[pi] - ps.right_indent + pad(1) + bw(1);
                if let Some(sh) = ps.shading {
                    Writer::rect(out, x0, y(bot), x1 - x0, bot - top, sh);
                }
                for side in 0..4 {
                    let Some(bd) = &b.sides[side] else { continue };
                    if (side == 0 && !first) || (side == 2 && !last) {
                        continue;
                    }
                    let w = bd.width.max(0.25);
                    match side {
                        0 => Writer::rect(out, x0, y(top + w), x1 - x0, w, bd.color),
                        1 => Writer::rect(out, x1 - w, y(bot), w, bot - top, bd.color),
                        2 => Writer::rect(out, x0, y(bot), x1 - x0, w, bd.color),
                        _ => Writer::rect(out, x0, y(bot), w, bot - top, bd.color),
                    }
                }
            }
            g0 = g1 + 1;
        }
    }

    /// O documento todo em PDF (o modo página precisa estar diagramado).
    fn pdf_bytes(&self, doc: &Doc, fb: &FontBook) -> Vec<u8> {
        let mut w = Writer { fb, fonts: Vec::new(), images: Vec::new() };
        let mut contents: Vec<String> = Vec::new();
        let mut sizes: Vec<(f32, f32)> = Vec::new();
        for (k, sh) in self.sheets.iter().enumerate() {
            let pg = &sh.setup;
            let ph = pg.height;
            sizes.push((pg.width, ph));
            let mut out = String::new();
            let top = sh.top;
            let px = sh.x;
            let y = |yd: f32| ph - (yd - top);
            let on_page = |yd: f32| yd >= top - 0.5 && yd < top + ph;
            self.page_ctx.set(self.page_number(k));
            let floats = |front: bool| self.floats.iter().filter(move |f| (f.wrap != crate::rich::Wrap::Behind) == front && on_page(f.rect.1)).cloned().collect::<Vec<_>>();
            for f in floats(false) {
                let (fx, fy, fw, fh) = f.rect;
                pdf_image(&mut w, &mut out, &f.img, fx - px, y(fy + fh), fw, fh);
            }
            // Cell shading, under the text.
            for t in &self.tables {
                for (n, (dy, ddx)) in std::iter::once((0.0, 0.0)).chain(t.repeats.iter().copied()).enumerate() {
                    for b in t.boxes.iter().filter(|b| n == 0 || t.props.row(b.row).is_some_and(|r| r.header)) {
                        let Some(color) = t.props.cell(b.row, b.col as u16).and_then(|c| c.shading) else { continue };
                        if !on_page(b.top + dy) {
                            continue;
                        }
                        let x0 = self.col_x + b.dx + ddx + t.bounds[b.col.min(t.bounds.len() - 1)] - px;
                        let x1 = self.col_x + b.dx + ddx + t.bounds[(b.col + b.span).min(t.bounds.len() - 1)] - px;
                        Writer::rect(&mut out, x0, y(b.top + dy + b.h), x1 - x0, b.h, color);
                    }
                }
            }
            // Header rows drawn again where the table goes on to a new page.
            for t in &self.tables {
                for (dy, ddx) in &t.repeats {
                    for pi in t.first..t.header_end {
                        let p = &doc.paras[pi];
                        let l = self.lay(p);
                        let x0 = self.col_x + self.para_x[pi] + self.dx(pi, 0) + ddx - px;
                        for (li, ln) in l.lines.iter().enumerate() {
                            let ly = self.lys[pi][li] + dy;
                            if on_page(ly) {
                                self.pdf_line(&mut w, &mut out, p, ln, x0, ly, &y);
                            }
                        }
                    }
                }
            }
            // Texto (parágrafos e células).
            for (pi, p) in doc.paras.iter().enumerate() {
                let l = self.lay(p);
                let x00 = self.col_x + self.para_x[pi] - px;
                let x0 = x00 + self.dx(pi, 0);
                // A divider: a thin line across the column.
                if p.style.tabs.first() == Some(&crate::rich::RULE_TAB) {
                    let ly = self.lys[pi][0];
                    if on_page(ly) {
                        let w0 = (self.para_w[pi] - p.style.left_indent - p.style.right_indent).max(0.0);
                        Writer::rect(&mut out, x0 + p.style.left_indent, y(ly + l.lines[0].h / 2.0), w0, 0.6, [206, 206, 212, 255]);
                    }
                    continue;
                }
                self.pdf_para_box(&mut out, pi, p, l, x00, &on_page, &y);
                for (li, ln) in l.lines.iter().enumerate() {
                    let ly = self.lys[pi][li];
                    if !on_page(ly) {
                        continue;
                    }
                    let x0 = x00 + self.dx(pi, li);
                    if li == 0 {
                        if let Some(Some(label)) = self.labels.get(pi) {
                            let st = crate::lists::style_for(&p.runs[0].style, label);
                            w.text(&mut out, &st, x0 + crate::lists::label_x(p.style.left_indent, p.style.first_indent), y(ly + ln.base), &label.text);
                        }
                    }
                    self.pdf_line(&mut w, &mut out, p, ln, x0, ly, &y);
                }
            }
            for f in floats(true) {
                let (fx, fy, fw, fh) = f.rect;
                pdf_image(&mut w, &mut out, &f.img, fx - px, y(fy + fh), fw, fh);
            }
            // Bordas das tabelas: each side as the cell or the table says.
            for t in &self.tables {
                for (n, (dy, ddx)) in std::iter::once((0.0, 0.0)).chain(t.repeats.iter().copied()).enumerate() {
                    for b in t.boxes.iter().filter(|b| n == 0 || t.props.row(b.row).is_some_and(|r| r.header)) {
                        if !on_page(b.top + dy) {
                            continue;
                        }
                        let x0 = self.col_x + b.dx + ddx + t.bounds[b.col.min(t.bounds.len() - 1)] - px;
                        let x1 = self.col_x + b.dx + ddx + t.bounds[(b.col + b.span).min(t.bounds.len() - 1)] - px;
                        let (y0, y1) = (y(b.top + dy), y(b.top + dy + b.h));
                        let sides = [(x0, y0, x1, y0), (x1, y0, x1, y1), (x0, y1, x1, y1), (x0, y0, x0, y1)];
                        for (side, (ax, ay, bx, by)) in sides.into_iter().enumerate() {
                            let Some(bd) = t.props.border(b.row, b.col as u16, side) else { continue };
                            let dash = match bd.style {
                                crate::rich::BorderStyle::Dashed => format!("[{} {}] 0 d ", num(bd.width * 3.0), num(bd.width * 2.0)),
                                crate::rich::BorderStyle::Dotted => format!("[{} {}] 0 d ", num(bd.width), num(bd.width * 1.5)),
                                _ => String::new(),
                            };
                            let _ = writeln!(out, "{} RG {}{} w {} {} m {} {} l S []0 d", rgb(bd.color), dash, num(bd.width.max(0.25)), num(ax), num(ay), num(bx), num(by));
                        }
                    }
                }
            }
            let _ = CELL_PAD;
            // Lines between columns.
            for b in self.bands.iter().filter(|b| b.sep && b.sheet == k) {
                for c in 1..b.xs.len() {
                    let x = (b.xs[c - 1] + b.w + b.xs[c]) / 2.0 - px;
                    Writer::rect(&mut out, x, y(b.y1), 0.5, b.y1 - b.y0, [60, 60, 66, 255]);
                }
            }
            // Cabeçalho e rodapé: the stories read from a file, or the simple ones.
            for top_hf in [true, false] {
                if let Some((st, y0)) = self.sheet_story(k, top_hf) {
                    let mut yd = top + y0;
                    for p in &st.paras {
                        let Some(l) = self.story_lays.get(&p.id) else { continue };
                        for ln in &l.lines {
                            self.pdf_line(&mut w, &mut out, p, ln, pg.margin_left, yd + ln.y, &y);
                        }
                        yd += l.h;
                    }
                }
            }
            {
                let st = CharStyle { size: 10.0, color: [80, 80, 86, 255], family: self.base_family.clone(), ..CharStyle::default() };
                let (asc, _) = fb.metrics(&st);
                let x0 = pg.margin_left;
                let cw = pg.width - pg.margin_left - pg.margin_right;
                for (top_hf, hf, base) in [(true, &self.header, pg.margin_top / 2.0 + asc / 2.0), (false, &self.footer, ph - pg.margin_bottom / 2.0 + asc / 2.0)] {
                    if hf.is_empty() || self.simple_hf_off(k, top_hf) {
                        continue;
                    }
                    let [l, m, r] = hf.fill(k + 1, self.pages, &self.title, &self.date);
                    let by = ph - base;
                    w.text(&mut out, &st, x0, by, &l);
                    w.text(&mut out, &st, x0 + (cw - fb.measure(&st, &m)) / 2.0, by, &m);
                    w.text(&mut out, &st, x0 + cw - fb.measure(&st, &r), by, &r);
                }
            }
            // Notas no pé da folha.
            if let Some(ids) = self.page_notes.get(k).filter(|v| !v.is_empty()) {
                let total: f32 = NOTE_SEP + ids.iter().map(|id| self.note_lays.get(id).map_or(0.0, |l| l.h)).sum::<f32>();
                let mut yd = top + ph - pg.margin_bottom - total;
                let x0 = pg.margin_left;
                Writer::rect(&mut out, x0, y(yd + NOTE_SEP * 0.4), (pg.width - pg.margin_left - pg.margin_right) / 3.0, 0.5, [60, 60, 66, 255]);
                yd += NOTE_SEP;
                for id in ids {
                    if let Some(nl) = self.note_lays.get(id) {
                        for (para, lay) in &nl.paras {
                            for ln in &lay.lines {
                                self.pdf_line(&mut w, &mut out, para, ln, x0, yd + ln.y, &y);
                            }
                            yd += lay.h;
                        }
                    }
                }
            }
            // Endnotes that fall on this sheet.
            for (i, (id, ny, dx)) in self.endnotes.iter().enumerate() {
                if !on_page(*ny) {
                    continue;
                }
                let x0 = self.col_x + dx - px;
                if i == 0 {
                    Writer::rect(&mut out, x0, y(ny - NOTE_SEP), self.width / 3.0, 0.5, [60, 60, 66, 255]);
                }
                if let Some(nl) = self.note_lays.get(id) {
                    let mut yd = *ny;
                    for (para, lay) in &nl.paras {
                        for ln in &lay.lines {
                            self.pdf_line(&mut w, &mut out, para, ln, x0, yd + ln.y, &y);
                        }
                        yd += lay.h;
                    }
                }
            }
            contents.push(out);
        }
        // Objetos: 1 catálogo, 2 páginas, 3 informações, depois as fontes e as páginas.
        let mut objects: Vec<Vec<u8>> = vec![Vec::new(), Vec::new()];
        let title: String = self.title.chars().map(|c| if c == '(' || c == ')' || c == '\\' { ' ' } else { c }).collect();
        let utf16: Vec<u16> = title.encode_utf16().collect();
        let mut t_hex = String::from("FEFF");
        for u in utf16 {
            let _ = write!(t_hex, "{u:04X}");
        }
        objects.push(format!("<< /Title <{t_hex}> /Producer (Glove Writer) >>").into_bytes());
        let mut font_refs = String::new();
        for (i, f) in w.fonts.iter().enumerate() {
            let upem = f.font.units_per_em().unwrap_or(1000.0);
            let k = 1000.0 / upem;
            let base = objects.len() + 1;
            // base: Type0, base+1: CIDFont, base+2: descritor, base+3: arquivo, base+4: ToUnicode.
            let mut widths = String::new();
            for g in f.used.keys() {
                let adv = f.font.h_advance_unscaled(GlyphId(*g)) * k;
                let _ = write!(widths, "{g} [{}] ", num(adv));
            }
            let sub = if f.cff { "CIDFontType0" } else { "CIDFontType2" };
            objects.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>", f.name, base + 1, base + 4).into_bytes());
            let gidmap = if f.cff { "" } else { "/CIDToGIDMap /Identity" };
            objects.push(format!("<< /Type /Font /Subtype /{sub} /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /DW 500 /W [{widths}] {gidmap} >>", f.name, base + 2).into_bytes());
            let flags = 32 + if f.key.2 { 64 } else { 0 };
            let (asc, desc) = (f.font.ascent_unscaled() * k, f.font.descent_unscaled() * k);
            let file_key = if f.cff { "FontFile3" } else { "FontFile2" };
            objects.push(format!("<< /Type /FontDescriptor /FontName /{} /Flags {flags} /FontBBox [-600 {} 1600 {}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight 700 /StemV 80 /{file_key} {} 0 R >>", f.name, num(desc), num(asc), if f.key.2 { -12 } else { 0 }, num(asc), num(desc), base + 3).into_bytes());
            let dict = if f.cff { "/Subtype /OpenType".to_string() } else { format!("/Length1 {}", f.data.len()) };
            objects.push(stream(&dict, &f.data));
            // ToUnicode: copiar texto do PDF dá as letras certas.
            let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
            let pairs: Vec<(&u16, &char)> = f.used.iter().collect();
            for chunk in pairs.chunks(100) {
                let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
                for (g, c) in chunk {
                    let mut buf = [0u16; 2];
                    let u: String = c.encode_utf16(&mut buf).iter().map(|x| format!("{x:04X}")).collect();
                    let _ = writeln!(cmap, "<{:04X}> <{u}>", g);
                }
                cmap.push_str("endbfchar\n");
            }
            cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
            objects.push(stream("", cmap.as_bytes()));
            let _ = write!(font_refs, "/F{} {} 0 R ", i + 1, base);
        }
        // Imagens.
        let mut xobjects = String::new();
        for (i, (d, iw, ih)) in w.images.iter().enumerate() {
            let id = objects.len() + 1;
            objects.extend(image_objects(d, *iw, *ih, id));
            let _ = write!(xobjects, "/Im{} {id} 0 R ", i + 1);
        }
        let xobjects = if xobjects.is_empty() { String::new() } else { format!(" /XObject << {xobjects}>>") };
        let mut kids = Vec::new();
        for (i, c) in contents.iter().enumerate() {
            let page_id = objects.len() + 1;
            kids.push(format!("{page_id} 0 R"));
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << {font_refs}>>{xobjects} >> /Contents {} 0 R >>", num(sizes[i].0), num(sizes[i].1), page_id + 1).into_bytes());
            objects.push(stream("", c.as_bytes()));
        }
        objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
        objects[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), contents.len()).into_bytes();
        let mut pdf = assemble(objects);
        // As informações (objeto 3) no trailer.
        if let Some(pos) = pdf.windows(9).rposition(|w| w == b"/Root 1 0") {
            pdf.splice(pos..pos, b"/Info 3 0 R ".iter().copied());
        }
        pdf
    }
}

/// O documento em PDF, com as folhas como no modo página.
pub fn export_pdf(doc: &Doc, fb: &FontBook, title: &str) -> Vec<u8> {
    let mut v = DocView::new();
    v.page_mode = true;
    v.exact_only = true;
    v.title = title.to_string();
    let area = doc.sections().iter().map(|s| s.page.width).fold(0.0, f32::max) + 2.0 * super::GAP;
    v.ensure(doc, fb, area);
    v.pdf_bytes(doc, fb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::{Align, ParaStyle, Pos};
    use std::rc::Rc;

    fn sample() -> Doc {
        let mut d = Doc::from_plain("Relatório de Atividades\nEste parágrafo é justificado e tem uma nota de rodapé, para conferir o PDF.\nPrimeiro item\nSegundo item\nDepois da lista.", Rc::new(CharStyle::default()), ParaStyle::default());
        d.set_cursor(Pos::new(0, 0), false);
        d.apply_role(Role::Title);
        d.anchor = Pos::new(1, 0);
        d.cursor = Pos::new(1, 3);
        d.set_para_style(&|s| {
            s.align = Align::Justify;
            s.first_indent = 35.4;
        });
        d.set_cursor(Pos::new(1, d.paras[1].text.len()), false);
        d.insert_note("Fonte: Glove, 2026.");
        d.anchor = Pos::new(2, 0);
        d.cursor = Pos::new(3, 0);
        d.set_list(Some(false));
        let n = d.paras.len();
        d.set_cursor(Pos::new(n - 1, d.paras[n - 1].text.len()), false);
        crate::table::insert(&mut d, 2, 2);
        let f = d.cursor.p;
        for (i, t) in ["Mês", "Horas", "Março", "120"].iter().enumerate() {
            d.set_cursor(Pos::new(f + i, 0), false);
            d.insert_text(t);
        }
        d.footer.center = "Página {página} de {páginas}".into();
        d.header.right = "Glove".into();
        // Uma imagem com transparência depois da tabela.
        let mut pm = glove_ui::paint::Pixmap::new(60, 30).unwrap();
        pm.fill(glove_ui::paint::Color::from_rgba8(30, 90, 200, 128));
        let img = crate::rich::Image::from_bytes(pm.encode_png().unwrap()).unwrap();
        let end = d.end();
        d.set_cursor(end, false);
        d.insert_image(img);
        d
    }

    #[test]
    fn pdf_valido() {
        let fb = FontBook::new();
        let pdf = export_pdf(&sample(), &fb, "Teste");
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.starts_with("%PDF-1.6"));
        assert!(s.contains("/FontFile"));
        assert!(s.contains("/XObject << /Im1") && s.contains("/SMask"));
        assert!(s.trim_end().ends_with("%%EOF"));
    }

    /// Manual: grava o PDF de exemplo em $PDF_OUT.
    #[test]
    #[ignore]
    fn gravar_pdf() {
        let Some(out) = std::env::var_os("PDF_OUT") else { return };
        let fb = FontBook::new();
        std::fs::write(out, export_pdf(&sample(), &fb, "Relatório")).unwrap();
    }
}
