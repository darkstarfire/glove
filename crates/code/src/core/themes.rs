//! The color themes in the Zed's format (`themes/*.json` of the extensions and the user's in
//! `~/.config/zed/themes/`). The Glove's own colors (light and dark) are the default; a theme
//! chosen in `"theme": { "light": "…", "dark": "…" }` paints the editor. (From the mide,
//! `src/code/themes.rs`.)

use super::highlight::Kind;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

pub type Rgba = [u8; 4];

/// The name of the Glove's own theme (no colors of its own: the default ones).
pub const GLOVE: &str = "Glove";

/// A color theme: name, whether dark, the editor's colors and the syntax's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColorTheme {
    pub name: String,
    pub dark: bool,
    pub background: Option<Rgba>,
    pub foreground: Option<Rgba>,
    pub gutter: Option<Rgba>,
    pub line_number: Option<Rgba>,
    pub active_line_number: Option<Rgba>,
    pub active_line: Option<Rgba>,
    pub selection: Option<Rgba>,
    pub cursor: Option<Rgba>,
    pub highlight: Option<Rgba>,
    pub guide: Option<Rgba>,
    pub guide_active: Option<Rgba>,
    pub whitespace: Option<Rgba>,
    pub syntax: HashMap<Kind, Rgba>,
}

/// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
pub fn parse_color(s: &str) -> Option<Rgba> {
    let h = s.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    let d = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|v| v * 17);
    match h.len() {
        3 => Some([d(0)?, d(1)?, d(2)?, 255]),
        4 => Some([d(0)?, d(1)?, d(2)?, d(3)?]),
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

/// The kind of the Glove Code for the Zed's syntax keys (the first that exists).
const SYNTAX: &[(Kind, &[&str])] = &[
    (Kind::Comment, &["comment", "comment.doc"]),
    (Kind::String, &["string", "string.special"]),
    (Kind::Number, &["number", "constant", "boolean"]),
    (Kind::Keyword, &["keyword"]),
    (Kind::Type, &["type", "type.builtin", "constructor"]),
    (Kind::Function, &["function", "function.method", "function.definition"]),
    (Kind::Key, &["property", "attribute", "property.json_key"]),
    (Kind::Tag, &["tag", "title"]),
    (Kind::Special, &["preproc", "function.special", "emphasis", "constant.builtin"]),
];

/// The themes of a Zed theme file.
pub fn parse_color_themes(text: &str) -> Vec<ColorTheme> {
    let Some(v) = super::jsonc::parse(text) else {
        return Vec::new();
    };
    let color = |st: &Value, key: &str| st.get(key).and_then(Value::as_str).and_then(parse_color);
    v["themes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let st = &t["style"];
            let mut syntax = HashMap::new();
            for (kind, keys) in SYNTAX {
                if let Some(c) = keys.iter().find_map(|k| st["syntax"][*k]["color"].as_str().and_then(parse_color)) {
                    syntax.insert(*kind, c);
                }
            }
            let player = st["players"].get(0);
            ColorTheme {
                name: t["name"].as_str().unwrap_or("?").to_string(),
                dark: t["appearance"].as_str() != Some("light"),
                background: color(st, "editor.background"),
                foreground: color(st, "editor.foreground").or_else(|| color(st, "text")),
                gutter: color(st, "editor.gutter.background"),
                line_number: color(st, "editor.line_number"),
                active_line_number: color(st, "editor.active_line_number"),
                active_line: color(st, "editor.active_line.background"),
                selection: player.and_then(|p| p["selection"].as_str()).and_then(parse_color),
                cursor: player.and_then(|p| p["cursor"].as_str()).and_then(parse_color),
                highlight: color(st, "editor.document_highlight.read_background"),
                guide: color(st, "editor.indent_guide"),
                guide_active: color(st, "editor.indent_guide_active"),
                whitespace: color(st, "editor.invisible"),
                syntax,
            }
        })
        .collect()
}

/// The theme files: the extensions' and `~/.config/zed/themes/`.
fn theme_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = super::extensions::installed().iter().flat_map(|e| e.theme_files()).collect();
    if let Some(home) = std::env::var_os("HOME") {
        let dir = PathBuf::from(home).join(".config/zed/themes");
        files.extend(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")));
    }
    files
}

/// All the color themes, by name.
pub fn color_themes() -> Vec<ColorTheme> {
    let mut out: Vec<ColorTheme> = theme_files().iter().filter_map(|f| std::fs::read_to_string(f).ok()).flat_map(|t| parse_color_themes(&t)).collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// The theme of this name (none for the Glove's or an unknown one).
pub fn find(name: &str) -> Option<ColorTheme> {
    if name.is_empty() || name == GLOVE {
        return None;
    }
    color_themes().into_iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_zed_theme() {
        let text = r##"{ "name": "X", "themes": [
            { "name": "Night", "appearance": "dark", "style": {
                "editor.background": "#101820", "editor.foreground": "#ddd",
                "players": [ { "cursor": "#ff0000ff", "selection": "#3060a080" } ],
                "syntax": { "keyword": { "color": "#c678dd" }, "comment": { "color": "#5c6370", "font_style": "italic" }, "function.method": { "color": "#61afef" } } } },
            { "name": "Day", "appearance": "light", "style": {} } ] }"##;
        let t = parse_color_themes(text);
        assert_eq!(t.len(), 2);
        assert!(t[0].dark && !t[1].dark);
        assert_eq!(t[0].background, Some([0x10, 0x18, 0x20, 255]));
        assert_eq!(t[0].foreground, Some([0xdd, 0xdd, 0xdd, 255]));
        assert_eq!(t[0].selection, Some([0x30, 0x60, 0xa0, 0x80]));
        assert_eq!(t[0].syntax.get(&Kind::Keyword), Some(&[0xc6, 0x78, 0xdd, 255]));
        assert_eq!(t[0].syntax.get(&Kind::Function), Some(&[0x61, 0xaf, 0xef, 255]));
        assert_eq!(parse_color("#abc8"), Some([0xaa, 0xbb, 0xcc, 0x88]));
        assert!(find(GLOVE).is_none());
    }
}
