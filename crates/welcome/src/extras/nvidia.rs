//! The newest NVIDIA driver from NVIDIA's own apt repository (System Information ▸
//! Graphics), and the way back to Debian's.
//!
//! - Maxwell, Pascal and Volta: NVIDIA ended them at the 580 series, and only the
//!   `debian12` repository still has it. Its key is bound with SHA1, which the apt of
//!   Debian 13 refuses since 2026-02-01: while this driver is on, Glove extends that date
//!   in `/etc/crypto-policies/back-ends/apt-sequoia.config` (the file Debian names for
//!   it), and takes the file away when going back.
//! - Turing and newer: the `debian13` repository, the newest series, the open module.
//!
//! NVIDIA's pinning package holds the series; Glove's own pinning keeps every other
//! package of that repository out. Before the change the packages of the driver in use
//! are written down and their .debs saved, so that the way back works without a network,
//! and a service at boot goes back by itself when the new module does not load.

use super::plan::{quote, Part, Plan};
use super::system::SystemInfo;

pub const DIR: &str = "/var/lib/glove/nvidia";
const BASE: &str = "https://developer.download.nvidia.com/compute/cuda/repos";
pub const PIN: &str = "/etc/apt/preferences.d/glove-nvidia";
pub const POLICY: &str = "/etc/crypto-policies/back-ends/apt-sequoia.config";
const POLICY_MARK: &str = "# Glove: the NVIDIA driver (debian12 repository) needs SHA1 key bindings.";
const SERVICE: &str = "/etc/systemd/system/glove-nvidia-guard.service";

/// The series of a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    /// Maxwell, Pascal, Volta: the 580 series of the `debian12` repository, closed module.
    Legacy580,
    /// Turing and newer: the newest series of the `debian13` repository, open module.
    Newest,
}

impl Branch {
    pub fn repo(self) -> &'static str {
        match self {
            Branch::Legacy580 => "debian12",
            Branch::Newest => "debian13",
        }
    }
    fn keyring_sha256(self) -> &'static str {
        match self {
            Branch::Legacy580 => "e7f219eab6fe4819cdb5c15b98233dc3420302d9c00883219cd3d896857cf48d",
            Branch::Newest => "d0d4ef986a44400f9db33c600ef33a985175e7cc63d805a10e1839c7a1e78f5f",
        }
    }
    fn module(self) -> &'static str {
        match self {
            Branch::Legacy580 => "nvidia-kernel-dkms",
            Branch::Newest => "nvidia-kernel-open-dkms",
        }
    }
}

/// By the PCI id of the chip: Turing starts at 0x1e00; Maxwell (GM107, 0x1340) to Volta
/// stay in the 580 series; Kepler and older are not served by either.
pub fn branch_of(device: u16) -> Option<Branch> {
    match device {
        0x1e00.. => Some(Branch::Newest),
        0x1340..=0x1dff => Some(Branch::Legacy580),
        _ => None,
    }
}

/// The series for this computer's NVIDIA card (the first one).
pub fn branch(sys: &SystemInfo) -> Option<Branch> {
    if sys.family != super::system::Family::Debian || !sys.apt {
        return None;
    }
    sys.hardware.devices.iter().find(|d| d.is_video() && d.vendor == super::hardware::NVIDIA).and_then(|d| branch_of(d.device))
}

/// NVIDIA's repository is on (Glove's pinning marks it).
pub fn from_nvidia() -> bool {
    std::path::Path::new(PIN).exists()
}

/// The new driver did not load at boot and the guard went back to Debian's (its version).
pub fn reverted() -> Option<String> {
    std::fs::read_to_string(format!("{DIR}/reverted")).ok().map(|s| s.trim().to_string())
}

/// The packages of the driver, by name (dpkg-query patterns of awk).
const PATTERN: &str = "^(nvidia|libnvidia|libcuda|libegl-nvidia|libgl1-nvidia|libgles-nvidia|libglx-nvidia|xserver-xorg-video-nvidia|firmware-nvidia|libxnvctrl|libnv|cuda-keyring|glx-alternative-nvidia)";

/// The configuration of `modprobe nvidia`: Debian's (a link of its alternatives, which loads
/// nvidia-current) or NVIDIA's (a file).
const MODPROBE: &str = "/etc/modprobe.d/nvidia.conf";

/// The way back, as a script of its own (the guard runs it too): NVIDIA's repository,
/// its pinning and the SHA1 rule go away, and Debian's packages come back from the saved
/// .debs, removing the ones only NVIDIA's driver had.
pub fn back_script() -> String {
    format!(
        r#"#!/bin/bash
# Written by Glove: back to Debian's NVIDIA driver.
set -u
export DEBIAN_FRONTEND=noninteractive
d={DIR}
[ -s $d/before.list ] && ls $d/debs/*.deb >/dev/null 2>&1 || {{ echo "Glove: the packages of the earlier driver were not saved."; exit 1; }}
rm -f {PIN} /etc/apt/sources.list.d/cuda-debian1[0-9]-x86_64.list
if head -1 {POLICY} 2>/dev/null | grep -qF {mark}; then rm -f {POLICY}; fi
keep=$(sed 's/=.*//' $d/before.list)
drop=""
for p in $(dpkg-query -W -f='${{db:Status-Abbrev}} ${{binary:Package}}\n' | awk '$1=="ii" && $2 ~ /{PATTERN}/ {{print $2}}'); do
  echo "$keep" | grep -qxF "$p" || drop="$drop $p-"
done
apt-get -y --allow-downgrades -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold install $d/debs/*.deb $drop || exit 1
# NVIDIA's /etc/modprobe.d/nvidia.conf stays behind (a file of its configuration): in its
# place goes Debian's link again, which loads nvidia-current.
if [ ! -L {MODPROBE} ] && dpkg -s glx-alternative-nvidia >/dev/null 2>&1; then
  rm -f {MODPROBE} {MODPROBE}.dpkg-new
  dpkg-reconfigure glx-alternative-nvidia nvidia-alternative >/dev/null 2>&1
fi
dpkg -P cuda-keyring >/dev/null 2>&1
rm -f $d/pending
update-initramfs -u
"#,
        mark = quote(POLICY_MARK),
    )
}

/// The guard: at boot, before the display manager, the new module must load; if not,
/// back to Debian's driver and restart (once: the mark goes away first).
fn guard_script() -> String {
    format!(
        r#"#!/bin/sh
d={DIR}
[ -f $d/pending ] || exit 0
want=$(cat $d/pending)
rm -f $d/pending
modprobe nvidia 2>/dev/null
have=$(cat /sys/module/nvidia/version 2>/dev/null)
[ "$have" = "$want" ] && exit 0
echo "$want" > $d/reverted
/bin/bash $d/back.sh > $d/back.log 2>&1 && systemctl reboot
exit 0
"#
    )
}

const GUARD_UNIT: &str = "[Unit]
Description=Glove: back to Debian's NVIDIA driver when the new one does not load
DefaultDependencies=no
After=systemd-modules-load.service local-fs.target
Before=display-manager.service
ConditionPathExists=/var/lib/glove/nvidia/pending

[Service]
Type=oneshot
ExecStart=/bin/sh /var/lib/glove/nvidia/guard.sh

[Install]
WantedBy=multi-user.target
";

/// A file written by the script (quoted here-document).
fn write_file(path: &str, text: &str) -> String {
    let mut end = String::from("GLOVE_EOF");
    while text.lines().any(|l| l == end) {
        end.push('_');
    }
    format!("cat > {} <<'{end}' || exit 1\n{text}{}{end}\n", quote(path), if text.ends_with('\n') { "" } else { "\n" })
}

/// One part: its body in a subshell of its own (outside any `if`, so that `set -e` holds
/// in it), then ok or fail; `undo` runs on a failure before stopping.
fn part_or(p: Part, body: &str, undo: &str) -> String {
    let k = p.key();
    format!("part {k} start\n(\n{body}\n)\nif [ $? -eq 0 ]; then part {k} ok; else part {k} fail; {undo}exit 1; fi\n")
}

fn part(p: Part, body: &str) -> String {
    part_or(p, body, "")
}

/// Installing the newest driver of `branch`. `i386`: the 32-bit part too (Steam).
pub fn latest_plan(branch: Branch, i386: bool) -> Plan {
    let mut s = String::from("#!/bin/bash\n# Written by Glove (System Information): NVIDIA's driver from NVIDIA's repository.\nset -u\nexport DEBIAN_FRONTEND=noninteractive\npart() { printf 'GLOVE-PART %s %s\\n' \"$1\" \"$2\"; }\n");
    let repo = branch.repo();
    let mut parts = vec![Part::SaveDriver, Part::NvidiaRepo, Part::Update, Part::Install, Part::CheckDriver];

    // 1. What is there now, and its .debs (only the first time: the way back is to Debian's).
    let save = format!(
        r#"set -e
mkdir -p {DIR}/debs
if [ ! -s {DIR}/before.list ]; then
  dpkg-query -W -f='${{db:Status-Abbrev}} ${{binary:Package}}=${{Version}}\n' | awk '$1=="ii" && $2 ~ /{PATTERN}/ {{print $2}}' > {DIR}/before.list.new
  rm -f {DIR}/debs/*.deb
  (cd {DIR}/debs && apt-get -q download $(cat {DIR}/before.list.new))
  mv {DIR}/before.list.new {DIR}/before.list
fi
# Saved before Glove kept it too: Debian's alternatives (its link sends `modprobe nvidia`
# to nvidia-current), which the new driver takes away.
if dpkg -s glx-alternative-nvidia >/dev/null 2>&1 && ! grep -q '^glx-alternative-nvidia' {DIR}/before.list; then
  (cd {DIR}/debs && apt-get -q download glx-alternative-nvidia)
  dpkg-query -W -f='${{binary:Package}}=${{Version}}\n' glx-alternative-nvidia >> {DIR}/before.list
fi"#
    );
    s.push_str(&part(Part::SaveDriver, &save));

    // 2. The key (its package, checked by its hash), the SHA1 rule for debian12, the pinning.
    let mut repo_body = format!(
        r#"set -e
t=$(mktemp -d)
curl -fsSL -o $t/k.deb {BASE}/{repo}/x86_64/cuda-keyring_1.1-1_all.deb
echo "{sha}  $t/k.deb" | sha256sum -c --quiet
dpkg -i $t/k.deb
rm -rf $t
"#,
        sha = branch.keyring_sha256()
    );
    if branch == Branch::Legacy580 {
        repo_body.push_str(&format!(
            r#"if [ -e {POLICY} ] && ! head -1 {POLICY} | grep -qF {mark}; then
  echo "Glove: {POLICY} already exists; the SHA1 date must be extended there by hand."; exit 1
fi
mkdir -p /etc/crypto-policies/back-ends
{{ echo {mark}; sed 's/^sha1.second_preimage_resistance *=.*/sha1.second_preimage_resistance = 2030-02-01/' /usr/share/apt/default-sequoia.config; }} > {POLICY}
"#,
            mark = quote(POLICY_MARK)
        ));
    }
    let pin = "# Glove: from NVIDIA's repository only the driver; everything else stays Debian's.\nPackage: libnvidia-egl-* libnvidia-egl-*:any\nPin: origin developer.download.nvidia.com\nPin-Priority: 600\n\nPackage: *\nPin: origin developer.download.nvidia.com\nPin-Priority: 100\n";
    repo_body.push_str(&write_file(PIN, pin));
    repo_body.push_str(&write_file(&format!("{DIR}/back.sh"), &back_script()));
    repo_body.push_str(&write_file(&format!("{DIR}/guard.sh"), &guard_script()));
    repo_body.push_str(&write_file(SERVICE, GUARD_UNIT));
    repo_body.push_str("rm -f /var/lib/glove/nvidia/reverted\n");
    s.push_str(&part(Part::NvidiaRepo, &repo_body));

    // From here a failure goes back to Debian's driver (the repository away, the saved packages).
    let undo = format!("/bin/bash {DIR}/back.sh; ");
    s.push_str(&part_or(Part::Update, "set -e\napt-get update", &undo));

    // 3. The pinning of the series first (apt reads it at the start), then the driver.
    let mut pkgs = vec!["nvidia-driver", branch.module(), "nvidia-driver-cuda", "nvidia-settings", "nvidia-persistenced", "linux-headers-amd64"];
    if i386 {
        pkgs.extend(["nvidia-driver-libs:i386", "nvidia-vulkan-icd:i386"]);
    }
    let apt = "apt-get -y -o APT::Status-Fd=1 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold";
    let pinning = match branch {
        Branch::Legacy580 => "pin=nvidia-driver-pinning-580".to_string(),
        // The newest series of today, held there (a new one needs a new choice).
        Branch::Newest => "pin=$(apt-cache pkgnames nvidia-driver-pinning- | grep -E '^nvidia-driver-pinning-[0-9]+$' | sort -V | tail -1); [ -n \"$pin\" ]".to_string(),
    };
    // Debian's alternatives go (with Debian's driver gone, only their link to nvidia-current
    // was left, and `modprobe nvidia` looked for that module); NVIDIA's own file for modprobe
    // takes the place of the link (dpkg had left it aside), and the boot image is made again
    // with it.
    let fix = format!(
        r#"if [ -L {MODPROBE} ] || [ ! -e {MODPROBE} ]; then
  rm -f {MODPROBE}
  [ -f {MODPROBE}.dpkg-new ] && mv {MODPROBE}.dpkg-new {MODPROBE}
fi
update-initramfs -u -k all"#
    );
    let install = format!("set -e\n{pinning}\n{apt} install $pin\n{apt} --allow-downgrades install {} glx-alternative-nvidia-\n{fix}", pkgs.join(" "));
    s.push_str(&part_or(Part::Install, &install, &undo));

    // 4. The module built for this kernel, the screen control (modeset), the guard.
    let check = format!(
        r#"set -e
want=$(dpkg-query -W -f='${{Version}}' {module} | sed 's/-.*//')
have=$(/usr/sbin/modinfo -k "$(uname -r)" -F version nvidia 2>/dev/null || true)
if [ "$have" != "$want" ]; then
  echo "Glove: the module $want was not built for the kernel $(uname -r); back to Debian's driver."
  /bin/bash {DIR}/back.sh
  exit 1
fi
# And what `modprobe nvidia` would load at boot, the rules of /etc/modprobe.d included: that
# module, not another name (a rule left by Debian's driver sent it to nvidia-current).
ko=$(/usr/sbin/modprobe -S "$(uname -r)" --show-depends nvidia 2>/dev/null | awk '$1=="insmod" && $2 ~ /\/nvidia\.ko/ {{print $2}}' | tail -1)
have=$([ -n "$ko" ] && /usr/sbin/modinfo -F version "$ko" 2>/dev/null || true)
if [ "$have" != "$want" ]; then
  echo "Glove: modprobe would not load the module $want:"
  /usr/sbin/modprobe -S "$(uname -r)" --show-depends nvidia 2>&1 | head -5
  /bin/bash {DIR}/back.sh
  exit 1
fi
# The libraries of OpenGL and EGL (libglvnd) still there, after Debian's alternatives left.
for l in libEGL.so.1 libGL.so.1 libGLX.so.0; do
  if [ ! -e "$(readlink -f /usr/lib/x86_64-linux-gnu/$l)" ]; then
    echo "Glove: /usr/lib/x86_64-linux-gnu/$l is missing; back to Debian's driver."
    /bin/bash {DIR}/back.sh
    exit 1
  fi
done
{modeset}
echo "$want" > {DIR}/pending
systemctl daemon-reload
systemctl enable glove-nvidia-guard.service"#,
        module = branch.module(),
        modeset = super::catalog::NVIDIA_MODESET,
    );
    s.push_str(&part(Part::CheckDriver, &check));
    parts.dedup();
    Plan { parts, script: s, packages: Vec::new(), sources: Vec::new(), user: Vec::new(), node: Vec::new() }
}

/// Going back to Debian's driver.
pub fn debian_plan() -> Plan {
    let mut s = String::from("#!/bin/bash\n# Written by Glove (System Information): back to Debian's NVIDIA driver.\nset -u\npart() { printf 'GLOVE-PART %s %s\\n' \"$1\" \"$2\"; }\n");
    s.push_str(&part(Part::BackToDebian, &format!("set -e\n/bin/bash {DIR}/back.sh\nsystemctl disable glove-nvidia-guard.service 2>/dev/null || true")));
    Plan { parts: vec![Part::BackToDebian], script: s, packages: Vec::new(), sources: Vec::new(), user: Vec::new(), node: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_command_fails_its_part() {
        let script = format!("part() {{ echo \"$1 $2\"; }}\n{}echo after", part(Part::Update, "set -e\nfalse\necho not-here"));
        let out = std::process::Command::new("bash").arg("-c").arg(&script).output().unwrap();
        let out = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.trim(), "update start\nupdate fail");
    }

    #[test]
    fn series_by_chip() {
        assert_eq!(branch_of(0x1b80), Some(Branch::Legacy580)); // GTX 1080
        assert_eq!(branch_of(0x13c2), Some(Branch::Legacy580)); // GTX 970
        assert_eq!(branch_of(0x1e87), Some(Branch::Newest)); // RTX 2080
        assert_eq!(branch_of(0x2684), Some(Branch::Newest)); // RTX 4090
        assert_eq!(branch_of(0x1180), None); // GTX 680
    }

    #[test]
    fn the_scripts_are_bash() {
        for script in [latest_plan(Branch::Legacy580, true).script, latest_plan(Branch::Newest, false).script, debian_plan().script, back_script(), guard_script()] {
            let dir = std::env::temp_dir().join(format!("glove-nv-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let f = dir.join("s.sh");
            std::fs::write(&f, &script).unwrap();
            let ok = std::process::Command::new("bash").arg("-n").arg(&f).status().unwrap().success();
            assert!(ok, "{script}");
        }
        let legacy = latest_plan(Branch::Legacy580, true).script;
        assert!(legacy.contains("debian12/x86_64/cuda-keyring") && legacy.contains("nvidia-driver-pinning-580") && legacy.contains("nvidia-driver-libs:i386"));
        assert!(legacy.contains("sha1.second_preimage_resistance = 2030-02-01"));
        let newest = latest_plan(Branch::Newest, false).script;
        assert!(newest.contains("debian13") && newest.contains("nvidia-kernel-open-dkms") && !newest.contains("crypto-policies/back-ends/apt-sequoia.config ]") && !newest.contains(":i386"));
    }
}
