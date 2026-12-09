//! Registros (como o Console da era): as fontes à esquerda (a sessão do
//! Glove, o sistema e o kernel pelo journalctl) e as linhas à direita, com
//! filtro e atualização a cada poucos segundos.

use glove_config::tr;
use std::process::Command;
use std::time::Duration;

use glove_ui::{
    paint::{draw::*, Color},
    run, App, Menu, MenuItem, Rect, Ui, WindowOptions, SEARCH_H,
};

const SOURCES: [&str; 4] = ["Sessão do Glove", "Sessão anterior", "Sistema (desde a partida)", "Kernel"];
const ROW: f32 = 15.0;
const MAX_LINES: usize = 3000;
/// The log of the Glove session and the one of the session before it (`glove-session`
/// writes them), in the state folder of Glove.
const LOG: &str = "session.log";
const PREVIOUS_LOG: &str = "session.log.previous";

fn state_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")).join("glove")
}

/// The logs a session of up to Glove 0.15.1 left in `dir` (`sessao.log` and
/// `sessao.log.anterior`) take today's names. It happens once, here or in the next
/// `glove-session`: after that there is nothing left to move. The log of a session that
/// is still open goes on being written under the new name.
fn move_old_logs(dir: &std::path::Path) {
    glove_config::move_stored(&dir.join("sessao.log"), &dir.join(LOG));
    glove_config::move_stored(&dir.join("sessao.log.anterior"), &dir.join(PREVIOUS_LOG));
}

/// Tira as cores de terminal (ESC[…m) que o log do Glove tem.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' && it.peek() == Some(&'[') {
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn load(source: usize) -> Vec<String> {
    let text = match source {
        0 => std::fs::read_to_string(state_dir().join(LOG)).unwrap_or_else(|_| "Ainda não há registro da sessão do Glove (só existe ao entrar pela tela de login).".into()),
        1 => std::fs::read_to_string(state_dir().join(PREVIOUS_LOG)).unwrap_or_else(|_| "Não há registro da sessão anterior.".into()),
        2 => Command::new("journalctl").args(["-b", "--no-pager", "-o", "short", "-n", "3000"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(),
        _ => Command::new("journalctl").args(["-k", "-b", "--no-pager", "-o", "short", "-n", "3000"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(),
    };
    let mut v: Vec<String> = text.lines().map(strip_ansi).collect();
    if v.len() > MAX_LINES {
        v.drain(..v.len() - MAX_LINES);
    }
    if v.is_empty() {
        v.push(tr!("Sem linhas (talvez falte permissão para ler o registro do sistema).").into());
    }
    v
}

/// The lines of a source, each with its lowercase copy for the filter (made once, when
/// the lines arrive: the filter lowercased up to 3000 lines at every frame).
#[derive(Debug, Default)]
struct Lines {
    text: Vec<String>,
    lower: Vec<String>,
}

impl Lines {
    fn new(text: Vec<String>) -> Self {
        let lower = text.iter().map(|l| l.to_lowercase()).collect();
        Lines { text, lower }
    }

    /// The lines with `filter` (already in lowercase; empty: all of them).
    fn matching<'a>(&'a self, filter: &'a str) -> impl Iterator<Item = &'a String> + 'a {
        self.text.iter().zip(&self.lower).filter(move |(_, low)| filter.is_empty() || low.contains(filter)).map(|(l, _)| l)
    }
}

impl PartialEq for Lines {
    fn eq(&self, o: &Self) -> bool {
        self.text == o.text
    }
}

struct Registros {
    source: Option<usize>,
    lines: Lines,
    filter: String,
    scroll: f32,
    /// Acompanha o fim (como o "rolar até o fim" automático).
    follow: bool,
    /// The reading of the beat under way (in a thread), with the source it reads.
    reading: Option<(usize, std::sync::mpsc::Receiver<Lines>)>,
    /// The lines changed at the last beat (the window is redrawn only then).
    changed: bool,
}

/// Reads a source in a thread (`read`: the `journalctl` or the log file, up to 3000 lines).
fn read_in_thread(source: usize, read: impl FnOnce(usize) -> Vec<String> + Send + 'static) -> (usize, std::sync::mpsc::Receiver<Lines>) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Lines::new(read(source)));
    });
    (source, rx)
}

impl Registros {
    /// The beat: takes the reading that arrived (if it is still of the source shown and
    /// brought something new) and, following the end, starts the next one.
    fn beat(&mut self, read: impl FnOnce(usize) -> Vec<String> + Send + 'static) {
        let source = self.source.unwrap_or(0);
        if let Some((from, rx)) = &self.reading {
            match rx.try_recv() {
                Ok(lines) => {
                    if *from == source && lines != self.lines {
                        self.lines = lines;
                        self.changed = true;
                    }
                    self.reading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.reading = None,
            }
        }
        if self.follow {
            self.reading = Some(read_in_thread(source, read));
        }
    }
}

impl App for Registros {
    fn ui(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        for k in ui.keys() {
            match k.combo.as_str() {
                "Ctrl+W" => acts.push("close".into()),
                "Ctrl+R" => acts.push("reload".into()),
                "Ctrl+K" => acts.push("clear-filter".into()),
                _ => {}
            }
        }
        for a in acts {
            match a.as_str() {
                "close" => ui.close = true,
                "reload" => self.lines = Lines::new(load(self.source.unwrap_or(0))),
                "clear-filter" => self.filter.clear(),
                _ => {}
            }
        }
        // Barra: filtro.
        let bar = 40.0;
        ui.c.fill_rect(0.0, 0.0, w, bar, &vgrad(0.0, bar, &[(0.0, rgba(236, 236, 238, 255)), (1.0, rgba(206, 206, 210, 255))]));
        ui.c.hline(0.0, bar - 1.0, w, rgba(140, 140, 146, 255));
        ui.search_field_in(Rect::new(w - 230.0, (bar - SEARCH_H) / 2.0, 216.0, SEARCH_H), &mut self.filter, tr!("Filtrar"));
        let mut follow = self.follow;
        ui.area(Rect::new(12.0, 10.0, 220.0, 22.0), |ui| {
            ui.checkbox(&mut follow, tr!("Acompanhar o fim"));
        });
        self.follow = follow;
        // Fontes.
        let names: Vec<String> = SOURCES.iter().map(|s| tr(s).to_string()).collect();
        let before = self.source;
        ui.area(Rect::new(8.0, bar + 8.0, 190.0, h - bar - 16.0), |ui| {
            ui.list(&mut self.source, &names, 190.0, h - bar - 16.0);
        });
        if self.source != before {
            self.lines = Lines::new(load(self.source.unwrap_or(0)));
            self.scroll = f32::MAX;
        }
        // Linhas (com o filtro), em fonte de largura fixa no papel branco.
        let f = self.filter.trim().to_lowercase();
        let shown: Vec<&String> = self.lines.matching(&f).collect();
        let r = Rect::new(206.0, bar + 8.0, w - 214.0, h - bar - 16.0);
        let content = shown.len() as f32 * ROW + 8.0;
        if self.follow {
            self.scroll = f32::MAX;
        }
        let area = ui.scroll_area(r, &mut self.scroll, content, ROW * 3.0);
        let first = (self.scroll / ROW) as usize;
        let count = (area.h / ROW) as usize + 2;
        let off = self.scroll;
        ui.clipped(5, area, |c, fonts| {
            c.clear(Color::WHITE);
            for (i, l) in shown.iter().enumerate().skip(first).take(count) {
                let y = 4.0 + i as f32 * ROW - off;
                let low = l.to_lowercase();
                let ink = if low.contains("error") || low.contains("erro") || low.contains("fail") || low.contains("falh") {
                    rgba(180, 40, 30, 255)
                } else if low.contains("warn") || low.contains("aviso") {
                    rgba(160, 110, 0, 255)
                } else {
                    rgba(30, 30, 34, 255)
                };
                let t = fonts.ellipsize(l, 11.0, false, area.w - 12.0);
                fonts.draw(c, &t, 6.0, y + 11.0, 11.0, false, ink);
            }
        });
        ui.c.stroke(rrect(r.x - 0.5, r.y - 0.5, r.w + 1.0, r.h + 1.0, 0.0), &solid(rgba(150, 150, 156, 255)), 1.0);
    }

    fn tick(&self) -> Option<Duration> {
        Some(Duration::from_secs(3))
    }

    /// The `journalctl` ran here every 3 s (up to 3000 lines, read and cleaned) and the
    /// window was redrawn each time, even with nothing new: now it runs in a thread and the
    /// window is redrawn when the lines change.
    fn on_tick(&mut self) {
        self.beat(load);
    }

    fn tick_redraw(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(
            tr!("Arquivo"),
            vec![MenuItem::new("reload", tr!("Recarregar"), "Ctrl+R"), MenuItem::new("clear-filter", tr!("Limpar Filtro"), "Ctrl+K"), MenuItem::Separator, MenuItem::new("close", tr!("Fechar"), "Ctrl+W")],
        )]
    }
}

pub fn main() {
    move_old_logs(&state_dir());
    let app = Registros { source: Some(2), lines: Lines::new(load(2)), filter: String::new(), scroll: f32::MAX, follow: true, reading: None, changed: false };
    let opts = WindowOptions { title: tr!("Registros").into(), app_id: "glove.Console".into(), size: (820, 500), fixed: false, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-console: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waits for the reading under way to finish (it is kept, arrived, for the next beat).
    fn arrived(app: &mut Registros) {
        let (src, rx) = app.reading.take().expect("uma leitura em andamento");
        let lines = rx.recv_timeout(Duration::from_secs(5)).expect("a leitura chega");
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(lines).unwrap();
        app.reading = Some((src, rx));
    }

    #[test]
    fn a_batida_le_numa_thread_e_so_redesenha_com_linhas_novas() {
        let mut app = Registros { source: Some(2), lines: Lines::new(vec!["a".into()]), filter: String::new(), scroll: 0.0, follow: true, reading: None, changed: false };
        // First beat: starts the reading; nothing to draw yet.
        app.beat(|_| vec!["a".into()]);
        assert!(!app.tick_redraw());
        // The same lines arrived: no redraw (and the next reading starts).
        arrived(&mut app);
        app.beat(|_| vec!["a".into(), "b".into()]);
        assert!(!app.tick_redraw());
        assert_eq!(app.lines.text, ["a"]);
        // New lines arrived: redrawn once; without following the end, no new reading.
        arrived(&mut app);
        app.follow = false;
        app.beat(|_| unreachable!("sem acompanhar o fim, não lê"));
        assert_eq!(app.lines.text, ["a", "b"]);
        assert!(app.tick_redraw() && !app.tick_redraw());
        assert!(app.reading.is_none());
        // A reading of another source (changed meanwhile) is dropped.
        app.reading = Some(read_in_thread(3, |_| vec!["kernel".into()]));
        arrived(&mut app);
        app.beat(|_| unreachable!());
        assert_eq!(app.lines.text, ["a", "b"]);
        assert!(!app.tick_redraw());
    }

    #[test]
    fn o_filtro_usa_as_minusculas_guardadas_com_as_linhas() {
        let lines = Lines::new(vec!["Erro no DISCO".into(), "tudo certo".into(), "Ação ÚNICA".into()]);
        assert_eq!(lines.lower, ["erro no disco", "tudo certo", "ação única"]);
        assert_eq!(lines.matching("disco").collect::<Vec<_>>(), ["Erro no DISCO"]);
        assert_eq!(lines.matching("única").collect::<Vec<_>>(), ["Ação ÚNICA"]);
        assert_eq!(lines.matching("").count(), 3);
        assert_eq!(lines.matching("nada").count(), 0);
        // Equal lines: equal (the lowercase copy does not count).
        assert_eq!(lines, Lines::new(vec!["Erro no DISCO".into(), "tudo certo".into(), "Ação ÚNICA".into()]));
    }

    #[test]
    fn sem_cores() {
        assert_eq!(super::strip_ansi("\u{1b}[2m2026\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m ok"), "2026  INFO ok");
    }

    /// An empty folder of its own for a test (never the real home).
    fn test_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glove-console-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn read(p: std::path::PathBuf) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn old_logs_take_todays_names_once() {
        let d = test_dir("old");
        std::fs::write(d.join("sessao.log"), "this session").unwrap();
        std::fs::write(d.join("sessao.log.anterior"), "the one before").unwrap();
        super::move_old_logs(&d);
        assert!(!d.join("sessao.log").exists() && !d.join("sessao.log.anterior").exists());
        assert_eq!(read(d.join("session.log")), "this session");
        assert_eq!(read(d.join("session.log.previous")), "the one before");
        // The second time there is nothing left to do.
        super::move_old_logs(&d);
        assert_eq!(read(d.join("session.log")), "this session");
        assert_eq!(read(d.join("session.log.previous")), "the one before");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn todays_logs_are_left_alone() {
        let d = test_dir("new");
        // The log in use wins: an old one beside it stays where it is.
        std::fs::write(d.join("session.log"), "new").unwrap();
        std::fs::write(d.join("sessao.log"), "old").unwrap();
        super::move_old_logs(&d);
        assert_eq!(read(d.join("session.log")), "new");
        assert_eq!(read(d.join("sessao.log")), "old");
        assert!(!d.join("session.log.previous").exists());
        // No log at all (the session did not come from the login screen): nothing is created.
        let empty = test_dir("empty");
        super::move_old_logs(&empty);
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }
}
