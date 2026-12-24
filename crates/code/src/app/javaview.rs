//! The JAVA view of the side bar: the tasks of Maven or Gradle, the tests with their results
//! (run one, a class, all, the ones that failed), the Spring Boot application (its port, the
//! browser, its endpoints and beans) and the libraries of the project.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::paint::Color;
use glove_ui::{Rect, Ui};

use super::Chrome;
use crate::core::java::{self, Build};
use crate::core::jproject::{self, Outcome, Scan};

const ROW: f32 = 22.0;

/// What a click in the view asks of the app.
pub enum Act {
    /// A command line in the terminal of Run, in that folder.
    Run(PathBuf, String),
    Open(PathBuf, usize),
    /// Runs the class with `main` of this file.
    Launch(PathBuf),
    Stop,
    Url(String),
    /// The libraries, from the language server.
    AskLibs,
    /// A class of a library (`org.x.Y`): its code, from the server.
    OpenClass(String),
    /// A node of the hierarchy outside the project (a class of a library): its item.
    OpenItem(serde_json::Value),
    /// The children of a node of the hierarchy (its index).
    HierExpand(usize),
    /// The hierarchy the other way (callers ↔ callees, subtypes ↔ supertypes), from its root.
    HierSwitch(HierKind),
    Say(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HierKind {
    Callers,
    Callees,
    Subtypes,
    Supertypes,
}

impl HierKind {
    pub fn method(self) -> &'static str {
        match self {
            HierKind::Callers => "callHierarchy/incomingCalls",
            HierKind::Callees => "callHierarchy/outgoingCalls",
            HierKind::Subtypes => "typeHierarchy/subtypes",
            HierKind::Supertypes => "typeHierarchy/supertypes",
        }
    }

    pub fn calls(self) -> bool {
        matches!(self, HierKind::Callers | HierKind::Callees)
    }
}

pub struct HNode {
    pub item: serde_json::Value,
    name: String,
    detail: String,
    path: Option<PathBuf>,
    line: usize,
    depth: usize,
    open: bool,
    loaded: bool,
}

/// A call or type hierarchy (Ctrl+Alt+H, F4), as a tree opened on demand.
pub struct Hier {
    pub server: usize,
    pub kind: HierKind,
    pub nodes: Vec<HNode>,
}

impl HNode {
    pub fn depth_is_root(&self) -> bool {
        self.depth == 0
    }
}

fn node_of(item: &serde_json::Value, depth: usize) -> HNode {
    let path = item["uri"].as_str().and_then(crate::core::lsp::path_of);
    let line = item["selectionRange"]["start"]["line"].as_u64().or_else(|| item["range"]["start"]["line"].as_u64()).unwrap_or(0) as usize;
    let detail = item["detail"].as_str().unwrap_or("").to_string();
    HNode { item: item.clone(), name: item["name"].as_str().unwrap_or("?").to_string(), detail, path, line, depth, open: false, loaded: false }
}

#[derive(Default)]
pub struct JavaView {
    pub hier: Option<Hier>,
    pub root: Option<PathBuf>,
    build: Option<Build>,
    spring: bool,
    scan: Scan,
    scanned: Option<Instant>,
    stamp: Vec<(PathBuf, SystemTime)>,
    pub results: HashMap<String, Outcome>,
    /// The groups closed (by their key).
    closed: HashSet<String>,
    scroll: f32,
    gradle_all: Option<Vec<(String, String)>>,
    gradle_rx: Option<mpsc::Receiver<Vec<(String, String)>>>,
    pub libs: Option<Vec<String>>,
    pub libs_asked: bool,
    libs_tried: Option<Instant>,
    /// The JDK of the project: its name and folder.
    pub jdk: Option<(String, String)>,
    /// The packages and classes of the libraries opened (read once).
    contents: HashMap<String, Vec<(String, Vec<String>)>>,
    /// The application of Run: it runs, and the port it said.
    pub app_running: bool,
    pub port: Option<u16>,
    probed: Option<Instant>,
    /// Tests were started from here and have not ended.
    pub testing: bool,
    full_run: bool,
}

/// One line of the view.
enum Row {
    Header { key: &'static str, title: String, note: String },
    Group { key: String, depth: usize, title: String, detail: String, icon: Option<Color> },
    Item { depth: usize, title: String, detail: String, icon: Option<Color>, tip: String, open: Option<(PathBuf, usize)>, act: Option<Act>, play: Option<Act> },
    Buttons(Vec<(String, Act)>),
    Note(String),
    /// A node of the hierarchy: its index, whether it opens, is open.
    Node { idx: usize, depth: usize, title: String, detail: String, open: bool, leaf: bool },
}

fn green() -> Color {
    rgba(46, 160, 67, 255)
}
fn red() -> Color {
    rgba(215, 58, 73, 255)
}
fn grey() -> Color {
    rgba(140, 140, 140, 255)
}

/// The project of `root`: its build (a Java project at all).
pub fn project_build(root: &Path) -> Option<Build> {
    if root.join("pom.xml").is_file() {
        Some(Build::Maven)
    } else if ["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"].iter().any(|f| root.join(f).is_file()) {
        Some(Build::Gradle)
    } else if root.join(".classpath").is_file() || root.join(".project").is_file() || crate::core::intellij::is_intellij_only(root) {
        Some(Build::Eclipse)
    } else {
        None
    }
}

impl JavaView {
    /// Follows the open folder; reads the sources and the reports again when they changed.
    pub fn refresh(&mut self, root: Option<&Path>) {
        if self.root.as_deref() != root {
            *self = JavaView { closed: std::mem::take(&mut self.closed), ..Default::default() };
            self.root = root.map(Path::to_path_buf);
            self.build = root.and_then(project_build);
            self.spring = root.is_some_and(jproject::is_spring);
        }
        let Some(root) = self.root.clone().filter(|_| self.build.is_some()) else { return };
        if self.scanned.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.scanned = Some(Instant::now());
            self.scan.refresh(&root);
            let stamp = jproject::reports_stamp(&jproject::report_dirs(&root));
            if stamp != self.stamp {
                // A run of some tests rewrites the report of their class only with them: the
                // others keep their last result.
                let new = jproject::read_reports(&stamp);
                if std::mem::take(&mut self.full_run) {
                    self.results = new;
                } else {
                    self.results.extend(new);
                }
                if !self.stamp.is_empty() || !stamp.is_empty() {
                    self.testing = false;
                }
                self.stamp = stamp;
            }
        }
        if let Some(rx) = &self.gradle_rx {
            if let Ok(t) = rx.try_recv() {
                self.gradle_all = Some(t);
                self.gradle_rx = None;
            }
        }
    }

    /// A hierarchy starts (the items the server prepared): their children are asked next.
    pub fn hier_start(&mut self, server: usize, kind: HierKind, items: &[serde_json::Value]) -> Vec<usize> {
        let nodes: Vec<HNode> = items.iter().map(|i| node_of(i, 0)).collect();
        let n = nodes.len();
        self.hier = Some(Hier { server, kind, nodes });
        self.closed.remove("hier");
        self.scroll = 0.0;
        (0..n).collect()
    }

    /// The children of the node `idx` arrived.
    pub fn hier_children(&mut self, idx: usize, kind: HierKind, value: &serde_json::Value) {
        let Some(h) = self.hier.as_mut().filter(|h| h.kind == kind) else { return };
        let Some(parent) = h.nodes.get_mut(idx) else { return };
        parent.loaded = true;
        parent.open = true;
        let depth = parent.depth + 1;
        let items: Vec<serde_json::Value> = value.as_array().into_iter().flatten().map(|x| match kind {
            HierKind::Callers => x["from"].clone(),
            HierKind::Callees => x["to"].clone(),
            _ => x.clone(),
        }).filter(|x| x.is_object()).collect();
        let children: Vec<HNode> = items.iter().map(|i| node_of(i, depth)).collect();
        let at = idx + 1;
        h.nodes.splice(at..at, children);
    }

    /// The classes with `main` (not of the tests) and their files.
    pub fn mains(&self) -> Vec<(String, PathBuf)> {
        self.scan.sorted().into_iter().filter(|(p, f)| f.main.is_some() && !p.components().any(|c| c.as_os_str() == "test")).map(|(p, f)| (f.class.clone(), p.clone())).collect()
    }

    /// A group open: those whose key starts with `+` start closed.
    fn is_open(&self, key: &str) -> bool {
        key.starts_with('+') == self.closed.contains(key)
    }

    pub fn is_java(&self) -> bool {
        self.build.is_some()
    }

    /// The application of Run, from its terminal (twice a second).
    pub fn probe(&mut self, busy: bool, output: impl FnOnce() -> String) {
        if self.probed.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
            return;
        }
        self.probed = Some(Instant::now());
        self.app_running = busy;
        self.port = if busy { jproject::spring_port(&output()) } else { None };
    }

    pub fn waiting(&self) -> bool {
        self.gradle_rx.is_some() || self.testing || self.app_running || (self.libs.is_none() && !self.libs_asked)
    }

    fn rows(&mut self) -> Vec<Row> {
        let mut rows = Vec::new();
        let (Some(root), Some(build)) = (self.root.clone(), self.build) else { return rows };
        let tool = java::tool(build, &root);
        // The hierarchy asked last.
        if let Some(h) = &self.hier {
            let (title, a, b) = if h.kind.calls() {
                (tr!("HIERARQUIA DE CHAMADAS").to_string(), (tr!("Quem Chama").to_string(), HierKind::Callers), (tr!("O que Chama").to_string(), HierKind::Callees))
            } else {
                (tr!("HIERARQUIA DE TIPOS").to_string(), (tr!("Subtipos").to_string(), HierKind::Subtypes), (tr!("Supertipos").to_string(), HierKind::Supertypes))
            };
            rows.push(Row::Header { key: "hier", title, note: "×".into() });
            if !self.closed.contains("hier") {
                let mut b2 = Vec::new();
                for (l, k) in [a, b] {
                    let label = if k == h.kind { format!("• {l}") } else { l };
                    b2.push((label, Act::HierSwitch(k)));
                }
                rows.push(Row::Buttons(b2));
                // A node shows while its parents are open.
                let mut hidden_below: Option<usize> = None;
                for (i, n) in h.nodes.iter().enumerate() {
                    if let Some(d) = hidden_below {
                        if n.depth > d {
                            continue;
                        }
                        hidden_below = None;
                    }
                    let leaf = n.loaded && h.nodes.get(i + 1).is_none_or(|x| x.depth <= n.depth);
                    rows.push(Row::Node { idx: i, depth: n.depth, title: n.name.clone(), detail: n.detail.clone(), open: n.open, leaf });
                    if !n.open {
                        hidden_below = Some(n.depth);
                    }
                }
                if h.nodes.is_empty() {
                    rows.push(Row::Note(tr!("Nada aqui.").to_string()));
                }
            }
        }
        // The build.
        if build != Build::Eclipse {
            let key = if build == Build::Maven { "maven" } else { "gradle" };
            rows.push(Row::Header { key, title: if build == Build::Maven { "MAVEN".into() } else { "GRADLE".into() }, note: String::new() });
            if !self.closed.contains(key) {
                for t in jproject::build_tasks(build, self.spring) {
                    rows.push(Row::Item { depth: 0, title: t.into(), detail: String::new(), icon: None, tip: format!("{tool} {t}"), open: None, act: Some(Act::Run(root.clone(), format!("{tool} {t}"))), play: None });
                }
                if build == Build::Gradle {
                    match &self.gradle_all {
                        Some(all) => {
                            let k = "gradle-all".to_string();
                            rows.push(Row::Group { key: k.clone(), depth: 0, title: tr!("Todas as tarefas").to_string(), detail: all.len().to_string(), icon: None });
                            if !self.closed.contains(&k) {
                                for (n, d) in all {
                                    rows.push(Row::Item { depth: 1, title: n.clone(), detail: d.clone(), icon: None, tip: format!("{tool} {n}"), open: None, act: Some(Act::Run(root.clone(), format!("{tool} {n}"))), play: None });
                                }
                            }
                        }
                        None if self.gradle_rx.is_some() => rows.push(Row::Note(tr!("Lendo as tarefas do Gradle…").to_string())),
                        None => rows.push(Row::Buttons(vec![(tr!("Ler Todas as Tarefas").to_string(), Act::Say("gradle-tasks".into()))])),
                    }
                }
            }
        }
        // The tests.
        let files = self.scan.sorted();
        let tests: Vec<(PathBuf, String, usize, Vec<(String, usize)>)> = files.iter().filter_map(|(p, f)| f.tests.as_ref().filter(|t| !t.1.is_empty()).map(|(l, ms)| ((*p).clone(), f.class.clone(), *l, ms.clone()))).collect();
        let (mut passed, mut failed) = (0, 0);
        for (_, class, _, ms) in &tests {
            for (m, _) in ms {
                match self.results.get(&test_key(class, m)) {
                    Some(Outcome::Passed) => passed += 1,
                    Some(Outcome::Failed { .. }) => failed += 1,
                    _ => {}
                }
            }
        }
        let count: usize = tests.iter().map(|t| t.3.len()).sum();
        let note = if self.testing {
            tr!("rodando…").to_string()
        } else if failed > 0 {
            tr!("{} falha(s)", failed).to_string()
        } else if passed > 0 {
            tr!("{} passaram", passed).to_string()
        } else {
            count.to_string()
        };
        rows.push(Row::Header { key: "tests", title: tr!("TESTES").to_string(), note });
        if !self.closed.contains("tests") {
            if tests.is_empty() {
                rows.push(Row::Note(tr!("Nenhum teste (@Test) no projeto.").to_string()));
            } else if build == Build::Eclipse {
                rows.push(Row::Note(tr!("Os testes rodam pelo Maven ou pelo Gradle.").to_string()));
            } else {
                let mut b = vec![(tr!("Rodar Todos").to_string(), Act::Run(root.clone(), jproject::tests_command(build, &root, &[]).unwrap_or_default()))];
                let failures: Vec<String> = self.results.iter().filter(|(_, o)| matches!(o, Outcome::Failed { .. })).map(|(k, _)| k.clone()).collect();
                if !failures.is_empty() {
                    let mut f = failures;
                    f.sort();
                    b.push((tr!("Repetir as Falhas").to_string(), Act::Run(root.clone(), jproject::tests_command(build, &root, &f).unwrap_or_default())));
                }
                rows.push(Row::Buttons(b));
            }
            for (path, class, line, ms) in tests {
                let outcomes: Vec<Option<&Outcome>> = ms.iter().map(|(m, _)| self.results.get(&test_key(&class, m))).collect();
                let icon = if outcomes.iter().any(|o| matches!(o, Some(Outcome::Failed { .. }))) {
                    Some(red())
                } else if outcomes.iter().all(|o| matches!(o, Some(Outcome::Passed | Outcome::Skipped))) {
                    Some(green())
                } else {
                    Some(grey())
                };
                let key = format!("t:{class}");
                let simple = class.rsplit('.').next().unwrap_or(&class).to_string();
                let pkg = class.rsplit_once('.').map(|(p, _)| p.to_string()).unwrap_or_default();
                let cmd = (build != Build::Eclipse).then(|| jproject::tests_command(build, &root, std::slice::from_ref(&class))).flatten();
                rows.push(Row::Group { key: key.clone(), depth: 0, title: simple, detail: pkg, icon });
                if let (Some(Row::Group { .. }), Some(cmd)) = (rows.last(), cmd) {
                    // The group's own ▶ is an item right after, drawn on the same line.
                    rows.push(Row::Item { depth: usize::MAX, title: String::new(), detail: String::new(), icon: None, tip: String::new(), open: Some((path.clone(), line)), act: None, play: Some(Act::Run(root.clone(), cmd)) });
                }
                if self.closed.contains(&key) {
                    continue;
                }
                for ((m, l), o) in ms.iter().zip(outcomes) {
                    let icon = match o {
                        Some(Outcome::Passed) => green(),
                        Some(Outcome::Failed { .. }) => red(),
                        Some(Outcome::Skipped) => rgba(200, 160, 40, 255),
                        None => grey(),
                    };
                    let (detail, tip, open) = match o {
                        Some(Outcome::Failed { message, trace }) => {
                            let at = failure_line(trace, &root, &path).unwrap_or((path.clone(), *l));
                            (message.lines().next().unwrap_or("").to_string(), message.lines().next().unwrap_or("").to_string(), Some(at))
                        }
                        Some(Outcome::Skipped) => (tr!("pulado").to_string(), String::new(), Some((path.clone(), *l))),
                        _ => (String::new(), String::new(), Some((path.clone(), *l))),
                    };
                    let play = (build != Build::Eclipse).then(|| jproject::tests_command(build, &root, &[test_key(&class, m)])).flatten().map(|c| Act::Run(root.clone(), c));
                    // A test of a nested class: `Erros › semNome`.
                    let title = m.replace('$', " › ");
                    rows.push(Row::Item { depth: 1, title, detail, icon: Some(icon), tip, open, act: None, play });
                }
            }
        }
        // Spring Boot.
        if self.spring {
            let note = match (self.app_running, self.port) {
                (true, Some(p)) => tr!("porta {}", p).to_string(),
                (true, None) => tr!("rodando").to_string(),
                _ => String::new(),
            };
            rows.push(Row::Header { key: "spring", title: "SPRING BOOT".into(), note });
            if !self.closed.contains("spring") {
                let app = files.iter().find(|(p, f)| f.main.is_some() && !p.components().any(|c| c.as_os_str() == "test")).map(|(p, f)| ((*p).clone(), f.class.clone(), f.main.unwrap_or(0)));
                if let Some((p, class, line)) = &app {
                    let simple = class.rsplit('.').next().unwrap_or(class).to_string();
                    let state = match (self.app_running, self.port) {
                        (true, Some(port)) => tr!("rodando na porta {}", port).to_string(),
                        (true, None) => tr!("rodando").to_string(),
                        _ => tr!("parada").to_string(),
                    };
                    rows.push(Row::Item { depth: 0, title: simple, detail: state, icon: Some(if self.app_running { green() } else { grey() }), tip: class.clone(), open: Some((p.clone(), *line)), act: None, play: None });
                    let mut b = Vec::new();
                    if self.app_running {
                        b.push((tr!("Parar").to_string(), Act::Stop));
                        b.push((tr!("Reiniciar").to_string(), Act::Launch(p.clone())));
                        if let Some(port) = self.port {
                            rows.push(Row::Buttons(std::mem::take(&mut b)));
                            b.push((tr!("Abrir no Navegador").to_string(), Act::Url(format!("http://localhost:{port}/"))));
                        }
                    } else {
                        b.push((tr!("Executar").to_string(), Act::Launch(p.clone())));
                    }
                    rows.push(Row::Buttons(b));
                }
                let endpoints: Vec<(PathBuf, jproject::Endpoint)> = files.iter().flat_map(|(p, f)| f.endpoints.iter().map(|e| ((*p).clone(), e.clone()))).collect();
                if !endpoints.is_empty() {
                    let k = "endpoints".to_string();
                    rows.push(Row::Group { key: k.clone(), depth: 0, title: tr!("Endpoints").to_string(), detail: endpoints.len().to_string(), icon: None });
                    if !self.closed.contains(&k) {
                        let mut endpoints = endpoints;
                        endpoints.sort_by(|a, b| (&a.1.path, &a.1.method).cmp(&(&b.1.path, &b.1.method)));
                        for (p, e) in endpoints {
                            let url = (e.method == "GET" && !e.path.contains('{')).then_some(()).and(self.port).map(|port| Act::Url(format!("http://localhost:{port}{}", e.path)));
                            rows.push(Row::Item { depth: 1, title: format!("{} {}", e.method, e.path), detail: String::new(), icon: None, tip: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), open: Some((p, e.line)), act: None, play: url });
                        }
                    }
                }
                let beans: Vec<(PathBuf, jproject::Bean)> = files.iter().filter(|(p, _)| !p.components().any(|c| c.as_os_str() == "test")).flat_map(|(p, f)| f.beans.iter().map(|b| ((*p).clone(), b.clone()))).collect();
                if !beans.is_empty() {
                    let k = "beans".to_string();
                    rows.push(Row::Group { key: k.clone(), depth: 0, title: tr!("Beans").to_string(), detail: beans.len().to_string(), icon: None });
                    if !self.closed.contains(&k) {
                        let mut beans = beans;
                        beans.sort_by(|a, b| (&a.1.kind, &a.1.name).cmp(&(&b.1.kind, &b.1.name)));
                        for (p, b) in beans {
                            rows.push(Row::Item { depth: 1, title: b.name.clone(), detail: b.kind.clone(), icon: None, tip: p.display().to_string(), open: Some((p, b.line)), act: None, play: None });
                        }
                    }
                }
            }
        }
        // The libraries.
        rows.push(Row::Header { key: "libs", title: tr!("DEPENDÊNCIAS").to_string(), note: self.libs.as_ref().map(|l| l.len().to_string()).unwrap_or_default() });
        if !self.closed.contains("libs") {
            match &self.libs {
                Some(libs) => {
                    if let Some(jdk) = &self.jdk {
                        rows.push(Row::Item { depth: 0, title: jdk.0.clone(), detail: jdk.1.clone(), icon: None, tip: jdk.1.clone(), open: None, act: None, play: None });
                    }
                    for l in libs {
                        let (name, detail) = library_name(l);
                        // Closed until opened (`+` keys start closed).
                        let key = format!("+lib:{l}");
                        rows.push(Row::Group { key: key.clone(), depth: 0, title: name, detail, icon: None });
                        if !self.is_open(&key) {
                            continue;
                        }
                        let Some(pkgs) = self.contents.get(l) else { continue };
                        if pkgs.is_empty() {
                            rows.push(Row::Note(tr!("Sem classes.").to_string()));
                        }
                        for (pkg, classes) in pkgs {
                            let pk = format!("+pkg:{l}:{pkg}");
                            rows.push(Row::Group { key: pk.clone(), depth: 1, title: if pkg.is_empty() { tr!("(pacote padrão)").to_string() } else { pkg.clone() }, detail: classes.len().to_string(), icon: None });
                            if !self.is_open(&pk) {
                                continue;
                            }
                            for c in classes {
                                let fqn = if pkg.is_empty() { c.clone() } else { format!("{pkg}.{c}") };
                                rows.push(Row::Item { depth: 2, title: c.clone(), detail: String::new(), icon: None, tip: fqn.clone(), open: None, act: Some(Act::OpenClass(fqn)), play: None });
                            }
                        }
                    }
                }
                None if self.libs_asked => rows.push(Row::Note(tr!("Esperando o servidor do Java…").to_string())),
                None => rows.push(Row::Note(String::new())),
            }
        }
        rows
    }

    pub fn ui(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) -> Option<Act> {
        // The libraries are asked once the server is up (again each second until it is); the
        // view draws meanwhile.
        let ask = !self.closed.contains("libs") && self.libs.is_none() && !self.libs_asked && self.libs_tried.is_none_or(|t| t.elapsed() >= Duration::from_secs(1));
        if ask {
            self.libs_asked = true;
            self.libs_tried = Some(Instant::now());
        }
        let rows = self.rows();
        let content = rows.len() as f32 * ROW + 8.0;
        let sc = ui.scroll_in(r);
        self.scroll = (self.scroll + sc).clamp(0.0, (content - r.h).max(0.0));
        let old = super::CodeApp::clip(ui, r);
        let mut act = None;
        let mut toggle: Option<String> = None;
        let mut y = r.y - self.scroll;
        let mut prev_group: Option<Rect> = None;
        let pointer = ui.pointer();
        for row in rows {
            if let Row::Item { depth: usize::MAX, open, play, .. } = row {
                // The ▶ of the group above.
                if let Some(gr) = prev_group.take() {
                    let pr = Rect::new(gr.x + gr.w - 26.0, gr.y + 1.0, 22.0, ROW - 2.0);
                    if gr.contains(pointer) {
                        if let Some(a) = play_button(ui, pr, ch) {
                            let _ = a;
                            act = play;
                        }
                    }
                    let _ = open;
                }
                continue;
            }
            let rr = Rect::new(r.x, y, r.w, ROW);
            y += ROW;
            if rr.y + ROW < r.y || rr.y > r.y + r.h {
                continue;
            }
            match row {
                Row::Header { key, title, note } => {
                    let hit = ui.hit(rr);
                    if hit.hover {
                        ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
                    }
                    let open = !self.closed.contains(key);
                    glove_ui::disclosure_triangle(ui.c, rr.x + 12.0, rr.y + ROW / 2.0, open, ch.dim);
                    ui.fonts.draw(ui.c, &title, rr.x + 22.0, rr.y + 15.0, 10.5, true, ch.text);
                    if !note.is_empty() {
                        let w = ui.fonts.measure(&note, 11.0, false);
                        ui.fonts.draw(ui.c, &note, rr.x + rr.w - w - 10.0, rr.y + 15.0, 11.0, false, ch.dim);
                    }
                    if hit.clicked {
                        // The × of the hierarchy closes it.
                        if key == "hier" && ui.pointer().0 > rr.x + rr.w - 26.0 {
                            act = Some(Act::Say("hier-close".into()));
                        } else {
                            toggle = Some(key.to_string());
                        }
                    }
                }
                Row::Group { key, depth, title, detail, icon } => {
                    let hit = ui.hit(rr);
                    if hit.hover {
                        ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
                    }
                    let x = rr.x + 16.0 + depth as f32 * 14.0;
                    glove_ui::disclosure_triangle(ui.c, x + 4.0, rr.y + ROW / 2.0, self.is_open(&key), ch.dim);
                    let tx = draw_icon(ui, icon, x + 14.0, rr.y);
                    ui.fonts.draw(ui.c, &title, tx, rr.y + 15.5, 12.5, false, ch.text);
                    let tw = ui.fonts.measure(&title, 12.5, false);
                    let room = rr.x + rr.w - (tx + tw + 8.0) - 30.0;
                    if !detail.is_empty() && room > 20.0 {
                        let d = ui.fonts.ellipsize(&detail, 11.0, false, room);
                        ui.fonts.draw(ui.c, &d, tx + tw + 8.0, rr.y + 15.0, 11.0, false, ch.dim);
                    }
                    if hit.clicked {
                        toggle = Some(key.clone());
                    }
                    prev_group = Some(rr);
                }
                Row::Item { depth, title, detail, icon, tip, open, act: a, play } => {
                    let hit = ui.hit(rr);
                    if hit.hover {
                        ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
                    }
                    let x = rr.x + 30.0 + depth as f32 * 14.0;
                    let tx = draw_icon(ui, icon, x, rr.y);
                    let play_w = if play.is_some() && hit.hover { 28.0 } else { 0.0 };
                    let t = ui.fonts.ellipsize(&title, 12.5, false, (rr.x + rr.w - tx - 8.0 - play_w).max(10.0));
                    ui.fonts.draw(ui.c, &t, tx, rr.y + 15.5, 12.5, false, ch.text);
                    let tw = ui.fonts.measure(&t, 12.5, false);
                    let room = rr.x + rr.w - (tx + tw + 8.0) - 8.0 - play_w;
                    if !detail.is_empty() && room > 20.0 {
                        let d = ui.fonts.ellipsize(&detail, 11.0, false, room);
                        let c = if icon == Some(red()) { red() } else { ch.dim };
                        ui.fonts.draw(ui.c, &d, tx + tw + 8.0, rr.y + 15.0, 11.0, false, c);
                    }
                    let mut played = false;
                    if hit.hover {
                        if play.is_some() {
                            let pr = Rect::new(rr.x + rr.w - 26.0, rr.y + 1.0, 22.0, ROW - 2.0);
                            if play_button(ui, pr, ch).is_some() {
                                played = true;
                                act = play;
                            }
                        }
                        if !tip.is_empty() {
                            ui.tooltip(rr, &tip);
                        }
                    }
                    if hit.clicked && !played {
                        if let Some(a) = a {
                            act = Some(a);
                        } else if let Some((p, l)) = open {
                            act = Some(Act::Open(p, l));
                        }
                    }
                }
                Row::Buttons(bs) => {
                    let mut x = rr.x + 28.0;
                    let widths: Vec<f32> = bs.iter().map(|(l, _)| ui.fonts.measure(l, 11.0, false) + 16.0).collect();
                    let room = rr.x + rr.w - 8.0 - x - 6.0 * (bs.len() as f32 - 1.0);
                    let total: f32 = widths.iter().sum();
                    let k = if total > room { room / total } else { 1.0 };
                    for ((label, a), w) in bs.into_iter().zip(widths) {
                        let w = w * k;
                        let br = Rect::new(x, rr.y + 2.0, w, ROW - 4.0);
                        let label = ui.fonts.ellipsize(&label, 11.0, false, w - 8.0);
                        if ui.key_button(br, &label, 11.0, false) {
                            act = Some(a);
                        }
                        x += w + 6.0;
                    }
                }
                Row::Node { idx, depth, title, detail, open, leaf } => {
                    let hit = ui.hit(rr);
                    if hit.hover {
                        ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ch.row_hover));
                    }
                    let x = rr.x + 16.0 + depth as f32 * 14.0;
                    if !leaf {
                        glove_ui::disclosure_triangle(ui.c, x + 4.0, rr.y + ROW / 2.0, open, ch.dim);
                    }
                    let tx = x + 14.0;
                    let t = ui.fonts.ellipsize(&title, 12.5, false, (rr.x + rr.w - tx - 8.0).max(10.0));
                    ui.fonts.draw(ui.c, &t, tx, rr.y + 15.5, 12.5, false, ch.text);
                    let tw = ui.fonts.measure(&t, 12.5, false);
                    let room = rr.x + rr.w - (tx + tw + 8.0) - 8.0;
                    if !detail.is_empty() && room > 20.0 {
                        let d = ui.fonts.ellipsize(&detail, 11.0, false, room);
                        ui.fonts.draw(ui.c, &d, tx + tw + 8.0, rr.y + 15.0, 11.0, false, ch.dim);
                    }
                    if hit.clicked {
                        let on_triangle = ui.pointer().0 < tx;
                        if let Some(h) = self.hier.as_mut() {
                            let n = &mut h.nodes[idx];
                            if on_triangle || hit.double {
                                if !n.loaded {
                                    act = Some(Act::HierExpand(idx));
                                } else {
                                    n.open = !n.open;
                                }
                            }
                            if !on_triangle {
                                match n.path.clone() {
                                    Some(p) => act = act.or(Some(Act::Open(p, n.line))),
                                    None => act = act.or(Some(Act::OpenItem(n.item.clone()))),
                                }
                            }
                        }
                    }
                }
                Row::Note(n) => {
                    let n = ui.fonts.ellipsize(&n, 11.5, false, rr.w - 36.0);
                    ui.fonts.draw(ui.c, &n, rr.x + 28.0, rr.y + 15.0, 11.5, false, ch.dim);
                }
            }
        }
        ui.c.set_clip(old);
        if let Some(k) = toggle {
            if !self.closed.remove(&k) {
                self.closed.insert(k.clone());
            }
            if let Some(lib) = k.strip_prefix("+lib:") {
                if self.is_open(&k) && !self.contents.contains_key(lib) {
                    self.contents.insert(lib.to_string(), library_contents(Path::new(lib)));
                }
            }
        }
        if ask {
            if act.is_none() {
                return Some(Act::AskLibs);
            }
            // Next frame.
            self.libs_asked = false;
        }
        match act {
            Some(Act::Say(s)) if s == "hier-close" => {
                self.hier = None;
                None
            }
            Some(Act::Say(s)) if s == "gradle-tasks" => {
                self.read_gradle_tasks();
                None
            }
            Some(Act::Run(dir, cmd)) => {
                if cmd.contains(" test") {
                    self.testing = true;
                    self.full_run = !cmd.contains("-Dtest=") && !cmd.contains("--tests");
                }
                Some(Act::Run(dir, cmd))
            }
            a => a,
        }
    }

    fn read_gradle_tasks(&mut self) {
        let (Some(root), Some(build)) = (self.root.clone(), self.build) else { return };
        let tool = java::tool(build, &root);
        let (tx, rx) = mpsc::channel();
        self.gradle_rx = Some(rx);
        std::thread::spawn(move || {
            let out = std::process::Command::new("sh").arg("-c").arg(format!("{tool} tasks --all -q --console=plain")).current_dir(&root).stdin(std::process::Stdio::null()).output();
            let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            let _ = tx.send(jproject::parse_gradle_tasks(&text));
        });
    }
}

/// The key of a test in the results (`pkg.Classe#metodo`); one of a nested class is named
/// `Interna$metodo` in the file's list (`pkg.Classe$Interna#metodo`).
fn test_key(class: &str, m: &str) -> String {
    match m.rsplit_once('$') {
        Some((inner, method)) => format!("{class}${inner}#{method}"),
        None => format!("{class}#{m}"),
    }
}

/// The ▶ at the right of a row; Some when clicked.
fn play_button(ui: &mut Ui, r: Rect, ch: Chrome) -> Option<()> {
    let h = ui.hit(r);
    if h.hover {
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(ch.row_sel));
    }
    let s = 9.0;
    let (x0, cy) = (r.x + (r.w - s * 0.85) / 2.0, r.y + r.h / 2.0);
    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
    pb.move_to(x0, cy - s / 2.0);
    pb.line_to(x0 + s * 0.85, cy);
    pb.line_to(x0, cy + s / 2.0);
    pb.close();
    ui.c.fill(pb.finish(), &solid(green()));
    h.clicked.then_some(())
}

/// A round mark of the state; returns where the text starts.
fn draw_icon(ui: &mut Ui, icon: Option<Color>, x: f32, y: f32) -> f32 {
    match icon {
        Some(c) => {
            ui.c.fill(rrect(x, y + ROW / 2.0 - 4.5, 9.0, 9.0, 4.5), &solid(c));
            x + 16.0
        }
        None => x,
    }
}

/// The place of the test in the trace of a failure (the first line in the project).
fn failure_line(trace: &str, root: &Path, file: &Path) -> Option<(PathBuf, usize)> {
    let stem = file.file_name()?.to_string_lossy().into_owned();
    let mut first = None;
    for l in trace.lines() {
        if !l.trim_start().starts_with("at ") {
            continue;
        }
        let Some(r) = java::source_ref(l, l.len() / 2) else { continue };
        if let Some(p) = java::resolve_source(&r, root) {
            if r.file == stem {
                return Some((p, r.line.saturating_sub(1)));
            }
            first.get_or_insert((p, r.line.saturating_sub(1)));
        }
    }
    first
}

/// A jar as `artifact version` (from the Maven or Gradle cache path) and where it is.
/// The packages of a jar (or a folder of classes) and their classes, without the inner ones.
fn library_contents(path: &Path) -> Vec<(String, Vec<String>)> {
    let mut names: Vec<String> = Vec::new();
    if path.is_dir() {
        let mut stack = vec![path.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(r) = p.strip_prefix(path) {
                    names.push(r.to_string_lossy().into_owned());
                }
            }
        }
    } else if let Ok(f) = std::fs::File::open(path) {
        if let Ok(z) = zip::ZipArchive::new(f) {
            names = z.file_names().map(String::from).collect();
        }
    }
    let mut map: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for n in names {
        let Some(c) = n.strip_suffix(".class") else { continue };
        if c.starts_with("META-INF/") || c.ends_with("module-info") || c.ends_with("package-info") {
            continue;
        }
        let (pkg, class) = c.rsplit_once('/').unwrap_or(("", c));
        if class.contains('$') {
            continue;
        }
        map.entry(pkg.replace('/', ".")).or_default().push(class.to_string());
    }
    map.into_iter()
        .map(|(p, mut c)| {
            c.sort();
            (p, c)
        })
        .collect()
}

fn library_name(path: &str) -> (String, String) {
    let p = Path::new(path);
    let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    if !path.ends_with(".jar") {
        let short = p.components().rev().take(2).collect::<Vec<_>>().into_iter().rev().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        return (short, tr!("pasta").to_string());
    }
    let stem = file.trim_end_matches(".jar");
    // …/repository/<group path>/<artifact>/<version>/<artifact>-<version>.jar
    let parts: Vec<String> = p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if let Some(i) = parts.iter().position(|c| c == "repository") {
        if parts.len() >= i + 4 {
            let n = parts.len();
            let (artifact, version) = (&parts[n - 3], &parts[n - 2]);
            let group = parts[i + 1..n - 3].join(".");
            return (format!("{artifact} {version}"), group);
        }
    }
    // …/files-2.1/<group>/<artifact>/<version>/<hash>/<file>.jar
    if let Some(i) = parts.iter().position(|c| c == "files-2.1") {
        if parts.len() >= i + 5 {
            return (format!("{} {}", parts[i + 2], parts[i + 3]), parts[i + 1].clone());
        }
    }
    (stem.to_string(), p.parent().map(|d| d.display().to_string()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_libraries() {
        assert_eq!(library_name("/h/.m2/repository/org/springframework/spring-core/7.0.1/spring-core-7.0.1.jar"), ("spring-core 7.0.1".into(), "org.springframework".into()));
        assert_eq!(library_name("/h/.gradle/caches/modules-2/files-2.1/com.google.guava/guava/33.0/abc123/guava-33.0.jar"), ("guava 33.0".into(), "com.google.guava".into()));
        assert_eq!(library_name("/p/lib/x.jar").0, "x");
        assert_eq!(library_name("/p/target/classes").0, "target/classes");
    }
}
