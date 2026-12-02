//! The few INI edits the themes need (GTK settings.ini, kvantum.kvconfig, kdeglobals): read
//! and change one key, and take or put whole sections, keeping every other line as it was.

/// The value of `key` in `[section]`.
pub fn get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        let l = line.trim();
        if let Some(name) = section_name(l) {
            inside = name == section;
        } else if inside {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

/// `text` with `key` in `[section]` set to `value` (added at the end of the section, and the
/// section at the end of the file, when missing), or taken away with `None`.
pub fn set(text: &str, section: &str, key: &str, value: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    let mut seen_section = false;
    let mut done = false;
    for line in text.lines() {
        let l = line.trim();
        if let Some(name) = section_name(l) {
            if inside && !done {
                if let Some(v) = value {
                    insert_before_blank(&mut out, format!("{key}={v}"));
                }
                done = true;
            }
            inside = name == section;
            seen_section |= inside;
        } else if inside && !done {
            if let Some((k, _)) = l.split_once('=') {
                if k.trim() == key {
                    if let Some(v) = value {
                        out.push(format!("{key}={v}"));
                    }
                    done = true;
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    if !done {
        if let Some(v) = value {
            if inside {
                insert_before_blank(&mut out, format!("{key}={v}"));
            } else if !seen_section {
                if out.last().is_some_and(|l| !l.trim().is_empty()) {
                    out.push(String::new());
                }
                out.push(format!("[{section}]"));
                out.push(format!("{key}={v}"));
            }
        }
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// The sections whose name starts with `prefix`, whole (header and lines), in order.
pub fn take_sections(text: &str, prefix: &str) -> String {
    split_sections(text, prefix).0
}

/// `text` without the sections whose name starts with `prefix`, with `sections` added at the
/// end.
pub fn put_sections(text: &str, prefix: &str, sections: &str) -> String {
    let mut rest = split_sections(text, prefix).1;
    let rest_trim = rest.trim_end().to_string();
    rest = if rest_trim.is_empty() { String::new() } else { format!("{rest_trim}\n") };
    let add = sections.trim();
    if add.is_empty() {
        return rest;
    }
    if rest.is_empty() {
        format!("{add}\n")
    } else {
        format!("{rest}\n{add}\n")
    }
}

/// (sections with the prefix, everything else).
fn split_sections(text: &str, prefix: &str) -> (String, String) {
    let (mut taken, mut rest) = (String::new(), String::new());
    let mut inside = false;
    for line in text.lines() {
        if let Some(name) = section_name(line.trim()) {
            inside = name.starts_with(prefix);
        }
        let to = if inside { &mut taken } else { &mut rest };
        to.push_str(line);
        to.push('\n');
    }
    (taken, rest)
}

fn section_name(l: &str) -> Option<&str> {
    l.strip_prefix('[')?.strip_suffix(']')
}

/// Puts a line at the end of the section being written, before its trailing blank lines.
fn insert_before_blank(out: &mut Vec<String>, line: String) {
    let mut at = out.len();
    while at > 0 && out[at - 1].trim().is_empty() {
        at -= 1;
    }
    out.insert(at, line);
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "[Settings]\ngtk-theme-name=Breeze\ngtk-font-name=Noto Sans,  10\n\n[Other]\na=1\n";

    #[test]
    fn reads_a_key_of_a_section() {
        assert_eq!(get(INI, "Settings", "gtk-theme-name").as_deref(), Some("Breeze"));
        assert_eq!(get(INI, "Other", "gtk-theme-name"), None);
        assert_eq!(get(INI, "Settings", "missing"), None);
    }

    #[test]
    fn changes_adds_and_removes_keys_keeping_the_rest() {
        let s = set(INI, "Settings", "gtk-theme-name", Some("Glove-light"));
        assert_eq!(s, "[Settings]\ngtk-theme-name=Glove-light\ngtk-font-name=Noto Sans,  10\n\n[Other]\na=1\n");
        let s = set(INI, "Settings", "gtk-application-prefer-dark-theme", Some("false"));
        assert_eq!(s, "[Settings]\ngtk-theme-name=Breeze\ngtk-font-name=Noto Sans,  10\ngtk-application-prefer-dark-theme=false\n\n[Other]\na=1\n");
        let s = set(INI, "Settings", "gtk-theme-name", None);
        assert_eq!(s, "[Settings]\ngtk-font-name=Noto Sans,  10\n\n[Other]\na=1\n");
        assert_eq!(set("", "General", "theme", Some("Glove-light")), "[General]\ntheme=Glove-light\n");
        assert_eq!(set("[Other]\na=1\n", "Other", "b", Some("2")), "[Other]\na=1\nb=2\n");
        assert_eq!(set("[Other]\na=1\n", "General", "b", None), "[Other]\na=1\n");
    }

    #[test]
    fn takes_and_puts_whole_sections() {
        let kde = "[General]\nfont=Noto\n\n[Colors:Window]\nBackgroundNormal=1,2,3\n\n[Colors:View]\nForegroundNormal=4,5,6\n\n[KDE]\nx=1\n";
        let colors = take_sections(kde, "Colors:");
        assert_eq!(colors, "[Colors:Window]\nBackgroundNormal=1,2,3\n\n[Colors:View]\nForegroundNormal=4,5,6\n\n");
        let mine = "[Colors:Window]\nBackgroundNormal=9,9,9\n";
        let out = put_sections(kde, "Colors:", mine);
        assert_eq!(out, "[General]\nfont=Noto\n\n[KDE]\nx=1\n\n[Colors:Window]\nBackgroundNormal=9,9,9\n");
        // Back to the saved sections: the same sections, the rest untouched.
        let back = put_sections(&out, "Colors:", &colors);
        assert_eq!(get(&back, "Colors:View", "ForegroundNormal").as_deref(), Some("4,5,6"));
        assert_eq!(get(&back, "KDE", "x").as_deref(), Some("1"));
        assert_eq!(put_sections("", "Colors:", mine), mine);
    }
}
