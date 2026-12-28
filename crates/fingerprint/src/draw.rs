//! The drawing of a fingerprint: ridges around a core, which take color from the center
//! out. It is a figure, not the print of the person (fprintd never gives the image).

use glove_paint::draw::{with_alpha, Canvas};
use glove_paint::{draw::solid, tiny_skia::PathBuilder, Color};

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

/// The light of the drawing while it waits for the finger: 0.55 to 1, slowly, at `t` seconds.
pub fn pulse(t: f32) -> f32 {
    0.775 + 0.225 * (t * std::f32::consts::TAU / 2.4).cos()
}

/// `color` with the light of `pulse`.
pub fn waiting(color: Color, t: f32) -> Color {
    with_alpha(color, color.alpha() * pulse(t))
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
