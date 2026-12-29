//! Running a plan: the script as administrator (through `glove_ui::admin`), then the
//! commands of the person; everything that happens comes back by a channel. With
//! `GLOVE_TEST=1` nothing runs: a simulation walks the parts with pauses.

use super::plan::{marker, Part, Plan};
use glove_ui::admin::{apt_progress, run_stream, Credential, Step};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Start(Part),
    Ok(Part),
    Fail(Part),
    /// The apt: fraction 0 to 1 and what it is doing.
    Progress(f32, String),
    Line(String),
    /// The end: Err with the last message of the error.
    Done(Result<(), String>),
}

pub fn start(plan: &Plan, password: Option<Credential>, test: bool) -> Receiver<Event> {
    let (tx, rx) = channel();
    let plan = plan.clone();
    std::thread::spawn(move || {
        let r = if test { simulate(&plan, &tx) } else { real(&plan, password, &tx) };
        let _ = tx.send(Event::Done(r));
    });
    rx
}

fn real(plan: &Plan, password: Option<Credential>, tx: &Sender<Event>) -> Result<(), String> {
    let mut current: Option<Part> = None;
    if plan.needs_admin() {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let file = dir.join(format!("glove-extras-{}.sh", std::process::id()));
        write_private(&file, &plan.script).map_err(|e| e.to_string())?;
        // The script says its shell (sh on the BSD base, where bash is not part of the system).
        let shell = if plan.script.starts_with("#!/bin/sh\n") { "/bin/sh" } else { "/bin/bash" };
        let rx = run_stream(vec![shell.into(), file.to_string_lossy().into_owned()], password);
        let mut result = Err(String::new());
        for step in rx {
            match step {
                Step::Line(l) => {
                    if let Some((p, st)) = marker(&l) {
                        let _ = tx.send(match st {
                            "start" => {
                                current = Some(p);
                                Event::Start(p)
                            }
                            "ok" => Event::Ok(p),
                            _ => Event::Fail(p),
                        });
                    } else if let Some((f, t)) = apt_progress(&l) {
                        let _ = tx.send(Event::Progress(f, t));
                    } else if !l.trim().is_empty() {
                        let _ = tx.send(Event::Line(l));
                    }
                }
                Step::Done(r) => {
                    result = r;
                    break;
                }
            }
        }
        let _ = std::fs::remove_file(&file);
        if let Err(e) = result {
            // A failure before the script said so (the sudo, for instance).
            if let Some(p) = current {
                let _ = tx.send(Event::Fail(p));
            }
            return Err(e);
        }
    }
    if !plan.user.is_empty() {
        let _ = tx.send(Event::Start(Part::Rust));
        for cmd in &plan.user {
            if let Err(e) = run_user(cmd, tx) {
                let _ = tx.send(Event::Fail(Part::Rust));
                return Err(e);
            }
        }
        let _ = tx.send(Event::Ok(Part::Rust));
    }
    if !plan.node.is_empty() {
        let _ = tx.send(Event::Start(Part::Node));
        for cmd in &plan.node {
            if let Err(e) = run_user(cmd, tx) {
                let _ = tx.send(Event::Fail(Part::Node));
                return Err(e);
            }
        }
        let _ = tx.send(Event::Ok(Part::Node));
    }
    Ok(())
}

/// The script readable only by the person (it is run by the administrator right after).
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::remove_file(path);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    f.write_all(text.as_bytes())
}

fn run_user(cmd: &[String], tx: &Sender<Event>) -> Result<(), String> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let (prog, args) = cmd.split_first().ok_or("")?;
    let mut child = Command::new(prog).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{prog}: {e}"))?;
    let err = child.stderr.take().map(|e| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut last = String::new();
            for l in BufReader::new(e).lines().map_while(Result::ok) {
                if !l.trim().is_empty() {
                    last = l.trim().to_string();
                    let _ = tx.send(Event::Line(l));
                }
            }
            last
        })
    });
    if let Some(out) = child.stdout.take() {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = tx.send(Event::Line(l));
        }
    }
    let last = err.and_then(|t| t.join().ok()).unwrap_or_default();
    if child.wait().is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err(last)
    }
}

/// The parts one after the other, with a progress bar, without running anything.
/// `GLOVE_TEST_FAIL=<part>` makes that part fail (to see the error and "Try Again").
fn simulate(plan: &Plan, tx: &Sender<Event>) -> Result<(), String> {
    let fail = std::env::var("GLOVE_TEST_FAIL").unwrap_or_default();
    for p in &plan.parts {
        let _ = tx.send(Event::Start(*p));
        let steps = if *p == Part::Install { 20 } else { 4 };
        for k in 0..steps {
            std::thread::sleep(Duration::from_millis(150));
            if *p == Part::Install {
                let name = plan.packages.get(k * plan.packages.len().max(1) / steps).copied().unwrap_or("");
                let _ = tx.send(Event::Progress(k as f32 / steps as f32, format!("Instalando {name}")));
            } else {
                let _ = tx.send(Event::Line(format!("{} {k}", p.key())));
            }
        }
        if fail == p.key() {
            let _ = tx.send(Event::Fail(*p));
            return Err(format!("E: simulated failure in {}", p.key()));
        }
        let _ = tx.send(Event::Ok(*p));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_simulation_walks_every_part() {
        let plan = Plan { parts: vec![Part::Update, Part::Rust], script: "x".into(), ..Default::default() };
        let ev: Vec<Event> = start(&plan, None, true).into_iter().collect();
        assert_eq!(ev.first(), Some(&Event::Start(Part::Update)));
        assert!(ev.contains(&Event::Ok(Part::Update)) && ev.contains(&Event::Ok(Part::Rust)));
        assert_eq!(ev.last(), Some(&Event::Done(Ok(()))));
    }

    #[test]
    fn a_command_of_the_person_that_fails_says_why() {
        let (tx, rx) = channel();
        assert!(run_user(&["true".into()], &tx).is_ok());
        let e = run_user(&["bash".into(), "-c".into(), "echo first >&2; echo the reason >&2; exit 3".into()], &tx).unwrap_err();
        assert_eq!(e, "the reason");
        drop(tx);
        assert!(rx.into_iter().any(|e| e == Event::Line("first".into())));
    }
}
