//! The editor against a keyboard that does not exist, drawn off the screen.
//! GLOVE_SHOTS=FOLDER keeps the pictures.

use std::time::{Duration, Instant};

use glove_keyboard::sim::{Fault, Sim};
use glove_ui::paint::gpu::{replay, GCmd};
use glove_ui::paint::{tiny_skia::Pixmap, Variant};
use glove_ui::ui::{headless_gpu_frame, Input, Memory};

use super::*;

const SIZE: (f32, f32) = (1000.0, 720.0);

struct Test {
    k: Keyboards,
    mem: Memory,
    config: glove_config::Keyboard,
    variant: Variant,
}

impl Test {
    fn new(sim: &Sim) -> Self {
        let k = Keyboards { worker: Some(Worker::fake(sim.clone(), None).unwrap()), watched: true, ..Default::default() };
        let mut t = Self { k, mem: Memory::default(), config: Default::default(), variant: Variant::Moderno };
        t.until(|k| k.state().is_some());
        t
    }

    fn until(&mut self, f: impl Fn(&Keyboards) -> bool) {
        let end = Instant::now() + Duration::from_secs(8);
        while !f(&self.k) {
            assert!(Instant::now() < end, "did not happen");
            std::thread::sleep(Duration::from_millis(2));
            self.k.poll();
        }
    }

    /// A frame: nothing of it may be painted on the CPU. False without fonts.
    fn frame(&mut self, input: Input, shot: &str) -> bool {
        let Some(cmds) = headless_gpu_frame(self.variant, SIZE.0, SIZE.1, 1.5, &input, &mut self.mem, |ui| self.k.window(ui, &self.config)) else { return false };
        let images: Vec<_> = cmds.iter().filter_map(|c| if let GCmd::Image { x, y, w, h, .. } = c { Some((*x, *y, *w, *h)) } else { None }).collect();
        assert!(images.is_empty(), "{shot}: painted on the CPU at {images:?}");
        if let (Some(dir), false) = (std::env::var_os("GLOVE_SHOTS"), shot.is_empty()) {
            let mut pm = Pixmap::new((SIZE.0 * 1.5) as u32, (SIZE.1 * 1.5) as u32).unwrap();
            replay(&cmds, &mut pm);
            pm.save_png(PathBuf::from(dir).join(format!("{shot}.png"))).unwrap();
        }
        true
    }

    fn click(&mut self, x: f32, y: f32) {
        for (pressed, released) in [(true, false), (false, true)] {
            self.frame(Input { inside: true, pos: (x, y), pressed, released, down: pressed, clicks: 1, ..Default::default() }, "");
        }
    }

    fn code(&self, layer: u8, part: Part) -> String {
        self.k.state().unwrap().code(layer, part).unwrap().name()
    }
}

const Q: Part = Part::Key { row: 1, col: 1 };

#[test]
fn looks() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    for (v, name) in [(Variant::Moderno, "modern"), (Variant::ModernoEscuro, "dark"), (Variant::Claro, "classic")] {
        t.variant = v;
        t.k.selected = Some(Q);
        for g in 0..8 {
            t.k.group = g;
            if !t.frame(Input::default(), &if g == 0 || v == Variant::ModernoEscuro { format!("{name}-{g}") } else { String::new() }) {
                return;
            }
        }
    }
    t.k.search = "vol".into();
    t.frame(Input::default(), "search");
}

/// A keyboard with turned thumb keys and a knob.
#[test]
fn turned_keys() {
    let json = r#"{"matrix":{"rows":2,"cols":4},"layouts":{"labels":["Split Space",["Bottom Row","ANSI","ISO"]],"keymap":[["0,0","0,1","0,2",{"x":2},"0,0\n\n\n\n\n\n\n\n\ne","0,1\n\n\n\n\n\n\n\n\ne"],[{"r":20,"rx":3,"ry":2,"w":1.5},"1,0"],[{"y":-1,"x":1.5},"1,1"],[{"r":-25,"rx":6,"ry":2.5},"1,2"]]}}"#;
    let mut packed = Vec::new();
    // As the keyboards send it; without the xz program there is nothing to test.
    let p = std::process::Command::new("xz").arg("-c").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn();
    let Ok(mut p) = p else { return };
    use std::io::{Read, Write};
    p.stdin.take().unwrap().write_all(json.as_bytes()).unwrap();
    p.stdout.take().unwrap().read_to_end(&mut packed).unwrap();
    p.wait().unwrap();
    let sim = Sim::new();
    sim.with(|f| {
        f.packed = packed;
        (f.knobs, f.knob_codes) = (1, vec![[0, 0xA9, 0, 0xAA]; 4]);
        f.map = [4u16, 5, 6, 0, 0x4128, 0x2204, 0x2C, 0].repeat(4).iter().flat_map(|v| v.to_be_bytes()).collect();
    });
    let mut t = Test::new(&sim);
    t.k.selected = Some(Part::Key { row: 1, col: 1 });
    t.frame(Input::default(), "turned");
    t.k.group = 8;
    t.frame(Input::default(), "assembly");
    let d = t.k.state().unwrap().definition.clone();
    let mut chosen = d.split_options(t.k.state().unwrap().options);
    chosen[0] = 1;
    t.k.send(vec![Change::Options(d.join_options(&chosen))], Why::Edit);
    t.until(|k| k.sent.is_none());
    assert_eq!(t.k.state().unwrap().options, d.join_options(&chosen));
}

#[test]
fn change_undo_and_restore() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    if !t.frame(Input::default(), "") {
        return;
    }
    let before = sim.with(|f| f.map.clone());
    let saved = Profile::of(t.k.state().unwrap(), "x");
    // A click on the drawing: the key at the top left of the matrix.
    let d = t.k.state().unwrap().definition.clone();
    let (mut found, mut y) = (false, 90.0);
    while !found && y < 370.0 {
        t.click(205.0, y);
        found = t.k.selected.is_some();
        y += 20.0;
    }
    assert!(found && d.keys.iter().any(|k| Some(k.what) == t.k.selected));
    t.k.selected = Some(Q);
    // The first key of the palette (A).
    t.click(30.0, 84.0 + (720.0 - 136.0) * 0.5 + 10.0 + 70.0 + 15.0);
    let start = Instant::now();
    t.until(|k| k.sent.is_none());
    assert!(start.elapsed() < Duration::from_millis(100));
    assert_eq!(t.code(0, Q), "KC_A");
    t.k.undo_last();
    t.until(|k| k.sent.is_none());
    assert_eq!(sim.with(|f| f.map.clone()), before);
    // Restoring shows what changes and only then writes.
    for l in 0..4 {
        t.k.send(vec![Change::Key { layer: l, part: Q, code: key("KC_F5") }], Why::Edit);
        t.until(|k| k.sent.is_none());
    }
    let file = std::env::temp_dir().join(format!("glove-prefs-{}.glovekbd", std::process::id()));
    saved.save(&file).unwrap();
    t.k.load(&file);
    let writes = sim.with(|f| f.writes);
    t.frame(Input::default(), "restore");
    assert_eq!((t.k.preview.as_ref().unwrap().all.len(), sim.with(|f| f.writes)), (4, writes));
    let all = t.k.preview.take().unwrap().all;
    t.k.send(all.clone(), Why::Restore);
    t.until(|k| k.sent.is_none());
    assert_eq!(sim.with(|f| f.map.clone()), before);
    t.k.load(&file);
    assert!(t.k.preview.is_none());
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn out_in_the_middle_of_a_restore() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    let before = sim.with(|f| f.map.clone());
    let list = |name| (0..4).map(|layer| Change::Key { layer, part: Q, code: key(name) }).collect::<Vec<_>>();
    // Late answers are asked again; the cable goes out at the first change of the second restore.
    sim.with(|f| f.faults.extend([Fault::Late, Fault::Late]));
    t.k.send(list("KC_F5"), Why::Restore);
    t.until(|k| k.sent.is_none());
    assert!(t.k.stopped.is_none());
    sim.with(|f| f.faults.push_back(Fault::Gone));
    t.k.send(list("KC_F6"), Why::Restore);
    t.until(|k| k.stopped.is_some());
    t.until(|k| k.state().is_none());
    t.frame(Input::default(), "gone");
    sim.with(|f| f.gone = false);
    t.until(|k| k.state().is_some());
    t.frame(Input::default(), "back");
    let rest = t.k.stopped.take().unwrap().rest;
    assert_eq!(rest.len(), 4);
    t.k.send(rest, Why::Restore);
    t.until(|k| k.sent.is_none());
    assert_eq!(t.code(3, Q), "KC_F6");
    // Both restores can be undone.
    for _ in 0..2 {
        t.k.undo_last();
        t.until(|k| k.sent.is_none());
    }
    assert_eq!(sim.with(|f| f.map.clone()), before);
}

/// Every name written in the palette exists (an unknown one panics).
#[test]
fn palette_names() {
    for g in 0..7 {
        assert!(!group(g, 4).is_empty());
    }
}

/// The tab: with a keyboard, and with one the system does not let open.
#[test]
fn the_tab() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    assert!(t.k.visible());
    let mut dev = t.k.boards[0].dev.clone();
    dev.id.push('2');
    t.k.boards.push(Board { dev: dev.clone(), state: Err(Error::NoAccess) });
    dev.id.push('3');
    t.k.boards.push(Board { dev, state: Err(Error::NotCompatible) });
    assert_eq!(t.k.boards.iter().filter(|b| shown(b)).count(), 2);
    let h = t.k.tab_height();
    let mut end = 0.0;
    let cmds = headless_gpu_frame(t.variant, 620.0, h, 1.5, &Input::default(), &mut t.mem, |ui| {
        ui.area(Rect::new(20.0, 10.0, 580.0, h - 10.0), |ui| {
            t.k.tab(ui);
            end = ui.cursor().1;
        })
    });
    let Some(cmds) = cmds else { return };
    assert!(!cmds.iter().any(|c| matches!(c, GCmd::Image { .. })));
    assert!(end <= h, "{end} of {h}");
    if let Some(dir) = std::env::var_os("GLOVE_SHOTS") {
        let mut pm = Pixmap::new(930, (h * 1.5) as u32).unwrap();
        replay(&cmds, &mut pm);
        pm.save_png(PathBuf::from(dir).join("tab.png")).unwrap();
    }
    t.k.boards.retain(|b| !shown(b));
    assert!(!t.k.visible());
}

use super::extras::Line;
use glove_keyboard::extras::{Entry, Step};

fn entry(kind: Kind, codes: &[&str], numbers: &[u16]) -> Entry {
    Entry { kind, codes: codes.iter().map(|c| if *c == "TD(0)" { Code::TapDance(0) } else { key(c) }).collect(), numbers: numbers.to_vec() }
}

/// Each page, empty and with something, and the pick of a key in the palette.
#[test]
fn pages_of_entries() {
    let sim = Sim::new();
    sim.with(|f| f.entries[3] = vec![[0; 10]; 32]);
    let mut t = Test::new(&sim);
    let modes = Keyboards::modes(t.k.state().unwrap());
    assert_eq!(modes.len(), 8);
    for (kind, codes, numbers) in [
        (Kind::Dance, &["KC_ESCAPE", "KC_LEFT_CTRL", "KC_GRAVE", "KC_NO"][..], &[200][..]),
        (Kind::Combo, &["KC_J", "KC_K", "KC_NO", "KC_NO", "KC_ESCAPE"], &[]),
        (Kind::Override, &["KC_BACKSPACE", "KC_DELETE"], &[0xFFFF, 0x22, 0, 0x22, 0x87]),
        (Kind::Repeat, &["KC_A", "KC_B"], &[0, 8]),
    ] {
        t.k.go(Mode::Entries(kind));
        t.k.field = Some(0);
        if !t.frame(Input::default(), &format!("{kind:?}-empty")) {
            return;
        }
        // The A of the palette goes to the place, with the usual numbers.
        t.click(30.0, 84.0 + (720.0 - 136.0) * 0.5 + 10.0 + 70.0 + 15.0);
        t.until(|k| k.sent.is_none());
        let first = t.k.state().unwrap().entries(kind)[0].clone();
        assert_eq!(first.codes[0], key("KC_A"));
        assert!(kind == Kind::Combo || first.numbers.iter().any(|n| *n != 0), "{kind:?}");
        let e = entry(kind, codes, numbers);
        t.k.send(vec![Change::Entry { index: 0, entry: e.clone() }], Why::Edit);
        t.until(|k| k.sent.is_none());
        assert_eq!(t.k.state().unwrap().entries(kind)[0], e);
        t.frame(Input::default(), &format!("{kind:?}"));
        t.k.go(Mode::Keys);
        for _ in 0..2 {
            t.k.undo_last();
            t.until(|k| k.sent.is_none());
        }
        assert_eq!(t.k.mode, Mode::Entries(kind));
        assert!(t.k.state().unwrap().entries(kind)[0].is_empty());
    }
    t.variant = Variant::ModernoEscuro;
    t.k.go(Mode::Entries(Kind::Override));
    t.frame(Input::default(), "Override-dark");
    assert!(sim.with(|f| f.entries.iter().flatten().all(|e| *e == [0; 10])));
}

#[test]
fn macros() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    (t.config.layout, t.config.variant) = ("br".into(), String::new());
    t.k.go(Mode::Macros);
    if !t.frame(Input::default(), "macros-empty") {
        return;
    }
    let line = |what, text: &str, code| {
        let mut l = Line::new(what);
        (l.text, l.code) = (text.into(), code);
        l
    };
    let state = t.k.state().unwrap().clone();
    t.k.draft.as_mut().unwrap().lines[0] = vec![line(0, "Olá, atenção/", NONE), line(1, "", NONE), line(4, "500", NONE), line(2, "", key("KC_LEFT_CTRL"))];
    // The key is missing: nothing can be written.
    t.frame(Input::default(), "macros-missing");
    assert_eq!((t.k.macro_footer(&state).1, t.k.macro_footer(&state).2), (true, false));
    t.k.field = Some(1);
    t.k.put(&state, key("KC_ENTER"));
    assert!(t.k.macro_footer(&state).2);
    t.frame(Input::default(), "macros");
    // Given up: the draft is still there, and the keyboard has nothing new.
    t.k.write_macros(&state);
    t.until(|k| k.unlocking.is_some());
    t.frame(Input::default(), "unlock");
    // The keys held (Esc and 1) type in the window too: they do nothing.
    let typed = Input { keys: vec![glove_ui::ui::KeyPress { key: UiKey::Escape, combo: "Escape".into() }], ..Default::default() };
    t.frame(typed, "");
    assert!(t.k.unlocking.is_some());
    t.k.worker.as_ref().unwrap().cancel();
    t.until(|k| k.sent.is_none());
    t.frame(Input::default(), "cancelled");
    assert!(t.k.unlocking.is_none() && t.k.draft.as_ref().unwrap().dirty());
    assert!(sim.with(|f| f.macros.iter().all(|b| *b == 0)));
    // Now the keys are held.
    sim.with(|f| f.holding = true);
    t.k.write_macros(&state);
    t.until(|k| k.sent.is_none());
    t.frame(Input::default(), "macros-written");
    assert!(!t.k.draft.as_ref().unwrap().dirty());
    let steps = t.k.state().unwrap().macros[0].clone();
    // In the ABNT2 the á is the accent and the letter, the ç the ; of the US layout.
    assert_eq!(steps[0], Step::Type("Ol[a, aten;'ao".into()));
    assert_eq!(steps[2..], [Step::Tap(key("KC_ENTER")), Step::Pause(500), Step::Down(key("KC_LEFT_CTRL"))]);
    assert!(sim.with(|f| !f.unlocked));
    // A draft being edited survives another change, and too much text does not go.
    t.k.draft.as_mut().unwrap().lines[1] = vec![line(0, &"x".repeat(3000), NONE)];
    t.k.send(vec![Change::Key { layer: 0, part: Q, code: Code::Named(0x7700) }], Why::Edit);
    t.until(|k| k.sent.is_none());
    t.frame(Input::default(), "");
    let state = t.k.state().unwrap().clone();
    assert!(t.k.draft.as_ref().unwrap().changed(1) && !t.k.macro_footer(&state).2);
    // The same macro in another layout: the keys are the same, the letters are not.
    t.k.draft = None;
    t.config.layout = "us".into();
    t.frame(Input::default(), "");
    assert_eq!(t.k.draft.as_ref().unwrap().lines[0][0].text, "Ol[a, aten;'ao");
}

fn with_lights() -> Sim {
    let sim = Sim::new();
    sim.with(|f| {
        f.packed = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../keyboard/tests/data/lights.definition.xz")).unwrap();
        (f.back, f.glow, f.matrix) = ([255, 0], [1, 1, 2, 200, 200], Some([6, 0, 128, 140, 220, 150]));
        f.effects = (1..=44).collect();
    });
    sim
}

/// Seen while the mouse is down, kept once when it is let go, and one step to undo.
#[test]
fn lights() {
    let sim = with_lights();
    let mut t = Test::new(&sim);
    t.k.go(Mode::Lights);
    if !t.frame(Input::default(), "lights") {
        return;
    }
    let before = sim.with(|f| f.matrix.unwrap());
    // The slider of the hue: heading, color, first line.
    let y = (90..260).step_by(4).find(|y| {
        let at = |x: f32, pressed, released, down| Input { inside: true, pos: (x, *y as f32), pressed, released, down, clicks: 1, ..Default::default() };
        t.frame(at(560.0, true, false, true), "");
        t.frame(at(600.0, false, false, true), "");
        let grabbed = t.k.choosing.lights.is_some();
        if grabbed {
            std::thread::sleep(Duration::from_millis(60));
            t.frame(at(640.0, false, false, true), "");
            let kept = sim.with(|f| f.kept.2);
            let end = Instant::now() + Duration::from_secs(2);
            while sim.with(|f| f.matrix.unwrap()) == before {
                assert!(Instant::now() < end, "not shown while it is moved");
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(sim.with(|f| f.kept.2), kept);
        }
        t.frame(at(640.0, false, true, false), "");
        grabbed
    });
    assert!(y.is_some());
    t.frame(Input::default(), "");
    t.until(|k| k.sent.is_none());
    assert!(t.k.choosing.lights.is_none());
    assert_ne!(sim.with(|f| f.kept.2).unwrap()[3], before[3]);
    assert_eq!(t.k.undo.values().map(Vec::len).sum::<usize>(), 1);
    t.k.undo_last();
    t.until(|k| k.sent.is_none());
    assert_eq!(sim.with(|f| f.kept.2).unwrap(), before);
    t.k.glow_open = true;
    t.variant = Variant::ModernoEscuro;
    t.frame(Input::default(), "lights-glow");
}

#[test]
fn settings() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    t.k.go(Mode::Settings);
    if !t.frame(Input::default(), "settings-0") {
        return;
    }
    for i in 1..9 {
        t.k.at[5] = i;
        t.frame(Input::default(), &format!("settings-{i}"));
    }
    // Every setting has its text and its place.
    t.k.at[5] = 0;
    // The + of the first number.
    let x = 20.0 + 274.0 + (960.0 - 274.0 - 210.0) + 102.0 + 13.0;
    t.click(x, 73.0);
    t.until(|k| k.sent.is_none());
    assert_eq!(t.k.state().unwrap().setting(7), Some(205));
    t.k.send(vec![Change::ResetSettings], Why::Edit);
    t.until(|k| k.sent.is_none());
    assert_eq!(t.k.state().unwrap().setting(7), Some(200));
    for _ in 0..2 {
        t.k.undo_last();
        t.until(|k| k.sent.is_none());
    }
    assert_eq!(t.k.state().unwrap().setting(7), Some(200));
    // A number typed goes when Enter is pressed.
    let key = |k, combo: &str| Input { keys: vec![glove_ui::ui::KeyPress { key: k, combo: combo.into() }], ..Default::default() };
    t.click(x - 30.0, 73.0);
    t.frame(Input { text: "1".into(), ..Default::default() }, "");
    assert!(t.k.typing.is_some() && t.k.sent.is_none());
    t.frame(key(UiKey::Enter, "Return"), "");
    t.until(|k| k.sent.is_none());
    assert_eq!(t.k.state().unwrap().setting(7), Some(2001));
}

#[test]
fn test_of_the_keys() {
    let sim = Sim::new();
    let mut t = Test::new(&sim);
    t.k.go(Mode::Test);
    t.frame(Input::default(), "test-start");
    // Nobody holds the keys, and it is given up.
    t.k.start_test();
    t.until(|k| k.unlocking.is_some());
    t.frame(Input::default(), "");
    t.k.stop();
    t.until(|k| !k.testing.live);
    assert!(t.k.unlocking.is_none() && t.k.status.is_some());
    sim.with(|f| f.holding = true);
    t.k.start_test();
    for keys in [vec![(0, 0), (0, 1)], vec![(1, 1)], vec![(1, 2), (4, 0)]] {
        sim.with(|f| f.pressed = keys.clone());
        t.until(|k| k.testing.pressed.len() == keys.len());
    }
    // (4, 0) is a place of the matrix without a key.
    assert_eq!(t.k.testing.seen.len(), 4);
    t.frame(Input::default(), "test");
    // No change is made in the middle of it.
    t.k.send(vec![Change::ResetSettings], Why::Edit);
    assert!(t.k.sent.is_none());
    // Another page ends it, and the keyboard is locked again.
    t.k.go(Mode::Keys);
    t.until(|k| !k.testing.live);
    assert!(sim.with(|f| !f.unlocked && !f.waiting));
}
