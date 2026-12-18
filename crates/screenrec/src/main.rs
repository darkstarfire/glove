//! Gravar a tela (⇧⌘5): o painel escolhe o quê (tela inteira, uma área ou uma janela),
//! o áudio (do sistema e/ou do microfone) e como o vídeo sai (codificador, formato,
//! qualidade, quadros por segundo, ponteiro) e a câmera: a bolha da webcam por cima da
//! tela, com largura, altura e cantos (de vivos a redonda), que aparece enquanto o painel
//! está aberto para ser arrastada ao lugar certo. As escolhas ficam guardadas (a cada
//! mudança: o Glove mostra a bolha na hora) e valem também para os atalhos que gravam
//! sem o painel. Ao gravar, a janela fecha e o Glove começa; a área ou a janela é
//! escolhida na tela, como na captura.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use glove_config::tr;
use glove_recorder::{best_hardware, cameras, formats_available, Camera, EncoderChoice, Format, Hardware, Quality, RecordingSettings, CAMERA_MAX, CAMERA_MIN};
use glove_ui::{
    paint::{draw::*, icons::{self, Icon}, theme},
    run, App, Menu, MenuItem, Rect, Ui, WindowOptions,
};

const LARGURA: f32 = 800.0;
const ALTURA: f32 = 446.0;
/// The labels' column.
const ROTULO: f32 = 130.0;
/// Where the camera's column starts.
const COLUNA2: f32 = 452.0;

struct Painel {
    s: RecordingSettings,
    /// What is on disk: a change is saved at once (the Glove shows the bubble as it is).
    salvo: RecordingSettings,
    cameras: Vec<Camera>,
    /// The cards and what they record; `None` while the first test runs.
    hw: Option<Hardware>,
    chegando: Option<Receiver<Hardware>>,
}

impl Painel {
    fn novo() -> Self {
        let mut s = RecordingSettings::load();
        // Saved as the panel opens: the Glove looks at it and shows the camera bubble.
        s.save_keeping_camera_place();
        let salvo = s.clone();
        let cameras = cameras();
        // The kept tests come at once; the first time (or after an update), they run in a
        // thread and the panel says it is checking the card.
        match glove_recorder::hardware_cached() {
            Some(hw) => Painel { s, salvo, cameras, hw: Some(hw), chegando: None },
            None => {
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let hw = glove_recorder::hardware().unwrap_or_default();
                    let _ = tx.send(hw);
                });
                Painel { s, salvo, cameras, hw: None, chegando: Some(rx) }
            }
        }
    }

    /// The formats offered: H.264 always; HEVC and AV1 when a card records them.
    fn formatos(&self) -> Vec<Format> {
        match (&self.hw, self.s.encoder) {
            (Some(hw), EncoderChoice::Auto | EncoderChoice::Gpu) => formats_available(hw),
            _ => vec![Format::H264],
        }
    }

    /// Who will record, for the line under Codificador.
    fn quem_grava(&self) -> String {
        let Some(hw) = &self.hw else { return tr!("Verificando a placa de vídeo…").to_string() };
        if self.s.encoder == EncoderChoice::Cpu {
            return tr!("Grava pelo processador.").to_string();
        }
        match best_hardware(hw, self.s.format).or_else(|| best_hardware(hw, Format::H264)) {
            Some(e) => format!("{} {}", tr!("Grava pela placa de vídeo:"), e.label()),
            None => tr!("A placa de vídeo não grava neste computador: grava pelo processador.").to_string(),
        }
    }

    /// Manda o pedido ao Glove e fecha a janela (ela não pode aparecer no vídeo).
    fn gravar(&mut self, ui: &mut Ui) {
        if !self.formatos().contains(&self.s.format) {
            self.s.format = Format::H264;
        }
        self.s.save_keeping_camera_place();
        ui.request_recording(self.s.what as usize, self.s.system_audio, self.s.microphone);
        ui.close = true;
    }
}

/// A popup over a list of values: the index of the current one, and the value back.
fn escolha<T: PartialEq + Copy>(ui: &mut Ui, rotulo: &str, valor: &mut T, valores: &[T], nomes: &[String], largura: f32) {
    ui.horizontal(|ui| {
        ui.label_right(rotulo, ROTULO);
        let mut i = valores.iter().position(|v| v == valor).unwrap_or(0);
        if ui.popup(&mut i, nomes, largura) {
            if let Some(v) = valores.get(i) {
                *valor = *v;
            }
        }
    });
}

/// A slider of whole numbers with its value on the right.
fn deslizador(ui: &mut Ui, rotulo: &str, valor: &mut u32, min: u32, max: u32, texto: &str) {
    ui.horizontal(|ui| {
        ui.label_right(rotulo, 70.0);
        let mut v = *valor as f32;
        if ui.slider(&mut v, min as f32, max as f32, 170.0) {
            *valor = v.round() as u32;
        }
        ui.small(texto);
    });
}

impl Painel {
    /// The camera's column: the bubble over the screen, its size and its corners.
    fn coluna_camera(&mut self, ui: &mut Ui) {
        let forte = if theme::dark() { rgba(232, 232, 236, 255) } else { rgba(20, 20, 20, 255) };
        let s = &mut self.s;
        let cams = &self.cameras;
        ui.area(Rect::new(COLUNA2, 100.0, LARGURA - COLUNA2 - 20.0, ALTURA - 150.0), |ui| {
            ui.label_ex(tr!("Câmera"), 13.0, true, forte);
            ui.space(6.0);
            ui.checkbox(&mut s.camera, tr!("Mostrar a câmera"));
            ui.space(4.0);
            if cams.is_empty() {
                ui.small(tr!("Nenhuma câmera encontrada neste computador."));
                return;
            }
            if cams.len() > 1 {
                let nomes: Vec<String> = cams.iter().map(|c| c.name.clone()).collect();
                let mut i = cams.iter().position(|c| c.device.as_os_str() == s.camera_device.as_str()).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.label_right(tr!("Câmera:"), 70.0);
                    if ui.popup(&mut i, &nomes, 220.0) {
                        s.camera_device = cams[i].device.display().to_string();
                    }
                });
            } else {
                ui.small(&cams[0].name);
            }
            ui.space(8.0);
            let (w, h) = (s.camera_width, s.camera_height);
            deslizador(ui, tr!("Largura:"), &mut s.camera_width, CAMERA_MIN, CAMERA_MAX, &format!("{w} pt"));
            ui.space(2.0);
            deslizador(ui, tr!("Altura:"), &mut s.camera_height, CAMERA_MIN, CAMERA_MAX, &format!("{h} pt"));
            ui.space(2.0);
            let cantos = match s.camera_corners {
                0 => tr!("Vivos").to_string(),
                100 => tr!("Redonda").to_string(),
                c => format!("{c}%"),
            };
            deslizador(ui, tr!("Cantos:"), &mut s.camera_corners, 0, 100, &cantos);
            ui.space(6.0);
            ui.indent(78.0, |ui| {
                ui.checkbox(&mut s.camera_mirror, tr!("Espelhar"));
            });
            ui.space(8.0);
            ui.small_wrapped(tr!("A câmera aparece na tela enquanto este painel está aberto e durante a gravação. Arraste-a para onde quiser."));
        });
    }
}

impl App for Painel {
    fn ui(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.chegando {
            match rx.try_recv() {
                Ok(hw) => {
                    self.hw = Some(hw);
                    self.chegando = None;
                    ui.redraw = true;
                }
                Err(_) => ui.wake_after(Duration::from_millis(150)),
            }
        }
        let w = ui.c.w;
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        for k in ui.keys() {
            match k.combo.as_str() {
                "Return" => acts.push("gravar".into()),
                "Escape" => acts.push("close".into()),
                _ => {}
            }
        }
        for a in acts {
            match a.as_str() {
                "gravar" => self.gravar(ui),
                "close" => ui.close = true,
                _ => {}
            }
        }

        let (forte, fraco) = if theme::dark() {
            (rgba(232, 232, 236, 255), rgba(170, 170, 176, 255))
        } else {
            (rgba(20, 20, 20, 255), rgba(70, 70, 70, 255))
        };
        icons::draw(ui.c, ui.fonts, Icon::Video, 20.0, 18.0, 64.0, None);
        ui.fonts.draw(ui.c, tr!("Gravação de tela"), 100.0, 38.0, 15.0, true, forte);
        ui.fonts.draw(ui.c, tr!("Grava a tela, uma área ou uma janela,"), 100.0, 58.0, 12.0, false, fraco);
        ui.fonts.draw(ui.c, tr!("salva em Vídeos e avisa quando terminar."), 100.0, 74.0, 12.0, false, fraco);

        let formatos = self.formatos();
        let quem = self.quem_grava();
        let s = &mut self.s;
        ui.area(Rect::new(16.0, 100.0, COLUNA2 - 40.0, ALTURA - 150.0), |ui| {
            let mut what = s.what as usize;
            ui.horizontal(|ui| {
                ui.label_right(tr!("O quê:"), ROTULO);
                let opts = vec![tr!("Tela inteira").to_string(), tr!("Uma área (arraste)").to_string(), tr!("Uma janela (clique)").to_string()];
                ui.popup(&mut what, &opts, 190.0);
            });
            s.what = what as u8;
            ui.space(4.0);
            ui.indent(ROTULO + 8.0, |ui| {
                ui.checkbox(&mut s.system_audio, tr!("Áudio do sistema"));
            });
            ui.space(2.0);
            ui.indent(ROTULO + 8.0, |ui| {
                ui.checkbox(&mut s.microphone, tr!("Microfone"));
            });
            ui.space(8.0);
            ui.separator();
            ui.space(8.0);

            let nomes = [tr!("Automático").to_string(), tr!("Placa de vídeo").to_string(), tr!("Processador").to_string()];
            escolha(ui, tr!("Codificador:"), &mut s.encoder, &[EncoderChoice::Auto, EncoderChoice::Gpu, EncoderChoice::Cpu], &nomes, 190.0);
            ui.indent(ROTULO + 8.0, |ui| ui.small(&quem));
            ui.space(6.0);
            let nomes: Vec<String> = formatos
                .iter()
                .map(|f| match f {
                    Format::H264 => format!("H.264 — {}", tr!("mais compatível")),
                    Format::Hevc => format!("HEVC — {}", tr!("arquivo menor")),
                    Format::Av1 => format!("AV1 — {}", tr!("o menor, players novos")),
                })
                .collect();
            if !formatos.contains(&s.format) {
                s.format = Format::H264;
            }
            escolha(ui, tr!("Formato:"), &mut s.format, &formatos, &nomes, 250.0);
            ui.space(4.0);
            let nomes = [tr!("Alta").to_string(), tr!("Média").to_string(), tr!("Pequena").to_string()];
            escolha(ui, tr!("Qualidade:"), &mut s.quality, &Quality::ALL, &nomes, 190.0);
            ui.space(4.0);
            let nomes = [tr!("30 por segundo").to_string(), tr!("60 por segundo").to_string()];
            escolha(ui, tr!("Quadros:"), &mut s.fps, &[30, 60], &nomes, 190.0);
            ui.space(6.0);
            ui.indent(ROTULO + 8.0, |ui| {
                ui.checkbox(&mut s.cursor, tr!("Mostrar o ponteiro"));
            });
        });

        self.coluna_camera(ui);
        if self.s != self.salvo {
            self.s.save_keeping_camera_place();
            self.salvo = self.s.clone();
        }

        let mut cancelar = false;
        let mut gravar = false;
        ui.area(Rect::new(w - 290.0, ALTURA - 40.0, 130.0, 24.0), |ui| {
            cancelar = ui.button(tr!("Cancelar"));
        });
        ui.area(Rect::new(w - 150.0, ALTURA - 40.0, 130.0, 24.0), |ui| {
            gravar = ui.default_button(tr!("Gravar"));
        });
        if cancelar {
            ui.close = true;
        }
        if gravar {
            self.gravar(ui);
        }
    }

    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(
            tr!("Gravação"),
            vec![
                MenuItem::new("gravar", tr!("Gravar"), "Return"),
                MenuItem::Separator,
                MenuItem::new("close", tr!("Fechar"), "Ctrl+W"),
            ],
        )]
    }
}

pub fn main() {
    let opts = WindowOptions {
        title: tr!("Gravação de tela").into(),
        app_id: "glove.ScreenRec".into(),
        size: (LARGURA as u32, ALTURA as u32),
        fixed: true,
        min_size: None,
    };
    if let Err(e) = run(opts, Painel::novo()) {
        eprintln!("glove-screenrec: {e}");
    }
}
