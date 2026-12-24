//! The Run Configurations window (Executar ▸ Configurações de Execução…): the list of the
//! configurations of the project at the left, the one chosen at the right.

use std::path::PathBuf;

use glove_config::tr;
use glove_ui::paint::draw::{rgba, solid};
use glove_ui::{Rect, Ui, WindowOptions};

use crate::core::runconf::{RunConfig, RunConfigs};

pub const WIN: u32 = 6;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Configurações de Execução").into(), app_id: "glove.Code".into(), size: (660, 400), fixed: false, min_size: Some((600, 380)) }
}

pub enum Done {
    None,
    Cancel,
    /// Saved; run the chosen one when true.
    Saved(bool),
}

pub struct RunWin {
    root: PathBuf,
    confs: RunConfigs,
    sel: usize,
    /// The classes with `main` of the project (the first entry is "the class being run").
    mains: Vec<String>,
    jdks: Vec<(String, String)>,
    spring: bool,
    error: Option<String>,
}

impl RunWin {
    pub fn new(root: PathBuf, mains: Vec<String>, spring: bool) -> Self {
        let mut confs = RunConfigs::load(&root);
        if confs.configurations.is_empty() {
            let main = mains.first().cloned().unwrap_or_default();
            let name = main.rsplit('.').next().filter(|n| !n.is_empty()).unwrap_or("Java").to_string();
            confs.configurations.push(RunConfig { name: name.clone(), main_class: main, ..Default::default() });
            confs.selected = name;
        }
        let sel = confs.configurations.iter().position(|c| c.name == confs.selected).unwrap_or(0);
        let mut jdks = vec![(tr!("O do projeto").to_string(), String::new())];
        jdks.extend(crate::core::servers::system_jdks().into_iter().map(|(m, d)| (format!("Java {m} — {}", d.display()), d.display().to_string())));
        Self { root, confs, sel, mains, jdks, spring, error: None }
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        let (w, h) = (ui.c.w, ui.c.h);
        let side = Rect::new(12.0, 12.0, 170.0, h - 92.0);
        // The list.
        ui.c.fill_rect(side.x, side.y, side.w, side.h, &solid(rgba(255, 255, 255, 255)));
        ui.c.stroke(glove_ui::paint::draw::rrect(side.x + 0.5, side.y + 0.5, side.w - 1.0, side.h - 1.0, 0.0), &solid(rgba(160, 160, 166, 255)), 1.0);
        let mut pick = None;
        for (i, c) in self.confs.configurations.iter().enumerate() {
            let rr = Rect::new(side.x + 1.0, side.y + 1.0 + i as f32 * 22.0, side.w - 2.0, 22.0);
            let hit = ui.hit(rr);
            if i == self.sel {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ui.theme.accent));
            }
            let name = if c.name.is_empty() { tr!("(sem nome)").to_string() } else { c.name.clone() };
            let name = ui.fonts.ellipsize(&name, 12.5, false, rr.w - 12.0);
            let color = if i == self.sel { rgba(255, 255, 255, 255) } else { rgba(25, 25, 25, 255) };
            ui.fonts.draw(ui.c, &name, rr.x + 8.0, rr.y + 15.5, 12.5, false, color);
            if hit.clicked {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            self.sel = i;
        }
        let mut add = false;
        let mut remove = false;
        ui.area(Rect::new(side.x, side.y + side.h + 6.0, side.w, 26.0), |ui| {
            ui.horizontal(|ui| {
                add = ui.small_button("+");
                remove = ui.small_button("−");
            });
        });
        if add {
            let main = self.mains.first().cloned().unwrap_or_default();
            let mut n = 1;
            let base = tr!("Nova configuração").to_string();
            let mut name = base.clone();
            while self.confs.configurations.iter().any(|c| c.name == name) {
                n += 1;
                name = format!("{base} {n}");
            }
            self.confs.configurations.push(RunConfig { name, main_class: main, ..Default::default() });
            self.sel = self.confs.configurations.len() - 1;
        }
        if remove && self.confs.configurations.len() > 1 {
            self.confs.configurations.remove(self.sel);
            self.sel = self.sel.min(self.confs.configurations.len() - 1);
        }
        // The form.
        let lw = 140.0;
        let fw = w - side.x - side.w - 24.0 - lw - 16.0;
        let mains = self.mains.clone();
        let jdks = self.jdks.clone();
        let spring = self.spring;
        let Some(c) = self.confs.configurations.get_mut(self.sel) else { return Done::None };
        ui.area(Rect::new(side.x + side.w + 16.0, 12.0, w - side.w - 40.0, h - 70.0), |ui| {
            ui.form_row(tr!("Nome"), lw, |ui| {
                ui.text_field(&mut c.name, fw);
            });
            ui.form_row(tr!("Classe principal"), lw, |ui| {
                let mut opts = vec![tr!("A do arquivo aberto").to_string()];
                opts.extend(mains.iter().cloned());
                let mut i = if c.main_class.is_empty() { 0 } else { mains.iter().position(|m| *m == c.main_class).map(|p| p + 1).unwrap_or(0) };
                if !c.main_class.is_empty() && i == 0 {
                    opts.push(c.main_class.clone());
                    i = opts.len() - 1;
                }
                let before = i;
                ui.popup(&mut i, &opts, fw);
                if i != before {
                    c.main_class = if i == 0 { String::new() } else { opts[i].clone() };
                }
            });
            ui.form_row(tr!("Argumentos"), lw, |ui| {
                ui.text_field(&mut c.args, fw);
            });
            ui.form_row(tr!("Argumentos da VM"), lw, |ui| {
                ui.text_field(&mut c.vm_args, fw);
            });
            ui.form_note(lw, tr!("Como -Xmx512m -Dchave=valor"));
            ui.form_row(tr!("Variáveis"), lw, |ui| {
                ui.text_field(&mut c.env, fw);
            });
            ui.form_note(lw, tr!("Como CHAVE=valor OUTRA=valor"));
            if spring {
                ui.form_row(tr!("Perfis do Spring"), lw, |ui| {
                    ui.text_field(&mut c.profiles, fw);
                });
                ui.form_note(lw, tr!("Como dev ou dev,local (spring.profiles.active)"));
            }
            ui.form_row(tr!("JDK"), lw, |ui| {
                let opts: Vec<String> = jdks.iter().map(|(l, _)| l.clone()).collect();
                let mut i = jdks.iter().position(|(_, d)| *d == c.jdk).unwrap_or(0);
                let before = i;
                ui.popup(&mut i, &opts, fw);
                if i != before {
                    c.jdk = jdks[i].1.clone();
                }
            });
        });
        let by = h - 44.0;
        if let Some(e) = &self.error {
            let e = ui.fonts.ellipsize(e, 12.0, false, w - 360.0);
            ui.fonts.draw(ui.c, &e, 20.0, by + 18.0, 12.0, false, rgba(220, 60, 60, 255));
        }
        let mut cancel = ui.keys().iter().any(|k| k.combo == "Escape");
        let mut save = false;
        let mut run = false;
        ui.area(Rect::new(w - 330.0, by, 320.0, 32.0), |ui| {
            ui.horizontal(|ui| {
                cancel |= ui.button(tr!("Cancelar"));
                run = ui.button(tr!("Salvar e Executar"));
                save = ui.button(tr!("Salvar"));
            });
        });
        if cancel {
            return Done::Cancel;
        }
        if save || run {
            let names: Vec<&str> = self.confs.configurations.iter().map(|c| c.name.trim()).collect();
            if names.iter().any(|n| n.is_empty()) {
                self.error = Some(tr!("Dê um nome a cada configuração.").to_string());
                return Done::None;
            }
            if (1..names.len()).any(|i| names[..i].contains(&names[i])) {
                self.error = Some(tr!("Duas configurações com o mesmo nome.").to_string());
                return Done::None;
            }
            self.confs.selected = self.confs.configurations[self.sel].name.trim().to_string();
            for c in &mut self.confs.configurations {
                c.name = c.name.trim().to_string();
            }
            return match self.confs.save(&self.root) {
                Ok(()) => Done::Saved(run),
                Err(e) => {
                    self.error = Some(e.to_string());
                    Done::None
                }
            };
        }
        Done::None
    }

    /// The class the chosen configuration runs (empty: the open one).
    pub fn chosen_class(&self) -> String {
        self.confs.configurations.get(self.sel).map(|c| c.main_class.clone()).unwrap_or_default()
    }
}
