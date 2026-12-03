//! The corpus: other projects' test documents, listed in `crates/editor/tests/corpus.toml` with a
//! fixed URL and SHA-256, downloaded once to `~/.cache/glove/docs-corpus` and never kept in git.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::tools::{cache_dir, sha256};

#[derive(Deserialize)]
pub struct Corpus {
    pub doc: Vec<Doc>,
}

#[derive(Deserialize, Clone)]
pub struct Doc {
    /// `<origin>/<suite>/<file>`: also the file's path inside the cache.
    pub id: String,
    pub url: String,
    pub license: String,
    pub sha256: String,
    pub size: u64,
    pub tags: Vec<String>,
}

/// The list in the source tree.
pub fn list_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus.toml")
}

pub fn load(path: &Path) -> Result<Corpus, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn dir() -> PathBuf {
    cache_dir("docs-corpus")
}

impl Doc {
    pub fn path_in(&self, dir: &Path) -> PathBuf {
        dir.join(&self.id)
    }

    pub fn ext(&self) -> &str {
        self.id.rsplit('.').next().unwrap_or("")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Got {
    /// Already in the cache with the right hash: no network used.
    Cached,
    Downloaded,
}

/// Makes sure `doc` is in `dir` with its recorded hash. A download whose hash differs is
/// deleted and reported; it never replaces anything.
pub fn fetch_one(doc: &Doc, dir: &Path) -> Result<Got, String> {
    let file = doc.path_in(dir);
    if file.is_file() && sha256(&file)? == doc.sha256 {
        return Ok(Got::Cached);
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = file.with_extension("part");
    let ok = Command::new("curl").args(["-sfL", "--retry", "2", "-o"]).arg(&part).arg(&doc.url).status().map_err(|e| format!("curl: {e}"))?.success();
    if !ok {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: download failed ({})", doc.id, doc.url));
    }
    let got = sha256(&part)?;
    if got != doc.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: SHA-256 does not match (expected {}, got {got}); not kept", doc.id, doc.sha256));
    }
    std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
    Ok(Got::Downloaded)
}

/// What a whole fetch did.
#[derive(Default, Debug)]
pub struct Report {
    pub cached: usize,
    pub downloaded: usize,
    pub errors: Vec<String>,
}

pub fn fetch_all(docs: &[Doc], dir: &Path, jobs: usize) -> Report {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let report = std::sync::Mutex::new(Report::default());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(doc) = docs.get(i) else { break };
                let r = fetch_one(doc, dir);
                let mut rep = report.lock().unwrap();
                match r {
                    Ok(Got::Cached) => rep.cached += 1,
                    Ok(Got::Downloaded) => rep.downloaded += 1,
                    Err(e) => rep.errors.push(e),
                }
            });
        }
    });
    let mut r = report.into_inner().unwrap();
    r.errors.sort();
    r
}

/// `fetch`: downloads what is missing. Exit code 1 when any file could not be had.
pub fn fetch() -> i32 {
    let corpus = match load(&list_path()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error   {e}");
            return 1;
        }
    };
    let dir = dir();
    let r = fetch_all(&corpus.doc, &dir, 8);
    for e in &r.errors {
        eprintln!("error   {e}");
    }
    let bytes: u64 = corpus.doc.iter().map(|d| d.size).sum();
    println!("corpus  {} documents ({:.1} MB) in {}: {} cached, {} downloaded, {} failed", corpus.doc.len(), bytes as f64 / 1e6, dir.display(), r.cached, r.downloaded, r.errors.len());
    println!("        {}", summary(&corpus.doc));
    i32::from(!r.errors.is_empty())
}

/// Counts by format, licence and feature tag, most frequent first.
pub fn summary(docs: &[Doc]) -> String {
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for d in docs {
        *counts.entry(d.ext().to_string()).or_default() += 1;
        *counts.entry(d.license.clone()).or_default() += 1;
        for t in &d.tags {
            *counts.entry(t.clone()).or_default() += 1;
        }
    }
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-corpus-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn doc(id: &str, src: &Path, hash: &str) -> Doc {
        Doc { id: id.into(), url: format!("file://{}", src.display()), license: "MIT".into(), sha256: hash.into(), size: 5, tags: vec![] }
    }

    #[test]
    fn wrong_hash_is_refused_and_cache_works_offline() {
        let t = temp("fetch");
        let src = t.join("source.docx");
        std::fs::write(&src, b"hello").unwrap();
        let good = sha256(&src).unwrap();
        let cache = t.join("cache");
        let docs = vec![doc("a/ok.docx", &src, &good), doc("a/bad.docx", &src, &"0".repeat(64))];

        let r = fetch_all(&docs, &cache, 2);
        assert_eq!((r.downloaded, r.cached), (1, 0));
        assert_eq!(r.errors.len(), 1);
        assert!(r.errors[0].contains("a/bad.docx") && r.errors[0].contains("does not match"), "{:?}", r.errors);
        assert!(!cache.join("a/bad.docx").exists() && !cache.join("a/bad.part").exists());

        // The source gone stands for no network: the good file comes from the cache.
        std::fs::remove_file(&src).unwrap();
        let r = fetch_all(&docs[..1], &cache, 2);
        assert_eq!((r.cached, r.downloaded, r.errors.len()), (1, 0, 0));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn corpus_list_is_sound() {
        let c = load(&list_path()).unwrap();
        assert!((300..=400).contains(&c.doc.len()), "{} documents", c.doc.len());
        let total: u64 = c.doc.iter().map(|d| d.size).sum();
        assert!(total < 200_000_000, "{total} bytes");
        let mut ids = std::collections::HashSet::new();
        for d in &c.doc {
            assert!(ids.insert(&d.id), "duplicate {}", d.id);
            assert_eq!(d.sha256.len(), 64, "{}", d.id);
            assert!(d.url.starts_with("https://raw.githubusercontent.com/"), "{}", d.id);
            // Pinned to a commit, never a branch.
            assert!(d.url.split('/').nth(5).is_some_and(|c| c.len() == 40), "{}", d.id);
            assert!(!d.license.is_empty() && !d.tags.is_empty(), "{}", d.id);
            assert!(matches!(d.ext(), "docx" | "odt"), "{}", d.id);
        }
        assert!(c.doc.iter().filter(|d| d.ext() == "odt").count() >= 100);
    }
}
