//! What `sudo -A` runs for each question (SUDO_ASKPASS), started by the password window: takes
//! the question to the window and brings the answer. Without an answer, sudo gives up.

use std::io::{Read, Write};

fn main() {
    let answer = std::env::var_os("GLOVE_ASKPASS").and_then(|path| {
        let mut s = std::os::unix::net::UnixStream::connect(path).ok()?;
        s.write_all(std::env::args().nth(1).unwrap_or_default().as_bytes()).ok()?;
        s.shutdown(std::net::Shutdown::Write).ok()?;
        let mut a = String::new();
        s.read_to_string(&mut a).ok()?;
        Some(a)
    });
    match answer.filter(|a| !a.is_empty()) {
        Some(a) => println!("{a}"),
        None => std::process::exit(1),
    }
}
