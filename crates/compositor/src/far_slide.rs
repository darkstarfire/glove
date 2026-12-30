//! Going to the desk of another computer and coming back: the two desks move together, as if they
//! were beside each other. The one of the computer at the right comes from the right, while the one
//! of this computer leaves by the left; and so on for the other sides.
//!
//! The desk of this computer is a picture while it moves; the other one goes on with its video.

use std::time::{Duration, Instant};

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::{texture::TextureRenderElement, Id, Kind};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Bind, Offscreen, Renderer, Texture};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};

use crate::nearby::Side;
use crate::render::GloveElement;
use crate::state::Glove;

const FRAME: Duration = Duration::from_millis(16);

/// Less than a frame when the person wants fewer effects: then nothing moves.
fn length() -> Duration {
    glove_config::anim(Duration::from_millis(350))
}

pub struct FarSlide {
    area: Rectangle<i32, Logical>,
    side: Side,
    start: Instant,
    /// How much of the other desk is seen, from 0 to 1: at the start and at the end.
    from: f64,
    to: f64,
    /// The desk of this computer as it was at the start.
    own: Option<(Id, GlesTexture)>,
    /// The last picture of the other one, that does not come any more.
    far: Option<(Id, GlesTexture)>,
}

impl FarSlide {
    fn seen(&self) -> f64 {
        let t = self.start.elapsed().as_secs_f64() / length().as_secs_f64().max(0.001);
        self.from + (self.to - self.from) * crate::mesas::ease(t.min(1.0))
    }

    fn done(&self) -> bool {
        self.start.elapsed() >= length()
    }
}

/// Where the corners of this desk and of the other one are, in a monitor of this size, with `seen`
/// of the other one. They always touch.
pub fn corners(side: Side, seen: f64, size: Size<i32, Physical>) -> (Point<i32, Physical>, Point<i32, Physical>) {
    let part = |len: i32| (f64::from(len) * seen).round() as i32;
    let (own, far) = match side {
        Side::Right => ((-part(size.w), 0), (size.w - part(size.w), 0)),
        Side::Left => ((part(size.w), 0), (part(size.w) - size.w, 0)),
        Side::Bottom => ((0, -part(size.h)), (0, size.h - part(size.h))),
        Side::Top => ((0, part(size.h)), (0, part(size.h) - size.h)),
    };
    (own.into(), far.into())
}

/// A whole picture over a monitor, with its corner at `at`.
pub fn whole(renderer: &GlesRenderer, id: Id, tex: &GlesTexture, area: Rectangle<i32, Logical>, at: Point<i32, Physical>) -> GloveElement {
    let size = tex.size();
    // Without saying that it is all of the picture, only a part as big as `area` (that is the
    // monitor divided by its scale) would be taken, and made larger.
    let all = Rectangle::from_size((f64::from(size.w), f64::from(size.h)).into());
    GloveElement::Texture(TextureRenderElement::from_static_texture(id, renderer.context_id(), at.to_f64(), tex.clone(), 1, Transform::Normal, None, Some(all), Some(area.size), None, Kind::Unspecified))
}

impl Glove {
    /// The other desk starts to come (`true`) or to leave. In the middle of another one, it goes on
    /// from there.
    pub fn far_slide_start(&self, area: Rectangle<i32, Logical>, side: Side, comes: bool, far: Option<(Id, GlesTexture)>) {
        let mut slide = self.far_slide.borrow_mut();
        let from = slide.as_ref().filter(|s| s.area == area && !s.done()).map_or(if comes { 0.0 } else { 1.0 }, FarSlide::seen);
        *slide = None;
        if length() < FRAME || self.locked() {
            return;
        }
        *slide = Some(FarSlide { area, side, start: Instant::now(), from, to: if comes { 1.0 } else { 0.0 }, own: None, far });
        let _ = self.loop_handle.insert_source(Timer::from_duration(FRAME), |_, _, data| {
            let st = &mut data.state;
            st.dirty = true;
            if st.far_slide.borrow().as_ref().is_none_or(FarSlide::done) {
                *st.far_slide.borrow_mut() = None;
                return TimeoutAction::Drop;
            }
            TimeoutAction::ToDuration(FRAME)
        });
    }

    /// What the monitor of `area` shows because of another computer: its desk, or the two while
    /// they move. None: only the desk of this one.
    pub fn far_scene(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>, sc: f64, cursor: bool) -> Option<Vec<GloveElement>> {
        if self.locked() {
            return None;
        }
        // (It may start the movement: the first picture came.)
        let live = self.far_view_picture(renderer, area);
        let mut slide = self.far_slide.borrow_mut();
        let Some(s) = slide.as_mut().filter(|s| s.area == area && !s.done()) else {
            let (id, tex) = live?;
            let arrow = self.far_arrow_element(renderer, sc, Point::default()).filter(|_| cursor);
            return Some(arrow.into_iter().chain([whole(renderer, id, &tex, area, Point::default())]).collect());
        };
        if s.own.is_none() {
            s.own = self.own_desk(renderer, area, sc).map(|t| (Id::new(), t));
            // Drawing it took its time: the movement is seen from its start.
            s.start = Instant::now();
        }
        let size = area.size.to_f64().to_physical(sc).to_i32_round();
        let (own_at, far_at) = corners(s.side, s.seen(), size);
        let mut out = Vec::new();
        // The arrow goes with the desk where it is.
        if cursor {
            if self.nearby.away() {
                out.extend(self.far_arrow_element(renderer, sc, far_at.to_f64().to_logical(sc)));
            } else if area.to_f64().contains(self.pointer_pos) {
                self.cursor_elements_at(renderer, sc, area.loc - own_at.to_f64().to_logical(sc).to_i32_round(), &mut out);
            }
        }
        if let Some((id, tex)) = live.as_ref().or(s.far.as_ref()) {
            out.push(whole(renderer, id.clone(), tex, area, far_at));
        }
        if let Some((id, tex)) = &s.own {
            out.push(whole(renderer, id.clone(), tex, area, own_at));
        }
        Some(out)
    }

    /// The desk of this computer in that monitor, without the mouse.
    pub fn own_desk(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>, sc: f64) -> Option<GlesTexture> {
        let size: Size<i32, Physical> = area.size.to_f64().to_physical(sc).to_i32_round();
        let elements = self.own_elements(renderer, area, sc);
        let mut tex = Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, (size.w, size.h).into()).ok()?;
        let mut fb = renderer.bind(&mut tex).ok()?;
        OutputDamageTracker::new(size, sc, Transform::Normal).render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 1.0]).ok()?;
        drop(fb);
        Some(tex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_desk_comes_from_where_it_is() {
        let at = |side, seen| {
            let (own, far) = corners(side, seen, (1001, 501).into());
            ((own.x, own.y), (far.x, far.y))
        };
        for (side, away, there) in [(Side::Right, (-1001, 0), (1001, 0)), (Side::Left, (1001, 0), (-1001, 0)), (Side::Bottom, (0, -501), (0, 501)), (Side::Top, (0, 501), (0, -501))] {
            assert_eq!(at(side, 0.0), ((0, 0), there));
            assert_eq!(at(side, 1.0), (away, (0, 0)));
            // Never a gap between the two.
            for k in 0..=100 {
                let (own, far) = at(side, f64::from(k) / 100.0);
                assert_eq!((far.0 - own.0, far.1 - own.1), there);
            }
        }
    }
}
