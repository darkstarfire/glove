//! The find and replace bar of the file (Ctrl+F, Ctrl+H), at the top right of the editor as
//! in the VS Code: the places light up in the text, Enter goes to the next, Shift+Enter to
//! the one before, and the toggles are case (Alt+C), whole word (Alt+W) and regular
//! expression (Alt+R).

use crate::core::find::Query;
use glove_ui::code::{CodeDoc, Sel};
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::ui::Key;
use glove_ui::{Rect, Ui};

pub struct FindBar {
    pub q: Query,
    pub replace: String,
    pub show_replace: bool,
    pub matches: Vec<(usize, usize)>,
    pub current: Option<usize>,
    pub error: Option<String>,
    /// (doc id, version, query) the matches were computed for.
    computed: Option<(u64, u64, Query)>,
    focus_field: bool,
    focus_replace: bool,
}

pub enum Action {
    None,
    Close,
    /// The selection moved to a match (the view must follow).
    Moved,
    Changed,
}

impl FindBar {
    pub fn new(initial: String, replace: bool) -> Self {
        Self { q: Query { text: initial, ..Default::default() }, replace: String::new(), show_replace: replace, matches: Vec::new(), current: None, error: None, computed: None, focus_field: true, focus_replace: false }
    }

    /// Opens it again (Ctrl+F while open): the field takes the keyboard, with the selection.
    pub fn refocus(&mut self, initial: Option<String>, replace: bool) {
        if let Some(t) = initial {
            self.q.text = t;
        }
        self.show_replace |= replace;
        if replace && !self.q.text.is_empty() {
            self.focus_replace = true;
        } else {
            self.focus_field = true;
        }
    }

    /// Recomputes the places when the text or the query changed.
    pub fn update(&mut self, doc_id: u64, doc: &CodeDoc) {
        let key = (doc_id, doc.version, self.q.clone());
        if self.computed.as_ref() == Some(&key) {
            return;
        }
        match self.q.matches(&doc.text()) {
            Ok(m) => {
                self.matches = m;
                self.error = None;
            }
            Err(e) => {
                self.matches.clear();
                self.error = Some(e);
            }
        }
        let head = doc.primary_sel().start();
        self.current = self.matches.iter().position(|(a, _)| *a >= head).or(if self.matches.is_empty() { None } else { Some(0) });
        self.computed = Some(key);
    }

    pub fn go(&mut self, doc: &mut CodeDoc, forward: bool) -> bool {
        if self.matches.is_empty() {
            return false;
        }
        let p = doc.primary_sel();
        let i = if forward {
            self.matches.iter().position(|(a, _)| *a >= p.end() && (*a, p.end()) != (p.start(), p.start()) && *a != p.start()).unwrap_or(0)
        } else {
            self.matches.iter().rposition(|(a, _)| *a < p.start()).unwrap_or(self.matches.len() - 1)
        };
        self.current = Some(i);
        let (a, b) = self.matches[i];
        doc.set_sels(vec![Sel::new(a, b)]);
        true
    }

    fn replace_current(&mut self, doc: &mut CodeDoc) -> bool {
        let p = doc.primary_sel();
        if let Some(&(a, b)) = self.matches.iter().find(|(a, b)| *a == p.start() && *b == p.end()) {
            let with = self.q.replacement(&doc.slice(a, b), &self.replace);
            doc.apply_edits(vec![(a, b, with)]);
            self.computed = None;
            return true;
        }
        false
    }

    fn replace_all(&mut self, doc: &mut CodeDoc) -> usize {
        let edits: Vec<(usize, usize, String)> = self.matches.iter().map(|&(a, b)| (a, b, self.q.replacement(&doc.slice(a, b), &self.replace))).collect();
        let n = edits.len();
        doc.apply_edits(edits);
        self.computed = None;
        n
    }

    /// Draws the bar at the top right of `editor` and handles its keys. `dark` picks the colors.
    pub fn ui(&mut self, ui: &mut Ui, editor: Rect, doc_id: u64, doc: &mut CodeDoc, dark: bool) -> Action {
        self.update(doc_id, doc);
        let w = (editor.w - 40.0).clamp(260.0, 460.0);
        let rows = if self.show_replace { 2.0 } else { 1.0 };
        let h = 8.0 + rows * 30.0;
        let x = editor.x + editor.w - w - 24.0;
        let y = editor.y + 4.0;
        let (bg, border, text, dim, on) = if dark {
            (rgba(44, 46, 50, 255), rgba(70, 72, 78, 255), rgba(220, 222, 226, 255), rgba(140, 144, 150, 255), rgba(38, 79, 120, 255))
        } else {
            (rgba(248, 248, 250, 255), rgba(196, 198, 204, 255), rgba(30, 32, 36, 255), rgba(110, 114, 120, 255), rgba(200, 222, 248, 255))
        };
        ui.c.fill(rrect(x - 1.0, y + 2.0, w + 2.0, h + 1.0, 6.0), &solid(rgba(0, 0, 0, 35)));
        ui.c.fill(rrect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 6.0), &solid(border));
        ui.c.fill(rrect(x, y, w, h, 5.0), &solid(bg));
        let mut act = Action::None;
        // Keys of the bar.
        for k in ui.keys().to_vec() {
            match k.combo.as_str() {
                "Escape" => act = Action::Close,
                "Alt+C" => {
                    self.q.case = !self.q.case;
                }
                "Alt+W" => {
                    self.q.word = !self.q.word;
                }
                "Alt+R" => {
                    self.q.regex = !self.q.regex;
                }
                "Ctrl+Alt+Return" if self.show_replace => {
                    self.update(doc_id, doc);
                    if self.replace_all(doc) > 0 {
                        act = Action::Changed;
                    }
                }
                _ => {}
            }
            let _ = k.key == Key::Enter;
        }
        // The query.
        let toggles_w = 3.0 * 24.0 + 4.0;
        let count_w = 74.0;
        let fx = x + 8.0;
        let field_w = w - 16.0 - toggles_w - count_w - 3.0 * 22.0;
        let fr = Rect::new(fx, y + 5.0, field_w, 24.0);
        let focus = std::mem::take(&mut self.focus_field);
        let before = self.q.text.clone();
        let (_, enter) = ui.text_field_in(fr, &mut self.q.text, focus);
        if self.q.text != before {
            self.computed = None;
            self.update(doc_id, doc);
            // Typing goes to the first place from the cursor on.
            if let Some(i) = self.current {
                let (a, b) = self.matches[i];
                doc.set_sels(vec![Sel::new(a, b)]);
                act = Action::Moved;
            }
        }
        if enter {
            let back = ui.mods().shift;
            if self.go(doc, !back) {
                act = Action::Moved;
            }
        }
        // Toggles.
        let mut tx = fx + field_w + 4.0;
        for (label, val, tip) in [("Aa", self.q.case, 0u8), ("W", self.q.word, 1), (".*", self.q.regex, 2)] {
            let r = Rect::new(tx, y + 5.0, 22.0, 24.0);
            let hit = ui.hit(r);
            if val {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(on));
            } else if hit.hover {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(rgba(128, 128, 128, 40)));
            }
            let lw = ui.fonts.measure(label, 11.5, true);
            ui.fonts.draw(ui.c, label, r.x + (r.w - lw) / 2.0, r.y + 16.5, 11.5, true, text);
            if hit.clicked {
                match tip {
                    0 => self.q.case = !self.q.case,
                    1 => self.q.word = !self.q.word,
                    _ => self.q.regex = !self.q.regex,
                }
            }
            tx += 24.0;
        }
        // "3 de 12".
        let count = if let Some(e) = &self.error {
            let _ = e;
            glove_config::tr!("Erro").to_string()
        } else if self.q.text.is_empty() {
            String::new()
        } else if self.matches.is_empty() {
            glove_config::tr!("Nenhum").to_string()
        } else {
            let cur = self.current_index(doc).map(|i| i + 1).unwrap_or(0);
            glove_config::tr!("{} de {}", cur, self.matches.len()).to_string()
        };
        let col = if self.matches.is_empty() && !self.q.text.is_empty() { rgba(200, 60, 60, 255) } else { dim };
        ui.fonts.draw(ui.c, &count, tx + 6.0, y + 21.5, 11.5, false, col);
        tx += count_w;
        // ↑ ↓ ✕
        for (i, label) in ["↑", "↓", "✕"].iter().enumerate() {
            let r = Rect::new(tx, y + 5.0, 20.0, 24.0);
            let hit = ui.hit(r);
            if hit.hover {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(rgba(128, 128, 128, 40)));
            }
            let lw = ui.fonts.measure(label, 12.0, false);
            ui.fonts.draw(ui.c, label, r.x + (r.w - lw) / 2.0, r.y + 16.5, 12.0, false, text);
            if hit.clicked {
                match i {
                    0 => {
                        if self.go(doc, false) {
                            act = Action::Moved;
                        }
                    }
                    1 => {
                        if self.go(doc, true) {
                            act = Action::Moved;
                        }
                    }
                    _ => act = Action::Close,
                }
            }
            tx += 22.0;
        }
        // Replace row.
        if self.show_replace {
            let rr = Rect::new(fx, y + 35.0, field_w, 24.0);
            let focus = std::mem::take(&mut self.focus_replace);
            let (_, enter) = ui.text_field_in(rr, &mut self.replace, focus);
            let mut bx = fx + field_w + 4.0;
            for (i, label) in [glove_config::tr!("Substituir"), glove_config::tr!("Tudo")].iter().enumerate() {
                let lw = ui.fonts.measure(label, 11.5, false);
                let r = Rect::new(bx, y + 35.0, lw + 16.0, 24.0);
                let hit = ui.hit(r);
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(if hit.hover { rgba(128, 128, 128, 60) } else { rgba(128, 128, 128, 30) }));
                ui.fonts.draw(ui.c, label, r.x + 8.0, r.y + 16.5, 11.5, false, text);
                if hit.clicked || (i == 0 && enter) {
                    self.update(doc_id, doc);
                    let changed = if i == 0 {
                        let did = self.replace_current(doc);
                        self.update(doc_id, doc);
                        self.go(doc, true);
                        did
                    } else {
                        self.replace_all(doc) > 0
                    };
                    if changed {
                        act = Action::Changed;
                    }
                }
                bx += r.w + 6.0;
            }
        }
        act
    }

    /// The places were computed for this document (and are drawn in it).
    pub fn computed_for(&self, id: u64) -> bool {
        self.computed.as_ref().is_some_and(|c| c.0 == id)
    }

    /// The match the selection is on.
    pub fn current_index(&self, doc: &CodeDoc) -> Option<usize> {
        let p = doc.primary_sel();
        self.matches.iter().position(|(a, b)| *a == p.start() && *b == p.end()).or(self.current)
    }
}
