//! A window changing size or place by a command (zoom, tiling) glides to the new frame
//! instead of jumping. The window already has its final place in the space; while the
//! animation runs, what it has drawn is stretched by the GPU onto the frame of the moment,
//! so it works both before and after the app draws at the new size.

use std::time::{Duration, Instant};

use smithay::{
    desktop::Window,
    utils::{Logical, Rectangle},
};

use crate::state::Glove;

/// Short: it is a response to a command, not a show.
const MS: u64 = 180;

fn duration() -> Duration {
    glove_config::anim(Duration::from_millis(MS))
}

pub struct GeoAnim {
    pub window: Window,
    start: Instant,
    /// Frames on the screen, with the title bar.
    from: Rectangle<f64, Logical>,
    to: Rectangle<f64, Logical>,
}

impl GeoAnim {
    pub fn done(&self) -> bool {
        self.start.elapsed() >= duration()
    }

    /// The frame of this moment (fast at first, settling at the end).
    pub fn rect(&self) -> Rectangle<f64, Logical> {
        let t = (self.start.elapsed().as_secs_f64() / duration().as_secs_f64().max(1e-3)).clamp(0.0, 1.0);
        frame_at(self.from, self.to, t)
    }
}

/// The frame at the time `t` (0 to 1) on the way from `a` to `b`.
pub fn frame_at(a: Rectangle<f64, Logical>, b: Rectangle<f64, Logical>, t: f64) -> Rectangle<f64, Logical> {
    let t = t.clamp(0.0, 1.0);
    let p = 1.0 - (1.0 - t).powi(3);
    let l = |x: f64, y: f64| x + (y - x) * p;
    Rectangle::new((l(a.loc.x, b.loc.x), l(a.loc.y, b.loc.y)).into(), (l(a.size.w, b.size.w), l(a.size.h, b.size.h)).into())
}

impl Glove {
    /// Starts the glide of `w` from the frame `from` to the frame `to` (both with the
    /// title bar). With "Reduce effects", or nothing to move, the change is direct.
    pub fn animate_geometry(&mut self, w: &Window, from: Rectangle<i32, Logical>, to: Rectangle<i32, Logical>) {
        // In the middle of another glide: from where it is now.
        let from = self.geo_anim_rect(w).unwrap_or(from.to_f64());
        self.geo_anims.retain(|a| &a.window != w);
        let to = to.to_f64();
        if glove_config::reduce_effects() || from == to || from.size.w < 1.0 || from.size.h < 1.0 {
            return;
        }
        self.geo_anims.push(GeoAnim { window: w.clone(), start: Instant::now(), from, to });
        self.min_anim_timer();
    }

    /// The frame of the window at this moment of its glide (None: not gliding).
    pub fn geo_anim_rect(&self, w: &Window) -> Option<Rectangle<f64, Logical>> {
        self.geo_anims.iter().find(|a| &a.window == w).map(|a| a.rect())
    }

    /// The whole way of the glide (where the window may show during it).
    pub fn geo_anim_span(&self, w: &Window) -> Option<Rectangle<f64, Logical>> {
        self.geo_anims.iter().find(|a| &a.window == w).map(|a| a.from.merge(a.to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, Logical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn the_glide_starts_and_ends_on_the_given_frames() {
        let (a, b) = (r(10.0, 20.0, 300.0, 200.0), r(0.0, 22.0, 640.0, 740.0));
        assert_eq!(frame_at(a, b, 0.0), a);
        assert_eq!(frame_at(a, b, 1.0), b);
        assert_eq!(frame_at(a, b, 7.0), b);
    }

    #[test]
    fn the_glide_never_passes_the_destination() {
        let (a, b) = (r(0.0, 0.0, 100.0, 100.0), r(500.0, 300.0, 800.0, 600.0));
        let mut last = a;
        for i in 1..=20 {
            let now = frame_at(a, b, i as f64 / 20.0);
            assert!(now.loc.x >= last.loc.x && now.loc.x <= b.loc.x);
            assert!(now.size.w >= last.size.w && now.size.w <= b.size.w);
            last = now;
        }
        // Fast at first: more than half of the way in the first third of the time.
        assert!(frame_at(a, b, 0.34).loc.x > 250.0);
    }
}
