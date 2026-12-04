//! The Editor's own test documents: `crates/editor/tests/docs/src/*.fodt`, written by hand, one
//! per feature, turned into `.odt` and `.docx` by LibreOffice.

use std::path::{Path, PathBuf};

use crate::soffice;
use crate::tools::{self, OdfLevel};

pub fn docs_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs")
}

pub fn sources() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(docs_dir().join("src"))
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "fodt")).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// The generated files, both formats, in source order.
pub fn generated() -> Vec<PathBuf> {
    let d = docs_dir();
    sources()
        .iter()
        .flat_map(|s| {
            let stem = s.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            [d.join(format!("{stem}.odt")), d.join(format!("{stem}.docx"))]
        })
        .collect()
}

/// `fixtures`: regenerates the ODT and DOCX files and validates them (LibreOffice's own
/// extensions allowed: these are LibreOffice's files, not the Editor's).
pub fn make(only: Option<&str>) -> i32 {
    let src: Vec<PathBuf> = sources().into_iter().filter(|s| only.is_none_or(|o| s.to_string_lossy().contains(o))).collect();
    let out = docs_dir();
    // The converter keeps files already made: the old ones go first, to be made again.
    for f in &src {
        let stem = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        for ext in ["odt", "docx"] {
            let _ = std::fs::remove_file(out.join(format!("{stem}.{ext}")));
        }
    }
    for (filter, ext) in [("odt", "odt"), ("docx:MS Word 2007 XML", "docx")] {
        match soffice::convert(&src, filter, ext, &out) {
            Ok(v) => {
                if ext == "docx" {
                    for f in &v {
                        if let Err(e) = fix_lo_docx(f) {
                            eprintln!("error   {}: {e}", f.display());
                            return 1;
                        }
                    }
                }
                println!("made    {} {ext} files", v.len())
            }
            Err(e) => {
                eprintln!("error   {e}");
                return 1;
            }
        }
    }
    let mut bad = 0;
    let made: Vec<PathBuf> = generated().into_iter().filter(|f| only.is_none_or(|o| f.to_string_lossy().contains(o))).collect();
    for f in &made {
        match tools::validate(f, OdfLevel::Extended) {
            Ok(e) if e.is_empty() => {}
            Ok(e) => {
                bad += 1;
                println!("ERRORS  {}: {}", f.display(), e.join("; "));
            }
            Err(e) => {
                bad += 1;
                println!("FAILED  {}: {e}", f.display());
            }
        }
    }
    println!("checked {} files, {bad} with errors", made.len());
    i32::from(bad > 0)
}

/// LibreOffice 26.8 writes three things in DOCX that the Open XML SDK rejects: the same
/// `id="shape_0"` on the VML fallback of every picture, a `w:rPrChange`
/// without the former `w:rPr` (from an ODF format change, which keeps no former attributes) and
/// `w:tblHeader w:val="true"` (an ST_OnOffOnly, so only `on`/`off`, or no value as Word writes).
/// Fixed here so the fixtures are valid; the rest of each package is copied as it is.
fn fix_lo_docx(path: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut zin = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| e.to_string())?;
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut changed = false;
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        if name.starts_with("word/") && name.ends_with(".xml") {
            let text = String::from_utf8_lossy(&buf);
            let fixed = fix_lo_xml(&text);
            if fixed != text {
                changed = true;
                buf = fixed.into_bytes();
            }
        }
        let opts = zip::write::SimpleFileOptions::default().compression_method(f.compression());
        out.start_file(name, opts).map_err(|e| e.to_string())?;
        out.write_all(&buf).map_err(|e| e.to_string())?;
    }
    if changed {
        let bytes = out.finish().map_err(|e| e.to_string())?.into_inner();
        std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn fix_lo_xml(xml: &str) -> String {
    let mut s = xml.replace(r#"<w:tblHeader w:val="true"/>"#, "<w:tblHeader/>");
    let mut from = 0;
    while let Some(i) = s[from..].find("<w:rPrChange ") {
        let start = from + i;
        let Some(gt) = s[start..].find('>') else { break };
        let open_end = start + gt + 1;
        if s[open_end..].starts_with("</w:rPrChange>") {
            s.insert_str(open_end, "<w:rPr/>");
        }
        from = open_end;
    }
    // Every picture's VML fallback gets `id="shape_0"`: numbered, as the ids must be unique.
    let mut n = 0;
    let mut from = 0;
    while let Some(i) = s[from..].find(r#"<v:shape id="shape_0""#) {
        let at = from + i + r#"<v:shape id=""#.len();
        if n > 0 {
            s.replace_range(at..at + "shape_0".len(), &format!("shape_{n}"));
        }
        n += 1;
        from = at;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::fix_lo_xml;

    #[test]
    fn libreoffice_docx_fixes() {
        assert_eq!(fix_lo_xml(r#"<w:trPr><w:tblHeader w:val="true"/></w:trPr>"#), "<w:trPr><w:tblHeader/></w:trPr>");
        assert_eq!(fix_lo_xml(r#"<w:rPrChange w:id="0" w:author="A"></w:rPrChange>"#), r#"<w:rPrChange w:id="0" w:author="A"><w:rPr/></w:rPrChange>"#);
        let kept = r#"<w:rPrChange w:id="1"><w:rPr><w:b/></w:rPr></w:rPrChange>"#;
        assert_eq!(fix_lo_xml(kept), kept);
    }
}
