//! Drivers, codecs and tools: the screens "Drivers e codecs", "Desenvolvimento" and the
//! installation, in the first-use assistant and in `glove-welcome --extras` (the button
//! of Preferences ▸ Software Update).

pub mod catalog;
pub mod backports;
pub mod hardware;
pub mod nvidia;
pub mod official;
pub mod plan;
pub mod run;
pub mod sources;
pub mod system;

use catalog::{Id, Screen};
use glove_config::tr;
use glove_ui::{
    admin::{sudo_state, Answer, Prompt, Sudo},
    paint::draw::{circle, rgba, solid},
    Rect, Ui,
};
use plan::{Part, Plan};
use run::Event;
use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use system::{Family, SystemInfo};

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Waiting,
    Running,
    Ok,
    Failed,
}

pub struct Install {
    plan: Plan,
    parts: Vec<(Part, State)>,
    rx: Option<Receiver<Event>>,
    prompt: Option<Prompt>,
    progress: Option<f32>,
    doing: String,
    pub error: Option<String>,
    pub done: bool,
}

/// A plan made elsewhere (NVIDIA's driver): what it says at the end, and itself, for "Tentar de Novo".
#[derive(Clone)]
pub struct Custom {
    pub plan: Plan,
    pub done: &'static str,
    pub ask: &'static str,
}

pub struct Extras {
    pub sys: SystemInfo,
    chosen: HashSet<Id>,
    rust_ready: bool,
    test: bool,
    pub install: Option<Install>,
    pub custom: Option<Custom>,
    /// The scrolling of the option lists: (offset, content height of the last frame), one
    /// for each screen (Drivers, Developer).
    scroll: [(f32, f32); 3],
    /// The height of the options inside the box, by screen (the last frame's: the box grows
    /// with them).
    boxed: [f32; 3],
}

/// In a test, `id` is in GLOVE_TEST_MISSING (shown as not installed, to see "Instalar…").
pub fn test_missing(id: Id) -> bool {
    std::env::var("GLOVE_TEST_MISSING").is_ok_and(|v| v.split(',').any(|k| k == id.key()))
}

fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_default()
}

impl Extras {
    pub fn new(test: bool) -> Self {
        let sys = SystemInfo::read(std::path::Path::new("/"));
        Self { sys, chosen: HashSet::new(), rust_ready: catalog::rust_ready(&home()), test, install: None, custom: None, scroll: [(0.0, 0.0); 3], boxed: [0.0; 3] }
    }

    /// Why the options are not offered here (None: they are).
    pub fn notice(&self) -> Option<&'static str> {
        if self.sys.live {
            Some(tr!("Disponível depois de instalar o Glove OS. Na sessão do pendrive nada é instalado no computador."))
        } else if !(self.sys.apt || self.sys.pkg) || self.sys.family == Family::Other {
            Some(tr!("Estas opções são para o Glove OS e para sistemas Debian e Ubuntu, que usam o APT; este sistema não usa."))
        } else {
            None
        }
    }

    fn installed(&self, id: Id) -> bool {
        // Test (GLOVE_TEST=1 GLOVE_TEST_MISSING=codecs,nvidia): those count as not installed.
        if self.test && test_missing(id) {
            return false;
        }
        id.installed(&self.sys, self.rust_ready)
    }

    fn set(&mut self, id: Id, on: bool) {
        if on {
            self.chosen.insert(id);
            // What it needs comes along.
            if let Some(r) = id.requires() {
                if !self.installed(r) {
                    self.chosen.insert(r);
                }
            }
            if id.needs_repos(self.sys.family) && !self.installed(Id::Repos) {
                self.chosen.insert(Id::Repos);
            }
            // Turning the sources on marks what the hardware of this computer asks for.
            if id == Id::Repos {
                for h in [Id::Nvidia, Id::AmdGraphics, Id::Wireless, Id::Microcode] {
                    if h.shown(&self.sys) && !self.installed(h) {
                        self.chosen.insert(h);
                    }
                }
            }
        } else {
            self.chosen.remove(&id);
            // Without the sources, what comes from them goes too.
            if id == Id::Repos {
                let fam = self.sys.family;
                self.chosen.retain(|i| !i.needs_repos(fam));
            }
            if id == Id::Build {
                self.chosen.remove(&Id::GloveRust);
            }
        }
    }

    /// Chooses `id` (and what it needs), as a click on its box does: `--install`.
    pub fn choose(&mut self, id: Id) {
        if id.shown(&self.sys) && !self.installed(id) {
            self.set(id, true);
        }
    }

    /// One option: the check box and the sentence under it.
    fn option(&mut self, ui: &mut Ui, id: Id) {
        let installed = self.installed(id);
        let mut on = installed || self.chosen.contains(&id);
        ui.set_active(!installed);
        if ui.checkbox(&mut on, id.name()) {
            self.set(id, on);
        }
        ui.set_active(true);
        let about = id.about(self.sys.family);
        let text = if installed { format!("{} {}", tr!("Instalado."), about) } else { about.to_string() };
        ui.indent(20.0, |ui| ui.small_wrapped(&text));
        if id == Id::Nvidia && self.sys.secure_boot && !installed {
            ui.indent(20.0, |ui| {
                ui.small_wrapped(tr!("O Secure Boot está ligado: o driver só carrega depois de registrar a chave dele (MOK). Veja wiki.debian.org/SecureBoot."));
            });
        }
        ui.space(6.0);
    }

    /// "Drivers e codecs" (`Screen::Drivers`), "Jogos" or "Desenvolvimento", from `top` down to
    /// `bottom` (above the step dots and the buttons): with more options than fit (as on a
    /// computer with an NVIDIA card and firmwares), the list scrolls.
    pub fn options_ui(&mut self, ui: &mut Ui, screen: Screen, top: f32, bottom: f32) {
        let w = ui.c.w;
        if let Some(n) = self.notice() {
            ui.area(Rect::new(60.0, top, w - 120.0, 80.0), |ui| ui.small_wrapped(n));
            return;
        }
        let ids: Vec<Id> = Id::ALL.iter().copied().filter(|i| i.screen() == screen && i.shown(&self.sys) && !Id::LANGUAGES.contains(i)).collect();
        if ids.is_empty() && screen == Screen::Games {
            ui.area(Rect::new(60.0, top, w - 120.0, 80.0), |ui| ui.small_wrapped(tr!("Neste sistema, os jogos vêm pela loja de apps dele.")));
            return;
        }
        let k = match screen {
            Screen::Drivers => 0,
            Screen::Games => 1,
            Screen::Developer => 2,
        };
        let (mut offset, content) = self.scroll[k];
        // In the embossed box of the panels (as the Keyboard of the Preferences): the box as
        // tall as the options, the whole page scrolling with the bar at the window's edge.
        let boxed = self.boxed[k];
        let mut measured = boxed;
        let view = Rect::new(0.0, top, w, (bottom - top).max(60.0));
        let used = ui.scroll_view(view, &mut offset, content, |ui| {
            let (_, y0) = ui.cursor();
            let box_h = boxed.max(40.0) + 24.0;
            ui.group_box(Rect::new(40.0, y0, w - 80.0, box_h));
            let (_, h) = ui.area_size(Rect::new(56.0, y0 + 12.0, w - 112.0, 0.0), |ui| {
                for id in ids {
                    self.option(ui, id);
                }
                if screen == Screen::Developer {
                    self.languages_ui(ui);
                }
            });
            measured = h;
            ui.alloc(w, box_h + 12.0);
        });
        if (measured - boxed).abs() > 0.5 {
            // The box follows the options in the next frame.
            ui.wake_after(std::time::Duration::ZERO);
        }
        self.boxed[k] = measured;
        self.scroll[k] = (offset, used);
    }

    /// The languages of "Desenvolvimento", three to a row, where the list is now.
    fn languages_ui(&mut self, ui: &mut Ui) {
        ui.space(4.0);
        let (x0, y) = ui.cursor();
        let width = ui.available_width();
        ui.fonts.draw(ui.c, tr!("Linguagens"), x0 + 2.0, y + 12.0, 12.0, true, rgba(40, 40, 44, 255));
        let col = width / 3.0;
        for (k, id) in Id::LANGUAGES.iter().enumerate() {
            let r = Rect::new(x0 + (k % 3) as f32 * col, y + 22.0 + (k / 3) as f32 * 40.0, col - 8.0, 38.0);
            let installed = self.installed(*id);
            let mut on = installed || self.chosen.contains(id);
            ui.area(r, |ui| {
                ui.set_active(!installed);
                if ui.checkbox(&mut on, id.name()) {
                    self.set(*id, on);
                }
                ui.set_active(true);
                let pk = if installed { tr!("Instalado").to_string() } else { id.packages(&self.sys).join(", ") };
                let pk = ui.fonts.ellipsize(&pk, 11.0, false, r.w - 22.0);
                ui.indent(20.0, |ui| ui.small(&pk));
            });
        }
        let rows = Id::LANGUAGES.len().div_ceil(3);
        ui.space(22.0 + rows as f32 * 40.0);
    }

    /// What runs with the choices of now (without what is already there).
    pub fn plan(&self) -> Plan {
        let chosen: Vec<Id> = Id::ALL.iter().copied().filter(|i| self.chosen.contains(i) && !self.installed(*i)).collect();
        plan::build(&chosen, &self.sys)
    }

    /// Something to install.
    pub fn has_work(&self) -> bool {
        if let Some(c) = &self.custom {
            return !c.plan.is_empty();
        }
        self.notice().is_none() && !self.plan().is_empty()
    }

    /// Starts the installation (asks the password first when the sudo needs it).
    pub fn begin(&mut self) {
        let plan = match &self.custom {
            Some(c) => c.plan.clone(),
            None => self.plan(),
        };
        self.begin_plan(plan);
    }

    /// Starts a plan.
    fn begin_plan(&mut self, plan: Plan) {
        let ask = self.custom.as_ref().map(|c| c.ask).unwrap_or(tr!("Instalar os drivers, codecs e ferramentas escolhidos."));
        let parts = plan.parts.iter().map(|p| (*p, State::Waiting)).collect();
        let mut inst = Install { plan, parts, rx: None, prompt: None, progress: None, doing: String::new(), error: None, done: false };
        if self.test || !inst.plan.needs_admin() {
            inst.rx = Some(run::start(&inst.plan, None, self.test));
        } else {
            match sudo_state() {
                Sudo::Free => inst.rx = Some(run::start(&inst.plan, None, false)),
                Sudo::Password => inst.prompt = Some(Prompt::new(ask.into())),
                Sudo::No => {
                    inst.error = Some(tr!("Esta conta não pode instalar programas: peça a quem administra o computador.").into());
                    inst.done = true;
                }
            }
        }
        self.install = Some(inst);
    }

    /// The installation screen. True while it is running (no going back or forward).
    pub fn install_ui(&mut self, ui: &mut Ui, top: f32) -> bool {
        let w = ui.c.w;
        let Some(inst) = &mut self.install else { return false };
        if let Some(p) = &mut inst.prompt {
            match p.sheet(ui) {
                Answer::Waiting => {}
                Answer::Cancel => {
                    inst.prompt = None;
                    inst.error = Some(tr!("A instalação foi cancelada.").into());
                    inst.done = true;
                }
                Answer::Password(pw) => {
                    inst.prompt = None;
                    inst.rx = Some(run::start(&inst.plan, Some(pw), false));
                }
            }
        }
        if let Some(rx) = &inst.rx {
            let mut finished = None;
            for ev in rx.try_iter() {
                let set = |parts: &mut Vec<(Part, State)>, p: Part, s: State| {
                    if let Some(x) = parts.iter_mut().find(|x| x.0 == p) {
                        x.1 = s;
                    }
                };
                match ev {
                    Event::Start(p) => {
                        set(&mut inst.parts, p, State::Running);
                        inst.progress = None;
                        inst.doing.clear();
                    }
                    Event::Ok(p) => set(&mut inst.parts, p, State::Ok),
                    Event::Fail(p) => set(&mut inst.parts, p, State::Failed),
                    Event::Progress(f, t) => {
                        inst.progress = Some(f.clamp(0.0, 1.0));
                        inst.doing = t;
                    }
                    Event::Line(l) => inst.doing = l.trim().to_string(),
                    Event::Done(r) => finished = Some(r),
                }
            }
            if let Some(r) = finished {
                inst.rx = None;
                inst.done = true;
                if let Err(e) = r {
                    inst.error = Some(if e.trim().is_empty() { tr!("Algo deu errado.").to_string() } else { e });
                }
            } else {
                ui.wake_after(std::time::Duration::from_millis(100));
            }
        }
        // The parts, each with its state, in the box of the options.
        let rows = inst.parts.len() as f32 * 28.0;
        ui.group_box(Rect::new(40.0, top - 8.0, w - 80.0, rows + 96.0));
        let mut y = top + 18.0;
        for (p, s) in &inst.parts {
            let cx = 70.0;
            match s {
                State::Running => ui.spinner_at(cx, y - 4.0, 14.0),
                State::Ok => {
                    ui.c.fill(circle(cx, y - 4.0, 7.0), &solid(rgba(40, 150, 70, 255)));
                    ui.fonts.draw(ui.c, "✓", cx - 4.5, y, 11.0, true, rgba(255, 255, 255, 255));
                }
                State::Failed => {
                    ui.c.fill(circle(cx, y - 4.0, 7.0), &solid(rgba(200, 50, 40, 255)));
                    ui.fonts.draw(ui.c, "!", cx - 2.0, y, 11.0, true, rgba(255, 255, 255, 255));
                }
                State::Waiting => ui.c.fill(circle(cx, y - 4.0, 3.0), &solid(rgba(170, 170, 176, 255))),
            }
            let ink = if *s == State::Waiting { rgba(120, 120, 126, 255) } else { rgba(25, 25, 28, 255) };
            ui.fonts.draw(ui.c, p.label(), 88.0, y, 13.0, *s == State::Running, ink);
            y += 28.0;
        }
        let running = inst.rx.is_some() || inst.prompt.is_some();
        y += 8.0;
        if running && inst.rx.is_some() {
            let installing = inst.parts.iter().any(|(p, s)| *p == Part::Install && *s == State::Running);
            ui.progress_in(Rect::new(60.0, y, w - 120.0, 12.0), if installing { inst.progress } else { None });
            let t = ui.fonts.ellipsize(&inst.doing, 11.0, false, w - 120.0);
            ui.fonts.draw(ui.c, &t, 60.0, y + 30.0, 11.0, false, rgba(90, 90, 96, 255));
        } else if inst.done {
            let (msg, col) = match &inst.error {
                None => (self.custom.as_ref().map(|c| c.done).unwrap_or(tr!("Tudo instalado. Alguns drivers só passam a valer depois de reiniciar o computador.")).to_string(), rgba(30, 110, 50, 255)),
                Some(e) => (format!("{} {e}", tr!("Não deu certo:")), rgba(180, 40, 40, 255)),
            };
            ui.area(Rect::new(60.0, y, w - 120.0, 60.0), |ui| {
                let words = msg.clone();
                let max = ui.available_width();
                let mut line = String::new();
                let mut ly = 0.0;
                let (x0, y0) = ui.cursor();
                for word in words.split_whitespace() {
                    let t = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                    if ui.fonts.measure(&t, 12.0, false) > max && !line.is_empty() {
                        ui.fonts.draw(ui.c, &line, x0, y0 + 12.0 + ly, 12.0, false, col);
                        ly += 17.0;
                        line = word.to_string();
                    } else {
                        line = t;
                    }
                }
                ui.fonts.draw(ui.c, &line, x0, y0 + 12.0 + ly, 12.0, false, col);
            });
        }
        running
    }

    /// The installation ended with an error ("Tentar de Novo").
    pub fn failed(&self) -> bool {
        self.install.as_ref().is_some_and(|i| i.done && i.error.is_some())
    }

    /// Again, reading the system anew (what went in is not installed twice).
    pub fn retry(&mut self) {
        self.sys = SystemInfo::read(std::path::Path::new("/"));
        self.rust_ready = catalog::rust_ready(&home());
        self.begin();
    }
}

