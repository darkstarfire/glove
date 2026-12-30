//! Preferências ▸ Aparelhos por Perto: the computers with Glove on the network, and pairing with
//! them. Who finds and pairs is `glove-nearby` (its own project), by a local socket that speaks
//! lines of JSON; here is only the screen. `glove-prefs --nearby-pair` is the window that
//! glove-nearby opens when somebody asks to pair and this screen is closed.

use glove_config::tr;
use glove_ui::{admin, paint::{draw::*, Color}, run, ui::AlertKind, ui::Key, App, Rect, Ui, WindowOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const PROGRAM: &str = "glove-nearby";
/// The name of the rule that the package gives to the firewall (ufw).
const RULE: &str = "Glove Nearby";

// --- what glove-nearby says ------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
struct Device {
    id: String,
    name: String,
    paired: bool,
    near: bool,
    /// It has the name of a paired one, but is another.
    changed: bool,
    /// Which of `SIDES` of this computer it is at.
    side: Option<usize>,
    /// The keyboard and the mouse can go there now.
    linked: bool,
    /// It may show the desk of this one there; and its desk comes here. None: glove-nearby is from
    /// before this.
    show: Option<bool>,
    view: Option<bool>,
    /// The resolution of that desk here, by its lines (0: the one of the monitor).
    lines: Option<u64>,
    /// The arrow passes by pushing the edge; the shortcut (empty: none). None: as above.
    edge: Option<bool>,
    keys: Option<String>,
}

/// How far to push, in points.
const PUSH: std::ops::RangeInclusive<f32> = 20.0..=120.0;

/// The resolutions that can be chosen for the desk of another computer.
const LINES: [u64; 4] = [0, 1440, 1080, 720];

/// A shortcut that takes no key from who is typing: with Ctrl, Alt or Super, or a function key.
fn usable(keys: &str) -> bool {
    let (mods, key) = keys.rsplit_once('+').unwrap_or(("", keys));
    let function = key.strip_prefix(['F', 'f']).is_some_and(|n| n.parse::<u8>().is_ok());
    !key.is_empty() && (function || mods.split('+').any(|m| ["ctrl", "alt", "super"].contains(&m.to_lowercase().as_str())))
}

/// As glove-nearby says them.
const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

#[derive(Clone, Debug, Default, PartialEq)]
struct Pairing {
    turn: u64,
    incoming: bool,
    name: String,
    code: Option<String>,
    answered: bool,
}

/// The last pairing that ended. `end`: why there is no pair (None: there is).
#[derive(Clone, Debug, Default, PartialEq)]
struct Last {
    turn: u64,
    name: String,
    end: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    name: String,
    visibility: String,
    /// The keyboard of the others also at the lock screen and in the password windows here.
    locked: bool,
    /// What is copied goes along with the arrow.
    clipboard: bool,
    push: Option<u64>,
    transfers: Vec<Transfer>,
    devices: Vec<Device>,
    pairing: Option<Pairing>,
    last: Option<Last>,
}

impl State {
    fn of(&mut self, id: &str, set: impl FnOnce(&mut Device)) {
        if let Some(d) = self.devices.iter_mut().find(|d| d.id == id) {
            set(d);
        }
    }

    /// The computer `id` goes to a side (None: to none), and who was there leaves it.
    fn put(&mut self, id: &str, side: Option<usize>) {
        for d in &mut self.devices {
            if d.id == id {
                d.side = side;
            } else if side.is_some() && d.side == side {
                d.side = None;
            }
        }
    }
}

/// Files that go to another computer or come from it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Transfer {
    turn: u64,
    incoming: bool,
    /// Pasted here.
    paste: bool,
    name: String,
    names: Vec<String>,
    files: u64,
    total: u64,
    done: u64,
    phase: String,
    why: String,
    saved: Vec<PathBuf>,
}

fn transfer(v: &serde_json::Value) -> Transfer {
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let number = |k: &str| v[k].as_u64().unwrap_or(0);
    let list = |k: &str| v[k].as_array().map(Vec::as_slice).unwrap_or_default().iter().filter_map(|n| n.as_str().map(String::from)).collect::<Vec<_>>();
    Transfer { turn: number("turn"), incoming: v["incoming"] == true, paste: v["paste"] == true, name: text("name"), names: list("names"), files: number("files"), total: number("total"), done: number("done"), phase: text("phase"), why: text("why"), saved: list("saved").into_iter().map(PathBuf::from).collect() }
}

fn state(line: &str) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let text = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let yes = |v: &serde_json::Value, k: &str| v[k].as_bool() == Some(true);
    let object = |k: &str| Some(&v[k]).filter(|o| o.is_object());
    Some(State {
        name: text(&v, "name"),
        visibility: text(&v, "visibility"),
        locked: yes(&v, "locked"),
        clipboard: yes(&v, "clipboard"),
        push: v["push"].as_u64(),
        transfers: v["transfers"].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(transfer).collect(),
        devices: v["devices"].as_array()?.iter().map(|d| Device { id: text(d, "id"), name: text(d, "name"), paired: yes(d, "paired"), near: yes(d, "near"), changed: yes(d, "changed"), side: SIDES.iter().position(|s| d["side"] == *s), linked: yes(d, "linked"), show: d["show"].as_bool(), view: d["view"].as_bool(), lines: d["lines"].as_u64(), edge: d["edge"].as_bool(), keys: d["keys"].as_str().map(String::from) }).collect(),
        pairing: object("pairing").map(|p| Pairing { turn: p["turn"].as_u64().unwrap_or(0), incoming: yes(p, "incoming"), name: text(p, "name"), code: p["code"].as_str().map(String::from), answered: yes(p, "answered") }),
        last: object("last").map(|l| Last { turn: l["turn"].as_u64().unwrap_or(0), name: text(l, "name"), end: l["end"].as_str().map(String::from) }),
    })
}

/// The connection. The kit watches its descriptor: nothing runs while there is no news.
struct Link {
    socket: UnixStream,
    rest: Vec<u8>,
}

impl Link {
    fn open() -> Option<Self> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
        let socket = UnixStream::connect(PathBuf::from(dir).join("glove-nearby.sock")).ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(Self { socket, rest: Vec::new() })
    }

    fn say(&mut self, order: serde_json::Value) {
        let _ = self.socket.write_all(format!("{order}\n").as_bytes());
    }

    /// The newest state that arrived, and whether the connection is still there.
    fn read(&mut self) -> (Option<State>, bool) {
        let mut buf = [0; 8192];
        let open = loop {
            match self.socket.read(&mut buf) {
                Ok(0) => break false,
                Ok(n) => self.rest.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => break e.kind() == ErrorKind::WouldBlock,
            }
        };
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else { return (None, open) };
        let whole: Vec<u8> = self.rest.drain(..=end).collect();
        let line = whole[..end].rsplit(|b| *b == b'\n').next().unwrap_or(&[]);
        (state(&String::from_utf8_lossy(line)), open)
    }
}

fn installed() -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(PROGRAM).is_file()))
}

/// How a pairing ended, for the person.
fn ending(l: &Last) -> String {
    let n = &l.name;
    match l.end.as_deref() {
        None => tr!("Pareado com “{}”.", n),
        Some("busy") => tr!("“{}” não pode atender agora. Tente de novo daqui a um minuto.", n),
        Some("declined") => tr!("O pareamento com “{}” foi cancelado.", n),
        Some("refused") => tr!("O pareamento foi recusado em “{}”.", n),
        Some("timeout") => tr!("“{}” demorou para responder.", n),
        Some("broken") => tr!("O pareamento com “{}” não é seguro e foi interrompido. Confira se os dois computadores têm a mesma versão do Glove.", n),
        Some(_) => tr!("Não foi possível falar com “{}”. Confira se os dois computadores estão na mesma rede e se o firewall de lá deixa passar.", n),
    }
}

/// "483920" → "483 920".
fn spaced(code: &str) -> String {
    match code.split_at_checked(3) {
        Some((a, b)) if !b.is_empty() => format!("{a} {b}"),
        _ => code.to_string(),
    }
}

// --- the code --------------------------------------------------------------------------------

/// Text in the middle of `r`, in as many lines as it takes. Returns the y after it.
fn centered(ui: &mut Ui, r: Rect, text: &str, y: f32, px: f32, bold: bool, color: Color) -> f32 {
    let mut y = y;
    for l in glove_ui::paint::chrome::wrap_lines(ui.fonts, text, px, bold, r.w - 48.0) {
        let w = ui.text_width(&l, px, bold);
        ui.fonts.draw(ui.c, &l, r.x + (r.w - w) / 2.0, y, px, bold, color);
        y += (px * 1.4).round();
    }
    y
}

/// Buttons at the bottom right of `r`; which one was pressed. None is the default one: the
/// window can open while the person types, and an Enter must not pair with anybody.
fn buttons(ui: &mut Ui, r: Rect, labels: &[&str]) -> Option<usize> {
    let total: f32 = labels.iter().map(|t| ui.text_width(t, 13.0, false) + 44.0 + 8.0).sum();
    let mut pressed = None;
    ui.area(Rect::new(r.x + r.w - total - 8.0, r.y + r.h - 42.0, total + 8.0, 30.0), |ui| {
        ui.horizontal(|ui| {
            for (k, t) in labels.iter().enumerate() {
                if ui.button(t) {
                    pressed = Some(k);
                }
            }
        });
    });
    if ui.keys().iter().any(|k| k.key == Key::Escape) {
        pressed = Some(0);
    }
    pressed
}

const CODE_H: f32 = 232.0;
/// The window of the code, when the pane is open.
pub const PAIR_WIN: u32 = 5;

fn window_options() -> WindowOptions {
    WindowOptions { title: tr!("Aparelhos por Perto").into(), app_id: "glove.Preferences".into(), size: (420, CODE_H as u32), fixed: true, min_size: None }
}

fn background(ui: &mut Ui) -> Rect {
    let r = Rect::new(0.0, 0.0, ui.c.w, ui.c.h);
    let body = ui.theme.body_a;
    ui.c.fill_rect(0.0, 0.0, r.w, r.h, &solid(body));
    r
}

/// A pairing under way, in `r`. Some(yes) when the person answered.
fn code(ui: &mut Ui, r: Rect, p: &Pairing, ink: Color, soft: Color) -> Option<bool> {
    let title = if p.incoming { tr!("“{}” quer parear com este computador", p.name) } else { tr!("Parear com “{}”", p.name) };
    let y = centered(ui, r, &title, r.y + 34.0, 15.0, true, ink);
    let wait = |ui: &mut Ui, text: &str| {
        centered(ui, r, text, r.y + 166.0, 12.0, false, soft);
        ui.spinner_at(r.x + 24.0, r.y + r.h - 27.0, 14.0);
        buttons(ui, r, &[tr!("Cancelar")]).map(|_| false)
    };
    let Some(digits) = &p.code else { return wait(ui, &tr!("Falando com “{}”…", p.name)) };
    centered(ui, r, &spaced(digits), y.max(r.y + 56.0) + 48.0, 44.0, true, ink);
    if p.answered {
        return wait(ui, &tr!("Agora confirme em “{}”.", p.name));
    }
    centered(ui, r, &tr!("O mesmo código aparece em “{}”? Se for outro, cancele.", p.name), r.y + 166.0, 12.0, false, soft);
    buttons(ui, r, &[tr!("Cancelar"), tr!("É o Mesmo Código")]).map(|k| k == 1)
}

fn answer(link: &mut Link, yes: bool) {
    link.say(if yes { serde_json::json!({"do": "answer", "yes": true}) } else { serde_json::json!({"do": "cancel"}) });
}

// --- the firewall ----------------------------------------------------------------------------

/// Written after this screen opened the firewall: whether the rule is there, only root can see.
fn firewall_mark() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(data.join("glove/nearby/firewall-open"))
}

fn firewall_shut() -> bool {
    let on = std::fs::read_to_string("/etc/ufw/ufw.conf").is_ok_and(|t| t.lines().any(|l| l.trim().eq_ignore_ascii_case("ENABLED=yes")));
    on && !firewall_mark().is_some_and(|m| m.exists())
}

fn open_rule() -> Vec<String> {
    ["ufw", "allow", RULE].map(String::from).to_vec()
}

// --- the pane --------------------------------------------------------------------------------

#[derive(Default)]
pub struct Nearby {
    link: Option<Link>,
    /// One that ended: kept until the next, as the kit may still be letting go of it.
    old: Option<Link>,
    /// Trying to connect since; the program was started.
    since: Option<Instant>,
    started: bool,
    failed: bool,
    state: Option<State>,
    /// The pairing that was the last one when the screen opened: its end is old news.
    seen: u64,
    /// The pairing whose window was opened.
    opened: u64,
    chosen: Option<String>,
    scroll: f32,
    forget: Option<Device>,
    message: Option<String>,
    shut: bool,
    ask: Option<admin::Prompt>,
    job: Option<Receiver<Result<(), String>>>,
}

impl Nearby {
    /// The screen is closed: this computer hides again.
    pub fn close(&mut self) {
        if let Some(l) = &self.link {
            // The end arrives by the descriptor, and `ready` lets go of it.
            let _ = l.socket.shutdown(std::net::Shutdown::Both);
        }
        (self.since, self.started, self.failed) = (None, false, false);
        (self.message, self.forget, self.ask) = (None, None, None);
    }

    pub fn owns(&self, fd: RawFd) -> bool {
        [&self.link, &self.old].into_iter().flatten().any(|l| l.socket.as_raw_fd() == fd)
    }

    /// News in the descriptor. False: it ended.
    pub fn ready(&mut self) -> bool {
        let Some(l) = &mut self.link else { return false };
        let (state, open) = l.read();
        if let Some(s) = state {
            self.news(s);
        }
        if !open {
            self.old = self.link.take();
            self.state = None;
            // Another run of the program counts again from the start.
            self.opened = 0;
        }
        open
    }

    fn news(&mut self, s: State) {
        let turn = s.last.as_ref().map_or(0, |l| l.turn);
        if self.state.is_none() {
            self.seen = turn;
        } else if turn != self.seen {
            self.seen = turn;
            self.message = s.last.as_ref().filter(|l| l.end.as_deref() != Some("declined")).map(ending);
        }
        self.state = Some(s);
    }

    fn connect(&mut self, ui: &mut Ui) {
        let since = *self.since.get_or_insert_with(Instant::now);
        if let Some(mut l) = Link::open() {
            l.say(serde_json::json!({"do": "open"}));
            ui.watch_fd(l.socket.as_raw_fd());
            self.link = Some(l);
            self.old = None;
            (self.since, self.started) = (None, false);
            self.shut = firewall_shut();
            return;
        }
        if !self.started {
            self.started = true;
            match std::process::Command::new(PROGRAM).stdin(std::process::Stdio::null()).spawn() {
                Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
                Err(_) => self.failed = true,
            }
        }
        self.failed |= since.elapsed() > Duration::from_secs(5);
        ui.wake_after(Duration::from_millis(60));
    }

    fn say(&mut self, order: serde_json::Value) {
        self.message = None;
        if let Some(l) = &mut self.link {
            l.say(order);
        }
    }

    /// A choice of the person: shown right away, and said to the service, whose answer is worth.
    /// (Whatever message is there stays, so that nothing moves under the pointer.)
    fn set(&mut self, order: serde_json::Value, now: impl FnOnce(&mut State)) {
        if let (Some(l), Some(s)) = (&mut self.link, &mut self.state) {
            l.say(order);
            now(s);
        }
    }

    fn pairing(&self) -> Option<&Pairing> {
        self.state.as_ref()?.pairing.as_ref()
    }

    /// Opens the window of the code, once for each pairing.
    pub fn open_pair_window(&mut self, ui: &mut Ui) {
        if let Some(turn) = self.pairing().map(|p| p.turn).filter(|t| *t != self.opened) {
            self.opened = turn;
            ui.open_dialog_window(PAIR_WIN, window_options());
        }
    }

    /// The window of the code. True when it is over (close it): how it ended is in the pane.
    pub fn pair_window(&mut self, ui: &mut Ui) -> bool {
        let Some(p) = self.pairing().cloned() else { return true };
        let r = background(ui);
        let (ink, soft) = (ui.theme.text, ui.theme.text_dim);
        if let (Some(yes), Some(l)) = (code(ui, r, &p, ink, soft), &mut self.link) {
            answer(l, yes);
        }
        false
    }

    /// The window of the code was closed: with the pairing still there, it is a no.
    pub fn pair_closed(&mut self) {
        if let (true, Some(l)) = (self.pairing().is_some(), &mut self.link) {
            answer(l, false);
        }
    }

    pub fn sheet_open(&self) -> bool {
        self.forget.is_some() || self.ask.is_some() || self.pairing().is_some()
    }

    pub fn sheet(&mut self, ui: &mut Ui) {
        // The code has its own window (`pair_window`).
        if self.pairing().is_some() {
            return;
        }
        if let Some(d) = self.forget.clone() {
            let title = tr!("Esquecer “{}”?", d.name);
            let Some(k) = ui.alert(AlertKind::Caution, &title, tr!("Os dois computadores deixam de se reconhecer. Para voltar, é preciso parear outra vez."), &[tr!("Cancelar"), tr!("Esquecer")]) else { return };
            self.forget = None;
            if k == 1 {
                self.say(serde_json::json!({"do": "forget", "id": d.id}));
            }
            ui.redraw = true;
            return;
        }
        let Some(mut p) = self.ask.take() else { return };
        match p.sheet(ui) {
            admin::Answer::Waiting => self.ask = Some(p),
            admin::Answer::Cancel => {}
            admin::Answer::Password(pw) => self.job = Some(admin::run(open_rule(), Some(pw))),
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        if !installed() {
            ui.paragraph(tr!("O programa que acha os computadores por perto (glove-nearby) não está instalado. Para instalar: sudo apt install glove-nearby"));
            return;
        }
        if self.link.is_none() && !self.failed {
            self.connect(ui);
        }
        if self.failed {
            ui.paragraph(tr!("O programa que acha os computadores por perto não respondeu."));
            ui.space(6.0);
            if ui.button(tr!("Tentar de Novo")) {
                self.close();
                ui.redraw = true;
            }
            return;
        }
        let Some(s) = self.state.clone() else {
            ui.spinner(14.0);
            return;
        };
        ui.paragraph(tr!("Para parear, abra esta tela também no outro computador com Glove, na mesma rede."));
        ui.small(&tr!("Este computador aparece como “{}”.", s.name));
        ui.space(6.0);
        // Computers come and go in it: the controls below keep who they are.
        ui.push_id("list", |ui| self.list(ui, &s.devices));
        ui.space(6.0);
        let chosen = s.devices.iter().find(|d| self.is_chosen(d)).cloned();
        let (mut pair, mut forget) = (false, false);
        ui.horizontal(|ui| {
            ui.set_active(chosen.as_ref().is_some_and(|d| !d.paired));
            pair = ui.default_button(tr!("Parear…"));
            ui.set_active(chosen.as_ref().is_some_and(|d| d.paired));
            forget = ui.button(tr!("Esquecer…"));
            ui.set_active(true);
        });
        if let Some(d) = chosen {
            if pair {
                self.say(serde_json::json!({"do": "pair", "id": d.id}));
            } else if forget {
                self.message = None;
                self.forget = Some(d);
                ui.redraw = true;
            }
        }
        if let Some(m) = self.message.clone() {
            ui.space(4.0);
            ui.paragraph(&m);
        }
        if s.devices.iter().any(|d| d.paired) {
            ui.space(12.0);
            self.places(ui, &s);
        }
        ui.space(12.0);
        self.visibility(ui, &s.visibility);
        self.firewall(ui);
    }

    /// The start of the key is what the network tells; the whole of it comes with the pairing.
    fn is_chosen(&self, d: &Device) -> bool {
        self.chosen.as_ref().is_some_and(|c| d.id.starts_with(c.as_str()) || c.starts_with(&d.id))
    }

    fn list(&mut self, ui: &mut Ui, devices: &[Device]) {
        let row = 36.0;
        let (w, h) = (ui.available_width(), 3.0 * row + 2.0 + crate::grow());
        let r = ui.alloc(w, h);
        ui.sunken(r);
        let soft = rgba(100, 100, 106, 255);
        if devices.is_empty() {
            ui.spinner_at(r.x + 18.0, r.y + 20.0, 14.0);
            ui.fonts.draw(ui.c, tr!("Procurando computadores com Glove na rede…"), r.x + 34.0, r.y + 24.0, 12.0, false, soft);
        }
        let content = devices.len() as f32 * row;
        let inside = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
        let inner = if content > inside.h {
            ui.scroll_area(inside, &mut self.scroll, content, row)
        } else {
            self.scroll = 0.0;
            inside
        };
        // Whole rows only.
        let first = (self.scroll / row).round() as usize;
        for (k, d) in devices.iter().skip(first).take((inner.h / row) as usize).enumerate() {
            let rr = Rect::new(inner.x, inner.y + k as f32 * row, inner.w, row);
            let on = self.is_chosen(d);
            if on {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ui.theme.accent));
            } else if (first + k) % 2 == 1 {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(rgba(237, 243, 254, 255)));
            }
            let (light, about) = match d {
                Device { paired: true, linked: true, .. } => (rgba(80, 190, 70, 255), tr!("Pareado, com o teclado e o mouse ligados")),
                Device { paired: true, near: true, .. } => (rgba(80, 190, 70, 255), tr!("Pareado, por perto")),
                Device { paired: true, .. } => (rgba(200, 200, 204, 255), tr!("Pareado, longe ou desligado")),
                Device { changed: true, .. } => (rgba(240, 160, 50, 255), tr!("Tem o nome de um computador pareado, mas não é ele")),
                _ => (rgba(120, 170, 240, 255), tr!("Encontrado na rede")),
            };
            gel_circle(ui.c, rr.x + 16.0, rr.y + row / 2.0, 5.0, light);
            let name = ui.fonts.ellipsize(&d.name, 12.0, true, rr.w - 40.0);
            ui.fonts.draw(ui.c, &name, rr.x + 30.0, rr.y + 16.0, 12.0, true, if on { Color::WHITE } else { rgba(20, 20, 20, 255) });
            ui.fonts.draw(ui.c, about, rr.x + 30.0, rr.y + 30.0, 10.0, false, if on { Color::WHITE } else { soft });
            if ui.hit(rr).clicked {
                self.chosen = Some(d.id.clone());
                ui.redraw = true;
            }
        }
        ui.sunken_edge(r);
    }

    /// Which computer is at each side of this one, for the keyboard and the mouse.
    fn places(&mut self, ui: &mut Ui, s: &State) {
        const W: f32 = 150.0;
        const H: f32 = 24.0;
        const GAP: f32 = 10.0;
        ui.paragraph(tr!("Um teclado e um mouse para todos: escolha o computador que está em cada lado deste. Empurre a seta contra aquele lado da tela para passar para ele."));
        ui.space(4.0);
        let paired: Vec<&Device> = s.devices.iter().filter(|d| d.paired).collect();
        let mut names = vec![tr!("Nenhum").to_string()];
        names.extend(paired.iter().map(|d| d.name.clone()));
        let w = ui.available_width();
        let all = ui.alloc(w, 2.0 * (H + GAP) + 74.0);
        let screen = Rect::new(all.x + (all.w - 112.0) / 2.0, all.y + H + GAP, 112.0, 74.0);
        self.screen(ui, screen, &s.name);
        let (cx, cy) = (screen.x + (screen.w - W) / 2.0, screen.y + (screen.h - H) / 2.0);
        let spots = [(screen.x - GAP - W, cy), (screen.x + screen.w + GAP, cy), (cx, screen.y - GAP - H), (cx, screen.y + screen.h + GAP)];
        for (side, (x, y)) in spots.into_iter().enumerate() {
            let now = paired.iter().position(|d| d.side == Some(side)).map_or(0, |k| k + 1);
            let mut k = now;
            // By the side, and not by how many computers the list above has at the moment.
            ui.push_id(("side", side), |ui| ui.area(Rect::new(x, y, W, H), |ui| {
                if ui.popup(&mut k, &names, W) && k != now {
                    // Out of the side: nobody. Otherwise who was there leaves it by itself.
                    let (id, to) = if k == 0 { (&paired[now - 1].id, None) } else { (&paired[k - 1].id, Some(side)) };
                    self.set(serde_json::json!({"do": "place", "id": id, "side": to.map(|t| SIDES[t])}), |s| s.put(id, to));
                }
            }));
            // Beside it, whether the edge passes: to the left of the one at the left.
            let Some(d) = paired.iter().find(|d| d.side == Some(side)) else { continue };
            let Some(mut edge) = d.edge else { continue };
            let spot = Rect::new(if side == 0 { x - 24.0 } else { x + W + 8.0 }, y + 3.0, 18.0, 18.0);
            ui.push_id(("edge", side), |ui| ui.area(spot, |ui| {
                if ui.checkbox(&mut edge, "") {
                    self.set(serde_json::json!({"do": "edge", "id": d.id, "value": edge}), |s| s.of(&d.id, |d| d.edge = Some(edge)));
                }
            }));
            ui.tooltip(spot, &tr!("Passar para “{}” empurrando a seta contra a borda", d.name));
        }
        ui.space(6.0);
        if s.push.is_some() {
            ui.small_wrapped(tr!("Marcado ao lado do nome: empurrar a borda passa a seta. Desmarcado: só o atalho. Clique no campo do atalho e pressione as teclas."));
            ui.space(6.0);
        }
        self.passing(ui, s, &paired);
        let waiting = paired.iter().find(|d| d.side.is_some() && d.near && !d.linked);
        ui.small_wrapped(&match waiting {
            Some(d) => tr!("Ligando a “{}”… Se demorar, confira se lá está a mesma versão do Glove.", d.name),
            None => tr!("Super+Esc traz o teclado e o mouse de volta a qualquer momento.").into(),
        });
        ui.space(4.0);
        let mut copies = s.clipboard;
        if ui.checkbox(&mut copies, tr!("Levar junto o que foi copiado (texto, imagem, arquivos e pastas)")) {
            self.set(serde_json::json!({"do": "clipboard", "value": copies}), |s| s.clipboard = copies);
        }
        let mut locked = s.locked;
        if ui.checkbox(&mut locked, tr!("Aceitar o teclado dos outros também no bloqueio e nas senhas")) {
            self.set(serde_json::json!({"do": "locked", "value": locked}), |s| s.locked = locked);
        }
        for d in paired.iter().filter(|d| d.side.is_some()) {
            ui.push_id(("screen", d.id.as_str()), |ui| self.screens(ui, d));
        }
    }

    /// How hard to push, and the shortcut of each computer that has a place.
    fn passing(&mut self, ui: &mut Ui, s: &State, paired: &[&Device]) {
        let Some(push) = s.push else { return };
        let placed: Vec<(&Device, String)> = paired.iter().filter(|d| d.side.is_some()).map(|d| (*d, tr!("Atalho para “{}”:", ui.fonts.ellipsize(&d.name, 12.0, false, 110.0)))).collect();
        let label = tr!("Força na borda:");
        let lw = placed.iter().map(|(_, l)| ui.label_width(l)).fold(ui.label_width(label), f32::max);
        ui.push_id("push", |ui| ui.form_row(label, lw, |ui| {
            ui.horizontal(|ui| {
                let mut v = push as f32;
                ui.slider(&mut v, *PUSH.start(), *PUSH.end(), 200.0);
                let v = (v / 5.0).round() as u64 * 5;
                if v != push {
                    self.set(serde_json::json!({"do": "push", "value": v}), |s| s.push = Some(v));
                }
                ui.label(&tr!("{} pontos", v));
            });
        }));
        for (d, label) in &placed {
            let Some(now) = &d.keys else { continue };
            let mut keys = now.clone();
            ui.push_id(("keys", d.id.as_str()), |ui| ui.form_row(label, lw, |ui| {
                ui.horizontal(|ui| {
                    if ui.shortcut_field(&mut keys, 200.0) {
                        if usable(&keys) {
                            self.message = None;
                            self.put_keys(&d.id, keys);
                        } else {
                            self.message = Some(tr!("Use Ctrl, Alt ou Super no atalho, ou uma tecla F1 a F12.").into());
                        }
                    }
                    if !now.is_empty() && ui.button(tr!("Remover")) {
                        self.put_keys(&d.id, String::new());
                    }
                });
            }));
        }
        ui.space(6.0);
    }

    fn put_keys(&mut self, id: &str, keys: String) {
        self.set(serde_json::json!({"do": "keys", "id": id, "value": keys}), |s| {
            for d in &mut s.devices {
                if d.id == id {
                    d.keys = Some(keys.clone());
                } else if d.keys.as_ref().is_some_and(|k| k.eq_ignore_ascii_case(&keys)) {
                    d.keys = Some(String::new());
                }
            }
        });
    }

    /// The desk of `d` on this monitor, and the one of this computer there.
    fn screens(&mut self, ui: &mut Ui, d: &Device) {
        let (Some(mut show), Some(mut view)) = (d.show, d.view) else { return };
        ui.space(8.0);
        if ui.checkbox(&mut view, &tr!("Mostrar aqui a tela de “{}” enquanto a seta estiver lá", d.name)) {
            self.set(serde_json::json!({"do": "view", "id": d.id, "value": view}), |s| s.of(&d.id, |d| d.view = Some(view)));
        }
        if let Some(lines) = d.lines {
            let names = [tr!("A deste monitor (mais nítida)").to_string(), "2560 × 1440".into(), "1920 × 1080".into(), tr!("{} (mais leve)", "1280 × 720")];
            let now = LINES.iter().position(|l| *l == lines).unwrap_or(0);
            let mut k = now;
            let label = tr!("Resolução dessa imagem:");
            let lw = ui.label_width(label);
            ui.set_active(view);
            ui.form_row(label, lw, |ui| {
                if ui.popup(&mut k, &names, 250.0) && k != now {
                    self.set(serde_json::json!({"do": "lines", "id": d.id, "value": LINES[k]}), |s| s.of(&d.id, |d| d.lines = Some(LINES[k])));
                }
            });
            ui.set_active(true);
            ui.small_wrapped(tr!("Se a imagem ficar lenta, escolha uma resolução menor. Vale na próxima vez que a seta passar."));
        }
        if ui.checkbox(&mut show, &tr!("Deixar “{}” mostrar a tela deste computador", d.name)) {
            self.set(serde_json::json!({"do": "show", "id": d.id, "value": show}), |s| s.of(&d.id, |d| d.show = Some(show)));
        }
        // Always there: nothing moves under the pointer.
        ui.small_wrapped(&tr!("Para ver a tela de “{}” aqui, marque lá a opção que deixa este computador mostrá-la.", d.name));
    }

    /// This computer, in the middle of the places.
    fn screen(&self, ui: &mut Ui, r: Rect, name: &str) {
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 6.0), &solid(rgba(58, 60, 66, 255)));
        ui.c.fill(rrect(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0, 2.0), &solid(rgba(92, 140, 205, 255)));
        let name = ui.fonts.ellipsize(name, 11.0, true, r.w - 20.0);
        let w = ui.text_width(&name, 11.0, true);
        ui.fonts.draw(ui.c, &name, r.x + (r.w - w) / 2.0, r.y + r.h / 2.0 + 4.0, 11.0, true, Color::WHITE);
    }

    fn visibility(&mut self, ui: &mut Ui, now: &str) {
        const VALUES: [&str; 3] = ["nobody", "paired", "everyone"];
        let names = [tr!("Ninguém"), tr!("Só os pareados"), tr!("Todos na rede")].map(String::from);
        let mut k = VALUES.iter().position(|v| *v == now).unwrap_or(1);
        let label = tr!("Quem pode me encontrar:");
        let lw = ui.label_width(label);
        ui.push_id("visibility", |ui| ui.form_row(label, lw, |ui| {
            if ui.popup(&mut k, &names, 230.0) {
                self.set(serde_json::json!({"do": "visibility", "value": VALUES[k]}), |s| s.visibility = VALUES[k].into());
            }
        }));
        ui.small_wrapped(match k {
            0 => tr!("Este computador não aparece em nenhum outro, nem nos pareados."),
            1 => tr!("Com esta tela aberta, todos na rede encontram este computador, para poder parear. Com ela fechada, só os pareados."),
            _ => tr!("Qualquer computador com Glove na rede vê o nome deste e pode pedir para parear."),
        });
    }

    fn firewall(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(r) => {
                    self.job = None;
                    match r {
                        Ok(()) => {
                            if let Some(m) = firewall_mark() {
                                let _ = std::fs::write(m, "");
                            }
                            self.shut = false;
                        }
                        Err(e) => self.message = Some(tr!("Não foi possível mudar o firewall: {}", e)),
                    }
                    ui.redraw = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.wake_after(Duration::from_millis(150)),
                Err(_) => self.job = None,
            }
        }
        if !self.shut {
            return;
        }
        ui.space(12.0);
        ui.paragraph(tr!("O firewall está ligado e pode impedir os outros computadores de falar com este."));
        ui.space(4.0);
        ui.set_active(self.job.is_none());
        if ui.button(tr!("Liberar no Firewall…")) {
            self.message = None;
            match admin::sudo_state() {
                admin::Sudo::Free => self.job = Some(admin::run(open_rule(), None)),
                admin::Sudo::No => self.message = Some(tr!("Só uma conta de administrador pode mudar o firewall.").into()),
                admin::Sudo::Password => self.ask = Some(admin::Prompt::new(tr!("Liberar os Aparelhos por Perto no firewall.").into())),
            }
            ui.redraw = true;
        }
        ui.set_active(true);
    }
}

// --- the window of a request -----------------------------------------------------------------

struct Request {
    link: Link,
    pairing: Option<Pairing>,
    end: Option<String>,
    gone: bool,
}

impl Request {
    fn take(&mut self) -> bool {
        let (state, open) = self.link.read();
        if let Some(s) = state {
            self.take_state(s);
        }
        self.gone |= !open && self.end.is_none();
        open
    }

    fn take_state(&mut self, s: State) {
        if self.end.is_some() {
            return;
        }
        match (&self.pairing, s.pairing) {
            (None, Some(p)) => self.pairing = Some(p),
            (Some(a), Some(p)) if a.turn == p.turn => self.pairing = Some(p),
            (Some(a), _) => match s.last.filter(|l| l.turn == a.turn && l.end.as_deref() != Some("declined")) {
                Some(l) => self.end = Some(ending(&l)),
                None => self.gone = true,
            },
            // It was over before the window opened.
            (None, None) => self.gone = true,
        }
    }
}

impl App for Request {
    fn ui(&mut self, ui: &mut Ui) {
        let r = background(ui);
        let (ink, soft) = (ui.theme.text, ui.theme.text_dim);
        if self.gone {
            ui.close = true;
        } else if let Some(e) = self.end.clone() {
            centered(ui, r, &e, 80.0, 14.0, true, ink);
            if buttons(ui, r, &[tr!("Fechar")]).is_some() {
                ui.close = true;
            }
        } else if let Some(p) = self.pairing.clone()
            && let Some(yes) = code(ui, r, &p, ink, soft)
        {
            answer(&mut self.link, yes);
            ui.close |= !yes;
        }
    }

    fn watch_fd(&self) -> Option<RawFd> {
        Some(self.link.socket.as_raw_fd())
    }

    fn fd_ready(&mut self) -> bool {
        self.take()
    }

    /// Closing the window is a no.
    fn close_requested(&mut self) -> bool {
        if self.end.is_none() {
            answer(&mut self.link, false);
        }
        true
    }
}

pub fn request_window() {
    let Some(link) = Link::open() else { return };
    if let Err(e) = run(window_options(), Request { link, pairing: None, end: None, gone: false }) {
        eprintln!("glove-prefs: {e}");
    }
}

// --- the window of files that come or go -----------------------------------------------------

struct Files {
    link: Link,
    turn: u64,
    now: Option<Transfer>,
    /// To tell the speed: when it was counted, how much had gone, and bytes per second.
    pace: Option<(Instant, u64, f64)>,
    gone: bool,
}

fn size(bytes: u64) -> String {
    match bytes {
        1 => tr!("1 byte").into(),
        0..1000 => tr!("{} bytes", bytes),
        1000..1_000_000 => format!("{} KB", bytes / 1000),
        _ => crate::servicos::human(bytes),
    }
}

/// "3 arquivos, 1,2 GB".
fn amount(t: &Transfer) -> String {
    let size = size(t.total);
    match t.files {
        1 => tr!("1 arquivo, {}", size),
        n => tr!("{} arquivos, {}", n, size),
    }
}

fn remaining(secs: f64) -> String {
    match secs.ceil() as u64 {
        0..=59 => tr!("menos de 1 minuto").into(),
        s if s < 3600 => tr!("cerca de {} min", s.div_ceil(60)),
        s => tr!("cerca de {} h", s.div_ceil(3600)),
    }
}

fn failure(t: &Transfer) -> String {
    match t.why.as_str() {
        "refused" => tr!("“{}” não quis receber os arquivos.", t.name),
        "cancelled" => tr!("A transferência foi cancelada.").into(),
        "full" => tr!("Não há espaço no disco deste computador.").into(),
        "source" => tr!("Um dos arquivos não pôde ser lido, ou não está mais onde estava.").into(),
        "write" => tr!("Não foi possível gravar os arquivos neste computador.").into(),
        _ => tr!("A conexão com “{}” caiu.", t.name),
    }
}

impl Files {
    fn take_state(&mut self, s: State) {
        match s.transfers.into_iter().find(|t| t.turn == self.turn) {
            Some(t) => {
                let now = Instant::now();
                match &mut self.pace {
                    None if t.phase == "going" => self.pace = Some((now, t.done, 0.0)),
                    Some((at, had, speed)) if at.elapsed() > Duration::from_millis(800) => {
                        let new = t.done.saturating_sub(*had) as f64 / at.elapsed().as_secs_f64();
                        *speed = if *speed > 0.0 { *speed * 0.6 + new * 0.4 } else { new };
                        (*at, *had) = (now, t.done);
                    }
                    _ => {}
                }
                // What was pasted shows up where it was pasted.
                self.gone |= t.paste && (t.phase == "done" || t.why == "cancelled");
                self.now = Some(t);
            }
            // The end that is already on the screen stays there.
            None => self.gone |= self.now.as_ref().is_none_or(|t| t.phase == "asking" || t.phase == "going"),
        }
    }

    fn say(&mut self, order: serde_json::Value) {
        self.link.say(order);
    }
}

impl App for Files {
    fn ui(&mut self, ui: &mut Ui) {
        let r = background(ui);
        let (ink, soft) = (ui.theme.text, ui.theme.text_dim);
        if self.gone {
            ui.close = true;
            return;
        }
        let Some(t) = self.now.clone() else { return };
        let head = |ui: &mut Ui, title: &str, under: &str| {
            let y = centered(ui, r, title, r.y + 40.0, 15.0, true, ink);
            centered(ui, r, under, y + 6.0, 12.0, false, soft)
        };
        let mut what = t.names.join(", ");
        if t.names.len() == 3 && t.files > 3 {
            what.push('…');
        }
        match t.phase.as_str() {
            "asking" if t.incoming => {
                let y = head(ui, &tr!("“{}” quer enviar arquivos para este computador", t.name), &what);
                centered(ui, r, &amount(&t), y + 6.0, 12.0, false, soft);
                match buttons(ui, r, &[tr!("Recusar"), tr!("Aceitar")]) {
                    Some(1) => self.say(serde_json::json!({"do": "accept", "turn": t.turn, "yes": true})),
                    Some(_) => {
                        self.say(serde_json::json!({"do": "accept", "turn": t.turn, "yes": false}));
                        ui.close = true;
                    }
                    None => {}
                }
            }
            "asking" => {
                head(ui, &tr!("Enviando para “{}”", t.name), &tr!("Esperando alguém aceitar em “{}”…", t.name));
                ui.progress_in(Rect::new(r.x + 24.0, r.y + 130.0, r.w - 48.0, 12.0), None);
                if buttons(ui, r, &[tr!("Cancelar")]).is_some() {
                    self.say(serde_json::json!({"do": "stop", "turn": t.turn}));
                    ui.close = true;
                }
            }
            "going" => {
                let title = if t.incoming { tr!("Recebendo de “{}”", t.name) } else { tr!("Enviando para “{}”", t.name) };
                head(ui, &title, &if t.total > 0 { amount(&t) } else { what });
                let part = (t.total > 0).then(|| (t.done as f32 / t.total as f32).min(1.0));
                ui.progress_in(Rect::new(r.x + 24.0, r.y + 118.0, r.w - 48.0, 12.0), part);
                let mut line = tr!("Já foram {} de {}", size(t.done), size(t.total));
                if let Some((_, _, speed)) = self.pace.filter(|p| p.2 > 1.0) {
                    let left = remaining(t.total.saturating_sub(t.done) as f64 / speed);
                    line = tr!("{} ({}/s), {}", line, size(speed as u64), left);
                }
                centered(ui, r, &line, r.y + 154.0, 12.0, false, soft);
                if buttons(ui, r, &[tr!("Cancelar")]).is_some() {
                    self.say(serde_json::json!({"do": "stop", "turn": t.turn}));
                }
            }
            "done" => {
                let title = if t.incoming { tr!("Recebido de “{}”", t.name) } else { tr!("Enviado para “{}”", t.name) };
                let y = head(ui, &title, &amount(&t));
                if t.incoming {
                    centered(ui, r, tr!("Está em Downloads."), y + 6.0, 12.0, false, soft);
                }
                let labels: &[&str] = if t.incoming { &[tr!("Fechar"), tr!("Mostrar")] } else { &[tr!("Fechar")] };
                if let Some(k) = buttons(ui, r, labels) {
                    if let (1, Some(p)) = (k, t.saved.first()) {
                        let _ = std::process::Command::new("glove-files").arg("--show").arg(p).spawn();
                    }
                    self.say(serde_json::json!({"do": "stop", "turn": t.turn}));
                    ui.close = true;
                }
            }
            _ => {
                let title = if t.incoming { tr!("Os arquivos de “{}” não vieram", t.name) } else { tr!("Os arquivos não foram para “{}”", t.name) };
                head(ui, &title, &failure(&t));
                if buttons(ui, r, &[tr!("Fechar")]).is_some() {
                    self.say(serde_json::json!({"do": "stop", "turn": t.turn}));
                    ui.close = true;
                }
            }
        }
    }

    fn watch_fd(&self) -> Option<RawFd> {
        Some(self.link.socket.as_raw_fd())
    }

    fn fd_ready(&mut self) -> bool {
        let (state, open) = self.link.read();
        if let Some(s) = state {
            self.take_state(s);
        }
        self.gone |= !open && self.now.as_ref().is_none_or(|t| t.phase == "asking" || t.phase == "going");
        open
    }

    /// Closing the window stops it: nothing goes on out of sight.
    fn close_requested(&mut self) -> bool {
        let turn = self.turn;
        self.say(serde_json::json!({"do": "stop", "turn": turn}));
        true
    }
}

pub fn transfer_window(turn: u64) {
    let Some(link) = Link::open() else { return };
    let options = WindowOptions { size: (420, 210), ..window_options() };
    if let Err(e) = run(options, Files { link, turn, now: None, pace: None, gone: false }) {
        eprintln!("glove-prefs: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = r#"{"version":"0.1.0","name":"mesa","visibility":"paired","push":60,"port":53327,"devices":[{"id":"aa","name":"sala","paired":true,"near":false,"changed":false,"side":"right","linked":false,"show":false,"view":true,"lines":1440,"edge":false,"keys":"Super+F1"}],"pairing":{"turn":3,"incoming":true,"name":"quarto","code":"012345","answered":false},"last":{"turn":2,"name":"sala","end":null}}"#;

    #[test]
    fn reads_the_state() {
        let s = state(LINE).unwrap();
        assert_eq!((s.name.as_str(), s.visibility.as_str()), ("mesa", "paired"));
        assert_eq!(s.devices, [Device { id: "aa".into(), name: "sala".into(), paired: true, near: false, changed: false, side: Some(1), linked: false, show: Some(false), view: Some(true), lines: Some(1440), edge: Some(false), keys: Some("Super+F1".into()) }]);
        assert_eq!(s.push, Some(60));
        assert_eq!(s.pairing.unwrap(), Pairing { turn: 3, incoming: true, name: "quarto".into(), code: Some("012345".into()), answered: false });
        assert_eq!(s.last.unwrap().end, None);
        assert!(state("not json").is_none());
        assert_eq!((spaced("012345"), spaced("")), ("012 345".into(), String::new()));
    }

    #[test]
    fn a_shortcut_does_not_take_a_key_from_who_types() {
        assert!(["Super+F1", "Ctrl+Alt+Right", "F9", "Alt+a"].into_iter().all(usable));
        assert!(!["a", "Shift+a", "Return", "Shift+Tab", "", "F"].into_iter().any(usable));
    }

    #[test]
    fn the_window_of_files_follows_only_its_own() {
        let new = || Files { link: Link { socket: UnixStream::pair().unwrap().0, rest: Vec::new() }, turn: 2, now: None, pace: None, gone: false };
        let with = |v: &[(u64, &str, bool)]| State { transfers: v.iter().map(|(turn, phase, paste)| Transfer { turn: *turn, phase: (*phase).into(), paste: *paste, ..Transfer::default() }).collect(), ..State::default() };
        let mut f = new();
        f.take_state(with(&[(1, "done", false), (2, "going", false)]));
        assert!(!f.gone && f.pace.is_some() && f.now.as_ref().unwrap().turn == 2);
        // Its end stays on the screen after glove-nearby forgets it.
        f.take_state(with(&[(2, "done", false)]));
        f.take_state(with(&[]));
        assert!(!f.gone);
        let mut p = new();
        p.take_state(with(&[(2, "done", true)]));
        assert!(p.gone);
        let mut late = new();
        late.take_state(with(&[(1, "going", false)]));
        assert!(late.gone);
        assert_eq!(transfer(&serde_json::json!({"turn": 3, "why": null, "saved": ["/a b"]})).saved, [PathBuf::from("/a b")]);
    }

    #[test]
    fn the_link_takes_the_newest_whole_line_and_sees_the_end() {
        let (a, mut b) = UnixStream::pair().unwrap();
        a.set_nonblocking(true).unwrap();
        let mut l = Link { socket: a, rest: Vec::new() };
        assert_eq!(l.read(), (None, true));
        b.write_all(format!("{LINE}\n{}\n{{\"name\":", LINE.replace("mesa", "outra")).as_bytes()).unwrap();
        let (s, open) = l.read();
        assert_eq!((s.unwrap().name.as_str(), open), ("outra", true));
        drop(b);
        assert_eq!(l.read(), (None, false));
    }

    #[test]
    fn a_side_has_one_computer() {
        let d = |id: &str, side| Device { id: id.into(), paired: true, side, ..Device::default() };
        let mut s = State { devices: vec![d("a", Some(1)), d("b", None), d("c", Some(2))], ..State::default() };
        s.put("b", Some(1));
        assert_eq!(s.devices, [d("a", None), d("b", Some(1)), d("c", Some(2))]);
        s.put("c", None);
        assert_eq!(s.devices, [d("a", None), d("b", Some(1)), d("c", None)]);
    }

    #[test]
    fn only_a_new_ending_is_told() {
        let with = |turn, end: Option<&str>| State { last: Some(Last { turn, name: "sala".into(), end: end.map(String::from) }), ..State::default() };
        let mut n = Nearby::default();
        n.news(with(4, None));
        assert_eq!(n.message, None);
        n.news(with(5, Some("refused")));
        assert!(n.message.take().is_some());
        n.news(with(5, Some("refused")));
        assert_eq!(n.message, None);
        // Who cancelled here knows it.
        n.news(with(6, Some("declined")));
        assert_eq!(n.message, None);
    }

    #[test]
    fn the_window_of_a_request_follows_only_its_pairing() {
        let new = || Request { link: Link { socket: UnixStream::pair().unwrap().0, rest: Vec::new() }, pairing: None, end: None, gone: false };
        let mut late = new();
        late.take_state(State::default());
        assert!(late.gone);
        let mut r = new();
        r.take_state(state(LINE).unwrap());
        r.take_state(State { last: Some(Last { turn: 3, name: "quarto".into(), end: None }), ..State::default() });
        assert!(r.end.is_some() && !r.gone);
    }
}
