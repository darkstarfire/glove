//! Extensions in the format of the Zed's (`extension.toml` and the folders `languages/`,
//! `themes/`, `snippets/`, `grammars/`), read from `~/.local/share/glove/code/extensions/
//! installed/<id>/` and, read only, from the ones installed in the Zed itself
//! (`~/.local/share/zed/extensions/installed/<id>/`). Only the formats of the Zed are the
//! reference: nothing of its code is used. (From the mide, `src/code/extensions.rs`.)

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The manifest (`extension.toml`), with the fields the Glove Code uses.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub authors: Vec<String>,
    pub repository: String,
    /// The language servers the extension brings (`[language_servers.<id>]`).
    pub language_servers: BTreeMap<String, LanguageServerEntry>,
    /// The tree-sitter grammars (`[grammars.<name>]`: repository and commit).
    pub grammars: BTreeMap<String, GrammarEntry>,
    pub themes: Vec<String>,
    pub icon_themes: Vec<String>,
    pub languages: Vec<String>,
    #[serde(deserialize_with = "one_or_many")]
    pub snippets: Vec<String>,
}

fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(s) => vec![s],
        OneOrMany::Many(v) => v,
    })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LanguageServerEntry {
    pub name: String,
    pub language: String,
    pub languages: Vec<String>,
}

impl LanguageServerEntry {
    /// The names of the languages it serves.
    pub fn all_languages(&self) -> Vec<String> {
        let mut v = self.languages.clone();
        if !self.language.is_empty() && !v.contains(&self.language) {
            v.insert(0, self.language.clone());
        }
        v
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GrammarEntry {
    pub repository: String,
    #[serde(alias = "commit")]
    pub rev: String,
    pub path: String,
}

/// An installed extension: its folder, its manifest and whether it is the Zed's (read only).
#[derive(Debug, Clone)]
pub struct Extension {
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub from_zed: bool,
}

impl Extension {
    /// The theme files (the manifest's; without them, the `.json` of `themes/`).
    pub fn theme_files(&self) -> Vec<PathBuf> {
        if !self.manifest.themes.is_empty() {
            return self.manifest.themes.iter().map(|f| self.dir.join(f)).collect();
        }
        json_files(&self.dir.join("themes"))
    }

    /// The language folders (the manifest's; without them, the ones of `languages/`).
    pub fn language_dirs(&self) -> Vec<PathBuf> {
        if !self.manifest.languages.is_empty() {
            return self.manifest.languages.iter().map(|f| self.dir.join(f)).collect();
        }
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.dir.join("languages")).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        v.sort();
        v
    }

    /// The snippet files (the manifest's and the `.json` of `snippets/`).
    pub fn snippet_files(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self.manifest.snippets.iter().map(|f| self.dir.join(f)).collect();
        out.extend(json_files(&self.dir.join("snippets")));
        out.sort();
        out.dedup();
        out
    }

    /// It has code (an `extension.wasm`).
    pub fn has_code(&self) -> bool {
        self.dir.join("extension.wasm").is_file()
    }

    /// The languages it adds (from `languages/<x>/config.toml`).
    pub fn languages(&self) -> Vec<LanguageConfig> {
        self.language_dirs().iter().filter_map(|d| LanguageConfig::read(d)).collect()
    }
}

/// `languages/<x>/config.toml` of an extension: the name of the language and how to know its
/// files.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LanguageConfig {
    pub name: String,
    pub grammar: String,
    pub path_suffixes: Vec<String>,
    pub line_comments: Vec<String>,
    pub block_comment: Vec<String>,
    pub tab_size: Option<usize>,
    pub hard_tabs: Option<bool>,
    #[serde(skip)]
    pub dir: PathBuf,
}

impl LanguageConfig {
    pub fn read(dir: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(dir.join("config.toml")).ok()?;
        let mut c: LanguageConfig = toml::from_str(&text).ok()?;
        if c.name.is_empty() {
            return None;
        }
        c.dir = dir.to_path_buf();
        Some(c)
    }

    /// The id of the language in the Glove Code (as the LSP names them: "php", "elixir").
    pub fn id(&self) -> String {
        lang_id(&self.name)
    }
}

/// The id of a language name ("Visual Basic" → "visual-basic", "C#" → "csharp").
pub fn lang_id(name: &str) -> String {
    let n = name.trim().to_lowercase().replace("c#", "csharp").replace("f#", "fsharp").replace("c++", "cpp");
    let mut out = String::new();
    for c in n.chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect()).unwrap_or_default();
    v.sort();
    v
}

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// The folder of the extensions installed in the Zed (read only).
pub fn zed_root() -> Option<PathBuf> {
    Some(data_home()?.join("zed/extensions/installed"))
}

/// `~/.local/share/glove/code/extensions`.
pub fn root() -> Option<PathBuf> {
    Some(data_home()?.join("glove/code/extensions"))
}

/// Where the Glove Code installs the extensions.
pub fn installed_root() -> Option<PathBuf> {
    Some(root()?.join("installed"))
}

/// The installed extensions (folders with an `extension.toml` that reads): the Glove Code's
/// and the Zed's (one of the Glove Code with the same id counts in place of the Zed's), by id.
pub fn installed() -> Vec<Extension> {
    let mut out: Vec<Extension> = Vec::new();
    for (root, from_zed) in [(installed_root(), false), (zed_root(), true)] {
        let Some(root) = root else { continue };
        let Ok(entries) = std::fs::read_dir(&root) else { continue };
        for e in entries.flatten() {
            let dir = e.path();
            let Ok(text) = std::fs::read_to_string(dir.join("extension.toml")) else { continue };
            let Ok(mut manifest) = toml::from_str::<Manifest>(&text) else { continue };
            if manifest.id.is_empty() {
                manifest.id = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            }
            if out.iter().any(|x| x.manifest.id == manifest.id) {
                continue;
            }
            out.push(Extension { dir, manifest, from_zed });
        }
    }
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_manifest_of_the_zed() {
        let text = r#"
id = "php"
name = "PHP"
version = "0.2.0"
schema_version = 1
authors = ["Someone <a@b.c>"]
description = "PHP support"
repository = "https://github.com/x/y"

[language_servers.intelephense]
name = "Intelephense"
language = "PHP"

[grammars.php]
repository = "https://github.com/tree-sitter/tree-sitter-php"
commit = "abc123"
path = "php"
"#;
        let m: Manifest = toml::from_str(text).unwrap();
        assert_eq!(m.id, "php");
        assert_eq!(m.language_servers["intelephense"].all_languages(), vec!["PHP".to_string()]);
        assert_eq!(m.grammars["php"].rev, "abc123");
    }

    #[test]
    fn language_ids() {
        assert_eq!(lang_id("PHP"), "php");
        assert_eq!(lang_id("Visual Basic"), "visual-basic");
        assert_eq!(lang_id("C#"), "csharp");
        assert_eq!(lang_id("Elixir"), "elixir");
    }

    #[test]
    fn reads_a_language_config() {
        let dir = std::env::temp_dir().join(format!("gcode-ext-lang-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "name = \"Elixir\"\ngrammar = \"elixir\"\npath_suffixes = [\"ex\", \"exs\"]\nline_comments = [\"# \"]\ntab_size = 2\n").unwrap();
        let c = LanguageConfig::read(&dir).unwrap();
        assert_eq!(c.id(), "elixir");
        assert_eq!(c.path_suffixes, vec!["ex", "exs"]);
        assert_eq!(c.line_comments, vec!["# "]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
