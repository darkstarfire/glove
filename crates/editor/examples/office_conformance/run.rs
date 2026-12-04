//! `run`: every document (own fixtures and corpus) opened and saved by the Editor, then judged:
//! validators on the saved file, semantic round trip, LibreOffice's look of both, and the
//! Editor's pagination against LibreOffice's. Ends with the report.
//!
//! Mode "baseline" measures what the Editor has before native ODT/DOCX: LibreOffice turns the
//! original into RTF, the Editor opens and saves that RTF and draws its PDF from it, and
//! LibreOffice turns the saved RTF back into the original format.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use glove_edit::conformance;

use crate::report::{self, DocResult, Set};
use crate::tools::{self, OdfLevel};
use crate::{corpus, fixtures, semantic, soffice, visual};

pub struct Opts {
    pub own: bool,
    pub corpus: bool,
    pub only: Option<String>,
    pub limit: Option<usize>,
    pub jobs: usize,
    pub check_originals: bool,
    /// Native mode: the Editor opens and saves this format itself (`odt`; `docx` from
    /// group 6). Without it, the baseline through RTF.
    pub format: Option<String>,
    /// Between formats: each document saved in the other format (task 7.2).
    pub cross: bool,
}

impl Opts {
    pub fn parse(args: &[String]) -> Result<Opts, String> {
        let mut o = Opts { own: false, corpus: false, only: None, limit: None, jobs: 4, check_originals: true, format: None, cross: false };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--own" => o.own = true,
                "--corpus" => o.corpus = true,
                "--only" => o.only = Some(it.next().ok_or("--only needs a text")?.clone()),
                "--limit" => o.limit = Some(it.next().and_then(|v| v.parse().ok()).ok_or("--limit needs a number")?),
                "--jobs" => o.jobs = it.next().and_then(|v| v.parse().ok()).ok_or("--jobs needs a number")?,
                "--no-original-check" => o.check_originals = false,
                "--cross" => o.cross = true,
                "--format" => {
                    let f = it.next().ok_or("--format needs odt or docx")?.to_lowercase();
                    if f != "odt" && f != "docx" {
                        return Err(format!("unknown format {f}"));
                    }
                    o.format = Some(f);
                }
                other => return Err(format!("unknown option {other}")),
            }
        }
        if !o.own && !o.corpus {
            o.own = true;
            o.corpus = true;
        }
        // The original's errors say nothing of a file in another format.
        if o.cross {
            o.check_originals = false;
        }
        Ok(o)
    }
}

struct Entry {
    id: String,
    set: Set,
    path: PathBuf,
    format: String,
    tags: Vec<String>,
}

fn entries(o: &Opts) -> (Vec<Entry>, Vec<String>) {
    let mut v = Vec::new();
    let mut missing = Vec::new();
    if o.own {
        for p in fixtures::generated() {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            // "09-table-merged" → feature "table-merged".
            let feature = stem.split_once('-').map_or(stem.clone(), |(_, f)| f.to_string());
            let format = p.extension().unwrap_or_default().to_string_lossy().into_owned();
            v.push(Entry { id: format!("own/{name}"), set: Set::Own, path: p, format, tags: vec![feature] });
        }
    }
    if o.corpus {
        match corpus::load(&corpus::list_path()) {
            Ok(c) => {
                let dir = corpus::dir();
                for d in c.doc {
                    let path = d.path_in(&dir);
                    if !path.is_file() {
                        missing.push(d.id.clone());
                        continue;
                    }
                    v.push(Entry { format: d.ext().to_string(), id: d.id, set: Set::Corpus, path, tags: d.tags });
                }
            }
            Err(e) => missing.push(e),
        }
    }
    if let Some(s) = &o.only {
        v.retain(|e| e.id.contains(s.as_str()));
    }
    if let Some(f) = &o.format {
        v.retain(|e| &e.format == f);
    }
    if let Some(n) = o.limit {
        v.truncate(n);
    }
    (v, missing)
}

/// Runs `f` over `items` on `jobs` threads, keeping the order.
fn par_map<T: Sync, R: Send>(items: &[T], jobs: usize, f: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(t) = items.get(i) else { break };
                let r = f(i, t);
                out.lock().unwrap()[i] = Some(r);
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(|r| r.expect("every item done")).collect()
}

fn filter_for(format: &str) -> &'static str {
    if format == "docx" { "docx:MS Word 2007 XML" } else { "odt" }
}

fn stage(msg: &str) {
    eprintln!("[{}] {msg}", chrono_now());
}

fn chrono_now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
}

pub fn run(args: &[String]) -> i32 {
    let o = match Opts::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error   {e}");
            return 2;
        }
    };
    let (docs, missing) = entries(&o);
    if !missing.is_empty() {
        eprintln!("note    {} corpus documents are not in the cache (run `fetch`): left out", missing.len());
    }
    if docs.is_empty() {
        eprintln!("error   no documents");
        return 2;
    }
    let out = report::out_dir();
    let work = out.join("work");
    let _ = std::fs::remove_dir_all(&work);
    let _ = std::fs::remove_dir_all(out.join("pages"));
    // Staged under unique short names: LibreOffice names its output after the input's stem.
    let stem = |i: usize| format!("d{i:04}");
    let mut staged = Vec::new();
    for (i, d) in docs.iter().enumerate() {
        let p = work.join("in").join(format!("{}.{}", stem(i), d.format));
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        if std::os::unix::fs::symlink(&d.path, &p).is_err() {
            let _ = std::fs::copy(&d.path, &p);
        }
        staged.push(p);
    }
    let mut results: Vec<DocResult> = docs.iter().map(|d| DocResult::new(&d.id, d.set, &d.format, &d.tags)).collect();
    let n = docs.len();

    let fonts = conformance::Fonts::new();
    let mut ed_pdf: Vec<Option<PathBuf>> = vec![None; n];
    let mut saved: Vec<Option<PathBuf>> = vec![None; n];
    let other = |f: &str| if f == "docx" { "odt" } else { "docx" };
    if o.cross {
        stage("the Editor opens each document and saves it in the other format");
        let _ = std::fs::create_dir_all(work.join("saved"));
        for i in 0..n {
            let Ok(bytes) = std::fs::read(&docs[i].path) else { continue };
            let from = docs[i].format.clone();
            results[i].format = format!("{from}→{}", other(&from));
            match std::panic::catch_unwind(|| conformance::cross_save(&bytes, &from)) {
                Ok(Ok(out)) => {
                    let p = work.join("saved").join(format!("{}.{}", stem(i), other(&from)));
                    if std::fs::write(&p, out).is_ok() {
                        saved[i] = Some(p);
                    }
                }
                Ok(Err(e)) => results[i].problems.push(format!("Editor could not open it: {e}")),
                Err(_) => results[i].problems.push("Editor panicked on it".into()),
            }
        }
    } else if o.format.is_some() {
        stage("the Editor opens and saves each document itself, and draws its PDF");
        let _ = std::fs::create_dir_all(work.join("saved"));
        let _ = std::fs::create_dir_all(work.join("ed"));
        for i in 0..n {
            let Ok(bytes) = std::fs::read(&docs[i].path) else { continue };
            let docx = docs[i].format == "docx";
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if docx {
                    (conformance::docx_open_save(&bytes), conformance::docx_to_pdf(&bytes, &fonts, &docs[i].id))
                } else {
                    (conformance::odt_open_save(&bytes), conformance::odt_to_pdf(&bytes, &fonts, &docs[i].id))
                }
            }));
            match r {
                Ok((Err(e), Err(_))) => results[i].problems.push(format!("Editor could not open it: {e}")),
                Ok((saved_doc, pdf)) => {
                    match saved_doc {
                        Ok((out, open, save)) => {
                            results[i].times = Some((open, save));
                            let p = work.join("saved").join(format!("{}.{}", stem(i), docs[i].format));
                            if std::fs::write(&p, out).is_ok() {
                                saved[i] = Some(p);
                            }
                        }
                        Err(e) => results[i].problems.push(format!("Editor: {e}")),
                    }
                    match pdf {
                        Ok(pdf) => {
                            let p = work.join("ed").join(format!("{}.pdf", stem(i)));
                            if std::fs::write(&p, pdf).is_ok() {
                                ed_pdf[i] = Some(p);
                            }
                        }
                        Err(e) => results[i].problems.push(format!("Editor PDF: {e}")),
                    }
                }
                Err(_) => results[i].problems.push("Editor panicked on it".into()),
            }
        }
    } else {
        stage(&format!("{n} documents: original → RTF (LibreOffice)"));
        let rtf = soffice::convert_many(&staged, "rtf", "rtf", &work.join("rtf"));

        stage("the Editor opens and saves each RTF, and draws its PDF");
        let mut ed_rtf: Vec<Option<PathBuf>> = vec![None; n];
        let _ = std::fs::create_dir_all(work.join("ed"));
        for i in 0..n {
            let Some(Ok(src)) = rtf.get(&staged[i]) else {
                results[i].problems.push("LibreOffice could not make RTF of the original".into());
                continue;
            };
            let Ok(bytes) = std::fs::read(src) else { continue };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (conformance::rtf_roundtrip(&bytes), conformance::rtf_to_pdf(&bytes, &fonts, &docs[i].id))));
            match r {
                Ok((Ok(saved), pdf)) => {
                    let p = work.join("ed").join(format!("{}.rtf", stem(i)));
                    if std::fs::write(&p, saved).is_ok() {
                        ed_rtf[i] = Some(p);
                    }
                    match pdf {
                        Ok(pdf) => {
                            let p = work.join("ed").join(format!("{}.pdf", stem(i)));
                            if std::fs::write(&p, pdf).is_ok() {
                                ed_pdf[i] = Some(p);
                            }
                        }
                        Err(e) => results[i].problems.push(format!("Editor PDF: {e}")),
                    }
                }
                Ok((Err(e), _)) => results[i].problems.push(format!("Editor could not open it: {e}")),
                Err(_) => results[i].problems.push("Editor panicked on it".into()),
            }
        }

        stage("saved RTF → original format (LibreOffice)");
        for fmt in ["docx", "odt"] {
            let group: Vec<PathBuf> = (0..n).filter(|&i| docs[i].format == fmt).filter_map(|i| ed_rtf[i].clone()).collect();
            let got = soffice::convert_many(&group, filter_for(fmt), fmt, &work.join("saved"));
            for i in 0..n {
                if let Some(src) = &ed_rtf[i] {
                    if docs[i].format == fmt {
                        match got.get(src) {
                            Some(Ok(p)) => saved[i] = Some(p.clone()),
                            Some(Err(e)) => results[i].problems.push(format!("LibreOffice could not turn the saved RTF into {fmt}: {e}")),
                            None => {}
                        }
                    }
                }
            }
        }
    }

    stage("both to flat ODT and PDF (LibreOffice)");
    let saved_list: Vec<PathBuf> = saved.iter().flatten().cloned().collect();
    let (fo_o, fo_s) = if o.cross {
        (Default::default(), Default::default())
    } else {
        (soffice::convert_many(&staged, "fodt", "fodt", &work.join("fodt-original")), soffice::convert_many(&saved_list, "fodt", "fodt", &work.join("fodt-saved")))
    };
    let pdf_o = soffice::convert_many(&staged, "pdf", "pdf", &work.join("pdf-original"));
    let pdf_s = soffice::convert_many(&saved_list, "pdf", "pdf", &work.join("pdf-saved"));

    stage("judging: validators, semantic, visual, pagination");
    let done = AtomicUsize::new(0);
    let judged = par_map(&(0..n).collect::<Vec<_>>(), o.jobs, |_, &i| {
        let mut r = results[i].clone();
        if o.check_originals {
            r.original_errors = tools::validate(&docs[i].path, OdfLevel::Extended).ok();
        }
        if let Some(s) = &saved[i] {
            // Native: what the original's program added (LibreOffice's `loext:`) is kept and
            // given back, so the saved file is judged as the original, extended conformance.
            let level = if o.format.is_some() || o.cross { OdfLevel::Extended } else { OdfLevel::Conformance };
            match tools::validate(s, level) {
                Ok(e) => r.saved_errors = Some(e),
                Err(e) => r.problems.push(format!("validator: {e}")),
            }
            if let (false, Some(Ok(a)), Some(Ok(b))) = (o.cross, fo_o.get(&staged[i]), fo_s.get(s)) {
                let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|t| semantic::normalize(&t));
                match (read(a), read(b)) {
                    (Ok(x), Ok(y)) => r.semantic = Some(semantic::compare(&x, &y)),
                    (Err(e), _) | (_, Err(e)) => r.problems.push(format!("semantic: {e}")),
                }
            }
            if let (Some(Ok(a)), Some(Ok(b))) = (pdf_o.get(&staged[i]), pdf_s.get(s)) {
                match visual::judge(a, b, &work.join("visual").join(stem(i))) {
                    Ok(v) => r.visual = Some(v),
                    Err(e) => r.problems.push(format!("visual: {e}")),
                }
            }
        }
        if let (Some(e), Some(Ok(reference))) = (&ed_pdf[i], pdf_o.get(&staged[i])) {
            match visual::paginate(e, reference) {
                Ok(p) => r.pagination = Some(p),
                Err(e) => r.problems.push(format!("pagination: {e}")),
            }
        }
        let k = done.fetch_add(1, Ordering::Relaxed) + 1;
        if k % 25 == 0 || k == n {
            eprintln!("        {k}/{n}");
        }
        r
    });
    results = judged;

    let title = "Office documents conformance";
    let mode = match &o.format {
        _ if o.cross => "between formats (the Editor opens each document and saves it in the other format, ODT ↔ DOCX; validators and LibreOffice's look)".to_string(),
        Some(f) => format!("native {} (the Editor opens and saves the file itself; saved files judged with extended conformance, as their originals)", f.to_uppercase()),
        None => "baseline (through RTF: what the Editor has before native ODT/DOCX)".to_string(),
    };
    match report::write(&results, title, &mode, &out) {
        Ok(html) => {
            println!("report  {}", html.display());
            println!("        {}", out.join("report.md").display());
        }
        Err(e) => {
            eprintln!("error   report: {e}");
            return 1;
        }
    }
    let goals = report::goals(&results);
    for g in &goals {
        println!("{}  {:<52} {:>6.1}% (target {:.0}%, {}/{})", if g.met() { "met    " } else { "NOT MET" }, g.name, g.got * 100.0, g.target * 100.0, g.count.0, g.count.1);
    }
    i32::from(goals.iter().any(|g| !g.met()))
}

/// `visual <a> <b>`: LibreOffice's look of two documents (or two PDFs) page by page, with a
/// report showing failing pages side by side.
pub fn visual_command(a: &Path, b: &Path) -> i32 {
    let out = report::out_dir().join("visual");
    let work = out.join("work");
    let _ = std::fs::remove_dir_all(&out);
    let pdf = |p: &Path, sub: &str| -> Result<PathBuf, String> {
        if p.extension().is_some_and(|e| e == "pdf") {
            return Ok(p.to_path_buf());
        }
        Ok(soffice::convert(&[p.to_path_buf()], "pdf", "pdf", &work.join(sub))?.remove(0))
    };
    let r = pdf(a, "a").and_then(|pa| pdf(b, "b").map(|pb| (pa, pb))).and_then(|(pa, pb)| visual::judge(&pa, &pb, &work.join("pages")));
    let v = match r {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error   {e}");
            return 2;
        }
    };
    println!("pages   {} vs {}; worst page differs by {:.2}%: {}", v.pages_a, v.pages_b, v.worst() * 100.0, if v.pass() { "same look" } else { "DIFFERENT" });
    let mut res = DocResult::new(&format!("{} vs {}", a.display(), b.display()), Set::Own, "", &[]);
    let pass = v.pass();
    res.visual = Some(v);
    match report::write(&[res], "Visual comparison", "visual only", &out) {
        Ok(h) => println!("report  {}", h.display()),
        Err(e) => eprintln!("error   report: {e}"),
    }
    i32::from(!pass)
}

/// `convert <in> <out>`: one document saved in the other format, as `run --cross` does.
pub fn convert_command(input: &Path, out: &Path) -> i32 {
    let from = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if from != "odt" && from != "docx" {
        eprintln!("convert: {} is not an ODT or DOCX", input.display());
        return 2;
    }
    let bytes = match std::fs::read(input) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("convert: {}: {e}", input.display());
            return 1;
        }
    };
    match conformance::cross_save(&bytes, &from).and_then(|o| std::fs::write(out, o).map_err(|e| e.to_string())) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("convert: {e}");
            1
        }
    }
}
