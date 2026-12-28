//! Sessão de gravação: sobe o `ffmpeg`, alimenta o `stdin` numa thread própria e
//! encerra com timeout. `iniciar` e `parar` bloqueiam (esperam processos), então
//! devem rodar fora do loop de renderização. `enviar` e `viva` nunca bloqueiam.
//!
//! Queda do ffmpeg no meio da gravação: o arquivo continua utilizável (mp4
//! fragmentado ou mkv), `parar` sempre devolve o caminho e o motivo, e o chamador
//! decide se avisa, se retoma por software etc.

use crate::{choose, gpu, software_validated, EncoderChoice, EncoderConfig, Format, Quality, VideoBackend};
use glove_config::tr;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Frames na fila. Quando cheia, `enviar` descarta o frame novo.
const FILA_FRAMES: usize = 4;
/// Sem frame novo por esse tempo, o último é reenviado (mantém A/V sincronizados).
const REENVIO: Duration = Duration::from_millis(100);
/// Ao parar, quanto esperar o ffmpeg terminar sozinho depois do EOF no vídeo (ele
/// ainda codifica o que estava na fila e escreve o fim do arquivo).
const PRAZO_EOF: Duration = Duration::from_secs(10);
/// Se não terminou com o EOF, recebe SIGINT (fim limpo, com o arquivo finalizado) e
/// tem esse tempo antes de ser morto.
const PRAZO_SIGINT: Duration = Duration::from_secs(5);
/// Código com que o ffmpeg sai depois de tratar um SIGINT/SIGTERM.
const SAIDA_POR_SINAL: i32 = 255;
/// Linhas finais do stderr guardadas, para explicar uma falha real.
const LINHAS_STDERR: usize = 8;
/// Se o ffmpeg morrer nesse intervalo após iniciar, conta como falha de inicialização.
const JANELA_INICIO: Duration = Duration::from_millis(500);

/// O que o usuário pediu para gravar.
#[derive(Debug, Clone)]
pub struct RecordingRequest {
    /// Tamanho do quadro em pixels (a região ou janela selecionada).
    pub largura: u32,
    pub altura: u32,
    pub fps: u32,
    pub pasta_saida: PathBuf,
    /// Áudio do sistema (monitor da saída padrão).
    pub audio_sistema: bool,
    /// Microfone (fonte padrão).
    pub microfone: bool,
    /// The frames come as NV12 (converted by the card: a plane of luma, then the chroma
    /// pairs at half size), not RGBA: no conversion left for the encoder to do.
    pub nv12: bool,
    /// Who encodes, the format and the quality the user chose.
    pub encoder: EncoderChoice,
    pub format: Format,
    pub quality: Quality,
}

/// The free space a recording needs to start (1 GiB) and under which it stops (300 MiB).
pub const MIN_LIVRE_INICIO: u64 = 1 << 30;
pub const MIN_LIVRE_GRAVANDO: u64 = 300 << 20;

/// Free bytes for the user in the file system of `dir`.
pub fn espaco_livre(dir: &Path) -> Option<u64> {
    let c = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid C string and a zeroed struct for the kernel to fill.
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some(st.f_bavail as u64 * st.f_frsize as u64)
}

/// Refuses to start with less than `min` free in `dir`.
fn conferir_espaco(dir: &Path, min: u64) -> Result<(), String> {
    match espaco_livre(dir) {
        Some(livre) if livre < min => Err(tr!("Não há espaço suficiente no disco para gravar: é preciso pelo menos 1 GB livre.").to_string()),
        _ => Ok(()),
    }
}

/// Gravação em andamento: o processo `ffmpeg` e a thread que alimenta seu `stdin`.
pub struct ActiveRecording {
    child: Option<Child>,
    frames: Option<SyncSender<Vec<u8>>>,
    /// Status do ffmpeg, depois de observado (ver `observar`).
    saida: Option<ExitStatus>,
    /// Últimas linhas do stderr do ffmpeg.
    stderr: Arc<Mutex<VecDeque<String>>>,
    pub caminho: PathBuf,
    pub config: EncoderConfig,
}

/// Status (bruto, como do `waitpid`) dos processos que outro recolheu e registrou aqui; a
/// gravação lê daqui antes de perguntar ao sistema. (The compositor now takes back only the
/// programs it lets go, not this ffmpeg: it is waited for here.)
static SAIDAS: Mutex<Vec<(u32, i32)>> = Mutex::new(Vec::new());

/// Chamado pelo compositor ao recolher um filho (`waitpid`) com o status dele.
pub fn registrar_saida(pid: u32, status: i32) {
    if let Ok(mut v) = SAIDAS.lock() {
        v.push((pid, status));
    }
}

/// Status de um filho: primeiro o que o compositor registrou, depois o do sistema.
fn status_de(child: &mut Child) -> std::io::Result<Option<ExitStatus>> {
    let pid = child.id();
    if let Ok(mut v) = SAIDAS.lock() {
        if let Some(i) = v.iter().position(|(p, _)| *p == pid) {
            let (_, st) = v.swap_remove(i);
            return Ok(Some(ExitStatus::from_raw(st)));
        }
    }
    child.try_wait()
}

/// Como a gravação terminou. `erro` é `Some` quando o ffmpeg caiu ou não finalizou
/// direito; `caminho` aponta para o que foi gravado até ali (pode estar parcial).
#[derive(Debug, Clone)]
pub struct Encerramento {
    pub caminho: PathBuf,
    pub erro: Option<String>,
    /// Something the user should know about a recording that went well (it was joined
    /// after the card failed).
    pub nota: Option<String>,
}

/// Argumentos do `ffmpeg`: vídeo RGBA pelo `pipe:0`, áudio do PulseAudio/PipeWire
/// (uma entrada por fonte) e a codificação escolhida.
pub fn montar_args(cfg: &EncoderConfig, req: &RecordingRequest, saida: &Path) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    push_all(&mut a, &["-hide_banner", "-loglevel", "warning", "-y"]);
    a.extend(cfg.pre_input_args.iter().cloned());

    push_all(&mut a, &["-f", "rawvideo", "-pix_fmt", if req.nv12 { "nv12" } else { "rgba" }, "-s"]);
    a.push(format!("{}x{}", req.largura, req.altura));
    // Sem `-r` na entrada: com ele, o ffmpeg conta quadros a `fps` e ignora o tempo de
    // parede, e o vídeo fica curto quando a tela não chega a `fps` (era 10 s para 30 s).
    push_all(&mut a, &["-use_wallclock_as_timestamps", "1", "-i", "pipe:0"]);

    // Áudio só é gravado se há encoder de áudio. Sem ele, a gravação segue sem som.
    // Sem `-use_wallclock_as_timestamps` aqui: o demuxer `pulse` já dá timestamps do
    // relógio de parede, compensando a latência. Carimbar de novo na leitura faz os
    // pacotes voltarem no tempo ("Non-monotonic DTS") e a duração sair errada.
    let mut fontes = 0;
    if cfg.audio_codec.is_some() {
        if req.audio_sistema {
            push_all(&mut a, &["-f", "pulse", "-i", "@DEFAULT_MONITOR@"]);
            fontes += 1;
        }
        if req.microfone {
            push_all(&mut a, &["-f", "pulse", "-i", "@DEFAULT_SOURCE@"]);
            fontes += 1;
        }
    }

    push_all(&mut a, &["-map", "0:v"]);
    let mic = format!("{MIC_CHAIN}[m]");
    match (req.audio_sistema && fontes > 0, req.microfone && fontes > 0) {
        (true, true) => push_all(
            &mut a,
            // Without `normalize=0`, amix halves each input: the voice of the microphone
            // came out 6 dB under what it is, too low beside the sound of the system.
            &["-filter_complex", &format!("[2:a]{mic};[1:a][m]amix=inputs=2:duration=longest:normalize=0[a]"), "-map", "[a]"],
        ),
        (false, true) => push_all(&mut a, &["-filter_complex", &format!("[1:a]{mic};[m]anull[a]"), "-map", "[a]"]),
        (true, false) => push_all(&mut a, &["-map", "1:a"]),
        (false, false) => {}
    }

    // The output at the chosen rate: without it FFmpeg takes the raw input's default
    // (25 fps) and drops the frames over it (a 60 fps recording came out at 25).
    push_all(&mut a, &["-fps_mode", "cfr", "-r"]);
    a.push(req.fps.max(1).to_string());
    a.push("-c:v".into());
    a.push(cfg.video_codec.into());
    a.extend(cfg.video_args.iter().cloned());
    if let Some(pf) = cfg.pixel_format {
        // x264 and NVENC take NV12 as it comes: asking for yuv420p would convert it back.
        let pf = if req.nv12 && matches!(cfg.video_codec, "libx264" | "h264_nvenc" | "hevc_nvenc") { "nv12" } else { pf };
        push_all(&mut a, &["-pix_fmt", pf]);
    }
    if let (Some(ac), true) = (cfg.audio_codec, fontes > 0) {
        push_all(&mut a, &["-c:a", ac, "-b:a", "160k"]);
        // A entrada do Pulse nunca chega ao fim. Sem `-shortest`, o EOF do vídeo (fechar
        // o stdin) não encerra o ffmpeg: ele seguia gravando áudio até ser morto, sem
        // escrever o fim do arquivo. Com ele, a saída termina junto com o vídeo.
        a.push("-shortest".into());
    }
    if cfg.file_extension == "mp4" {
        // Fragmentado: cada trecho já escrito fica tocável mesmo se o ffmpeg morrer.
        // (Com `faststart`, um arquivo interrompido não teria o índice e não abriria.)
        push_all(&mut a, &["-movflags", "+frag_keyframe+empty_moov+default_base_moof"]);
    }
    a.push(saida.display().to_string());
    a
}

/// What the voice of the microphone goes through, as a call in the browser does: many
/// microphones give a weak signal (a headset on a USB adapter came at -47 dB, with the
/// card's gain at its top), and the voice drowned under the hiss. Low rumble off, the
/// steady hiss taken out, then the level brought up to that of speech (up to 26 dB,
/// never the silence between words), with a limiter so a shout does not clip.
pub const MIC_CHAIN: &str = "aformat=channel_layouts=mono,highpass=f=90,afftdn=nf=-45:nr=20,\
    dynaudnorm=f=200:g=11:p=0.7:m=20:t=0.002,alimiter=limit=0.9:level=disabled,\
    aformat=channel_layouts=stereo";

fn push_all(a: &mut Vec<String>, itens: &[&str]) {
    a.extend(itens.iter().map(|s| s.to_string()));
}

/// Starts the recording with the encoder the choices ask for: the card first (see
/// `choose`). If the card's encoder fails to start, the processor records.
pub fn iniciar(req: &RecordingRequest) -> Result<ActiveRecording, String> {
    preparar_pasta(req)?;
    let hw = gpu::hardware()?;
    let cfg = choose(&hw, req.encoder, req.format, req.quality)?;
    match tenta(&cfg, req) {
        Err(erro) if cfg.backend != VideoBackend::Software => {
            eprintln!("[recorder] encoder {} falhou: {erro}", cfg.video_codec);
            tenta(&software_validated(hw.encoders, req.quality)?, req)
        }
        resultado => resultado,
    }
}

/// Starts directly with the processor's encoder: the recording goes on that way when
/// the card's encoder stops in the middle.
pub fn iniciar_software(req: &RecordingRequest) -> Result<ActiveRecording, String> {
    preparar_pasta(req)?;
    let hw = gpu::hardware()?;
    tenta(&software_validated(hw.encoders, req.quality)?, req)
}

fn preparar_pasta(req: &RecordingRequest) -> Result<(), String> {
    fs::create_dir_all(&req.pasta_saida).map_err(|e| format!("{}: {e}", tr!("Não foi possível criar a pasta de gravações")))?;
    conferir_espaco(&req.pasta_saida, MIN_LIVRE_INICIO)
}

fn tenta(cfg: &EncoderConfig, req: &RecordingRequest) -> Result<ActiveRecording, String> {
    let caminho = caminho_saida(req, cfg.file_extension)?;
    inicia(cfg, req, caminho)
}

/// Pasta padrão das gravações: `Vídeos/Gravações de tela`, na pasta Vídeos do sistema
/// (a do user-dirs, como as capturas vão para a pasta Imagens).
pub fn pasta_padrao() -> PathBuf {
    glove_config::arquivos::screen_recordings_dir()
}

/// Componentes de data e hora locais: (ano, mês, dia, hora, minuto, segundo).
fn agora_local() -> (i32, u32, u32, u32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    (
        tm.tm_year + 1900,
        tm.tm_mon as u32 + 1,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
        tm.tm_sec as u32,
    )
}

/// Caminho do arquivo: `<Gravação de tela>-aaaa-mm-dd hh-mm-ss.<ext>` na pasta pedida.
/// Se já existir um arquivo com esse nome (dois cliques no mesmo segundo), acrescenta ` (2)`, ` (3)`...
fn caminho_saida(req: &RecordingRequest, extensao: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(&req.pasta_saida)
        .map_err(|e| format!("{}: {e}", tr!("Não foi possível criar a pasta de gravações")))?;
    let (ano, mes, dia, h, m, s) = agora_local();
    let base = format!(
        "{}-{ano:04}-{mes:02}-{dia:02} {h:02}-{m:02}-{s:02}",
        tr!("Gravação de tela")
    );
    let mut caminho = req.pasta_saida.join(format!("{base}.{extensao}"));
    let mut n = 2;
    while caminho.exists() {
        caminho = req.pasta_saida.join(format!("{base} ({n}).{extensao}"));
        n += 1;
    }
    Ok(caminho)
}

/// Sobe o `ffmpeg` com a configuração dada e grava em `saida`.
fn inicia(cfg: &EncoderConfig, req: &RecordingRequest, saida: PathBuf) -> Result<ActiveRecording, String> {
    let args = montar_args(cfg, req, &saida);
    inicia_com_args(cfg, &args, saida)
}

/// Nice value of the ffmpeg of a recording.
const PRIORIDADE_FFMPEG: libc::c_int = 10;

fn inicia_com_args(cfg: &EncoderConfig, args: &[String], saida: PathBuf) -> Result<ActiveRecording, String> {
    let mut cmd = Command::new("ffmpeg");
    // The encoder runs below the desktop: with the CPU short, the frames of the screen and
    // the apps come first and the recording waits (x264 takes every core it finds).
    // SAFETY: only setpriority, async-signal-safe, between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, PRIORIDADE_FFMPEG);
            Ok(())
        });
    }
    let mut child = cmd
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", tr!("Não foi possível iniciar o FFmpeg")))?;

    // O stderr precisa ser drenado, senão o ffmpeg trava quando o buffer enche. As
    // últimas linhas ficam guardadas para explicar uma falha.
    let stderr: Arc<Mutex<VecDeque<String>>> = Arc::default();
    if let Some(err) = child.stderr.take() {
        let guarda = Arc::clone(&stderr);
        thread::spawn(move || {
            for linha in BufReader::new(err).lines().map_while(Result::ok) {
                eprintln!("[ffmpeg] {linha}");
                if let Ok(mut v) = guarda.lock() {
                    if v.len() == LINHAS_STDERR {
                        v.pop_front();
                    }
                    v.push_back(linha);
                }
            }
        });
    }
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| tr!("O FFmpeg não abriu a entrada de vídeo.").to_string())?;

    let (tx, rx) = sync_channel::<Vec<u8>>(FILA_FRAMES);
    // Thread própria: a thread de renderização só faz `try_send`. A alimentação não
    // é esperada, então o handle é descartado.
    thread::spawn(move || alimenta(stdin, rx));

    let mut rec = ActiveRecording {
        child: Some(child),
        saida: None,
        stderr,
        frames: Some(tx),
        caminho: saida,
        config: cfg.clone(),
    };

    // Um encoder que não sobe (device ocupado, driver ausente) morre logo no início.
    // `observar` também acha o status quando o compositor já recolheu o processo.
    thread::sleep(JANELA_INICIO);
    if let Ok(Some(status)) = rec.observar() {
        if !status.success() {
            let detalhe = rec.ultima_linha_stderr().map(|l| format!(" ({l})")).unwrap_or_default();
            return Err(format!("{}{detalhe}", tr!("O FFmpeg encerrou logo após iniciar.")));
        }
    }
    Ok(rec)
}

/// Escreve os frames no `stdin` do ffmpeg. Sem frame novo por `REENVIO`, repete o último.
/// Sai quando a fila fecha (gravação parada) ou o ffmpeg fecha a entrada (caiu).
fn alimenta(mut stdin: ChildStdin, rx: Receiver<Vec<u8>>) {
    let mut ultimo: Option<Vec<u8>> = None;
    loop {
        match rx.recv_timeout(REENVIO) {
            Ok(frame) => {
                if stdin.write_all(&frame).is_err() {
                    break;
                }
                ultimo = Some(frame);
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(f) = &ultimo {
                    if stdin.write_all(f).is_err() {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    // Ao sair, `stdin` é fechado: o ffmpeg recebe EOF e finaliza o arquivo.
}

/// `true` se o ffmpeg saiu por causa do SIGINT que a própria gravação mandou: ele trata
/// o sinal, fecha o arquivo e sai com 255 (ou morre do sinal, se já estava saindo).
fn saida_pelo_sigint(status: ExitStatus) -> bool {
    status.code() == Some(SAIDA_POR_SINAL) || status.signal() == Some(libc::SIGINT)
}

impl ActiveRecording {
    /// Sends a frame (RGBA, `largura * altura * 4` bytes, or NV12, `* 3 / 2`) without blocking.
    /// Retorna `false` se a fila está cheia ou o ffmpeg já caiu; o quadro é descartado.
    pub fn enviar(&self, quadro: Vec<u8>) -> bool {
        self.frames.as_ref().is_some_and(|tx| tx.try_send(quadro).is_ok())
    }

    /// `true` se o encoder usado é de hardware (candidato a retomar por software).
    pub fn e_hardware(&self) -> bool {
        self.config.backend != VideoBackend::Software
    }

    /// Diz se o ffmpeg caiu. `Some(motivo)` se parou; `None` enquanto roda.
    /// Não bloqueia: é chamado a cada tique, no loop de renderização.
    pub fn viva(&mut self) -> Option<String> {
        self.child.as_ref()?;
        match self.observar() {
            Ok(None) => None,
            Ok(Some(status)) => Some(self.motivo_saida(status)),
            Err(e) => Some(format!("{}: {e}", tr!("Falha ao verificar o FFmpeg"))),
        }
    }

    /// Última linha que o ffmpeg escreveu no stderr (em geral, o erro que o derrubou).
    fn ultima_linha_stderr(&self) -> Option<String> {
        self.stderr.lock().ok()?.back().cloned()
    }

    fn motivo_saida(&self, status: ExitStatus) -> String {
        let mut motivo = format!("{}: {status}", tr!("O FFmpeg parou inesperadamente"));
        if let Some(l) = self.ultima_linha_stderr() {
            motivo.push_str(" — ");
            motivo.push_str(&l);
        }
        motivo
    }

    /// Espera o ffmpeg sair por até `prazo`. `Ok(None)` se ainda está rodando.
    fn esperar(&mut self, prazo: Duration) -> std::io::Result<Option<ExitStatus>> {
        let limite = Instant::now() + prazo;
        loop {
            if let Some(st) = self.observar()? {
                return Ok(Some(st));
            }
            if Instant::now() >= limite {
                return Ok(None);
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Encerra o ffmpeg sem corromper o arquivo e diz se algo deu errado.
    ///
    /// 1. Fecha a fila: a thread de alimentação escreve o que falta e fecha o stdin.
    ///    Com o EOF no vídeo (e `-shortest` quando há áudio), o ffmpeg termina sozinho,
    ///    escreve o fim do arquivo e sai com 0.
    /// 2. Se não terminar em `PRAZO_EOF`, recebe SIGINT: ainda é um fim limpo (o
    ///    arquivo é finalizado), e a saída 255 que ele dá nesse caso não é erro.
    /// 3. Só se nem assim sair, é morto (SIGKILL), e isso é reportado.
    fn finalizar(&mut self) -> Option<String> {
        self.frames.take();
        self.child.as_ref()?;
        let erro = match self.esperar(PRAZO_EOF) {
            Ok(Some(st)) if st.success() => None,
            Ok(Some(st)) => Some(self.motivo_saida(st)),
            Ok(None) => {
                eprintln!("[recorder] o ffmpeg não terminou com o fim do vídeo; enviando SIGINT");
                if let Some(c) = self.child.as_ref() {
                    unsafe { libc::kill(c.id() as libc::pid_t, libc::SIGINT) };
                }
                match self.esperar(PRAZO_SIGINT) {
                    Ok(Some(st)) if st.success() || saida_pelo_sigint(st) => None,
                    Ok(Some(st)) => Some(self.motivo_saida(st)),
                    Ok(None) => {
                        if let Some(c) = self.child.as_mut() {
                            let _ = c.kill();
                            let _ = c.wait();
                        }
                        Some(tr!("O FFmpeg não finalizou a tempo.").to_string())
                    }
                    Err(e) => Some(format!("{}: {e}", tr!("Falha ao aguardar o FFmpeg"))),
                }
            }
            Err(e) => Some(format!("{}: {e}", tr!("Falha ao aguardar o FFmpeg"))),
        };
        self.child = None;
        erro
    }

    /// Status do ffmpeg, se já saiu. Guarda o status: depois de observado, não se perde.
    fn observar(&mut self) -> std::io::Result<Option<ExitStatus>> {
        if self.saida.is_some() {
            return Ok(self.saida);
        }
        let Some(child) = self.child.as_mut() else { return Ok(None) };
        let st = status_de(child)?;
        self.saida = st;
        Ok(st)
    }

    /// Para a gravação: fecha a entrada, espera o ffmpeg finalizar o arquivo (ver
    /// `finalizar`) e devolve sempre o caminho do que foi gravado, com o motivo se algo
    /// deu errado. Bloqueia: deve rodar numa thread própria.
    pub fn parar(mut self) -> Encerramento {
        let caminho = self.caminho.clone();
        if self.child.is_none() {
            self.frames.take();
            return Encerramento { caminho, erro: Some(tr!("A gravação já foi encerrada.").to_string()), nota: None };
        }
        let erro = self.finalizar();
        // Um arquivo vazio não serve a ninguém: isso também é um erro a mostrar.
        let vazio = fs::metadata(&caminho).map(|m| m.len() == 0).unwrap_or(true);
        let erro = erro.or_else(|| vazio.then(|| tr!("O arquivo da gravação ficou vazio.").to_string()));
        if erro.is_none() && caminho.extension().is_some_and(|e| e == "mp4") {
            // The real compression of a fast recording; failing that, (or with nothing to
            // compress) only the fragments come off, and the file stays as recorded.
            let comprimido = !self.config.finish_args.is_empty() && comprimir(&caminho, &self.config.finish_args);
            if !comprimido {
                sem_fragmentos(&caminho);
            }
        }
        Encerramento { caminho, erro, nota: None }
    }

    /// Whether `parar` compresses the file after the recording (the processor's encoder,
    /// which records fast): stopping then takes a while, and whoever stops can say so.
    pub fn compresses_after(&self) -> bool {
        !self.config.finish_args.is_empty() && self.caminho.extension().is_some_and(|e| e == "mp4")
    }

    /// Stops a part of a recording that will be joined (`juntar`): the file is closed as
    /// recorded, with no compression (the joining encodes it again).
    pub fn parar_trecho(mut self) -> Encerramento {
        let caminho = self.caminho.clone();
        let erro = if self.child.is_some() { self.finalizar() } else { None };
        self.frames.take();
        Encerramento { caminho, erro, nota: None }
    }

    /// Who encodes this recording, for the log and the user ("Intel (VA-API)").
    pub fn encoder_label(&self) -> &str {
        &self.config.label
    }
}

/// Whether the file has a sound stream (by `ffprobe`).
fn tem_audio(p: &Path) -> bool {
    Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0"])
        .arg(p)
        .output()
        .is_ok_and(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

/// Joins the parts of a recording whose card failed in the middle (the first recorded by
/// the card, the rest by the processor) into one MP4 in the name of the first, encoded by
/// the processor at `quality`, at the lowest priority; the parts are removed. If joining
/// fails, the parts stay and the error says so.
pub fn juntar(partes: Vec<Encerramento>, quality: Quality) -> Encerramento {
    let primeiro = partes.first().map(|p| p.caminho.clone()).unwrap_or_default();
    let uteis: Vec<PathBuf> =
        partes.iter().map(|p| p.caminho.clone()).filter(|c| fs::metadata(c).is_ok_and(|m| m.len() > 0)).collect();
    if uteis.is_empty() {
        let erro = partes.iter().rev().find_map(|p| p.erro.clone()).unwrap_or_else(|| tr!("O arquivo da gravação ficou vazio.").to_string());
        return Encerramento { caminho: primeiro, erro: Some(erro), nota: None };
    }
    let destino = primeiro.with_extension("mp4");
    let audio = uteis.iter().all(|p| tem_audio(p));
    let n = uteis.len();
    let mut filtro = String::new();
    for i in 0..n {
        filtro.push_str(&format!("[{i}:v]"));
        if audio {
            filtro.push_str(&format!("[{i}:a]"));
        }
    }
    filtro.push_str(&format!("concat=n={n}:v=1:a={}[v]", audio as u8));
    if audio {
        filtro.push_str("[a]");
    }
    let mut cmd = Command::new("ffmpeg");
    // SAFETY: only setpriority, async-signal-safe, between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 19);
            Ok(())
        });
    }
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    for p in &uteis {
        cmd.arg("-i").arg(p);
    }
    cmd.args(["-filter_complex", &filtro, "-map", "[v]"]);
    if audio {
        cmd.args(["-map", "[a]", "-c:a", "aac", "-b:a", "160k"]);
    }
    let crf = match quality {
        Quality::High => "20",
        Quality::Medium => "23",
        Quality::Small => "28",
    };
    cmd.args(["-c:v", "libx264", "-preset", "medium", "-crf", crf, "-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
    if !reescrever(&destino, cmd, "juntar os trechos de") {
        return Encerramento {
            caminho: primeiro,
            erro: Some(tr!("Não deu para juntar os trechos da gravação: eles ficaram separados na mesma pasta.").to_string()),
            nota: None,
        };
    }
    for p in partes.iter().map(|p| &p.caminho).filter(|c| **c != destino) {
        let _ = fs::remove_file(p);
    }
    Encerramento {
        caminho: destino,
        erro: None,
        nota: Some(tr!("A placa de vídeo falhou no meio; a gravação continuou pelo processador.").to_string()),
    }
}

/// The final compression of a recording made fast (`EncoderConfig::finish_args`): a new
/// encoding of the video at the lowest priority (and, on Linux, the disk's idle class),
/// so the desktop does not feel it; the audio is copied. The file is replaced only when
/// the compressed one comes out whole.
fn comprimir(caminho: &Path, finish_args: &[String]) -> bool {
    let mut cmd = Command::new("ffmpeg");
    // SAFETY: only setpriority/ioprio_set, async-signal-safe, between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 19);
            #[cfg(target_os = "linux")]
            {
                // IOPRIO_WHO_PROCESS, class IDLE (3) << 13.
                libc::syscall(libc::SYS_ioprio_set, 1, 0, 3 << 13);
            }
            Ok(())
        });
    }
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(caminho)
        .args(["-map", "0"])
        .args(finish_args)
        .args(["-c:a", "copy", "-movflags", "+faststart"]);
    reescrever(caminho, cmd, "comprimir")
}

/// Runs `cmd` (an ffmpeg writing `caminho` with the `tmp.mp4` extension) and puts what it
/// wrote in place of `caminho` when it ends well; otherwise removes it.
fn reescrever(caminho: &Path, mut cmd: Command, o_que: &str) -> bool {
    let tmp = caminho.with_extension("tmp.mp4");
    let mut child = match cmd.arg(&tmp).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[recorder] sem o ffmpeg para {o_que}: {e}");
            return false;
        }
    };
    // The status may come from the record (`registrar_saida`), as with the recording's ffmpeg.
    // Reaped but not yet in the record (an error from `try_wait`): a little more time.
    let mut sem_status = 0;
    let ok = loop {
        match status_de(&mut child) {
            Ok(Some(st)) => break st.success(),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) if sem_status < 40 => {
                sem_status += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(_) => break false,
        }
    };
    let cheio = fs::metadata(&tmp).is_ok_and(|m| m.len() > 0);
    if ok && cheio && fs::rename(&tmp, caminho).is_ok() {
        return true;
    }
    eprintln!("[recorder] não deu para {o_que} {}; fica como foi gravado", caminho.display());
    let _ = fs::remove_file(&tmp);
    false
}

/// The finished recording as a plain MP4, with the index at the start (`+faststart`):
/// it is written fragmented, so that what was recorded survives a crash, but WhatsApp and
/// other apps refuse fragmented MP4s. A copy of the streams (no new encoding, seconds even
/// for long recordings); if it fails, the fragmented file stays as it is.
fn sem_fragmentos(caminho: &Path) {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(caminho)
        .args(["-map", "0", "-c", "copy", "-movflags", "+faststart"]);
    reescrever(caminho, cmd, "tirar os fragmentos de");
}

impl Drop for ActiveRecording {
    /// Se a gravação for descartada sem `parar` (ex.: o compositor fechando), pede o
    /// fim limpo ao ffmpeg, para ele fechar o arquivo, e só mata se ele não responder.
    fn drop(&mut self) {
        if let Some(erro) = self.finalizar() {
            eprintln!("[recorder] gravação descartada: {erro}");
        }
    }
}

#[cfg(test)]
mod status_testes {
    use super::*;

    /// O compositor recolhe o filho antes da gravação: o status registrado não se perde.
    #[test]
    fn status_recolhido_pelo_compositor_nao_se_perde() {
        let mut child = Command::new("sh").args(["-c", "exit 3"]).spawn().unwrap();
        let pid = child.id();
        // Simula o `waitpid(-1)` do compositor: recolhe o filho e registra o status.
        let mut status: libc::c_int = 0;
        let r = unsafe { libc::waitpid(pid as libc::pid_t, &mut status, 0) };
        assert_eq!(r, pid as libc::pid_t);
        registrar_saida(pid, status);
        let observado = status_de(&mut child).unwrap().expect("o status deve estar registrado");
        assert_eq!(observado.code(), Some(3));
        // Depois de lido, o sistema já não tem o status: o registro é a única fonte.
        assert!(child.try_wait().is_err());
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pedido(pasta: PathBuf) -> RecordingRequest {
        RecordingRequest {
            largura: 64,
            altura: 48,
            fps: 10,
            pasta_saida: pasta,
            audio_sistema: false,
            microfone: false,
            nv12: false,
            encoder: EncoderChoice::Auto,
            format: Format::H264,
            quality: Quality::High,
        }
    }

    fn cfg(audio: Option<&'static str>) -> EncoderConfig {
        EncoderConfig {
            backend: VideoBackend::Software,
            video_codec: "mpeg4",
            audio_codec: audio,
            pixel_format: Some("yuv420p"),
            pre_input_args: vec![],
            video_args: vec!["-q:v".into(), "5".into()],
            file_extension: "mp4",
            finish_args: vec![],
            label: String::new(),
        }
    }

    #[test]
    fn nv12_frames_go_to_x264_without_conversion() {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.nv12 = true;
        // The formats after each -pix_fmt: the input's, then the output's.
        let formatos = |a: &[String]| a.windows(2).filter(|w| w[0] == "-pix_fmt").map(|w| w[1].clone()).collect::<Vec<_>>();
        let mut c = cfg(None);
        c.video_codec = "libx264";
        assert_eq!(formatos(&montar_args(&c, &r, Path::new("/tmp/x.mp4"))), ["nv12", "nv12"]);
        // Another encoder converts to what it takes.
        assert_eq!(formatos(&montar_args(&cfg(None), &r, Path::new("/tmp/x.mp4"))), ["nv12", "yuv420p"]);
        r.nv12 = false;
        assert_eq!(formatos(&montar_args(&c, &r, Path::new("/tmp/x.mp4"))), ["rgba", "yuv420p"]);
    }

    #[test]
    fn args_com_duas_fontes_de_audio_fazem_mix() {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.audio_sistema = true;
        r.microfone = true;
        let a = montar_args(&cfg(Some("aac")), &r, Path::new("/tmp/x.mp4"));
        assert!(a.contains(&"@DEFAULT_MONITOR@".to_string()));
        assert!(a.contains(&"@DEFAULT_SOURCE@".to_string()));
        assert!(a.contains(&"-filter_complex".to_string()));
        assert!(a.windows(2).any(|w| w == ["-c:a", "aac"]));
        assert!(a.contains(&"pipe:0".to_string()));
    }

    #[test]
    fn a_voz_do_microfone_passa_pelo_ganho() {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.audio_sistema = false;
        r.microfone = true;
        let a = montar_args(&cfg(Some("aac")), &r, Path::new("/tmp/x.mp4"));
        let f = a.iter().position(|x| x == "-filter_complex").map(|i| a[i + 1].clone()).unwrap();
        assert!(f.starts_with("[1:a]") && f.contains("dynaudnorm"), "{f}");
        r.audio_sistema = true;
        let a = montar_args(&cfg(Some("aac")), &r, Path::new("/tmp/x.mp4"));
        let f = a.iter().position(|x| x == "-filter_complex").map(|i| a[i + 1].clone()).unwrap();
        assert!(f.starts_with("[2:a]") && f.contains("[1:a][m]amix"), "{f}");
    }

    #[test]
    fn the_file_has_the_chosen_frame_rate() {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.fps = 60;
        let a = montar_args(&cfg(None), &r, Path::new("/tmp/x.mp4"));
        let i = a.iter().position(|x| x == "-c:v").unwrap();
        assert!(a[..i].windows(2).any(|w| w == ["-r", "60"]), "{a:?}");
        assert!(a[..i].windows(2).any(|w| w == ["-fps_mode", "cfr"]), "{a:?}");
    }

    #[test]
    fn mp4_e_fragmentado_para_sobreviver_a_queda() {
        let a = montar_args(&cfg(None), &pedido(PathBuf::from("/tmp")), Path::new("/tmp/x.mp4"));
        assert!(a.contains(&"+frag_keyframe+empty_moov+default_base_moof".to_string()));
        assert!(!a.iter().any(|x| x.contains("faststart")));
    }

    #[test]
    fn nome_segue_o_padrao_com_data_e_hora() {
        let dir = std::env::temp_dir().join(format!("glove-recorder-nome-{}", std::process::id()));
        let caminho = caminho_saida(&pedido(dir.clone()), "mp4").unwrap();
        let nome = caminho.file_name().unwrap().to_string_lossy().to_string();
        let _ = fs::remove_dir_all(&dir);
        // "Gravação de tela-aaaa-mm-dd hh-mm-ss.mp4"
        let prefixo = format!("{}-", tr!("Gravação de tela"));
        assert!(nome.starts_with(&prefixo), "{nome}");
        let data = &nome[prefixo.len()..nome.len() - ".mp4".len()];
        assert_eq!(data.len(), "aaaa-mm-dd hh-mm-ss".len(), "{nome}");
        assert!(nome.ends_with(".mp4"));
    }

    #[test]
    fn pasta_padrao_termina_em_gravacoes_de_tela() {
        let p = pasta_padrao();
        assert!(p.ends_with(tr!("Gravações de tela")), "{}", p.display());
    }

    /// The bench of the screen recording (task 1 of `screen-recording-encoders`): 10 s of
    /// 1920×1080 NV12 frames that change, at 30 fps, through each encoder named in
    /// `GLOVE_RECORDER_BENCH` (e.g. `libx264,h264_vaapi`). Reports the ffmpeg's processor
    /// time and the file's duration. Run alone:
    /// `GLOVE_RECORDER_BENCH=libx264,h264_vaapi cargo test --release -p glove-recorder bench_ -- --ignored --nocapture --test-threads=1`
    #[test]
    #[ignore]
    fn bench_encoders() {
        let Ok(list) = std::env::var("GLOVE_RECORDER_BENCH") else { return };
        let fps: u64 = std::env::var("GLOVE_RECORDER_BENCH_FPS").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
        let (w, h) = (1920usize, 1080usize);
        // 30 frames: a gradient with a bright block that moves, like a window dragged.
        let quadros: Vec<Vec<u8>> = (0..30)
            .map(|k| {
                let mut f = vec![0u8; w * h * 3 / 2];
                for y in 0..h {
                    for x in 0..w {
                        let dentro = (x / 8).abs_diff(k * 20) < 30 && (y / 8).abs_diff(40 + k) < 20;
                        f[y * w + x] = if dentro { 235 } else { ((x + y) / 12) as u8 };
                    }
                }
                for (i, b) in f[w * h..].iter_mut().enumerate() {
                    *b = 128u8.wrapping_add(((i / w) as u8) / 4);
                }
                f
            })
            .collect();
        let hw = crate::gpu::hardware().expect("ffmpeg");
        let dir = std::env::temp_dir().join(format!("glove-recorder-bench-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for codec in list.split(',') {
            let cfg = if codec.starts_with("lib") {
                crate::software_config(&hw.encoders, Quality::High).unwrap()
            } else {
                let Some(e) = hw.working.iter().find(|e| e.codec == codec) else {
                    eprintln!("bench: {codec} não funciona nesta máquina");
                    continue;
                };
                crate::hardware_config(e, Quality::High, &hw.encoders)
            };
            let mut r = pedido(dir.clone());
            (r.largura, r.altura, r.nv12, r.fps) = (w as u32, h as u32, true, fps as u32);
            let caminho = dir.join(format!("{codec}.mp4"));
            let antes = cpu_filhos();
            let rec = inicia(&cfg, &r, caminho.clone()).expect("o ffmpeg deve iniciar");
            let t0 = Instant::now();
            let mut n = 0usize;
            let mut aceitos = 0usize;
            while t0.elapsed() < Duration::from_secs(10) {
                aceitos += rec.enviar(quadros[n % quadros.len()].clone()) as usize;
                n += 1;
                let proximo = t0 + Duration::from_millis(1000 * n as u64 / fps);
                if let Some(d) = proximo.checked_duration_since(Instant::now()) {
                    thread::sleep(d);
                }
            }
            let gravado = t0.elapsed().as_secs_f64() + JANELA_INICIO.as_secs_f64();
            let fim = rec.parar_trecho();
            let cpu = cpu_filhos() - antes;
            let dur = duracao(&fim.caminho).unwrap_or(0.0);
            let n_quadros = Command::new("ffprobe")
                .args(["-v", "error", "-count_frames", "-select_streams", "v", "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0"])
                .arg(&fim.caminho)
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default();
            let mb = fs::metadata(&fim.caminho).map(|m| m.len()).unwrap_or(0) as f64 / 1e6;
            eprintln!(
                "bench {codec:>12} ({}): CPU do ffmpeg {cpu:.2} s em 10 s; quadros {aceitos}/{n} enviados, {n_quadros} no arquivo ({fps} fps); duração {dur:.2} s (gravado {gravado:.2} s); {mb:.1} MB; erro {:?}",
                cfg.label, fim.erro
            );
        }
        if std::env::var_os("GLOVE_RECORDER_BENCH_KEEP").is_none() {
            let _ = fs::remove_dir_all(&dir);
        } else {
            eprintln!("bench: arquivos em {}", dir.display());
        }
    }

    /// Processor time (user + system, s) of the children already reaped.
    fn cpu_filhos() -> f64 {
        let mut u: libc::rusage = unsafe { std::mem::zeroed() };
        unsafe { libc::getrusage(libc::RUSAGE_CHILDREN, &mut u) };
        let t = |v: libc::timeval| v.tv_sec as f64 + v.tv_usec as f64 / 1e6;
        t(u.ru_utime) + t(u.ru_stime)
    }

    /// With no encoder of the processor that works, there is nothing to record with.
    #[test]
    fn sem_encoder_que_funcione_da_erro() {
        let mut enc = crate::Encoders::default();
        enc.video.insert("encoder_inexistente".to_string());
        assert!(software_validated(enc, Quality::High).is_err());
    }

    #[test]
    fn sem_espaco_nao_comeca() {
        let dir = std::env::temp_dir();
        assert!(espaco_livre(&dir).is_some_and(|l| l > 0));
        assert!(conferir_espaco(&dir, u64::MAX).is_err());
        assert!(conferir_espaco(&dir, 0).is_ok());
    }

    /// The card fails in the middle: the part it recorded and the processor's part
    /// become one MP4 with both durations, in the first part's name, and the parts go.
    #[test]
    fn the_parts_become_one_file() {
        if !ffmpeg_tem_aac() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-juntar-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut partes = Vec::new();
        for (nome, seg) in [("a.mp4", 2), ("b.mp4", 1)] {
            let caminho = dir.join(nome);
            let rec = inicia_com_args(&cfg(Some("aac")), &args_com_audio_infinito(&caminho), caminho.clone()).expect("o ffmpeg deve iniciar");
            let fim = Instant::now() + Duration::from_secs(seg);
            let mut i = 0u8;
            while Instant::now() < fim {
                let mut q = vec![128u8; 64 * 48 * 4];
                q[0] = i;
                i = i.wrapping_add(1);
                rec.enviar(q);
                thread::sleep(Duration::from_millis(100));
            }
            partes.push(rec.parar_trecho());
        }
        let total: f64 = partes.iter().filter_map(|p| duracao(&p.caminho)).sum();
        let fim = juntar(partes, Quality::Medium);
        let dur = duracao(&fim.caminho);
        let sobrou: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_none(), "{:?}", fim.erro);
        assert!(fim.nota.is_some());
        assert_eq!(fim.caminho.file_name().unwrap(), "a.mp4");
        assert_eq!(sobrou.len(), 1, "{sobrou:?}");
        if let Some(d) = dur {
            assert!((d - total).abs() < 0.6, "joined {d} s, parts {total} s");
        }
    }

    #[test]
    fn sem_encoder_de_audio_nao_mapeia_audio() {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.microfone = true;
        let a = montar_args(&cfg(None), &r, Path::new("/tmp/x.mp4"));
        assert!(!a.contains(&"-c:a".to_string()));
        assert!(!a.contains(&"@DEFAULT_SOURCE@".to_string()));
    }

    /// Grava quadros de verdade com o `ffmpeg` local (usa `mpeg4`, que existe em qualquer build).
    #[test]
    fn grava_quadros_no_arquivo() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-teste-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let r = pedido(dir.clone());
        let mut rec = inicia(&cfg(None), &r, dir.join("teste.mp4")).expect("o ffmpeg deve iniciar");

        let aceitos = (0..20)
            .filter(|i| {
                let mut quadro = vec![128u8; 64 * 48 * 4];
                quadro[0] = *i as u8;
                thread::sleep(Duration::from_millis(50));
                rec.enviar(quadro)
            })
            .count();
        assert!(aceitos >= 10, "a fila aceitou só {aceitos} quadros");
        assert!(rec.viva().is_none(), "o ffmpeg deveria estar rodando");

        let fim = rec.parar();
        let tamanho = fs::metadata(&fim.caminho).map(|m| m.len()).unwrap_or(0);
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_none(), "{:?}", fim.erro);
        assert!(tamanho > 0, "arquivo vazio: {}", fim.caminho.display());
    }

    #[test]
    fn audio_usa_shortest_e_timestamps_do_pulse() {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.microfone = true;
        let a = montar_args(&cfg(Some("aac")), &r, Path::new("/tmp/x.mp4"));
        assert!(a.contains(&"-shortest".to_string()), "sem -shortest o ffmpeg não termina: {a:?}");
        // O wallclock só vale para o vídeo (pipe:0), não para o pulse.
        let i_pulse = a.iter().position(|x| x == "pulse").unwrap();
        assert!(!a[i_pulse..].contains(&"-use_wallclock_as_timestamps".to_string()), "{a:?}");
        // Sem áudio, não há por que pôr -shortest.
        let sem = montar_args(&cfg(None), &pedido(PathBuf::from("/tmp")), Path::new("/tmp/x.mp4"));
        assert!(!sem.contains(&"-shortest".to_string()));
    }

    /// Os argumentos de verdade, com o pulse trocado por um áudio `lavfi` que, como
    /// ele, nunca acaba. Assim o teste não depende de haver PulseAudio na máquina.
    fn args_com_audio_infinito(saida: &Path) -> Vec<String> {
        let mut r = pedido(PathBuf::from("/tmp"));
        r.microfone = true;
        montar_args(&cfg(Some("aac")), &r, saida)
            .into_iter()
            .map(|x| match x.as_str() {
                "pulse" => "lavfi".to_string(),
                "@DEFAULT_SOURCE@" => "anullsrc=r=48000:cl=stereo".to_string(),
                _ => x,
            })
            .collect()
    }

    /// Duração (s) do container, segundo o `ffprobe`. `None` se não há `ffprobe`.
    fn duracao(caminho: &Path) -> Option<f64> {
        let out = Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1"])
            .arg(caminho)
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    }

    /// Grava `segundos` com quadros a 10 fps e devolve o encerramento e quanto `parar` levou.
    fn grava_por(rec: ActiveRecording, segundos: u64) -> (Encerramento, Duration) {
        let fim = Instant::now() + Duration::from_secs(segundos);
        let mut i = 0u8;
        while Instant::now() < fim {
            let mut quadro = vec![128u8; 64 * 48 * 4];
            quadro[0] = i;
            i = i.wrapping_add(1);
            rec.enviar(quadro);
            thread::sleep(Duration::from_millis(100));
        }
        let t = Instant::now();
        let enc = rec.parar();
        // The finished MP4 is a plain one (WhatsApp refuses fragmented ones): no `moof`
        // box, and the index (`moov`) before the data (`mdat`).
        if enc.erro.is_none() && enc.caminho.extension().is_some_and(|e| e == "mp4") {
            let dados = fs::read(&enc.caminho).unwrap();
            let achar = |c: &[u8]| dados.windows(4).position(|w| w == c);
            assert!(achar(b"moof").is_none(), "a gravação ficou fragmentada");
            assert!(achar(b"moov").unwrap() < achar(b"mdat").unwrap(), "o índice não está no começo");
        }
        (enc, t.elapsed())
    }

    /// O ffmpeg existe e tem o codificador `aac` (há builds sem ele): senão, os testes
    /// que gravam com ele são pulados.
    fn ffmpeg_tem_aac() -> bool {
        Command::new("ffmpeg")
            .args(["-hide_banner", "-encoders"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.split_whitespace().nth(1) == Some("aac")))
    }

    /// O bug: com áudio (entrada infinita), fechar o vídeo não encerrava o ffmpeg; ele
    /// era morto ao fim do prazo, a gravação saía "com erro" e a duração errada.
    #[test]
    fn parar_com_audio_finaliza_limpo_e_com_a_duracao_certa() {
        if !ffmpeg_tem_aac() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-audio-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("audio.mp4");
        let rec = inicia_com_args(&cfg(Some("aac")), &args_com_audio_infinito(&caminho), caminho.clone())
            .expect("o ffmpeg deve iniciar");
        let (fim, levou) = grava_por(rec, 4);
        let dur = duracao(&caminho);
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_none(), "{:?}", fim.erro);
        assert!(levou < PRAZO_EOF, "o ffmpeg deveria terminar com o EOF, levou {levou:?}");
        if let Some(d) = dur {
            // 0,5 s de início (JANELA_INICIO) + 4 s gravando.
            assert!((3.5..=5.5).contains(&d), "duração {d} s, esperado ~4,5 s");
        }
    }

    /// x264 on the processor: recorded fast, compressed after stopping. The file that
    /// stays is the compressed one (H.264, whole, unfragmented, audio kept), and no
    /// temporary file is left behind.
    #[test]
    fn a_fast_recording_is_compressed_after_stopping() {
        if !ffmpeg_tem_aac() || !Command::new("ffmpeg").args(["-hide_banner", "-encoders"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("libx264")) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-finish-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("fast.mp4");
        let mut c = cfg(Some("aac"));
        c.video_codec = "libx264";
        c.video_args = vec!["-preset".into(), "ultrafast".into(), "-crf".into(), "18".into()];
        c.finish_args = ["-c:v", "libx264", "-preset", "medium", "-crf", "23", "-pix_fmt", "yuv420p"].map(String::from).to_vec();
        let rec = inicia_com_args(&c, &args_com_audio_infinito(&caminho), caminho.clone()).expect("o ffmpeg deve iniciar");
        assert!(rec.compresses_after());
        let (fim, _) = grava_por(rec, 2);
        let streams = Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0"])
            .arg(&caminho)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string());
        let sobrou = fs::read_dir(&dir).unwrap().count();
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_none(), "{:?}", fim.erro);
        assert_eq!(sobrou, 1, "o arquivo temporário da compressão ficou para trás");
        if let Ok(s) = streams {
            assert!(s.contains("h264") && s.contains("aac"), "streams: {s}");
        }
    }

    /// A failed compression (here: an encoder that does not exist) keeps the recording.
    #[test]
    fn a_failed_compression_keeps_the_recording() {
        if !ffmpeg_tem_aac() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-nofinish-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("kept.mp4");
        let mut c = cfg(Some("aac"));
        c.finish_args = vec!["-c:v".into(), "no-such-encoder".into()];
        let rec = inicia_com_args(&c, &args_com_audio_infinito(&caminho), caminho.clone()).expect("o ffmpeg deve iniciar");
        let (fim, _) = grava_por(rec, 2);
        let dur = duracao(&caminho);
        let sobrou = fs::read_dir(&dir).unwrap().count();
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_none(), "{:?}", fim.erro);
        assert_eq!(sobrou, 1);
        if let Some(d) = dur {
            assert!(d > 1.5, "a gravação deve continuar tocável, duração {d}");
        }
    }

    /// Se o EOF não bastar (aqui: áudio infinito sem `-shortest`), o SIGINT finaliza o
    /// arquivo e a saída 255 do ffmpeg não conta como erro.
    #[test]
    fn sem_fim_pelo_eof_o_sigint_finaliza_sem_erro() {
        if !ffmpeg_tem_aac() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-sigint-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("sigint.mp4");
        let args: Vec<String> = args_com_audio_infinito(&caminho).into_iter().filter(|x| x != "-shortest").collect();
        let rec = inicia_com_args(&cfg(Some("aac")), &args, caminho.clone()).expect("o ffmpeg deve iniciar");
        let (fim, levou) = grava_por(rec, 2);
        let dur = duracao(&caminho);
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_none(), "{:?}", fim.erro);
        assert!(levou < PRAZO_EOF + PRAZO_SIGINT, "não deveria precisar matar, levou {levou:?}");
        if let Some(d) = dur {
            assert!(d > 1.5, "o arquivo deve estar finalizado e tocável, duração {d}");
        }
    }

    /// Se o ffmpeg cai no meio, `viva` avisa e `parar` ainda devolve o que foi gravado.
    #[test]
    fn queda_no_meio_devolve_o_arquivo_parcial() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("glove-recorder-queda-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let r = pedido(dir.clone());
        let mut rec = inicia(&cfg(None), &r, dir.join("queda.mp4")).expect("o ffmpeg deve iniciar");
        for i in 0..10u8 {
            let mut quadro = vec![128u8; 64 * 48 * 4];
            quadro[0] = i;
            rec.enviar(quadro);
            thread::sleep(Duration::from_millis(50));
        }
        // Simula a queda: mata o ffmpeg como se o sistema o tivesse derrubado.
        if let Some(c) = rec.child.as_mut() {
            let _ = c.kill();
        }
        let motivo = (0..100).find_map(|_| {
            thread::sleep(Duration::from_millis(20));
            rec.viva()
        });
        assert!(motivo.is_some(), "viva deveria acusar a queda");

        let fim = rec.parar();
        let tamanho = fs::metadata(&fim.caminho).map(|m| m.len()).unwrap_or(0);
        let _ = fs::remove_dir_all(&dir);
        assert!(fim.erro.is_some(), "a queda deve aparecer no erro");
        assert!(tamanho > 0, "o trecho gravado deve ser salvo");
    }
}
