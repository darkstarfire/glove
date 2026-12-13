//! Looking something up without leaving the page: the dictionaries installed, the
//! translation (an internet service, only after the user agreed) and Wikipedia.

use glove_dictionary::dict::{normalize, Dict};

/// The forms to look a word up by: as written, then without the common endings of
/// English and Portuguese ("studies" → "study", "running" → "run", "lições" → "lição").
pub fn candidates(word: &str) -> Vec<String> {
    let w = word.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut out = vec![w.clone()];
    let mut add = |s: String| {
        if s.chars().count() >= 2 && !out.contains(&s) {
            out.push(s);
        }
    };
    let cut = |end: &str, put: &str| w.strip_suffix(end).map(|stem| format!("{stem}{put}"));
    for (end, put) in [("'s", ""), ("’s", ""), ("ies", "y"), ("ões", "ão"), ("ães", "ão"), ("ns", "m"), ("es", ""), ("s", ""), ("ied", "y"), ("ed", ""), ("ed", "e"), ("ing", ""), ("ing", "e"), ("ly", ""), ("mente", "")] {
        if let Some(s) = cut(end, put) {
            // "running" → "runn" → "run".
            let cs: Vec<char> = s.chars().collect();
            let doubled = put.is_empty() && cs.len() >= 3 && cs[cs.len() - 1] == cs[cs.len() - 2];
            add(s.clone());
            if doubled {
                add(cs[..cs.len() - 1].iter().collect());
            }
        }
    }
    out
}

pub struct Definition {
    pub dict: String,
    pub word: String,
    pub text: String,
}

/// The definitions of `word` in the dictionaries: of the first form of it that any of
/// them has.
pub fn define(dicts: &[Dict], word: &str) -> Vec<Definition> {
    for c in candidates(word) {
        let norm = normalize(&c);
        let mut out = Vec::new();
        for d in dicts {
            for i in d.prefix(&norm, 12) {
                if d.entries[i].norm == norm {
                    let text = d.definition(i);
                    if !text.trim().is_empty() {
                        out.push(Definition { dict: d.name.clone(), word: d.entries[i].word.clone(), text });
                    }
                    break;
                }
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    Vec::new()
}

/// The service takes 500 bytes a request: the text cut at a character, and whether it was.
pub fn clip(text: &str, max: usize) -> (String, bool) {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.len() <= max {
        return (t, false);
    }
    let mut end = max;
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    (t[..end].to_string(), true)
}

/// The language translations go to: the one of the system.
pub fn target_language() -> &'static str {
    if glove_config::idioma().starts_with("pt") { "pt-BR" } else { "en" }
}

/// The text of the translation in the answer of the service.
pub fn parse_translation(json: &str) -> Option<String> {
    let key = "\"translatedText\":";
    let rest = json[json.find(key)? + key.len()..].trim_start();
    let mut chars = rest.strip_prefix('"')?.chars();
    let mut out = String::new();
    let mut high: Option<u32> = None;
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => {}
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let v = u32::from_str_radix(&hex, 16).ok()?;
                    match (high.take(), v) {
                        (Some(h), 0xDC00..=0xDFFF) => out.push(char::from_u32(0x10000 + ((h - 0xD800) << 10) + (v - 0xDC00))?),
                        (_, 0xD800..=0xDBFF) => high = Some(v),
                        _ => out.push(char::from_u32(v)?),
                    }
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

/// What is run to translate: nothing of the user but the text goes (no name, no address,
/// no file name). Only called after the user agreed.
pub fn translate_command(text: &str, target: &str) -> Vec<String> {
    vec!["curl".into(), "-s".into(), "--max-time".into(), "10".into(), "-G".into(), "https://api.mymemory.translated.net/get".into(), "--data-urlencode".into(), format!("q={text}"), "--data-urlencode".into(), format!("langpair=Autodetect|{target}")]
}

/// Translates `text` (blocks: for a thread). `allowed` is the user's agreement: without it
/// nothing leaves the computer.
pub fn translate(text: &str, target: &str, allowed: bool) -> Result<String, String> {
    if !allowed {
        return Err("not allowed".into());
    }
    let cmd = translate_command(text, target);
    let out = std::process::Command::new(&cmd[0]).args(&cmd[1..]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(glove_config::tr!("Sem resposta do serviço de tradução (a internet está ligada?).").into());
    }
    parse_translation(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| glove_config::tr!("O serviço de tradução não devolveu uma tradução.").into())
}

fn percent(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The page of Wikipedia that searches for `text`, in the language of the system.
pub fn wikipedia_url(text: &str) -> String {
    let lang = if glove_config::idioma().starts_with("pt") { "pt" } else { "en" };
    let (t, _) = clip(text, 200);
    format!("https://{lang}.wikipedia.org/wiki/Special:Search?search={}", percent(&t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_found_by_its_plain_form() {
        assert!(candidates("studies").contains(&"study".to_string()));
        assert!(candidates("Running,").contains(&"run".to_string()));
        assert!(candidates("loved").contains(&"love".to_string()));
        assert!(candidates("lições").contains(&"lição".to_string()));
        assert_eq!(candidates("fox")[0], "fox");
        let d = std::env::temp_dir().join(format!("glove-view-dict-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // A dictionary in the dictd format: the text, and an index of word, place and size.
        let b64 = |mut n: usize| {
            let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut s = vec![abc[n % 64]];
            n /= 64;
            while n > 0 {
                s.insert(0, abc[n % 64]);
                n /= 64;
            }
            String::from_utf8(s).unwrap()
        };
        let (mut text, mut index) = (String::new(), String::new());
        for (w, def) in [("fox", "a wild animal"), ("study", "to learn")] {
            let entry = format!("{w}\n   {def}\n");
            index.push_str(&format!("{w}\t{}\t{}\n", b64(text.len()), b64(entry.len())));
            text.push_str(&entry);
        }
        std::fs::write(d.join("test.dict"), text).unwrap();
        std::fs::write(d.join("test.index"), index).unwrap();
        let dicts = glove_dictionary::dict::load_all(&[d.clone()]);
        assert_eq!(dicts.len(), 1);
        let found = define(&dicts, "Studies");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].word, "study");
        assert!(found[0].text.contains("to learn"));
        assert!(define(&dicts, "zebra").is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_goes_out_without_the_agreement() {
        // Not allowed: no command runs at all (the error comes before it).
        assert_eq!(translate("the fox", "pt-BR", false), Err("not allowed".to_string()));
        // And what would run carries the text and the languages, nothing else.
        let cmd = translate_command("the fox", "pt-BR");
        assert_eq!(cmd[0], "curl");
        assert!(cmd.contains(&"q=the fox".to_string()) && cmd.contains(&"langpair=Autodetect|pt-BR".to_string()));
        assert!(!cmd.iter().any(|a| a.contains("de=") || a.contains('@')));
    }

    #[test]
    fn the_answer_of_the_service() {
        let j = r#"{"responseData":{"translatedText":"a raposa é \"rápida\" 😀","match":1},"quotaFinished":false}"#;
        assert_eq!(parse_translation(j).unwrap(), "a raposa é \"rápida\" 😀");
        assert_eq!(parse_translation("{}"), None);
        assert_eq!(parse_translation(r#"{"translatedText":""}"#), None);
    }

    #[test]
    fn long_text_is_cut_at_a_character() {
        let (t, cut) = clip("a  b\nc", 480);
        assert_eq!((t.as_str(), cut), ("a b c", false));
        let (t, cut) = clip(&"é".repeat(300), 481);
        assert!(cut && t.len() == 480 && t.chars().all(|c| c == 'é'));
        assert!(wikipedia_url("quick fox & co").ends_with("search=quick%20fox%20%26%20co"));
    }
}
