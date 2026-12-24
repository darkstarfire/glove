//! Running and testing the languages other than Java: for a file, the command that runs it
//! (`cargo run`, `go run .`, `python3 x.py`, `node x.js`, compiling a loose C file…) and the
//! one that tests it, and the marks of the ▶ in the gutter (the `main`, each test, the tests
//! of a module). The project is found by its file (Cargo.toml, go.mod, package.json,
//! pyproject.toml, Makefile); without one, the file runs alone.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Runs the program.
    Run,
    /// One test.
    Test,
    /// All the tests of a group (a module, a class, a file).
    Tests,
}

/// A ▶ in the gutter: its line, what it does, and the command (in `dir`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub line: usize,
    pub kind: Kind,
    pub dir: PathBuf,
    pub cmd: String,
}

/// The nearest folder (from the file's up) that has `name`.
fn find_up(start: &Path, name: &str) -> Option<PathBuf> {
    let mut d = start.parent();
    while let Some(p) = d {
        if p.join(name).exists() {
            return Some(p.to_path_buf());
        }
        d = p.parent();
    }
    None
}

fn q(s: &str) -> String {
    super::java::sh_quote(s)
}

/// `path` from `dir` (as the commands write it), or the whole path.
fn rel(path: &Path, dir: &Path) -> String {
    path.strip_prefix(dir).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

fn file_dir(path: &Path) -> PathBuf {
    path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "programa".into())
}

/// Where a compiled loose file goes (out of the project).
fn out_of(path: &Path) -> String {
    format!("/tmp/glove-run-{}", stem(path))
}

/// The folder of the Cargo package of the file (the nearest Cargo.toml with [package]).
fn cargo_package(path: &Path) -> Option<PathBuf> {
    let mut d = path.parent();
    while let Some(p) = d {
        if std::fs::read_to_string(p.join("Cargo.toml")).is_ok_and(|t| t.contains("[package]")) {
            return Some(p.to_path_buf());
        }
        d = p.parent();
    }
    None
}

/// The Python of the project: its virtual environment, if it has one.
fn python(root: &Path) -> String {
    for v in [".venv", "venv", "env"] {
        let p = root.join(v).join("bin").join("python");
        if p.is_file() {
            return q(&p.to_string_lossy());
        }
    }
    "python3".into()
}

/// The root of a Python project (pyproject.toml, setup.py, a .venv), or the file's folder.
fn python_root(path: &Path) -> PathBuf {
    for f in ["pyproject.toml", "setup.py", "setup.cfg", ".venv", "pytest.ini"] {
        if let Some(r) = find_up(path, f) {
            return r;
        }
    }
    file_dir(path)
}

/// The test tool of a Node project (by its package.json).
fn js_tester(root: &Path) -> &'static str {
    let pkg = std::fs::read_to_string(root.join("package.json")).unwrap_or_default();
    if pkg.contains("\"vitest\"") {
        "vitest"
    } else if pkg.contains("\"jest\"") {
        "jest"
    } else {
        "node"
    }
}

/// The command that runs the file (`test`: that tests it), in which folder.
pub fn command(path: &Path, text: &str, lang: &str, test: bool) -> Option<(PathBuf, String)> {
    let name = path.to_string_lossy().into_owned();
    match lang {
        "rust" => match cargo_package(path) {
            Some(pkg) => {
                if test {
                    return Some((pkg, "cargo test".into()));
                }
                let r = rel(path, &pkg);
                let cmd = if let Some(b) = r.strip_prefix("src/bin/") {
                    format!("cargo run --bin {}", q(b.trim_end_matches(".rs").trim_end_matches("/main")))
                } else if let Some(e) = r.strip_prefix("examples/") {
                    format!("cargo run --example {}", q(e.trim_end_matches(".rs").trim_end_matches("/main")))
                } else {
                    "cargo run".into()
                };
                Some((pkg, cmd))
            }
            None if test => Some((file_dir(path), format!("rustc --test {} -o {o} && {o}", q(&name), o = out_of(path)))),
            None => Some((file_dir(path), format!("rustc {} -o {o} && {o}", q(&name), o = out_of(path)))),
        },
        "go" => {
            let dir = file_dir(path);
            let module = find_up(path, "go.mod").is_some();
            Some((dir, match (test, module) {
                (true, _) => "go test .".into(),
                (false, true) => "go run .".into(),
                (false, false) => format!("go run {}", q(&name)),
            }))
        }
        "python" => {
            let root = python_root(path);
            let py = python(&root);
            let r = rel(path, &root);
            Some((root, if test { format!("{py} -m pytest {}", q(&r)) } else { format!("{py} {}", q(&r)) }))
        }
        "javascript" | "typescript" => {
            let root = find_up(path, "package.json").unwrap_or_else(|| file_dir(path));
            let r = rel(path, &root);
            let ts = lang == "typescript";
            if test {
                let pkg = std::fs::read_to_string(root.join("package.json")).unwrap_or_default();
                if pkg.contains("\"test\"") {
                    return Some((root, "npm test".into()));
                }
                return Some((root.clone(), match js_tester(&root) {
                    "vitest" => format!("npx vitest run {}", q(&r)),
                    "jest" => format!("npx jest {}", q(&r)),
                    _ => format!("node --test {}", q(&r)),
                }));
            }
            Some((root, if ts { format!("npx tsx {}", q(&r)) } else { format!("node {}", q(&r)) }))
        }
        "c" | "cpp" => {
            let dir = file_dir(path);
            // A project with a Makefile: make (and `make run` / `make test` when it has them).
            if let Some(root) = find_up(path, "Makefile") {
                let mk = std::fs::read_to_string(root.join("Makefile")).unwrap_or_default();
                let has = |t: &str| mk.lines().any(|l| l.starts_with(&format!("{t}:")));
                let cmd = match (test, has("run"), has("test")) {
                    (true, _, true) => "make test",
                    (false, true, _) => "make run",
                    _ => "make",
                };
                return Some((root, cmd.into()));
            }
            if test || !text.contains("main") {
                return None;
            }
            let cc = if lang == "cpp" { "c++ -std=c++20 -g -Wall" } else { "cc -g -Wall" };
            Some((dir, format!("{cc} {} -o {o} -lm && {o}", q(&name), o = out_of(path))))
        }
        _ if test => None,
        "shellscript" => Some((file_dir(path), format!("bash {}", q(&name)))),
        "php" => Some((file_dir(path), format!("php {}", q(&name)))),
        "ruby" => Some((file_dir(path), format!("ruby {}", q(&name)))),
        "lua" => Some((file_dir(path), format!("lua {}", q(&name)))),
        _ => None,
    }
}

/// The first name in quotes after `at` (`test("soma", …)` → soma).
fn quoted(s: &str) -> Option<String> {
    let i = s.find(['"', '\'', '`'])?;
    let qc = s[i..].chars().next()?;
    let rest = &s[i + 1..];
    let j = rest.find(qc)?;
    Some(rest[..j].to_string())
}

/// The name after a keyword (`fn soma(` → soma).
fn ident_after<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.trim_start().strip_prefix(kw)?.trim_start();
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// The ▶ of a file: where to run it and its tests.
pub fn marks(path: &Path, text: &str, lang: &str) -> Vec<Mark> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let run = |line: usize, out: &mut Vec<Mark>| {
        if let Some((dir, cmd)) = command(path, text, lang, false) {
            out.push(Mark { line, kind: Kind::Run, dir, cmd });
        }
    };
    match lang {
        "rust" => {
            let pkg = cargo_package(path);
            let mut attr_test = false;
            for (n, l) in lines.iter().enumerate() {
                let t = l.trim_start();
                if t.starts_with("#[test]") || t.starts_with("#[tokio::test") || t.starts_with("#[rstest") {
                    attr_test = true;
                    continue;
                }
                if t.starts_with("#[") || t.starts_with("//") {
                    continue;
                }
                let f = t.trim_start_matches("pub ").trim_start_matches("async ");
                if let Some(name) = ident_after(f, "fn") {
                    if attr_test {
                        let m = match &pkg {
                            Some(p) => Mark { line: n, kind: Kind::Test, dir: p.clone(), cmd: format!("cargo test {} -- --nocapture", q(name)) },
                            None => Mark { line: n, kind: Kind::Test, dir: file_dir(path), cmd: format!("rustc --test {} -o {o} && {o} {}", q(&path.to_string_lossy()), q(name), o = out_of(path)) },
                        };
                        out.push(m);
                    } else if name == "main" && !l.starts_with(' ') && !l.starts_with('\t') {
                        run(n, &mut out);
                    }
                } else if let Some(m) = ident_after(t.trim_start_matches("pub "), "mod") {
                    if n > 0 && lines[n - 1].contains("cfg(test)") {
                        if let Some(p) = &pkg {
                            out.push(Mark { line: n, kind: Kind::Tests, dir: p.clone(), cmd: format!("cargo test {}::", q(m)) });
                        }
                    }
                }
                attr_test = false;
            }
        }
        "go" => {
            let dir = file_dir(path);
            for (n, l) in lines.iter().enumerate() {
                if l.starts_with("func main()") {
                    run(n, &mut out);
                } else if let Some(name) = ident_after(l, "func").filter(|x| (x.starts_with("Test") || x.starts_with("Benchmark")) && l.contains("*testing.")) {
                    let flag = if name.starts_with("Benchmark") { "-bench" } else { "-run" };
                    out.push(Mark { line: n, kind: Kind::Test, dir: dir.clone(), cmd: format!("go test {flag} '^{name}$' .") });
                }
            }
        }
        "python" => {
            let root = python_root(path);
            let py = python(&root);
            let r = rel(path, &root);
            let mut class: Option<String> = None;
            for (n, l) in lines.iter().enumerate() {
                if l.starts_with("if __name__") && l.contains("__main__") {
                    run(n, &mut out);
                    continue;
                }
                if !l.starts_with(' ') && !l.starts_with('\t') && !l.trim().is_empty() {
                    class = None;
                }
                if let Some(c) = ident_after(l, "class").filter(|c| c.starts_with("Test") && !l.starts_with(' ')) {
                    class = Some(c.to_string());
                    out.push(Mark { line: n, kind: Kind::Tests, dir: root.clone(), cmd: format!("{py} -m pytest {}", q(&format!("{r}::{c}"))) });
                    continue;
                }
                let t = l.trim_start().trim_start_matches("async ");
                if let Some(f) = ident_after(t, "def").filter(|f| f.starts_with("test")) {
                    let id = match (&class, l.starts_with(' ') || l.starts_with('\t')) {
                        (Some(c), true) => format!("{r}::{c}::{f}"),
                        (_, false) => format!("{r}::{f}"),
                        _ => continue,
                    };
                    out.push(Mark { line: n, kind: Kind::Test, dir: root.clone(), cmd: format!("{py} -m pytest {}", q(&id)) });
                }
            }
        }
        "javascript" | "typescript" => {
            let root = find_up(path, "package.json").unwrap_or_else(|| file_dir(path));
            let r = rel(path, &root);
            let tester = js_tester(&root);
            for (n, l) in lines.iter().enumerate() {
                let t = l.trim_start();
                let kind = if t.starts_with("describe(") {
                    Kind::Tests
                } else if t.starts_with("test(") || t.starts_with("it(") {
                    Kind::Test
                } else {
                    continue;
                };
                let Some(name) = quoted(t) else { continue };
                let cmd = match tester {
                    "vitest" => format!("npx vitest run {} -t {}", q(&r), q(&name)),
                    "jest" => format!("npx jest {} -t {}", q(&r), q(&name)),
                    _ => format!("node --test --test-name-pattern={} {}", q(&name), q(&r)),
                };
                out.push(Mark { line: n, kind, dir: root.clone(), cmd });
            }
        }
        "c" | "cpp" => {
            for (n, l) in lines.iter().enumerate() {
                if (l.starts_with("int main") || l.starts_with("void main") || l.starts_with("auto main")) && l.contains('(') {
                    run(n, &mut out);
                }
            }
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_each_language() {
        let dir = std::env::temp_dir().join(format!("gcode-runner-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("bin")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        let rs = "fn main() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn soma() {}\n}\n";
        let m = marks(&src.join("main.rs"), rs, "rust");
        assert_eq!(m.iter().map(|m| (m.line, m.kind.clone(), m.cmd.as_str())).collect::<Vec<_>>(), vec![(0, Kind::Run, "cargo run"), (3, Kind::Tests, "cargo test tests::"), (5, Kind::Test, "cargo test soma -- --nocapture")]);
        assert_eq!(command(&src.join("bin/outro.rs"), "", "rust", false).unwrap().1, "cargo run --bin outro");

        let py = "import pytest\n\ndef test_a():\n    pass\n\nclass TestB:\n    def test_c(self):\n        pass\n\nif __name__ == \"__main__\":\n    main()\n";
        let m = marks(&dir.join("t.py"), py, "python");
        let cmds: Vec<&str> = m.iter().map(|m| m.cmd.as_str()).collect();
        assert!(cmds.iter().any(|c| c.ends_with("pytest t.py::test_a")), "{cmds:?}");
        assert!(cmds.iter().any(|c| c.ends_with("pytest t.py::TestB::test_c")), "{cmds:?}");
        assert!(m.iter().any(|m| m.line == 9 && m.kind == Kind::Run));

        let go = "package main\n\nfunc main() {}\n\nfunc TestSoma(t *testing.T) {}\n";
        let m = marks(&dir.join("x_test.go"), go, "go");
        assert_eq!(m[1].cmd, "go test -run '^TestSoma$' .");

        let js = "describe('conta', () => {\n  it(\"soma\", () => {})\n})\n";
        let m = marks(&dir.join("a.test.js"), js, "javascript");
        assert_eq!(m.len(), 2);
        assert!(m[1].cmd.contains("soma"));

        let c = "#include <stdio.h>\nint main(void) { return 0; }\n";
        let m = marks(&dir.join("oi.c"), c, "c");
        assert!(m[0].cmd.starts_with("cc -g -Wall"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
