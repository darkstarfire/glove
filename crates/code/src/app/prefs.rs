//! The Preferences of the Glove Code, in a window of their own: the sections at the left (as
//! in the big IDEs), the options of one at the right. Each change is saved in the
//! `settings.json` at once and counts in the editor at once.

use crate::core::settings::{self, Autosave, Settings, ThemeMode};
use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::{Rect, Ui, WindowOptions};

pub const WIN: u32 = 2;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Preferências do Glove Code").into(), app_id: "glove.Code".into(), size: (720, 500), fixed: false, min_size: Some((560, 380)) }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Editor,
    Files,
    Look,
    Terminal,
    Import,
}

const SECTIONS: [Section; 5] = [Section::Editor, Section::Files, Section::Look, Section::Terminal, Section::Import];

fn name(s: Section) -> &'static str {
    match s {
        Section::Editor => tr!("Editor"),
        Section::Files => tr!("Arquivos"),
        Section::Look => tr!("Aparência"),
        Section::Terminal => tr!("Terminal"),
        Section::Import => tr!("Importar"),
    }
}

pub struct Prefs {
    pub section: Section,
    rulers: String,
    exclude: String,
    font: String,
    delay: String,
}

/// What the window asks of the app.
pub enum Ask {
    None,
    /// The settings changed (save and apply).
    Changed,
    OpenFile(&'static str),
    Import(bool),
}

impl Prefs {
    pub fn new(s: &Settings) -> Self {
        Self {
            section: Section::Editor,
            rulers: s.rulers.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(", "),
            exclude: s.exclude.join(", "),
            font: s.font_family.clone(),
            delay: match s.autosave {
                Autosave::AfterDelay(ms) => ms.to_string(),
                _ => "1000".into(),
            },
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, s: &mut Settings) -> Ask {
        let (w, h) = (ui.c.w, ui.c.h);
        let side = 190.0;
        let dark = ui.theme.dark;
        let side_bg = if dark { rgba(37, 38, 41, 255) } else { rgba(238, 239, 242, 255) };
        let sel = if dark { rgba(38, 79, 120, 255) } else { rgba(204, 224, 250, 255) };
        ui.c.fill_rect(0.0, 0.0, side, h, &solid(side_bg));
        ui.c.vline(side, 0.0, h, if dark { rgba(18, 18, 20, 255) } else { rgba(210, 212, 216, 255) });
        let text = ui.theme.text;
        for (i, sec) in SECTIONS.iter().enumerate() {
            let r = Rect::new(8.0, 10.0 + i as f32 * 30.0, side - 16.0, 26.0);
            let hit = ui.hit(r);
            if *sec == self.section {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(sel));
            } else if hit.hover {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(rgba(128, 128, 128, 30)));
            }
            let label = ui.fonts.ellipsize(name(*sec), 13.0, false, r.w - 16.0);
            ui.fonts.draw(ui.c, &label, r.x + 10.0, r.y + 17.5, 13.0, false, text);
            if hit.clicked {
                self.section = *sec;
            }
        }
        let mut ask = Ask::None;
        let before = format!("{:?}", s.to_json());
        let lw = 190.0;
        let body = Rect::new(side + 20.0, 16.0, w - side - 40.0, h - 32.0);
        let section = self.section;
        ui.area(body, |ui| {
            ui.heading(name(section));
            ui.space(6.0);
            match section {
                Section::Editor => {
                    ui.form_row(tr!("Fonte"), lw, |ui| {
                        if ui.text_field(&mut self.font, 220.0) && !self.font.trim().is_empty() {
                            s.font_family = self.font.trim().to_string();
                        }
                    });
                    ui.form_row(tr!("Tamanho da fonte"), lw, |ui| {
                        ui.horizontal(|ui| {
                            ui.slider(&mut s.font_size, 8.0, 32.0, 200.0);
                            s.font_size = s.font_size.round();
                            ui.label(&format!("{} pt", s.font_size));
                        });
                    });
                    ui.form_row(tr!("Altura da linha"), lw, |ui| {
                        ui.horizontal(|ui| {
                            ui.slider(&mut s.line_height, 1.0, 2.2, 200.0);
                            s.line_height = (s.line_height * 20.0).round() / 20.0;
                            ui.label(&format!("{:.2}", s.line_height));
                        });
                    });
                    ui.form_row(tr!("Tamanho do recuo"), lw, |ui| {
                        let opts: Vec<String> = ["2", "4", "8"].iter().map(|x| x.to_string()).collect();
                        let mut i = match s.tab_size {
                            2 => 0,
                            8 => 2,
                            _ => 1,
                        };
                        if ui.popup(&mut i, &opts, 80.0) {
                            s.tab_size = [2, 4, 8][i];
                        }
                    });
                    ui.form_row("", lw, |ui| {
                        let mut spaces = !s.hard_tabs;
                        if ui.checkbox(&mut spaces, tr!("Recuar com espaços")) {
                            s.hard_tabs = !spaces;
                        }
                        ui.checkbox(&mut s.line_numbers, tr!("Números de linha"));
                        ui.checkbox(&mut s.highlight_line, tr!("Destacar a linha do cursor"));
                        ui.checkbox(&mut s.show_whitespace, tr!("Mostrar espaços e tabulações"));
                        ui.checkbox(&mut s.cursor_blink, tr!("Cursor piscando"));
                    });
                    ui.form_row(tr!("Réguas (colunas)"), lw, |ui| {
                        if ui.text_field(&mut self.rulers, 160.0) {
                            s.rulers = self.rulers.split([',', ' ']).filter_map(|x| x.trim().parse().ok()).filter(|c: &usize| *c > 0 && *c < 1000).collect();
                        }
                    });
                    ui.form_note(lw, tr!("Ex.: 80, 120"));
                }
                Section::Files => {
                    ui.form_row(tr!("Salvar sozinho"), lw, |ui| {
                        let opts = vec![tr!("Nunca").to_string(), tr!("Depois de uma pausa").to_string(), tr!("Ao trocar de aba ou de janela").to_string()];
                        let mut i = match s.autosave {
                            Autosave::Off => 0,
                            Autosave::AfterDelay(_) => 1,
                            Autosave::OnFocusChange => 2,
                        };
                        if ui.popup(&mut i, &opts, 240.0) {
                            s.autosave = match i {
                                1 => Autosave::AfterDelay(self.delay.parse().unwrap_or(1000)),
                                2 => Autosave::OnFocusChange,
                                _ => Autosave::Off,
                            };
                        }
                    });
                    if matches!(s.autosave, Autosave::AfterDelay(_)) {
                        ui.form_row(tr!("Pausa (milissegundos)"), lw, |ui| {
                            if ui.text_field(&mut self.delay, 100.0) {
                                if let Ok(ms) = self.delay.trim().parse::<u64>() {
                                    s.autosave = Autosave::AfterDelay(ms.clamp(100, 600_000));
                                }
                            }
                        });
                    }
                    ui.form_row(tr!("Ao salvar"), lw, |ui| {
                        ui.checkbox(&mut s.ensure_final_newline, tr!("Terminar com uma quebra de linha"));
                        ui.checkbox(&mut s.trim_trailing_whitespace, tr!("Tirar os espaços do fim das linhas"));
                        ui.checkbox(&mut s.format_on_save, tr!("Formatar (com o servidor da linguagem)"));
                    });
                    ui.form_row(tr!("Ao abrir"), lw, |ui| {
                        ui.checkbox(&mut s.restore_session, tr!("Reabrir a pasta e os arquivos da última vez"));
                    });
                    ui.form_row(tr!("Esconder na árvore"), lw, |ui| {
                        if ui.text_field(&mut self.exclude, 300.0) {
                            s.exclude = self.exclude.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                        }
                    });
                    ui.form_note(lw, tr!("Nomes separados por vírgula (também valem em Ir para Arquivo)."));
                }
                Section::Look => {
                    ui.form_row(tr!("Tema"), lw, |ui| {
                        let opts = vec![tr!("O do Glove").to_string(), tr!("Claro").to_string(), tr!("Escuro").to_string()];
                        let mut i = match s.theme {
                            ThemeMode::System => 0,
                            ThemeMode::Light => 1,
                            ThemeMode::Dark => 2,
                        };
                        if ui.popup(&mut i, &opts, 180.0) {
                            s.theme = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark][i];
                        }
                    });
                }
                Section::Terminal => {
                    ui.form_row(tr!("Tamanho da fonte"), lw, |ui| {
                        ui.horizontal(|ui| {
                            ui.slider(&mut s.terminal_font_size, 8.0, 28.0, 200.0);
                            s.terminal_font_size = s.terminal_font_size.round();
                            ui.label(&format!("{} pt", s.terminal_font_size));
                        });
                    });
                    ui.form_note(lw, tr!("As cores do terminal são as do Terminal do Glove (Preferências do Glove ▸ Terminal)."));
                }
                Section::Import => {
                    ui.label(tr!("Trazer as configurações do editor que você já usa (fonte, recuo, réguas, salvar sozinho…):"));
                    ui.space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr!("Importar do VS Code")) {
                            ask = Ask::Import(true);
                        }
                        if ui.button(tr!("Importar do Zed")) {
                            ask = Ask::Import(false);
                        }
                    });
                    ui.space(14.0);
                    ui.label(tr!("Todas as opções ficam em arquivos de texto, no formato do Zed:"));
                    ui.space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr!("Abrir o settings.json")) {
                            ask = Ask::OpenFile("settings.json");
                        }
                        if ui.button(tr!("Abrir o keymap.json")) {
                            ask = Ask::OpenFile("keymap.json");
                        }
                    });
                    ui.space(4.0);
                    ui.small(&settings::config_dir_display());
                }
            }
        });
        if matches!(ask, Ask::None) && format!("{:?}", s.to_json()) != before {
            ask = Ask::Changed;
        }
        ask
    }
}
