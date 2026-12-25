//! The keyboards in a thread of their own: they take their time to answer, and the window
//! must not wait. Commands go in, events come out, and a descriptor wakes the window up.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

use crate::profile::{uid_text, Profile, EXTENSION};
use crate::protocol::{Change, Keyboard, State};
use crate::sim::Sim;
use crate::transport::{find, Device, HidRaw, Msg, Transport};
use crate::{Error, Result};

/// How often to look for keyboards put in or taken out.
const LOOK: Duration = Duration::from_millis(700);
/// How many times to open one that does not answer (it may be starting).
const OPEN_TRIES: u8 = 4;

enum Cmd {
    Apply { id: String, changes: Vec<Change> },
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
    /// The copy made when a keyboard is seen for the first time could not be saved.
    BackupFailed(String),
}

pub struct Worker {
    cmds: Sender<Cmd>,
    events: Receiver<Event>,
    wake: Arc<OwnedFd>,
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
}

struct System;

impl Source for System {
    fn find(&mut self) -> Vec<Device> {
        find()
    }
    fn open(&mut self, d: &Device) -> Result<Any> {
        HidRaw::open(&d.path).map(Any::Real)
    }
}

struct Fake(Sim);

impl Source for Fake {
    fn find(&mut self) -> Vec<Device> {
        if self.0.with(|f| f.gone) {
            return Vec::new();
        }
        vec![Device { path: "/dev/null".into(), id: "fake".into(), name: "silakka54".into() }]
    }
    fn open(&mut self, _: &Device) -> Result<Any> {
        Ok(Any::Fake(self.0.clone()))
    }
}

impl Worker {
    /// `backups`: the folder of the copies made when a keyboard is seen for the first time.
    pub fn start(backups: Option<PathBuf>) -> std::io::Result<Self> {
        if std::env::var_os("GLOVE_FAKE_KEYBOARD").is_some() {
            return Self::fake(Sim::new(), None);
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
        std::thread::Builder::new().name("keyboards".into()).spawn(move || work(source, rx, out, backups))?;
        Ok(Self { cmds, events, wake })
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
        let _ = self.cmds.send(Cmd::Apply { id: id.into(), changes });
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

fn work(mut source: impl Source, cmds: Receiver<Cmd>, out: Out, backups: Option<PathBuf>) {
    let mut open: Vec<Open> = Vec::new();
    loop {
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
        match cmds.recv_timeout(LOOK) {
            Ok(Cmd::Apply { id, changes }) => {
                let Some(o) = open.iter_mut().find(|o| o.dev.id == id) else { continue };
                let Some(k) = o.keyboard.as_mut() else { continue };
                let total = changes.len();
                let (mut done, mut error) = (0, None);
                for c in changes {
                    if let Err(e) = k.apply(c) {
                        error = Some(e);
                        break;
                    }
                    done += 1;
                    if done % 16 == 0 && done < total {
                        out.send(Event::Progress { id: id.clone(), done, total });
                    }
                }
                let state = k.state.clone();
                // Taken out or silent: it is read again from the start when it answers.
                if matches!(error, Some(Error::Gone | Error::Timeout | Error::Io(_))) {
                    o.keyboard = None;
                    o.tries = 0;
                }
                out.send(Event::Applied { id, done, total, state, error });
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// The copy of a keyboard seen for the first time (one for each model of firmware).
fn first_copy(folder: &std::path::Path, s: &State, name: &str) -> std::io::Result<()> {
    let path = folder.join(format!("{}.{EXTENSION}", uid_text(s.uid)));
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(folder)?;
    Profile::of(s, name).save(&path)
}
