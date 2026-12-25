//! The way to the keyboard: messages of 32 bytes, one question and one answer at a time.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::{Error, Result};

pub const MSG: usize = 32;
pub type Msg = [u8; MSG];

pub trait Transport {
    /// Sends a message and waits for the answer.
    fn exchange(&mut self, msg: &Msg, timeout: Duration) -> Result<Msg>;
}

/// A device of the system.
pub struct HidRaw {
    file: File,
}

fn io_error(e: std::io::Error) -> Error {
    match e.raw_os_error() {
        Some(libc::EACCES | libc::EPERM) => Error::NoAccess,
        Some(libc::ENODEV | libc::ENXIO | libc::EIO | libc::ENOENT | libc::EPIPE | libc::ESHUTDOWN) => Error::Gone,
        _ => Error::Io(e.to_string()),
    }
}

impl HidRaw {
    pub fn open(path: &Path) -> Result<Self> {
        let file = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(path).map_err(io_error)?;
        Ok(Self { file })
    }

    /// One report, or `None` when there is none waiting.
    fn read_now(&mut self) -> Result<Option<Msg>> {
        let mut buf = [0u8; 64];
        match self.file.read(&mut buf) {
            Ok(0) => Err(Error::Gone),
            Ok(n) => {
                let mut m = [0u8; MSG];
                let n = n.min(MSG);
                m[..n].copy_from_slice(&buf[..n]);
                Ok(Some(m))
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => Ok(None),
            Err(e) => Err(io_error(e)),
        }
    }
}

impl Transport for HidRaw {
    fn exchange(&mut self, msg: &Msg, timeout: Duration) -> Result<Msg> {
        // A late answer to an earlier question, or to another program: not for this one.
        for _ in 0..64 {
            if self.read_now()?.is_none() {
                break;
            }
        }
        // The report has no number: hidraw wants a zero before it.
        let mut out = [0u8; MSG + 1];
        out[1..].copy_from_slice(msg);
        self.file.write_all(&out).map_err(io_error)?;
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let mut p = libc::pollfd { fd: self.file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let n = unsafe { libc::poll(&mut p, 1, left.as_millis() as i32) };
            if n > 0 {
                if let Some(m) = self.read_now()? {
                    return Ok(m);
                }
            }
            if left.is_zero() {
                return Err(Error::Timeout);
            }
        }
    }
}

/// A configuration interface that is connected.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device {
    pub path: PathBuf,
    /// Where it is in the system: another one after being taken out and put back.
    pub id: String,
    /// The name the keyboard gives itself.
    pub name: String,
}

/// The configuration interfaces connected now.
pub fn find() -> Vec<Device> {
    find_in(Path::new("/sys/class/hidraw"))
}

fn find_in(class: &Path) -> Vec<Device> {
    let mut v: Vec<Device> = std::fs::read_dir(class)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let dev = e.path().join("device");
            crate::descriptor::is_config(&std::fs::read(dev.join("report_descriptor")).ok()?).then_some(())?;
            let uevent = std::fs::read_to_string(dev.join("uevent")).unwrap_or_default();
            let name = uevent.lines().find_map(|l| l.strip_prefix("HID_NAME=")).unwrap_or("").trim().to_string();
            // The link target has the number the kernel gives each connection.
            let id = std::fs::canonicalize(&dev).ok()?.to_string_lossy().into_owned();
            Some(Device { path: Path::new("/dev").join(e.file_name()), id, name })
        })
        .collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}
