//! The conformance report (spec "format-conformance"): every document's result in each judge,
//! the goals met or not, the features that fail most, and failing pages side by side. Written
//! as Markdown and HTML into `target/office-conformance/`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::visual::{Pagination, Visual};

/// Where a document came from: the goals differ (own documents must all pass).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Own,
    Corpus,
}

#[derive(Debug, Clone)]
pub struct DocResult {
    pub id: String,
    pub set: Set,
    pub format: String,
    pub tags: Vec<String>,
    /// The original's validator errors (extended conformance): listed apart, never counted.
    pub original_errors: Option<Vec<String>>,
    /// The saved file's validator errors.
    pub saved_errors: Option<Vec<String>>,
    /// Semantic differences between the original and the saved file.
    pub semantic: Option<Vec<String>>,
    pub visual: Option<Visual>,
    pub pagination: Option<Pagination>,
    /// Why a stage could not run (conversion failed, Editor refused the file…).
    pub problems: Vec<String>,
    /// How long the Editor took to open and to save it (milliseconds; native mode).
    pub times: Option<(f64, f64)>,
}

impl DocResult {
    pub fn new(id: &str, set: Set, format: &str, tags: &[String]) -> Self {
        DocResult { id: id.into(), set, format: format.into(), tags: tags.to_vec(), original_errors: None, saved_errors: None, semantic: None, visual: None, pagination: None, problems: vec![], times: None }
    }
    /// The saved file brings no validator error of its own: errors the original already had
    /// (kept with what was preserved) are not the Editor's.
    pub fn valid(&self) -> bool {
        self.new_errors().is_some_and(|e| e.is_empty())
    }
    pub fn new_errors(&self) -> Option<Vec<&String>> {
        let saved = self.saved_errors.as_ref()?;
        // The same error at another place of the same kind counts as the original's: the
        // positions (`w:r[2]`) move when runs are written otherwise.
        let strip = |e: &str| {
            let m = e.split_once("Error:").map(|(_, m)| m.trim().to_string()).unwrap_or_else(|| e.to_string());
            let mut out = String::with_capacity(m.len());
            let mut skip = false;
            for c in m.chars() {
                match c {
                    '[' => skip = true,
                    ']' if skip => skip = false,
                    _ if skip && c.is_ascii_digit() => {}
                    _ => {
                        skip = false;
                        out.push(c);
                    }
                }
            }
            out
        };
        let old: Vec<String> = self.original_errors.as_ref().map(|v| v.iter().map(|e| strip(e)).collect()).unwrap_or_default();
        Some(saved.iter().filter(|e| !old.contains(&strip(e))).collect())
    }
    pub fn equivalent(&self) -> bool {
        self.semantic.as_ref().is_some_and(|d| d.is_empty())
    }
    /// The Editor refused the original as damaged (XML that is not well formed, nesting
    /// past its limit): nothing was saved, and it is the original's fault.
    pub fn damaged(&self) -> bool {
        self.problems.iter().any(|p| p.starts_with("Editor could not open it: Damaged"))
    }
    pub fn looks_same(&self) -> bool {
        self.visual.as_ref().is_some_and(Visual::pass)
    }
    pub fn paginates(&self) -> bool {
        self.pagination.as_ref().is_some_and(Pagination::pass)
    }
    pub fn all_pass(&self) -> bool {
        if self.cross() {
            return self.valid() && self.looks_same();
        }
        self.valid() && self.equivalent() && self.looks_same() && self.paginates()
    }
    /// Saved in the other format (`docx→odt`): judged by the validators and the look only.
    pub fn cross(&self) -> bool {
        self.format.contains('→')
    }
}

/// One goal of the spec and how far it is.
pub struct Goal {
    pub name: &'static str,
    pub target: f64,
    pub got: f64,
    pub count: (usize, usize),
}

impl Goal {
    pub fn met(&self) -> bool {
        self.count.1 > 0 && self.got + 1e-9 >= self.target
    }
}

fn share(rs: &[&DocResult], ok: impl Fn(&DocResult) -> bool) -> (f64, (usize, usize)) {
    let n = rs.len();
    let k = rs.iter().filter(|r| ok(r)).count();
    (if n == 0 { 0.0 } else { k as f64 / n as f64 }, (k, n))
}

pub fn goals(results: &[DocResult]) -> Vec<Goal> {
    // Damaged originals (nothing was saved; the original's fault) are listed in the table but
    // not counted.
    let own: Vec<&DocResult> = results.iter().filter(|r| r.set == Set::Own && !r.damaged()).collect();
    let corpus: Vec<&DocResult> = results.iter().filter(|r| r.set == Set::Corpus && !r.damaged()).collect();
    let all: Vec<&DocResult> = results.iter().filter(|r| !r.damaged()).collect();
    let mut g = Vec::new();
    let mut add = |name, target, rs: &[&DocResult], f: fn(&DocResult) -> bool| {
        if rs.is_empty() {
            return;
        }
        let (got, count) = share(rs, f);
        g.push(Goal { name, target, got, count });
    };
    if all.iter().any(|r| r.cross()) {
        add("Validators, between formats", 1.0, &all, DocResult::valid);
        add("Same look between formats (≤1% pixels per page)", 0.90, &all, DocResult::looks_same);
        return g;
    }
    add("Validators, own documents", 1.0, &own, DocResult::valid);
    add("Validators, corpus", 1.0, &corpus, DocResult::valid);
    add("Round trip equivalent, own documents", 1.0, &own, DocResult::equivalent);
    add("Round trip equivalent, corpus", 0.98, &corpus, DocResult::equivalent);
    add("Same look in LibreOffice (≤1% pixels per page)", 0.95, &all, DocResult::looks_same);
    add("Editor paginates like LibreOffice", 0.90, &all, DocResult::paginates);
    // The long document: opened in 2 s and saved in 1 s.
    let long: Vec<&DocResult> = results.iter().filter(|r| r.times.is_some() && r.tags.iter().any(|t| t.starts_with("long-100"))).collect();
    if !long.is_empty() {
        add("100 pages open in 2 s or less", 1.0, &long, |r| r.times.is_some_and(|t| t.0 <= 2000.0));
        add("100 pages save in 1 s or less", 1.0, &long, |r| r.times.is_some_and(|t| t.1 <= 1000.0));
    }
    g
}

/// Failures per feature tag: (tag, documents with the tag, failing ones), worst first.
pub fn by_feature(results: &[DocResult]) -> Vec<(String, usize, usize)> {
    let mut m: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for r in results {
        for t in &r.tags {
            let e = m.entry(t).or_default();
            e.0 += 1;
            if !r.all_pass() {
                e.1 += 1;
            }
        }
    }
    let mut v: Vec<(String, usize, usize)> = m.into_iter().map(|(t, (n, f))| (t.to_string(), n, f)).collect();
    v.sort_by(|a, b| (b.2 as f64 / b.1.max(1) as f64).total_cmp(&(a.2 as f64 / a.1.max(1) as f64)).then(a.0.cmp(&b.0)));
    v
}

pub fn out_dir() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let dir = target.join("office-conformance");
    let _ = std::fs::create_dir_all(&dir);
    std::fs::canonicalize(&dir).unwrap_or(dir)
}

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

fn mark(b: Option<bool>) -> &'static str {
    match b {
        Some(true) => "ok",
        Some(false) => "FAIL",
        None => "—",
    }
}

/// Up to this many failing pages per document are copied next to the report.
const SIDE_PAGES: usize = 3;

/// Writes `report.md` and `report.html` (and the page images) into `dir`; returns the HTML path.
pub fn write(results: &[DocResult], title: &str, mode: &str, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir.join("pages")).map_err(|e| e.to_string())?;
    let goals = goals(results);
    let features = by_feature(results);

    // Copy the failing pages so the report stands alone.
    let mut sides: BTreeMap<String, Vec<(String, String, String, f64)>> = BTreeMap::new();
    for (k, r) in results.iter().enumerate() {
        let Some(v) = &r.visual else { continue };
        for (i, (a, b, d, share)) in v.failing.iter().take(SIDE_PAGES).enumerate() {
            let copy = |p: &PathBuf, tag: &str| -> String {
                if p.as_os_str().is_empty() || !p.is_file() {
                    return String::new();
                }
                let name = format!("pages/{k:04}-{i}-{tag}.png");
                let _ = std::fs::copy(p, dir.join(&name));
                name
            };
            sides.entry(r.id.clone()).or_default().push((copy(a, "original"), copy(b, "saved"), copy(d, "diff"), *share));
        }
    }

    // ---- Markdown
    let mut md = String::new();
    let _ = writeln!(md, "# {title}\n\nMode: {mode}. Documents: {}.\n\n## Goals\n\n| Goal | Target | Result | Documents | Met |\n|---|---|---|---|---|", results.len());
    for g in &goals {
        let _ = writeln!(md, "| {} | {} | {} | {}/{} | {} |", g.name, pct(g.target), pct(g.got), g.count.0, g.count.1, if g.met() { "yes" } else { "no" });
    }
    let cross = results.iter().any(DocResult::cross);
    let _ = writeln!(md, "\n## {}\n\n| Feature | Documents | Failing | Share |\n|---|---|---|---|", if cross { "Between formats: failures by feature" } else { "Failures by feature" });
    for (t, n, f) in &features {
        let _ = writeln!(md, "| {t} | {n} | {f} | {} |", pct(*f as f64 / (*n).max(1) as f64));
    }
    let _ = writeln!(md, "\n## Documents\n\n| Document | Format | Valid | Equivalent | Look | Pagination | Notes |\n|---|---|---|---|---|---|---|");
    for r in results {
        let look = r.visual.as_ref().map(|v| format!("{} ({} vs {} pages, worst {})", mark(Some(v.pass())), v.pages_a, v.pages_b, pct(v.worst()))).unwrap_or_else(|| "—".into());
        let pag = r.pagination.as_ref().map(|p| format!("{} ({}/{} pages, {} vs {})", mark(Some(p.pass())), p.matching, p.pages_reference, p.pages_editor, p.pages_reference)).unwrap_or_else(|| "—".into());
        let eq = r.semantic.as_ref().map(|d| if d.is_empty() { "ok".to_string() } else { format!("FAIL ({})", d.len()) }).unwrap_or_else(|| "—".into());
        let valid = r.new_errors().map(|e| if e.is_empty() { "ok".to_string() } else { format!("FAIL ({})", e.len()) }).unwrap_or_else(|| "—".into());
        let mut notes = r.problems.join("; ");
        if r.original_errors.as_ref().is_some_and(|e| !e.is_empty()) {
            if !notes.is_empty() {
                notes.push_str("; ");
            }
            notes.push_str(&format!("original has {} validator errors", r.original_errors.as_ref().unwrap().len()));
        }
        let _ = writeln!(md, "| {} | {} | {valid} | {eq} | {look} | {pag} | {} |", r.id, r.format, notes.replace('|', "\\|"));
    }
    let _ = writeln!(md, "\n## Details of failures\n");
    for r in results.iter().filter(|r| !r.all_pass()) {
        let _ = writeln!(md, "### {}\n", r.id);
        for p in &r.problems {
            let _ = writeln!(md, "- problem: {p}");
        }
        if let Some(e) = r.new_errors().filter(|e| !e.is_empty()) {
            let _ = writeln!(md, "- validator, errors the original does not have ({}):", e.len());
            for l in e.iter().take(10) {
                let _ = writeln!(md, "  - `{}`", l.replace('`', "'"));
            }
        }
        if let Some(d) = r.semantic.as_ref().filter(|d| !d.is_empty()) {
            let _ = writeln!(md, "- semantic differences ({}):", d.len());
            for l in d.iter().take(15) {
                let _ = writeln!(md, "  - `{}`", l.chars().take(300).collect::<String>().replace('`', "'"));
            }
        }
        if let Some(p) = r.pagination.as_ref().and_then(|p| p.first_miss.as_ref()) {
            let _ = writeln!(md, "- pagination: page {} starts/ends with {:?} in the Editor, {:?} in LibreOffice", p.0, p.1, p.2);
        }
        for (a, b, d, s) in sides.get(&r.id).into_iter().flatten() {
            let _ = writeln!(md, "- page differs by {}: [original]({a}) · [saved]({b}) · [difference]({d})", pct(*s));
        }
        md.push('\n');
    }
    std::fs::write(dir.join("report.md"), &md).map_err(|e| e.to_string())?;

    // ---- HTML
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut h = String::new();
    let _ = write!(
        h,
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title><style>
body{{font:14px/1.45 system-ui,sans-serif;margin:24px auto;max-width:1200px;padding:0 16px;color:#222}}
table{{border-collapse:collapse;margin:8px 0 20px}}td,th{{border:1px solid #ccc;padding:3px 8px;text-align:left;vertical-align:top}}
th{{background:#f2f2f2}}.ok{{color:#176c2c}}.fail{{color:#b3261e;font-weight:600}}code{{font-size:12px}}
.sides{{display:flex;gap:8px;flex-wrap:wrap}}.sides figure{{margin:0}}.sides img{{max-width:360px;border:1px solid #bbb}}
details{{margin:6px 0}}summary{{cursor:pointer}}</style></head><body><h1>{}</h1><p>Mode: {}. Documents: {}.</p>",
        esc(title),
        esc(title),
        esc(mode),
        results.len()
    );
    h.push_str("<h2>Goals</h2><table><tr><th>Goal</th><th>Target</th><th>Result</th><th>Documents</th><th>Met</th></tr>");
    for g in &goals {
        let _ = write!(h, "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}/{}</td><td class=\"{}\">{}</td></tr>", g.name, pct(g.target), pct(g.got), g.count.0, g.count.1, if g.met() { "ok" } else { "fail" }, if g.met() { "yes" } else { "no" });
    }
    h.push_str("</table><h2>Failures by feature</h2><table><tr><th>Feature</th><th>Documents</th><th>Failing</th><th>Share</th></tr>");
    for (t, n, f) in &features {
        let _ = write!(h, "<tr><td>{}</td><td>{n}</td><td>{f}</td><td>{}</td></tr>", esc(t), pct(*f as f64 / (*n).max(1) as f64));
    }
    h.push_str("</table><h2>Documents</h2><table><tr><th>Document</th><th>Format</th><th>Valid</th><th>Equivalent</th><th>Look</th><th>Pagination</th></tr>");
    let cell = |b: Option<bool>| format!("<td class=\"{}\">{}</td>", if b == Some(false) { "fail" } else { "ok" }, mark(b));
    for r in results {
        let _ = write!(
            h,
            "<tr><td><a href=\"#d{}\">{}</a></td><td>{}</td>{}{}{}{}</tr>",
            fnv(&r.id),
            esc(&r.id),
            r.format,
            cell(r.new_errors().map(|e| e.is_empty())),
            cell(r.semantic.as_ref().map(|e| e.is_empty())),
            cell(r.visual.as_ref().map(Visual::pass)),
            cell(r.pagination.as_ref().map(Pagination::pass))
        );
    }
    h.push_str("</table><h2>Details of failures</h2>");
    for r in results.iter().filter(|r| !r.all_pass()) {
        let _ = write!(h, "<h3 id=\"d{}\">{}</h3><ul>", fnv(&r.id), esc(&r.id));
        for p in &r.problems {
            let _ = write!(h, "<li>problem: {}</li>", esc(p));
        }
        if let Some(e) = r.new_errors().filter(|e| !e.is_empty()) {
            let _ = write!(h, "<li><details><summary>validator: {} errors the original does not have</summary><ul>", e.len());
            for l in e.iter().take(30) {
                let _ = write!(h, "<li><code>{}</code></li>", esc(l));
            }
            h.push_str("</ul></details></li>");
        }
        if let Some(d) = r.semantic.as_ref().filter(|d| !d.is_empty()) {
            let _ = write!(h, "<li><details><summary>semantic: {} differences</summary><ul>", d.len());
            for l in d.iter().take(60) {
                let _ = write!(h, "<li><code>{}</code></li>", esc(&l.chars().take(600).collect::<String>()));
            }
            h.push_str("</ul></details></li>");
        }
        if let Some(p) = r.pagination.as_ref().and_then(|p| p.first_miss.as_ref()) {
            let _ = write!(h, "<li>pagination: page {} is {} in the Editor, {} in LibreOffice</li>", p.0, esc(&format!("{:?}", p.1)), esc(&format!("{:?}", p.2)));
        }
        h.push_str("</ul>");
        for (a, b, d, s) in sides.get(&r.id).into_iter().flatten() {
            let img = |p: &str, cap: &str| if p.is_empty() { format!("<figure><figcaption>{cap}: none</figcaption></figure>") } else { format!("<figure><img src=\"{p}\" alt=\"{cap}\"><figcaption>{cap}</figcaption></figure>") };
            let _ = write!(h, "<p>Page differs by {}:</p><div class=\"sides\">{}{}{}</div>", pct(*s), img(a, "original"), img(b, "saved"), img(d, "difference"));
        }
    }
    h.push_str("</body></html>\n");
    let html = dir.join("report.html");
    std::fs::write(&html, h).map_err(|e| e.to_string())?;
    Ok(html)
}

fn fnv(s: &str) -> u32 {
    let mut x: u32 = 0x811c9dc5;
    for b in s.bytes() {
        x ^= u32::from(b);
        x = x.wrapping_mul(0x01000193);
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing(id: &str, set: Set) -> DocResult {
        let mut r = DocResult::new(id, set, "docx", &["table".into()]);
        r.saved_errors = Some(vec![]);
        r.semantic = Some(vec![]);
        r.visual = Some(Visual { pages_a: 1, pages_b: 1, diffs: vec![0.0], failing: vec![] });
        r.pagination = Some(Pagination { pages_editor: 1, pages_reference: 1, matching: 1, first_miss: None });
        r
    }

    #[test]
    fn goals_and_features() {
        let mut bad = passing("c/2", Set::Corpus);
        bad.semantic = Some(vec!["text changed".into()]);
        bad.tags = vec!["list".into()];
        let rs = vec![passing("own/1", Set::Own), passing("c/1", Set::Corpus), bad];
        let g = goals(&rs);
        let eq = g.iter().find(|g| g.name == "Round trip equivalent, corpus").unwrap();
        assert_eq!(eq.count, (1, 2));
        assert!(!eq.met());
        assert!(g.iter().find(|g| g.name == "Round trip equivalent, own documents").unwrap().met());
        assert_eq!(by_feature(&rs)[0], ("list".to_string(), 1, 1));
    }
}
