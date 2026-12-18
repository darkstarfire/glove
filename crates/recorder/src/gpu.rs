//! The computer's video cards and what each one records.
//!
//! `gpus` reads the cards from sysfs (vendor and driver of each render node). For each
//! card the hardware encoders worth trying are tested with a real encoding (`probe`):
//! NVENC only with the NVIDIA driver (nouveau has none), VA-API on Intel and AMD (the
//! NVIDIA VA-API does not encode), Quick Sync on Intel only for a format VA-API does not
//! record. The result is kept in `~/.cache/glove/recorder-encoders.toml` with a key made
//! of what can change it (FFmpeg, the libraries and drivers, the kernel, the cards), so
//! the tests run again only when one of them changes.

use crate::{detect_encoders, hardware_config, probe, Encoders, Format, Quality, VideoBackend};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A video card: a render node of the kernel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gpu {
    /// "NVIDIA", "AMD", "Intel" or the PCI vendor id.
    pub vendor: String,
    /// The kernel driver: `nvidia`, `nouveau`, `amdgpu`, `radeon`, `i915`, `xe`…
    pub driver: String,
    pub render: PathBuf,
}

/// A hardware encoder that passed the test encoding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HwEncoder {
    /// The FFmpeg encoder (`h264_vaapi`, `hevc_nvenc`…).
    pub codec: String,
    /// The render node, for VA-API.
    #[serde(default)]
    pub device: Option<PathBuf>,
    /// The card's vendor, for the user.
    pub vendor: String,
}

impl HwEncoder {
    pub fn format(&self) -> Option<Format> {
        Format::of(&self.codec)
    }

    pub fn backend(&self) -> VideoBackend {
        VideoBackend::of(&self.codec)
    }

    /// "Intel (VA-API)".
    pub fn label(&self) -> String {
        format!("{} ({})", self.vendor, self.backend().name())
    }
}

/// The cards, FFmpeg's encoders and the hardware encoders that work.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hardware {
    pub gpus: Vec<Gpu>,
    pub encoders: Encoders,
    pub working: Vec<HwEncoder>,
}

/// The kept tests.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Cache {
    key: String,
    hardware: Hardware,
}

/// The cards of this computer.
pub fn gpus() -> Vec<Gpu> {
    gpus_in(Path::new("/sys/class/drm"), Path::new("/dev/dri"))
}

fn gpus_in(sys: &Path, dev: &Path) -> Vec<Gpu> {
    let Ok(rd) = std::fs::read_dir(sys) else { return Vec::new() };
    let mut out: Vec<Gpu> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("renderD") {
                return None;
            }
            let device = e.path().join("device");
            let id = std::fs::read_to_string(device.join("vendor")).unwrap_or_default().trim().to_lowercase();
            let driver = std::fs::read_link(device.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                .unwrap_or_default();
            Some(Gpu { vendor: vendor_name(&id), driver, render: dev.join(&name) })
        })
        .collect();
    out.sort_by(|a, b| a.render.cmp(&b.render));
    out
}

fn vendor_name(id: &str) -> String {
    match id {
        "0x10de" => "NVIDIA".into(),
        "0x1002" => "AMD".into(),
        "0x8086" => "Intel".into(),
        other => other.into(),
    }
}

/// The hardware encoders worth testing on these cards, in the order they are tried:
/// (codec, render node, vendor).
fn candidates(gpus: &[Gpu], listed: &Encoders) -> Vec<(String, Option<PathBuf>, String)> {
    let mut out = Vec::new();
    let has = |c: &str| listed.video.contains(c);
    if let Some(g) = gpus.iter().find(|g| g.driver == "nvidia") {
        for f in Format::ALL {
            let c = format!("{}_nvenc", codec_prefix(f));
            if has(&c) {
                out.push((c, None, g.vendor.clone()));
            }
        }
    }
    for g in gpus.iter().filter(|g| matches!(g.driver.as_str(), "i915" | "xe" | "amdgpu" | "radeon")) {
        for f in Format::ALL {
            let c = format!("{}_vaapi", codec_prefix(f));
            if has(&c) {
                out.push((c, Some(g.render.clone()), g.vendor.clone()));
            }
        }
    }
    if let Some(g) = gpus.iter().find(|g| matches!(g.driver.as_str(), "i915" | "xe")) {
        for f in Format::ALL {
            let c = format!("{}_qsv", codec_prefix(f));
            if has(&c) {
                out.push((c, None, g.vendor.clone()));
            }
        }
    }
    out
}

fn codec_prefix(f: Format) -> &'static str {
    match f {
        Format::H264 => "h264",
        Format::Hevc => "hevc",
        Format::Av1 => "av1",
    }
}

/// Tests the candidates with `works` (a real encoding): VA-API once per format and card;
/// Quick Sync only for a format no other encoder records.
fn test_candidates(cands: Vec<(String, Option<PathBuf>, String)>, works: impl Fn(&HwEncoder) -> bool) -> Vec<HwEncoder> {
    let mut ok: Vec<HwEncoder> = Vec::new();
    for (codec, device, vendor) in cands {
        let e = HwEncoder { codec, device, vendor };
        if e.backend() == VideoBackend::Qsv && ok.iter().any(|o| o.format() == e.format()) {
            continue;
        }
        if works(&e) {
            ok.push(e);
        }
    }
    ok
}

/// What can change the tests' result: FFmpeg and the libraries (a package update
/// replaces files and so changes the folder's time), the VA-API drivers, the kernel,
/// the NVIDIA driver and the cards.
fn key(gpus: &[Gpu]) -> String {
    let mtime = |p: &Path| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    };
    let ffmpeg = std::env::var_os("PATH")
        .and_then(|p| std::env::split_paths(&p).map(|d| d.join("ffmpeg")).find(|f| f.is_file()))
        .unwrap_or_default();
    let lib = PathBuf::from(format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH));
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default().lines().next().unwrap_or_default().trim().to_string();
    let cards: Vec<String> = gpus.iter().map(|g| format!("{}:{}:{}", g.render.display(), g.vendor, g.driver)).collect();
    format!(
        "1|{}|{}|{}|{}|{}|{}",
        mtime(&ffmpeg),
        mtime(&lib),
        mtime(&lib.join("dri")),
        read("/proc/sys/kernel/osrelease"),
        read("/proc/driver/nvidia/version"),
        cards.join(",")
    )
}

fn cache_path() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("glove")
        .join("recorder-encoders.toml")
}

fn read_cache(path: &Path, key: &str) -> Option<Hardware> {
    let c: Cache = toml::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    (c.key == key).then_some(c.hardware)
}

fn write_cache(path: &Path, key: &str, hw: &Hardware) {
    let Ok(text) = toml::to_string(&Cache { key: key.to_string(), hardware: hw.clone() }) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// The kept tests, if nothing changed since (no test encoding, no FFmpeg run).
pub fn hardware_cached() -> Option<Hardware> {
    read_cache(&cache_path(), &key(&gpus()))
}

/// The cards and what they record: the kept tests or, if something changed, new tests
/// (about a third of a second per encoder; run it off the render loop).
pub fn hardware() -> Result<Hardware, String> {
    let gpus = gpus();
    let k = key(&gpus);
    let path = cache_path();
    if let Some(hw) = read_cache(&path, &k) {
        return Ok(hw);
    }
    let encoders = detect_encoders()?;
    let working = test_candidates(candidates(&gpus, &encoders), |e| probe(&hardware_config(e, Quality::Medium, &encoders)));
    let hw = Hardware { gpus, encoders, working };
    write_cache(&path, &k, &hw);
    Ok(hw)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::os::unix::fs::symlink;

    fn fake_sys(cards: &[(&str, &str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("glove-recorder-sys-{}-{}", std::process::id(), cards.len()));
        let _ = std::fs::remove_dir_all(&root);
        for (node, vendor, driver) in cards {
            let dev = root.join(node).join("device");
            std::fs::create_dir_all(&dev).unwrap();
            std::fs::write(dev.join("vendor"), format!("{vendor}\n")).unwrap();
            symlink(format!("../../../bus/pci/drivers/{driver}"), dev.join("driver")).unwrap();
        }
        std::fs::create_dir_all(root.join("card0")).unwrap();
        root
    }

    #[test]
    fn the_cards_come_from_sysfs() {
        let sys = fake_sys(&[("renderD129", "0x10de", "nvidia"), ("renderD128", "0x8086", "i915")]);
        let g = gpus_in(&sys, Path::new("/dev/dri"));
        let _ = std::fs::remove_dir_all(&sys);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0], Gpu { vendor: "Intel".into(), driver: "i915".into(), render: "/dev/dri/renderD128".into() });
        assert_eq!(g[1].vendor, "NVIDIA");
        assert_eq!(g[1].driver, "nvidia");
    }

    fn listed() -> Encoders {
        crate::parse_encoders(
            "V....D h264_nvenc x\nV....D hevc_nvenc x\nV....D av1_nvenc x\nV....D h264_vaapi x\nV....D hevc_vaapi x\nV....D av1_vaapi x\nV..... h264_qsv x\nV..... av1_qsv x\n",
        )
    }

    #[test]
    fn nvenc_only_with_the_nvidia_driver() {
        let nouveau = [Gpu { vendor: "NVIDIA".into(), driver: "nouveau".into(), render: "/dev/dri/renderD128".into() }];
        assert!(candidates(&nouveau, &listed()).is_empty(), "nouveau: no NVENC, and the NVIDIA VA-API does not encode");
        let nvidia = [Gpu { vendor: "NVIDIA".into(), driver: "nvidia".into(), render: "/dev/dri/renderD128".into() }];
        let c: Vec<String> = candidates(&nvidia, &listed()).into_iter().map(|c| c.0).collect();
        assert_eq!(c, ["h264_nvenc", "hevc_nvenc", "av1_nvenc"]);
    }

    #[test]
    fn quick_sync_only_where_vaapi_fails() {
        let intel = [Gpu { vendor: "Intel".into(), driver: "i915".into(), render: "/dev/dri/renderD128".into() }];
        let enc = listed();
        // This computer: VA-API records H.264 and HEVC, not AV1; Quick Sync records AV1.
        let ok = test_candidates(candidates(&intel, &enc), |e| e.codec != "av1_vaapi");
        let c: Vec<&str> = ok.iter().map(|e| e.codec.as_str()).collect();
        assert_eq!(c, ["h264_vaapi", "hevc_vaapi", "av1_qsv"]);
        assert_eq!(ok[0].device.as_deref(), Some(Path::new("/dev/dri/renderD128")));
        assert_eq!(ok[0].label(), "Intel (VA-API)");
    }

    #[test]
    fn the_cache_is_used_only_with_the_same_key() {
        let p = std::env::temp_dir().join(format!("glove-recorder-cache-{}.toml", std::process::id()));
        let hw = Hardware {
            gpus: vec![Gpu { vendor: "Intel".into(), driver: "i915".into(), render: "/dev/dri/renderD128".into() }],
            encoders: listed(),
            working: vec![HwEncoder { codec: "h264_vaapi".into(), device: Some("/dev/dri/renderD128".into()), vendor: "Intel".into() }],
        };
        write_cache(&p, "a", &hw);
        let t = std::time::Instant::now();
        let back = read_cache(&p, "a");
        let took = t.elapsed();
        let other = read_cache(&p, "b");
        let _ = std::fs::remove_file(&p);
        assert_eq!(back, Some(hw));
        assert!(other.is_none(), "another key (FFmpeg or driver changed) tests again");
        assert!(took.as_millis() < 50, "reading the kept tests took {took:?}");
    }
}
