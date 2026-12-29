//! glove-auth: o agente do polkit do Glove, a janela de senha do sistema.
//!
//! Programas que pedem permissão de administrador pelo polkit (o Discos pelo
//! udisks2, o gnome-disks, o Flatpak, o NetworkManager, o pkexec…) dependem de um
//! agente na sessão para perguntar a senha. Sem ele, o pedido é negado na hora.
//!
//!   glove-auth            o serviço: registra-se no polkit para esta sessão e fica
//!                          esperando pedidos (a sessão do Glove o inicia)
//!   glove-auth --ask    a janela de um pedido (aberta pelo serviço; os dados
//!                          vêm pelo ambiente)
//!   glove-auth --sudo     a janela de senha para os apps do Glove que rodam um
//!                          comando com o sudo (Atualização de Software, Central de
//!                          Apps…): confere a senha com o próprio sudo e, certa, a
//!                          escreve na saída para o app (glove_config::senha). O que
//!                          vai ser feito vem em GLOVE_AUTH_MESSAGE. Com
//!                          GLOVE_AUTH_SESSION, um dedo também serve: aí não há senha, e
//!                          este programa roda os comandos do app (session.rs)
//!   glove-auth --fields   um formulário de senha (a senha de uma rede Wi-Fi, trocar a
//!                          senha da conta ou do chaveiro): os campos vêm do ambiente
//!                          (glove_config::senha::Formulario) e os valores saem na
//!                          saída, um por linha. Quem pediu confere e usa.
//!
//! A senha é conferida pelo `polkit-agent-helper-1` (do próprio polkit, pelo PAM):
//! o Glove nunca vê nem guarda nada além do que é digitado na janela.

mod finger;
mod session;

use finger::Said;
use glove_config::tr;
use glove_fingerprint::draw;
use std::collections::HashMap;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glove_ui::{
    paint::{chrome::wrap_lines, draw::*, icons::{self, Icon}},
    run, App, Rect, Ui, WindowOptions,
};
use zbus::zvariant::{OwnedValue, Value};

const PATH: &str = "/org/glove/PolkitAgent";

pub fn main() {
    if std::env::args().any(|a| a == "--ask") {
        std::process::exit(ask());
    }
    if std::env::args().any(|a| a == "--sudo") {
        std::process::exit(ask_sudo());
    }
    if std::env::args().any(|a| a == "--fields") {
        std::process::exit(ask_fields());
    }
    if let Err(e) = serve() {
        eprintln!("glove-auth: {e}");
        std::process::exit(1);
    }
}

// --- o serviço -------------------------------------------------------------------

struct Agent {
    /// A janela aberta de cada pedido (pelo cookie do polkit).
    windows: Arc<Mutex<HashMap<String, Child>>>,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    /// O polkit pede a senha: abre a janela e só responde quando ela fecha
    /// (sem erro = autenticado; com erro = cancelado ou recusado).
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> zbus::fdo::Result<()> {
        let uids: Vec<u32> = identities
            .iter()
            .filter(|(kind, _)| kind == "unix-user")
            .filter_map(|(_, d)| d.get("uid").and_then(|v| v.downcast_ref::<u32>().ok()))
            .collect();
        // A própria conta, se ela puder; senão a primeira que o polkit aceita (um administrador).
        let me = unsafe { libc::getuid() };
        let uid = if uids.contains(&me) { me } else { *uids.first().ok_or_else(|| zbus::fdo::Error::Failed("ninguém pode autenticar".into()))? };
        let (user, real) = user_names(uid).ok_or_else(|| zbus::fdo::Error::Failed(format!("conta {uid} desconhecida")))?;
        let child = Command::new(window_exe())
            .arg0("glove-auth")
            .arg("--ask")
            .env("GLOVE_AUTH_MESSAGE", &message)
            .env("GLOVE_AUTH_ACTION", &action_id)
            .env("GLOVE_AUTH_USER", &user)
            .env("GLOVE_AUTH_NAME", &real)
            .env("GLOVE_AUTH_COOKIE", &cookie)
            .spawn()
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        self.windows.lock().unwrap().insert(cookie.clone(), child);
        loop {
            {
                let mut w = self.windows.lock().unwrap();
                let Some(c) = w.get_mut(&cookie) else {
                    return Err(zbus::fdo::Error::Failed("cancelado".into()));
                };
                if let Ok(Some(status)) = c.try_wait() {
                    w.remove(&cookie);
                    return if status.success() { Ok(()) } else { Err(zbus::fdo::Error::Failed("cancelado".into())) };
                }
            }
            async_io::Timer::after(Duration::from_millis(100)).await;
        }
    }

    /// O programa desistiu do pedido: fecha a janela.
    async fn cancel_authentication(&self, cookie: String) {
        if let Some(mut c) = self.windows.lock().unwrap().remove(&cookie) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// The program that opens the password window. The agent runs for the whole session, and
/// an update replaces its executable meanwhile: the path of the running one then reads
/// "/usr/bin/glove-apps (deleted)" and cannot be started, and every request failed as if the
/// password had been refused. So the window is the glove-auth installed next to it (the
/// updated one), or, without one, the running program itself (/proc/self/exe on Linux
/// still opens a replaced executable).
fn window_exe() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| "glove-auth".into());
    pick_window_exe(&exe, |p| p.exists())
}

fn pick_window_exe(exe: &std::path::Path, exists: impl Fn(&std::path::Path) -> bool) -> std::path::PathBuf {
    if let Some(next) = exe.parent().map(|d| d.join("glove-auth")).filter(|p| exists(p)) {
        return next;
    }
    if exists(exe) {
        return exe.to_path_buf();
    }
    let proc_self = std::path::Path::new("/proc/self/exe");
    if exists(proc_self) {
        return proc_self.to_path_buf();
    }
    "glove-auth".into()
}

#[cfg(test)]
mod tests {
    use super::pick_window_exe;
    use std::path::{Path, PathBuf};

    #[test]
    fn an_update_does_not_break_the_password_window() {
        // Replaced by an update: the installed glove-auth next to it.
        let gone = Path::new("/usr/bin/glove-apps (deleted)");
        assert_eq!(pick_window_exe(gone, |p| p == Path::new("/usr/bin/glove-auth")), PathBuf::from("/usr/bin/glove-auth"));
        // Neither: the running program through /proc.
        assert_eq!(pick_window_exe(gone, |p| p == Path::new("/proc/self/exe")), PathBuf::from("/proc/self/exe"));
        // Nothing at all: by name, from the PATH.
        assert_eq!(pick_window_exe(gone, |_| false), PathBuf::from("glove-auth"));
    }
}

/// (login, nome completo) da conta.
fn user_names(uid: u32) -> Option<(String, String)> {
    unsafe {
        let pw = libc::getpwuid(uid);
        if pw.is_null() {
            return None;
        }
        let name = std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned();
        let gecos = if (*pw).pw_gecos.is_null() { String::new() } else { std::ffi::CStr::from_ptr((*pw).pw_gecos).to_string_lossy().into_owned() };
        let real = gecos.split(',').next().unwrap_or("").trim().to_string();
        Some((name.clone(), if real.is_empty() { name } else { real }))
    }
}

/// A sessão do logind deste processo (o polkit registra o agente por sessão).
fn session_id(conn: &zbus::blocking::Connection) -> zbus::Result<String> {
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        if !id.is_empty() {
            return Ok(id);
        }
    }
    let manager = zbus::blocking::Proxy::new(conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")?;
    let path: zbus::zvariant::OwnedObjectPath = manager.call("GetSessionByPID", &(std::process::id()))?;
    let session = zbus::blocking::Proxy::new(conn, "org.freedesktop.login1", path, "org.freedesktop.login1.Session")?;
    session.get_property::<String>("Id")
}

fn serve() -> zbus::Result<()> {
    let conn = zbus::blocking::connection::Builder::system()?.serve_at(PATH, Agent { windows: Arc::default() })?.build()?;
    let session = session_id(&conn)?;
    let subject: (&str, HashMap<&str, Value>) = ("unix-session", HashMap::from([("session-id", Value::from(session.as_str()))]));
    let locale = std::env::var("LC_MESSAGES").or_else(|_| std::env::var("LANG")).unwrap_or_else(|_| "C".into());
    // Outro agente já registrado nesta sessão (dentro de outro desktop): o dele vale.
    conn.call_method(
        Some("org.freedesktop.PolicyKit1"),
        "/org/freedesktop/PolicyKit1/Authority",
        Some("org.freedesktop.PolicyKit1.Authority"),
        "RegisterAuthenticationAgent",
        &(subject, locale.as_str(), PATH),
    )?;
    loop {
        std::thread::park();
    }
}

// --- a janela de um pedido ---------------------------------------------------------

/// Onde o polkit põe o ajudante que confere a senha (varia entre as distribuições).
const HELPERS: [&str; 3] = ["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1", "/usr/lib/policykit-1/polkit-agent-helper-1"];

/// Confere a senha com o sudo (sem aproveitar uma confirmação anterior). A senha vai só
/// pela entrada dele, nunca pela linha de comando.
fn verify_sudo(password: &str) -> Result<bool, String> {
    let mut c = Command::new("sudo").args(["-S", "-k", "-v", "-p", ""]).env("LC_ALL", "C").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("sudo: {e}"))?;
    if let Some(mut i) = c.stdin.take() {
        let _ = writeln!(i, "{password}");
    }
    Ok(c.wait().map_err(|e| e.to_string())?.success())
}

/// Quem confere a senha: o polkit (pedido de um programa do sistema) ou o sudo (um app
/// do Glove que vai rodar um comando com ele).
enum Check {
    /// The talk with polkit's helper: the passwords typed go in, what it says comes out.
    Polkit { asks: Sender<String> },
    Sudo,
}

struct Ask {
    check: Check,
    message: String,
    action: String,
    real: String,
    text: String,
    error: Option<String>,
    checking: Option<Receiver<Result<bool, String>>>,
    /// A password went to polkit's helper.
    waiting: bool,
    /// A resposta do ajudante, recebida no tique e tratada no quadro seguinte.
    outcome: Option<Result<bool, String>>,
    finger: finger::Finger,
    since: Instant,
    /// When the finger was recognized: the window shows it for a moment, and closes.
    good: Option<Instant>,
    /// In the sudo mode, with a finger: the commands of the app, already running while the window
    /// still shows that it was recognized.
    session: Arc<Mutex<Option<std::thread::JoinHandle<i32>>>>,
    /// What the wait for the finger says.
    said: Option<Receiver<Said>>,
    /// Letting it go gives up the finger (in the sudo mode).
    _wait: Option<Sender<()>>,
    result: Arc<Mutex<i32>>,
    /// No modo sudo: a senha conferida, para escrever na saída depois que a janela fechar.
    password: Option<Arc<Mutex<Option<String>>>>,
}

/// How long the window shows that the finger was recognized.
const RECOGNIZED: Duration = Duration::from_millis(450);
/// How long the password waits to show while it is not known whether there is a finger.
const PROBE: Duration = Duration::from_millis(900);

impl Ask {
    /// What polkit's helper said since the last frame.
    fn hear(&mut self) -> bool {
        let mut heard = false;
        while let Some(s) = self.said.as_ref().and_then(|r| r.try_recv().ok()) {
            heard = true;
            match s {
                Said::Finger(state) => self.finger.state(&state),
                Said::NoFinger => {
                    if self.finger.gone() {
                        self.error = Some(tr!("Use a senha para continuar.").into());
                    }
                }
                Said::Right if self.finger.showing() => {
                    self.finger.figure.good = true;
                    self.finger.figure.target = 1.0;
                    self.good = Some(Instant::now());
                    if matches!(self.check, Check::Sudo) {
                        *self.session.lock().unwrap() = Some(std::thread::spawn(session::serve));
                    }
                }
                Said::Right => self.outcome = Some(Ok(true)),
                Said::Wrong => (self.waiting, self.outcome) = (false, Some(Ok(false))),
                Said::Failed(e) => (self.waiting, self.outcome) = (false, Some(Err(e))),
            }
        }
        heard
    }
}

impl Ask {
    /// The drawing of the finger, and the way to the password.
    fn finger_ui(&mut self, ui: &mut Ui, x: f32, y: f32, tw: f32) {
        const SIZE: f32 = 60.0;
        let (w, h) = (ui.c.w, ui.c.h);
        let top = (y + 4.0).max(88.0);
        let colors = draw::Colors { base: rgba(150, 154, 166, 255), ink: ui.theme.accent, behind: Some(rgba(232, 232, 235, 255)) };
        if let Some(d) = self.finger.figure.paint(ui.c, x + SIZE / 2.0, top + SIZE / 2.0, SIZE, true, colors) {
            ui.wake_after_in(d, Rect::new(x - 8.0, top - 2.0, SIZE + 16.0, SIZE + 4.0));
        }
        let (bad, t) = self.finger.figure.says().map(|t| (false, t.to_string())).or_else(|| self.finger.hint.clone()).unwrap_or((false, tr!("Encoste o dedo no leitor").into()));
        let color = if bad { rgba(180, 30, 30, 255) } else { rgba(50, 50, 56, 255) };
        let lines: Vec<String> = wrap_lines(ui.fonts, &t, 12.0, false, tw - SIZE - 16.0).into_iter().take(3).collect();
        let mut ty = top + SIZE / 2.0 + 4.0 - 8.0 * (lines.len() as f32 - 1.0);
        for l in lines {
            ui.fonts.draw(ui.c, &l, x + SIZE + 16.0, ty, 12.0, false, color);
            ty += 16.0;
        }
        self.action_text(ui);
        let (mut cancel, mut password) = (false, false);
        // The two buttons (as wide as their texts) end at the margin.
        let bw = ui.text_width(tr!("Cancelar"), 13.0, false) + ui.text_width(tr!("Usar a senha"), 13.0, false) + 72.0;
        ui.area(Rect::new(w - 20.0 - bw, h - 40.0, bw, 30.0), |ui| {
            ui.horizontal(|ui| {
                ui.set_active(self.good.is_none());
                cancel = ui.button(tr!("Cancelar"));
                password = ui.button(tr!("Usar a senha"));
                ui.set_active(true);
            });
        });
        if self.good.is_some() {
            return;
        }
        if password {
            self.finger.type_password(true);
            ui.redraw = true;
        }
        self.cancel(ui, cancel);
    }

    /// What polkit calls the action, small, in the corner.
    fn action_text(&self, ui: &mut Ui) {
        if !matches!(self.check, Check::Sudo) {
            let act = ui.fonts.ellipsize(&self.action, 9.5, false, 205.0);
            let h = ui.c.h;
            ui.fonts.draw(ui.c, &act, 20.0, h - 18.0, 9.5, false, rgba(140, 140, 146, 255));
        }
    }

    fn cancel(&mut self, ui: &mut Ui, button: bool) -> bool {
        let yes = button || ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape);
        if yes {
            *self.result.lock().unwrap() = 1;
            ui.close = true;
        }
        yes
    }

    fn password_ui(&mut self, ui: &mut Ui, x: f32, mut y: f32, tw: f32, busy: bool) {
        let (w, h) = (ui.c.w, ui.c.h);
        let ink = rgba(20, 20, 24, 255);
        y += 6.0;
        let who = tr!("Digite a senha de {} para continuar.", self.real);
        for l in wrap_lines(ui.fonts, &who, 11.0, false, tw).into_iter().take(2) {
            ui.fonts.draw(ui.c, &l, x, y, 11.0, false, rgba(90, 90, 96, 255));
            y += 15.0;
        }
        y += 8.0;
        ui.fonts.draw(ui.c, tr!("Senha:"), x, y + 15.0, 12.0, false, ink);
        let enter = ui.password_field_in(Rect::new(x + 52.0, y, tw - 52.0, 22.0), &mut self.text, true);
        y += 40.0;
        if let Some(e) = &self.error {
            let e = ui.fonts.ellipsize(e, 11.0, false, tw);
            ui.fonts.draw(ui.c, &e, x, y, 11.0, false, rgba(180, 30, 30, 255));
        } else if busy {
            ui.fonts.draw(ui.c, tr!("Conferindo…"), x, y, 11.0, false, rgba(90, 90, 96, 255));
        }
        self.action_text(ui);
        // The way back to the finger, under the lock.
        if self.finger.available() && !busy {
            let t = tr!("Usar a impressão digital");
            let r = ui.hit(Rect::new(x - 4.0, y - 2.0 + 8.0, ui.text_width(t, 11.0, false) + 8.0, 18.0));
            let c = if r.hover { darken(ui.theme.accent, 0.2) } else { ui.theme.accent };
            ui.fonts.draw(ui.c, t, x, y + 19.0, 11.0, false, c);
            if r.clicked {
                self.text.clear();
                self.error = None;
                self.finger.type_password(false);
                ui.redraw = true;
            }
        }
        let (mut cancel, mut ok) = (false, false);
        ui.area(Rect::new(w - 220.0, h - 40.0, 200.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                cancel = ui.button(tr!("Cancelar"));
                ui.set_active(!busy && !self.text.is_empty());
                ok = ui.default_button(tr!("Autenticar"));
                ui.set_active(true);
            });
        });
        if self.cancel(ui, cancel) {
            return;
        }
        if (ok || enter) && !busy && !self.text.is_empty() {
            let password = std::mem::take(&mut self.text);
            self.error = None;
            if let Check::Polkit { asks } = &self.check {
                match asks.send(password) {
                    Ok(()) => self.waiting = true,
                    Err(_) => self.error = Some(tr!("O pedido terminou. Feche a janela e tente de novo.").into()),
                }
                return;
            }
            let (tx, rx) = channel();
            // No modo sudo, a senha certa fica guardada para ir ao app que pediu (pela
            // saída, que só ele lê) quando a janela fechar.
            let keep = self.password.clone().unwrap_or_default();
            std::thread::spawn(move || {
                let r = verify_sudo(&password);
                if r == Ok(true) {
                    *keep.lock().unwrap() = Some(password);
                }
                let _ = tx.send(r);
            });
            self.checking = Some(rx);
        }
    }
}

impl App for Ask {
    fn ui(&mut self, ui: &mut Ui) {
        if self.hear() {
            ui.wake_after(Duration::from_millis(1));
        } else if self.said.is_some() {
            // Only looks for news: nothing is painted for it.
            ui.wake_after_in(Duration::from_millis(80), Rect::new(0.0, 0.0, 1.0, 1.0));
        }
        // A resposta do ajudante antes de desenhar (o aviso entra neste quadro).
        if let Some(r) = self.outcome.take() {
            match r {
                Ok(true) => {
                    *self.result.lock().unwrap() = 0;
                    ui.close = true;
                    return;
                }
                Ok(false) => self.error = Some(tr!("Senha incorreta. Tente de novo.").into()),
                Err(e) => self.error = Some(e),
            }
        }
        if self.good.is_some_and(|t| t.elapsed() >= RECOGNIZED) {
            *self.result.lock().unwrap() = 0;
            ui.close = true;
            return;
        }
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &vgrad(0.0, h, &[(0.0, rgba(238, 238, 240, 255)), (1.0, rgba(226, 226, 230, 255))]));
        icons::draw(ui.c, ui.fonts, Icon::Pref(icons::PrefKind::Security), 20.0, 18.0, 64.0, None);
        let ink = rgba(20, 20, 24, 255);
        let x = 100.0;
        let tw = w - x - 20.0;
        ui.fonts.draw(ui.c, tr!("Autenticação necessária"), x, 34.0, 14.0, true, ink);
        let mut y = 54.0;
        for l in wrap_lines(ui.fonts, &self.message, 12.0, false, tw).into_iter().take(3) {
            ui.fonts.draw(ui.c, &l, x, y, 12.0, false, rgba(50, 50, 56, 255));
            y += 16.0;
        }
        let busy = self.checking.is_some() || self.waiting;
        // Not known yet whether there is a finger to wait for: neither one nor the other.
        let probing = self.said.is_some() && !self.finger.known && !self.finger.typing && self.since.elapsed() < PROBE;
        if (self.finger.showing() && self.good.is_none() || probing) && ui.typed().chars().any(|c| !c.is_control()) {
            // Typing goes to the password, with the first letter.
            self.finger.type_password(true);
        }
        if self.finger.showing() && !busy {
            self.finger_ui(ui, x, y, tw);
        } else if probing && !self.finger.typing {
            self.action_text(ui);
            let mut cancel = false;
            let bw = ui.text_width(tr!("Cancelar"), 13.0, false) + 40.0;
            ui.area(Rect::new(w - 20.0 - bw, h - 40.0, bw, 30.0), |ui| cancel = ui.button(tr!("Cancelar")));
            self.cancel(ui, cancel);
        } else {
            self.password_ui(ui, x, y, tw, busy);
        }
    }

    fn tick(&self) -> Option<Duration> {
        self.checking.as_ref().map(|_| Duration::from_millis(100))
    }

    fn on_tick(&mut self) {
        if let Some(r) = self.checking.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.checking = None;
            self.outcome = Some(r);
        }
    }
}

fn ask() -> i32 {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let result = Arc::new(Mutex::new(1));
    let ((asks, asks_rx), (tell, said)) = (channel(), channel());
    let (user, cookie) = (env("GLOVE_AUTH_USER"), env("GLOVE_AUTH_COOKIE"));
    // A new finger is worth as much as the password: only the password adds one.
    let finger = !env("GLOVE_AUTH_ACTION").starts_with("net.reactivated.fprint.");
    std::thread::spawn(move || finger::talk(&user, &cookie, finger, &asks_rx, &tell));
    let app = Ask {
        check: Check::Polkit { asks },
        said: Some(said),
        _wait: None,
        message: env("GLOVE_AUTH_MESSAGE"),
        action: env("GLOVE_AUTH_ACTION"),
        real: env("GLOVE_AUTH_NAME"),
        text: String::new(),
        error: None,
        checking: None,
        waiting: false,
        outcome: None,
        finger: finger::Finger::new(finger),
        since: Instant::now(),
        good: None,
        session: Default::default(),
        result: result.clone(),
        password: None,
    };
    let opts = WindowOptions { title: tr!("Autenticação").into(), app_id: "glove.Auth".into(), size: (480, 230), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-auth: {e}");
        return 1;
    }
    let code = *result.lock().unwrap();
    code
}

/// A janela de senha dos apps do Glove (`--sudo`). Sai com 0 e a senha na saída se ela
/// foi conferida; com 1 se cancelada.
fn ask_sudo() -> i32 {
    let me = unsafe { libc::getuid() };
    let real = user_names(me).map(|(_, r)| r).unwrap_or_default();
    let result = Arc::new(Mutex::new(1));
    let password = Arc::new(Mutex::new(None));
    let running = Arc::new(Mutex::new(None));
    // Asked for by an app that knows what to do without a password.
    let (mut said, mut wait) = (None, None);
    if std::env::var_os("GLOVE_AUTH_SESSION").is_some() && session::possible() {
        let ((tell, rx), (on, on_rx)) = (channel(), channel());
        std::thread::spawn(move || session::wait(&on_rx, &tell));
        (said, wait) = (Some(rx), Some(on));
    }
    let app = Ask {
        check: Check::Sudo,
        said,
        _wait: wait,
        message: std::env::var("GLOVE_AUTH_MESSAGE").unwrap_or_default(),
        action: String::new(),
        real,
        text: String::new(),
        error: None,
        checking: None,
        waiting: false,
        outcome: None,
        finger: finger::Finger::default(),
        since: Instant::now(),
        good: None,
        session: running.clone(),
        result: result.clone(),
        password: Some(password.clone()),
    };
    let opts = WindowOptions { title: tr!("Autenticação").into(), app_id: "glove.Auth".into(), size: (480, 230), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-auth: {e}");
        return 1;
    }
    session::close();
    // Its window may have been closed by hand: the app already has its answer.
    if let Some(s) = running.lock().unwrap().take() {
        return s.join().unwrap_or(1);
    }
    let code = *result.lock().unwrap();
    if code == 0 {
        // A senha do último pedido conferido (a janela guarda a de cada tentativa certa).
        if let Some(p) = password.lock().unwrap().take() {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "{p}");
            let _ = out.flush();
            return 0;
        }
        // No password: a finger.
        return session::serve();
    }
    code
}

// --- o formulário (--fields) --------------------------------------------------------

/// Um formulário de senha: título, explicação, os campos e o botão. Os valores saem na
/// saída, um por linha, quando o botão é apertado (os campos não aceitam quebra de linha).
struct Fields {
    title: String,
    message: String,
    /// (rótulo, esconde o que é digitado, valor).
    fields: Vec<(String, bool, String)>,
    button: String,
    icon: Icon,
    /// Os dois campos que têm de ser iguais (a senha nova e a confirmação).
    confirm: Option<(usize, usize)>,
    error: Option<String>,
    done: Arc<Mutex<Option<Vec<String>>>>,
}

impl App for Fields {
    fn ui(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &vgrad(0.0, h, &[(0.0, rgba(238, 238, 240, 255)), (1.0, rgba(226, 226, 230, 255))]));
        icons::draw(ui.c, ui.fonts, self.icon, 20.0, 18.0, 64.0, None);
        let ink = rgba(20, 20, 24, 255);
        let x = 100.0;
        let tw = w - x - 20.0;
        let mut y = 34.0;
        for l in wrap_lines(ui.fonts, &self.title, 14.0, true, tw).into_iter().take(2) {
            ui.fonts.draw(ui.c, &l, x, y, 14.0, true, ink);
            y += 18.0;
        }
        y += 2.0;
        for l in wrap_lines(ui.fonts, &self.message, 11.5, false, tw).into_iter().take(3) {
            ui.fonts.draw(ui.c, &l, x, y, 11.5, false, rgba(70, 70, 76, 255));
            y += 15.0;
        }
        y += 8.0;
        // Os rótulos alinhados à direita, numa coluna do tamanho do maior.
        let lw = self.fields.iter().map(|f| ui.text_width(&f.0, 12.0, false)).fold(0.0_f32, f32::max);
        let mut enter = false;
        for (k, (label, secret, value)) in self.fields.iter_mut().enumerate() {
            ui.fonts.draw(ui.c, label, x + lw - ui.text_width(label, 12.0, false), y + 15.0, 12.0, false, ink);
            let r = Rect::new(x + lw + 8.0, y, tw - lw - 8.0, 22.0);
            enter |= if *secret { ui.password_field_in(r, value, k == 0) } else { ui.text_field_in(r, value, k == 0).1 };
            y += 30.0;
        }
        if let Some(e) = &self.error {
            let e = ui.fonts.ellipsize(e, 11.0, false, tw);
            ui.fonts.draw(ui.c, &e, x, y + 6.0, 11.0, false, rgba(180, 30, 30, 255));
        }
        let (mut cancel, mut ok) = (false, false);
        ui.area(Rect::new(w - 240.0, h - 40.0, 220.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                cancel = ui.button(tr!("Cancelar"));
                ok = ui.default_button(&self.button);
            });
        });
        if cancel || ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) {
            ui.close = true;
            return;
        }
        if ok || enter {
            if self.fields.first().is_some_and(|f| f.2.is_empty()) {
                return;
            }
            if let Some((a, b)) = self.confirm {
                let (va, vb) = (self.fields.get(a).map(|f| &f.2), self.fields.get(b).map(|f| &f.2));
                if va.is_none_or(|v| v.is_empty()) || va != vb {
                    self.error = Some(tr!("A senha nova e a confirmação precisam ser iguais.").into());
                    if let Some(f) = self.fields.get_mut(b) {
                        f.2.clear();
                    }
                    return;
                }
            }
            *self.done.lock().unwrap() = Some(self.fields.iter().map(|f| f.2.clone()).collect());
            ui.close = true;
        }
    }
}

/// `--fields`: sai com 0 e os valores na saída (um por linha), ou com 1 se cancelado.
fn ask_fields() -> i32 {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    // "*Senha:" = campo que esconde o que é digitado; os rótulos vêm um por linha.
    let fields: Vec<(String, bool, String)> = env("GLOVE_AUTH_FIELDS")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(5)
        .map(|l| match l.strip_prefix('*') {
            Some(r) => (r.to_string(), true, String::new()),
            None => (l.to_string(), false, String::new()),
        })
        .collect();
    if fields.is_empty() {
        return 1;
    }
    let confirm = env("GLOVE_AUTH_CONFIRM").split_once('-').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    let icon_name = env("GLOVE_AUTH_ICON");
    let n = fields.len() as u32;
    let done = Arc::new(Mutex::new(None));
    let error = Some(env("GLOVE_AUTH_ERROR")).filter(|e| !e.is_empty());
    let app = Fields {
        title: env("GLOVE_AUTH_TITLE"),
        message: env("GLOVE_AUTH_MESSAGE"),
        fields,
        button: Some(env("GLOVE_AUTH_BUTTON")).filter(|b| !b.is_empty()).unwrap_or_else(|| "OK".into()),
        icon: if icon_name.is_empty() { Icon::Pref(icons::PrefKind::Security) } else { Icon::from_name(&icon_name) },
        confirm,
        error,
        done: done.clone(),
    };
    let opts = WindowOptions { title: tr!("Autenticação").into(), app_id: "glove.Auth".into(), size: (480, 160 + 30 * n + 30), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-auth: {e}");
        return 1;
    }
    let values = done.lock().unwrap().take();
    match values {
        Some(v) => {
            let mut out = std::io::stdout();
            for x in v {
                let _ = writeln!(out, "{}", x.replace('\n', " "));
            }
            let _ = out.flush();
            0
        }
        None => 1,
    }
}
