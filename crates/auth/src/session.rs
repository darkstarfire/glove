//! A finger for the commands that the apps of Glove run with sudo. There is no password to give
//! them, so sudo authorizes this process (`sudo -A -v`, with the PAM service glove-sudo, where
//! `pam_glove.so` waits for the finger) and it runs their commands, one after the other, until
//! the app lets go. sudo keeps the authorization by the process that called it: it serves nobody
//! else, and it is forgotten at the end.

use crate::finger::Said;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The PAM service that takes a finger (installed with /etc/sudoers.d/glove).
const SERVICE: &str = "/etc/pam.d/glove-sudo";
const QUESTION: &str = "glove-auth-method:";

/// The program that takes the questions of sudo to the window: next to this one or, installed,
/// in ../lib/glove.
fn askpass() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join("../lib/glove/glove-askpass"), dir.join("glove-askpass")].into_iter().find(|p| p.exists())
}

/// Whether a finger can serve here (whether there is one, sudo's module says).
pub fn possible() -> bool {
    cfg!(target_os = "linux") && std::path::Path::new(SERVICE).exists() && askpass().is_some()
}

/// Waits for the finger until it comes, the module gives up on it, or `on` is let go.
pub fn wait(on: &Receiver<()>, tell: &Sender<Said>) {
    let r = ask_sudo(on, tell);
    let _ = tell.send(if r == Some(true) { Said::Right } else { Said::NoFinger });
}

fn door_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(format!("glove-askpass-{}", std::process::id())))
}

/// The window closed: a sudo still waiting for the finger has nobody to ask, and gives up.
pub fn close() {
    if let Some(p) = door_path() {
        let _ = std::fs::remove_file(p);
    }
}

fn ask_sudo(on: &Receiver<()>, tell: &Sender<Said>) -> Option<bool> {
    // The folder is only of this user (0700).
    let path = door_path()?;
    let _ = std::fs::remove_file(&path);
    let door = UnixListener::bind(&path).ok()?;
    door.set_nonblocking(true).ok()?;
    // Without a terminal, sudo ties the authorization to this process, and not to a terminal
    // that others use too.
    unsafe { libc::setsid() };
    let child = Command::new("sudo").args(["-A", "-v"]).env("SUDO_ASKPASS", askpass()?).env("GLOVE_ASKPASS", &path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let r = child.ok().and_then(|mut c| {
        let mut door = Some(door);
        loop {
            if let Ok(Some(s)) = c.try_wait() {
                return Some(s.success());
            }
            let answered = match door.as_ref().map(|d| d.accept()) {
                Some(Ok((mut s, _))) => {
                    let _ = s.set_nonblocking(false);
                    let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut q = String::new();
                    let _ = s.read_to_string(&mut q);
                    let waiting = !matches!(on.try_recv(), Err(TryRecvError::Disconnected));
                    match q.trim().strip_prefix(QUESTION) {
                        Some(state) if waiting => {
                            let _ = tell.send(Said::Finger(state.to_string()));
                            s.write_all(b"fingerprint").is_ok()
                        }
                        // The password: the window checks it by itself. No answer, and no more
                        // questions: sudo gives up.
                        _ => {
                            door = None;
                            let _ = std::fs::remove_file(&path);
                            false
                        }
                    }
                }
                _ => false,
            };
            if !answered {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    });
    let _ = std::fs::remove_file(&path);
    r
}

fn sudo(args: &[&str]) -> bool {
    Command::new("sudo").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// One command from the app: how many arguments, in a line, and each one ended by a zero.
fn command(input: &mut impl BufRead) -> Option<Vec<String>> {
    let mut n = String::new();
    input.read_line(&mut n).ok().filter(|r| *r > 0)?;
    let n: usize = n.trim().parse().ok().filter(|n| (1..=4096).contains(n))?;
    (0..n)
        .map(|_| {
            let mut a = Vec::new();
            input.read_until(0, &mut a).ok()?;
            (a.pop() == Some(0)).then(|| String::from_utf8(a).ok())?
        })
        .collect()
}

/// Runs the commands that come in the input, until it closes. Each line that they write goes
/// with an "o" (output) or an "e" (error) before it, and the end is "x" and the code.
pub fn serve() -> i32 {
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let say = |out: &Mutex<std::io::Stdout>, kind: u8, line: &[u8]| {
        if let Ok(mut o) = out.lock() {
            // The app may be gone: the command finishes all the same.
            let _ = o.write_all(&[&[kind], line, b"\n"].concat()).and_then(|_| o.flush());
        }
    };
    say(&out, 1, &glove_config::senha::READY.as_bytes()[1..]);
    let mut input = BufReader::new(std::io::stdin());
    while let Some(args) = command(&mut input) {
        let child = Command::new("sudo").arg("-n").arg("--").args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                say(&out, b'e', format!("sudo: {e}").as_bytes());
                say(&out, b'x', b"127");
                continue;
            }
        };
        let mut pipes: Vec<(u8, Box<dyn Read + Send>)> = Vec::new();
        pipes.extend(child.stdout.take().map(|p| (b'o', Box::new(p) as Box<dyn Read + Send>)));
        pipes.extend(child.stderr.take().map(|p| (b'e', Box::new(p) as Box<dyn Read + Send>)));
        // A long command (an update) does not let the authorization expire for the next one.
        let (done, over) = std::sync::mpsc::channel::<()>();
        let code = std::thread::scope(|s| {
            s.spawn(move || {
                while over.recv_timeout(Duration::from_secs(120)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                    sudo(&["-n", "-v"]);
                }
            });
            for (kind, pipe) in pipes {
                let (out, say) = (&out, &say);
                s.spawn(move || {
                    let mut pipe = BufReader::new(pipe);
                    let mut l = Vec::new();
                    while pipe.read_until(b'\n', &mut l).is_ok_and(|n| n > 0) {
                        say(out, kind, l.strip_suffix(b"\n").unwrap_or(&l));
                        l.clear();
                    }
                });
            }
            let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
            drop(done);
            code
        });
        say(&out, b'x', code.to_string().as_bytes());
    }
    sudo(&["-k"]);
    0
}

#[cfg(test)]
mod tests {
    use super::command;

    #[test]
    fn a_command_comes_whole_or_not_at_all() {
        let mut i = std::io::Cursor::new(b"3\nsh\0-c\0echo 'a\nb'\x001\nls\0".to_vec());
        assert_eq!(command(&mut i).unwrap(), ["sh", "-c", "echo 'a\nb'"]);
        assert_eq!(command(&mut i).unwrap(), ["ls"]);
        assert!(command(&mut i).is_none());
        for bad in [&b"2\nrm\0"[..], b"2\nrm\0-r", b"0\n", b"x\n", b""] {
            assert!(command(&mut std::io::Cursor::new(bad.to_vec())).is_none());
        }
    }
}
