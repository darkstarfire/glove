//! The drawings of the controls of a visual as PNG images (at 1× and 2×), drawn by the same
//! code as the Glove controls: the gel buttons, the default button in the accent, the
//! scrollbars, the pinstripes and the brushed metal.

use glove_paint::draw::{darken, gel_rect_styled, rgba, Canvas};
use glove_paint::theme::{Theme, Variant};

/// A named image of a theme (`button` → `button.png` and `button@2.png`).
pub struct Image {
    pub name: &'static str,
    /// Size in points (the 2× image has twice the pixels).
    pub size: (f32, f32),
    pub png1: Vec<u8>,
    pub png2: Vec<u8>,
    /// The color in the middle of the image (RGBA, not premultiplied). GTK 3 does not paint
    /// the middle of a border image: the theme fills it with this color.
    pub center: [u8; 4],
}

/// The gray of the normal buttons (the same as the push buttons of the kit).
pub fn button_gray() -> glove_paint::Color {
    rgba(238, 238, 240, 255)
}

/// Button size in points: the height of the controls, and wide enough for the round ends.
pub const BUTTON: (f32, f32) = (32.0, 24.0);
/// Height of the button body (the rest is the shadow under it).
pub const BUTTON_BODY: f32 = 22.0;
pub const SCROLL: (f32, f32) = (15.0, 48.0);

fn draw(size: (f32, f32), f: &dyn Fn(&mut Canvas)) -> Option<(Vec<u8>, Vec<u8>, [u8; 4])> {
    let mut out = Vec::new();
    let mut center = [0; 4];
    for scale in [1.0, 2.0] {
        let mut c = Canvas::new(size.0, size.1, scale)?;
        f(&mut c);
        if scale == 1.0 {
            if let Some(p) = c.pm.pixel((size.0 / 2.0) as u32, (BUTTON_BODY / 2.0).min(size.1 / 2.0) as u32) {
                let p = p.demultiply();
                center = [p.red(), p.green(), p.blue(), p.alpha()];
            }
        }
        out.push(c.pm.encode_png().ok()?);
    }
    let png2 = out.pop()?;
    let png1 = out.pop()?;
    Some((png1, png2, center))
}

fn image(name: &'static str, size: (f32, f32), f: &dyn Fn(&mut Canvas)) -> Option<Image> {
    let (png1, png2, center) = draw(size, f)?;
    Some(Image { name, size, png1, png2, center })
}

/// The radius of the round ends of a gel of height `h` (the modern style keeps 6).
fn radius(h: f32) -> f32 {
    h / 2.0
}

/// The images of theme `t`.
pub fn images(t: &Theme) -> Vec<Image> {
    let (modern, dark) = (t.modern, t.dark);
    let mut out = Vec::new();
    let button = |base: glove_paint::Color| move |c: &mut Canvas| gel_rect_styled(c, 0.0, 0.0, BUTTON.0, BUTTON_BODY, radius(BUTTON_BODY), base, modern, dark);
    let gray = button_gray();
    out.extend(image("button", BUTTON, &button(gray)));
    out.extend(image("button-active", BUTTON, &button(darken(gray, 0.2))));
    out.extend(image("button-default", BUTTON, &button(t.accent)));
    out.extend(image("button-default-active", BUTTON, &button(darken(t.accent, 0.2))));
    if !modern {
        // The aqua scrollbars: a gel thumb in the accent on a pale gel trough.
        let (w, h) = SCROLL;
        let accent = t.accent;
        out.extend(image("scroll-thumb-v", (w, h), &move |c: &mut Canvas| gel_rect_styled(c, 1.0, 0.0, w - 2.0, h - 1.0, (w - 2.0) / 2.0, accent, false, false)));
        out.extend(image("scroll-thumb-h", (h, w), &move |c: &mut Canvas| gel_rect_styled(c, 0.0, 1.0, h, w - 3.0, (w - 3.0) / 2.0, accent, false, false)));
        let trough = rgba(226, 226, 230, 255);
        out.extend(image("scroll-trough-v", (w, h), &move |c: &mut Canvas| gel_rect_styled(c, 0.0, 0.0, w, h - 1.0, w / 2.0, trough, false, false)));
        out.extend(image("scroll-trough-h", (h, w), &move |c: &mut Canvas| gel_rect_styled(c, 0.0, 0.0, h, w - 1.0, w / 2.0, trough, false, false)));
    }
    if matches!(t.variant, Variant::Listras | Variant::Grafite) {
        let (a, b) = (t.stripe_a, t.stripe_b);
        out.extend(image("stripes", (16.0, 16.0), &move |c: &mut Canvas| c.pinstripes(0.0, 0.0, 16.0, 16.0, a, b)));
    }
    if t.variant == Variant::Metal {
        let (top, bottom) = (t.metal_top, t.metal_bottom);
        out.extend(image("metal", (256.0, 40.0), &move |c: &mut Canvas| c.brushed_metal(0.0, 0.0, 256.0, 40.0, top, bottom)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glove_paint::tiny_skia::Pixmap;

    #[test]
    fn every_visual_has_its_images() {
        for v in Variant::ALL {
            let t = Theme::new(v);
            let imgs = images(&t);
            let names: Vec<&str> = imgs.iter().map(|i| i.name).collect();
            for n in ["button", "button-active", "button-default", "button-default-active"] {
                assert!(names.contains(&n), "{v:?} without {n}");
            }
            assert_eq!(names.contains(&"scroll-thumb-v"), !t.modern, "{v:?}");
            assert_eq!(names.contains(&"stripes"), matches!(v, Variant::Listras | Variant::Grafite), "{v:?}");
            assert_eq!(names.contains(&"metal"), v == Variant::Metal, "{v:?}");
            for i in &imgs {
                let p1 = Pixmap::decode_png(&i.png1).unwrap();
                let p2 = Pixmap::decode_png(&i.png2).unwrap();
                assert_eq!((p1.width(), p1.height()), (i.size.0.ceil() as u32, i.size.1.ceil() as u32), "{v:?} {}", i.name);
                assert_eq!((p2.width(), p2.height()), (p1.width() * 2, p1.height() * 2), "{v:?} {}", i.name);
                assert!(p1.pixels().iter().any(|p| p.alpha() > 0), "{v:?} {} is empty", i.name);
            }
            // The round ends of a button are see-through at the corner.
            let b = Pixmap::decode_png(&imgs[0].png1).unwrap();
            assert_eq!(b.pixel(0, 0).unwrap().alpha(), 0, "{v:?}");
        }
    }

    /// GLOVE_DUMP=<folder>: writes the 2× images of every visual there (to look at them).
    #[test]
    #[ignore]
    fn dump() {
        let dir = std::path::PathBuf::from(std::env::var("GLOVE_DUMP").unwrap());
        for v in Variant::ALL {
            for i in images(&Theme::new(v)) {
                std::fs::write(dir.join(format!("{}-{}.png", v.id(), i.name)), &i.png2).unwrap();
            }
        }
    }

    #[test]
    fn default_button_in_the_accent() {
        let t = Theme::new(Variant::Claro);
        let i = images(&t);
        let d = Pixmap::decode_png(&i.iter().find(|i| i.name == "button-default").unwrap().png1).unwrap();
        // The middle of the lower half: bluer than red.
        let p = d.pixel(16, 16).unwrap().demultiply();
        assert!(p.blue() > p.red() + 40, "{p:?}");
    }
}
