//! Tela apagada por inatividade, bloqueio de tela com senha (PAM) e tampa do notebook.
//!
//! - Parado por `energy.screen_off_minutes`: a tela apaga (DPMS na sessão própria;
//!   dentro de outro desktop, só fica preta) e, com `require_password`, bloqueia.
//! - Bloqueado: só o papel de parede e o painel de desbloqueio aparecem; nenhum app
//!   recebe teclado ou mouse. A senha é conferida pelo PAM numa thread à parte.
//! - Tampa fechada: apaga e bloqueia; aberta: acende. Com monitor externo, só a tela
//!   embutida desliga; se o externo sair com a tampa fechada, apaga e bloqueia.
//! - Repouso ou hibernação do sistema, peça quem pedir (tampa pelo logind, botão de
//!   energia, bateria no fim, `systemctl`): bloqueia antes (`watch_sleep`).

use glove_config::tr;
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    time::{Duration, Instant},
};

use glove_paint::chrome;
use smithay::reexports::calloop::{
    channel::{channel, Event as ChannelEvent},
    timer::{TimeoutAction, Timer},
};

use crate::{
    shell::{to_tex, Tex},
    state::Glove,
};

#[path = "lock_finger.rs"]
mod finger;
pub use finger::LockHit;

/// Balanço do painel quando a senha está errada.
const SHAKE: Duration = Duration::from_millis(500);

pub struct Lock {
    password: String,
    /// Conferindo a senha (o PAM pode demorar alguns segundos quando ela está errada).
    pub busy: bool,
    pub message: Option<String>,
    shake_since: Option<Instant>,
    /// What the mouse is pressing.
    pub pressed: Option<LockHit>,
    since: Instant,
    /// The fingerprint, when this account has one enrolled.
    finger: Option<finger::LockFinger>,
    pub name: String,
    key: Option<(usize, Option<String>, bool, bool, bool, i32, u64)>,
    pub tex: Option<Tex>,
    /// The Modern look (as on the Mac of today): the blurred wallpaper, the clock on top
    /// and the photo, the name and the password floating under it.
    pub modern: bool,
    login: String,
    photo: Option<glove_paint::Pixmap>,
    /// The blurred wallpaper of each monitor (small: the GPU enlarges it to the monitor)
    /// and its size.
    pub bg: std::collections::HashMap<String, (Tex, (i32, i32))>,
    /// The monitor with the panel (the one with the mouse) and, while it goes to another,
    /// the one it left and since when.
    area: Option<smithay::utils::Rectangle<i32, smithay::utils::Logical>>,
    moving: Option<(smithay::utils::Rectangle<i32, smithay::utils::Logical>, Instant)>,
    /// The clock and the time it shows.
    pub clock: Option<(String, Tex)>,
}

impl Lock {
    /// Deslocamento horizontal do balanço (lógico).
    pub fn shake_offset(&self) -> i32 {
        let Some(t) = self.shake_since else { return 0 };
        let e = t.elapsed().as_secs_f32();
        if e >= SHAKE.as_secs_f32() {
            return 0;
        }
        let damp = 1.0 - e / SHAKE.as_secs_f32();
        ((e * 40.0).sin() * 14.0 * damp).round() as i32
    }
}

/// The photo of the user: the one of the accounts (AccountsService, or the shared
/// folder of FreeBSD), or ~/.face.
pub(crate) fn user_photo(login: &str) -> Option<glove_paint::Pixmap> {
    let face = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".face"));
    [Some(std::path::PathBuf::from("/var/lib/AccountsService/icons").join(login)), Some(std::path::Path::new(glove_config::FACES_DIR).join(login)), face].into_iter().flatten().find_map(|p| glove_paint::image::decode(&p).ok())
}

/// Hands ~/.face to AccountsService when it has no photo for the user, or an older one.
/// The login screen runs as another user and reads only the photos of AccountsService
/// (the home is usually closed to others): without this, the lock screen shows the photo
/// and the login screen does not.
pub(crate) fn share_photo() {
    // FreeBSD: no AccountsService; the Accounts pane writes the shared copy.
    if cfg!(target_os = "freebsd") {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return };
    let face = home.join(".face");
    let Ok(fm) = std::fs::metadata(&face) else { return };
    let uid = unsafe { libc::getuid() };
    let Some(login) = std::env::var("USER").ok().filter(|s| !s.is_empty()) else { return };
    let icon = std::path::PathBuf::from("/var/lib/AccountsService/icons").join(&login);
    let newer = match std::fs::metadata(&icon) {
        Ok(im) => fm.modified().ok() > im.modified().ok(),
        Err(_) => true,
    };
    if !newer || glove_paint::image::decode(&face).is_err() {
        return;
    }
    let path = format!("/org/freedesktop/Accounts/User{uid}");
    let face = face.to_string_lossy().into_owned();
    match std::process::Command::new("busctl").args(["call", "org.freedesktop.Accounts", &path, "org.freedesktop.Accounts.User", "SetIconFile", "s", &face]).output() {
        Ok(o) if o.status.success() => tracing::info!("foto: ~/.face entregue ao AccountsService"),
        Ok(o) => tracing::warn!("foto: o AccountsService recusou ~/.face: {}", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => tracing::warn!("foto: busctl: {e}"),
    }
}

/// O que o logind avisa sobre repouso e hibernação (`watch_sleep`).
/// Takes the lid over from logind (a "block" lock on `handle-lid-switch`, as desktops do) and
/// tells whether it is closed now. Without logind: (None, false), and logind (if any) keeps it.
pub fn take_lid() -> (Option<zbus::zvariant::OwnedFd>, bool) {
    let run = || -> zbus::Result<(Option<zbus::zvariant::OwnedFd>, bool)> {
        let conn = zbus::blocking::Connection::system()?;
        let logind = zbus::blocking::Proxy::new(&conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")?;
        let closed: bool = logind.get_property("LidClosed").unwrap_or(false);
        let hold = logind
            .call("Inhibit", &("handle-lid-switch", "Glove", "Glove decide o que fechar a tampa faz", "block"))
            .map_err(|e| tracing::warn!("tampa: fica com o logind ({e})"))
            .ok();
        Ok((hold, closed))
    };
    let (hold, closed) = run().unwrap_or_else(|e| {
        tracing::warn!("tampa: sem o logind ({e})");
        (None, false)
    });
    tracing::info!("tampa {} na partida{}", if closed { "fechada" } else { "aberta" }, if hold.is_some() { "; o Glove cuida dela" } else { "" });
    (hold, closed)
}

/// What logind is set to do when the lid closes with no external monitor (`HandleLidSwitch`,
/// or `HandleLidSwitchExternalPower` on the power cable when it is set).
fn lid_action(on_battery: bool) -> String {
    let read = || -> zbus::Result<String> {
        let conn = zbus::blocking::Connection::system()?;
        let logind = zbus::blocking::Proxy::new(&conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")?;
        let base: String = logind.get_property("HandleLidSwitch")?;
        if !on_battery {
            if let Ok(ext) = logind.get_property::<String>("HandleLidSwitchExternalPower") {
                if !ext.is_empty() {
                    return Ok(ext);
                }
            }
        }
        Ok(base)
    };
    read().unwrap_or_else(|_| "suspend".into())
}

pub enum SleepEvent {
    /// O pedido de espera foi aceito (na partida e a cada volta do repouso).
    Hold(Option<zbus::zvariant::OwnedFd>),
    /// O sistema vai suspender ou hibernar.
    Going,
    /// O sistema voltou.
    Woke,
}

/// The panel going to the monitor with the mouse.
const LOCK_MOVE: Duration = Duration::from_millis(420);

/// Quanto o sistema espera o quadro do bloqueio ir para a tela antes de suspender.
const SLEEP_HOLD: Duration = Duration::from_millis(300);
/// Repouso pelo menu: quanto a tela de bloqueio fica à vista antes de o monitor apagar.
const SLEEP_SHOW_LOCK: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Idle {
    pub last_input: Option<Instant>,
    timer: bool,
    /// A tela está apagada.
    pub screen_off: bool,
    /// Já pediu o repouso nesta parada (só pede de novo depois de uma entrada).
    slept: bool,
    /// Já pediu para sair da sessão nesta parada (Segurança).
    logout_asked: bool,
}

/// Teclas que o painel de desbloqueio entende.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LockKey {
    Char(char),
    Backspace,
    Enter,
    Escape,
}

impl Glove {
    // -----------------------------------------------------------------------
    // Inatividade e tela apagada
    // -----------------------------------------------------------------------

    /// Começa a contar o tempo parado (uma vez, na partida).
    pub fn start_idle_timer(&mut self) {
        self.idle.last_input = Some(Instant::now());
        if self.idle.timer {
            return;
        }
        self.idle.timer = true;
        let first = self.idle_timeouts().0.unwrap_or(Duration::from_secs(600));
        self.loop_handle
            .insert_source(Timer::from_duration(first), |_, _, data| TimeoutAction::ToDuration(data.state.idle_check()))
            .ok();
    }

    /// (apagar a tela, repouso) para a fonte de energia atual; None = nunca.
    fn idle_timeouts(&self) -> (Option<Duration>, Option<Duration>) {
        let on_battery = self.extras.battery.as_ref().is_some_and(|b| !b.on_ac);
        let (screen, sleep) = self.config.energy.timeouts(on_battery);
        let d = |m: u32| (m > 0).then(|| Duration::from_secs(m as u64 * 60));
        (d(screen), d(sleep))
    }

    /// Confere o tempo parado e devolve quando conferir de novo (um acordar por
    /// período, não a cada segundo).
    fn idle_check(&mut self) -> Duration {
        // Um app visível pede a tela acesa (um vídeo, uma cena de jogo): conta como uso.
        if self.idle_inhibited() {
            self.idle.last_input = Some(Instant::now());
            return Duration::from_secs(60);
        }
        let (screen, sleep) = self.idle_timeouts();
        let idle = self.idle.last_input.map(|t| t.elapsed()).unwrap_or_default();
        let mut next = Duration::from_secs(60);
        // Protetor de tela antes de apagar (se vier antes do apagar).
        let saver = self.config.saver.minutes;
        if saver > 0 && !self.greeter {
            let timeout = Duration::from_secs(saver as u64 * 60);
            if idle >= timeout {
                if self.saver.is_none() && !self.idle.screen_off && screen.is_none_or(|s| timeout < s) {
                    self.start_saver(None, false);
                }
            } else {
                next = next.min(timeout - idle);
            }
        }
        if let Some(timeout) = screen {
            if idle >= timeout {
                if !self.idle.screen_off {
                    tracing::info!("parado há {} min: apagando a tela", timeout.as_secs() / 60);
                    self.screen_off();
                }
            } else {
                next = next.min(timeout - idle);
            }
        }
        if let Some(timeout) = sleep {
            if idle >= timeout {
                // A tela de login e as sessões aninhadas não põem o computador para dormir.
                if !self.idle.slept && !self.greeter && !self.nested {
                    tracing::info!("parado há {} min: repouso", timeout.as_secs() / 60);
                    self.idle.slept = true;
                    self.sleep();
                }
            } else {
                next = next.min(timeout - idle);
            }
        }
        // Segurança: sair da sessão depois de tanto tempo parado (o glove-logout mostra
        // o aviso com a contagem; mexer no mouse cancela).
        let lm = self.config.security.logout_minutes;
        if lm > 0 && !self.greeter {
            let timeout = Duration::from_secs(lm as u64 * 60);
            if idle >= timeout {
                if !self.idle.logout_asked {
                    tracing::info!("parado há {lm} min: encerrando a sessão");
                    self.idle.logout_asked = true;
                    self.spawn(if self.nested { "glove-logout quit" } else { "glove-logout logout" });
                }
            } else {
                next = next.min(timeout - idle);
            }
        }
        next.max(Duration::from_secs(1))
    }

/// O teste `idle MIN`: como se ninguém mexesse há MIN minutos.
    pub fn debug_idle(&mut self, min: u64) {
        self.idle.last_input = Instant::now().checked_sub(Duration::from_secs(min * 60));
        let _ = self.idle_check();
        tracing::info!("idle: tela acesa pedida = {}, protetor = {}, tela apagada = {}", self.idle_inhibited(), self.saver.is_some(), self.idle.screen_off);
    }

        pub fn screen_off(&mut self) {
        // Tela apagada: o protetor para de desenhar.
        self.saver = None;
        if self.config.energy.require_password {
            self.lock_screen();
        }
        self.close_menu();
        self.idle.screen_off = true;
        self.dirty = true;
    }

    /// Qualquer entrada: marca a hora e acende a tela. Devolve verdadeiro se a
    /// tela estava apagada (o evento só acorda, não vai adiante).
    pub fn note_input(&mut self) -> bool {
        self.idle.last_input = Some(Instant::now());
        self.idle.slept = false;
        self.idle.logout_asked = false;
        // Qualquer entrada tira o protetor (e só serve para isso).
        if self.stop_saver() {
            return true;
        }
        if self.idle.screen_off {
            self.idle.screen_off = false;
            self.dirty = true;
            return true;
        }
        false
    }

    /// Notebook lid. With an external monitor only the built-in screen turns off and on.
    /// Without one, closing it does what logind would do (its HandleLidSwitch), locking first;
    /// opening it lights the screen.
    pub fn lid(&mut self, closed: bool) {
        let was = std::mem::replace(&mut self.lid_closed, closed);
        // The state it already had (libinput tells it when the device shows up): nothing to do.
        if was == closed {
            return;
        }
        tracing::info!("tampa {}", if closed { "fechada" } else { "aberta" });
        if self.nested {
            if closed {
                self.screen_off();
            } else {
                self.note_input();
            }
            return;
        }
        let any = self.space.outputs().any(|o| o.name() != crate::virtual_head::NAME);
        let external = crate::virtual_head::external_monitor(self.space.outputs().map(|o| o.name()));
        // With an external monitor (or before the screens are set up): only the built-in one.
        if external || !any {
            self.reconfigure_outputs = true;
            self.note_input();
            return;
        }
        if closed {
            self.lid_alone();
        } else {
            self.note_input();
        }
    }

    /// The lid is closed and no external monitor is left: what logind is set to do.
    pub fn lid_alone(&mut self) {
        if self.lid_hold.is_none() {
            // logind decides (and Glove only turns the screen off and locks).
            self.screen_off();
            return;
        }
        let on_battery = self.extras.battery.as_ref().is_some_and(|b| !b.on_ac);
        let action = lid_action(on_battery);
        tracing::info!("tampa fechada sem monitor externo: {action}");
        match action.as_str() {
            "suspend" | "hibernate" | "hybrid-sleep" | "suspend-then-hibernate" | "poweroff" | "halt" if !self.nested => self.sleep_as(&action),
            _ => self.screen_off(),
        }
    }

    /// Acompanha o repouso e a hibernação do sistema (sinal `PrepareForSleep` do logind),
    /// para bloquear antes mesmo quando não foi o Glove que pediu: fechar a tampa (quem
    /// suspende é o logind), o botão de energia, a bateria no fim, `systemctl hibernate`.
    /// O Glove segura o repouso por um instante (`Inhibit` com atraso) para o bloqueio
    /// já estar na tela: ao voltar, a mesa não aparece nem por um quadro.
    pub fn watch_sleep(&mut self) {
        let (tx, rx) = channel::<SleepEvent>();
        let _ = self.loop_handle.insert_source(rx, |ev, _, data| {
            if let ChannelEvent::Msg(ev) = ev {
                data.state.sleep_event(ev);
            }
        });
        // Booted by the Glove Init: there is no logind to ask (the sleep the Glove asks for
        // still locks first; see sleep_as).
        if std::path::Path::new("/run/glove/init").exists() {
            return;
        }
        std::thread::spawn(move || {
            let run = || -> zbus::Result<()> {
                let conn = zbus::blocking::Connection::system()?;
                let logind = zbus::blocking::Proxy::new(&conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")?;
                let hold = || -> Option<zbus::zvariant::OwnedFd> {
                    logind
                        .call("Inhibit", &("sleep", "Glove", "Bloquear a tela antes do repouso", "delay"))
                        .map_err(|e| tracing::warn!("repouso: o sistema não vai esperar o bloqueio ({e})"))
                        .ok()
                };
                let signals = logind.receive_signal("PrepareForSleep")?;
                tracing::info!("repouso: acompanhando o logind");
                // At login a sleep may still be on its way (logind refuses the wait while it
                // runs): asked again a few times.
                let mut fd = hold();
                for _ in 0..10 {
                    if fd.is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    fd = hold();
                }
                let _ = tx.send(SleepEvent::Hold(fd));
                for msg in signals {
                    let Ok(going) = msg.body().deserialize::<bool>() else { continue };
                    if going {
                        let _ = tx.send(SleepEvent::Going);
                    } else {
                        let _ = tx.send(SleepEvent::Woke);
                        let _ = tx.send(SleepEvent::Hold(hold()));
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                tracing::warn!("repouso: sem o aviso do logind, o bloqueio só vale para o repouso pedido pelo Glove ({e})");
            }
        });
    }

    pub fn sleep_event(&mut self, ev: SleepEvent) {
        match ev {
            SleepEvent::Hold(fd) => self.sleep_hold = fd,
            SleepEvent::Going => {
                tracing::info!("o sistema vai suspender ou hibernar");
                self.finger_sleep(true);
                if self.config.energy.require_password && !self.greeter {
                    self.saver = None;
                    self.lock_screen();
                    // O sistema espera o quadro do bloqueio ir para a tela.
                    self.loop_handle
                        .insert_source(Timer::from_duration(SLEEP_HOLD), |_, _, data| {
                            data.state.sleep_hold = None;
                            TimeoutAction::Drop
                        })
                        .ok();
                } else {
                    self.sleep_hold = None;
                }
            }
            SleepEvent::Woke => {
                tracing::info!("o sistema voltou do repouso");
                self.finger_sleep(false);
                // O tempo parado conta de novo a partir de agora; com a tampa aberta, a
                // tela acende (para o painel da senha aparecer).
                if self.lid_closed {
                    self.idle.last_input = Some(Instant::now());
                    self.idle.slept = false;
                } else {
                    self.note_input();
                }
                self.dirty = true;
            }
        }
    }

    /// Repouso (menu principal ou repouso por inatividade): bloqueia (se pedido) e mostra a
    /// tela de bloqueio por um instante, apaga o monitor e só então pede ao sistema para
    /// suspender. Se o sistema não suspender (máquina sem suporte, algo segurando o
    /// repouso), o monitor fica apagado e a sessão bloqueada do mesmo jeito; antes, a tela
    /// ficava acesa com a mesa ou o painel de senha.
    pub fn sleep(&mut self) {
        self.sleep_as("suspend");
    }

    /// Like `sleep`, with the systemctl verb (`suspend`, `hibernate`, `suspend-then-hibernate`…).
    pub fn sleep_as(&mut self, verb: &str) {
        let verb = verb.to_string();
        if self.config.energy.require_password {
            self.lock_screen();
        }
        self.close_menu();
        self.dirty = true;
        self.loop_handle
            .insert_source(Timer::from_duration(SLEEP_SHOW_LOCK), move |_, _, data| {
                let verb = verb.clone();
                data.state.screen_off();
                // Dentro de outro desktop, quem põe o computador para dormir é ele.
                if data.state.nested {
                    tracing::info!("repouso: dentro de outro desktop, só bloqueia e apaga");
                    return TimeoutAction::Drop;
                }
                // Um instante para o monitor apagar antes de o sistema dormir.
                data.state
                    .loop_handle
                    .insert_source(Timer::from_duration(Duration::from_millis(500)), move |_, _, _| {
                        let verb = verb.clone();
                        std::thread::spawn(move || match glove_config::power_command(&verb).output() {
                            Ok(o) if o.status.success() => {}
                            Ok(o) => tracing::warn!("repouso: o sistema não suspendeu ({})", String::from_utf8_lossy(&o.stderr).trim()),
                            Err(e) => tracing::warn!("repouso: sem o systemctl ({e})"),
                        });
                        TimeoutAction::Drop
                    })
                    .ok();
                TimeoutAction::Drop
            })
            .ok();
    }

    // -----------------------------------------------------------------------
    // Bloqueio
    // -----------------------------------------------------------------------

    pub fn locked(&self) -> bool {
        self.lock.is_some()
    }

    pub fn lock_screen(&mut self) {
        // A tela de login não bloqueia (não há sessão para proteger).
        if self.lock.is_some() || self.greeter {
            return;
        }
        tracing::info!("tela bloqueada");
        self.close_menu();
        self.win_switcher = None;
        self.switcher = None;
        self.close_force_quit();
        self.close_volume_slider();
        self.close_control();
        // Nenhum app fica com o teclado enquanto está bloqueado.
        self.focus_window(None);
        let name = crate::shell::user_full_name();
        let login = glove_config::login_wallpaper::current_login().unwrap_or_default();
        // The photo: the one of the accounts (AccountsService), or ~/.face.
        let photo = user_photo(&login);
        let modern = self.screen_theme.modern;
        self.lock = Some(Lock { password: String::new(), busy: false, message: None, shake_since: None, pressed: None, since: Instant::now(), finger: None, name, key: None, tex: None, modern, login, photo, bg: std::collections::HashMap::new(), clock: None, area: None, moving: None });
        self.dirty = true;
        self.finger_look();
        // Pisca o cursor e anima balanço/giratório só enquanto bloqueado.
        self.loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(100)), |_, _, data| {
                let st = &mut data.state;
                let Some(l) = &st.lock else { return TimeoutAction::Drop };
                let animating = l.busy || l.shake_since.is_some_and(|t| t.elapsed() < SHAKE);
                let wait = Duration::from_millis(if animating { 33 } else { 530 });
                // The drawing of the finger asks for its own frames.
                let wait = l.finger_wake().map_or(wait, |d| d.min(wait));
                st.dirty = true;
                TimeoutAction::ToDuration(wait)
            })
            .ok();
    }

    fn unlock(&mut self) {
        // The finger and the password may arrive together.
        if self.lock.is_none() {
            return;
        }
        tracing::info!("tela desbloqueada");
        self.lock = None;
        self.focus_topmost(None);
        self.dirty = true;
    }

    pub fn lock_key(&mut self, k: LockKey) {
        let Some(l) = &mut self.lock else { return };
        if l.busy {
            return;
        }
        match k {
            LockKey::Char(c) if !c.is_control() && l.password.len() < 256 => {
                if l.finger_showing() {
                    l.finger_typing(true);
                }
                l.password.push(c);
                l.message = None;
            }
            LockKey::Backspace => {
                l.password.pop();
            }
            LockKey::Escape => {
                // Nothing typed: back to the finger.
                if l.password.is_empty() {
                    l.finger_typing(false);
                }
                l.password.clear();
                l.message = None;
            }
            LockKey::Enter => self.try_unlock(),
            _ => {}
        }
        self.dirty = true;
    }

    /// Confere a senha numa thread (o PAM bloqueia) e responde pelo laço de eventos.
    pub fn try_unlock(&mut self) {
        let Some(l) = &mut self.lock else { return };
        if l.busy || l.password.is_empty() {
            return;
        }
        l.busy = true;
        let password = std::mem::take(&mut l.password);
        let lock = l.since;
        let user = std::env::var("USER").unwrap_or_default();
        let (tx, rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let r = pam_check(&user, password);
            let _ = tx.send(r);
        });
        self.loop_handle
            .insert_source(rx, move |ev, _, data| {
                if let ChannelEvent::Msg(r) = ev {
                    let st = &mut data.state;
                    // A finger may have opened that lock in the meantime.
                    if st.lock.as_ref().is_none_or(|l| l.since != lock) {
                        return;
                    }
                    match r {
                        Ok(()) => st.unlock(),
                        Err(e) => {
                            tracing::info!("senha recusada: {e}");
                            if let Some(l) = &mut st.lock {
                                l.busy = false;
                                l.message = Some(tr!("Senha incorreta. Tente de novo.").into());
                                l.shake_since = Some(Instant::now());
                            }
                            st.dirty = true;
                        }
                    }
                }
            })
            .ok();
        self.dirty = true;
    }

    /// Monitor (lógico) onde aparece o painel de senha: o que tem o mouse,
    /// como no original; sem ele, o principal.
    pub fn lock_output_rect(&self) -> smithay::utils::Rectangle<i32, smithay::utils::Logical> {
        self.output_rect_at(self.pointer_pos)
            .or_else(|| self.primary().and_then(|o| self.space.output_geometry(o)))
            .unwrap_or_else(|| {
                let (w, h) = self.output_size();
                smithay::utils::Rectangle::from_size((w, h).into())
            })
    }

    /// Where the panel is drawn now (global points) and how opaque: while it goes to
    /// another monitor, on the way there (Modern) or fading (Classic). The clock goes along.
    pub fn lock_motion(&self) -> ((i32, i32), f32) {
        let Some(l) = &self.lock else { return ((0, 0), 1.0) };
        let (Some((antes, t)), Some(agora)) = (l.moving, l.area) else { return ((0, 0), 1.0) };
        let p = (t.elapsed().as_secs_f32() / LOCK_MOVE.as_secs_f32()).clamp(0.0, 1.0);
        let centro = |r: smithay::utils::Rectangle<i32, smithay::utils::Logical>| (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
        let (a, b) = (centro(antes), centro(agora));
        let d = ((a.0 - b.0) as f32, (a.1 - b.1) as f32);
        if l.modern {
            let k = 1.0 - (1.0 - (1.0 - p).powi(3));
            (((d.0 * k).round() as i32, (d.1 * k).round() as i32), 1.0)
        } else if p < 0.5 {
            ((d.0 as i32, d.1 as i32), 1.0 - p * 2.0)
        } else {
            ((0, 0), p * 2.0 - 1.0)
        }
    }

    /// Canto do painel (sem a sombra, em coordenadas da mesa), já com o balanço.
    pub fn lock_panel_pos(&self) -> (i32, i32) {
        let g = self.lock_output_rect();
        let (w, h) = (g.size.w, g.size.h);
        let shake = self.lock.as_ref().map(|l| l.shake_offset()).unwrap_or(0);
        if self.lock.as_ref().is_some_and(|l| l.modern) {
            // Modern: under the middle of the screen, as on the Mac.
            let pw = glove_paint::screens::LOCK_MODERN_W;
            return (g.loc.x + ((w as f32 - pw) / 2.0) as i32 + shake, g.loc.y + (h as f32 * 0.6) as i32 - 38);
        }
        (g.loc.x + ((w as f32 - chrome::LOCK_W) / 2.0) as i32 + shake, g.loc.y + ((h as f32 - chrome::LOCK_H) / 2.0 - h as f32 * 0.08) as i32)
    }

    /// Where the clock of the Modern lock goes (its corner, global points).
    pub fn lock_clock_pos(&self, w: f32) -> (i32, i32) {
        let g = self.lock_output_rect();
        (g.loc.x + ((g.size.w as f32 - w) / 2.0) as i32, g.loc.y + (g.size.h as f32 * 0.09) as i32)
    }

    /// What the point falls on in the lock screen.
    pub fn lock_hit(&self, x: f64, y: f64) -> Option<LockHit> {
        let (px, py) = self.lock_panel_pos();
        self.lock.as_ref()?.hit((x - px as f64) as f32, (y - py as f64) as f32)
    }

    pub fn lock_click(&mut self, hit: LockHit) {
        match (hit, &mut self.lock) {
            (LockHit::Unlock, _) => self.try_unlock(),
            (LockHit::UsePassword, Some(l)) => l.finger_typing(true),
            (LockHit::UseFinger, Some(l)) => {
                l.password.clear();
                l.finger_typing(false);
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub fn prepare_lock(&mut self) {
        let sc = self.scale() as f32;
        let tgen = self.theme_gen;
        let Some(l) = &mut self.lock else { return };
        l.finger_paint(&self.fonts, &self.screen_theme, sc);
        let caret = (l.since.elapsed().as_millis() / 530) % 2 == 0;
        let spin = if l.busy { (l.since.elapsed().as_millis() / 83 % 12) as i32 } else { 0 };
        let key = (l.password.chars().count(), l.message.clone(), l.busy, caret, l.pressed.is_some(), spin, tgen);
        if !l.finger_showing() && l.key.as_ref() != Some(&key) {
            let panel = if l.modern {
                glove_paint::screens::lock_modern(&self.fonts, &l.login, &l.name, l.photo.as_ref(), key.0, l.message.as_deref(), l.busy, caret, spin as f32 / 12.0, sc)
            } else {
                chrome::lock_panel(&self.fonts, &self.screen_theme, &l.name, key.0, l.message.as_deref(), l.busy, caret, l.pressed == Some(LockHit::Unlock), spin as f32 / 12.0, sc)
            };
            l.tex = panel.map(|mut c| {
                l.finger_link(&self.fonts, &self.screen_theme, &mut c);
                to_tex(c)
            });
            l.key = Some(key);
        }
        if l.modern {
            let (time, date) = glove_paint::screens::clock_now();
            if l.clock.as_ref().map(|c| &c.0) != Some(&time) {
                l.clock = glove_paint::screens::lock_clock(&self.fonts, &time, &date, sc).map(|c| (time, to_tex(c)));
            }
        }
        // The panel goes to the monitor with the mouse: sliding there (Modern) or fading out
        // here and in there (Classic).
        let alvo = self.lock_output_rect();
        let Some(l) = &mut self.lock else { return };
        if l.area != Some(alvo) {
            if let Some(antes) = l.area {
                l.moving = Some((antes, Instant::now()));
            }
            l.area = Some(alvo);
        }
        if l.moving.is_some_and(|(_, t)| t.elapsed() >= LOCK_MOVE) {
            l.moving = None;
        }
        if l.moving.is_some() {
            self.dirty = true;
        }
        // The wallpaper of every monitor, blurred and a little darker (each one with its
        // own, as on the desktop).
        let faltam: Vec<String> = self.space.outputs().map(|o| o.name()).filter(|n| !self.lock.as_ref().is_some_and(|l| l.bg.contains_key(n))).collect();
        for n in faltam {
            let dim = if self.lock.as_ref().is_some_and(|l| l.modern) { 0.15 } else { 0.05 };
            let bg = self.blurred_gpu(&n, dim).or_else(|| self.blurred_of(&n, dim).and_then(|(pm, size)| {
                let mut c = glove_paint::draw::Canvas::new(pm.width() as f32, pm.height() as f32, 1.0)?;
                c.pm = pm;
                Some((to_tex(c), size))
            }));
            if let (Some(l), Some(bg)) = (&mut self.lock, bg) {
                l.bg.insert(n, bg);
            }
        }
        let Some(l) = &mut self.lock else { return };
        if l.shake_since.is_some_and(|t| t.elapsed() >= SHAKE) {
            l.shake_since = None;
        }
    }
}

// ---------------------------------------------------------------------------
// PAM (carregado na hora com dlopen: o Glove não depende da biblioteca para compilar)
// ---------------------------------------------------------------------------

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    appdata: *mut c_void,
}

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;

/// Responde às perguntas do PAM: a senha para "sem eco"; vazio para as outras.
extern "C" fn conversation(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse, appdata: *mut c_void) -> c_int {
    if n <= 0 || n > 32 || msgs.is_null() || resp.is_null() {
        return PAM_CONV_ERR;
    }
    unsafe {
        // O PAM libera as respostas com free(): precisam vir do malloc.
        let out = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if out.is_null() {
            return PAM_BUF_ERR;
        }
        let password = &*(appdata as *const CString);
        for i in 0..n as usize {
            let m = &**msgs.add(i);
            let r = &mut *out.add(i);
            r.resp = match m.msg_style {
                PAM_PROMPT_ECHO_OFF => libc::strdup(password.as_ptr()),
                PAM_PROMPT_ECHO_ON => libc::strdup(c"".as_ptr()),
                _ => std::ptr::null_mut(),
            };
        }
        *resp = out;
    }
    PAM_SUCCESS
}

/// Serviço do PAM: o do Glove, se instalado (data/pam.d/glove), ou o de login.
fn pam_service() -> &'static CStr {
    // On the BSD base the package puts it in /usr/local/etc/pam.d (OpenPAM reads it too).
    if ["/etc/pam.d/glove", "/usr/local/etc/pam.d/glove"].iter().any(|p| std::path::Path::new(p).exists()) { c"glove" } else { c"login" }
}

/// Confere usuário e senha. A senha é apagada da memória no fim.
fn pam_check(user: &str, password: String) -> Result<(), String> {
    type Start = unsafe extern "C" fn(*const c_char, *const c_char, *const PamConv, *mut *mut c_void) -> c_int;
    type Call = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    let mut bytes = password.into_bytes();
    let secret = CString::new(bytes.clone()).map_err(|_| "senha inválida".to_string());
    bytes.iter_mut().for_each(|b| *b = 0);
    let secret = secret?;
    let user = CString::new(user).map_err(|_| "usuário inválido".to_string())?;
    let result = unsafe {
        // libpam.so.0 on Linux, libpam.so.6 on FreeBSD.
        let lib = [c"libpam.so.0", c"libpam.so.6", c"libpam.so"].iter().map(|n| libc::dlopen(n.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL)).find(|l| !l.is_null()).unwrap_or(std::ptr::null_mut());
        if lib.is_null() {
            return Err("libpam não encontrada".into());
        }
        let sym = |name: &CStr| libc::dlsym(lib, name.as_ptr());
        let (start, auth, acct, end) = (sym(c"pam_start"), sym(c"pam_authenticate"), sym(c"pam_acct_mgmt"), sym(c"pam_end"));
        if start.is_null() || auth.is_null() || acct.is_null() || end.is_null() {
            return Err("libpam incompleta".into());
        }
        let start: Start = std::mem::transmute(start);
        let auth: Call = std::mem::transmute(auth);
        let acct: Call = std::mem::transmute(acct);
        let end: Call = std::mem::transmute(end);
        let conv = PamConv { conv: conversation, appdata: &secret as *const CString as *mut c_void };
        let mut h: *mut c_void = std::ptr::null_mut();
        let mut rc = start(pam_service().as_ptr(), user.as_ptr(), &conv, &mut h);
        if rc == PAM_SUCCESS {
            rc = auth(h, 0);
            if rc == PAM_SUCCESS {
                rc = acct(h, 0);
            }
            end(h, rc);
        }
        // A biblioteca fica carregada (o PAM pode ter deixado módulos apontando para ela).
        rc
    };
    // Apaga a cópia da senha.
    let mut raw = secret.into_bytes();
    raw.iter_mut().for_each(|b| *b = 0);
    if result == PAM_SUCCESS { Ok(()) } else { Err(format!("PAM {result}")) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn senha_errada_e_recusada() {
        // Usuário que não existe: o PAM tem de recusar (e nunca aceitar).
        assert!(super::pam_check("glove-usuario-que-nao-existe", "x".into()).is_err());
    }
}
