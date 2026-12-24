//! The strip of the editor tabs, flat as those of the IntelliJ and of the Eclipse: the active one
//! has the background of the editor and a line in the color of the system; the others, that of
//! the strip, with a soft line between them. The × shows on the active one and under the mouse;
//! a modified tab has a dot in its place. Many tabs scroll with the wheel.

use super::Chrome;
use glove_ui::paint::draw::{circle, rrect, solid, with_alpha};
use glove_ui::{Rect, Ui};

pub enum TabAct {
    Select(usize),
    Close(usize),
    New,
}

pub struct TabItem {
    pub title: String,
    pub modified: bool,
    /// The whole path, shown when the mouse stops on it.
    pub tip: String,
}

#[derive(Default)]
pub struct TabBar {
    scroll: f32,
    /// The active tab of the last frame: when it changes, it is brought into view.
    shown: Option<usize>,
}

const PX: f32 = 12.0;

impl TabBar {
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, tabs: &[TabItem], active: usize, ch: Chrome) -> Option<TabAct> {
        let mut out = None;
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ch.strip_bg));
        ui.c.fill_rect(r.x, r.y + r.h - 1.0, r.w, 1.0, &solid(ch.border));
        let plus_w = 28.0;
        let area = Rect::new(r.x, r.y, r.w - plus_w, r.h);
        // The widths: the title, the room of the × and the margins.
        let widths: Vec<f32> = tabs.iter().map(|t| (ui.fonts.measure(&t.title, PX, true) + 48.0).clamp(84.0, 260.0)).collect();
        let total: f32 = widths.iter().sum();
        let max_scroll = (total - area.w).max(0.0);
        let wheel = ui.scroll_in(area) + ui.scroll_x_in(area);
        if wheel != 0.0 {
            self.scroll += wheel;
            ui.redraw = true;
        }
        if self.shown != Some(active) {
            self.shown = Some(active);
            let start: f32 = widths.iter().take(active).sum();
            let w = widths.get(active).copied().unwrap_or(0.0);
            if start < self.scroll {
                self.scroll = start;
            } else if start + w > self.scroll + area.w {
                self.scroll = start + w - area.w;
            }
        }
        self.scroll = self.scroll.clamp(0.0, max_scroll);
        let old = ui.c.clip();
        let s = ui.c.scale;
        ui.c.set_clip(Some([(area.x * s) as i32, (area.y * s) as i32, ((area.x + area.w) * s) as i32, ((area.y + area.h) * s) as i32]));
        let mut x = area.x - self.scroll;
        for (i, (t, w)) in tabs.iter().zip(&widths).enumerate() {
            let tab = Rect::new(x, r.y, *w, r.h - 1.0);
            x += w;
            if tab.x + tab.w < area.x || tab.x > area.x + area.w {
                // Out of view: still an id, so those after keep theirs.
                ui.hit(Rect::new(0.0, 0.0, 0.0, 0.0));
                ui.hit(Rect::new(0.0, 0.0, 0.0, 0.0));
                continue;
            }
            let on = i == active;
            let close = Rect::new(tab.x + tab.w - 24.0, tab.y + (tab.h - 16.0) / 2.0, 16.0, 16.0);
            // The tab first, the × over it (the last one registered gets the click).
            let hit = ui.hit(tab);
            let ch_hit = ui.hit(close);
            if on {
                ui.c.fill_rect(tab.x, tab.y, tab.w, tab.h + 1.0, &solid(ch.editor_bg));
                ui.c.fill_rect(tab.x, tab.y + tab.h - 1.0, tab.w, 2.0, &solid(ch.accent));
            } else if hit.hover {
                ui.c.fill_rect(tab.x, tab.y, tab.w, tab.h, &solid(ch.row_hover));
            }
            // The soft line between the tabs (not beside the active one).
            if !on && i + 1 != active {
                ui.c.fill_rect(tab.x + tab.w - 1.0, tab.y + 7.0, 1.0, tab.h - 14.0, &solid(ch.border));
            }
            let label = ui.fonts.ellipsize(&t.title, PX, on, tab.w - 46.0);
            ui.fonts.draw(ui.c, &label, tab.x + 14.0, tab.y + tab.h / 2.0 + 4.5, PX, on, if on { ch.text } else { ch.dim });
            // The × (or the dot of modified).
            let (cx, cy) = (close.x + 8.0, close.y + 8.0);
            if ch_hit.hover {
                ui.c.fill(rrect(close.x, close.y, 16.0, 16.0, 4.0), &solid(with_alpha(ch.text, 0.12)));
            }
            if t.modified && !ch_hit.hover {
                ui.c.fill(circle(cx, cy, 3.5), &solid(if on { ch.text } else { ch.dim }));
            } else if on || hit.hover || ch_hit.hover {
                let ink = solid(if ch_hit.hover { ch.text } else { ch.dim });
                for (x0, y0, x1, y1) in [(-3.5f32, -3.5f32, 3.5f32, 3.5f32), (3.5, -3.5, -3.5, 3.5)] {
                    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                    pb.move_to(cx + x0, cy + y0);
                    pb.line_to(cx + x1, cy + y1);
                    ui.c.stroke(pb.finish(), &ink, 1.3);
                }
            }
            if ch_hit.clicked {
                out = Some(TabAct::Close(i));
            } else if hit.clicked && out.is_none() {
                out = Some(TabAct::Select(i));
            }
            if ui.middle_button(tab) == Some(false) {
                out = Some(TabAct::Close(i));
            }
            if hit.hover && !t.tip.is_empty() {
                ui.tooltip(tab, &t.tip);
            }
        }
        ui.c.set_clip(old);
        // The empty part: a double click opens a new file.
        let rest = Rect::new(x.max(area.x), r.y, (area.x + area.w - x).max(0.0), r.h);
        if ui.hit(rest).double {
            out = Some(TabAct::New);
        }
        // The +.
        let plus = Rect::new(r.x + r.w - plus_w + 4.0, r.y + (r.h - 20.0) / 2.0, 20.0, 20.0);
        let ph = ui.hit(plus);
        if ph.hover {
            ui.c.fill(rrect(plus.x, plus.y, plus.w, plus.h, 4.0), &solid(ch.row_hover));
        }
        let (cx, cy) = (plus.x + 10.0, plus.y + 10.0);
        ui.c.fill_rect(cx - 5.0, cy - 0.65, 10.0, 1.3, &solid(ch.dim));
        ui.c.fill_rect(cx - 0.65, cy - 5.0, 1.3, 10.0, &solid(ch.dim));
        if ph.clicked {
            out = Some(TabAct::New);
        }
        if max_scroll > 0.0 && total > area.w {
            // A thin bar shows where the view is among the tabs.
            let bw = area.w * area.w / total;
            let bx = area.x + (area.w - bw) * (self.scroll / max_scroll);
            ui.c.fill_rect(bx, r.y + r.h - 3.0, bw, 2.0, &solid(with_alpha(ch.dim, 0.5)));
        }
        if out.is_some() {
            ui.redraw = true;
        }
        out
    }
}
