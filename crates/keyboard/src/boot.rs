//! The disk an RP2040 shows when it starts in the writing mode. It comes from the ROM of the
//! chip, so it is there whatever firmware was written before. Nothing is ever written to a
//! disk that is not one: the USB numbers, the place it is mounted at and the note in it all
//! have to agree.

use std::ffi::CString;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The USB numbers of the ROM.
const USB: (&str, &str) = ("2e8a", "0003");
const NOTE: &str = "INFO_UF2.TXT";
const BOARD: &str = "RPI-RP2";
const STEP: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Disk {
    /// Where it is in the system: another one each time it is connected.
    pub id: String,
    /// The name of the device in /dev.
    pub dev: String,
    pub number: (u32, u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// Could not be opened: nothing was written.
    Mount(String),
    /// It is not what it seemed: nothing was written.
    NotTheChip,
    /// Stopped in the middle.
    Cut(String),
}

/// The writing disks connected now.
pub fn find() -> Vec<Disk> {
    find_in(Path::new("/sys/block"))
}

fn text(p: PathBuf) -> Option<String> {
    Some(std::fs::read_to_string(p).ok()?.trim().to_string())
}

fn find_in(blocks: &Path) -> Vec<Disk> {
    let mut v: Vec<Disk> = std::fs::read_dir(blocks)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let at = std::fs::canonicalize(e.path()).ok()?;
            // The nearest USB device above it is the one it belongs to.
            let usb = at.ancestors().find(|a| a.join("idVendor").exists())?;
            if (text(usb.join("idVendor"))?.as_str(), text(usb.join("idProduct"))?.as_str()) != USB {
                return None;
            }
            // The files are in the only partition; without one, in the disk itself.
            let parts: Vec<PathBuf> = std::fs::read_dir(&at).ok()?.flatten().map(|p| p.path()).filter(|p| p.join("partition").exists()).collect();
            let place = match parts.as_slice() {
                [] => at.clone(),
                [one] => one.clone(),
                _ => return None,
            };
            let number = text(place.join("dev"))?;
            let (a, b) = number.split_once(':')?;
            Some(Disk { id: at.to_string_lossy().into_owned(), dev: place.file_name()?.to_str()?.to_string(), number: (a.parse().ok()?, b.parse().ok()?) })
        })
        .collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// Where a device is mounted, by its numbers.
fn mounted(table: &str, number: (u32, u32)) -> Option<PathBuf> {
    let number = format!("{}:{}", number.0, number.1);
    table.lines().find_map(|l| {
        let mut f = l.split(' ');
        let (n, root, at) = (f.nth(2)?, f.next()?, f.next()?);
        let kind = l.split_once(" - ")?.1.split(' ').next()?;
        (n == number && root == "/" && kind == "vfat").then(|| PathBuf::from(unescape(at)))
    })
}

/// Spaces and the like come as `\040`.
fn unescape(s: &str) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let code = (b[i] == b'\\').then(|| s.get(i + 1..i + 4).and_then(|o| u8::from_str_radix(o, 8).ok())).flatten();
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 4 } else { 1 };
    }
    std::ffi::OsString::from_vec(out)
}

fn mount(d: &Disk) -> Result<PathBuf, Failed> {
    let now = || mounted(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default(), d.number);
    let mut why = String::new();
    // The desktop may be opening it too, and it takes a moment to be ready.
    for _ in 0..12 {
        if let Some(p) = now() {
            return Ok(p);
        }
        match std::process::Command::new("udisksctl").args(["mount", "--no-user-interaction", "-b", &format!("/dev/{}", d.dev)]).env("LC_ALL", "C").output() {
            Ok(o) if o.status.success() => continue,
            Ok(o) => why = String::from_utf8_lossy(&o.stderr).trim().to_string(),
            Err(e) => why = format!("udisksctl: {e}"),
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    now().ok_or(Failed::Mount(why))
}

/// Writes a firmware to the disk; `progress` gets the bytes already in the chip.
pub fn write(d: &Disk, image: &[u8], progress: &mut dyn FnMut(usize)) -> Result<(), Failed> {
    let at = mount(d)?;
    // It may have been taken out while it was being opened.
    if !find().contains(d) {
        return Err(Failed::NotTheChip);
    }
    write_in(&at, libc::makedev(d.number.0 as _, d.number.1 as _), image, progress)
}

fn open_at(dir: Option<&File>, name: &Path, flags: i32) -> std::io::Result<File> {
    use std::os::unix::ffi::OsStrExt;
    let name = CString::new(name.as_os_str().as_bytes())?;
    let fd = unsafe { libc::openat(dir.map_or(libc::AT_FDCWD, |d| d.as_raw_fd()), name.as_ptr(), flags | libc::O_NOFOLLOW | libc::O_CLOEXEC, 0o644) };
    if fd < 0 { Err(std::io::Error::last_os_error()) } else { Ok(unsafe { File::from_raw_fd(fd) }) }
}

/// The folder is held open: nothing mounted over it later changes where this goes.
fn write_in(at: &Path, number: libc::dev_t, image: &[u8], progress: &mut dyn FnMut(usize)) -> Result<(), Failed> {
    use std::os::unix::fs::MetadataExt;
    let on = |f: &File| f.metadata().is_ok_and(|m| m.dev() == number as u64);
    let dir = open_at(None, at, libc::O_RDONLY | libc::O_DIRECTORY).map_err(|e| Failed::Mount(e.to_string()))?;
    if !on(&dir) {
        return Err(Failed::NotTheChip);
    }
    let mut note = String::new();
    let note_ok = open_at(Some(&dir), Path::new(NOTE), libc::O_RDONLY).and_then(|f| f.take(4096).read_to_string(&mut note)).is_ok();
    if !note_ok || !note.lines().any(|l| l.trim().strip_prefix("Board-ID:").is_some_and(|b| b.trim() == BOARD)) {
        return Err(Failed::NotTheChip);
    }
    let mut out = open_at(Some(&dir), Path::new("GLOVE.UF2"), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC).map_err(|e| Failed::Mount(e.to_string()))?;
    if !on(&out) {
        return Err(Failed::NotTheChip);
    }
    let mut done = 0;
    for part in image.chunks(STEP) {
        let r = out.write_all(part).and_then(|()| out.sync_data());
        done += part.len();
        match r {
            Ok(()) => progress(done),
            // With the last blocks the chip restarts at once, and the disk goes away before
            // the system hears that they arrived. Whether it worked, the keyboard tells.
            Err(_) if done == image.len() => {}
            Err(e) => return Err(Failed::Cut(e.to_string())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("glove-boot-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn put(&self, at: &str, text: &str) {
            let p = self.0.join(at);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A chip, a pen drive of the same maker, a common one and an internal disk.
    #[test]
    fn only_the_disk_of_the_chip() {
        let t = Temp::new("sys");
        let add = |name: &str, usb: Option<(&str, &str)>, part: bool, n: u32| {
            let dev = format!("devices/pci/{name}-port");
            if let Some((v, p)) = usb {
                t.put(&format!("{dev}/idVendor"), &format!("{v}\n"));
                t.put(&format!("{dev}/idProduct"), &format!("{p}\n"));
            }
            let block = format!("{dev}/host/block/{name}");
            t.put(&format!("{block}/dev"), &format!("8:{n}\n"));
            if part {
                t.put(&format!("{block}/{name}1/partition"), "1\n");
                t.put(&format!("{block}/{name}1/dev"), &format!("8:{}\n", n + 1));
            }
            std::fs::create_dir_all(t.0.join("block")).unwrap();
            std::os::unix::fs::symlink(t.0.join(&block), t.0.join("block").join(name)).unwrap();
        };
        add("sda", None, true, 0);
        add("sdb", Some(("0951", "1666")), true, 16);
        add("sdc", Some(("2e8a", "000a")), true, 32);
        let all = || find_in(&t.0.join("block"));
        assert!(all().is_empty());
        add("sdd", Some(USB), true, 48);
        add("sde", Some(USB), false, 64);
        assert_eq!(all().iter().map(|d| (d.dev.as_str(), d.number)).collect::<Vec<_>>(), [("sdd1", (8, 49)), ("sde", (8, 64))]);
    }

    #[test]
    fn where_it_is_mounted() {
        let table = "36 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw\n\
                     90 36 8:49 / /media/a\\040b/RPI-RP2 rw,nosuid shared:5 - vfat /dev/sdd1 rw\n\
                     91 36 8:17 / /media/x rw - ext4 /dev/sdb1 rw\n92 36 8:33 /sub /media/y rw - vfat /dev/sdc1 rw";
        assert_eq!(mounted(table, (8, 49)), Some("/media/a b/RPI-RP2".into()));
        for n in [(8, 17), (8, 33), (8, 4), (259, 2)] {
            assert_eq!(mounted(table, n), None);
        }
    }

    #[test]
    fn writes_only_where_the_note_is() {
        let t = Temp::new("disk");
        let dev = std::fs::metadata(&t.0).unwrap().dev() as libc::dev_t;
        let image = vec![7u8; STEP * 2 + 100];
        let mut seen = Vec::new();
        let mut go = |dev| write_in(&t.0, dev, &image, &mut |n| seen.push(n));
        let clean = || !t.0.join("GLOVE.UF2").exists();
        // A common pen drive, another board, another device.
        assert_eq!(go(dev), Err(Failed::NotTheChip));
        t.put(NOTE, "UF2 Bootloader v3.0\r\nModel: X\r\nBoard-ID: RP2350\r\n");
        assert_eq!(go(dev), Err(Failed::NotTheChip));
        t.put(NOTE, "UF2 Bootloader v3.0\r\nModel: Raspberry Pi RP2\r\nBoard-ID: RPI-RP2\r\n");
        assert_eq!(go(dev + 1), Err(Failed::NotTheChip));
        assert!(clean());
        // A link in the place of the file is not followed.
        let other = Temp::new("other");
        other.put("safe", "as it was");
        std::os::unix::fs::symlink(other.0.join("safe"), t.0.join("GLOVE.UF2")).unwrap();
        assert!(matches!(go(dev), Err(Failed::Mount(_))));
        assert_eq!(std::fs::read_to_string(other.0.join("safe")).unwrap(), "as it was");
        std::fs::remove_file(t.0.join("GLOVE.UF2")).unwrap();
        assert_eq!(go(dev), Ok(()));
        assert_eq!(std::fs::read(t.0.join("GLOVE.UF2")).unwrap(), image);
        assert_eq!(seen, [STEP, STEP * 2, STEP * 2 + 100]);
    }
}
