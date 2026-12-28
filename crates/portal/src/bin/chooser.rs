//! glove-chooser: a janela Abrir/Salvar do Glove sozinha, para outros apps (o
//! navegador, pelo portal). Escreve o caminho escolhido na saída e sai com 0;
//! cancelar ou fechar sai com 1.
//!   glove-chooser open|save|folder [--title T] [--name N] [--in PASTA] [--types png,jpg]
//! Com `share`, a pergunta de qual tela mostrar a um app (ver `share.rs`).

#[path = "../share.rs"]
mod share;

use glove_config::tr;
use std::path::PathBuf;

use glove_ui::{run, App, Choice, FileBrowser, Ui, WindowOptions};

struct Escolher {
    fb: FileBrowser,
}

impl App for Escolher {
    fn ui(&mut self, ui: &mut Ui) {
        if let Some(c) = ui.file_sheet(&mut self.fb) {
            if let Choice::Picked(p) = c {
                println!("{}", p.display());
                std::process::exit(0);
            }
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let val = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if args.first().is_some_and(|a| a == "share") {
        let has = |k: &str| args.iter().any(|a| a == k);
        return share::main(val("--app").filter(|a| !a.is_empty()), !has("--no-monitors"), has("--virtual"));
    }
    let mode = args.first().map(String::as_str).unwrap_or("open");
    let dir = val("--in").map(PathBuf::from);
    let types: Vec<String> = val("--types").map(|t| t.split(',').map(str::to_string).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let refs: Vec<&str> = types.iter().map(String::as_str).collect();
    let mut fb = match mode {
        "save" => FileBrowser::save(dir, &val("--name").unwrap_or_default()),
        "folder" => FileBrowser::folder(dir),
        _ => FileBrowser::open(dir, &refs),
    };
    fb.whole_window = true;
    let default_title = match mode {
        "save" => tr!("Salvar"),
        "folder" => tr!("Escolher uma pasta"),
        _ => tr!("Abrir"),
    };
    let title = val("--title").filter(|t| !t.is_empty()).unwrap_or_else(|| default_title.into());
    let opts = WindowOptions { title, app_id: "glove.Chooser".into(), size: (640, 410), fixed: false, min_size: Some((480, 300)) };
    if let Err(e) = run(opts, Escolher { fb }) {
        eprintln!("glove-chooser: {e}");
    }
    std::process::exit(1);
}
