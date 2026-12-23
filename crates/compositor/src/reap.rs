//! The programs Glove starts and lets go (the apps, `xdg-open`, `busctl`…): the main loop
//! takes them back when they end, so they do not stay as zombies.
//!
//! Only these: the ones a part of Glove waits for itself (`nmcli`, `wpctl`, the recording's
//! ffmpeg) it takes back on its own. A `waitpid(-1)` here took those too, and whoever was
//! waiting got "no such child": the Wi-Fi icon went away, a reading of the volume failed.

use std::process::Child;
use std::sync::Mutex;

static DETACHED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A program Glove let go: the main loop takes it back when it ends.
pub fn detach(pid: u32) {
    if let Ok(mut v) = DETACHED.lock() {
        v.push(pid);
    }
}

/// `spawn()` of a program nobody waits for: `.spawn().map(reap::detached)`.
pub fn detached(c: Child) -> Child {
    detach(c.id());
    c
}

/// Takes back the programs let go that ended: `done(pid, status)` for each.
pub fn reap(mut done: impl FnMut(u32, i32)) {
    let ended: Vec<(u32, i32)> = {
        let Ok(mut v) = DETACHED.lock() else { return };
        let mut ended = Vec::new();
        v.retain(|&pid| {
            let mut status: libc::c_int = 0;
            match unsafe { libc::waitpid(pid as libc::pid_t, &mut status, libc::WNOHANG) } {
                0 => true,
                // Ended (or no longer a child of Glove: nothing to wait for).
                r if r > 0 => {
                    ended.push((pid, status));
                    false
                }
                _ => false,
            }
        });
        ended
    };
    for (pid, status) in ended {
        done(pid, status);
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    #[test]
    fn only_what_was_let_go_is_taken_back() {
        let mine = Command::new("true").spawn().map(super::detached).unwrap();
        let mut waited = Command::new("true").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let mut seen = Vec::new();
        super::reap(|pid, _| seen.push(pid));
        assert_eq!(seen, vec![mine.id()]);
        // The other one is still there for whoever waits for it.
        assert!(waited.wait().unwrap().success());
    }
}
