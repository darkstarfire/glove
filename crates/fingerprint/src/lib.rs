//! The fingerprint reader: what the screens of Glove ask fprintd (which reads, keeps and
//! compares the prints) and the drawing of a fingerprint they all show.
//!
//! What a window learns here is for the drawing, and for the Test: never to authorize. The
//! login, polkit and sudo authorize through PAM, in the process that has the power to.

pub mod draw;

use glove_config::tr;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, Sender},
    Arc,
};
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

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
        let reader = Reader::Ready { name: dev.get_property("name").unwrap_or_default(), swipe: dev.get_property::<String>("scan-type").is_ok_and(|t| t == "swipe") };
        let fingers = match dev.call::<_, _, Vec<String>>("ListEnrolledFingers", &("",)) {
            Ok(f) => f,
            Err(e) if error_name(&e).ends_with("NoEnrolledPrints") => Vec::new(),
            Err(e) => return Err(e),
        };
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

    /// From the last part of an `enroll-…` or `verify-…` answer.
    fn from(s: &str) -> Option<Self> {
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
    /// The reading did not count.
    Retry(Retry),
    /// Enrolled; or, checking, recognized.
    Done,
    /// Checking: it is not an enrolled finger (the reader waits for another try).
    NoMatch,
    /// It ended without the finger: the reason, for the person.
    Failed(String),
}

/// An enrollment or a check going on. Letting it go stops it and frees the reader.
pub struct Session {
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    conn: Option<Connection>,
}

impl Session {
    /// The next event, without waiting.
    pub fn poll(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// The next event, waiting for at most `d`.
    pub fn wait(&self, d: Duration) -> Option<Event> {
        self.events.recv_timeout(d).ok()
    }

    /// Enrolls `finger` in this account. fprintd asks for the password through polkit.
    pub fn enroll(finger: &str) -> Self {
        let finger = finger.to_string();
        Self::start(move |conn, stop, tx| enroll(conn, &finger, stop, tx))
    }

    /// Checks any finger of `user` ("" = this account), over and over until one is recognized.
    pub fn verify(user: &str) -> Self {
        let user = user.to_string();
        Self::start(move |conn, stop, tx| verify(conn, &user, stop, tx))
    }

    fn start(work: impl FnOnce(&Connection, &AtomicBool, &Sender<Event>) -> zbus::Result<()> + Send + 'static) -> Self {
        let (tx, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        // A connection of its own: closing it is how fprintd knows that who asked went away.
        let conn = match Connection::system() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Event::Failed(explain(&e)));
                return Self { events, stop, conn: None };
            }
        };
        let (c, s) = (conn.clone(), stop.clone());
        std::thread::spawn(move || {
            if let Err(e) = work(&c, &s, &tx) {
                if !s.load(Ordering::Relaxed) {
                    let _ = tx.send(Event::Failed(explain(&e)));
                }
            }
            // Done or failed: the reader is free at once.
            let _ = c.close();
        });
        Self { events, stop, conn: Some(conn) }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(c) = self.conn.take() {
            let _ = c.close();
        }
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

fn enroll(conn: &Connection, finger: &str, stop: &AtomicBool, tx: &Sender<Event>) -> zbus::Result<()> {
    let send = |e| drop(tx.send(e));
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

fn verify(conn: &Connection, user: &str, stop: &AtomicBool, tx: &Sender<Event>) -> zbus::Result<()> {
    let send = |e| drop(tx.send(e));
    let Some(dev) = claim(conn, user)? else { return Ok(send(Event::Failed(gone()))) };
    let fingers: Vec<String> = dev.call("ListEnrolledFingers", &(user,))?;
    let mut answers = dev.receive_all_signals()?;
    dev.call::<_, _, ()>("VerifyStart", &("any",))?;
    send(Event::Ready(1));
    // The finger the reader waits for, when it compares only one at a time.
    let mut only: Option<usize> = None;
    while let Some(m) = answers.next() {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match m.header().member().map(|n| n.as_str()) {
            Some("VerifyStatus") => {}
            Some("VerifyFingerSelected") => {
                let f: String = m.body().deserialize()?;
                only = fingers.iter().position(|x| *x == f);
                if only.is_some() {
                    send(Event::Finger(f));
                }
                continue;
            }
            _ => continue,
        }
        let (result, done): (String, bool) = m.body().deserialize()?;
        let what = result.strip_prefix("verify-").unwrap_or(&result);
        if done {
            let _ = dev.call::<_, _, ()>("VerifyStop", &());
        }
        match what {
            "match" if done => {
                let _ = dev.call::<_, _, ()>("Release", &());
                return Ok(send(Event::Done));
            }
            "no-match" => send(Event::NoMatch),
            "disconnected" => return Ok(send(Event::Failed(gone()))),
            w => match Retry::from(w) {
                Some(r) => send(Event::Retry(r)),
                None => return Ok(send(Event::Failed(tr!("O leitor de impressão digital falhou.").into()))),
            },
        }
        if done {
            // Another try, with the reader still taken; in the ones that compare one finger at
            // a time, the turn of the next one.
            let f = only.map_or("any", |i| &fingers[(i + 1) % fingers.len()]);
            dev.call::<_, _, ()>("VerifyStart", &(f,))?;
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
    }
}
