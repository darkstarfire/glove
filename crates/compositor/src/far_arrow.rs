//! The arrow over the desk of another computer, apart from the video: this computer has the mouse,
//! so it draws the arrow at once, and the pictures come without it (with only the arrow moving
//! there is no picture at all).
//!
//! Who shows the desk does what this one does with the same steps of the mouse, and speaks only
//! when the arrow there is not where, or how, it is seen here: a shape that changed, a place it
//! could not go to. What cannot be told (a cursor too large, the waiting one, the zoom of
//! Universal Access) stays in the video, as before.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::utils::{with_renderer_surface_state, CommitCounter};
use smithay::input::pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData};
use smithay::reexports::wayland_server::protocol::{wl_shm, wl_surface::WlSurface};
use smithay::utils::{Logical, Point, Size, Transform};

use crate::render::GloveElement;
use crate::shell::Tex;
use crate::state::Glove;

/// The largest cursor that is sent, in pixels of its side, and in bytes of its file.
const SIDE_MAX: i32 = 128;
const FILE_MAX: usize = 6 * 1024;
/// Nearer than this, it is in the same place.
const NEAR: f64 = 0.5;

/// What the arrow looks like.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "lowercase")]
pub enum Look {
    /// There is none (typing, a game).
    Hidden,
    /// It comes in the pictures.
    Video,
    /// One of the cursors of Glove, by its CSS name.
    Named { name: String },
    /// The one an app drew: a PNG in hex, its size and the point that clicks, in points.
    Image { png: String, size: [i32; 2], hot: [i32; 2] },
}

/// The arrow there, after all that the mouse walked (`walk`) since it crossed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub at: [f64; 2],
    pub walk: [f64; 2],
    /// None: as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
}

/// A look before it is written, to see whether it changed.
#[derive(Clone, Debug, PartialEq)]
enum Now {
    Hidden,
    Video,
    Named(CursorIcon),
    Surface(WlSurface, CommitCounter, Point<i32, Logical>),
}

/// In the computer that shows its desk: what the other one sees.
#[derive(Debug, Default)]
pub struct Teller {
    walk: Point<f64, Logical>,
    seen: Option<(Point<f64, Logical>, Now)>,
    /// It is not in the pictures.
    apart: bool,
}

impl Teller {
    /// A step of the mouse came, that the other computer already did by itself.
    pub fn walked(&mut self, d: Point<f64, Logical>, size: Size<i32, Logical>) {
        self.walk += d;
        if let Some((p, _)) = &mut self.seen {
            *p = inside(*p + d, size);
        }
    }

    /// The pictures go without the arrow.
    pub fn apart(&self) -> bool {
        self.apart
    }

    /// What to say, if the other one does not see it as it is.
    fn tell(&mut self, at: Point<f64, Logical>, now: Now) -> Option<(Report, Option<Now>)> {
        let same = self.seen.as_ref().is_some_and(|s| s.1 == now);
        let there = self.seen.as_ref().is_some_and(|s| (s.0.x - at.x).abs() < NEAR && (s.0.y - at.y).abs() < NEAR);
        if same && there {
            return None;
        }
        self.seen = Some((at, now.clone()));
        Some((Report { at: [at.x, at.y], walk: [self.walk.x, self.walk.y], look: None }, (!same).then_some(now)))
    }
}

/// In the computer of the mouse: the arrow drawn over the pictures.
pub struct FarArrow {
    at: Point<f64, Logical>,
    look: Look,
    /// For `Look::Image`.
    tex: Option<Tex>,
}

impl FarArrow {
    /// `walk`: all that the mouse walked here. What it did after the report counts too.
    pub fn new(old: Option<Self>, r: Report, walk: Point<f64, Logical>, size: Size<i32, Logical>) -> Option<Self> {
        if !r.at.iter().chain(&r.walk).all(|v| v.is_finite()) {
            return old;
        }
        let at = inside((r.at[0] + walk.x - r.walk[0], r.at[1] + walk.y - r.walk[1]).into(), size);
        Some(match (r.look, old) {
            (None, Some(old)) => Self { at, ..old },
            (None, None) => return None,
            (Some(look), _) => {
                let tex = if let Look::Image { png, size, .. } = &look { picture(png, *size) } else { None };
                Self { at, look, tex }
            }
        })
    }

    pub fn walked(&mut self, d: Point<f64, Logical>, size: Size<i32, Logical>) {
        self.at = inside(self.at + d, size);
    }

    pub fn at(&self) -> Point<f64, Logical> {
        self.at
    }
}

/// The nearest place in a monitor of this size.
fn inside(p: Point<f64, Logical>, size: Size<i32, Logical>) -> Point<f64, Logical> {
    let to = |v: f64, len: i32| if v < 0.0 { 0.0 } else if v < f64::from(len) { v } else { f64::from(len) - 1.0 };
    (to(p.x, size.w), to(p.y, size.h)).into()
}

/// The cursor of an app that came from the other computer.
fn picture(png: &str, size: [i32; 2]) -> Option<Tex> {
    if !png.is_ascii() || png.len() % 2 != 0 || png.len() > 2 * FILE_MAX || size.iter().any(|s| !(1..=SIDE_MAX).contains(s)) {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..png.len()).step_by(2).map(|i| u8::from_str_radix(&png[i..i + 2], 16).ok()).collect();
    let bytes = bytes?;
    // Its size, before anything is made of it (IHDR is always the first).
    let side = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    if ![side(16)?, side(20)?].iter().all(|s| (1..=SIDE_MAX as u32).contains(s)) {
        return None;
    }
    let p = glove_paint::Pixmap::decode_png(&bytes).ok()?;
    let t = Tex::live((p.width() as i32, p.height() as i32), (size[0], size[1]).into());
    t.set_frame(|b| {
        b.clear();
        b.extend_from_slice(p.data());
    });
    Some(t)
}

/// The cursor that an app drew, if it can be read and is not too large.
fn read(surface: &WlSurface) -> Option<Look> {
    let (buffer, size, turned) = with_renderer_surface_state(surface, |s| Some((s.buffer()?.clone(), s.surface_size()?, s.buffer_transform() != Transform::Normal)))??;
    let (w, h, rgba) = smithay::wayland::shm::with_buffer_contents(&buffer, |at, len, d| {
        let opaque = match d.format {
            wl_shm::Format::Argb8888 => false,
            wl_shm::Format::Xrgb8888 => true,
            _ => return None,
        };
        let ok = (1..=SIDE_MAX).contains(&d.width) && (1..=SIDE_MAX).contains(&d.height) && d.offset >= 0 && d.stride >= d.width * 4 && d.stride <= 1 << 16;
        if !ok || d.offset as usize + d.stride as usize * d.height as usize > len {
            return None;
        }
        let mut out = Vec::with_capacity((d.width * d.height * 4) as usize);
        for y in 0..d.height as usize {
            for x in 0..d.width as usize {
                // Safety: inside `len`, checked above. The app may write to it meanwhile: each
                // byte is read once, and any value is good.
                let p = unsafe { at.add(d.offset as usize + y * d.stride as usize + x * 4).cast::<[u8; 4]>().read_volatile() };
                let a = if opaque { 255 } else { p[3] };
                // Never lighter than its transparency allows, whatever the app wrote.
                out.extend([p[2].min(a), p[1].min(a), p[0].min(a), a]);
            }
        }
        Some((d.width as u32, d.height as u32, out))
    })
    .ok()??;
    if turned || !(1..=SIDE_MAX).contains(&size.w) || !(1..=SIDE_MAX).contains(&size.h) {
        return None;
    }
    let mut p = glove_paint::Pixmap::new(w, h)?;
    p.data_mut().copy_from_slice(&rgba);
    let png = p.encode_png().ok().filter(|b| b.len() <= FILE_MAX)?;
    let hot = smithay::wayland::compositor::with_states(surface, |s| s.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap_or_else(|e| e.into_inner()).hotspot).unwrap_or_default());
    Some(Look::Image { png: png.iter().map(|b| format!("{b:02x}")).collect(), size: [size.w, size.h], hot: [hot.x, hot.y] })
}

impl Glove {
    /// What the arrow of this desk looks like now.
    fn arrow_look(&self) -> Now {
        if self.config.access.zoom {
            return Now::Video;
        }
        if self.typing_hide || self.game_cursor_hidden || self.pointer_constrained_locked() || self.saver.is_some() {
            return Now::Hidden;
        }
        let game = self.game_mode_on();
        if self.wait_cursor.shown && !game {
            return Now::Video;
        }
        if let Some(i) = self.resize_cursor().filter(|_| !game) {
            return Now::Named([CursorIcon::EwResize, CursorIcon::NsResize, CursorIcon::NwseResize, CursorIcon::NeswResize][i]);
        }
        match &self.cursor_status {
            CursorImageStatus::Hidden => Now::Hidden,
            CursorImageStatus::Named(i) => Now::Named(*i),
            CursorImageStatus::Surface(s) => {
                let hot = smithay::wayland::compositor::with_states(s, |s| s.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap_or_else(|e| e.into_inner()).hotspot).unwrap_or_default());
                with_renderer_surface_state(s, |r| r.current_commit()).map_or(Now::Hidden, |c| Now::Surface(s.clone(), c, hot))
            }
        }
    }

    /// After each round of the event loop, in the computer that shows its desk.
    pub fn far_arrow_settle(&mut self) {
        if !self.far_desk() {
            return;
        }
        let Some(area) = self.virtual_output().and_then(|o| self.space.output_geometry(o)) else { return };
        if self.nearby.teller().is_none() {
            return;
        }
        let (at, now) = (self.pointer_pos - area.loc.to_f64(), self.arrow_look());
        let Some(t) = self.nearby.teller() else { return };
        let Some((mut report, new)) = t.tell(at, now) else { return };
        if let Some(new) = new {
            let look = match &new {
                Now::Hidden => Look::Hidden,
                Now::Video => Look::Video,
                Now::Named(i) => Look::Named { name: i.name().into() },
                Now::Surface(s, ..) => read(s).unwrap_or(Look::Video),
            };
            let apart = look != Look::Video;
            if std::mem::replace(&mut t.apart, apart) != apart {
                self.dirty = true;
            }
            report.look = Some(look);
        }
        self.nearby.tell_arrow(report);
    }

    /// The arrow, over the desk of the other computer, whose corner is there on this monitor.
    pub fn far_arrow_element(&self, renderer: &mut GlesRenderer, sc: f64, corner: Point<f64, Logical>) -> Option<GloveElement> {
        let a = self.nearby.far_arrow()?;
        // The desk may have fewer points than the monitor where it is seen.
        let k = self.nearby_enlarged();
        let place = Point::from((a.at.x * k.0, a.at.y * k.1)) + corner;
        match &a.look {
            Look::Hidden | Look::Video => None,
            Look::Named { name } => self.named_cursor(renderer, CursorIcon::from_str(name).unwrap_or_default(), place, sc),
            Look::Image { hot, .. } => {
                let k = self.config.access.cursor_size.clamp(1.0, 4.0) as f64;
                let at = place - Point::from((f64::from(hot[0]) * k, f64::from(hot[1]) * k));
                match &a.tex {
                    Some(t) => crate::render::cursor_tex(renderer, t, at, t.size.to_f64().upscale(k).to_i32_round(), sc),
                    // What came is not a picture: an arrow is better than none.
                    None => self.named_cursor(renderer, CursorIcon::Default, place, sc),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size() -> Size<i32, Logical> {
        (1000, 500).into()
    }

    fn pt(x: f64, y: f64) -> Point<f64, Logical> {
        (x, y).into()
    }

    #[test]
    fn it_speaks_only_when_the_other_one_would_see_it_wrong() {
        let mut t = Teller::default();
        let arrow = || Now::Named(CursorIcon::Default);
        t.walked(pt(5.0, 0.0), size());
        let (r, new) = t.tell(pt(100.0, 100.0), arrow()).unwrap();
        assert_eq!((r.walk, new), ([5.0, 0.0], Some(arrow())));
        // The two do the same: nothing to say, the edge included.
        t.walked(pt(20.0, 3.0), size());
        assert!(t.tell(pt(120.0, 103.0), arrow()).is_none());
        t.walked(pt(5000.0, 0.0), size());
        assert!(t.tell(pt(999.0, 103.0), arrow()).is_none());
        // Something held it there; and then only the shape changes.
        t.walked(pt(-50.0, 0.0), size());
        assert!(matches!(t.tell(pt(999.0, 103.0), arrow()), Some((_, None))));
        assert!(matches!(t.tell(pt(999.0, 103.0), Now::Hidden), Some((_, Some(Now::Hidden)))));
    }

    #[test]
    fn what_the_mouse_did_after_the_report_counts() {
        let r = |x: f64, w: f64, look| Report { at: [x, 50.0], walk: [w, 0.0], look };
        assert!(FarArrow::new(None, r(1.0, 0.0, None), pt(0.0, 0.0), size()).is_none());
        let a = FarArrow::new(None, r(100.0, 10.0, Some(Look::Hidden)), pt(35.0, 0.0), size()).unwrap();
        assert_eq!(a.at(), pt(125.0, 50.0));
        // The look stays, and nonsense changes nothing.
        let a = FarArrow::new(Some(a), r(300.0, 35.0, None), pt(35.0, 0.0), size()).unwrap();
        assert_eq!((a.at(), &a.look), (pt(300.0, 50.0), &Look::Hidden));
        let mut a = FarArrow::new(Some(a), r(f64::NAN, 0.0, None), pt(35.0, 0.0), size()).unwrap();
        a.walked(pt(-900.0, 900.0), size());
        assert_eq!(a.at(), pt(0.0, 499.0));
    }

    #[test]
    fn only_a_small_picture_is_taken() {
        let hex = |w, h| glove_paint::Pixmap::new(w, h).unwrap().encode_png().unwrap().iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert!(picture(&hex(48, 48), [24, 24]).is_some_and(|t| t.px == (48, 48)));
        assert!(picture(&hex(300, 8), [24, 24]).is_none() && picture(&hex(24, 24), [0, 24]).is_none());
        for bad in ["", "zz", "abc", "é0", "00112233"] {
            assert!(picture(bad, [24, 24]).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_names_go_and_come_back() {
        for i in [CursorIcon::Default, CursorIcon::Text, CursorIcon::EwResize, CursorIcon::NwseResize, CursorIcon::NotAllowed] {
            assert_eq!(CursorIcon::from_str(i.name()), Ok(i));
        }
    }
}
