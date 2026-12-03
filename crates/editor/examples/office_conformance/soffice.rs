//! LibreOffice as a converter: always headless, with its own profile in the cache, so it never
//! touches (or waits on) the user's running LibreOffice, and in English, so results never depend
//! on the desktop's language.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::cache_dir;

/// `soffice.bin` itself when it can be found: a time limit then stops LibreOffice and not only
/// the launcher script, which would leave it running with the profile locked.
fn program() -> PathBuf {
    let which = Command::new("sh").arg("-c").arg("command -v soffice").output().ok();
    let path = which.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if let Ok(real) = std::fs::canonicalize(&path) {
        let bin = real.with_file_name("soffice.bin");
        if bin.is_file() {
            return bin;
        }
    }
    PathBuf::from("soffice")
}

fn run(files: &[PathBuf], filter: &str, outdir: &Path, secs: u32) -> Result<(), String> {
    let profile = cache_dir("lo-profile");
    let out = Command::new("timeout")
        .args(["-k", "10", &secs.to_string(), "nice", "-n", "19"])
        .arg(program())
        .arg(format!("-env:UserInstallation=file://{}", profile.display()))
        .args(["--headless", "--norestore", "--nologo", "--nodefault", "--nolockcheck", "--convert-to", filter, "--outdir"])
        .arg(outdir)
        .args(files)
        // English user interface: LibreOffice writes built-in style names in the UI language
        // (Table Contents becomes "Conteúdo da tabela" in DOCX under Portuguese).
        .env("LC_ALL", "C.UTF-8")
        .env("LANGUAGE", "en")
        .env("SAL_USE_VCLPLUGIN", "svp")
        .output()
        .map_err(|e| format!("soffice: {e}"))?;
    if out.status.code() == Some(124) || out.status.code() == Some(137) {
        return Err(format!("soffice took more than {secs} s"));
    }
    Ok(())
}

fn target(f: &Path, ext: &str, outdir: &Path) -> PathBuf {
    outdir.join(format!("{}.{ext}", f.file_stem().unwrap_or_default().to_string_lossy()))
}

/// Converts `files` to `filter` (e.g. `odt`, `docx:MS Word 2007 XML`, `pdf`, `fodt`) into
/// `outdir`; all or nothing. One LibreOffice start for all.
pub fn convert(files: &[PathBuf], filter: &str, ext: &str, outdir: &Path) -> Result<Vec<PathBuf>, String> {
    let got = convert_many(files, filter, ext, outdir);
    let mut done = Vec::new();
    let mut failed = Vec::new();
    for f in files {
        match got.get(f) {
            Some(Ok(p)) => done.push(p.clone()),
            Some(Err(e)) => failed.push(format!("{}: {e}", f.display())),
            None => failed.push(f.display().to_string()),
        }
    }
    if failed.is_empty() { Ok(done) } else { Err(format!("soffice did not convert {}", failed.join(", "))) }
}

/// Converts many files, in groups, with a time limit; a group that fails is retried one file at
/// a time, so one bad document never costs the others. Stems must be unique.
pub fn convert_many(files: &[PathBuf], filter: &str, ext: &str, outdir: &Path) -> HashMap<PathBuf, Result<PathBuf, String>> {
    let mut res = HashMap::new();
    if let Err(e) = std::fs::create_dir_all(outdir) {
        for f in files {
            res.insert(f.clone(), Err(e.to_string()));
        }
        return res;
    }
    for group in files.chunks(25) {
        let todo: Vec<PathBuf> = group.iter().filter(|f| !target(f, ext, outdir).is_file()).cloned().collect();
        if !todo.is_empty() {
            let _ = run(&todo, filter, outdir, 300);
        }
        for f in group {
            let t = target(f, ext, outdir);
            if t.is_file() {
                res.insert(f.clone(), Ok(t));
                continue;
            }
            let r = run(std::slice::from_ref(f), filter, outdir, 90);
            res.insert(f.clone(), match r {
                Err(e) => Err(e),
                Ok(()) if t.is_file() => Ok(t),
                Ok(()) => Err("LibreOffice could not convert it".into()),
            });
        }
    }
    res
}
