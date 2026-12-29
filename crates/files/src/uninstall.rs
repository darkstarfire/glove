//! Uninstalling an app (`glove-files --uninstall FILE.desktop`, from All Apps): the question,
//! the administrator password when the app is part of the system, and the progress.
//!
//! Where the app came from, by its launcher:
//! - an AppImage installed by Glove (`X-Glove-AppImage=`): the file, its icon and the
//!   launcher go (no password);
//! - Flatpak (the system's, with the password, or the user's) and Snap;
//! - a Debian package (`dpkg -S` of the launcher): `apt-get remove`, simulated first: a
//!   removal that would take Glove or an essential package along does not happen;
//! - a launcher of the user's own, of no package: only the launcher goes.

use glove_config::tr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use glove_ui::{admin, run, App, Rect, Ui, WindowOptions};

#[derive(Debug, PartialEq, Clone)]
pub enum Origin {
    AppImage { file: PathBuf, icon: Option<PathBuf> },
    Flatpak { id: String, system: bool },
    Snap(String),
    /// The package, and the others the removal takes along.
    Package { name: String, also: Vec<String> },
    /// A launcher of no package (made by the user or an app): only it goes.
    Launcher,
}

impl Origin {
    fn needs_admin(&self) -> bool {
        matches!(self, Origin::Flatpak { system: true, .. } | Origin::Snap(_) | Origin::Package { .. })
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// The fields of the launcher that matter here: the name, the icon, the AppImage.
fn fields(text: &str) -> (Option<String>, Option<String>, Option<String>) {
    let (mut name, mut icon, mut appimage, mut in_entry) = (None, None, None, false);
    for l in text.lines() {
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
        } else if in_entry {
            if let Some(v) = l.strip_prefix("Name=") {
                name.get_or_insert_with(|| v.trim().to_string());
            } else if let Some(v) = l.strip_prefix("Icon=") {
                icon.get_or_insert_with(|| v.trim().to_string());
            } else if let Some(v) = l.strip_prefix("X-Glove-AppImage=") {
                appimage.get_or_insert_with(|| v.trim().to_string());
            }
        }
    }
    (name, icon, appimage)
}

/// The package of a file by `dpkg -S` ("nome:amd64: /usr/share/…" or "nome: /usr/share/…").
fn parse_dpkg_s(out: &str) -> Option<String> {
    let line = out.lines().find(|l| !l.starts_with("diversion"))?;
    let (pkgs, _) = line.split_once(": ")?;
    let first = pkgs.split(", ").next()?;
    Some(first.split(':').next().unwrap_or(first).trim().to_string()).filter(|s| !s.is_empty())
}

/// What `apt-get -s remove` would take: the packages ("Remv x [1.0]"), and whether an
/// essential one is among them.
fn parse_simulation(out: &str) -> (Vec<String>, bool) {
    let removed = out.lines().filter_map(|l| l.strip_prefix("Remv ")).filter_map(|r| r.split_whitespace().next()).map(String::from).collect();
    (removed, out.contains("essential packages will be removed") || out.contains("pacotes essenciais"))
}

/// Glove's own packages, that no uninstall takes.
fn is_glove(pkg: &str) -> bool {
    pkg == "glove" || pkg.starts_with("glove-") || pkg == "glove-os"
}

/// Where the app came from; Err with the reason when it cannot be uninstalled.
pub fn origin_of(desktop: &Path) -> Result<(String, Origin), String> {
    let text = std::fs::read_to_string(desktop).map_err(|e| e.to_string())?;
    let (name, icon, appimage) = fields(&text);
    let name = name.unwrap_or_else(|| desktop.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    if let Some(file) = appimage {
        let icon = icon.map(PathBuf::from).filter(|i| i.starts_with(home().join(".local/share/glove/appimages")));
        return Ok((name, Origin::AppImage { file: PathBuf::from(file), icon }));
    }
    let real = desktop.canonicalize().unwrap_or_else(|_| desktop.to_path_buf());
    let stem = real.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if real.starts_with("/var/lib/flatpak/exports/share/applications") {
        return Ok((name, Origin::Flatpak { id: stem, system: true }));
    }
    if real.starts_with(home().join(".local/share/flatpak/exports/share/applications")) {
        return Ok((name, Origin::Flatpak { id: stem, system: false }));
    }
    if real.starts_with("/var/lib/snapd/desktop/applications") {
        return Ok((name, Origin::Snap(stem.split('_').next().unwrap_or(&stem).to_string())));
    }
    let out = Command::new("dpkg").arg("-S").arg(&real).env("LC_ALL", "C").stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let Some(pkg) = parse_dpkg_s(&out) else {
        if real.starts_with(home()) {
            return Ok((name, Origin::Launcher));
        }
        return Err(tr!("Não foi possível saber de qual pacote ele é.").into());
    };
    if is_glove(&pkg) {
        return Err(tr!("Ele faz parte do Glove.").into());
    }
    let sim = Command::new("apt-get").args(["-s", "remove", &pkg]).env("LC_ALL", "C").stderr(Stdio::piped()).output().map(|o| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))).unwrap_or_default();
    let (removed, essential) = parse_simulation(&sim);
    if essential {
        return Err(tr!("Tirá-lo levaria junto um pacote essencial do sistema.").into());
    }
    if let Some(g) = removed.iter().find(|p| is_glove(p)) {
        return Err(tr!("Tirá-lo levaria junto o Glove ({}).", g));
    }
    let also = removed.into_iter().filter(|p| *p != pkg).collect();
    Ok((name, Origin::Package { name: pkg, also }))
}

enum Event {
    Progress(Option<f32>, String),
    Done(Result<(), String>),
}

enum State {
    Ask,
    Password(admin::Prompt),
    Running(Receiver<Event>),
    Done(Instant),
    Failed(String),
}

struct Uninstall {
    desktop: PathBuf,
    name: String,
    origin: Result<Origin, String>,
    state: State,
    progress: (Option<f32>, String),
}

const APT: [&str; 8] = ["apt-get", "-y", "-o", "APT::Status-Fd=1", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"];

impl Uninstall {
    fn question(&self) -> String {
        match &self.origin {
            Ok(Origin::AppImage { file, .. }) => tr!("O AppImage “{}” é apagado de vez (não vai para a Lixeira).", file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Ok(Origin::Flatpak { id, .. }) => tr!("O Flatpak {} sai do computador.", id),
            Ok(Origin::Snap(s)) => tr!("O Snap {} sai do computador. Pede a senha de administrador.", s),
            Ok(Origin::Package { name, also }) if also.is_empty() => tr!("O pacote {} sai do sistema. Pede a senha de administrador.", name),
            Ok(Origin::Package { name, also }) => tr!("O pacote {} sai do sistema, e com ele: {}. Pede a senha de administrador.", name, also.join(", ")),
            Ok(Origin::Launcher) => tr!("Só o atalho sai (ele não é de um pacote).").into(),
            Err(e) => e.clone(),
        }
    }

    fn begin(&mut self) {
        let Ok(origin) = self.origin.clone() else { return };
        if !origin.needs_admin() {
            self.start(None);
            return;
        }
        match admin::sudo_state() {
            admin::Sudo::Free => self.start(None),
            admin::Sudo::Password => self.state = State::Password(admin::Prompt::new(tr!("Excluir “{}” do sistema.", self.name))),
            admin::Sudo::No => self.state = State::Failed(tr!("Excluir um app do sistema pede uma conta de administrador.").into()),
        }
    }

    fn start(&mut self, password: Option<admin::Credential>) {
        let Ok(origin) = self.origin.clone() else { return };
        let (tx, rx) = channel();
        self.progress = (None, tr!("Excluindo…").into());
        let desktop = self.desktop.clone();
        match origin {
            Origin::AppImage { file, icon } => {
                std::thread::spawn(move || {
                    let r = (|| {
                        // Deleted for good: put back from the Trash it went to its hidden
                        // folder and was lost from sight (the app was gone all the same).
                        if file.exists() {
                            std::fs::remove_file(&file).map_err(|e| e.to_string())?;
                        }
                        if let Some(i) = icon {
                            let _ = std::fs::remove_file(i);
                        }
                        std::fs::remove_file(&desktop).map_err(|e| e.to_string())
                    })();
                    let _ = tx.send(Event::Done(r));
                });
            }
            Origin::Launcher => {
                let _ = tx.send(Event::Done(std::fs::remove_file(&desktop).map_err(|e| e.to_string())));
            }
            Origin::Flatpak { id, system: false } => {
                std::thread::spawn(move || {
                    let o = Command::new("flatpak").args(["uninstall", "--user", "-y", "--noninteractive", &id]).stdin(Stdio::null()).output();
                    let r = match o {
                        Ok(o) if o.status.success() => Ok(()),
                        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).lines().rfind(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()),
                        Err(e) => Err(e.to_string()),
                    };
                    let _ = tx.send(Event::Done(r));
                });
            }
            Origin::Flatpak { id, system: true } => stream(vec!["flatpak".into(), "uninstall".into(), "--system".into(), "-y".into(), "--noninteractive".into(), id], password, tx),
            Origin::Snap(s) => stream(vec!["snap".into(), "remove".into(), s], password, tx),
            Origin::Package { name, .. } => {
                let mut a: Vec<String> = vec!["env".into(), "DEBIAN_FRONTEND=noninteractive".into()];
                a.extend(APT.iter().map(|s| s.to_string()));
                a.extend(["remove".into(), name]);
                stream(a, password, tx);
            }
        }
        self.state = State::Running(rx);
    }

    fn poll(&mut self, ui: &mut Ui) {
        if let State::Password(p) = &mut self.state {
            match p.sheet(ui) {
                admin::Answer::Waiting => {}
                admin::Answer::Cancel => self.state = State::Ask,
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
            None => ui.wake_after(Duration::from_millis(100)),
            Some(Ok(())) => self.state = State::Done(Instant::now()),
            Some(Err(e)) => self.state = State::Failed(if e.is_empty() { tr!("o programa parou.").to_string() } else { e }),
        }
    }
}

/// Runs as administrator, the apt's progress into the bar.
fn stream(args: Vec<String>, password: Option<admin::Credential>, tx: std::sync::mpsc::Sender<Event>) {
    let steps = admin::run_stream(args, password);
    std::thread::spawn(move || {
        for step in steps {
            match step {
                admin::Step::Line(l) => {
                    if let Some((f, t)) = admin::apt_progress(&l) {
                        let _ = tx.send(Event::Progress(Some(f), t));
                    }
                }
                admin::Step::Done(r) => {
                    let _ = tx.send(Event::Done(r));
                    return;
                }
            }
        }
    });
}

impl App for Uninstall {
    fn ui(&mut self, ui: &mut Ui) {
        self.poll(ui);
        let kind = glove_ui::AlertKind::Caution;
        match &self.state {
            State::Ask | State::Password(_) => {
                if self.origin.is_err() {
                    let text = self.question();
                    if ui.alert_window(glove_ui::AlertKind::Stop, &tr!("Não é possível excluir “{}”.", self.name), &text, &["OK"]).is_some() {
                        ui.close = true;
                    }
                    return;
                }
                let text = self.question();
                match ui.alert_window(kind, &tr!("Excluir “{}”?", self.name), &text, &[tr!("Cancelar"), tr!("Excluir")]) {
                    Some(1) if matches!(self.state, State::Ask) => self.begin(),
                    Some(0) => ui.close = true,
                    _ => {}
                }
            }
            State::Running(_) => {
                let (f, t) = self.progress.clone();
                let t = if t.is_empty() { tr!("Excluindo…").to_string() } else { t };
                // The question's place: the title and the bar under it, without buttons.
                let _ = ui.alert_window(kind, &tr!("Excluindo “{}”…", self.name), &t, &[]);
                let w = ui.c.w;
                ui.set_enabled(true);
                ui.progress_in(Rect::new(100.0, ui.c.h - 34.0, w - 120.0, 12.0), f);
            }
            State::Done(at) => {
                let _ = ui.alert_window(glove_ui::AlertKind::Note, &tr!("“{}” foi excluído.", self.name), "", &[]);
                if at.elapsed() > Duration::from_millis(1500) {
                    ui.close = true;
                } else {
                    ui.wake_after(Duration::from_millis(200));
                }
            }
            State::Failed(e) => {
                let e = e.clone();
                if ui.alert_window(glove_ui::AlertKind::Stop, &tr!("Não foi possível excluir “{}”.", self.name), &e, &["OK"]).is_some() {
                    ui.close = true;
                }
            }
        }
    }
}

pub fn main(desktop: PathBuf) {
    let (name, origin) = match origin_of(&desktop) {
        Ok((n, o)) => (n, Ok(o)),
        Err(e) => (fields(&std::fs::read_to_string(&desktop).unwrap_or_default()).0.unwrap_or_default(), Err(e)),
    };
    let opts = WindowOptions { title: tr!("Excluir App").into(), app_id: "glove.Files".into(), size: (460, 150), fixed: true, min_size: None };
    let app = Uninstall { desktop, name, origin, state: State::Ask, progress: (None, String::new()) };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-files: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_of_a_file() {
        assert_eq!(parse_dpkg_s("firefox-esr: /usr/share/applications/firefox-esr.desktop\n").as_deref(), Some("firefox-esr"));
        assert_eq!(parse_dpkg_s("libfoo1:amd64: /usr/share/applications/foo.desktop\n").as_deref(), Some("libfoo1"));
        assert_eq!(parse_dpkg_s(""), None);
    }

    #[test]
    fn what_a_removal_takes() {
        let out = "Remv steam-launcher [1:1.0.0.81]\nRemv steam-libs-i386:i386 [1:1.0.0.81]\n";
        assert_eq!(parse_simulation(out), (vec!["steam-launcher".to_string(), "steam-libs-i386:i386".to_string()], false));
        assert!(parse_simulation("WARNING: The following essential packages will be removed.\n").1);
    }

    #[test]
    fn glove_does_not_go() {
        assert!(is_glove("glove") && is_glove("glove-session"));
        assert!(!is_glove("firefox-esr"));
    }

    #[test]
    fn an_appimage_installed_by_glove() {
        let d = std::env::temp_dir().join(format!("glove-uninstall-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("appimage-jogo.desktop");
        std::fs::write(&p, "[Desktop Entry]\nType=Application\nName=Jogo\nExec=x\nIcon=/nao/e/daqui.png\nX-Glove-AppImage=/home/x/Aplicativos/Jogo.AppImage\n").unwrap();
        let (name, o) = origin_of(&p).unwrap();
        assert_eq!(name, "Jogo");
        // An icon outside Glove's folder is not removed.
        assert_eq!(o, Origin::AppImage { file: PathBuf::from("/home/x/Aplicativos/Jogo.AppImage"), icon: None });
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A real launcher of the system: its package is found (and the removal is only simulated).
    #[test]
    fn a_package_of_the_system() {
        let p = Path::new("/usr/share/applications/firefox-esr.desktop");
        if !p.exists() {
            return;
        }
        // On Glove OS, glove-os depends on it: the removal would take Glove, and it is refused.
        match origin_of(p) {
            Ok((_, o)) => assert!(matches!(o, Origin::Package { ref name, .. } if name == "firefox-esr"), "{o:?}"),
            Err(e) => assert!(e.contains("Glove"), "{e}"),
        }
    }
}
