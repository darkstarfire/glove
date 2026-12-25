//! GameMode (Feral): whether it can really change the processor. Its rule only lets people
//! of the `gamemode` group do it, and Debian's package brings the group's description
//! (sysusers.d) without creating it: installed alone, GameMode answers every game and the
//! processor never leaves its normal mode.

use std::path::Path;

pub const GROUP: &str = "gamemode";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Missing,
    /// Installed, but the system refuses what it asks.
    Refused,
    Ready,
}

/// The state for the person running this.
pub fn state() -> State {
    state_in(Path::new("/"), &user_name())
}

/// The system reads the groups at each request: being in the list is enough, without
/// leaving the session.
pub fn state_in(root: &Path, user: &str) -> State {
    if !root.join("usr/bin/gamemoded").exists() {
        return State::Missing;
    }
    let groups = std::fs::read_to_string(root.join("etc/group")).unwrap_or_default();
    if in_group(&groups, GROUP, user) {
        State::Ready
    } else {
        State::Refused
    }
}

/// `user` is a member of `group` in the text of /etc/group.
fn in_group(text: &str, group: &str, user: &str) -> bool {
    !user.is_empty()
        && text.lines().any(|l| {
            let mut f = l.split(':');
            f.next() == Some(group) && f.nth(2).is_some_and(|m| m.split(',').any(|u| u.trim() == user))
        })
}

fn user_name() -> String {
    // SAFETY: getpwuid returns null or a valid entry, copied before any other call.
    unsafe {
        let p = libc::getpwuid(libc::getuid());
        if p.is_null() || (*p).pw_name.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr((*p).pw_name).to_string_lossy().into_owned()
    }
}

/// The processor's mode now (`performance`, `schedutil`…), where the system says it.
pub fn governor() -> Option<String> {
    let g = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").ok()?;
    let g = g.trim();
    (!g.is_empty()).then(|| g.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_member_of_the_group_is_ready() {
        let d = std::env::temp_dir().join(format!("glove-gamemode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("usr/bin")).unwrap();
        std::fs::create_dir_all(d.join("etc")).unwrap();
        let group = |t: &str| std::fs::write(d.join("etc/group"), t).unwrap();
        group("gamemode:x:988:ana\n");
        assert_eq!(state_in(&d, "ana"), State::Missing);
        std::fs::write(d.join("usr/bin/gamemoded"), "").unwrap();
        assert_eq!(state_in(&d, "ana"), State::Ready);
        // Debian's package alone: no group at all.
        group("games:x:60:\n");
        assert_eq!(state_in(&d, "ana"), State::Refused);
        group("gamemode:x:988:\n");
        assert_eq!(state_in(&d, "ana"), State::Refused);
        group("gamemode:x:988:mariana,joao\n");
        assert_eq!(state_in(&d, "ana"), State::Refused);
        assert_eq!(state_in(&d, "joao"), State::Ready);
        assert_eq!(state_in(&d, ""), State::Refused);
        let _ = std::fs::remove_dir_all(&d);
    }
}
