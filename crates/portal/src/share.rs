//! `glove-chooser share [--app NAME]`: an app asks to see the screen; the person chooses
//! which monitor, or refuses. Writes `monitor <TAB> connector` and exits with 0; refusing
//! (or closing the window) exits with 1.

use glove_config::{tr, OutputInfo, OutputsInfo};
use glove_ui::{run, ui::Key, App, Rect, Ui, WindowOptions};

struct Share {
    question: String,
    /// The connector and the text of each monitor that is on, the main one first.
    monitors: Vec<(String, String)>,
    chosen: usize,
}

fn label(o: &OutputInfo) -> String {
    let name = [&o.model, &o.description, &o.name].into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_default();
    match glove_config::parse_mode(&o.current) {
        Some((w, h, _)) => format!("{name} ({w} × {h})"),
        None => name,
    }
}

fn monitors(info: &OutputsInfo) -> Vec<(String, String)> {
    let mut on: Vec<&OutputInfo> = info.outputs.iter().filter(|o| o.active).collect();
    on.sort_by_key(|o| !o.primary);
    on.into_iter().map(|o| (o.name.clone(), label(o))).collect()
}

impl App for Share {
    fn ui(&mut self, ui: &mut Ui) {
        const PAD: f32 = 20.0;
        let (w, h) = (ui.c.w, ui.c.h);
        ui.area(Rect::new(PAD, 16.0, w - 2.0 * PAD, 0.0), |ui| {
            ui.heading(&self.question);
            ui.small(tr!("Tudo o que aparecer no monitor escolhido será visto, até você parar."));
            ui.space(10.0);
            for (i, (_, text)) in self.monitors.iter().enumerate() {
                if ui.radio(self.chosen == i, text) {
                    self.chosen = i;
                    ui.redraw = true;
                }
            }
        });
        let mut refused = ui.keys().iter().any(|k| k.key == Key::Escape);
        let mut shared = false;
        ui.area(Rect::new(w - 246.0, h - 44.0, 236.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                refused |= ui.button(tr!("Cancelar"));
                ui.space(10.0);
                // Not the default button: an Enter typed when the window appears must not
                // show the screen.
                shared = ui.button(tr!("Compartilhar"));
            });
        });
        if refused {
            std::process::exit(1);
        }
        if shared {
            println!("monitor\t{}", self.monitors[self.chosen].0);
            std::process::exit(0);
        }
    }
}

pub fn main(app: Option<String>) {
    let monitors = monitors(&OutputsInfo::load().unwrap_or_default());
    if monitors.is_empty() {
        eprintln!("glove-chooser: nenhum monitor ligado");
        std::process::exit(1);
    }
    let question = match app {
        Some(a) => tr!("Compartilhar a tela com “{}”?", a),
        None => tr!("Compartilhar a tela com um aplicativo?").to_string(),
    };
    let size = (460, 130 + 24 * monitors.len() as u32);
    let opts = WindowOptions { title: tr!("Compartilhar a Tela").into(), app_id: "glove.Chooser".into(), size, fixed: true, min_size: None };
    if let Err(e) = run(opts, Share { question, monitors, chosen: 0 }) {
        eprintln!("glove-chooser: {e}");
    }
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_monitor_comes_first_and_those_off_stay_out() {
        let o = |name: &str, active, primary| OutputInfo { name: name.into(), active, primary, current: "1920x1080@60".into(), ..Default::default() };
        let info = OutputsInfo { outputs: vec![o("HDMI-A-1", true, false), o("DP-1", false, false), o("eDP-1", true, true)], ..Default::default() };
        let names: Vec<String> = monitors(&info).into_iter().map(|m| m.0).collect();
        assert_eq!(names, ["eDP-1", "HDMI-A-1"]);
        assert_eq!(monitors(&info)[0].1, "eDP-1 (1920 × 1080)");
    }
}
