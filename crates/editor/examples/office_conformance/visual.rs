//! The visual judge (pages as images, compared pixel by pixel with a tolerance) and the
//! pagination judge (page count, and the first and last word of every page).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Pages are rendered at this resolution: enough to see a moved line, cheap for 100 pages.
const DPI: &str = "60";
/// Colour tolerance per pixel (anti-aliasing and font hinting differences are not changes).
const FUZZ: &str = "10%";
/// A page passes when at most this share of its pixels differ.
pub const PAGE_LIMIT: f64 = 0.01;

/// Each page of `pdf` as a PNG, named `<prefix>-<n>.png`, in page order.
pub fn rasterize(pdf: &Path, prefix: &Path) -> Result<Vec<PathBuf>, String> {
    if let Some(d) = prefix.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let ok = Command::new("nice").args(["-n", "19", "pdftoppm", "-r", DPI, "-png"]).arg(pdf).arg(prefix).status().map_err(|e| format!("pdftoppm: {e}"))?.success();
    if !ok {
        return Err(format!("pdftoppm could not read {}", pdf.display()));
    }
    let dir = prefix.parent().unwrap_or(Path::new("."));
    let stem = prefix.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut pages: Vec<(u32, PathBuf)> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let n = name.strip_prefix(&format!("{stem}-"))?.strip_suffix(".png")?.parse().ok()?;
            Some((n, e.path()))
        })
        .collect();
    pages.sort();
    Ok(pages.into_iter().map(|p| p.1).collect())
}

fn size(png: &Path) -> Option<(u64, u64)> {
    let out = Command::new("identify").args(["-format", "%w %h"]).arg(png).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let mut it = s.split_whitespace().map(|v| v.parse().ok());
    Some((it.next()??, it.next()??))
}

/// The share (0–1) of differing pixels between two page images; pages of different sizes count
/// as entirely different. Writes the difference image to `diff`.
pub fn page_diff(a: &Path, b: &Path, diff: &Path) -> Result<f64, String> {
    let (sa, sb) = (size(a).ok_or("unreadable page image")?, size(b).ok_or("unreadable page image")?);
    if sa != sb {
        return Ok(1.0);
    }
    let out = Command::new("nice").args(["-n", "19", "compare", "-metric", "AE", "-fuzz", FUZZ]).arg(a).arg(b).arg(diff).output().map_err(|e| format!("compare: {e}"))?;
    let pixels = ae_pixels(&String::from_utf8_lossy(&out.stderr)).ok_or_else(|| format!("compare: {}", String::from_utf8_lossy(&out.stderr).trim()))?;
    Ok(pixels / (sa.0 * sa.1) as f64)
}

/// The pixel count in ImageMagick's AE output: `1234`, `1.2e+06` or `1234 (0.0188)`.
pub fn ae_pixels(s: &str) -> Option<f64> {
    s.split_whitespace().next()?.parse().ok()
}

/// The visual result of one document: page counts and each page's difference.
#[derive(Debug, Clone, Default)]
pub struct Visual {
    pub pages_a: usize,
    pub pages_b: usize,
    pub diffs: Vec<f64>,
    /// (original page, saved page, difference image) of the pages that fail, worst first.
    pub failing: Vec<(PathBuf, PathBuf, PathBuf, f64)>,
}

impl Visual {
    pub fn pass(&self) -> bool {
        self.pages_a == self.pages_b && self.diffs.iter().all(|d| *d <= PAGE_LIMIT)
    }
    pub fn worst(&self) -> f64 {
        if self.pages_a != self.pages_b {
            return 1.0;
        }
        self.diffs.iter().copied().fold(0.0, f64::max)
    }
}

/// Renders both PDFs into `work` and compares them page by page.
pub fn judge(a: &Path, b: &Path, work: &Path) -> Result<Visual, String> {
    let pa = rasterize(a, &work.join("a"))?;
    let pb = rasterize(b, &work.join("b"))?;
    let mut v = Visual { pages_a: pa.len(), pages_b: pb.len(), ..Default::default() };
    for (i, (x, y)) in pa.iter().zip(&pb).enumerate() {
        let diff = work.join(format!("diff-{}.png", i + 1));
        let d = page_diff(x, y, &diff)?;
        v.diffs.push(d);
        if d > PAGE_LIMIT {
            v.failing.push((x.clone(), y.clone(), diff, d));
        }
    }
    // Pages only one side has: shown next to nothing.
    for x in pa.iter().skip(pb.len()) {
        v.failing.push((x.clone(), PathBuf::new(), PathBuf::new(), 1.0));
    }
    for y in pb.iter().skip(pa.len()) {
        v.failing.push((PathBuf::new(), y.clone(), PathBuf::new(), 1.0));
    }
    v.failing.sort_by(|p, q| q.3.total_cmp(&p.3));
    Ok(v)
}

// ---------------------------------------------------------------------------------------------

/// The first and last word of each page of a PDF, by `pdftotext -bbox-layout`.
pub fn page_words(pdf: &Path) -> Result<Vec<(String, String)>, String> {
    let out = Command::new("pdftotext").args(["-bbox-layout"]).arg(pdf).arg("-").output().map_err(|e| format!("pdftotext: {e}"))?;
    if !out.status.success() {
        return Err(format!("pdftotext could not read {}", pdf.display()));
    }
    Ok(words_of(&String::from_utf8_lossy(&out.stdout)))
}

pub fn words_of(html: &str) -> Vec<(String, String)> {
    html.split("<page ")
        .skip(1)
        .map(|page| {
            let words: Vec<String> = page
                .split("<word ")
                .skip(1)
                .filter_map(|w| {
                    let start = w.find('>')? + 1;
                    let end = w.find("</word>")?;
                    Some(unescape(&w[start..end]))
                })
                .collect();
            (words.first().cloned().unwrap_or_default(), words.last().cloned().unwrap_or_default())
        })
        .collect()
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

#[derive(Debug, Clone, Default)]
pub struct Pagination {
    pub pages_editor: usize,
    pub pages_reference: usize,
    /// Pages that begin and end with the same words.
    pub matching: usize,
    /// The first page that differs: (page, editor's words, reference words).
    pub first_miss: Option<(usize, (String, String), (String, String))>,
}

impl Pagination {
    pub fn pass(&self) -> bool {
        self.pages_editor == self.pages_reference && self.matching == self.pages_reference
    }
}

pub fn paginate(editor: &Path, reference: &Path) -> Result<Pagination, String> {
    Ok(compare_words(&page_words(editor)?, &page_words(reference)?))
}

pub fn compare_words(e: &[(String, String)], r: &[(String, String)]) -> Pagination {
    let mut p = Pagination { pages_editor: e.len(), pages_reference: r.len(), ..Default::default() };
    for (i, (x, y)) in e.iter().zip(r).enumerate() {
        if x == y {
            p.matching += 1;
        } else if p.first_miss.is_none() {
            p.first_miss = Some((i + 1, x.clone(), y.clone()));
        }
    }
    if p.first_miss.is_none() && e.len() != r.len() {
        let i = e.len().min(r.len());
        p.first_miss = Some((i + 1, e.get(i).cloned().unwrap_or_default(), r.get(i).cloned().unwrap_or_default()));
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imagemagick_counts() {
        assert_eq!(ae_pixels("1234"), Some(1234.0));
        assert_eq!(ae_pixels("1.5e+06"), Some(1_500_000.0));
        assert_eq!(ae_pixels("88 (0.0013)"), Some(88.0));
        assert_eq!(ae_pixels("compare: image widths or heights differ"), None);
    }

    #[test]
    fn page_words_from_bbox() {
        let html = r#"<doc><page width="595"><flow><block><line><word xMin="1">Olá</word><word xMin="2">mundo</word></line></block></flow></page>
<page width="595"><flow><block><line><word xMin="1">A&amp;B</word></line></block></flow></page></doc>"#;
        assert_eq!(words_of(html), vec![("Olá".into(), "mundo".into()), ("A&B".into(), "A&B".into())]);
    }

    #[test]
    fn pagination_rules() {
        let a = vec![("a".to_string(), "b".to_string()), ("c".into(), "d".into())];
        assert!(compare_words(&a, &a).pass());
        let mut b = a.clone();
        b[1].1 = "x".into();
        let p = compare_words(&a, &b);
        assert!(!p.pass());
        assert_eq!((p.matching, p.first_miss.as_ref().unwrap().0), (1, 2));
        let p = compare_words(&a[..1], &a);
        assert!(!p.pass() && p.first_miss.unwrap().0 == 2);
    }
}
