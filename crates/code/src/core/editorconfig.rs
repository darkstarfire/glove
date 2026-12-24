//! `.editorconfig`: the indent, the line endings and what saving does, for each file, from the
//! `.editorconfig` files of its folder and the ones above (up to one with `root = true`).

use std::path::Path;

/// What the `.editorconfig` files say about one file (None: they say nothing).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    /// Spaces (true) or tabs.
    pub soft_tabs: Option<bool>,
    pub indent_size: Option<usize>,
    pub tab_width: Option<usize>,
    /// CRLF (true) or LF.
    pub crlf: Option<bool>,
    pub final_newline: Option<bool>,
    pub trim_trailing: Option<bool>,
    pub max_line: Option<usize>,
}

/// The properties of `file`.
pub fn for_file(file: &Path) -> Props {
    let mut files = Vec::new();
    let mut dir = file.parent();
    while let Some(d) = dir {
        let ec = d.join(".editorconfig");
        if let Ok(t) = std::fs::read_to_string(&ec) {
            let root = is_root(&t);
            files.push((d.to_path_buf(), t));
            if root {
                break;
            }
        }
        dir = d.parent();
    }
    let mut p = Props::default();
    // The nearest file wins: apply from the farthest.
    for (dir, text) in files.iter().rev() {
        let rel = file.strip_prefix(dir).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        apply(text, &rel, &mut p);
    }
    p
}

fn is_root(text: &str) -> bool {
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            return false;
        }
        if let Some((k, v)) = l.split_once('=') {
            if k.trim().eq_ignore_ascii_case("root") && v.trim().eq_ignore_ascii_case("true") {
                return true;
            }
        }
    }
    false
}

/// Applies the sections of one file whose glob takes `rel` (the path from the file's folder).
pub fn apply(text: &str, rel: &str, p: &mut Props) {
    let mut on = false;
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            on = matches(&l[1..l.len() - 1], rel);
            continue;
        }
        if !on {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim().to_lowercase(), v.trim().to_lowercase());
        let unset = v == "unset";
        match k.as_str() {
            "indent_style" => p.soft_tabs = if unset { None } else { Some(v == "space") },
            "indent_size" => {
                if v == "tab" {
                    p.indent_size = None;
                } else {
                    p.indent_size = v.parse().ok();
                }
            }
            "tab_width" => p.tab_width = v.parse().ok(),
            "end_of_line" => p.crlf = if unset { None } else { Some(v == "crlf") },
            "insert_final_newline" => p.final_newline = if unset { None } else { Some(v == "true") },
            "trim_trailing_whitespace" => p.trim_trailing = if unset { None } else { Some(v == "true") },
            "max_line_length" => p.max_line = v.parse().ok(),
            _ => {}
        }
    }
}

impl Props {
    /// The size of the indent: `indent_size`, or `tab_width` with tabs.
    pub fn size(&self) -> Option<usize> {
        self.indent_size.or(self.tab_width).filter(|n| *n > 0 && *n <= 16)
    }
}

/// Whether the glob of a section takes the path: `*` (not `/`), `**`, `?`, `[abc]`, `{a,b}`,
/// `{1..3}`; a glob without `/` matches the name in any folder.
pub fn matches(glob: &str, rel: &str) -> bool {
    let glob = glob.trim();
    let (glob, path) = if glob.contains('/') { (glob.trim_start_matches('/').to_string(), rel.to_string()) } else { (glob.to_string(), rel.rsplit('/').next().unwrap_or(rel).to_string()) };
    for g in expand_braces(&glob) {
        if glob_match(&g.chars().collect::<Vec<_>>(), &path.chars().collect::<Vec<_>>()) {
            return true;
        }
    }
    false
}

/// `{a,b}` → the alternatives (`{1..3}` → 1, 2, 3).
fn expand_braces(g: &str) -> Vec<String> {
    let Some(open) = g.find('{') else { return vec![g.to_string()] };
    let Some(close) = g[open..].find('}').map(|c| open + c) else { return vec![g.to_string()] };
    let inner = &g[open + 1..close];
    let (pre, post) = (&g[..open], &g[close + 1..]);
    let alts: Vec<String> = if let Some((a, b)) = inner.split_once("..").filter(|_| !inner.contains(',')) {
        match (a.parse::<i64>(), b.parse::<i64>()) {
            (Ok(a), Ok(b)) if b >= a && b - a < 1000 => (a..=b).map(|n| n.to_string()).collect(),
            _ => vec![inner.to_string()],
        }
    } else {
        inner.split(',').map(str::to_string).collect()
    };
    let mut out = Vec::new();
    for a in alts {
        out.extend(expand_braces(&format!("{pre}{a}{post}")));
    }
    out
}

fn glob_match(g: &[char], s: &[char]) -> bool {
    if g.is_empty() {
        return s.is_empty();
    }
    match g[0] {
        '*' if g.get(1) == Some(&'*') => {
            let rest = &g[2..];
            let rest = if rest.first() == Some(&'/') { &rest[1..] } else { rest };
            (0..=s.len()).any(|i| glob_match(rest, &s[i..]) || (i > 0 && s[i - 1] == '/' && glob_match(rest, &s[i..])))
        }
        '*' => (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != '/').any(|i| glob_match(&g[1..], &s[i..])),
        '?' => !s.is_empty() && s[0] != '/' && glob_match(&g[1..], &s[1..]),
        '[' => {
            let Some(end) = g.iter().position(|c| *c == ']') else { return !s.is_empty() && s[0] == '[' && glob_match(&g[1..], &s[1..]) };
            if s.is_empty() {
                return false;
            }
            let set = &g[1..end];
            let (neg, set) = if set.first() == Some(&'!') { (true, &set[1..]) } else { (false, set) };
            let mut hit = false;
            let mut i = 0;
            while i < set.len() {
                if i + 2 < set.len() && set[i + 1] == '-' {
                    if s[0] >= set[i] && s[0] <= set[i + 2] {
                        hit = true;
                    }
                    i += 3;
                } else {
                    if s[0] == set[i] {
                        hit = true;
                    }
                    i += 1;
                }
            }
            hit != neg && glob_match(&g[end + 1..], &s[1..])
        }
        c => !s.is_empty() && s[0] == c && glob_match(&g[1..], &s[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(matches("*", "src/a.rs"));
        assert!(matches("*.rs", "src/a.rs"));
        assert!(!matches("*.rs", "src/a.py"));
        assert!(matches("*.{js,ts}", "x/y.ts"));
        assert!(matches("src/**.rs", "src/a/b.rs"));
        assert!(matches("[Mm]akefile", "Makefile"));
        assert!(matches("lib/*.c", "lib/x.c"));
        assert!(!matches("lib/*.c", "lib/a/x.c"));
        assert!(matches("file{1..3}.txt", "file2.txt"));
    }

    #[test]
    fn sections_apply_in_order() {
        let text = "root = true\n[*]\nindent_style = space\nindent_size = 4\nend_of_line = lf\ninsert_final_newline = true\n\n[*.go]\nindent_style = tab\n\n[Makefile]\nindent_style = tab\n";
        let mut p = Props::default();
        apply(text, "main.go", &mut p);
        assert_eq!(p.soft_tabs, Some(false));
        assert_eq!(p.size(), Some(4));
        assert_eq!(p.final_newline, Some(true));
        let mut p = Props::default();
        apply(text, "a/b.rs", &mut p);
        assert_eq!(p.soft_tabs, Some(true));
        assert_eq!(p.crlf, Some(false));
    }

    #[test]
    fn reads_the_files_up_the_tree() {
        let dir = std::env::temp_dir().join(format!("gcode-ec-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join(".editorconfig"), "root = true\n[*]\nindent_size = 2\nindent_style = space\n").unwrap();
        std::fs::write(dir.join("sub/.editorconfig"), "[*.py]\nindent_size = 4\n").unwrap();
        let p = for_file(&dir.join("sub/x.py"));
        assert_eq!(p.size(), Some(4));
        let p = for_file(&dir.join("sub/x.js"));
        assert_eq!(p.size(), Some(2));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
