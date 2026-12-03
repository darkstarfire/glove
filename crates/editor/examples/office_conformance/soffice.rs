//! LibreOffice as a converter: always headless, with its own profile in the cache, so it never
//! touches (or waits on) the user's running LibreOffice, and in English, so results never depend
//! on the desktop's language.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::cache_dir;

/// Converts `files` to `filter` (e.g. `odt`, `docx:"MS Word 2007 XML"`, `pdf`, `fodt`) into
/// `outdir`; returns the converted files, in the same order. One LibreOffice start for all.
pub fn convert(files: &[PathBuf], filter: &str, ext: &str, outdir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    let profile = cache_dir("lo-profile");
    let out = Command::new("nice")
        .args(["-n", "19", "soffice"])
        .arg(format!("-env:UserInstallation=file://{}", profile.display()))
        .args(["--headless", "--norestore", "--convert-to", filter, "--outdir"])
        // English user interface: LibreOffice writes built-in style names in the UI language
        // (Table Contents becomes "Conteúdo da tabela" in DOCX under Portuguese).
        .env("LC_ALL", "C.UTF-8")
        .env("LANGUAGE", "en")
        .arg(outdir)
        .args(files)
        .output()
        .map_err(|e| format!("soffice: {e}"))?;
    let mut done = Vec::new();
    let mut missing = Vec::new();
    for f in files {
        let stem = f.file_stem().unwrap_or_default().to_string_lossy();
        let target = outdir.join(format!("{stem}.{ext}"));
        if target.is_file() {
            done.push(target);
        } else {
            missing.push(f.display().to_string());
        }
    }
    if missing.is_empty() {
        Ok(done)
    } else {
        Err(format!("soffice did not convert {}: {}", missing.join(", "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}
