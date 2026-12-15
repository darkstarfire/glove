//! Arranging the window in use: halves, quarters, thirds, maximise, centre… by shortcut or
//! from the Quick Search. The geometry is a pure function (`tile`), tested below; the
//! rectangles are the whole window, title bar included.

use std::cell::RefCell;

use smithay::{
    desktop::Window,
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Rectangle},
    wayland::{compositor::with_states, shell::xdg::SurfaceCachedState},
};

use crate::{
    shell::{deco_top, fixed_size, is_fullscreen},
    state::Glove,
};

pub type Rect = Rectangle<i32, Logical>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    FirstThird,
    CenterThird,
    LastThird,
    FirstTwoThirds,
    LastTwoThirds,
    Maximize,
    AlmostMaximize,
    Center,
    MaximizeHeight,
    MaximizeWidth,
    Larger,
    Smaller,
    NextDisplay,
    PrevDisplay,
    Restore,
}

pub const ALL: [Tile; 23] = [
    Tile::LeftHalf,
    Tile::RightHalf,
    Tile::TopHalf,
    Tile::BottomHalf,
    Tile::TopLeft,
    Tile::TopRight,
    Tile::BottomLeft,
    Tile::BottomRight,
    Tile::FirstThird,
    Tile::CenterThird,
    Tile::LastThird,
    Tile::FirstTwoThirds,
    Tile::LastTwoThirds,
    Tile::Maximize,
    Tile::AlmostMaximize,
    Tile::Center,
    Tile::MaximizeHeight,
    Tile::MaximizeWidth,
    Tile::Larger,
    Tile::Smaller,
    Tile::NextDisplay,
    Tile::PrevDisplay,
    Tile::Restore,
];

impl Tile {
    /// The name of the shortcut action (and of the favourite in the Quick Search).
    pub fn id(self) -> &'static str {
        match self {
            Tile::LeftHalf => "tile_left_half",
            Tile::RightHalf => "tile_right_half",
            Tile::TopHalf => "tile_top_half",
            Tile::BottomHalf => "tile_bottom_half",
            Tile::TopLeft => "tile_top_left",
            Tile::TopRight => "tile_top_right",
            Tile::BottomLeft => "tile_bottom_left",
            Tile::BottomRight => "tile_bottom_right",
            Tile::FirstThird => "tile_first_third",
            Tile::CenterThird => "tile_center_third",
            Tile::LastThird => "tile_last_third",
            Tile::FirstTwoThirds => "tile_first_two_thirds",
            Tile::LastTwoThirds => "tile_last_two_thirds",
            Tile::Maximize => "tile_maximize",
            Tile::AlmostMaximize => "tile_almost_maximize",
            Tile::Center => "tile_center",
            Tile::MaximizeHeight => "tile_maximize_height",
            Tile::MaximizeWidth => "tile_maximize_width",
            Tile::Larger => "tile_larger",
            Tile::Smaller => "tile_smaller",
            Tile::NextDisplay => "tile_next_display",
            Tile::PrevDisplay => "tile_prev_display",
            Tile::Restore => "tile_restore",
        }
    }

    pub fn from_id(id: &str) -> Option<Tile> {
        ALL.iter().copied().find(|t| t.id() == id)
    }

    /// The name shown (the one of the shortcut in the Preferences).
    pub fn name(self) -> &'static str {
        glove_config::action_label(self.id())
    }

    /// Other words the Quick Search finds it by.
    pub fn keywords(self) -> &'static str {
        match self {
            Tile::LeftHalf => "janela window left half tile encaixar",
            Tile::RightHalf => "janela window right half tile encaixar",
            Tile::TopHalf => "janela window top half superior",
            Tile::BottomHalf => "janela window bottom half inferior",
            Tile::TopLeft => "janela window top left quarter canto",
            Tile::TopRight => "janela window top right quarter canto",
            Tile::BottomLeft => "janela window bottom left quarter canto",
            Tile::BottomRight => "janela window bottom right quarter canto",
            Tile::FirstThird => "janela window first third",
            Tile::CenterThird => "janela window center third meio",
            Tile::LastThird => "janela window last third",
            Tile::FirstTwoThirds => "janela window first two thirds",
            Tile::LastTwoThirds => "janela window last two thirds",
            Tile::Maximize => "janela window maximize tela inteira",
            Tile::AlmostMaximize => "janela window almost maximize",
            Tile::Center => "janela window center centro meio",
            Tile::MaximizeHeight => "janela window maximize height",
            Tile::MaximizeWidth => "janela window maximize width",
            Tile::Larger => "janela window larger bigger aumentar crescer",
            Tile::Smaller => "janela window smaller diminuir encolher",
            Tile::NextDisplay => "janela window next display monitor tela",
            Tile::PrevDisplay => "janela window previous display monitor tela",
            Tile::Restore => "janela window restore voltar desfazer",
        }
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rectangle::new((x, y).into(), (w, h).into())
}

/// `span` of `n` equal cells starting at cell `first`, along a side that starts at `start`
/// and is `len` long, with `gap` between the cells and to the ends: (position, length).
fn cells(start: i32, len: i32, n: i32, first: i32, span: i32, gap: i32) -> (i32, i32) {
    let cell = (len - (n + 1) * gap) as f64 / n as f64;
    let from = start as f64 + gap as f64 + first as f64 * (cell + gap as f64);
    let to = from + span as f64 * cell + (span - 1) as f64 * gap as f64;
    (from.round() as i32, to.round() as i32 - from.round() as i32)
}

/// The part of `len` a window may take with the gap at both ends.
fn inner(start: i32, len: i32, gap: i32) -> (i32, i32) {
    (start + gap, (len - 2 * gap).max(1))
}

/// One side of the window brought into the area: at least `min` long (never longer than
/// the area), kept against the end it was asked at.
fn fit(pos: i32, len: i32, min: i32, start: i32, total: i32, gap: i32) -> (i32, i32) {
    let (lo, room) = inner(start, total, gap);
    let len = len.max(min).min(room.max(min.min(total)));
    // Asked against the far end (the right, the bottom): it stays against it.
    let far = pos + len.min(room) > lo + room || (pos > lo && pos + len > lo + room);
    let pos = if far { lo + room - len } else { pos };
    // Never out of the screen: the near end wins when it does not fit.
    let pos = pos.min(start + total - len).max(start);
    (pos, len)
}

/// Where the window goes with a command: `area` is the useful area of its monitor (no menu
/// bar, no Dock), `min` the smallest the window accepts, `cur` where it is now. The
/// commands that need more than that (another monitor, the place of before) give `cur`.
pub fn tile(area: Rect, cmd: Tile, gap: i32, min: (i32, i32), cur: Rect) -> Rect {
    let gap = gap.clamp(0, 64).min(area.size.w / 8).min(area.size.h / 8);
    let (ax, ay, aw, ah) = (area.loc.x, area.loc.y, area.size.w, area.size.h);
    let col = |n, first, span| cells(ax, aw, n, first, span, gap);
    let row = |n, first, span| cells(ay, ah, n, first, span, gap);
    let all_w = inner(ax, aw, gap);
    let all_h = inner(ay, ah, gap);
    let centered = |w: i32, h: i32| ((ax + (aw - w) / 2, w), (ay + (ah - h) / 2, h));
    let ((x, w), (y, h)) = match cmd {
        Tile::LeftHalf => (col(2, 0, 1), all_h),
        Tile::RightHalf => (col(2, 1, 1), all_h),
        Tile::TopHalf => (all_w, row(2, 0, 1)),
        Tile::BottomHalf => (all_w, row(2, 1, 1)),
        Tile::TopLeft => (col(2, 0, 1), row(2, 0, 1)),
        Tile::TopRight => (col(2, 1, 1), row(2, 0, 1)),
        Tile::BottomLeft => (col(2, 0, 1), row(2, 1, 1)),
        Tile::BottomRight => (col(2, 1, 1), row(2, 1, 1)),
        Tile::FirstThird => (col(3, 0, 1), all_h),
        Tile::CenterThird => (col(3, 1, 1), all_h),
        Tile::LastThird => (col(3, 2, 1), all_h),
        Tile::FirstTwoThirds => (col(3, 0, 2), all_h),
        Tile::LastTwoThirds => (col(3, 1, 2), all_h),
        Tile::Maximize => (all_w, all_h),
        Tile::AlmostMaximize => centered((aw as f64 * 0.9).round() as i32, (ah as f64 * 0.9).round() as i32),
        Tile::Center => centered(cur.size.w.min(all_w.1), cur.size.h.min(all_h.1)),
        Tile::MaximizeHeight => ((cur.loc.x, cur.size.w), all_h),
        Tile::MaximizeWidth => (all_w, (cur.loc.y, cur.size.h)),
        Tile::Larger | Tile::Smaller => {
            // 5% of the screen each way, around the middle of the window.
            let sign = if cmd == Tile::Larger { 1 } else { -1 };
            let w = (cur.size.w + sign * aw / 20).clamp((aw / 5).max(min.0), all_w.1.max(min.0));
            let h = (cur.size.h + sign * ah / 20).clamp((ah / 5).max(min.1), all_h.1.max(min.1));
            ((cur.loc.x + (cur.size.w - w) / 2, w), (cur.loc.y + (cur.size.h - h) / 2, h))
        }
        Tile::NextDisplay | Tile::PrevDisplay | Tile::Restore => return cur,
    };
    let (x, w) = fit(x, w, min.0, ax, aw, gap);
    let (y, h) = fit(y, h, min.1, ay, ah, gap);
    rect(x, y, w, h)
}

/// The half asked again where the window already is: a third, then two thirds, then the
/// half again (when the person turned that on).
pub fn cycled(area: Rect, cmd: Tile, gap: i32, cur: Rect) -> Tile {
    let steps: [Tile; 3] = match cmd {
        Tile::LeftHalf => [Tile::LeftHalf, Tile::FirstThird, Tile::FirstTwoThirds],
        Tile::RightHalf => [Tile::RightHalf, Tile::LastThird, Tile::LastTwoThirds],
        _ => return cmd,
    };
    let near = |a: Rect, b: Rect| (a.loc.x - b.loc.x).abs() <= 2 && (a.size.w - b.size.w).abs() <= 2 && (a.loc.y - b.loc.y).abs() <= 2 && (a.size.h - b.size.h).abs() <= 2;
    match steps.iter().position(|t| near(tile(area, *t, gap, (0, 0), cur), cur)) {
        Some(i) => steps[(i + 1) % 3],
        None => cmd,
    }
}

/// The window taken from the useful area of one monitor to that of another: the same
/// place and size in proportion, whole inside the new one.
pub fn to_display(cur: Rect, from: Rect, to: Rect, min: (i32, i32)) -> Rect {
    let fx = to.size.w as f64 / from.size.w.max(1) as f64;
    let fy = to.size.h as f64 / from.size.h.max(1) as f64;
    let w = ((cur.size.w as f64 * fx).round() as i32).max(min.0).min(to.size.w.max(min.0.min(to.size.w)));
    let h = ((cur.size.h as f64 * fy).round() as i32).max(min.1).min(to.size.h.max(min.1.min(to.size.h)));
    let x = to.loc.x + ((cur.loc.x - from.loc.x) as f64 * fx).round() as i32;
    let y = to.loc.y + ((cur.loc.y - from.loc.y) as f64 * fy).round() as i32;
    let x = x.min(to.loc.x + to.size.w - w).max(to.loc.x);
    let y = y.min(to.loc.y + to.size.h - h).max(to.loc.y);
    rect(x, y, w, h)
}

/// The monitor after (`step` 1) or before (-1) the one at `current`, in the order they are
/// on the desk (left to right, then top to bottom), going around; None with only one.
pub fn other_display(displays: &[Rect], current: usize, step: i32) -> Option<usize> {
    if displays.len() < 2 || current >= displays.len() {
        return None;
    }
    let mut order: Vec<usize> = (0..displays.len()).collect();
    order.sort_by_key(|i| (displays[*i].loc.x, displays[*i].loc.y));
    let at = order.iter().position(|i| *i == current)? as i32;
    Some(order[(at + step).rem_euclid(order.len() as i32) as usize])
}

/// Where the window was before the first command (the whole window, title bar included).
#[derive(Default)]
struct Before(Option<Rect>);

impl Glove {
    /// The smallest size the window accepts, title bar included.
    fn tile_min(&self, w: &Window) -> (i32, i32) {
        let top = deco_top(w);
        let min = if let Some(x) = w.x11_surface() {
            x.min_size().map(|m| (m.w, m.h)).unwrap_or((0, 0))
        } else if let Some(t) = w.toplevel() {
            let m = with_states(t.wl_surface(), |st| st.cached_state.get::<SurfaceCachedState>().current().min_size);
            (m.w, m.h)
        } else {
            (0, 0)
        };
        (min.0.max(0), min.1.max(0) + top)
    }

    /// A command of the list on the window in use.
    pub fn tile_window(&mut self, cmd: Tile) {
        let Some(w) = self.focused_window() else { return };
        if is_fullscreen(&w) {
            return;
        }
        let Some(geo) = self.space.element_geometry(&w) else { return };
        let top = deco_top(&w);
        let cur = rect(geo.loc.x, geo.loc.y - top, geo.size.w, geo.size.h + top);
        w.user_data().insert_if_missing(|| RefCell::new(Before::default()));
        let before = w.user_data().get::<RefCell<Before>>().unwrap();
        // A window in zoom: its place of before is the one from before the zoom.
        let zoom_before = crate::shell::zoom_restore(&w).filter(|r| r.size.w > 0).map(|r| rect(r.loc.x, r.loc.y - top, r.size.w, r.size.h + top));
        let target = if cmd == Tile::Restore {
            match before.borrow_mut().0.take().or(zoom_before) {
                Some(r) => r,
                None => return,
            }
        } else {
            let fixed = fixed_size(&w);
            let min = if fixed { (cur.size.w, cur.size.h) } else { self.tile_min(&w) };
            let area = self.zoom_area(&w);
            let gap = self.config.tiling.gap.min(64) as i32;
            let mut target = match cmd {
                Tile::NextDisplay | Tile::PrevDisplay => {
                    let displays: Vec<Rect> = self.space.outputs().filter_map(|o| self.space.output_geometry(o)).collect();
                    let center = (cur.loc.x + cur.size.w / 2, cur.loc.y + cur.size.h / 2);
                    let at = displays.iter().position(|d| d.contains(center)).unwrap_or(0);
                    let Some(to) = other_display(&displays, at, if cmd == Tile::NextDisplay { 1 } else { -1 }) else { return };
                    to_display(cur, self.work_area_of(displays[at]), self.work_area_of(displays[to]), min)
                }
                _ => {
                    let cmd = if self.config.tiling.cycle { cycled(area, cmd, gap, cur) } else { cmd };
                    tile(area, cmd, gap, min, cur)
                }
            };
            // A window of one size only is moved, never resized.
            if fixed {
                target.size = cur.size;
            }
            if target == cur {
                return;
            }
            let mut b = before.borrow_mut();
            if b.0.is_none() {
                b.0 = Some(zoom_before.unwrap_or(cur));
            }
            target
        };
        crate::shell::clear_zoom_restore(&w);
        let loc = (target.loc.x, target.loc.y + top);
        let size = (target.size.w, (target.size.h - top).max(1));
        if let Some(x) = w.x11_surface() {
            let _ = x.set_maximized(false);
            let _ = x.configure(Rectangle::new(loc.into(), size.into()));
        } else if let Some(t) = w.toplevel() {
            t.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Maximized);
                s.size = Some(size.into());
            });
            t.send_pending_configure();
        }
        self.space.map_element(w.clone(), loc, true);
        self.animate_geometry(&w, cur, target);
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1280×800 with the menu bar (22) and a Dock of 38 at the bottom.
    const AREA: (i32, i32, i32, i32) = (0, 22, 1280, 740);

    fn area() -> Rect {
        rect(AREA.0, AREA.1, AREA.2, AREA.3)
    }

    fn at(cmd: Tile, gap: i32) -> (i32, i32, i32, i32) {
        let r = tile(area(), cmd, gap, (0, 0), rect(100, 100, 400, 300));
        (r.loc.x, r.loc.y, r.size.w, r.size.h)
    }

    #[test]
    fn halves_quarters_and_thirds() {
        assert_eq!(at(Tile::LeftHalf, 0), (0, 22, 640, 740));
        assert_eq!(at(Tile::RightHalf, 0), (640, 22, 640, 740));
        assert_eq!(at(Tile::TopHalf, 0), (0, 22, 1280, 370));
        assert_eq!(at(Tile::BottomHalf, 0), (0, 392, 1280, 370));
        assert_eq!(at(Tile::TopLeft, 0), (0, 22, 640, 370));
        assert_eq!(at(Tile::TopRight, 0), (640, 22, 640, 370));
        assert_eq!(at(Tile::BottomLeft, 0), (0, 392, 640, 370));
        assert_eq!(at(Tile::BottomRight, 0), (640, 392, 640, 370));
        assert_eq!(at(Tile::FirstThird, 0), (0, 22, 427, 740));
        assert_eq!(at(Tile::CenterThird, 0), (427, 22, 426, 740));
        assert_eq!(at(Tile::LastThird, 0), (853, 22, 427, 740));
        assert_eq!(at(Tile::FirstTwoThirds, 0), (0, 22, 853, 740));
        assert_eq!(at(Tile::LastTwoThirds, 0), (427, 22, 853, 740));
    }

    #[test]
    fn maximize_center_and_sizes() {
        assert_eq!(at(Tile::Maximize, 0), (0, 22, 1280, 740));
        assert_eq!(at(Tile::AlmostMaximize, 0), (64, 59, 1152, 666));
        assert_eq!(at(Tile::Center, 0), (440, 242, 400, 300));
        assert_eq!(at(Tile::MaximizeHeight, 0), (100, 22, 400, 740));
        assert_eq!(at(Tile::MaximizeWidth, 0), (0, 100, 1280, 300));
        // 5% of the screen each way, around the middle of the window.
        assert_eq!(at(Tile::Larger, 0), (68, 82, 464, 337));
        assert_eq!(at(Tile::Smaller, 0), (132, 118, 336, 263));
        // Never larger than the area, never smaller than a fifth of it.
        let big = tile(area(), Tile::Larger, 0, (0, 0), area());
        assert_eq!(big, area());
        let small = tile(area(), Tile::Smaller, 0, (0, 0), rect(10, 30, 256, 148));
        assert_eq!((small.size.w, small.size.h), (256, 148));
        // The ones that need more than the area leave the window where it is.
        for cmd in [Tile::NextDisplay, Tile::PrevDisplay, Tile::Restore] {
            assert_eq!(at(cmd, 0), (100, 100, 400, 300));
        }
    }

    #[test]
    fn the_gap_goes_between_the_windows_and_to_the_edges() {
        let (l, r) = (at(Tile::LeftHalf, 8), at(Tile::RightHalf, 8));
        assert_eq!(l, (8, 30, 628, 724));
        assert_eq!(r, (644, 30, 628, 724));
        assert_eq!(r.0 - (l.0 + l.2), 8);
        assert_eq!(1280 - (r.0 + r.2), 8);
        assert_eq!(at(Tile::Maximize, 8), (8, 30, 1264, 724));
        let (a, b, c) = (at(Tile::FirstThird, 8), at(Tile::CenterThird, 8), at(Tile::LastThird, 8));
        assert_eq!((b.0 - (a.0 + a.2), c.0 - (b.0 + b.2), 1280 - (c.0 + c.2)), (8, 8, 8));
    }

    #[test]
    fn a_window_with_a_larger_minimum_stays_whole_on_the_screen() {
        // Asked for the right half (640) with a minimum of 800: against the right edge.
        let r = tile(area(), Tile::RightHalf, 0, (800, 300), rect(0, 22, 500, 400));
        assert_eq!((r.loc.x, r.size.w), (480, 800));
        // The left half stays against the left edge.
        let l = tile(area(), Tile::LeftHalf, 0, (800, 300), rect(0, 22, 500, 400));
        assert_eq!((l.loc.x, l.size.w), (0, 800));
        // The bottom half with a tall minimum: against the bottom, not past it.
        let b = tile(area(), Tile::BottomHalf, 0, (300, 500), rect(0, 22, 500, 400));
        assert_eq!((b.loc.y, b.size.h), (262, 500));
        // A minimum larger than the screen: from the top left corner of the area.
        let huge = tile(area(), Tile::RightHalf, 0, (2000, 900), rect(0, 22, 500, 400));
        assert_eq!((huge.loc.x, huge.loc.y), (0, 22));
    }

    #[test]
    fn the_half_again_goes_to_a_third_and_two_thirds() {
        let mut cur = rect(100, 100, 400, 300);
        let mut seen = Vec::new();
        for _ in 0..4 {
            let cmd = cycled(area(), Tile::LeftHalf, 0, cur);
            cur = tile(area(), cmd, 0, (0, 0), cur);
            seen.push(cmd);
        }
        assert_eq!(seen, [Tile::LeftHalf, Tile::FirstThird, Tile::FirstTwoThirds, Tile::LeftHalf]);
        let half = tile(area(), Tile::RightHalf, 0, (0, 0), cur);
        assert_eq!(cycled(area(), Tile::RightHalf, 0, half), Tile::LastThird);
        assert_eq!(cycled(area(), Tile::Maximize, 0, half), Tile::Maximize);
    }

    #[test]
    fn two_monitors() {
        // The main one (with bar and Dock) and a larger one to its right, whole.
        let displays = [rect(0, 0, 1280, 800), rect(1280, 0, 1920, 1080)];
        let (a, b) = (area(), displays[1]);
        assert_eq!(other_display(&displays, 0, 1), Some(1));
        assert_eq!(other_display(&displays, 1, 1), Some(0));
        assert_eq!(other_display(&displays, 0, -1), Some(1));
        assert_eq!(other_display(&displays[..1], 0, 1), None);
        // The left half of the first is the left half of the second.
        let left = tile(a, Tile::LeftHalf, 0, (0, 0), rect(100, 100, 400, 300));
        let moved = to_display(left, a, b, (0, 0));
        assert_eq!(moved, rect(1280, 0, 960, 1080));
        assert_eq!(moved, tile(b, Tile::LeftHalf, 0, (0, 0), moved));
        // And back.
        assert_eq!(to_display(moved, b, a, (0, 0)), left);
        // The commands use the area of the monitor the window is on.
        let r = tile(b, Tile::BottomRight, 0, (0, 0), moved);
        assert_eq!(r, rect(2240, 540, 960, 540));
        // A window that hangs out of its monitor comes whole into the other.
        let out = to_display(rect(1000, 600, 600, 400), a, b, (0, 0));
        assert!(out.loc.x + out.size.w <= 3200 && out.loc.y + out.size.h <= 1080);
    }

    #[test]
    fn every_command_has_an_action_and_a_name() {
        for t in ALL {
            assert_eq!(Tile::from_id(t.id()), Some(t));
            assert!(glove_config::ACTIONS.iter().any(|(a, _)| *a == t.id()), "{} has no shortcut action", t.id());
        }
        assert_eq!(ALL.len(), glove_config::ACTIONS.iter().filter(|(a, _)| a.starts_with("tile_")).count());
    }
}
