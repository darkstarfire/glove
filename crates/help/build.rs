//! Embeds the pages of the Help (`pages/<lang>/<section>/<page>.md`) in the app: adding a
//! page is adding a file. See `pages/README.md`.

use std::{fs, path::Path};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("pages");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut out = String::from("pub static PAGES: &[(&str, &str, &str)] = &[\n");
    let mut langs: Vec<_> = fs::read_dir(&root).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).collect();
    langs.sort_by_key(|e| e.file_name());
    for lang in langs {
        let lname = lang.file_name().to_string_lossy().into_owned();
        println!("cargo:rerun-if-changed={}", lang.path().display());
        let mut sections: Vec<_> = fs::read_dir(lang.path()).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).collect();
        sections.sort_by_key(|e| e.file_name());
        for sec in sections {
            println!("cargo:rerun-if-changed={}", sec.path().display());
            let sname = sec.file_name().to_string_lossy().into_owned();
            let mut files: Vec<_> = fs::read_dir(sec.path()).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).collect();
            files.sort_by_key(|e| e.file_name());
            for f in files {
                println!("cargo:rerun-if-changed={}", f.path().display());
                let text = fs::read_to_string(f.path()).unwrap_or_default();
                let rel = format!("{sname}/{}", f.file_name().to_string_lossy());
                out.push_str(&format!("    ({lname:?}, {rel:?}, {text:?}),\n"));
            }
        }
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("pages.rs");
    fs::write(dest, out).unwrap();
}
