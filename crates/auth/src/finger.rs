//! A polkit request, by a finger or by the password. polkit's own helper runs its PAM service
//! (/etc/pam.d/polkit-1), where `pam_glove.so` asks `glove-auth-method:STATE` while it waits for
//! the finger. This only says what the person wants: who decides is the helper, as root.

use super::HELPERS;
use glove_config::tr;
use glove_fingerprint::{draw, finger_name, Retry};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

/// What the helper says.
#[derive(Debug, PartialEq)]
pub enum Said {
    /// A state of the reader (see crates/fingerprint/src/bin).
    Finger(String),
    /// Only the password from here on.
    NoFinger,
    Right,
    Wrong,
    Failed(String),
}

/// What to answer to a line of the helper.
#[derive(Debug, PartialEq)]
enum Line<'a> {
    Method(&'a str),
    Password,
    Right,
    Wrong,
    Other,
}

fn line(l: &str) -> Line<'_> {
    if let Some(q) = l.strip_prefix("PAM_PROMPT_ECHO_ON") {
        return q.trim().strip_prefix("glove-auth-method:").map_or(Line::Password, Line::Method);
    }
    match l {
        "SUCCESS" => Line::Right,
        "FAILURE" => Line::Wrong,
        _ if l.starts_with("PAM_PROMPT_ECHO_OFF") => Line::Password,
        _ => Line::Other,
    }
}

/// Talks with the helper until the request is granted or `asks` (the passwords typed) is let
/// go. Each wrong password starts the helper again. `finger`: whether a finger serves.
pub fn talk(user: &str, cookie: &str, mut finger: bool, asks: &Receiver<String>, tell: &Sender<Said>) {
    loop {
        match once(user, cookie, &mut finger, asks, tell) {
            Ok(Some(true)) => {
                let _ = tell.send(Said::Right);
                return;
            }
            Ok(Some(false)) => {
                if tell.send(Said::Wrong).is_err() {
                    return;
                }
            }
            Ok(None) => return,
            Err(e) => {
                let _ = tell.send(Said::Failed(e));
                return;
            }
        }
    }
}

/// One run of the helper. None: the window closed.
fn once(user: &str, cookie: &str, finger: &mut bool, asks: &Receiver<String>, tell: &Sender<Said>) -> Result<Option<bool>, String> {
    let helper = HELPERS.iter().find(|h| std::path::Path::new(h).exists()).ok_or_else(|| tr!("O ajudante do polkit (polkit-agent-helper-1) não está instalado.").to_string())?;
    let mut c = Command::new(helper).arg(user).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut input = c.stdin.take().ok_or("stdin")?;
    let out = BufReader::new(c.stdout.take().ok_or("stdout")?);
    let r = (|| {
        // The cookie goes in the input (never in the command line, which others see).
        writeln!(input, "{cookie}").map_err(|e| e.to_string())?;
        let mut held: Option<String> = None;
        for l in out.lines() {
            let l = l.map_err(|e| e.to_string())?;
            let answer = match line(&l) {
                Line::Right => return Ok(Some(true)),
                Line::Wrong => return Ok(Some(false)),
                Line::Other => continue,
                Line::Method(state) => {
                    if held.is_none() {
                        held = match asks.try_recv() {
                            Ok(p) => Some(p),
                            Err(TryRecvError::Empty) => None,
                            Err(TryRecvError::Disconnected) => return Ok(None),
                        };
                    }
                    if held.is_none() && *finger {
                        let _ = tell.send(Said::Finger(state.to_string()));
                        "fingerprint".to_string()
                    } else {
                        "password".to_string()
                    }
                }
                Line::Password => match held.take() {
                    Some(p) => p,
                    None => {
                        // The module gave up on the finger (or never had one).
                        *finger = false;
                        let _ = tell.send(Said::NoFinger);
                        match asks.recv() {
                            Ok(p) => p,
                            Err(_) => return Ok(None),
                        }
                    }
                },
            };
            writeln!(input, "{answer}").map_err(|e| e.to_string())?;
        }
        Ok(Some(false))
    })();
    // Without its input the helper ends, and the reader goes free.
    drop(input);
    let _ = c.wait();
    r
}

/// The finger in the window.
#[derive(Default)]
pub struct Finger {
    /// There is a finger, and the reader waits for it (or is being turned on).
    ready: bool,
    /// It is known whether there is a finger.
    pub known: bool,
    /// The person wants the password.
    pub typing: bool,
    resting: bool,
    pub figure: draw::Figure,
    /// (it is a problem, what to say).
    pub hint: Option<(bool, String)>,
}

impl Finger {
    /// `possible`: whether a finger serves for this request.
    pub fn new(possible: bool) -> Self {
        Self { known: !possible, ..Default::default() }
    }

    pub fn showing(&self) -> bool {
        self.ready && !self.typing
    }

    /// There is a finger to go back to, from the password.
    pub fn available(&self) -> bool {
        self.ready && self.typing
    }

    pub fn type_password(&mut self, typing: bool) {
        self.typing = typing;
        self.figure.touch();
    }

    /// Only the password from here on. Whether the drawing was in sight.
    pub fn gone(&mut self) -> bool {
        let was = self.showing();
        self.known = true;
        self.ready = false;
        was
    }

    pub fn state(&mut self, state: &str) {
        match state.split_once(':').unwrap_or((state, "")) {
            ("preparing", _) => (self.ready, self.known) = (true, true),
            ("touch", _) => self.figure.read(true),
            ("lift", _) => self.figure.read(false),
            ("waiting", _) => {
                (self.ready, self.known) = (true, true);
                if std::mem::take(&mut self.resting) {
                    self.hint = None;
                    self.figure.touch();
                }
            }
            ("rest", _) => {
                self.resting = true;
                self.hint = Some((false, tr!("O leitor esquentou e está em pausa. Use a senha.").into()));
            }
            ("nomatch", _) => {
                self.figure.wrong();
                self.hint = Some((true, tr!("Este dedo não foi reconhecido. Tente de novo.").into()));
            }
            ("retry", why) => {
                self.figure.touch();
                self.hint = Some((true, Retry::from(why).unwrap_or(Retry::Again).text().into()));
            }
            ("finger", f) if !self.hint.as_ref().is_some_and(|h| h.0) => {
                self.hint = Some((false, tr!("Encoste este dedo no leitor: {}", finger_name(f))));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_question_of_the_module_is_answered_without_the_password() {
        assert_eq!(line("PAM_PROMPT_ECHO_ON glove-auth-method:waiting"), Line::Method("waiting"));
        assert_eq!(line("PAM_PROMPT_ECHO_ON glove-auth-method:retry:center"), Line::Method("retry:center"));
        assert_eq!(line("PAM_PROMPT_ECHO_OFF Password: "), Line::Password);
        assert_eq!(line("PAM_PROMPT_ECHO_ON Code:"), Line::Password);
        assert_eq!(line("SUCCESS"), Line::Right);
        assert_eq!(line("FAILURE"), Line::Wrong);
        assert_eq!(line("PAM_TEXT_INFO SUCCESS"), Line::Other);
    }

    #[test]
    fn the_drawing_shows_only_with_a_reader_waiting() {
        let mut f = Finger::default();
        f.state("start");
        assert!(!f.showing());
        f.state("waiting");
        assert!(f.showing());
        f.type_password(true);
        assert!(!f.showing() && f.available());
        f.type_password(false);
        assert!(f.gone() && !f.showing() && !f.available());
    }
}
