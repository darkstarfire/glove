//! Programs that came from outside ask before running (a double click in Files or on the
//! desk): a program (ELF) or an app launcher (`.desktop`) that is not part of an installed
//! app shows a question with "Sempre confiar neste aplicativo".
//!
//! - A launcher is trusted when it belongs to an installed app (its folder), or when its
//!   owner marked it executable (GNOME's "Allow Launching"; Steam makes its own so).
//! - A program is trusted when it lives in the system (`/usr`, `/opt`…), or when it is in the
//!   list `~/.config/glove/trusted.json` with the same size and date: a new file with the
//!   same name asks again.
//! - Get Info shows "Confiar neste aplicativo" to take the trust back (or give it).

use glove_config::tr;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use glove_ui::{run, App, Ui, WindowOptions};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Program {
    /// An app launcher (`.desktop`).
    Launcher,
    /// A program file (ELF), not an AppImage.
    Binary,
}

/// Is it something that runs when opened?
pub fn program_kind(p: &Path) -> Option<Program> {
    let meta = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    if p.extension().is_some_and(|e| e == "desktop") {
        return Some(Program::Launcher);
    }
    if meta.len() < 64 || super::appimage::is_appimage(p) {
        return None;
    }
    let mut head = [0u8; 4];
    std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).ok()?;
    (&head == b"\x7fELF").then_some(Program::Binary)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// The folders where the installed apps keep their launchers (the system's, the user's,
/// Flatpak's, Snap's): these run straight.
fn app_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["/usr/share/applications", "/usr/local/share/applications", "/var/lib/flatpak/exports/share/applications", "/var/lib/snapd/desktop/applications"].iter().map(PathBuf::from).collect();
    v.push(home().join(".local/share/applications"));
    v.push(home().join(".local/share/flatpak/exports/share/applications"));
    v
}

/// The folders of the system's programs (installed by packages): these run straight.
const SYSTEM_DIRS: [&str; 5] = ["/usr/", "/opt/", "/snap/", "/bin/", "/sbin/"];

/// Trusted by where it is (an installed app, a program of the system): the user's
/// checkbox does not change it.
pub fn trusted_by_place(p: &Path, kind: Program) -> bool {
    let Ok(real) = p.canonicalize() else { return false };
    match kind {
        Program::Launcher => app_dirs().iter().any(|d| real.starts_with(d)),
        Program::Binary => SYSTEM_DIRS.iter().any(|d| real.starts_with(d)),
    }
}

fn list_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("glove/trusted.json")
}

/// What identifies a trusted program: its real path, size and modification time.
fn identity(p: &Path) -> Option<(String, u64, i64)> {
    let real = p.canonicalize().ok()?;
    let m = std::fs::metadata(&real).ok()?;
    Some((real.to_string_lossy().into_owned(), m.len(), m.mtime()))
}

fn read_list(file: &Path) -> Vec<(String, u64, i64)> {
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    v.get("programs")
        .and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|e| Some((e.get("path")?.as_str()?.to_string(), e.get("size")?.as_u64()?, e.get("mtime")?.as_i64()?))).collect())
        .unwrap_or_default()
}

fn write_list(file: &Path, list: &[(String, u64, i64)]) -> Result<(), String> {
    let items: Vec<serde_json::Value> = list.iter().map(|(p, s, t)| serde_json::json!({ "path": p, "size": s, "mtime": t })).collect();
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = file.with_extension("json.new");
    std::fs::write(&tmp, serde_json::to_string_pretty(&serde_json::json!({ "programs": items })).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file).map_err(|e| e.to_string())
}

/// Runs without asking?
pub fn trusted(p: &Path, kind: Program) -> bool {
    trusted_in(p, kind, &list_file())
}

fn trusted_in(p: &Path, kind: Program, list: &Path) -> bool {
    if trusted_by_place(p, kind) {
        return true;
    }
    match kind {
        Program::Launcher => std::fs::metadata(p).is_ok_and(|m| m.uid() == unsafe { libc::getuid() } && m.permissions().mode() & 0o100 != 0),
        Program::Binary => identity(p).is_some_and(|id| read_list(list).contains(&id)),
    }
}

/// Gives or takes back the trust (the checkbox of the question and of Get Info).
pub fn set_trusted(p: &Path, kind: Program, on: bool) -> Result<(), String> {
    set_trusted_in(p, kind, on, &list_file())
}

fn set_trusted_in(p: &Path, kind: Program, on: bool, list: &Path) -> Result<(), String> {
    match kind {
        Program::Launcher => set_exec(p, on),
        Program::Binary => {
            let id = identity(p).ok_or_else(|| tr!("O arquivo não existe mais.").to_string())?;
            let mut l = read_list(list);
            // The same path with another size or date is an older file: it goes.
            l.retain(|e| e.0 != id.0);
            if on {
                l.push(id);
            }
            write_list(list, &l)
        }
    }
}

fn set_exec(p: &Path, on: bool) -> Result<(), String> {
    let m = std::fs::metadata(p).map_err(|e| e.to_string())?;
    let mut perm = m.permissions();
    let mode = if on { perm.mode() | 0o100 } else { perm.mode() & !0o111 };
    perm.set_mode(mode);
    std::fs::set_permissions(p, perm).map_err(|e| tr!("Não foi possível mudar: {}", e))
}

/// The name and the command of a launcher (what the question shows).
pub fn launcher_info(p: &Path) -> (String, String) {
    let text = std::fs::read_to_string(p).unwrap_or_default();
    let mut in_entry = false;
    let (mut name, mut exec) = (String::new(), String::new());
    for l in text.lines() {
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
        } else if in_entry {
            if let Some(v) = l.strip_prefix("Name=").filter(|_| name.is_empty()) {
                name = v.trim().to_string();
            } else if let Some(v) = l.strip_prefix("Exec=").filter(|_| exec.is_empty()) {
                exec = v.trim().to_string();
            }
        }
    }
    if name.is_empty() {
        name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }
    (name, exec)
}

/// Opens a program or launcher: straight when trusted, else after the question. Runs in
/// a process with no window of its own (`glove-files --open`), as the question is a window.
pub fn open_program(p: &Path, kind: Program) {
    if !trusted(p, kind) {
        match ask(p, kind) {
            None => return,
            Some(always) => {
                if always {
                    if let Err(e) = set_trusted(p, kind, true) {
                        eprintln!("glove-files: {e}");
                    }
                }
            }
        }
    }
    let r = match kind {
        Program::Launcher => super::launch(std::process::Command::new("gio").arg("launch").arg(p)),
        Program::Binary => {
            // A downloaded program comes without the execution bit: opening it gives it.
            if std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o100 == 0) {
                let _ = set_exec(p, true);
            }
            let mut c = std::process::Command::new(p);
            if let Some(d) = p.parent() {
                c.current_dir(d);
            }
            super::launch(&mut c)
        }
    };
    if let Err(e) = r {
        eprintln!("glove-files: {}: {e}", p.display());
    }
}

/// The question; `Some(always)` when Abrir.
fn ask(p: &Path, kind: Program) -> Option<bool> {
    let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (title, text) = match kind {
        Program::Launcher => {
            let (name, exec) = launcher_info(p);
            let exec = if exec.is_empty() { tr!("(nenhum comando)").to_string() } else { exec };
            (tr!("Abrir o atalho “{}”?", name), tr!("“{}” é um atalho que roda um programa: {}. Abra só se você confia de onde ele veio.", file, exec))
        }
        Program::Binary => {
            let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
            (tr!("Abrir o programa “{}”?", file), tr!("“{}” é um programa (em {}). Ele pode fazer tudo o que a sua conta faz: abra só se você confia de onde ele veio.", file, dir))
        }
    };
    let opts = WindowOptions { title: tr!("Abrir").into(), app_id: "glove.Files".into(), size: (480, 170), fixed: true, min_size: None };
    let answer = std::rc::Rc::new(std::cell::Cell::new(None));
    let _ = run(opts, Question { title, text, always: false, answer: answer.clone() });
    answer.get()
}

struct Question {
    title: String,
    text: String,
    always: bool,
    answer: std::rc::Rc<std::cell::Cell<Option<bool>>>,
}

impl App for Question {
    fn ui(&mut self, ui: &mut Ui) {
        match ui.alert_window_check(glove_ui::AlertKind::Caution, &self.title, &self.text, tr!("Sempre confiar neste aplicativo"), &mut self.always, &[tr!("Cancelar"), tr!("Abrir")]) {
            Some(1) => {
                self.answer.set(Some(self.always));
                ui.close = true;
            }
            Some(_) => ui.close = true,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-trust-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_launcher_from_outside_is_not_trusted_until_marked() {
        let d = dir("launcher");
        let p = d.join("foto.jpg.desktop");
        std::fs::write(&p, "[Desktop Entry]\nType=Application\nName=foto.jpg\nExec=sh -c 'echo x'\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        let list = d.join("trusted.json");
        assert_eq!(program_kind(&p), Some(Program::Launcher));
        assert!(!trusted_in(&p, Program::Launcher, &list));
        assert_eq!(launcher_info(&p), ("foto.jpg".to_string(), "sh -c 'echo x'".to_string()));
        set_trusted_in(&p, Program::Launcher, true, &list).unwrap();
        assert!(trusted_in(&p, Program::Launcher, &list));
        set_trusted_in(&p, Program::Launcher, false, &list).unwrap();
        assert!(!trusted_in(&p, Program::Launcher, &list));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_installed_apps_launcher_and_a_system_program_are_trusted() {
        if let Some(e) = std::fs::read_dir("/usr/share/applications").ok().and_then(|mut r| r.find_map(|e| e.ok().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "desktop")))) {
            assert!(trusted_by_place(&e, Program::Launcher));
        }
        assert_eq!(program_kind(Path::new("/bin/true")), Some(Program::Binary));
        assert!(trusted_by_place(Path::new("/bin/true"), Program::Binary));
    }

    #[test]
    fn a_program_is_trusted_until_the_file_changes() {
        let d = dir("binary");
        let p = d.join("jogo");
        std::fs::copy("/bin/true", &p).unwrap();
        let list = d.join("trusted.json");
        assert_eq!(program_kind(&p), Some(Program::Binary));
        assert!(!trusted_in(&p, Program::Binary, &list));
        set_trusted_in(&p, Program::Binary, true, &list).unwrap();
        assert!(trusted_in(&p, Program::Binary, &list));
        // Another file with the same name (a new download).
        let mut bytes = std::fs::read("/bin/true").unwrap();
        bytes.extend_from_slice(b"outro");
        std::fs::write(&p, bytes).unwrap();
        assert!(!trusted_in(&p, Program::Binary, &list));
        // Trusting it again leaves one entry for the path.
        set_trusted_in(&p, Program::Binary, true, &list).unwrap();
        assert_eq!(read_list(&list).len(), 1);
        set_trusted_in(&p, Program::Binary, false, &list).unwrap();
        assert!(!trusted_in(&p, Program::Binary, &list));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_text_file_is_not_a_program() {
        let d = dir("text");
        let p = d.join("notas.txt");
        std::fs::write(&p, "x".repeat(100)).unwrap();
        assert_eq!(program_kind(&p), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
