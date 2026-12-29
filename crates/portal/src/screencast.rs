//! The ScreenCast portal of Glove (`org.freedesktop.impl.portal.ScreenCast`): an app asks to
//! see the screen, the person says which one, and the app gets a PipeWire stream.
//!
//! ```text
//! app → xdg-desktop-portal → CreateSession → SelectSources → Start (the dialog) → stream
//! ```
//!
//! A session lasts until it is closed (`Session.Close`: the app stopped or ended) or until
//! xdg-desktop-portal, which made it, goes away.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};
use zbus::{Connection, ObjectServer};

use crate::cast::Cast;
use crate::dialog::{Closer, Dialog};
use crate::screen::{Place, Source};

/// The kinds of source (`AvailableSourceTypes`): whole monitors, and a new one that only the
/// app sees; none where there is no PipeWire.
const MONITOR: u32 = 1;
const VIRTUAL: u32 = 4;
const SOURCES: u32 = if cfg!(all(target_os = "linux", feature = "sharing")) { MONITOR | VIRTUAL } else { 0 };
/// The ways of the mouse (`AvailableCursorModes`): left out, or drawn in the picture.
const CURSOR_HIDDEN: u32 = 1;
const CURSOR_EMBEDDED: u32 = 2;
const CURSORS: u32 = CURSOR_HIDDEN | CURSOR_EMBEDDED;

/// The answers of a portal call.
const DONE: u32 = 0;
const CANCELLED: u32 = 1;
const FAILED: u32 = 2;

type Options = HashMap<String, OwnedValue>;
type Answer = (u32, Options);

fn empty(code: u32) -> Answer {
    (code, HashMap::new())
}

fn number(o: &Options, k: &str) -> Option<u32> {
    o.get(k).and_then(|v| u32::try_from(v).ok())
}

/// What the app asked to see (`SelectSources`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wanted {
    types: u32,
    /// The mouse drawn in the picture.
    cursor: bool,
}

/// Reads `SelectSources`; `None` = it asks for what Glove does not have.
fn wanted(options: &Options) -> Option<Wanted> {
    let types = number(options, "types").unwrap_or(MONITOR) & SOURCES;
    let cursor = number(options, "cursor_mode").unwrap_or(CURSOR_HIDDEN);
    (types != 0 && (cursor == CURSOR_HIDDEN || cursor == CURSOR_EMBEDDED)).then_some(Wanted { types, cursor: cursor == CURSOR_EMBEDDED })
}

impl Source {
    fn kind(&self) -> u32 {
        match self {
            Self::Monitor(_) => MONITOR,
            Self::Virtual(..) => VIRTUAL,
        }
    }
}

/// The line `glove-chooser share` writes: `monitor <TAB> eDP-1` or `virtual <TAB> 1920x1080`.
fn source(line: &str) -> Option<Source> {
    match line.split_once('\t')? {
        ("monitor", name) if !name.is_empty() => Some(Source::Monitor(name.into())),
        ("virtual", size) => {
            let (w, h) = size.split_once('x')?;
            Some(Source::Virtual(w.parse().ok()?, h.parse().ok()?))
        }
        _ => None,
    }
}

/// The `streams` of the answer to `Start`: one, of this kind of source.
fn streams(node: u32, kind: u32, p: &Place) -> Option<OwnedValue> {
    let about: HashMap<&str, Value> = HashMap::from([("position", Value::from(p.at)), ("size", Value::from(p.size)), ("source_type", Value::from(kind))]);
    OwnedValue::try_from(Value::from(vec![(node, about)])).ok()
}

struct Entry {
    /// Who made the session (the bus name of xdg-desktop-portal).
    owner: String,
    wanted: Option<Wanted>,
    /// The dialog of `Start`, while it is open.
    dialog: Option<Closer>,
    /// The picture the app sees. It goes away with the session.
    cast: Option<Cast>,
}

/// The sessions of now, by object path.
#[derive(Clone, Default)]
pub struct Sessions(Arc<Mutex<HashMap<String, Entry>>>);

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets the session and closes what it had open. `false` = there was none.
    fn end(&self, path: &str) -> bool {
        let Some(e) = self.lock().remove(path) else { return false };
        if let Some(d) = e.dialog {
            d.close();
        }
        true
    }

    /// Notes the dialog of `Start`. `false` = the session ended, or it has one already.
    fn dialog_opened(&self, path: &str, d: Closer) -> bool {
        match self.lock().get_mut(path) {
            Some(e) if e.dialog.is_none() => {
                e.dialog = Some(d);
                true
            }
            _ => false,
        }
    }

    /// The dialog is gone. `false` = the session ended meanwhile.
    fn dialog_closed(&self, path: &str) -> bool {
        self.lock().get_mut(path).map(|e| e.dialog = None).is_some()
    }

    /// Keeps the picture with its session. `false` = the session ended meanwhile.
    fn casting(&self, path: &str, cast: Cast) -> bool {
        self.lock().get_mut(path).map(|e| e.cast = Some(cast)).is_some()
    }

    fn of(&self, owner: &str) -> Vec<String> {
        self.lock().iter().filter(|(_, e)| e.owner == owner).map(|(p, _)| p.clone()).collect()
    }

    fn owners(&self) -> HashSet<String> {
        self.lock().values().map(|e| e.owner.clone()).collect()
    }
}

/// A call waiting for the person (`org.freedesktop.impl.portal.Request`).
struct Request(Closer);

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self) {
        self.0.close();
    }
}

struct Session {
    path: String,
    sessions: Sessions,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl Session {
    async fn close(&self, #[zbus(object_server)] server: &ObjectServer) {
        self.sessions.end(&self.path);
        let _ = server.remove::<Session, _>(self.path.as_str()).await;
    }

    /// Glove ended the session on its own.
    #[zbus(signal)]
    async fn closed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

pub struct ScreenCast {
    pub sessions: Sessions,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl ScreenCast {
    async fn create_session(
        &self,
        _handle: ObjectPath<'_>,
        session_handle: ObjectPath<'_>,
        _app_id: &str,
        _options: Options,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> Answer {
        let path = session_handle.to_string();
        let owner = header.sender().map(|s| s.to_string()).unwrap_or_default();
        if !server.at(&session_handle, Session { path: path.clone(), sessions: self.sessions.clone() }).await.unwrap_or(false) {
            return empty(FAILED);
        }
        self.sessions.lock().insert(path.clone(), Entry { owner, wanted: None, dialog: None, cast: None });
        let mut r = HashMap::new();
        if let Ok(v) = OwnedValue::try_from(Value::from(path)) {
            r.insert("session_id".to_string(), v);
        }
        (DONE, r)
    }

    async fn select_sources(&self, _handle: ObjectPath<'_>, session_handle: ObjectPath<'_>, _app_id: &str, options: Options) -> Answer {
        let mut sessions = self.sessions.lock();
        match (sessions.get_mut(session_handle.as_str()), wanted(&options)) {
            (Some(e), Some(w)) => {
                e.wanted = Some(w);
                empty(DONE)
            }
            _ => empty(FAILED),
        }
    }

    async fn start(
        &self,
        handle: ObjectPath<'_>,
        session_handle: ObjectPath<'_>,
        app_id: &str,
        _parent_window: &str,
        _options: Options,
        #[zbus(connection)] conn: &Connection,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> Answer {
        let path = session_handle.as_str();
        // One picture for each session: a second Start is refused.
        let Some(wanted) = self.sessions.lock().get(path).filter(|e| e.cast.is_none()).and_then(|e| e.wanted) else { return empty(FAILED) };
        let mut cmd = Command::new(crate::sibling("glove-chooser"));
        cmd.arg("share");
        if wanted.types & MONITOR == 0 {
            cmd.arg("--no-monitors");
        }
        if wanted.types & VIRTUAL != 0 {
            cmd.arg("--virtual");
        }
        if let Some(name) = app_name(app_id) {
            cmd.arg("--app").arg(name);
        }
        let Some(dialog) = Dialog::open(cmd) else { return empty(FAILED) };
        if !self.sessions.dialog_opened(path, dialog.closer()) {
            dialog.closer().close();
            return empty(FAILED);
        }
        let _ = server.at(&handle, Request(dialog.closer())).await;
        let answer = dialog.answer().await;
        let _ = server.remove::<Request, _>(&handle).await;
        if !self.sessions.dialog_closed(path) {
            return empty(FAILED);
        }
        let Some(answer) = answer else { return empty(CANCELLED) };
        // Only a kind the app asked for.
        let Some(source) = source(&answer).filter(|s| s.kind() & wanted.types != 0) else { return empty(FAILED) };
        let kind = source.kind();
        let ended = {
            let (conn, sessions, path) = (conn.clone(), self.sessions.clone(), session_handle.to_owned());
            move || zbus::block_on(lost(&conn, &sessions, path))
        };
        let (cast, node) = Cast::start(source, wanted.cursor, ended);
        let Ok((node, place)) = node.recv().await else { return empty(FAILED) };
        if !self.sessions.casting(path, cast) {
            return empty(FAILED);
        }
        match streams(node, kind, &place) {
            Some(s) => (DONE, HashMap::from([("streams".to_string(), s)])),
            None => empty(FAILED),
        }
    }

    #[zbus(property, name = "AvailableSourceTypes")]
    fn available_source_types(&self) -> u32 {
        SOURCES
    }

    #[zbus(property, name = "AvailableCursorModes")]
    fn available_cursor_modes(&self) -> u32 {
        CURSORS
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        5
    }
}

/// The picture ended on its own (PipeWire stopped): so does the session, and the app is told.
async fn lost(conn: &Connection, sessions: &Sessions, path: ObjectPath<'static>) {
    if !sessions.end(&path) {
        return;
    }
    if let Ok(emitter) = SignalEmitter::new(conn, &path) {
        let _ = Session::closed(&emitter).await;
    }
    let _ = conn.object_server().remove::<Session, _>(&path).await;
}

/// The name an app shows to the person, from its `.desktop`. Without one, its id; `None`
/// when the portal does not know which app it is.
fn app_name(id: &str) -> Option<String> {
    if id.is_empty() || id.contains('/') {
        return None;
    }
    let home = std::env::var("XDG_DATA_HOME").ok().or_else(|| std::env::var("HOME").ok().map(|h| h + "/.local/share"));
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let file = home.iter().map(String::as_str).chain(system.split(':')).find_map(|d| std::fs::read_to_string(format!("{d}/applications/{id}.desktop")).ok());
    let name = file.as_deref().and_then(|t| t.lines().find_map(|l| l.strip_prefix("Name="))).map(str::trim).filter(|n| !n.is_empty());
    Some(name.unwrap_or(id).to_string())
}

/// Ends the sessions of an xdg-desktop-portal that went away without closing them.
pub fn watch(conn: zbus::blocking::Connection, sessions: Sessions) {
    std::thread::spawn(move || {
        let Ok(bus) = zbus::blocking::fdo::DBusProxy::new(&conn) else { return };
        let Ok(changes) = bus.receive_name_owner_changed() else { return };
        for change in changes {
            let Ok(a) = change.args() else { continue };
            if a.new_owner().is_some() || !sessions.owners().contains(a.name().as_str()) {
                continue;
            }
            for path in sessions.of(a.name().as_str()) {
                sessions.end(&path);
                let _ = conn.object_server().remove::<Session, _>(path.as_str());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(pairs: &[(&str, u32)]) -> Options {
        pairs.iter().map(|(k, v)| (k.to_string(), OwnedValue::from(*v))).collect()
    }

    #[test]
    #[cfg(all(target_os = "linux", feature = "sharing"))]
    fn what_the_app_asks_for() {
        // Without options, the defaults of the portal: a monitor, without the mouse.
        assert_eq!(wanted(&options(&[])), Some(Wanted { types: MONITOR, cursor: false }));
        assert_eq!(wanted(&options(&[("types", 1), ("cursor_mode", 2)])), Some(Wanted { types: MONITOR, cursor: true }));
        // Of several kinds, the ones there are.
        assert_eq!(wanted(&options(&[("types", 7)])), Some(Wanted { types: MONITOR | VIRTUAL, cursor: false }));
        assert_eq!(wanted(&options(&[("types", 4)])), Some(Wanted { types: VIRTUAL, cursor: false }));
        // Only a window; the mouse as metadata.
        assert_eq!(wanted(&options(&[("types", 2)])), None);
        assert_eq!(wanted(&options(&[("cursor_mode", 4)])), None);
    }

    #[test]
    fn what_the_dialog_answers() {
        assert_eq!(source("monitor\teDP-1"), Some(Source::Monitor("eDP-1".into())));
        assert_eq!(source("monitor\t"), None);
        assert_eq!(source("eDP-1"), None);
        assert_eq!(source("virtual\t1920x1080"), Some(Source::Virtual(1920, 1080)));
        for bad in ["virtual\t", "virtual\t1920", "virtual\t-1x1080", "virtual\t1920x1080x2"] {
            assert_eq!(source(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_answer_has_the_type_of_the_portal() {
        #[cfg(all(target_os = "linux", feature = "sharing"))]
        let place = Place { pixels: (1920, 1080), at: (1280, 0), size: (1536, 864) };
        #[cfg(not(all(target_os = "linux", feature = "sharing")))]
        let place = Place { at: (1280, 0), size: (1536, 864) };
        assert_eq!(streams(42, VIRTUAL, &place).unwrap().value_signature().to_string(), "a(ua{sv})");
    }

    #[test]
    fn names_never_leave_the_applications_folder() {
        assert_eq!(app_name(""), None);
        assert_eq!(app_name("../../etc/passwd"), None);
        assert_eq!(app_name("org.example.NoSuchApp"), Some("org.example.NoSuchApp".into()));
    }
}
