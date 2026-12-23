//! Extras da barra de menu (volume, bateria, monitor), o controle de volume que
//! desce do ícone, as teclas de volume e brilho e o aviso na tela (OSD).
//!
//! Volume pelo `wpctl` (PipeWire) ou pelo `mixer` (OSS, no FreeBSD); brilho pelo logind (sem precisar de root)
//! ou pelo `backlight` do FreeBSD;
//! bateria lida de /sys/class/power_supply. Tudo é relido uma vez por minuto
//! (junto com o relógio) e na hora em que o Glove muda algo.

use glove_config::tr;
use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use glove_paint::chrome::{self, Extra, LockKey, OsdKind};
use glove_config::audio::{self, Direction, Port};
use smithay::{
    reexports::calloop::{
        channel::{channel, Event as ChannelEvent, Sender},
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Point},
};

use crate::{
    shell::{to_tex, BarTarget, MenuAction, MenuNode, Tex},
    state::Glove,
};
use glove_paint::chrome::MenuItem;

/// Qual extra está em cada posição da barra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtraKind {
    /// Central de controle (Wi-Fi, Bluetooth, brilho, luz do teclado, som).
    Control,
    /// The clipboard history.
    Clipboard,
    /// Caps Lock is on (the icon is there only while it is).
    CapsLock,
    Input,
    Display,
    Wifi,
    Volume,
    Battery,
    Clock,
    Notifications,
    /// Gravação em andamento: bolinha piscando e o tempo; clique = Parar.
    Recording,
    User,
    /// Um ícone da bandeja (a posição na lista da bandeja).
    Tray(usize),
}

/// The sound menu under the volume icon: the volume slider, the outputs and the
/// preferences.
pub struct VolumeSlider {
    /// Canto do conteúdo (sem a sombra).
    pub origin: Point<i32, Logical>,
    pub dragging: bool,
    last_set: Instant,
    /// The item under the pointer.
    pub hover: Option<usize>,
    key: Option<(String, Option<usize>, u64)>,
    pub tex: Option<Tex>,
}

/// What the audio thread sends back.
pub enum AudioMsg {
    Outputs(Option<Vec<Port>>),
    /// An output was chosen (worked or not): read the volume and outputs again.
    Selected,
    /// The volume read in another thread (`wpctl` takes up to a few hundred ms).
    Volume(Option<(f32, bool)>),
    /// The Wi-Fi read in another thread (`nmcli`, up to three times).
    Wifi(Option<(bool, Option<u8>)>),
    /// Whether a network cable is connected (read with the Wi-Fi).
    Wired(bool),
}

pub struct Osd {
    kind: OsdKind,
    level: f32,
    muted: bool,
    shown: Instant,
    key: Option<(u32, bool, u64)>,
    pub tex: Option<Tex>,
    /// How much it shows while fading out (applied by the GPU; the picture stays).
    pub alpha: f32,
}

/// The notice of a lock key switched (Caps Lock, Num Lock, Scroll Lock).
/// What the notice in the middle of the screen says.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Lock(LockKey, bool),
    /// The keyboard layouts of the Input Menu (badge, name) and the one chosen.
    Layout(Vec<(String, String)>, usize),
    /// A short sentence ("Nothing left to paste").
    Text(String),
}

pub struct KeyOsd {
    what: Notice,
    shown: Instant,
    /// How clear it was when it began (0 = from nothing).
    from: f32,
    /// Frames it was prepared for, and the last moment of one (measurements).
    frames: u32,
    last: Duration,
    worst_gap: Duration,
    painted: Option<(u64, u32)>,
    pub tex: Option<Tex>,
    pub size: (i32, i32),
    pub alpha: f32,
}

#[derive(Default)]
pub struct Extras {
    pub key_osd: Option<KeyOsd>,
    key_osd_timer: bool,
    /// The lock keys as last seen (what changed is what the notice shows).
    leds: smithay::input::keyboard::LedState,
    scroll_lock: bool,
    /// A lock key switched by the session itself (no notice for it).
    quiet_leds: bool,
    /// The lights to set on the keyboards (the backend with real keyboards takes it).
    pub leds_pending: Option<smithay::input::keyboard::LedState>,
    /// (nível 0 a 1, sem som). None = sem PipeWire.
    pub volume: Option<(f32, bool)>,
    pub battery: Option<glove_power::Battery>,
    /// Tempos da bateria (até acabar, até carregar), em segundos.
    pub battery_times: (Option<u64>, Option<u64>),
    battery_estimate: glove_power::Estimate,
    pub slider: Option<VolumeSlider>,
    pub osd: Option<Osd>,
    osd_timer: bool,
    /// Brilho de antes de baixar por causa da bateria.
    undimmed: Option<u32>,
    /// Wi-Fi: (ligado, sinal da rede em uso). None = sem placa Wi-Fi ou sem NetworkManager.
    pub wifi: Option<(bool, Option<u8>)>,
    /// A network cable connected (an Ethernet interface the NetworkManager has up).
    pub wired: bool,
    /// The sound outputs from the last reading (the sound menu opens with these).
    pub outputs: Vec<Port>,
    outputs_reading: bool,
    audio_tx: Option<Sender<AudioMsg>>,
    /// `nmcli monitor` started (`watch_network`).
    network_watched: bool,
}

/// Estado do Wi-Fi para o ícone da barra (lê o NetworkManager): `Some(None)` sem Wi-Fi,
/// `None` when it could not be read (nmcli slow or failing while the network starts): the
/// icon keeps what it showed, instead of going away or turning gray.
pub(crate) fn read_wifi() -> Option<Option<(bool, Option<u8>)>> {
    let devs = glove_config::rede::devices()?;
    let Some(dev) = devs.iter().find(|d| d.kind == "wifi") else { return Some(None) };
    let on = glove_config::rede::wifi_enabled()?;
    if !on {
        return Some(Some((false, None)));
    }
    if !dev.connected() {
        return Some(Some((true, None)));
    }
    // Connected: the signal of the network in use (not found: read again later).
    let signal = glove_config::rede::wifi_list(false).into_iter().find(|w| w.in_use).map(|w| w.signal)?;
    Some(Some((true, Some(signal))))
}

/// Reads the Wi-Fi and the cable and sends what could be read.
fn send_network(tx: &Sender<AudioMsg>) {
    if let Some(w) = read_wifi() {
        let _ = tx.send(AudioMsg::Wifi(w));
    }
    if let Some(w) = read_wired() {
        let _ = tx.send(AudioMsg::Wired(w));
    }
}

/// Follows the NetworkManager (`nmcli monitor`): the Wi-Fi icon changes when the network
/// does (connected after the session starts, signal, cable), not only once a minute.
fn watch_network(tx: Sender<AudioMsg>) {
    use std::io::BufRead;
    loop {
        let child = std::process::Command::new("nmcli").arg("monitor").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
        let Ok(mut child) = child else { return };
        let Some(out) = child.stdout.take() else { return };
        // Lines arrive in bursts (a connection: a dozen): read once the burst is over.
        let (ltx, lrx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            for _ in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if ltx.send(()).is_err() {
                    break;
                }
            }
        });
        while lrx.recv().is_ok() {
            while lrx.recv_timeout(std::time::Duration::from_millis(700)).is_ok() {}
            send_network(&tx);
        }
        let _ = child.wait();
        // The NetworkManager restarted (or is not there yet): again in a while.
        std::thread::sleep(std::time::Duration::from_secs(5));
        send_network(&tx);
    }
}

/// A network cable connected? (an Ethernet interface up; the containers' virtual ones are
/// not managed by the NetworkManager and do not count).
pub(crate) fn read_wired() -> Option<bool> {
    glove_config::rede::devices().map(|d| d.iter().any(|i| i.kind == "ethernet" && i.connected()))
}

/// O aviso fica 1,2 s e some em 0,3 s.
const OSD_HOLD: Duration = Duration::from_millis(1200);
const OSD_FADE: Duration = Duration::from_millis(300);
const KEY_OSD_HOLD: Duration = Duration::from_millis(1400);
const KEY_OSD_IN: Duration = Duration::from_millis(160);
const KEY_OSD_OUT: Duration = Duration::from_millis(320);

/// How clear the lock key notice is `t` after it began: it comes in, stays and goes out,
/// each end eased.
pub fn key_osd_alpha(t: Duration, from: f32) -> f32 {
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    if t < KEY_OSD_IN {
        from + (1.0 - from) * ease(t.as_secs_f32() / KEY_OSD_IN.as_secs_f32())
    } else if t < KEY_OSD_HOLD {
        1.0
    } else {
        1.0 - ease(((t - KEY_OSD_HOLD).as_secs_f32() / KEY_OSD_OUT.as_secs_f32()).clamp(0.0, 1.0))
    }
}
/// 16 passos, como os quadradinhos do aviso.
const STEP: f32 = 1.0 / 16.0;

// ---------------------------------------------------------------------------
// Leitura do sistema
// ---------------------------------------------------------------------------

pub(crate) fn read_volume() -> Option<(f32, bool)> {
    // In another thread (`refresh_extras`, `read_volume_later`), with a limit all the same
    // (`wpctl` with PipeWire, `mixer` on FreeBSD).
    glove_config::audio::volume(glove_config::audio::Direction::Output).map(|(v, m)| (v.clamp(0.0, 1.5), m))
}

/// Changes the volume or the mute of the default output without waiting.
fn change_volume(change: glove_config::audio::Change) {
    let _ = glove_config::audio::change_command(glove_config::audio::Direction::Output, change).spawn().map(crate::reap::detached);
}

fn read_num(p: &Path) -> Option<f64> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

/// Muda o brilho pelo logind (sem root); no FreeBSD, pelo `backlight` (o glove_gpu
/// deixa /dev/backlight/* com o grupo video, onde a conta está).
pub(crate) fn set_backlight(name: &str, raw: u32) {
    if cfg!(target_os = "freebsd") {
        let _ = Command::new("backlight").args(["-f", &format!("/dev/backlight/{name}"), &raw.to_string()]).spawn().map(crate::reap::detached);
        return;
    }
    let _ = Command::new("busctl")
        .args(["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", name, &raw.to_string()])
        .spawn().map(crate::reap::detached);
}

/// Luz do teclado (`/sys/class/leds/*::kbd_backlight`; no Chromebook,
/// `chromeos::kbd_backlight`, que vem primeiro): (nome, atual, máximo).
pub fn kbd_light() -> Option<(String, u32, u32)> {
    let mut found: Vec<(String, u32, u32)> = std::fs::read_dir("/sys/class/leds")
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.ends_with("::kbd_backlight") {
                return None;
            }
            let max = read_num(&e.path().join("max_brightness"))? as u32;
            (max > 0).then(|| (name, (read_num(&e.path().join("brightness")).unwrap_or(0.0) as u32).min(max), max))
        })
        .collect();
    found.sort_by_key(|l| (!l.0.starts_with("chromeos::"), l.0.clone()));
    found.into_iter().next()
}

/// Muda a luz do teclado pelo logind (sem root); sem logind, direto no arquivo.
pub fn set_kbd_light(name: &str, raw: u32) {
    let ok = Command::new("busctl")
        .args(["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "leds", name, &raw.to_string()])
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        let _ = std::fs::write(format!("/sys/class/leds/{name}/brightness"), raw.to_string());
    }
}

/// Próximo nível da luz do teclado: passos de 10% (com poucos níveis, um por aperto).
pub fn kbd_light_next(current: u32, max: u32, up: bool) -> u32 {
    let step = ((max as f32) * 0.1).round().max(1.0) as u32;
    if up { current.saturating_add(step).min(max) } else { current.saturating_sub(step) }
}

/// Nível de antes de desligar pela tecla própria (para voltar a ele).
static KBD_BEFORE_OFF: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Tela com luz de fundo ajustável: (nome, atual, máximo).
pub(crate) fn backlight() -> Option<(String, u32, u32)> {
    if cfg!(target_os = "freebsd") {
        // FreeBSD: /dev/backlight/backlightN, em porcentagem (0 a 100).
        let name = std::fs::read_dir("/dev/backlight").ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("backlight")).min()?;
        let out = Command::new("backlight").args(["-f", &format!("/dev/backlight/{name}"), "-q"]).output().ok()?;
        let cur: u32 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
        return Some((name, cur.min(100), 100));
    }
    let dir = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().next()?.path();
    let name = dir.file_name()?.to_string_lossy().into_owned();
    Some((name, read_num(&dir.join("brightness"))? as u32, read_num(&dir.join("max_brightness"))? as u32))
}

/// "Restam cerca de 2:05" (de segundos).
fn format_left(secs: u64) -> String {
    let min = (secs + 30) / 60;
    tr!("Restam cerca de {}:{}", min / 60, format!("{:02}", min % 60)).into()
}

/// "Carga completa em cerca de 1:10" (de segundos).
fn format_until_full(secs: u64) -> String {
    let min = (secs + 30) / 60;
    tr!("Carga completa em cerca de {}:{}", min / 60, format!("{:02}", min % 60)).into()
}

/// Potência com uma casa decimal e a vírgula (ou o ponto) do idioma: "8,5".
fn format_watts(w: f64) -> String {
    format!("{w:.1}").replace('.', glove_config::virgula())
}

/// Resoluções distintas (a de maior frequência de cada uma), da maior para a menor.
pub fn distinct_modes(modes: &[String]) -> Vec<(u32, u32, u32, String)> {
    let mut out: Vec<(u32, u32, u32, String)> = Vec::new();
    for m in modes {
        let Some((w, h, hz)) = glove_config::parse_mode(m) else { continue };
        match out.iter_mut().find(|(a, b, _, _)| *a == w && *b == h) {
            Some(e) if hz > e.2 => *e = (w, h, hz, m.clone()),
            Some(_) => {}
            None => out.push((w, h, hz, m.clone())),
        }
    }
    out.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then(b.0.cmp(&a.0)));
    out
}

// ---------------------------------------------------------------------------
// No compositor
// ---------------------------------------------------------------------------

impl Glove {
    /// Relê volume e bateria (na partida e uma vez por minuto). The volume and the Wi-Fi
    /// come from programs (`wpctl`, `nmcli`) that take from tens to hundreds of ms each:
    /// read in another thread, they arrive by `audio_arrived` (waited for here, the whole
    /// screen stood still once a minute while scrolling, typing…).
    pub fn refresh_extras(&mut self) {
        let tx = self.audio_sender();
        let greeter = self.greeter;
        if !greeter && !self.extras.network_watched {
            self.extras.network_watched = true;
            let tx = tx.clone();
            std::thread::spawn(move || watch_network(tx));
        }
        std::thread::spawn(move || {
            let _ = tx.send(AudioMsg::Volume(read_volume()));
            if !greeter {
                send_network(&tx);
            }
        });
        let bat = glove_power::read();
        self.extras.battery_times = match &bat {
            Some(b) => self.extras.battery_estimate.update(b, Instant::now()),
            None => (None, None),
        };
        // Saiu da tomada: o brilho baixa um pouco; voltou: volta ao de antes.
        let was_ac = self.extras.battery.as_ref().map(|b| b.on_ac);
        if let (Some(was), Some(now)) = (was_ac, bat.as_ref().map(|b| b.on_ac)) {
            if was != now && self.config.energy.dim_on_battery && !self.nested {
                self.dim_for_battery(!now);
            }
        }
        if bat != self.extras.battery {
            self.extras.battery = bat;
            self.dirty = true;
        }
    }

    /// Extras na ordem da barra (da esquerda para a direita, antes do relógio).
    pub fn extra_kinds(&self) -> Vec<ExtraKind> {
        let mut v = Vec::new();
        // Os ícones da bandeja, à esquerda dos extras do sistema.
        if !self.greeter {
            v.extend(self.bandeja.visiveis().into_iter().map(ExtraKind::Tray));
        }
        // Caps Lock on: its sign stays in the bar (also at the login, where a password is
        // typed), with the same option as the notice on the screen.
        if self.extras.leds.caps == Some(true) && self.config.keyboard.lock_notice {
            v.push(ExtraKind::CapsLock);
        }
        if self.config.keyboard.show_input_menu && !self.config.keyboard.input_menu.is_empty() {
            v.push(ExtraKind::Input);
        }
        if self.config.monitor.menu_extra {
            v.push(ExtraKind::Display);
        }
        if (self.extras.wifi.is_some() || self.extras.wired) && self.config.wifi_menu {
            v.push(ExtraKind::Wifi);
        }
        if self.extras.volume.is_some() && self.config.sound.menu_extra {
            v.push(ExtraKind::Volume);
        }
        if self.extras.battery.is_some() && self.config.energy.battery_menu {
            v.push(ExtraKind::Battery);
        }
        if self.config.clipboard_menu && !self.greeter {
            v.push(ExtraKind::Clipboard);
        }
        // A central de controle, ao lado do relógio (como nos Mac mais novos).
        if !self.greeter {
            v.push(ExtraKind::Control);
        }
        if self.gravacao.is_some() {
            v.push(ExtraKind::Recording);
        }
        if self.config.clock.show {
            v.push(ExtraKind::Clock);
        }
        if self.avisos.conn.is_some() && !self.greeter {
            v.push(ExtraKind::Notifications);
        }
        if self.config.user_menu && !self.greeter {
            v.push(ExtraKind::User);
        }
        v
    }

    pub fn extras_for_bar(&self) -> Vec<Extra> {
        self.extra_kinds()
            .into_iter()
            .map(|k| match k {
                ExtraKind::Display => Extra::Display,
                ExtraKind::Control => Extra::Control,
                ExtraKind::Clipboard => Extra::Clipboard,
                ExtraKind::CapsLock => Extra::CapsLock,
                ExtraKind::Input => Extra::Input { badge: glove_config::layout_badge(&self.config.keyboard.layout, &self.config.keyboard.variant) },
                ExtraKind::Clock => {
                    let c = &self.config.clock;
                    let (.., h, m, _) = crate::shell::local_now();
                    Extra::Clock { text: crate::shell::clock_text(c), analog: c.analog.then_some((h as u8, m as u8)) }
                }
                // On a cable, the network icon shows it (the connection the system prefers,
                // even with the Wi-Fi also connected); the menu still has the Wi-Fi.
                ExtraKind::Wifi if self.extras.wired => Extra::Wired,
                ExtraKind::Wifi => {
                    let (on, signal) = self.extras.wifi.unwrap_or((false, None));
                    Extra::Wifi { on, bars: signal.map_or(0, |s| 1 + (s.min(99) / 34)) }
                }
                ExtraKind::Volume => {
                    let (level, muted) = self.extras.volume.unwrap_or((0.0, true));
                    Extra::Volume { level, muted }
                }
                ExtraKind::Battery => {
                    let b = self.extras.battery.clone().unwrap();
                    Extra::Battery { percent: b.percent, charging: b.charging, show_percent: self.config.battery_percent }
                }
                ExtraKind::User => Extra::User { name: crate::shell::user_full_name() },
                ExtraKind::Tray(i) => Extra::Tray { icon: self.bandeja.icon(i), title: self.bandeja.itens.get(i).map(|t| t.title.clone()).unwrap_or_default() },
                ExtraKind::Notifications => Extra::Notifications { unread: self.avisos.unread, quiet: self.avisos.quiet },
                ExtraKind::Recording => {
                    let (tempo, aceso) = self.texto_gravacao();
                    Extra::Recording { tempo, aceso }
                }
            })
            .collect()
    }

    /// Clique num extra: o controle de volume ou o menu do extra.
    pub fn open_extra(&mut self, k: usize) {
        let Some(kind) = self.extra_kinds().get(k).copied() else { return };
        match kind {
            ExtraKind::Volume => {
                self.close_menu();
                self.read_volume_later();
                self.refresh_outputs();
                let w = chrome::sound_menu_size(&self.fonts, &self.sound_info()).0 as i32;
                let x = self.chrome.extra_ranges.get(k).map(|r| r.0).unwrap_or(0.0) as i32;
                let (sw, _) = self.output_size();
                let x = x.min(sw - w);
                let origin = self.shift_point((x, glove_paint::theme::MENUBAR_H).into(), w);
                self.extras.slider = Some(VolumeSlider { origin, dragging: false, last_set: Instant::now() - Duration::from_secs(1), hover: None, key: None, tex: None });
                self.dirty = true;
            }
            ExtraKind::Battery => {
                let nodes = self.battery_menu();
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::Display => {
                let nodes = self.display_menu();
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::Input => {
                let nodes = self.input_menu();
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::Clock => {
                let nodes = self.clock_menu();
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::Wifi => {
                // Read again in another thread (`nmcli`); the menu opens with what is known.
                let tx = self.audio_sender();
                std::thread::spawn(move || send_network(&tx));
                let nodes = self.wifi_menu();
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::User => {
                let nodes = self.user_menu();
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::Notifications => self.toggle_avisos_center(),
            ExtraKind::Recording => {
                let parar = MenuNode::new(MenuItem::item(glove_config::tr!("Parar Gravação")), Some(MenuAction::StopRecording));
                self.show_menu(BarTarget::Extra(k), vec![parar]);
            }
            ExtraKind::CapsLock => {
                let note = MenuNode::new(MenuItem::item(glove_config::tr!("Caps Lock Ligado")).disabled(), None);
                self.show_menu(BarTarget::Extra(k), vec![note]);
            }
            ExtraKind::Control => self.open_control(k),
            ExtraKind::Clipboard => {
                let nodes = self.clipboard_menu(false);
                self.show_menu(BarTarget::Extra(k), nodes);
            }
            ExtraKind::Tray(i) => self.bandeja_clique(i, k),
        }
    }

    /// Troca rápida de usuário: as contas (quem já tem sessão aberta vai direto
    /// para ela) e a janela de login. Dentro de outro desktop, só a lista.
    fn user_menu(&self) -> Vec<MenuNode> {
        let me = unsafe { libc::getuid() };
        let sessions = list_sessions();
        let my_vt = std::env::var("XDG_VTNR").ok().and_then(|v| v.parse::<u32>().ok());
        let mut v = Vec::new();
        for u in human_users() {
            let vt = sessions.iter().find(|s| s.0 == u.0 && Some(s.1) != my_vt).map(|s| s.1);
            let item = MenuItem::check(u.2.clone(), u.0 == me);
            let action = if u.0 == me || self.nested {
                None
            } else {
                Some(match vt {
                    Some(n) => MenuAction::SwitchToVt(n),
                    None => MenuAction::LoginWindow,
                })
            };
            let item = if action.is_none() && u.0 != me { item.disabled() } else { item };
            v.push(MenuNode::new(item, action));
        }
        v.push(MenuNode::sep());
        let login = MenuItem::item(tr!("Janela de Login…"));
        v.push(MenuNode::new(if self.nested { login.disabled() } else { login }, (!self.nested).then_some(MenuAction::LoginWindow)));
        v.push(MenuNode::sep());
        v.push(MenuNode::new(MenuItem::item(tr!("Abrir Preferências de Contas…")), Some(MenuAction::OpenPrefs("accounts".into()))));
        v
    }

    /// Bloqueia esta sessão e mostra a tela de entrar de outro usuário: a do
    /// gerenciador de login (se ele souber), senão um console de texto livre.
    pub fn login_window(&mut self) {
        self.lock_screen();
        let has = |cmd: &str| std::process::Command::new("sh").arg("-c").arg(format!("command -v {cmd}")).output().is_ok_and(|o| o.status.success());
        if has("dm-tool") {
            let _ = std::process::Command::new("dm-tool").arg("switch-to-greeter").spawn().map(crate::reap::detached);
            return;
        }
        if has("gdmflexiserver") {
            let _ = std::process::Command::new("gdmflexiserver").spawn().map(crate::reap::detached);
            return;
        }
        // Um console livre (o systemd abre a tela de "login:" nele).
        let used: Vec<u32> = list_sessions().iter().map(|s| s.1).collect();
        let mine = std::env::var("XDG_VTNR").ok().and_then(|v| v.parse::<u32>().ok());
        if let Some(vt) = (2..=6).find(|n| !used.contains(n) && Some(*n) != mine) {
            tracing::info!("troca de usuário: console {vt}");
            self.vt_request = Some(vt as i32);
        }
    }

    pub fn close_volume_slider(&mut self) {
        if self.extras.slider.take().is_some() {
            self.dirty = true;
        }
    }

    /// Índice do extra de volume na barra (para realçar o ícone com o controle aberto).
    pub fn volume_extra_index(&self) -> Option<usize> {
        self.extra_kinds().iter().position(|k| *k == ExtraKind::Volume)
    }

    fn battery_menu(&self) -> Vec<MenuNode> {
        let Some(b) = self.extras.battery.clone() else { return Vec::new() };
        let info = |t: String| MenuNode::new(MenuItem::item(t).disabled(), None);
        use glove_power::State;
        let mut v = vec![match b.state {
            State::Full => info(tr!("Bateria carregada").into()),
            State::Charging => info(tr!("Carregando: {}%", b.percent)),
            State::NotCharging => info(tr!("Na tomada, sem carregar: {}%", b.percent)),
            _ => info(tr!("Bateria: {}%", b.percent)),
        }];
        let (to_empty, to_full) = self.extras.battery_times;
        if let Some(t) = to_empty {
            v.push(info(format_left(t)));
        }
        if let Some(t) = to_full {
            v.push(info(format_until_full(t)));
        }
        if let Some(w) = b.power_w.filter(|w| *w >= 0.1) {
            match b.state {
                State::Charging => v.push(info(tr!("Carregando a {} W", format_watts(w)))),
                State::Discharging | State::Unknown => v.push(info(tr!("Consumo: {} W", format_watts(w)))),
                _ => {}
            }
        }
        if let Some(h) = b.health_percent {
            v.push(info(tr!("Saúde da bateria: {}%", format!("{h:.0}"))));
        }
        if let Some(c) = b.cycles {
            v.push(info(tr!("Ciclos de carga: {}", c)));
        }
        v.push(info(tr!("Fonte de energia: {}", if b.on_ac { tr!("Adaptador") } else { tr!("Bateria") })));
        v.push(MenuNode::sep());
        v.push(MenuNode::new(MenuItem::check(tr!("Mostrar porcentagem"), self.config.battery_percent), Some(MenuAction::ToggleBatteryPercent)));
        v.push(MenuNode::sep());
        v.push(MenuNode::new(MenuItem::item(tr!("Abrir Economizador de Energia…")), Some(MenuAction::OpenPrefs("energy".into()))));
        v
    }

    /// Menu de Entrada: os layouts escolhidos, com o atual marcado.
    fn input_menu(&self) -> Vec<MenuNode> {
        let k = &self.config.keyboard;
        let cur = glove_config::layout_id(&k.layout, &k.variant);
        let mut v: Vec<MenuNode> = k
            .input_menu
            .iter()
            .map(|id| {
                let (l, var) = glove_config::split_layout(id);
                let name = glove_config::KEYBOARD_LAYOUTS.iter().find(|x| x.0 == l && x.1 == var).map(|x| glove_config::tr(x.2).to_string()).unwrap_or_else(|| id.clone());
                MenuNode::new(MenuItem::check(name, *id == cur), Some(MenuAction::SetLayout(id.clone())))
            })
            .collect();
        v.push(MenuNode::sep());
        v.push(MenuNode::new(MenuItem::item(tr!("Abrir Preferências de Teclado…")), Some(MenuAction::OpenPrefs("input-menu".into()))));
        v
    }

    /// Troca o layout de teclado agora e guarda na configuração.
    pub fn set_layout(&mut self, layout: &str, variant: &str) {
        let mut c = self.config.clone();
        c.keyboard.layout = layout.to_string();
        c.keyboard.variant = variant.to_string();
        if let Err(e) = c.save() {
            tracing::warn!("não salvou o layout: {e}");
        }
        self.config.keyboard.layout = layout.to_string();
        self.config.keyboard.variant = variant.to_string();
        self.apply_keyboard();
        self.dirty = true;
        self.layout_notice();
    }

    /// Menu do relógio: a data por extenso, digital/analógico e o painel.
    fn clock_menu(&self) -> Vec<MenuNode> {
        let dias = [tr!("domingo"), tr!("segunda-feira"), tr!("terça-feira"), tr!("quarta-feira"), tr!("quinta-feira"), tr!("sexta-feira"), tr!("sábado")];
        let meses = [tr!("janeiro"), tr!("fevereiro"), tr!("março"), tr!("abril"), tr!("maio"), tr!("junho"), tr!("julho"), tr!("agosto"), tr!("setembro"), tr!("outubro"), tr!("novembro"), tr!("dezembro")];
        let (wd, d, mo, y, ..) = crate::shell::local_now();
        // {0} dia da semana, {1} dia, {2} mês, {3} ano (cada idioma põe na sua ordem).
        let date = tr!("{0}, {1} de {2} de {3}", dias[(wd % 7) as usize], d, meses[((mo + 11) % 12) as usize], y);
        let analog = self.config.clock.analog;
        vec![
            MenuNode::new(MenuItem::item(date).disabled(), None),
            MenuNode::sep(),
            MenuNode::new(MenuItem::check(tr!("Ver como Digital"), !analog), Some(MenuAction::ClockAnalog(false))),
            MenuNode::new(MenuItem::check(tr!("Ver como Analógico"), analog), Some(MenuAction::ClockAnalog(true))),
            MenuNode::sep(),
            MenuNode::new(MenuItem::item(tr!("Abrir Data e Hora…")), Some(MenuAction::OpenPrefs("date-time".into()))),
        ]
    }

    /// Menu do Wi-Fi (como o do AirPort): ligar/desligar e as redes visíveis.
    fn wifi_menu(&self) -> Vec<MenuNode> {
        let info = |t: &str| MenuNode::new(MenuItem::item(t).disabled(), None);
        let on = self.extras.wifi.is_some_and(|w| w.0);
        let mut v = Vec::new();
        if self.extras.wired {
            v.push(info(tr!("Ethernet: Conectado")));
            // A computer with a cable and no Wi-Fi card: nothing more than that and the
            // preferences.
            if self.extras.wifi.is_none() {
                v.push(MenuNode::sep());
                v.push(MenuNode::new(MenuItem::item(tr!("Abrir Preferências de Rede…")), Some(MenuAction::OpenPrefs("network".into()))));
                return v;
            }
            v.push(MenuNode::sep());
        }
        v.push(info(if on { tr!("Wi-Fi: Ligado") } else { tr!("Wi-Fi: Desligado") }));
        v.push(MenuNode::new(MenuItem::item(if on { tr!("Desligar Wi-Fi") } else { tr!("Ligar Wi-Fi") }), Some(MenuAction::SetWifi(!on))));
        if on {
            v.push(MenuNode::sep());
            let nets = glove_config::rede::wifi_list(false);
            if nets.is_empty() {
                v.push(info(tr!("Nenhuma rede encontrada")));
            }
            for n in nets.into_iter().take(12) {
                v.push(MenuNode::new(MenuItem::check(n.ssid.clone(), n.in_use), Some(MenuAction::JoinWifi(n.ssid, n.secure))));
            }
            v.push(MenuNode::sep());
            v.push(MenuNode::new(MenuItem::item(tr!("Entrar em Outra Rede…")), Some(MenuAction::OpenPrefs("network".into()))));
        }
        v.push(MenuNode::sep());
        v.push(MenuNode::new(MenuItem::item(tr!("Abrir Preferências de Rede…")), Some(MenuAction::OpenPrefs("network".into()))));
        v
    }

    /// Liga ou desliga o Wi-Fi (sem travar a tela: o nmcli roda numa thread).
    pub fn set_wifi(&mut self, on: bool) {
        std::thread::spawn(move || glove_config::rede::set_wifi(on));
        if let Some(w) = self.extras.wifi.as_mut() {
            *w = (on, None);
        }
        self.dirty = true;
    }

    /// Escolheu uma rede no menu: as abertas e as salvas conectam direto; as
    /// outras abrem as Preferências pedindo a senha.
    pub fn join_wifi(&mut self, ssid: &str, secure: bool) {
        if secure && !glove_config::rede::saved_connections().iter().any(|c| c == ssid) {
            let quoted = format!("'{}'", ssid.replace('\'', "'\\''"));
            self.spawn(&format!("glove-prefs network --join {quoted}"));
        } else {
            // Rede salva que agora pede a senha (trocou, ou não ficou guardada): sem o
            // ícone de rede do GNOME, quem pergunta é a folha de senha das Preferências.
            let ssid = ssid.to_string();
            let prefs = crate::shell::sibling_binary("glove-prefs");
            std::thread::spawn(move || {
                if glove_config::rede::connect(&ssid, None).is_err() && secure {
                    let _ = std::process::Command::new(prefs).args(["network", "--join", &ssid]).spawn().map(|mut c| c.wait());
                }
            });
        }
    }

    fn display_menu(&self) -> Vec<MenuNode> {
        let info = glove_config::OutputsInfo::load().unwrap_or_default();
        let mut v = Vec::new();
        // Cada monitor ligado com as resoluções dele (o principal primeiro).
        let mut outs: Vec<&glove_config::OutputInfo> = info.outputs.iter().filter(|o| o.active).collect();
        outs.sort_by_key(|o| !o.primary);
        if outs.is_empty() {
            outs.extend(info.outputs.first());
        }
        match outs.first() {
            Some(_) => {
                for (k, o) in outs.iter().enumerate() {
                    if k > 0 {
                        v.push(MenuNode::sep());
                    }
                    let name = if info.nested { tr!("Janela do Glove").to_string() } else if o.description.is_empty() { o.name.clone() } else { o.description.clone() };
                    v.push(MenuNode::new(MenuItem::item(name).disabled(), None));
                    let current = glove_config::parse_mode(&o.current).map(|(w, h, _)| (w, h));
                    for (w, h, hz, mode) in distinct_modes(&o.modes).into_iter().take(if outs.len() > 1 { 8 } else { 12 }) {
                        let label = if hz > 0 { format!("{w} × {h}, {hz} Hz") } else { format!("{w} × {h}") };
                        let mut it = MenuItem::check(format!("  {label}"), current == Some((w, h)));
                        if info.nested {
                            it = it.disabled();
                        }
                        v.push(MenuNode::new(it, Some(MenuAction::SetMode(o.name.clone(), mode))));
                    }
                }
            }
            None => v.push(MenuNode::new(MenuItem::item(tr!("Nenhum monitor")).disabled(), None)),
        }
        v.push(MenuNode::sep());
        v.push(MenuNode::new(MenuItem::item(tr!("Abrir Preferências de Monitor…")), Some(MenuAction::OpenPrefs("displays".into()))));
        v
    }

    // -----------------------------------------------------------------------
    // Volume e brilho
    // -----------------------------------------------------------------------

    /// Muda o volume (0 a 1); com som desligado e nível > 0, liga o som.
    pub fn set_volume(&mut self, level: f32, show_osd: bool) {
        let Some((_, muted)) = self.extras.volume else { return };
        let level = level.clamp(0.0, 1.0);
        change_volume(glove_config::audio::Change::Volume(level));
        let muted = if muted && level > 0.0 {
            change_volume(glove_config::audio::Change::Mute(false));
            false
        } else {
            muted
        };
        self.extras.volume = Some((level, muted));
        self.dirty = true;
        if show_osd {
            self.show_osd(OsdKind::Volume, level, muted);
            // O "pop" no volume novo (como no 10.4), se ligado no painel Som.
            if self.config.sound.volume_feedback && !muted {
                glove_config::sons::play("volume", 1.0);
            }
        }
    }

    pub fn toggle_mute(&mut self) {
        let Some((level, muted)) = self.extras.volume else { return };
        change_volume(glove_config::audio::Change::Mute(!muted));
        self.extras.volume = Some((level, !muted));
        self.dirty = true;
        self.show_osd(OsdKind::Volume, level, !muted);
    }

    pub fn step_volume(&mut self, dir: f32) {
        // Not read yet (it is read at startup): read it, the next press steps.
        let Some((level, _)) = self.extras.volume else {
            self.read_volume_later();
            return;
        };
        // Arredonda para o passo, para os quadradinhos andarem um por vez.
        let next = ((level / STEP).round() + dir) * STEP;
        self.set_volume(next, true);
    }

    /// Na bateria, brilho a 75% do atual (e guarda o de antes para a volta).
    fn dim_for_battery(&mut self, on_battery: bool) {
        let Some((name, cur, max)) = backlight() else { return };
        let raw = if on_battery {
            self.extras.undimmed = Some(cur);
            ((cur as f32 * 0.75).round() as u32).clamp(1, max)
        } else {
            match self.extras.undimmed.take() {
                Some(v) => v.clamp(1, max),
                None => return,
            }
        };
        set_backlight(&name, raw);
    }

    /// Luz do teclado: mais (`Some(true)`), menos (`Some(false)`) ou liga/desliga.
    pub fn step_kbd_light(&mut self, up: Option<bool>) {
        use std::sync::atomic::Ordering;
        let Some((name, cur, max)) = kbd_light() else { return };
        let target = match up {
            Some(u) => kbd_light_next(cur, max, u),
            None if cur > 0 => {
                KBD_BEFORE_OFF.store(cur, Ordering::Relaxed);
                0
            }
            None => match KBD_BEFORE_OFF.load(Ordering::Relaxed) {
                0 => max.div_ceil(2),
                b => b.min(max),
            },
        };
        std::thread::spawn(move || set_kbd_light(&name, target));
        self.show_osd(OsdKind::Keyboard, target as f32 / max as f32, false);
    }

    /// Brilho pelo logind (a sessão ativa pode mudar sem root).
    pub fn step_brightness(&mut self, dir: f32) {
        let Some((name, cur, max)) = backlight() else { return };
        if max == 0 {
            return;
        }
        let level = cur as f32 / max as f32;
        let next = (((level / STEP).round() + dir) * STEP).clamp(STEP / 2.0, 1.0);
        let raw = ((next * max as f32).round() as u32).clamp(1, max);
        set_backlight(&name, raw);
        self.show_osd(OsdKind::Brightness, raw as f32 / max as f32, false);
    }

    // -----------------------------------------------------------------------
    // Controle de volume (arrastar)
    // -----------------------------------------------------------------------

    /// What the sound menu shows.
    pub fn sound_info(&self) -> chrome::SoundMenuInfo {
        let (level, muted) = self.extras.volume.unwrap_or((0.0, true));
        let outputs = self.extras.outputs.iter().map(|p| (p.name.clone(), p.default)).collect();
        chrome::SoundMenuInfo { level, muted, outputs, loading: self.extras.outputs_reading }
    }

    fn audio_sender(&mut self) -> Sender<AudioMsg> {
        if let Some(tx) = &self.extras.audio_tx {
            return tx.clone();
        }
        let (tx, rx) = channel::<AudioMsg>();
        let _ = self.loop_handle.insert_source(rx, |ev, _, data| {
            if let ChannelEvent::Msg(m) = ev {
                data.state.audio_arrived(m);
            }
        });
        self.extras.audio_tx = Some(tx.clone());
        tx
    }

    /// Reads the outputs in another thread (`pw-dump` takes a while); one at a time.
    pub fn refresh_outputs(&mut self) {
        if self.extras.outputs_reading {
            return;
        }
        self.extras.outputs_reading = true;
        let tx = self.audio_sender();
        std::thread::spawn(move || {
            let _ = tx.send(AudioMsg::Outputs(audio::snapshot().map(|s| s.outputs)));
        });
    }

    fn audio_arrived(&mut self, m: AudioMsg) {
        match m {
            AudioMsg::Outputs(o) => {
                self.extras.outputs_reading = false;
                self.extras.outputs = o.unwrap_or_default();
                self.fit_sound_menu();
            }
            AudioMsg::Selected => {
                self.read_volume_later();
                self.refresh_outputs();
            }
            AudioMsg::Volume(v) => {
                if v.is_none() || v == self.extras.volume {
                    return;
                }
                self.extras.volume = v;
            }
            AudioMsg::Wifi(w) => {
                if w == self.extras.wifi {
                    return;
                }
                self.extras.wifi = w;
            }
            AudioMsg::Wired(w) => {
                if w == self.extras.wired {
                    return;
                }
                self.extras.wired = w;
            }
        }
        self.dirty = true;
    }

    /// The volume read again in another thread (it arrives as `AudioMsg::Volume`).
    fn read_volume_later(&mut self) {
        let tx = self.audio_sender();
        std::thread::spawn(move || {
            let _ = tx.send(AudioMsg::Volume(read_volume()));
        });
    }

    /// The menu got wider with the outputs: keep it inside the screen.
    fn fit_sound_menu(&mut self) {
        let w = chrome::sound_menu_size(&self.fonts, &self.sound_info()).0 as i32;
        let screen = self.extras.slider.as_ref().and_then(|s| self.output_rect_at(s.origin.to_f64()));
        if let (Some(s), Some(r)) = (self.extras.slider.as_mut(), screen) {
            let right = r.loc.x + r.size.w;
            if s.origin.x + w > right {
                s.origin.x = (right - w).max(r.loc.x);
            }
        }
    }

    /// Point inside the sound menu? The point relative to its content.
    pub fn volume_slider_y(&self, pos: Point<f64, Logical>) -> Option<(f32, f32)> {
        let s = self.extras.slider.as_ref()?;
        let (x, y) = ((pos.x - s.origin.x as f64) as f32, (pos.y - s.origin.y as f64) as f32);
        let (w, h) = chrome::sound_menu_size(&self.fonts, &self.sound_info());
        (x >= 0.0 && y >= 0.0 && x < w && y < h).then_some((x, y))
    }

    /// A click in the sound menu: the slider starts dragging, an output is chosen, the
    /// preferences open.
    pub fn volume_slider_press(&mut self, x: f32, y: f32) {
        match chrome::sound_menu_hit(&self.fonts, &self.sound_info(), x, y) {
            Some(chrome::SoundPart::Volume(_)) => {
                if let Some(s) = &mut self.extras.slider {
                    s.dragging = true;
                }
                self.volume_slider_drag(x, false);
            }
            Some(chrome::SoundPart::Output(k)) => {
                let Some(port) = self.extras.outputs.get(k).cloned() else { return };
                for (i, p) in self.extras.outputs.iter_mut().enumerate() {
                    p.default = i == k;
                }
                self.close_volume_slider();
                let tx = self.audio_sender();
                std::thread::spawn(move || {
                    if !audio::select(&port, Direction::Output) {
                        tracing::warn!("som: não deu para usar a saída {}", port.name);
                    }
                    let _ = tx.send(AudioMsg::Selected);
                });
            }
            Some(chrome::SoundPart::Prefs) => {
                self.close_volume_slider();
                self.spawn("glove-prefs sound");
            }
            None => {}
        }
    }

    /// The pointer over the sound menu: highlights the item under it.
    pub fn volume_slider_hover(&mut self, pos: Point<f64, Logical>) {
        let hover = self.volume_slider_y(pos).and_then(|(x, y)| chrome::sound_menu_hover(&self.fonts, &self.sound_info(), x, y));
        if let Some(s) = &mut self.extras.slider {
            if s.hover != hover {
                s.hover = hover;
                self.dirty = true;
            }
        }
    }

    /// Dragging the slider (`x` relative to the content).
    pub fn volume_slider_drag(&mut self, x: f32, done: bool) {
        let level = chrome::sound_menu_level(&self.fonts, &self.sound_info(), x);
        let Some(s) = &mut self.extras.slider else { return };
        // Não dispara um wpctl a cada movimento: no máximo a cada 40 ms (e sempre no fim).
        if done || s.last_set.elapsed() >= Duration::from_millis(40) {
            s.last_set = Instant::now();
            self.set_volume(level, false);
        } else if let Some((_, m)) = self.extras.volume {
            self.extras.volume = Some((level, m));
            self.dirty = true;
        }
    }

    // -----------------------------------------------------------------------
    // Aviso na tela
    // -----------------------------------------------------------------------

    fn show_osd(&mut self, kind: OsdKind, level: f32, muted: bool) {
        self.extras.osd = Some(Osd { kind, level, muted, shown: Instant::now(), key: None, tex: None, alpha: 1.0 });
        self.dirty = true;
        if !self.extras.osd_timer {
            self.extras.osd_timer = true;
            self.loop_handle
                .insert_source(Timer::from_duration(Duration::from_millis(50)), |_, _, data| {
                    let st = &mut data.state;
                    st.dirty = true;
                    let alive = st.extras.osd.as_ref().is_some_and(|o| o.shown.elapsed() < OSD_HOLD + OSD_FADE);
                    if alive {
                        TimeoutAction::ToDuration(Duration::from_millis(50))
                    } else {
                        st.extras.osd = None;
                        st.extras.osd_timer = false;
                        TimeoutAction::Drop
                    }
                })
                .ok();
        }
    }

    /// Scroll Lock pressed: it goes on or off, with its light and its notice.
    pub fn scroll_lock_pressed(&mut self) {
        self.extras.scroll_lock = !self.extras.scroll_lock;
        self.lock_keys_changed(self.extras.leds);
    }

    /// The lock keys changed: the lights of the keyboards follow, and the screen says which
    /// key went on or off (many keyboards have no light for them).
    pub fn lock_keys_changed(&mut self, mut leds: smithay::input::keyboard::LedState) {
        // Scroll Lock is kept here (the keyboard layouts do not switch it by themselves).
        leds.scroll = Some(self.extras.scroll_lock);
        let old = std::mem::replace(&mut self.extras.leds, leds);
        self.extras.leds_pending = Some(leds);
        // The sign of Caps Lock in the menu bar comes and goes.
        self.dirty = true;
        let changed = [(LockKey::Caps, old.caps, leds.caps), (LockKey::Num, old.num, leds.num), (LockKey::Scroll, old.scroll, leds.scroll)];
        let Some((key, on)) = changed.iter().find(|(_, a, b)| a.unwrap_or(false) != b.unwrap_or(false)).map(|(k, _, b)| (*k, b.unwrap_or(false))) else { return };
        if !self.extras.quiet_leds {
            self.show_notice(Notice::Lock(key, on));
        }
    }

    /// Puts Num Lock on or off, as its key would (the start of the session, the preference,
    /// a new layout), without the notice.
    pub fn set_num_lock(&mut self, on: bool) {
        use smithay::backend::input::KeyState;
        let keyboard = self.seat.get_keyboard().unwrap();
        if keyboard.modifier_state().num_lock == on {
            return;
        }
        self.extras.quiet_leds = true;
        let t = self.start_time.elapsed().as_millis() as u32;
        for state in [KeyState::Pressed, KeyState::Released] {
            let serial = smithay::utils::SERIAL_COUNTER.next_serial();
            // 69 = KEY_NUMLOCK (+8 for xkb).
            keyboard.input::<(), _>(self, 77u32.into(), state, serial, t, |_, _, _| smithay::input::keyboard::FilterResult::Forward);
        }
        self.extras.quiet_leds = false;
    }

    /// The keyboard layout changed: the notice lists the layouts of the Input Menu with the
    /// new one chosen (as the input source switcher does).
    pub fn layout_notice(&mut self) {
        let k = &self.config.keyboard;
        let cur = glove_config::layout_id(&k.layout, &k.variant);
        let mut ids = k.input_menu.clone();
        if !ids.contains(&cur) {
            ids = vec![cur.clone()];
        }
        let rows = ids
            .iter()
            .map(|id| {
                let (l, v) = glove_config::split_layout(id);
                (glove_config::layout_badge(l, v), glove_config::tr_dyn(&glove_config::nome_layout(id)))
            })
            .collect();
        let at = ids.iter().position(|id| *id == cur).unwrap_or(0);
        self.show_notice(Notice::Layout(rows, at));
    }

    /// Shows a notice in the middle of the screen: it comes in, stays a moment and goes.
    /// A notice that answers a key the person pressed: shown whatever the preference of
    /// the lock keys' notices.
    pub fn show_text_notice(&mut self, text: String) {
        self.show_notice(Notice::Text(text));
    }

    fn show_notice(&mut self, what: Notice) {
        if (!self.config.keyboard.lock_notice && !matches!(what, Notice::Text(_))) || self.ending_screen_shown() {
            return;
        }
        // Another key while one is showing: the new notice starts as clear as the old one was.
        let from = self.extras.key_osd.as_ref().map(|o| key_osd_alpha(o.shown.elapsed(), o.from)).unwrap_or(0.0);
        self.extras.key_osd = Some(KeyOsd { what, shown: Instant::now(), from, frames: 0, last: Duration::ZERO, worst_gap: Duration::ZERO, painted: None, tex: None, size: (0, 0), alpha: from });
        self.dirty = true;
        if !self.extras.key_osd_timer {
            self.extras.key_osd_timer = true;
            self.loop_handle
                .insert_source(Timer::from_duration(Duration::from_millis(8)), |_, _, data| {
                    let st = &mut data.state;
                    let Some(o) = &st.extras.key_osd else {
                        st.extras.key_osd_timer = false;
                        return TimeoutAction::Drop;
                    };
                    let t = o.shown.elapsed();
                    st.dirty = true;
                    if t >= KEY_OSD_HOLD + KEY_OSD_OUT {
                        if std::env::var_os("GLOVE_PROF").is_some() {
                            eprintln!("glove: lock key notice shown {} ms, {} frames, worst gap while moving {:.1} ms", t.as_millis(), o.frames, o.worst_gap.as_secs_f32() * 1000.0);
                        }
                        st.extras.key_osd = None;
                        st.extras.key_osd_timer = false;
                        TimeoutAction::Drop
                    } else if t >= KEY_OSD_HOLD || t < KEY_OSD_IN {
                        // Coming or going: one step a frame.
                        TimeoutAction::ToDuration(Duration::from_millis(8))
                    } else {
                        // Still: nothing to draw until the fade begins.
                        TimeoutAction::ToDuration(KEY_OSD_HOLD - t)
                    }
                })
                .ok();
        }
    }

    /// Where the lock key notice goes: the middle of the main screen, below the centre — the
    /// password of the locked screen and the people of the login screen stay in sight.
    pub fn key_osd_pos(&self) -> Option<Point<i32, Logical>> {
        let o = self.extras.key_osd.as_ref()?;
        let (w, h) = self.output_size();
        Some(((w - o.size.0) / 2, h * 78 / 100 - o.size.1 / 2).into())
    }

    fn prepare_key_osd(&mut self, sc: f32, tgen: u64) {
        let Some(o) = &mut self.extras.key_osd else { return };
        let t = o.shown.elapsed();
        let moving = t < KEY_OSD_IN || (t >= KEY_OSD_HOLD && o.last >= KEY_OSD_HOLD);
        if moving && o.frames > 0 {
            o.worst_gap = o.worst_gap.max(t.saturating_sub(o.last));
        }
        o.frames += 1;
        o.last = t;
        o.alpha = key_osd_alpha(t, o.from);
        // Painted once; coming and going are the GPU's (the same picture, more or less clear).
        let key = (tgen, (sc * 100.0) as u32);
        if o.painted != Some(key) {
            let t0 = Instant::now();
            match &o.what {
                Notice::Lock(k, on) => {
                    let word = if *on { tr!("LIGADO") } else { tr!("DESLIGADO") };
                    let (w, h) = chrome::lock_osd_size(&self.fonts, *k, &word);
                    o.size = (w as i32, h as i32);
                    o.tex = chrome::lock_osd(&self.fonts, *k, &word, sc).map(to_tex);
                }
                Notice::Text(text) => {
                    let (w, h) = chrome::text_osd_size(&self.fonts, text);
                    o.size = (w as i32, h as i32);
                    o.tex = chrome::text_osd(&self.fonts, text, sc).map(to_tex);
                }
                Notice::Layout(rows, at) => {
                    let (w, h) = chrome::layout_osd_size(&self.fonts, rows);
                    o.size = (w as i32, h as i32);
                    o.tex = chrome::layout_osd(&self.fonts, rows, *at, sc).map(to_tex);
                }
            }
            if std::env::var_os("GLOVE_PROF").is_some() {
                eprintln!("glove: lock key notice painted in {:.2} ms", t0.elapsed().as_secs_f32() * 1000.0);
            }
            o.painted = Some(key);
        }
    }

    /// Posição do aviso (canto de cima, em coordenadas lógicas).
    pub fn osd_pos(&self) -> Point<i32, Logical> {
        let (w, h) = self.output_size();
        let s = chrome::OSD_SIZE as i32;
        ((w - s) / 2, (h - s) / 2 + h / 6).into()
    }

    pub fn prepare_extras(&mut self) {
        let sc_c = self.scale() as f32;
        self.prepare_control(sc_c, self.theme_gen);
        let sc = self.scale() as f32;
        let tgen = self.theme_gen;
        self.prepare_key_osd(sc, tgen);
        if let Some(o) = &mut self.extras.osd {
            let t = o.shown.elapsed();
            let fading = t >= OSD_HOLD;
            o.alpha = if fading { (1.0 - (t - OSD_HOLD).as_secs_f32() / OSD_FADE.as_secs_f32()).clamp(0.0, 1.0) } else { 1.0 };
            // Painted once per level; the fade is the GPU's (it used to be painted again in
            // ten steps, at the timer's 20 frames per second).
            let key = ((o.level * 1000.0) as u32, o.muted, tgen);
            if o.key != Some(key) {
                o.tex = chrome::osd(o.kind, o.level, o.muted, 1.0, sc).map(to_tex);
                o.key = Some(key);
            }
            if fading && o.alpha > 0.0 {
                self.dirty = true;
            }
        }
        if self.extras.slider.is_some() {
            let info = self.sound_info();
            if let Some(s) = &mut self.extras.slider {
                let key = (format!("{info:?}"), s.hover, tgen);
                if s.key.as_ref() != Some(&key) {
                    s.tex = chrome::sound_menu(&self.fonts, &self.theme, &info, s.hover, sc).map(to_tex);
                    s.key = Some(key);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn bateria() {
        // A leitura e a estimativa têm testes no glove-power; aqui, só o texto.
        assert!(format_left(125 * 60).contains("2:05"));
        assert!(format_until_full(70 * 60 + 10).contains("1:10"));
        let w = format_watts(8.46);
        assert!(w == "8,5" || w == "8.5", "{w}");
    }

    #[test]
    fn resolucoes() {
        let m: Vec<String> = ["1920x1080@60", "1920x1080@144", "1280x720@60", "2560x1440@60"].iter().map(|s| s.to_string()).collect();
        let d = distinct_modes(&m);
        assert_eq!(d.iter().map(|x| x.3.as_str()).collect::<Vec<_>>(), ["2560x1440@60", "1920x1080@144", "1280x720@60"]);
    }
}

/// Contas de pessoas (uid de 1000 a 59999, com shell): (uid, login, nome).
pub fn human_users() -> Vec<(u32, String, String)> {
    let text = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    parse_passwd(&text)
}

pub fn parse_passwd(text: &str) -> Vec<(u32, String, String)> {
    let mut v: Vec<(u32, String, String)> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            let uid: u32 = f.get(2)?.parse().ok()?;
            let shell = f.get(6).copied().unwrap_or("");
            if !(1000..60000).contains(&uid) || shell.ends_with("nologin") || shell.ends_with("false") {
                return None;
            }
            let login = f[0].to_string();
            let real = f.get(4).and_then(|g| g.split(',').next()).filter(|n| !n.trim().is_empty()).map(|n| n.trim().to_string()).unwrap_or_else(|| login.clone());
            Some((uid, login, real))
        })
        .collect();
    v.sort_by_key(|u| u.2.to_lowercase());
    v
}

/// Sessões abertas em consoles: (uid, número do console).
fn list_sessions() -> Vec<(u32, u32)> {
    let out = glove_config::comando::output_within(std::process::Command::new("loginctl").args(["list-sessions", "--no-legend"]), Duration::from_secs(3)).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    parse_sessions(&out)
}

pub fn parse_sessions(text: &str) -> Vec<(u32, u32)> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let uid: u32 = f.get(1)?.parse().ok()?;
            let vt: u32 = f.iter().find_map(|w| w.strip_prefix("tty").and_then(|n| n.parse().ok()))?;
            Some((uid, vt))
        })
        .collect()
}

#[cfg(test)]
mod usuarios_tests {
    #[test]
    fn contas_e_sessoes() {
        let p = "root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000:Ana Souza,,,:/home/ana:/bin/bash\nsrv:x:1001:1001::/srv:/usr/sbin/nologin\nbia:x:1002:1002::/home/bia:/bin/zsh\n";
        let u = super::parse_passwd(p);
        assert_eq!(u, vec![(1000, "ana".into(), "Ana Souza".into()), (1002, "bia".into(), "bia".into())]);
        let s = "      2 1000 ana  seat0 tty2 active no -\n      5 1002 bia  seat0 tty3 online yes 5min\n     c1  120 gdm  seat0 tty1 active no -\n";
        assert_eq!(super::parse_sessions(s), vec![(1000, 2), (1002, 3), (120, 1)]);
    }
}

#[cfg(test)]
mod kbd_tests {
    #[test]
    fn luz_do_teclado_em_passos() {
        // Chromebook (0 a 100): 10 em 10, sem passar do máximo nem do zero.
        assert_eq!(super::kbd_light_next(50, 100, true), 60);
        assert_eq!(super::kbd_light_next(95, 100, true), 100);
        assert_eq!(super::kbd_light_next(5, 100, false), 0);
        // Poucos níveis (0 a 3): um por aperto.
        assert_eq!(super::kbd_light_next(1, 3, true), 2);
        assert_eq!(super::kbd_light_next(0, 3, false), 0);
    }
}

#[cfg(test)]
mod key_osd_tests {
    use super::*;

    #[test]
    fn the_lock_key_notice_comes_and_goes_smoothly() {
        let ms = Duration::from_millis;
        assert_eq!(key_osd_alpha(ms(0), 0.0), 0.0);
        let mid = key_osd_alpha(KEY_OSD_IN / 2, 0.0);
        assert!(mid > 0.3 && mid < 0.7, "{mid}");
        assert_eq!(key_osd_alpha(KEY_OSD_IN, 0.0), 1.0);
        assert_eq!(key_osd_alpha(KEY_OSD_HOLD - ms(1), 0.0), 1.0);
        let out = key_osd_alpha(KEY_OSD_HOLD + KEY_OSD_OUT / 2, 0.0);
        assert!(out > 0.3 && out < 0.7, "{out}");
        assert_eq!(key_osd_alpha(KEY_OSD_HOLD + KEY_OSD_OUT, 0.0), 0.0);
        // A second key while the first shows never jumps back to nothing.
        assert_eq!(key_osd_alpha(ms(0), 0.8), 0.8);
        // No step of the way in or out is a jump.
        let mut last = 0.0;
        for i in 0..=(KEY_OSD_HOLD + KEY_OSD_OUT).as_millis() as u64 / 8 {
            let a = key_osd_alpha(ms(i * 8), 0.0);
            assert!((a - last).abs() < 0.12, "jump at {} ms: {last} -> {a}", i * 8);
            last = a;
        }
    }
}
