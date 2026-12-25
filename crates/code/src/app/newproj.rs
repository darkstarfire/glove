//! The windows that create Java things: New Project (as the wizard of the Eclipse: plain Java,
//! Maven, Gradle and Spring Boot with the dependencies of the Spring Initializr) and New Java
//! Class (class, interface, enum, record, annotation or JUnit test, with its package).

use crate::core::java::{self, FileKind, Initializr, Kind, NewProject};
use crate::core::web::{self, Creator, WebOptions};
use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::{Choice, FileBrowser, Rect, Ui, WindowOptions};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

pub const PROJECT_WIN: u32 = 3;
pub const FILE_WIN: u32 = 4;

pub fn project_window() -> WindowOptions {
    WindowOptions { title: tr!("Novo Projeto").into(), app_id: "glove.Code".into(), size: (700, 470), fixed: false, min_size: Some((600, 430)) }
}

pub fn file_window() -> WindowOptions {
    WindowOptions { title: tr!("Novo Arquivo Java").into(), app_id: "glove.Code".into(), size: (460, 200), fixed: true, min_size: None }
}

const KINDS: [Kind; 4] = [Kind::Plain, Kind::Maven, Kind::Gradle, Kind::Spring];
/// The pages after the Java ones: the web project and the full stack.
const WEB: usize = 4;
const FULL: usize = 5;
const PAGES: usize = 6;

fn page_name(i: usize) -> &'static str {
    match i {
        WEB => tr!("Projeto Web"),
        FULL => tr!("Full stack"),
        _ => kind_name(KINDS[i]),
    }
}

fn page_note(i: usize) -> &'static str {
    match i {
        WEB => tr!("Next.js, Vite (React, Vue, Svelte…), Angular, SvelteKit ou Nuxt."),
        FULL => tr!("Spring Boot em backend/ e um front-end em frontend/, ligados."),
        _ => kind_note(KINDS[i]),
    }
}

/// What the app runs in the terminal for a web project: the command line, the folder it
/// runs in, then what is done when it ends.
#[derive(Clone, Debug)]
pub enum WebJob {
    Web(WebOptions),
    /// The back-end is created already (in `dir/backend`).
    Full { dir: PathBuf, front: WebOptions, package: String },
}

impl WebJob {
    pub fn command(&self) -> (PathBuf, String) {
        match self {
            WebJob::Web(o) => (o.parent.clone(), web::command(o)),
            WebJob::Full { dir, front, .. } => (dir.clone(), web::command(front)),
        }
    }

    /// When the creator ended: the last touches; the folder and the file to open.
    pub fn finish(&self) -> Result<(PathBuf, PathBuf), String> {
        match self {
            WebJob::Web(o) => {
                web::after_create(o)?;
                Ok((o.dir(), web::main_file(o)))
            }
            WebJob::Full { dir, front, package } => {
                web::after_create(front)?;
                web::wire_full_stack(dir, front.creator, package, &front.pm)?;
                Ok((dir.clone(), dir.join("README.md")))
            }
        }
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Plain => tr!("Projeto Java"),
        Kind::Maven => tr!("Projeto Maven"),
        Kind::Gradle => tr!("Projeto Gradle"),
        Kind::Spring => tr!("Spring Boot"),
    }
}

fn kind_note(k: Kind) -> &'static str {
    match k {
        Kind::Plain => tr!("Como o do Eclipse: src, bin e as bibliotecas em lib."),
        Kind::Maven => tr!("pom.xml, src/main/java, os testes com o JUnit."),
        Kind::Gradle => tr!("build.gradle, src/main/java, os testes com o JUnit."),
        Kind::Spring => tr!("Pelo Spring Initializr (start.spring.io), com as dependências que você escolher."),
    }
}

/// What the window says to the app.
pub enum Done {
    None,
    Cancel,
    /// The project was created: its folder and the file to open.
    Created(PathBuf, PathBuf),
    /// A web project: its creator runs in the terminal of the window.
    Web(WebJob),
}

pub struct ProjectWin {
    kind: usize,
    name: String,
    parent: String,
    group: String,
    package: String,
    /// The package was typed (no longer follows the group and the name).
    package_typed: bool,
    javas: Vec<u32>,
    java: usize,
    spring_gradle: usize,
    meta: Option<Initializr>,
    meta_rx: Option<Receiver<Result<Initializr, String>>>,
    meta_error: Option<String>,
    boot: usize,
    search: String,
    chosen: Vec<String>,
    scroll: f32,
    error: Option<String>,
    working: Option<Receiver<Result<(PathBuf, PathBuf), String>>>,
    sheet: Option<FileBrowser>,
    fresh: bool,
    /// The web page: the creator and its options.
    creator: usize,
    vite: usize,
    style: usize,
    pms: Vec<&'static str>,
    pm: usize,
    ts: bool,
    tailwind: bool,
    eslint: bool,
    app_router: bool,
    src_dir: bool,
    routing: bool,
    node: Option<(u32, u32)>,
    /// Full stack: the back-end is being made (the front-end runs after it).
    full_rx: Option<Receiver<Result<WebJob, String>>>,
}

/// A path with the home as `~`.
fn home_short(p: &Path) -> String {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    match p.strip_prefix(&home) {
        Ok(r) if !home.as_os_str().is_empty() => format!("~/{}", r.display()),
        _ => p.display().to_string(),
    }
}

/// Where projects go by default: ~/Projetos (or ~/projetos, ~/Projects), else the home.
pub fn default_parent() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    for d in ["Projetos", "projetos", "Projects", "projects", "workspace"] {
        if home.join(d).is_dir() {
            return home.join(d);
        }
    }
    home
}

impl ProjectWin {
    pub fn new(parent: Option<PathBuf>) -> Self {
        let mut javas: Vec<u32> = crate::core::servers::system_jdks().iter().map(|(m, _)| *m).collect();
        for v in [25, 21, 17] {
            if !javas.contains(&v) {
                javas.push(v);
            }
        }
        Self {
            kind: 1,
            name: "demo".into(),
            parent: parent.unwrap_or_else(default_parent).display().to_string(),
            group: "com.exemplo".into(),
            package: "com.exemplo.demo".into(),
            package_typed: false,
            javas,
            java: 0,
            spring_gradle: 0,
            meta: None,
            meta_rx: None,
            meta_error: None,
            boot: 0,
            search: String::new(),
            chosen: Vec::new(),
            scroll: 0.0,
            error: None,
            working: None,
            sheet: None,
            fresh: true,
            creator: 0,
            vite: 0,
            style: 0,
            pms: { let p = web::package_managers(); if p.is_empty() { vec!["npm"] } else { p } },
            pm: 0,
            ts: true,
            tailwind: true,
            eslint: true,
            app_router: true,
            src_dir: true,
            routing: true,
            full_rx: None,
            node: web::node_version(),
        }
    }

    /// Something arrives from a thread (wakes the window by the tick).
    pub fn waiting(&self) -> bool {
        self.meta_rx.is_some() || self.working.is_some() || self.full_rx.is_some()
    }

    fn kind(&self) -> Kind {
        // The full stack has a Spring Boot inside; the web page none (its fields are its own).
        KINDS[self.kind.min(3)]
    }

    fn web_options(&self, name: &str, parent: &Path) -> WebOptions {
        let mut o = WebOptions::new(web::CREATORS[self.creator], name, parent);
        o.pm = self.pms.get(self.pm).copied().unwrap_or("npm").into();
        o.typescript = self.ts;
        o.tailwind = self.tailwind;
        o.eslint = self.eslint;
        o.app_router = self.app_router;
        o.src_dir = self.src_dir;
        o.vite = web::VITE[self.vite].0.into();
        o.style = ["css", "scss", "sass", "less"][self.style].into();
        o.routing = self.routing;
        o
    }

    /// The fields of the front-end (the web page and the full stack).
    fn web_fields(&mut self, ui: &mut Ui, lw: f32) {
        let names: Vec<String> = web::CREATORS.iter().map(|c| c.name().to_string()).collect();
        ui.form_row(if self.kind == FULL { tr!("Front-end") } else { tr!("Criador") }, lw, |ui| {
            ui.popup(&mut self.creator, &names, 160.0);
        });
        let c = web::CREATORS[self.creator];
        if c == Creator::Vite {
            let fw: Vec<String> = web::VITE.iter().map(|v| v.1.to_string()).collect();
            ui.form_row(tr!("Framework"), lw, |ui| {
                ui.popup(&mut self.vite, &fw, 160.0);
            });
        }
        if c == Creator::Angular {
            let st: Vec<String> = ["CSS", "SCSS", "Sass", "Less"].iter().map(|s| s.to_string()).collect();
            ui.form_row(tr!("Estilos"), lw, |ui| {
                ui.popup(&mut self.style, &st, 100.0);
            });
        }
        ui.form_row(tr!("Opções"), lw, |ui| {
            ui.horizontal(|ui| {
                if c.has_typescript_choice() {
                    ui.checkbox(&mut self.ts, "TypeScript");
                }
                if c.has_tailwind() {
                    ui.checkbox(&mut self.tailwind, "Tailwind CSS");
                }
                if c.has_eslint() {
                    ui.checkbox(&mut self.eslint, "ESLint");
                }
                if c == Creator::Angular {
                    ui.checkbox(&mut self.routing, tr!("Rotas"));
                }
            });
        });
        if c == Creator::Next {
            ui.form_row("", lw, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.app_router, "App Router");
                    ui.checkbox(&mut self.src_dir, tr!("Pasta src/"));
                });
            });
        }
        let pms: Vec<String> = self.pms.iter().map(|p| p.to_string()).collect();
        ui.form_row(tr!("Pacotes com"), lw, |ui| {
            ui.popup(&mut self.pm, &pms, 100.0);
        });
        let (mj, mn) = c.min_node();
        match self.node {
            None => ui.form_note(lw, tr!("Falta o Node.js (apt install nodejs npm).")),
            Some((a, b)) if (a, b) < (mj, mn) => ui.form_note(lw, &tr!("O {} pede o Node.js {}.{} ou mais novo; este é o {}.{}.", c.name(), mj, mn, a, b)),
            _ => ui.form_note(lw, tr!("O criador roda no terminal; o projeto abre ao fim.")),
        }
    }

    fn ask_metadata(&mut self) {
        if self.meta.is_some() || self.meta_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(java::initializr_metadata());
        });
        self.meta_rx = Some(rx);
        self.meta_error = None;
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        // What came from the threads.
        if let Some(rx) = &self.meta_rx {
            if let Ok(r) = rx.try_recv() {
                self.meta_rx = None;
                match r {
                    Ok(m) => {
                        self.boot = m.boots.iter().position(|b| b.0 == m.boot_default).unwrap_or(0);
                        // The Java versions Spring takes.
                        if !m.javas.is_empty() {
                            let cur = self.javas.get(self.java).copied();
                            self.javas = m.javas.clone();
                            self.java = cur.and_then(|c| self.javas.iter().position(|j| *j == c)).unwrap_or(0);
                        }
                        self.meta = Some(m);
                    }
                    Err(e) => self.meta_error = Some(e),
                }
            }
        }
        if let Some(rx) = &self.working {
            if let Ok(r) = rx.try_recv() {
                self.working = None;
                match r {
                    Ok((dir, file)) => return Done::Created(dir, file),
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if let Some(fb) = &mut self.sheet {
            if let Some(c) = ui.file_sheet(fb) {
                if let Choice::Picked(p) = c {
                    self.parent = p.display().to_string();
                }
                self.sheet = None;
            }
            return Done::None;
        }
        let (w, h) = (ui.c.w, ui.c.h);
        let dark = ui.theme.dark;
        let side = 200.0;
        let side_bg = if dark { rgba(37, 38, 41, 255) } else { rgba(238, 239, 242, 255) };
        let sel = if dark { rgba(38, 79, 120, 255) } else { rgba(204, 224, 250, 255) };
        let text = ui.theme.text;
        let dim = if dark { rgba(150, 154, 160, 255) } else { rgba(110, 114, 120, 255) };
        ui.c.fill_rect(0.0, 0.0, side, h, &solid(side_bg));
        ui.c.vline(side, 0.0, h, if dark { rgba(18, 18, 20, 255) } else { rgba(210, 212, 216, 255) });
        for i in 0..PAGES {
            let r = Rect::new(8.0, 10.0 + i as f32 * 52.0 + if i >= WEB { 10.0 } else { 0.0 }, side - 16.0, 48.0);
            let hit = ui.hit(r);
            if i == self.kind {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 6.0), &solid(sel));
            } else if hit.hover {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 6.0), &solid(rgba(128, 128, 128, 30)));
            }
            ui.fonts.draw(ui.c, page_name(i), r.x + 10.0, r.y + 19.0, 13.0, true, text);
            let note = ui.fonts.ellipsize(page_note(i), 11.0, false, r.w - 20.0);
            ui.fonts.draw(ui.c, &note, r.x + 10.0, r.y + 37.0, 11.0, false, dim);
            if hit.clicked && self.working.is_none() && self.full_rx.is_none() {
                self.kind = i;
                self.error = None;
            }
        }
        if self.kind() == Kind::Spring && self.kind != WEB {
            self.ask_metadata();
        }
        if let Some(rx) = &self.full_rx {
            if let Ok(r) = rx.try_recv() {
                self.full_rx = None;
                match r {
                    Ok(job) => return Done::Web(job),
                    Err(e) => self.error = Some(e),
                }
            }
        }
        let page = self.kind;
        let kind = self.kind();
        let lw = 150.0;
        let body = Rect::new(side + 20.0, 14.0, w - side - 40.0, h - 70.0);
        let mut choose_folder = false;
        let fresh = std::mem::take(&mut self.fresh);
        let mut list_rect = None;
        let web_page = page == WEB;
        ui.area(body, |ui| {
            ui.heading(page_name(page));
            ui.space(4.0);
            ui.form_row(tr!("Nome do projeto"), lw, |ui| {
                let before = self.name.clone();
                let r = ui.alloc(260.0, 22.0);
                let n = self.name.chars().count();
                if fresh { ui.text_field_in_selected(r, &mut self.name, true, 0..n) } else { ui.text_field_in(r, &mut self.name, false) };
                if self.name != before && !self.package_typed {
                    self.package = java::package_for(&self.group, &self.name);
                }
            });
            ui.form_row(tr!("Pasta"), lw, |ui| {
                ui.horizontal(|ui| {
                    ui.text_field(&mut self.parent, 200.0);
                    if ui.small_button(tr!("Escolher…")) {
                        choose_folder = true;
                    }
                });
            });
            let full = Path::new(self.parent.trim()).join(self.name.trim());
            ui.form_note(lw, &tr!("O projeto fica em {}", home_short(&full)));
            if web_page {
                self.web_fields(ui, lw);
                return;
            }
            if kind != Kind::Plain {
                ui.form_row(tr!("Grupo (groupId)"), lw, |ui| {
                    let before = self.group.clone();
                    ui.text_field(&mut self.group, 260.0);
                    if self.group != before && !self.package_typed {
                        self.package = java::package_for(&self.group, &self.name);
                    }
                });
            }
            ui.form_row(tr!("Pacote"), lw, |ui| {
                let before = self.package.clone();
                ui.text_field(&mut self.package, 260.0);
                if self.package != before {
                    self.package_typed = true;
                }
            });
            ui.form_row(tr!("Versão do Java"), lw, |ui| {
                let opts: Vec<String> = self.javas.iter().map(|j| j.to_string()).collect();
                ui.popup(&mut self.java, &opts, 90.0);
            });
            if page == FULL {
                if let Some(m) = &self.meta {
                    let boots: Vec<String> = m.boots.iter().map(|b| b.1.clone()).collect();
                    ui.form_row(tr!("Spring Boot"), lw, |ui| {
                        ui.popup(&mut self.boot, &boots, 120.0);
                    });
                } else {
                    let msg = self.meta_error.clone().unwrap_or_else(|| tr!("Perguntando ao Spring Initializr…").to_string());
                    ui.form_note(lw, &msg);
                }
                self.web_fields(ui, lw);
                return;
            }
            if kind == Kind::Spring {
                ui.form_row(tr!("Construir com"), lw, |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_group(&mut self.spring_gradle, &["Maven", "Gradle"]);
                    });
                });
                match &self.meta {
                    Some(m) => {
                        let boots: Vec<String> = m.boots.iter().map(|b| b.1.clone()).collect();
                        ui.form_row(tr!("Spring Boot"), lw, |ui| {
                            ui.popup(&mut self.boot, &boots, 120.0);
                        });
                        ui.form_row(tr!("Dependências"), lw, |ui| {
                            ui.search_field(&mut self.search, tr!("Buscar (web, jpa, security…)"), 260.0);
                        });
                        let cy = ui.cursor().1;
                        let r = ui.alloc(ui.available_width(), (h - 64.0 - cy - 22.0).max(60.0));
                        list_rect = Some(r);
                    }
                    None => {
                        let msg = self.meta_error.clone().unwrap_or_else(|| tr!("Perguntando ao Spring Initializr…").to_string());
                        ui.form_note(lw, &msg);
                    }
                }
            }
        });
        if let Some(r) = list_rect {
            self.deps_list(ui, r, dark, text, dim);
        }
        // The bottom: the error, Cancel and Create.
        let by = h - 46.0;
        let mut out = Done::None;
        if let Some(e) = &self.error {
            let e = ui.fonts.ellipsize(e, 12.0, false, w - side - 260.0);
            ui.fonts.draw(ui.c, &e, side + 20.0, by + 18.0, 12.0, false, rgba(220, 60, 60, 255));
        } else if self.working.is_some() || self.full_rx.is_some() {
            ui.fonts.draw(ui.c, tr!("Criando o projeto…"), side + 20.0, by + 18.0, 12.0, false, dim);
        }
        let mut create = false;
        ui.area(Rect::new(w - 230.0, by, 220.0, 32.0), |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr!("Cancelar")) {
                    out = Done::Cancel;
                }
                if ui.button(tr!("Criar")) {
                    create = true;
                }
            });
        });
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            out = Done::Cancel;
        }
        if ui.keys().iter().any(|k| k.combo == "Return") {
            create = true;
        }
        if choose_folder {
            self.sheet = Some(FileBrowser::folder(Some(PathBuf::from(self.parent.trim()))));
        }
        if create && self.working.is_none() && self.full_rx.is_none() {
            self.start();
        }
        out
    }

    fn deps_list(&mut self, ui: &mut Ui, r: Rect, dark: bool, text: glove_ui::paint::Color, dim: glove_ui::paint::Color) {
        let Some(m) = &self.meta else { return };
        let q = self.search.trim().to_lowercase();
        let shown: Vec<&(String, String, String, String)> = m.deps.iter().filter(|d| q.is_empty() || d.2.to_lowercase().contains(&q) || d.1.contains(&q) || d.3.to_lowercase().contains(&q) || d.0.to_lowercase().contains(&q)).collect();
        let border = if dark { rgba(70, 72, 78, 255) } else { rgba(200, 202, 208, 255) };
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(border));
        ui.c.fill(rrect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, 4.0), &solid(if dark { rgba(30, 31, 34, 255) } else { rgba(255, 255, 255, 255) }));
        let row = 34.0;
        let content = shown.len() as f32 * row;
        self.scroll = (self.scroll + ui.scroll_in(r)).clamp(0.0, (content - r.h + 4.0).max(0.0));
        let s = ui.c.scale;
        let old = ui.c.clip();
        ui.c.set_clip(Some([(r.x * s) as i32, ((r.y + 1.0) * s) as i32, ((r.x + r.w) * s) as i32, ((r.y + r.h - 1.0) * s) as i32]));
        let mut toggle = None;
        for (i, d) in shown.iter().enumerate() {
            let y = r.y + 2.0 + i as f32 * row - self.scroll;
            if y + row < r.y || y > r.y + r.h {
                continue;
            }
            let rr = Rect::new(r.x + 2.0, y, r.w - 4.0, row);
            let on = self.chosen.contains(&d.1);
            let hit = ui.hit(rr);
            if hit.hover {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(rgba(128, 128, 128, 25)));
            }
            // The check box.
            let bx = Rect::new(rr.x + 8.0, rr.y + 9.0, 15.0, 15.0);
            ui.c.fill(rrect(bx.x, bx.y, bx.w, bx.h, 3.0), &solid(if on { ui.theme.accent } else { border }));
            if !on {
                ui.c.fill(rrect(bx.x + 1.0, bx.y + 1.0, bx.w - 2.0, bx.h - 2.0, 2.0), &solid(if dark { rgba(30, 31, 34, 255) } else { rgba(255, 255, 255, 255) }));
            } else {
                ui.fonts.draw(ui.c, "✓", bx.x + 2.5, bx.y + 12.0, 11.0, true, rgba(255, 255, 255, 255));
            }
            let name = format!("{}  ", d.2);
            ui.fonts.draw(ui.c, &name, rr.x + 32.0, rr.y + 14.0, 12.5, true, text);
            let gw = ui.fonts.measure(&name, 12.5, true);
            ui.fonts.draw(ui.c, &d.0, rr.x + 32.0 + gw, rr.y + 14.0, 11.0, false, dim);
            let desc = ui.fonts.ellipsize(&d.3, 11.0, false, rr.w - 44.0);
            ui.fonts.draw(ui.c, &desc, rr.x + 32.0, rr.y + 28.0, 11.0, false, dim);
            if hit.clicked {
                toggle = Some(d.1.clone());
            }
        }
        ui.c.set_clip(old);
        if let Some(id) = toggle {
            if let Some(i) = self.chosen.iter().position(|x| *x == id) {
                self.chosen.remove(i);
            } else {
                self.chosen.push(id);
            }
        }
        // The chosen ones, under the list.
        if !self.chosen.is_empty() {
            let names: Vec<String> = self.chosen.iter().map(|id| m.deps.iter().find(|d| d.1 == *id).map(|d| d.2.clone()).unwrap_or_else(|| id.clone())).collect();
            let line = tr!("Escolhidas: {}", names.join(", "));
            let line = ui.fonts.ellipsize(&line, 11.5, false, r.w);
            ui.fonts.draw(ui.c, &line, r.x, r.y + r.h + 15.0, 11.5, false, text);
        }
    }

    fn start(&mut self) {
        let kind = self.kind();
        let name = self.name.trim().to_string();
        if self.kind == WEB || self.kind == FULL {
            // npm names: small letters, digits, - _ .
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c)) {
                self.error = Some(tr!("O nome de um projeto web só pode ter letras minúsculas, números, - _ e .").to_string());
                return;
            }
            let parent = PathBuf::from(self.parent.trim());
            let dir = parent.join(&name);
            if dir.exists() && std::fs::read_dir(&dir).map(|mut d| d.next().is_some()).unwrap_or(true) {
                self.error = Some(tr!("Já existe uma pasta {} com arquivos: escolha outro nome.", name).to_string());
                return;
            }
            if self.kind == WEB {
                let o = self.web_options(&name, &parent);
                self.error = None;
                let (tx, rx) = mpsc::channel();
                let _ = tx.send(Ok(WebJob::Web(o)));
                self.full_rx = Some(rx);
                return;
            }
            // Full stack: the back-end by the Initializr first (with Spring Web), then the
            // front-end in the terminal.
            let package = self.package.trim().to_string();
            if !java::valid_package(&package) {
                self.error = Some(tr!("“{}” não é um nome de pacote do Java.", package).to_string());
                return;
            }
            let Some(m) = &self.meta else {
                self.error = Some(self.meta_error.clone().unwrap_or_else(|| tr!("Espere o Spring Initializr responder.").to_string()));
                return;
            };
            let boot = m.boots.get(self.boot).map(|b| b.0.clone()).unwrap_or_default();
            let np = NewProject { kind: Kind::Spring, name: "backend".into(), parent: dir.clone(), group: self.group.trim().to_string(), package: package.clone(), java: self.javas.get(self.java).copied().unwrap_or(21), spring_gradle: false, boot, deps: vec!["web".into(), "devtools".into()] };
            let mut front = self.web_options("frontend", &dir);
            front.git = false;
            self.error = None;
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let r = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| java::create(&np)).map(|_| WebJob::Full { dir, front, package });
                let _ = tx.send(r);
            });
            self.full_rx = Some(rx);
            return;
        }
        let package = self.package.trim().to_string();
        if !java::valid_name(&name) {
            self.error = Some(tr!("O nome do projeto só pode ter letras, números, - _ e .").to_string());
            return;
        }
        if !java::valid_package(&package) {
            self.error = Some(tr!("“{}” não é um nome de pacote do Java.", package).to_string());
            return;
        }
        let parent = PathBuf::from(self.parent.trim());
        let (boot, deps) = match &self.meta {
            Some(m) if kind == Kind::Spring => (m.boots.get(self.boot).map(|b| b.0.clone()).unwrap_or_default(), self.chosen.clone()),
            _ => (String::new(), Vec::new()),
        };
        if kind == Kind::Spring && self.meta.is_none() {
            self.error = Some(self.meta_error.clone().unwrap_or_else(|| tr!("Espere o Spring Initializr responder.").to_string()));
            return;
        }
        let np = NewProject { kind, name, parent, group: self.group.trim().to_string(), package, java: self.javas.get(self.java).copied().unwrap_or(21), spring_gradle: self.spring_gradle == 1, boot, deps };
        self.error = None;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(java::create(&np));
        });
        self.working = Some(rx);
    }
}

// ----------------------------------------------------------------------
// New Java Class
// ----------------------------------------------------------------------

const FILE_KINDS: [FileKind; 8] = [FileKind::Class, FileKind::Interface, FileKind::Enum, FileKind::Record, FileKind::Annotation, FileKind::Test, FileKind::PackageInfo, FileKind::ModuleInfo];

fn file_kind_name(k: FileKind) -> &'static str {
    match k {
        FileKind::Class => tr!("Classe"),
        FileKind::Interface => tr!("Interface"),
        FileKind::Enum => tr!("Enum"),
        FileKind::Record => tr!("Record"),
        FileKind::Annotation => tr!("Anotação"),
        FileKind::Test => tr!("Teste (JUnit)"),
        FileKind::PackageInfo => "package-info",
        FileKind::ModuleInfo => "module-info",
    }
}

pub struct FileWin {
    /// The source folder (`src/main/java`) the package is under.
    root: PathBuf,
    kind: usize,
    name: String,
    package: String,
    error: Option<String>,
    fresh: bool,
}

/// The source folder of a folder: up to `src/main/java`, `src/test/java` or `src`.
pub fn source_root(dir: &Path) -> PathBuf {
    let parts: Vec<&std::ffi::OsStr> = dir.iter().collect();
    let mut cut = None;
    for i in 0..parts.len() {
        if parts[i] == "java" && i >= 2 && parts[i - 2] == "src" && (parts[i - 1] == "main" || parts[i - 1] == "test") {
            cut = Some(i + 1);
        }
    }
    if cut.is_none() {
        cut = parts.iter().rposition(|p| *p == "src").map(|i| i + 1);
    }
    match cut {
        Some(c) => parts[..c].iter().collect(),
        None => dir.to_path_buf(),
    }
}

impl FileWin {
    pub fn new(dir: &Path) -> Self {
        let test = dir.iter().any(|p| p == "test");
        Self { root: source_root(dir), kind: if test { 5 } else { 0 }, name: if test { "NovoTest".into() } else { "NovaClasse".into() }, package: java::package_of_dir(dir), error: None, fresh: true }
    }

    /// Done: the file to open.
    pub fn ui(&mut self, ui: &mut Ui) -> (bool, Option<PathBuf>) {
        let lw = 110.0;
        let fresh = std::mem::take(&mut self.fresh);
        let (w, h) = (ui.c.w, ui.c.h);
        ui.area(Rect::new(20.0, 14.0, w - 40.0, h - 60.0), |ui| {
            ui.form_row(tr!("Tipo"), lw, |ui| {
                let opts: Vec<String> = FILE_KINDS.iter().map(|k| file_kind_name(*k).to_string()).collect();
                let before = self.kind;
                ui.popup(&mut self.kind, &opts, 160.0);
                // A module is named as a package (the project's).
                if self.kind != before && FILE_KINDS[self.kind] == FileKind::ModuleInfo && !java::valid_package(&self.name) || self.kind != before && FILE_KINDS[self.kind] == FileKind::ModuleInfo && self.name.chars().next().is_some_and(char::is_uppercase) {
                    self.name = if self.package.is_empty() { "app".into() } else { self.package.clone() };
                }
            });
            let kind = FILE_KINDS[self.kind];
            if kind != FileKind::PackageInfo {
                let label = if kind == FileKind::ModuleInfo { tr!("Módulo") } else { tr!("Nome") };
                ui.form_row(label, lw, |ui| {
                    let r = ui.alloc(260.0, 22.0);
                    let n = self.name.chars().count();
                    if fresh { ui.text_field_in_selected(r, &mut self.name, true, 0..n) } else { ui.text_field_in(r, &mut self.name, false) };
                });
            }
            if kind != FileKind::ModuleInfo {
                ui.form_row(tr!("Pacote"), lw, |ui| {
                    ui.text_field(&mut self.package, 260.0);
                });
            }
            ui.form_note(lw, &tr!("Em {}", home_short(&self.root)));
        });
        let by = h - 44.0;
        if let Some(e) = &self.error {
            let e = ui.fonts.ellipsize(e, 12.0, false, w - 240.0);
            ui.fonts.draw(ui.c, &e, 20.0, by + 18.0, 12.0, false, rgba(220, 60, 60, 255));
        }
        let mut cancel = ui.keys().iter().any(|k| k.combo == "Escape");
        let mut create = ui.keys().iter().any(|k| k.combo == "Return");
        ui.area(Rect::new(w - 220.0, by, 210.0, 32.0), |ui| {
            ui.horizontal(|ui| {
                cancel |= ui.button(tr!("Cancelar"));
                create |= ui.button(tr!("Criar"));
            });
        });
        if cancel {
            return (true, None);
        }
        let kind = FILE_KINDS[self.kind];
        if create && matches!(kind, FileKind::PackageInfo | FileKind::ModuleInfo) {
            let pkg = self.package.trim().to_string();
            let name = self.name.trim().to_string();
            let (dir, file) = if kind == FileKind::ModuleInfo { (self.root.clone(), "module-info.java") } else { (self.root.join(pkg.replace('.', "/")), "package-info.java") };
            let path = dir.join(file);
            if kind == FileKind::PackageInfo && !java::valid_package(&pkg) {
                self.error = Some(tr!("“{}” não é um nome de pacote do Java.", pkg).to_string());
            } else if kind == FileKind::ModuleInfo && !java::valid_package(&name) {
                self.error = Some(tr!("“{}” não é um nome de módulo do Java.", name).to_string());
            } else if path.exists() {
                self.error = Some(tr!("{} já existe.", file).to_string());
            } else {
                let text = java::file_text(kind, &pkg, &name);
                match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
                    Ok(()) => return (true, Some(path)),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            return (false, None);
        }
        if create {
            let name = self.name.trim().trim_end_matches(".java").to_string();
            let pkg = self.package.trim().to_string();
            if !java::valid_identifier(&name) {
                self.error = Some(tr!("“{}” não é um nome de classe do Java.", name).to_string());
            } else if !pkg.is_empty() && !java::valid_package(&pkg) {
                self.error = Some(tr!("“{}” não é um nome de pacote do Java.", pkg).to_string());
            } else {
                let dir = if pkg.is_empty() { self.root.clone() } else { self.root.join(pkg.replace('.', "/")) };
                let path = dir.join(format!("{name}.java"));
                if path.exists() {
                    self.error = Some(tr!("{}.java já existe.", name).to_string());
                } else {
                    let text = java::file_text(FILE_KINDS[self.kind], &pkg, &name);
                    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
                        Ok(()) => return (true, Some(path)),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
        }
        (false, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_roots() {
        assert_eq!(source_root(Path::new("/p/d/src/main/java/com/ex")), PathBuf::from("/p/d/src/main/java"));
        assert_eq!(source_root(Path::new("/p/e/src/org")), PathBuf::from("/p/e/src"));
        assert_eq!(source_root(Path::new("/p/x")), PathBuf::from("/p/x"));
    }
}
