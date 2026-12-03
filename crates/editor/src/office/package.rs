//! The zip package both formats use: parts in their original order with their bytes; OPC
//! relationships and `[Content_Types].xml` (DOCX); the ODF manifest. Reading then writing keeps
//! every part's bytes; in an ODF package `mimetype` goes first and uncompressed, as the standard
//! requires.

use std::io::{Cursor, Read, Write};

use quick_xml::events::{BytesStart, Event};

use super::xml::XmlWriter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageError {
    /// Not a zip at all (or an old binary format).
    NotZip,
    /// A zip that cannot be read to the end: cut short or corrupted.
    Damaged(String),
    /// Protected with a password.
    Encrypted,
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::NotZip => write!(f, "not a zip package"),
            PackageError::Damaged(e) => write!(f, "damaged package: {e}"),
            PackageError::Encrypted => write!(f, "password-protected package"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub data: Vec<u8>,
    /// Stored compressed in the zip it came from (new parts: yes).
    pub compressed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Package {
    pub parts: Vec<Part>,
}

/// An OLE compound file: Word 97–2003, or an encrypted OOXML package (which keeps an
/// `EncryptionInfo` stream, its name in UTF-16).
fn compound_file(bytes: &[u8]) -> Option<PackageError> {
    if !bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return None;
    }
    let name: Vec<u8> = "EncryptionInfo".encode_utf16().flat_map(u16::to_le_bytes).collect();
    if bytes.windows(name.len()).any(|w| w == name.as_slice()) { Some(PackageError::Encrypted) } else { Some(PackageError::NotZip) }
}

impl Package {
    pub fn read(bytes: &[u8]) -> Result<Package, PackageError> {
        if let Some(e) = compound_file(bytes) {
            return Err(e);
        }
        if !bytes.starts_with(b"PK") {
            return Err(PackageError::NotZip);
        }
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| PackageError::Damaged(e.to_string()))?;
        let mut parts = Vec::with_capacity(z.len());
        for i in 0..z.len() {
            let mut f = match z.by_index(i) {
                Ok(f) => f,
                Err(zip::result::ZipError::UnsupportedArchive(m)) if m.contains("assword") || m.contains("ncrypt") => return Err(PackageError::Encrypted),
                Err(e) => return Err(PackageError::Damaged(e.to_string())),
            };
            if f.encrypted() {
                return Err(PackageError::Encrypted);
            }
            if f.is_dir() {
                continue;
            }
            let name = f.name().to_string();
            let compressed = f.compression() != zip::CompressionMethod::Stored;
            let mut data = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut data).map_err(|e| PackageError::Damaged(format!("{name}: {e}")))?;
            parts.push(Part { name, data, compressed });
        }
        Ok(Package { parts })
    }

    pub fn get(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.name == name)
    }

    pub fn data(&self, name: &str) -> Option<&[u8]> {
        self.get(name).map(|p| p.data.as_slice())
    }

    /// A part as UTF-8 text (a byte order mark, if any, left out).
    pub fn text(&self, name: &str) -> Option<&str> {
        let d = self.data(name)?;
        let d = d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(d);
        std::str::from_utf8(d).ok()
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Replaces a part's bytes in place, or adds the part at the end.
    pub fn set(&mut self, name: &str, data: Vec<u8>) {
        match self.parts.iter_mut().find(|p| p.name == name) {
            Some(p) => p.data = data,
            None => self.parts.push(Part { name: name.to_string(), data, compressed: true }),
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<Part> {
        let i = self.parts.iter().position(|p| p.name == name)?;
        Some(self.parts.remove(i))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|p| p.name.as_str())
    }

    /// The zip. With `odf`, `mimetype` is the first entry and stored without compression (ODF
    /// 1.3 part 2, 3.3), so programs can tell the format by its first bytes.
    pub fn write(&self, odf: bool) -> Result<Vec<u8>, String> {
        use zip::write::SimpleFileOptions;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut order: Vec<&Part> = self.parts.iter().collect();
        if odf {
            order.sort_by_key(|p| p.name != "mimetype");
        }
        for p in order {
            let opts = if odf && p.name == "mimetype" || !p.compressed { stored } else { deflated };
            z.start_file(p.name.as_str(), opts).map_err(|e| format!("{}: {e}", p.name))?;
            z.write_all(&p.data).map_err(|e| format!("{}: {e}", p.name))?;
        }
        Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
    }
}

// ---------------------------------------------------------------------------------------------
// Small XML reading helpers for the package files.

fn local(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b':') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

fn attr(e: &BytesStart, key: &[u8]) -> Option<String> {
    e.attributes().flatten().find(|a| local(a.key.as_ref()) == key).and_then(|a| a.normalized_value(quick_xml::XmlVersion::Explicit1_0).ok().map(|v| v.into_owned()))
}

/// Every element named `name` (by local name), as its start tag, in document order.
fn each(xml: &str, name: &[u8], mut f: impl FnMut(&BytesStart)) -> Result<(), String> {
    let mut r = quick_xml::Reader::from_str(xml);
    loop {
        match r.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) | Event::Empty(e) if local(e.name().as_ref()) == name => f(&e),
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// OPC relationships.

pub const REL_OFFICE_DOCUMENT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rel {
    pub id: String,
    pub kind: String,
    pub target: String,
    pub external: bool,
}

/// The relationships part of `part`: `word/document.xml` → `word/_rels/document.xml.rels`, and
/// the package itself (`""`) → `_rels/.rels`.
pub fn rels_name(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None if part.is_empty() => "_rels/.rels".into(),
        None => format!("_rels/{part}.rels"),
    }
}

/// A relationship target, relative to the part that holds it, as a part name:
/// (`word/document.xml`, `media/image1.png`) → `word/media/image1.png`; `../x` and `/x` too.
pub fn resolve(source: &str, target: &str) -> String {
    let mut segs: Vec<&str> = if let Some(abs) = target.strip_prefix('/') {
        return normalize_path(abs.split('/').collect());
    } else {
        source.rsplit_once('/').map(|(d, _)| d.split('/').collect()).unwrap_or_default()
    };
    segs.extend(target.split('/'));
    normalize_path(segs)
}

fn normalize_path(segs: Vec<&str>) -> String {
    let mut out: Vec<&str> = Vec::new();
    for s in segs {
        match s {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    out.join("/")
}

pub fn read_rels(xml: &str) -> Result<Vec<Rel>, String> {
    let mut v = Vec::new();
    each(xml, b"Relationship", |e| {
        v.push(Rel {
            id: attr(e, b"Id").unwrap_or_default(),
            kind: attr(e, b"Type").unwrap_or_default(),
            target: attr(e, b"Target").unwrap_or_default(),
            external: attr(e, b"TargetMode").is_some_and(|m| m == "External"),
        })
    })?;
    Ok(v)
}

pub fn write_rels(rels: &[Rel]) -> String {
    let mut w = XmlWriter::new();
    w.start("Relationships").attr("xmlns", "http://schemas.openxmlformats.org/package/2006/relationships");
    for r in rels {
        w.start("Relationship").attr("Id", &r.id).attr("Type", &r.kind).attr("Target", &r.target);
        if r.external {
            w.attr("TargetMode", "External");
        }
        w.end();
    }
    w.finish()
}

/// The first id of the form `rId<n>` not in use.
pub fn free_rel_id(rels: &[Rel]) -> String {
    let mut n = rels.len() + 1;
    while rels.iter().any(|r| r.id == format!("rId{n}")) {
        n += 1;
    }
    format!("rId{n}")
}

// ---------------------------------------------------------------------------------------------
// [Content_Types].xml

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContentTypes {
    /// Extension (lower case) → content type.
    pub defaults: Vec<(String, String)>,
    /// Part name (without the leading `/`) → content type.
    pub overrides: Vec<(String, String)>,
}

impl ContentTypes {
    pub fn read(xml: &str) -> Result<ContentTypes, String> {
        let mut c = ContentTypes::default();
        let mut r = quick_xml::Reader::from_str(xml);
        loop {
            match r.read_event().map_err(|e| e.to_string())? {
                Event::Start(e) | Event::Empty(e) => match local(e.name().as_ref()) {
                    b"Default" => c.defaults.push((attr(&e, b"Extension").unwrap_or_default().to_ascii_lowercase(), attr(&e, b"ContentType").unwrap_or_default())),
                    b"Override" => c.overrides.push((attr(&e, b"PartName").unwrap_or_default().trim_start_matches('/').to_string(), attr(&e, b"ContentType").unwrap_or_default())),
                    _ => {}
                },
                Event::Eof => return Ok(c),
                _ => {}
            }
        }
    }

    /// The part's content type: its override, else its extension's default.
    pub fn of(&self, part: &str) -> Option<&str> {
        let part = part.trim_start_matches('/');
        if let Some((_, t)) = self.overrides.iter().find(|(p, _)| p.eq_ignore_ascii_case(part)) {
            return Some(t);
        }
        let ext = part.rsplit_once('.')?.1.to_ascii_lowercase();
        self.defaults.iter().find(|(e, _)| *e == ext).map(|(_, t)| t.as_str())
    }

    pub fn set_override(&mut self, part: &str, kind: &str) {
        let part = part.trim_start_matches('/');
        match self.overrides.iter_mut().find(|(p, _)| p == part) {
            Some(o) => o.1 = kind.to_string(),
            None => self.overrides.push((part.to_string(), kind.to_string())),
        }
    }

    pub fn ensure_default(&mut self, ext: &str, kind: &str) {
        let ext = ext.to_ascii_lowercase();
        if !self.defaults.iter().any(|(e, _)| *e == ext) {
            self.defaults.push((ext, kind.to_string()));
        }
    }

    /// Overrides for parts that are gone are dropped.
    pub fn retain_parts(&mut self, pkg: &Package) {
        self.overrides.retain(|(p, _)| pkg.has(p));
    }

    pub fn write(&self) -> String {
        let mut w = XmlWriter::new();
        w.start("Types").attr("xmlns", "http://schemas.openxmlformats.org/package/2006/content-types");
        for (e, t) in &self.defaults {
            w.empty("Default", &[("Extension", e), ("ContentType", t)]);
        }
        for (p, t) in &self.overrides {
            w.empty("Override", &[("PartName", &format!("/{p}")), ("ContentType", t)]);
        }
        w.finish()
    }
}

// ---------------------------------------------------------------------------------------------
// ODF manifest (META-INF/manifest.xml)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    pub path: String,
    pub media_type: String,
    pub version: Option<String>,
    /// Has `manifest:encryption-data`: the part is encrypted.
    pub encrypted: bool,
}

pub fn read_manifest(xml: &str) -> Result<Vec<ManifestEntry>, String> {
    let mut v: Vec<ManifestEntry> = Vec::new();
    let mut r = quick_xml::Reader::from_str(xml);
    loop {
        match r.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) | Event::Empty(e) => match local(e.name().as_ref()) {
                b"file-entry" => v.push(ManifestEntry {
                    path: attr(&e, b"full-path").unwrap_or_default(),
                    media_type: attr(&e, b"media-type").unwrap_or_default(),
                    version: attr(&e, b"version"),
                    encrypted: false,
                }),
                b"encryption-data" => {
                    if let Some(last) = v.last_mut() {
                        last.encrypted = true;
                    }
                }
                _ => {}
            },
            Event::Eof => return Ok(v),
            _ => {}
        }
    }
}

pub fn write_manifest(entries: &[ManifestEntry], version: &str) -> String {
    let mut w = XmlWriter::new();
    w.start("manifest:manifest").attr("xmlns:manifest", "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0").attr("manifest:version", version);
    for e in entries {
        w.start("manifest:file-entry").attr("manifest:full-path", &e.path);
        if let Some(v) = &e.version {
            w.attr("manifest:version", v);
        }
        w.attr("manifest:media-type", &e.media_type).end();
    }
    w.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(odf: bool) -> Package {
        let mut p = Package::default();
        p.set("content.xml", b"<a>conte\xC3\xBAdo</a>".to_vec());
        p.set("Pictures/x.png", vec![0x89, b'P', b'N', b'G', 0, 1, 2, 255]);
        if odf {
            p.set("mimetype", b"application/vnd.oasis.opendocument.text".to_vec());
        }
        p.parts.last_mut().unwrap().compressed = !odf;
        p
    }

    #[test]
    fn read_write_keeps_every_part() {
        let p = sample(false);
        let again = Package::read(&p.write(false).unwrap()).unwrap();
        assert_eq!(again.parts.len(), p.parts.len());
        for (a, b) in p.parts.iter().zip(&again.parts) {
            assert_eq!((&a.name, &a.data), (&b.name, &b.data));
        }
        // A second round gives the same zip, byte for byte.
        assert_eq!(again.write(false).unwrap(), p.write(false).unwrap());
    }

    #[test]
    fn odf_mimetype_first_and_stored() {
        let bytes = sample(true).write(true).unwrap();
        // Local file header: name at offset 30, data right after (no extra field), stored.
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
        assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 0, "compression method: stored");
        let name_len = u16::from_le_bytes([bytes[26], bytes[27]]) as usize;
        let extra = u16::from_le_bytes([bytes[28], bytes[29]]) as usize;
        assert_eq!(&bytes[30..30 + name_len], b"mimetype");
        assert_eq!(&bytes[30 + name_len + extra..30 + name_len + extra + 39], b"application/vnd.oasis.opendocument.text");
    }

    #[test]
    fn bad_packages() {
        assert_eq!(Package::read(b"hello"), Err(PackageError::NotZip));
        let bytes = sample(false).write(false).unwrap();
        assert!(matches!(Package::read(&bytes[..bytes.len() / 2]), Err(PackageError::Damaged(_))));
        let mut cfb = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
        cfb.extend(std::iter::repeat_n(0, 100));
        assert_eq!(Package::read(&cfb), Err(PackageError::NotZip));
        cfb.extend("EncryptionInfo".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(Package::read(&cfb), Err(PackageError::Encrypted));
    }

    #[test]
    fn relationships() {
        assert_eq!(rels_name("word/document.xml"), "word/_rels/document.xml.rels");
        assert_eq!(rels_name(""), "_rels/.rels");
        assert_eq!(resolve("word/document.xml", "media/image1.png"), "word/media/image1.png");
        assert_eq!(resolve("word/document.xml", "../customXml/item1.xml"), "customXml/item1.xml");
        assert_eq!(resolve("word/document.xml", "/word/styles.xml"), "word/styles.xml");
        assert_eq!(resolve("", "word/document.xml"), "word/document.xml");
        let xml = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://x/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://x/hyperlink" Target="https://a.b/?x=1&amp;y=2" TargetMode="External"/></Relationships>"#;
        let rels = read_rels(xml).unwrap();
        assert_eq!(rels.len(), 2);
        assert!(rels[1].external && rels[1].target == "https://a.b/?x=1&y=2");
        assert_eq!(read_rels(&write_rels(&rels)).unwrap(), rels);
        assert_eq!(free_rel_id(&rels), "rId3");
    }

    #[test]
    fn content_types() {
        let xml = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="PNG" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
        let mut c = ContentTypes::read(xml).unwrap();
        assert_eq!(c.of("word/document.xml"), Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"));
        assert_eq!(c.of("/word/media/a.png"), Some("image/png"));
        assert_eq!(c.of("word/styles.xml"), Some("application/xml"));
        c.set_override("word/styles.xml", "s");
        c.ensure_default("jpeg", "image/jpeg");
        assert_eq!(ContentTypes::read(&c.write()).unwrap(), c);
    }

    #[test]
    fn manifest() {
        let xml = r#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:version="1.3" manifest:media-type="application/vnd.oasis.opendocument.text"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"><manifest:encryption-data manifest:checksum-type="SHA1/1K" manifest:checksum="x"/></manifest:file-entry></manifest:manifest>"#;
        let m = read_manifest(xml).unwrap();
        assert_eq!(m.len(), 2);
        assert!(!m[0].encrypted && m[1].encrypted);
        assert_eq!(m[0].version.as_deref(), Some("1.3"));
        let plain: Vec<ManifestEntry> = m.into_iter().map(|e| ManifestEntry { encrypted: false, ..e }).collect();
        assert_eq!(read_manifest(&write_manifest(&plain, "1.3")).unwrap(), plain);
    }
}
