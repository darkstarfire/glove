//! The terminals the agent asks for (`terminal/create`): a command run by the editor, its
//! output kept (up to the limit the agent gave, the start cut), shown in the conversation and
//! given back with `terminal/output`. `terminal/wait_for_exit` is answered when it ends.

use super::colorizer::WakeHandle;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub struct Term {
    pub command: String,
    pub cwd: PathBuf,
    child: Child,
    out: Arc<Mutex<Vec<u8>>>,
    truncated: Arc<Mutex<bool>>,
    limit: usize,
    /// The exit code, or the signal (once it ended).
    pub exit: Option<(Option<i32>, Option<String>)>,
    /// The `terminal/wait_for_exit` waiting for it.
    pub waiting: Vec<serde_json::Value>,
}

impl Term {
    pub fn output(&self) -> (String, bool) {
        let o = self.out.lock().unwrap();
        (String::from_utf8_lossy(&o).into_owned(), *self.truncated.lock().unwrap())
    }
}

#[derive(Default)]
pub struct Terms {
    pub all: HashMap<String, Term>,
    next: u64,
}

impl Terms {
    pub fn create(&mut self, command: &str, args: &[String], env: &[(String, String)], cwd: PathBuf, limit: Option<u64>, wake: WakeHandle) -> std::io::Result<String> {
        // A command with no arguments may be a shell line ("cargo test 2>&1").
        let mut cmd = if args.is_empty() && command.contains(' ') {
            let mut c = Command::new("sh");
            c.arg("-c").arg(command);
            c
        } else {
            let mut c = Command::new(command);
            c.args(args);
            c
        };
        let mut child = cmd.envs(env.iter().map(|(k, v)| (k, v))).current_dir(&cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let out = Arc::new(Mutex::new(Vec::new()));
        let truncated = Arc::new(Mutex::new(false));
        let limit = limit.map(|l| l as usize).unwrap_or(1 << 20);
        for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)].into_iter().flatten() {
            let (out, truncated, wake) = (out.clone(), truncated.clone(), wake.clone());
            std::thread::spawn(move || {
                let mut pipe = pipe;
                let mut buf = [0u8; 8192];
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let mut o = out.lock().unwrap();
                    o.extend_from_slice(&buf[..n]);
                    // Over the limit: the start goes (at a char boundary).
                    if o.len() > limit {
                        let mut cut = o.len() - limit;
                        while cut < o.len() && (o[cut] & 0xC0) == 0x80 {
                            cut += 1;
                        }
                        o.drain(..cut);
                        *truncated.lock().unwrap() = true;
                    }
                    drop(o);
                    wake.wake();
                }
                wake.wake();
            });
        }
        self.next += 1;
        let id = format!("term-{}", self.next);
        let line = std::iter::once(command.to_string()).chain(args.iter().cloned()).collect::<Vec<_>>().join(" ");
        self.all.insert(id.clone(), Term { command: line, cwd, child, out, truncated, limit, exit: None, waiting: Vec::new() });
        Ok(id)
    }

    /// The terminals that ended since the last look: (id, the requests waiting for it).
    pub fn reap(&mut self) -> Vec<(String, Vec<serde_json::Value>)> {
        let mut done = Vec::new();
        for (id, t) in &mut self.all {
            if t.exit.is_none() {
                if let Ok(Some(st)) = t.child.try_wait() {
                    use std::os::unix::process::ExitStatusExt;
                    t.exit = Some((st.code(), st.signal().map(|s| format!("SIG{s}"))));
                }
            }
            if t.exit.is_some() && !t.waiting.is_empty() {
                done.push((id.clone(), std::mem::take(&mut t.waiting)));
            }
        }
        done
    }

    pub fn running(&self) -> bool {
        self.all.values().any(|t| t.exit.is_none())
    }

    pub fn kill(&mut self, id: &str) {
        if let Some(t) = self.all.get_mut(id) {
            let _ = t.child.kill();
        }
    }

    pub fn release(&mut self, id: &str) {
        if let Some(mut t) = self.all.remove(id) {
            let _ = t.child.kill();
            let _ = t.child.wait();
        }
    }

    pub fn limit(&self, id: &str) -> usize {
        self.all.get(id).map(|t| t.limit).unwrap_or(0)
    }
}

impl Drop for Terms {
    fn drop(&mut self) {
        for t in self.all.values_mut() {
            let _ = t.child.kill();
        }
    }
}

/// The `exitStatus` of the ACP.
pub fn exit_status(e: &(Option<i32>, Option<String>)) -> serde_json::Value {
    serde_json::json!({ "exitCode": e.0, "signal": e.1 })
}
