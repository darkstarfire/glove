//! The options of the two screens: what each one installs, on which family, what it needs
//! and whether this computer shows it.

use super::hardware::{AMD, ATHEROS, BROADCOM, INTEL, NVIDIA, QUALCOMM, REALTEK};
use super::system::{Family, SystemInfo};
use glove_config::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Repos,
    Nvidia,
    AmdGraphics,
    Wireless,
    Microcode,
    AllFirmware,
    Codecs,
    Build,
    GloveRust,
    Python,
    Node,
    Php,
    Java,
    Go,
    Ruby,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Drivers,
    Developer,
}

/// Turns on the control of the screen of the NVIDIA driver (also in the image the system
/// starts from; the glove-os package brings the same file), and suspending: the driver keeps
/// what is in the memory of the card (`PreserveVideoMemoryAllocations`, saved in /var/tmp)
/// and the services of nvidia-suspend-common save and restore it. Without them, the windows
/// come back black or broken after suspending. That option goes in a file of its own: with it
/// and without the services (the glove-os package alone), the driver fails to suspend.
pub const NVIDIA_MODESET: &str = "printf 'options nvidia-drm modeset=1 fbdev=1\\noptions nvidia-current-drm modeset=1 fbdev=1\\n' > /etc/modprobe.d/glove-nvidia.conf && printf 'options nvidia NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\\noptions nvidia-current NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\\n' > /etc/modprobe.d/glove-nvidia-suspend.conf && { systemctl enable nvidia-suspend.service nvidia-hibernate.service nvidia-resume.service || true; } && update-initramfs -u";

impl Id {
    pub const ALL: [Id; 15] = [
        Id::Repos,
        Id::Nvidia,
        Id::AmdGraphics,
        Id::Wireless,
        Id::Microcode,
        Id::AllFirmware,
        Id::Codecs,
        Id::Build,
        Id::GloveRust,
        Id::Python,
        Id::Node,
        Id::Php,
        Id::Java,
        Id::Go,
        Id::Ruby,
    ];

    pub const LANGUAGES: [Id; 6] = [Id::Python, Id::Node, Id::Php, Id::Java, Id::Go, Id::Ruby];

    pub fn screen(self) -> Screen {
        match self {
            Id::Repos | Id::Nvidia | Id::AmdGraphics | Id::Wireless | Id::Microcode | Id::AllFirmware | Id::Codecs => Screen::Drivers,
            _ => Screen::Developer,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Id::Repos => tr!("Repositórios de drivers e firmwares de terceiros"),
            Id::Nvidia => tr!("Driver de vídeo da NVIDIA"),
            Id::AmdGraphics => tr!("Firmware de vídeo da AMD"),
            Id::Wireless => tr!("Firmware da rede sem fio"),
            Id::Microcode => tr!("Microcódigo do processador"),
            Id::AllFirmware => tr!("Todos os firmwares não livres"),
            Id::Codecs => tr!("Codecs de áudio e vídeo"),
            Id::Build => tr!("Ferramentas de compilação, Git e SSH"),
            Id::GloveRust => tr!("Quer instalar a suíte de desenvolvimento do Glove e do Rust?"),
            Id::Python => "Python",
            Id::Node => "Node.js",
            Id::Php => "PHP",
            Id::Java => "Java",
            Id::Go => "Go",
            Id::Ruby => "Ruby",
        }
    }

    /// One sentence on what it installs.
    pub fn about(self, family: Family) -> &'static str {
        match (self, family) {
            (Id::Repos, Family::Ubuntu) => tr!("Liga as partes universe, restricted e multiverse do Ubuntu."),
            (Id::Repos, _) => tr!("Liga as partes contrib, non-free e non-free-firmware do Debian, de onde vêm os drivers e firmwares abaixo."),
            (Id::Nvidia, Family::Ubuntu) => tr!("O driver indicado pelo Ubuntu para a sua placa (ubuntu-drivers)."),
            (Id::Nvidia, _) => tr!("Driver da própria NVIDIA, para placas GeForce GTX 750 ou mais novas. As mais antigas ficam com o driver livre."),
            (Id::AmdGraphics, _) => tr!("Necessário para a aceleração das placas de vídeo Radeon."),
            (Id::Wireless, _) => tr!("Para o Wi-Fi funcionar com a placa deste computador."),
            (Id::Microcode, _) => tr!("Correções do fabricante do processador, carregadas ao ligar."),
            (Id::AllFirmware, _) => tr!("Firmwares de outras placas e periféricos que a lista acima não cobre."),
            (Id::Codecs, _) => tr!("Para tocar MP3, AAC, H.264, HEVC e outros formatos em todos os apps."),
            (Id::Build, _) => tr!("build-essential, make, cmake, ninja, meson, pkg-config, gdb, Git, Git LFS e o cliente SSH."),
            (Id::GloveRust, _) => tr!("Rust estável pelo rustup (com rustfmt, clippy e rust-analyzer) e as bibliotecas para compilar o Glove. Uns 2 GB."),
            (Id::Python, _) => tr!("Python 3 com pip, venv e pipx."),
            (Id::Node, _) => tr!("Node.js com npm."),
            (Id::Php, _) => tr!("PHP de linha de comando com Composer."),
            (Id::Java, _) => tr!("O JDK padrão do sistema com Maven."),
            (Id::Go, _) => tr!("O compilador Go."),
            (Id::Ruby, _) => tr!("Ruby completo, com gems e a documentação."),
        }
    }

    /// The system packages (empty when the option is something else, like the sources).
    pub fn packages(self, sys: &SystemInfo) -> Vec<&'static str> {
        let deb = sys.family == Family::Debian;
        let hw = &sys.hardware;
        match self {
            Id::Repos => vec![],
            // GBM and EGL Wayland: Glove draws the screen through them (without them, the
            // NVIDIA driver gives it no screen). Debian only recommends several of these,
            // and the system installs without recommends: each one is named here (the
            // allocator is the GBM of NVIDIA, nvidia-settings the control panel, nvcuvid the
            // video decoding of the card for the Videos app, nvidia-suspend-common the saving
            // of the memory of the card when suspending).
            Id::Nvidia if deb => vec![
                "linux-headers-amd64", "nvidia-kernel-dkms", "nvidia-driver", "firmware-misc-nonfree",
                "libnvidia-encode1", "libnvidia-allocator1", "libegl-nvidia0", "libgles-nvidia1", "libgles-nvidia2",
                "libglx-nvidia0", "libnvidia-cfg1", "libnvidia-egl-gbm1", "libnvidia-egl-wayland1",
                "nvidia-vulkan-icd", "nvidia-persistenced", "nvidia-settings", "nvidia-smi", "nvidia-suspend-common", "libnvcuvid1",
            ],
            Id::Nvidia => vec!["ubuntu-drivers-common"],
            Id::AmdGraphics => vec!["firmware-amd-graphics"],
            Id::Wireless => {
                let mut p = Vec::new();
                if hw.wireless(&[INTEL]) {
                    p.push("firmware-iwlwifi");
                }
                if hw.wireless(&[REALTEK]) {
                    p.push("firmware-realtek");
                }
                if hw.wireless(&[ATHEROS, QUALCOMM]) {
                    p.push("firmware-atheros");
                }
                if hw.wireless(&[BROADCOM]) {
                    p.push("firmware-brcm80211");
                    if hw.broadcom_wl() {
                        p.extend(["linux-headers-amd64", "broadcom-sta-dkms"]);
                    }
                }
                p
            }
            Id::Microcode => match hw.cpu_vendor.as_str() {
                "GenuineIntel" => vec!["intel-microcode"],
                "AuthenticAMD" => vec!["amd64-microcode"],
                _ => vec![],
            },
            Id::AllFirmware => vec!["firmware-linux-nonfree", "firmware-misc-nonfree"],
            Id::Codecs => vec!["gstreamer1.0-plugins-good", "gstreamer1.0-plugins-bad", "gstreamer1.0-plugins-ugly", "gstreamer1.0-libav", "libavcodec-extra", "ffmpeg"],
            Id::Build => vec!["build-essential", "make", "cmake", "ninja-build", "meson", "pkg-config", "gdb", "git", "git-lfs", "openssh-client", "curl"],
            Id::GloveRust => vec![
                "rustup",
                "libudev-dev",
                "libinput-dev",
                "libseat-dev",
                "libgbm-dev",
                "libdrm-dev",
                "libxkbcommon-dev",
                "libegl-dev",
                "libgles-dev",
                "fontconfig",
                "fonts-dejavu-core",
                "libpoppler-glib-dev",
                "libgtk-4-dev",
                "libwebkitgtk-6.0-dev",
            ],
            Id::Python => vec!["python3", "python3-pip", "python3-venv", "pipx"],
            Id::Node => vec!["nodejs", "npm"],
            Id::Php => vec!["php-cli", "composer"],
            Id::Java => vec!["default-jdk", "maven"],
            Id::Go => vec!["golang-go"],
            Id::Ruby => vec!["ruby-full"],
        }
    }

    /// Run as administrator after the packages (Ubuntu's driver tool).
    pub fn after(self, sys: &SystemInfo) -> Option<&'static str> {
        match (self, sys.family) {
            (Id::Nvidia, Family::Ubuntu) => Some("ubuntu-drivers install"),
            // Debian loads nvidia-drm without the control of the screen (modeset), and a
            // Wayland session such as Glove's then starts on a black screen ("Error loading
            // resource handles"). Ubuntu's driver already turns it on.
            (Id::Nvidia, Family::Debian) => Some(NVIDIA_MODESET),
            _ => None,
        }
    }

    /// Its packages come from the third-party parts of the repository.
    pub fn needs_repos(self, family: Family) -> bool {
        match family {
            Family::Debian => matches!(self, Id::Nvidia | Id::AmdGraphics | Id::Wireless | Id::Microcode | Id::AllFirmware),
            // universe/multiverse: the codecs, pipx, composer…
            Family::Ubuntu => !matches!(self, Id::Repos | Id::Nvidia | Id::Build),
            Family::Other => false,
        }
    }

    /// Marked together with this one.
    pub fn requires(self) -> Option<Id> {
        (self == Id::GloveRust).then_some(Id::Build)
    }

    /// This computer shows the option.
    pub fn shown(self, sys: &SystemInfo) -> bool {
        let deb = sys.family == Family::Debian;
        let hw = &sys.hardware;
        match self {
            Id::Nvidia => hw.video(NVIDIA),
            // Ubuntu brings the firmwares and the microcode in linux-firmware.
            Id::AmdGraphics => deb && hw.video(AMD),
            Id::Wireless => deb && hw.wireless(&[INTEL, REALTEK, ATHEROS, QUALCOMM, BROADCOM]),
            Id::Microcode => deb && !self.packages(sys).is_empty(),
            Id::AllFirmware => deb,
            _ => true,
        }
    }

    /// Already on this computer.
    pub fn installed(self, sys: &SystemInfo, rust_ready: bool) -> bool {
        match self {
            Id::Repos => super::sources::already_on(&sys.sources, sys.family),
            Id::Nvidia if sys.family == Family::Ubuntu => sys.installed.iter().any(|p| p.starts_with("nvidia-driver-")),
            Id::GloveRust => rust_ready && self.packages(sys).iter().all(|p| sys.installed.contains(*p)),
            _ => {
                let p = self.packages(sys);
                !p.is_empty() && p.iter().all(|p| sys.installed.contains(*p))
            }
        }
    }
}

/// The Rust of the person is there (`~/.rustup/toolchains` with something in it).
pub fn rust_ready(home: &std::path::Path) -> bool {
    std::fs::read_dir(home.join(".rustup/toolchains")).is_ok_and(|mut d| d.next().is_some())
}

#[cfg(test)]
pub mod tests {
    use super::super::hardware::{tests::fake_root, Hardware};
    use super::*;
    use std::collections::HashSet;

    pub fn sys(family: Family, devs: &[(u16, u16, u32)], cpu: &str) -> SystemInfo {
        let d = fake_root(&format!("cat-{family:?}-{}", devs.len()), devs, cpu);
        let hardware = Hardware::read(&d);
        let _ = std::fs::remove_dir_all(&d);
        SystemInfo { family, apt: true, live: false, secure_boot: false, installed: HashSet::new(), hardware, sources: vec![] }
    }

    #[test]
    fn the_hardware_decides_what_shows() {
        let s = sys(Family::Debian, &[(NVIDIA, 0x1c82, 0x030000), (INTEL, 0x2723, 0x028000)], "GenuineIntel");
        assert!(Id::Nvidia.shown(&s) && Id::Wireless.shown(&s) && Id::Microcode.shown(&s));
        assert!(!Id::AmdGraphics.shown(&s));
        assert_eq!(Id::Wireless.packages(&s), vec!["firmware-iwlwifi"]);
        assert_eq!(Id::Microcode.packages(&s), vec!["intel-microcode"]);
        assert!(Id::Nvidia.packages(&s).contains(&"nvidia-driver"));
        assert!(Id::Nvidia.packages(&s).contains(&"libnvidia-egl-gbm1"));
        assert!(Id::Nvidia.packages(&s).contains(&"libnvidia-allocator1"));
        assert!(Id::Nvidia.packages(&s).contains(&"nvidia-settings"));
        assert!(Id::Nvidia.packages(&s).contains(&"nvidia-suspend-common"));
        assert!(NVIDIA_MODESET.contains("PreserveVideoMemoryAllocations=1") && NVIDIA_MODESET.contains("nvidia-resume.service"));
        assert_eq!(Id::Nvidia.after(&s), Some(NVIDIA_MODESET));
        let plain = sys(Family::Debian, &[(INTEL, 0x9a49, 0x030000)], "");
        assert!(!Id::Nvidia.shown(&plain) && !Id::Wireless.shown(&plain) && !Id::Microcode.shown(&plain));
        assert!(Id::Codecs.shown(&plain) && Id::GloveRust.shown(&plain));
    }

    #[test]
    fn broadcom_realtek_and_amd() {
        let s = sys(Family::Debian, &[(BROADCOM, 0x4727, 0x028000), (REALTEK, 0xc821, 0x028000), (AMD, 0x73bf, 0x030000)], "AuthenticAMD");
        let w = Id::Wireless.packages(&s);
        assert!(w.contains(&"firmware-realtek") && w.contains(&"firmware-brcm80211") && w.contains(&"broadcom-sta-dkms"));
        assert!(Id::AmdGraphics.shown(&s));
        assert_eq!(Id::Microcode.packages(&s), vec!["amd64-microcode"]);
    }

    #[test]
    fn ubuntu_uses_its_own_driver_tool_and_hides_firmware() {
        let s = sys(Family::Ubuntu, &[(NVIDIA, 0x2484, 0x030000), (INTEL, 0x2723, 0x028000)], "GenuineIntel");
        assert!(Id::Nvidia.shown(&s));
        assert_eq!(Id::Nvidia.after(&s), Some("ubuntu-drivers install"));
        assert!(!Id::Wireless.shown(&s) && !Id::Microcode.shown(&s) && !Id::AllFirmware.shown(&s));
        assert!(Id::Codecs.needs_repos(Family::Ubuntu));
        assert!(!Id::Codecs.needs_repos(Family::Debian));
    }

    #[test]
    fn installed_and_requirements() {
        let mut s = sys(Family::Debian, &[], "");
        assert!(!Id::Go.installed(&s, false));
        s.installed.insert("golang-go".into());
        assert!(Id::Go.installed(&s, false));
        for p in Id::GloveRust.packages(&s) {
            s.installed.insert(p.into());
        }
        assert!(!Id::GloveRust.installed(&s, false));
        assert!(Id::GloveRust.installed(&s, true));
        assert_eq!(Id::GloveRust.requires(), Some(Id::Build));
        assert!(Id::ALL.iter().all(|i| !i.name().is_empty() && !i.about(Family::Debian).is_empty()));
    }
}
