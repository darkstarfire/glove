//! The Move window (Ctrl+. ▸ Move…): where a class, a method or a member goes. The packages
//! (or the fields, for a method of an instance) come from the Java server; a static member or a
//! type goes to a class found by its name.

use glove_config::tr;
use glove_ui::paint::draw::{rgba, solid};
use glove_ui::{Rect, Ui, WindowOptions};
use serde_json::Value;

pub const WIN: u32 = 7;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Mover").into(), app_id: "glove.Code".into(), size: (480, 420), fixed: false, min_size: Some((420, 320)) }
}

/// The source folder of a package destination (`/projeto/src/main/java/com/ex` → `src/main/java`).
fn source_folder(d: &Value) -> Option<String> {
    let path = d["path"].as_str()?;
    d.get("isDefaultPackage")?;
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').skip(1).collect();
    let pkg = if d["isDefaultPackage"].as_bool() == Some(true) { 0 } else { d["displayName"].as_str()?.split('.').count() };
    Some(parts[..parts.len().saturating_sub(pkg)].join("/"))
}

pub enum Done {
    None,
    Cancel,
    Move(Value),
    /// Search the classes with this name (the server answers into [`MoveWin::set_items`]).
    Search(String),
}

pub struct MoveWin {
    pub server: usize,
    pub tab: u64,
    pub move_kind: String,
    pub source_uris: Value,
    pub params: Value,
    /// The project of the source (the class search looks there).
    pub project: Option<String>,
    note: String,
    /// The destinations are classes found by name.
    search: bool,
    query: String,
    searched: String,
    items: Vec<(String, String, Value)>,
    sel: usize,
    scroll: f32,
    fresh: bool,
}

impl MoveWin {
    pub fn new(server: usize, tab: u64, move_kind: &str, source_uris: Value, params: Value, note: String, search: bool) -> Self {
        Self { server, tab, move_kind: move_kind.into(), source_uris, params, project: None, note, search, query: String::new(), searched: String::new(), items: Vec::new(), sel: 0, scroll: 0.0, fresh: true }
    }

    /// The destinations of `java/getMoveDestinations` or the classes of `java/searchSymbols`.
    pub fn set_items(&mut self, v: &Value) {
        let list = v["destinations"].as_array().or_else(|| v.as_array()).cloned().unwrap_or_default();
        self.items = list
            .into_iter()
            .map(|d| {
                // A package, a field or a parameter, a class.
                let label = d["displayName"].as_str().or_else(|| d["name"].as_str()).unwrap_or("?").to_string();
                let detail = if let Some(folder) = source_folder(&d) {
                    // A package: the source folder it is in (src/main/java, src/test/java).
                    if d["isDefaultPackage"].as_bool() == Some(true) { tr!("{} (pacote padrão)", folder).to_string() } else { folder }
                } else if let Some(t) = d["type"].as_str() {
                    t.to_string()
                } else if let Some(c) = d["containerName"].as_str() {
                    c.to_string()
                } else {
                    d["project"].as_str().unwrap_or("").to_string()
                };
                (label, detail, d)
            })
            // The package where it is now is not a destination.
            .filter(|(_, _, d)| d["isParentOfSelectedFile"].as_bool() != Some(true))
            .collect();
        // The main code first, then the tests, the rest after.
        let rank = |d: &str| if d.starts_with("src/main/java") { 0 } else if d.starts_with("src/test/java") { 1 } else if d.contains("resources") || d.starts_with("target/") || d.starts_with("build/") || d.starts_with("bin/") { 3 } else { 2 };
        self.items.sort_by(|a, b| (rank(&a.1), a.2["isDefaultPackage"].as_bool() != Some(true), &a.0).cmp(&(rank(&b.1), b.2["isDefaultPackage"].as_bool() != Some(true), &b.0)));
        self.items.retain(|(_, d, _)| rank(d) != 3);
        self.sel = 0;
        self.scroll = 0.0;
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        let (w, h) = (ui.c.w, ui.c.h);
        let pad = 14.0;
        ui.fonts.draw(ui.c, &self.note, pad, pad + 12.0, 12.5, false, rgba(25, 25, 25, 255));
        let fresh = std::mem::take(&mut self.fresh);
        let field = Rect::new(pad, pad + 22.0, w - 2.0 * pad, 24.0);
        let (_, enter) = ui.text_field_in(field, &mut self.query, fresh);
        if self.search && self.query.trim() != self.searched && self.query.trim().chars().count() >= 2 {
            self.searched = self.query.trim().to_string();
            return Done::Search(self.searched.clone());
        }
        // The list, filtered by what is typed (with the search, the server filters).
        let q = self.query.trim().to_lowercase();
        // A package that does not exist yet: the first item makes it (in the main source folder).
        let typed = self.query.trim().to_string();
        let new_pkg = self.move_kind == "moveResource" && crate::core::java::valid_package(&typed) && !self.items.iter().any(|(l, d, _)| *l == typed && d.starts_with("src/main/java"));
        if new_pkg {
            if let Some(base) = self.items.iter().find(|(_, d, x)| x["isDefaultPackage"].as_bool() == Some(true) && d.starts_with("src/main/java")).or_else(|| self.items.iter().find(|(_, _, x)| x["isDefaultPackage"].as_bool() == Some(true))).map(|(_, _, x)| x.clone()) {
                let rel = typed.replace('.', "/");
                let mut d = base.clone();
                d["displayName"] = Value::String(typed.clone());
                d["isDefaultPackage"] = Value::Bool(false);
                d["uri"] = Value::String(format!("{}/{rel}", base["uri"].as_str().unwrap_or("")));
                d["path"] = Value::String(format!("{}/{rel}", base["path"].as_str().unwrap_or("")));
                d["glove-new"] = Value::Bool(true);
                self.items.retain(|(_, _, x)| x.get("glove-new").is_none());
                self.items.insert(0, (tr!("Novo pacote: {}", typed).to_string(), source_folder(&base).unwrap_or_default(), d));
            }
        } else {
            self.items.retain(|(_, _, x)| x.get("glove-new").is_none());
        }
        let shown: Vec<usize> = (0..self.items.len()).filter(|i| self.search || q.is_empty() || self.items[*i].2.get("glove-new").is_some() || self.items[*i].0.to_lowercase().contains(&q)).collect();
        if self.sel >= shown.len() {
            self.sel = shown.len().saturating_sub(1);
        }
        let list = Rect::new(pad, pad + 54.0, w - 2.0 * pad, h - pad - 54.0 - 52.0);
        ui.c.fill_rect(list.x, list.y, list.w, list.h, &solid(rgba(255, 255, 255, 255)));
        ui.c.stroke(glove_ui::paint::draw::rrect(list.x + 0.5, list.y + 0.5, list.w - 1.0, list.h - 1.0, 0.0), &solid(rgba(160, 160, 166, 255)), 1.0);
        let row = 22.0;
        let sc = ui.scroll_in(list);
        let content = shown.len() as f32 * row;
        self.scroll = (self.scroll + sc).clamp(0.0, (content - list.h).max(0.0));
        for k in ui.keys().to_vec() {
            match k.combo.as_str() {
                "Down" => self.sel = (self.sel + 1).min(shown.len().saturating_sub(1)),
                "Up" => self.sel = self.sel.saturating_sub(1),
                _ => {}
            }
        }
        let old = super::CodeApp::clip(ui, list);
        let mut double = false;
        for (n, &i) in shown.iter().enumerate() {
            let y = list.y + 1.0 + n as f32 * row - self.scroll;
            if y + row < list.y || y > list.y + list.h {
                continue;
            }
            let rr = Rect::new(list.x + 1.0, y, list.w - 2.0, row);
            let hit = ui.hit(rr);
            let on = n == self.sel;
            if on {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ui.theme.accent));
            }
            let (label, detail, _) = &self.items[i];
            let color = if on { rgba(255, 255, 255, 255) } else { rgba(25, 25, 25, 255) };
            let lw = ui.fonts.measure(label, 12.5, false);
            ui.fonts.draw(ui.c, label, rr.x + 8.0, rr.y + 15.5, 12.5, false, color);
            if !detail.is_empty() {
                let d = ui.fonts.ellipsize(detail, 11.0, false, (rr.w - lw - 24.0).max(10.0));
                ui.fonts.draw(ui.c, &d, rr.x + lw + 16.0, rr.y + 15.0, 11.0, false, if on { rgba(230, 230, 240, 255) } else { rgba(120, 120, 128, 255) });
            }
            if hit.clicked {
                self.sel = n;
                double = hit.double;
            }
        }
        ui.c.set_clip(old);
        if shown.is_empty() {
            let msg = if self.search && self.searched.is_empty() { tr!("Escreva o nome da classe de destino.") } else { tr!("Nada encontrado.") };
            ui.fonts.draw(ui.c, msg, list.x + 10.0, list.y + 20.0, 12.0, false, rgba(120, 120, 128, 255));
        }
        let by = h - 44.0;
        let mut cancel = ui.keys().iter().any(|k| k.combo == "Escape");
        let mut go = enter || double;
        ui.area(Rect::new(w - 220.0, by, 210.0, 32.0), |ui| {
            ui.horizontal(|ui| {
                cancel |= ui.button(tr!("Cancelar"));
                go |= ui.button(tr!("Mover"));
            });
        });
        if cancel {
            return Done::Cancel;
        }
        if go {
            if let Some(&i) = shown.get(self.sel) {
                return Done::Move(self.items[i].2.clone());
            }
        }
        Done::None
    }
}
