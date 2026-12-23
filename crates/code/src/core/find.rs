//! Find in a file (Ctrl+F): plain text or a regular expression, with case and whole word,
//! the places as char positions of the text; and the replacement of one or all.

use regex::RegexBuilder;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
}

/// The most places kept (a search for "e" in a big file).
pub const LIMIT: usize = 100_000;

impl Query {
    fn pattern(&self) -> Result<regex::Regex, String> {
        let mut p = if self.regex { self.text.clone() } else { regex::escape(&self.text) };
        if self.word {
            p = format!(r"\b(?:{p})\b");
        }
        RegexBuilder::new(&p).case_insensitive(!self.case).multi_line(true).build().map_err(|e| e.to_string())
    }

    /// The places in `text`, as (start, end) char positions.
    pub fn matches(&self, text: &str) -> Result<Vec<(usize, usize)>, String> {
        if self.text.is_empty() {
            return Ok(Vec::new());
        }
        let re = self.pattern()?;
        let mut out = Vec::new();
        // Byte → char positions, walking the text once.
        let mut char_at = 0usize;
        let mut byte_at = 0usize;
        let mut to_char = |b: usize| -> usize {
            char_at += text[byte_at..b].chars().count();
            byte_at = b;
            char_at
        };
        for m in re.find_iter(text) {
            if m.start() == m.end() {
                continue;
            }
            let a = to_char(m.start());
            let b = to_char(m.end());
            out.push((a, b));
            if out.len() >= LIMIT {
                break;
            }
        }
        Ok(out)
    }

    /// What replaces a match: the text itself, or with `$1` groups for a regular expression.
    pub fn replacement(&self, matched: &str, with: &str) -> String {
        if !self.regex {
            return with.to_string();
        }
        match self.pattern() {
            Ok(re) => re.replace(matched, with).into_owned(),
            Err(_) => with.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_case_word_and_regex() {
        let t = "Conta conta contador é Conta";
        let q = |text: &str, case, word, regex| Query { text: text.into(), case, word, regex };
        assert_eq!(q("conta", false, false, false).matches(t).unwrap().len(), 4);
        assert_eq!(q("conta", true, false, false).matches(t).unwrap(), vec![(6, 11), (12, 17)]);
        assert_eq!(q("conta", false, true, false).matches(t).unwrap().len(), 3);
        // Char positions after a multi-byte char.
        assert_eq!(q("Conta$", true, false, true).matches(t).unwrap(), vec![(23, 28)]);
        assert!(q("(", false, false, true).matches(t).is_err());
        assert_eq!(q("c(on)ta", true, false, true).replacement("conta", "[$1]"), "[on]");
    }
}
