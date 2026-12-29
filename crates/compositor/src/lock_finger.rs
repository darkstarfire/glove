//! The finger in the lock screen: Glove itself asks fprintd (it is who has the power to
//! unlock), with the drawing of a fingerprint in the place of the password. The password
//! goes on working at any moment, through PAM, and both are heard at the same time.

use super::*;
use glove_fingerprint::{draw, finger_name, status, Event, Running, Session};
use glove_paint::{
    chrome::{gpu_canvas, wrap_lines, LOCK_H, LOCK_SHADOW, LOCK_W},
    draw::{darken, rgba, rrect, solid, Canvas, ShadowSpec},
    font::Fonts,
    screens::{light_text, round_photo, LOCK_MODERN_W},
    theme::Theme,
};

/// Fingers not recognized before only the password unlocks.
const TRIES: u32 = 5;
/// The size of the drawing.
const SIZE: f32 = 62.0;
/// Heights of the Modern lock with the finger, and of its button (centered).
const MODERN_H: f32 = 240.0;
const BUTTON: (f32, f32) = (206.0, 26.0);

/// What can be clicked in the lock screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LockHit {
    Unlock,
    UsePassword,
    UseFinger,
}

pub struct LockFinger {
    /// The wait in fprintd; letting it go frees the reader.
    running: Option<Running>,
    /// Counts the waits: what an old one still says does not matter.
    turn: u32,
    ready: bool,
    /// The person wants the password.
    typing: bool,
    figure: draw::Figure,
    hint: Option<(bool, String)>,
    /// The reader got hot and rests for a while.
    resting: bool,
    wrong: u32,
    fails: u32,
    /// When the drawing wants the next frame.
    next: Option<Instant>,
}

impl LockFinger {
    pub fn showing(&self) -> bool {
        self.ready && !self.typing
    }
}

enum Said {
    /// The account has fingers enrolled.
    Enrolled,
    Event(u32, Event),
}

type Tell = smithay::reexports::calloop::channel::Sender<Said>;

impl Lock {
    pub fn finger_showing(&self) -> bool {
        self.finger.as_ref().is_some_and(LockFinger::showing)
    }

    /// The password is on the screen and the finger can come back.
    fn finger_waiting_aside(&self) -> bool {
        !self.busy && self.message.is_none() && self.finger.as_ref().is_some_and(|f| f.ready && f.typing)
    }

    /// To the password (or back to the finger).
    pub fn finger_typing(&mut self, typing: bool) {
        if let Some(f) = &mut self.finger {
            f.typing = typing;
            f.next = Some(Instant::now());
            f.figure.touch();
            self.key = None;
        }
    }

    /// How long until the drawing wants another frame.
    pub fn finger_wake(&self) -> Option<Duration> {
        let f = self.finger.as_ref().filter(|f| f.showing())?;
        Some(f.next?.saturating_duration_since(Instant::now()).max(Duration::from_millis(16)))
    }

    /// The picture with the finger, when it changed.
    pub fn finger_paint(&mut self, fonts: &Fonts, theme: &Theme, sc: f32) {
        let Some(f) = self.finger.as_mut().filter(|f| f.showing()) else { return };
        let hint = f.figure.says().map(|t| (false, t.to_string())).or_else(|| f.hint.clone());
        let key = (usize::MAX, hint.as_ref().map(|h| h.1.clone()), false, false, self.pressed.is_some(), sc.to_bits() as i32, 0);
        let due = f.next.is_some_and(|t| t <= Instant::now());
        if !due && self.key.as_ref() == Some(&key) {
            return;
        }
        let (bad, hint) = hint.unwrap_or((false, tr!("Encoste o dedo no leitor").into()));
        let pressed = self.pressed.is_some();
        let (c, next) = if self.modern {
            modern(fonts, &self.login, &self.name, self.photo.as_ref(), &mut f.figure, &hint, bad, pressed, sc)
        } else {
            classic(fonts, theme, &self.name, &mut f.figure, &hint, bad, pressed, sc)
        };
        f.next = next.map(|d| Instant::now() + d);
        self.tex = c.map(to_tex);
        self.key = Some(key);
    }

    /// The way back to the finger, painted over the password (where the message goes).
    pub fn finger_link(&self, fonts: &Fonts, theme: &Theme, c: &mut Canvas) {
        if !self.finger_waiting_aside() {
            return;
        }
        let t = tr!("Usar a impressão digital");
        if self.modern {
            light_text(c, fonts, t, LOCK_MODERN_W / 2.0, 170.0, 12.0, false, 215);
        } else {
            fonts.draw(c, t, LOCK_SHADOW + 112.0, LOCK_SHADOW + 146.0, 11.0, false, theme.accent);
        }
    }

    /// What is under the point, relative to the corner of the panel.
    pub fn hit(&self, x: f32, y: f32) -> Option<LockHit> {
        let inside = |(rx, ry, rw, rh): (f32, f32, f32, f32)| x >= rx && x < rx + rw && y >= ry && y < ry + rh;
        let classic_button = inside(chrome::lock_button_rect());
        if self.finger_showing() {
            let on = if self.modern { inside((LOCK_MODERN_W / 2.0 - 70.0, BUTTON.0, 140.0, BUTTON.1)) } else { classic_button };
            return on.then_some(LockHit::UsePassword);
        }
        let link = if self.modern { (LOCK_MODERN_W / 2.0 - 90.0, 154.0, 180.0, 24.0) } else { (106.0, 132.0, 170.0, 20.0) };
        if self.finger_waiting_aside() && inside(link) {
            return Some(LockHit::UseFinger);
        }
        // The Modern lock has no button (Enter unlocks, as on the Mac).
        (!self.modern && classic_button).then_some(LockHit::Unlock)
    }
}

impl Glove {
    /// Right after locking: looks for the fingers of the account (fprintd may take a moment
    /// to start; the password is on the screen meanwhile).
    pub fn finger_look(&mut self) {
        let Some(tell) = self.finger_channel() else { return };
        std::thread::spawn(move || {
            if !status().1.is_empty() {
                let _ = tell.send(Said::Enrolled);
            }
        });
    }

    /// A channel to hear the reader in, for this lock only: a finger that was recognized in
    /// one lock never opens another.
    fn finger_channel(&mut self) -> Option<Tell> {
        let lock = self.lock.as_ref()?.since;
        let (tx, rx) = channel::<Said>();
        self.loop_handle
            .insert_source(rx, move |ev, _, data| {
                if let ChannelEvent::Msg(said) = ev {
                    if data.state.lock.as_ref().is_some_and(|l| l.since == lock) {
                        data.state.finger_said(said);
                    }
                }
            })
            .ok()?;
        Some(tx)
    }

    /// Waits for a finger (again).
    fn finger_listen(&mut self) {
        let Some(tell) = self.finger_channel() else { return };
        let Some(f) = self.lock.as_mut().and_then(|l| l.finger.as_mut()) else { return };
        f.turn += 1;
        let turn = f.turn;
        f.running = Some(Session::verify_with("", move |e| drop(tell.send(Said::Event(turn, e)))));
    }

    /// The computer goes to sleep: the reader is left alone. Back: waits for the finger again.
    pub fn finger_sleep(&mut self, going: bool) {
        let Some(f) = self.lock.as_mut().and_then(|l| l.finger.as_mut()) else { return };
        if going {
            f.running = None;
            f.turn += 1;
        } else if f.wrong < TRIES {
            f.fails = 0;
            self.finger_listen();
        }
    }

    fn finger_said(&mut self, said: Said) {
        self.dirty = true;
        let Some(l) = &mut self.lock else { return };
        let (turn, event) = match said {
            Said::Enrolled => {
                // The finger comes first, even while the reader is being turned on.
                l.key = None;
                l.finger = Some(LockFinger { running: None, turn: 0, ready: true, typing: !l.password.is_empty(), figure: Default::default(), hint: None, resting: false, wrong: 0, fails: 0, next: None });
                return self.finger_listen();
            }
            Said::Event(t, e) => (t, e),
        };
        let Some(f) = l.finger.as_mut().filter(|f| f.turn == turn) else { return };
        f.next = Some(Instant::now());
        match event {
            Event::Ready(_) => {
                f.ready = true;
                f.fails = 0;
                f.hint = f.hint.take().filter(|_| !std::mem::take(&mut f.resting));
                // Something was typed while the reader got ready: it stays in the password.
                f.typing |= !l.password.is_empty() || l.busy;
                l.key = None;
            }
            Event::Rest => {
                f.resting = true;
                f.hint = Some((false, tr!("O leitor esquentou e está em pausa. Use a senha.").into()));
            }
            Event::Finger(name) => {
                if !f.hint.as_ref().is_some_and(|h| h.0) {
                    f.hint = Some((false, tr!("Encoste este dedo no leitor: {}", finger_name(&name))));
                }
            }
            Event::Touch(on) => f.figure.read(on),
            Event::Retry(r) => {
                f.figure.touch();
                f.hint = Some((true, r.text().into()));
            }
            Event::NoMatch => {
                f.wrong += 1;
                tracing::info!("digital não reconhecida ({} de {TRIES})", f.wrong);
                f.figure.wrong();
                f.hint = Some((true, tr!("Este dedo não foi reconhecido. Tente de novo.").into()));
                if f.wrong >= TRIES {
                    f.running = None;
                    f.turn += 1;
                    f.ready = false;
                    l.message = Some(tr!("Use a senha para desbloquear.").into());
                    l.key = None;
                }
            }
            Event::Done => {
                tracing::info!("digital reconhecida");
                self.note_input();
                self.unlock();
            }
            Event::Failed(why) => {
                // The reader went away, is busy in another program, or the computer just woke
                // up: the password, and another try soon (less and less often).
                tracing::info!("digital: {why}");
                f.running = None;
                f.ready = false;
                f.hint = None;
                l.key = None;
                let wait = Duration::from_secs(2u64 << f.fails.min(4));
                f.fails += 1;
                let (lock, turn) = (l.since, f.turn);
                self.loop_handle
                    .insert_source(Timer::from_duration(wait), move |_, _, data| {
                        let st = &mut data.state;
                        let same = st.lock.as_ref().is_some_and(|l| l.since == lock && l.finger.as_ref().is_some_and(|f| f.turn == turn));
                        if same {
                            st.finger_listen();
                        }
                        TimeoutAction::Drop
                    })
                    .ok();
            }
            Event::Stage => {}
        }
    }
}

/// The Modern lock with the finger: the photo, the name, the drawing, what to do and the
/// button of the password.
#[allow(clippy::too_many_arguments)]
fn modern(fonts: &Fonts, login: &str, name: &str, photo: Option<&glove_paint::Pixmap>, figure: &mut draw::Figure, hint: &str, bad: bool, pressed: bool, sc: f32) -> (Option<Canvas>, Option<Duration>) {
    let Some(mut c) = gpu_canvas(LOCK_MODERN_W, MODERN_H, sc) else { return (None, None) };
    let cx = LOCK_MODERN_W / 2.0;
    round_photo(&mut c, photo, Some(login), cx - 38.0, 0.0, 76.0);
    light_text(&mut c, fonts, name, cx, 102.0, 15.0, true, 255);
    let colors = draw::Colors { base: rgba(255, 255, 255, 130), ink: rgba(255, 255, 255, 255), behind: None };
    let next = figure.paint(&mut c, cx, 114.0 + SIZE / 2.0, SIZE, true, colors);
    light_text(&mut c, fonts, hint, cx, 195.0, 12.0, bad, 255);
    let t = tr!("Usar a senha");
    let w = fonts.measure(t, 12.0, false) + 28.0;
    let (y, h) = BUTTON;
    c.fill(rrect(cx - w / 2.0, y, w, h, h / 2.0), &solid(rgba(255, 255, 255, if pressed { 110 } else { 60 })));
    light_text(&mut c, fonts, t, cx, y + 17.0, 12.0, false, 255);
    (Some(c), next)
}

/// The panel of the classic lock (see `chrome::lock_panel`) with the finger in the place of
/// the password.
#[allow(clippy::too_many_arguments)]
fn classic(fonts: &Fonts, theme: &Theme, name: &str, figure: &mut draw::Figure, hint: &str, bad: bool, pressed: bool, sc: f32) -> (Option<Canvas>, Option<Duration>) {
    let (w, h, m) = (LOCK_W, LOCK_H, LOCK_SHADOW);
    let Some(mut c) = gpu_canvas(w + 2.0 * m, h + 2.0 * m, sc) else { return (None, None) };
    if let Some(sh) = Canvas::shadow_gpu(-m, -m, w + 2.0 * m, h + 2.0 * m, w, h, &ShadowSpec { blur: 16.0, offset_y: 6.0, radius: 8.0, alpha: 0.5 }, sc) {
        c.draw_canvas(&sh, 0.0, 0.0);
    }
    let modern = glove_paint::theme::system_modern(theme);
    let shape = || rrect(m, m, w, h, if modern { 12.0 } else { 8.0 });
    c.fill(shape(), &solid(theme.body_b));
    if modern {
        chrome::user_picture_modern(&mut c, m + 20.0, m + 22.0, 76.0, theme.dark);
    } else {
        c.pinstripes(m, m + 8.0, w, h - 16.0, theme.body_a, theme.body_b);
        chrome::user_picture(&mut c, m + 20.0, m + 22.0, 76.0, theme.accent);
    }
    c.stroke(shape(), &solid(if modern && theme.dark { rgba(255, 255, 255, 40) } else { rgba(0, 0, 0, 90) }), 1.0 / sc);
    let (ink, dim) = if modern { (theme.text, theme.text_dim) } else { (rgba(20, 20, 20, 255), rgba(50, 50, 50, 255)) };
    fonts.draw(&mut c, name, m + 112.0, m + 40.0, 15.0, true, ink);
    fonts.draw(&mut c, tr!("Esta tela está bloqueada."), m + 112.0, m + 62.0, 11.0, false, dim);
    let base = if modern && theme.dark { rgba(120, 122, 132, 255) } else { rgba(150, 154, 166, 255) };
    let next = figure.paint(&mut c, m + 112.0 + SIZE * 0.42, m + 78.0 + SIZE / 2.0, SIZE, true, draw::Colors { base, ink: theme.accent, behind: None });
    let color = if bad { rgba(200, 30, 30, 255) } else { ink };
    for (i, l) in wrap_lines(fonts, hint, 12.0, bad, 170.0).iter().take(3).enumerate() {
        fonts.draw(&mut c, l, m + 180.0, m + 102.0 + i as f32 * 16.0, 12.0, bad, color);
    }
    let (bx, by, bw, bh) = chrome::lock_button_rect();
    let t = tr!("Usar a senha");
    let tw = fonts.measure(t, 13.0, false);
    let face = if modern && theme.dark { theme.control_bg } else { rgba(236, 236, 240, 255) };
    let face = if pressed { darken(face, 0.2) } else { face };
    if modern {
        c.fill(rrect(m + bx, m + by, bw, bh, 6.0), &solid(face));
        c.stroke(rrect(m + bx + 0.5, m + by + 0.5, bw - 1.0, bh - 1.0, 6.0), &solid(theme.control_border), 1.0);
    } else {
        glove_paint::draw::gel_rect(&mut c, m + bx, m + by, bw, bh, bh / 2.0, face);
    }
    fonts.draw(&mut c, t, m + bx + (bw - tw) / 2.0, m + by + 15.5, 13.0, false, ink);
    (Some(c), next)
}
