//! The Extensions window (Arquivo ▸ Extensões…, Ctrl+Shift+X): the store of the Zed's registry
//! and the installed ones. Searching, installing and removing run in threads; the answers
//! wake the window.

use crate::core::colorizer::WakeHandle;
use crate::core::store::{self, Listing};
use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::{Rect, Ui, WindowOptions};
use std::sync::mpsc::{channel, Receiver, Sender};

pub const WIN: u32 = 9;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Extensões").into(), app_id: "glove.Code".into(), size: (640, 560), fixed: false, min_size: Some((480, 360)) }
}

enum Msg {
    Found(String, Result<Vec<Listing>, String>),
    Done(Result<String, String>),
}

/// What the window asks of the app.
pub enum Done {
    None,
    /// The extensions changed (installed, updated or removed): languages, servers, colors.
    Changed,
}

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Store,
    Installed,
}

struct Installed {
    id: String,
    name: String,
    version: String,
    description: String,
    from_zed: bool,
    provides: String,
}

pub struct StoreWin {
    query: String,
    searched: Option<String>,
    mode: Mode,
    results: Vec<Listing>,
    installed: Vec<Installed>,
    /// Working: the id being installed or removed, or the search.
    busy: Option<String>,
    msg: String,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    wake: WakeHandle,
    scroll: f32,
    fresh: bool,
}

fn installed_list() -> Vec<Installed> {
    crate::core::extensions::installed()
        .into_iter()
        .map(|e| {
            let mut provides = Vec::new();
            let langs = e.languages();
            if !langs.is_empty() {
                provides.push(langs.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join(", "));
            }
            if !e.manifest.language_servers.is_empty() {
                provides.push(tr!("servidor").to_string());
            }
            if !e.theme_files().is_empty() {
                provides.push(tr!("temas").to_string());
            }
            if !e.snippet_files().is_empty() {
                provides.push(tr!("trechos").to_string());
            }
            Installed { id: e.manifest.id.clone(), name: if e.manifest.name.is_empty() { e.manifest.id.clone() } else { e.manifest.name.clone() }, version: e.manifest.version.clone(), description: e.manifest.description.clone(), from_zed: e.from_zed, provides: provides.join(" · ") }
        })
        .collect()
}

impl StoreWin {
    pub fn new(wake: WakeHandle) -> Self {
        let (tx, rx) = channel();
        Self { query: String::new(), searched: None, mode: Mode::Store, results: Vec::new(), installed: installed_list(), busy: None, msg: String::new(), tx, rx, wake, scroll: 0.0, fresh: true }
    }

    fn search(&mut self) {
        let q = self.query.trim().to_string();
        self.searched = Some(q.clone());
        self.busy = Some(String::new());
        let (tx, wake) = (self.tx.clone(), self.wake);
        std::thread::spawn(move || {
            let r = store::search(&q);
            let _ = tx.send(Msg::Found(q, r));
            wake.wake();
        });
    }

    fn act(&mut self, id: &str, remove: bool) {
        self.busy = Some(id.to_string());
        self.msg = if remove { tr!("Removendo {}…", id).to_string() } else { tr!("Instalando {}…", id).to_string() };
        let (tx, wake, id) = (self.tx.clone(), self.wake, id.to_string());
        std::thread::spawn(move || {
            let r = if remove { store::uninstall(&id).map(|_| tr!("{} removida.", id).to_string()) } else { store::install(&id).map(|_| tr!("{} instalada.", id).to_string()) };
            let _ = tx.send(Msg::Done(r));
            wake.wake();
        });
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        let mut out = Done::None;
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Found(q, r) => {
                    if self.searched.as_deref() == Some(q.as_str()) {
                        self.busy = None;
                        match r {
                            Ok(list) => {
                                self.results = list;
                                self.msg.clear();
                            }
                            Err(e) => self.msg = tr!("A loja não respondeu: {}", e).to_string(),
                        }
                    }
                }
                Msg::Done(r) => {
                    self.busy = None;
                    self.msg = match r {
                        Ok(m) => m,
                        Err(e) => e,
                    };
                    self.installed = installed_list();
                    out = Done::Changed;
                }
            }
        }
        if self.searched.is_none() {
            self.search();
        }
        let (w, h) = (ui.c.w, ui.c.h);
        let pad = 14.0;
        let ink = rgba(25, 25, 25, 255);
        let dim = rgba(110, 110, 118, 255);
        // The two lists.
        let mut mode = self.mode;
        ui.area(Rect::new(pad, pad - 2.0, 300.0, 28.0), |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr!("Loja")) {
                    mode = Mode::Store;
                }
                if ui.button(&tr!("Instaladas ({})", self.installed.len())) {
                    mode = Mode::Installed;
                }
            });
        });
        if mode != self.mode {
            self.mode = mode;
            self.scroll = 0.0;
        }
        let fresh = std::mem::take(&mut self.fresh);
        let field = Rect::new(pad, pad + 32.0, w - 2.0 * pad, 24.0);
        let (_, enter) = ui.text_field_in(field, &mut self.query, fresh);
        if enter && self.mode == Mode::Store {
            self.search();
        }
        if self.query.is_empty() && ui.focus_token().is_none() {
            ui.fonts.draw(ui.c, tr!("Buscar extensões (Enter)…"), field.x + 8.0, field.y + 16.0, 12.0, false, rgba(150, 150, 158, 255));
        }
        let list = Rect::new(pad, field.y + field.h + 10.0, w - 2.0 * pad, h - (field.y + field.h + 10.0) - 36.0);
        ui.c.fill_rect(list.x, list.y, list.w, list.h, &solid(rgba(255, 255, 255, 255)));
        ui.c.stroke(rrect(list.x + 0.5, list.y + 0.5, list.w - 1.0, list.h - 1.0, 0.0), &solid(rgba(160, 160, 166, 255)), 1.0);
        let row = 62.0;
        let q = self.query.trim().to_lowercase();
        // The rows: (id, name, version, description, line of detail, button: 0 none, 1 install, 2 update, 3 remove, 4 Zed's, 5 incompatible)
        let mut rows: Vec<(String, String, String, String, String, u8)> = Vec::new();
        match self.mode {
            Mode::Store => {
                for l in &self.results {
                    let inst = self.installed.iter().find(|i| i.id == l.id);
                    let state = match inst {
                        Some(i) if i.from_zed => 4,
                        Some(i) if store::newer(&l.version, &i.version) && l.compatible() => 2,
                        Some(_) => 3,
                        None if !l.compatible() => 5,
                        None => 1,
                    };
                    let detail = format!("{} · {} · {}", if l.authors.is_empty() { l.id.clone() } else { l.authors.iter().map(|a| a.split(" <").next().unwrap_or(a).trim()).collect::<Vec<_>>().join(", ") }, tr!("{} downloads", l.download_count), l.provides.join(", "));
                    rows.push((l.id.clone(), l.name.clone(), l.version.clone(), l.description.clone(), detail, state));
                }
            }
            Mode::Installed => {
                for i in self.installed.iter().filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q) || i.id.contains(&q)) {
                    let detail = if i.from_zed { format!("{} · {}", tr!("do Zed (só leitura)"), i.provides) } else { i.provides.clone() };
                    rows.push((i.id.clone(), i.name.clone(), i.version.clone(), i.description.clone(), detail, if i.from_zed { 4 } else { 3 }));
                }
            }
        }
        let sc = ui.scroll_in(list);
        let content = rows.len() as f32 * row;
        self.scroll = (self.scroll + sc).clamp(0.0, (content - list.h).max(0.0));
        let old = super::CodeApp::clip(ui, list);
        let mut action: Option<(String, bool)> = None;
        for (n, (id, name, version, desc, detail, state)) in rows.iter().enumerate() {
            let y = list.y + n as f32 * row - self.scroll;
            if y + row < list.y || y > list.y + list.h {
                continue;
            }
            if n > 0 {
                ui.c.fill_rect(list.x + 10.0, y, list.w - 20.0, 1.0, &solid(rgba(230, 230, 234, 255)));
            }
            let bw = 96.0;
            let text_w = list.w - bw - 40.0;
            let nw = ui.fonts.measure(name, 13.0, true);
            ui.fonts.draw(ui.c, name, list.x + 12.0, y + 19.0, 13.0, true, ink);
            ui.fonts.draw(ui.c, version, list.x + 20.0 + nw, y + 19.0, 11.0, false, dim);
            let d = ui.fonts.ellipsize(desc, 12.0, false, text_w);
            ui.fonts.draw(ui.c, &d, list.x + 12.0, y + 37.0, 12.0, false, rgba(60, 60, 66, 255));
            let dt = ui.fonts.ellipsize(detail, 11.0, false, text_w);
            ui.fonts.draw(ui.c, &dt, list.x + 12.0, y + 53.0, 11.0, false, dim);
            let br = Rect::new(list.x + list.w - bw - 12.0, y + 17.0, bw, 28.0);
            let working = self.busy.as_deref() == Some(id.as_str());
            if working {
                ui.spinner_at(br.x + br.w / 2.0, br.y + br.h / 2.0, 16.0);
                continue;
            }
            let label = match state {
                1 => Some(tr!("Instalar")),
                2 => Some(tr!("Atualizar")),
                3 => Some(tr!("Remover")),
                _ => None,
            };
            match label {
                Some(label) if self.busy.as_deref().is_none_or(|b| b.is_empty()) => {
                    let mut clicked = false;
                    ui.area(br, |ui| clicked = ui.button(label));
                    if clicked {
                        action = Some((id.clone(), *state == 3));
                    }
                }
                Some(_) => {}
                None => {
                    let note = if *state == 4 { tr!("Do Zed") } else { tr!("Incompatível") };
                    let tw = ui.fonts.measure(note, 11.0, false);
                    ui.fonts.draw(ui.c, note, br.x + br.w - tw, br.y + 18.0, 11.0, false, dim);
                }
            }
        }
        ui.c.set_clip(old);
        if rows.is_empty() {
            let m = if self.busy.as_deref() == Some("") { tr!("Buscando…") } else if self.mode == Mode::Installed { tr!("Nenhuma extensão instalada.") } else { tr!("Nada encontrado.") };
            ui.fonts.draw(ui.c, m, list.x + 12.0, list.y + 22.0, 12.0, false, dim);
        }
        if let Some((id, remove)) = action {
            self.act(&id, remove);
        }
        // The line at the bottom: what happened, and the folder.
        let note = if self.msg.is_empty() { tr!("As extensões do Zed instaladas no Zed também valem aqui (só leitura).").to_string() } else { self.msg.clone() };
        let nt = ui.fonts.ellipsize(&note, 11.5, false, w - 2.0 * pad);
        ui.fonts.draw(ui.c, &nt, pad, h - 14.0, 11.5, false, dim);
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            ui.close = true;
        }
        out
    }
}
