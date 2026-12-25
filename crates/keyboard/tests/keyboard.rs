//! The protocol, the file and the thread against a keyboard that does not exist.

use std::time::{Duration, Instant};

use glove_keyboard::definition::Part;
use glove_keyboard::keycodes::{key, Code, BOOTLOADER};
use glove_keyboard::profile::{FileError, Profile};
use glove_keyboard::protocol::{Change, Keyboard};
use glove_keyboard::sim::{Fault, Sim};
use glove_keyboard::worker::{Event, Worker};
use glove_keyboard::Error;

const Q: Part = Part::Key { row: 1, col: 1 };

fn set(layer: u8, part: Part, name: &str) -> Change {
    Change::Key { layer, part, code: key(name) }
}

/// A folder of this test only, gone at the end.
struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("glove-keyboard-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reads_everything_and_changes_nothing() {
    let sim = Sim::new();
    let k = Keyboard::open(sim.clone()).unwrap();
    assert_eq!((k.state.layers, k.state.definition.keys.len(), k.state.locked), (4, 54, true));
    assert_eq!(k.state.code(0, Q), Some(key("KC_Q")));
    assert_eq!(k.state.code(4, Q), None);
    assert_eq!(sim.with(|f| f.writes), 0);
}

#[test]
fn a_change_is_made_and_read_back() {
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    k.apply(set(1, Q, "KC_ESCAPE")).unwrap();
    assert_eq!(k.state.code(1, Q), Some(key("KC_ESCAPE")));
    // Still there after being taken out and put back.
    assert_eq!(Keyboard::open(sim.clone()).unwrap().state, k.state);
    // The keyboard answers, but keeps what it had.
    sim.with(|f| f.faults.push_back(Fault::Ignored));
    assert_eq!(k.apply(set(1, Q, "KC_TAB")), Err(Error::Rejected));
    assert_eq!(k.state.code(1, Q), Some(key("KC_ESCAPE")));
    assert!(matches!(k.apply(set(9, Q, "KC_TAB")), Err(Error::Invalid(_))));
}

#[test]
fn the_firmware_key_waits_for_the_unlock() {
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    let c = Change::Key { layer: 0, part: Q, code: BOOTLOADER };
    assert_eq!(k.apply(c), Err(Error::Locked));
    assert_eq!(sim.with(|f| f.writes), 0);
    sim.with(|f| f.unlocked = true);
    assert_eq!(k.apply(c), Ok(()));
}

#[test]
fn bad_answers() {
    // One or two in a row are asked again; three stop.
    for f in [Fault::Late, Fault::Other] {
        let sim = Sim::new();
        sim.with(|s| s.faults.extend([f, f]));
        assert!(Keyboard::open(sim).is_ok(), "{f:?}");
        let sim = Sim::new();
        sim.with(|s| s.faults.extend([f, f, f]));
        assert!(Keyboard::open(sim).is_err(), "{f:?}");
    }
    // At every point of the reading: an error or a good keyboard, never a crash.
    let total = {
        let sim = Sim::new();
        Keyboard::open(sim.clone()).unwrap();
        sim.with(|f| f.messages)
    };
    for f in [Fault::Late, Fault::Other, Fault::Empty, Fault::Gone] {
        for at in 0..total {
            let sim = Sim::new();
            sim.with(|s| {
                s.faults.extend(std::iter::repeat_n(Fault::Ignored, at));
                s.faults.extend([f; 3]);
            });
            let r = Keyboard::open(sim);
            if f == Fault::Gone {
                assert_eq!(r.err(), Some(Error::Gone), "at {at}");
            }
        }
    }
}

#[test]
fn other_firmwares_and_versions() {
    for (basic, extended) in [(10, 6), (0, 6), (9, 7), (9, 0xFF)] {
        let sim = Sim::new();
        sim.with(|f| (f.basic, f.extended) = (basic, extended));
        assert_eq!(Keyboard::open(sim).err(), Some(Error::NotCompatible), "{basic} {extended}");
    }
    let sim = Sim::new();
    sim.with(|f| {
        f.extended = 5;
        f.map[..2].copy_from_slice(&[0x51, 0x01]);
    });
    let k = Keyboard::open(sim).unwrap();
    assert_eq!(k.state.code(0, Part::Key { row: 0, col: 0 }).map(Code::name).as_deref(), Some("MO(1)"));
    for layers in [0, 33, 255] {
        let sim = Sim::new();
        sim.with(|f| f.layers = layers);
        assert!(matches!(Keyboard::open(sim), Err(Error::Invalid(_))));
    }
    for packed in [vec![], vec![7; 100], vec![0; 70_000]] {
        let sim = Sim::new();
        sim.with(|f| f.packed = packed);
        assert!(matches!(Keyboard::open(sim), Err(Error::Invalid(_))));
    }
}

#[test]
fn save_change_twenty_keys_and_restore() {
    let dir = Dir::new("restore");
    let file = dir.0.join("mine.glovekbd");
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    let before = sim.with(|f| f.map.clone());
    Profile::of(&k.state, "silakka54").save(&file).unwrap();
    let parts: Vec<Part> = k.state.definition.keys.iter().take(20).map(|p| p.what).collect();
    for p in parts {
        k.apply(set(2, p, "KC_F12")).unwrap();
    }
    assert_ne!(sim.with(|f| f.map.clone()), before);
    let plan = Profile::load(&file).unwrap().plan(&k.state);
    assert_eq!((plan.changes.len(), plan.skipped), (20, 0));
    for c in plan.changes {
        k.apply(c).unwrap();
    }
    assert_eq!(sim.with(|f| f.map.clone()), before);
    assert!(Profile::load(&file).unwrap().plan(&k.state).changes.is_empty());
}

#[test]
fn files_of_others() {
    let sim = Sim::new();
    let state = Keyboard::open(sim.clone()).unwrap().state;
    let mine = Profile::of(&state, "x");
    let text = serde_json::to_string(&mine).unwrap();
    assert_eq!(Profile::parse(b"{}"), Err(FileError::Format));
    assert_eq!(Profile::parse(b"\xff"), Err(FileError::Format));
    assert_eq!(Profile::parse(text.replace("\"version\":1", "\"version\":2").as_bytes()), Err(FileError::Newer));
    // Another model, with a key this one does not know: that key stays as it is.
    sim.with(|f| f.uid = 1);
    let other = Keyboard::open(sim).unwrap().state;
    assert!(!mine.same_model(&other));
    let odd = Profile::parse(text.replacen("KC_Q", "KC_NEW_KIND", 1).as_bytes()).unwrap();
    let p = odd.plan(&other);
    assert_eq!((p.changes.len(), p.skipped), (0, 1));
    // A number without a name does not go to another version of the protocol.
    let old = Profile::parse(text.replacen("KC_Q", "0x9999", 1).replace("\"extended_protocol\":6", "\"extended_protocol\":5").as_bytes()).unwrap();
    assert_eq!(old.plan(&other).skipped, 1);
}

/// The events in order: the ones that come together wait for their turn.
struct Events(Worker, std::collections::VecDeque<Event>);

impl Events {
    fn wait<R>(&mut self, mut f: impl FnMut(Event) -> Option<R>) -> R {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            self.1.extend(self.0.events());
            while let Some(e) = self.1.pop_front() {
                if let Some(r) = f(e) {
                    return r;
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no event");
    }
}

#[test]
fn the_thread() {
    let dir = Dir::new("thread");
    let sim = Sim::new();
    let start = Instant::now();
    let mut w = Events(Worker::fake(sim.clone(), Some(dir.0.clone())).unwrap(), Default::default());
    let dev = w.wait(|e| if let Event::Found(d, Ok(_)) = e { Some(d) } else { None });
    assert!(start.elapsed() < Duration::from_secs(1));
    // The copy is there before any change, and is not made again.
    let copy = dir.0.join("1122334455667788.glovekbd");
    let first = std::fs::read(&copy).unwrap();
    let start = Instant::now();
    w.0.apply(&dev.id, vec![set(0, Q, "KC_ESCAPE")]);
    let done = w.wait(|e| if let Event::Applied { done, error: None, .. } = e { Some(done) } else { None });
    assert_eq!(done, 1);
    assert!(start.elapsed() < Duration::from_millis(100));
    // Out in the middle of many changes: what was made is told, and it is read again after.
    sim.with(|f| f.faults.extend([Fault::Late, Fault::Late, Fault::Gone]));
    w.0.apply(&dev.id, vec![set(0, Q, "KC_TAB"), set(1, Q, "KC_TAB")]);
    let (done, error) = w.wait(|e| if let Event::Applied { done, error, .. } = e { Some((done, error)) } else { None });
    assert_eq!((done, error), (0, Some(Error::Gone)));
    w.wait(|e| matches!(e, Event::Lost(_)).then_some(()));
    sim.with(|f| f.gone = false);
    let s = w.wait(|e| if let Event::Found(_, Ok(s)) = e { Some(s) } else { None });
    assert_eq!(s.code(0, Q), Some(key("KC_ESCAPE")));
    assert_eq!(std::fs::read(&copy).unwrap(), first);
}

/// Reads the keyboards connected now, changing nothing:
/// `cargo test -p glove-keyboard -- --ignored --nocapture the_real_ones`.
#[test]
#[ignore = "needs a keyboard"]
fn the_real_ones() {
    use glove_keyboard::transport::{find, HidRaw};
    for d in find() {
        let start = Instant::now();
        let k = Keyboard::open(HidRaw::open(&d.path).unwrap()).unwrap();
        println!("{}: {} keys, {} layers, read in {:?}", d.name, k.state.definition.keys.len(), k.state.layers, start.elapsed());
        let again = Keyboard::open(HidRaw::open(&d.path).unwrap()).unwrap();
        assert_eq!(k.state, again.state);
        assert!(Profile::of(&k.state, &d.name).plan(&k.state).changes.is_empty());
    }
}
