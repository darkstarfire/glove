//! Snapshot tests of the colors: each sample in `tests/colors/<name>.<ext>` is colored by the
//! Glove Code's own highlighter, and the pieces (kind and text, one per line) must match
//! `tests/colors/<name>.<ext>.snap`. `GLOVE_UPDATE_SNAPSHOTS=1` writes the snapshots again
//! (look at the diff before committing them).

use glove_code::core::highlight::highlight;
use glove_code::core::lang;
use std::path::Path;

fn render(path: &Path, text: &str) -> String {
    let l = lang::detect(path, text.lines().next().unwrap_or(""));
    let mut out = format!("# {}\n", l.id);
    for (r, k) in highlight(text, l) {
        let piece = text[r.clone()].replace('\n', "\\n");
        out.push_str(&format!("{:?} {}..{} {piece}\n", k, r.start, r.end));
    }
    out
}

#[test]
fn colors_match_the_snapshots() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/colors");
    let update = std::env::var_os("GLOVE_UPDATE_SNAPSHOTS").is_some();
    let mut samples: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e != "snap")).collect();
    samples.sort();
    assert!(samples.len() >= 6, "faltam amostras em {}", dir.display());
    let mut failed = Vec::new();
    for s in &samples {
        let text = std::fs::read_to_string(s).unwrap();
        let got = render(s, &text);
        let snap = s.with_file_name(format!("{}.snap", s.file_name().unwrap().to_string_lossy()));
        if update {
            std::fs::write(&snap, &got).unwrap();
            continue;
        }
        let want = std::fs::read_to_string(&snap).unwrap_or_default();
        if got != want {
            failed.push(format!("{}:\n--- esperado\n{want}\n--- veio\n{got}", s.display()));
        }
    }
    assert!(failed.is_empty(), "as cores mudaram (GLOVE_UPDATE_SNAPSHOTS=1 regrava):\n{}", failed.join("\n"));
}
