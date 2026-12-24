//! The icon themes of the Zed's extensions (`icon_themes/*.json` of an extension): the
//! picture of each file by its name or its ending, and of the folders, closed and open. Only
//! the format of the Zed is the reference (the paths are from the folder of the extension).

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct IconTheme {
    pub name: String,
    pub dark: bool,
    /// The folder of the extension: the paths are from it.
    pub dir: PathBuf,
    folder: Option<(String, String)>,
    named_folders: HashMap<String, (String, String)>,
    stems: HashMap<String, String>,
    suffixes: HashMap<String, String>,
    icons: HashMap<String, String>,
}

fn folder_pair(v: &Value) -> Option<(String, String)> {
    let c = v.get("collapsed").and_then(Value::as_str)?;
    let e = v.get("expanded").and_then(Value::as_str).unwrap_or(c);
    Some((c.to_string(), e.to_string()))
}

fn strings(v: &Value) -> HashMap<String, String> {
    v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()
}

/// The themes of a file (an icon theme family can have one for the light and one for the dark).
pub fn parse(text: &str, dir: &Path) -> Vec<IconTheme> {
    let Some(v) = super::jsonc::parse(text) else { return Vec::new() };
    v.get("themes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let name = t.get("name").and_then(Value::as_str)?.to_string();
            Some(IconTheme {
                name,
                dark: t.get("appearance").and_then(Value::as_str) != Some("light"),
                dir: dir.to_path_buf(),
                folder: t.get("directory_icons").and_then(folder_pair),
                named_folders: t.get("named_directory_icons").and_then(Value::as_object).into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), folder_pair(v)?))).collect(),
                stems: strings(&t["file_stems"]),
                suffixes: strings(&t["file_suffixes"]),
                icons: t.get("file_icons").and_then(Value::as_object).into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.get("path").and_then(Value::as_str)?.to_string()))).collect(),
            })
        })
        .collect()
}

impl IconTheme {
    fn file(&self, rel: &str) -> PathBuf {
        self.dir.join(rel.trim_start_matches("./"))
    }

    /// The picture of a file or a folder (`open`: an open folder).
    pub fn icon(&self, path: &Path, is_dir: bool, open: bool) -> Option<PathBuf> {
        let name = path.file_name()?.to_string_lossy();
        if is_dir {
            let pair = self.named_folders.get(name.as_ref()).or(self.folder.as_ref())?;
            return Some(self.file(if open { &pair.1 } else { &pair.0 }));
        }
        // The whole name, then the name before the first dot, then the endings, the longest
        // first (`tar.gz` before `gz`), then the default one.
        let stem = name.trim_start_matches('.').split('.').next().unwrap_or("");
        let mut key = self.stems.get(name.as_ref()).or_else(|| self.stems.get(stem));
        if key.is_none() {
            for (i, _) in name.match_indices('.') {
                if let Some(k) = self.suffixes.get(&name[i + 1..]) {
                    key = Some(k);
                    break;
                }
            }
        }
        let key = key.map(String::as_str).unwrap_or("default");
        self.icons.get(key).or_else(|| self.icons.get("default")).map(|p| self.file(p))
    }
}

/// The icon themes of the installed extensions.
pub fn all() -> Vec<IconTheme> {
    let mut out = Vec::new();
    for e in super::extensions::installed() {
        let mut files: Vec<PathBuf> = e.manifest.icon_themes.iter().map(|f| e.dir.join(f)).collect();
        if files.is_empty() {
            files = std::fs::read_dir(e.dir.join("icon_themes")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        }
        for f in files {
            if let Ok(t) = std::fs::read_to_string(&f) {
                out.extend(parse(&t, &e.dir));
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_of_each_file() {
        let t = r#"{ "name": "X", "themes": [{ "name": "X Dark", "appearance": "dark",
            "directory_icons": { "collapsed": "./icons/folder.svg", "expanded": "./icons/folder-open.svg" },
            "named_directory_icons": { "src": { "collapsed": "./icons/src.svg", "expanded": "./icons/src-open.svg" } },
            "file_stems": { "Makefile": "make", "Cargo": "cargo" },
            "file_suffixes": { "rs": "rust", "tar.gz": "archive", "gz": "zip" },
            "file_icons": { "make": { "path": "./icons/make.svg" }, "rust": { "path": "./icons/rust.svg" }, "archive": { "path": "./icons/archive.svg" },
                "zip": { "path": "./icons/zip.svg" }, "cargo": { "path": "./icons/cargo.svg" }, "default": { "path": "./icons/file.svg" } } }] }"#;
        let th = &parse(t, Path::new("/e"))[0];
        let i = |p: &str, d: bool, o: bool| th.icon(Path::new(p), d, o).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(i("/p/main.rs", false, false).as_deref(), Some("/e/icons/rust.svg"));
        assert_eq!(i("/p/Makefile", false, false).as_deref(), Some("/e/icons/make.svg"));
        assert_eq!(i("/p/Cargo.toml", false, false).as_deref(), Some("/e/icons/cargo.svg"));
        assert_eq!(i("/p/a.tar.gz", false, false).as_deref(), Some("/e/icons/archive.svg"));
        assert_eq!(i("/p/notes.txt", false, false).as_deref(), Some("/e/icons/file.svg"));
        assert_eq!(i("/p/lib", true, true).as_deref(), Some("/e/icons/folder-open.svg"));
        assert_eq!(i("/p/src", true, false).as_deref(), Some("/e/icons/src.svg"));
    }
}
