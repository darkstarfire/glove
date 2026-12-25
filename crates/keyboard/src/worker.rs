//! The keyboards in a thread of their own: they take their time to answer, and the window
//! must not wait. Commands go in, events come out, and a descriptor wakes the window up.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::boot::{self, Disk, Failed};
use crate::lights::Lights;
use crate::profile::{uid_text, Profile, EXTENSION};
use crate::protocol::{Change, Keyboard, State, UNLOCK_POLL};
use crate::sim::Sim;
use crate::transport::{find, Device, HidRaw, Msg, Transport};
use crate::uf2::Image;
use crate::{Error, Result};

/// How often to look for keyboards put in or taken out.
const LOOK: Duration = Duration::from_millis(700);
/// How many times to open one that does not answer (it may be starting).
const OPEN_TRIES: u8 = 4;
/// How often to ask for the keys pressed, and how long without any ends the test: open, the
/// keyboard tells what is typed to any program of the user.
const TEST_POLL: Duration = Duration::from_millis(12);
const TEST_IDLE: Duration = Duration::from_secs(120);
/// The most to wait, on leaving, for the keyboard to be locked again.
const LEAVE: Duration = Duration::from_millis(1500);
/// The same with a firmware being written: half of one is a keyboard that does not work.
const LEAVE_WRITING: Duration = Duration::from_secs(60);
/// How long the keyboard has to come back after a firmware is written.
const COME_BACK: Duration = Duration::from_secs(30);
/// How often to look for the writing disk.
const LOOK_DISK: Duration = Duration::from_millis(300);

enum Cmd {
    Apply { id: String, changes: Vec<Change> },
    /// Lights to be seen while they are chosen, not kept.
    Show { id: String, lights: Lights },
    /// Tells the keys pressed until `Cancel`.
    Test { id: String },
    /// Reads the keyboard again and keeps a copy of it, checked, in a folder.
    Copy { id: String, folder: PathBuf },
    /// Writes a firmware to the first writing disk that shows up from now on.
    Arm { image: Arc<Image>, uid: Option<u64> },
    /// Gives up a firmware not yet being written.
    Disarm,
    /// Gives up waiting for the keys of the unlock, or ends the test.
    Cancel,
}

#[derive(Clone, Debug)]
pub enum Event {
    /// A keyboard was read (or could not be).
    Found(Device, std::result::Result<State, Error>),
    Lost(String),
    /// The changes: how many were made, the state now and what stopped them.
    Applied { id: String, done: usize, total: usize, state: State, error: Option<Error> },
    /// While many are made.
    Progress { id: String, done: usize, total: usize },
    /// Waiting for the keys of the unlock to be held: how much is missing, of how much.
    Unlocking { id: String, left: u8, total: u8 },
    /// In the test: the keys pressed now (row, column).
    Pressed { id: String, keys: Vec<(u8, u8)> },
    /// The test is over, and the keyboard locked again.
    Tested { id: String, state: State, error: Option<Error> },
    /// The copy made when a keyboard is seen for the first time could not be saved.
    BackupFailed(String),
    /// The copy asked for: the file, or why there is none.
    Copied { id: String, result: std::result::Result<PathBuf, CopyError> },
    /// How many keyboards are in the writing mode.
    Disks(usize),
    Flash(Flash),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyError {
    /// The keyboard could not be read.
    Keyboard(Error),
    File(String),
}

/// The writing of a firmware, step by step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Flash {
    /// Nothing written yet: how many disks were there before, which are not used, and how
    /// many came since. It goes on when there is a single one, and it is new.
    Waiting { old: usize, new: usize },
    Writing { done: usize, total: usize },
    /// Everything was sent; the keyboard has to come back.
    Written,
    /// It came back and answered.
    Back { id: String },
    NotBack,
    Failed(Failed),
}

pub struct Worker {
    /// `None` only while leaving.
    cmds: Option<Sender<Cmd>>,
    events: Receiver<Event>,
    wake: Arc<OwnedFd>,
    writing: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl Drop for Worker {
    /// A keyboard open for a test or a change is not left like that.
    fn drop(&mut self) {
        self.cmds = None;
        let start = Instant::now();
        while !self.thread.is_finished() && start.elapsed() < if self.writing.load(Ordering::Relaxed) { LEAVE_WRITING } else { LEAVE } {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

enum Any {
    Real(HidRaw),
    Fake(Sim),
}

impl Transport for Any {
    fn exchange(&mut self, m: &Msg, t: Duration) -> Result<Msg> {
        match self {
            Any::Real(d) => d.exchange(m, t),
            Any::Fake(s) => s.exchange(m, t),
        }
    }
}

/// Where the keyboards come from.
trait Source: Send + 'static {
    fn find(&mut self) -> Vec<Device>;
    fn open(&mut self, d: &Device) -> Result<Any>;
    fn disks(&mut self) -> Vec<Disk>;
    /// A firmware is waiting for a disk.
    fn asked(&mut self) {}
    fn write(&mut self, d: &Disk, image: &[u8], progress: &mut dyn FnMut(usize)) -> std::result::Result<(), Failed>;
}

struct System;

impl Source for System {
    fn find(&mut self) -> Vec<Device> {
        find()
    }
    fn open(&mut self, d: &Device) -> Result<Any> {
        HidRaw::open(&d.path).map(Any::Real)
    }
    fn disks(&mut self) -> Vec<Disk> {
        boot::find()
    }
    fn write(&mut self, d: &Disk, image: &[u8], progress: &mut dyn FnMut(usize)) -> std::result::Result<(), Failed> {
        boot::write(d, image, progress)
    }
}

struct Fake(Sim);

impl Source for Fake {
    fn find(&mut self) -> Vec<Device> {
        // As in the system, another place each time it comes back.
        let (gone, times) = self.0.with(|f| (f.gone, f.boot.written.len()));
        if gone {
            return Vec::new();
        }
        vec![Device { path: "/dev/null".into(), id: format!("fake{times}"), name: "silakka54".into() }]
    }
    fn open(&mut self, _: &Device) -> Result<Any> {
        Ok(Any::Fake(self.0.clone()))
    }
    fn disks(&mut self) -> Vec<Disk> {
        self.0.with(|f| {
            if f.boot.auto && f.boot.asked.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
                f.boot.asked = None;
                f.gone = true;
                f.boot.disks = vec!["fake".into()];
            }
            f.boot.disks.iter().map(|d| Disk { id: d.clone(), dev: d.clone(), number: (0, 0) }).collect()
        })
    }
    fn asked(&mut self) {
        self.0.with(|f| f.boot.asked = Some(Instant::now()));
    }
    fn write(&mut self, d: &Disk, image: &[u8], progress: &mut dyn FnMut(usize)) -> std::result::Result<(), Failed> {
        let (cut, slow) = self.0.with(|f| (f.boot.cut.take(), f.boot.slow));
        let end = cut.unwrap_or(image.len());
        for done in (0..end).step_by(4096).skip(1).chain([end]) {
            std::thread::sleep(slow);
            progress(done);
        }
        self.0.with(|f| {
            f.boot.written.push((d.dev.clone(), image[..end].to_vec()));
            f.boot.disks.retain(|x| *x != d.dev);
            f.gone = f.boot.dead || cut.is_some();
        });
        if cut.is_some() { Err(Failed::Cut("cut".into())) } else { Ok(()) }
    }
}

impl Worker {
    /// `backups`: the folder of the copies made when a keyboard is seen for the first time.
    pub fn start(backups: Option<PathBuf>) -> std::io::Result<Self> {
        if std::env::var_os("GLOVE_FAKE_KEYBOARD").is_some() {
            let sim = Sim::new();
            sim.with(|f| {
                f.holding = true;
                (f.boot.auto, f.boot.slow) = (true, Duration::from_millis(40));
            });
            return Self::fake(sim, None);
        }
        Self::run(System, backups)
    }

    /// With a keyboard that does not exist.
    pub fn fake(sim: Sim, backups: Option<PathBuf>) -> std::io::Result<Self> {
        Self::run(Fake(sim), backups)
    }

    fn run(source: impl Source, backups: Option<PathBuf>) -> std::io::Result<Self> {
        let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let wake = Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
        let (cmds, rx) = std::sync::mpsc::channel();
        let (tx, events) = std::sync::mpsc::channel();
        let out = Out { tx, wake: wake.clone() };
        let writing = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new().name("keyboards".into()).spawn({
            let writing = writing.clone();
            move || work(source, rx, out, backups, &writing)
        })?;
        Ok(Self { cmds: Some(cmds), events, wake, writing, thread })
    }

    /// Readable when there are events.
    pub fn fd(&self) -> RawFd {
        self.wake.as_raw_fd()
    }

    pub fn events(&self) -> Vec<Event> {
        let mut n = 0u64;
        unsafe { libc::read(self.fd(), (&raw mut n).cast(), 8) };
        self.events.try_iter().collect()
    }

    pub fn apply(&self, id: &str, changes: Vec<Change>) {
        self.send(Cmd::Apply { id: id.into(), changes });
    }

    fn send(&self, c: Cmd) {
        if let Some(s) = &self.cmds {
            let _ = s.send(c);
        }
    }

    /// Lights to be seen now; `apply` keeps them.
    pub fn show(&self, id: &str, lights: Lights) {
        self.send(Cmd::Show { id: id.into(), lights });
    }

    /// Unlocks the keyboard and tells the keys pressed until `cancel`.
    pub fn test(&self, id: &str) {
        self.send(Cmd::Test { id: id.into() });
    }

    /// Reads the keyboard again and saves what is in it, without writing over another copy.
    pub fn copy(&self, id: &str, folder: PathBuf) {
        self.send(Cmd::Copy { id: id.into(), folder });
    }

    /// Writes `image` to the writing disk that shows up from now on, only once. `uid`: the
    /// number of the keyboard it is for, to know it when it comes back.
    pub fn arm(&self, image: Arc<Image>, uid: Option<u64>) {
        self.send(Cmd::Arm { image, uid });
    }

    pub fn disarm(&self) {
        self.send(Cmd::Disarm);
    }

    /// Gives up the unlock being waited for (the changes are not made), or ends the test.
    pub fn cancel(&self) {
        self.send(Cmd::Cancel);
    }
}

struct Out {
    tx: Sender<Event>,
    wake: Arc<OwnedFd>,
}

impl Out {
    fn send(&self, e: Event) {
        let _ = self.tx.send(e);
        let one = 1u64;
        unsafe { libc::write(self.wake.as_raw_fd(), (&raw const one).cast(), 8) };
    }
}

struct Open {
    dev: Device,
    keyboard: Option<Keyboard<Any>>,
    tries: u8,
}

/// A firmware on its way.
struct Flashing {
    image: Arc<Image>,
    uid: Option<u64>,
    /// The disks that were there before it was asked for.
    old: Vec<Disk>,
    told: Option<Flash>,
    /// Everything was sent, and when.
    written: Option<Instant>,
}

impl Flashing {
    /// Is this the keyboard that was written? By the number it had, or the one in the file.
    fn is(&self, s: &State) -> bool {
        self.uid == Some(s.uid) || self.image.is_for(s.uid)
    }
}

/// Looks for the disk and writes to it. False: nothing more to do.
fn flash(f: &mut Flashing, source: &mut impl Source, disks: &[Disk], out: &Out, writing: &AtomicBool) -> bool {
    if let Some(t) = f.written {
        if t.elapsed() > COME_BACK {
            out.send(Event::Flash(Flash::NotBack));
            return false;
        }
        return true;
    }
    f.old.retain(|d| disks.contains(d));
    // Only when there is no doubt about which one.
    if let [d] = disks
        && f.old.is_empty()
    {
        let image = f.image.clone();
        let total = image.bytes().len();
        writing.store(true, Ordering::Relaxed);
        out.send(Event::Flash(Flash::Writing { done: 0, total }));
        let r = source.write(d, image.bytes(), &mut |done| out.send(Event::Flash(Flash::Writing { done, total })));
        writing.store(false, Ordering::Relaxed);
        out.send(Event::Flash(match &r {
            Ok(()) => Flash::Written,
            Err(e) => Flash::Failed(e.clone()),
        }));
        f.written = Some(Instant::now());
        return r.is_ok();
    }
    let now = Flash::Waiting { old: f.old.len(), new: disks.len() - f.old.len() };
    if f.told.as_ref() != Some(&now) {
        out.send(Event::Flash(now.clone()));
        f.told = Some(now);
    }
    true
}

/// A copy of the keyboard as it is now, read back and compared.
fn safe_copy(s: &State, name: &str, folder: &std::path::Path) -> std::result::Result<PathBuf, CopyError> {
    let err = |e: String| CopyError::File(e);
    std::fs::create_dir_all(folder).map_err(|e| err(e.to_string()))?;
    let path = (1..).map(|n| folder.join(format!("{}-before-firmware-{n}.{EXTENSION}", uid_text(s.uid)))).find(|p| !p.exists()).unwrap_or_default();
    Profile::of(s, name).save(&path).map_err(|e| err(e.to_string()))?;
    let plan = Profile::load(&path).map_err(|e| err(format!("{e:?}")))?.plan(s);
    if plan.changes.is_empty() && plan.skipped == 0 { Ok(path) } else { Err(err("not the same".into())) }
}

fn work(mut source: impl Source, cmds: Receiver<Cmd>, out: Out, backups: Option<PathBuf>, writing: &AtomicBool) {
    let mut open: Vec<Open> = Vec::new();
    let mut disks: Vec<Disk> = Vec::new();
    let mut flashing: Option<Flashing> = None;
    loop {
        let here = source.disks();
        if here != disks {
            out.send(Event::Disks(here.len()));
        }
        disks = here;
        if let Some(f) = &mut flashing
            && !flash(f, &mut source, &disks, &out, writing)
        {
            flashing = None;
        }
        let now = source.find();
        open.retain(|o| {
            let here = now.contains(&o.dev);
            if !here {
                out.send(Event::Lost(o.dev.id.clone()));
            }
            here
        });
        for dev in now {
            let i = open.iter().position(|o| o.dev == dev).unwrap_or_else(|| {
                open.push(Open { dev, keyboard: None, tries: 0 });
                open.len() - 1
            });
            let o = &mut open[i];
            if o.keyboard.is_some() || o.tries >= OPEN_TRIES {
                continue;
            }
            o.tries += 1;
            match source.open(&o.dev).and_then(Keyboard::open) {
                Ok(k) => {
                    // Before anything can be changed.
                    if let Some(e) = backups.as_deref().and_then(|b| first_copy(b, &k.state, &o.dev.name).err()) {
                        out.send(Event::BackupFailed(e.to_string()));
                    }
                    out.send(Event::Found(o.dev.clone(), Ok(k.state.clone())));
                    if flashing.as_ref().is_some_and(|f| f.written.is_some() && f.is(&k.state)) {
                        flashing = None;
                        out.send(Event::Flash(Flash::Back { id: o.dev.id.clone() }));
                    }
                    o.keyboard = Some(k);
                }
                // Not this kind of keyboard: no use trying again.
                Err(e @ Error::NotCompatible) => {
                    o.tries = OPEN_TRIES;
                    out.send(Event::Found(o.dev.clone(), Err(e)));
                }
                Err(e) if o.tries == OPEN_TRIES => out.send(Event::Found(o.dev.clone(), Err(e))),
                Err(_) => {}
            }
        }
        match cmds.recv_timeout(if flashing.is_some() { LOOK_DISK } else { LOOK }) {
            Ok(Cmd::Apply { id, changes }) => {
                let Some(o) = open.iter_mut().find(|o| o.dev.id == id) else { continue };
                let Some(k) = o.keyboard.as_mut() else { continue };
                let total = changes.len();
                let mut done = 0;
                let (opened, mut error) = match unlock(k, &id, changes.iter().any(Change::needs_unlock), &cmds, &out) {
                    Ok(o) => (o, None),
                    Err(e) => (false, Some(e)),
                };
                for c in changes {
                    if error.is_some() {
                        break;
                    }
                    if let Err(e) = k.apply(c) {
                        error = Some(e);
                        break;
                    }
                    done += 1;
                    if done % 16 == 0 && done < total {
                        out.send(Event::Progress { id: id.clone(), done, total });
                    }
                }
                // Never left open; without the keyboard there is nothing to close.
                if opened {
                    let _ = k.lock();
                }
                let state = k.state.clone();
                // Taken out or silent: it is read again from the start when it answers.
                if matches!(error, Some(Error::Gone | Error::Timeout | Error::Io(_))) {
                    o.keyboard = None;
                    o.tries = 0;
                }
                out.send(Event::Applied { id, done, total, state, error });
            }
            Ok(Cmd::Show { id, lights }) => {
                // A failure shows up in the change that keeps them.
                if let Some(k) = open.iter_mut().find(|o| o.dev.id == id).and_then(|o| o.keyboard.as_mut()) {
                    let _ = k.show_lights(&lights);
                }
            }
            Ok(Cmd::Test { id }) => {
                let Some(o) = open.iter_mut().find(|o| o.dev.id == id) else { continue };
                let Some(k) = o.keyboard.as_mut() else { continue };
                let error = match unlock(k, &id, true, &cmds, &out) {
                    Ok(opened) => {
                        let r = test(k, &id, &cmds, &out);
                        if opened {
                            let _ = k.lock();
                        }
                        r.err()
                    }
                    Err(e) => Some(e),
                };
                let state = k.state.clone();
                if matches!(error, Some(Error::Gone | Error::Timeout | Error::Io(_))) {
                    o.keyboard = None;
                    o.tries = 0;
                }
                out.send(Event::Tested { id, state, error });
            }
            Ok(Cmd::Copy { id, folder }) => {
                let Some(o) = open.iter_mut().find(|o| o.dev.id == id) else {
                    out.send(Event::Copied { id, result: Err(CopyError::Keyboard(Error::Gone)) });
                    continue;
                };
                // What is known here may be old: another program may have changed it.
                o.keyboard = None;
                let result = match source.open(&o.dev).and_then(Keyboard::open) {
                    Ok(k) => {
                        let r = safe_copy(&k.state, &o.dev.name, &folder);
                        o.keyboard = Some(k);
                        r
                    }
                    Err(e) => {
                        o.tries = 0;
                        Err(CopyError::Keyboard(e))
                    }
                };
                out.send(Event::Copied { id, result });
            }
            Ok(Cmd::Arm { image, uid }) => {
                flashing = Some(Flashing { image, uid, old: source.disks(), told: None, written: None });
                source.asked();
            }
            Ok(Cmd::Disarm) => flashing = None,
            Ok(Cmd::Cancel) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Tells the keys pressed, each time they change.
fn test(k: &mut Keyboard<Any>, id: &str, cmds: &Receiver<Cmd>, out: &Out) -> Result<()> {
    let mut last = None;
    let mut since = Instant::now();
    while since.elapsed() < TEST_IDLE {
        let keys = k.pressed()?;
        if last.as_ref() != Some(&keys) {
            last = Some(keys.clone());
            since = Instant::now();
            out.send(Event::Pressed { id: id.into(), keys });
        }
        if let Ok(Cmd::Cancel) | Err(RecvTimeoutError::Disconnected) = cmds.recv_timeout(TEST_POLL) {
            break;
        }
    }
    Ok(())
}

/// Unlocks the keyboard when it is `needed`, with the keys held by the user. True:
/// it was locked and is not any more.
fn unlock(k: &mut Keyboard<Any>, id: &str, needed: bool, cmds: &Receiver<Cmd>, out: &Out) -> Result<bool> {
    let lock = k.lock_state()?;
    if !lock.waiting && (lock.unlocked || !needed) {
        return Ok(false);
    }
    k.unlock_start()?;
    let mut total = 0;
    loop {
        // A timeout is the right moment to ask again.
        match cmds.recv_timeout(UNLOCK_POLL) {
            Ok(Cmd::Cancel) | Err(RecvTimeoutError::Disconnected) => return Err(Error::Cancelled),
            Ok(_) => continue,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let (open, left) = k.unlock_poll()?;
        if open {
            return Ok(true);
        }
        total = total.max(left);
        out.send(Event::Unlocking { id: id.into(), left, total });
    }
}

/// The copy of a keyboard seen for the first time (one for each model of firmware).
fn first_copy(folder: &std::path::Path, s: &State, name: &str) -> std::io::Result<()> {
    let path = folder.join(format!("{}.{EXTENSION}", uid_text(s.uid)));
    if path.exists() {
        // One made before the macros and the other entries were known gets them now.
        return match Profile::load(&path) {
            Ok(mut old) => {
                if old.complete(s) {
                    old.save(&path)?;
                }
                Ok(())
            }
            Err(_) => Ok(()),
        };
    }
    std::fs::create_dir_all(folder)?;
    Profile::of(s, name).save(&path)
}
