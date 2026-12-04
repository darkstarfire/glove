//! As fontes do documento: cada família em normal, negrito, itálico e
//! negrito-itálico, achadas pelo fontconfig ("Helvetica" vira a Nimbus Sans,
//! "Times New Roman" a Liberation Serif…) e lidas uma vez só.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use glove_ui::paint::Fonts;

use crate::rich::CharStyle;

type Face = (String, bool, bool);

#[derive(Default)]
pub struct FontBook {
    faces: RefCell<HashMap<Face, Rc<Fonts>>>,
    /// Arquivo e índice de cada face (o PDF embute a fonte).
    files: RefCell<HashMap<Face, (std::path::PathBuf, u32)>>,
    /// (face, tamanho) → (subida, descida).
    metrics: RefCell<HashMap<(Face, u32), (f32, f32)>>,
    /// (face, size) → average width of a letter in running text (layout estimates).
    avg: RefCell<HashMap<(Face, u32), f32>>,
    /// Each face's line gap (`hhea` lineGap, or the typographic one), in ems.
    gaps: RefCell<HashMap<Face, f32>>,
}

/// Fonts with the same measures as the Office ones: a document in Calibri laid out with
/// Carlito breaks its lines and pages where Word does. The name in the document stays.
pub const METRIC_TWINS: &[(&str, &str)] = &[
    ("calibri", "Carlito"),
    ("cambria", "Caladea"),
    ("times new roman", "Liberation Serif"),
    ("times", "Liberation Serif"),
    ("arial", "Liberation Sans"),
    ("helvetica", "Liberation Sans"),
    ("arial narrow", "Liberation Sans Narrow"),
    ("courier new", "Liberation Mono"),
    ("courier", "Liberation Mono"),
];

/// The font with the same measures as `family`, if it has one.
pub fn metric_twin(family: &str) -> Option<&'static str> {
    let f = family.trim().to_lowercase();
    METRIC_TWINS.iter().find(|(name, _)| *name == f).map(|(_, twin)| *twin)
}

/// The family fc-match gives for a pattern.
fn fc_family(family: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family}", family]).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The face of `family`, or of its twin with the same measures when that is installed.
fn fc_match_twin(family: &str, bold: bool, italic: bool, truetype: bool) -> Option<(std::path::PathBuf, u32)> {
    if let Some(twin) = metric_twin(family) {
        // Only the twin itself (fc-match gives some face for any name).
        if fc_family(twin).is_some_and(|f| f.split(',').any(|n| n.trim().eq_ignore_ascii_case(twin))) {
            if let Some(m) = fc_match(twin, bold, italic, truetype) {
                return Some(m);
            }
        }
    }
    fc_match(family, bold, italic, truetype)
}

/// Arquivo e índice da face (fc-match), se houver.
fn fc_match(family: &str, bold: bool, italic: bool, truetype: bool) -> Option<(std::path::PathBuf, u32)> {
    let mut pat = family.replace([':', ','], " ");
    // Só TrueType/OpenType (as Type 1 antigas não abrem): a mais parecida que abre.
    if truetype {
        pat.push_str(":fontformat=TrueType");
    }
    if bold {
        pat.push_str(":weight=bold");
    }
    if italic {
        pat.push_str(":slant=italic");
    }
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", &pat]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let mut it = s.lines();
    let file = std::path::PathBuf::from(it.next()?.trim());
    let index = it.next().and_then(|i| i.trim().parse().ok()).unwrap_or(0);
    file.is_file().then_some((file, index))
}

impl FontBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tamanho em que o trecho é desenhado (sobrescrito e subscrito ficam menores).
    pub fn eff_size(s: &CharStyle) -> f32 {
        if s.script != 0 { s.size * 0.66 } else { s.size }
    }

    /// A face do estilo (família, negrito, itálico).
    pub fn face(&self, s: &CharStyle) -> Rc<Fonts> {
        let key = (s.family.clone(), s.bold, s.italic);
        if let Some(f) = self.faces.borrow().get(&key) {
            return f.clone();
        }
        let open = |tt: bool| fc_match_twin(&s.family, s.bold, s.italic, tt).and_then(|(p, i)| Fonts::load_file(&p, i).map(|f| (f, (p, i))));
        let found = open(false).or_else(|| open(true));
        if let Some((_, f)) = &found {
            self.files.borrow_mut().insert(key.clone(), f.clone());
        }
        let f = found
            .map(|(f, _)| f)
            .or_else(Fonts::load_document)
            .map(Rc::new)
            .unwrap_or_else(|| Rc::new(Fonts::load_system().expect("nenhuma fonte")));
        self.faces.borrow_mut().insert(key, f.clone());
        f
    }

    /// Subida e descida (acima e abaixo da linha de base) no tamanho do trecho.
    pub fn metrics(&self, s: &CharStyle) -> (f32, f32) {
        let size = Self::eff_size(s);
        let key = ((s.family.clone(), s.bold, s.italic), size.to_bits());
        if let Some(m) = self.metrics.borrow().get(&key) {
            return *m;
        }
        let (a, d, _, _) = self.face(s).v_metrics(size);
        // The font's line gap goes above the ascent, as in Word and LibreOffice (its "external
        // leading", which both add): Liberation Serif 12 pt makes lines of 13.8 pt, not 13.3.
        let m = (a + self.line_gap(s) * size, d);
        self.metrics.borrow_mut().insert(key, m);
        m
    }

    /// The line gap of the style's face, in ems (0 when the file cannot be read).
    fn line_gap(&self, s: &CharStyle) -> f32 {
        use ab_glyph::Font;
        let key = (s.family.clone(), s.bold, s.italic);
        if let Some(g) = self.gaps.borrow().get(&key) {
            return *g;
        }
        let gap = self
            .file(s)
            .and_then(|(path, index)| {
                let bytes = std::fs::read(path).ok()?;
                let f = ab_glyph::FontRef::try_from_slice_and_index(&bytes, index).ok()?;
                let upem = f.units_per_em()?;
                Some((f.line_gap_unscaled() / upem).max(0.0))
            })
            .unwrap_or(0.0);
        self.gaps.borrow_mut().insert(key, gap);
        gap
    }

    /// The average width of a letter (with the spaces) in text of this style.
    pub fn avg_char_width(&self, s: &CharStyle) -> f32 {
        let size = Self::eff_size(s);
        let key = ((s.family.clone(), s.bold, s.italic), size.to_bits());
        if let Some(w) = self.avg.borrow().get(&key) {
            return *w;
        }
        const SAMPLE: &str = "the quick brown fox jumps over a lazy dog ";
        let w = self.measure(s, SAMPLE) / SAMPLE.len() as f32;
        self.avg.borrow_mut().insert(key, w);
        w
    }

    /// Arquivo e índice da face do estilo (para embutir no PDF).
    pub fn file(&self, s: &CharStyle) -> Option<(std::path::PathBuf, u32)> {
        self.face(s);
        self.files.borrow().get(&(s.family.clone(), s.bold, s.italic)).cloned()
    }

    /// The width of the text as drawn: none when hidden, in capitals, small capitals and
    /// letter spacing as the style says.
    pub fn measure(&self, s: &CharStyle, text: &str) -> f32 {
        if s.hidden {
            return 0.0;
        }
        let size = Self::eff_size(s);
        let face = self.face(s);
        let w = if !s.caps && !s.small_caps { face.measure(text, size, false) } else { cased(s, text).iter().map(|(t, k)| face.measure(t, size * k, false)).sum() };
        w + if s.spacing != 0.0 { s.spacing * text.chars().count() as f32 } else { 0.0 }
    }

    /// Draws the text as `measure` measures it, at `x` on the baseline `base` (pixels),
    /// `z` pixels per point.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(&self, c: &mut glove_ui::paint::draw::Canvas, s: &CharStyle, text: &str, x: f32, base: f32, z: f32, color: glove_ui::paint::Color) {
        if s.hidden || text.is_empty() {
            return;
        }
        let size = Self::eff_size(s);
        let face = self.face(s);
        let mut x = x;
        for (t, k) in cased(s, text) {
            if s.spacing == 0.0 {
                face.draw(c, &t, x, base, size * k * z, false, color);
                x += face.measure(&t, size * k, false) * z;
            } else {
                // Spaced letters: one at a time.
                let mut b = [0u8; 4];
                for ch in t.chars() {
                    let one = ch.encode_utf8(&mut b);
                    face.draw(c, one, x, base, size * k * z, false, color);
                    x += (face.measure(one, size * k, false) + s.spacing) * z;
                }
            }
        }
    }
}

/// Size of small capitals against the capitals.
pub const SMALL_CAPS: f32 = 0.8;

/// The text in the case it is drawn, in pieces with the size each is drawn at (1 = the
/// style's): capitals for `caps`, and for small capitals the small letters as capitals at
/// `SMALL_CAPS`.
pub fn cased<'a>(s: &CharStyle, text: &'a str) -> Vec<(std::borrow::Cow<'a, str>, f32)> {
    use std::borrow::Cow;
    if s.caps {
        return vec![(Cow::Owned(text.to_uppercase()), 1.0)];
    }
    if !s.small_caps {
        return vec![(Cow::Borrowed(text), 1.0)];
    }
    let mut out: Vec<(Cow<str>, f32)> = Vec::new();
    for ch in text.chars() {
        let small = ch.is_lowercase();
        let piece: String = if small { ch.to_uppercase().collect() } else { ch.to_string() };
        let k = if small { SMALL_CAPS } else { 1.0 };
        match out.last_mut() {
            Some((t, lk)) if *lk == k => t.to_mut().push_str(&piece),
            _ => out.push((Cow::Owned(piece), k)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(family: &str) -> bool {
        fc_family(family).is_some_and(|f| f.split(',').any(|n| n.trim().eq_ignore_ascii_case(family)))
    }

    /// An Office font measures as its twin when the twin is installed (Calibri as Carlito,
    /// Arial as Liberation Sans…).
    #[test]
    fn office_fonts_measure_as_their_twins() {
        assert_eq!(metric_twin("Calibri"), Some("Carlito"));
        assert_eq!(metric_twin(" Times New Roman "), Some("Liberation Serif"));
        assert_eq!(metric_twin("Garamond"), None);
        let fb = FontBook::new();
        let text = "The quick brown fox jumps over the lazy dog, 0123456789.";
        let mut checked = 0;
        for (office, twin) in [("Calibri", "Carlito"), ("Cambria", "Caladea"), ("Arial", "Liberation Sans"), ("Times New Roman", "Liberation Serif"), ("Courier New", "Liberation Mono")] {
            if !installed(twin) {
                eprintln!("{twin} not installed: {office} not checked");
                continue;
            }
            for (bold, italic) in [(false, false), (true, false), (false, true)] {
                let st = |family: &str| CharStyle { family: family.into(), bold, italic, ..CharStyle::default() };
                let (a, b) = (fb.measure(&st(office), text), fb.measure(&st(twin), text));
                assert!((a - b).abs() < 0.01, "{office} {bold}/{italic}: {a} vs {twin} {b}");
            }
            checked += 1;
        }
        assert!(checked > 0, "no twin installed to check against");
    }
}
