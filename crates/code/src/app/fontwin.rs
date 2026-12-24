//! The window to choose the font of the editor (Preferências ▸ Editor ▸ Fonte): the families
//! installed, the fixed-width ones first (a box shows all), each with a line of code in it.

use glove_config::tr;
use glove_ui::paint::draw::{rgba, solid};
use glove_ui::paint::Fonts;
use glove_ui::{Rect, Ui, WindowOptions};
use std::collections::HashMap;

pub const WIN: u32 = 11;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Fonte do Editor").into(), app_id: "glove.Code".into(), size: (560, 500), fixed: false, min_size: Some((420, 340)) }
}

/// What the window asks of the app.
pub enum Done {
    None,
    /// Use this family.
    Pick(String),
    Cancel,
}

const SAMPLE: &str = "fn main() { let x = 0O1lI; } // {[(<>)]} == != ->";

pub struct FontWin {
    families: Vec<(String, bool)>,
    query: String,
    mono_only: bool,
    sel: String,
    first: String,
    scroll: f32,
    previews: HashMap<String, Option<Fonts>>,
    fresh: bool,
}

/// The installed families, with whether each has a fixed width (fontconfig's spacing, or the
/// name says so: Noto Sans Mono has no spacing).
fn families() -> Vec<(String, bool)> {
    let mono: std::collections::HashSet<String> = std::process::Command::new("fc-list")
        .args([":", "family", "spacing"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (fam, sp) = l.rsplit_once(":spacing=")?;
            matches!(sp.trim(), "100" | "90" | "110").then(|| fam.split(',').next().unwrap_or("").trim().replace("\\-", "-"))
        })
        .collect();
    glove_ui::installed_families()
        .into_iter()
        .map(|f| {
            let l = f.to_lowercase();
            // Fonts of symbols say they are fixed, but write no code.
            let symbols = ["emoji", "signwriting", "symbol", "math", "music", "braille"].iter().any(|k| l.contains(k));
            let m = !symbols && mono.contains(&f) || ["mono", "code", "console", "courier", "fixed", "terminal", "hack", "iosevka", "consolas"].iter().any(|k| l.contains(k));
            (f, m)
        })
        .collect()
}

impl FontWin {
    pub fn new(current: &str) -> Self {
        let families = families();
        let mono_only = families.iter().find(|f| f.0 == current).is_none_or(|f| f.1);
        Self { families, query: String::new(), mono_only, sel: current.to_string(), first: current.to_string(), scroll: -1.0, previews: HashMap::new(), fresh: true }
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        let (w, h) = (ui.c.w, ui.c.h);
        let pad = 14.0;
        let ink = ui.theme.text;
        let dim = rgba(120, 120, 128, 255);
        let mut done = Done::None;
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            return Done::Cancel;
        }
        let fresh = std::mem::take(&mut self.fresh);
        let field = Rect::new(pad, pad, w - 2.0 * pad - 200.0, 24.0);
        ui.text_field_in(field, &mut self.query, fresh);
        if self.query.is_empty() && ui.focus_token().is_none() {
            ui.fonts.draw(ui.c, tr!("Buscar fonte…"), field.x + 8.0, field.y + 16.0, 12.0, false, rgba(150, 150, 158, 255));
        }
        let mut all = !self.mono_only;
        ui.area(Rect::new(field.x + field.w + 12.0, pad + 2.0, 190.0, 24.0), |ui| {
            ui.checkbox(&mut all, tr!("Mostrar todas"));
        });
        if all == self.mono_only {
            self.mono_only = !all;
            self.scroll = -1.0;
        }
        let q = self.query.trim().to_lowercase();
        let rows: Vec<String> = self.families.iter().filter(|f| (!self.mono_only || f.1) && (q.is_empty() || f.0.to_lowercase().contains(&q))).map(|f| f.0.clone()).collect();
        let list = Rect::new(pad, field.y + field.h + 10.0, w - 2.0 * pad, h - (field.y + field.h + 10.0) - 54.0);
        ui.sunken(list);
        let row = 46.0;
        // At the start, the current family in view.
        if self.scroll < 0.0 {
            let at = rows.iter().position(|f| *f == self.sel).unwrap_or(0) as f32 * row;
            self.scroll = (at - list.h / 2.0 + row / 2.0).max(0.0);
        }
        let sc = ui.scroll_in(list);
        let content = rows.len() as f32 * row;
        self.scroll = (self.scroll + sc).clamp(0.0, (content - list.h).max(0.0));
        let old = super::CodeApp::clip(ui, list);
        // The previews are read a few per frame, so a long list does not stop the window.
        let mut loaded = 0;
        let mut more = false;
        for (n, fam) in rows.iter().enumerate() {
            let y = list.y + n as f32 * row - self.scroll;
            if y + row < list.y || y > list.y + list.h {
                continue;
            }
            let rr = Rect::new(list.x + 1.0, y, list.w - 2.0, row);
            let on = *fam == self.sel;
            let hit = ui.hit(rr);
            if on {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ui.theme.accent));
            } else if n > 0 {
                ui.c.fill_rect(list.x + 10.0, y, list.w - 20.0, 1.0, &solid(rgba(128, 128, 134, 40)));
            }
            let (t1, t2) = if on { (rgba(255, 255, 255, 255), rgba(235, 240, 255, 255)) } else { (ink, dim) };
            ui.fonts.draw(ui.c, fam, rr.x + 11.0, y + 17.0, 12.0, true, t1);
            if !self.previews.contains_key(fam) {
                if loaded < 3 {
                    self.previews.insert(fam.clone(), Fonts::load_family(fam));
                    loaded += 1;
                } else {
                    more = true;
                }
            }
            match self.previews.get(fam) {
                Some(Some(f)) => {
                    let s = f.ellipsize(SAMPLE, 14.0, false, rr.w - 22.0);
                    f.draw(ui.c, &s, rr.x + 11.0, y + 37.0, 14.0, false, t2);
                }
                Some(None) => ui.fonts.draw(ui.c, tr!("(não abre)"), rr.x + 11.0, y + 37.0, 11.0, false, t2),
                None => {}
            }
            if hit.clicked {
                self.sel = fam.clone();
            }
            if hit.double {
                done = Done::Pick(fam.clone());
            }
        }
        ui.c.set_clip(old);
        ui.sunken_edge(list);
        if rows.is_empty() {
            ui.fonts.draw(ui.c, tr!("Nenhuma fonte com esse nome."), list.x + 12.0, list.y + 24.0, 12.0, false, dim);
        }
        if more {
            ui.redraw = true;
        }
        // The buttons.
        let by = h - 40.0;
        ui.area(Rect::new(pad, by + 4.0, w - 260.0, 24.0), |ui| {
            ui.small(&tr!("Agora: {}", self.first));
        });
        ui.area(Rect::new(w - pad - 200.0, by, 200.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr!("Cancelar")) {
                    done = Done::Cancel;
                }
                if ui.default_button(tr!("Usar")) || ui.keys().iter().any(|k| k.combo == "Return") {
                    done = Done::Pick(self.sel.clone());
                }
            });
        });
        done
    }
}
