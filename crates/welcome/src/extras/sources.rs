//! The package sources: turning on the parts of the official repository that have the
//! drivers and firmwares from outside (Debian: contrib, non-free, non-free-firmware;
//! Ubuntu: universe, restricted, multiverse). Pure text functions, for both formats
//! (deb822 `.sources` and the classic one-line `.list`); doing it twice changes nothing,
//! and only the lines of the official repository are touched.

use super::system::Family;
use std::path::{Path, PathBuf};

/// The parts that the extras need, by family.
pub fn wanted(family: Family) -> &'static [&'static str] {
    match family {
        Family::Debian => &["contrib", "non-free", "non-free-firmware"],
        Family::Ubuntu => &["universe", "restricted", "multiverse"],
        Family::FreeBsd | Family::Other => &[],
    }
}

/// An address of the official repository of the family.
fn official(uri: &str, family: Family) -> bool {
    let host = uri.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_lowercase();
    match family {
        Family::Debian => host == "debian.org" || host.ends_with(".debian.org"),
        Family::Ubuntu => host.ends_with("archive.ubuntu.com") || host == "security.ubuntu.com" || host == "ports.ubuntu.com",
        Family::FreeBsd | Family::Other => false,
    }
}

/// The text with the missing parts added (None: nothing to change).
pub fn add_components(text: &str, deb822: bool, family: Family) -> Option<String> {
    let out = if deb822 { deb822_add(text, family) } else { classic_add(text, family) };
    (out != text).then_some(out)
}

fn missing<'a>(have: &[&str], family: Family) -> Vec<&'a str> {
    wanted(family).iter().copied().filter(|w| !have.contains(w)).collect()
}

/// `deb [options] uri suite part part… # comment`
fn classic_add(text: &str, family: Family) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let _ = n;
        out.push_str(&classic_line(line, family).unwrap_or_else(|| line.to_string()));
    }
    out
}

fn classic_line(line: &str, family: Family) -> Option<String> {
    let body_end = line.find('#').unwrap_or(line.len());
    let body = &line[..body_end];
    // Words with where they end.
    let mut words: Vec<(&str, usize)> = Vec::new();
    let mut start = None;
    for (i, c) in body.char_indices().chain(std::iter::once((body.len(), ' '))) {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                words.push((&body[s..i], i));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    let mut it = words.iter().peekable();
    let kind = it.next()?.0;
    if kind != "deb" && kind != "deb-src" {
        return None;
    }
    if it.peek()?.0.starts_with('[') {
        while let Some((w, _)) = it.next() {
            if w.ends_with(']') {
                break;
            }
        }
    }
    let uri = it.next()?.0;
    let _suite = it.next()?;
    let parts: Vec<(&str, usize)> = it.copied().collect();
    if !official(uri, family) || parts.is_empty() {
        return None;
    }
    let have: Vec<&str> = parts.iter().map(|p| p.0).collect();
    let add = missing(&have, family);
    if add.is_empty() {
        return None;
    }
    let end = parts.last()?.1;
    Some(format!("{} {}{}", &line[..end], add.join(" "), &line[end..]))
}

/// Stanzas of `Key: value` lines separated by blank lines.
fn deb822_add(text: &str, family: Family) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len() + 64);
    let mut i = 0;
    while i < lines.len() {
        // One stanza: up to the next blank line.
        let mut j = i;
        while j < lines.len() && !lines[j].trim().is_empty() {
            j += 1;
        }
        let stanza = &lines[i..j];
        let value = |key: &str| {
            stanza.iter().find_map(|l| {
                let (k, v) = l.split_once(':')?;
                (k.trim().eq_ignore_ascii_case(key) && !l.starts_with('#')).then(|| v.trim().to_string())
            })
        };
        let uris = value("URIs").unwrap_or_default();
        let ours = uris.split_whitespace().any(|u| official(u, family));
        for l in stanza {
            let is_parts = l.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("Components")) && !l.starts_with('#');
            if ours && is_parts {
                let (k, v) = l.split_once(':').unwrap();
                let have: Vec<&str> = v.split_whitespace().collect();
                let add = missing(&have, family);
                if !add.is_empty() {
                    let nl = if l.ends_with('\n') { "\n" } else { "" };
                    out.push_str(&format!("{k}: {} {}{nl}", have.join(" "), add.join(" ")));
                    continue;
                }
            }
            out.push_str(l);
        }
        // The blank lines after it.
        while j < lines.len() && lines[j].trim().is_empty() {
            out.push_str(lines[j]);
            j += 1;
        }
        i = j;
    }
    out
}

/// The files of package sources of this computer (path, text).
pub fn files(root: &Path) -> Vec<(PathBuf, String)> {
    let mut paths = vec![root.join("etc/apt/sources.list")];
    if let Ok(d) = std::fs::read_dir(root.join("etc/apt/sources.list.d")) {
        let mut more: Vec<PathBuf> = d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "list" || x == "sources")).collect();
        more.sort();
        paths.extend(more);
    }
    paths.into_iter().filter_map(|p| std::fs::read_to_string(&p).ok().map(|t| (p, t))).collect()
}

pub fn is_deb822(path: &Path) -> bool {
    path.extension().is_some_and(|x| x == "sources")
}

/// What to write: each file that changes, with its new text.
pub fn changes(files: &[(PathBuf, String)], family: Family) -> Vec<(PathBuf, String)> {
    files.iter().filter_map(|(p, t)| add_components(t, is_deb822(p), family).map(|n| (p.clone(), n))).collect()
}

/// The official repository is there (some line of it) and already has every part.
pub fn already_on(files: &[(PathBuf, String)], family: Family) -> bool {
    let has_official = files.iter().any(|(_, t)| t.lines().any(|l| !l.trim_start().starts_with('#') && l.split_whitespace().any(|w| official(w, family))));
    has_official && changes(files, family).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEB822: &str = "Types: deb deb-src\nURIs: http://deb.debian.org/debian/\nSuites: trixie trixie-updates\nComponents: main\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n\nTypes: deb\nURIs: http://security.debian.org/debian-security/\nSuites: trixie-security\nComponents: main non-free-firmware\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n\nTypes: deb\nURIs: https://repo.example.com/apt/\nSuites: stable\nComponents: main\n";

    const CLASSIC: &str = "# See /usr/share/doc/apt\ndeb http://deb.debian.org/debian/ trixie main\ndeb-src http://deb.debian.org/debian/ trixie main # sources\ndeb [signed-by=/usr/share/keyrings/x.gpg arch=amd64] https://security.debian.org/debian-security trixie-security main contrib\n# deb http://deb.debian.org/debian/ trixie-backports main\ndeb [arch=amd64] https://packages.example.com/deb stable main\n";

    const UBUNTU: &str = "Types: deb\nURIs: http://br.archive.ubuntu.com/ubuntu/\nSuites: noble noble-updates noble-backports\nComponents: main restricted universe\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n";

    #[test]
    fn deb822_gets_the_missing_parts_only_on_official_stanzas() {
        let n = add_components(DEB822, true, Family::Debian).unwrap();
        assert!(n.contains("Components: main contrib non-free non-free-firmware\nSigned-By"));
        assert!(n.contains("Components: main non-free-firmware contrib non-free\n"));
        // The repository of someone else is untouched.
        assert!(n.ends_with("URIs: https://repo.example.com/apt/\nSuites: stable\nComponents: main\n"));
        assert_eq!(n.lines().count(), DEB822.lines().count());
        // Twice changes nothing.
        assert_eq!(add_components(&n, true, Family::Debian), None);
    }

    #[test]
    fn classic_lines_keep_options_and_comments() {
        let n = add_components(CLASSIC, false, Family::Debian).unwrap();
        let l: Vec<&str> = n.lines().collect();
        assert_eq!(l[0], "# See /usr/share/doc/apt");
        assert_eq!(l[1], "deb http://deb.debian.org/debian/ trixie main contrib non-free non-free-firmware");
        assert_eq!(l[2], "deb-src http://deb.debian.org/debian/ trixie main contrib non-free non-free-firmware # sources");
        assert_eq!(l[3], "deb [signed-by=/usr/share/keyrings/x.gpg arch=amd64] https://security.debian.org/debian-security trixie-security main contrib non-free non-free-firmware");
        assert_eq!(l[4], "# deb http://deb.debian.org/debian/ trixie-backports main");
        assert_eq!(l[5], "deb [arch=amd64] https://packages.example.com/deb stable main");
        assert_eq!(add_components(&n, false, Family::Debian), None);
    }

    #[test]
    fn ubuntu_and_mint() {
        let n = add_components(UBUNTU, true, Family::Ubuntu).unwrap();
        assert!(n.contains("Components: main restricted universe multiverse\n"));
        assert_eq!(add_components(&n, true, Family::Ubuntu), None);
        // Mint: the official lines already have everything.
        let mint = "deb http://archive.ubuntu.com/ubuntu noble main restricted universe multiverse\ndeb http://packages.linuxmint.com wilma main upstream import backport\n";
        assert_eq!(add_components(mint, false, Family::Ubuntu), None);
        let files = vec![(PathBuf::from("/etc/apt/sources.list.d/official-package-repositories.list"), mint.to_string())];
        assert!(already_on(&files, Family::Ubuntu));
    }

    #[test]
    fn already_on_needs_the_official_repository() {
        assert!(!already_on(&[], Family::Debian));
        let files = vec![(PathBuf::from("/etc/apt/sources.list.d/debian.sources"), DEB822.to_string())];
        assert!(!already_on(&files, Family::Debian));
        assert_eq!(changes(&files, Family::Debian).len(), 1);
        assert!(is_deb822(Path::new("/etc/apt/sources.list.d/debian.sources")));
        assert!(!is_deb822(Path::new("/etc/apt/sources.list")));
    }
}
