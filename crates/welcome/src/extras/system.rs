//! What the system is: the family (Debian, Ubuntu and the ones made from them, or the BSD
//! base of Glove OS), whether it has the APT (or pkg), whether it is the live session of the
//! USB stick, Secure Boot, and the packages installed. Everything read under a root that the
//! tests replace.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Debian,
    /// Ubuntu and the ones made from it (Mint, Pop!_OS…).
    Ubuntu,
    /// The BSD base of Glove OS (FreeBSD), with pkg.
    FreeBsd,
    /// Not made from Debian: the extras do not apply.
    Other,
}

/// The family of the system by `/etc/os-release` (`ID` and `ID_LIKE`).
pub fn family(os_release: &str) -> Family {
    let field = |k: &str| {
        os_release
            .lines()
            .find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix('=')))
            .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_lowercase())
            .unwrap_or_default()
    };
    let (id, like) = (field("ID"), field("ID_LIKE"));
    let words: Vec<&str> = std::iter::once(id.as_str()).chain(like.split_whitespace()).collect();
    if words.contains(&"freebsd") {
        Family::FreeBsd
    } else if words.contains(&"ubuntu") {
        Family::Ubuntu
    } else if words.contains(&"debian") {
        Family::Debian
    } else {
        Family::Other
    }
}

/// The live session of the USB stick (live-boot; on the BSD base, the compressed /usr of
/// the disc and the system in memory).
pub fn is_live(root: &Path, cmdline: &str) -> bool {
    root.join("run/live/medium").exists() || cmdline.split_whitespace().any(|w| w == "boot=live") || (root.join("usr.uzip").exists() && root.join("etc/diskless").exists())
}

/// Secure Boot on: the `SecureBoot-…` EFI variable has 1 in its fifth byte (the first
/// four are the attributes).
pub fn secure_boot(root: &Path) -> bool {
    let Ok(dir) = std::fs::read_dir(root.join("sys/firmware/efi/efivars")) else { return false };
    dir.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("SecureBoot-"))
        .any(|e| std::fs::read(e.path()).is_ok_and(|b| b.get(4) == Some(&1)))
}

/// The packages installed, from `dpkg-query -W -f '${Package}\t${db:Status-Status}\n'`.
pub fn parse_installed(text: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|l| {
            let (name, status) = l.split_once('\t')?;
            // The 32-bit ones keep their ":i386" (as the lists name them); the native ones
            // go without ":amd64".
            let name = name.trim();
            let name = match name.split_once(':') {
                Some((n, "amd64" | "all")) => n,
                _ => name,
            };
            (status.trim() == "installed").then(|| name.to_string())
        })
        .filter(|n| !n.is_empty())
        .collect()
}

/// Everything the screens need to know about this computer.
#[derive(Clone, Debug)]
pub struct SystemInfo {
    pub family: Family,
    pub apt: bool,
    /// pkg, of the BSD base.
    pub pkg: bool,
    pub live: bool,
    pub secure_boot: bool,
    pub installed: HashSet<String>,
    pub hardware: super::hardware::Hardware,
    /// The files of the package sources (path, text) that the official lines are in.
    pub sources: Vec<(PathBuf, String)>,
    /// dpkg also installs 32-bit (i386) packages (Glove OS turns it on for Steam).
    pub i386: bool,
    /// GameMode is there and the person may use it (see `glove_power::gamemode`).
    pub gamemode_ready: bool,
}

impl SystemInfo {
    /// Reads this computer (`root` = "/").
    pub fn read(root: &Path) -> Self {
        let os = std::fs::read_to_string(root.join("etc/os-release")).or_else(|_| std::fs::read_to_string(root.join("usr/lib/os-release"))).unwrap_or_default();
        let cmdline = std::fs::read_to_string(root.join("proc/cmdline")).unwrap_or_default();
        let on_path = |name: &str| ["usr/bin", "bin", "usr/sbin", "sbin"].iter().any(|d| root.join(d).join(name).exists());
        let apt = on_path("apt-get");
        let pkg = on_path("pkg") && family(&os) == Family::FreeBsd;
        let installed = if apt && root == Path::new("/") {
            std::process::Command::new("dpkg-query")
                .args(["-W", "-f", "${binary:Package}\t${db:Status-Status}\n"])
                .output()
                .map(|o| parse_installed(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or_default()
        } else if pkg && root == Path::new("/") {
            std::process::Command::new("pkg")
                .args(["query", "%n"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                .unwrap_or_default()
        } else {
            HashSet::new()
        };
        Self {
            family: family(&os),
            apt,
            pkg,
            live: is_live(root, &cmdline),
            secure_boot: secure_boot(root),
            installed,
            hardware: super::hardware::Hardware::read(root),
            sources: super::sources::files(root),
            i386: std::fs::read_to_string(root.join("var/lib/dpkg/arch")).is_ok_and(|a| a.lines().any(|l| l.trim() == "i386")),
            gamemode_ready: glove_power::gamemode::state() == glove_power::gamemode::State::Ready,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEBIAN: &str = "PRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nNAME=\"Debian GNU/Linux\"\nVERSION_ID=\"13\"\nVERSION_CODENAME=trixie\nID=debian\n";
    const UBUNTU: &str = "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nID=ubuntu\nID_LIKE=debian\nVERSION_CODENAME=noble\nUBUNTU_CODENAME=noble\n";
    const MINT: &str = "NAME=\"Linux Mint\"\nVERSION=\"22 (Wilma)\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\nVERSION_CODENAME=wilma\nUBUNTU_CODENAME=noble\n";
    const FEDORA: &str = "NAME=\"Fedora Linux\"\nVERSION=\"41 (Workstation Edition)\"\nID=fedora\nVERSION_ID=41\n";
    const GLOVE: &str = "NAME=\"Glove OS\"\nID=glove\nID_LIKE=debian\nVERSION_CODENAME=trixie\n";

    #[test]
    fn the_family_comes_from_os_release() {
        assert_eq!(family(DEBIAN), Family::Debian);
        assert_eq!(family(UBUNTU), Family::Ubuntu);
        assert_eq!(family(MINT), Family::Ubuntu);
        assert_eq!(family(FEDORA), Family::Other);
        assert_eq!(family(GLOVE), Family::Debian);
        assert_eq!(family(""), Family::Other);
    }

    #[test]
    fn installed_packages_from_dpkg() {
        let s = parse_installed("git\tinstalled\nvim\tnot-installed\nlibc6:amd64\tinstalled\ncmake\tconfig-files\n");
        assert!(s.contains("git") && s.contains("libc6"));
        assert!(!s.contains("vim") && !s.contains("cmake"));
        let s = parse_installed("nvidia-driver-libs:amd64\tinstalled\nlibgl1:i386\tinstalled\n");
        assert!(s.contains("nvidia-driver-libs") && s.contains("libgl1:i386") && !s.contains("libgl1"));
    }

    #[test]
    fn live_and_secure_boot() {
        let d = std::env::temp_dir().join(format!("glove-extras-sys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(!is_live(&d, "BOOT_IMAGE=/vmlinuz root=UUID=x ro quiet"));
        assert!(is_live(&d, "BOOT_IMAGE=/live/vmlinuz boot=live components"));
        std::fs::create_dir_all(d.join("run/live/medium")).unwrap();
        assert!(is_live(&d, ""));
        let ev = d.join("sys/firmware/efi/efivars");
        std::fs::create_dir_all(&ev).unwrap();
        assert!(!secure_boot(&d));
        std::fs::write(ev.join("SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"), [6, 0, 0, 0, 0]).unwrap();
        assert!(!secure_boot(&d));
        std::fs::write(ev.join("SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"), [6, 0, 0, 0, 1]).unwrap();
        assert!(secure_boot(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
