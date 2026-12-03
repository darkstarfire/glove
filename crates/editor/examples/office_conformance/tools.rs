//! The external tools: the validators (downloaded, pinned) and the ones the system already has
//! (LibreOffice, poppler, ImageMagick, Java).

use std::path::{Path, PathBuf};
use std::process::Command;

/// A tool downloaded to the cache: where from, its hash, and what to run once in place.
struct Download {
    name: &'static str,
    version: &'static str,
    url: &'static str,
    sha256: &'static str,
    /// The file it is saved as, inside the tool's folder.
    file: &'static str,
    /// A zip to unpack after checking the hash.
    unzip: bool,
}

const ODF_VALIDATOR: Download = Download {
    name: "odfvalidator",
    version: "0.13.0",
    url: "https://repo1.maven.org/maven2/org/odftoolkit/odfvalidator/0.13.0/odfvalidator-0.13.0-jar-with-dependencies.jar",
    sha256: "5684feec5cbdcd5783998978c096ac9ccea53a454e2d6ae803ce482d2336d1dc",
    file: "odfvalidator.jar",
    unzip: false,
};

const OOXML_VALIDATOR: Download = Download {
    name: "ooxml-validator",
    version: "2.1.6",
    url: "https://github.com/mikeebowen/OOXML-Validator/releases/download/v2.1.6/linux-x64.zip",
    sha256: "e1dcebba46b937a68831ec194f5a67e7312a300902678254c3b463dcff5cf499",
    file: "linux-x64.zip",
    unzip: true,
};

/// The Open XML SDK file format the DOCX files are checked against (spec: Office 2019 or later).
const OOXML_FORMAT: &str = "Office2019";

/// `~/.cache/glove/<sub>` (or under `$XDG_CACHE_HOME`).
pub fn cache_dir(sub: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"));
    base.join("glove").join(sub)
}

fn tool_dir(d: &Download) -> PathBuf {
    cache_dir("tools").join(d.name).join(d.version)
}

/// SHA-256 of a file, by `sha256sum` (coreutils, always there).
pub fn sha256(path: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum").arg(path).output().map_err(|e| format!("sha256sum: {e}"))?;
    if !out.status.success() {
        return Err(format!("sha256sum failed on {}", path.display()));
    }
    String::from_utf8_lossy(&out.stdout).split_whitespace().next().map(str::to_string).ok_or_else(|| "sha256sum: no output".into())
}

/// Downloads `d` unless it is already in place with the right hash. A wrong hash is never kept.
fn fetch(d: &Download) -> Result<PathBuf, String> {
    let dir = tool_dir(d);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(d.file);
    if file.is_file() && sha256(&file)? == d.sha256 {
        return Ok(dir);
    }
    let part = dir.join(format!("{}.part", d.file));
    let ok = Command::new("curl").args(["-sfL", "--retry", "2", "-o"]).arg(&part).arg(d.url).status().map_err(|e| format!("curl: {e}"))?.success();
    if !ok {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: download failed ({})", d.name, d.url));
    }
    let got = sha256(&part)?;
    if got != d.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: SHA-256 does not match (expected {}, got {got}); not kept", d.name, d.sha256));
    }
    std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
    if d.unzip {
        let ok = Command::new("unzip").args(["-qo"]).arg(&file).arg("-d").arg(&dir).status().map_err(|e| format!("unzip: {e}"))?.success();
        if !ok {
            return Err(format!("{}: unzip failed", d.name));
        }
    }
    Ok(dir)
}

fn ooxml_cli() -> PathBuf {
    tool_dir(&OOXML_VALIDATOR).join("OOXMLValidatorCLI")
}

fn odf_jar() -> PathBuf {
    tool_dir(&ODF_VALIDATOR).join(ODF_VALIDATOR.file)
}

/// `setup`: downloads both validators. Exit code 0 when both are ready.
pub fn setup() -> i32 {
    let mut code = 0;
    for d in [ODF_VALIDATOR, OOXML_VALIDATOR] {
        match fetch(&d) {
            Ok(dir) => println!("ready   {} {} in {}", d.name, d.version, dir.display()),
            Err(e) => {
                code = 1;
                eprintln!("error   {e}");
            }
        }
    }
    if code == 0 {
        // The zip keeps the executable bit, but not every unzip honours it.
        let cli = ooxml_cli();
        let _ = Command::new("chmod").arg("+x").arg(&cli).status();
    }
    code
}

/// A tool and whether it is ready, with a version line when it has one.
pub struct ToolState {
    pub name: &'static str,
    pub ready: bool,
    pub detail: String,
}

fn first_line(cmd: &mut Command) -> Option<String> {
    let out = cmd.output().ok()?;
    let text = if out.stdout.is_empty() { out.stderr } else { out.stdout };
    String::from_utf8_lossy(&text).lines().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string())
}

fn on_path(prog: &str) -> bool {
    Command::new("sh").arg("-c").arg(format!("command -v {prog} >/dev/null")).status().is_ok_and(|s| s.success())
}

pub fn states() -> Vec<ToolState> {
    let mut v = Vec::new();
    let jar = odf_jar();
    v.push(ToolState { name: "odfvalidator", ready: jar.is_file() && sha256(&jar).is_ok_and(|h| h == ODF_VALIDATOR.sha256), detail: format!("{} {}", ODF_VALIDATOR.version, jar.display()) });
    let cli = ooxml_cli();
    v.push(ToolState { name: "ooxml-validator", ready: cli.is_file(), detail: format!("{} {}", OOXML_VALIDATOR.version, cli.display()) });
    for (name, prog, arg) in [("java", "java", "-version"), ("soffice", "soffice", "--version"), ("pdftoppm", "pdftoppm", "-v"), ("pdftotext", "pdftotext", "-v"), ("compare", "compare", "-version")] {
        let ready = on_path(prog);
        let detail = if ready { first_line(Command::new(prog).arg(arg)).unwrap_or_default() } else { "not installed".into() };
        v.push(ToolState { name, ready, detail });
    }
    v
}

/// `tools`: the list; exit code 1 when something is missing.
pub fn show() -> i32 {
    let s = states();
    for t in &s {
        println!("{}  {:<16} {}", if t.ready { "ready  " } else { "MISSING" }, t.name, t.detail);
    }
    i32::from(s.iter().any(|t| !t.ready))
}

/// How strict the ODF check is: the Editor's files must meet plain conformance (no foreign
/// elements); originals made elsewhere are checked for extended conformance (LibreOffice's
/// `loext:` extensions allowed), so their own extensions are not counted against us.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OdfLevel {
    Conformance,
    Extended,
}

/// The validator's errors for `path` (empty = valid), chosen by the file's content.
pub fn validate(path: &Path, level: OdfLevel) -> Result<Vec<String>, String> {
    match sniff(path)? {
        Kind::Odt => validate_odf(path, level),
        Kind::Docx => validate_ooxml(path),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Odt,
    Docx,
}

/// ODF or OOXML, by the zip's entries (`mimetype` or `word/document.xml`), not the extension.
pub fn sniff(path: &Path) -> Result<Kind, String> {
    let out = Command::new("unzip").arg("-Z1").arg(path).output().map_err(|e| format!("unzip: {e}"))?;
    if !out.status.success() {
        return Err("not a zip package".into());
    }
    let names = String::from_utf8_lossy(&out.stdout);
    if names.lines().any(|l| l == "mimetype") {
        Ok(Kind::Odt)
    } else if names.lines().any(|l| l == "[Content_Types].xml") {
        Ok(Kind::Docx)
    } else {
        Err("neither an OpenDocument nor an Office Open XML package".into())
    }
}

fn validate_odf(path: &Path, level: OdfLevel) -> Result<Vec<String>, String> {
    let jar = odf_jar();
    if !jar.is_file() {
        return Err("odfvalidator missing: run `office-conformance setup`".into());
    }
    let mut cmd = Command::new("java");
    cmd.arg("-jar").arg(&jar);
    match level {
        OdfLevel::Conformance => cmd.args(["-1.3", "-c"]),
        OdfLevel::Extended => cmd.arg("-e"),
    };
    let out = cmd.arg(path).output().map_err(|e| format!("java: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    Ok(odf_errors(&text, path))
}

/// The error lines of the ODF Validator's report, without the file's path in front.
pub fn odf_errors(report: &str, path: &Path) -> Vec<String> {
    let p = path.display().to_string();
    report
        .lines()
        .filter(|l| l.contains("Error:") || l.contains("Fatal:"))
        .map(|l| l.strip_prefix(p.as_str()).unwrap_or(l).trim_start_matches('/').trim().to_string())
        .collect()
}

fn validate_ooxml(path: &Path) -> Result<Vec<String>, String> {
    let cli = ooxml_cli();
    if !cli.is_file() {
        return Err("ooxml-validator missing: run `office-conformance setup`".into());
    }
    let out = Command::new(&cli).arg(path).arg(OOXML_FORMAT).output().map_err(|e| format!("ooxml-validator: {e}"))?;
    ooxml_errors(&String::from_utf8_lossy(&out.stdout))
}

/// The errors of the Open XML SDK validator's JSON (`[]` = valid): description and where.
pub fn ooxml_errors(json: &str) -> Result<Vec<String>, String> {
    let v: serde_json::Value = serde_json::from_str(json.trim()).map_err(|e| format!("ooxml-validator: unreadable output ({e}): {}", json.chars().take(200).collect::<String>()))?;
    let list = v.as_array().ok_or("ooxml-validator: output is not a list")?;
    Ok(list
        .iter()
        .map(|e| {
            let desc = e.get("Description").and_then(|d| d.as_str()).unwrap_or("?");
            let part = e.pointer("/Path/PartUri").and_then(|d| d.as_str()).unwrap_or("");
            let xpath = e.pointer("/Path/XPath").and_then(|d| d.as_str()).unwrap_or("");
            format!("{part} {xpath}: {desc}").trim().to_string()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ooxml_report_reading() {
        assert!(ooxml_errors("[]\n").unwrap().is_empty());
        let one = r#"[{"Description":"bad child","Path":{"PartUri":"/word/document.xml","XPath":"/w:document[1]/w:body[1]"}}]"#;
        assert_eq!(ooxml_errors(one).unwrap(), vec!["/word/document.xml /w:document[1]/w:body[1]: bad child"]);
        assert!(ooxml_errors("Could not find file").is_err());
    }

    #[test]
    fn odf_report_reading() {
        let p = Path::new("/tmp/t.odt");
        let report = "/tmp/t.odt/styles.xml[2,12]:  Error: tag name \"loext:theme\" is not allowed.\n/tmp/t.odt:  Info: Generator: LibreOffice\n";
        assert_eq!(odf_errors(report, p), vec!["styles.xml[2,12]:  Error: tag name \"loext:theme\" is not allowed."]);
        assert!(odf_errors("/tmp/t.odt:  Info: Generator: x\n", p).is_empty());
    }

    #[test]
    fn cache_under_home() {
        assert!(cache_dir("tools").ends_with("glove/tools"));
    }
}
