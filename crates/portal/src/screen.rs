//! The pictures of a monitor, from the compositor: the other end of the socket described in
//! `crates/compositor/src/screencast.rs`.

use std::cell::{Cell, RefCell};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// How long the compositor has to answer.
const ANSWER: Duration = Duration::from_secs(5);
/// The most descriptors that come along (it sends 3).
const MOST: usize = 8;

/// What the person chose to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// A monitor, by the name of its connector.
    Monitor(String),
    /// A new one that only the app sees, with this many pixels.
    Virtual(u32, u32),
}

impl Source {
    /// What the compositor is asked for.
    fn request(&self, cursor: bool) -> String {
        match self {
            Self::Monitor(name) => format!("MONITOR\t{name}\t{}\n", cursor as u8),
            Self::Virtual(w, h) => format!("VIRTUAL\t{w}\t{h}\t{}\n", cursor as u8),
        }
    }
}

/// A monitor as the app has to know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The pixels of its picture: with a scale of 1.25, more than `size`.
    pub pixels: (u32, u32),
    /// Where it is on the desk and its size there (logical: what the mouse goes by).
    pub at: (i32, i32),
    pub size: (i32, i32),
}

/// `READY <width> <height> <x> <y> <logical width> <logical height>`.
fn place(line: &str) -> Option<Place> {
    let n: Vec<i32> = line.strip_prefix("READY\t")?.split('\t').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    let [w, h, x, y, lw, lh] = n[..] else { return None };
    // PipeWire takes sizes up to 16384; the check also keeps the sums below within bounds.
    let ok = [w, h].iter().all(|v| (1..=16384).contains(v)) && lw > 0 && lh > 0;
    ok.then_some(Place { pixels: (w as u32, h as u32), at: (x, y), size: (lw, lh) })
}

pub struct Screen {
    stream: UnixStream,
    pub place: Place,
    pictures: Vec<Shared>,
    /// The last picture, which stays here until a newer one comes: an app that connects late
    /// sees the screen even if nothing moves.
    current: Cell<Option<usize>>,
    buf: RefCell<Vec<u8>>,
}

impl Screen {
    /// Asks the compositor for the pictures of `source` and waits for the answer.
    pub fn open(source: &Source, cursor: bool) -> std::io::Result<Self> {
        let var = |k: &str| std::env::var_os(k).ok_or_else(|| std::io::Error::other(format!("sem {k}")));
        let display = var("WAYLAND_DISPLAY")?;
        let path = PathBuf::from(var("XDG_RUNTIME_DIR")?).join(format!("glove-screencast-{}", display.to_string_lossy()));
        Self::ask(UnixStream::connect(path)?, source, cursor)
    }

    fn ask(mut stream: UnixStream, source: &Source, cursor: bool) -> std::io::Result<Self> {
        let bad = |what: &str| std::io::Error::new(ErrorKind::InvalidData, what.to_string());
        stream.set_read_timeout(Some(ANSWER))?;
        stream.write_all(source.request(cursor).as_bytes())?;
        let (text, fds) = receive(&stream)?;
        let end = text.iter().position(|b| *b == b'\n').ok_or_else(|| bad("resposta incompleta"))?;
        let place = std::str::from_utf8(&text[..end]).ok().and_then(place).ok_or_else(|| bad("resposta desconhecida"))?;
        let len = place.pixels.0 as usize * place.pixels.1 as usize * 4;
        let pictures = fds.into_iter().map(|fd| Shared::map(fd, len)).collect::<std::io::Result<Vec<_>>>()?;
        if pictures.is_empty() {
            return Err(bad("sem a memória dos quadros"));
        }
        stream.set_nonblocking(true)?;
        // The first picture may have come with the answer.
        let screen = Self { stream, place, pictures, current: Cell::new(None), buf: RefCell::new(text[end + 1..].to_vec()) };
        screen.lines()?;
        Ok(screen)
    }

    /// Reads what the compositor sent. `Ok(true)` = there is a new picture; an error = it
    /// closed the sharing.
    pub fn read(&self) -> std::io::Result<bool> {
        let mut bytes = [0u8; 512];
        loop {
            match (&self.stream).read(&mut bytes) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.buf.borrow_mut().extend_from_slice(&bytes[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        self.lines()
    }

    fn lines(&self) -> std::io::Result<bool> {
        let mut buf = self.buf.borrow_mut();
        let mut new = false;
        while let Some(end) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=end).collect();
            let n = std::str::from_utf8(&line[..end]).ok().and_then(|l| l.strip_prefix("FRAME\t")).and_then(|n| n.parse().ok()).filter(|n: &usize| *n < self.pictures.len());
            let Some(n) = n else { return Err(ErrorKind::InvalidData.into()) };
            if let Some(old) = self.current.replace(Some(n)).filter(|old| *old != n) {
                (&self.stream).write_all(format!("FREE\t{old}\n").as_bytes())?;
            }
            new = true;
        }
        Ok(new)
    }

    /// The last picture (BGRx, one row after the other); `None` before the first.
    pub fn picture(&self) -> Option<&[u8]> {
        self.current.get().map(|n| self.pictures[n].bytes())
    }

    /// The socket, for the event loop.
    pub fn fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }
}

/// The memory of a picture, only to read.
struct Shared {
    at: *mut libc::c_void,
    len: usize,
}

impl Shared {
    fn map(fd: OwnedFd, len: usize) -> std::io::Result<Self> {
        let file = std::fs::File::from(fd);
        if file.metadata()?.len() < len as u64 {
            return Err(std::io::Error::new(ErrorKind::InvalidData, "memória menor que o quadro"));
        }
        // Safety: the size was checked, and the compositor sealed it; checked below.
        let at = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_SHARED, file.as_raw_fd(), 0) };
        if at == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { at, len })
    }

    fn bytes(&self) -> &[u8] {
        // Safety: mapped by `map` with this size; the compositor does not write to a picture
        // that is here (between its FRAME and our FREE).
        unsafe { std::slice::from_raw_parts(self.at.cast(), self.len) }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // Safety: mapped by `map`, once.
        unsafe { libc::munmap(self.at, self.len) };
    }
}

/// One read, with the descriptors that came along.
fn receive(from: &UnixStream) -> std::io::Result<(Vec<u8>, Vec<OwnedFd>)> {
    let mut text = vec![0u8; 512];
    // In u64: the header of the message has to be aligned.
    let mut control = [0u64; 16];
    let mut fds = Vec::new();
    // Safety: the message points to `text` and `control`, with their sizes; the kernel says
    // how much it filled, and each descriptor that arrives is new and only ours.
    unsafe {
        assert!(libc::CMSG_SPACE((MOST * size_of::<RawFd>()) as u32) as usize <= size_of_val(&control));
        let mut iov = libc::iovec { iov_base: text.as_mut_ptr().cast(), iov_len: text.len() };
        let mut msg: libc::msghdr = std::mem::zeroed();
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr().cast();
        msg.msg_controllen = size_of_val(&control) as _;
        let n = loop {
            let n = libc::recvmsg(from.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC);
            if n >= 0 {
                break n as usize;
            }
            let e = std::io::Error::last_os_error();
            if e.kind() != ErrorKind::Interrupted {
                return Err(e);
            }
        };
        text.truncate(n);
        let mut head = libc::CMSG_FIRSTHDR(&msg);
        while !head.is_null() {
            if (*head).cmsg_level == libc::SOL_SOCKET && (*head).cmsg_type == libc::SCM_RIGHTS {
                let count = ((*head).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / size_of::<RawFd>();
                for i in 0..count {
                    fds.push(OwnedFd::from_raw_fd(libc::CMSG_DATA(head).cast::<RawFd>().add(i).read_unaligned()));
                }
            }
            head = libc::CMSG_NXTHDR(&msg, head);
        }
    }
    if text.is_empty() {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    Ok((text, fds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_on_the_desk_is_not_the_one_in_pixels() {
        // 1920x1080 with a scale of 1.25, to the right of another monitor.
        assert_eq!(place("READY\t1920\t1080\t1280\t0\t1536\t864"), Some(Place { pixels: (1920, 1080), at: (1280, 0), size: (1536, 864) }));
        assert_eq!(place("READY\t1920\t1080\t0\t0\t1536"), None);
        assert_eq!(place("READY\t0\t1080\t0\t0\t1536\t864"), None);
        assert_eq!(place("READY\t99999\t99999\t0\t0\t1\t1"), None);
        assert_eq!(place("NO"), None);
    }

    #[test]
    fn what_is_asked_of_the_compositor() {
        assert_eq!(Source::Monitor("eDP-1".into()).request(true), "MONITOR\teDP-1\t1\n");
        assert_eq!(Source::Virtual(1920, 1080).request(false), "VIRTUAL\t1920\t1080\t0\n");
    }

    #[test]
    fn a_picture_stays_until_the_next_one() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let place = Place { pixels: (1, 1), at: (0, 0), size: (1, 1) };
        let memory = |v: u8| {
            let mut f = unsafe { std::fs::File::from_raw_fd(libc::memfd_create(c"t".as_ptr(), libc::MFD_CLOEXEC)) };
            f.write_all(&[v; 4]).unwrap();
            Shared::map(f.into(), 4).unwrap()
        };
        let s = Screen { stream: ours, place, pictures: vec![memory(1), memory(2)], current: Cell::new(None), buf: RefCell::default() };
        assert!(!s.read().unwrap());
        assert_eq!(s.picture(), None);
        (&theirs).write_all(b"FRAME\t0\n").unwrap();
        assert!(s.read().unwrap());
        assert_eq!(s.picture(), Some(&[1u8; 4][..]));
        assert!(!s.read().unwrap());
        assert_eq!(s.picture(), Some(&[1u8; 4][..]));
        (&theirs).write_all(b"FRAME\t1\n").unwrap();
        assert!(s.read().unwrap());
        assert_eq!(s.picture(), Some(&[2u8; 4][..]));
        // Only the first came back to the compositor.
        let mut back = [0u8; 64];
        let n = (&theirs).read(&mut back).unwrap();
        assert_eq!(&back[..n], b"FREE\t0\n");
        // One that does not exist, and the end.
        (&theirs).write_all(b"FRAME\t7\n").unwrap();
        assert!(s.read().is_err());
        drop(theirs);
        assert!(s.read().is_err());
    }
}
