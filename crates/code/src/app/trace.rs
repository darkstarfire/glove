//! `GLOVE_CODE_TRACE=file`: the time of each frame of the Code, one line per frame
//! (`F <window> <microseconds> <milliseconds since the start> <A|P>`: A is a pass that only
//! notes the drawing, the CPU preparation of the frame; P a pass that paints a region), for tools/code-bench.
//! `GLOVE_CODE_TRACE=1` writes them to the standard error.

use std::cell::RefCell;
use std::io::Write;
use std::time::{Duration, Instant};


struct Trace {
    out: Box<dyn Write>,
    start: Instant,
}

thread_local! {
    static T: RefCell<Option<Trace>> = RefCell::new(open());
}

fn open() -> Option<Trace> {
    let v = std::env::var_os("GLOVE_CODE_TRACE")?;
    let out: Box<dyn Write> = if v == "1" {
        Box::new(std::io::stderr())
    } else {
        Box::new(std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(v).ok()?))
    };
    let now = Instant::now();
    Some(Trace { out, start: now })
}

pub fn on() -> bool {
    T.with(|t| t.borrow().is_some())
}

pub fn frame(window: u32, took: Duration, notes_only: bool) {
    T.with(|t| {
        if let Some(t) = t.borrow_mut().as_mut() {
            let _ = writeln!(t.out, "F {window} {} {} {}", took.as_micros(), t.start.elapsed().as_millis(), if notes_only { 'A' } else { 'P' });
            // At once: the bench reads it while the Code runs (and the last frame before a
            // rest must be there too).
            let _ = t.out.flush();
        }
    });
}
