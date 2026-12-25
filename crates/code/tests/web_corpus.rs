//! The corpus of the web (task 1.1 of code-06): each creator of the New Project window run
//! as the window runs it (the same command line, that asks nothing), the last touches of the
//! Glove Code, then the `npm run build` of the project made. And a full stack wired (the
//! proxy, the CORS, "Rodar tudo"). Without the Node.js (or the network) it says so and ends.
//!
//! It downloads the packages and takes minutes, so it runs only when asked:
//! `cargo test --release -p glove-code --test web_corpus -- --ignored --nocapture`

use glove_code::core::web::{self, Creator, WebOptions};
use std::path::Path;
use std::process::Command;

fn sh(dir: &Path, cmd: &str) -> bool {
    println!("$ {cmd}");
    Command::new("sh").arg("-c").arg(cmd).current_dir(dir).env("CI", "1").status().is_ok_and(|s| s.success())
}

#[test]
#[ignore]
fn each_creator_makes_a_project_that_builds() {
    let Some(node) = web::node_version() else {
        println!("sem o Node.js: pulado");
        return;
    };
    let base = std::env::temp_dir().join(format!("glove-web-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let cases: Vec<(Creator, &str, &str)> = vec![(Creator::Vite, "react", "vite-react"), (Creator::Vite, "vue", "vite-vue"), (Creator::Vite, "svelte", "vite-svelte"), (Creator::Next, "", "next"), (Creator::Angular, "", "angular"), (Creator::SvelteKit, "", "sveltekit")];
    let mut failed = Vec::new();
    // GLOVE_WEB_ONLY=vite-react,angular: only these (the full stack with "full").
    let only: Vec<String> = std::env::var("GLOVE_WEB_ONLY").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    for (c, vite, name) in cases {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        if node < c.min_node() {
            println!("{name}: pede o Node.js {:?}, este é o {node:?}: pulado", c.min_node());
            continue;
        }
        let mut o = WebOptions::new(c, name, &base);
        o.pm = "npm".into();
        if !vite.is_empty() {
            o.vite = vite.into();
        }
        let ok = sh(&base, &web::command(&o)) && web::after_create(&o).is_ok() && web::main_file(&o).is_file() && sh(&o.dir(), "npm run build");
        println!("{name}: {}", if ok { "ok" } else { "FALHOU" });
        if !ok {
            failed.push(name);
        }
    }
    // A full stack: the front-end of a Vite and the wiring (the back-end is the Initializr's,
    // tested by the java corpus): the proxy is in the configuration and it still builds.
    if !only.is_empty() && !only.iter().any(|o| o == "full") {
        let _ = std::fs::remove_dir_all(&base);
        assert!(failed.is_empty(), "falharam: {failed:?}");
        return;
    }
    let fs = base.join("loja");
    std::fs::create_dir_all(fs.join("backend")).unwrap();
    let mut o = WebOptions::new(Creator::Vite, "frontend", &fs);
    o.pm = "npm".into();
    o.git = false;
    let ok = sh(&fs, &web::command(&o)) && web::after_create(&o).is_ok() && web::wire_full_stack(&fs, Creator::Vite, "com.exemplo.loja", "npm").is_ok() && sh(&o.dir(), "npm run build");
    let cfg = std::fs::read_to_string(fs.join("frontend/vite.config.ts")).unwrap_or_default();
    println!("full stack: {}", if ok && cfg.contains("/api") { "ok" } else { "FALHOU" });
    if !(ok && cfg.contains("/api")) {
        failed.push("full stack");
    }
    let _ = std::fs::remove_dir_all(&base);
    assert!(failed.is_empty(), "falharam: {failed:?}");
}
