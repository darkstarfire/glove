//! Menu do app (o do nome em negrito) e menu Janela, montados pelo Glove para
//! qualquer app, e o "Ocultar" (janelas escondidas, que não vão para o Dock).

use glove_config::tr;
use glove_paint::chrome::MenuItem;
use smithay::{desktop::Window, reexports::wayland_server::Resource};

use crate::{
    menus::{AppMenu, Entry},
    shell::{client_nodes, fixed_size, window_info, window_surface, BarTarget, MenuAction, MenuNode},
    state::Glove,
};

/// Título do menu em que o app manda os itens do menu do app (Sobre, Preferências…).
pub const APP_MENU: &str = "@app";
/// Título com que o app manda itens a mais para o menu Janela ("Janela" é o nome antigo).
pub const WINDOW_MENU: &str = "@window";

/// Um menu da barra depois do nome do app.
pub enum BarMenu {
    Client(AppMenu),
    /// Menu Janela do Glove, com os itens que o app tiver posto no "Janela" dele.
    Window(Vec<Entry>),
    /// Menu do Arquivos com a mesa em foco (Arquivo, Editar, Visualizar, Ir).
    Desk(String),
}

impl Glove {
    pub fn window_pid(&self, w: &Window) -> Option<u32> {
        // App X11: o pid que ele anuncia (nunca o do Xwayland, que é de todos).
        if let Some(x) = w.x11_surface() {
            return x.pid();
        }
        let s = window_surface(w)?;
        let client = self.display_handle.get_client(s.id()).ok()?;
        client.get_credentials(&self.display_handle).ok().map(|c| c.pid as u32)
    }

    /// The name of the icon of the app of window `w`: the one of its app_id (Glove apps, the
    /// Dock, the .desktop with that name or StartupWMClass); when nothing has it, the one of
    /// the .desktop that starts its program or a program above it (the Eclipse windows say
    /// only "java", started by /opt/…/SpringToolsForEclipse). "window" when nothing is found.
    pub fn window_icon_name(&self, w: &Window) -> String {
        let app_id = crate::shell::window_info(w).1;
        // A name that has a picture: the Glove's own drawings, or one the theme has (a .desktop
        // may name an icon the theme does not have, and the next source has the real one).
        let usable = |n: &str| n != "window" && (!matches!(glove_paint::icons::Icon::from_name(n), glove_paint::icons::Icon::System(_)) || glove_paint::icons::has_system_icon(n));
        let by_id = glove_config::app_icon_name(&self.config.dock_apps, &app_id);
        if usable(&by_id) {
            return by_id;
        }
        let pid = self.window_pid(w);
        if let Some(icon) = pid.and_then(|pid| program_chain(pid).iter().find_map(|exe| glove_config::desktop_icon_for_exe(exe))).filter(|i| usable(i)) {
            return icon;
        }
        // The app_id is often the icon's name itself ("firefox", "org.gnome.Calculator"), or
        // its last part.
        let lower = app_id.to_lowercase();
        let last = lower.rsplit('.').next().unwrap_or(&lower).to_string();
        for n in [app_id.clone(), lower, last] {
            if !n.is_empty() && !n.contains('/') && glove_paint::icons::has_system_icon(&n) {
                return n;
            }
        }
        // A Steam game, or an X11 program that brings its own picture (winicon.rs).
        let x11 = w.x11_surface().and_then(|x| Some((self.xdisplay?, x.window_id())));
        crate::winicon::icon(&app_id, pid, x11).unwrap_or(by_id)
    }

    /// A janela não tem moldura de ninguém e o Glove dá a sombra e os cantos: os alertas e
    /// as janelas sem barra (`bare_dialog`), e as janelas sem a barra do Glove de um app que
    /// pediu a moldura dele pelo canal dos menus (MOLDURA glove: as do GTK, que guardam em
    /// volta uma margem invisível para redimensionar, como a Jangada).
    pub fn bare_window(&self, w: &Window) -> bool {
        crate::shell::bare_dialog(w) || self.pede_moldura(w)
    }

    /// A janela é de um app que pediu a moldura do Glove (MOLDURA glove) e não tem a barra
    /// do Glove: ganha a sombra e os quatro cantos arredondados (é a janela inteira do app,
    /// como a da Jangada, não um alerta).
    pub fn pede_moldura(&self, w: &Window) -> bool {
        if w.toplevel().is_none() || crate::shell::is_ssd(w) || crate::shell::is_fullscreen(w) {
            return false;
        }
        // A note of the Notes app: the sheet is the whole window (shadow and round corners).
        if crate::shell::note_id(w).is_some() {
            return true;
        }
        // Who asked (their pids), not only how many: closing a Jangada and opening another
        // keeps the count, and the new window kept the answer of the old list (it got the
        // corners of a window with the Glove title bar: only the bottom ones rounded).
        let mut pedidos = 0u64;
        for c in self.menu_clients.iter().filter(|c| c.moldura_glove) {
            pedidos = pedidos.wrapping_mul(1_000_003).wrapping_add(c.pid as u64 + 1);
        }
        if pedidos == 0 {
            return false;
        }
        // O pid de cada janela se lê uma vez por mudança na lista dos que pediram.
        w.user_data().insert_if_missing(|| crate::shell::MolduraGlove(std::cell::Cell::new(None)));
        let Some(m) = w.user_data().get::<crate::shell::MolduraGlove>() else { return false };
        if let Some((n, r)) = m.0.get() {
            if n == pedidos {
                return r;
            }
        }
        let r = self.window_pid(w).is_some_and(|pid| self.menu_clients.iter().any(|c| c.moldura_glove && c.pid == pid));
        m.0.set(Some((pedidos, r)));
        r
    }

    /// Menus da barra depois do nome do app: os do app e, por último, Janela.
    pub fn bar_menus(&self) -> Vec<BarMenu> {
        if self.desk_active() {
            return Glove::desk_bar_titles().into_iter().map(BarMenu::Desk).collect();
        }
        let mut out = Vec::new();
        let mut extra = Vec::new();
        for m in self.focused_menus() {
            if m.title == APP_MENU {
                continue;
            }
            if m.title == WINDOW_MENU || m.title == "Janela" {
                extra = m.items;
                continue;
            }
            out.push(BarMenu::Client(m));
        }
        if self.focused_window().is_some() {
            out.push(BarMenu::Window(extra));
        }
        out
    }

    /// Menu com o nome do app.
    pub fn open_app_menu(&mut self) {
        if self.desk_active() {
            let nodes = self.desk_app_nodes();
            self.show_menu(BarTarget::Title(0), nodes);
            return;
        }
        let focused = self.focused_window();
        let app = self.focused_app_name();
        let pid = self.focused_pid().unwrap_or(0);
        let app_id = focused.as_ref().map(|w| window_info(w).1).unwrap_or_default();
        let mut nodes = Vec::new();

        // Itens do próprio app (Sobre, Preferências…) ou o "Sobre" genérico dos apps do Glove.
        let own = self.focused_menus().into_iter().find(|m| m.title == APP_MENU).map(|m| m.items).unwrap_or_default();
        let own_about = own.iter().any(|e| e.id == "about");
        if !own_about && app_id.starts_with("glove.") && !matches!(app_id.as_str(), "glove.About" | "glove.Logout" | "glove.Browser") {
            nodes.push(MenuNode::new(MenuItem::item(if glove_config::idioma() == "pt" { format!("Sobre {}", with_article(&app)) } else { tr!("Sobre {}", app) }), Some(MenuAction::AboutApp(app_id.clone(), app.clone()))));
        }
        if !own.is_empty() {
            if !nodes.is_empty() {
                nodes.push(MenuNode::sep());
            }
            nodes.extend(client_nodes(pid, own));
        }
        if !nodes.is_empty() {
            nodes.push(MenuNode::sep());
        }

        let has_window = focused.is_some();
        let others = self.space.elements().any(|w| self.window_pid(w) != Some(pid)) && has_window;
        let enable = |it: MenuItem, on: bool| if on { it } else { it.disabled() };
        nodes.push(MenuNode::new(enable(MenuItem::item(tr!("Ocultar {}", app)).with_shortcut(self.binding("hide")), has_window), Some(MenuAction::HideApp(pid))));
        nodes.push(MenuNode::new(enable(MenuItem::item(tr!("Ocultar Outros")).with_shortcut(self.binding("hide_others")), others), Some(MenuAction::HideOthers(pid))));
        nodes.push(MenuNode::new(enable(MenuItem::item(tr!("Mostrar Todos")), !self.hidden.is_empty()), Some(MenuAction::ShowAll)));
        nodes.push(MenuNode::sep());
        nodes.push(MenuNode::new(enable(MenuItem::item(tr!("Encerrar {}", app)), has_window), Some(MenuAction::QuitApp(pid))));
        self.show_menu(BarTarget::Title(0), nodes);
    }

    /// Menu Janela: Minimizar, Zoom, Trazer Todas para a Frente e as janelas do app.
    pub fn window_menu_nodes(&self, extra: Vec<Entry>) -> Vec<MenuNode> {
        let focused = self.focused_window();
        let pid = self.focused_pid().unwrap_or(0);
        let enable = |it: MenuItem, on: bool| if on { it } else { it.disabled() };
        let mut nodes = vec![
            MenuNode::new(enable(MenuItem::item(tr!("Minimizar")).with_shortcut(self.binding("minimize")), focused.is_some()), focused.clone().map(MenuAction::MinimizeWindow)),
            MenuNode::new(enable(MenuItem::item(tr!("Zoom")), focused.as_ref().is_some_and(|w| !fixed_size(w))), focused.clone().map(MenuAction::ZoomWindow)),
            MenuNode::new(
                enable(MenuItem::item(if focused.as_ref().is_some_and(crate::shell::is_fullscreen) { tr!("Sair da Tela Cheia") } else { tr!("Entrar em Tela Cheia") }).with_shortcut(self.binding("fullscreen")), focused.as_ref().is_some_and(|w| !fixed_size(w))),
                focused.clone().map(MenuAction::FullscreenWindow),
            ),
            MenuNode::sep(),
            MenuNode::new(enable(MenuItem::item(tr!("Trazer Todas para a Frente")), focused.is_some()), Some(MenuAction::BringAllToFront(pid))),
        ];
        if !extra.is_empty() {
            nodes.push(MenuNode::sep());
            nodes.extend(client_nodes(pid, extra));
        }
        // Janelas do app: ✓ na da frente, ◆ nas minimizadas.
        let app_name = self.focused_app_name();
        let title_of = |w: &Window| {
            let t = window_info(w).0;
            if t.is_empty() { app_name.clone() } else { t }
        };
        let mut list: Vec<MenuNode> = self
            .windows_of_pid(pid)
            .into_iter()
            .map(|w| MenuNode::new(MenuItem::check(title_of(&w), focused.as_ref() == Some(&w)), Some(MenuAction::FocusWindow(w))))
            .collect();
        // As que estão em outras mesas virtuais, com o número da mesa (escolher vai até lá).
        for (w, _, d) in &self.mesas.away {
            if self.window_pid(w) == Some(pid) {
                let t = format!("{} — {}", title_of(w), tr!("Mesa {}", d + 1));
                list.push(MenuNode::new(MenuItem::item(t), Some(MenuAction::FocusWindow(w.clone()))));
            }
        }
        for (w, _) in &self.minimized {
            if self.window_pid(w) == Some(pid) {
                let mut it = MenuItem::item(title_of(w));
                it.diamond = true;
                list.push(MenuNode::new(it, Some(MenuAction::FocusWindow(w.clone()))));
            }
        }
        if !list.is_empty() {
            nodes.push(MenuNode::sep());
            nodes.extend(list);
        }
        nodes
    }

    /// Esconde as janelas do processo `pid` (sem ir para o Dock).
    pub fn hide_pid(&mut self, pid: u32) {
        for w in self.windows_of_pid(pid) {
            if let Some(loc) = self.space.element_location(&w) {
                self.space.unmap_elem(&w);
                self.hidden.push((w, loc));
            }
        }
        self.focus_topmost(None);
        self.dirty = true;
    }

    pub fn hide_others(&mut self, pid: u32) {
        let others: Vec<u32> = self.space.elements().filter_map(|w| self.window_pid(w)).filter(|p| *p != pid).collect();
        let mut seen = Vec::new();
        for p in others {
            if !seen.contains(&p) {
                seen.push(p);
                self.hide_pid(p);
            }
        }
        if let Some(w) = self.windows_of_pid(pid).pop() {
            self.focus_window(Some(w));
        }
    }

    /// Mostra as janelas escondidas que satisfazem `which` (na ordem em que estavam).
    pub fn unhide_where(&mut self, which: impl Fn(&Window) -> bool) -> Option<Window> {
        let (back, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.hidden).into_iter().partition(|(w, _)| which(w));
        self.hidden = keep;
        let last = back.last().map(|(w, _)| w.clone());
        for (w, loc) in back {
            self.space.map_element(w.clone(), loc, false);
            // A área útil pode ter mudado enquanto ela estava oculta.
            self.refit_window(&w);
        }
        if let Some(w) = &last {
            self.focus_window(Some(w.clone()));
        }
        self.dirty = true;
        last
    }

    /// Janela escolhida no menu Janela: traz para frente (ou volta do Dock).
    pub fn bring_window(&mut self, w: Window) {
        if let Some(i) = self.minimized.iter().position(|(m, _)| *m == w) {
            self.restore_minimized(i);
        } else if self.hidden.iter().any(|(h, _)| *h == w) {
            self.unhide_where(|h| *h == w);
        } else {
            self.focus_window(Some(w));
        }
    }

    /// Todas as janelas do app à frente das outras, mantendo a ordem entre elas.
    pub fn bring_all_to_front(&mut self, pid: u32) {
        let mine = self.windows_of_pid(pid);
        let focused = self.focused_window();
        for w in &mine {
            if Some(w) != focused.as_ref() {
                self.space.raise_element(w, false);
            }
        }
        if let Some(f) = focused {
            self.space.raise_element(&f, true);
        }
        self.dirty = true;
    }
}

/// "Calculadora" → "a Calculadora", "Terminal" → "o Terminal" (para "Sobre …").
fn with_article(name: &str) -> String {
    let first = name.split_whitespace().next().unwrap_or(name);
    let article = if first.ends_with("as") || first.ends_with("ências") {
        "as"
    } else if first.ends_with('s') {
        "os"
    } else if first.ends_with('a') {
        "a"
    } else {
        "o"
    };
    format!("{article} {name}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn artigos() {
        assert_eq!(super::with_article("Calculadora"), "a Calculadora");
        assert_eq!(super::with_article("Terminal"), "o Terminal");
        assert_eq!(super::with_article("Lembretes"), "os Lembretes");
        assert_eq!(super::with_article("Preferências"), "as Preferências");
        assert_eq!(super::with_article("Editor de Texto"), "o Editor de Texto");
        assert_eq!(super::with_article("Xadrez"), "o Xadrez");
    }
}

/// The programs of process `pid` and of the processes above it that may be the app (a
/// launcher that started a runtime, as the Eclipse one starting its Java). Stops at a shell
/// (an app opened from the Terminal is not the Terminal), at a Glove program and at Glove
/// itself.
fn program_chain(pid: u32) -> Vec<std::path::PathBuf> {
    let me = std::process::id();
    let mut out = Vec::new();
    let mut p = pid;
    for _ in 0..6 {
        if p <= 1 || p == me {
            break;
        }
        let Some(exe) = process_exe(p) else { break };
        if !may_be_the_app(&exe) {
            break;
        }
        out.push(exe);
        let Some(parent) = process_parent(p) else { break };
        p = parent;
    }
    out
}

#[cfg(target_os = "freebsd")]
fn process_exe(pid: u32) -> Option<std::path::PathBuf> {
    glove_config::sys::process_path(pid as i32)
}
#[cfg(not(target_os = "freebsd"))]
fn process_exe(pid: u32) -> Option<std::path::PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}
#[cfg(target_os = "freebsd")]
fn process_parent(pid: u32) -> Option<u32> {
    glove_config::sys::process_parent(pid as i32).and_then(|p| u32::try_from(p).ok())
}
#[cfg(not(target_os = "freebsd"))]
fn process_parent(pid: u32) -> Option<u32> {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|s| parent_pid(&s))
}

/// The parent in a /proc/PID/stat line (the name in parentheses may hold spaces and ")").
#[cfg_attr(target_os = "freebsd", allow(dead_code))]
fn parent_pid(stat: &str) -> Option<u32> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// Whether a program above a window can be its app: not a shell, nor a Glove program.
fn may_be_the_app(exe: &std::path::Path) -> bool {
    let name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = name.strip_suffix(" (deleted)").unwrap_or(&name);
    !matches!(name, "sh" | "bash" | "dash" | "zsh" | "fish" | "ksh" | "tcsh" | "csh" | "systemd" | "init" | "sudo" | "env" | "xdg-open" | "gio") && !name.starts_with("glove")
}

#[cfg(test)]
mod chain_tests {
    #[test]
    fn parent_of_stat_line() {
        assert_eq!(super::parent_pid("25097 (java) S 25095 25094 25094 0 -1"), Some(25095));
        assert_eq!(super::parent_pid("7 (a b) c) S 3 7 7"), Some(3));
        assert_eq!(super::parent_pid("garbage"), None);
    }

    /// GLOVE_TEST_PID=<pid of a window's process>: prints the programs above it and the icon
    /// found (checked by hand against a running app; nothing is changed).
    #[test]
    #[ignore]
    fn icon_of_a_running_process() {
        let pid: u32 = std::env::var("GLOVE_TEST_PID").unwrap().parse().unwrap();
        let chain = super::program_chain(pid);
        println!("chain: {chain:?}");
        println!("icon: {:?}", chain.iter().find_map(|e| glove_config::desktop_icon_for_exe(e)));
    }

    #[test]
    fn shells_and_glove_are_not_the_app() {
        use std::path::Path;
        assert!(super::may_be_the_app(Path::new("/opt/sts-5.4.0.RELEASE/SpringToolsForEclipse")));
        assert!(super::may_be_the_app(Path::new("/usr/lib/jvm/bin/java")));
        assert!(!super::may_be_the_app(Path::new("/usr/bin/bash")));
        assert!(!super::may_be_the_app(Path::new("/usr/bin/glove-apps")));
        assert!(!super::may_be_the_app(Path::new("/usr/bin/glove (deleted)")));
    }
}
