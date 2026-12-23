//! Gravação de tela no compositor. A tela (ou a área/janela escolhida) vai para o
//! `glove-recorder` a cada quadro renderizado. O ffmpeg sobe e para em threads
//! próprias, para a renderização nunca esperar por ele.
//!
//! Fluxo: ⇧⌘5 abre o painel (`glove-screenrec`). Ao clicar em Gravar, o app manda
//! `GRAVAR` e o compositor começa (tela cheia ou seleção de área/janela). Enquanto
//! grava, a barra mostra a bolinha e o tempo; clicando nela, "Parar Gravação".
//!
//! Queda: se o ffmpeg morrer no meio, o que já foi gravado é salvo e o usuário é
//! avisado (com "Abrir"). Se o encoder era de hardware, a gravação continua por
//! software num arquivo novo, sem o usuário precisar fazer nada.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use glove_config::tr;
use glove_recorder::{ActiveRecording, EncoderChoice, Encerramento, Format, Quality, RecordingRequest, RecordingSettings};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::{
        channel::{channel, Event},
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Rectangle},
};

use crate::{render::{grab_area, read_grab, RecordingCanvas}, shell::window_info, state::Glove, CalloopData};

/// De quanto em quanto tempo a barra é redesenhada e a queda do ffmpeg é checada.
const TIQUE: Duration = Duration::from_millis(500);
/// Every how many ticks the free disk space is checked (5 s).
const TIQUES_DISCO: u32 = 10;

/// The choices of a recording (from the saved settings and the panel), kept so the
/// processor's continuation after a card failure records the same way.
#[derive(Clone, Copy)]
pub(crate) struct Opcoes {
    audio: (bool, bool),
    /// Quadros por segundo (30 ou 60). Com a tela parada, o `glove-recorder` repete o último quadro.
    fps: u32,
    cursor: bool,
    encoder: EncoderChoice,
    format: Format,
    quality: Quality,
}

impl Opcoes {
    fn intervalo(&self) -> Duration {
        // A little under the period: a frame of the screen that comes a bit early is not
        // left for the next tick.
        Duration::from_micros(1_000_000 / self.fps.max(1) as u64).saturating_sub(Duration::from_micros(1500))
    }
}

/// (x, y, largura, altura) em pixels físicos. Width a multiple of 4, height even (NV12).
type Recorte = (usize, usize, usize, usize);

/// Resultado de subir o ffmpeg: a gravação, o recorte, a área lógica e se é uma
/// retomada (depois de queda do hardware).
type Pronta = Result<(ActiveRecording, Recorte, Rectangle<i32, Logical>, bool, Fonte, Opcoes), String>;

/// The screen recorded: None = the main one; Some((area, scale)) = another monitor (its
/// logical area and scale).
pub(crate) type Fonte = Option<(Rectangle<i32, Logical>, f64)>;

/// Gravação em andamento.
pub struct Gravacao {
    rec: ActiveRecording,
    recorte: Recorte,
    /// Área lógica escolhida: é dela que se retoma se o encoder cair.
    alvo: Rectangle<i32, Logical>,
    ultimo: Instant,
    inicio: Instant,
    /// The texture each frame is drawn into, its damage tracker and the readback on its
    /// way (all go with the recording).
    tela: RecordingCanvas,
    /// The screen recorded (the main one, or the monitor where the area was chosen).
    fonte: Fonte,
    /// Time spent on the frames in the compositor (sum, worst, ticks, frames sent): it goes
    /// to the log when the recording stops.
    custo: (Duration, Duration, u32, u32),
    opcoes: Opcoes,
    /// Ticks since the start, for the disk check.
    tiques: u32,
}

impl Glove {
    /// ⇧⌘3: grava a tela inteira.
    /// The whole screen the mouse is on (an external monitor too).
    pub fn gravar_tela(&mut self) {
        let (area, _, _) = self.tela_da_gravacao(self.pointer_pos);
        self.iniciar_gravacao(area);
    }

    /// The screen with the point `p` (logical): its area, scale and whether it is the main
    /// one (the one `build_elements` draws). On none of them, the main one.
    fn tela_da_gravacao(&self, p: smithay::utils::Point<f64, Logical>) -> (Rectangle<i32, Logical>, f64, bool) {
        let principal = self.primary().cloned();
        let main_area = principal.as_ref().and_then(|o| self.space.output_geometry(o));
        let main = || {
            let (lw, lh) = self.output_size();
            (main_area.unwrap_or_else(|| Rectangle::from_size((lw, lh).into())), self.scale(), true)
        };
        for o in self.space.outputs() {
            let Some(g) = self.space.output_geometry(o) else { continue };
            if g.to_f64().contains(p) {
                // A mirror shows the main screen: it is recorded as the main one.
                if Some(o) == principal.as_ref() || Some(g.loc) == main_area.map(|a| a.loc) {
                    return main();
                }
                return (g, o.current_scale().fractional_scale(), false);
            }
        }
        main()
    }

    /// Escolhe uma área (ou uma janela, com `janela`) na tela e grava.
    pub fn gravar_area(&mut self, janela: bool) {
        if self.locked() {
            return;
        }
        self.region_gravar = true;
        self.start_region_shot(false, janela);
    }

    /// ⇧⌘5: com uma gravação em andamento, para; sem ela, abre o painel.
    pub fn gravar_alternar(&mut self) {
        if self.gravacao.is_some() {
            self.parar_gravacao();
        } else {
            self.abrir_painel();
        }
    }

    /// Abre o painel de gravação (uma vez só).
    pub fn abrir_painel(&mut self) {
        if self.locked() || self.greeter || self.gravacao.is_some() || self.gravacao_iniciando {
            return;
        }
        let aberto = self.space.elements().any(|w| window_info(w).1.eq_ignore_ascii_case("glove.ScreenRec"));
        if !aberto {
            self.spawn("glove-screenrec");
        }
    }

    /// O painel pediu a gravação: `modo` 0 = tela inteira, 1 = área, 2 = janela.
    pub fn pedido_gravacao(&mut self, modo: usize, sistema: bool, microfone: bool) {
        self.gravacao_audio = Some((sistema, microfone));
        match modo {
            0 => self.gravar_tela(),
            1 => self.gravar_area(false),
            _ => self.gravar_area(true),
        }
    }

    /// Começa a gravar `alvo` (lógico). Não bloqueia: o ffmpeg sobe numa thread e o
    /// resultado volta pelo loop.
    pub fn iniciar_gravacao(&mut self, alvo: Rectangle<i32, Logical>) {
        let s = RecordingSettings::load();
        let opcoes = Opcoes {
            audio: self.gravacao_audio.take().unwrap_or((s.system_audio, s.microphone)),
            fps: s.fps,
            cursor: s.cursor,
            encoder: s.encoder,
            format: s.format,
            quality: s.quality,
        };
        self.comecar(alvo, opcoes, false, false);
    }

    /// Sobe a gravação. `software` força o encoder de software; `retomada` marca que
    /// é a continuação de uma gravação cujo encoder caiu (para avisar o usuário).
    fn comecar(&mut self, alvo: Rectangle<i32, Logical>, opcoes: Opcoes, software: bool, retomada: bool) {
        if self.locked() || self.gravacao.is_some() || self.gravacao_iniciando {
            return;
        }
        // The screen with the middle of the area (an external monitor too): before, only
        // the main one, and an area on another monitor fell outside it and nothing began.
        let meio = (alvo.loc.x as f64 + alvo.size.w as f64 / 2.0, alvo.loc.y as f64 + alvo.size.h as f64 / 2.0);
        let (tela, sc, principal) = self.tela_da_gravacao(meio.into());
        let fonte: Fonte = (!principal).then_some((tela, sc));
        let (pw, ph) = ((tela.size.w as f64 * sc).round() as usize, (tela.size.h as f64 * sc).round() as usize);
        // Coordenadas lógicas da área (relativas a essa tela) → pixels físicos, dentro dela.
        let fisico = |v: f64, max: usize| (v.round().max(0.0) as usize).min(max);
        let (ax, ay) = (alvo.loc.x - tela.loc.x, alvo.loc.y - tela.loc.y);
        let x0 = fisico(ax as f64 * sc, pw);
        let y0 = fisico(ay as f64 * sc, ph);
        let x1 = fisico((ax + alvo.size.w) as f64 * sc, pw);
        let y1 = fisico((ay + alvo.size.h) as f64 * sc, ph);
        // Width a multiple of 4 and height even: the NV12 conversion on the card packs 4
        // pixels in each texel and halves the chroma.
        let (w, h) = (x1.saturating_sub(x0) & !3, y1.saturating_sub(y0) & !1);
        if w < 4 || h < 2 {
            tracing::warn!("gravação: área pequena demais");
            return;
        }

        let (sistema, microfone) = opcoes.audio;
        let pedido = RecordingRequest {
            largura: w as u32,
            altura: h as u32,
            fps: opcoes.fps,
            pasta_saida: glove_recorder::pasta_padrao(),
            audio_sistema: sistema,
            microfone,
            nv12: true,
            encoder: opcoes.encoder,
            format: opcoes.format,
            quality: opcoes.quality,
        };
        self.gravacao_iniciando = true;
        self.dirty = true;
        self.camera_refresh();

        let (tx, rx) = channel::<Pronta>();
        let _ = self.loop_handle.insert_source(rx, |ev, _, data: &mut CalloopData| {
            if let Event::Msg(r) = ev {
                data.state.gravacao_chegou(r);
            }
        });
        std::thread::spawn(move || {
            let subiu = if software { glove_recorder::iniciar_software(&pedido) } else { glove_recorder::iniciar(&pedido) };
            let resultado = subiu.map(|rec| (rec, (x0, y0, w, h), alvo, retomada, fonte, opcoes));
            let _ = tx.send(resultado);
        });
    }

    fn gravacao_chegou(&mut self, r: Pronta) {
        self.gravacao_iniciando = false;
        match r {
            Ok((rec, recorte, alvo, retomada, fonte, opcoes)) => {
                tracing::info!("gravação em {} ({}, {} fps)", rec.caminho.display(), rec.encoder_label(), opcoes.fps);
                if retomada {
                    notificar(&tr!("A placa de vídeo parou de gravar"), &tr!("A gravação continua pelo processador e vira um arquivo só quando você parar."));
                }
                let agora = Instant::now();
                // The continuation keeps the start: the time in the menu bar goes on.
                let inicio = self.gravacao_inicio.take().filter(|_| retomada).unwrap_or(agora);
                self.gravacao = Some(Gravacao { rec, recorte, alvo, ultimo: agora, inicio, tela: RecordingCanvas::default(), fonte, custo: Default::default(), opcoes, tiques: 0 });
                self.dirty = true;
                self.agendar_tique();
            }
            Err(e) => {
                tracing::warn!("gravação não começou: {e}");
                notificar(&tr!("Não foi possível gravar a tela"), &e);
                // A continuation that did not start: what the card recorded is still saved.
                let trechos = std::mem::take(&mut self.gravacao_trechos);
                if !trechos.is_empty() {
                    let q = self.gravacao_qualidade;
                    std::thread::spawn(move || avisar_fim(fechar_trechos(trechos, None, q), true));
                }
            }
        }
    }

    /// Redesenha a barra a cada `TIQUE` enquanto grava e checa se o ffmpeg caiu.
    fn agendar_tique(&mut self) {
        if self.gravacao_tique {
            return;
        }
        self.gravacao_tique = true;
        let _ = self.loop_handle.insert_source(Timer::from_duration(TIQUE), |_, _, data| {
            let st = &mut data.state;
            if let Some(motivo) = st.gravacao.as_mut().and_then(|g| g.rec.viva()) {
                st.gravacao_caiu(motivo);
            }
            let disco_cheio = st.gravacao.as_mut().is_some_and(|g| {
                g.tiques += 1;
                g.tiques % TIQUES_DISCO == 0
                    && g.rec.caminho.parent().and_then(glove_recorder::espaco_livre).is_some_and(|l| l < glove_recorder::MIN_LIVRE_GRAVANDO)
            });
            if disco_cheio {
                tracing::warn!("gravação: o disco está quase cheio; parando");
                notificar(&tr!("A gravação parou: o disco está quase cheio"), &tr!("O que foi gravado foi salvo."));
                st.parar_gravacao();
            }
            if st.gravacao.is_none() {
                st.gravacao_tique = false;
                return TimeoutAction::Drop;
            }
            st.dirty = true;
            TimeoutAction::ToDuration(TIQUE)
        });
    }

    /// O ffmpeg caiu no meio. Salva o trecho gravado e avisa. Se o encoder era de
    /// hardware, retoma por software num arquivo novo.
    fn gravacao_caiu(&mut self, motivo: String) {
        let Some(g) = self.gravacao.take() else { return };
        self.dirty = true;
        tracing::warn!("gravação interrompida: {motivo}");
        let retomar = g.rec.e_hardware();
        let (alvo, opcoes) = (g.alvo, g.opcoes);
        if retomar {
            // Não há como saber se a placa volta: a continuação é pelo processador, e os
            // trechos viram um arquivo só ao parar.
            self.gravacao_trechos.push(std::thread::spawn(move || g.rec.parar_trecho()));
            self.gravacao_qualidade = opcoes.quality;
            self.gravacao_inicio = Some(g.inicio);
            self.comecar(alvo, opcoes, true, true);
        } else {
            let trechos = std::mem::take(&mut self.gravacao_trechos);
            std::thread::spawn(move || {
                let fim = if trechos.is_empty() { g.rec.parar() } else { fechar_trechos(trechos, Some(g.rec), opcoes.quality) };
                avisar_fim(fim, true);
            });
        }
    }

    /// Texto do tempo decorrido (m:ss, ou h:mm:ss) e se a bolinha está acesa (pisca).
    pub fn texto_gravacao(&self) -> (String, bool) {
        let Some(g) = self.gravacao.as_ref() else { return (String::new(), false) };
        let t = g.inicio.elapsed();
        let s = t.as_secs();
        let tempo = if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
        } else {
            format!("{:02}:{:02}", s / 60, s % 60)
        };
        (tempo, (t.as_millis() / TIQUE.as_millis()) % 2 == 0)
    }

    /// Para a gravação de propósito. O arquivo é finalizado numa thread (até 15 s) e o
    /// usuário é avisado pelo sistema.
    pub fn parar_gravacao(&mut self) {
        let Some(g) = self.gravacao.take() else { return };
        self.dirty = true;
        self.camera_refresh();
        let (soma, pior, n, enviados) = g.custo;
        tracing::info!(
            "gravação: {n} tiques, {enviados} quadros enviados, captura média {:.2} ms, pior {:.2} ms",
            soma.as_secs_f64() * 1000.0 / n.max(1) as f64,
            pior.as_secs_f64() * 1000.0
        );
        // Recorded fast on the processor: the real compression runs now, at the lowest
        // priority, and the file is ready only when it ends.
        let trechos = std::mem::take(&mut self.gravacao_trechos);
        if g.rec.compresses_after() || !trechos.is_empty() {
            notificar(
                &tr!("Comprimindo a gravação de tela…"),
                &tr!("O arquivo fica pronto em instantes; você será avisado."),
            );
        }
        let q = g.opcoes.quality;
        std::thread::spawn(move || {
            let fim = if trechos.is_empty() { g.rec.parar() } else { fechar_trechos(trechos, Some(g.rec), q) };
            avisar_fim(fim, false);
        });
    }
}

/// Waits for the parts stopped after a card failure, stops the last one (if any) and
/// joins them all into one file.
fn fechar_trechos(trechos: Vec<std::thread::JoinHandle<Encerramento>>, ultimo: Option<ActiveRecording>, q: Quality) -> Encerramento {
    let mut partes: Vec<Encerramento> = trechos.into_iter().filter_map(|t| t.join().ok()).collect();
    if let Some(r) = ultimo {
        partes.push(r.parar_trecho());
    }
    glove_recorder::juntar(partes, q)
}

/// Chamado depois de cada quadro renderizado: envia a tela, já recortada, à gravação.
pub fn quadro(state: &mut Glove, renderer: &mut GlesRenderer) {
    let Some(g) = state.gravacao.as_mut() else { return };
    if g.ultimo.elapsed() < g.opcoes.intervalo() {
        return;
    }
    g.ultimo = Instant::now();
    let t0 = g.ultimo;
    let mut enviado = false;
    let (recorte, fonte, cursor) = (g.recorte, g.fonte, g.opcoes.cursor);
    let mut tela = std::mem::take(&mut g.tela);
    // The frame read from the card started on the last tick: by now it is there.
    if let Some(m) = tela.pending.take() {
        match read_grab(renderer, &m) {
            Ok(q) => {
                enviado = g.rec.enviar(q);
            }
            Err(e) => tracing::warn!("gravação: leitura do quadro falhou: {e}"),
        }
    }
    // Com o mouse, como no Mac.
    if let Err(e) = grab_area(state, renderer, &mut tela, recorte, fonte, cursor) {
        tracing::warn!("gravação: quadro falhou: {e}");
    }
    if let Some(g) = state.gravacao.as_mut() {
        g.tela = tela;
        let t = t0.elapsed();
        g.custo = (g.custo.0 + t, g.custo.1.max(t), g.custo.2 + 1, g.custo.3 + enviado as u32);
    }
}

/// Avisa como a gravação terminou. Se há um trecho utilizável, mostra o caminho com
/// "Abrir"; se o arquivo ficou vazio, só a falha.
fn avisar_fim(fim: Encerramento, interrompida: bool) {
    let util = std::fs::metadata(&fim.caminho).map(|m| m.len() > 0).unwrap_or(false);
    if !util {
        let motivo = fim.erro.unwrap_or_default();
        tracing::warn!("gravação falhou: {motivo}");
        notificar(&tr!("Falha ao salvar a gravação de tela"), &motivo);
        return;
    }
    match fim.erro {
        None => {
            tracing::info!("gravação salva em {}", fim.caminho.display());
            notificar_gravacao(fim.caminho, &tr!("Gravação de tela salva"), fim.nota.as_deref().unwrap_or(""));
        }
        Some(motivo) => {
            tracing::warn!("gravação interrompida, trecho salvo em {}: {motivo}", fim.caminho.display());
            let titulo = if interrompida {
                tr!("Gravação interrompida. O que foi gravado foi salvo")
            } else {
                tr!("Gravação salva, mas com erro")
            };
            notificar_gravacao(fim.caminho, &titulo, &motivo);
        }
    }
}

/// Aviso pelo sistema (`notify-send`), numa thread: não espera.
fn notificar(titulo: &str, corpo: &str) {
    let (titulo, corpo) = (titulo.to_string(), corpo.to_string());
    std::thread::spawn(move || {
        let _ = Command::new("notify-send").args(["-a", "Glove", &titulo, &corpo]).status();
    });
}

/// Aviso com o caminho da gravação e o botão "Abrir" (abre no vídeo do Glove). O
/// `notify-send -w` espera o clique e imprime a ação escolhida.
fn notificar_gravacao(caminho: PathBuf, titulo: &str, extra: &str) {
    let titulo = titulo.to_string();
    let extra = extra.to_string();
    std::thread::spawn(move || {
        let mut corpo = caminho.display().to_string();
        if !extra.is_empty() {
            corpo.push('\n');
            corpo.push_str(&extra);
        }
        let acao = format!("abrir={}", tr!("Abrir"));
        let saida = Command::new("notify-send").args(["-a", "Glove", "-w", "-A", &acao, &titulo, &corpo]).output();
        let Ok(saida) = saida else { return };
        if String::from_utf8_lossy(&saida.stdout).lines().any(|l| l.trim() == "abrir") {
            let abriu = Command::new("glove-video").arg(&caminho).spawn().map(crate::reap::detached);
            if abriu.is_err() {
                let _ = Command::new("mpv").arg(&caminho).spawn().map(crate::reap::detached);
            }
        }
    });
}
