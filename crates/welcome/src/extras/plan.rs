//! From the choices to what runs: one shell script, run once as administrator (the
//! sources, the list of packages, one `apt-get install`, the driver tool of Ubuntu), and
//! the part of the person, without password (the Rust of rustup, in their home). The
//! script tells where it is by lines `GLOVE-PART <part> start|ok|fail`, and the apt by
//! its `APT::Status-Fd` lines.

use super::catalog::Id;
use super::system::SystemInfo;
use glove_config::tr;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Sources,
    Update,
    Install,
    After,
    /// The BSD base: what the packages need of the base system (its compiler and headers,
    /// the microcode in the loader).
    System,
    /// GameMode allowed to change the processor.
    GameMode,
    Rust,
    /// The npm of the person (Node.js chosen).
    Node,
    /// Go from go.dev.
    Go,
    /// NVIDIA's driver (System Information ▸ Graphics).
    SaveDriver,
    NvidiaRepo,
    CheckDriver,
    BackToDebian,
    BackToStable,
}

impl Part {
    pub fn key(self) -> &'static str {
        match self {
            Part::Sources => "sources",
            Part::Update => "update",
            Part::Install => "install",
            Part::After => "after",
            Part::System => "system",
            Part::GameMode => "gamemode",
            Part::Rust => "rust",
            Part::Node => "node",
            Part::Go => "go",
            Part::SaveDriver => "save-driver",
            Part::NvidiaRepo => "nvidia-repo",
            Part::CheckDriver => "check-driver",
            Part::BackToDebian => "back-to-debian",
            Part::BackToStable => "back-to-stable",
        }
    }

    pub fn from_key(k: &str) -> Option<Part> {
        [Part::Sources, Part::Update, Part::Install, Part::After, Part::System, Part::GameMode, Part::Rust, Part::Node, Part::Go, Part::SaveDriver, Part::NvidiaRepo, Part::CheckDriver, Part::BackToDebian, Part::BackToStable].into_iter().find(|p| p.key() == k)
    }

    pub fn label(self) -> &'static str {
        match self {
            Part::Sources => tr!("Ligar os repositórios de terceiros"),
            Part::Update => tr!("Atualizar a lista de pacotes"),
            Part::Install => tr!("Instalar os pacotes"),
            Part::After => tr!("Instalar o driver de vídeo indicado"),
            Part::System => tr!("Completar o sistema base"),
            Part::GameMode => tr!("Deixar o GameMode mudar o processador"),
            Part::Rust => tr!("Preparar o Rust na sua conta"),
            Part::Node => tr!("Preparar o npm na sua conta (sem sudo)"),
            Part::Go => tr!("Instalar o Go do go.dev"),
            Part::SaveDriver => tr!("Guardar o driver de agora (para poder voltar)"),
            Part::NvidiaRepo => tr!("Ligar o repositório da NVIDIA"),
            Part::CheckDriver => tr!("Conferir o driver novo e preparar a partida"),
            Part::BackToDebian => tr!("Voltar ao driver do Debian"),
            Part::BackToStable => tr!("Voltar às versões da estável"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Every part, in order (the last ones may be of the person).
    pub parts: Vec<Part>,
    /// The script for the administrator (empty: nothing to run as administrator).
    pub script: String,
    pub packages: Vec<&'static str>,
    /// The files of sources that change (path, new text).
    pub sources: Vec<(PathBuf, String)>,
    /// Commands of the person, one after the other.
    pub user: Vec<Vec<String>>,
    /// The npm of the person: its global packages in ~/.local (no sudo).
    pub node: Vec<Vec<String>>,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
    pub fn needs_admin(&self) -> bool {
        !self.script.is_empty()
    }
}

/// A word for the shell, between single quotes.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn check(part: Part, cond: &str) -> String {
    let k = part.key();
    format!("part {k} start\nif {cond}; then part {k} ok; else part {k} fail; exit 1; fi\n")
}

pub fn build(chosen: &[Id], sys: &SystemInfo) -> Plan {
    let mut plan = Plan::default();
    if chosen.contains(&Id::Repos) {
        plan.sources = super::sources::changes(&sys.sources, sys.family);
    }
    for id in Id::ALL.iter().filter(|i| chosen.contains(i)) {
        // Only the permission is missing: nothing to download.
        if *id == Id::GameMode && sys.installed.contains("gamemode") {
            continue;
        }
        for p in id.packages(sys) {
            if !plan.packages.contains(&p) {
                plan.packages.push(p);
            }
        }
    }
    // NVIDIA and Steam together: the 32-bit part of the driver too (dpkg takes i386 only
    // in this same run).
    if chosen.contains(&Id::Steam) && chosen.contains(&Id::Nvidia) && sys.family == super::system::Family::Debian {
        for p in super::catalog::NVIDIA_I386 {
            if !plan.packages.contains(&p) {
                plan.packages.push(p);
            }
        }
    }
    let after: Vec<&str> = Id::ALL.iter().filter(|i| chosen.contains(i)).filter_map(|i| i.after(sys)).collect();
    let bsd = sys.family == super::system::Family::FreeBsd;
    let mut s = if bsd {
        String::from("#!/bin/sh\n# Written by glove-welcome (Drivers, Codecs and Tools); run once as administrator.\nset -u\nexport ASSUME_ALWAYS_YES=yes\npart() { printf 'GLOVE-PART %s %s\\n' \"$1\" \"$2\"; }\n")
    } else {
        String::from(
            "#!/bin/bash\n# Written by glove-welcome (Drivers, Codecs and Tools); run once as administrator.\nset -u\nexport DEBIAN_FRONTEND=noninteractive\npart() { printf 'GLOVE-PART %s %s\\n' \"$1\" \"$2\"; }\n",
        )
    };
    if !plan.sources.is_empty() {
        plan.parts.push(Part::Sources);
        s.push_str("part sources start\nok=1\n");
        for (path, text) in &plan.sources {
            let p = path.to_string_lossy();
            let (f, b) = (quote(&p), quote(&format!("{p}.glove-bak")));
            let mut end = String::from("GLOVE_EOF");
            while text.lines().any(|l| l == end) {
                end.push('_');
            }
            let nl = if text.ends_with('\n') { "" } else { "\n" };
            s.push_str(&format!("[ -e {b} ] || cp -a -- {f} {b} || ok=0\ncat > {f} <<'{end}' || ok=0\n{text}{nl}{end}\n"));
        }
        s.push_str("if [ \"$ok\" = 1 ]; then part sources ok; else part sources fail; exit 1; fi\n");
    }
    if !plan.sources.is_empty() || !plan.packages.is_empty() {
        plan.parts.push(Part::Update);
        let games = !bsd && chosen.contains(&Id::Steam);
        let update = if bsd {
            "pkg update".to_string()
        } else if games {
            format!("{} && apt-get update", super::catalog::GAMES_BEFORE)
        } else {
            "apt-get update".to_string()
        };
        let update = match super::official::repos_function(chosen).filter(|_| super::official::applies(sys.family)) {
            Some(f) => {
                s.push_str(&f);
                format!("official_repos && {update}")
            }
            None => update,
        };
        s.push_str(&check(Part::Update, &update));
    }
    if !plan.packages.is_empty() {
        plan.parts.push(Part::Install);
        let cmd = if bsd {
            format!("pkg install -y {}", plan.packages.join(" "))
        } else {
            format!("apt-get -y -o APT::Status-Fd=1 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold install {}", plan.packages.join(" "))
        };
        s.push_str(&check(Part::Install, &cmd));
    }
    if !after.is_empty() {
        let part = if bsd { Part::System } else { Part::After };
        plan.parts.push(part);
        s.push_str(&check(part, &after.join(" && ")));
    }
    if chosen.contains(&Id::Go) && super::official::applies(sys.family) {
        plan.parts.push(Part::Go);
        s.push_str(super::official::GO_FUNCTION);
        s.push_str(&check(Part::Go, "go_official"));
    }
    if !bsd && chosen.contains(&Id::GameMode) {
        plan.parts.push(Part::GameMode);
        s.push_str(&check(Part::GameMode, super::catalog::GAMEMODE_GROUP));
    }
    if plan.parts.is_empty() {
        s.clear();
    }
    if chosen.contains(&Id::GloveRust) {
        plan.parts.push(Part::Rust);
        let w = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        plan.user = if bsd {
            // rustup-init puts rustup and the toolchain in ~/.cargo (and it in the PATH of the shells).
            vec![w(&["rustup-init", "-y", "--default-toolchain", "stable", "-c", "rustfmt", "-c", "clippy", "-c", "rust-analyzer"])]
        } else {
            vec![w(&["rustup", "default", "stable"]), w(&["rustup", "component", "add", "rustfmt", "clippy", "rust-analyzer"])]
        };
    }
    if chosen.contains(&Id::Node) {
        plan.parts.push(Part::Node);
        plan.node = vec![NPM_SETUP.iter().map(|s| s.to_string()).collect()];
    }
    plan.script = s;
    plan
}

/// The npm of the person, without sudo: `npm install -g` goes to ~/.local (its bin is in the
/// PATH of the session). The npm itself is current: it comes with the Node.js of NodeSource.
pub const NPM_SETUP: [&str; 3] = ["sh", "-c", "npm config set prefix \"$HOME/.local\""];

/// A line of the script: (part, "start" | "ok" | "fail").
pub fn marker(line: &str) -> Option<(Part, &str)> {
    let rest = line.trim().strip_prefix("GLOVE-PART ")?;
    let (k, st) = rest.split_once(' ')?;
    Some((Part::from_key(k)?, st.trim()))
}

#[cfg(test)]
mod tests {
    use super::super::catalog::tests::sys;
    use super::super::hardware::{BROADCOM, INTEL, NVIDIA};
    use super::super::system::Family;
    use super::*;

    const DEB822: &str = "Types: deb\nURIs: http://deb.debian.org/debian/\nSuites: trixie trixie-updates\nComponents: main\n";

    /// `bash -n` (and shellcheck, when there is one) accept the script.
    fn syntax_ok(script: &str, name: &str) {
        let f = std::env::temp_dir().join(format!("glove-extras-{name}-{}.sh", std::process::id()));
        std::fs::write(&f, script).unwrap();
        let o = std::process::Command::new("bash").arg("-n").arg(&f).output().unwrap();
        assert!(o.status.success(), "bash -n {name}: {}\n{script}", String::from_utf8_lossy(&o.stderr));
        if let Ok(o) = std::process::Command::new("shellcheck").args(["-S", "warning"]).arg(&f).output() {
            assert!(o.status.success(), "shellcheck {name}: {}", String::from_utf8_lossy(&o.stdout));
        }
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn every_combination_makes_a_valid_script() {
        let mut s = sys(Family::Debian, &[(NVIDIA, 0x1c82, 0x030000), (INTEL, 0x2723, 0x028000), (BROADCOM, 0x4727, 0x028000)], "GenuineIntel");
        s.sources = vec![(PathBuf::from("/etc/apt/sources.list.d/debian.sources"), DEB822.into()), (PathBuf::from("/etc/apt/sources.list"), "deb http://deb.debian.org/debian/ trixie main\n".into())];
        let ids: Vec<Id> = Id::ALL.to_vec();
        // Each option alone, and all of them.
        for (n, id) in ids.iter().enumerate() {
            let p = build(&[*id], &s);
            if !p.script.is_empty() {
                syntax_ok(&p.script, &format!("one-{n}"));
            }
        }
        let all = build(&ids, &s);
        syntax_ok(&all.script, "all");
        assert_eq!(all.parts, vec![Part::Sources, Part::Update, Part::Install, Part::After, Part::Go, Part::GameMode, Part::Rust, Part::Node]);
        assert!(all.script.contains("if official_repos && ") && all.script.contains("temurin-25-jdk") && all.script.contains("go_official"));
        assert!(!all.script.contains(" npm ") && !all.script.contains("golang-go") && !all.script.contains("default-jdk"));
        assert_eq!(all.node, vec![NPM_SETUP.iter().map(|s| s.to_string()).collect::<Vec<_>>()]);
        // The NVIDIA driver with the control of the screen on (Glove needs it).
        assert!(all.script.contains("options nvidia-drm modeset=1") && all.script.contains("update-initramfs -u"));
        assert!(all.script.contains("Components: main contrib non-free non-free-firmware"));
        assert!(all.script.contains("cp -a -- '/etc/apt/sources.list.d/debian.sources' '/etc/apt/sources.list.d/debian.sources.glove-bak'"));
        // No package twice.
        let mut seen = std::collections::HashSet::new();
        assert!(all.packages.iter().all(|p| seen.insert(*p)));
        assert!(all.packages.contains(&"nvidia-driver") && all.packages.contains(&"rustup") && all.packages.contains(&"broadcom-sta-dkms"));
        assert_eq!(all.user[0], vec!["rustup", "default", "stable"]);
        // Steam: i386 and the license before the list is read again, then the 32-bit part
        // (of the NVIDIA driver too, chosen together).
        assert!(all.script.contains("dpkg --add-architecture i386 && printf 'steam-installer steam/question select I AGREE\\nsteam-installer steam/license note \\n' | debconf-set-selections && apt-get update"));
        assert!(all.packages.contains(&"steam-installer") && all.packages.contains(&"mesa-vulkan-drivers:i386") && all.packages.contains(&"nvidia-driver-libs:i386"));
        let alone = build(&[Id::Steam], &s);
        assert!(!alone.packages.contains(&"nvidia-driver-libs:i386"));
    }

    /// GameMode comes with its group; when only the group is missing, nothing is downloaded.
    #[test]
    fn gamemode_comes_with_the_permission() {
        let mut s = sys(Family::Debian, &[], "");
        let p = build(&[Id::GameMode], &s);
        assert_eq!(p.parts, vec![Part::Update, Part::Install, Part::GameMode]);
        assert!(p.packages == ["gamemode"] && p.script.contains("usermod -aG gamemode"));
        s.installed.insert("gamemode".into());
        assert!(!Id::GameMode.installed(&s, false));
        let p = build(&[Id::GameMode], &s);
        assert_eq!(p.parts, vec![Part::GameMode]);
        assert!(p.needs_admin() && !p.script.contains("apt-get"));
        s.gamemode_ready = true;
        assert!(Id::GameMode.installed(&s, false));

        // The script, with the system's tools replaced: the group is made only when it is
        // missing, the person goes in, and without a person it fails.
        let run = |has_group: bool, user: Option<&str>| {
            let tools = format!("getent() {{ {}; }}; systemd-sysusers() {{ echo \"sysusers $*\"; }}; groupadd() {{ echo \"groupadd $*\"; }}; usermod() {{ echo \"usermod $*\"; }}\n", if has_group { "true" } else { "false" });
            let mut c = std::process::Command::new("bash");
            c.arg("-c").arg(tools + &p.script).env_remove("SUDO_USER");
            if let Some(u) = user {
                c.env("SUDO_USER", u);
            }
            let o = c.output().unwrap();
            (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let (ok, out) = run(false, Some("ana"));
        assert!(ok && out.contains("sysusers /usr/lib/sysusers.d/gamemode.conf\nusermod -aG gamemode ana\nGLOVE-PART gamemode ok"), "{out}");
        let (ok, out) = run(true, Some("ana"));
        assert!(ok && !out.contains("sysusers") && out.contains("usermod -aG gamemode ana"), "{out}");
        let (ok, out) = run(true, None);
        assert!(!ok && !out.contains("usermod"), "{out}");
    }

    #[test]
    fn the_script_really_writes_the_sources() {
        // Run the sources part on copies in a temporary folder (no apt, no root).
        let d = std::env::temp_dir().join(format!("glove-extras-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("it's.sources");
        std::fs::write(&f, DEB822).unwrap();
        let mut s = sys(Family::Debian, &[], "");
        s.sources = vec![(f.clone(), DEB822.into())];
        let p = build(&[Id::Repos], &s);
        let only_sources: String = p.script.split("part update start").next().unwrap().to_string();
        let o = std::process::Command::new("bash").arg("-c").arg(&only_sources).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(out.contains("GLOVE-PART sources start") && out.contains("GLOVE-PART sources ok"), "{out}");
        assert!(std::fs::read_to_string(&f).unwrap().contains("Components: main contrib non-free non-free-firmware\n"));
        assert_eq!(std::fs::read_to_string(d.join("it's.sources.glove-bak")).unwrap(), DEB822);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_chosen_and_ubuntu() {
        let s = sys(Family::Debian, &[], "");
        let p = build(&[], &s);
        assert!(p.is_empty() && !p.needs_admin());
        let u = sys(Family::Ubuntu, &[(NVIDIA, 0x2484, 0x030000)], "");
        let p = build(&[Id::Nvidia, Id::Codecs], &u);
        assert_eq!(p.parts, vec![Part::Update, Part::Install, Part::After]);
        assert!(p.script.contains("ubuntu-drivers install"));
        syntax_ok(&p.script, "ubuntu");
        // Only Rust already installed by the system: the person part alone.
        assert_eq!(marker("GLOVE-PART install fail"), Some((Part::Install, "fail")));
        assert_eq!(marker("Reading package lists..."), None);
        assert_eq!(quote("a'b"), "'a'\\''b'");
    }

    /// The BSD base: one sh script with pkg (no bash there), the base system completed
    /// after the packages, and the Rust of rustup-init.
    #[test]
    fn the_bsd_base_script() {
        let s = sys(Family::FreeBsd, &[(NVIDIA, 0x1b80, 0x030000)], "GenuineIntel");
        let all: Vec<Id> = Id::ALL.iter().copied().filter(|i| i.shown(&s)).collect();
        let p = build(&all, &s);
        assert_eq!(p.parts, vec![Part::Update, Part::Install, Part::System, Part::Rust, Part::Node]);
        assert!(p.script.starts_with("#!/bin/sh\n") && !p.script.contains("apt-get") && !p.script.contains("DEBIAN_FRONTEND"));
        assert!(p.script.contains("if pkg update; then") && p.script.contains("pkg install -y nvidia-driver-580 "));
        assert!(p.script.contains("base.txz") && p.script.contains("intel-ucode.bin"));
        assert_eq!(p.user, vec![vec!["rustup-init", "-y", "--default-toolchain", "stable", "-c", "rustfmt", "-c", "clippy", "-c", "rust-analyzer"]]);
        let f = std::env::temp_dir().join(format!("glove-extras-bsd-{}.sh", std::process::id()));
        std::fs::write(&f, &p.script).unwrap();
        let o = std::process::Command::new("sh").arg("-n").arg(&f).output().unwrap();
        let _ = std::fs::remove_file(&f);
        assert!(o.status.success(), "sh -n: {}\n{}", String::from_utf8_lossy(&o.stderr), p.script);
    }
}
