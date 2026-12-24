//! The Java corpus (tasks 1.1 and 1.2 of code-04): each project is imported by jdtls, as the
//! Glove Code does it, and the classpath errors are counted (the goal is 0). The class of
//! `generate/` gets getters and setters, a constructor, `toString`, `hashCode`/`equals` and the
//! text must match `expected/` and compile; a class is renamed with its file. With the corpus
//! of `tools/java-corpus.sh` (spring-petclinic, gs-rest-service), the completion time in the
//! petclinic is measured and Go to Definition of a Spring class opens its code.
//!
//! It needs a JDK and the jdtls installed by the Glove Code; it is slow, so it runs only when
//! asked: `cargo test --release -p glove-code --test java_corpus -- --ignored --nocapture`
//! (`GLOVE_BLESS=1` writes the expected texts again).

use glove_code::core::colorizer::Waker;
use glove_code::core::lsp::{self, Client, Event, Severity};
use glove_code::core::servers;
use ropey::Rope;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/java")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let q = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &q);
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

fn java_files(root: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !name.starts_with('.') && !["bin", "out", "target", "build", "lib", "libsrc", "expected", "node_modules"].contains(&name.as_str()) {
                java_files(&p, out);
            }
        } else if name.ends_with(".java") {
            out.push(p);
        }
    }
}

/// The jar of a library of the corpus, from its sources (`libsrc/`), with the javac of the system.
fn build_library(root: &Path) -> bool {
    let src = root.join("libsrc");
    if !src.is_dir() {
        return true;
    }
    let classes = root.join("lib-classes");
    let mut files = Vec::new();
    java_files(&src, &mut files);
    let _ = std::fs::create_dir_all(root.join("lib"));
    let ok = std::process::Command::new("javac").arg("-d").arg(&classes).args(&files).status().is_ok_and(|s| s.success());
    ok && std::process::Command::new("jar").arg("cf").arg(root.join("lib/greeter.jar")).arg("-C").arg(&classes).arg(".").status().is_ok_and(|s| s.success())
}

/// A jar of the local Maven repository (`group/artifact`), the newest.
fn m2_jar(group: &str, artifact: &str) -> Option<PathBuf> {
    let home = unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr((*pw).pw_dir).to_string_lossy().into_owned()
    };
    let dir = Path::new(&home).join(".m2/repository").join(group.replace('.', "/")).join(artifact);
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).collect();
    versions.sort();
    versions.into_iter().rev().find_map(|v| {
        let name = v.file_name()?.to_string_lossy().into_owned();
        let jar = v.join(format!("{artifact}-{name}.jar"));
        jar.is_file().then_some(jar)
    })
}

struct Server {
    client: Client,
    _waker: Waker,
    diags: std::collections::HashMap<PathBuf, Vec<lsp::Diagnostic>>,
    results: std::collections::HashMap<u64, Value>,
    error: Option<String>,
}

impl Server {
    fn start(root: &Path) -> Option<Server> {
        let spec = servers::by_id("jdtls")?;
        if !servers::installed(spec) {
            return None;
        }
        let l = servers::launch(spec, root)?;
        let waker = Waker::new().ok()?;
        let client = Client::start(&l.program, &l.args, root, &l.env, l.init, l.settings, waker.handle()).ok()?;
        Some(Server { client, _waker: waker, diags: Default::default(), results: Default::default(), error: None })
    }

    fn pump(&mut self) -> bool {
        let mut ready = false;
        for e in self.client.poll() {
            match e {
                Event::Diagnostics { path, items } => {
                    self.diags.insert(path, items);
                }
                Event::Progress { token, text: None } if token == "language/status" => ready = true,
                Event::CommandResult { id, value } => {
                    self.results.insert(id, value);
                }
                Event::Exited(why) => panic!("jdtls ended: {why}"),
                Event::Message { text, error: true } => {
                    eprintln!("jdtls: {text}");
                    self.error = Some(text);
                }
                _ => {}
            }
        }
        ready
    }

    fn wait_ready(&mut self, limit: Duration) -> Duration {
        let t = Instant::now();
        while t.elapsed() < limit {
            if self.pump() {
                return t.elapsed();
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        panic!("jdtls not ready in {limit:?}");
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.client.raw_request(method, params);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(120) {
            self.pump();
            if let Some(v) = self.results.remove(&id) {
                return v;
            }
            if let Some(e) = self.error.take() {
                panic!("{method}: {e}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no answer to {method}");
    }

    /// Opens the files and waits for their diagnostics (quiet for a while).
    fn open_all(&mut self, files: &[PathBuf]) {
        for f in files {
            let text = std::fs::read_to_string(f).unwrap();
            self.client.did_open(f, "java", &Rope::from_str(&text));
        }
        let t = Instant::now();
        let mut last = (0usize, Instant::now());
        while t.elapsed() < Duration::from_secs(120) {
            self.pump();
            let n = self.diags.len();
            if n != last.0 {
                last = (n, Instant::now());
            }
            if files.iter().all(|f| self.diags.contains_key(f)) && last.1.elapsed() > Duration::from_secs(4) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn classpath_errors(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (p, items) in &self.diags {
            for d in items {
                let m = &d.message;
                if d.severity == Severity::Error && (m.contains("cannot be resolved") || m.contains("not on the classpath") || m.contains("is not accessible") || m.contains("undefined")) {
                    out.push(format!("{}:{}: {m}", p.file_name().unwrap().to_string_lossy(), d.start.0 + 1));
                }
            }
        }
        out.sort();
        out
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.client.shutdown();
        self.client.kill();
    }
}

/// Applies the edits of a workspace edit for one file to its text.
fn apply(text: &str, edit: &lsp::WorkspaceEdit, file: &Path) -> String {
    let rope = Rope::from_str(text);
    let mut edits: Vec<&lsp::TextEdit> = edit.files.iter().filter(|(p, _)| p == file).flat_map(|(_, e)| e).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.start));
    let mut out = rope.clone();
    let at = |r: &Rope, (line, col): (u32, u32)| {
        let l = (line as usize).min(r.len_lines().saturating_sub(1));
        let start = r.line_to_char(l);
        // UTF-16 columns.
        let mut n = 0;
        let mut c = start;
        for ch in r.line(l).chars() {
            if n >= col as usize || ch == '\n' {
                break;
            }
            n += ch.len_utf16();
            c += 1;
        }
        c
    };
    for e in edits {
        let (a, b) = (at(&out, e.start), at(&out, e.end));
        out.remove(a..b);
        out.insert(a, &e.text);
    }
    out.to_string()
}

fn replace_all(s: &mut Server, file: &Path, old: &str, new: &str) {
    let ch = glove_ui::code::Change { start: 0, removed: old.to_string(), inserted: new.to_string() };
    s.client.did_change(file, &[ch]);
}

#[derive(Default)]
struct Report {
    lines: Vec<String>,
}

impl Report {
    fn say(&mut self, l: String) {
        println!("{l}");
        self.lines.push(l);
    }
}

#[test]
#[ignore]
fn java_corpus() {
    if std::process::Command::new("javac").arg("-version").output().is_err() {
        eprintln!("sem javac: pulado");
        return;
    }
    let Some(spec) = servers::by_id("jdtls") else { return };
    if !servers::installed(spec) {
        eprintln!("sem o jdtls do Glove Code: pulado (instale pela barra de status de um arquivo .java)");
        return;
    }
    let tmp = std::env::temp_dir().join(format!("gcode-java-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let mut rep = Report::default();
    let mut projects: Vec<(String, PathBuf)> = Vec::new();
    for name in ["eclipse-lib", "intellij-only", "lombok", "generate"] {
        let dst = tmp.join(name);
        copy_dir(&here().join(name), &dst);
        assert!(build_library(&dst), "javac/jar falhou em {name}");
        projects.push((name.to_string(), dst));
    }
    // The tests of the IntelliJ one need JUnit (from ~/.m2); without it they are left out.
    let ij = tmp.join("intellij-only");
    let junit = [("org.junit.jupiter", "junit-jupiter-api"), ("org.apiguardian", "apiguardian-api"), ("org.opentest4j", "opentest4j")];
    let jars: Vec<Option<PathBuf>> = junit.iter().map(|(g, a)| m2_jar(g, a)).collect();
    if jars.iter().all(Option::is_some) {
        for ((_, a), j) in junit.iter().zip(jars) {
            std::fs::copy(j.unwrap(), ij.join(format!("lib/{a}.jar"))).unwrap();
        }
    } else {
        let _ = std::fs::remove_dir_all(ij.join("test"));
        rep.say("intellij-only: sem o JUnit no ~/.m2, a pasta de testes fica de fora".into());
    }
    // Lombok: the jar that jdtls runs with.
    let lombok = std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/share/glove/code/servers/jdtls/lombok.jar")).unwrap_or_default();
    let cp = tmp.join("lombok/.classpath");
    let text = std::fs::read_to_string(&cp).unwrap().replace("LOMBOK_JAR", &lombok.to_string_lossy());
    std::fs::write(&cp, text).unwrap();
    // The corpus of the script.
    let corpus = std::env::var("GLOVE_JAVA_CORPUS").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/glove/java-corpus"));
    for (name, dir) in [("spring-petclinic", corpus.join("spring-petclinic")), ("gs-rest-service", corpus.join("gs-rest-service/complete"))] {
        if dir.is_dir() {
            projects.push((name.to_string(), dir));
        } else {
            rep.say(format!("{name}: fora (rode tools/java-corpus.sh)"));
        }
    }
    // GLOVE_JAVA_ONLY=generate,lombok measures only those.
    if let Ok(only) = std::env::var("GLOVE_JAVA_ONLY") {
        projects.retain(|(n, _)| only.split(',').any(|o| o == n));
    }
    let mut failed = Vec::new();
    for (name, root) in &projects {
        let mut s = Server::start(root).expect("jdtls");
        let ready = s.wait_ready(Duration::from_secs(900));
        let mut files = Vec::new();
        java_files(root, &mut files);
        s.open_all(&files);
        let errs = s.classpath_errors();
        // Imported at all: the server knows the classpath of the project (a folder it did not
        // import gives no errors either).
        let cp = s.ask("workspace/executeCommand", json!({ "command": "java.project.getClasspaths", "arguments": [lsp::uri(&files[0]), "{\"scope\":\"test\"}"] }));
        let entries = cp["classpaths"].as_array().map_or(0, |a| a.len());
        rep.say(format!("{name}: pronto em {:.1} s, {} arquivos, {} no classpath, {} erros de classpath", ready.as_secs_f32(), files.len(), entries, errs.len()));
        if entries == 0 {
            failed.push(format!("{name}/classpath"));
        }
        for e in &errs {
            rep.say(format!("    {e}"));
        }
        if !errs.is_empty() {
            failed.push(name.clone());
        }
        match name.as_str() {
            "generate" => generate(&mut s, root, &mut rep, &mut failed),
            "spring-petclinic" => petclinic(&mut s, root, &mut rep, &mut failed),
            _ => {}
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(failed.is_empty(), "falharam: {failed:?}");
}

fn selected(fields: &Value) -> Value {
    Value::Array(fields.as_array().into_iter().flatten().filter(|f| f["isSelected"].as_bool().unwrap_or(true)).cloned().collect())
}

/// Getters and setters, constructor, toString, hashCode/equals on `Cliente`, then rename it.
fn generate(s: &mut Server, root: &Path, rep: &mut Report, failed: &mut Vec<String>) {
    let file = root.join("src/demo/Cliente.java");
    let mut text = std::fs::read_to_string(&file).unwrap();
    let uri = lsp::uri(&file);
    let steps = [("getters e setters", "java/resolveUnimplementedAccessors"), ("construtor", "java/checkConstructorsStatus"), ("toString", "java/checkToStringStatus"), ("hashCode e equals", "java/checkHashCodeEqualsStatus")];
    for (what, check) in steps {
        // The cursor before the `}` of the class, as after the fields.
        let last = text.lines().count().saturating_sub(1) as u32;
        let end = text.lines().collect::<Vec<_>>().iter().rposition(|l| l.trim() == "}").map_or(last, |l| l as u32);
        let mut c = json!({ "textDocument": { "uri": uri }, "range": { "start": { "line": end, "character": 0 }, "end": { "line": end, "character": 0 } }, "context": { "diagnostics": [], "triggerKind": 1 } });
        if check == "java/resolveUnimplementedAccessors" {
            c["kind"] = json!("BOTH");
        }
        let answer = s.ask(check, c.clone());
        let (method, params) = match check {
            "java/resolveUnimplementedAccessors" => ("java/generateAccessors", json!({ "context": c, "accessors": answer })),
            "java/checkConstructorsStatus" => ("java/generateConstructors", json!({ "context": c, "constructors": answer["constructors"].as_array().map(|a| a[..a.len().min(1)].to_vec()).unwrap_or_default(), "fields": answer["fields"] })),
            // As the window: those marked by the server (the fields, not the getters).
            "java/checkToStringStatus" => ("java/generateToString", json!({ "context": c, "fields": selected(&answer["fields"]) })),
            // hashCode/equals: every field (the server marks none), as the window.
            _ => ("java/generateHashCodeEquals", json!({ "context": c, "fields": answer["fields"], "regenerate": false })),
        };
        let edit = lsp::parse_workspace_edit(&s.ask(method, params));
        let new = apply(&text, &edit, &file);
        if new == text {
            rep.say(format!("generate: {what} não mudou nada"));
            failed.push(format!("generate/{what}"));
        }
        replace_all(s, &file, &text, &new);
        text = new;
    }
    // Formatted as the Glove Code does after generating.
    let f = s.ask("textDocument/formatting", json!({ "textDocument": { "uri": uri }, "options": { "tabSize": 4, "insertSpaces": true } }));
    let edits: Vec<lsp::TextEdit> = f.as_array().into_iter().flatten().filter_map(|e| serde_json::from_value::<Value>(e.clone()).ok()).filter_map(|e| lsp::text_edit(&e)).collect();
    let formatted = apply(&text, &lsp::WorkspaceEdit::of(file.clone(), edits), &file);
    replace_all(s, &file, &text, &formatted);
    text = formatted;
    let expected = here().join("generate/expected/Cliente.java");
    if std::env::var_os("GLOVE_BLESS").is_some() {
        std::fs::write(&expected, &text).unwrap();
    }
    let same = std::fs::read_to_string(&expected).is_ok_and(|e| e == text);
    if !same {
        let got = std::env::temp_dir().join("gcode-Cliente.java");
        std::fs::write(&got, &text).unwrap();
        rep.say(format!("generate: o texto gerado está em {}", got.display()));
    }
    std::fs::write(&file, &text).unwrap();
    s.client.did_save(&file);
    let compiles = std::process::Command::new("javac").arg("-d").arg(root.join("bin-test")).arg(&file).status().is_ok_and(|st| st.success());
    rep.say(format!("generate: o texto {} o esperado; {}", if same { "bate com" } else { "NÃO bate com" }, if compiles { "compila" } else { "NÃO compila" }));
    if !same || !compiles {
        failed.push("generate".into());
    }
    // Rename the class: the file goes with it.
    let line = text.lines().position(|l| l.contains("public class Cliente")).unwrap() as u32;
    let col = text.lines().nth(line as usize).unwrap().find("Cliente").unwrap() as u32;
    let r = s.ask("textDocument/rename", json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": col + 1 }, "newName": "Comprador" }));
    let edit = lsp::parse_workspace_edit(&r);
    let renamed = edit.renames.iter().any(|(a, b)| a == &file && b.ends_with("Comprador.java"));
    let refs = apply(&text, &edit, &file).contains("public class Comprador");
    rep.say(format!("generate: renomear a classe {} o arquivo, {} o texto", if renamed { "renomeia" } else { "NÃO renomeia" }, if refs { "muda" } else { "NÃO muda" }));
    if !renamed || !refs {
        failed.push("generate/rename".into());
    }
}

/// The time of the completion (p95) and Go to Definition of a Spring class.
fn petclinic(s: &mut Server, root: &Path, rep: &mut Report, failed: &mut Vec<String>) {
    let mut files = Vec::new();
    java_files(root, &mut files);
    let Some(file) = files.iter().find(|f| f.ends_with("OwnerController.java")).cloned() else { return };
    let text = std::fs::read_to_string(&file).unwrap();
    // `owner.` typed in the first method that has an owner.
    let lines: Vec<&str> = text.lines().collect();
    let Some(at) = lines.iter().position(|l| l.contains("this.owners.save(owner);")) else {
        rep.say("spring-petclinic: não achei onde completar no OwnerController".into());
        failed.push("petclinic/completar".into());
        return;
    };
    // The cursor after `owner.`, before the `;` (as when typing a statement).
    let new_line = "\t\towner.;";
    let mut changed: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    changed.insert(at + 1, new_line.to_string());
    let new = changed.join("\n") + "\n";
    replace_all(s, &file, &text, &new);
    let params = json!({ "textDocument": { "uri": lsp::uri(&file) }, "position": { "line": at + 1, "character": new_line.chars().count() - 1 }, "context": { "triggerKind": 2, "triggerCharacter": "." } });
    let count = |r: &Value| r["items"].as_array().or_else(|| r.as_array()).map_or(0, |a| a.len());
    // The first list, once the server has the change (the first time after the import).
    let t = Instant::now();
    let mut first = None;
    while t.elapsed() < Duration::from_secs(60) {
        let r = s.ask("textDocument/completion", params.clone());
        if count(&r) > 0 {
            first = Some(t.elapsed());
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let Some(first) = first else {
        rep.say("spring-petclinic: o completar não trouxe nada".into());
        failed.push("petclinic/completar".into());
        return;
    };
    rep.say(format!("spring-petclinic: a primeira lista em {} ms", first.as_millis()));
    let mut times = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        let r = s.ask("textDocument/completion", params.clone());
        times.push(t.elapsed());
        assert!(count(&r) > 0, "completar sem itens");
    }
    times.sort();
    let p95 = times[(times.len() * 95 / 100).min(times.len() - 1)];
    rep.say(format!("spring-petclinic: completar p95 {} ms (mediana {} ms)", p95.as_millis(), times[times.len() / 2].as_millis()));
    if p95 > Duration::from_millis(300) {
        failed.push("petclinic/completar".into());
    }
    replace_all(s, &file, &new, &text);
    // Go to Definition of SpringApplication: the code of the class, read only.
    let Some(app) = files.iter().find(|f| f.ends_with("PetClinicApplication.java")).cloned() else { return };
    let t = std::fs::read_to_string(&app).unwrap();
    let Some((ln, l)) = t.lines().enumerate().find(|(_, l)| l.contains("SpringApplication.run")) else { return };
    let col = l.find("SpringApplication").unwrap() + 2;
    let r = s.ask("textDocument/definition", json!({ "textDocument": { "uri": lsp::uri(&app) }, "position": { "line": ln, "character": col } }));
    let loc = r.as_array().and_then(|a| a.first()).cloned().unwrap_or(r);
    let uri = loc["uri"].as_str().or_else(|| loc["targetUri"].as_str()).unwrap_or("").to_string();
    let code = if uri.starts_with("jdt://") { s.ask("java/classFileContents", json!({ "uri": uri })) } else { Value::Null };
    let ok = code.as_str().is_some_and(|c| c.contains("class SpringApplication"));
    rep.say(format!("spring-petclinic: ir para a definição do SpringApplication {}", if ok { "abre o código" } else { "NÃO abre o código" }));
    if !ok {
        failed.push("petclinic/definição".into());
    }
}
