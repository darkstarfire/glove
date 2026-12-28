//! Preferências ▸ Segurança ▸ Impressão Digital: the fingers of the account, and the two
//! windows it opens, each in its own (`glove-prefs --fingerprint-enroll` and
//! `--fingerprint-test`): enrolling a finger, and testing whether it is recognized.

use glove_config::tr;
use glove_fingerprint::{draw, finger_name, Event, Reader, Session, FINGERS};
use glove_ui::{admin, ui::AlertKind, paint::draw::*, paint::tiny_skia::PathBuilder, paint::Color, run, App, Rect, Ui, WindowOptions};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const GREEN: (u8, u8, u8) = (52, 168, 83);

fn green() -> Color {
    rgba(GREEN.0, GREEN.1, GREEN.2, 255)
}

// --- the hands -----------------------------------------------------------------------

/// The size of the drawing of the two hands.
const HANDS_W: f32 = 330.0;
const HANDS_H: f32 = 128.0;

/// The base and the tip of each finger of the left hand, from the little one to the thumb,
/// in a box of 150 × 128. The right hand is its mirror.
const LEFT: [((f32, f32), (f32, f32)); 5] = [((30.0, 72.0), (18.0, 38.0)), ((50.0, 66.0), (44.0, 18.0)), ((71.0, 64.0), (70.0, 10.0)), ((92.0, 67.0), (97.0, 19.0)), ((98.0, 98.0), (133.0, 66.0))];

/// Two hands with the enrolled fingers colored. With `choose`, the free ones can be clicked:
/// returns the one that was.
fn hands(ui: &mut Ui, x: f32, y: f32, enrolled: &[String], chosen: Option<&str>, choose: bool) -> Option<&'static str> {
    let dark = ui.theme.dark;
    let skin = if dark { rgba(98, 100, 108, 255) } else { rgba(214, 216, 223, 255) };
    let nail = if dark { rgba(52, 52, 57, 255) } else { rgba(245, 246, 249, 255) };
    let accent = ui.theme.accent;
    let mut clicked = None;
    for hand in 0..2 {
        let place = |(px, py): (f32, f32)| if hand == 0 { (x + px, y + py) } else { (x + HANDS_W - px, y + py) };
        let palm_x = if hand == 0 { x + 21.0 } else { x + HANDS_W - 21.0 - 81.0 };
        ui.c.fill(rrect(palm_x, y + 60.0, 81.0, 64.0, 22.0), &solid(skin));
        for (k, (base, tip)) in LEFT.iter().enumerate() {
            let id = if hand == 0 { FINGERS[k] } else { FINGERS[9 - k] };
            let ((bx, by), (tx, ty)) = (place(*base), place(*tip));
            let mut b = PathBuilder::new();
            b.move_to(bx, by);
            b.line_to(tx, ty);
            ui.c.stroke_round(b.finish(), &solid(skin), 19.0);
            let is = enrolled.iter().any(|e| e == id);
            let free = choose && !is;
            let r = ui.hit(Rect::new(tx - 12.0, ty - 12.0, 24.0, 30.0));
            let color = if is {
                green()
            } else if chosen == Some(id) {
                accent
            } else if free && r.hover {
                with_alpha(accent, 0.45)
            } else {
                nail
            };
            ui.c.fill(circle(tx, ty, 7.5), &solid(color));
            if is {
                check(ui, tx, ty, 3.4, Color::WHITE, 1.6);
            } else {
                ui.c.stroke(circle(tx, ty, 7.5), &solid(rgba(150, 153, 163, 255)), 1.0);
            }
            if free && r.clicked {
                clicked = Some(id);
            }
        }
    }
    clicked
}

/// A check mark, `s` = half its size.
fn check(ui: &mut Ui, cx: f32, cy: f32, s: f32, color: Color, width: f32) {
    let mut b = PathBuilder::new();
    b.move_to(cx - s, cy + s * 0.05);
    b.line_to(cx - s * 0.25, cy + s * 0.75);
    b.line_to(cx + s, cy - s * 0.7);
    ui.c.stroke_round(b.finish(), &solid(color), width);
}

// --- the section of the pane ------------------------------------------------------------

type Status = (Reader, Vec<String>);

#[derive(Default)]
pub struct Digitais {
    /// None until the first answer of fprintd.
    status: Option<Status>,
    asking: Option<Receiver<Status>>,
    /// A window of this section, open: when it closes, the fingers are read again.
    window: Option<std::process::Child>,
    removing: Option<Receiver<Result<(), String>>>,
    chosen: usize,
    /// The finger to take out, waiting for the yes.
    confirm: Option<String>,
    ask: Option<(Vec<String>, admin::Prompt)>,
    job: Option<Receiver<Result<(), String>>>,
    message: Option<String>,
}

impl Digitais {
    pub fn refresh(&mut self) {
        let (tx, rx) = channel();
        std::thread::spawn(move || drop(tx.send(glove_fingerprint::status())));
        self.asking = Some(rx);
    }

    pub fn sheet_open(&self) -> bool {
        self.ask.is_some() || self.confirm.is_some()
    }

    pub fn sheet(&mut self, ui: &mut Ui) {
        if let Some(finger) = self.confirm.clone() {
            let title = tr!("Remover “{}”?", finger_name(&finger));
            match ui.alert(AlertKind::Caution, &title, tr!("Este dedo deixa de ser reconhecido. Para usá-lo de novo, é preciso cadastrar outra vez."), &[tr!("Cancelar"), tr!("Remover")]) {
                None => return,
                Some(1) => {
                    let (tx, rx) = channel();
                    std::thread::spawn(move || drop(tx.send(glove_fingerprint::remove(&finger))));
                    self.removing = Some(rx);
                }
                Some(_) => {}
            }
            self.confirm = None;
            ui.redraw = true;
            return;
        }
        let Some((args, mut p)) = self.ask.take() else { return };
        match p.sheet(ui) {
            admin::Answer::Waiting => self.ask = Some((args, p)),
            admin::Answer::Cancel => {}
            admin::Answer::Password(pw) => self.job = Some(admin::run(args, Some(pw))),
        }
    }

    /// What came back from the threads and from the windows.
    fn news(&mut self) {
        if let Some(s) = self.asking.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.asking = None;
            self.status = Some(s);
        }
        if self.window.as_mut().is_some_and(|w| !matches!(w.try_wait(), Ok(None))) {
            self.window = None;
            self.refresh();
        }
        if let Some(r) = self.removing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.removing = None;
            self.message = r.err();
            self.refresh();
        }
        if let Some(r) = self.job.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.job = None;
            self.message = r.err().map(|e| tr!("Não foi possível instalar: {}", e));
            self.refresh();
        }
    }

    fn open(&mut self, what: &str) {
        self.message = None;
        self.window = std::process::Command::new(crate::outros::sibling("glove-prefs")).arg(what).spawn().ok();
    }

    /// `has_password`: a finger only opens an account that has a password too.
    pub fn ui(&mut self, ui: &mut Ui, has_password: bool) {
        if self.status.is_none() && self.asking.is_none() {
            self.refresh();
        }
        self.news();
        if self.asking.is_some() || self.window.is_some() || self.removing.is_some() || self.job.is_some() {
            ui.wake_after(Duration::from_millis(200));
        }
        let Some((reader, fingers)) = self.status.clone() else { return };
        if reader == Reader::None {
            return;
        }
        ui.space(14.0);
        ui.separator();
        ui.space(8.0);
        ui.heading(tr!("Impressão Digital"));
        ui.space(4.0);
        match reader {
            Reader::None => {}
            Reader::NoDriver(name) => ui.paragraph(&tr!("Este computador tem um leitor, {}, mas o sistema não tem o driver dele. As digitais ficam disponíveis quando o driver for instalado.", name)),
            Reader::Error(e) => ui.paragraph(&tr!("O serviço de impressão digital não respondeu: {}", e)),
            Reader::NoService(name) => {
                ui.paragraph(&tr!("Este computador tem um leitor: {}. Falta instalar o serviço de impressão digital do sistema.", name));
                ui.space(6.0);
                if std::path::Path::new("/usr/bin/apt-get").exists() {
                    ui.set_active(self.job.is_none());
                    if ui.button(tr!("Instalar…")) {
                        self.install();
                    }
                    ui.set_active(true);
                }
            }
            Reader::Ready { .. } => self.ready(ui, &fingers, has_password),
        }
        if self.job.is_some() {
            ui.space(6.0);
            ui.small(tr!("Instalando…"));
        }
        if let Some(m) = self.message.clone() {
            ui.space(6.0);
            ui.small(&m);
        }
    }

    fn install(&mut self) {
        let args: Vec<String> = ["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", "fprintd"].map(String::from).into();
        self.message = None;
        match admin::sudo_state() {
            admin::Sudo::Free => self.job = Some(admin::run(args, None)),
            admin::Sudo::No => self.message = Some(tr!("Só uma conta de administrador pode instalar programas.").into()),
            admin::Sudo::Password => self.ask = Some((args, admin::Prompt::new(tr!("Instalar o serviço de impressão digital.").into()))),
        }
    }

    fn ready(&mut self, ui: &mut Ui, fingers: &[String], has_password: bool) {
        if !has_password {
            ui.paragraph(tr!("Crie uma senha antes de cadastrar um dedo: ela continua valendo quando o leitor não puder ser usado."));
            return;
        }
        ui.paragraph(if fingers.is_empty() { tr!("Cadastre um dedo para usar o leitor. Você pode cadastrar mais de um.") } else { tr!("Os dedos cadastrados aparecem em verde.") });
        ui.space(8.0);
        let (x, y) = ui.cursor();
        let w = ui.available_width();
        hands(ui, x + ((w - HANDS_W) / 2.0).max(0.0), y, fingers, None, false);
        ui.alloc(w, HANDS_H + 6.0);
        let busy = self.window.is_some() || self.removing.is_some();
        let (mut add, mut test, mut remove) = (false, false, false);
        ui.horizontal(|ui| {
            ui.set_active(!busy && fingers.len() < FINGERS.len());
            add = ui.button(tr!("Adicionar Dedo…"));
            ui.set_active(!busy && !fingers.is_empty());
            test = ui.button(tr!("Testar Impressão Digital…"));
            ui.set_active(true);
        });
        if !fingers.is_empty() {
            ui.space(8.0);
            self.chosen = self.chosen.min(fingers.len() - 1);
            let names: Vec<String> = fingers.iter().map(|f| finger_name(f).to_string()).collect();
            ui.horizontal(|ui| {
                ui.set_active(!busy);
                ui.popup(&mut self.chosen, &names, 190.0);
                remove = ui.button(tr!("Remover"));
                ui.set_active(true);
            });
        }
        if self.removing.is_some() {
            ui.space(4.0);
            ui.small(tr!("Removendo… Se a senha for pedida, confirme na janela que abriu."));
        }
        if add {
            self.open("--fingerprint-enroll");
        } else if test {
            self.open("--fingerprint-test");
        } else if remove {
            self.message = None;
            self.confirm = Some(fingers[self.chosen].clone());
            ui.redraw = true;
        }
    }
}

// --- what the two windows share ------------------------------------------------------------

/// The big drawing: how much of it has color (going there softly), the light while it waits
/// and the shake of a finger that was not recognized.
struct Figure {
    shown: f32,
    target: f32,
    last: Instant,
    since: Instant,
    shake: Option<Instant>,
    good: bool,
}

const SHAKE: Duration = Duration::from_millis(450);

impl Figure {
    fn new() -> Self {
        Self { shown: 0.0, target: 0.0, last: Instant::now(), since: Instant::now(), shake: None, good: false }
    }

    fn draw(&mut self, ui: &mut Ui, cx: f32, cy: f32, size: f32, waiting: bool) {
        let still = glove_config::reduce_effects();
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let left = self.target - self.shown;
        let moving = left.abs() > 0.004 && !still;
        self.shown = if moving { self.shown + left * (dt * 9.0).min(1.0) } else { self.target };
        let mut dx = 0.0;
        if let Some(t) = self.shake {
            let e = t.elapsed();
            if e >= SHAKE || still {
                self.shake = None;
            } else {
                dx = (e.as_secs_f32() * 42.0).sin() * 12.0 * (1.0 - e.as_secs_f32() / SHAKE.as_secs_f32());
            }
        }
        let area = Rect::new(cx - size / 2.0 - 14.0, cy - size / 2.0 - 4.0, size + 28.0, size + 8.0);
        let mut base = if ui.theme.dark { rgba(96, 98, 107, 255) } else { rgba(188, 191, 201, 255) };
        if waiting && !still {
            base = draw::waiting(base, self.since.elapsed().as_secs_f32());
        }
        let ink = if self.good { green() } else { ui.theme.accent };
        draw::fingerprint(ui.c, cx + dx, cy, size, self.shown, base, ink);
        if moving || self.shake.is_some() {
            ui.wake_after_in(Duration::from_millis(16), area);
        } else if waiting && !still {
            ui.wake_after_in(Duration::from_millis(50), area);
        }
        if self.good && !moving {
            let (bx, by) = (cx + size * 0.32, cy + size * 0.36);
            ui.c.fill(circle(bx, by, size * 0.125), &solid(ui.theme.body_a));
            ui.c.fill(circle(bx, by, size * 0.105), &solid(green()));
            check(ui, bx, by, size * 0.045, Color::WHITE, size * 0.02);
        }
    }
}

fn centered(ui: &mut Ui, text: &str, y: f32, px: f32, bold: bool, color: Color) -> f32 {
    let w = ui.c.w;
    let mut y = y;
    for l in glove_ui::paint::chrome::wrap_lines(ui.fonts, text, px, bold, w - 60.0) {
        let tw = ui.text_width(&l, px, bold);
        ui.fonts.draw(ui.c, &l, (w - tw) / 2.0, y, px, bold, color);
        y += (px * 1.4).round();
    }
    y
}

/// The buttons at the bottom right: (secondary, main). Which one was pressed (Esc = the
/// secondary).
fn buttons(ui: &mut Ui, other: &str, main: Option<&str>) -> (bool, bool) {
    let (w, h) = (ui.c.w, ui.c.h);
    let width = |ui: &Ui, t: &str| ui.text_width(t, 13.0, false) + 44.0;
    let total = width(ui, other) + main.map_or(0.0, |m| width(ui, m) + 8.0);
    let (mut a, mut b) = (false, false);
    ui.area(Rect::new(w - total - 12.0, h - 42.0, total + 8.0, 30.0), |ui| {
        ui.horizontal(|ui| {
            a = ui.button(other);
            if let Some(m) = main {
                b = ui.default_button(m);
            }
        });
    });
    a |= ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape);
    (a, b)
}

/// What to do about a bad reading.
fn amber(ui: &Ui) -> Color {
    if ui.theme.dark { rgba(255, 170, 80, 255) } else { rgba(190, 96, 0, 255) }
}

/// What did not work.
fn red(ui: &Ui) -> Color {
    if ui.theme.dark { rgba(255, 120, 105, 255) } else { rgba(190, 40, 30, 255) }
}

fn window(title: &str, app: impl App + 'static) {
    let opts = WindowOptions { title: title.into(), app_id: "glove.Preferences".into(), size: (440, 380), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-prefs: {e}");
    }
}

// --- enrolling ---------------------------------------------------------------------------

enum Step {
    /// Choosing the finger.
    Choose,
    /// The password, in the window polkit opened.
    Password(Session),
    /// The readings: how many are done, of how many.
    Read { session: Session, done: u32, total: u32 },
    Done,
    Failed(String),
}

struct Enroll {
    fingers: Vec<String>,
    asking: Option<Receiver<Status>>,
    chosen: Option<&'static str>,
    step: Step,
    figure: Figure,
    hint: Option<&'static str>,
}

/// The finger it suggests: the index ones first, as nearly everybody uses.
fn suggest(enrolled: &[String]) -> Option<&'static str> {
    ["right-index-finger", "left-index-finger", "right-thumb", "left-thumb"].into_iter().chain(FINGERS).find(|f| !enrolled.iter().any(|e| e == f))
}

impl Enroll {
    fn ask_fingers(&mut self) {
        let (tx, rx) = channel();
        std::thread::spawn(move || drop(tx.send(glove_fingerprint::status())));
        self.asking = Some(rx);
    }

    fn begin(&mut self) {
        let Some(f) = self.chosen else { return };
        self.figure = Figure::new();
        self.hint = None;
        self.step = Step::Password(Session::enroll(f));
    }

    fn events(&mut self) {
        loop {
            let event = match &self.step {
                Step::Password(s) | Step::Read { session: s, .. } => s.poll(),
                _ => None,
            };
            let Some(event) = event else { return };
            match event {
                Event::Ready(total) => {
                    let Step::Password(session) = std::mem::replace(&mut self.step, Step::Choose) else { return };
                    self.step = Step::Read { session, done: 0, total };
                }
                Event::Stage => {
                    if let Step::Read { done, total, .. } = &mut self.step {
                        // The reader may take more readings than it said: never full before the end.
                        *done = (*done + 1).min(total.saturating_sub(1));
                        self.figure.target = *done as f32 / *total as f32;
                    }
                    self.hint = None;
                }
                Event::Retry(r) => {
                    self.hint = Some(r.text());
                }
                Event::Done => {
                    self.figure.target = 1.0;
                    self.figure.good = true;
                    self.fingers.extend(self.chosen.map(String::from));
                    self.step = Step::Done;
                }
                Event::Failed(e) => self.step = Step::Failed(e),
                Event::NoMatch | Event::Finger(_) => {}
            }
        }
    }
}

impl App for Enroll {
    fn ui(&mut self, ui: &mut Ui) {
        if let Some((_, f)) = self.asking.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.asking = None;
            self.fingers = f;
            self.chosen = suggest(&self.fingers);
        }
        self.events();
        let (w, h) = (ui.c.w, ui.c.h);
        let body = ui.theme.body_a;
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(body));
        let (ink, soft) = (ui.theme.text, ui.theme.text_dim);
        let name = self.chosen.map(finger_name).unwrap_or_default();
        match &self.step {
            Step::Choose => {
                centered(ui, tr!("Qual dedo você quer cadastrar?"), 40.0, 15.0, true, ink);
                centered(ui, tr!("Clique na ponta do dedo. Escolha um que seja fácil de encostar no leitor."), 62.0, 12.0, false, soft);
                if let Some(f) = hands(ui, (w - HANDS_W) / 2.0, 110.0, &self.fingers, self.chosen, true) {
                    self.chosen = Some(f);
                    ui.redraw = true;
                }
                centered(ui, name, 272.0, 13.0, true, ink);
                centered(ui, tr!("A senha da conta é pedida antes de começar."), 294.0, 11.5, false, soft);
                let (cancel, go) = buttons(ui, tr!("Cancelar"), Some(tr!("Continuar")));
                if cancel {
                    ui.close = true;
                } else if go {
                    self.begin();
                }
                if self.asking.is_some() {
                    ui.wake_after(Duration::from_millis(80));
                }
            }
            Step::Password(_) => {
                self.figure.draw(ui, w / 2.0, 140.0, 170.0, false);
                centered(ui, tr!("Confirme a sua senha"), 256.0, 15.0, true, ink);
                centered(ui, tr!("Digite a senha na janela que abriu para começar o cadastro."), 280.0, 12.0, false, soft);
                if buttons(ui, tr!("Cancelar"), None).0 {
                    ui.close = true;
                }
                ui.wake_after(Duration::from_millis(80));
            }
            Step::Read { done, total, .. } => {
                let (done, total) = (*done, *total);
                self.figure.draw(ui, w / 2.0, 122.0, 190.0, true);
                let title = if done == 0 { tr!("Encoste o dedo no leitor") } else { tr!("Levante o dedo e encoste de novo") };
                centered(ui, title, 244.0, 15.0, true, ink);
                // The center of the finger first, then its edges (as it is used later).
                let how = if done * 5 >= total * 3 { tr!("Agora mude um pouco a posição, para o leitor ver as bordas do dedo.") } else { tr!("Repita até o desenho ficar todo colorido.") };
                match self.hint {
                    Some(t) => {
                        let c = amber(ui);
                        centered(ui, t, 268.0, 12.5, true, c)
                    },
                    None => centered(ui, how, 268.0, 12.0, false, soft),
                };
                centered(ui, &tr!("{}: leitura {} de {}", name, done + 1, total), 308.0, 11.5, false, soft);
                if buttons(ui, tr!("Cancelar"), None).0 {
                    ui.close = true;
                }
                ui.wake_after(Duration::from_millis(50));
            }
            Step::Done => {
                self.figure.draw(ui, w / 2.0, 122.0, 190.0, false);
                centered(ui, tr!("Dedo cadastrado"), 250.0, 15.0, true, ink);
                centered(ui, &tr!("{}. Cadastre outro para ter uma opção se este não puder ser lido.", name), 274.0, 12.0, false, soft);
                let more = suggest(&self.fingers).is_some();
                let (again, end) = if more { buttons(ui, tr!("Adicionar Outro Dedo"), Some(tr!("Concluir"))) } else { (false, buttons(ui, tr!("Fechar"), None).0) };
                if ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) || end {
                    ui.close = true;
                } else if again {
                    self.chosen = suggest(&self.fingers);
                    self.step = Step::Choose;
                    ui.redraw = true;
                }
            }
            Step::Failed(e) => {
                let e = e.clone();
                self.figure.draw(ui, w / 2.0, 122.0, 190.0, false);
                centered(ui, tr!("O dedo não foi cadastrado"), 250.0, 15.0, true, ink);
                centered(ui, &e, 274.0, 12.0, false, soft);
                let (close, again) = buttons(ui, tr!("Fechar"), Some(tr!("Tentar de Novo")));
                if close {
                    ui.close = true;
                } else if again {
                    self.figure = Figure::new();
                    self.step = Step::Choose;
                    self.ask_fingers();
                    ui.redraw = true;
                }
            }
        }
    }
}

pub fn enroll_window() {
    let mut app = Enroll { fingers: Vec::new(), asking: None, chosen: suggest(&[]), step: Step::Choose, figure: Figure::new(), hint: None };
    app.ask_fingers();
    window(tr!("Cadastrar Impressão Digital"), app);
}

// --- the test -----------------------------------------------------------------------------

struct Test {
    session: Option<Session>,
    ready: bool,
    figure: Figure,
    /// The finger the reader waits for, when it says.
    finger: Option<String>,
    /// (recognized, what to say).
    result: Option<(bool, String)>,
}

impl Test {
    fn new() -> Self {
        Self { session: Some(Session::verify("")), ready: false, figure: Figure::new(), finger: None, result: None }
    }
}

impl App for Test {
    fn ui(&mut self, ui: &mut Ui) {
        while let Some(e) = self.session.as_ref().and_then(Session::poll) {
            match e {
                Event::Ready(_) => self.ready = true,
                Event::Finger(f) => self.finger = Some(f),
                Event::Retry(r) => self.result = Some((false, r.text().into())),
                Event::NoMatch => {
                    self.figure.shake = Some(Instant::now());
                    self.result = Some((false, tr!("Este dedo não foi reconhecido. Tente de novo.").into()));
                }
                Event::Done => {
                    self.figure.target = 1.0;
                    self.figure.good = true;
                    self.session = None;
                    self.result = Some((true, self.finger.as_deref().map(finger_name).unwrap_or_default().to_string()));
                }
                Event::Failed(e) => {
                    self.session = None;
                    self.result = Some((false, e));
                }
                Event::Stage => {}
            }
        }
        let (w, h) = (ui.c.w, ui.c.h);
        let body = ui.theme.body_a;
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(body));
        let (ink, soft) = (ui.theme.text, ui.theme.text_dim);
        let waiting = self.session.is_some();
        self.figure.draw(ui, w / 2.0, 122.0, 190.0, waiting && self.ready);
        if waiting {
            ui.wake_after(Duration::from_millis(50));
        }
        let good = self.figure.good;
        let title = if good {
            tr!("Impressão digital reconhecida")
        } else if waiting {
            tr!("Encoste o dedo no leitor")
        } else {
            tr!("O teste não terminou")
        };
        centered(ui, title, 250.0, 15.0, true, if good { green() } else { ink });
        match &self.result {
            Some((true, finger)) => centered(ui, finger, 274.0, 12.5, false, soft),
            Some((false, why)) => {
                let c = red(ui);
                centered(ui, why, 274.0, 12.5, true, c)
            },
            None => match &self.finger {
                Some(f) => centered(ui, &tr!("Use este dedo: {}.", finger_name(f)), 274.0, 12.0, false, soft),
                None => centered(ui, tr!("Use qualquer um dos dedos cadastrados."), 274.0, 12.0, false, soft),
            },
        };
        centered(ui, tr!("É só um teste: nada é desbloqueado."), 312.0, 11.0, false, soft);
        let (close, again) = buttons(ui, tr!("Fechar"), (!waiting).then_some(tr!("Testar de Novo")));
        if close {
            ui.close = true;
        } else if again {
            *self = Self::new();
            ui.redraw = true;
        }
    }
}

pub fn test_window() {
    window(tr!("Testar Impressão Digital"), Test::new());
}

#[cfg(test)]
mod tests {
    #[test]
    fn suggests_a_free_finger() {
        assert_eq!(super::suggest(&[]), Some("right-index-finger"));
        assert_eq!(super::suggest(&["right-index-finger".into()]), Some("left-index-finger"));
        let all: Vec<String> = super::FINGERS.iter().map(|f| f.to_string()).collect();
        assert_eq!(super::suggest(&all), None);
    }
}
