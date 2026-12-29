//! The drawing of a fingerprint: ridges around a core, which take color from the center
//! out. It is a figure, not the print of the person (fprintd never gives the image).

use glove_config::tr;
use glove_paint::draw::{circle, solid, with_alpha, Canvas};
use glove_paint::{tiny_skia::PathBuilder, Color};
use std::time::{Duration, Instant};

/// How many ridges there are.
const RIDGES: usize = 8;

/// The gaps of each ridge, where a real one breaks: from where to where along it (0 to 1,
/// from the bottom, up the left side, over the top at 0.5 and down the right side).
const GAPS: [&[(f32, f32)]; RIDGES] = [
    &[(0.0, 0.2), (0.93, 1.0)],
    &[(0.0, 0.03), (0.72, 0.8)],
    &[(0.13, 0.2), (0.9, 1.0)],
    &[(0.0, 0.07), (0.62, 0.67)],
    &[(0.27, 0.32), (0.83, 0.9)],
    &[(0.0, 0.05), (0.56, 0.6), (0.95, 1.0)],
    &[(0.0, 0.1), (0.36, 0.4), (0.76, 0.81), (0.93, 1.0)],
    &[(0.0, 0.19), (0.6, 0.65), (0.8, 1.0)],
];

/// The points of a ridge in a square of -1 to 1: a ring around the core, longer below than
/// above and a little turned, as in a real finger.
fn ridge(i: usize) -> Vec<(f32, f32)> {
    let r = (i as f32 + 0.6) / (RIDGES as f32 - 0.4);
    let turn: f32 = 0.16 * (1.0 - r);
    (0..=96)
        .map(|k| {
            let a = std::f32::consts::TAU * (0.25 + k as f32 / 96.0);
            let (x, y) = (0.72 * r * a.cos(), a.sin() * r * if a.sin() > 0.0 { 0.98 } else { 0.86 });
            (x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos() - 0.04)
        })
        .collect()
}

/// The part of a ridge between `from` and `to` (0 to 1 along its points), without its gaps.
fn pieces(points: usize, gaps: &[(f32, f32)], from: f32, to: f32) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for k in 0..points {
        let t = k as f32 / (points - 1) as f32;
        let on = t >= from && t <= to && !gaps.iter().any(|(a, b)| t >= *a && t <= *b);
        match (on, start) {
            (true, None) => start = Some(k),
            (false, Some(s)) => {
                out.push((s, k - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, points - 1));
    }
    out.retain(|(a, b)| b > a);
    out
}

/// Draws the fingerprint centered at `cx`, `cy`, with `size` of height. `done` (0 to 1) is how
/// much of it has the color `ink`; the rest is `base`.
pub fn fingerprint(c: &mut Canvas, cx: f32, cy: f32, size: f32, done: f32, base: Color, ink: Color) {
    let k = size / 2.0;
    let width = size * 0.03;
    let mut line = |i: usize, from: f32, to: f32, color: Color| {
        let p = ridge(i);
        let mut b = PathBuilder::new();
        for (s, e) in pieces(p.len(), GAPS[i], from, to) {
            for (n, (x, y)) in p[s..=e].iter().enumerate() {
                let (x, y) = (cx + x * k, cy + y * k);
                if n == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
            }
        }
        c.stroke_round(b.finish(), &solid(color), width);
    };
    let at = done.clamp(0.0, 1.0) * RIDGES as f32;
    for i in 0..RIDGES {
        // Each ridge takes color from its top down both sides.
        let part = (at - i as f32).clamp(0.0, 1.0);
        if part < 1.0 {
            line(i, 0.0, 1.0, base);
        }
        if part > 0.0 {
            line(i, 0.5 - part / 2.0, 0.5 + part / 2.0, ink);
        }
    }
}

/// A check mark, `s` = half its size.
pub fn check(c: &mut Canvas, cx: f32, cy: f32, s: f32, color: Color, width: f32) {
    let mut b = PathBuilder::new();
    b.move_to(cx - s, cy + s * 0.05);
    b.line_to(cx - s * 0.25, cy + s * 0.75);
    b.line_to(cx + s, cy - s * 0.7);
    c.stroke_round(b.finish(), &solid(color), width);
}

/// The green of a finger that was recognized.
pub fn green() -> Color {
    Color::from_rgba8(52, 168, 83, 255)
}

/// The colors of a `Figure`: the ridges, their color as the readings go, and what is behind
/// (around the check mark; None = no mark).
#[derive(Clone, Copy)]
pub struct Colors {
    pub base: Color,
    pub ink: Color,
    pub behind: Option<Color>,
}

/// The drawing on a screen: how much of it has color (going there softly), the light while
/// it waits and the shake of a finger that was not recognized.
pub struct Figure {
    shown: f32,
    /// How much of it has color, from 0 to 1.
    pub target: f32,
    /// Recognized, or enrolled: green, with a check mark.
    pub good: bool,
    /// A finger is on the reader, being read.
    reading: bool,
    last: Instant,
    since: Instant,
    shake: Option<Instant>,
}

const SHAKE: Duration = Duration::from_millis(450);
/// The light goes up and down for this long; then the drawing stays still, and nothing is
/// painted while nobody comes.
const PULSE: f32 = 24.0;

impl Default for Figure {
    fn default() -> Self {
        Self { shown: 0.0, target: 0.0, good: false, reading: false, last: Instant::now(), since: Instant::now(), shake: None }
    }
}

impl Figure {
    /// Somebody is there: the light starts again.
    pub fn touch(&mut self) {
        self.reading = false;
        self.since = Instant::now();
    }

    /// A finger touched the reader, or was lifted.
    pub fn read(&mut self, on: bool) {
        self.reading = on;
        self.since = Instant::now();
    }

    /// What it has to say above all: reading, or recognized.
    pub fn says(&self) -> Option<&'static str> {
        if self.good {
            Some(tr!("Digital reconhecida"))
        } else {
            self.reading.then(|| tr!("Lendo…"))
        }
    }

    /// Not recognized.
    pub fn wrong(&mut self) {
        self.shake = Some(Instant::now());
        self.touch();
    }

    /// Paints it, and tells when it wants the next frame (None = it stays as it is).
    pub fn paint(&mut self, c: &mut Canvas, cx: f32, cy: f32, size: f32, waiting: bool, colors: Colors) -> Option<Duration> {
        let still = glove_config::reduce_effects();
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let target = if self.reading && !self.good { self.target.max(0.6) } else { self.target };
        let left = target - self.shown;
        let moving = left.abs() > 0.004 && !still;
        self.shown = if moving { self.shown + left * (dt * if self.good { 18.0 } else { 9.0 }).min(1.0) } else { target };
        let mut dx = 0.0;
        if let Some(t) = self.shake {
            let e = t.elapsed();
            if e >= SHAKE || still {
                self.shake = None;
            } else {
                dx = (e.as_secs_f32() * 42.0).sin() * size * 0.065 * (1.0 - e.as_secs_f32() / SHAKE.as_secs_f32());
            }
        }
        let t = self.since.elapsed().as_secs_f32();
        let pulsing = waiting && !self.good && !self.reading && !still && t < PULSE;
        let mut base = colors.base;
        if pulsing {
            // 0.55 to 1, slowly; it starts and ends at 1.
            base = with_alpha(base, base.alpha() * (0.775 + 0.225 * (t * std::f32::consts::TAU / 2.4).cos()));
        }
        let ink = if self.good { green() } else { colors.ink };
        fingerprint(c, cx + dx, cy, size, self.shown, base, ink);
        if let (true, false, Some(behind)) = (self.good, moving, colors.behind) {
            let (bx, by) = (cx + size * 0.32, cy + size * 0.36);
            c.fill(circle(bx, by, size * 0.125), &solid(behind));
            c.fill(circle(bx, by, size * 0.105), &solid(green()));
            check(c, bx, by, size * 0.045, Color::WHITE, size * 0.02);
        }
        if moving || self.shake.is_some() {
            Some(Duration::from_millis(16))
        } else {
            pulsing.then_some(Duration::from_millis(50))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colored(done: f32) -> usize {
        let mut c = Canvas::new(200.0, 200.0, 1.0).unwrap();
        fingerprint(&mut c, 100.0, 100.0, 180.0, done, Color::from_rgba8(200, 200, 200, 255), Color::from_rgba8(0, 0, 255, 255));
        c.data().chunks(4).filter(|p| p[3] > 128 && p[2] > 200 && p[0] < 60).count()
    }

    #[test]
    fn takes_color_with_each_reading() {
        let v: Vec<usize> = (0..=5).map(|n| colored(n as f32 / 5.0)).collect();
        assert_eq!(v[0], 0);
        assert!(v.windows(2).all(|w| w[1] > w[0]), "{v:?}");
    }

    #[test]
    fn stays_inside_its_square() {
        for i in 0..RIDGES {
            assert!(ridge(i).iter().all(|(x, y)| x.abs() <= 0.95 && y.abs() <= 0.98), "ridge {i}");
        }
    }

    /// How long it takes to prepare a frame for the GPU (cargo test --release -- --nocapture).
    #[test]
    fn time_to_prepare() {
        let (base, ink) = (Color::from_rgba8(200, 200, 200, 255), Color::from_rgba8(0, 0, 255, 255));
        let t = std::time::Instant::now();
        for _ in 0..200 {
            let mut c = Canvas::new(220.0, 220.0, 2.0).unwrap();
            c.start_gpu_clean();
            fingerprint(&mut c, 110.0, 110.0, 190.0, 0.5, base, ink);
        }
        println!("{:.3} ms", t.elapsed().as_secs_f32() * 1000.0 / 200.0);
    }

    #[test]
    fn writes_a_picture_to_look_at() {
        let Some(p) = std::env::var_os("GLOVE_FINGERPRINT_PNG") else { return };
        let mut c = Canvas::new(840.0, 220.0, 2.0).unwrap();
        c.clear(Color::from_rgba8(240, 240, 243, 255));
        for (n, d) in [0.0, 0.2, 0.6, 1.0].into_iter().enumerate() {
            fingerprint(&mut c, 110.0 + n as f32 * 205.0, 110.0, 180.0, d, Color::from_rgba8(196, 198, 206, 255), Color::from_rgba8(40, 120, 230, 255));
        }
        c.pm.save_png(p).unwrap();
    }
}
