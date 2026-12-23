//! Ajudantes que a mesa (desenhada pelo compositor) chama no Arquivos:
//!
//! - `glove-files --open CAMINHO…`: abre como o clique duplo do Arquivos;
//! - `glove-files --transfer move|copy DESTINO ORIGEM…`: copia ou move com a
//!   janela de progresso e o alerta de nome repetido (só aparece se demorar);
//! - `glove-files --desktop-view-options`: Opções de Visualização da mesa (Ctrl+J).

use glove_config::tr;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glove_ui::{run, ui::Ticks, App, Rect, Ui, WindowOptions};

use super::{kind_of, launch, open_file, ops, Entry};

/// Abre cada caminho: pasta numa janela do Arquivos, app pelo .desktop, o resto no app padrão.
pub fn open_paths(paths: &[PathBuf]) {
    for p in paths {
        let Ok(meta) = std::fs::metadata(p) else { continue };
        if meta.is_dir() {
            let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-files"))).unwrap_or_else(|| "glove-files".into());
            let _ = launch(std::process::Command::new(exe).arg(p));
            continue;
        }
        if p.extension().is_some_and(|e| e == "desktop") {
            // A launcher runs whatever its Exec says: one that came from outside (downloaded,
            // out of an archive) asks first, as GNOME does.
            if trusted_launcher(p) || ask_launcher(p) {
                let _ = launch(std::process::Command::new("gio").arg("launch").arg(p));
            }
            continue;
        }
        let e = Entry {
            name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: p.clone(),
            kind: kind_of(p, false),
            size: meta.len(),
            modified: meta.modified().ok(),
            link: false,
            app_icon: None,
            label: glove_config::arquivos::label_of(p),
        };
        open_file(&e);
    }
    // As threads do `launch` recolhem os filhos; dá tempo a elas de iniciar.
    std::thread::sleep(Duration::from_millis(300));
}

/// The folders where the installed apps keep their launchers (the system's, the user's,
/// Flatpak's): these run straight.
fn app_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut v: Vec<PathBuf> = ["/usr/share/applications", "/usr/local/share/applications", "/var/lib/flatpak/exports/share/applications", "/var/lib/snapd/desktop/applications"].iter().map(PathBuf::from).collect();
    v.push(home.join(".local/share/applications"));
    v.push(home.join(".local/share/flatpak/exports/share/applications"));
    v
}

/// A launcher that runs without asking: one of an installed app (also through a link on the
/// desk), or one of the user's own marked executable (trusted: Steam's shortcuts, or one
/// already opened once with "Abrir").
pub(crate) fn trusted_launcher(p: &Path) -> bool {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if let Ok(real) = p.canonicalize() {
        if app_dirs().iter().any(|d| real.starts_with(d)) {
            return true;
        }
    }
    let Ok(m) = std::fs::metadata(p) else { return false };
    m.uid() == unsafe { libc::getuid() } && m.permissions().mode() & 0o100 != 0
}

/// The name and the command of a launcher (what the question shows).
fn launcher_info(p: &Path) -> (String, String) {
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

/// Asks before running a launcher that is not trusted; with Abrir, it becomes trusted
/// (marked executable, as GNOME's "Allow Launching") and runs.
fn ask_launcher(p: &Path) -> bool {
    let (name, exec) = launcher_info(p);
    let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let opts = WindowOptions { title: tr!("Atalho").into(), app_id: "glove.Files".into(), size: (480, 160), fixed: true, min_size: None };
    let answer = std::rc::Rc::new(std::cell::Cell::new(false));
    let app = LauncherQuestion {
        title: tr!("Abrir o atalho “{}”?", name),
        text: tr!("“{}” é um atalho que roda um programa: {}. Abra só se você confia de onde ele veio.", file, if exec.is_empty() { tr!("(nenhum comando)").to_string() } else { exec }),
        answer: answer.clone(),
    };
    let _ = run(opts, app);
    if !answer.get() {
        return false;
    }
    use std::os::unix::fs::PermissionsExt;
    if let Ok(m) = std::fs::metadata(p) {
        let mut perm = m.permissions();
        perm.set_mode(perm.mode() | 0o100);
        let _ = std::fs::set_permissions(p, perm);
    }
    true
}

struct LauncherQuestion {
    title: String,
    text: String,
    answer: std::rc::Rc<std::cell::Cell<bool>>,
}

impl App for LauncherQuestion {
    fn ui(&mut self, ui: &mut Ui) {
        match ui.alert_window(glove_ui::AlertKind::Caution, &self.title, &self.text, &[tr!("Cancelar"), tr!("Abrir")]) {
            Some(1) => {
                self.answer.set(true);
                ui.close = true;
            }
            Some(_) => ui.close = true,
            None => {}
        }
    }
}

/// Copiar ou mover para `dest`. Sem nomes repetidos, começa na hora e só abre a
/// janela de progresso se passar de meio segundo.
pub fn transfer(mv: bool, dest: PathBuf, srcs: Vec<PathBuf>) {
    use std::os::unix::fs::MetadataExt;
    let srcs: Vec<PathBuf> = srcs.into_iter().filter(|s| s.exists() && !dest.starts_with(s) && !(mv && s.parent() == Some(dest.as_path()))).collect();
    if srcs.is_empty() || !dest.is_dir() {
        return;
    }
    // Mover para outro disco vira copiar (como no Mac).
    let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
    let mv = mv && srcs.iter().all(|s| dev(s) == dev(&dest));
    let (items, clashes) = ops::plan(&srcs, &dest);
    let n = items.len();
    let mut app = Transfer { ask: None, job: None, n, mv };
    if clashes.is_empty() {
        let p = ops::start(items, mv);
        let t = Instant::now();
        while !p.finished.load(Ordering::Relaxed) && t.elapsed() < Duration::from_millis(500) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if p.finished.load(Ordering::Relaxed) && p.error.lock().unwrap().is_none() {
            return;
        }
        app.job = Some(p);
    } else {
        app.ask = Some((items, clashes));
    }
    let title = if mv { tr!("Mover") } else { tr!("Copiar") };
    let opts = WindowOptions { title: title.into(), app_id: "glove.Files".into(), size: (440, 130), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-files: {e}");
    }
}

struct Transfer {
    ask: Option<(Vec<ops::Item>, Vec<String>)>,
    job: Option<Arc<ops::Progress>>,
    n: usize,
    mv: bool,
}

impl App for Transfer {
    fn tick(&self) -> Option<Duration> {
        self.job.as_ref().map(|_| Duration::from_millis(100))
    }

    fn ui(&mut self, ui: &mut Ui) {
        use glove_ui::AlertKind;
        if let Some((_, names)) = &self.ask {
            let title = if names.len() == 1 {
                tr!("Já existe um item chamado “{}” nesta pasta.", names[0])
            } else {
                tr!("Já existem {} itens com esses nomes nesta pasta.", names.len())
            };
            let text = tr!("Deseja substituir pelo que está sendo copiado? Substituir apaga o que está lá agora.");
            match ui.alert_window(AlertKind::Caution, &title, text, &[tr!("Parar"), tr!("Manter os dois"), tr!("Substituir")]) {
                Some(0) => ui.close = true,
                Some(c) => {
                    let (mut items, _) = self.ask.take().unwrap();
                    ops::resolve(&mut items, if c == 1 { ops::Conflict::KeepBoth } else { ops::Conflict::Replace });
                    self.job = Some(ops::start(items, self.mv));
                }
                None => {}
            }
            return;
        }
        let Some(p) = self.job.clone() else {
            ui.close = true;
            return;
        };
        if p.finished.load(Ordering::Relaxed) {
            let err = p.error.lock().unwrap().clone();
            match err {
                Some(e) => {
                    if ui.alert_window(AlertKind::Stop, tr!("Não foi possível terminar."), &e, &["OK"]).is_some() {
                        ui.close = true;
                    }
                }
                None => ui.close = true,
            }
            return;
        }
        let w = ui.c.w;
        let verb = if self.mv { tr!("Movendo") } else { tr!("Copiando") };
        let label = format!("{verb} {} {}…", self.n, if self.n == 1 { "item" } else { "itens" });
        ui.fonts.draw(ui.c, &label, 20.0, 30.0, 13.0, true, glove_ui::paint::draw::rgba(20, 20, 20, 255));
        let cur = p.current.lock().unwrap().clone();
        let cur = ui.fonts.ellipsize(&cur, 11.0, false, w - 40.0);
        ui.fonts.draw(ui.c, &cur, 20.0, 50.0, 11.0, false, glove_ui::paint::draw::rgba(70, 70, 70, 255));
        let total = p.total.load(Ordering::Relaxed);
        let frac = if total == 0 { None } else { Some((p.done.load(Ordering::Relaxed) as f32 / total as f32).min(1.0)) };
        ui.progress_in(Rect::new(20.0, 66.0, w - 40.0, 12.0), frac);
        ui.area(Rect::new(w - 110.0, 92.0, 90.0, 24.0), |ui| {
            if ui.button(tr!("Parar")) {
                p.cancel.store(true, Ordering::Relaxed);
            }
        });
    }
}

/// Duplicar: "foto cópia.png" ao lado de cada item (o mesmo nome do Arquivos).
pub fn duplicate(paths: Vec<PathBuf>) {
    let items: Vec<ops::Item> = paths
        .into_iter()
        .filter(|p| p.exists())
        .map(|p| {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            let mut dest = p.with_file_name(tr!("{} cópia{}", stem, ext));
            if dest.exists() {
                dest = ops::free_name(&dest);
            }
            ops::Item { src: p, dest, replace: false }
        })
        .collect();
    if items.is_empty() {
        return;
    }
    let n = items.len();
    let p = ops::start(items, false);
    let t = Instant::now();
    while !p.finished.load(Ordering::Relaxed) && t.elapsed() < Duration::from_millis(500) {
        std::thread::sleep(Duration::from_millis(20));
    }
    if p.finished.load(Ordering::Relaxed) && p.error.lock().unwrap().is_none() {
        return;
    }
    let opts = WindowOptions { title: tr!("Copiar").into(), app_id: "glove.Files".into(), size: (440, 130), fixed: true, min_size: None };
    if let Err(e) = run(opts, Transfer { ask: None, job: Some(p), n, mv: false }) {
        eprintln!("glove-files: {e}");
    }
}

/// Opções de Visualização da mesa.
pub fn view_options() {
    let opts = WindowOptions { title: tr!("Mesa").into(), app_id: "glove.Files".into(), size: (300, 362), fixed: true, min_size: None };
    let config = glove_config::Config::load();
    if let Err(e) = run(opts, ViewOptions { config, pending: false }) {
        eprintln!("glove-files: {e}");
    }
}

struct ViewOptions {
    config: glove_config::Config,
    /// Mudou algo durante um arraste do slider: grava ao soltar.
    pending: bool,
}

const ARRANGE: [(&str, &str); 4] = [("name", "Nome"), ("date", "Data de Modificação"), ("size", "Tamanho"), ("kind", "Tipo")];

impl ViewOptions {
    fn save(&mut self, ui: &Ui) {
        if ui.mouse_down() {
            self.pending = true;
            return;
        }
        self.pending = false;
        let _ = self.config.save();
    }
}

impl App for ViewOptions {
    fn config_changed(&mut self) {
        self.config = glove_config::Config::load();
    }

    fn ui(&mut self, ui: &mut Ui) {
        if self.pending && !ui.mouse_down() {
            self.pending = false;
            let _ = self.config.save();
        }
        ui.area(Rect::new(20.0, 16.0, ui.c.w - 40.0, ui.c.h - 30.0), |ui| {
            let d = self.config.desk.clone();
            ui.label(&format!("Tamanho dos ícones: {0} × {0} px", d.icon_size));
            ui.space(4.0);
            let mut size = d.icon_size as f32;
            let t = Ticks { count: 7, labels: &[(0.0, tr!("Pequeno")), (1.0, tr!("Grande"))], snap: false };
            if ui.slider_ticks(&mut size, 32.0, 128.0, 250.0, &t, true) {
                self.config.desk.icon_size = (size / 4.0).round() as u32 * 4;
                self.save(ui);
            }
            ui.space(10.0);
            ui.horizontal(|ui| {
                ui.label(tr!("Tamanho do texto:"));
                ui.spacing(8.0);
                let sizes: Vec<String> = (10..=16).map(|s| tr!("{} pt", s)).collect();
                let mut i = d.text_size.clamp(10, 16) as usize - 10;
                if ui.popup(&mut i, &sizes, 80.0) {
                    self.config.desk.text_size = 10 + i as u32;
                    self.save(ui);
                }
            });
            ui.space(10.0);
            ui.label(tr!("Posição do nome:"));
            ui.horizontal(|ui| {
                ui.spacing(14.0);
                let mut pos = d.label_right as usize;
                if ui.radio_group(&mut pos, &[tr!("Embaixo"), tr!("À direita")]) {
                    self.config.desk.label_right = pos == 1;
                    self.save(ui);
                }
            });
            ui.space(8.0);
            let mut keep = !d.arrange.is_empty();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut keep, tr!("Manter organizado por")) {
                    self.config.desk.arrange = if keep { "name".into() } else { String::new() };
                    self.save(ui);
                }
            });
            ui.indent(20.0, |ui| {
                ui.set_enabled(keep);
                let names: Vec<String> = ARRANGE.iter().map(|a| tr(a.1).to_string()).collect();
                let mut i = ARRANGE.iter().position(|a| a.0 == d.arrange).unwrap_or(0);
                if ui.popup(&mut i, &names, 180.0) && keep {
                    self.config.desk.arrange = ARRANGE[i].0.into();
                    self.save(ui);
                }
                ui.set_enabled(true);
            });
            ui.space(8.0);
            ui.separator();
            ui.space(6.0);
            ui.label(tr!("Mostrar na mesa:"));
            let mut disks = d.show_disks;
            if ui.checkbox(&mut disks, tr!("Disco do sistema")) {
                self.config.desk.show_disks = disks;
                self.save(ui);
            }
            let mut rem = d.show_removable;
            if ui.checkbox(&mut rem, tr!("Pendrives e discos externos")) {
                self.config.desk.show_removable = rem;
                self.save(ui);
            }
        });
    }
}

/// Ejetar o disco montado em `mount` (pela mesa, pela barra lateral ou pelo Lixo).
/// Só abre janela se não der certo.
pub fn eject(mount: PathBuf) {
    if let Err(e) = glove_config::discos::eject(&mount) {
        let opts = WindowOptions { title: tr!("Ejetar").into(), app_id: "glove.Files".into(), size: (440, 130), fixed: true, min_size: None };
        let _ = run(opts, Notice { kind: glove_ui::AlertKind::Stop, title: tr!("Não foi possível ejetar o disco.").into(), text: e });
    }
}

/// Aviso de disco arrancado sem ejetar (como o do Tiger).
pub fn eject_warning(name: String) {
    let opts = WindowOptions { title: tr!("Disco").into(), app_id: "glove.Files".into(), size: (460, 140), fixed: true, min_size: None };
    let _ = run(
        opts,
        Notice {
            kind: glove_ui::AlertKind::Caution,
            title: tr!("O disco “{}” não foi ejetado corretamente.", name),
            text: tr!("Se possível, ejete o disco antes de desconectá-lo ou desligá-lo. Para ejetar, arraste o disco para o Lixo ou clique em ⏏ ao lado dele no Arquivos.").into(),
        },
    );
}

struct Notice {
    kind: glove_ui::AlertKind,
    title: String,
    text: String,
}

impl App for Notice {
    fn ui(&mut self, ui: &mut Ui) {
        if ui.alert_window(self.kind, &self.title, &self.text, &["OK"]).is_some() {
            ui.close = true;
        }
    }
}

#[cfg(test)]
mod launcher_tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_launcher_from_outside_is_not_trusted_until_marked() {
        let d = std::env::temp_dir().join(format!("glove-launcher-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("foto.jpg.desktop");
        std::fs::write(&p, "[Desktop Entry]\nType=Application\nName=foto.jpg\nExec=sh -c 'echo x'\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!super::trusted_launcher(&p));
        assert_eq!(super::launcher_info(&p), ("foto.jpg".to_string(), "sh -c 'echo x'".to_string()));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(super::trusted_launcher(&p));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_installed_apps_launcher_is_trusted() {
        if let Some(e) = std::fs::read_dir("/usr/share/applications").ok().and_then(|mut r| r.find_map(|e| e.ok().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "desktop")))) {
            assert!(super::trusted_launcher(&e));
        }
    }
}
