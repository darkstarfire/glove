//! Watching folders for changes (inotify): the tree shows files made by others, and an open
//! file changed by another program comes back. The window watches the descriptor, so
//! nothing is read while nothing changes.

use std::collections::HashMap;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};

pub struct Watch {
    fd: OwnedFd,
    dirs: HashMap<i32, PathBuf>,
}

/// What changed: a folder (its list) and the files written in it.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

impl Watch {
    pub fn new() -> std::io::Result<Self> {
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { fd: unsafe { OwnedFd::from_raw_fd(fd) }, dirs: HashMap::new() })
    }

    pub fn fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }

    /// Watches exactly these folders (adds the new ones, drops the others).
    pub fn set_dirs(&mut self, dirs: &[PathBuf]) {
        let keep: Vec<i32> = self.dirs.iter().filter(|(_, p)| dirs.contains(p)).map(|(w, _)| *w).collect();
        let gone: Vec<i32> = self.dirs.keys().filter(|w| !keep.contains(w)).copied().collect();
        for w in gone {
            unsafe { libc::inotify_rm_watch(self.fd.as_raw_fd(), w) };
            self.dirs.remove(&w);
        }
        for d in dirs {
            if self.dirs.values().any(|p| p == d) {
                continue;
            }
            self.add(d);
        }
    }

    fn add(&mut self, dir: &Path) {
        use std::os::unix::ffi::OsStrExt;
        let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return };
        let mask = libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_DELETE_SELF;
        let w = unsafe { libc::inotify_add_watch(self.fd.as_raw_fd(), c.as_ptr(), mask) };
        if w >= 0 {
            self.dirs.insert(w, dir.to_path_buf());
        }
    }

    /// Reads what happened since the last call.
    pub fn read(&mut self) -> Changes {
        let mut out = Changes::default();
        let mut buf = [0u8; 8192];
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr() as *mut _, buf.len()) };
            if n <= 0 {
                break;
            }
            let mut i = 0usize;
            while i + std::mem::size_of::<libc::inotify_event>() <= n as usize {
                let ev = unsafe { &*(buf.as_ptr().add(i) as *const libc::inotify_event) };
                let name_len = ev.len as usize;
                let start = i + std::mem::size_of::<libc::inotify_event>();
                let name_bytes = &buf[start..start + name_len];
                let name = std::ffi::OsStr::new(std::str::from_utf8(name_bytes.split(|b| *b == 0).next().unwrap_or(&[])).unwrap_or(""));
                if let Some(dir) = self.dirs.get(&ev.wd) {
                    let path = dir.join(name);
                    if ev.mask & libc::IN_CLOSE_WRITE != 0 {
                        if !out.files.contains(&path) {
                            out.files.push(path.clone());
                        }
                    }
                    if ev.mask & (libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO) != 0 {
                        if !out.dirs.contains(dir) {
                            out.dirs.push(dir.clone());
                        }
                        // A file replaced by a rename (editors that save that way) counts as written.
                        if ev.mask & libc::IN_MOVED_TO != 0 && !out.files.contains(&path) {
                            out.files.push(path);
                        }
                    }
                }
                i = start + name_len;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_new_and_written_files() {
        let dir = std::env::temp_dir().join(format!("glove-code-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut w = Watch::new().unwrap();
        w.set_dirs(&[dir.clone()]);
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        let c = w.read();
        assert_eq!(c.dirs, vec![dir.clone()]);
        assert_eq!(c.files, vec![dir.join("a.txt")]);
        assert_eq!(w.read(), Changes::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
