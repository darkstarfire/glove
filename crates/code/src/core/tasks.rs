//! The tasks of a project, as the Zed (`.zed/tasks.json`) and the VS Code
//! (`.vscode/tasks.json`) write them, and the ones the project's own files give (the scripts
//! of the package.json, the targets of the Makefile, the binaries, examples and tests of the
//! Cargo.toml): each one a name, a folder and a command for the terminal.

use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub label: String,
    /// Where it comes from ("tasks.json", "npm", "make", "cargo").
    pub source: &'static str,
    pub dir: PathBuf,
    pub cmd: String,
}

/// The values a task can name: the project and the file open now.
pub struct Vars<'a> {
    pub root: &'a Path,
    pub file: Option<&'a Path>,
}

impl Vars<'_> {
    /// `${workspaceFolder}`, `${file}`… (VS Code) and `$ZED_WORKTREE_ROOT`, `$ZED_FILE`…
    /// (Zed) by their values.
    fn expand(&self, s: &str) -> String {
        let root = self.root.to_string_lossy().into_owned();
        let file = self.file.map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let dir = self.file.and_then(Path::parent).map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| root.clone());
        let base = self.file.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = self.file.and_then(Path::file_stem).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let relf = self.file.and_then(|f| f.strip_prefix(self.root).ok()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| file.clone());
        let name = self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let pairs: [(&str, &str); 14] = [
            ("${workspaceFolderBasename}", &name),
            ("${workspaceFolder}", &root),
            ("${workspaceRoot}", &root),
            ("${fileBasenameNoExtension}", &stem),
            ("${fileBasename}", &base),
            ("${fileDirname}", &dir),
            ("${relativeFile}", &relf),
            ("${file}", &file),
            ("$ZED_WORKTREE_ROOT", &root),
            ("$ZED_RELATIVE_FILE", &relf),
            ("$ZED_FILENAME", &base),
            ("$ZED_DIRNAME", &dir),
            ("$ZED_STEM", &stem),
            ("$ZED_FILE", &file),
        ];
        let mut out = s.to_string();
        for (k, v) in pairs {
            // $ZED_FILE also as ${ZED_FILE}.
            if let Some(z) = k.strip_prefix('$') {
                out = out.replace(&format!("${{{z}}}"), v);
            }
            out = out.replace(k, v);
        }
        out
    }
}

fn q(s: &str) -> String {
    super::java::sh_quote(s)
}

/// The command line of a task: the command and its arguments, with the environment before.
fn line(vars: &Vars, cmd: &str, args: Option<&Vec<Value>>, env: Option<&serde_json::Map<String, Value>>) -> String {
    let mut out = String::new();
    for (k, v) in env.into_iter().flatten() {
        if let Some(v) = v.as_str() {
            out.push_str(&format!("{k}={} ", q(&vars.expand(v))));
        }
    }
    out.push_str(&vars.expand(cmd));
    for a in args.into_iter().flatten() {
        let a = match a {
            Value::String(s) => s.clone(),
            Value::Object(o) => o.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
            other => other.to_string(),
        };
        out.push(' ');
        out.push_str(&q(&vars.expand(&a)));
    }
    out
}

/// The tasks of `.zed/tasks.json` (a list of { label, command, args, cwd, env }).
pub fn zed_tasks(v: &Value, vars: &Vars) -> Vec<Task> {
    let mut out = Vec::new();
    for t in v.as_array().into_iter().flatten() {
        let (Some(label), Some(cmd)) = (t.get("label").and_then(Value::as_str), t.get("command").and_then(Value::as_str)) else { continue };
        let dir = t.get("cwd").and_then(Value::as_str).map(|c| PathBuf::from(vars.expand(c))).unwrap_or_else(|| vars.root.to_path_buf());
        out.push(Task { label: vars.expand(label), source: "tasks.json", dir, cmd: line(vars, cmd, t.get("args").and_then(Value::as_array), t.get("env").and_then(Value::as_object)) });
    }
    out
}

/// The tasks of `.vscode/tasks.json` ({ "tasks": [{ label, type, command, args, options: { cwd, env } }] }).
pub fn vscode_tasks(v: &Value, vars: &Vars) -> Vec<Task> {
    let mut out = Vec::new();
    for t in v.get("tasks").and_then(Value::as_array).into_iter().flatten() {
        let kind = t.get("type").and_then(Value::as_str).unwrap_or("shell");
        let label = t.get("label").and_then(Value::as_str).map(str::to_string);
        let (cmd, args) = match kind {
            "shell" | "process" => (t.get("command").and_then(Value::as_str).map(str::to_string), t.get("args").and_then(Value::as_array)),
            // The npm tasks: "script": "build".
            "npm" => (t.get("script").and_then(Value::as_str).map(|s| format!("npm run {}", q(s))), None),
            _ => (None, None),
        };
        let Some(cmd) = cmd else { continue };
        let label = label.unwrap_or_else(|| cmd.clone());
        let opts = t.get("options");
        let dir = opts.and_then(|o| o.get("cwd")).and_then(Value::as_str).map(|c| PathBuf::from(vars.expand(c))).unwrap_or_else(|| vars.root.to_path_buf());
        out.push(Task { label: vars.expand(&label), source: "tasks.json", dir, cmd: line(vars, &cmd, args, opts.and_then(|o| o.get("env")).and_then(Value::as_object)) });
    }
    out
}

/// The scripts of the package.json (npm run, or the yarn/pnpm/bun of the project).
pub fn npm_tasks(root: &Path) -> Vec<Task> {
    let Some(v) = std::fs::read_to_string(root.join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Vec::new() };
    let tool = if root.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if root.join("yarn.lock").exists() {
        "yarn"
    } else if root.join("bun.lockb").exists() || root.join("bun.lock").exists() {
        "bun"
    } else {
        "npm"
    };
    v.get("scripts").and_then(Value::as_object).into_iter().flatten().map(|(k, _)| Task { label: k.clone(), source: "npm", dir: root.to_path_buf(), cmd: format!("{tool} run {}", q(k)) }).collect()
}

/// The targets of the Makefile (the ones with a name of letters, not the files nor .PHONY).
pub fn make_tasks(root: &Path) -> Vec<Task> {
    let Ok(t) = std::fs::read_to_string(root.join("Makefile")).or_else(|_| std::fs::read_to_string(root.join("makefile"))) else { return Vec::new() };
    let mut out: Vec<Task> = Vec::new();
    for l in t.lines() {
        if l.starts_with(['\t', ' ', '.', '#']) || l.contains(":=") || l.contains("?=") || l.contains("+=") {
            continue;
        }
        let Some((name, _)) = l.split_once(':') else { continue };
        for n in name.split_whitespace() {
            if n.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)) && !out.iter().any(|x| x.label == n) {
                out.push(Task { label: n.to_string(), source: "make", dir: root.to_path_buf(), cmd: format!("make {n}") });
            }
        }
    }
    out
}

/// The Cargo commands of the package: run each binary and example, test, build, check.
pub fn cargo_tasks(root: &Path) -> Vec<Task> {
    let Ok(toml) = std::fs::read_to_string(root.join("Cargo.toml")) else { return Vec::new() };
    let dir = root.to_path_buf();
    let t = |label: String, cmd: String| Task { label, source: "cargo", dir: dir.clone(), cmd };
    let mut out = Vec::new();
    let mut bins: Vec<String> = Vec::new();
    if root.join("src/main.rs").exists() {
        out.push(t("run".into(), "cargo run".into()));
    }
    for sub in ["src/bin", "examples"] {
        for e in std::fs::read_dir(root.join(sub)).into_iter().flatten().flatten() {
            let p = e.path();
            let name = if p.is_dir() && p.join("main.rs").exists() {
                p.file_name().map(|n| n.to_string_lossy().into_owned())
            } else if p.extension().is_some_and(|x| x == "rs") {
                p.file_stem().map(|n| n.to_string_lossy().into_owned())
            } else {
                None
            };
            if let Some(n) = name {
                if sub == "examples" {
                    out.push(t(format!("example {n}"), format!("cargo run --example {}", q(&n))));
                } else {
                    bins.push(n);
                }
            }
        }
    }
    bins.sort();
    for b in bins {
        out.push(t(format!("run --bin {b}"), format!("cargo run --bin {}", q(&b))));
    }
    out.push(t("test".into(), "cargo test".into()));
    out.push(t("build".into(), "cargo build".into()));
    out.push(t("check".into(), "cargo check".into()));
    if toml.contains("[workspace]") {
        out.push(t("test --workspace".into(), "cargo test --workspace".into()));
    }
    out
}

/// The tasks.json of the Zed and of the VS Code in the project.
pub fn file_tasks(vars: &Vars) -> Vec<Task> {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|t| super::jsonc::parse(&t));
    let mut out = Vec::new();
    if let Some(v) = read(vars.root.join(".zed/tasks.json")) {
        out.extend(zed_tasks(&v, vars));
    }
    if let Some(v) = read(vars.root.join(".vscode/tasks.json")) {
        out.extend(vscode_tasks(&v, vars));
    }
    out
}

/// All the tasks of the project: the tasks.json first, then npm, cargo and make.
pub fn all(vars: &Vars) -> Vec<Task> {
    let mut out = file_tasks(vars);
    out.extend(npm_tasks(vars.root));
    out.extend(cargo_tasks(vars.root));
    out.extend(make_tasks(vars.root));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_tasks_of_the_zed_and_of_the_vs_code() {
        let root = Path::new("/p/app");
        let file = Path::new("/p/app/src/x.py");
        let vars = Vars { root, file: Some(file) };
        let z = zed_tasks(&json!([{ "label": "roda $ZED_STEM", "command": "python3", "args": ["$ZED_FILE"], "env": { "A": "1" } }]), &vars);
        assert_eq!(z[0].label, "roda x");
        assert_eq!(z[0].cmd, "A=1 python3 /p/app/src/x.py");
        let v = vscode_tasks(&json!({ "version": "2.0.0", "tasks": [
            { "label": "build", "type": "shell", "command": "make", "args": ["-C", "${workspaceFolder}/sub dir"], "options": { "cwd": "${fileDirname}" } },
            { "type": "npm", "script": "dev" }
        ] }), &vars);
        assert_eq!(v[0].cmd, "make -C '/p/app/sub dir'");
        assert_eq!(v[0].dir, PathBuf::from("/p/app/src"));
        assert_eq!(v[1].cmd, "npm run dev");
    }

    #[test]
    fn reads_npm_make_and_cargo() {
        let d = std::env::temp_dir().join(format!("gcode-tasks-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src/bin")).unwrap();
        std::fs::write(d.join("package.json"), r#"{ "scripts": { "dev": "vite", "test": "vitest" } }"#).unwrap();
        std::fs::write(d.join("Makefile"), "CC := gcc\nall: prog\n\nprog: main.o\n\tcc -o prog main.o\n.PHONY: clean\nclean:\n\trm -f prog\n").unwrap();
        std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(d.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(d.join("src/bin/outro.rs"), "fn main() {}").unwrap();
        let n: Vec<String> = npm_tasks(&d).into_iter().map(|t| t.cmd).collect();
        assert_eq!(n, vec!["npm run dev", "npm run test"]);
        let m: Vec<String> = make_tasks(&d).into_iter().map(|t| t.label).collect();
        assert_eq!(m, vec!["all", "prog", "clean"]);
        let c: Vec<String> = cargo_tasks(&d).into_iter().map(|t| t.cmd).collect();
        assert!(c.contains(&"cargo run".to_string()) && c.contains(&"cargo run --bin outro".to_string()), "{c:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
