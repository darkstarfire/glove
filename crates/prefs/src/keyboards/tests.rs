//! The editor against a keyboard that does not exist, drawn off the screen.
//! GLOVE_SHOTS=FOLDER keeps the pictures.

use std::time::{Duration, Instant};

use glove_keyboard::sim::{Fault, Sim};
use glove_ui::paint::gpu::{replay, GCmd};
use glove_ui::paint::{tiny_skia::Pixmap, Variant};
use glove_ui::ui::{headless_gpu_frame, Input, Memory};

use super::*;

const SIZE: (f32, f32) = (1000.0, 640.0);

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
        for g in 0..7 {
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
    t.k.group = 7;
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
    let (mut found, mut y) = (false, 60.0);
    while !found && y < 340.0 {
        t.click(205.0, y);
        found = t.k.selected.is_some();
        y += 20.0;
    }
    assert!(found && d.keys.iter().any(|k| Some(k.what) == t.k.selected));
    t.k.selected = Some(Q);
    // The first key of the palette (A).
    t.click(30.0, 56.0 + (640.0 - 108.0) * 0.52 + 10.0 + 70.0 + 15.0);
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
