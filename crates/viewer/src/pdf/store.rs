//! What the viewer remembers about each book, outside the PDF: where the reading stopped,
//! the page markers, the look of the page, the words looked up. One small file per book in
//! `~/.local/share/glove/viewer/books/`, named by what identifies the document.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    /// Where the reading stopped: the page and how far down it, in points.
    pub page: usize,
    pub y: f32,
    /// "width", "page" or the zoom itself ("1.25").
    pub zoom: String,
    /// "white", "sepia" or "night".
    pub tint: String,
    pub color: [u8; 3],
    pub bookmarks: Vec<usize>,
    pub words: Vec<String>,
}

impl Default for Book {
    fn default() -> Self {
        Self { page: 0, y: 0.0, zoom: "width".into(), tint: "white".into(), color: super::model::MARKERS[0].1, bookmarks: Vec::new(), words: Vec::new() }
    }
}

impl Book {
    pub fn parse(text: &str) -> Self {
        let mut b = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "page" => b.page = v.parse().unwrap_or(0),
                "y" => b.y = v.parse::<f32>().ok().filter(|y| y.is_finite()).unwrap_or(0.0),
                "zoom" => b.zoom = v.to_string(),
                "tint" => b.tint = v.to_string(),
                "color" => {
                    let c: Vec<u8> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    if let [r, g, bl] = c[..] {
                        b.color = [r, g, bl];
                    }
                }
                "bookmarks" => b.bookmarks = v.split(',').filter_map(|n| n.trim().parse().ok()).collect(),
                // One word a line (a word never has a line break).
                "word" if !v.is_empty() => b.words.push(v.to_string()),
                _ => {}
            }
        }
        b.bookmarks.sort_unstable();
        b.bookmarks.dedup();
        b
    }

    pub fn write(&self) -> String {
        let mut s = format!("page = {}\ny = {:.1}\nzoom = {}\ntint = {}\ncolor = {},{},{}\n", self.page, self.y, self.zoom, self.tint, self.color[0], self.color[1], self.color[2]);
        let marks: Vec<String> = self.bookmarks.iter().map(|p| p.to_string()).collect();
        s.push_str(&format!("bookmarks = {}\n", marks.join(",")));
        for w in &self.words {
            s.push_str(&format!("word = {}\n", w.replace('\n', " ")));
        }
        s
    }

    /// A word looked up goes to the vocabulary of the book (once, the newest last).
    pub fn learn(&mut self, word: &str) {
        let w = word.trim();
        if w.is_empty() || w.len() > 80 {
            return;
        }
        self.words.retain(|x| !x.eq_ignore_ascii_case(w));
        self.words.push(w.to_string());
    }
}

/// The folder of the viewer's own data.
pub fn home() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    data.join("glove/viewer")
}

/// The name of the file of a book: the identity the PDF carries, or one made from where it
/// is when it has none.
pub fn id_for(doc_id: &str, path: &Path) -> String {
    let clean: String = doc_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect();
    if clean.len() >= 8 {
        return clean.to_lowercase();
    }
    // FNV-1a of the path: the same on every run.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("path-{h:016x}")
}

pub fn load(home: &Path, id: &str) -> Book {
    std::fs::read_to_string(home.join("books").join(format!("{id}.toml"))).map(|t| Book::parse(&t)).unwrap_or_default()
}

pub fn save(home: &Path, id: &str, book: &Book) -> std::io::Result<()> {
    let dir = home.join("books");
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!(".{id}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, book.write())?;
    std::fs::rename(&tmp, dir.join(format!("{id}.toml")))
}

/// Did the user agree to send selected text to the translation service?
pub fn translate_allowed(home: &Path) -> bool {
    std::fs::read_to_string(home.join("consent")).is_ok_and(|t| t.lines().any(|l| l.trim() == "translate = yes"))
}

pub fn allow_translate(home: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(home)?;
    std::fs::write(home.join("consent"), "translate = yes\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-view-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_book_comes_back_as_it_was_written() {
        let mut b = Book { page: 86, y: 312.5, zoom: "1.5".into(), tint: "sepia".into(), color: [1, 2, 3], bookmarks: vec![40, 3, 3], words: vec![] };
        b.learn("ubiquitous");
        b.learn("fox");
        b.learn("Ubiquitous");
        let d = dir("roundtrip");
        save(&d, "abc12345", &b).unwrap();
        let back = load(&d, "abc12345");
        assert_eq!(back.page, 86);
        assert_eq!(back.y, 312.5);
        assert_eq!(back.zoom, "1.5");
        assert_eq!(back.tint, "sepia");
        assert_eq!(back.color, [1, 2, 3]);
        assert_eq!(back.bookmarks, vec![3, 40]);
        assert_eq!(back.words, vec!["fox", "Ubiquitous"]);
        // No leftovers beside it.
        assert_eq!(std::fs::read_dir(d.join("books")).unwrap().count(), 1);
        // A book never seen, or a broken file: the beginning.
        assert_eq!(load(&d, "nothing"), Book::default());
        assert_eq!(Book::parse("page = x\ny = nan\ngarbage"), Book::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_name_of_the_file_of_a_book() {
        assert_eq!(id_for("AB12-cd34/../x", Path::new("/a.pdf")), "ab12cd34x");
        let a = id_for("", Path::new("/books/a.pdf"));
        assert!(a.starts_with("path-") && a.len() == 21);
        assert_eq!(a, id_for("", Path::new("/books/a.pdf")));
        assert_ne!(a, id_for("", Path::new("/books/b.pdf")));
    }

    #[test]
    fn nothing_is_allowed_before_the_user_says_so() {
        let d = dir("consent");
        assert!(!translate_allowed(&d));
        allow_translate(&d).unwrap();
        assert!(translate_allowed(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
