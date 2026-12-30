//! In a computer whose desk is used from another one: the desk leaves its monitors towards the
//! computer that takes it, and comes back from there. It is the other half of far_slide.rs: with
//! that computer at the left, the desk goes away by the left here while it comes from the right
//! there.
//!
//! The desk takes the size of the other monitor at once, so what leaves is a picture of it as it
//! was. What comes back is the real one, while its windows go to their places.

use std::cell::Cell;
use std::time::{Duration, Instant};

use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

use crate::nearby::Side;
use crate::render::GloveElement;
use crate::state::Glove;
use crate::{far_slide, virtual_head};

const FRAME: Duration = Duration::from_millis(16);
/// Not drawn for this long (another virtual terminal is seen): it is over.
const LOST: Duration = Duration::from_secs(5);

/// Less than a frame when the person wants fewer effects: then it is at once.
fn length() -> Duration {
    glove_config::anim(Duration::from_millis(350))
}

/// A monitor as it was.
pub struct Snap {
    output: String,
    /// Also what the monitors that repeat it show.
    main: bool,
    area: Rectangle<i32, Logical>,
    id: Id,
    tex: GlesTexture,
}

pub struct FarLeave {
    /// Where the computer that takes the desk is.
    side: Side,
    made: Instant,
    /// The first frame of it: preparing that one may take a while, that is not of the movement.
    start: Cell<Option<Instant>>,
    /// How much of it is gone, from 0 to 1: at the start and at the end.
    from: f64,
    to: f64,
    snaps: Vec<Snap>,
}

impl FarLeave {
    fn gone(&self) -> f64 {
        let t = self.start.get().map_or(0.0, |s| s.elapsed().as_secs_f64() / length().as_secs_f64().max(0.001));
        self.from + (self.to - self.from) * crate::mesas::ease(t.min(1.0))
    }

    fn begin(&self) {
        if self.start.get().is_none() {
            self.start.set(Some(Instant::now()));
        }
    }

    /// Where the desk is now in a monitor of this size.
    fn corner(&self, size: Size<i32, Physical>) -> Point<i32, Physical> {
        far_slide::corners(self.side, 1.0 - self.gone(), size).1
    }

    fn done(&self) -> bool {
        self.start.get().is_some_and(|s| s.elapsed() >= length()) || self.made.elapsed() > LOST + length()
    }
}

/// The desk is about to go to another computer: its monitors as they are now.
pub fn pictures(state: &Glove, renderer: &mut GlesRenderer) -> Vec<Snap> {
    if state.far_desk() || length() < FRAME {
        return Vec::new();
    }
    let main = state.primary().map(|o| o.name());
    let real = state.space.outputs().filter(|o| o.name() != virtual_head::NAME);
    real.filter_map(|o| {
        let area = state.space.output_geometry(o)?;
        let tex = state.own_desk(renderer, area, o.current_scale().fractional_scale())?;
        Some(Snap { output: o.name(), main: main.as_ref() == Some(&o.name()), area, id: Id::new(), tex })
    })
    .collect()
}

impl Glove {
    /// The desk starts to leave its monitors by `side`, from these pictures; or, without them, to
    /// come back by it. In the middle of the other one, it goes on from there.
    pub fn far_leave_start(&mut self, side: Option<Side>, leaves: bool, snaps: Vec<Snap>) {
        let old = self.far_leave.take().filter(|d| !d.done() && Some(d.side) == side);
        let from = old.map_or(if leaves { 0.0 } else { 1.0 }, |d| d.gone());
        let Some(side) = side.filter(|_| length() >= FRAME && leaves != snaps.is_empty()) else { return };
        // The lock screen is there at once.
        if !leaves && self.locked() {
            return;
        }
        self.far_leave = Some(FarLeave { side, made: Instant::now(), start: Cell::new(None), from, to: if leaves { 1.0 } else { 0.0 }, snaps });
        self.dirty = true;
        let _ = self.loop_handle.insert_source(Timer::from_duration(FRAME), |_, _, data| {
            let st = &mut data.state;
            st.dirty = true;
            if st.far_leave.as_ref().is_none_or(FarLeave::done) {
                st.far_leave = None;
                return TimeoutAction::Drop;
            }
            TimeoutAction::ToDuration(FRAME)
        });
    }

    /// What a real monitor shows while its desk is in another computer: nothing, after it leaves.
    /// `main`: the main one, or one that repeats it.
    pub fn far_leave_elements(&self, renderer: &mut GlesRenderer, output: &Output, main: bool) -> Vec<GloveElement> {
        let Some(d) = &self.far_leave else { return Vec::new() };
        let Some(s) = d.snaps.iter().find(|s| if main { s.main } else { s.output == output.name() }) else { return Vec::new() };
        d.begin();
        let at = d.corner(s.area.size.to_f64().to_physical(output.current_scale().fractional_scale()).to_i32_round());
        vec![far_slide::whole(renderer, s.id.clone(), &s.tex, s.area, at)]
    }

    /// The desk is here again, and still on its way. None: it is in its place.
    pub fn far_back_elements(&self, renderer: &mut GlesRenderer, output: &Output, main: bool) -> Option<Vec<GloveElement>> {
        let d = self.far_leave.as_ref().filter(|d| !d.done() && !self.locked())?;
        let area = self.space.output_geometry(if main { self.primary()? } else { output })?;
        let sc = output.current_scale().fractional_scale();
        let tex = self.own_desk(renderer, area, sc)?;
        d.begin();
        let at = d.corner(area.size.to_f64().to_physical(sc).to_i32_round());
        let mut out = Vec::new();
        if area.to_f64().contains(self.pointer_pos) {
            self.cursor_elements_at(renderer, sc, area.loc - at.to_f64().to_logical(sc).to_i32_round(), &mut out);
        }
        out.push(far_slide::whole(renderer, Id::new(), &tex, area, at));
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(side: Side, from: f64, to: f64, ms: Option<u64>) -> FarLeave {
        let start = Cell::new(ms.map(|m| Instant::now() - Duration::from_millis(m)));
        FarLeave { side, made: Instant::now(), start, from, to, snaps: Vec::new() }
    }

    #[test]
    fn it_leaves_from_where_it_is() {
        // Not drawn yet: it waits.
        let w = at(Side::Left, 0.0, 1.0, None);
        assert_eq!((w.gone(), w.done()), (0.0, false));
        let half = at(Side::Left, 0.0, 1.0, Some(175)).gone();
        assert!((0.1..0.99).contains(&half), "{half}");
        // Back in the middle: no jump.
        assert!((at(Side::Left, half, 0.0, Some(0)).gone() - half).abs() < 0.05);
        let end = at(Side::Left, half, 0.0, Some(9000));
        assert_eq!((end.gone(), end.done()), (0.0, true));
    }

    #[test]
    fn it_goes_towards_who_takes_it() {
        for (side, there) in [(Side::Left, (-800, 0)), (Side::Right, (800, 0)), (Side::Top, (0, -600)), (Side::Bottom, (0, 600))] {
            let place = |ms| {
                let p = at(side, 0.0, 1.0, ms).corner((800, 600).into());
                (p.x, p.y)
            };
            assert_eq!((place(None), place(Some(9000))), ((0, 0), there));
        }
    }
}
