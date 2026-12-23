//! The camera bubble of the screen recording: the webcam's live picture over the screen,
//! with the size and the corners the user chose, dragged anywhere with the mouse. It is
//! part of the screen, so it is in the recorded video.
//!
//! It shows while the recording panel is open (to place it before recording) and while
//! recording, when "Mostrar a câmera" is on. The camera is read by an `ffmpeg` in a thread
//! (decoding the camera's MJPEG off the frame, at a lower priority) into a shared frame;
//! each new frame goes to one texture on the card, cut in the middle to the bubble's
//! proportion and rounded by the corners' program (`cantos`). The settings come from
//! `screen-recording.toml`, watched with inotify (nothing runs while nothing changes).

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glove_recorder::RecordingSettings;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{texture::TextureRenderElement, Id, Kind},
            gles::{GlesRenderer, GlesTexture},
            ImportMem, Renderer,
        },
    },
    reexports::calloop::{
        channel::{channel, Event},
        timer::{TimeoutAction, Timer},
        RegistrationToken,
    },
    utils::{Logical, Physical, Point, Rectangle, Transform},
};

use crate::{render::GloveElement, shell::window_info, state::Glove, CalloopData};

/// The size of the frames the camera's ffmpeg gives (16:9; a 4:3 camera is cut a little
/// at the top and bottom). The card cuts again to the bubble's proportion.
const W: usize = 960;
const H: usize = 540;
/// Margins of the first place (bottom right of the main screen, above the Dock).
const MARGEM: i32 = 40;
const MARGEM_BAIXO: i32 = 120;

/// The last frame read from the camera.
#[derive(Default)]
struct Quadro {
    data: Vec<u8>,
    seq: u64,
}

/// The camera being read.
struct Feed {
    device: String,
    pid: Arc<Mutex<Option<u32>>>,
    stop: Arc<AtomicBool>,
    quadro: Arc<Mutex<Quadro>>,
    token: Option<RegistrationToken>,
}

impl Feed {
    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(pid) = *self.pid.lock().unwrap_or_else(|e| e.into_inner()) {
            // Let go when it started: the main loop takes it back (`reap`).
            unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
        }
    }
}

/// The bubble's state.
#[derive(Default)]
pub struct Bolha {
    s: RecordingSettings,
    feed: Option<Feed>,
    tex: RefCell<Option<GlesTexture>>,
    shown: Cell<u64>,
    id: RefCell<Option<Id>>,
    /// Being dragged: where the mouse holds it (from its corner).
    drag: Option<Point<f64, Logical>>,
    /// The check while the bubble shows (it goes away when it should).
    timer: bool,
}

/// The camera's ffmpeg: the camera (MJPEG 1280×720 if it gives it, otherwise its own
/// mode), or the test picture (`GLOVE_CAMERA_TEST=1`: the hidden session never turns on
/// a real camera), as RGBA frames of `W`×`H`.
fn ffmpeg_args(device: &str, simple: bool) -> Vec<String> {
    let mut a: Vec<String> = ["-hide_banner", "-loglevel", "error", "-nostdin"].map(String::from).to_vec();
    if std::env::var_os("GLOVE_CAMERA_TEST").is_some() {
        a.extend(["-re", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30"].map(String::from));
    } else {
        a.extend(["-f", "v4l2"].map(String::from));
        if !simple {
            a.extend(["-input_format", "mjpeg", "-video_size", "1280x720", "-framerate", "30"].map(String::from));
        }
        a.extend(["-i".to_string(), device.to_string()]);
    }
    a.extend(
        ["-vf", &format!("scale={W}:{H}:force_original_aspect_ratio=increase,crop={W}:{H}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"]
            .map(String::from),
    );
    a
}

/// Reads the camera until `stop`: each whole frame goes to `quadro` and wakes the loop.
fn ler(device: String, quadro: Arc<Mutex<Quadro>>, pid: Arc<Mutex<Option<u32>>>, stop: Arc<AtomicBool>, acordar: smithay::reexports::calloop::channel::Sender<()>) {
    for simple in [false, true] {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let mut cmd = Command::new("ffmpeg");
        // SAFETY: only setpriority, async-signal-safe, between fork and exec.
        unsafe {
            cmd.pre_exec(|| {
                libc::setpriority(libc::PRIO_PROCESS, 0, 10);
                Ok(())
            });
        }
        let Ok(mut child) = cmd.args(ffmpeg_args(&device, simple)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            tracing::warn!("câmera: sem o ffmpeg");
            return;
        };
        *pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
        // Killed and let go when the bubble closes: the main loop takes it back.
        crate::reap::detach(child.id());
        let Some(mut out) = child.stdout.take() else { return };
        let mut buf = vec![0u8; W * H * 4];
        let mut quadros = 0u64;
        while !stop.load(Ordering::Relaxed) && out.read_exact(&mut buf).is_ok() {
            quadros += 1;
            if let Ok(mut q) = quadro.lock() {
                std::mem::swap(&mut q.data, &mut buf);
                q.seq += 1;
                if buf.len() != W * H * 4 {
                    buf = vec![0u8; W * H * 4];
                }
            }
            let _ = acordar.send(());
        }
        *pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = child.kill();
        if quadros > 0 || stop.load(Ordering::Relaxed) {
            return;
        }
        tracing::warn!("câmera: {device} não abriu{}", if simple { "" } else { " em MJPEG 1280×720; tentando o modo dela" });
    }
}

/// Without inotify (FreeBSD): looks at the file's date every half second.
#[cfg(not(target_os = "linux"))]
pub fn watch(handle: &smithay::reexports::calloop::LoopHandle<'static, CalloopData>) {
    let path = glove_config::dir().join("screen-recording.toml");
    let mtime = move || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut last = mtime();
    let _ = handle.insert_source(Timer::from_duration(Duration::from_millis(500)), move |_, _, data| {
        let now = mtime();
        if now != last {
            last = now;
            data.state.camera_settings_changed();
        }
        TimeoutAction::ToDuration(Duration::from_millis(500))
    });
}

/// Watches the settings' folder: a change of `screen-recording.toml` (the panel saves
/// each choice) updates the bubble.
#[cfg(target_os = "linux")]
pub fn watch(handle: &smithay::reexports::calloop::LoopHandle<'static, CalloopData>) {
    use std::os::fd::FromRawFd;
    let dir = glove_config::dir();
    let _ = std::fs::create_dir_all(&dir);
    let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) else { return };
    // SAFETY: plain inotify calls; the descriptor is owned by the source from here on.
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if fd < 0 {
        tracing::warn!("câmera: sem o inotify; a bolha só muda ao abrir o painel ou gravar");
        return;
    }
    if unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) } < 0 {
        unsafe { libc::close(fd) };
        return;
    }
    let fd = unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) };
    let _ = handle.insert_source(smithay::reexports::calloop::generic::Generic::new(fd, smithay::reexports::calloop::Interest::READ, smithay::reexports::calloop::Mode::Level), |_, fd, data| {
        use std::os::fd::AsRawFd;
        let mut buf = [0u8; 4096];
        let mut hit = false;
        loop {
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            hit |= buf[..n as usize].windows(21).any(|w| w == b"screen-recording.toml");
        }
        if hit {
            data.state.camera_settings_changed();
        }
        Ok(smithay::reexports::calloop::PostAction::Continue)
    });
}

impl Glove {
    /// Reads the settings now (at the start of the session and when they change).
    pub fn camera_settings_changed(&mut self) {
        let s = RecordingSettings::load();
        // While dragging, the bubble's place is the one under the mouse.
        let keep = self.camera.drag.map(|_| (self.camera.s.camera_x, self.camera.s.camera_y));
        self.camera.s = s;
        if let Some((x, y)) = keep {
            (self.camera.s.camera_x, self.camera.s.camera_y) = (x, y);
        }
        self.camera_refresh();
        self.dirty = true;
        // The panel saves as it opens, before its window is on the screen: look again.
        let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_millis(400)), |_, _, data| {
            data.state.camera_refresh();
            TimeoutAction::Drop
        });
    }

    /// Whether the bubble should show: the camera chosen, and the panel open or a
    /// recording on its way.
    fn camera_wanted(&self) -> bool {
        self.camera.s.camera
            && !self.locked()
            && (self.gravacao.is_some()
                || self.gravacao_iniciando
                || self.region_gravar
                || self.space.elements().any(|w| window_info(w).1.eq_ignore_ascii_case("glove.ScreenRec")))
    }

    /// Opens or releases the camera as `camera_wanted` says.
    pub fn camera_refresh(&mut self) {
        let want = self.camera_wanted();
        // Only asks the driver when the bubble should show.
        let device = if want { self.camera_device() } else { None };
        if self.camera.feed.as_ref().is_some_and(|f| !want || Some(&f.device) != device.as_ref()) {
            if let Some(f) = self.camera.feed.take() {
                f.stop();
                if let Some(t) = f.token {
                    self.loop_handle.remove(t);
                }
            }
            self.camera.tex.replace(None);
            self.camera.drag = None;
            self.dirty = true;
            tracing::info!("câmera: solta");
        }
        if want && self.camera.feed.is_none() {
            let Some(device) = device else {
                return;
            };
            let (tx, rx) = channel::<()>();
            let token = self
                .loop_handle
                .insert_source(rx, |ev, _, data: &mut CalloopData| {
                    if let Event::Msg(()) = ev {
                        data.state.dirty = true;
                    }
                })
                .ok();
            let feed = Feed { device: device.clone(), pid: Arc::default(), stop: Arc::default(), quadro: Arc::default(), token };
            let (q, pid, stop) = (feed.quadro.clone(), feed.pid.clone(), feed.stop.clone());
            std::thread::spawn(move || ler(device, q, pid, stop, tx));
            tracing::info!("câmera: aberta ({})", feed.device);
            self.camera.feed = Some(feed);
            self.camera.shown.set(0);
            self.dirty = true;
        }
        if self.camera.feed.is_some() && !self.camera.timer {
            // While it shows: a check each second, so it goes away (and the camera is
            // released) within a second when the panel closes or the recording stops.
            self.camera.timer = true;
            let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, data| {
                data.state.camera_refresh();
                if data.state.camera.feed.is_none() {
                    data.state.camera.timer = false;
                    return TimeoutAction::Drop;
                }
                TimeoutAction::ToDuration(Duration::from_secs(1))
            });
        }
    }

    /// The chosen camera, or the first; `None` without a camera (the test picture
    /// always has one).
    fn camera_device(&self) -> Option<String> {
        if std::env::var_os("GLOVE_CAMERA_TEST").is_some() {
            return Some("test".into());
        }
        let cams = glove_recorder::cameras();
        let chosen = &self.camera.s.camera_device;
        cams.iter()
            .find(|c| !chosen.is_empty() && c.device.as_os_str() == chosen.as_str())
            .or(cams.first())
            .map(|c| c.device.display().to_string())
    }

    /// The bubble on the screen (global logical), while it shows.
    pub fn camera_rect(&self) -> Option<Rectangle<i32, Logical>> {
        self.camera.feed.as_ref()?;
        let s = &self.camera.s;
        let size = (s.camera_width as i32, s.camera_height as i32);
        let loc = match (s.camera_x, s.camera_y) {
            (Some(x), Some(y)) => (x, y),
            _ => {
                let main = self.primary().and_then(|o| self.space.output_geometry(o)).unwrap_or_else(|| Rectangle::from_size(self.output_size().into()));
                (main.loc.x + main.size.w - size.0 - MARGEM, main.loc.y + main.size.h - size.1 - MARGEM_BAIXO)
            }
        };
        Some(self.camera_clamp(Rectangle::new(loc.into(), size.into())))
    }

    /// Kept whole inside the monitor that has its middle (or the nearest one).
    fn camera_clamp(&self, r: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
        let mid = Point::<i32, Logical>::from((r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2));
        let screens: Vec<Rectangle<i32, Logical>> = self.space.outputs().filter_map(|o| self.space.output_geometry(o)).collect();
        let dist = |g: &Rectangle<i32, Logical>| {
            let dx = (g.loc.x - mid.x).max(mid.x - (g.loc.x + g.size.w)).max(0) as i64;
            let dy = (g.loc.y - mid.y).max(mid.y - (g.loc.y + g.size.h)).max(0) as i64;
            dx * dx + dy * dy
        };
        let Some(g) = screens.iter().min_by_key(|g| dist(g)) else { return r };
        let x = r.loc.x.min(g.loc.x + g.size.w - r.size.w).max(g.loc.x);
        let y = r.loc.y.min(g.loc.y + g.size.h - r.size.h).max(g.loc.y);
        Rectangle::new((x, y).into(), r.size)
    }

    /// The bubble's element on a screen whose area is `area` and whose picture starts at
    /// `origin` (logical), at scale `sc`. Sends the camera's new frame to the card first.
    pub fn camera_elements(&self, renderer: &mut GlesRenderer, sc: f64, origin: Point<i32, Logical>, area: Rectangle<i32, Logical>, out: &mut Vec<GloveElement>) {
        let (Some(r), Some(feed)) = (self.camera_rect(), self.camera.feed.as_ref()) else { return };
        if !r.overlaps(area) {
            return;
        }
        if let Ok(q) = feed.quadro.lock() {
            if q.seq != self.camera.shown.get() && q.data.len() == W * H * 4 {
                let mut tex = self.camera.tex.borrow_mut();
                let ok = match tex.as_ref() {
                    Some(t) => renderer.update_memory(t, &q.data, Rectangle::from_size((W as i32, H as i32).into())).is_ok(),
                    None => match renderer.import_memory(&q.data, Fourcc::Abgr8888, (W as i32, H as i32).into(), false) {
                        Ok(t) => {
                            *tex = Some(t);
                            true
                        }
                        Err(e) => {
                            tracing::warn!("câmera: a imagem não foi para a placa: {e:?}");
                            false
                        }
                    },
                };
                if ok {
                    self.camera.shown.set(q.seq);
                    // A new id: the damage tracking redraws the bubble with the new frame.
                    self.camera.id.replace(Some(Id::new()));
                }
            }
        }
        let (Some(tex), Some(id)) = (self.camera.tex.borrow().clone(), self.camera.id.borrow().clone()) else { return };
        // Cut in the middle to the bubble's proportion: fills it without stretching.
        let (bw, bh) = (r.size.w as f64, r.size.h as f64);
        let (cw, ch) = if bw / bh > W as f64 / H as f64 { (W as f64, W as f64 * bh / bw) } else { (H as f64 * bw / bh, H as f64) };
        let src = Rectangle::new(((W as f64 - cw) / 2.0, (H as f64 - ch) / 2.0).into(), (cw, ch).into());
        let crop = [(src.loc.x / W as f64) as f32, (src.loc.y / H as f64) as f32, (cw / W as f64) as f32, (ch / H as f64) as f32];
        let local = r.loc - origin;
        // Mirrored by the bubble's program (not by the texture's transform: the program
        // maps the cut back to the bubble's corners).
        let el = TextureRenderElement::from_static_texture(
            id,
            renderer.context_id(),
            local.to_f64().to_physical(sc),
            tex,
            1,
            Transform::Normal,
            None,
            Some(src),
            Some(r.size),
            None,
            Kind::Unspecified,
        );
        let win = Rectangle::<i32, Physical>::new(local.to_f64().to_physical(sc).to_i32_round(), r.size.to_f64().to_physical(sc).to_i32_round());
        match self.rounder(renderer, true) {
            Some(p) => out.push(GloveElement::RoundedTexture(crate::cantos::Rounded::picture(el, &p, win, sc, self.camera.s.camera_radius(), crop, self.camera.s.camera_mirror))),
            None => out.push(GloveElement::Texture(el)),
        }
    }

    /// The left button on the bubble: down starts the drag (the window under it gets
    /// nothing), up drops it and keeps the place.
    pub fn camera_button(&mut self, pressed: bool, pos: Point<f64, Logical>) -> bool {
        if pressed {
            let Some(r) = self.camera_rect() else { return false };
            if !r.to_f64().contains(pos) {
                return false;
            }
            self.camera.drag = Some(pos - r.loc.to_f64());
            return true;
        }
        if self.camera.drag.take().is_none() {
            return false;
        }
        let mut s = RecordingSettings::load();
        (s.camera_x, s.camera_y) = (self.camera.s.camera_x, self.camera.s.camera_y);
        s.save();
        true
    }

    /// The mouse moved: carries the bubble while dragged.
    pub fn camera_motion(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(off) = self.camera.drag else { return false };
        let Some(r) = self.camera_rect() else { return false };
        let p = pos - off;
        let r = self.camera_clamp(Rectangle::new((p.x.round() as i32, p.y.round() as i32).into(), r.size));
        (self.camera.s.camera_x, self.camera.s.camera_y) = (Some(r.loc.x), Some(r.loc.y));
        self.dirty = true;
        true
    }

    /// Whether the bubble is being dragged.
    pub fn camera_dragging(&self) -> bool {
        self.camera.drag.is_some()
    }
}
