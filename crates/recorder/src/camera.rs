//! The computer's cameras (V4L2), for the camera bubble of the screen recording.

use std::path::PathBuf;

/// A camera: its device and the name the user sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Camera {
    pub device: PathBuf,
    pub name: String,
}

/// `struct v4l2_capability` (linux/videodev2.h): 104 bytes.
#[cfg(target_os = "linux")]
#[repr(C)]
struct Capability {
    driver: [u8; 16],
    card: [u8; 32],
    bus_info: [u8; 32],
    version: u32,
    capabilities: u32,
    device_caps: u32,
    reserved: [u32; 3],
}

#[cfg(target_os = "linux")]
const VIDIOC_QUERYCAP: libc::c_ulong = 0x8068_5600;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const V4L2_CAP_VIDEO_CAPTURE: u32 = 0x1;
#[cfg(target_os = "linux")]
const V4L2_CAP_DEVICE_CAPS: u32 = 0x8000_0000;

/// Whether the capabilities are a camera's: video capture on this node (a camera's
/// second node only gives metadata).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn captures(capabilities: u32, device_caps: u32, has_device_caps: bool) -> bool {
    let caps = if has_device_caps { device_caps } else { capabilities };
    caps & V4L2_CAP_VIDEO_CAPTURE != 0
}

/// The cameras, in the order of their devices. Only asks the driver what each node is:
/// the camera is not turned on.
#[cfg(target_os = "linux")]
pub fn cameras() -> Vec<Camera> {
    use std::os::fd::AsRawFd;
    let Ok(rd) = std::fs::read_dir("/dev") else { return Vec::new() };
    let mut devs: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.strip_prefix("video").is_some_and(|d| d.chars().all(|c| c.is_ascii_digit()) && !d.is_empty())))
        .collect();
    devs.sort_by_key(|p| p.file_name().and_then(|n| n.to_str()).and_then(|n| n[5..].parse::<u32>().ok()).unwrap_or(u32::MAX));
    devs.into_iter()
        .filter_map(|device| {
            let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags_nonblock().open(&device).ok()?;
            let mut cap: Capability = unsafe { std::mem::zeroed() };
            // SAFETY: an open V4L2 node and a struct of the size the ioctl writes.
            if unsafe { libc::ioctl(f.as_raw_fd(), VIDIOC_QUERYCAP as _, &mut cap) } != 0 {
                return None;
            }
            if !captures(cap.capabilities, cap.device_caps, cap.capabilities & V4L2_CAP_DEVICE_CAPS != 0) {
                return None;
            }
            let end = cap.card.iter().position(|b| *b == 0).unwrap_or(cap.card.len());
            let name = clean_name(&String::from_utf8_lossy(&cap.card[..end]));
            Some(Camera { name: if name.is_empty() { device.display().to_string() } else { name }, device })
        })
        .collect()
}

/// UVC drivers give "Model: Model" cut at 31 bytes ("ACER HD User Facing: ACER HD Us"):
/// the part before the colon is the name.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn clean_name(card: &str) -> String {
    let card = card.trim();
    match card.split_once(": ") {
        Some((a, b)) if !a.is_empty() && a.starts_with(b.trim()) => a.trim().to_string(),
        _ => card.to_string(),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn cameras() -> Vec<Camera> {
    Vec::new()
}

#[cfg(target_os = "linux")]
trait NonBlock {
    fn custom_flags_nonblock(&mut self) -> &mut Self;
}

#[cfg(target_os = "linux")]
impl NonBlock for std::fs::OpenOptions {
    fn custom_flags_nonblock(&mut self) -> &mut Self {
        use std::os::unix::fs::OpenOptionsExt;
        self.custom_flags(libc::O_NONBLOCK)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn only_capture_nodes_are_cameras() {
        // A UVC camera's first node captures; the second only gives metadata.
        assert!(captures(0x8420_0001, 0x0420_0001, true));
        assert!(!captures(0x8460_0001, 0x0480_0000, true));
        assert!(captures(0x0000_0001, 0, false));
    }

    #[test]
    fn names_without_the_repeat() {
        assert_eq!(clean_name("ACER HD User Facing: ACER HD Us"), "ACER HD User Facing");
        assert_eq!(clean_name("Integrated Camera: Integrated C"), "Integrated Camera");
        assert_eq!(clean_name("HD Pro Webcam C920"), "HD Pro Webcam C920");
        assert_eq!(clean_name("Cam: Other"), "Cam: Other");
    }

    /// The cameras of this computer are listed without being turned on (only the
    /// driver is asked); on a machine without cameras the list is empty.
    #[test]
    fn listing_does_not_fail() {
        for c in cameras() {
            assert!(c.device.starts_with("/dev"), "{c:?}");
            assert!(!c.name.is_empty());
        }
    }
}
