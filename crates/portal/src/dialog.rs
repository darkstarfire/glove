//! The dialogs of the portal: `glove-chooser` in a process of its own. The answer is waited
//! for without holding the thread that serves D-Bus: with a dialog open, the other calls
//! (another dialog, the end of a session) go on being answered.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

/// A dialog on the screen.
pub struct Dialog {
    closer: Closer,
    answer: async_channel::Receiver<Option<String>>,
}

/// Closes the dialog from another place (the app gave up, or its session ended).
#[derive(Clone)]
pub struct Closer(Arc<Mutex<Option<Child>>>);

impl Closer {
    pub fn close(&self) {
        if let Some(c) = self.0.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            let _ = c.kill();
        }
    }
}

impl Dialog {
    /// Opens the window. `None` when the program does not start.
    pub fn open(mut cmd: Command) -> Option<Self> {
        let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().ok()?;
        let mut out = child.stdout.take()?;
        let closer = Closer(Arc::new(Mutex::new(Some(child))));
        let (tx, answer) = async_channel::bounded(1);
        let shared = closer.clone();
        std::thread::spawn(move || {
            let mut text = String::new();
            let read = out.read_to_string(&mut text).is_ok();
            // The output ended, so the program did: from here on there is nothing to close.
            let child = shared.0.lock().unwrap_or_else(PoisonError::into_inner).take();
            let chose = child.is_some_and(|mut c| c.wait().is_ok_and(|s| s.success()));
            let text = text.trim_end_matches('\n').to_string();
            let _ = tx.send_blocking((read && chose && !text.is_empty()).then_some(text));
        });
        Some(Self { closer, answer })
    }

    pub fn closer(&self) -> Closer {
        self.closer.clone()
    }

    /// What was chosen; `None` = cancelled, or the dialog was closed.
    pub async fn answer(self) -> Option<String> {
        self.answer.recv().await.ok().flatten()
    }
}
