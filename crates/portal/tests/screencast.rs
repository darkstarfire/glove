//! The ScreenCast portal on a private bus, with a dialog that answers by itself: no window
//! opens and the session of who runs the test is not touched. Without `dbus-daemon`, it is
//! skipped.

#![cfg(all(target_os = "linux", feature = "sharing"))]

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use zbus::blocking::{connection::Builder, Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

const NAME: &str = "org.freedesktop.impl.portal.desktop.glove";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SCREENCAST: &str = "org.freedesktop.impl.portal.ScreenCast";
const SESSION: &str = "org.freedesktop.impl.portal.Session";
const REQUEST: &str = "org.freedesktop.impl.portal.Request";

type Answer = (u32, HashMap<String, OwnedValue>);

/// A bus, the portal and its fake dialog, all in a folder of their own.
struct Bench {
    dir: PathBuf,
    address: String,
    bus: Child,
    portal: Child,
}

impl Drop for Bench {
    fn drop(&mut self) {
        for c in [&mut self.portal, &mut self.bus] {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Bench {
    /// `dialog` = the shell script in the place of `glove-chooser`.
    fn new(test: &str, dialog: &str) -> Option<Self> {
        // One at a time: a program started by one test while another writes its own would hold
        // that file open, and the system refuses to run it ("text file busy").
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("glove-portal-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut bus = match Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address=1"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(b) => b,
            Err(_) => {
                eprintln!("sem dbus-daemon: teste pulado");
                return None;
            }
        };
        let mut address = String::new();
        BufReader::new(bus.stdout.take().unwrap()).read_line(&mut address).unwrap();
        let address = address.trim().to_string();
        // The portal looks for the dialog next to itself.
        let exe = dir.join("glove-portal");
        std::fs::copy(env!("CARGO_BIN_EXE_glove-portal"), &exe).unwrap();
        let chooser = dir.join("glove-chooser");
        std::fs::write(&chooser, format!("#!/bin/sh\ncd '{}'\n{dialog}\n", dir.display())).unwrap();
        std::fs::set_permissions(&chooser, std::fs::Permissions::from_mode(0o755)).unwrap();
        let portal = Command::new(&exe).env("DBUS_SESSION_BUS_ADDRESS", &address).env("HOME", &dir).env("XDG_CONFIG_HOME", &dir).spawn().unwrap();
        let bench = Self { dir, address, bus, portal };
        let conn = bench.connect();
        let bus = zbus::blocking::fdo::DBusProxy::new(&conn).unwrap();
        wait("o portal", || bus.name_has_owner(NAME.try_into().unwrap()).unwrap());
        Some(bench)
    }

    fn connect(&self) -> Connection {
        Builder::address(self.address.as_str()).unwrap().build().unwrap()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

fn wait(what: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(Instant::now() < until, "{what} não chegou em 10 s");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn alive(pid_file: &Path) -> bool {
    let pid = std::fs::read_to_string(pid_file).unwrap();
    Path::new("/proc").join(pid.trim()).join("fd").read_dir().is_ok()
}

fn path(p: &str) -> ObjectPath<'_> {
    ObjectPath::try_from(p).unwrap()
}

fn screencast(c: &Connection) -> Proxy<'static> {
    Proxy::new(c, NAME, PATH, SCREENCAST).unwrap()
}

fn create(c: &Connection, session: &str) -> u32 {
    let r: Answer = screencast(c).call("CreateSession", &(path("/r/create"), path(session), "", HashMap::<&str, Value>::new())).unwrap();
    r.0
}

fn select(c: &Connection, session: &str, types: u32) -> u32 {
    let options = HashMap::from([("types", Value::from(types)), ("cursor_mode", Value::from(2u32))]);
    let r: Answer = screencast(c).call("SelectSources", &(path("/r/select"), path(session), "", options)).unwrap();
    r.0
}

fn start(c: &Connection, request: &str, session: &str) -> u32 {
    let r: Answer = screencast(c).call("Start", &(path(request), path(session), "", "", HashMap::<&str, Value>::new())).unwrap();
    r.0
}

fn close(c: &Connection, object: &str, interface: &str) -> zbus::Result<()> {
    Proxy::new(c, NAME, object.to_string(), interface.to_string())?.call("Close", &())
}

/// A dialog that stays open until it is closed, and says which process it is.
const OPEN: &str = "echo $$ > pid.tmp; mv pid.tmp pid; exec sleep 60";

#[test]
fn what_it_announces_and_refusing() {
    let Some(b) = Bench::new("refuse", "echo \"$@\" > args; exit 1") else { return };
    let c = b.connect();
    let p = screencast(&c);
    assert_eq!(p.get_property::<u32>("version").unwrap(), 5);
    assert_eq!(p.get_property::<u32>("AvailableSourceTypes").unwrap(), 5);
    assert_eq!(p.get_property::<u32>("AvailableCursorModes").unwrap(), 3);
    // Out of order, or on a session that is not there: refused, without a dialog.
    assert_eq!(select(&c, "/s/none", 1), 2);
    assert_eq!(start(&c, "/r/1", "/s/none"), 2);
    assert_eq!(create(&c, "/s/1"), 0);
    assert_eq!(create(&c, "/s/1"), 2, "a mesma sessão duas vezes");
    assert_eq!(start(&c, "/r/1", "/s/1"), 2, "sem SelectSources");
    assert_eq!(select(&c, "/s/1", 2), 2, "uma janela não é oferecida");
    assert!(!b.file("args").exists());
    // The person refuses.
    assert_eq!(select(&c, "/s/1", 1), 0);
    assert_eq!(start(&c, "/r/1", "/s/1"), 1);
    assert_eq!(std::fs::read_to_string(b.file("args")).unwrap().trim(), "share");
    // A virtual monitor: alone, and next to the real ones.
    assert_eq!((select(&c, "/s/1", 4), start(&c, "/r/1", "/s/1")), (0, 1));
    assert_eq!(std::fs::read_to_string(b.file("args")).unwrap().trim(), "share --no-monitors --virtual");
    assert_eq!((select(&c, "/s/1", 5), start(&c, "/r/1", "/s/1")), (0, 1));
    assert_eq!(std::fs::read_to_string(b.file("args")).unwrap().trim(), "share --virtual");
    assert!(close(&c, "/r/1", REQUEST).is_err(), "o pedido sai depois da resposta");
    // The session ends once, and its object with it.
    close(&c, "/s/1", SESSION).unwrap();
    assert!(close(&c, "/s/1", SESSION).is_err());
    assert_eq!(start(&c, "/r/2", "/s/1"), 2);
}

#[test]
fn an_open_dialog_does_not_stop_the_portal() {
    let Some(b) = Bench::new("open", &format!("case $1 in share) {OPEN};; *) echo '/tmp/a b';; esac")) else { return };
    let c = b.connect();
    assert_eq!((create(&c, "/s/1"), select(&c, "/s/1", 1)), (0, 0));
    let waiting = std::thread::spawn({
        let c = c.clone();
        move || start(&c, "/r/1", "/s/1")
    });
    wait("o diálogo", || b.file("pid").exists());
    // Opening a file, with the other dialog still there.
    let chooser = Proxy::new(&c, NAME, PATH, "org.freedesktop.impl.portal.FileChooser").unwrap();
    let r: Answer = chooser.call("OpenFile", &(path("/r/file"), "", "", "Abrir", HashMap::<&str, Value>::new())).unwrap();
    assert_eq!((r.0, <Vec<String>>::try_from(r.1["uris"].try_clone().unwrap()).unwrap()), (0, vec!["file:///tmp/a%20b".to_string()]));
    assert!(!waiting.is_finished());
    // The app gives up: the dialog closes and the call is answered.
    close(&c, "/r/1", REQUEST).unwrap();
    assert_eq!(waiting.join().unwrap(), 1);
    assert!(!alive(&b.file("pid")));
}

#[test]
fn the_end_of_the_session_closes_the_dialog() {
    let Some(b) = Bench::new("end", OPEN) else { return };
    let c = b.connect();
    assert_eq!((create(&c, "/s/1"), select(&c, "/s/1", 1)), (0, 0));
    let waiting = std::thread::spawn({
        let c = c.clone();
        move || start(&c, "/r/1", "/s/1")
    });
    wait("o diálogo", || b.file("pid").exists());
    close(&c, "/s/1", SESSION).unwrap();
    assert_eq!(waiting.join().unwrap(), 2);
    assert!(!alive(&b.file("pid")));
}

#[test]
fn nothing_is_left_when_the_caller_goes_away() {
    let Some(b) = Bench::new("gone", OPEN) else { return };
    let gone = b.connect();
    assert_eq!((create(&gone, "/s/1"), select(&gone, "/s/1", 1)), (0, 0));
    let _ = screencast(&gone).call_noreply("Start", &(path("/r/1"), path("/s/1"), "", "", HashMap::<&str, Value>::new()));
    wait("o diálogo", || b.file("pid").exists());
    gone.close().unwrap();
    wait("o fim do diálogo", || !alive(&b.file("pid")));
    let c = b.connect();
    wait("o fim da sessão", || close(&c, "/s/1", SESSION).is_err());
}
