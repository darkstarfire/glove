//! The session log (`glove --log FILE [FIFO]`). The session script sends the output of the
//! compositor and of every app through a FIFO to this process, which writes the file and
//! keeps it small: a line repeated without end (a stuck app writing the same error, as the
//! NVIDIA driver did, 8 GB in half an hour) becomes one line and a count, and past `HEAD`
//! only the latest lines stay, after a note of how many were left out. A process of its own:
//! it outlives a crash of the compositor and writes its last words.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The start of the session, kept whole.
const HEAD: u64 = 16 << 20;
/// The latest lines kept past the start.
const TAIL: usize = 2 << 20;
/// A line longer than this is cut in pieces.
const LINE: u64 = 8 << 10;

/// Where the log goes: a file (and a buffer in the tests) that can be cut to a length.
trait Sink: Write + Seek {
    fn cut(&mut self, len: u64);
}

impl Sink for File {
    fn cut(&mut self, len: u64) {
        let _ = self.set_len(len);
    }
}

#[cfg(test)]
impl Sink for std::io::Cursor<Vec<u8>> {
    fn cut(&mut self, len: u64) {
        self.get_mut().truncate(len as usize);
    }
}

struct Log<W: Sink> {
    file: W,
    /// Bytes of the start written; past `HEAD` the rest goes to `tail`.
    written: u64,
    full: bool,
    last: Vec<u8>,
    repeats: u64,
    tail: VecDeque<Vec<u8>>,
    tail_bytes: usize,
    /// Lines that fell out of `tail`.
    omitted: u64,
    dirty: bool,
}

impl<W: Sink> Log<W> {
    fn new(file: W) -> Self {
        Self { file, written: 0, full: false, last: Vec::new(), repeats: 0, tail: VecDeque::new(), tail_bytes: 0, omitted: 0, dirty: false }
    }

    fn line(&mut self, l: &[u8]) {
        if !l.is_empty() && l == self.last.as_slice() {
            self.repeats += 1;
            return;
        }
        self.end_run();
        self.last = l.to_vec();
        self.put(l.to_vec());
    }

    /// The count of the line repeated so far (the line itself stays the one to compare).
    fn end_run(&mut self) {
        if self.repeats > 0 {
            let n = format!("glove: (a linha acima se repetiu mais {} vezes)\n", self.repeats);
            self.repeats = 0;
            self.put(n.into_bytes());
        }
    }

    fn put(&mut self, l: Vec<u8>) {
        if !self.full {
            if self.file.write_all(&l).is_ok() {
                self.written += l.len() as u64;
            }
            let _ = self.file.flush();
            self.full = self.written >= HEAD;
            return;
        }
        self.tail_bytes += l.len();
        self.tail.push_back(l);
        while self.tail_bytes > TAIL {
            match self.tail.pop_front() {
                Some(o) => {
                    self.tail_bytes -= o.len();
                    self.omitted += 1;
                }
                None => break,
            }
        }
        self.dirty = true;
    }

    /// Once a second and at the end: a repetition still going is counted, and the latest
    /// lines are written again after the start.
    fn flush(&mut self) {
        self.end_run();
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut buf = format!("\nglove: o registro passou de {} MB; {} linhas do meio ficaram de fora, seguem as últimas\n\n", HEAD >> 20, self.omitted).into_bytes();
        for l in &self.tail {
            buf.extend_from_slice(l);
        }
        if self.file.seek(SeekFrom::Start(self.written)).is_ok() && self.file.write_all(&buf).is_ok() {
            self.file.cut(self.written + buf.len() as u64);
            let _ = self.file.flush();
        }
    }
}

/// Reads `input` to the end (when the compositor and every app let go of the FIFO).
fn pump<W: Sink>(input: impl Read, log: &Mutex<Log<W>>) {
    let mut reader = BufReader::with_capacity(64 << 10, input);
    let mut buf = Vec::with_capacity(1024);
    loop {
        buf.clear();
        match (&mut reader).take(LINE).read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if buf.last() != Some(&b'\n') {
                    buf.push(b'\n');
                }
                if let Ok(mut l) = log.lock() {
                    l.line(&buf);
                }
            }
        }
    }
    if let Ok(mut l) = log.lock() {
        l.flush();
    }
}

/// `glove --log FILE [FIFO]`: the session log, read from the standard input.
pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let path = args.first().ok_or("glove --log FILE [FIFO]")?;
    // The session ends with the compositor; the log stays until the last app lets go.
    unsafe {
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    // The FIFO is already open (the standard input): its name is not needed any more.
    if let Some(fifo) = args.get(1) {
        let _ = std::fs::remove_file(fifo);
    }
    let file = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(path)?;
    let log = Arc::new(Mutex::new(Log::new(file)));
    let ticker = log.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if let Ok(mut l) = ticker.lock() {
                l.flush();
                let _ = l.file.sync_data();
            }
        }
    });
    pump(std::io::stdin().lock(), &log);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn text(l: &Log<Cursor<Vec<u8>>>) -> String {
        String::from_utf8_lossy(l.file.get_ref()).into_owned()
    }

    #[test]
    fn repeticoes_viram_uma_linha() {
        let mut l = Log::new(Cursor::new(Vec::new()));
        for _ in 0..1000 {
            l.line(b"Protocol error 2 on object wp_viewport@30\n");
        }
        l.line(b"outra\n");
        assert_eq!(text(&l), "Protocol error 2 on object wp_viewport@30\nglove: (a linha acima se repetiu mais 999 vezes)\noutra\n");
    }

    #[test]
    fn repeticao_em_curso_e_contada_no_tique() {
        let mut l = Log::new(Cursor::new(Vec::new()));
        for _ in 0..5 {
            l.line(b"x\n");
        }
        l.flush();
        l.line(b"x\n");
        l.flush();
        assert_eq!(text(&l), "x\nglove: (a linha acima se repetiu mais 4 vezes)\nglove: (a linha acima se repetiu mais 1 vezes)\n");
    }

    #[test]
    fn passou_do_inicio_ficam_as_ultimas() {
        let mut l = Log::new(Cursor::new(Vec::new()));
        let mut n = 0u64;
        while !l.full {
            l.line(format!("linha {n:08}\n").as_bytes());
            n += 1;
        }
        let head = l.written;
        let lines = (TAIL as u64 / 14) * 3;
        for k in 0..lines {
            l.line(format!("depois {k:07}\n").as_bytes());
        }
        l.flush();
        let t = text(&l);
        assert!(t.len() as u64 <= head + TAIL as u64 + 200);
        assert!(t.contains("linhas do meio ficaram de fora"));
        assert!(t.ends_with(&format!("depois {:07}\n", lines - 1)));
        assert!(t.starts_with("linha 00000000\n"));
    }
}
