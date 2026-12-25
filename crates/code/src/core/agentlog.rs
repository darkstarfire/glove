//! The changes of the agent, to review: for each file the agent changed, the text it had
//! before (the base). The hunks between the base and the text now are the changes; accepting
//! one moves it into the base, refusing one puts the base's lines back in the text.

use super::diff::{self, Hunk};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Changed {
    pub path: PathBuf,
    /// The text before the agent (what is accepted goes into it).
    pub base: String,
    /// The agent wrote it on the disk itself (refusing writes the file back); else the change
    /// is only in the editor (`fs/write_text_file`), not saved.
    pub on_disk: bool,
    /// The file did not exist before the agent.
    pub created: bool,
}

#[derive(Debug, Default, Clone)]
pub struct Log {
    pub files: Vec<Changed>,
}

impl Log {
    pub fn get(&self, path: &Path) -> Option<&Changed> {
        self.files.iter().find(|c| c.path == path)
    }

    /// The agent is about to change (or changed) `path`, which had `before`: the first time,
    /// that is the base; later the base stays (what was not reviewed yet is still a change).
    pub fn track(&mut self, path: &Path, before: Option<&str>, on_disk: bool) {
        if let Some(c) = self.files.iter_mut().find(|c| c.path == path) {
            c.on_disk |= on_disk;
            return;
        }
        self.files.push(Changed { path: path.to_path_buf(), base: before.unwrap_or("").to_string(), on_disk, created: before.is_none() });
    }

    /// The changes of a file, against the text it has now.
    pub fn hunks(&self, path: &Path, now: &str) -> Vec<Hunk> {
        self.get(path).map(|c| diff::diff(&c.base, now)).unwrap_or_default()
    }

    /// Accepts the hunk `k`: it is part of the base now.
    pub fn accept(&mut self, path: &Path, now: &str, k: usize) {
        let Some(c) = self.files.iter_mut().find(|c| c.path == path) else { return };
        if let Some(h) = diff::diff(&c.base, now).get(k) {
            c.base = diff::apply(&c.base, now, h);
        }
        self.settle(path, now);
    }

    /// Refuses the hunk `k`: the text with the base's lines back.
    pub fn refuse(&self, path: &Path, now: &str, k: usize) -> Option<String> {
        let c = self.get(path)?;
        let h = diff::diff(&c.base, now).get(k)?.clone();
        Some(diff::revert(&c.base, now, &h))
    }

    /// Every change of the file accepted.
    pub fn accept_file(&mut self, path: &Path) {
        self.files.retain(|c| c.path != path);
    }

    /// Every change of the file refused: the text before the agent (None: the file did not
    /// exist, it goes away).
    pub fn refuse_file(&mut self, path: &Path) -> Option<(String, bool)> {
        let i = self.files.iter().position(|c| c.path == path)?;
        let c = self.files.remove(i);
        Some((c.base, c.created))
    }

    /// A file with no change left is out of the list.
    pub fn settle(&mut self, path: &Path, now: &str) {
        if self.get(path).is_some_and(|c| c.base == now) {
            self.files.retain(|c| c.path != path);
        }
    }

    /// The lines added and taken out of a file, for the list.
    pub fn counts(&self, path: &Path, now: &str) -> (usize, usize) {
        self.hunks(path, now).iter().fold((0, 0), |(a, r), h| (a + h.new.len(), r + h.old.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_hunk_by_hunk() {
        let p = Path::new("/p/Main.java");
        let mut log = Log::default();
        let before = "class A {\n  int a;\n  int b;\n}\n";
        log.track(p, Some(before), true);
        // The agent changed two places.
        let now = "class A {\n  long a;\n  int b;\n  int c;\n}\n";
        assert_eq!(log.hunks(p, now).len(), 2);
        assert_eq!(log.counts(p, now), (2, 1));
        // A second change of the agent keeps the first base.
        log.track(p, Some(now), true);
        assert_eq!(log.get(p).unwrap().base, before);
        // Refuse the first, accept the second.
        let now = log.refuse(p, now, 0).unwrap();
        assert_eq!(now, "class A {\n  int a;\n  int b;\n  int c;\n}\n");
        log.accept(p, &now, 0);
        // Nothing left: out of the list.
        assert!(log.get(p).is_none());
    }

    #[test]
    fn a_new_file_refused_goes_away() {
        let p = Path::new("/p/New.java");
        let mut log = Log::default();
        log.track(p, None, true);
        assert_eq!(log.hunks(p, "class New {}\n").len(), 1);
        assert_eq!(log.refuse_file(p), Some((String::new(), true)));
    }
}
