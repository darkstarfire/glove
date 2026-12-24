//! The Language Servers window (Ferramentas da paleta ▸ Servidores das Linguagens…): every
//! server the Glove Code knows, its own and the extensions', with what it is doing, the last
//! lines of its log, and Install, Reinstall and Restart.

use super::ide::{ServerRow, ServerState};
use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::{Rect, Ui, WindowOptions};

pub const WIN: u32 = 10;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Servidores das Linguagens").into(), app_id: "glove.Code".into(), size: (620, 560), fixed: false, min_size: Some((460, 320)) }
}

pub enum Done {
    None,
    Install(&'static str),
    Restart(&'static str),
}

#[derive(Default)]
pub struct ServersWin {
    scroll: f32,
    /// The row with its log open.
    open: Option<&'static str>,
}

impl ServersWin {
    pub fn ui(&mut self, ui: &mut Ui, rows: &[ServerRow]) -> Done {
        let (w, h) = (ui.c.w, ui.c.h);
        let pad = 14.0;
        let ink = rgba(25, 25, 25, 255);
        let dim = rgba(110, 110, 118, 255);
        let list = Rect::new(pad, pad, w - 2.0 * pad, h - 2.0 * pad - 22.0);
        ui.c.fill_rect(list.x, list.y, list.w, list.h, &solid(rgba(255, 255, 255, 255)));
        ui.c.stroke(rrect(list.x + 0.5, list.y + 0.5, list.w - 1.0, list.h - 1.0, 0.0), &solid(rgba(160, 160, 166, 255)), 1.0);
        let heights: Vec<f32> = rows.iter().map(|r| if self.open == Some(r.spec.id) && !r.log.is_empty() { 56.0 + r.log.len() as f32 * 15.0 + 6.0 } else { 56.0 }).collect();
        let content: f32 = heights.iter().sum();
        let sc = ui.scroll_in(list);
        self.scroll = (self.scroll + sc).clamp(0.0, (content - list.h).max(0.0));
        let old = super::CodeApp::clip(ui, list);
        let mut out = Done::None;
        let mut y = list.y - self.scroll;
        for (row, rh) in rows.iter().zip(&heights) {
            let top = y;
            y += rh;
            if top + rh < list.y || top > list.y + list.h {
                continue;
            }
            if top > list.y {
                ui.c.fill_rect(list.x + 10.0, top, list.w - 20.0, 1.0, &solid(rgba(230, 230, 234, 255)));
            }
            // The light of the state.
            let (color, label) = match &row.state {
                ServerState::Running => (rgba(52, 168, 83, 255), if row.roots.is_empty() { tr!("Rodando").to_string() } else { tr!("Rodando em {}", row.roots.join(", ")).to_string() }),
                ServerState::Installed => (rgba(150, 150, 158, 255), tr!("Instalado, parado").to_string()),
                ServerState::Missing => (rgba(200, 200, 206, 255), tr!("Não instalado").to_string()),
                ServerState::Installing(m) => (rgba(214, 152, 18, 255), m.clone()),
                ServerState::Queued => (rgba(214, 152, 18, 255), tr!("Na fila para instalar").to_string()),
                ServerState::Died(e) => (rgba(210, 50, 45, 255), tr!("Parou: {}", e).to_string()),
            };
            ui.c.fill(glove_ui::paint::draw::rrect(list.x + 12.0, top + 14.0, 9.0, 9.0, 4.5), &solid(color));
            ui.fonts.draw(ui.c, row.spec.name, list.x + 30.0, top + 22.0, 13.0, true, ink);
            let langs = row.spec.langs.join(", ");
            let nw = ui.fonts.measure(row.spec.name, 13.0, true);
            let lw = (list.w - nw - 260.0).max(20.0);
            let l = ui.fonts.ellipsize(&langs, 11.0, false, lw);
            ui.fonts.draw(ui.c, &l, list.x + 38.0 + nw, top + 22.0, 11.0, false, dim);
            let detail = if row.work.is_empty() { label } else { format!("{label} · {}", row.work) };
            let d = ui.fonts.ellipsize(&detail, 11.5, false, list.w - 250.0);
            let r_detail = Rect::new(list.x + 30.0, top + 28.0, list.w - 200.0, 20.0);
            ui.fonts.draw(ui.c, &d, r_detail.x, top + 42.0, 11.5, false, dim);
            // A click on the line shows the log.
            if !row.log.is_empty() {
                let hit = ui.hit(r_detail);
                if hit.clicked {
                    self.open = if self.open == Some(row.spec.id) { None } else { Some(row.spec.id) };
                }
                if self.open == Some(row.spec.id) {
                    let mut ly = top + 60.0;
                    for line in &row.log {
                        let t = ui.fonts.ellipsize(line, 10.5, false, list.w - 50.0);
                        ui.fonts.draw(ui.c, &t, list.x + 30.0, ly, 10.5, false, rgba(80, 80, 88, 255));
                        ly += 15.0;
                    }
                }
            }
            let busy = matches!(row.state, ServerState::Installing(_) | ServerState::Queued);
            if busy {
                ui.spinner_at(list.x + list.w - 60.0, top + 28.0, 16.0);
                continue;
            }
            let builtin = row.spec.install == crate::core::servers::Install::Builtin;
            let manual = matches!(row.spec.install, crate::core::servers::Install::Manual(_));
            let bx = list.x + list.w - 212.0;
            let mut clicked: Option<Done> = None;
            ui.area(Rect::new(bx, top + 14.0, 204.0, 28.0), |ui| {
                ui.horizontal(|ui| {
                    if row.state == ServerState::Running && ui.button(tr!("Reiniciar")) {
                        clicked = Some(Done::Restart(row.spec.id));
                    }
                    if !builtin && !manual {
                        let t = if row.state == ServerState::Missing { tr!("Instalar") } else { tr!("Reinstalar") };
                        if ui.button(t) {
                            clicked = Some(Done::Install(row.spec.id));
                        }
                    }
                });
            });
            if manual && row.state == ServerState::Missing {
                if let crate::core::servers::Install::Manual(how) = row.spec.install {
                    let t = ui.fonts.ellipsize(how, 10.5, false, 170.0);
                    ui.fonts.draw(ui.c, &t, bx, top + 32.0, 10.5, false, dim);
                }
            }
            if let Some(c) = clicked {
                out = c;
            }
        }
        ui.c.set_clip(old);
        let note = tr!("Os servidores ficam em ~/.local/share/glove/code/servers; os das extensões, na pasta delas.");
        let n = ui.fonts.ellipsize(note, 11.0, false, w - 2.0 * pad);
        ui.fonts.draw(ui.c, &n, pad, h - 12.0, 11.0, false, dim);
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            ui.close = true;
        }
        out
    }
}
