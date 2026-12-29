//! The fingerprint reader: what the screens of Glove ask fprintd (which reads, keeps and
//! compares the prints) and the drawing of a fingerprint they all show.
//!
//! What a window learns here is for the drawing, and for the Test: never to authorize. The
//! login, polkit and sudo authorize through PAM, in the process that has the power to.

pub mod draw;

use glove_config::tr;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, RecvTimeoutError},
    Arc, Mutex,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const SERVICE: &str = "net.reactivated.Fprint";
const DEVICE: &str = "net.reactivated.Fprint.Device";

/// The ten fingers, by the names fprintd gives them: the left hand from the little finger to
/// the thumb, then the right one from the thumb to the little finger (as the hands are seen).
pub const FINGERS: [&str; 10] = [
    "left-little-finger",
    "left-ring-finger",
    "left-middle-finger",
    "left-index-finger",
    "left-thumb",
    "right-thumb",
    "right-index-finger",
    "right-middle-finger",
    "right-ring-finger",
    "right-little-finger",
];

/// The name of a finger, for the person.
pub fn finger_name(id: &str) -> &str {
    match id {
        "left-little-finger" => tr!("Mínimo esquerdo"),
        "left-ring-finger" => tr!("Anelar esquerdo"),
        "left-middle-finger" => tr!("Médio esquerdo"),
        "left-index-finger" => tr!("Indicador esquerdo"),
        "left-thumb" => tr!("Polegar esquerdo"),
        "right-thumb" => tr!("Polegar direito"),
        "right-index-finger" => tr!("Indicador direito"),
        "right-middle-finger" => tr!("Médio direito"),
        "right-ring-finger" => tr!("Anelar direito"),
        "right-little-finger" => tr!("Mínimo direito"),
        other => other,
    }
}

/// What there is in this computer.
#[derive(Clone, Debug, PartialEq)]
pub enum Reader {
    /// No fingerprint reader.
    None,
    /// A reader is connected (its name), and fprintd is not installed.
    NoService(String),
    /// A reader is connected (its name), and the system has no driver for it.
    NoDriver(String),
    /// A Goodix reader still paired with Windows: it needs the key of its driver (see
    /// `goodix_55b4`) before the first finger.
    NotPaired(String),
    /// fprintd did not answer.
    Error(String),
    /// Ready to use. `swipe`: the finger slides over it, instead of resting on it.
    Ready { name: String, swipe: bool },
}

/// The fingerprint reader that says so in its USB name ("Goodix FingerPrint Device"), with
/// its number: fprintd only lists the ones it has a driver for.
fn usb_reader() -> Option<String> {
    let read = |d: &std::path::Path, f: &str| std::fs::read_to_string(d.join(f)).map(|t| t.trim().to_string()).unwrap_or_default();
    std::fs::read_dir("/sys/bus/usb/devices").ok()?.flatten().find_map(|e| {
        let d = e.path();
        let name = read(&d, "product");
        is_reader(&name).then(|| format!("{name} ({}:{})", read(&d, "idVendor"), read(&d, "idProduct")))
    })
}

/// The Goodix readers that only the community driver takes (the package libfprint-goodix55b4).
const GOODIX: [&str; 3] = ["55b4", "5584", "55a4"];

/// Is one of those readers in this computer?
pub fn goodix_55b4() -> bool {
    let read = |d: &std::path::Path, f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default();
    std::fs::read_dir("/sys/bus/usb/devices").is_ok_and(|l| l.flatten().any(|e| is_goodix(&read(&e.path(), "idVendor"), &read(&e.path(), "idProduct"))))
}

/// What the Goodix driver says when the reader has the key of Windows, and not its own.
fn without_key(error: &str) -> bool {
    error.contains("not provisioned with the zero PSK")
}

fn is_goodix(vendor: &str, product: &str) -> bool {
    vendor.trim() == "27c6" && GOODIX.contains(&product.trim())
}

fn is_reader(product: &str) -> bool {
    let p = product.to_lowercase();
    p.contains("fingerprint") || p.contains("finger print") || p.contains("biometric")
}

fn error_name(e: &zbus::Error) -> &str {
    match e {
        zbus::Error::MethodError(n, _, _) => n.as_str(),
        _ => "",
    }
}

fn device(conn: &Connection) -> zbus::Result<Option<Proxy<'static>>> {
    let manager = Proxy::new(conn, SERVICE, "/net/reactivated/Fprint/Manager", "net.reactivated.Fprint.Manager")?;
    match manager.call::<_, _, OwnedObjectPath>("GetDefaultDevice", &()) {
        Ok(path) => Proxy::new(conn, SERVICE, path, DEVICE).map(Some),
        Err(e) if error_name(&e).ends_with("NoSuchDevice") => Ok(None),
        Err(e) => Err(e),
    }
}

/// The reader, and the fingers of this account in it (by their names in `FINGERS`). Blocks
/// (fprintd starts on the first question): for a thread.
pub fn status() -> (Reader, Vec<String>) {
    let look = || -> zbus::Result<Option<(Reader, Vec<String>)>> {
        let conn = Connection::system()?;
        let Some(dev) = device(&conn)? else { return Ok(None) };
        let name: String = dev.get_property("name").unwrap_or_default();
        let mut reader = Reader::Ready { name: name.clone(), swipe: dev.get_property::<String>("scan-type").is_ok_and(|t| t == "swipe") };
        let fingers = match dev.call::<_, _, Vec<String>>("ListEnrolledFingers", &("",)) {
            Ok(f) => f,
            Err(e) if error_name(&e).ends_with("NoEnrolledPrints") => Vec::new(),
            Err(e) => return Err(e),
        };
        // Only turning it on tells, and with a finger enrolled it was already on once.
        if fingers.is_empty() && goodix_55b4() && claim(&conn, "").is_err_and(|e| without_key(&e.to_string())) {
            reader = Reader::NotPaired(name);
        }
        Ok(Some((reader, fingers)))
    };
    match look() {
        Ok(Some(r)) => r,
        Ok(None) => (usb_reader().map_or(Reader::None, Reader::NoDriver), Vec::new()),
        Err(e) if error_name(&e).ends_with("ServiceUnknown") => (usb_reader().map_or(Reader::None, Reader::NoService), Vec::new()),
        Err(e) => (Reader::Error(e.to_string()), Vec::new()),
    }
}

/// Why a reading did not count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Retry {
    Again,
    TooShort,
    TooFast,
    NotCentered,
    Lift,
}

impl Retry {
    /// What to do, for the person.
    pub fn text(self) -> &'static str {
        match self {
            Retry::Again => tr!("Não deu para ler. Tente de novo."),
            Retry::TooShort => tr!("Muito curto. Deslize o dedo inteiro."),
            Retry::TooFast => tr!("Rápido demais. Deixe o dedo um pouco mais."),
            Retry::NotCentered => tr!("Coloque o dedo no centro do leitor."),
            Retry::Lift => tr!("Não deu para ler. Levante o dedo e tente de novo."),
        }
    }

    /// Its name between the helper of PAM and the screens (see `from`).
    pub fn id(self) -> &'static str {
        match self {
            Retry::Again => "retry-scan",
            Retry::TooShort => "swipe-too-short",
            Retry::TooFast => "too-fast",
            Retry::NotCentered => "finger-not-centered",
            Retry::Lift => "remove-and-retry",
        }
    }

    /// From the last part of an `enroll-…` or `verify-…` answer.
    pub fn from(s: &str) -> Option<Self> {
        Some(match s {
            "retry-scan" => Retry::Again,
            "swipe-too-short" => Retry::TooShort,
            "too-fast" => Retry::TooFast,
            "finger-not-centered" => Retry::NotCentered,
            "remove-and-retry" => Retry::Lift,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The reader waits for the finger. In an enrollment, the number of readings it takes.
    Ready(u32),
    /// Checking, in a reader that compares one finger at a time: the one it waits for.
    Finger(String),
    /// Enrolling: one more good reading.
    Stage,
    /// Checking: a finger touched the reader, which is reading it (true), or it was lifted.
    Touch(bool),
    /// The reading did not count.
    Retry(Retry),
    /// Checking: the reader got hot and libfprint turned it off. `Ready` comes again when it
    /// is back, some minutes later.
    Rest,
    /// Enrolled; or, checking, recognized.
    Done,
    /// Checking: it is not an enrolled finger (the reader waits for another try).
    NoMatch,
    /// It ended without the finger: the reason, for the person.
    Failed(String),
}

/// An enrollment or a check going on. Letting it go stops it and frees the reader.
pub struct Running {
    stop: Arc<AtomicBool>,
    /// A connection of its own: closing it is how fprintd knows that who asked went away.
    conn: Arc<Mutex<Option<Connection>>>,
}

type Tell = dyn Fn(Event) + Send;

impl Running {
    /// Nothing here waits: the connection too is made in the thread.
    fn start(tell: Box<Tell>, work: impl FnOnce(&Connection, &AtomicBool, &Tell) -> zbus::Result<()> + Send + 'static) -> Self {
        let r = Self { stop: Arc::new(AtomicBool::new(false)), conn: Default::default() };
        let (stop, slot) = (r.stop.clone(), r.conn.clone());
        std::thread::spawn(move || {
            let run = || -> zbus::Result<()> {
                let conn = Connection::system()?;
                if let Ok(mut c) = slot.lock() {
                    *c = Some(conn.clone());
                }
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                work(&conn, &stop, &*tell)
            };
            if let Err(e) = run() {
                if !stop.load(Ordering::Relaxed) {
                    tell(Event::Failed(explain(&e)));
                }
            }
            // Done or failed: the reader is free at once.
            close(&slot);
        });
        r
    }
}

fn close(slot: &Mutex<Option<Connection>>) {
    if let Some(c) = slot.lock().ok().and_then(|mut c| c.take()) {
        let _ = c.close();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let slot = self.conn.clone();
        std::thread::spawn(move || close(&slot));
    }
}

/// A `Running` whose events are asked for.
pub struct Session {
    events: Receiver<Event>,
    _running: Running,
}

impl Session {
    /// The next event, without waiting.
    pub fn poll(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// The next event, waiting for it. None: there will be no more.
    pub fn next(&self) -> Option<Event> {
        self.events.recv().ok()
    }

    /// The next event, waiting for at most `d`.
    pub fn wait(&self, d: Duration) -> Option<Event> {
        self.events.recv_timeout(d).ok()
    }

    /// Enrolls `finger` in this account. fprintd asks for the password through polkit.
    pub fn enroll(finger: &str) -> Self {
        let finger = finger.to_string();
        let (tx, events) = channel();
        Self { events, _running: Running::start(Box::new(move |e| drop(tx.send(e))), move |conn, stop, tell| enroll(conn, &finger, stop, tell)) }
    }

    /// Checks any finger of `user` ("" = this account), over and over until one is recognized.
    pub fn verify(user: &str) -> Self {
        let (tx, events) = channel();
        Self { events, _running: Self::verify_with(user, move |e| drop(tx.send(e))) }
    }

    /// The same, giving each event to `tell` (in another thread).
    pub fn verify_with(user: &str, tell: impl Fn(Event) + Send + 'static) -> Running {
        let user = user.to_string();
        Running::start(Box::new(tell), move |conn, stop, tell| verify(conn, &user, stop, tell))
    }
}

/// An error of fprintd, for the person.
fn explain(e: &zbus::Error) -> String {
    let name = error_name(e);
    let known = name.rsplit('.').next().unwrap_or("");
    match known {
        "PermissionDenied" | "AccessDenied" | "NotAuthorized" => tr!("A senha não foi confirmada.").into(),
        "AlreadyInUse" => tr!("O leitor está em uso por outro programa.").into(),
        "NoSuchDevice" => gone(),
        "NoEnrolledPrints" => tr!("Não há nenhum dedo cadastrado.").into(),
        "ServiceUnknown" => tr!("O serviço de impressão digital não está instalado.").into(),
        _ => match e {
            zbus::Error::MethodError(_, Some(m), _) => m.clone(),
            zbus::Error::InputOutput(_) => tr!("O serviço de impressão digital não respondeu.").into(),
            e => e.to_string(),
        },
    }
}

fn gone() -> String {
    tr!("O leitor de impressão digital foi desconectado.").into()
}

/// Takes the reader for `user`. Just freed by another window, it may take a moment.
fn claim(conn: &Connection, user: &str) -> zbus::Result<Option<Proxy<'static>>> {
    let Some(dev) = device(conn)? else { return Ok(None) };
    for left in (0..10).rev() {
        match dev.call::<_, _, ()>("Claim", &(user,)) {
            Ok(()) => break,
            Err(e) if left > 0 && error_name(&e).ends_with("AlreadyInUse") => std::thread::sleep(Duration::from_millis(150)),
            Err(e) => return Err(e),
        }
    }
    Ok(Some(dev))
}

fn enroll(conn: &Connection, finger: &str, stop: &AtomicBool, send: &Tell) -> zbus::Result<()> {
    let Some(dev) = claim(conn, "")? else { return Ok(send(Event::Failed(gone()))) };
    let mut answers = dev.receive_signal("EnrollStatus")?;
    // It returns when the password was given in the window polkit opens.
    dev.call::<_, _, ()>("EnrollStart", &(finger,))?;
    send(Event::Ready(dev.get_property::<i32>("num-enroll-stages").unwrap_or(0).max(1) as u32));
    while let Some(m) = answers.next() {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let (result, done): (String, bool) = m.body().deserialize()?;
        let what = result.strip_prefix("enroll-").unwrap_or(&result);
        if done {
            let _ = dev.call::<_, _, ()>("EnrollStop", &());
            let _ = dev.call::<_, _, ()>("Release", &());
        }
        send(match what {
            "completed" => Event::Done,
            "stage-passed" => Event::Stage,
            "duplicate" => Event::Failed(tr!("Este dedo já está cadastrado.").into()),
            "data-full" => Event::Failed(tr!("O leitor não tem espaço para mais dedos.").into()),
            "disconnected" => Event::Failed(gone()),
            w => match Retry::from(w) {
                Some(r) if !done => Event::Retry(r),
                _ => Event::Failed(tr!("O leitor não conseguiu cadastrar o dedo. Tente de novo.").into()),
            },
        });
        if done {
            return Ok(());
        }
    }
    // The connection ended without an answer: fprintd stopped.
    Ok(send(Event::Failed(tr!("O serviço de impressão digital não respondeu.").into())))
}

/// Whether the reader is still connected.
fn present(conn: &Connection, dev: &Proxy) -> bool {
    // fprintd hears that it went away a moment later.
    std::thread::sleep(Duration::from_millis(300));
    let look = || -> zbus::Result<Vec<OwnedObjectPath>> { Proxy::new(conn, SERVICE, "/net/reactivated/Fprint/Manager", "net.reactivated.Fprint.Manager")?.call("GetDevices", &()) };
    look().is_ok_and(|v| v.iter().any(|p| p.as_str() == dev.path().as_str()))
}

/// Between two tries of a reader that got hot.
const REST: Duration = Duration::from_secs(15);

/// libfprint turns a reader off when it has been on for 3 minutes, and it takes minutes to
/// cool. So, after this long without a finger, it goes on and off: on for less than 40% of the
/// time it never gets there, and a finger that rests on it is read in a few seconds.
const ALWAYS_ON: Duration = Duration::from_secs(120);
const ON: Duration = Duration::from_millis(2500);
const OFF: Duration = Duration::from_millis(4000);

/// Waits, unless it is no longer wanted.
fn pause(d: Duration, stop: &AtomicBool) -> bool {
    let end = Instant::now() + d;
    while Instant::now() < end {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

fn verify(conn: &Connection, user: &str, stop: &AtomicBool, send: &Tell) -> zbus::Result<()> {
    let Some(dev) = claim(conn, user)? else { return Ok(send(Event::Failed(gone()))) };
    let fingers: Vec<String> = dev.call("ListEnrolledFingers", &(user,))?;
    let mut signals = dev.receive_all_signals()?;
    // In a thread of their own, to wait for them with a time (it ends with the connection).
    let (tx, answers) = channel();
    let props = Proxy::new(conn, SERVICE, dev.path().to_owned(), "org.freedesktop.DBus.Properties")?;
    let mut changes = props.receive_signal("PropertiesChanged")?;
    let changed = tx.clone();
    std::thread::spawn(move || while signals.next().is_some_and(|m| tx.send(m).is_ok()) {});
    std::thread::spawn(move || while changes.next().is_some_and(|m| changed.send(m).is_ok()) {});
    dev.call::<_, _, ()>("VerifyStart", &("any",))?;
    send(Event::Ready(1));
    let first = Instant::now();
    let mut started = first;
    // The finger the reader waits for, when it compares only one at a time.
    let mut only: Option<usize> = None;
    // Started again after a rest: a reader still hot says yes and fails at once, so it is
    // only ready when nothing comes for a moment.
    let mut trying = false;
    // The last finger that was told.
    let mut told = None;
    loop {
        let until = if trying { started + Duration::from_millis(700) } else { (first + ALWAYS_ON).max(started + ON) };
        let m = match answers.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(m) => m,
            Err(RecvTimeoutError::Timeout) => {
                if std::mem::take(&mut trying) {
                    send(Event::Ready(1));
                    if let Some(i) = only {
                        send(Event::Finger(fingers[i].clone()));
                    }
                    continue;
                }
                // Off for a moment, and on again with the same finger.
                dev.call::<_, _, ()>("VerifyStop", &())?;
                if !pause(OFF, stop) {
                    return Ok(());
                }
                while answers.try_recv().is_ok() {}
                dev.call::<_, _, ()>("VerifyStart", &(only.map_or("any", |i| &fingers[i]),))?;
                started = Instant::now();
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match m.header().member().map(|n| n.as_str()) {
            Some("VerifyStatus") => {}
            Some("PropertiesChanged") => {
                let (_, now, _): (String, HashMap<String, OwnedValue>, Vec<String>) = m.body().deserialize()?;
                if let Some(on) = now.get("finger-present").and_then(|v| bool::try_from(v).ok()) {
                    send(Event::Touch(on));
                }
                continue;
            }
            Some("VerifyFingerSelected") => {
                let f: String = m.body().deserialize()?;
                only = fingers.iter().position(|x| *x == f);
                if only.is_some() && !trying && told != only {
                    told = only;
                    send(Event::Finger(f));
                }
                continue;
            }
            _ => continue,
        }
        let (result, done): (String, bool) = m.body().deserialize()?;
        let what = result.strip_prefix("verify-").unwrap_or(&result);
        // Told before anything else: a real reader takes a while to stop (it waits for the
        // finger to be lifted).
        let recognized = what == "match" && done;
        if recognized {
            send(Event::Done);
        }
        if done {
            let _ = dev.call::<_, _, ()>("VerifyStop", &());
        }
        match what {
            _ if recognized => {
                let _ = dev.call::<_, _, ()>("Release", &());
                return Ok(());
            }
            "no-match" => send(Event::NoMatch),
            // fprintd says the same of a reader that went away and of one that got hot (libfprint
            // turns it off after some minutes on): the second is still there.
            "disconnected" if !present(conn, &dev) => return Ok(send(Event::Failed(gone()))),
            w => match Retry::from(w) {
                Some(r) => send(Event::Retry(r)),
                // Right after the first start, it is not the heat.
                None if first.elapsed() < Duration::from_secs(5) => return Ok(send(Event::Failed(tr!("O leitor de impressão digital falhou.").into()))),
                None => {
                    if !std::mem::replace(&mut trying, true) {
                        send(Event::Rest);
                    }
                    if !pause(REST, stop) {
                        return Ok(());
                    }
                }
            },
        }
        if done {
            // Another try, with the reader still taken; in the ones that compare one finger at
            // a time, the turn of the next one.
            let f = only.map_or("any", |i| &fingers[(i + 1) % fingers.len()]);
            dev.call::<_, _, ()>("VerifyStart", &(f,))?;
            started = Instant::now();
        }
    }
    Ok(send(Event::Failed(tr!("O serviço de impressão digital não respondeu.").into())))
}

/// Takes `finger` out of this account. Asks for the password as the enrollment. Blocks.
pub fn remove(finger: &str) -> Result<(), String> {
    let run = || -> zbus::Result<bool> {
        let conn = Connection::system()?;
        let Some(dev) = claim(&conn, "")? else { return Ok(false) };
        let r = dev.call::<_, _, ()>("DeleteEnrolledFinger", &(finger,));
        let _ = dev.call::<_, _, ()>("Release", &());
        r.map(|_| true)
    };
    match run() {
        Ok(true) => Ok(()),
        Ok(false) => Err(gone()),
        Err(e) => Err(explain(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_readers_of_the_community_driver_ask_for_it() {
        assert!(is_goodix("27c6\n", "55b4\n"));
        assert!(!is_goodix("27c6", "538d"));
        assert!(!is_goodix("06cb", "55b4"));
        assert!(without_key("Open failed with error: Sensor is not provisioned with the zero PSK (flags 0xbb020003); provision it"));
        assert!(!without_key("Device was already claimed"));
    }

    #[test]
    fn readers_by_their_name() {
        assert!(is_reader("Goodix FingerPrint Device"));
        assert!(!is_reader("Integrated Camera"));
    }

    #[test]
    fn every_finger_has_a_name() {
        for f in FINGERS {
            assert_ne!(finger_name(f), f);
        }
    }

    #[test]
    fn answers_that_do_not_count() {
        assert_eq!(Retry::from("too-fast"), Some(Retry::TooFast));
        assert_eq!(Retry::from("unknown-error"), None);
        for r in [Retry::Again, Retry::TooShort, Retry::TooFast, Retry::NotCentered, Retry::Lift] {
            assert_eq!(Retry::from(r.id()), Some(r));
        }
    }
}
