//! Vídeo: a janela do Vídeo é a do mpv (aberto logo de início, vazio, e que
//! recebe cada vídeo aberto), sem os controles dele; esta janela, sem moldura,
//! é o painel escuro por cima: com um vídeo, a barra dos controles (tocar e
//! pausar, a barra do tempo, o volume e a tela cheia); sem vídeo, o painel do
//! meio com o Abrir. O Glove prende o painel sobre a imagem e esmaece a barra
//! com o mouse parado enquanto o vídeo toca (`videohud` no compositor). Fala
//! com o mpv pelo soquete JSON dele.
//!
//! Os menus têm o resto: abrir arquivo ou endereço, recentes, o próximo e o
//! anterior da pasta, velocidade, repetir, tamanho e proporção da imagem,
//! captura de quadro, faixas de áudio e de legenda, carregar legenda, atrasos
//! e tamanho da legenda. As Preferências guardam o volume, continuar de onde
//! parou, a decodificação pela placa de vídeo e os idiomas preferidos.

use glove_config::tr;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glove_ui::{
    paint::{draw::*, Color},
    run, AlertKind, App, Choice, FileBrowser, Menu, MenuItem, Rect, Ticks, Ui, WindowOptions,
};
use serde_json::{json, Value};

const EXTS: [&str; 13] = ["mp4", "mkv", "webm", "avi", "mov", "m4v", "ogv", "mpg", "mpeg", "wmv", "flv", "ts", "3gp"];
const SUB_EXTS: [&str; 6] = ["srt", "ass", "ssa", "vtt", "sub", "idx"];
const SPEEDS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
/// Proporções: (valor do mpv, nome).
const ASPECTS: [(&str, &str); 5] = [("-1", "Automática"), ("16:9", "16:9"), ("4:3", "4:3"), ("2.35:1", "2,35:1"), ("1:1", "1:1")];
const PREFS_WIN: u32 = 1;
/// Abrir Endereço: uma janela própria, presa à dos controles.
const URL_WIN: u32 = 2;
/// Altura da barra dos controles.
const HUD_H: u32 = 80;
/// O painel do vídeo vazio (no meio da janela).
const EMPTY_SIZE: (f32, f32) = (380.0, 176.0);
/// O fim do título dos controles enquanto o vídeo toca: o Glove pode escondê-los
/// (o mesmo do `videohud` do compositor).
const AUTOHIDE: char = '\u{2060}';
const MAX_RECENTS: usize = 10;

/// Uma faixa do arquivo (vídeo, áudio ou legenda).
#[derive(Clone, Debug, Default, PartialEq)]
struct Track {
    id: i64,
    kind: String,
    title: String,
    lang: String,
    codec: String,
    selected: bool,
    external: bool,
}

impl Track {
    /// "Português — Comentários (srt)", "Faixa 2 (aac)".
    fn label(&self) -> String {
        let lang = lang_name(&self.lang);
        let mut s = match (lang.is_empty(), self.title.is_empty()) {
            (false, false) => format!("{lang} — {}", self.title),
            (false, true) => lang,
            (true, false) => self.title.clone(),
            (true, true) => tr!("Faixa {}", self.id).to_string(),
        };
        if !self.codec.is_empty() {
            s.push_str(&format!(" ({})", self.codec));
        }
        if self.external {
            s.push_str(&format!(" — {}", tr!("arquivo")));
        }
        s
    }
}

/// Nome do idioma pelo código (os mais comuns); senão, o próprio código.
fn lang_name(code: &str) -> String {
    let n = match code.to_lowercase().as_str() {
        "pt" | "por" | "pob" | "pt-br" | "pt_br" => tr!("Português"),
        "en" | "eng" => tr!("Inglês"),
        "es" | "spa" => tr!("Espanhol"),
        "fr" | "fre" | "fra" => tr!("Francês"),
        "de" | "ger" | "deu" => tr!("Alemão"),
        "it" | "ita" => tr!("Italiano"),
        "ja" | "jpn" => tr!("Japonês"),
        "" | "und" => "",
        _ => return code.to_string(),
    };
    n.to_string()
}

fn parse_tracks(v: &Value) -> Vec<Track> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|t| Track {
                    id: t.get("id").and_then(Value::as_i64).unwrap_or(0),
                    kind: t.get("type").and_then(Value::as_str).unwrap_or_default().to_string(),
                    title: t.get("title").and_then(Value::as_str).unwrap_or_default().to_string(),
                    lang: t.get("lang").and_then(Value::as_str).unwrap_or_default().to_string(),
                    codec: t.get("codec").and_then(Value::as_str).unwrap_or_default().to_string(),
                    selected: t.get("selected").and_then(Value::as_bool).unwrap_or(false),
                    external: t.get("external").and_then(Value::as_bool).unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Default)]
struct State {
    pos: f64,
    dur: f64,
    paused: bool,
    title: String,
    ended: bool,
    tracks: Vec<Track>,
    speed: f64,
    looping: bool,
    sub_visible: bool,
    sub_delay: f64,
    audio_delay: f64,
    mute: bool,
    /// Volume do mpv (0 a 1), quando muda por ele (teclas na janela da imagem).
    volume: Option<f32>,
    /// Em tela cheia.
    fullscreen: bool,
    /// O arquivo ou endereço aberto no mpv (vazio: nenhum); muda também quando um vídeo
    /// é arrastado para a janela.
    path: String,
    /// O último vídeo pedido não abriu.
    failed: bool,
}

/// Aplica um evento do mpv ("property-change") ao estado.
fn apply_event(s: &mut State, line: &str) {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return };
    // O arquivo não abriu (o mpv continua, vazio).
    if v.get("event").and_then(Value::as_str) == Some("end-file") && v.get("reason").and_then(Value::as_str) == Some("error") {
        s.failed = true;
        return;
    }
    if v.get("event").and_then(Value::as_str) != Some("property-change") {
        return;
    }
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let num = data.as_f64();
    match v.get("name").and_then(Value::as_str) {
        Some("time-pos") => s.pos = num.unwrap_or(s.pos),
        Some("duration") => s.dur = num.unwrap_or(0.0),
        Some("pause") => s.paused = data.as_bool().unwrap_or(false),
        Some("media-title") => s.title = data.as_str().unwrap_or_default().to_string(),
        Some("eof-reached") => s.ended = data.as_bool().unwrap_or(false),
        Some("track-list") => s.tracks = parse_tracks(&data),
        Some("speed") => s.speed = num.unwrap_or(1.0),
        Some("loop-file") => s.looping = !matches!(&data, Value::Bool(false) | Value::Null) && data.as_str() != Some("no"),
        Some("sub-visibility") => s.sub_visible = data.as_bool().unwrap_or(false),
        Some("sub-delay") => s.sub_delay = num.unwrap_or(0.0),
        Some("audio-delay") => s.audio_delay = num.unwrap_or(0.0),
        Some("mute") => s.mute = data.as_bool().unwrap_or(false),
        Some("volume") => s.volume = num.map(|v| (v / 100.0).clamp(0.0, 1.0) as f32),
        Some("fullscreen") => s.fullscreen = data.as_bool().unwrap_or(false),
        Some("path") => {
            s.path = data.as_str().unwrap_or_default().to_string();
            if !s.path.is_empty() {
                s.failed = false;
            }
        }
        _ => {}
    }
}

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// "0,1" ou "0.1", conforme o idioma.
fn decimal(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', glove_config::virgula())
}

fn has_mpv() -> bool {
    Command::new("mpv").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Pasta de uma "user dir" do XDG (PICTURES, VIDEOS), ou um dos nomes dados.
fn user_dir(key: &str, names: &[&str]) -> PathBuf {
    let home = home();
    let xdg = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).ok().and_then(|t| {
        t.lines().find_map(|l| l.strip_prefix(&format!("XDG_{key}_DIR="))).map(|v| PathBuf::from(v.trim_matches('"').replace("$HOME", &home.to_string_lossy())))
    });
    xdg.filter(|p| p.is_dir()).or_else(|| names.iter().map(|d| home.join(d)).find(|p| p.is_dir())).unwrap_or(home)
}

// ---------------------------------------------------------------------------
// Preferências e recentes
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct Settings {
    volume: f32,
    /// Continuar de onde parou (o mpv guarda a posição de cada arquivo).
    resume: bool,
    /// Decodificar pela placa de vídeo (mais leve; desligar se der imagem estranha).
    hwdec: bool,
    /// Legendas da mesma pasta com nome parecido (não só o nome igual).
    auto_subs: bool,
    /// Ao terminar, o próximo vídeo da pasta.
    auto_next: bool,
    sub_lang: String,
    audio_lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { volume: 0.8, resume: true, hwdec: true, auto_subs: true, auto_next: false, sub_lang: "pt,por,pob,en,eng".into(), audio_lang: String::new() }
    }
}

impl Settings {
    fn path() -> PathBuf {
        glove_config::dir().join("video.conf")
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for l in text.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let on = v == "yes" || v == "true";
            match k {
                "volume" => s.volume = v.parse::<f32>().unwrap_or(s.volume).clamp(0.0, 1.0),
                "resume" => s.resume = on,
                "hardware_decoding" => s.hwdec = on,
                "folder_subtitles" => s.auto_subs = on,
                "play_next" => s.auto_next = on,
                "subtitle_languages" => s.sub_lang = v.to_string(),
                "audio_languages" => s.audio_lang = v.to_string(),
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let b = |v: bool| if v { "yes" } else { "no" };
        format!(
            "{CONF_HEADER}\nvolume = {:.2}\nresume = {}\nhardware_decoding = {}\nfolder_subtitles = {}\nplay_next = {}\nsubtitle_languages = {}\naudio_languages = {}\n",
            self.volume,
            b(self.resume),
            b(self.hwdec),
            b(self.auto_subs),
            b(self.auto_next),
            self.sub_lang,
            self.audio_lang
        )
    }

    fn load() -> Self {
        std::fs::read_to_string(Self::path()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(glove_config::dir());
        let _ = std::fs::write(Self::path(), self.text());
    }

    /// Argumentos do mpv que vêm das preferências.
    fn mpv_args(&self) -> Vec<String> {
        let mut a = vec![format!("--volume={}", (self.volume * 100.0).round() as i32)];
        if self.resume {
            a.push("--save-position-on-quit".into());
            a.push(format!("--watch-later-dir={}", state_dir().join("video-positions").display()));
        }
        a.push(format!("--hwdec={}", if self.hwdec { "auto-safe" } else { "no" }));
        a.push(format!("--sub-auto={}", if self.auto_subs { "fuzzy" } else { "exact" }));
        if !self.sub_lang.trim().is_empty() {
            a.push(format!("--slang={}", self.sub_lang.trim()));
        }
        if !self.audio_lang.trim().is_empty() {
            a.push(format!("--alang={}", self.audio_lang.trim()));
        }
        a
    }
}

fn recents_path() -> PathBuf {
    glove_config::dir().join("video-recent")
}

/// The Glove folder of what the apps remember (`~/.local/state/glove`).
fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state")).join("glove")
}

fn load_recents() -> Vec<String> {
    std::fs::read_to_string(recents_path()).map(|t| t.lines().filter(|l| !l.trim().is_empty()).take(MAX_RECENTS).map(String::from).collect()).unwrap_or_default()
}

fn save_recents(r: &[String]) {
    let _ = std::fs::create_dir_all(glove_config::dir());
    let _ = std::fs::write(recents_path(), r.join("\n") + "\n");
}

// ---------------------------------------------------------------------------
// What an older version stored under Portuguese names
// ---------------------------------------------------------------------------

/// First line of `video.conf`, and the one an older version wrote.
const CONF_HEADER: &str = "# Video preferences (Glove rewrites this file)";
const OLD_CONF_HEADER: &str = "# Preferências do Vídeo (o Glove reescreve este arquivo)";

/// The keys of the preferences an older version wrote, the ones of today, and whether the
/// value is a yes or no.
const OLD_CONF_KEYS: [(&str, &str, bool); 6] = [
    ("continuar", "resume", true),
    ("placa_de_video", "hardware_decoding", true),
    ("legendas_da_pasta", "folder_subtitles", true),
    ("proximo_ao_terminar", "play_next", true),
    ("idiomas_legenda", "subtitle_languages", false),
    ("idiomas_audio", "audio_languages", false),
];

/// One line of the old preferences in today's words; None when it already is.
fn convert_old_conf_line(line: &str) -> Option<String> {
    if line.trim() == OLD_CONF_HEADER {
        return Some(CONF_HEADER.to_string());
    }
    let (k, v) = line.split_once('=')?;
    let (k, v) = (k.trim(), v.trim());
    let &(_, new, yes_no) = OLD_CONF_KEYS.iter().find(|(old, ..)| *old == k)?;
    let v = match (yes_no, v) {
        (true, "sim") => "yes",
        (true, "nao") => "no",
        _ => v,
    };
    Some(format!("{new} = {v}"))
}

/// The preferences an older version wrote, with the keys and values of today.
/// None when there is nothing to convert.
fn convert_old_conf(text: &str) -> Option<String> {
    let mut changed = false;
    let mut out = String::new();
    for l in text.lines() {
        let new = convert_old_conf_line(l);
        changed |= new.is_some();
        out.push_str(new.as_deref().unwrap_or(l));
        out.push('\n');
    }
    changed.then_some(out)
}

/// Gives today's names to what an older version stored: in `config` (the Glove
/// configuration folder) the keys and values of the preferences and the list of recent
/// videos; in `state` (the Glove state folder) the positions mpv keeps to resume each
/// video. With nothing old there, nothing is touched.
fn migrate_old_names_in(config: &Path, state: &Path) {
    let conf = config.join("video.conf");
    if let Some(new) = std::fs::read_to_string(&conf).ok().and_then(|t| convert_old_conf(&t)) {
        let _ = std::fs::write(&conf, new);
    }
    glove_config::move_stored(&config.join("video-recentes"), &config.join("video-recent"));
    glove_config::move_stored(&state.join("video-posicoes"), &state.join("video-positions"));
}

fn migrate_old_names() {
    migrate_old_names_in(&glove_config::dir(), &state_dir());
}

/// Nome curto para mostrar (o arquivo, ou o endereço).
fn short_name(target: &str) -> String {
    if target.contains("://") {
        return target.to_string();
    }
    Path::new(target).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| target.to_string())
}

/// Os vídeos da mesma pasta, em ordem.
fn siblings(file: &Path) -> Vec<PathBuf> {
    let Some(dir) = file.parent() else { return Vec::new() };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| EXTS.contains(&x.to_ascii_lowercase().as_str())))
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v
}

// ---------------------------------------------------------------------------
// O mpv
// ---------------------------------------------------------------------------

struct Player {
    child: Child,
    sock: UnixStream,
}

const OBSERVED: [&str; 15] = ["time-pos", "duration", "pause", "media-title", "eof-reached", "track-list", "speed", "loop-file", "sub-visibility", "sub-delay", "audio-delay", "mute", "volume", "fullscreen", "path"];

impl Player {
    /// O mpv com a janela dele já aberta; sem `target`, vazio (espera um `loadfile`).
    fn start(target: Option<&str>, state: Arc<Mutex<State>>, settings: &Settings) -> Option<Self> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let path = dir.join(format!("glove-video-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let shots = user_dir("PICTURES", &["Imagens", "Pictures"]);
        let child = Command::new("mpv")
            .arg(format!("--input-ipc-server={}", path.display()))
            .args(["--osc=no", "--keep-open=yes", "--force-window=yes", "--idle=yes", "--wayland-app-id=glove.VideoScreen", "--x11-name=glove.VideoScreen", "--autofit-larger=80%x80%", "--autofit-smaller=480x270"])
            // Vazio, a janela se chama Vídeo; com um vídeo, o nome dele.
            .arg(format!("--title=${{?media-title:${{media-title}}}}${{!media-title:{}}}", tr!("Vídeo")))
            .arg(format!("--screenshot-directory={}", shots.display()))
            .arg(format!("--screenshot-template={} %F %wH.%wM.%wS", tr!("Vídeo")))
            .args(settings.mpv_args())
            .arg("--")
            .args(target)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // O soquete aparece logo depois que o mpv sobe.
        let mut sock = None;
        for _ in 0..50 {
            if let Ok(s) = UnixStream::connect(&path) {
                sock = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        let mut sock = sock?;
        for (i, p) in OBSERVED.iter().enumerate() {
            let _ = writeln!(sock, "{}", json!({ "command": ["observe_property", i + 1, p] }));
        }
        let reader = sock.try_clone().ok()?;
        std::thread::spawn(move || {
            for line in BufReader::new(reader).lines().map_while(Result::ok) {
                apply_event(&mut state.lock().unwrap(), &line);
            }
        });
        Some(Self { child, sock })
    }

    fn cmd(&mut self, args: Value) {
        let _ = writeln!(self.sock, "{}", json!({ "command": args }));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // "quit" deixa o mpv guardar a posição (continuar de onde parou).
        self.cmd(json!(["quit"]));
        for _ in 0..20 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------------------
// O app
// ---------------------------------------------------------------------------

struct Video {
    mpv: bool,
    player: Option<Player>,
    state: Arc<Mutex<State>>,
    /// O que está aberto: caminho de arquivo ou endereço.
    target: Option<String>,
    settings: Settings,
    recents: Vec<String>,
    open_fb: Option<FileBrowser>,
    sub_fb: Option<FileBrowser>,
    /// Abrir Endereço: o texto digitado.
    url: Option<String>,
    aspect: usize,
    /// Aviso no rodapé: (texto, é erro).
    note: Option<(String, bool)>,
    /// O título dos controles já pedido (com o sinal de que podem sumir, tocando).
    hud_title: String,
    /// O painel do vídeo vazio está no tamanho dele (`Some(true)`) ou no da barra.
    empty_shown: Option<bool>,
    /// A janela do Abrir Endereço já foi pedida.
    url_open: bool,
}

impl Video {
    fn local_file(&self) -> Option<PathBuf> {
        self.target.as_ref().filter(|t| !t.contains("://")).map(PathBuf::from)
    }

    fn load(&mut self, target: String) {
        self.note = None;
        self.aspect = 0;
        if !self.mpv {
            return;
        }
        self.recents.retain(|r| *r != target);
        self.recents.insert(0, target.clone());
        self.recents.truncate(MAX_RECENTS);
        save_recents(&self.recents);
        self.clear_state();
        match &mut self.player {
            // Na mesma janela: o vídeo de antes guarda onde parou (continuar de onde parou).
            Some(p) => {
                if self.settings.resume && !self.state.lock().unwrap().path.is_empty() {
                    p.cmd(json!(["write-watch-later-config"]));
                }
                p.cmd(json!(["loadfile", target, "replace"]));
            }
            None => {
                self.player = Player::start(Some(&target), self.state.clone(), &self.settings);
                if self.player.is_none() {
                    self.note = Some((tr!("O mpv não abriu esse vídeo.").into(), true));
                }
            }
        }
        self.target = Some(target);
    }

    /// O estado do vídeo de antes some (a tela cheia, o volume e o som ficam).
    fn clear_state(&mut self) {
        let mut s = self.state.lock().unwrap();
        let keep = (s.fullscreen, s.mute, s.speed, s.looping);
        *s = State::default();
        (s.fullscreen, s.mute, s.speed, s.looping) = keep;
    }

    /// Parado no fim do vídeo (o mpv deixa o último quadro).
    fn at_end(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.paused && s.dur > 0.0 && s.pos >= s.dur - 0.5
    }

    /// Há um vídeo aberto no mpv.
    fn has_video(&self) -> bool {
        self.player.is_some() && !self.state.lock().unwrap().path.is_empty()
    }

    fn cmd(&mut self, args: Value) {
        if let Some(p) = &mut self.player {
            p.cmd(args);
        }
    }

    fn step_file(&mut self, delta: isize) {
        let Some(cur) = self.local_file() else { return };
        let list = siblings(&cur);
        let Some(i) = list.iter().position(|p| *p == cur) else { return };
        let j = i as isize + delta;
        if j >= 0 && (j as usize) < list.len() {
            self.load(list[j as usize].to_string_lossy().into_owned());
        } else {
            self.note = Some((if delta > 0 { tr!("Este é o último vídeo da pasta.") } else { tr!("Este é o primeiro vídeo da pasta.") }.into(), false));
        }
    }

    fn start_dir(&self) -> PathBuf {
        self.local_file().and_then(|f| f.parent().map(Path::to_path_buf)).unwrap_or_else(|| user_dir("VIDEOS", &["Vídeos", "Videos"]))
    }

    fn act(&mut self, a: &str, ui: &mut Ui) {
        let (speed, looping) = {
            let s = self.state.lock().unwrap();
            (if s.speed > 0.0 { s.speed } else { 1.0 }, s.looping)
        };
        match a {
            "open" => self.open_fb = Some(FileBrowser::open(Some(self.start_dir()), &EXTS)),
            "url" => self.url = Some(String::new()),
            "recent-clear" => {
                self.recents.clear();
                save_recents(&self.recents);
            }
            a if a.starts_with("recent:") => {
                if let Some(t) = a[7..].parse::<usize>().ok().and_then(|i| self.recents.get(i).cloned()) {
                    self.load(t);
                }
            }
            "reveal" => {
                if let Some(dir) = self.local_file().and_then(|f| f.parent().map(Path::to_path_buf)) {
                    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-files"))).filter(|p| p.exists()).unwrap_or_else(|| "glove-files".into());
                    spawn_reaped(Command::new(exe).arg(dir));
                }
            }
            "close" => ui.close = true,
            "prefs" => ui.open_window(PREFS_WIN, WindowOptions { title: tr!("Preferências do Vídeo").into(), app_id: "glove.Video".into(), size: (460, 380), fixed: false, min_size: Some((420, 370)) }),
            "toggle" => match self.has_video() {
                // No fim do vídeo, Tocar começa de novo (como no QuickTime).
                true if self.at_end() => {
                    self.cmd(json!(["seek", 0, "absolute"]));
                    self.cmd(json!(["set_property", "pause", false]));
                }
                true => self.cmd(json!(["cycle", "pause"])),
                false => match self.target.clone() {
                    Some(t) => self.load(t),
                    None => self.act("open", ui),
                },
            },
            // Parar: a janela fica, vazia.
            "stop" => {
                self.cmd(json!(["stop"]));
                self.clear_state();
                self.target = None;
            }
            "fwd" => self.cmd(json!(["seek", 10, "relative"])),
            "back" => self.cmd(json!(["seek", -10, "relative"])),
            "fwd60" => self.cmd(json!(["seek", 60, "relative"])),
            "back60" => self.cmd(json!(["seek", -60, "relative"])),
            "start" => self.cmd(json!(["seek", 0, "absolute"])),
            "next-file" => self.step_file(1),
            "prev-file" => self.step_file(-1),
            a if a.starts_with("speed:") => {
                if let Some(v) = a[6..].parse::<usize>().ok().and_then(|i| SPEEDS.get(i)) {
                    self.cmd(json!(["set_property", "speed", v]));
                }
            }
            "slower" | "faster" => {
                let i = SPEEDS.iter().position(|v| (*v - speed).abs() < 0.01).unwrap_or(2);
                let j = if a == "faster" { (i + 1).min(SPEEDS.len() - 1) } else { i.saturating_sub(1) };
                self.cmd(json!(["set_property", "speed", SPEEDS[j]]));
            }
            "loop" => self.cmd(json!(["set_property", "loop-file", if looping { "no" } else { "inf" }])),
            "vol-up" | "vol-down" => {
                let v = (self.settings.volume + if a == "vol-up" { 0.05 } else { -0.05 }).clamp(0.0, 1.0);
                self.settings.volume = v;
                self.cmd(json!(["set_property", "volume", (v * 100.0).round()]));
            }
            "mute" => self.cmd(json!(["cycle", "mute"])),
            "full" => self.cmd(json!(["cycle", "fullscreen"])),
            a if a.starts_with("size:") => {
                if let Ok(k) = a[5..].parse::<f64>() {
                    self.cmd(json!(["set_property", "window-scale", k]));
                }
            }
            a if a.starts_with("aspect:") => {
                if let Some((i, (v, _))) = a[7..].parse::<usize>().ok().and_then(|i| ASPECTS.get(i).map(|x| (i, x))) {
                    self.aspect = i;
                    self.cmd(json!(["set_property", "video-aspect-override", v]));
                }
            }
            "shot" => {
                self.cmd(json!(["screenshot"]));
                self.note = Some((tr!("Quadro salvo na pasta Imagens.").into(), false));
            }
            a if a.starts_with("atrack:") => {
                if let Ok(id) = a[7..].parse::<i64>() {
                    self.cmd(json!(["set_property", "aid", id]));
                }
            }
            "adelay+" => self.cmd(json!(["add", "audio-delay", 0.1])),
            "adelay-" => self.cmd(json!(["add", "audio-delay", -0.1])),
            "adelay0" => self.cmd(json!(["set_property", "audio-delay", 0])),
            "subs" => self.cmd(json!(["cycle", "sub-visibility"])),
            "strack:no" => self.cmd(json!(["set_property", "sid", "no"])),
            a if a.starts_with("strack:") => {
                if let Ok(id) = a[7..].parse::<i64>() {
                    self.cmd(json!(["set_property", "sid", id]));
                    self.cmd(json!(["set_property", "sub-visibility", true]));
                }
            }
            "sub-load" => self.sub_fb = Some(FileBrowser::open(Some(self.start_dir()), &SUB_EXTS)),
            "sdelay+" => self.cmd(json!(["add", "sub-delay", 0.1])),
            "sdelay-" => self.cmd(json!(["add", "sub-delay", -0.1])),
            "sdelay0" => self.cmd(json!(["set_property", "sub-delay", 0])),
            "sub-bigger" => self.cmd(json!(["add", "sub-scale", 0.1])),
            "sub-smaller" => self.cmd(json!(["add", "sub-scale", -0.1])),
            _ => {}
        }
    }

    /// A barra dos controles, com um vídeo aberto.
    fn bar_ui(&mut self, ui: &mut Ui, acts: &mut Vec<String>) {
        let (w, _) = (ui.c.w, ui.c.h);
        let (pos, dur, paused, speed, looping, mute, full) = {
            let s = self.state.lock().unwrap();
            (s.pos, s.dur, s.paused, s.speed, s.looping, s.mute, s.fullscreen)
        };
        let light = rgba(232, 232, 236, 255);
        let dim = rgba(170, 170, 178, 255);
        close_button(ui, acts);
        // Fileira de cima: o volume, os três botões no meio e a tela cheia.
        let cy = 30.0;
        let mid = w / 2.0;
        if Self::glyph(ui, mid - 46.0, cy, 14.0, true, |c, x, y, col| {
            tri(c, x - 4.0, y, 9.0, -1.0, col);
            tri(c, x + 4.0, y, 9.0, -1.0, col);
        }) {
            acts.push("back".into());
        }
        if Self::glyph(ui, mid, cy, 17.0, true, |c, x, y, col| {
            if !paused {
                c.fill_rect(x - 6.0, y - 8.0, 4.5, 16.0, &solid(col));
                c.fill_rect(x + 1.5, y - 8.0, 4.5, 16.0, &solid(col));
            } else {
                tri(c, x + 2.0, y, 15.0, 1.0, col);
            }
        }) {
            acts.push("toggle".into());
        }
        if Self::glyph(ui, mid + 46.0, cy, 14.0, true, |c, x, y, col| {
            tri(c, x - 4.0, y, 9.0, 1.0, col);
            tri(c, x + 4.0, y, 9.0, 1.0, col);
        }) {
            acts.push("fwd".into());
        }
        // Volume: o alto-falante (sem som com um clique) e a régua.
        if Self::glyph(ui, 38.0, cy, 9.0, true, |c, x, y, col| speaker(c, x, y, col, mute)) {
            acts.push("mute".into());
        }
        let mut vol = self.settings.volume;
        let vw = ((mid - 70.0) - 54.0).clamp(50.0, 110.0);
        ui.area(Rect::new(52.0, cy - 11.0, vw, 22.0), |ui| {
            if ui.slider_ticks(&mut vol, 0.0, 1.0, vw - 8.0, &Ticks { count: 0, labels: &[], snap: false }, true) {
                self.settings.volume = vol;
                if let Some(p) = &mut self.player {
                    p.cmd(json!(["set_property", "volume", (vol * 100.0).round()]));
                }
            }
        });
        // Tela cheia: as setas para fora; em tela cheia, uma para a outra (voltar).
        if Self::glyph(ui, w - 24.0, cy, 10.0, true, |c, x, y, col| full_icon(c, x, y, col, full)) {
            acts.push("full".into());
        }
        // Estado em letras miúdas, à esquerda da tela cheia: velocidade, repetir, sem som.
        let mut tags = Vec::new();
        if speed > 0.0 && (speed - 1.0).abs() > 0.01 {
            tags.push(format!("{}×", decimal(speed, 2).trim_end_matches('0').trim_end_matches([',', '.'])));
        }
        if looping {
            tags.push(tr!("Repetindo").to_string());
        }
        if mute {
            tags.push(tr!("Sem som").to_string());
        }
        if !tags.is_empty() {
            let t = ui.fonts.ellipsize(&tags.join(" · "), 10.0, false, (w / 2.0 - 110.0).max(0.0));
            let tw = ui.text_width(&t, 10.0, false);
            ui.fonts.draw(ui.c, &t, w - 44.0 - tw, cy + 4.0, 10.0, false, dim);
        }
        // Fileira de baixo: o tempo e a barra (clique ou arraste pula).
        let by = 60.0;
        let (bx, bw) = (58.0, w - 116.0);
        ui.fonts.draw(ui.c, &mmss(pos), 14.0, by + 4.0, 10.0, false, light);
        let rest = format!("-{}", mmss(dur - pos));
        let rw = ui.text_width(&rest, 10.0, false);
        ui.fonts.draw(ui.c, &rest, w - 14.0 - rw, by + 4.0, 10.0, false, light);
        ui.c.fill(rrect(bx, by - 3.0, bw, 6.0, 3.0), &solid(rgba(0, 0, 0, 120)));
        ui.c.stroke(rrect(bx + 0.5, by - 2.5, bw - 1.0, 5.0, 2.5), &solid(rgba(255, 255, 255, 50)), 1.0);
        if dur > 0.0 {
            let f = (pos / dur).clamp(0.0, 1.0) as f32;
            ui.c.fill(rrect(bx, by - 3.0, (bw * f).max(6.0), 6.0, 3.0), &solid(rgba(225, 225, 230, 255)));
            ui.c.fill(circle(bx + bw * f, by, 5.5), &solid(rgba(250, 250, 252, 255)));
            let hit = ui.hit(Rect::new(bx - 6.0, by - 9.0, bw + 12.0, 18.0));
            if hit.pressed || hit.down {
                let t = ((ui.pointer().0 - bx) / bw).clamp(0.0, 1.0) as f64 * dur;
                self.cmd(json!(["seek", (t * 100.0).round() / 100.0, "absolute"]));
            }
        }
    }

    /// O painel do vídeo vazio, no meio da janela: o ícone, o convite e o Abrir.
    fn empty_ui(&mut self, ui: &mut Ui, acts: &mut Vec<String>) {
        let w = ui.c.w;
        close_button(ui, acts);
        glove_ui::paint::icons::draw(ui.c, ui.fonts, glove_ui::app_icon("glove.Video"), (w - 48.0) / 2.0, 14.0, 48.0, None);
        let title = tr!("Abra um vídeo");
        let tw = ui.text_width(title, 15.0, true);
        ui.fonts.draw(ui.c, title, (w - tw) / 2.0, 84.0, 15.0, true, rgba(240, 240, 244, 255));
        let (text, col) = match &self.note {
            Some((t, true)) => (t.clone(), rgba(255, 140, 128, 255)),
            _ => (tr!("Arraste um vídeo para esta janela ou escolha abaixo.").to_string(), rgba(176, 176, 184, 255)),
        };
        let text = ui.fonts.ellipsize(&text, 11.0, false, w - 32.0);
        let tw = ui.text_width(&text, 11.0, false);
        ui.fonts.draw(ui.c, &text, (w - tw) / 2.0, 104.0, 11.0, false, col);
        let (bw1, bw2) = (130.0, 140.0);
        let x0 = (w - bw1 - bw2 - 12.0) / 2.0;
        ui.area(Rect::new(x0, 126.0, bw1, 26.0), |ui| {
            if ui.default_button(tr!("Abrir Vídeo…")) {
                acts.push("open".into());
            }
        });
        ui.area(Rect::new(x0 + bw1 + 12.0, 126.0, bw2, 26.0), |ui| {
            if ui.button(tr!("Abrir Endereço…")) {
                acts.push("url".into());
            }
        });
    }

    /// Um botão do painel: só o desenho, branco (mais claro com o mouse, escuro ao apertar).
    fn glyph(ui: &mut Ui, cx: f32, cy: f32, r: f32, active: bool, draw: impl Fn(&mut Canvas, f32, f32, Color)) -> bool {
        let hit = ui.hit(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r));
        let col = if !active {
            rgba(255, 255, 255, 80)
        } else if hit.down {
            rgba(170, 170, 176, 255)
        } else if hit.hover {
            rgba(255, 255, 255, 255)
        } else {
            rgba(228, 228, 232, 255)
        };
        draw(ui.c, cx, cy, col);
        active && hit.clicked
    }

    /// Abrir Endereço: a janela própria dele.
    fn url_sheet(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(ui.theme.body_b));
        ui.c.pinstripes(0.0, 0.0, w, h, ui.theme.body_a, ui.theme.body_b);
        ui.fonts.draw(ui.c, tr!("Endereço do vídeo (link ou caminho do arquivo):"), 16.0, 24.0, 12.0, true, rgba(20, 20, 24, 255));
        let mut text = self.url.take().unwrap_or_default();
        let (_, enter) = ui.text_field_in(Rect::new(16.0, 34.0, w - 32.0, 22.0), &mut text, true);
        let mut open = enter;
        let mut cancel = false;
        ui.area(Rect::new(w - 220.0, h - 36.0, 96.0, 24.0), |ui| cancel = ui.button(tr!("Cancelar")));
        ui.area(Rect::new(w - 116.0, h - 36.0, 100.0, 24.0), |ui| open |= ui.button(tr!("Abrir")));
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            cancel = true;
        }
        if cancel {
            ui.close = true;
        } else if open && !text.trim().is_empty() {
            let t = text.trim().to_string();
            let t = t.strip_prefix("file://").map(String::from).unwrap_or(t);
            self.load(t);
            ui.close = true;
        } else {
            self.url = Some(text);
        }
        if ui.close {
            self.url_open = false;
            ui.redraw_all_windows();
        }
    }

    /// A janela de Preferências.
    fn prefs_ui(&mut self, ui: &mut Ui) {
        let before = self.settings.clone();
        let w = ui.c.w;
        ui.c.fill_rect(0.0, 0.0, w, ui.c.h, &solid(ui.theme.body_b));
        ui.c.pinstripes(0.0, 0.0, w, ui.c.h, ui.theme.body_a, ui.theme.body_b);
        ui.area(Rect::new(20.0, 16.0, w - 40.0, ui.c.h - 32.0), |ui| {
            let s = &mut self.settings;
            ui.label_ex(tr!("Reprodução"), 13.0, true, rgba(20, 20, 24, 255));
            ui.space(6.0);
            ui.checkbox(&mut s.resume, tr!("Continuar de onde parou"));
            ui.checkbox(&mut s.auto_next, tr!("Ao terminar, tocar o próximo vídeo da pasta"));
            ui.checkbox(&mut s.hwdec, tr!("Usar a placa de vídeo para decodificar (mais leve)"));
            ui.space(12.0);
            ui.label_ex(tr!("Legendas e áudio"), 13.0, true, rgba(20, 20, 24, 255));
            ui.space(6.0);
            ui.checkbox(&mut s.auto_subs, tr!("Carregar legendas da pasta com nome parecido"));
            ui.space(6.0);
            ui.label(tr!("Idiomas preferidos das legendas (códigos, na ordem):"));
            ui.text_field(&mut s.sub_lang, w - 40.0);
            ui.space(4.0);
            ui.label(tr!("Idiomas preferidos do áudio (vazio = o padrão do vídeo):"));
            ui.text_field(&mut s.audio_lang, w - 40.0);
            ui.space(8.0);
            ui.small(tr!("Exemplos: pt, en, es. As mudanças valem a partir do próximo vídeo."));
        });
        if self.settings != before {
            self.settings.save();
        }
    }
}

/// Um traço reto (os do X de fechar).
fn line_path(x0: f32, y0: f32, x1: f32, y1: f32) -> Option<glove_ui::paint::tiny_skia::Path> {
    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    pb.finish()
}

/// O alto-falante do volume (cortado, sem som).
fn speaker(c: &mut Canvas, x: f32, y: f32, col: Color, mute: bool) {
    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
    pb.move_to(x - 7.0, y - 3.0);
    pb.line_to(x - 4.0, y - 3.0);
    pb.line_to(x + 1.0, y - 7.0);
    pb.line_to(x + 1.0, y + 7.0);
    pb.line_to(x - 4.0, y + 3.0);
    pb.line_to(x - 7.0, y + 3.0);
    pb.close();
    c.fill(pb.finish(), &solid(col));
    if mute {
        c.stroke(line_path(x + 3.5, y - 3.0, x + 8.5, y + 3.0), &solid(col), 1.5);
        c.stroke(line_path(x + 8.5, y - 3.0, x + 3.5, y + 3.0), &solid(col), 1.5);
    } else {
        c.stroke(line_path(x + 4.0, y - 2.5, x + 4.0, y + 2.5), &solid(col), 1.5);
        c.stroke(line_path(x + 7.0, y - 5.0, x + 7.0, y + 5.0), &solid(col), 1.5);
    }
}

/// Tela cheia: duas setas na diagonal, para os cantos (entrar) ou uma para a outra, para
/// o meio (`inward`: sair da tela cheia).
fn full_icon(c: &mut Canvas, x: f32, y: f32, col: Color, inward: bool) {
    for (sx, sy) in [(1.0f32, -1.0f32), (-1.0, 1.0)] {
        // A ponta da seta: no canto (para fora) ou perto do meio (para dentro).
        let (tip, tail) = if inward { (1.5, 8.0) } else { (8.0, 1.5) };
        let back = if inward { 1.0 } else { -1.0 };
        c.stroke(line_path(x + sx * tail, y + sy * tail, x + sx * (tip - back * 1.0), y + sy * (tip - back * 1.0)), &solid(col), 1.6);
        let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
        pb.move_to(x + sx * tip, y + sy * tip);
        pb.line_to(x + sx * (tip + back * 5.5), y + sy * tip);
        pb.line_to(x + sx * tip, y + sy * (tip + back * 5.5));
        pb.close();
        c.fill(pb.finish(), &solid(col));
    }
}

/// O X de fechar do painel (como nos painéis da era): fecha o Vídeo.
fn close_button(ui: &mut Ui, acts: &mut Vec<String>) {
    if Video::glyph(ui, 14.0, 14.0, 7.0, true, |c, x, y, col| {
        c.fill(circle(x, y, 6.0), &solid(rgba(255, 255, 255, 40)));
        c.stroke(line_path(x - 2.5, y - 2.5, x + 2.5, y + 2.5), &solid(col), 1.4);
        c.stroke(line_path(x + 2.5, y - 2.5, x - 2.5, y + 2.5), &solid(col), 1.4);
    }) {
        acts.push("close".into());
    }
}

fn tri(c: &mut Canvas, x: f32, y: f32, s: f32, dir: f32, col: Color) {
    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
    pb.move_to(x - s * 0.5 * dir, y - s * 0.6);
    pb.line_to(x + s * 0.6 * dir, y);
    pb.line_to(x - s * 0.5 * dir, y + s * 0.6);
    pb.close();
    c.fill(pb.finish(), &solid(col));
}

/// Tecla (no formato dos atalhos) → ação.
fn key_action(combo: &str) -> Option<&'static str> {
    Some(match combo {
        "Ctrl+O" => "open",
        "Ctrl+L" => "url",
        "Ctrl+W" => "close",
        "Ctrl+comma" => "prefs",
        "Ctrl+F" => "full",
        "space" | "Space" => "toggle",
        "Ctrl+period" => "stop",
        "Right" => "fwd",
        "Left" => "back",
        "Shift+Right" => "fwd60",
        "Shift+Left" => "back60",
        "Home" => "start",
        "Ctrl+Right" => "next-file",
        "Ctrl+Left" => "prev-file",
        "Up" => "vol-up",
        "Down" => "vol-down",
        "M" => "mute",
        "bracketleft" => "slower",
        "bracketright" => "faster",
        "Ctrl+0" => "size:0.5",
        "Ctrl+1" => "size:1",
        "Ctrl+2" => "size:2",
        "Ctrl+Shift+S" => "shot",
        "V" => "subs",
        _ => return None,
    })
}

impl App for Video {
    fn ui(&mut self, ui: &mut Ui) {
        if ui.window_id() == PREFS_WIN {
            self.prefs_ui(ui);
            return;
        }
        if ui.window_id() == URL_WIN {
            if self.url.is_none() {
                ui.close = true;
                return;
            }
            self.url_sheet(ui);
            return;
        }
        if self.url.is_some() && !self.url_open {
            self.url_open = true;
            ui.open_dialog_window(URL_WIN, WindowOptions { title: tr!("Abrir Endereço").into(), app_id: "glove.Video".into(), size: (460, 110), fixed: true, min_size: None });
        }
        let (w, h) = (ui.c.w, ui.c.h);
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        if self.open_fb.is_none() && self.sub_fb.is_none() {
            acts.extend(ui.keys().iter().filter_map(|k| key_action(&k.combo)).map(String::from));
        }
        // O volume mudou pelo mpv (teclas na janela da imagem): o controle acompanha.
        if let Some(v) = self.state.lock().unwrap().volume.take() {
            self.settings.volume = v;
        }
        // Um vídeo arrastado para a janela: o mpv o abriu, e ele vira o aberto.
        let path = self.state.lock().unwrap().path.clone();
        if !path.is_empty() && self.target.as_deref() != Some(path.as_str()) {
            self.target = Some(path.clone());
            self.recents.retain(|r| *r != path);
            self.recents.insert(0, path.clone());
            self.recents.truncate(MAX_RECENTS);
            save_recents(&self.recents);
        }
        if std::mem::take(&mut self.state.lock().unwrap().failed) {
            self.note = Some((tr!("O mpv não abriu esse vídeo.").into(), true));
            // O que não abre sai dos recentes.
            if let Some(t) = self.target.take() {
                self.recents.retain(|r| *r != t);
                save_recents(&self.recents);
            }
        }
        let video = self.has_video();
        // O tamanho do painel: a barra com um vídeo, o painel do meio sem.
        if self.empty_shown != Some(!video) {
            self.empty_shown = Some(!video);
            if video {
                ui.set_window_size(w.max(340.0), HUD_H as f32, false);
            } else {
                ui.set_window_size(EMPTY_SIZE.0, EMPTY_SIZE.1, false);
            }
        }
        // O painel não muda de tamanho pela mão (quem dá a largura é o Glove, pela imagem).
        ui.hide_resize_grip();
        // O painel: escuro e um pouco transparente, com o brilho em cima (o Glove arredonda
        // os cantos).
        ui.c.fill_rect(0.0, 0.0, w, h, &vgrad(0.0, h, &[(0.0, rgba(58, 58, 64, 230)), (1.0, rgba(20, 20, 24, 230))]));
        ui.c.fill_rect(0.0, 0.0, w, 1.0, &solid(rgba(255, 255, 255, 60)));
        if video && h <= 100.0 {
            self.bar_ui(ui, &mut acts);
        } else if !video {
            self.empty_ui(ui, &mut acts);
        }
        // Enquanto toca, o Glove pode esconder os controles (o sinal no fim do título).
        let playing = video && !self.state.lock().unwrap().paused;
        let t = if playing { format!("{}{AUTOHIDE}", tr!("Vídeo")) } else { tr!("Vídeo").to_string() };
        if t != self.hud_title {
            ui.set_title(&t);
            self.hud_title = t;
        }
        // O resto do painel arrasta (presos na imagem, o Glove arrasta o vídeo junto).
        ui.toolbar_drag(Rect::new(0.0, 0.0, w, h));

        for a in acts {
            self.act(&a, ui);
        }
        // Terminou: o próximo da pasta (se pedido).
        let ended = std::mem::take(&mut self.state.lock().unwrap().ended);
        if ended && self.settings.auto_next && !self.state.lock().unwrap().looping {
            self.step_file(1);
        }
        // A janela do vídeo (a do mpv) foi fechada: o Vídeo fecha junto.
        if let Some(p) = &mut self.player {
            if matches!(p.child.try_wait(), Ok(Some(_))) {
                self.player = None;
                self.settings.save();
                ui.close = true;
                return;
            }
        }
        // O tempo anda e o mpv conta o que muda (vazio, só um vídeo arrastado para a janela).
        if self.player.is_some() {
            ui.wake_after(Duration::from_millis(if video { 250 } else { 700 }));
        }
        if !self.mpv {
            if ui.alert_window(AlertKind::Caution, tr!("O Vídeo precisa do mpv."), tr!("Instale o pacote mpv (por exemplo: sudo apt install mpv) e abra o Vídeo de novo."), &["OK"]).is_some() {
                ui.close = true;
            }
            return;
        }
        if let Some(fb) = &mut self.open_fb {
            if let Some(c) = ui.file_sheet(fb) {
                self.open_fb = None;
                if let Choice::Picked(p) = c {
                    self.load(p.to_string_lossy().into_owned());
                }
                ui.redraw = true;
            }
        }
        if let Some(fb) = &mut self.sub_fb {
            if let Some(c) = ui.file_sheet(fb) {
                self.sub_fb = None;
                if let Choice::Picked(p) = c {
                    self.cmd(json!(["sub-add", p.to_string_lossy(), "select"]));
                    self.cmd(json!(["set_property", "sub-visibility", true]));
                }
                ui.redraw = true;
            }
        }
    }

    fn menus(&self) -> Vec<Menu> {
        let open = self.has_video();
        let s = self.state.lock().unwrap();
        let local = self.local_file().is_some();
        let speed = if s.speed > 0.0 { s.speed } else { 1.0 };
        let recents: Vec<MenuItem> = if self.recents.is_empty() {
            vec![MenuItem::new("none", tr!("Nenhum"), "").enabled(false)]
        } else {
            let mut v: Vec<MenuItem> = self.recents.iter().enumerate().map(|(i, r)| MenuItem::new(&format!("recent:{i}"), &short_name(r), "")).collect();
            v.push(MenuItem::Separator);
            v.push(MenuItem::new("recent-clear", tr!("Limpar Menu"), ""));
            v
        };
        let tracks = |kind: &str| -> Vec<&Track> { s.tracks.iter().filter(|t| t.kind == kind).collect() };
        let mut audio: Vec<MenuItem> = tracks("audio").iter().map(|t| MenuItem::new(&format!("atrack:{}", t.id), &t.label(), "").checked(t.selected)).collect();
        if audio.is_empty() {
            audio.push(MenuItem::new("none", tr!("Nenhuma"), "").enabled(false));
        }
        let subs = tracks("sub");
        let mut sub_items = vec![MenuItem::new("strack:no", tr!("Nenhuma"), "").checked(!subs.iter().any(|t| t.selected)).enabled(open)];
        sub_items.extend(subs.iter().map(|t| MenuItem::new(&format!("strack:{}", t.id), &t.label(), "").checked(t.selected)));
        let delay = |v: f64| tr!("Atraso atual: {} s", decimal(v, 1)).to_string();
        vec![
            Menu::app(vec![MenuItem::new("prefs", tr!("Preferências…"), "Ctrl+comma")]),
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("open", tr!("Abrir…"), "Ctrl+O"),
                    MenuItem::new("url", tr!("Abrir Endereço…"), "Ctrl+L"),
                    MenuItem::submenu(tr!("Abrir Recente"), recents),
                    MenuItem::Separator,
                    MenuItem::new("reveal", tr!("Mostrar no Arquivos"), "").enabled(local),
                    MenuItem::Separator,
                    MenuItem::new("close", tr!("Fechar"), "Ctrl+W"),
                ],
            ),
            Menu::new(
                tr!("Controles"),
                vec![
                    MenuItem::new("toggle", if open && !s.paused { tr!("Pausar") } else { tr!("Tocar") }, "Space"),
                    MenuItem::new("stop", tr!("Parar"), "Ctrl+period").enabled(open),
                    MenuItem::Separator,
                    MenuItem::new("back", tr!("Voltar 10 s"), "Left").enabled(open),
                    MenuItem::new("fwd", tr!("Avançar 10 s"), "Right").enabled(open),
                    MenuItem::new("back60", tr!("Voltar 1 min"), "Shift+Left").enabled(open),
                    MenuItem::new("fwd60", tr!("Avançar 1 min"), "Shift+Right").enabled(open),
                    MenuItem::new("start", tr!("Ir para o Início"), "Home").enabled(open),
                    MenuItem::Separator,
                    MenuItem::new("prev-file", tr!("Vídeo Anterior da Pasta"), "Ctrl+Left").enabled(local),
                    MenuItem::new("next-file", tr!("Próximo Vídeo da Pasta"), "Ctrl+Right").enabled(local),
                    MenuItem::Separator,
                    MenuItem::submenu(
                        tr!("Velocidade|Vídeo"),
                        SPEEDS
                            .iter()
                            .enumerate()
                            .map(|(i, v)| MenuItem::new(&format!("speed:{i}"), &format!("{}×", decimal(*v, 2).trim_end_matches('0').trim_end_matches([',', '.'])), "").checked((v - speed).abs() < 0.01))
                            .collect(),
                    )
                    .enabled(open),
                    MenuItem::new("loop", tr!("Repetir"), "").checked(s.looping).enabled(open),
                    MenuItem::Separator,
                    MenuItem::new("vol-up", tr!("Aumentar Volume"), "Up"),
                    MenuItem::new("vol-down", tr!("Diminuir Volume"), "Down"),
                    MenuItem::new("mute", tr!("Sem Som"), "M").checked(s.mute).enabled(open),
                ],
            ),
            Menu::new(
                tr!("Vídeo"),
                vec![
                    MenuItem::new("full", tr!("Tela Cheia"), "Ctrl+F").enabled(open),
                    MenuItem::submenu(
                        tr!("Tamanho"),
                        vec![MenuItem::new("size:0.5", tr!("Metade do Tamanho"), "Ctrl+0"), MenuItem::new("size:1", tr!("Tamanho Original"), "Ctrl+1"), MenuItem::new("size:2", tr!("Dobro do Tamanho"), "Ctrl+2")],
                    )
                    .enabled(open),
                    MenuItem::submenu(tr!("Proporção"), ASPECTS.iter().enumerate().map(|(i, (_, n))| MenuItem::new(&format!("aspect:{i}"), glove_config::tr_dyn(n).as_str(), "").checked(i == self.aspect)).collect()).enabled(open),
                    MenuItem::Separator,
                    MenuItem::new("shot", tr!("Capturar Quadro"), "Ctrl+Shift+S").enabled(open),
                ],
            ),
            Menu::new(
                tr!("Áudio"),
                vec![
                    MenuItem::submenu(tr!("Faixa de Áudio"), audio).enabled(open),
                    MenuItem::Separator,
                    MenuItem::new("info", &delay(s.audio_delay), "").enabled(false),
                    MenuItem::new("adelay+", tr!("Atrasar o Áudio 0,1 s"), "").enabled(open),
                    MenuItem::new("adelay-", tr!("Adiantar o Áudio 0,1 s"), "").enabled(open),
                    MenuItem::new("adelay0", tr!("Sem Atraso no Áudio"), "").enabled(open && s.audio_delay.abs() > 0.001),
                ],
            ),
            Menu::new(
                tr!("Legendas"),
                vec![
                    MenuItem::new("subs", tr!("Mostrar Legendas"), "V").checked(s.sub_visible).enabled(open),
                    MenuItem::submenu(tr!("Faixa de Legenda"), sub_items).enabled(open),
                    MenuItem::new("sub-load", tr!("Carregar Legenda…"), "").enabled(open),
                    MenuItem::Separator,
                    MenuItem::new("info", &delay(s.sub_delay), "").enabled(false),
                    MenuItem::new("sdelay+", tr!("Atrasar a Legenda 0,1 s"), "").enabled(open),
                    MenuItem::new("sdelay-", tr!("Adiantar a Legenda 0,1 s"), "").enabled(open),
                    MenuItem::new("sdelay0", tr!("Sem Atraso na Legenda"), "").enabled(open && s.sub_delay.abs() > 0.001),
                    MenuItem::Separator,
                    MenuItem::new("sub-bigger", tr!("Legenda Maior"), "").enabled(open),
                    MenuItem::new("sub-smaller", tr!("Legenda Menor"), "").enabled(open),
                ],
            ),
        ]
    }

    fn close_requested(&mut self) -> bool {
        self.settings.save();
        self.player = None;
        true
    }
}

/// Starts a helper (another app, a tool) and waits for it in a thread: a helper nobody
/// waits for stays as a zombie process until this app closes.
fn spawn_reaped(cmd: &mut std::process::Command) {
    if let Ok(mut child) = cmd.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

pub fn main() {
    migrate_old_names();
    let mpv = has_mpv();
    let mut app = Video { mpv, player: None, state: Arc::default(), target: None, settings: Settings::load(), recents: load_recents(), open_fb: None, sub_fb: None, url: None, aspect: 0, note: None, hud_title: String::new(), empty_shown: None, url_open: false };
    // A janela do vídeo abre logo, com o vídeo pedido ou vazia.
    let first = std::env::args().nth(1);
    if let Some(f) = first {
        app.load(f);
    } else if mpv {
        app.player = Player::start(None, app.state.clone(), &app.settings);
    }
    // A janela dos controles não tem a barra de título: é o painel que fica sobre a imagem.
    glove_ui::use_own_frame_main();
    let opts = WindowOptions { title: tr!("Vídeo").into(), app_id: "glove.Video".into(), size: (EMPTY_SIZE.0 as u32, EMPTY_SIZE.1 as u32), fixed: false, min_size: Some((340, HUD_H)) };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-video: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_eventos_do_mpv() {
        let mut s = State::default();
        apply_event(&mut s, r#"{"event":"property-change","id":1,"name":"time-pos","data":12.5}"#);
        apply_event(&mut s, r#"{"event":"property-change","name":"pause","data":true}"#);
        apply_event(&mut s, r#"{"event":"property-change","name":"loop-file","data":"inf"}"#);
        apply_event(&mut s, r#"{"event":"property-change","name":"volume","data":55.0}"#);
        assert_eq!((s.pos, s.paused, s.looping, s.volume), (12.5, true, true, Some(0.55)));
        apply_event(&mut s, r#"{"event":"property-change","name":"loop-file","data":false}"#);
        assert!(!s.looping);
        // Faixas: duas de áudio e uma legenda escolhida.
        let tl = r#"{"event":"property-change","name":"track-list","data":[{"id":1,"type":"video","codec":"h264","selected":true},{"id":1,"type":"audio","lang":"por","codec":"aac","selected":true},{"id":2,"type":"audio","lang":"eng","title":"Comentários","codec":"ac3"},{"id":1,"type":"sub","lang":"pob","codec":"subrip","external":true,"selected":true}]}"#;
        apply_event(&mut s, tl);
                assert_eq!(s.tracks.len(), 4);
        let sub = s.tracks.iter().find(|t| t.kind == "sub").unwrap();
        assert!(sub.selected && sub.external);
        // Respostas a comandos (sem "event") não mudam nada.
        apply_event(&mut s, r#"{"request_id":0,"error":"success"}"#);
        assert_eq!(s.tracks.len(), 4);
    }

    #[test]
    fn preferencias_vao_e_voltam() {
        let mut p = Settings::default();
        p.volume = 0.42;
        p.resume = false;
        p.auto_next = true;
        p.sub_lang = "en".into();
        assert_eq!(Settings::parse(&p.text()), p);
        let args = p.mpv_args();
        assert!(args.contains(&"--volume=42".to_string()) && args.contains(&"--slang=en".to_string()));
        assert!(!args.iter().any(|a| a == "--save-position-on-quit"));
    }

    /// What an older version wrote in `video.conf`.
    const OLD_CONF: &str = "# Preferências do Vídeo (o Glove reescreve este arquivo)\nvolume = 0.42\ncontinuar = nao\nplaca_de_video = sim\nlegendas_da_pasta = nao\nproximo_ao_terminar = sim\nidiomas_legenda = pt,en\nidiomas_audio = \n";

    fn old_conf_settings() -> Settings {
        Settings { volume: 0.42, resume: false, hwdec: true, auto_subs: false, auto_next: true, sub_lang: "pt,en".into(), audio_lang: String::new() }
    }

    /// An empty folder for one test (never the real configuration).
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("glove-video-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn old_conf_becomes_todays() {
        let new = convert_old_conf(OLD_CONF).unwrap();
        // Exactly what the app writes today, so the old words are gone.
        assert_eq!(new, old_conf_settings().text());
        assert_eq!(Settings::parse(&new), old_conf_settings());
        // A language list is not a yes or no, and other lines stay as they are.
        assert_eq!(convert_old_conf("idiomas_legenda = sim\n# nota\ncontinuar = true").unwrap(), "subtitle_languages = sim\n# nota\nresume = true\n");
        // Today's format has nothing to convert (and so does a converted text).
        assert_eq!(convert_old_conf(&new), None);
        assert_eq!(convert_old_conf(&Settings::default().text()), None);
        assert_eq!(convert_old_conf(""), None);
    }

    #[test]
    fn old_names_are_moved_once() {
        let dir = temp_dir("old-names");
        let (config, state) = (dir.join("config"), dir.join("state"));
        std::fs::create_dir_all(state.join("video-posicoes")).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(state.join("video-posicoes/0A1B"), "start=12.5\n").unwrap();
        std::fs::write(config.join("video.conf"), OLD_CONF).unwrap();
        std::fs::write(config.join("video-recentes"), "/v/Filme.mkv\nhttps://x/y\n").unwrap();
        migrate_old_names_in(&config, &state);
        assert!(!config.join("video-recentes").exists() && !state.join("video-posicoes").exists());
        let conf = std::fs::read_to_string(config.join("video.conf")).unwrap();
        assert_eq!(Settings::parse(&conf), old_conf_settings());
        assert_eq!(std::fs::read_to_string(config.join("video-recent")).unwrap(), "/v/Filme.mkv\nhttps://x/y\n");
        assert_eq!(std::fs::read_to_string(state.join("video-positions/0A1B")).unwrap(), "start=12.5\n");
        // A second run finds nothing to do.
        migrate_old_names_in(&config, &state);
        assert_eq!(std::fs::read_to_string(config.join("video.conf")).unwrap(), conf);
        assert_eq!(std::fs::read_to_string(config.join("video-recent")).unwrap(), "/v/Filme.mkv\nhttps://x/y\n");
        assert_eq!(std::fs::read_to_string(state.join("video-positions/0A1B")).unwrap(), "start=12.5\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn todays_names_are_left_alone() {
        let dir = temp_dir("todays-names");
        let (config, state) = (dir.join("config"), dir.join("state"));
        std::fs::create_dir_all(state.join("video-positions")).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        let conf = old_conf_settings().text();
        std::fs::write(config.join("video.conf"), &conf).unwrap();
        std::fs::write(config.join("video-recent"), "/novo.mkv\n").unwrap();
        // Something old beside the new: the new is the one in use, and nothing is touched.
        std::fs::write(config.join("video-recentes"), "/velho.mkv\n").unwrap();
        std::fs::create_dir_all(state.join("video-posicoes")).unwrap();
        migrate_old_names_in(&config, &state);
        assert_eq!(std::fs::read_to_string(config.join("video.conf")).unwrap(), conf);
        assert_eq!(std::fs::read_to_string(config.join("video-recent")).unwrap(), "/novo.mkv\n");
        assert_eq!(std::fs::read_to_string(config.join("video-recentes")).unwrap(), "/velho.mkv\n");
        assert!(state.join("video-posicoes").exists() && state.join("video-positions").exists());
        // Nothing stored at all: nothing is created.
        let empty = temp_dir("nothing-stored");
        migrate_old_names_in(&empty.join("config"), &empty.join("state"));
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn positions_go_to_the_state_folder() {
        let args = Settings::default().mpv_args();
        let dir = args.iter().find_map(|a| a.strip_prefix("--watch-later-dir=")).unwrap();
        assert!(dir.ends_with("/glove/video-positions"), "{dir}");
    }

    #[test]
    fn tempos_e_nomes() {
        assert_eq!(mmss(75.0), "1:15");
        assert_eq!(mmss(3725.0), "1:02:05");
        assert_eq!(short_name("/v/Filme.mkv"), "Filme.mkv");
        assert_eq!(short_name("https://x/y"), "https://x/y");
    }
}
