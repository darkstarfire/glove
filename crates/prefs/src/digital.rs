//! Preferências ▸ Segurança ▸ Impressão Digital: the fingers of the account, and the two
//! windows it opens, each in its own (`glove-prefs --fingerprint-enroll` and
//! `--fingerprint-test`): enrolling a finger, and testing whether it is recognized.

use glove_config::tr;
use glove_fingerprint::{draw::{self, check, green, Figure}, finger_name, Event, Reader, Session, FINGERS};
use glove_ui::{admin, ui::AlertKind, paint::draw::*, paint::tiny_skia::PathBuilder, paint::Color, run, App, Rect, Ui, WindowOptions};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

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
                check(ui.c, tx, ty, 3.4, Color::WHITE, 1.6);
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

// --- the section of the pane ------------------------------------------------------------

type Status = (Reader, Vec<String>);

/// What runs as administrator.
#[derive(Clone, Copy, PartialEq)]
enum Job {
    /// fprintd, and the driver when the reader needs one of its own.
    Install,
    /// The key of the Goodix driver, written in the reader.
    Pair,
}

impl Job {
    fn args(self) -> Vec<String> {
        let list: &[&str] = match self {
            Job::Install if glove_fingerprint::goodix_55b4() => &["sh", "-c", "export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y fprintd libfprint-goodix55b4 && { systemctl try-restart fprintd || true; }"],
            Job::Install => &["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", "fprintd"],
            // What it answers is for the message, and admin::run takes it from the errors.
            Job::Pair => &["sh", "-c", "exec /usr/lib/libfprint-goodix55b4/key.py write >&2"],
        };
        list.iter().map(|a| a.to_string()).collect()
    }
}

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
    ask: Option<(Job, admin::Prompt)>,
    /// The yes for writing the key in the reader is being asked.
    pairing: bool,
    job: Option<(Job, Receiver<Result<(), String>>)>,
    message: Option<String>,
}

impl Digitais {
    pub fn refresh(&mut self) {
        let (tx, rx) = channel();
        std::thread::spawn(move || drop(tx.send(glove_fingerprint::status())));
        self.asking = Some(rx);
    }

    pub fn sheet_open(&self) -> bool {
        self.ask.is_some() || self.confirm.is_some() || self.pairing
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
        if self.pairing {
            let text = tr!("Grava no leitor a chave que o driver usa. O pareamento do leitor com o Windows é apagado para sempre: se você ainda usa a impressão digital no Windows deste computador, ela para de funcionar lá.");
            let Some(k) = ui.alert(AlertKind::Caution, tr!("Preparar o leitor para o Glove?"), text, &[tr!("Cancelar"), tr!("Preparar")]) else { return };
            self.pairing = false;
            if k == 1 {
                self.start(Job::Pair);
            }
            ui.redraw = true;
            return;
        }
        let Some((job, mut p)) = self.ask.take() else { return };
        match p.sheet(ui) {
            admin::Answer::Waiting => self.ask = Some((job, p)),
            admin::Answer::Cancel => {}
            admin::Answer::Password(pw) => self.job = Some((job, admin::run(job.args(), Some(pw)))),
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
        if let Some((job, r)) = self.job.as_ref().and_then(|(j, rx)| Some((*j, rx.try_recv().ok()?))) {
            self.job = None;
            self.message = r.err().map(|e| match job {
                Job::Install => tr!("Não foi possível instalar: {}", e),
                Job::Pair => tr!("O leitor não foi preparado: {}", e.trim_start_matches("stop ").trim_start_matches("failed ")),
            });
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
            Reader::NoDriver(name) if glove_fingerprint::goodix_55b4() && has_apt() => {
                ui.paragraph(&tr!("Este computador tem um leitor, {}, que precisa de um driver próprio, feito pela comunidade.", name));
                ui.space(6.0);
                if self.button(ui, tr!("Instalar o Driver…")) {
                    self.start(Job::Install);
                }
            }
            Reader::NotPaired(_) => {
                ui.paragraph(tr!("O leitor ainda está pareado com o Windows. Prepare-o uma vez para cadastrar os dedos aqui."));
                ui.space(6.0);
                if self.button(ui, tr!("Preparar o Leitor…")) {
                    self.message = None;
                    self.pairing = true;
                    ui.redraw = true;
                }
            }
            Reader::NoDriver(name) => ui.paragraph(&tr!("Este computador tem um leitor, {}, mas o sistema não tem o driver dele. As digitais ficam disponíveis quando o driver for instalado.", name)),
            Reader::Error(e) => ui.paragraph(&tr!("O serviço de impressão digital não respondeu: {}", e)),
            Reader::NoService(name) => {
                ui.paragraph(&tr!("Este computador tem um leitor: {}. Falta instalar o serviço de impressão digital do sistema.", name));
                ui.space(6.0);
                if has_apt() && self.button(ui, tr!("Instalar…")) {
                    self.start(Job::Install);
                }
            }
            Reader::Ready { .. } => self.ready(ui, &fingers, has_password),
        }
        if let Some((job, _)) = self.job {
            ui.space(6.0);
            ui.small(if job == Job::Pair { tr!("Preparando o leitor…") } else { tr!("Instalando…") });
        }
        if let Some(m) = self.message.clone() {
            ui.space(6.0);
            ui.small(&m);
        }
    }

    /// A button that waits for what is running.
    fn button(&self, ui: &mut Ui, text: &str) -> bool {
        ui.set_active(self.job.is_none());
        let clicked = ui.button(text);
        ui.set_active(true);
        clicked
    }

    fn start(&mut self, job: Job) {
        self.message = None;
        match admin::sudo_state() {
            admin::Sudo::Free => self.job = Some((job, admin::run(job.args(), None))),
            admin::Sudo::No => self.message = Some(tr!("Só uma conta de administrador pode instalar programas.").into()),
            admin::Sudo::Password => {
                let why = if job == Job::Pair { tr!("Preparar o leitor de impressão digital.") } else { tr!("Instalar o serviço de impressão digital.") };
                self.ask = Some((job, admin::Prompt::new(why.into())));
            }
        }
    }

    fn ready(&mut self, ui: &mut Ui, fingers: &[String], has_password: bool) {
        if !has_password {
            ui.paragraph(tr!("Crie uma senha antes de cadastrar um dedo: ela continua valendo quando o leitor não puder ser usado."));
            return;
        }
        ui.paragraph(if fingers.is_empty() { tr!("Cadastre um dedo para usar o leitor. Você pode cadastrar mais de um.") } else { tr!("Os dedos cadastrados aparecem em verde.") });
        if !fingers.is_empty() {
            ui.small(tr!("O dedo entra no Glove e desbloqueia a tela. Depois de entrar com ele, o chaveiro ainda pede a senha uma vez."));
        }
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

fn has_apt() -> bool {
    std::path::Path::new("/usr/bin/apt-get").exists()
}

// --- what the two windows share ------------------------------------------------------------

/// The big drawing, with the frames it asks for.
fn figure(ui: &mut Ui, f: &mut draw::Figure, cy: f32, size: f32, waiting: bool) {
    let cx = ui.c.w / 2.0;
    let base = if ui.theme.dark { rgba(96, 98, 107, 255) } else { rgba(188, 191, 201, 255) };
    let colors = draw::Colors { base, ink: ui.theme.accent, behind: Some(ui.theme.body_a) };
    if let Some(d) = f.paint(ui.c, cx, cy, size, waiting, colors) {
        ui.wake_after_in(d, Rect::new(cx - size / 2.0 - 14.0, cy - size / 2.0 - 4.0, size + 28.0, size + 8.0));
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
        self.figure = Figure::default();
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
                    self.figure.touch();
                }
                Event::Touch(_) => {}
                Event::Retry(r) => {
                    self.figure.touch();
                    self.hint = Some(r.text());
                }
                Event::Done => {
                    self.figure.target = 1.0;
                    self.figure.good = true;
                    self.fingers.extend(self.chosen.map(String::from));
                    self.step = Step::Done;
                }
                Event::Failed(e) => self.step = Step::Failed(e),
                Event::NoMatch | Event::Finger(_) | Event::Rest => {}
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
                figure(ui, &mut self.figure, 140.0, 170.0, false);
                centered(ui, tr!("Confirme a sua senha"), 256.0, 15.0, true, ink);
                centered(ui, tr!("Digite a senha na janela que abriu para começar o cadastro."), 280.0, 12.0, false, soft);
                if buttons(ui, tr!("Cancelar"), None).0 {
                    ui.close = true;
                }
                ui.wake_after(Duration::from_millis(80));
            }
            Step::Read { done, total, .. } => {
                let (done, total) = (*done, *total);
                figure(ui, &mut self.figure, 122.0, 190.0, true);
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
                figure(ui, &mut self.figure, 122.0, 190.0, false);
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
                figure(ui, &mut self.figure, 122.0, 190.0, false);
                centered(ui, tr!("O dedo não foi cadastrado"), 250.0, 15.0, true, ink);
                centered(ui, &e, 274.0, 12.0, false, soft);
                let (close, again) = buttons(ui, tr!("Fechar"), Some(tr!("Tentar de Novo")));
                if close {
                    ui.close = true;
                } else if again {
                    self.figure = Figure::default();
                    self.step = Step::Choose;
                    self.ask_fingers();
                    ui.redraw = true;
                }
            }
        }
    }
}

pub fn enroll_window() {
    let mut app = Enroll { fingers: Vec::new(), asking: None, chosen: suggest(&[]), step: Step::Choose, figure: Figure::default(), hint: None };
    app.ask_fingers();
    window(tr!("Cadastrar Impressão Digital"), app);
}

// --- the test -----------------------------------------------------------------------------

struct Test {
    session: Option<Session>,
    ready: bool,
    /// The reader got hot and rests for a while.
    resting: bool,
    figure: Figure,
    /// The finger the reader waits for, when it says.
    finger: Option<String>,
    /// (recognized, what to say).
    result: Option<(bool, String)>,
}

impl Test {
    fn new() -> Self {
        Self { session: Some(Session::verify("")), ready: false, resting: false, figure: Figure::default(), finger: None, result: None }
    }
}

impl App for Test {
    fn ui(&mut self, ui: &mut Ui) {
        while let Some(e) = self.session.as_ref().and_then(Session::poll) {
            match e {
                Event::Ready(_) => (self.ready, self.resting) = (true, false),
                Event::Rest => self.resting = true,
                Event::Finger(f) => self.finger = Some(f),
                Event::Touch(on) => self.figure.read(on),
                Event::Retry(r) => self.result = Some((false, r.text().into())),
                Event::NoMatch => {
                    self.figure.wrong();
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
        figure(ui, &mut self.figure, 122.0, 190.0, waiting && self.ready);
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
            _ if self.resting => centered(ui, tr!("O leitor esquentou e está em pausa. Tente daqui a alguns minutos."), 274.0, 12.0, false, soft),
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
