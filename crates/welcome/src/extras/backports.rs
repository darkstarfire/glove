//! The Debian channel (System Information ▸ Software): stable, or stable + backports.
//!
//! Turning backports on changes nothing by itself (apt gives backports a low priority):
//! each group (the kernel, Mesa, the firmware, PipeWire) is taken from it by a choice of
//! its own, and goes back to stable the same way. A new kernel with NVIDIA's driver is
//! kept only when the driver's module was built for it.

use super::plan::{quote, Part, Plan};

/// Glove's own file of the backports source.
pub const SOURCE: &str = "/etc/apt/sources.list.d/glove-backports.sources";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Kernel,
    Mesa,
    Firmware,
    PipeWire,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Kernel, Group::Mesa, Group::Firmware, Group::PipeWire];

    pub fn key(self) -> &'static str {
        match self {
            Group::Kernel => "kernel",
            Group::Mesa => "mesa",
            Group::Firmware => "firmware",
            Group::PipeWire => "pipewire",
        }
    }

    pub fn from_key(k: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|g| g.key() == k)
    }

    /// The package whose version stands for the group.
    pub fn witness(self) -> &'static [&'static str] {
        match self {
            Group::Kernel => &["linux-image-amd64"],
            Group::Mesa => &["mesa-libgallium", "libgl1-mesa-dri"],
            Group::Firmware => &["firmware-misc-nonfree", "firmware-linux-nonfree"],
            Group::PipeWire => &["pipewire"],
        }
    }

    /// The shell words that list the installed packages of the group (one per line).
    fn list(self) -> &'static str {
        match self {
            Group::Kernel => "dpkg-query -W -f='${db:Status-Abbrev} ${binary:Package}\\n' linux-image-amd64 linux-headers-amd64 2>/dev/null | awk '$1==\"ii\" {print $2}'",
            Group::Mesa => "dpkg-query -W -f='${db:Status-Abbrev} ${binary:Package} ${source:Package}\\n' | awk '$1==\"ii\" && $3==\"mesa\" {print $2}'",
            Group::Firmware => "dpkg-query -W -f='${db:Status-Abbrev} ${binary:Package} ${source:Package}\\n' | awk '$1==\"ii\" && $3==\"firmware-nonfree\" {print $2}'",
            Group::PipeWire => "dpkg-query -W -f='${db:Status-Abbrev} ${binary:Package} ${source:Package}\\n' | awk '$1==\"ii\" && ($3==\"pipewire\" || $3==\"wireplumber\") {print $2}'",
        }
    }
}

/// The codename of this Debian (trixie), from os-release or the Debian version.
pub fn codename() -> String {
    let os = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let from_os = os.lines().find_map(|l| l.strip_prefix("VERSION_CODENAME=")).map(|v| v.trim_matches('"').to_string()).unwrap_or_default();
    if !from_os.is_empty() {
        return from_os;
    }
    match std::fs::read_to_string("/etc/debian_version").unwrap_or_default().split('.').next().unwrap_or("").trim() {
        "12" => "bookworm".into(),
        "13" => "trixie".into(),
        "14" => "forky".into(),
        _ => String::new(),
    }
}

/// Backports in the sources: (on, turned on by Glove).
pub fn state() -> (bool, bool) {
    // Test: GLOVE_TEST=1 GLOVE_TEST_BACKPORTS=1 (with an APT_CONFIG that has them) shows them on.
    if std::env::var_os("GLOVE_TEST").is_some() && std::env::var_os("GLOVE_TEST_BACKPORTS").is_some() {
        return (true, true);
    }
    let ours = std::path::Path::new(SOURCE).exists();
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir("/etc/apt/sources.list.d").into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.push("/etc/apt/sources.list".into());
    let any = files.iter().any(|f| {
        std::fs::read_to_string(f).unwrap_or_default().lines().any(|l| {
            let l = l.trim();
            !l.starts_with('#') && l.contains("-backports") && (l.starts_with("deb ") || l.starts_with("Suites:"))
        })
    });
    (any || ours, ours)
}

/// `apt-cache madison` lines: (version, archive).
pub fn parse_madison(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split('|').map(str::trim);
            let (_, ver, src) = (f.next()?, f.next()?, f.next()?);
            let archive = src.split_whitespace().nth(1).unwrap_or("").split('/').next().unwrap_or("").to_string();
            Some((ver.to_string(), archive))
        })
        .collect()
}

/// Where a group stands: its witness, the installed version, the newest of backports.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    pub installed: String,
    pub backports: String,
}

impl Standing {
    pub fn from_backports(&self) -> bool {
        self.installed.contains("~bpo")
    }
}

fn run(cmd: &str, args: &[&str]) -> String {
    std::process::Command::new(cmd).args(args).env("LC_ALL", "C").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// The standing of a group on this computer (None: none of its packages is installed).
pub fn standing(g: Group) -> Option<Standing> {
    for w in g.witness() {
        let installed = run("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}|${Version}", w]);
        let Some(v) = installed.strip_prefix("ii |") else { continue };
        let bpo = parse_madison(&run("apt-cache", &["madison", w])).into_iter().filter(|(_, a)| a.ends_with("-backports")).map(|(v, _)| v).max_by(|a, b| version_cmp(a, b)).unwrap_or_default();
        return Some(Standing { installed: v.trim().to_string(), backports: bpo });
    }
    None
}

/// Debian versions compared by dpkg (equal when it cannot say).
fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let gt = std::process::Command::new("dpkg").args(["--compare-versions", a, "gt", b]).status().is_ok_and(|s| s.success());
    let lt = std::process::Command::new("dpkg").args(["--compare-versions", a, "lt", b]).status().is_ok_and(|s| s.success());
    if gt {
        std::cmp::Ordering::Greater
    } else if lt {
        std::cmp::Ordering::Less
    } else {
        std::cmp::Ordering::Equal
    }
}

/// The version without its Debian revision, for people (6.12.122+deb13 → 6.12.122).
pub fn short(v: &str) -> String {
    let v = v.split_once(':').map(|(_, r)| r).unwrap_or(v);
    let v = v.split(['-', '~']).next().unwrap_or(v);
    v.split("+deb").next().unwrap_or(v).split("+bpo").next().unwrap_or(v).trim_end_matches("+1").trim_end_matches("+2").to_string()
}

const HEAD: &str = "#!/bin/bash\n# Written by Glove (System Information): the Debian channel.\nset -u\nexport DEBIAN_FRONTEND=noninteractive\npart() { printf 'GLOVE-PART %s %s\\n' \"$1\" \"$2\"; }\n";
const APT: &str = "apt-get -y -o APT::Status-Fd=1 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold";

fn part(p: Part, body: &str) -> String {
    let k = p.key();
    format!("part {k} start\n(\nset -e\n{body}\n)\nif [ $? -eq 0 ]; then part {k} ok; else part {k} fail; exit 1; fi\n")
}

fn plan(parts: Vec<Part>, script: String) -> Plan {
    Plan { parts, script, packages: Vec::new(), sources: Vec::new(), user: Vec::new() }
}

/// Turning backports on: Glove's source file, then the list of packages.
pub fn on_plan(codename: &str) -> Plan {
    let text = format!("Types: deb\nURIs: http://deb.debian.org/debian\nSuites: {codename}-backports\nComponents: main contrib non-free non-free-firmware\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n");
    let body = format!("cat > {} <<'GLOVE_EOF'\n{text}GLOVE_EOF", quote(SOURCE));
    let mut s = String::from(HEAD);
    s.push_str(&part(Part::Sources, &body));
    s.push_str(&part(Part::Update, "apt-get update"));
    plan(vec![Part::Sources, Part::Update], s)
}

/// The shell that brings `group` back to stable: each package to the newest version that is
/// not of backports (stable, its updates and its security). For the kernel, every `linux-*`
/// package of backports: back to stable's version, or away when stable has none (the
/// kernel images of backports, also the running one: the next boot is in stable's).
fn to_stable(g: Group) -> String {
    let list = if g == Group::Kernel {
        "dpkg-query -W -f='${db:Status-Abbrev} ${binary:Package} ${Version}\\n' 'linux-*' 2>/dev/null | awk '$1==\"ii\" && $3 ~ /~bpo/ {print $2}'"
    } else {
        g.list()
    };
    let mut s = String::new();
    if g == Group::Kernel {
        s.push_str("echo 'linux-base linux-base/removing-running-kernel boolean false' | debconf-set-selections\n");
    }
    s.push_str(&format!(
        r#"pk=$({list})
args=""
for p in $pk; do
  n=${{p%%:*}}
  v=$(apt-cache madison "$n" | awk -F'|' '{{gsub(/ /,"",$2); print $2}}' | grep -v '~bpo' | sort -V | tail -1)
  if [ -n "$v" ]; then args="$args $p=$v"; elif [ {kernel} = 1 ]; then args="$args $p-"; fi
done
if [ -n "$args" ]; then {APT} --allow-downgrades install $args; fi
"#,
        kernel = if g == Group::Kernel { 1 } else { 0 }
    ));
    s
}

/// Taking `group` from backports. The kernel stays only when NVIDIA's module (DKMS) was
/// built for it; if not, back to stable's.
pub fn use_plan(g: Group, codename: &str) -> Plan {
    let mut body = format!("pk=$({})\n[ -n \"$pk\" ]\n{APT} -t {codename}-backports install $pk\n", g.list());
    if g == Group::Kernel {
        body.push_str(&format!(
            r#"k=$(dpkg-query -W -f='${{db:Status-Abbrev}} ${{binary:Package}} ${{Version}}\n' 'linux-image-[0-9]*' | awk '$1=="ii" && $3 ~ /~bpo/ {{sub("linux-image-","",$2); print $2}}' | sort -V | tail -1)
[ -n "$k" ]
if dpkg-query -W -f='${{db:Status-Abbrev}}\n' nvidia-kernel-dkms nvidia-kernel-open-dkms 2>/dev/null | grep -q '^ii'; then
  # Debian's driver names its module nvidia-current, NVIDIA's nvidia.
  if ! /usr/sbin/modinfo -k "$k" nvidia >/dev/null 2>&1 && ! /usr/sbin/modinfo -k "$k" nvidia-current >/dev/null 2>&1; then
    echo "Glove: NVIDIA's driver does not build for the kernel $k; stable's kernel stays."
    ( {stable} )
    exit 1
  fi
fi
"#,
            stable = to_stable(Group::Kernel).replace('\n', "\n    ")
        ));
    }
    let mut s = String::from(HEAD);
    s.push_str(&part(Part::Update, "apt-get update"));
    s.push_str(&part(Part::Install, &body));
    plan(vec![Part::Update, Part::Install], s)
}

/// Bringing `group` back to stable.
pub fn stable_plan(g: Group) -> Plan {
    let mut s = String::from(HEAD);
    s.push_str(&part(Part::Update, "apt-get update"));
    s.push_str(&part(Part::BackToStable, &to_stable(g)));
    plan(vec![Part::Update, Part::BackToStable], s)
}

/// Turning backports off: every group back to stable first, then the source goes.
pub fn off_plan() -> Plan {
    let mut s = String::from(HEAD);
    let all: String = Group::ALL.iter().map(|g| to_stable(*g)).collect::<Vec<_>>().join("\n");
    s.push_str(&part(Part::BackToStable, &all));
    s.push_str(&part(Part::Sources, &format!("rm -f {}\napt-get update", quote(SOURCE))));
    plan(vec![Part::BackToStable, Part::Sources], s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn madison_lines() {
        let t = " linux-image-amd64 | 7.3.4+1~bpo13+1 | http://deb.debian.org/debian trixie-backports/main amd64 Packages\n linux-image-amd64 | 6.12.122+1 | http://security.debian.org trixie-security/main amd64 Packages\n";
        assert_eq!(parse_madison(t), [("7.3.4+1~bpo13+1".to_string(), "trixie-backports".to_string()), ("6.12.122+1".into(), "trixie-security".into())]);
    }

    #[test]
    fn versions_for_people() {
        assert_eq!(short("7.3.4+1~bpo13+1"), "7.3.4");
        assert_eq!(short("6.12.122+1"), "6.12.122");
        assert_eq!(short("26.1.6-1~bpo13+1"), "26.1.6");
        assert_eq!(short("25.0.7-2+deb13u1"), "25.0.7");
        assert_eq!(short("20261019-1~bpo13+1"), "20261019");
        assert_eq!(short("1.4.2-1"), "1.4.2");
    }

    #[test]
    fn the_scripts_are_bash() {
        let plans = [on_plan("trixie"), off_plan(), use_plan(Group::Kernel, "trixie"), use_plan(Group::Mesa, "trixie"), stable_plan(Group::Kernel), stable_plan(Group::PipeWire)];
        for p in plans {
            let f = std::env::temp_dir().join(format!("glove-bpo-{}.sh", std::process::id()));
            std::fs::write(&f, &p.script).unwrap();
            assert!(std::process::Command::new("bash").arg("-n").arg(&f).status().unwrap().success(), "{}", p.script);
        }
        assert!(use_plan(Group::Mesa, "trixie").script.contains("-t trixie-backports install"));
        assert!(on_plan("trixie").script.contains("Suites: trixie-backports"));
    }
}
