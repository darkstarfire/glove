//! A monitor that is not there: a part of the desk that only who asked for it sees, through
//! the ScreenCast portal (screencast.rs), such as a tablet used as one more screen.
//!
//! It is an output like the others (windows, menu bar, Dock, wallpaper), to the right of the
//! real monitors, without a video card behind it: its frames go by a timer of its own. There
//! is one at a time. It belongs to the connection that asked for it and goes away with it
//! (`settle`), and its windows go back to the main monitor.

use std::time::{Duration, Instant};

use smithay::desktop::utils::OutputPresentationFeedback;
use smithay::output::{Mode, Output, PhysicalProperties, Scale, Subpixel};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind;
use smithay::reexports::calloop::LoopHandle;
use smithay::reexports::wayland_server::{backend::GlobalId, DisplayHandle};
use smithay::utils::{Logical, Point, Rectangle, Transform};
use smithay::wayland::presentation::Refresh;

use glove_config::{auto_scale, tr, OutputInfo};

use crate::{render, state::Glove, Backend, CalloopData};

/// Its name, always the same: the wallpaper and the scale chosen for it are kept by name.
pub const NAME: &str = "Virtual-1";
/// Frames in a second.
const HZ: u32 = 60;
/// One frame.
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / HZ as u64);

pub struct VirtualHead {
    output: Output,
    global: GlobalId,
    /// The connection of the portal that asked for it (`screencast::Cast`). None: it is the desk
    /// used from another computer (far_desk.rs), which ends it.
    owner: Option<u64>,
    /// The timer of the next frame is set.
    armed: bool,
    last: Option<Instant>,
}

/// The sizes that can be asked for, in pixels.
fn size_ok(w: i32, h: i32) -> bool {
    [w, h].iter().all(|v| (320..=4096).contains(v))
}

/// Next to the monitor that goes furthest to the right, level with its top: always beside
/// one (the mouse gets there), never over another.
fn place(real: &[Rectangle<i32, Logical>]) -> Option<Point<i32, Logical>> {
    let right = |r: &Rectangle<i32, Logical>| r.loc.x + r.size.w;
    let r = real.iter().reduce(|a, b| if right(b) > right(a) { b } else { a })?;
    Some((right(r), r.loc.y).into())
}

/// Whether some monitor of these is outside the computer: closing the lid then only turns
/// the built-in one off. The virtual one is not: with it alone, the lid still locks.
pub fn external_monitor(names: impl IntoIterator<Item = String>) -> bool {
    names.into_iter().any(|n| n != NAME && !["eDP", "LVDS", "DSI"].iter().any(|p| n.starts_with(p)))
}

impl Glove {
    pub fn virtual_output(&self) -> Option<&Output> {
        self.virtual_head.as_ref().map(|v| &v.output)
    }

    fn virtual_place(&self) -> Option<Point<i32, Logical>> {
        // The main one first: between two that go as far, it is the one.
        let main = self.primary();
        let others = self.space.outputs().filter(|o| Some(*o) != main);
        let real: Vec<_> = main.into_iter().chain(others).filter(|o| o.name() != NAME).filter_map(|o| self.space.output_geometry(o)).collect();
        place(&real)
    }

    /// The real monitors changed: it goes to the right of them again. Before `rescue_windows`,
    /// which takes its windows along.
    pub fn place_virtual(&mut self) {
        // It is in the place of the real ones, which were just put on the desk.
        if self.far_desk() {
            return self.far_desk_hold();
        }
        let (Some(at), Some(output)) = (self.virtual_place(), self.virtual_output().cloned()) else { return };
        output.change_current_state(None, None, None, Some(at));
        self.space.map_output(&output, at);
    }

    /// For the Preferences and the other programs that list the monitors.
    pub fn virtual_info(&self) -> Option<OutputInfo> {
        let o = self.virtual_output()?;
        let size = o.current_mode()?.size;
        let r = self.space.output_geometry(o)?;
        let mode = format!("{}x{}@{HZ}", size.w, size.h);
        Some(OutputInfo {
            name: NAME.into(),
            id: NAME.into(),
            description: tr!("Tela virtual").into(),
            active: true,
            current: mode.clone(),
            preferred: mode.clone(),
            modes: vec![mode],
            scale: o.current_scale().fractional_scale(),
            auto_scale: auto_scale((size.w as u32, size.h as u32), (0, 0)),
            rect: (r.loc.x, r.loc.y, r.size.w, r.size.h),
            ..Default::default()
        })
    }
}

/// Puts it on the desk, with `w × h` pixels. `false` = there is one already, or it cannot be.
pub fn add(state: &mut Glove, owner: u64, w: i32, h: i32) -> bool {
    if state.virtual_head.is_some() || !size_ok(w, h) {
        return false;
    }
    let Some(at) = state.virtual_place() else { return false };
    let chosen = state.config.monitor.others.get(NAME).map_or(0.0, |o| o.scale);
    let scale = if chosen > 0.0 { chosen } else { auto_scale((w as u32, h as u32), (0, 0)) };
    state.snapshot_outputs();
    put(state, Some(owner), (w, h), scale, at);
    changed(state);
    true
}

/// A monitor that is gone: the apps hear it now, but what they still ask of it is accepted for a
/// while. Without that, one that was just opening would lose its connection (the password window
/// that ends the desk used from another computer, for one).
pub fn retire(handle: &LoopHandle<'static, CalloopData>, display: &DisplayHandle, global: GlobalId) {
    display.disable_global::<Glove>(global.clone());
    let d = display.clone();
    let gone = global.clone();
    let timer = handle.insert_source(Timer::from_duration(Duration::from_secs(10)), move |_, _, _| {
        d.remove_global::<Glove>(gone.clone());
        TimeoutAction::Drop
    });
    if timer.is_err() {
        display.remove_global::<Glove>(global);
    }
}

fn put(state: &mut Glove, owner: Option<u64>, (w, h): (i32, i32), scale: f64, at: Point<i32, Logical>) {
    let output = Output::new(NAME.into(), PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "Glove".into(), model: NAME.into() });
    let mode = Mode { size: (w, h).into(), refresh: HZ as i32 * 1000 };
    output.change_current_state(Some(mode), Some(Transform::Normal), Some(Scale::Fractional(scale)), Some(at));
    output.set_preferred(mode);
    let global = output.create_global::<Glove>(&state.display_handle);
    state.space.map_output(&output, at);
    state.virtual_head = Some(VirtualHead { output, global, owner, armed: false, last: None });
    tracing::info!("tela virtual: {w}x{h}, escala {scale}, em {},{}", at.x, at.y);
}

/// Puts it where the desk begins, for the desk used from another computer. The one of a sharing
/// has no room beside it, and ends.
pub fn take_over(state: &mut Glove, w: i32, h: i32, scale: f64) -> bool {
    if !size_ok(w, h) || !(0.5..=4.0).contains(&scale) {
        return false;
    }
    #[cfg(target_os = "linux")]
    if let Some(owner) = state.virtual_head.as_ref().and_then(|v| v.owner) {
        state.casts.retain(|c| c.key() != owner);
    }
    if let Some(old) = state.virtual_head.take() {
        state.space.unmap_output(&old.output);
        retire(&state.loop_handle, &state.display_handle, old.global);
    }
    put(state, None, (w, h), scale, (0, 0).into());
    true
}

pub fn resize(state: &mut Glove, w: i32, h: i32, scale: f64) -> bool {
    let Some(output) = state.virtual_output().cloned().filter(|_| size_ok(w, h) && (0.5..=4.0).contains(&scale)) else { return false };
    let mode = Mode { size: (w, h).into(), refresh: HZ as i32 * 1000 };
    output.change_current_state(Some(mode), None, Some(Scale::Fractional(scale)), None);
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));
    changed(state);
    true
}

pub fn remove(state: &mut Glove) {
    let Some(head) = state.virtual_head.take() else { return };
    state.snapshot_outputs();
    state.space.unmap_output(&head.output);
    retire(&state.loop_handle, &state.display_handle, head.global);
    tracing::info!("tela virtual: fim");
    changed(state);
}

pub fn changed(state: &mut Glove) {
    state.rescue_windows();
    state.update_client_scales();
    state.keep_pointer_inside();
    state.virtual_changed = true;
    state.dirty = true;
}

/// After each round of the event loop: without the connection that asked for it, however it
/// ended, it goes away; and the list of monitors follows.
pub fn settle(data: &mut CalloopData) {
    #[cfg(target_os = "linux")]
    {
        data.state.far_desk_settle();
        data.state.far_view_settle();
        data.state.far_arrow_settle();
    }
    #[cfg(target_os = "linux")]
    if data.state.virtual_head.as_ref().and_then(|v| v.owner).is_some_and(|o| !data.state.casts.iter().any(|c| c.key() == o)) {
        remove(&mut data.state);
    }
    if std::mem::take(&mut data.state.virtual_changed) {
        match &data.backend {
            Backend::Winit(w) => data.state.write_outputs_info_nested(&w.output),
            Backend::Drm(d) => d.write_info(&data.state),
        }
    }
}

/// Something changed on the desk: its next frame, one `FRAME` after the last. With nothing
/// changing there is no timer.
pub fn arm(state: &mut Glove) {
    let Some(head) = state.virtual_head.as_mut().filter(|v| !v.armed) else { return };
    let wait = head.last.map_or(Duration::ZERO, |l| FRAME.saturating_sub(l.elapsed()));
    head.armed = state
        .loop_handle
        .insert_source(Timer::from_duration(wait), |_, _, data| {
            frame(data);
            TimeoutAction::Drop
        })
        .is_ok();
}

fn frame(data: &mut CalloopData) {
    let CalloopData { state, backend, .. } = data;
    let Some(head) = state.virtual_head.as_mut() else { return };
    head.armed = false;
    head.last = Some(Instant::now());
    let output = head.output.clone();
    // On another virtual terminal nothing is drawn; coming back draws it all.
    if matches!(backend, Backend::Drm(d) if !d.active) {
        return;
    }
    // With the screens off this one goes black, and the apps do not draw.
    if state.idle.screen_off {
        #[cfg(target_os = "linux")]
        crate::screencast::drawn(state, &output);
        return;
    }
    let mut shown = OutputPresentationFeedback::new(&output);
    for w in state.space.elements().filter(|w| render::frame_output(state, w).is_some_and(|o| o == output)) {
        w.take_presentation_feedback(&mut shown, |_, _| Some(output.clone()), |_, _| Kind::empty());
    }
    shown.presented(crate::frametime::now(), Refresh::fixed(FRAME), 0, Kind::empty());
    render::frames_on(state, &output);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn it_goes_beside_the_monitor_furthest_to_the_right() {
        let main = rect(0, 0, 1280, 800);
        assert_eq!(place(&[]), None);
        assert_eq!(place(&[main]), Some((1280, 0).into()));
        assert_eq!(place(&[main, rect(1280, 0, 1920, 1080)]), Some((3200, 0).into()));
        assert_eq!(place(&[main, rect(-1920, 0, 1920, 1080)]), Some((1280, 0).into()));
        // A wider one below: beside that one, or the mouse would not get there.
        assert_eq!(place(&[main, rect(0, 800, 1920, 1080)]), Some((1920, 800).into()));
        // One as wide, or a mirror: beside the main one.
        assert_eq!(place(&[main, rect(0, 800, 1280, 800)]), Some((1280, 0).into()));
    }

    #[test]
    fn sizes_out_of_bounds_are_refused() {
        assert!(size_ok(1920, 1080) && size_ok(1200, 1920));
        assert!(!size_ok(0, 1080) && !size_ok(-1920, 1080) && !size_ok(1920, 100_000));
    }

    #[test]
    fn the_lid_does_not_count_it_as_a_monitor() {
        let on = |names: &[&str]| external_monitor(names.iter().map(|n| n.to_string()));
        assert!(!on(&["eDP-1", NAME]));
        assert!(on(&["eDP-1", "HDMI-A-1", NAME]));
    }
}
