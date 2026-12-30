//! The desk used from another computer (Nearby Devices): while it is, the desk has the size and
//! the scale of the monitor where the person is, and not the ones of the monitors here.
//!
//! The virtual monitor (virtual_head.rs) takes the place of the real ones, which go dark. At the
//! end they come back, and each window goes to where it was, with the size it had.

use smithay::desktop::Window;
use smithay::output::Output;
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::nearby::Side;
use crate::{shell, state::Glove, virtual_head};

/// A window as it was.
struct Kept {
    window: Window,
    loc: Point<i32, Logical>,
    size: Size<i32, Logical>,
    zoom: Option<Rectangle<i32, Logical>>,
}

pub struct FarDesk {
    /// The connection that takes its pictures (`screencast::Cast`): without it, it ends.
    owner: Option<u64>,
    windows: Vec<Kept>,
    /// The real monitors and their places.
    real: Vec<(Output, Point<i32, Logical>)>,
    main: Option<String>,
    /// Where that computer is.
    side: Option<Side>,
}

impl Glove {
    /// The desk is being used from another computer: the monitors here show nothing of it.
    pub fn far_desk(&self) -> bool {
        self.far_desk.is_some()
    }

    /// Takes the real monitors off the desk, those that were put (again) on it included.
    /// Nothing without a desk used from another computer.
    pub fn far_desk_hold(&mut self) {
        let Some(mut far) = self.far_desk.take() else { return };
        let real: Vec<_> = self.space.outputs().filter(|o| o.name() != virtual_head::NAME).cloned().collect();
        for o in real {
            let at = self.space.output_geometry(&o).map(|g| g.loc).unwrap_or_default();
            self.space.unmap_output(&o);
            far.real.retain(|(k, _)| k.name() != o.name());
            far.real.push((o, at));
        }
        if let Some(n) = self.primary_output.replace(virtual_head::NAME.into()).filter(|n| n != virtual_head::NAME) {
            far.main = Some(n);
        }
        self.far_desk = Some(far);
    }

    /// This monitor is not there any more.
    pub fn far_desk_forget(&mut self, o: &Output) {
        if let Some(f) = &mut self.far_desk {
            f.real.retain(|(k, _)| k != o);
        }
    }

    fn keep_windows(&self) -> Vec<Kept> {
        let shown = self.space.elements().filter_map(|w| Some((w, self.space.element_location(w)?)));
        let put_away = self.minimized.iter().chain(self.hidden.iter()).map(|(w, l)| (w, *l));
        let elsewhere = self.mesas.away.iter().map(|(w, l, _)| (w, *l));
        shown.chain(put_away).chain(elsewhere).map(|(w, loc)| Kept { window: w.clone(), loc, size: w.geometry().size, zoom: shell::zoom_restore(w) }).collect()
    }

    /// Each window where it was. Those that came later stay where `rescue_windows` put them.
    fn restore_windows(&mut self, kept: &[Kept]) {
        let was = |w: &Window| kept.iter().find(|k| k.window == *w && k.size.w > 0 && k.size.h > 0);
        let put = |k: &Kept| {
            if let Some(z) = k.zoom {
                shell::set_zoom_restore(&k.window, z);
            }
            crate::state::configure(&k.window, Rectangle::new(k.loc, k.size));
        };
        // From the bottom to the top, all of them: putting one again raises it.
        let shown: Vec<(Window, Point<i32, Logical>)> = self.space.elements().filter_map(|w| Some((w.clone(), self.space.element_location(w)?))).collect();
        for (w, loc) in shown {
            let k = was(&w);
            if let Some(k) = k {
                put(k);
            }
            self.space.map_element(w, k.map_or(loc, |k| k.loc), false);
        }
        let away = self.minimized.iter_mut().chain(self.hidden.iter_mut()).map(|(w, l)| (&*w, l));
        for (w, loc) in away.chain(self.mesas.away.iter_mut().map(|(w, l, _)| (&*w, l))) {
            if let Some(k) = was(w) {
                put(k);
                *loc = k.loc;
            }
        }
    }

    /// The desk goes to a monitor of `w × h` pixels with this scale, that is in another computer.
    /// Already there: only its size changes. `false`: it cannot.
    pub fn far_desk_begin(&mut self, owner: Option<u64>, w: i32, h: i32, scale: f64) -> bool {
        // The arrow keeps its place in the monitor: at the edge by which it came in.
        let part = self.output_rect_at(self.pointer_pos).map(|g| g.to_f64()).map(|g| ((self.pointer_pos.x - g.loc.x) / g.size.w, (self.pointer_pos.y - g.loc.y) / g.size.h));
        let ok = self.far_desk_size(owner, w, h, scale);
        if let (true, Some((x, y)), Some(g)) = (ok, part, self.virtual_output().and_then(|o| self.space.output_geometry(o))) {
            self.pointer_pos = self.clamp_to_outputs((x * g.size.w as f64, y * g.size.h as f64).into());
        }
        ok
    }

    fn far_desk_size(&mut self, owner: Option<u64>, w: i32, h: i32, scale: f64) -> bool {
        if let Some(f) = &mut self.far_desk {
            f.owner = owner;
            self.snapshot_outputs();
            return virtual_head::resize(self, w, h, scale);
        }
        let far = FarDesk { owner, windows: self.keep_windows(), real: Vec::new(), main: self.primary_output.clone(), side: self.nearby.guest_side() };
        self.snapshot_outputs();
        if !virtual_head::take_over(self, w, h, scale) {
            self.outputs_before.clear();
            return false;
        }
        self.far_desk = Some(far);
        self.far_desk_hold();
        virtual_head::changed(self);
        #[cfg(target_os = "linux")]
        {
            let snaps = std::mem::take(&mut self.far_leave_snaps);
            self.far_leave_start(self.nearby.guest_side(), true, snaps);
        }
        tracing::info!("a mesa é usada de outro computador: {w}x{h}, escala {scale}");
        true
    }

    /// After each round of the event loop: ends with who was taking its pictures, and as soon as
    /// the other computer may not see it (the arrow went back, this one was locked).
    #[cfg(target_os = "linux")]
    pub fn far_desk_settle(&mut self) {
        let Some(owner) = self.far_desk.as_ref().and_then(|f| f.owner) else { return };
        if !self.nearby_shows() {
            self.casts.retain(|c| c.key() != owner);
        }
        if !self.casts.iter().any(|c| c.key() == owner) {
            self.far_desk_end();
        }
    }

    /// The desk is here again.
    pub fn far_desk_end(&mut self) {
        let Some(far) = self.far_desk.take() else { return };
        self.snapshot_outputs();
        for (o, at) in &far.real {
            self.space.map_output(o, *at);
        }
        self.primary_output = far.main.filter(|n| far.real.iter().any(|(o, _)| o.name() == *n)).or_else(|| far.real.first().map(|(o, _)| o.name()));
        virtual_head::remove(self);
        self.restore_windows(&far.windows);
        self.refit_zoomed();
        self.dirty = true;
        #[cfg(target_os = "linux")]
        self.far_leave_start(far.side, false, Vec::new());
        tracing::info!("a mesa voltou para este computador");
        // The lid was closed meanwhile, and nothing happened: it counts now.
        if self.lid_closed && !self.nested && !virtual_head::external_monitor(self.space.outputs().map(|o| o.name())) {
            self.lid_alone();
        }
    }
}
