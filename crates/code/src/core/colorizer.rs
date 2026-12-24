//! The colors of the code in a thread of their own, so typing never waits for them: the
//! app asks for the colors of a version of the text and, until they arrive, keeps drawing
//! the ones it has. The answers wake the window through a pipe (the kit watches its
//! descriptor), so nothing polls.

use super::highlight::{highlight, Kind};
use super::syntax::Syntax;
use super::lang::Language;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Above this the file stays without colors (the editor still opens it).
pub const MAX_CHARS: usize = 20_000_000;

/// The colored ranges of each line, in char offsets inside the line.
pub type LineSpans = Vec<Vec<(usize, usize, Kind)>>;

/// Colors of one version of one document.
pub struct Colored {
    pub doc: u64,
    pub version: u64,
    pub lines: LineSpans,
}

struct Job {
    /// 0 with no text: the extensions changed (the grammars are looked for again).
    doc: u64,
    version: u64,
    /// The text (a rope: copied here costs nothing, made a string on this thread).
    text: ropey::Rope,
    lang: &'static Language,
    brackets: bool,
}

/// A pipe that wakes the window: the threads write a byte, the window reads them all.
pub struct Waker {
    read: OwnedFd,
    write: RawFd,
}

impl Waker {
    pub fn new() -> std::io::Result<Self> {
        let mut fds = [0; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { read: unsafe { OwnedFd::from_raw_fd(fds[0]) }, write: fds[1] })
    }
    /// The descriptor for the window to watch.
    pub fn fd(&self) -> RawFd {
        self.read.as_raw_fd()
    }
    /// What a thread calls to wake the window.
    pub fn handle(&self) -> WakeHandle {
        WakeHandle(self.write)
    }
    /// Empties the pipe (after waking).
    pub fn drain(&self) {
        let mut buf = [0u8; 256];
        while unsafe { libc::read(self.read.as_raw_fd(), buf.as_mut_ptr() as *mut _, buf.len()) } > 0 {}
    }
}

#[derive(Clone, Copy)]
pub struct WakeHandle(RawFd);
impl WakeHandle {
    pub fn wake(&self) {
        let b = [1u8];
        unsafe { libc::write(self.0, b.as_ptr() as *const _, 1) };
    }
}

pub struct Colorizer {
    jobs: Sender<Job>,
    done: Receiver<Colored>,
}

impl Colorizer {
    pub fn new(wake: WakeHandle) -> Self {
        let (jobs, rx) = channel::<Job>();
        let (tx, done) = channel();
        std::thread::Builder::new()
            .name("gcode-cores".into())
            .spawn(move || {
                // The tree-sitter grammars of the extensions (made on the first use).
                let mut syntax: Option<Syntax> = None;
                while let Ok(mut job) = rx.recv() {
                    if job.doc == 0 {
                        if let Some(s) = syntax.as_mut() {
                            s.reset();
                        }
                        continue;
                    }
                    // Only the newest request of each document counts.
                    let mut later = Vec::new();
                    while let Ok(j) = rx.try_recv() {
                        if j.doc == job.doc {
                            job = j;
                        } else {
                            later.retain(|l: &Job| l.doc != j.doc);
                            later.push(j);
                        }
                    }
                    for j in std::iter::once(job).chain(later) {
                        if j.doc == 0 {
                            continue;
                        }
                        let s = syntax.get_or_insert_with(Syntax::new);
                        let text = j.text.to_string();
                        let ts = if j.lang.id == "plaintext" { None } else { s.highlight_doc(j.doc, &text, j.lang) };
                        let lines = match ts {
                            Some(spans) => spans_to_lines(&text, spans, j.lang, j.brackets),
                            None => line_spans_with(&text, j.lang, j.brackets),
                        };
                        if tx.send(Colored { doc: j.doc, version: j.version, lines }).is_err() {
                            return;
                        }
                        wake.wake();
                    }
                }
            })
            .expect("thread das cores");
        Self { jobs, done }
    }

    pub fn request(&self, doc: u64, version: u64, text: &ropey::Rope, lang: &'static Language, brackets: bool) {
        if text.len_bytes() > MAX_CHARS {
            return;
        }
        let _ = self.jobs.send(Job { doc, version, text: text.clone(), lang, brackets });
    }

    /// The extensions changed (installed or removed).
    pub fn extensions_changed(&self) {
        let _ = self.jobs.send(Job { doc: 0, version: 0, text: ropey::Rope::new(), lang: super::lang::plain(), brackets: false });
    }

    pub fn poll(&self) -> Vec<Colored> {
        self.done.try_iter().collect()
    }
}

/// The colors of the whole text, split by line, in char offsets.
pub fn line_spans(text: &str, lang: &Language) -> LineSpans {
    line_spans_with(text, lang, false)
}

/// The brackets outside strings and comments, colored by depth (each kind of bracket counts
/// its own depth, as the VS Code does).
fn bracket_spans(text: &str, spans: &[(std::ops::Range<usize>, Kind)]) -> Vec<(std::ops::Range<usize>, Kind)> {
    const KINDS: [Kind; 3] = [Kind::Bracket1, Kind::Bracket2, Kind::Bracket3];
    let mut out = Vec::new();
    let mut depth = [0usize; 3];
    let mut si = 0;
    for (b, ch) in text.char_indices() {
        let k = match ch {
            '(' | ')' => 0,
            '[' | ']' => 1,
            '{' | '}' => 2,
            _ => continue,
        };
        while si < spans.len() && spans[si].0.end <= b {
            si += 1;
        }
        if si < spans.len() && spans[si].0.start <= b && matches!(spans[si].1, Kind::String | Kind::Comment) {
            continue;
        }
        if si < spans.len() && spans[si].0.start <= b {
            continue;
        }
        let open = matches!(ch, '(' | '[' | '{');
        let d = if open {
            depth[k] += 1;
            depth[k] - 1
        } else {
            depth[k] = depth[k].saturating_sub(1);
            depth[k]
        };
        out.push((b..b + 1, KINDS[d % 3]));
    }
    out
}

/// The colors, with the brackets by depth when `brackets`.
pub fn line_spans_with(text: &str, lang: &Language, brackets: bool) -> LineSpans {
    spans_to_lines(text, highlight(text, lang), lang, brackets)
}

/// The spans of the whole text (bytes) by line (chars), with the brackets by depth.
pub fn spans_to_lines(text: &str, mut spans: Vec<(std::ops::Range<usize>, Kind)>, lang: &Language, brackets: bool) -> LineSpans {
    if brackets && lang.id != "plaintext" && lang.id != "markdown" {
        let b = bracket_spans(text, &spans);
        if !b.is_empty() {
            spans.extend(b);
            spans.sort_by_key(|s| s.0.start);
        }
    }
    let mut out: LineSpans = vec![Vec::new()];
    // Walk the text once, keeping the line and the char column of each byte.
    let mut si = 0;
    let mut open: Option<(usize, Kind)> = None; // span open on this line: (start col, kind)
    let mut col = 0usize;
    for (b, ch) in text.char_indices() {
        // Spans that start here.
        if open.is_none() {
            while si < spans.len() && spans[si].0.end <= b {
                si += 1;
            }
            if si < spans.len() && spans[si].0.start <= b && b < spans[si].0.end {
                open = Some((col, spans[si].1));
            }
        }
        if ch == '\n' {
            if let Some((start, k)) = open.take() {
                if col > start {
                    out.last_mut().unwrap().push((start, col, k));
                }
                // The span goes on to the next line.
                if si < spans.len() && b + 1 < spans[si].0.end {
                    open = Some((0, k));
                }
            }
            out.push(Vec::new());
            col = 0;
            continue;
        }
        col += 1;
        if let Some((start, k)) = open {
            if si < spans.len() && b + ch.len_utf8() >= spans[si].0.end {
                out.last_mut().unwrap().push((start, col, k));
                open = None;
                si += 1;
            }
        }
    }
    if let Some((start, k)) = open {
        if col > start {
            out.last_mut().unwrap().push((start, col, k));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::lang::by_id;

    #[test]
    fn spans_split_by_line() {
        let java = by_id("java").unwrap();
        let text = "int a = 1; /* um\ndois */ String s = \"é\";\n";
        let l = line_spans(text, java);
        assert_eq!(l.len(), 3);
        // "int" is a keyword or type at the start of line 0.
        assert!(l[0].iter().any(|(a, b, _)| *a == 0 && *b == 3));
        // The comment ends on line 1 at col 7 ("dois */").
        assert!(l[1].iter().any(|(a, b, k)| *a == 0 && *b == 7 && *k == Kind::Comment));
        // The string "é" in chars: `String s = "é";` → quote at col 19 (after "dois */ String s = ").
        let s = l[1].iter().find(|(_, _, k)| *k == Kind::String).unwrap();
        assert_eq!(s.1 - s.0, 3);
    }

    #[test]
    fn the_thread_answers_and_wakes() {
        let w = Waker::new().unwrap();
        let c = Colorizer::new(w.handle());
        c.request(1, 7, &ropey::Rope::from_str("fn main() {}\n"), by_id("rust").unwrap(), true);
        let mut got = Vec::new();
        for _ in 0..200 {
            got = c.poll();
            if !got.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(got[0].version, 7);
        assert!(!got[0].lines[0].is_empty());
        w.drain();
    }
}
