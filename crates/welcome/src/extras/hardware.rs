//! The cards that ask for a driver or firmware from outside the free part of the system:
//! video (NVIDIA, AMD), wireless network (Intel, Realtek, Atheros/Qualcomm, Broadcom) and
//! the maker of the processor (for its microcode). Read from `/sys/bus/pci` and
//! `/proc/cpuinfo`.

use std::path::Path;

pub const NVIDIA: u16 = 0x10de;
pub const AMD: u16 = 0x1002;
pub const INTEL: u16 = 0x8086;
pub const REALTEK: u16 = 0x10ec;
pub const ATHEROS: u16 = 0x168c;
pub const QUALCOMM: u16 = 0x17cb;
pub const BROADCOM: u16 = 0x14e4;

/// The Broadcom chips of the `wl` driver (broadcom-sta-dkms), from the Debian wiki.
const WL_CHIPS: &[u16] = &[
    0x4311, 0x4312, 0x4315, 0x4727, 0x4328, 0x4329, 0x432a, 0x432b, 0x432c, 0x432d, 0x0576, 0x4353, 0x4357, 0x4358, 0x4359, 0x4365, 0x4331, 0x43b1, 0x43a0, 0x4360,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Device {
    pub vendor: u16,
    pub device: u16,
    /// PCI class, 24 bits (0x030000 = VGA).
    pub class: u32,
}

impl Device {
    pub fn is_video(&self) -> bool {
        self.class >> 16 == 0x03
    }
    pub fn is_wireless(&self) -> bool {
        self.class >> 8 == 0x0280
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hardware {
    pub devices: Vec<Device>,
    /// `GenuineIntel`, `AuthenticAMD` or empty.
    pub cpu_vendor: String,
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

impl Hardware {
    pub fn read(root: &Path) -> Self {
        let mut devices = Vec::new();
        if let Ok(dir) = std::fs::read_dir(root.join("sys/bus/pci/devices")) {
            for e in dir.flatten() {
                let f = |n: &str| std::fs::read_to_string(e.path().join(n)).ok().and_then(|s| hex(&s));
                if let (Some(vendor), Some(device), Some(class)) = (f("vendor"), f("device"), f("class")) {
                    devices.push(Device { vendor: vendor as u16, device: device as u16, class });
                }
            }
        }
        let mut cpu = cpu_vendor(&std::fs::read_to_string(root.join("proc/cpuinfo")).unwrap_or_default());
        // The BSD base has no /sys nor /proc: the cards by pciconf, the processor by its name.
        if cfg!(target_os = "freebsd") && root == Path::new("/") {
            if devices.is_empty() {
                let out = std::process::Command::new("pciconf").arg("-l").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                devices = parse_pciconf(&out);
            }
            if cpu.is_empty() {
                let out = std::process::Command::new("sysctl").args(["-n", "hw.model"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                cpu = cpu_vendor_from_model(&out);
            }
        }
        devices.sort_by_key(|d| (d.vendor, d.device, d.class));
        Self { devices, cpu_vendor: cpu }
    }

    pub fn video(&self, vendor: u16) -> bool {
        self.devices.iter().any(|d| d.is_video() && d.vendor == vendor)
    }

    pub fn wireless(&self, vendors: &[u16]) -> bool {
        self.devices.iter().any(|d| d.is_wireless() && vendors.contains(&d.vendor))
    }

    /// A Broadcom wireless card of the `wl` driver.
    pub fn broadcom_wl(&self) -> bool {
        self.devices.iter().any(|d| d.is_wireless() && d.vendor == BROADCOM && WL_CHIPS.contains(&d.device))
    }
}

/// The cards in `pciconf -l` ("vgapci0@pci0:1:0:0:\tclass=0x030000 rev=0xa1 hdr=0x00
/// vendor=0x10de device=0x1b80 …").
pub fn parse_pciconf(text: &str) -> Vec<Device> {
    text.lines()
        .filter_map(|l| {
            let field = |k: &str| l.split_whitespace().find_map(|w| w.strip_prefix(k)).and_then(hex);
            Some(Device { vendor: field("vendor=")? as u16, device: field("device=")? as u16, class: field("class=")? })
        })
        .collect()
}

/// The maker by the name of the processor ("Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz").
pub fn cpu_vendor_from_model(model: &str) -> String {
    let m = model.to_lowercase();
    if m.contains("intel") {
        "GenuineIntel".into()
    } else if m.contains("amd") {
        "AuthenticAMD".into()
    } else {
        String::new()
    }
}

pub fn cpu_vendor(cpuinfo: &str) -> String {
    cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("vendor_id").and_then(|v| v.split(':').nth(1)))
        .map(|v| v.trim().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A fake `/sys/bus/pci` with these devices (vendor, device, class).
    pub fn fake_root(name: &str, devs: &[(u16, u16, u32)], cpu: &str) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("glove-extras-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (i, (v, dv, c)) in devs.iter().enumerate() {
            let p = d.join(format!("sys/bus/pci/devices/0000:0{i}:00.0"));
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("vendor"), format!("0x{v:04x}\n")).unwrap();
            std::fs::write(p.join("device"), format!("0x{dv:04x}\n")).unwrap();
            std::fs::write(p.join("class"), format!("0x{c:06x}\n")).unwrap();
        }
        std::fs::create_dir_all(d.join("proc")).unwrap();
        std::fs::write(d.join("proc/cpuinfo"), format!("processor\t: 0\nvendor_id\t: {cpu}\ncpu family\t: 6\n")).unwrap();
        d
    }

    #[test]
    fn the_cards_are_read_from_sys() {
        let d = fake_root(
            "hw",
            &[(NVIDIA, 0x1c82, 0x030000), (INTEL, 0x2723, 0x028000), (REALTEK, 0x8168, 0x020000), (BROADCOM, 0x43b1, 0x028000), (AMD, 0x73bf, 0x030000), (INTEL, 0x9a49, 0x030000)],
            "GenuineIntel",
        );
        let h = Hardware::read(&d);
        assert_eq!(h.devices.len(), 6);
        assert!(h.video(NVIDIA) && h.video(AMD) && h.video(INTEL));
        assert!(h.wireless(&[INTEL]));
        // The Realtek of this sample is wired (0x0200), not wireless.
        assert!(!h.wireless(&[REALTEK]));
        assert!(h.broadcom_wl());
        assert_eq!(h.cpu_vendor, "GenuineIntel");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_cards_of_the_bsd_base() {
        let out = "vgapci0@pci0:1:0:0:\tclass=0x030000 rev=0xa1 hdr=0x00 vendor=0x10de device=0x1b80 subvendor=0x1458 subdevice=0x3702\n\
                   iwlwifi0@pci0:3:0:0:\tclass=0x028000 rev=0x1a hdr=0x00 vendor=0x8086 device=0x2723 subvendor=0x8086 subdevice=0x0084\n\
                   none3@pci0:0:31:4:\tclass=0x0c0500 rev=0x00 hdr=0x00 vendor=0x8086 device=0xa323\n";
        let h = Hardware { devices: parse_pciconf(out), cpu_vendor: cpu_vendor_from_model("Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz") };
        assert_eq!(h.devices.len(), 3);
        assert!(h.video(NVIDIA) && h.wireless(&[INTEL]) && !h.video(AMD));
        assert_eq!(h.cpu_vendor, "GenuineIntel");
        assert_eq!(cpu_vendor_from_model("AMD Ryzen 7 5800X 8-Core Processor"), "AuthenticAMD");
        assert_eq!(cpu_vendor_from_model("QEMU Virtual CPU"), "");
    }

    #[test]
    fn a_broadcom_not_of_wl_and_an_empty_machine() {
        let d = fake_root("hw2", &[(BROADCOM, 0x43a3, 0x028000), (REALTEK, 0xc821, 0x028000)], "AuthenticAMD");
        let h = Hardware::read(&d);
        assert!(!h.broadcom_wl());
        assert!(h.wireless(&[BROADCOM]) && h.wireless(&[REALTEK]));
        assert_eq!(h.cpu_vendor, "AuthenticAMD");
        let _ = std::fs::remove_dir_all(&d);
        let none = Hardware::read(Path::new("/nonexistent-glove"));
        assert!(none.devices.is_empty() && none.cpu_vendor.is_empty());
    }
}
