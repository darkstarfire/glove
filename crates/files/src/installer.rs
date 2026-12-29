//! The install window (`glove-files --install FILE`), as the Mac's: the app's icon, an arrow
//! and the Applications folder. Dropping the icon on the folder installs, with a progress
//! bar; there are no other buttons, except "Abrir sem Instalar" for an AppImage.
//!
//! - **AppImage**: copied into the user's Applications folder (no password).
//! - **.deb** (Glove OS is Debian): `apt-get install` of the file, with its dependencies from
//!   the repositories; the administrator password once.
//! - **.rpm**: converted by `alien` (installed first when missing), then the same.

use glove_config::tr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

use glove_ui::{
    admin,
    paint::{draw::*, icons::{self, Icon}, Pixmap},
    run, App, Rect, Ui, WindowOptions,
};

use super::appimage;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pkg {
    Deb,
    Rpm,
}

/// A package by its extension.
pub fn package_kind(p: &Path) -> Option<Pkg> {
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "deb" => Some(Pkg::Deb),
        "rpm" => Some(Pkg::Rpm),
        _ => None,
    }
}

/// What the window shows of a package.
#[derive(Default, Debug, PartialEq)]
pub struct PkgInfo {
    pub name: String,
    pub package: String,
    pub version: String,
    pub summary: String,
    /// Has an app launcher (it will show in All Apps).
    pub has_app: bool,
    pub icon: Option<PathBuf>,
}

/// "Key: value" lines of `dpkg-deb -f` (the description's first line is the summary).
fn parse_fields(text: &str) -> (String, String, String) {
    let (mut package, mut version, mut summary) = (String::new(), String::new(), String::new());
    for l in text.lines() {
        if let Some(v) = l.strip_prefix("Package:") {
            package = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("Version:") {
            version = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("Description:") {
            summary = v.trim().to_string();
        }
    }
    (package, version, summary)
}

/// The members of a `dpkg-deb -c` listing ("./usr/share/…"), without the links' targets.
fn parse_listing(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let path = l.split_whitespace().nth(5)?;
            let full = &l[l.find(path)?..];
            let full = full.split(" -> ").next().unwrap_or(full);
            Some(full.to_string())
        })
        .collect()
}

/// The name (in the language in use when it has it) and the icon of a launcher's text.
fn launcher_name_icon(text: &str) -> (Option<String>, Option<String>) {
    launcher_name_icon_in(text, &std::env::var("LANG").unwrap_or_default())
}

fn launcher_name_icon_in(text: &str, lang: &str) -> (Option<String>, Option<String>) {
    let lang = lang.split('.').next().unwrap_or("");
    let short = lang.split('_').next().unwrap_or("");
    let (mut name, mut local, mut icon, mut in_entry) = (None, None, None, false);
    for l in text.lines() {
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = l.strip_prefix("Name=") {
            name.get_or_insert_with(|| v.trim().to_string());
        } else if let Some((k, v)) = l.split_once('=') {
            if (!lang.is_empty() && k == format!("Name[{lang}]")) || (!short.is_empty() && k == format!("Name[{short}]")) {
                local = Some(v.trim().to_string());
            } else if k == "Icon" {
                icon.get_or_insert_with(|| v.trim().to_string());
            }
        }
    }
    (local.or(name), icon)
}

/// Where in the package the icon `name` is: the biggest PNG of hicolor, the scalable one,
/// or the pixmaps'.
fn icon_member(members: &[String], name: &str) -> Option<String> {
    if name.starts_with('/') {
        let m = format!(".{name}");
        return members.contains(&m).then_some(m);
    }
    let mut best: Option<(u32, &String)> = None;
    for m in members {
        if let Some(rest) = m.strip_prefix("./usr/share/icons/hicolor/") {
            let mut parts = rest.split('/');
            let (Some(size), Some("apps"), Some(file)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let px = if size == "scalable" { 512 } else { size.split('x').next().and_then(|n| n.parse().ok()).unwrap_or(0) };
            if (file == format!("{name}.png") || file == format!("{name}.svg")) && best.is_none_or(|(b, _)| px > b) {
                best = Some((px, m));
            }
        }
    }
    best.map(|(_, m)| m.clone()).or_else(|| ["png", "svg", "xpm"].iter().map(|e| format!("./usr/share/pixmaps/{name}.{e}")).find(|m| members.contains(m)))
}

/// One file of a package's contents.
fn deb_member(p: &Path, member: &str) -> Option<Vec<u8>> {
    let mut d = Command::new("dpkg-deb").arg("--fsys-tarfile").arg(p).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let out = Command::new("tar").args(["-xO", "-f", "-", member]).stdin(d.stdout.take()?).stderr(Stdio::null()).output();
    let _ = d.wait();
    out.ok().filter(|o| o.status.success() && !o.stdout.is_empty()).map(|o| o.stdout)
}

fn output(cmd: &mut Command) -> String {
    cmd.stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Reads a `.deb` without installing it: its fields, its launcher and its icon (put in `dir`).
fn deb_info(p: &Path, dir: Option<&Path>) -> PkgInfo {
    let (package, version, summary) = parse_fields(&output(Command::new("dpkg-deb").arg("-f").arg(p).args(["Package", "Version", "Description"])));
    let members = parse_listing(&output(Command::new("dpkg-deb").arg("-c").arg(p)));
    let launcher = members.iter().find(|m| m.starts_with("./usr/share/applications/") && m.ends_with(".desktop"));
    let (name, icon_name) = launcher.and_then(|m| deb_member(p, m)).map(|b| launcher_name_icon(&String::from_utf8_lossy(&b))).unwrap_or((None, None));
    let icon = icon_name.as_deref().and_then(|n| icon_member(&members, n)).zip(dir).and_then(|(m, d)| {
        let bytes = deb_member(p, &m)?;
        let ext = Path::new(&m).extension().and_then(|e| e.to_str()).unwrap_or("png");
        let to = d.join(format!("icon.{ext}"));
        std::fs::write(&to, bytes).ok().map(|_| to)
    });
    let name = name.unwrap_or_else(|| if package.is_empty() { file_stem(p) } else { package.clone() });
    PkgInfo { name, package, version, summary, has_app: launcher.is_some(), icon }
}

fn file_stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A `.rpm` by its name ("nome-1.2-3.fc40.x86_64.rpm"): the name and the version.
fn rpm_info(p: &Path) -> PkgInfo {
    let stem = file_stem(p);
    let stem = ["x86_64", "noarch", "i686", "aarch64"].iter().find_map(|a| stem.strip_suffix(&format!(".{a}"))).unwrap_or(&stem).to_string();
    let parts: Vec<&str> = stem.split('-').collect();
    let at = parts.iter().position(|s| s.starts_with(|c: char| c.is_ascii_digit())).filter(|&i| i > 0).unwrap_or(parts.len());
    let name = parts[..at].join("-");
    let version = parts[at..].join("-");
    PkgInfo { name: name.clone(), package: name, version, summary: String::new(), has_app: true, icon: None }
}

enum Source {
    AppImage(appimage::Inside),
    Package(Pkg, PkgInfo),
}

enum Event {
    Progress(Option<f32>, String),
    Done(Result<(), String>),
}

enum State {
    Idle,
    Asking(admin::Prompt),
    Running(Receiver<Event>),
    Done,
}

struct Installer {
    path: PathBuf,
    src: Source,
    name: String,
    icon_img: Option<Pixmap>,
    /// Dragging the icon: the pointer's offset in it.
    drag: Option<(f32, f32)>,
    state: State,
    /// The bar: how far (None = under way, without a measure) and what it is doing.
    progress: (Option<f32>, String),
    message: Option<(bool, String)>,
    /// The AppImage, once installed.
    installed: Option<PathBuf>,
}

const ICON: f32 = 96.0;

/// The apt line that says how far it went, on the descriptor 1 (`APT::Status-Fd`).
const APT: [&str; 8] = ["apt-get", "-y", "-o", "APT::Status-Fd=1", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"];

/// The script that installs a `.rpm` ($1): `alien` (installed first if missing) makes it a
/// `.deb`, and apt installs it with the dependencies.
const RPM_SCRIPT: &str = r#"set -e
export DEBIAN_FRONTEND=noninteractive
APT="apt-get -y -o APT::Status-Fd=1 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold"
command -v alien >/dev/null 2>&1 || $APT install alien
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cd "$d"
echo glove-step:convert
alien --to-deb --scripts "$1" >/dev/null
echo glove-step:install
$APT install "$d"/*.deb
"#;

impl Installer {
    fn needs_admin(&self) -> bool {
        matches!(self.src, Source::Package(..))
    }

    /// The icon was dropped on the folder.
    fn begin(&mut self) {
        self.message = None;
        if !self.needs_admin() {
            self.start(None);
            return;
        }
        match admin::sudo_state() {
            admin::Sudo::Free => self.start(None),
            admin::Sudo::Password => self.state = State::Asking(admin::Prompt::new(tr!("Instalar “{}” no sistema.", self.name))),
            admin::Sudo::No => self.message = Some((false, tr!("Instalar um pacote no sistema pede uma conta de administrador.").into())),
        }
    }

    fn start(&mut self, password: Option<admin::Credential>) {
        let (tx, rx) = channel();
        self.progress = (Some(0.0), tr!("Preparando…").into());
        match &self.src {
            Source::AppImage(inside) => {
                let src = self.path.clone();
                let inside = appimage::Inside { name: inside.name.clone(), categories: inside.categories.clone(), icon: inside.icon.clone(), dir: None };
                std::thread::spawn(move || {
                    let copying = tr!("Copiando para Aplicativos…").to_string();
                    let r = appimage::install(&src, &inside, &|f| {
                        let _ = tx.send(Event::Progress(Some(f), copying.clone()));
                    });
                    let _ = tx.send(Event::Done(r.map(|_| ())));
                });
            }
            Source::Package(kind, _) => {
                let file = self.path.canonicalize().unwrap_or_else(|_| self.path.clone()).to_string_lossy().into_owned();
                let args: Vec<String> = match kind {
                    Pkg::Deb => {
                        let mut a: Vec<String> = vec!["env".into(), "DEBIAN_FRONTEND=noninteractive".into()];
                        a.extend(APT.iter().map(|s| s.to_string()));
                        a.extend(["install".into(), file]);
                        a
                    }
                    Pkg::Rpm => {
                        let Some(script) = appimage::private_dir().map(|d| d.join("install-rpm.sh")).filter(|s| std::fs::write(s, RPM_SCRIPT).is_ok()) else {
                            self.message = Some((false, tr!("Não deu certo: {}", "XDG_RUNTIME_DIR")));
                            return;
                        };
                        vec!["/bin/sh".into(), script.to_string_lossy().into_owned(), file]
                    }
                };
                let steps = admin::run_stream(args, password);
                std::thread::spawn(move || {
                    for step in steps {
                        match step {
                            admin::Step::Line(l) => {
                                let ev = if let Some((f, t)) = admin::apt_progress(&l) {
                                    Event::Progress(Some(f), t)
                                } else if l == "glove-step:convert" {
                                    Event::Progress(None, tr!("Convertendo o pacote para o Debian…").into())
                                } else {
                                    continue;
                                };
                                let _ = tx.send(ev);
                            }
                            admin::Step::Done(r) => {
                                let _ = tx.send(Event::Done(r));
                                return;
                            }
                        }
                    }
                });
            }
        }
        self.state = State::Running(rx);
    }

    fn poll(&mut self, ui: &mut Ui) {
        if let State::Asking(p) = &mut self.state {
            match p.sheet(ui) {
                admin::Answer::Waiting => {}
                admin::Answer::Cancel => self.state = State::Idle,
                admin::Answer::Password(pw) => self.start(Some(pw)),
            }
        }
        let State::Running(rx) = &self.state else { return };
        let mut done = None;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                Event::Progress(f, t) => self.progress = (f, t),
                Event::Done(r) => done = Some(r),
            }
        }
        match done {
            None => ui.wake_after(std::time::Duration::from_millis(100)),
            Some(Ok(())) => {
                self.state = State::Done;
                self.progress = (Some(1.0), String::new());
                let shows = match &self.src {
                    Source::AppImage(_) => true,
                    Source::Package(_, i) => i.has_app,
                };
                self.message = Some((true, if shows { tr!("Instalado. Ele já aparece em Todos os Apps.") } else { tr!("Instalado.") }.into()));
                if let Source::AppImage(_) = self.src {
                    self.installed = Some(appimage::apps_folder().join(self.path.file_name().unwrap_or_default()));
                }
            }
            Some(Err(e)) => {
                self.state = State::Idle;
                let e = if e.is_empty() { tr!("o instalador parou.").to_string() } else { e };
                self.message = Some((false, tr!("Não deu certo: {}", e)));
            }
        }
    }
}

impl App for Installer {
    fn ui(&mut self, ui: &mut Ui) {
        self.poll(ui);
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &vgrad(0.0, h, &[(0.0, rgba(238, 238, 240, 255)), (1.0, rgba(222, 222, 226, 255))]));
        let ink = rgba(20, 20, 24, 255);
        let grey = rgba(80, 80, 86, 255);
        let centered = |ui: &mut Ui, t: &str, y: f32, size: f32, bold: bool, col| {
            let t = ui.fonts.ellipsize(t, size, bold, w - 40.0);
            let tw = ui.text_width(&t, size, bold);
            ui.fonts.draw(ui.c, &t, (w - tw) / 2.0, y, size, bold, col);
        };
        centered(ui, &tr!("Instalar “{}”", self.name), 34.0, 15.0, true, ink);
        let (sub, detail) = match &self.src {
            Source::AppImage(_) => (tr!("Arraste o ícone para a pasta Aplicativos para instalar.").to_string(), String::new()),
            Source::Package(Pkg::Deb, i) => (
                tr!("Arraste o ícone para a pasta Aplicativos para instalar.").to_string(),
                [if i.version.is_empty() { String::new() } else { tr!("Versão {}", i.version) }, i.summary.clone()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "),
            ),
            Source::Package(Pkg::Rpm, _) => (
                tr!("Arraste o ícone para a pasta Aplicativos para instalar.").to_string(),
                tr!("Pacote RPM, de outra distribuição: é convertido e pode não funcionar.").to_string(),
            ),
        };
        centered(ui, &sub, 54.0, 11.5, false, grey);
        if !detail.is_empty() {
            centered(ui, &detail, 70.0, 11.0, false, grey);
        }
        // The app on the left, the arrow and the folder on the right.
        let top = 88.0;
        let (ax, ay) = (w * 0.27 - ICON / 2.0, top);
        let (fx, fy) = (w * 0.73 - ICON / 2.0, top);
        let folder = Rect::new(fx - 10.0, fy - 10.0, ICON + 20.0, ICON + 40.0);
        let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
        let (y, x0, x1) = (ay + ICON / 2.0, ax + ICON + 18.0, fx - 18.0);
        pb.move_to(x0, y);
        pb.line_to(x1, y);
        pb.move_to(x1 - 12.0, y - 10.0);
        pb.line_to(x1, y);
        pb.line_to(x1 - 12.0, y + 10.0);
        ui.c.stroke_round(pb.finish(), &solid(rgba(120, 120, 128, 255)), 5.0);
        let over = self.drag.is_some() && folder.contains(ui.pointer());
        if over {
            ui.c.fill(rrect(folder.x, folder.y, folder.w, folder.h, 10.0), &solid(rgba(60, 120, 220, 50)));
        }
        icons::draw(ui.c, ui.fonts, Icon::AppsPlace, fx, fy, ICON, None);
        let fl = tr!("Aplicativos");
        let flw = ui.text_width(fl, 12.0, false);
        ui.fonts.draw(ui.c, fl, fx + (ICON - flw) / 2.0, fy + ICON + 18.0, 12.0, false, ink);
        // The app's icon (draggable while nothing is under way); installed, it is in the folder.
        let idle = matches!(self.state, State::Idle);
        let resp = ui.hit(Rect::new(ax, ay, ICON, ICON));
        if resp.pressed && idle && self.installed.is_none() {
            let (px, py) = ui.pointer();
            self.drag = Some((px - ax, py - ay));
        }
        let (dx, dy) = match self.drag {
            Some((ox, oy)) => {
                let (px, py) = ui.pointer();
                (px - ox, py - oy)
            }
            None => (ax, ay),
        };
        let fallback = if matches!(self.src, Source::AppImage(_)) { Icon::Window } else { Icon::ArchiveFile };
        match &self.icon_img {
            Some(img) => {
                let s = ICON / img.width().max(img.height()) as f32;
                let t = glove_ui::paint::tiny_skia::Transform::from_scale(s * ui.c.scale, s * ui.c.scale).post_translate(dx * ui.c.scale, dy * ui.c.scale);
                ui.c.draw_pixmap_t(img.as_ref(), &glove_ui::paint::tiny_skia::PixmapPaint { quality: glove_ui::paint::tiny_skia::FilterQuality::Bicubic, ..Default::default() }, t);
            }
            None => icons::draw(ui.c, ui.fonts, fallback, dx, dy, ICON, None),
        }
        if self.drag.is_some() {
            ui.wake_after(std::time::Duration::from_millis(16));
            if !ui.mouse_down() {
                self.drag = None;
                if over {
                    self.begin();
                }
            }
        }
        // Bottom: the bar while installing, the message, the AppImage's button.
        let running = matches!(self.state, State::Running(_));
        if running || matches!(self.state, State::Done) {
            let (f, t) = self.progress.clone();
            if !t.is_empty() {
                centered(ui, &t, h - 52.0, 11.0, false, grey);
            }
            if running {
                ui.progress_in(Rect::new(40.0, h - 40.0, w - 80.0, 12.0), f);
            }
        }
        if self.message.is_none() && self.needs_admin() && matches!(self.state, State::Idle | State::Asking(_)) {
            centered(ui, tr!("Pede a senha de administrador: o pacote instala no sistema."), h - 52.0, 11.0, false, grey);
        }
        if let Some((ok, m)) = &self.message {
            let col = if *ok { rgba(30, 110, 50, 255) } else { rgba(180, 30, 30, 255) };
            centered(ui, &m.clone(), if running { h - 66.0 } else { h - 52.0 }, 11.5, !*ok, col);
        }
        if let Source::AppImage(_) = self.src {
            if idle || matches!(self.state, State::Done) {
                let label = if self.installed.is_some() { tr!("Abrir") } else { tr!("Abrir sem Instalar") };
                // The width ui.button takes (the text and its margins, at least 70).
                let bw = (ui.fonts.measure(label, 13.0, false) + 32.0).max(70.0).ceil();
                let mut open = false;
                ui.area(Rect::new(((w - bw) / 2.0).round(), h - 40.0, bw, 28.0), |ui| open = ui.button(label));
                if open {
                    let p = self.installed.clone().unwrap_or_else(|| self.path.clone());
                    match appimage::run_appimage(&p) {
                        Ok(()) => ui.close = true,
                        Err(e) => self.message = Some((false, e)),
                    }
                }
            }
        }
        if !running && !matches!(self.state, State::Asking(_)) && ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) {
            ui.close = true;
        }
    }
}

/// The install window of an AppImage or a package.
pub fn main(path: PathBuf) {
    let (src, dir, name, icon_path) = if let Some(kind) = package_kind(&path) {
        let dir = appimage::private_dir();
        let info = match kind {
            Pkg::Deb => deb_info(&path, dir.as_deref()),
            Pkg::Rpm => rpm_info(&path),
        };
        let (name, icon) = (info.name.clone(), info.icon.clone());
        (Source::Package(kind, info), dir, name, icon)
    } else {
        let inside = appimage::look_inside(&path);
        let name = inside.name.clone().unwrap_or_else(|| file_stem(&path));
        let (dir, icon) = (inside.dir.clone(), inside.icon.clone());
        (Source::AppImage(inside), dir, name, icon)
    };
    let icon_img = icon_path.as_deref().and_then(|p| glove_ui::paint::sysicons::rasterize_file(p, 192));
    let opts = WindowOptions { title: tr!("Instalar App").into(), app_id: "glove.Files".into(), size: (520, 300), fixed: true, min_size: None };
    let app = Installer { path, src, name, icon_img, drag: None, state: State::Idle, progress: (None, String::new()), message: None, installed: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-files: {e}");
    }
    if let Some(d) = dir {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fields_and_the_listing_of_a_deb() {
        assert_eq!(parse_fields("Package: steam-launcher\nVersion: 1:1.0.0.81\nDescription: Launcher for the Steam software\n More text.\n"), ("steam-launcher".into(), "1:1.0.0.81".into(), "Launcher for the Steam software".into()));
        let l = "drwxr-xr-x root/root         0 2024-05-01 10:00 ./usr/share/applications/\n-rw-r--r-- root/root       512 2024-05-01 10:00 ./usr/share/applications/my app.desktop\nlrwxrwxrwx root/root         0 2024-05-01 10:00 ./usr/bin/x -> ../lib/x/x\n";
        assert_eq!(parse_listing(l), vec!["./usr/share/applications/", "./usr/share/applications/my app.desktop", "./usr/bin/x"]);
    }

    #[test]
    fn finds_the_biggest_icon() {
        let m: Vec<String> = ["./usr/share/icons/hicolor/48x48/apps/jogo.png", "./usr/share/icons/hicolor/256x256/apps/jogo.png", "./usr/share/icons/hicolor/128x128/apps/outro.png"].iter().map(|s| s.to_string()).collect();
        assert_eq!(icon_member(&m, "jogo").as_deref(), Some("./usr/share/icons/hicolor/256x256/apps/jogo.png"));
        assert_eq!(icon_member(&m, "nada"), None);
        let m = vec!["./usr/share/pixmaps/jogo.xpm".to_string()];
        assert_eq!(icon_member(&m, "jogo").as_deref(), Some("./usr/share/pixmaps/jogo.xpm"));
    }

    #[test]
    fn the_name_of_an_rpm() {
        let i = rpm_info(Path::new("/x/google-chrome-stable-120.0.6099.109-1.x86_64.rpm"));
        assert_eq!((i.name.as_str(), i.version.as_str()), ("google-chrome-stable", "120.0.6099.109-1"));
    }

    #[test]
    fn the_name_in_the_language_in_use() {
        let (n, i) = launcher_name_icon_in("[Desktop Entry]\nName=Text Editor\nName[pt_BR]=Editor de Texto\nIcon=editor\n[Desktop Action x]\nName=Outra\n", "pt_BR.UTF-8");
        assert_eq!((n.as_deref(), i.as_deref()), (Some("Editor de Texto"), Some("editor")));
    }

    /// A real .deb made here (dpkg-deb --build), read without installing.
    #[test]
    fn reads_a_real_deb() {
        if Command::new("dpkg-deb").arg("--version").output().is_err() {
            return;
        }
        let d = std::env::temp_dir().join(format!("glove-deb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let root = d.join("pkg");
        std::fs::create_dir_all(root.join("DEBIAN")).unwrap();
        std::fs::create_dir_all(root.join("usr/share/applications")).unwrap();
        std::fs::create_dir_all(root.join("usr/share/icons/hicolor/64x64/apps")).unwrap();
        std::fs::write(root.join("DEBIAN/control"), "Package: barco-teste\nVersion: 1.2\nArchitecture: all\nMaintainer: x <x@x>\nDescription: Um barco de teste\n").unwrap();
        std::fs::write(root.join("usr/share/applications/barco.desktop"), "[Desktop Entry]\nType=Application\nName=Barco\nIcon=barco\nExec=barco\n").unwrap();
        let png = glove_ui::paint::Pixmap::new(64, 64).unwrap().encode_png().unwrap();
        std::fs::write(root.join("usr/share/icons/hicolor/64x64/apps/barco.png"), png).unwrap();
        let deb = d.join("barco.deb");
        assert!(Command::new("dpkg-deb").args(["--build", "--root-owner-group"]).arg(&root).arg(&deb).stdout(Stdio::null()).status().unwrap().success());
        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let i = deb_info(&deb, Some(&out));
        assert_eq!((i.name.as_str(), i.package.as_str(), i.version.as_str(), i.summary.as_str(), i.has_app), ("Barco", "barco-teste", "1.2", "Um barco de teste", true));
        assert!(i.icon.as_ref().is_some_and(|p| glove_ui::paint::sysicons::rasterize_file(p, 96).is_some()));
        let _ = std::fs::remove_dir_all(&d);
    }
}
