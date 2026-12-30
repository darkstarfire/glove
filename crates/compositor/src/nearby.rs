//! One keyboard and one mouse for the computers around this one (Preferences > Nearby Devices).
//!
//! The network is all of `glove-nearby` (its own program and project), which connects to a socket
//! of this compositor and speaks lines of JSON. Here is only what has to be in the path of the
//! input: the edge that the arrow pushes, taking the input away from the apps while the arrow is
//! on the other computer, and putting in what comes from another one.
//!
//! What keeps the input from getting stuck: Super+Esc brings it back here, whatever the other
//! programs do; `glove-nearby` says that all is well four times a second, and one second without
//! it ends everything; and at each end the keys and buttons that were down are released.
//!
//! With no computer placed around this one, nothing of this runs.

use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use smithay::backend::input::{ButtonState, KeyState};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{generic::Generic, Interest, LoopHandle, Mode as Poll, PostAction};
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::clipboard::TEXT_TYPES;
use crate::desk::{GNOME_FILES, URI_LIST};
use crate::far_arrow::{FarArrow, Report, Teller};
use crate::{state::Glove, CalloopData};
use glove_config::tr;

/// How far the arrow has to go on walking against the edge: the person chooses, in these limits.
const PUSH: f64 = 60.0;
const PUSH_LEAST: f64 = 20.0;
const PUSH_MOST: f64 = 120.0;
/// Of that, what is forgotten in each second: only leaning on the edge does not count.
const PUSH_LEAK: f64 = 60.0;
/// Without pushing for this long, it starts again.
const PUSH_PAUSE: Duration = Duration::from_millis(300);
/// Walking along the edge (a scroll bar, the Dock) takes this part of it away.
const PUSH_ALONG: f64 = 0.2;
/// This far from the edge it is not against it any more; less is the hand trembling.
const PUSH_NEAR: f64 = 8.0;
/// The corners do not count: they are the hot corners', and where one goes to click.
const CORNER: f64 = 24.0;
/// Without a word from glove-nearby for this long, everything ends.
const SILENCE: Duration = Duration::from_secs(1);
const BEAT: Duration = Duration::from_millis(250);
/// Keys as the keyboard counts them (evdev + 8).
const ESC: u32 = 9;
const SUPER: [u32; 2] = [133, 134];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// What the wheel or two fingers did, ready to be used (the direction and the speed the person
/// chose are already in it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scroll {
    /// Two fingers on a touchpad, which also say when they stop.
    pub finger: bool,
    pub wheel: bool,
    /// Horizontal and vertical.
    pub by: [f64; 2],
    pub v120: [Option<i32>; 2],
    pub stop: [bool; 2],
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum Order {
    /// The computers around that answer now, and whether this one takes their input also at its
    /// lock screen and in its password windows.
    Edges {
        #[serde(default)]
        left: Option<String>,
        #[serde(default)]
        right: Option<String>,
        #[serde(default)]
        top: Option<String>,
        #[serde(default)]
        bottom: Option<String>,
        #[serde(default)]
        locked: bool,
        /// How far to push.
        #[serde(default = "usual_push")]
        push: f64,
        /// The sides whose edge the arrow does not pass, going or coming back.
        #[serde(default)]
        still: Vec<Side>,
        #[serde(default)]
        keys: Vec<Shortcut>,
    },
    /// On another computer, the person put this one beside it: it is at this side.
    Placed { name: String, side: Side },
    /// What was copied there: `data` is in the file `path`, one after the other; or `files` that
    /// come when they are pasted.
    Clip {
        side: Side,
        id: u64,
        #[serde(default)]
        data: Vec<Piece>,
        #[serde(default)]
        path: Option<PathBuf>,
        #[serde(default)]
        files: usize,
        #[serde(default)]
        names: Vec<String>,
    },
    /// The files that were pasted are here, or why not.
    Fetched {
        id: u64,
        #[serde(default)]
        paths: Vec<PathBuf>,
        #[serde(default)]
        why: Option<String>,
    },
    Beat,
    /// The person there does not let its desk be seen from here.
    Unseen,
    /// Who sees this desk draws the arrow by itself: it is told how and where it is.
    Drawn,
    /// The size of the desk that is seen here, in points: with a lower resolution it is not the one
    /// of this monitor.
    Room { w: f64, h: f64 },
    /// The arrow of this computer there, over the desk that is seen here.
    Arrow(Report),
    /// The arrow of another computer comes in by this side.
    /// `show`: that computer may see the desk of this one, while its arrow is here.
    Enter {
        side: Side,
        at: f64,
        #[serde(default)]
        show: bool,
    },
    Motion { x: f64, y: f64 },
    Key { code: u32, down: bool },
    Button { code: u32, down: bool },
    Scroll(Scroll),
    /// The other computer took its arrow back.
    Leave,
    /// The arrow of this one comes back.
    Home {
        #[serde(default)]
        at: Option<f64>,
        #[serde(default)]
        why: Option<Why>,
    },
}

fn usual_push() -> f64 {
    PUSH
}

/// The shortcut that goes to the computer of a side and comes back. `name`: whose it is, also when
/// it is not near.
#[derive(Clone, Debug, Deserialize)]
struct Shortcut {
    side: Side,
    keys: String,
    name: String,
}

/// Which of these shortcuts are the keys that are down, `name` being the last one of them.
fn shortcut_of<'a>(all: &'a [Shortcut], name: &str, down: &[String]) -> Option<&'a Shortcut> {
    let has = |m: &str| down.iter().any(|d| d.strip_prefix(m).is_some_and(|e| e == "_l" || e == "_r"));
    let mods = [has("control"), has("alt"), has("shift"), has("super")];
    all.iter().find(|s| crate::input::combo(&s.keys).is_some_and(|c| c.0 == mods && c.1 == name))
}

/// A type of what was copied, and how much of the file is it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Piece {
    mime: String,
    len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Why {
    /// The connection fell.
    Lost,
    /// Its screen is locked.
    Locked,
    /// It is with another one.
    Busy,
}

#[derive(Debug, Serialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum Say<'a> {
    /// The arrow went out by this side, from a monitor of `w` by `h` pixels (as many as the video
    /// takes) and this scale. `arrow`: it is drawn here, and also smaller pictures can be shown.
    Cross { side: Side, at: f64, w: i32, h: i32, scale: f64, arrow: bool },
    /// The arrow of the other computer here, that is not as it is seen there.
    Arrow(Report),
    Motion { x: f64, y: f64 },
    Key { code: u32, down: bool },
    Button { code: u32, down: bool },
    Scroll(&'a Scroll),
    /// The person took the arrow back (Super+Esc).
    Home,
    /// The arrow that came from there goes back.
    Out { at: f64 },
    /// What was copied here goes along with the arrow.
    Clip { side: Side, data: Vec<Piece>, path: Option<PathBuf>, files: Vec<PathBuf> },
    /// The person pasted here what was copied there.
    Fetch { side: Side, id: u64 },
    /// It cannot come in, or cannot stay.
    Refuse { why: Why },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Key(u32),
    Button(u32),
}

impl Input {
    fn key(&self) -> Option<u32> {
        match self {
            Input::Key(c) => Some(*c),
            Input::Button(_) => None,
        }
    }
}

/// Something of this computer that is down; `sent`: the other one knows.
#[derive(Clone, Copy, Debug)]
struct Held {
    what: Input,
    sent: bool,
}

#[derive(Debug, Default)]
enum Mode {
    /// The arrow is here, and it is of this computer.
    #[default]
    Here,
    /// The arrow is on the computer of this side.
    There { side: Side, at: f64, heard: Instant, held: Vec<Held> },
    /// The arrow of the computer of this side is here; what it holds down.
    Guest { side: Side, heard: Instant, down: Vec<Input>, show: bool },
}

/// Files copied in the computer of `side`, that are the clipboard here.
struct Far {
    side: Side,
    id: u64,
    /// The entry in the clipboard.
    entry: u64,
    /// Where they are, after coming.
    here: Vec<PathBuf>,
    /// Who pasted, and in what type wants them.
    waiting: Vec<(String, OwnedFd)>,
}

/// The arrow against an edge.
#[derive(Default)]
struct Push {
    now: Option<Against>,
}

struct Against {
    side: Side,
    last: Instant,
    sum: f64,
    /// How far from the edge it is now.
    off: f64,
}

impl Push {
    /// The mouse moved by `d`; `to`: it is against the edge of that side, and went that much beyond
    /// it. True: it was a push, and not only a touch.
    ///
    /// A mouse says whole steps, many times a second: in a slanted push some of them are only
    /// along the edge, and none of those may start it again.
    fn add(&mut self, to: Option<(Side, f64)>, d: Point<f64, Logical>, now: Instant, force: f64) -> bool {
        let known = self.now.take().filter(|a| now - a.last <= PUSH_PAUSE && to.is_none_or(|t| t.0 == a.side));
        let mut a = match (known, to) {
            (Some(a), _) => a,
            (None, Some((side, _))) => Against { side, last: now, sum: 0.0, off: 0.0 },
            (None, None) => return false,
        };
        let (out, along) = match a.side {
            Side::Left => (-d.x, d.y),
            Side::Right => (d.x, d.y),
            Side::Top => (-d.y, d.x),
            Side::Bottom => (d.y, d.x),
        };
        // Within the last point of the monitor nothing is beyond it yet, but it is a push too.
        let by = to.map_or(out, |t| t.1);
        a.off = if to.is_some() { 0.0 } else { (a.off - out).max(0.0) };
        if a.off > PUSH_NEAR {
            return false;
        }
        a.sum = (a.sum - PUSH_LEAK * (now - a.last).as_secs_f64()).max(0.0);
        a.sum = (a.sum + by - PUSH_ALONG * along.abs()).max(0.0);
        // The pause counts from the last step to the outside.
        if by > 0.0 || a.sum > 0.0 {
            a.last = now;
        }
        if a.sum >= force && to.is_some() {
            return true;
        }
        self.now = Some(a);
        false
    }
}

/// By which side `want` is out, being `got` the nearest place inside, and by how much.
fn beyond(want: Point<f64, Logical>, got: Point<f64, Logical>) -> Option<(Side, f64)> {
    let (x, y) = (want.x - got.x, want.y - got.y);
    let (side, by) = match x.abs() >= y.abs() {
        true => (if x > 0.0 { Side::Right } else { Side::Left }, x.abs()),
        false => (if y > 0.0 { Side::Bottom } else { Side::Top }, y.abs()),
    };
    (by > 0.0).then_some((side, by))
}

/// How far along that edge of its monitor the arrow is, and how long the edge is.
fn down_the_edge(side: Side, p: Point<f64, Logical>, g: Rectangle<i32, Logical>) -> (f64, f64) {
    let g = g.to_f64();
    match side {
        Side::Left | Side::Right => (p.y - g.loc.y, g.size.h),
        Side::Top | Side::Bottom => (p.x - g.loc.x, g.size.w),
    }
}

/// Where in the edge of its monitor the arrow is, from 0 to 1. None: in a corner.
fn along(side: Side, p: Point<f64, Logical>, g: Rectangle<i32, Logical>) -> Option<f64> {
    let (v, len) = down_the_edge(side, p, g);
    (v >= CORNER && v <= len - CORNER).then(|| v / len)
}

/// The point of that edge, a little inside; the monitor is the one furthest to that side.
fn edge_point(side: Side, at: f64, monitors: &[Rectangle<i32, Logical>]) -> Option<Point<f64, Logical>> {
    let g = monitors
        .iter()
        .min_by_key(|g| match side {
            Side::Left => g.loc.x,
            Side::Right => -(g.loc.x + g.size.w),
            Side::Top => g.loc.y,
            Side::Bottom => -(g.loc.y + g.size.h),
        })?
        .to_f64();
    let at = if at.is_finite() { at.clamp(0.0, 1.0) } else { 0.5 };
    let (x, y) = (g.loc.x + at * (g.size.w - 1.0), g.loc.y + at * (g.size.h - 1.0));
    Some(match side {
        Side::Left => (g.loc.x + 1.0, y),
        Side::Right => (g.loc.x + g.size.w - 2.0, y),
        Side::Top => (x, g.loc.y + 1.0),
        Side::Bottom => (x, g.loc.y + g.size.h - 2.0),
    }
    .into())
}

#[derive(Default)]
pub struct Nearby {
    link: Option<(u64, UnixStream)>,
    buf: Vec<u8>,
    /// The names of the computers around, by `Side`.
    around: [Option<String>; 4],
    /// Their input is also for the lock screen and the password windows.
    locked: bool,
    force: f64,
    still: Vec<Side>,
    keys: Vec<Shortcut>,
    push: Push,
    /// The size of the desk that is seen here, when it was told.
    room: Option<Size<i32, Logical>>,
    /// Where the arrow was when it went by the shortcut: it comes back there.
    spot: Option<Point<f64, Logical>>,
    mode: Mode,
    /// Down when the arrow came back: their release is not for the apps here.
    swallow: Vec<Input>,
    /// The buttons of this computer's mouse that are down.
    buttons: Vec<u32>,
    /// What goes in now came from the other computer.
    remote: bool,
    /// The copy (its generation) that each side already has.
    shared: [u64; 4],
    /// The one that was when the arrow of another computer came in.
    came: u64,
    /// The arrow went there while the last copy was still being read.
    late: Option<Side>,
    far: Option<Far>,
    /// The way back was already told in this session.
    told: bool,
    /// That the desk of the other one is not shown, too.
    unseen: bool,
    /// The monitor from where the arrow went, its pixels and its scale.
    from: Option<(Rectangle<i32, Logical>, (i32, i32), f64)>,
    /// All that the mouse walked since the arrow went.
    walk: Point<f64, Logical>,
    /// The arrow over the desk of the other computer.
    arrow: Option<FarArrow>,
    /// The other way: how the other computer sees the arrow here.
    teller: Teller,
    /// It draws it by itself.
    drawn: bool,
}

impl Nearby {
    /// The arrow is on another computer: here there is none.
    pub fn away(&self) -> bool {
        matches!(self.mode, Mode::There { .. })
    }

    /// The side of the computer where the arrow is.
    pub fn away_side(&self) -> Option<Side> {
        if let Mode::There { side, .. } = self.mode { Some(side) } else { None }
    }

    /// The side of the computer whose arrow is here.
    pub fn guest_side(&self) -> Option<Side> {
        if let Mode::Guest { side, .. } = self.mode { Some(side) } else { None }
    }

    /// What is being put in now came from another computer.
    pub fn remote(&self) -> bool {
        self.remote
    }

    pub fn far_arrow(&self) -> Option<&FarArrow> {
        self.arrow.as_ref()
    }

    /// Only while another computer draws the arrow that is here.
    pub fn teller(&mut self) -> Option<&mut Teller> {
        (self.guest() && self.drawn).then_some(&mut self.teller)
    }

    /// The pictures of this desk go without the arrow.
    pub fn arrow_apart(&self) -> bool {
        self.guest() && self.drawn && self.teller.apart()
    }

    pub fn tell_arrow(&mut self, r: Report) {
        self.say(&Say::Arrow(r));
    }

    pub fn guest(&self) -> bool {
        matches!(self.mode, Mode::Guest { .. })
    }

    fn say(&mut self, s: &Say) {
        let Some((_, to)) = &mut self.link else { return };
        let Ok(mut line) = serde_json::to_vec(s) else { return };
        line.push(b'\n');
        // It does not read what it gets: it is hung. Closed, the event loop sees the end.
        if to.write_all(&line).is_err() {
            let _ = to.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// The most of a text or a picture that goes to another computer.
const CLIP_MAX: usize = 32 << 20;

fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::remove_file(path);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(data)
}

/// Each type of `blob`, the text in all of its names. None: it is not what it says.
fn pieces(data: &[Piece], blob: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut rest = blob;
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for p in data {
        let (d, r) = rest.split_at_checked(p.len)?;
        rest = r;
        match p.mime.as_str() {
            m if m == TEXT_TYPES[0] => out.extend(TEXT_TYPES.iter().map(|t| (t.to_string(), d.to_vec()))),
            m if m == "text/html" || m.starts_with("image/") => out.push((m.into(), d.to_vec())),
            _ => {}
        }
    }
    (rest.is_empty() && !out.is_empty()).then_some(out)
}

/// Writes where the files are to who pastes (in another thread: it may not read at once).
fn give_files(paths: &[PathBuf], mime: &str, fd: OwnedFd) {
    let data = crate::desk::payload(paths, mime);
    std::thread::spawn(move || {
        let _ = std::fs::File::from(fd).write_all(&data);
    });
}

pub fn socket_path(wayland_socket: &std::ffi::OsStr) -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(dir).join(format!("glove-input-{}", wayland_socket.to_string_lossy())))
}

/// Only the glove-nearby next to this Glove: any other program could type for the person.
#[cfg(target_os = "linux")]
fn allowed(s: &UnixStream) -> bool {
    crate::screencast::is_program(s, "glove-nearby")
}

#[cfg(not(target_os = "linux"))]
fn allowed(_: &UnixStream) -> bool {
    false
}

/// Opens the socket. Nothing runs until glove-nearby connects.
pub fn listen(handle: &LoopHandle<'static, CalloopData>, path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let h = handle.clone();
    let mut next = 0;
    handle
        .insert_source(Generic::new(listener, Interest::READ, Poll::Level), move |_, l, data| {
            while let Ok((stream, _)) = l.accept() {
                if !allowed(&stream) {
                    tracing::warn!("aparelhos por perto: conexão que não é do glove-nearby recusada");
                    continue;
                }
                let Ok(reader) = stream.try_clone() else { continue };
                if stream.set_nonblocking(true).is_err() {
                    continue;
                }
                next += 1;
                let key = next;
                let source = h.insert_source(Generic::new(reader, Interest::READ, Poll::Level), move |_, s, data| {
                    // Safety: only read from, never replaced or closed.
                    Ok(if data.state.nearby_read(key, unsafe { s.get_mut() }) { PostAction::Continue } else { PostAction::Remove })
                });
                if source.is_ok() {
                    data.state.nearby_end();
                    if let Some((_, old)) = data.state.nearby.link.replace((key, stream)) {
                        let _ = old.shutdown(std::net::Shutdown::Both);
                    }
                    data.state.nearby.buf.clear();
                }
            }
            Ok(PostAction::Continue)
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

impl Glove {
    /// What glove-nearby wrote. False: it is over.
    fn nearby_read(&mut self, key: u64, from: &mut UnixStream) -> bool {
        if self.nearby.link.as_ref().is_none_or(|l| l.0 != key) {
            return false;
        }
        let mut bytes = [0u8; 4096];
        let open = loop {
            match from.read(&mut bytes) {
                Ok(0) => break false,
                Ok(n) => {
                    self.nearby.buf.extend_from_slice(&bytes[..n]);
                    // No message is this long.
                    if self.nearby.buf.len() > 1 << 20 {
                        break false;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => break e.kind() == std::io::ErrorKind::WouldBlock,
            }
        };
        if let Some(end) = self.nearby.buf.iter().rposition(|b| *b == b'\n') {
            let whole: Vec<u8> = self.nearby.buf.drain(..=end).collect();
            for l in whole.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
                match serde_json::from_slice(l) {
                    Ok(o) => self.nearby_order(o),
                    Err(e) => tracing::warn!("aparelhos por perto: {e}"),
                }
            }
        }
        if !open {
            self.nearby_end();
            self.nearby.link = None;
            if let Some(f) = &mut self.nearby.far {
                f.waiting.clear();
            }
            self.nearby.around = Default::default();
            (self.nearby.still, self.nearby.keys) = Default::default();
        }
        open
    }

    fn nearby_order(&mut self, o: Order) {
        if let Mode::There { heard, .. } | Mode::Guest { heard, .. } = &mut self.nearby.mode {
            *heard = Instant::now();
        }
        match o {
            Order::Edges { left, right, top, bottom, locked, push, still, keys } => {
                let new = [left, right, top, bottom];
                for (k, name) in new.iter().enumerate() {
                    // Another computer, or the same one that comes back.
                    if *name != self.nearby.around[k] {
                        self.nearby.shared[k] = 0;
                    }
                }
                self.nearby.around = new;
                self.nearby.locked = locked;
                self.nearby.force = push.clamp(PUSH_LEAST, PUSH_MOST);
                (self.nearby.still, self.nearby.keys) = (still, keys);
            }
            Order::Placed { name, side } => self.show_text_notice(match side {
                Side::Left => tr!("“{}” agora fica à esquerda deste computador", name),
                Side::Right => tr!("“{}” agora fica à direita deste computador", name),
                Side::Top => tr!("“{}” agora fica acima deste computador", name),
                Side::Bottom => tr!("“{}” agora fica abaixo deste computador", name),
            }),
            Order::Clip { side, id, data, path, files, names } => self.nearby_clip(side, id, data, path, files, names),
            Order::Fetched { id, paths, why } => self.nearby_fetched(id, paths, why),
            Order::Beat => {}
            Order::Unseen => {
                if let Mode::There { side, .. } = self.nearby.mode
                    && !std::mem::replace(&mut self.nearby.unseen, true)
                {
                    let name = self.nearby.around[side as usize].clone().unwrap_or_default();
                    self.show_text_notice(tr!("“{}” não deixa ver a tela dele daqui. O teclado e o mouse funcionam", name));
                }
            }
            Order::Drawn => self.nearby.drawn = self.nearby.guest(),
            Order::Room { w, h } => {
                if self.nearby.away() && [w, h].iter().all(|v| (100.0..=16384.0).contains(v)) {
                    self.nearby.room = Some((w.round() as i32, h.round() as i32).into());
                }
            }
            Order::Arrow(r) => {
                if let (true, Some((area, ..))) = (self.nearby.away(), self.nearby.from) {
                    let room = self.nearby.room.unwrap_or(area.size);
                    self.nearby.arrow = FarArrow::new(self.nearby.arrow.take(), r, self.nearby.walk, room);
                    self.dirty = true;
                }
            }
            Order::Enter { side, at, show } => self.nearby_enter(side, at, show),
            Order::Leave => self.nearby_leave(),
            Order::Home { at, why } => self.nearby_home(at, why),
            Order::Motion { .. } | Order::Key { .. } | Order::Button { .. } | Order::Scroll(_) => self.nearby_put(o),
        }
    }

    /// For the tests (GLOVE_DEBUG_CTL).
    pub fn nearby_log(&self) {
        let keys: Vec<u32> = self.seat.get_keyboard().map(|k| k.pressed_keys().iter().map(|c| c.raw()).collect()).unwrap_or_default();
        tracing::info!("aparelhos por perto: {:?} seta {:?} teclas {keys:?} ignorar {:?} bloqueada {}", self.nearby.mode, self.pointer_pos, self.nearby.swallow, self.locked());
    }

    fn nearby_now(&self) -> u32 {
        self.start_time.elapsed().as_millis() as u32
    }

    /// The computer whose arrow is here may see this desk now: the person allowed it, and it is
    /// not at the lock screen nor with a password window open (but with the option that also takes
    /// its keyboard there).
    pub fn nearby_shows(&self) -> bool {
        #[cfg(debug_assertions)]
        if std::env::var_os("GLOVE_DEBUG_CTL").is_some() && std::env::var_os("GLOVE_DEBUG_SHOW").is_some() {
            return true;
        }
        matches!(self.nearby.mode, Mode::Guest { show: true, .. }) && self.nearby_shut().is_none() && (self.nearby.locked || self.auth_window().is_none())
    }

    /// Whether what comes from another computer has to stay out now.
    fn nearby_shut(&self) -> Option<Why> {
        if self.locked() && !self.nearby.locked {
            Some(Why::Locked)
        } else if self.greeter || self.startup_covering() || self.ending_screen_shown() || self.nearby.away() {
            Some(Why::Busy)
        } else {
            None
        }
    }

    fn nearby_enter(&mut self, side: Side, at: f64, show: bool) {
        self.nearby_leave();
        if let Some(why) = self.nearby_shut() {
            self.nearby.say(&Say::Refuse { why });
            return;
        }
        let monitors: Vec<_> = self.space.outputs().filter_map(|o| self.space.output_geometry(o)).collect();
        let Some(p) = edge_point(side, at, &monitors) else { return };
        self.nearby.mode = Mode::Guest { side, heard: Instant::now(), down: Vec::new(), show };
        (self.nearby.teller, self.nearby.drawn) = Default::default();
        self.nearby.came = self.clip.generation;
        self.nearby.push = Push::default();
        self.nearby_watch();
        let t = self.nearby_now();
        self.on_motion(p, t);
        self.dirty = true;
    }

    /// Puts in what the other computer did.
    fn nearby_put(&mut self, o: Order) {
        if !self.nearby.guest() {
            return;
        }
        if let Some(why) = self.nearby_shut() {
            self.nearby_leave();
            self.nearby.say(&Say::Refuse { why });
            return;
        }
        // The password of this computer is typed on this computer.
        let password = !self.nearby.locked && self.focused_window().is_some_and(|w| crate::shell::is_auth(&w));
        let t = self.nearby_now();
        let note = |st: &mut Self, what: Input, on: bool| {
            let Mode::Guest { down, .. } = &mut st.nearby.mode else { return false };
            let was = down.contains(&what);
            if on && password {
                st.show_text_notice(tr!("Digite a senha no teclado deste computador").into());
                return false;
            }
            down.retain(|d| *d != what);
            if on {
                down.push(what);
            }
            was != on
        };
        self.nearby.remote = true;
        match o {
            Order::Motion { x, y } if x.is_finite() && y.is_finite() => {
                let d = (x, y).into();
                // Counted also before the desk has the size of the other monitor.
                let size = self.virtual_output().or(self.primary()).and_then(|o| self.space.output_geometry(o)).map(|g| g.size).unwrap_or_default();
                self.nearby.teller.walked(d, size);
                self.relative_mouse_motion(d, d, t as u64 * 1000, t);
            }
            // Only what a keyboard and a mouse have.
            Order::Key { code, down } if (9..=767).contains(&code) => {
                if note(self, Input::Key(code), down) {
                    self.on_key(code, if down { KeyState::Pressed } else { KeyState::Released }, t);
                }
            }
            Order::Button { code, down } if (0x110..=0x11f).contains(&code) => {
                if note(self, Input::Button(code), down) {
                    self.on_button(code, if down { ButtonState::Pressed } else { ButtonState::Released }, t);
                }
            }
            Order::Scroll(s) if s.by.iter().all(|v| v.is_finite()) => self.on_scroll(&s, t),
            _ => {}
        }
        self.nearby.remote = false;
        self.dirty = true;
    }

    /// How much larger the desk of the other computer is seen here than it is.
    pub fn nearby_enlarged(&self) -> (f64, f64) {
        match (self.nearby.from, self.nearby.room) {
            (Some((area, ..)), Some(r)) => (area.size.w as f64 / r.w as f64, area.size.h as f64 / r.h as f64),
            _ => (1.0, 1.0),
        }
    }

    /// The other computer has nothing more here: what it held down is released.
    fn nearby_leave(&mut self) {
        let Mode::Guest { down, side, .. } = &mut self.nearby.mode else { return };
        let (down, side) = (std::mem::take(down), *side);
        let t = self.nearby_now();
        self.nearby.remote = true;
        for d in down.into_iter().rev() {
            match d {
                Input::Key(c) => self.on_key(c, KeyState::Released, t),
                Input::Button(c) => self.on_button(c, ButtonState::Released, t),
            }
        }
        self.nearby.remote = false;
        self.nearby.mode = Mode::Here;
        self.nearby.push = Push::default();
        // What was copied while it was here goes back with it.
        if self.nearby.came != self.clip.generation {
            self.nearby_share(side);
        }
        self.dirty = true;
    }

    /// The arrow of this computer is here again, at `at` of the edge by which it went.
    fn nearby_home(&mut self, at: Option<f64>, why: Option<Why>) {
        let Mode::There { side, at: from, held, .. } = std::mem::take(&mut self.nearby.mode) else { return };
        self.nearby.arrow = None;
        // In the same frame, for the desk of this one not to be seen before it moves.
        #[cfg(target_os = "linux")]
        self.far_view_settle();
        self.nearby.swallow = held.into_iter().map(|h| h.what).collect();
        self.nearby.push = Push::default();
        let monitors: Vec<_> = self.space.outputs().filter_map(|o| self.space.output_geometry(o)).collect();
        let spot = self.nearby.spot.take().filter(|p| at.is_none() && self.output_rect_at(*p).is_some());
        if let Some(p) = spot.or_else(|| edge_point(side, at.unwrap_or(from), &monitors)) {
            let t = self.nearby_now();
            self.on_motion(p, t);
        }
        if let Some(why) = why {
            let name = self.nearby.around[side as usize].clone().unwrap_or_default();
            self.show_text_notice(match why {
                Why::Lost => tr!("O outro computador parou de responder").into(),
                Why::Locked => tr!("“{}” está com a tela bloqueada", name),
                Why::Busy => tr!("“{}” não pode atender agora", name),
            });
        }
        self.dirty = true;
    }

    /// The connection ended: both ways.
    fn nearby_end(&mut self) {
        self.nearby_leave();
        self.nearby_home(None, Some(Why::Lost));
    }

    /// The arrow goes to the computer of this side.
    fn nearby_cross(&mut self, side: Side, at: f64) {
        let keys = self.seat.get_keyboard().map(|k| k.pressed_keys()).unwrap_or_default();
        // Also what is still down since before the arrow came back the last time.
        let mut held: Vec<Held> = keys.into_iter().map(|k| Held { what: Input::Key(k.raw()), sent: false }).collect();
        for what in std::mem::take(&mut self.nearby.swallow) {
            if !held.iter().any(|h| h.what == what) {
                held.push(Held { what, sent: false });
            }
        }
        self.nearby.spot = None;
        self.release_all_keys();
        self.nearby.from = self.nearby_monitor();
        (self.nearby.walk, self.nearby.arrow, self.nearby.room) = Default::default();
        self.nearby.mode = Mode::There { side, at, heard: Instant::now(), held };
        self.nearby_share(side);
        let ((w, h), scale) = self.nearby.from.map_or(((0, 0), 1.0), |f| (f.1, f.2));
        self.nearby.say(&Say::Cross { side, at, w, h, scale, arrow: true });
        self.nearby_watch();
        if !std::mem::replace(&mut self.nearby.told, true) {
            let name = self.nearby.around[side as usize].clone().unwrap_or_default();
            self.show_text_notice(tr!("Usando “{}”. Super+Esc volta para cá", name));
        }
        self.dirty = true;
    }

    /// The monitor of the arrow, with a size that the video takes.
    fn nearby_monitor(&self) -> Option<(Rectangle<i32, Logical>, (i32, i32), f64)> {
        let o = self.space.outputs().find(|o| self.space.output_geometry(o).is_some_and(|g| g.to_f64().contains(self.pointer_pos)))?;
        let size = o.current_transform().transform_size(o.current_mode()?.size);
        Some((self.space.output_geometry(o)?, (size.w & !3, size.h & !1), o.current_scale().fractional_scale()))
    }

    /// Where the desk of the computer that has the arrow of this one can be shown.
    pub fn nearby_seen_on(&self) -> Option<(Rectangle<i32, Logical>, (i32, i32), f64)> {
        self.nearby.from.filter(|_| self.nearby.away())
    }

    /// What was copied here goes to the computer of `side`, if it does not have it yet.
    fn nearby_share(&mut self, side: Side) {
        let copy = self.clip.generation;
        self.nearby.late = None;
        if self.nearby.link.is_none() || self.locked() || self.nearby.shared[side as usize] == copy {
            return;
        }
        if self.clip.settled != copy {
            self.nearby.late = Some(side);
            return;
        }
        self.nearby.shared[side as usize] = copy;
        // Not what a password manager marked, nor what came from another computer.
        let Some(e) = self.clip_open() else { return };
        let get = |m: &str| e.data.iter().find(|(t, _)| t == m).map(|(_, d)| d.clone());
        let files: Vec<PathBuf> = get(URI_LIST).map(|d| crate::desk::parse_uri_list(&String::from_utf8_lossy(&d))).unwrap_or_default();
        if !files.is_empty() {
            self.nearby.say(&Say::Clip { side, data: Vec::new(), path: None, files });
            return;
        }
        // One of the types of text says it for all.
        let text = TEXT_TYPES.iter().find_map(|t| get(t)).map(|d| (TEXT_TYPES[0].to_string(), d));
        let rest = e.data.iter().filter(|(m, _)| m == "text/html" || m.starts_with("image/")).cloned();
        let mut data = Vec::new();
        let mut blob = Vec::new();
        for (mime, d) in text.into_iter().chain(rest) {
            if blob.len() + d.len() <= CLIP_MAX {
                blob.extend_from_slice(&d);
                data.push(Piece { mime, len: d.len() });
            }
        }
        let Some(path) = self.nearby_file().filter(|_| !data.is_empty()) else { return };
        if let Err(e) = write_private(&path, &blob) {
            tracing::warn!("aparelhos por perto: o que foi copiado não foi: {e}");
            return;
        }
        self.nearby.say(&Say::Clip { side, data, path: Some(path), files });
    }

    /// The copy that was being read when the arrow went is ready.
    pub fn nearby_share_late(&mut self) {
        if let Some(side) = self.nearby.late.take() {
            self.nearby_share(side);
        }
    }

    fn nearby_file(&self) -> Option<PathBuf> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
        Some(PathBuf::from(dir).join(format!("glove-copy-{}-{}", self.socket_name.to_string_lossy(), self.clip.generation)))
    }

    /// What was copied in the computer of `side` is the clipboard here too.
    fn nearby_clip(&mut self, side: Side, id: u64, data: Vec<Piece>, path: Option<PathBuf>, files: usize, names: Vec<String>) {
        let blob = path.map(|p| {
            let b = std::fs::read(&p).unwrap_or_default();
            let _ = std::fs::remove_file(&p);
            b
        });
        if self.locked() || self.greeter {
            return;
        }
        if files > 0 {
            // For the name in the menu; the places are only known after they come.
            let named: Vec<PathBuf> = (0..files.min(10_000)).map(|k| Path::new("/").join(names.get(k).map_or("…", |n| n.as_str()))).collect();
            let data = [URI_LIST, GNOME_FILES].map(|m| (m.to_string(), crate::desk::payload(&named, m))).to_vec();
            let entry = self.clip_far(data);
            self.nearby.far = Some(Far { side, id, entry, here: Vec::new(), waiting: Vec::new() });
        } else if let Some(data) = pieces(&data, &blob.unwrap_or_default()) {
            self.clip_keep(data);
        } else {
            return;
        }
        // It does not go back to where it came from.
        self.nearby.shared[side as usize] = self.clip.generation;
        self.nearby.came = self.clip.generation;
    }

    /// The entry of the clipboard that is of files in another computer, if it is that now.
    pub fn nearby_far(&self) -> Option<u64> {
        self.nearby.far.as_ref().map(|f| f.entry).filter(|e| self.clip.current == Some(*e) && self.clip.settled == self.clip.generation)
    }

    /// Somebody pastes the entry `entry`. Gives `fd` back if it is not of files in another computer;
    /// if it is, it is written when they arrive.
    pub fn nearby_paste(&mut self, entry: u64, mime: &str, fd: OwnedFd) -> Option<OwnedFd> {
        let linked = self.nearby.link.is_some();
        let Some(f) = self.nearby.far.as_mut().filter(|f| f.entry == entry) else { return Some(fd) };
        // Glove moves them to where they are pasted: the next time they come again.
        if !f.here.is_empty() && f.here.iter().all(|p| p.symlink_metadata().is_ok()) {
            give_files(&f.here, mime, fd);
            return None;
        }
        if !linked {
            return None;
        }
        let first = f.waiting.is_empty();
        f.waiting.push((mime.to_string(), fd));
        let (side, id) = (f.side, f.id);
        if first {
            self.nearby.say(&Say::Fetch { side, id });
        }
        None
    }

    fn nearby_fetched(&mut self, id: u64, paths: Vec<PathBuf>, why: Option<String>) {
        if let Some(f) = self.nearby.far.as_mut().filter(|f| f.id == id) {
            f.here = paths;
            for (mime, fd) in std::mem::take(&mut f.waiting) {
                if why.is_none() {
                    give_files(&f.here, &mime, fd);
                }
            }
        }
        match why.as_deref() {
            None | Some("cancelled") => {}
            Some("full") => self.show_text_notice(tr!("Não há espaço no disco para colar").into()),
            Some("source") => self.show_text_notice(tr!("O que foi copiado não está mais no outro computador").into()),
            Some(_) => self.show_text_notice(tr!("Não foi possível trazer os arquivos do outro computador").into()),
        }
    }

    /// While the input goes from one to the other, and only then: sees that all is well.
    fn nearby_watch(&mut self) {
        let _ = self.loop_handle.insert_source(Timer::from_duration(BEAT), |_, _, data| {
            let st = &mut data.state;
            let (heard, away) = match &st.nearby.mode {
                Mode::Here => return TimeoutAction::Drop,
                Mode::There { heard, .. } => (*heard, true),
                Mode::Guest { heard, .. } => (*heard, false),
            };
            if heard.elapsed() > SILENCE {
                tracing::warn!("aparelhos por perto: o glove-nearby não respondeu; a entrada volta");
                st.nearby_end();
                return TimeoutAction::Drop;
            }
            // This one was locked with the arrow away (the lid, the time without use).
            if away && st.locked() {
                st.nearby.say(&Say::Home);
                st.nearby_home(None, None);
                return TimeoutAction::Drop;
            }
            TimeoutAction::ToDuration(BEAT)
        });
    }

    /// The mouse moved by `d` from `from`, and `got` is the nearest place in the monitors. True: the
    /// arrow went to the other computer (or back to it).
    pub fn nearby_push(&mut self, from: Point<f64, Logical>, d: Point<f64, Logical>, got: Point<f64, Logical>) -> bool {
        // The arrow of another computer is here, and it is its mouse that moves. The mouse of
        // this one goes where it always does, also then.
        let back = self.nearby.guest() && self.nearby.remote;
        if self.nearby.away() || (!back && self.nearby.around.iter().all(Option::is_none)) {
            return false;
        }
        let to = beyond(from + d, got).filter(|(side, _)| match &self.nearby.mode {
            _ if self.nearby.still.contains(side) => false,
            Mode::Guest { side: from, .. } if back => from == side,
            _ => self.nearby.around[*side as usize].is_some(),
        });
        let at = to.and_then(|(side, _)| along(side, got, self.output_rect_at(got)?));
        // (Not whether the pointer is grabbed: an open menu grabs it, and is no reason to stay.)
        let held = !self.nearby.buttons.is_empty() || matches!(&self.nearby.mode, Mode::Guest { down, .. } if down.iter().any(|d| matches!(d, Input::Button(_))));
        let not_now = held || self.pointer_constrained() || self.greeter || self.region.is_some() || (self.locked() && !self.nearby.guest());
        if not_now || (to.is_some() && at.is_none()) {
            self.nearby.push = Push::default();
            return false;
        }
        if !self.nearby.push.add(to, d, Instant::now(), self.nearby.force) {
            return false;
        }
        let (Some((side, _)), Some(at)) = (to, at) else { return false };
        if self.nearby.guest() {
            self.nearby_out();
        }
        if !back {
            self.nearby_cross(side, at);
        }
        true
    }

    /// The shortcut of one of the computers around, with this key going down. What is down is what
    /// the hand has down, wherever the arrow is.
    fn nearby_shortcut(&mut self, code: u32) -> Option<Shortcut> {
        if self.nearby.keys.is_empty() {
            return None;
        }
        let keyboard = self.seat.get_keyboard()?;
        let mut down: Vec<u32> = match &self.nearby.mode {
            Mode::There { held, .. } => held.iter().filter_map(|h| h.what.key()).collect(),
            _ => keyboard.pressed_keys().into_iter().map(|c| c.raw()).chain(self.nearby.swallow.iter().filter_map(|w| w.key())).collect(),
        };
        down.retain(|c| *c != code);
        let (name, down) = keyboard.with_xkb_state(self, |ctx| {
            let xkb = ctx.xkb().lock().unwrap();
            // The key without the others, as the shortcuts of Glove are written.
            let name = |c: u32| {
                let syms = |l| xkb.raw_syms_for_key_in_layout(c.into(), l).first().copied();
                let now = syms(xkb.active_layout());
                let latin = |s: &smithay::input::keyboard::Keysym| s.key_char().is_none_or(|c| c.is_ascii());
                let sym = now.filter(latin).or_else(|| xkb.layouts().filter_map(syms).find(latin)).or(now);
                sym.map(|s| smithay::input::keyboard::xkb::keysym_get_name(s).to_lowercase()).unwrap_or_default()
            };
            (name(code), down.iter().map(|c| name(*c)).collect::<Vec<_>>())
        });
        shortcut_of(&self.nearby.keys, &name, &down).cloned()
    }

    /// Whether the shortcut of another computer can take the arrow from here now.
    fn nearby_may_go(&self) -> bool {
        self.nearby.buttons.is_empty() && !self.locked() && !self.greeter && !self.startup_covering() && !self.ending_screen_shown() && self.region.is_none() && !self.keys_inhibited()
    }

    /// The arrow goes by the shortcut, from where it is.
    fn nearby_go(&mut self, s: Shortcut) {
        if self.nearby.around[s.side as usize].is_none() {
            self.show_text_notice(tr!("“{}” não está por perto agora", s.name));
            return;
        }
        let p = self.pointer_pos;
        let at = self.nearby_place(s.side);
        // (A game holding the mouse gives it back, as with Super+Esc.)
        self.release_pointer_constraint();
        if self.nearby.guest() {
            self.nearby_out();
        }
        self.nearby_cross(s.side, at);
        self.nearby.spot = Some(p);
    }

    /// At what height of that edge the arrow is, from 0 to 1.
    fn nearby_place(&self, side: Side) -> f64 {
        self.output_rect_at(self.pointer_pos).map_or(0.5, |g| {
            let (v, len) = down_the_edge(side, self.pointer_pos, g);
            (v / len.max(1.0)).clamp(0.0, 1.0)
        })
    }

    /// The arrow of the other computer goes back to it.
    fn nearby_out(&mut self) {
        let Mode::Guest { side, .. } = &self.nearby.mode else { return };
        let at = self.nearby_place(*side);
        self.nearby.say(&Say::Out { at });
        self.nearby.remote = false;
        self.nearby_leave();
    }

    /// The mouse moved with the arrow on the other computer. True: it was for there.
    pub fn nearby_motion(&mut self, d: Point<f64, Logical>) -> bool {
        if !self.nearby.away() {
            return false;
        }
        self.note_input();
        self.nearby.say(&Say::Motion { x: d.x, y: d.y });
        self.nearby.walk += d;
        if let (Some(a), Some((area, ..))) = (&mut self.nearby.arrow, self.nearby.from) {
            a.walked(d, self.nearby.room.unwrap_or(area.size));
            self.dirty = true;
        }
        true
    }

    pub fn nearby_scroll(&mut self, s: &Scroll) -> bool {
        if !self.nearby.away() {
            return false;
        }
        self.note_input();
        self.nearby.say(&Say::Scroll(s));
        true
    }

    pub fn nearby_button(&mut self, code: u32, state: ButtonState) -> bool {
        self.nearby_input(Input::Button(code), state == ButtonState::Pressed)
    }

    pub fn nearby_key(&mut self, code: u32, state: KeyState) -> bool {
        self.nearby_input(Input::Key(code), state == KeyState::Pressed)
    }

    /// A key or a button of this computer. True: it is not for the apps here.
    fn nearby_input(&mut self, what: Input, down: bool) -> bool {
        if self.nearby.remote {
            // The shortcut of this computer, typed from the other one: it goes back there.
            if let (true, Input::Key(c)) = (down, what)
                && let Some(s) = self.nearby_shortcut(c)
                && let Mode::Guest { side, down, .. } = &mut self.nearby.mode
                && s.side == *side
            {
                // (This key was not given to the apps here.)
                down.retain(|d| *d != what);
                self.nearby_out();
                return true;
            }
            return false;
        }
        let go = what.key().filter(|_| down).and_then(|c| self.nearby_shortcut(c));
        if let Input::Button(b) = what {
            self.nearby.buttons.retain(|o| *o != b);
            if down {
                self.nearby.buttons.push(b);
            }
        }
        // Super+Esc with the arrow of another computer here: it goes away.
        if down && what == Input::Key(ESC) && self.nearby.guest() && self.seat.get_keyboard().is_some_and(|k| k.pressed_keys().iter().any(|c| SUPER.contains(&c.raw()))) {
            self.nearby_leave();
            self.nearby.say(&Say::Refuse { why: Why::Busy });
            self.nearby.swallow.push(what);
            return true;
        }
        let Mode::There { held, side, .. } = &mut self.nearby.mode else {
            if let Some(s) = go.filter(|_| self.nearby_may_go()) {
                self.note_input();
                // Its release is not for the apps, here or there.
                self.nearby.swallow.retain(|s| *s != what);
                self.nearby.swallow.push(what);
                self.nearby_go(s);
                return true;
            }
            let was = self.nearby.swallow.contains(&what);
            self.nearby.swallow.retain(|s| *s != what);
            return was && !down;
        };
        let logo = held.iter().any(|h| matches!(h.what, Input::Key(c) if SUPER.contains(&c)));
        let known = held.iter().find(|h| h.what == what).copied();
        held.retain(|h| h.what != what);
        // Its shortcut again, or the one of another computer.
        let other = go.as_ref().is_some_and(|s| s.side != *side);
        let back = go.is_some() || down && logo && what == Input::Key(ESC);
        if down {
            held.push(Held { what, sent: !back });
        }
        self.note_input();
        if back {
            self.nearby.say(&Say::Home);
            self.nearby_home(None, None);
            if let Some(s) = go.filter(|_| other && self.nearby_may_go()) {
                self.nearby_go(s);
            }
            return true;
        }
        // The release of what was down before going there says nothing to the other one.
        if down || known.is_some_and(|h| h.sent) {
            self.nearby.say(&match what {
                Input::Key(code) => Say::Key { code, down },
                Input::Button(code) => Say::Button { code, down },
            });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_goes_and_a_touch_stays() {
        let t = Instant::now();
        // A mouse against the right edge that walks `speed` points a second, `slant` degrees along
        // the edge, `hz` times a second, in whole steps; after how many ms it goes.
        let pushed = |force: f64, speed: f64, slant: f64, hz: u64| {
            let (vy, vx) = (slant.to_radians().sin() * speed, slant.to_radians().cos() * speed);
            let (mut p, mut x, mut y) = (Push::default(), 0.0, 0.0);
            (1..=hz * 3).find_map(|k| {
                (x, y) = (x + vx / hz as f64, y + vy / hz as f64);
                let d: Point<f64, Logical> = (f64::trunc(x), f64::trunc(y)).into();
                (x, y) = (x - d.x, y - d.y);
                let to = (d.x > 0.0).then_some((Side::Right, d.x));
                (d.x != 0.0 || d.y != 0.0).then(|| p.add(to, d, t + Duration::from_micros(k * 1_000_000 / hz), force)).filter(|c| *c).map(|_| k * 1000 / hz)
            })
        };
        let push = |speed, slant, hz| pushed(PUSH, speed, slant, hz);
        for hz in [125, 1000] {
            // The more force it asks, the later it goes; and with the most it still goes.
            let when = [PUSH_LEAST, PUSH, PUSH_MOST].map(|f| pushed(f, 600.0, 20.0, hz).unwrap());
            assert!(when[0] < when[1] && when[1] < when[2] && when[2] < 500, "{hz} {when:?}");
            for slant in [0.0, 30.0, 45.0] {
                assert!(push(1500.0, slant, hz).is_some_and(|ms| ms < 90), "{hz} {slant}");
                assert!(push(400.0, slant, hz).is_some_and(|ms| ms < 500), "{hz} {slant}");
                assert!(push(200.0, slant, hz).is_some_and(|ms| ms < 1800), "{hz} {slant}");
            }
            // Slowly, but on purpose.
            assert!(push(120.0, 0.0, hz).is_some_and(|ms| ms < 1300));
            // Only leaning on it, and along it.
            assert_eq!((push(50.0, 0.0, hz), push(800.0, 82.0, hz)), (None, None));
        }
    }

    #[test]
    fn a_push_forgets_and_forgives() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let r = |by| Some((Side::Right, by));
        let d = |x: f64| Point::<f64, Logical>::from((x, 0.0));
        // The hand trembles back a point, or the step ends inside the last point of the monitor.
        let mut p = Push::default();
        assert!(!p.add(r(30.0), d(30.0), ms(0), 40.0) && !p.add(None, d(-1.0), ms(1), 40.0) && !p.add(None, d(0.5), ms(2), 40.0) && p.add(r(15.0), d(15.0), ms(3), 40.0));
        // It really came back inside; another side; a pause.
        for (to, by, at) in [(None, d(-20.0), 1), (Some((Side::Top, 1.0)), (0.0, -1.0).into(), 1), (r(1.0), d(1.0), 400)] {
            let mut p = Push::default();
            assert!(!p.add(r(39.0), d(39.0), ms(0), 40.0) && !p.add(to, by, ms(at), 40.0) && !p.add(r(20.0), d(20.0), ms(at + 1), 40.0));
        }
    }

    #[test]
    fn a_shortcut_is_exactly_its_keys() {
        let all = [Shortcut { side: Side::Right, keys: "Super+F1".into(), name: "Xeon".into() }, Shortcut { side: Side::Left, keys: "Ctrl+Alt+Right".into(), name: "Sala".into() }];
        let of = |name: &str, down: &[&str]| shortcut_of(&all, name, &down.iter().map(|d| d.to_string()).collect::<Vec<_>>()).map(|s| s.side);
        assert_eq!(of("f1", &["super_l"]), Some(Side::Right));
        assert_eq!(of("right", &["alt_l", "control_r"]), Some(Side::Left));
        assert_eq!((of("f1", &[]), of("f1", &["super_l", "shift_l"]), of("f2", &["super_l"]), of("right", &["alt_l"])), (None, None, None, None));
    }

    #[test]
    fn the_side_and_the_place_in_the_edge() {
        let g = Rectangle::new((0, 0).into(), (1000, 500).into());
        assert_eq!(beyond((1010.0, 251.0).into(), (999.0, 250.0).into()), Some((Side::Right, 11.0)));
        assert_eq!(beyond((400.0, -7.0).into(), (400.0, 0.0).into()), Some((Side::Top, 7.0)));
        assert_eq!(beyond((400.0, 7.0).into(), (400.0, 7.0).into()), None);
        assert_eq!(along(Side::Right, (999.0, 250.0).into(), g), Some(0.5));
        assert_eq!(along(Side::Right, (999.0, 10.0).into(), g), None);
        assert_eq!(along(Side::Bottom, (990.0, 499.0).into(), g), None);
    }

    #[test]
    fn it_comes_in_by_the_monitor_of_that_side() {
        let m = [Rectangle::new((0, 0).into(), (1000, 500).into()), Rectangle::new((1000, 100).into(), (800, 600).into())];
        let p = |s, at| edge_point(s, at, &m).map(|p| (p.x, p.y)).unwrap();
        assert_eq!(p(Side::Left, 0.0), (1.0, 0.0));
        assert_eq!(p(Side::Right, 1.0), (1798.0, 699.0));
        assert_eq!(p(Side::Right, 9.0), (1798.0, 699.0));
        assert_eq!(p(Side::Top, 0.0), (0.0, 1.0));
        assert!(p(Side::Left, f64::NAN).1.is_finite());
        assert!(edge_point(Side::Left, 0.5, &[]).is_none());
    }

    #[test]
    fn what_was_copied_comes_whole_or_not_at_all() {
        let p = |m: &str, len| Piece { mime: m.into(), len };
        let got = pieces(&[p(TEXT_TYPES[0], 3), p("image/png", 2), p("x-other", 1)], b"abcPN!").unwrap();
        assert_eq!(got.len(), TEXT_TYPES.len() + 1);
        assert_eq!((got[0].1.as_slice(), got.last().unwrap().1.as_slice()), (&b"abc"[..], &b"PN"[..]));
        assert!(pieces(&[p("text/html", 9)], b"abc").is_none() && pieces(&[p("text/html", 1)], b"abc").is_none() && pieces(&[], b"").is_none());
        assert!(matches!(serde_json::from_str::<Order>(r#"{"do":"clip","side":"left","id":7,"data":[],"files":1,"names":["Pasta"]}"#), Ok(Order::Clip { id: 7, files: 1, .. })));
        assert!(matches!(serde_json::from_str::<Order>(r#"{"do":"fetched","id":7,"why":"full"}"#), Ok(Order::Fetched { why: Some(_), .. })));
    }

    #[test]
    fn the_lines_are_the_ones_of_glove_nearby() {
        let o = |l: &str| serde_json::from_str::<Order>(l).unwrap();
        assert!(matches!(o(r#"{"do":"edges","right":"Xeon"}"#), Order::Edges { left: None, right: Some(_), locked: false, .. }));
        assert!(matches!(o(r#"{"do":"edges","push":90,"still":["left"],"keys":[{"side":"left","keys":"Super+F1","name":"A"}]}"#), Order::Edges { push: 90.0, still, keys, .. } if still == [Side::Left] && keys.len() == 1));
        // From before there was a choice.
        assert!(matches!(o(r#"{"do":"edges"}"#), Order::Edges { push: PUSH, still, keys, .. } if still.is_empty() && keys.is_empty()));
        assert!(matches!(o(r#"{"do":"enter","side":"left","at":0.5}"#), Order::Enter { side: Side::Left, .. }));
        assert!(matches!(o(r#"{"do":"home","why":"locked"}"#), Order::Home { at: None, why: Some(Why::Locked) }));
        let s = Scroll { wheel: true, by: [0.0, 15.0], v120: [None, Some(120)], ..Scroll::default() };
        let l = serde_json::to_string(&Say::Scroll(&s)).unwrap();
        assert!(matches!(o(&l), Order::Scroll(r) if r == s));
        assert_eq!(serde_json::to_string(&Say::Cross { side: Side::Right, at: 0.5, w: 1920, h: 1080, scale: 1.0, arrow: true }).unwrap(), r#"{"do":"cross","side":"right","at":0.5,"w":1920,"h":1080,"scale":1.0,"arrow":true}"#);
        let r = Report { at: [1.5, 2.0], walk: [3.0, 4.0], look: Some(crate::far_arrow::Look::Named { name: "text".into() }) };
        let l = serde_json::to_string(&Say::Arrow(r.clone())).unwrap();
        assert_eq!(l, r#"{"do":"arrow","at":[1.5,2.0],"walk":[3.0,4.0],"look":{"is":"named","name":"text"}}"#);
        assert!(matches!(o(&l), Order::Arrow(b) if b == r));
        assert!(matches!(o(r#"{"do":"drawn"}"#), Order::Drawn));
        assert!(matches!(o(r#"{"do":"room","w":1920.0,"h":1080.0}"#), Order::Room { w: 1920.0, h: 1080.0 }));
        assert!(matches!(o(r#"{"do":"enter","side":"left","at":0.5}"#), Order::Enter { show: false, .. }));
        assert!(matches!(o(r#"{"do":"unseen"}"#), Order::Unseen));
    }
}
