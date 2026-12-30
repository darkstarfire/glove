//! The screen for the ScreenCast portal: `glove-portal` connects to a local socket, says
//! which monitor, and gets its pictures in BGRx, in shared memory. The recorder (gravar.rs)
//! is another path and does not go through here.
//!
//! One connection for each shared screen; its end is the end of the sharing, from either
//! side. One line for each message, fields separated by TAB:
//!
//! ```text
//! portal → glove:  MONITOR <connector> <mouse: 0|1>
//!              or  VIRTUAL <width> <height> <mouse: 0|1>    a new monitor (virtual_head.rs)
//! glove → portal:  READY <width> <height> <x> <y> <logical width> <logical height>
//!                    (with the file descriptors of the `SLOTS` pictures, `width × height × 4`)
//! glove → portal:  FRAME <n>    picture `n` is ready, and belongs to the portal
//! portal → glove:  FREE <n>     the portal is done with it
//! ```
//!
//! The video program of Nearby Devices (`glove-nearby-screen`) uses the same socket to send the
//! desk to the computer that is using this one, and only then (`Glove::nearby_shows`):
//!
//! ```text
//! screen → glove:  DESK <width> <height> <scale>    the desk goes to a monitor like that
//! ```
//!
//! And, on that other computer, to show it while the arrow is away (far_view.rs). Here the
//! pictures go the other way: the program says `FRAME`, and Glove says `FREE`.
//!
//! ```text
//! screen → glove:  VIEW <width> <height>
//! ```
//!
//! Its pictures are in NV12 (`width × height × 3 / 2`), as the video card wants them.
//!
//! A picture is only made when something changed on the monitor, at most `FPS` times a
//! second. With every picture still at the portal, the change waits for one to come back.

use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::gles::{GlesMapping, GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Bind, ExportMem, Offscreen};
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{generic::Generic, Interest, LoopHandle, Mode, PostAction};
use smithay::utils::{Logical, Rectangle, Transform};

use crate::{render, state::Glove, virtual_head, Backend, CalloopData};

const SLOTS: usize = 3;
const FPS: u32 = 30;
/// Of the desk used from another computer.
const DESK_FPS: u32 = 60;
/// How long the card gets to bring a picture before it is read (reading earlier would only
/// make the compositor wait).
const READ_AFTER: Duration = Duration::from_millis(5);
const DESK_READ_AFTER: Duration = Duration::from_millis(2);

pub fn socket_path(wayland_socket: &std::ffi::OsStr) -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(dir).join(format!("glove-screencast-{}", wayland_socket.to_string_lossy())))
}

/// Which monitor and how, resolved now.
#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    /// The main screen (or a mirror of it), which has a drawing of its own.
    main: bool,
    area: Rectangle<i32, Logical>,
    scale: f64,
    /// The real resolution. Not `area` times `scale`: 1280 with a scale of 1.5 is 854 on the
    /// desk, which would give 1281.
    pixels: (i32, i32),
}

impl View {
    fn of(state: &Glove, name: &str) -> Option<(Self, Output)> {
        let output = state.space.outputs().find(|o| o.name() == name)?;
        let area = state.space.output_geometry(output)?;
        let primary = state.primary()?;
        let main_area = state.space.output_geometry(primary)?;
        if output == primary || area.loc == main_area.loc {
            return Some((Self { main: true, area: main_area, scale: state.scale(), pixels: pixels(primary)? }, primary.clone()));
        }
        Some((Self { main: false, area, scale: output.current_scale().fractional_scale(), pixels: pixels(output)? }, output.clone()))
    }
}

impl View {
    /// The virtual monitor goes where the real ones leave room: what is shown is the same.
    fn follows(&self, now: &View, name: &str) -> bool {
        self == now || (name == virtual_head::NAME && *self == View { area: Rectangle::new(self.area.loc, now.area.size), ..*now })
    }
}

/// The resolution of a monitor as it is seen (one on its side has it turned).
fn pixels(o: &Output) -> Option<(i32, i32)> {
    let size = o.current_transform().transform_size(o.current_mode()?.size);
    (size.w > 0 && size.h > 0).then_some((size.w, size.h))
}

struct Slot {
    memory: Memory,
    /// At the portal, or waiting for the card.
    busy: bool,
}

/// What is being shown.
struct Picture {
    name: String,
    view: View,
    cursor: bool,
    slots: Vec<Slot>,
    tex: Option<GlesTexture>,
    damage: Option<OutputDamageTracker>,
    /// For the video: drawn and turned into NV12 by the card, as in a recording.
    video: Option<render::RecordingCanvas>,
    /// The slot of the one in `video` that is on its way.
    coming: Option<usize>,
    /// On its way from the card to a slot. `true` = in RGBA (the card does not give BGRA).
    pending: Option<(GlesMapping, usize, bool)>,
    /// The monitor was drawn since the last picture.
    changed: bool,
    last: Option<Instant>,
    /// The timer of the next step is set.
    armed: bool,
}

pub struct Cast {
    key: u64,
    stream: UnixStream,
    buf: Vec<u8>,
    /// It is `glove-nearby-screen`, and not the portal.
    video: bool,
    picture: Option<Picture>,
}

impl Cast {
    pub fn key(&self) -> u64 {
        self.key
    }
}

impl Drop for Cast {
    fn drop(&mut self) {
        // The reader in the event loop sees the end too, and goes away.
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

/// Whether who connected is the `glove-portal` next to this Glove. It asks the person before
/// it shares; another program must go through it.
fn is_portal(stream: &UnixStream) -> bool {
    is_program(stream, "glove-portal")
}

/// Whether who connected is the program of this name next to this Glove.
pub fn is_program(stream: &UnixStream, name: &str) -> bool {
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let ok = unsafe { libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) } == 0;
    if !ok || cred.uid != unsafe { libc::getuid() } {
        return false;
    }
    let Ok(exe) = std::fs::read_link(format!("/proc/{}/exe", cred.pid)) else { return false };
    // Built from their own folders, in the tests.
    #[cfg(debug_assertions)]
    if std::env::var_os("GLOVE_DEBUG_CTL").is_some() && exe.file_name().is_some_and(|f| f == name) {
        return true;
    }
    std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(name))).is_some_and(|p| same_program(&exe, &p))
}

/// The same path; an update replaces the file under a program that is running.
fn same_program(exe: &Path, expected: &Path) -> bool {
    let exe = exe.to_string_lossy();
    Path::new(exe.strip_suffix(" (deleted)").unwrap_or(&exe)) == expected
}

/// Opens the socket. Nothing runs until the portal connects.
pub fn listen(handle: &LoopHandle<'static, CalloopData>, path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let h = handle.clone();
    let mut next = 0;
    handle
        .insert_source(Generic::new(listener, Interest::READ, Mode::Level), move |_, l, data| {
            while let Ok((stream, _)) = l.accept() {
                let video = is_program(&stream, "glove-nearby-screen");
                if !video && !is_portal(&stream) {
                    tracing::warn!("compartilhar a tela: conexão que não é do glove-portal recusada");
                    continue;
                }
                let Ok(reader) = stream.try_clone() else { continue };
                if stream.set_nonblocking(true).is_err() {
                    continue;
                }
                next += 1;
                let key = next;
                let source = h.insert_source(Generic::new(reader, Interest::READ, Mode::Level), move |_, s, data| {
                    // Safety: only read from, never replaced or closed.
                    Ok(if incoming(data, key, unsafe { s.get_mut() }) { PostAction::Continue } else { PostAction::Remove })
                });
                if source.is_ok() {
                    data.state.casts.push(Cast { key, stream, buf: Vec::new(), video, picture: None });
                }
            }
            Ok(PostAction::Continue)
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

/// What the portal wrote. `false` = the sharing ended.
fn incoming(data: &mut CalloopData, key: u64, from: &mut UnixStream) -> bool {
    let CalloopData { state, backend, .. } = data;
    let mut open = true;
    let mut bytes = [0u8; 512];
    let mut lines = Vec::new();
    {
        let Some(cast) = state.casts.iter_mut().find(|c| c.key == key) else { return false };
        loop {
            match from.read(&mut bytes) {
                Ok(0) => open = false,
                Ok(n) => {
                    cast.buf.extend_from_slice(&bytes[..n]);
                    // No message is this long.
                    if cast.buf.len() <= 4096 {
                        continue;
                    }
                    open = false;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => open &= e.kind() == std::io::ErrorKind::WouldBlock,
            }
            break;
        }
        while let Some(end) = cast.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = cast.buf.drain(..=end).collect();
            lines.push(String::from_utf8_lossy(&line[..end]).into_owned());
        }
    }
    for line in lines {
        // Only here is there a renderer, and the desk changes its size in there.
        if open && line.starts_with("DESK\t") && state.nearby_shows() && !matches!(backend, Backend::Drm(d) if !d.active) {
            state.far_leave_snaps = crate::far_leave::pictures(state, render::backend_renderer(backend));
        }
        open = open && message(state, key, &line);
        state.far_leave_snaps.clear();
    }
    if !open {
        end(state, key, "o portal encerrou");
    }
    open
}

fn message(state: &mut Glove, key: u64, line: &str) -> bool {
    let fields: Vec<&str> = line.split('\t').collect();
    let video = state.casts.iter().any(|c| c.key == key && c.video);
    match fields[..] {
        ["DESK", w, h, scale] if video => {
            let (Ok(w), Ok(h), Ok(scale)) = (w.parse::<i32>(), h.parse::<i32>(), scale.parse::<f64>()) else { return false };
            if !state.nearby_shows() || w % 4 != 0 || h % 2 != 0 || !state.far_desk_begin(Some(key), w, h, scale) {
                tracing::warn!("a mesa não vai para o outro computador ({w}x{h}, escala {scale})");
                return false;
            }
            start(state, key, virtual_head::NAME, true)
        }
        ["VIEW", w, h] if video => {
            let (Ok(w), Ok(h)) = (w.parse::<i32>(), h.parse::<i32>()) else { return false };
            view(state, key, (w, h))
        }
        ["FRAME", n] if video => {
            let Some(v) = state.far_view.as_ref().filter(|v| v.owner() == key) else { return false };
            state.dirty = true;
            n.parse().is_ok_and(|n| v.came(n))
        }
        ["MONITOR" | "VIRTUAL", ..] if video => false,
        ["MONITOR", name, cursor] => start(state, key, name, cursor == "1"),
        // Without a connection that shows it, it goes away by itself (`virtual_head::settle`).
        ["VIRTUAL", w, h, cursor] => {
            let (Ok(w), Ok(h)) = (w.parse(), h.parse()) else { return false };
            if !virtual_head::add(state, key, w, h) {
                tracing::warn!("compartilhar a tela: sem a tela virtual de {w}x{h}");
                return false;
            }
            start(state, key, virtual_head::NAME, cursor == "1")
        }
        ["FREE", n] => {
            let Some(p) = state.casts.iter_mut().find(|c| c.key == key).and_then(|c| c.picture.as_mut()) else { return false };
            let Some(slot) = n.parse().ok().and_then(|n: usize| p.slots.get_mut(n)) else { return false };
            slot.busy = false;
            if p.changed {
                arm(&state.loop_handle, key, p, Duration::ZERO);
            }
            true
        }
        _ => false,
    }
}

/// The desk of the other computer comes to the monitor from where the arrow went.
fn view(state: &mut Glove, key: u64, (w, h): (i32, i32)) -> bool {
    // With all the pixels of the monitor, or fewer (the person preferred more pictures a second).
    let fits = |(mw, mh): (i32, i32)| (64..=mw).contains(&w) && (64..=mh).contains(&h) && w % 4 == 0 && h % 2 == 0 && i64::from(w) * i64::from(mh) == i64::from(h) * i64::from(mw);
    let (Some((area, ..)), Some(side)) = (state.nearby_seen_on().filter(|s| fits(s.1)), state.nearby.away_side()) else { return false };
    let Some(cast) = state.casts.iter().find(|c| c.key == key && c.picture.is_none()) else { return false };
    let made = (0..SLOTS).map(|_| Memory::new(w as usize * h as usize * 3 / 2)).collect::<std::io::Result<Vec<_>>>().and_then(|m| {
        send_with_fds(&cast.stream, &format!("READY\t{w}\t{h}\n"), &m)?;
        Ok((m, cast.stream.try_clone()?))
    });
    match made {
        Ok((slots, to)) => {
            state.far_view = Some(crate::far_view::FarView::new(key, to, area, side, (w, h), slots));
            tracing::info!("a mesa do outro computador neste monitor: {w}x{h}");
            true
        }
        Err(e) => {
            tracing::warn!("a mesa do outro computador: {e}");
            false
        }
    }
}

fn start(state: &mut Glove, key: u64, name: &str, cursor: bool) -> bool {
    let Some((view, _)) = View::of(state, name) else {
        tracing::warn!("compartilhar a tela: não há o monitor {name}");
        return false;
    };
    let (w, h) = view.pixels;
    let handle = state.loop_handle.clone();
    let Some(cast) = state.casts.iter_mut().find(|c| c.key == key && c.picture.is_none()) else { return false };
    let made: std::io::Result<Vec<Memory>> = (0..SLOTS).map(|_| Memory::new(w as usize * h as usize * if cast.video { 3 } else { 8 } / 2)).collect();
    let sent = made.and_then(|m| {
        let (at, size) = (view.area.loc, view.area.size);
        send_with_fds(&cast.stream, &format!("READY\t{w}\t{h}\t{}\t{}\t{}\t{}\n", at.x, at.y, size.w, size.h), &m)?;
        Ok(m)
    });
    let slots = match sent {
        Ok(m) => m.into_iter().map(|memory| Slot { memory, busy: false }).collect(),
        Err(e) => {
            tracing::warn!("compartilhar a tela: {e}");
            return false;
        }
    };
    tracing::info!("compartilhar a tela: {name}, {w}x{h}");
    let mut p = Picture { name: name.into(), view, cursor, slots, tex: None, damage: None, video: cast.video.then(Default::default), coming: None, pending: None, changed: true, last: None, armed: false };
    arm(&handle, key, &mut p, Duration::ZERO);
    cast.picture = Some(p);
    true
}

fn end(state: &mut Glove, key: u64, why: &str) {
    if let Some(i) = state.casts.iter().position(|c| c.key == key) {
        state.casts.swap_remove(i);
        tracing::info!("compartilhar a tela: fim ({why})");
    }
}

impl Glove {
    /// Whether some screen is being shared.
    pub fn sharing(&self) -> bool {
        self.casts.iter().any(|c| c.picture.is_some())
    }
}

/// `output` was drawn: who is seeing it gets a new picture.
pub fn drawn(state: &mut Glove, output: &Output) {
    if state.casts.is_empty() {
        return;
    }
    let mut casts = std::mem::take(&mut state.casts);
    casts.retain_mut(|c| {
        let Some(p) = c.picture.as_mut() else { return true };
        // The monitor went away, or changed its place, resolution or scale: the app asked for
        // that one, and has to ask again.
        let Some((view, shown_by)) = View::of(state, &p.name).filter(|(v, _)| p.view.follows(v, &p.name)) else {
            tracing::info!("compartilhar a tela: fim (o monitor {} mudou)", p.name);
            return false;
        };
        p.view = view;
        // Inside another desktop only the window is drawn; the extra monitor of the tests
        // goes by its rhythm.
        if shown_by == *output || (state.nested && !view.main) {
            p.changed = true;
            arm(&state.loop_handle, c.key, p, Duration::ZERO);
        }
        true
    });
    state.casts = casts;
}

fn arm(handle: &LoopHandle<'static, CalloopData>, key: u64, p: &mut Picture, wait: Duration) {
    if p.armed {
        return;
    }
    p.armed = handle
        .insert_source(Timer::from_duration(wait), move |_, _, data| {
            step(data, key);
            TimeoutAction::Drop
        })
        .is_ok();
}

fn step(data: &mut CalloopData, key: u64) {
    let CalloopData { state, backend, .. } = data;
    let Some(i) = state.casts.iter().position(|c| c.key == key) else { return };
    let renderer = match backend {
        Backend::Winit(w) => Some(w.backend.renderer()),
        // On another virtual terminal the card is not Glove's; coming back draws it all.
        Backend::Drm(d) => d.active.then_some(&mut d.renderer),
    };
    let mut cast = state.casts.swap_remove(i);
    let handle = state.loop_handle.clone();
    if let Some(p) = cast.picture.as_mut() {
        p.armed = false;
        if let Some(renderer) = renderer {
            match p.step(state, renderer, &mut cast.stream) {
                Ok(Some(wait)) => arm(&handle, key, p, wait),
                Ok(None) => {}
                Err(e) => {
                    tracing::warn!("compartilhar a tela: fim ({e})");
                    return;
                }
            }
        }
    }
    state.casts.push(cast);
}

impl Picture {
    /// Delivers the picture that was on its way and starts the next one. Says when to come
    /// back; `None` = when the monitor changes, or a picture comes back.
    fn step(&mut self, state: &Glove, renderer: &mut GlesRenderer, to: &mut UnixStream) -> Result<Option<Duration>, Box<dyn std::error::Error>> {
        if let Some((mapping, n, rgba)) = self.pending.take() {
            let bytes = renderer.map_texture(&mapping)?;
            let out = self.slots[n].memory.bytes();
            if bytes.len() != out.len() {
                return Err("quadro de outro tamanho".into());
            }
            out.copy_from_slice(bytes);
            if rgba {
                swap_red_and_blue(out);
            }
            to.write_all(format!("FRAME\t{n}\n").as_bytes())?;
        }
        if let (Some(n), Some(f)) = (self.coming.take(), self.video.as_mut().and_then(|v| v.pending.take())) {
            render::read_grab_into(renderer, &f, self.slots[n].memory.bytes())?;
            to.write_all(format!("FRAME\t{n}\n").as_bytes())?;
        }
        if !self.changed {
            return Ok(None);
        }
        let left = self.last.map_or(Duration::ZERO, |l| (Duration::from_secs(1) / if self.video.is_some() { DESK_FPS } else { FPS }).saturating_sub(l.elapsed()));
        // Its frames already come at that rhythm: the timers do not hold back one that is due.
        if left > Duration::from_millis(if self.video.is_some() { 3 } else { 0 }) {
            return Ok(Some(left));
        }
        let Some(n) = self.slots.iter().position(|s| !s.busy) else { return Ok(None) };
        self.changed = false;
        self.last = Some(Instant::now());
        if let Some(v) = &mut self.video {
            // Something that may not be seen came up in this round.
            if !state.nearby_shows() {
                return Err("a mesa não pode ser vista agora".into());
            }
            let (w, h) = self.view.pixels;
            let extra = (!self.view.main).then_some(self.view.area);
            render::grab_pixels(state, renderer, v, (0, 0, w as usize, h as usize), (w, h), self.view.scale, extra, self.cursor)?;
            if v.pending.is_none() {
                return Ok(None);
            }
            self.slots[n].busy = true;
            self.coming = Some(n);
            return Ok(Some(DESK_READ_AFTER));
        }
        let Some((mapping, rgba)) = self.draw(state, renderer)? else { return Ok(None) };
        self.slots[n].busy = true;
        self.pending = Some((mapping, n, rgba));
        Ok(Some(READ_AFTER))
    }

    /// Draws what changed over the last picture and asks the card for the result. `None` =
    /// nothing changed.
    fn draw(&mut self, state: &Glove, renderer: &mut GlesRenderer) -> Result<Option<(GlesMapping, bool)>, Box<dyn std::error::Error>> {
        let (w, h) = self.view.pixels;
        let sc = self.view.scale;
        let tex = match &mut self.tex {
            Some(t) => t,
            none => none.insert(Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, (w, h).into())?),
        };
        // Age 1: the texture still holds the last picture. The first one is drawn whole.
        let age = usize::from(self.damage.is_some());
        let damage = self.damage.get_or_insert_with(|| OutputDamageTracker::new((w, h), sc, Transform::Normal));
        let elements = if self.view.main { state.build_elements(renderer, self.cursor) } else { state.build_extra_elements(renderer, self.view.area, sc, self.cursor) };
        let mut fb = renderer.bind(tex)?;
        let changed = damage.render_output(renderer, &mut fb, age, &elements, [0.0, 0.0, 0.0, 1.0])?.damage.is_some_and(|d| !d.is_empty());
        if !changed && age != 0 {
            return Ok(None);
        }
        let all = Rectangle::from_size((w, h).into());
        Ok(Some(match renderer.copy_framebuffer(&fb, all, Fourcc::Argb8888) {
            Ok(m) => (m, false),
            Err(_) => (renderer.copy_framebuffer(&fb, all, Fourcc::Abgr8888)?, true),
        }))
    }
}

fn swap_red_and_blue(pixels: &mut [u8]) {
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
}

/// Memory shared with the portal. Its size is sealed: the portal cannot cut it under Glove.
pub struct Memory {
    fd: OwnedFd,
    at: *mut libc::c_void,
    len: usize,
}

impl Memory {
    fn new(len: usize) -> std::io::Result<Self> {
        let failed = std::io::Error::last_os_error;
        // Safety: the descriptor is new and only ours; the mapping is checked and lives as
        // long as `self`.
        unsafe {
            let fd = libc::memfd_create(c"glove-screencast".as_ptr(), libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING);
            if fd < 0 {
                return Err(failed());
            }
            let fd = OwnedFd::from_raw_fd(fd);
            if libc::ftruncate(fd.as_raw_fd(), len as libc::off_t) != 0 || libc::fcntl(fd.as_raw_fd(), libc::F_ADD_SEALS, libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL) != 0 {
                return Err(failed());
            }
            let at = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd.as_raw_fd(), 0);
            if at == libc::MAP_FAILED {
                return Err(failed());
            }
            Ok(Self { fd, at, len })
        }
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        // Safety: mapped by `new` with this size. The other side only uses it
        // while the slot is its own.
        unsafe { std::slice::from_raw_parts_mut(self.at.cast(), self.len) }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // Safety: mapped by `new`, once.
        unsafe { libc::munmap(self.at, self.len) };
    }
}

/// Writes `text` with the descriptors of the pictures alongside.
fn send_with_fds(to: &UnixStream, text: &str, memory: &[Memory]) -> std::io::Result<()> {
    let fds: Vec<i32> = memory.iter().map(|m| m.fd.as_raw_fd()).collect();
    let size = std::mem::size_of_val(&fds[..]);
    // In u64: the header of the message has to be aligned.
    let mut control = [0u64; 16];
    // Safety: `control` holds the header and the SLOTS descriptors (CMSG_SPACE is far under
    // 128 bytes), and everything the message points to outlives the call.
    let sent = unsafe {
        let mut iov = libc::iovec { iov_base: text.as_ptr() as *mut _, iov_len: text.len() };
        let mut msg: libc::msghdr = std::mem::zeroed();
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = control.as_mut_ptr().cast();
        msg.msg_controllen = libc::CMSG_SPACE(size as u32) as _;
        assert!(msg.msg_controllen as usize <= std::mem::size_of_val(&control));
        let head = libc::CMSG_FIRSTHDR(&msg);
        (*head).cmsg_level = libc::SOL_SOCKET;
        (*head).cmsg_type = libc::SCM_RIGHTS;
        (*head).cmsg_len = libc::CMSG_LEN(size as u32) as _;
        std::ptr::copy_nonoverlapping(fds.as_ptr().cast::<u8>(), libc::CMSG_DATA(head), size);
        libc::sendmsg(to.as_raw_fd(), &msg, libc::MSG_NOSIGNAL)
    };
    match sent {
        n if n == text.len() as isize => Ok(()),
        n if n < 0 => Err(std::io::Error::last_os_error()),
        _ => Err(std::io::ErrorKind::WriteZero.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_the_pixels_of_the_monitor() {
        use smithay::output::{Mode, PhysicalProperties, Subpixel};
        let o = Output::new("X".into(), PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: String::new(), model: String::new() });
        assert_eq!(pixels(&o), None);
        let mode = Mode { size: (1366, 768).into(), refresh: 60_000 };
        o.change_current_state(Some(mode), Some(Transform::Normal), None, None);
        assert_eq!(pixels(&o), Some((1366, 768)));
        o.change_current_state(None, Some(Transform::_90), None, None);
        assert_eq!(pixels(&o), Some((768, 1366)));
    }

    #[test]
    fn only_the_virtual_monitor_may_move() {
        let at = |x, w| View { main: false, area: Rectangle::new((x, 0).into(), (w, 864).into()), scale: 1.25, pixels: (1920, 1080) };
        assert!(at(1280, 1536).follows(&at(1920, 1536), virtual_head::NAME));
        assert!(!at(1280, 1536).follows(&at(1920, 1920), virtual_head::NAME));
        assert!(!at(1280, 1536).follows(&at(1920, 1536), "DP-1"));
        assert!(at(1280, 1536).follows(&at(1280, 1536), "DP-1"));
    }

    #[test]
    fn only_the_portal_next_to_glove() {
        let own = Path::new("/usr/bin/glove-portal");
        assert!(same_program(Path::new("/usr/bin/glove-portal"), own));
        assert!(same_program(Path::new("/usr/bin/glove-portal (deleted)"), own));
        assert!(!same_program(Path::new("/tmp/glove-portal"), own));
        // This test is not the portal.
        assert!(!is_portal(&UnixStream::pair().unwrap().0));
    }

    #[test]
    fn the_memory_goes_along_and_cannot_be_cut() {
        let (a, b) = UnixStream::pair().unwrap();
        let mut m = vec![Memory::new(4096).unwrap()];
        m[0].bytes()[..4].copy_from_slice(&[1, 2, 3, 4]);
        send_with_fds(&a, "READY\n", &m).unwrap();
        let mut text = [0u8; 16];
        assert_eq!((&b).read(&mut text).unwrap(), 6);
        let cut = unsafe { libc::ftruncate(m[0].fd.as_raw_fd(), 0) };
        assert_eq!(cut, -1);
    }

    #[test]
    fn rgba_becomes_bgra() {
        let mut p = [10, 20, 30, 255, 1, 2, 3, 255];
        swap_red_and_blue(&mut p);
        assert_eq!(p, [30, 20, 10, 255, 3, 2, 1, 255]);
    }
}
