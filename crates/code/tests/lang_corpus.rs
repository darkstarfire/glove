//! The corpus of the languages (task 1.2 of code-03): for each folder of `tests/corpus/`, the
//! real language server is started as the Glove Code starts it, the file is opened and the
//! checks of its `expect.json` are made at the marks of the text (`⟨name⟩`, taken out before
//! the server sees the text): the completion has an item, a problem starts at the mark, Go to
//! Definition goes to a line, the hover says something. A language whose server is not
//! installed is skipped (and said).
//!
//! The servers take seconds to start, so it runs only when asked:
//! `cargo test --release -p glove-code --test lang_corpus -- --ignored --nocapture`
//! (`XDG_DATA_HOME` says where the servers installed by the Glove Code are).

use glove_code::core::colorizer::Waker;
use glove_code::core::lsp::{Client, Event};
use glove_code::core::servers;
use ropey::Rope;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &q);
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

/// The text without the marks, and where each mark was (in chars).
fn take_marks(text: &str) -> (String, HashMap<String, usize>) {
    let mut out = String::new();
    let mut marks = HashMap::new();
    let mut chars = 0;
    let mut rest = text;
    while let Some(i) = rest.find('⟨') {
        out.push_str(&rest[..i]);
        chars += rest[..i].chars().count();
        let after = &rest[i + '⟨'.len_utf8()..];
        let j = after.find('⟩').expect("mark without its end");
        marks.insert(after[..j].to_string(), chars);
        rest = &after[j + '⟩'.len_utf8()..];
    }
    out.push_str(rest);
    (out, marks)
}

thread_local! {
    /// The last problems of the file, whatever the wait that saw them come.
    static DIAGS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Polls the server until `done` says it has what it waits for, or the time is over.
fn wait<T>(c: &mut Client, secs: u64, mut done: impl FnMut(Event) -> Option<T>) -> Option<T> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        // The whole batch is seen (a problem can come after the answer waited for).
        let mut got = None;
        for e in c.poll() {
            if let Event::Diagnostics { items, .. } = &e {
                DIAGS.with(|d| *d.borrow_mut() = items.iter().map(|x| x.start.0).collect());
            }
            if got.is_none() {
                got = done(e);
            }
        }
        if got.is_some() {
            return got;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    None
}

/// One language: the failures (empty: all checks passed), or None when its server is missing.
fn run_language(dir: &Path) -> Option<Vec<String>> {
    let expect: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("expect.json")).unwrap()).unwrap();
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let spec = servers::by_id(expect["server"].as_str().unwrap()).unwrap();
    if !servers::installed(spec) {
        eprintln!("{name}: sem o servidor {} (pulado)", spec.name);
        return None;
    }
    let root = std::env::temp_dir().join(format!("gcode-corpus-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(dir, &root);
    let file = root.join(expect["file"].as_str().unwrap());
    let (text, marks) = take_marks(&std::fs::read_to_string(&file).unwrap());
    std::fs::write(&file, &text).unwrap();
    let launch = servers::launch(spec, &root)?;
    let w = Waker::new().unwrap();
    let mut c = Client::start(&launch.program, &launch.args, &root, &launch.env, launch.init, launch.settings, w.handle()).unwrap();
    let rope = Rope::from_str(&text);
    c.did_open(&file, expect["language_id"].as_str().unwrap(), &rope);
    let started = Instant::now();
    DIAGS.with(|d| d.borrow_mut().clear());
    let mut fails = Vec::new();
    let line_of = |ch: usize| rope.char_to_line(ch) as u32;
    for check in expect["checks"].as_array().unwrap() {
        if let Some(m) = check["complete"].as_str() {
            let want = check["has"].as_str().unwrap();
            let at = marks[m];
            // A server still loading answers with nothing: asked again for a while.
            let mut got = false;
            let mut last = Vec::new();
            let start = Instant::now();
            while !got && start.elapsed() < Duration::from_secs(60) {
                let id = c.completion(&file, at, None);
                if let Some(items) = wait(&mut c, 10, |e| match e {
                    Event::Completions { id: i, items, .. } if i == id => Some(items),
                    _ => None,
                }) {
                    got = items.iter().any(|it| it.label == want || it.filter == want || it.label.starts_with(want));
                    last = items.iter().take(8).map(|it| it.label.clone()).collect();
                }
                if !got {
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            if !got {
                fails.push(format!("{name}: o completar em {m} não tem {want} ({last:?})"));
            }
        } else if let Some(m) = check["diagnostic"].as_str() {
            let line = line_of(marks[m]);
            let start = Instant::now();
            let mut found = false;
            while !found && start.elapsed() < Duration::from_secs(90) {
                wait(&mut c, 1, |_| None::<()>);
                found = DIAGS.with(|d| d.borrow().contains(&line));
            }
            if !found {
                fails.push(format!("{name}: nenhum problema na linha {} ({m})", line + 1));
            }
        } else if let Some(m) = check["definition"].as_str() {
            let want = check["line"].as_u64().unwrap() as u32;
            let mut ok = false;
            let start = Instant::now();
            while !ok && start.elapsed() < Duration::from_secs(60) {
                let id = c.locations("textDocument/definition", &file, marks[m]);
                let got = wait(&mut c, 10, |e| match e {
                    Event::Locations { id: i, items } if i == id => Some(items),
                    _ => None,
                });
                ok = got.is_some_and(|l| l.iter().any(|x| x.start.0 == want));
                if !ok {
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            if !ok {
                fails.push(format!("{name}: a definição em {m} não vai para a linha {}", want + 1));
            }
        } else if let Some(m) = check["hover"].as_str() {
            let want = check["has"].as_str().unwrap();
            let mut ok = false;
            let start = Instant::now();
            while !ok && start.elapsed() < Duration::from_secs(60) {
                let id = c.hover(&file, marks[m]);
                let got = wait(&mut c, 10, |e| match e {
                    Event::Hover { id: i, text } if i == id => Some(text),
                    _ => None,
                });
                ok = got.is_some_and(|t| t.contains(want));
                if !ok {
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            if !ok {
                fails.push(format!("{name}: o hover em {m} não diz {want}"));
            }
        }
    }
    eprintln!("{name}: {} em {:.1} s", if fails.is_empty() { "ok" } else { "com falhas" }, started.elapsed().as_secs_f32());
    c.shutdown();
    drop(c);
    let _ = std::fs::remove_dir_all(&root);
    Some(fails)
}

#[test]
#[ignore]
fn every_language_of_the_corpus_with_its_real_server() {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(here()).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("expect.json").is_file()).collect();
    dirs.sort();
    let mut fails = Vec::new();
    let mut ran = 0;
    for d in &dirs {
        if let Some(f) = run_language(d) {
            ran += 1;
            fails.extend(f);
        }
    }
    eprintln!("{ran} de {} linguagens com o servidor", dirs.len());
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

#[test]
fn the_marks_are_taken_out_of_the_text() {
    let (t, m) = take_marks("ab⟨x⟩cd\né⟨y⟩");
    assert_eq!(t, "abcd\né");
    assert_eq!((m["x"], m["y"]), (2, 6));
}
