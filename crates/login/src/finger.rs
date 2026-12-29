//! The finger in the login screen: while a user who has one enrolled is chosen, greetd is
//! already waiting for it (see `greetd::wait_finger`), and the drawing of a fingerprint is in
//! the place of the password. The password can be typed at any moment.

use super::*;
use glove_fingerprint::{draw, finger_name, Retry};
use greetd::{Ask, Said};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

/// The size of the drawing.
pub const SIZE: f32 = 64.0;
/// How long the password waits to show while it is not known whether there is a finger.
const PROBE: Duration = Duration::from_millis(900);

/// The talk with greetd that waits for the finger. Letting it go gives it up.
struct Talk {
    ask: Sender<Ask>,
    said: Receiver<Said>,
    since: Instant,
    /// There is a finger, and the reader waits for it (or is being turned on).
    ready: bool,
}

#[derive(Default)]
pub struct Finger {
    /// Whether this computer has it in the login (glove-login-greetd says so).
    on: bool,
    /// The user it is for (their place in the list).
    user: Option<usize>,
    talk: Option<Talk>,
    /// The thread of the last talk: greetd attends one at a time, the next waits for it.
    last: Option<JoinHandle<()>>,
    /// The person wants the password.
    typing: bool,
    /// The reader got hot and rests for a while.
    resting: bool,
    figure: draw::Figure,
    /// (it is a problem, what to say).
    hint: Option<(bool, String)>,
}

impl Finger {
    pub fn new(on: bool) -> Self {
        Self { on, ..Default::default() }
    }

    /// The drawing goes in the place of the password.
    pub fn showing(&self) -> bool {
        !self.typing && self.talk.as_ref().is_some_and(|t| t.ready)
    }

    /// Not known yet whether there is a finger to wait for (a moment, right after choosing).
    pub fn probing(&self) -> bool {
        !self.typing && self.talk.as_ref().is_some_and(|t| !t.ready && t.since.elapsed() < PROBE)
    }

    /// There is a finger to go back to, from the password.
    pub fn available(&self) -> bool {
        self.typing && self.talk.as_ref().is_some_and(|t| t.ready)
    }

    /// To the password, or back to the finger.
    pub fn type_password(&mut self, typing: bool) {
        self.typing = typing;
        self.figure.touch();
    }

    fn start(&mut self, login: String) {
        let ((ask, ask_rx), (tell, said)) = (channel(), channel());
        let last = self.last.take();
        self.last = Some(std::thread::spawn(move || {
            if let Some(l) = last {
                let _ = l.join();
            }
            greetd::wait_finger(&login, &ask_rx, &tell);
        }));
        self.talk = Some(Talk { ask, said, since: Instant::now(), ready: false });
    }

    /// Takes the talk to give it the password, and what the next one waits for.
    pub fn take(&mut self) -> (Option<Sender<Ask>>, Option<JoinHandle<()>>) {
        (self.talk.take().map(|t| t.ask), self.last.take())
    }
}

/// What came of the finger in this frame.
pub enum News {
    Nothing,
    /// The session starts when this program ends.
    Entered,
    Failed(String),
}

impl Login {
    /// Starts and gives up the wait as the users are chosen, and hears what greetd says.
    pub(crate) fn finger_step(&mut self, ui: &mut Ui) -> News {
        if !self.finger.on || self.pending.is_some() {
            return News::Nothing;
        }
        let user = match self.screen {
            Screen::Password(sel) => sel,
            Screen::List => None,
        };
        if self.finger.user != user {
            self.finger.talk = None;
            self.finger.user = user;
            self.finger.typing = false;
            self.finger.hint = None;
            self.finger.resting = false;
            self.finger.figure = draw::Figure::default();
            if let Some(i) = user {
                self.finger.start(self.users[i].login.clone());
            }
        }
        let mut heard = false;
        while let Some(said) = self.finger.talk.as_ref().and_then(|t| t.said.try_recv().ok()) {
            match said {
                Said::Finger(state) => heard |= self.finger.state(&state),
                Said::NoFinger => {
                    heard = true;
                    let was = self.finger.showing();
                    self.finger.talk = None;
                    self.focus_password = true;
                    if was {
                        self.message = Some(tr!("Use a senha para entrar.").into());
                    }
                }
                Said::Accepted => {
                    heard = true;
                    self.finger.figure.target = 1.0;
                    self.finger.figure.good = true;
                    self.finger.hint = None;
                    let (cmd, env) = self.command();
                    if let Some(t) = &self.finger.talk {
                        let _ = t.ask.send(Ask::Start(cmd, env));
                    }
                }
                Said::Started => return News::Entered,
                Said::Failed(m) => {
                    self.finger.talk = None;
                    return News::Failed(m);
                }
            }
        }
        if heard {
            ui.wake_after(Duration::from_millis(1));
        } else if self.finger.talk.is_some() {
            // Only looks for news: nothing is painted for it.
            ui.wake_after_in(Duration::from_millis(80), Rect::new(0.0, 0.0, 1.0, 1.0));
        }
        // Typing goes to the password, with the first letter.
        if self.finger.showing() || self.finger.probing() {
            if ui.typed().chars().any(|c| !c.is_control()) {
                self.finger.type_password(true);
                self.focus_password = true;
            }
        }
        News::Nothing
    }

    /// The drawing and what to do, with its top at `y`. `light`: over the wallpaper (white).
    pub(crate) fn finger_ui(&mut self, ui: &mut Ui, cx: f32, y: f32, light: bool) {
        let colors = if light {
            draw::Colors { base: rgba(255, 255, 255, 120), ink: rgba(255, 255, 255, 255), behind: None }
        } else {
            draw::Colors { base: rgba(150, 154, 166, 255), ink: ui.theme.accent, behind: None }
        };
        let f = &mut self.finger;
        if let Some(d) = f.figure.paint(ui.c, cx, y + SIZE / 2.0, SIZE, f.showing(), colors) {
            ui.wake_after_in(d, Rect::new(cx - SIZE / 2.0 - 8.0, y - 2.0, SIZE + 16.0, SIZE + 4.0));
        }
        let (bad, t) = f.figure.says().map(|t| (false, t.to_string())).or_else(|| f.hint.clone()).unwrap_or((false, tr!("Encoste o dedo no leitor").into()));
        if light {
            glove_ui::paint::screens::light_text(ui.c, ui.fonts, &t, cx, y + SIZE + 20.0, 13.0, bad, 255);
        } else {
            center_text(ui, &t, cx, y + SIZE + 20.0, 12.0, bad, if bad { rgba(200, 30, 30, 255) } else { rgba(60, 60, 64, 255) });
        }
    }
}

impl Login {
    /// In the password, the way back to the finger: a line of text to click, centered.
    pub(crate) fn finger_link(&mut self, ui: &mut Ui, cx: f32, y: f32, light: bool) {
        let t = tr!("Usar a impressão digital");
        let w = ui.text_width(t, 12.0, false);
        let r = ui.hit(Rect::new(cx - w / 2.0 - 6.0, y - 14.0, w + 12.0, 20.0));
        if light {
            glove_ui::paint::screens::light_text(ui.c, ui.fonts, t, cx, y, 12.0, false, if r.hover { 255 } else { 200 });
        } else {
            let c = if r.hover { darken(ui.theme.accent, 0.2) } else { ui.theme.accent };
            center_text(ui, t, cx, y, 12.0, false, c);
        }
        if r.clicked {
            self.password.clear();
            self.message = None;
            self.finger.type_password(false);
            ui.redraw = true;
        }
    }
}

impl Finger {
    /// A state of the reader (see crates/fingerprint/src/bin). Whether something changed.
    fn state(&mut self, state: &str) -> bool {
        let Some(t) = &mut self.talk else { return false };
        match state.split_once(':').unwrap_or((state, "")) {
            ("waiting", _) => {
                if std::mem::take(&mut self.resting) {
                    self.hint = None;
                    self.figure.touch();
                    return true;
                }
                !std::mem::replace(&mut t.ready, true)
            }
            ("preparing", _) => !std::mem::replace(&mut t.ready, true),
            (what @ ("touch" | "lift"), _) => {
                self.figure.read(what == "touch");
                true
            }
            ("rest", _) => {
                self.hint = Some((false, tr!("O leitor esquentou e está em pausa. Use a senha.").into()));
                !std::mem::replace(&mut self.resting, true)
            }
            ("nomatch", _) => {
                self.figure.wrong();
                self.hint = Some((true, tr!("Este dedo não foi reconhecido. Tente de novo.").into()));
                true
            }
            ("retry", why) => {
                self.figure.touch();
                self.hint = Some((true, Retry::from(why).unwrap_or(Retry::Again).text().into()));
                true
            }
            ("finger", f) => {
                if !self.hint.as_ref().is_some_and(|h| h.0) {
                    self.hint = Some((false, tr!("Encoste este dedo no leitor: {}", finger_name(f))));
                }
                true
            }
            _ => false,
        }
    }
}
