//! `glove-fingerprint-check USER`: waits for a finger of USER, for `pam_glove.so` (which runs
//! it as root and only believes what it says because it started it). A line for each thing:
//! `none` (no reader, or no finger enrolled), `preparing` (there is a finger, and the reader is
//! being turned on), `waiting`, `touch` and `lift` (a finger on the reader, being read), `finger:NAME` (the one the reader
//! compares), `retry:WHY`, `nomatch`,
//! `rest` (the reader is hot; `waiting` again when it is back), `match`.

use glove_fingerprint::{Event, Session};
use std::io::Write;

fn say(line: &str) {
    let mut out = std::io::stdout();
    if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
        std::process::exit(1);
    }
}

/// Is there a finger enrolled in `dir` (a file, somewhere in it)?
fn any_file(dir: &std::path::Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_dir() && any_file(&e.path()))))
}

fn main() {
    let Some(user) = std::env::args().nth(1).filter(|u| !u.is_empty() && !u.contains('/') && u != "." && u != "..") else {
        eprintln!("glove-fingerprint-check USER");
        std::process::exit(2);
    };
    // Where fprintd keeps the fingers: without a file of this account there is nothing to
    // ask, and the password does not wait for the service to start.
    if !any_file(&std::path::Path::new("/var/lib/fprint").join(&user)) {
        return say("none");
    }
    say("preparing");
    let s = Session::verify(&user);
    while let Some(e) = s.next() {
        match e {
            Event::Ready(_) => say("waiting"),
            Event::Rest => say("rest"),
            Event::Finger(f) => say(&format!("finger:{f}")),
            Event::Touch(on) => say(if on { "touch" } else { "lift" }),
            Event::Retry(r) => say(&format!("retry:{}", r.id())),
            Event::NoMatch => say("nomatch"),
            Event::Done => return say("match"),
            Event::Failed(_) => return say("none"),
            Event::Stage => {}
        }
    }
    say("none");
}
