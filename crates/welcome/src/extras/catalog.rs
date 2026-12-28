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
    Steam,
    GameMode,
    MangoHud,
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
    Games,
    Developer,
}

/// Turns on the control of the screen of the NVIDIA driver (also in the image the system
/// starts from; the glove-os package brings the same file), and suspending: the driver keeps
/// what is in the memory of the card (`PreserveVideoMemoryAllocations`, saved in /var/tmp)
/// and the services of nvidia-suspend-common save and restore it. Without them, the windows
/// come back black or broken after suspending. That option goes in a file of its own: with it
/// and without the services (the glove-os package alone), the driver fails to suspend.
pub const NVIDIA_MODESET: &str = "printf 'options nvidia-drm modeset=1 fbdev=1\\noptions nvidia-current-drm modeset=1 fbdev=1\\n' > /etc/modprobe.d/glove-nvidia.conf && printf 'options nvidia NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\\noptions nvidia-current NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\\n' > /etc/modprobe.d/glove-nvidia-suspend.conf && { systemctl enable nvidia-suspend.service nvidia-hibernate.service nvidia-resume.service || true; } && update-initramfs -u";

/// GameMode only changes the processor for people of the `gamemode` group, and Debian's
/// package does not create it: the group, and the person who asked (sudo says who) in it.
pub const GAMEMODE_GROUP: &str = "{ getent group gamemode >/dev/null || systemd-sysusers /usr/lib/sysusers.d/gamemode.conf || groupadd --system gamemode; } && usermod -aG gamemode \"${SUDO_USER:?}\"";

/// Glove OS BSD: the compiler (Clang), the headers and the libraries of the base system,
/// left out of the image, from the official set of this release (base.txz, checked by its
/// MANIFEST), without touching what is there; then freebsd-update brings them to the fixes
/// of the system.
pub const BSD_BASE_DEV: &str = "r=$(freebsd-version -u | sed 's/-p[0-9]*$//') && a=$(uname -m) && d=/var/tmp/glove-base-dev && mkdir -p $d && \
fetch -q -o $d/MANIFEST https://download.freebsd.org/releases/$a/$r/MANIFEST && \
fetch -o $d/base.txz https://download.freebsd.org/releases/$a/$r/base.txz && \
[ \"$(sha256 -q $d/base.txz)\" = \"$(awk '$1 == \"base.txz\" { print $2 }' $d/MANIFEST)\" ] && \
tar -xpkf $d/base.txz -C / './usr/include' './usr/lib/clang' './usr/lib/*.a' './usr/lib/libprivatellvm*' './usr/lib/libprivateclang*' './usr/lib/libprivatelld*' \
'./usr/bin/cc' './usr/bin/c++' './usr/bin/cpp' './usr/bin/clang*' './usr/bin/ld' './usr/bin/ld.lld' './usr/bin/llvm-*' './usr/bin/ar' './usr/bin/nm' './usr/bin/ranlib' \
'./usr/bin/strip' './usr/bin/objcopy' './usr/bin/objdump' './usr/bin/readelf' './usr/bin/size' './usr/bin/addr2line' './usr/bin/c++filt' './usr/bin/gcov' && \
rm -rf $d && { freebsd-update --not-running-from-cron fetch install || true; } && cc --version >/dev/null";

/// What Steam uses (the recommends of steam-libs, which the system installs without).
pub const GAME_LIBS: [&str; 17] = [
    "libasound2-plugins", "libegl1", "libgbm1", "libgl1-mesa-dri", "libglx-mesa0", "libglib2.0-0t64", "libnm0", "libsdl2-2.0-0", "libusb-1.0-0",
    "libva-drm2", "libva-glx2", "libxkbcommon-x11-0", "libxss1", "libvulkan1", "mesa-vulkan-drivers", "libpulse0", "libgl1",
];
pub const GAME_LIBS_I386: [&str; 17] = [
    "libasound2-plugins:i386", "libegl1:i386", "libgbm1:i386", "libgl1-mesa-dri:i386", "libglx-mesa0:i386", "libglib2.0-0t64:i386", "libnm0:i386",
    "libsdl2-2.0-0:i386", "libusb-1.0-0:i386", "libva-drm2:i386", "libva-glx2:i386", "libxkbcommon-x11-0:i386", "libxss1:i386", "libvulkan1:i386",
    "mesa-vulkan-drivers:i386", "libpulse0:i386", "libgl1:i386",
];
/// The 32-bit OpenGL and Vulkan of the NVIDIA driver (Steam and older games).
pub const NVIDIA_I386: [&str; 2] = ["nvidia-driver-libs:i386", "nvidia-vulkan-icd:i386"];
/// Before the list of packages is read again: dpkg takes 32-bit packages, and the license of
/// Steam is answered (the Steam client shows it again when it first opens).
pub const GAMES_BEFORE: &str = "dpkg --add-architecture i386 && printf 'steam-installer steam/question select I AGREE\\nsteam-installer steam/license note \\n' | debconf-set-selections";

impl Id {
    pub const ALL: [Id; 18] = [
        Id::Repos,
        Id::Nvidia,
        Id::AmdGraphics,
        Id::Wireless,
        Id::Microcode,
        Id::AllFirmware,
        Id::Codecs,
        Id::Steam,
        Id::GameMode,
        Id::MangoHud,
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

    /// The name on the command line (`glove-welcome --install nvidia,codecs`).
    pub fn key(self) -> &'static str {
        match self {
            Id::Repos => "repos",
            Id::Nvidia => "nvidia",
            Id::AmdGraphics => "amd-graphics",
            Id::Wireless => "wireless",
            Id::Microcode => "microcode",
            Id::AllFirmware => "all-firmware",
            Id::Codecs => "codecs",
            Id::Steam => "steam",
            Id::GameMode => "gamemode",
            Id::MangoHud => "mangohud",
            Id::Build => "build",
            Id::GloveRust => "glove-rust",
            Id::Python => "python",
            Id::Node => "node",
            Id::Php => "php",
            Id::Java => "java",
            Id::Go => "go",
            Id::Ruby => "ruby",
        }
    }

    pub fn from_key(k: &str) -> Option<Id> {
        Id::ALL.iter().copied().find(|i| i.key() == k)
    }

    /// The sections of System Information where it is offered (by their names there).
    pub fn info_sections(self) -> &'static [&'static str] {
        match self {
            Id::Nvidia | Id::AmdGraphics => &["Gráficos"],
            Id::Codecs => &["Gráficos", "Áudio"],
            Id::Wireless => &["Rede"],
            Id::Microcode | Id::AllFirmware => &["Hardware"],
            Id::Repos => &["Software"],
            _ => &[],
        }
    }

    pub fn screen(self) -> Screen {
        match self {
            Id::Repos | Id::Nvidia | Id::AmdGraphics | Id::Wireless | Id::Microcode | Id::AllFirmware | Id::Codecs => Screen::Drivers,
            Id::Steam | Id::GameMode | Id::MangoHud => Screen::Games,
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
            Id::Steam => "Steam",
            Id::GameMode => "GameMode",
            Id::MangoHud => tr!("MangoHud e vkcube"),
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
            (Id::Nvidia, Family::FreeBsd) => tr!("Driver 580 da própria NVIDIA, para placas GeForce GTX 900 ou mais novas, carregado sozinho na partida."),
            (Id::Codecs, Family::FreeBsd) => tr!("Os plugins do GStreamer, para tocar MP3, AAC, H.264, HEVC e outros formatos nos apps que usam o GStreamer (os do Glove e o Firefox usam o FFmpeg, que já vem)."),
            (Id::Build, Family::FreeBsd) => tr!("O compilador (Clang), os cabeçalhos e as bibliotecas do sistema base, gmake, cmake, ninja, meson, pkgconf, gdb, Git e Git LFS."),
            (Id::Php, Family::FreeBsd) => tr!("PHP 8.4 de linha de comando com Composer."),
            (Id::Java, Family::FreeBsd) => tr!("O OpenJDK 21 com Maven."),
            (Id::Ruby, Family::FreeBsd) => tr!("Ruby com gems e o Bundler."),
            (Id::Repos, Family::Ubuntu) => tr!("Liga as partes universe, restricted e multiverse do Ubuntu."),
            (Id::Repos, _) => tr!("Liga as partes contrib, non-free e non-free-firmware do Debian, de onde vêm os drivers e firmwares abaixo."),
            (Id::Nvidia, Family::Ubuntu) => tr!("O driver indicado pelo Ubuntu para a sua placa (ubuntu-drivers)."),
            (Id::Nvidia, _) => tr!("Driver da própria NVIDIA, para placas GeForce GTX 750 ou mais novas. As mais antigas ficam com o driver livre."),
            (Id::AmdGraphics, _) => tr!("Necessário para a aceleração das placas de vídeo Radeon."),
            (Id::Wireless, _) => tr!("Para o Wi-Fi funcionar com a placa deste computador."),
            (Id::Microcode, _) => tr!("Correções do fabricante do processador, carregadas ao ligar."),
            (Id::AllFirmware, _) => tr!("Firmwares de outras placas e periféricos que a lista acima não cobre."),
            (Id::Codecs, _) => tr!("Para tocar MP3, AAC, H.264, HEVC e outros formatos em todos os apps."),
            (Id::Steam, _) => tr!("A loja e o app de jogos da Valve, com o Proton para os jogos do Windows. Liga os pacotes de 32 bits do sistema, que ele e os jogos antigos usam. Na primeira vez que abre, ele baixa o resto dele (uns 300 MB)."),
            (Id::GameMode, _) => tr!("Deixa o processador no máximo enquanto um jogo está na frente. O modo jogo do Glove o chama sozinho."),
            (Id::MangoHud, _) => tr!("Mostra o ritmo dos quadros, a CPU e a placa por cima do jogo. O vkcube e o vulkaninfo conferem a placa."),
            (Id::Build, _) => tr!("build-essential, make, cmake, ninja, meson, pkg-config, gdb, Git, Git LFS e o cliente SSH."),
            (Id::GloveRust, _) => tr!("Rust estável pelo rustup (com rustfmt, clippy e rust-analyzer) e as bibliotecas para compilar o Glove. Uns 2 GB."),
            (Id::Python, _) => tr!("Python 3 com pip, venv e pipx."),
            (Id::Node, _) => tr!("O Node.js LTS da NodeSource, com o npm atual (npm install -g sem sudo)."),
            (Id::Php, _) => tr!("PHP de linha de comando com Composer."),
            (Id::Java, _) => tr!("O Java LTS da Eclipse Adoptium (Temurin 25) com Maven."),
            (Id::Go, _) => tr!("A versão atual do Go, do go.dev."),
            (Id::Ruby, _) => tr!("Ruby completo, com gems e a documentação."),
        }
    }

    /// The system packages (empty when the option is something else, like the sources).
    pub fn packages(self, sys: &SystemInfo) -> Vec<&'static str> {
        let deb = sys.family == Family::Debian;
        let hw = &sys.hardware;
        if sys.family == Family::FreeBsd {
            return self.bsd_packages(sys);
        }
        match self {
            Id::Repos => vec![],
            // GBM and EGL Wayland: Glove draws the screen through them (without them, the
            // NVIDIA driver gives it no screen). Debian only recommends several of these,
            // and the system installs without recommends: each one is named here (the
            // allocator is the GBM of NVIDIA, nvidia-settings the control panel, nvcuvid the
            // video decoding of the card for the Videos app, nvidia-suspend-common the saving
            // of the memory of the card when suspending).
            Id::Nvidia if deb => {
                let mut p = vec![
                    "linux-headers-amd64", "nvidia-kernel-dkms", "nvidia-driver", "firmware-misc-nonfree",
                    "libnvidia-encode1", "libnvidia-allocator1", "libegl-nvidia0", "libgles-nvidia1", "libgles-nvidia2",
                    "libglx-nvidia0", "libnvidia-cfg1", "libnvidia-egl-gbm1", "libnvidia-egl-wayland1",
                    "nvidia-vulkan-icd", "nvidia-persistenced", "nvidia-settings", "nvidia-smi", "nvidia-suspend-common", "libnvcuvid1",
                ];
                // With 32-bit packages on (Steam): the 32-bit OpenGL and Vulkan of the
                // driver, or the Steam client and older games find no card.
                if sys.i386 {
                    p.extend(NVIDIA_I386);
                }
                p
            }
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
            // Steam without the recommends (the system installs without them): the ones it
            // uses named in both architectures; with the NVIDIA driver, its 32-bit OpenGL
            // and Vulkan too.
            Id::GameMode => vec!["gamemode"],
            Id::MangoHud => vec!["mangohud", "vulkan-tools", "mesa-vulkan-drivers"],
            Id::Steam => {
                let mut p = vec!["steam-installer", "steam-devices"];
                p.extend(GAME_LIBS);
                p.extend(GAME_LIBS_I386);
                if sys.installed.contains("nvidia-driver") {
                    p.extend(NVIDIA_I386);
                }
                p
            }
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
            // From NodeSource (super::official): its nodejs brings npm.
            Id::Node => vec!["nodejs"],
            Id::Php => vec!["php-cli", "composer"],
            Id::Java => vec![super::official::JAVA_PACKAGE, "maven"],
            // The tarball of go.dev (super::official::GO_FUNCTION) comes with curl.
            Id::Go => vec!["curl", "ca-certificates"],
            Id::Ruby => vec!["ruby-full"],
        }
    }

    /// The packages of the BSD base (pkg). The firmwares of the video and Wi-Fi cards
    /// already come with the system (gpu-firmware-kmod and wifi-firmware-kmod).
    fn bsd_packages(self, sys: &SystemInfo) -> Vec<&'static str> {
        match self {
            Id::Repos | Id::AmdGraphics | Id::Wireless | Id::AllFirmware | Id::Steam | Id::GameMode | Id::MangoHud => vec![],
            Id::Nvidia => vec!["nvidia-driver-580", "nvidia-drm-612-kmod-580"],
            Id::Microcode => match sys.hardware.cpu_vendor.as_str() {
                "GenuineIntel" => vec!["cpu-microcode-intel"],
                "AuthenticAMD" => vec!["cpu-microcode-amd"],
                _ => vec![],
            },
            Id::Codecs => vec!["gstreamer1-plugins-good", "gstreamer1-plugins-bad", "gstreamer1-plugins-ugly", "gstreamer1-libav", "ffmpeg"],
            Id::Build => vec!["gmake", "cmake", "ninja", "meson", "pkgconf", "gdb", "git", "git-lfs", "curl"],
            Id::GloveRust => vec![
                "rustup-init", "wayland", "wayland-protocols", "libinput", "libxkbcommon", "mesa-libs", "libdrm", "seatd", "libudev-devd", "poppler-glib", "basu", "glib",
                "fontconfig", "dejavu", "libX11", "libXcursor", "libXrandr", "libXi", "libxcb",
            ],
            Id::Python => vec!["python3", "py312-pip", "py312-virtualenv", "py312-pipx"],
            Id::Node => vec!["node", "npm"],
            Id::Php => vec!["php84", "php84-composer"],
            Id::Java => vec!["openjdk21", "maven"],
            Id::Go => vec!["go"],
            Id::Ruby => vec!["ruby", "ruby34-gems", "rubygem-bundler"],
        }
    }

    /// Run as administrator after the packages (Ubuntu's driver tool).
    pub fn after(self, sys: &SystemInfo) -> Option<&'static str> {
        match (self, sys.family) {
            (Id::Build, Family::FreeBsd) => Some(BSD_BASE_DEV),
            // The microcode loads with the kernel (the loader reads it from /boot/firmware).
            (Id::Microcode, Family::FreeBsd) => match sys.hardware.cpu_vendor.as_str() {
                "GenuineIntel" => Some("sysrc -f /boot/loader.conf cpu_microcode_load=YES cpu_microcode_name=/boot/firmware/intel-ucode.bin"),
                "AuthenticAMD" => Some("sysrc -f /boot/loader.conf cpu_microcode_load=YES cpu_microcode_name=/boot/firmware/amd-ucode.bin"),
                _ => None,
            },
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
            Family::Debian => matches!(self, Id::Nvidia | Id::AmdGraphics | Id::Wireless | Id::Microcode | Id::AllFirmware | Id::Steam),
            // universe/multiverse: the codecs, pipx, composer…
            Family::Ubuntu => !matches!(self, Id::Repos | Id::Nvidia | Id::Build),
            Family::FreeBsd | Family::Other => false,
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
        if sys.family == Family::FreeBsd {
            return match self {
                Id::Repos | Id::AmdGraphics | Id::Wireless | Id::AllFirmware | Id::Steam | Id::GameMode | Id::MangoHud => false,
                Id::Nvidia => hw.video(NVIDIA),
                Id::Microcode => !self.packages(sys).is_empty(),
                _ => true,
            };
        }
        match self {
            // With NVIDIA's own driver on, Debian's is not offered (it would replace it).
            Id::Nvidia if deb && super::nvidia::from_nvidia() => false,
            Id::Nvidia => hw.video(NVIDIA),
            // Ubuntu brings the firmwares and the microcode in linux-firmware.
            Id::AmdGraphics => deb && hw.video(AMD),
            Id::Wireless => deb && hw.wireless(&[INTEL, REALTEK, ATHEROS, QUALCOMM, BROADCOM]),
            Id::Microcode => deb && !self.packages(sys).is_empty(),
            Id::AllFirmware => deb,
            // The Debian packages of Steam (contrib) and the 32-bit part.
            Id::Steam => deb,
            // gamemode and mangohud: the same names in Debian and Ubuntu.
            Id::GameMode | Id::MangoHud => sys.apt,
            _ => true,
        }
    }

    /// Already on this computer.
    pub fn installed(self, sys: &SystemInfo, rust_ready: bool) -> bool {
        match self {
            Id::Repos => super::sources::already_on(&sys.sources, sys.family),
            Id::Nvidia if sys.family == Family::Ubuntu => sys.installed.iter().any(|p| p.starts_with("nvidia-driver-")),
            // Installed is not enough: without the group, the system refuses all it asks.
            Id::GameMode => sys.installed.contains("gamemode") && sys.gamemode_ready,
            Id::GloveRust => rust_ready && self.packages(sys).iter().all(|p| sys.installed.contains(*p)),
            // With the npm of the person too (plan::NPM_SETUP): before it, Node.js comes
            // unchecked, and checking it sets the npm up.
            Id::Node if super::official::applies(sys.family) => {
                std::path::Path::new(super::official::NODESOURCE_SOURCES).exists() && npm_ready(&super::home()) && sys.installed.contains("nodejs")
            }
            Id::Go if super::official::applies(sys.family) => std::path::Path::new(super::official::GO_ROOT).join("bin/go").is_file(),
            // On the BSD base, also the compiler and the headers of the base system.
            Id::Build if sys.family == Family::FreeBsd => std::path::Path::new("/usr/include/stdio.h").exists() && self.packages(sys).iter().all(|p| sys.installed.contains(*p)),
            _ => {
                let p = self.packages(sys);
                !p.is_empty() && p.iter().all(|p| sys.installed.contains(*p))
            }
        }
    }
}

/// The npm of the person installs in ~/.local (plan::NPM_SETUP).
pub fn npm_ready(home: &std::path::Path) -> bool {
    std::fs::read_to_string(home.join(".npmrc")).is_ok_and(|t| t.lines().any(|l| l.trim_start().starts_with("prefix")))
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
        SystemInfo { family, apt: family != Family::FreeBsd, pkg: family == Family::FreeBsd, live: false, secure_boot: false, installed: HashSet::new(), hardware, sources: vec![], i386: false, gamemode_ready: false }
    }

    #[test]
    fn the_hardware_decides_what_shows() {
        let s = sys(Family::Debian, &[(NVIDIA, 0x1c82, 0x030000), (INTEL, 0x2723, 0x028000)], "GenuineIntel");
        // On a computer with NVIDIA's own driver the Debian one is not offered (that is right).
        assert!((Id::Nvidia.shown(&s) || super::super::nvidia::from_nvidia()) && Id::Wireless.shown(&s) && Id::Microcode.shown(&s));
        assert!(!Id::AmdGraphics.shown(&s));
        assert_eq!(Id::Wireless.packages(&s), vec!["firmware-iwlwifi"]);
        assert_eq!(Id::Microcode.packages(&s), vec!["intel-microcode"]);
        assert!(Id::Nvidia.packages(&s).contains(&"nvidia-driver"));
        assert!(!Id::Nvidia.packages(&s).contains(&"nvidia-driver-libs:i386"));
        let mut s32 = s.clone();
        s32.i386 = true;
        assert!(Id::Nvidia.packages(&s32).contains(&"nvidia-driver-libs:i386"));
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
    fn the_bsd_base_takes_its_packages_from_pkg() {
        let s = sys(Family::FreeBsd, &[(NVIDIA, 0x1b80, 0x030000), (INTEL, 0x2723, 0x028000)], "GenuineIntel");
        // The firmwares come with the system; there are no parts of the repository to turn on.
        assert!(!Id::Repos.shown(&s) && !Id::Wireless.shown(&s) && !Id::AmdGraphics.shown(&s) && !Id::AllFirmware.shown(&s));
        assert!(Id::Nvidia.shown(&s) && Id::Microcode.shown(&s) && Id::Build.shown(&s));
        assert_eq!(Id::Nvidia.packages(&s), vec!["nvidia-driver-580", "nvidia-drm-612-kmod-580"]);
        assert_eq!(Id::Microcode.packages(&s), vec!["cpu-microcode-intel"]);
        assert!(Id::Microcode.after(&s).unwrap().contains("intel-ucode.bin"));
        assert_eq!(Id::Build.after(&s), Some(BSD_BASE_DEV));
        assert!(BSD_BASE_DEV.contains("base.txz") && BSD_BASE_DEV.contains("sha256 -q") && BSD_BASE_DEV.contains("tar -xpkf"));
        assert!(Id::ALL.iter().all(|i| !i.needs_repos(Family::FreeBsd)));
        assert!(Id::LANGUAGES.iter().all(|i| !i.packages(&s).is_empty()));
        assert!(Id::Python.packages(&s).contains(&"py312-pip") && Id::GloveRust.packages(&s).contains(&"rustup-init"));
    }

    #[test]
    fn installed_and_requirements() {
        let mut s = sys(Family::Debian, &[], "");
        assert!(!Id::Ruby.installed(&s, false));
        s.installed.insert("ruby-full".into());
        assert!(Id::Ruby.installed(&s, false));
        for p in Id::GloveRust.packages(&s) {
            s.installed.insert(p.into());
        }
        assert!(!Id::GloveRust.installed(&s, false));
        assert!(Id::GloveRust.installed(&s, true));
        assert_eq!(Id::GloveRust.requires(), Some(Id::Build));
        assert!(Id::ALL.iter().all(|i| !i.name().is_empty() && !i.about(Family::Debian).is_empty()));
    }
}
