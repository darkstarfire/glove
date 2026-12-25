//! The protocol, the file and the thread against a keyboard that does not exist.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glove_keyboard::definition::Part;
use glove_keyboard::extras::{Entry, Kind, Step, KINDS};
use glove_keyboard::keycodes::{key, Code, BOOTLOADER};
use glove_keyboard::lights::{Back, Color, Lights};
use glove_keyboard::profile::{FileError, Profile};
use glove_keyboard::protocol::{Change, Keyboard};
use glove_keyboard::sim::{Fault, Sim};
use glove_keyboard::uf2::{sample, Image};
use glove_keyboard::worker::{CopyError, Event, Flash, Worker};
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
    assert_eq!(k.apply(c.clone()), Err(Error::Locked));
    assert_eq!(sim.with(|f| f.writes), 0);
    sim.with(|f| f.unlocked = true);
    assert_eq!(k.apply(c), Ok(()));
}

fn hello() -> Vec<Step> {
    vec![Step::Type("oi".into()), Step::Pause(500), Step::Tap(key("KC_ENTER"))]
}

fn dance(index: u8) -> Change {
    let codes = ["KC_A", "KC_B", "KC_C", "KC_NO"].map(key).to_vec();
    Change::Entry { index, entry: Entry { kind: Kind::Dance, codes, numbers: vec![180] } }
}

#[test]
fn macros_need_the_unlock_and_fit_the_space() {
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    assert_eq!((k.state.macros.len(), k.state.macro_size, k.state.unlock_keys.as_slice()), (16, 2580, &[(0, 0), (0, 1)][..]));
    let mut m = k.state.macros.clone();
    m[1] = hello();
    assert_eq!(k.apply(Change::Macros(m.clone())), Err(Error::Locked));
    assert!(sim.with(|f| f.macros.iter().all(|b| *b == 0)));
    sim.with(|f| f.unlocked = true);
    let undo = k.state.undo_of(&Change::Macros(m.clone())).unwrap();
    k.apply(Change::Macros(m.clone())).unwrap();
    assert_eq!(k.state.macros[1], hello());
    assert_eq!(sim.with(|f| f.macros[..12].to_vec()), b"\0oi\x01\x04\xf6\x02\x01\x01\x28\0\0");
    assert_eq!(Keyboard::open(sim.clone()).unwrap().state, k.state);
    // Full to the last byte, and one more.
    m[0] = vec![Step::Type("x".repeat(2580 - 16 - 10))];
    m[1] = hello();
    m[2] = vec![Step::Type("y".into())];
    k.apply(Change::Macros(m.clone())).unwrap();
    m[3] = vec![Step::Type("z".into())];
    let writes = sim.with(|f| f.writes);
    assert_eq!(k.apply(Change::Macros(m)), Err(Error::Rejected));
    assert_eq!(sim.with(|f| f.writes), writes);
    k.apply(undo).unwrap();
    assert!(sim.with(|f| f.macros.iter().all(|b| *b == 0)));
}

/// The cable goes out while the macros are being written: the last byte tells the firmware
/// not to play any.
#[test]
fn half_written_macros_are_not_played() {
    let sim = Sim::new();
    sim.with(|f| f.unlocked = true);
    let mut k = Keyboard::open(sim.clone()).unwrap();
    let mut m = k.state.macros.clone();
    m[0] = vec![Step::Type("x".repeat(200))];
    // The lock, 93 readings, the mark and two pieces.
    sim.with(|f| f.gone_after = Some(1 + 93 + 1 + 2));
    assert_eq!(k.apply(Change::Macros(m.clone())), Err(Error::Gone));
    sim.with(|f| (f.gone, f.gone_after) = (false, None));
    assert_eq!(sim.with(|f| (f.macros[0], f.macros[2579])), (b'x', 0xFF));
    let mut k = Keyboard::open(sim.clone()).unwrap();
    k.apply(Change::Macros(m.clone())).unwrap();
    assert_eq!((&k.state.macros, sim.with(|f| f.macros[2579])), (&m, 0));
}

#[test]
fn entries() {
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    assert_eq!(KINDS.map(|x| k.state.entries(x).len()), [32, 32, 32, 0]);
    let c = dance(31);
    let undo = k.state.undo_of(&c).unwrap();
    k.apply(c.clone()).unwrap();
    assert_eq!(k.state.entries(Kind::Dance)[31].numbers, [180]);
    assert_eq!(sim.with(|f| f.entries[0][31]), [4, 0, 5, 0, 6, 0, 0, 0, 180, 0]);
    assert!(matches!(k.apply(dance(32)), Err(Error::Invalid(_))));
    let none = Change::Entry { index: 0, entry: Entry::empty(Kind::Repeat) };
    assert!(matches!(k.apply(none), Err(Error::Invalid(_))));
    // The key that writes the firmware only goes in unlocked.
    let mut e = Entry::empty(Kind::Combo);
    e.codes[4] = BOOTLOADER;
    assert_eq!(k.apply(Change::Entry { index: 0, entry: e }), Err(Error::Locked));
    k.apply(undo).unwrap();
    assert!(k.state.entries(Kind::Dance)[31].is_empty());
}

#[test]
fn older_firmwares_have_less() {
    for (extended, macros, dances) in [(0, 0, 0), (2, 16, 0), (5, 16, 32)] {
        let sim = Sim::new();
        sim.with(|f| f.extended = extended);
        let s = Keyboard::open(sim).unwrap().state;
        assert_eq!((s.macros.len(), s.entries(Kind::Dance).len()), (macros, dances), "{extended}");
    }
}

/// A file with everything, one from before the macros, and one too big for the keyboard.
#[test]
fn files_with_macros() {
    let sim = Sim::new();
    sim.with(|f| f.unlocked = true);
    let mut k = Keyboard::open(sim.clone()).unwrap();
    let empty = k.state.clone();
    let mut m = k.state.macros.clone();
    m[3] = hello();
    k.apply(Change::Macros(m)).unwrap();
    k.apply(dance(2)).unwrap();
    let full = Profile::parse(&serde_json::to_vec(&Profile::of(&k.state, "x")).unwrap()).unwrap();
    assert!(full.plan(&k.state).changes.is_empty());
    let p = full.plan(&empty);
    assert_eq!((p.changes.len(), p.skipped), (2, 0));
    let bytes = sim.with(|f| (f.macros.clone(), f.entries.clone()));
    let mut k = Keyboard::open(Sim::new()).unwrap();
    // Locked: the dance goes in, the macros do not.
    let r: Vec<_> = p.changes.iter().map(|c| k.apply(c.clone())).collect();
    assert_eq!(r, [Ok(()), Err(Error::Locked)]);
    let sim = Sim::new();
    sim.with(|f| f.unlocked = true);
    let mut k = Keyboard::open(sim.clone()).unwrap();
    for c in p.changes {
        k.apply(c).unwrap();
    }
    assert_eq!(sim.with(|f| (f.macros.clone(), f.entries.clone())), bytes);
    // Of the phase before: nothing it does not know is touched, and it can be completed.
    let mut v = serde_json::to_value(&full).unwrap();
    for n in ["macros", "tap_dances", "combos", "overrides"] {
        v.as_object_mut().unwrap().remove(n).unwrap();
    }
    let mut old = Profile::parse(&serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!((old.plan(&k.state).changes.len(), old.plan(&k.state).skipped), (0, 0));
    assert!(old.complete(&k.state) && !old.complete(&k.state));
    assert_eq!(old, full);
    let small = Sim::new();
    small.with(|f| f.macros.truncate(18));
    let s = Keyboard::open(small).unwrap().state;
    let p = full.plan(&s);
    assert_eq!((p.changes.len(), p.skipped), (1, 1));
}

/// A keyboard with every kind of light.
fn with_lights() -> Sim {
    let sim = Sim::new();
    sim.with(|f| {
        f.packed = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/lights.definition.xz")).unwrap();
        (f.back, f.glow, f.matrix) = ([255, 0], [1, 1, 2, 3, 4], Some([2, 0, 128, 10, 20, 30]));
        f.effects = (1..40).collect();
    });
    sim
}

#[test]
fn lights() {
    let sim = with_lights();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    let was = k.state.lights;
    assert_eq!(was.back, Some(Back { level: 255, breathing: false }));
    assert_eq!(was.glow, Some(Color { effect: 1, speed: 1, hue: 2, saturation: 3, brightness: 4 }));
    assert_eq!(was.matrix, Some(Color { effect: 2, speed: 128, hue: 10, saturation: 20, brightness: 30 }));
    // More effects than fit in one answer, and the one that turns off.
    assert_eq!((k.state.effects.clone(), k.state.brightest), ((0..40).collect(), 200));
    let new = Lights {
        back: Some(Back { level: 130, breathing: true }),
        glow: Some(Color { effect: 0, ..was.glow.unwrap() }),
        matrix: Some(Color { effect: 7, brightness: 255, hue: 99, ..was.matrix.unwrap() }),
    };
    // Seen, not kept.
    k.show_lights(&new).unwrap();
    assert_eq!(sim.with(|f| (f.matrix.unwrap()[0], f.kept.2)), (7, None));
    assert_eq!(k.state.lights, was);
    // Kept, with the brightness the keyboard could do.
    k.apply(Change::Lights(new)).unwrap();
    assert_eq!((k.state.lights.back.unwrap().level, k.state.lights.matrix.unwrap().brightness), (127, 200));
    assert_eq!(sim.with(|f| f.kept.2), sim.with(|f| f.matrix));
    let undo = Change::Lights(was);
    k.apply(undo).unwrap();
    assert_eq!(k.state.lights, was);
    // A keyboard without lights has none, and takes none.
    let mut k = Keyboard::open(Sim::new()).unwrap();
    assert!(k.state.lights.is_none());
    assert!(matches!(k.apply(Change::Lights(new)), Err(Error::Invalid(_))));
}

#[test]
fn firmware_settings() {
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    // The unknown one is not shown.
    assert_eq!(k.state.settings.len(), glove_keyboard::settings::SETTINGS.len());
    assert_eq!((k.state.setting(7), k.state.setting(999)), (Some(200), None));
    let c = Change::Settings(vec![(7, 180), (21, 0b10_0000_0001), (22, 1)]);
    let undo = k.state.undo_of(&c).unwrap();
    k.apply(c).unwrap();
    assert_eq!([7, 21, 22].map(|i| k.state.setting(i).unwrap()), [180, 0b10_0000_0001, 1]);
    assert_eq!(Keyboard::open(sim.clone()).unwrap().state, k.state);
    k.apply(undo).unwrap();
    assert_eq!(k.state.setting(21), Some(0));
    for bad in [(7, 70_000), (8, 1), (999, 1), (22, 2)] {
        assert!(matches!(k.apply(Change::Settings(vec![bad])), Err(Error::Invalid(_))), "{bad:?}");
    }
    let first = k.state.settings.clone();
    k.apply(Change::Settings(vec![(7, 500), (2, 10)])).unwrap();
    let undo = k.state.undo_of(&Change::ResetSettings).unwrap();
    k.apply(Change::ResetSettings).unwrap();
    assert_eq!(k.state.settings, first);
    k.apply(undo).unwrap();
    assert_eq!((k.state.setting(7), k.state.setting(2)), (Some(500), Some(10)));
    // A firmware from before them.
    let old = Sim::new();
    old.with(|f| f.extended = 3);
    assert!(Keyboard::open(old).unwrap().state.settings.is_empty());
}

#[test]
fn files_with_lights_and_settings() {
    let sim = with_lights();
    let mut k = Keyboard::open(sim).unwrap();
    let file = Profile::of(&k.state, "x");
    let file = Profile::parse(&serde_json::to_vec(&file).unwrap()).unwrap();
    assert!(file.plan(&k.state).changes.is_empty());
    let mut l = k.state.lights;
    l.matrix.as_mut().unwrap().hue = 77;
    k.apply(Change::Lights(l)).unwrap();
    k.apply(Change::Settings(vec![(7, 333)])).unwrap();
    let p = file.plan(&k.state);
    assert_eq!((p.changes.len(), p.skipped), (2, 0));
    for c in p.changes {
        k.apply(c).unwrap();
    }
    assert!(file.plan(&k.state).changes.is_empty());
    // One without lights leaves them out; an effect it does not have, too.
    let plain = Keyboard::open(Sim::new()).unwrap().state;
    assert!(!file.plan(&plain).changes.iter().any(|c| matches!(c, Change::Lights(_))));
    let few = with_lights();
    few.with(|f| (f.effects, f.matrix) = (vec![5], Some([5, 0, 1, 1, 1, 1])));
    let few = Keyboard::open(few).unwrap().state;
    let p = file.plan(&few);
    assert_eq!((p.changes.len(), p.skipped), (0, 1));
}

#[test]
fn keys_pressed() {
    let sim = Sim::new();
    let mut k = Keyboard::open(sim.clone()).unwrap();
    assert!(k.state.can_test());
    // Locked, the answer is the question: no key.
    sim.with(|f| f.pressed = vec![(0, 0), (9, 5)]);
    assert_eq!(k.pressed(), Ok(vec![]));
    sim.with(|f| f.unlocked = true);
    assert_eq!(k.pressed(), Ok(vec![(0, 0), (9, 5)]));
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

#[test]
fn the_thread_unlocks_and_locks_again() {
    let sim = Sim::new();
    let mut w = Events(Worker::fake(sim.clone(), None).unwrap(), Default::default());
    let (id, s) = w.wait(|e| if let Event::Found(d, Ok(s)) = e { Some((d.id, s)) } else { None });
    let mut m = s.macros.clone();
    m[0] = hello();
    // Nobody holds the keys: nothing is missing less, and it can be given up.
    w.0.apply(&id, vec![Change::Macros(m.clone())]);
    for _ in 0..2 {
        let left = w.wait(|e| if let Event::Unlocking { left, total, .. } = e { Some((left, total)) } else { None });
        assert_eq!(left.0, left.1);
    }
    w.0.cancel();
    let applied = |e| if let Event::Applied { done, error, state, .. } = e { Some((done, error, state.locked)) } else { None };
    assert_eq!(w.wait(applied), (0, Some(Error::Cancelled), true));
    assert!(sim.with(|f| f.waiting && f.macros.iter().all(|b| *b == 0)));
    // It still waits for the keys: even a plain change goes through them.
    sim.with(|f| f.holding = true);
    w.0.apply(&id, vec![set(0, Q, "KC_TAB")]);
    assert_eq!(w.wait(applied), (1, None, true));
    w.0.apply(&id, vec![Change::Macros(m)]);
    assert_eq!(w.wait(applied), (1, None, true));
    assert!(sim.with(|f| !f.unlocked && !f.waiting && f.macros[0] == b'o'));
    // One that needs no unlock does not ask for it.
    sim.with(|f| f.holding = false);
    w.0.apply(&id, vec![dance(0)]);
    assert_eq!(w.wait(applied), (1, None, true));
    // Opened in the middle of an unlock left by another program.
    sim.with(|f| f.waiting = true);
    assert_eq!(Keyboard::open(sim).err(), Some(Error::Waiting));
}

#[test]
fn the_thread_tests_the_keys() {
    let sim = Sim::new();
    sim.with(|f| f.holding = true);
    let mut w = Events(Worker::fake(sim.clone(), None).unwrap(), Default::default());
    let id = w.wait(|e| if let Event::Found(d, Ok(_)) = e { Some(d.id) } else { None });
    w.0.test(&id);
    let keys = |e| if let Event::Pressed { keys, .. } = e { Some(keys) } else { None };
    assert!(w.wait(keys).is_empty());
    sim.with(|f| f.pressed = vec![(1, 1)]);
    assert_eq!(w.wait(keys), [(1, 1)]);
    sim.with(|f| f.pressed.clear());
    assert!(w.wait(keys).is_empty());
    w.0.cancel();
    assert_eq!(w.wait(|e| if let Event::Tested { error, state, .. } = e { Some((error, state.locked)) } else { None }), (None, true));
    assert!(sim.with(|f| !f.unlocked));
    // The program ends in the middle of a test: the keyboard is not left open.
    w.0.test(&id);
    w.wait(keys);
    assert!(sim.with(|f| f.unlocked));
    drop(w);
    assert!(sim.with(|f| !f.unlocked));
}

/// The steps of a firmware until the last one.
fn flash_steps(w: &mut Events) -> Vec<Flash> {
    let mut v = Vec::new();
    loop {
        let f = w.wait(|e| if let Event::Flash(f) = e { Some(f) } else { None });
        let end = matches!(f, Flash::Back { .. } | Flash::NotBack | Flash::Failed(_));
        v.push(f);
        if end {
            return v;
        }
    }
}

#[test]
fn a_firmware_is_written_once_to_the_new_disk() {
    let sim = Sim::new();
    let uid = sim.with(|f| f.uid);
    // One that was there before it was asked for.
    sim.with(|f| f.boot.disks = vec!["old".into()]);
    let mut w = Events(Worker::fake(sim.clone(), None).unwrap(), Default::default());
    w.wait(|e| if let Event::Found(_, Ok(_)) = e { Some(()) } else { None });
    let image = Arc::new(Image::parse(sample(uid, 64)).unwrap());
    w.0.arm(image.clone(), Some(uid));
    let step = |e| if let Event::Flash(f) = e { Some(f) } else { None };
    assert_eq!(w.wait(step), Flash::Waiting { old: 1, new: 0 });
    // The old one still there, then two new ones: no guess is made.
    sim.with(|f| f.boot.disks.push("new".into()));
    assert_eq!(w.wait(step), Flash::Waiting { old: 1, new: 1 });
    sim.with(|f| f.boot.disks = vec!["new".into(), "other".into()]);
    assert_eq!(w.wait(step), Flash::Waiting { old: 0, new: 2 });
    assert!(sim.with(|f| f.boot.written.is_empty()));
    sim.with(|f| (f.boot.disks, f.gone) = (vec!["new".into()], true));
    let steps = flash_steps(&mut w);
    assert!(matches!(steps.last(), Some(Flash::Back { .. })), "{steps:?}");
    assert!(steps.contains(&Flash::Written));
    let written = sim.with(|f| f.boot.written.clone());
    assert_eq!(written, [("new".to_string(), image.bytes().to_vec())]);
    // Another disk later gets nothing.
    sim.with(|f| f.boot.disks = vec!["later".into()]);
    w.wait(|e| if let Event::Disks(1) = e { Some(()) } else { None });
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(sim.with(|f| f.boot.written.len()), 1);
}

#[test]
fn a_firmware_given_up_or_cut() {
    let sim = Sim::new();
    let uid = sim.with(|f| f.uid);
    let mut w = Events(Worker::fake(sim.clone(), None).unwrap(), Default::default());
    let image = Arc::new(Image::parse(sample(uid, 64)).unwrap());
    let step = |e| if let Event::Flash(f) = e { Some(f) } else { None };
    w.0.arm(image.clone(), Some(uid));
    w.wait(step);
    w.0.disarm();
    // Answered after it: the firmware is given up by now.
    w.0.copy("none", std::env::temp_dir());
    w.wait(|e| if let Event::Copied { .. } = e { Some(()) } else { None });
    sim.with(|f| f.boot.disks = vec!["new".into()]);
    std::thread::sleep(Duration::from_millis(900));
    assert!(sim.with(|f| f.boot.written.is_empty()));
    // The cable out in the middle is never a success, even if the keyboard answers later.
    sim.with(|f| (f.boot.disks, f.boot.cut) = (vec![], Some(9000)));
    w.0.arm(image, Some(uid));
    w.wait(step);
    sim.with(|f| (f.boot.disks, f.gone) = (vec!["new".into()], true));
    assert!(matches!(flash_steps(&mut w).last(), Some(Flash::Failed(_))));
    // The program ends in the middle of a write: it is finished first.
    sim.with(|f| (f.boot.written, f.boot.slow) = (vec![], Duration::from_millis(250)));
    let image = Arc::new(Image::parse(sample(uid, 64)).unwrap());
    w.0.arm(image.clone(), Some(uid));
    w.wait(|e| if let Event::Flash(Flash::Waiting { .. }) = e { Some(()) } else { None });
    sim.with(|f| f.boot.disks = vec!["again".into()]);
    w.wait(|e| if let Event::Flash(Flash::Writing { .. }) = e { Some(()) } else { None });
    drop(w);
    assert_eq!(sim.with(|f| f.boot.written[0].1.len()), image.bytes().len());
}

#[test]
fn the_copy_before_a_firmware() {
    let folder = std::env::temp_dir().join(format!("glove-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let sim = with_lights();
    let mut w = Events(Worker::fake(sim.clone(), None).unwrap(), Default::default());
    let id = w.wait(|e| if let Event::Found(d, Ok(_)) = e { Some(d.id) } else { None });
    let copied = |e| if let Event::Copied { result, .. } = e { Some(result) } else { None };
    // Changed by another program meanwhile: the copy has what is in the keyboard now.
    sim.with(|f| f.map[1] = 9);
    w.0.copy(&id, folder.clone());
    let a = w.wait(copied).unwrap();
    let state = Keyboard::open(sim.clone()).unwrap().state;
    assert!(Profile::load(&a).unwrap().plan(&state).changes.is_empty());
    // A second one does not go over the first.
    w.0.copy(&id, folder.clone());
    assert_ne!(w.wait(copied).unwrap(), a);
    sim.with(|f| f.faults.extend([Fault::Late; 12]));
    w.0.copy(&id, folder.clone());
    assert!(matches!(w.wait(copied), Err(CopyError::Keyboard(_))));
    let _ = std::fs::remove_dir_all(&folder);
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
        println!(
            "{}: {} keys, {} layers, {} macros in {} bytes, {:?} entries, {} settings, lights {:?}, read in {:?}",
            d.name,
            k.state.definition.keys.len(),
            k.state.layers,
            k.state.macros.len(),
            k.state.macro_size,
            KINDS.map(|x| k.state.entries(x).len()),
            k.state.settings.len(),
            k.state.lights,
            start.elapsed()
        );
        let again = Keyboard::open(HidRaw::open(&d.path).unwrap()).unwrap();
        assert_eq!(k.state, again.state);
        assert!(Profile::of(&k.state, &d.name).plan(&k.state).changes.is_empty());
    }
}
