//! The question when a monitor never seen is connected (`glove-prefs --new-monitor CONNECTOR`,
//! opened by the compositor): where it is next to the main one (right, left, above, below),
//! or mirroring it, and whether it becomes the main one (then: where the old main one is,
//! seen from it). Each choice goes to the desk at once (the settings are saved and the
//! compositor arranges the screens); OK keeps it, Cancel puts back what was there. Either
//! way the monitor counts as seen and is not asked about again.

use glove_config::{tr, Config, Monitor, OutputInfo, OutputsInfo};
use glove_ui::{paint::draw::*, run, App, Rect, Ui, WindowOptions};

const SIDES: [&str; 4] = ["right", "left", "above", "below"];

struct NewMonitor {
    /// The connector of the new monitor, and who it is.
    name: String,
    id: String,
    title: String,
    /// The main one when the question opened, and its name to show.
    main: String,
    main_title: String,
    /// The sizes on the desk (logical), for the drawing.
    main_size: (f32, f32),
    new_size: (f32, f32),
    /// The monitor settings when the question opened (Cancel puts them back).
    before: Monitor,
    side: usize,
    mirror: bool,
    make_main: bool,
    done: bool,
}

/// The size of a monitor on the desk: where it is now, or its preferred resolution at its
/// automatic scale.
fn desk_size(o: &OutputInfo) -> (f32, f32) {
    if o.rect.2 > 0 && o.rect.3 > 0 {
        return (o.rect.2 as f32, o.rect.3 as f32);
    }
    let (w, h) = o.preferred.split('@').next().and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))).unwrap_or((1920.0, 1080.0));
    let s = if o.auto_scale > 0.0 { o.auto_scale as f32 } else { 1.0 };
    (w / s, h / s)
}

fn shown_name(o: &OutputInfo) -> String {
    if o.model.is_empty() { o.description.clone() } else { o.model.clone() }
}

/// The monitor settings for these answers, from the ones before the question.
pub fn arrange(before: &Monitor, new: &str, main: &str, side: &str, mirror: bool, make_main: bool) -> Monitor {
    let mut m = before.clone();
    if mirror {
        m.arrangement = "mirror".into();
        return m;
    }
    m.arrangement = "extend".into();
    if make_main && new != main {
        // The resolution and scale of the main one go with it (`mode`/`scale` are the main
        // one's; the others keep theirs in `others`).
        let theirs = m.others.remove(new).unwrap_or_default();
        let old = (std::mem::take(&mut m.mode), m.scale);
        m.mode = theirs.mode;
        m.scale = theirs.scale;
        m.output = new.to_string();
        let e = m.others.entry(main.to_string()).or_default();
        e.mode = old.0;
        e.scale = old.1;
        e.side = side.to_string();
    } else {
        m.others.entry(new.to_string()).or_default().side = side.to_string();
    }
    m
}

/// Saves the monitor settings (read again first: the rest stays as it is on disk).
fn save_monitor(m: &Monitor) {
    let mut c = Config::load();
    c.monitor = m.clone();
    let _ = c.save();
}

impl NewMonitor {
    fn apply(&self) {
        let mut m = arrange(&self.before, &self.name, &self.main, SIDES[self.side], self.mirror, self.make_main);
        // The question stays open: still not seen (a second session would ask again).
        m.seen = Config::load().monitor.seen;
        save_monitor(&m);
    }

    fn finish(&mut self, keep: bool) {
        let mut m = if keep { Config::load().monitor } else { self.before.clone() };
        let mut seen = Config::load().monitor.seen;
        if !seen.contains(&self.id) {
            seen.push(self.id.clone());
        }
        m.seen = seen;
        save_monitor(&m);
        self.done = true;
    }

    /// The two monitors in small, where they would be; the main one with its menu bar.
    fn draw(&self, ui: &mut Ui, r: Rect) {
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 6.0), &solid(rgba(70, 72, 80, 255)));
        let (main_sz, other_sz) = if self.make_main { (self.new_size, self.main_size) } else { (self.main_size, self.new_size) };
        let other_at = if self.mirror {
            (0.0, 0.0)
        } else {
            match SIDES[self.side] {
                "left" => (-other_sz.0, 0.0),
                "above" => (0.0, -other_sz.1),
                "below" => (0.0, main_sz.1),
                _ => (main_sz.0, 0.0),
            }
        };
        let bb = (other_at.0.min(0.0), other_at.1.min(0.0), (other_at.0 + other_sz.0).max(main_sz.0), (other_at.1 + other_sz.1).max(main_sz.1));
        let (bw, bh) = (bb.2 - bb.0, bb.3 - bb.1);
        let k = ((r.w - 40.0) / bw).min((r.h - 30.0) / bh);
        let (ox, oy) = (r.x + (r.w - bw * k) / 2.0, r.y + (r.h - bh * k) / 2.0);
        let rect_of = |at: (f32, f32), sz: (f32, f32)| Rect::new((ox + (at.0 - bb.0) * k).round(), (oy + (at.1 - bb.1) * k).round(), (sz.0 * k).round(), (sz.1 * k).round());
        let main_is_new = self.make_main;
        let main_r = rect_of((0.0, 0.0), main_sz);
        let other_r = rect_of(other_at, other_sz);
        let boxes = if self.mirror { vec![(main_r, true, true)] } else { vec![(main_r, true, main_is_new), (other_r, false, !main_is_new)] };
        for (b, is_main, is_new) in boxes {
            let face = if is_new { with_alpha(ui.theme.accent, 0.85) } else { rgba(150, 170, 200, 255) };
            ui.c.fill_rect(b.x + 1.0, b.y + 1.0, b.w - 2.0, b.h - 2.0, &solid(face));
            if is_main {
                // The menu bar: the main one.
                ui.c.fill_rect(b.x + 1.0, b.y + 1.0, b.w - 2.0, (b.h * 0.08).clamp(4.0, 8.0), &solid(rgba(250, 250, 252, 255)));
            }
            ui.c.stroke(rrect(b.x + 0.5, b.y + 0.5, b.w - 1.0, b.h - 1.0, 0.0), &solid(if is_new { rgba(20, 40, 90, 255) } else { rgba(20, 20, 24, 255) }), if is_new { 2.0 } else { 1.0 });
            let text = if self.mirror { tr!("Os dois (espelhados)").to_string() } else if is_new { self.title.clone() } else { self.main_title.clone() };
            let px = 11.0;
            let tw = ui.fonts.measure(&text, px, true).min(b.w - 8.0);
            let col = if is_new { rgba(255, 255, 255, 255) } else { rgba(20, 20, 24, 255) };
            ui.fonts.draw(ui.c, &text, b.x + (b.w - tw) / 2.0, b.y + b.h / 2.0 + 4.0, px, true, col);
        }
    }
}

impl App for NewMonitor {
    fn ui(&mut self, ui: &mut Ui) {
        if self.done {
            ui.close = true;
            return;
        }
        let w = ui.c.w;
        ui.space(14.0);
        let pad = 20.0;
        let (_, y) = ui.cursor();
        ui.area(Rect::new(pad, y, w - 2.0 * pad, 0.0), |ui| {
            ui.heading(&tr!("Um monitor novo foi conectado: {}", self.title));
            ui.small(tr!("Onde ele fica? A mesa muda na hora; OK guarda, Cancelar volta ao que estava."));
        });
        let r = Rect::new(pad, y + 50.0, w - 2.0 * pad, 150.0);
        self.draw(ui, r);
        let mut changed = false;
        let col_y = r.y + r.h + 14.0;
        let labels: [String; 4] = if self.make_main {
            [
                tr!("{} fica à direita", self.main_title),
                tr!("{} fica à esquerda", self.main_title),
                tr!("{} fica acima", self.main_title),
                tr!("{} fica abaixo", self.main_title),
            ]
        } else {
            [tr!("À direita do principal").into(), tr!("À esquerda do principal").into(), tr!("Acima do principal").into(), tr!("Abaixo do principal").into()]
        };
        ui.area(Rect::new(pad, col_y, (w - 2.0 * pad) / 2.0, 0.0), |ui| {
            for (i, l) in labels.iter().enumerate() {
                if ui.radio(!self.mirror && self.side == i, l) {
                    self.side = i;
                    self.mirror = false;
                    changed = true;
                }
            }
        });
        ui.area(Rect::new(pad + (w - 2.0 * pad) / 2.0, col_y, (w - 2.0 * pad) / 2.0, 0.0), |ui| {
            if ui.radio(self.mirror, tr!("Espelhar o principal")) {
                self.mirror = true;
                changed = true;
            }
            ui.space(8.0);
            ui.set_enabled(!self.mirror);
            if ui.checkbox(&mut self.make_main, tr!("Usar este monitor como principal")) {
                changed = true;
            }
            ui.set_enabled(true);
            ui.small(tr!("O principal tem a barra de menu e o Dock."));
        });
        if changed {
            self.apply();
            ui.redraw = true;
        }
        // Cancel and OK, at the bottom right.
        let h = ui.c.h;
        ui.area(Rect::new(w - 200.0, h - 44.0, 190.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr!("Cancelar")) {
                    self.finish(false);
                }
                ui.space(10.0);
                if ui.default_button("OK") {
                    self.finish(true);
                }
            });
        });
        if self.done {
            ui.close = true;
        }
    }

    fn close_requested(&mut self) -> bool {
        // Closed by its button: as Cancel.
        if !self.done {
            self.finish(false);
        }
        true
    }
}

pub fn main(name: &str) {
    let info = OutputsInfo::load().unwrap_or_default();
    let Some(new) = info.outputs.iter().find(|o| o.name == name).cloned() else {
        eprintln!("glove-prefs: monitor {name} não está conectado");
        return;
    };
    let main = info.outputs.iter().find(|o| o.primary && o.name != name).or_else(|| info.outputs.iter().find(|o| o.name != name)).cloned().unwrap_or_default();
    let before = Config::load().monitor;
    let side = SIDES.iter().position(|s| *s == before.side_of(name)).unwrap_or(0);
    let app = NewMonitor {
        name: new.name.clone(),
        id: if new.id.is_empty() { new.name.clone() } else { new.id.clone() },
        title: shown_name(&new),
        main: main.name.clone(),
        main_title: shown_name(&main),
        main_size: desk_size(&main),
        new_size: desk_size(&new),
        mirror: before.arrangement == "mirror",
        before,
        side,
        make_main: false,
        done: false,
    };
    let opts = WindowOptions { title: tr!("Monitor Novo").into(), app_id: "glove.Preferences".into(), size: (560, 410), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-prefs: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::arrange;
    use glove_config::Monitor;

    #[test]
    fn the_new_one_on_its_side_or_as_the_main_one() {
        let before = Monitor { output: "eDP-1".into(), mode: "1920x1080@60".into(), scale: 1.25, ..Default::default() };
        let m = arrange(&before, "HDMI-A-1", "eDP-1", "above", false, false);
        assert_eq!((m.arrangement.as_str(), m.side_of("HDMI-A-1"), m.output.as_str()), ("extend", "above", "eDP-1"));
        // The new one is the main one: the old one is on the left of it, with its settings.
        let m = arrange(&before, "HDMI-A-1", "eDP-1", "left", false, true);
        assert_eq!(m.output, "HDMI-A-1");
        assert_eq!((m.mode.as_str(), m.scale), ("", 0.0));
        let old = &m.others["eDP-1"];
        assert_eq!((old.mode.as_str(), old.scale, old.side.as_str()), ("1920x1080@60", 1.25, "left"));
        assert_eq!(m.side_of("eDP-1"), "left");
        let m = arrange(&before, "HDMI-A-1", "eDP-1", "right", true, true);
        assert_eq!((m.arrangement.as_str(), m.output.as_str()), ("mirror", "eDP-1"));
    }
}
