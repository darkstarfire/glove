//! The Claude Code itself through its ACP adapter, on the Java corpus (code-05 7.1, proposal):
//! "adicione um endpoint GET /ping que responde pong" changes the project; the review accepts
//! only the hunks of the controller and refuses the rest; on the disk stays only that, and the
//! project compiles.
//!
//! Ignored by default (it needs the login of the Claude Code and spends the plan's use):
//!   GLOVE_ACP_ADAPTER=…/claude-agent-acp [GLOVE_ACP_HOME=$HOME] [GLOVE_ACP_MODEL=haiku] \
//!   GLOVE_JAVA_CORPUS=~/.cache/glove/java-corpus \
//!   cargo test --release -p glove-code --test claude_real -- --ignored --nocapture
//! (tools/java-corpus.sh --only-get downloads the corpus.)

use glove_code::core::acp::{Agent, Event};
use glove_code::core::agentlog::Log;
use glove_code::core::colorizer::Waker;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn java_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && !p.ends_with("target") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            java_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "java") {
            out.push(p);
        }
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != ".git" && n != "target") {
                copy_dir(&p, &q);
            }
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

#[test]
#[ignore]
fn claude_adds_a_ping_endpoint_and_the_review_keeps_only_the_controller() {
    let Some(adapter) = std::env::var_os("GLOVE_ACP_ADAPTER").map(PathBuf::from) else {
        eprintln!("GLOVE_ACP_ADAPTER is not set: skipped");
        return;
    };
    let corpus = std::env::var_os("GLOVE_JAVA_CORPUS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/glove/java-corpus"));
    let src = corpus.join("gs-rest-service/complete");
    assert!(src.join("pom.xml").is_file(), "no corpus at {} (tools/java-corpus.sh --only-get)", src.display());
    let dir = std::env::temp_dir().join(format!("glove-claude-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);

    // What the files were (the base of the review).
    let mut files = Vec::new();
    java_files(&dir, &mut files);
    let before: HashMap<PathBuf, String> = files.iter().map(|p| (p.clone(), std::fs::read_to_string(p).unwrap())).collect();

    let mut env = vec![];
    if let Some(h) = std::env::var_os("GLOVE_ACP_HOME") {
        env.push(("HOME".to_string(), h.to_string_lossy().into_owned()));
    }
    let w = Waker::new().unwrap();
    let mut a = Agent::start(&adapter, &[], &env, &dir, w.handle()).expect("the adapter starts");
    a.new_session(&dir, json!([]));
    let mut session = None;
    let mut ended = false;
    let mut asked = false;
    let start = Instant::now();
    while !ended && start.elapsed() < Duration::from_secs(400) {
        for e in a.poll() {
            match e {
                Event::Session { id, config, .. } => {
                    // The mode that edits without asking (the review comes after); a small model.
                    a.set_mode(&id, "acceptEdits");
                    let model = std::env::var("GLOVE_ACP_MODEL").unwrap_or_else(|_| "haiku".into());
                    if config.iter().any(|o| o.id == "model" && o.choices.iter().any(|c| c.0 == model)) {
                        a.set_config(&id, "model", json!(model));
                    }
                    session = Some(id);
                }
                Event::Permission { id, options, .. } => {
                    let o = options.iter().find(|o| o.kind.starts_with("allow")).map(|o| o.id.clone());
                    a.permit(&id, o.as_deref());
                }
                Event::TurnEnded { stop, .. } => {
                    eprintln!("turn ended: {stop}");
                    ended = true;
                }
                Event::Failed { what, message, .. } => panic!("{what}: {message}"),
                Event::Exited { log } => panic!("the adapter stopped: {log:?}"),
                _ => {}
            }
        }
        if let (Some(s), false) = (&session, asked) {
            asked = true;
            a.prompt(
                s,
                vec![json!({ "type": "text", "text": "Adicione um endpoint GET /ping que responde pong no controller deste projeto, e um teste dele em src/test. Edite os arquivos direto, sem rodar comandos (nem mvn), e sem explicar." })],
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(ended, "the turn did not end in time");

    // The review: what the agent changed, file by file.
    let mut log = Log::default();
    let mut now_files = Vec::new();
    java_files(&dir, &mut now_files);
    for p in &now_files {
        let now = std::fs::read_to_string(p).unwrap();
        match before.get(p) {
            Some(b) if *b != now => log.track(p, Some(b), true),
            None => log.track(p, None, true),
            _ => {}
        }
    }
    assert!(!log.files.is_empty(), "the agent changed nothing");
    let controller = log.files.iter().map(|c| c.path.clone()).find(|p| p.to_string_lossy().contains("src/main") && std::fs::read_to_string(p).unwrap().contains("/ping")).expect("a controller with /ping");
    // Accepts the hunks of the controller, refuses the rest (the test, anything else).
    let paths: Vec<PathBuf> = log.files.iter().map(|c| c.path.clone()).collect();
    for p in paths {
        if p == controller {
            log.accept_file(&p);
            continue;
        }
        let (base, created) = log.refuse_file(&p).unwrap();
        if created {
            std::fs::remove_file(&p).unwrap();
        } else {
            std::fs::write(&p, base).unwrap();
        }
    }
    // On the disk: the controller with /ping, every other file as before, no new file.
    let mut after = Vec::new();
    java_files(&dir, &mut after);
    for p in &after {
        if *p == controller {
            assert!(std::fs::read_to_string(p).unwrap().contains("ping"));
        } else {
            assert_eq!(before.get(p), Some(&std::fs::read_to_string(p).unwrap()), "{} kept a change", p.display());
        }
    }
    assert_eq!(after.len(), before.len());
    // It compiles.
    let mvn = if dir.join("mvnw").is_file() { "./mvnw" } else { "mvn" };
    let st = std::process::Command::new(mvn).args(["-q", "-B", "compile"]).current_dir(&dir).status().expect("maven runs");
    assert!(st.success(), "the project does not compile");
    let _ = std::fs::remove_dir_all(&dir);
}
