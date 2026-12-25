//! The run configurations of a project (Executar ▸ Configurações de Execução…): the arguments
//! of the program and of the VM, the environment, the profiles of Spring and the JDK. Kept in
//! `.glove/code/run.json`; a project without it takes the Java ones of `.vscode/launch.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::java::sh_quote;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunConfig {
    pub name: String,
    /// Empty: the class being run (F5).
    pub main_class: String,
    pub args: String,
    pub vm_args: String,
    /// `CHAVE=valor`, separated by spaces (quotes keep spaces in a value).
    pub env: String,
    /// The profiles of Spring (`dev,local`).
    pub profiles: String,
    /// The folder of a JDK (empty: the one of the project).
    pub jdk: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunConfigs {
    pub selected: String,
    pub configurations: Vec<RunConfig>,
    /// Commands that run together, each in its terminal ("Rodar tudo": the back-end and the
    /// front-end).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub compounds: Vec<Compound>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compound {
    pub name: String,
    pub parts: Vec<Part>,
}

/// One command of a compound: its name, its folder (relative to the project) and the command.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub name: String,
    pub dir: String,
    pub command: String,
}

fn file(root: &Path) -> PathBuf {
    root.join(".glove/code/run.json")
}

/// Words as the shell splits them (quotes and backslashes), without expanding anything.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '\'' | '"') => {
                quote = Some(c);
                any = true;
            }
            (Some(q), _) if c == q => quote = None,
            (None | Some('"'), '\\') => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            _ => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl RunConfigs {
    pub fn load(root: &Path) -> Self {
        if let Ok(t) = std::fs::read_to_string(file(root)) {
            if let Ok(c) = serde_json::from_str::<RunConfigs>(&t) {
                return c;
            }
        }
        Self::from_launch_json(root)
    }

    /// The `java` launch configurations of the VS Code (only what runs the program).
    pub fn from_launch_json(root: &Path) -> Self {
        let mut c = RunConfigs::default();
        let Some(v) = std::fs::read_to_string(root.join(".vscode/launch.json")).ok().and_then(|t| super::jsonc::parse(&t)) else { return c };
        let text = |v: &Value| -> String {
            match v {
                Value::String(s) => s.clone(),
                Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(|x| if x.contains(' ') { format!("\"{x}\"") } else { x.to_string() }).collect::<Vec<_>>().join(" "),
                _ => String::new(),
            }
        };
        for l in v["configurations"].as_array().into_iter().flatten() {
            if l["type"] != "java" || l["request"] != "launch" {
                continue;
            }
            let mut vm = text(&l["vmArgs"]);
            // -Dspring.profiles.active=x is a profile.
            let mut profiles = String::new();
            let words: Vec<String> = split_args(&vm);
            if let Some(p) = words.iter().find_map(|w| w.strip_prefix("-Dspring.profiles.active=")) {
                profiles = p.to_string();
                vm = words.iter().filter(|w| !w.starts_with("-Dspring.profiles.active=")).map(|w| quote_word(w)).collect::<Vec<_>>().join(" ");
            }
            let env = l["env"].as_object().map(|m| m.iter().map(|(k, v)| format!("{k}={}", quote_word(v.as_str().unwrap_or(&v.to_string())))).collect::<Vec<_>>().join(" ")).unwrap_or_default();
            c.configurations.push(RunConfig { name: l["name"].as_str().unwrap_or("Java").to_string(), main_class: l["mainClass"].as_str().unwrap_or("").trim_start_matches("${file}").to_string(), args: text(&l["args"]), vm_args: vm, env, profiles, jdk: String::new() });
        }
        c.selected = c.configurations.first().map(|x| x.name.clone()).unwrap_or_default();
        c
    }

    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        let f = file(root);
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        super::write_atomic(&f, serde_json::to_string_pretty(self).unwrap_or_default().as_bytes())
    }

    /// The configuration that runs `class`: the one chosen, when it is for that class (or for
    /// any), else one made for it.
    pub fn for_class(&self, class: &str) -> Option<&RunConfig> {
        let sel = self.configurations.iter().find(|c| c.name == self.selected);
        sel.filter(|c| c.main_class.is_empty() || c.main_class == class).or_else(|| self.configurations.iter().find(|c| c.main_class == class))
    }
}

fn quote_word(w: &str) -> String {
    if w.is_empty() || w.chars().any(|c| c.is_whitespace() || "'\"\\$`".contains(c)) {
        sh_quote(w)
    } else {
        w.to_string()
    }
}

impl RunConfig {
    /// The VM arguments, the profiles included.
    pub fn vm_words(&self) -> Vec<String> {
        let mut v = split_args(&self.vm_args);
        if !self.profiles.trim().is_empty() {
            v.push(format!("-Dspring.profiles.active={}", self.profiles.trim()));
        }
        v
    }

    pub fn arg_words(&self) -> Vec<String> {
        split_args(&self.args)
    }

    /// `env K=V … ` before the command (empty without variables).
    pub fn env_prefix(&self) -> String {
        let words = split_args(&self.env);
        let vars: Vec<String> = words.iter().filter(|w| w.contains('=') && !w.starts_with('=')).map(|w| sh_quote(w)).collect();
        if vars.is_empty() {
            String::new()
        } else {
            format!("env {} ", vars.join(" "))
        }
    }

    /// The `java` of its JDK.
    pub fn java(&self) -> Option<String> {
        let j = Path::new(self.jdk.trim()).join("bin/java");
        (!self.jdk.trim().is_empty() && j.is_file()).then(|| j.display().to_string())
    }

    /// The Maven and Gradle options that pass these to the application they run.
    pub fn build_options(&self, gradle: bool) -> String {
        let mut o = String::new();
        let vm = split_args(&self.vm_args);
        if gradle {
            // bootRun / run: the arguments; the rest goes by the environment of the JVM.
            if !self.args.trim().is_empty() {
                o.push_str(&format!(" --args={}", sh_quote(self.args.trim())));
            }
        } else {
            if !self.profiles.trim().is_empty() {
                o.push_str(&format!(" -Dspring-boot.run.profiles={}", sh_quote(self.profiles.trim())));
            }
            if !self.args.trim().is_empty() {
                o.push_str(&format!(" -Dspring-boot.run.arguments={} -Dexec.args={}", sh_quote(self.args.trim()), sh_quote(self.args.trim())));
            }
            if !vm.is_empty() {
                o.push_str(&format!(" -Dspring-boot.run.jvmArguments={}", sh_quote(&vm.join(" "))));
            }
        }
        o
    }

    /// Gradle reads the VM options and the profiles from the environment.
    pub fn gradle_env(&self) -> String {
        let mut env = self.env_prefix();
        let vm = self.vm_words();
        if !vm.is_empty() {
            if env.is_empty() {
                env.push_str("env ");
            }
            env.push_str(&format!("JAVA_TOOL_OPTIONS={} ", sh_quote(&vm.join(" "))));
        }
        env
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_files() {
        assert_eq!(split_args(r#"-Xmx512m "-Dnome=Ana Maria" 'a b' c\ d"#), vec!["-Xmx512m", "-Dnome=Ana Maria", "a b", "c d"]);
        assert_eq!(split_args(r#"a "" b"#), vec!["a", "", "b"]);
        let d = std::env::temp_dir().join(format!("glove-run-{}", std::process::id()));
        std::fs::create_dir_all(d.join(".vscode")).unwrap();
        std::fs::write(
            d.join(".vscode/launch.json"),
            r#"{
  // the configurations
  "configurations": [
    { "type": "java", "name": "Api (dev)", "request": "launch", "mainClass": "com.ex.App", "args": ["--debug", "x y"], "vmArgs": "-Xmx1g -Dspring.profiles.active=dev", "env": { "DB": "local" } },
    { "type": "java", "name": "Attach", "request": "attach", "port": 5005 },
  ]
}"#,
        )
        .unwrap();
        let c = RunConfigs::load(&d);
        assert_eq!(c.configurations.len(), 1);
        let r = &c.configurations[0];
        assert_eq!((r.name.as_str(), r.main_class.as_str(), r.args.as_str(), r.vm_args.as_str(), r.env.as_str(), r.profiles.as_str()), ("Api (dev)", "com.ex.App", "--debug \"x y\"", "-Xmx1g", "DB=local", "dev"));
        assert_eq!(r.vm_words(), vec!["-Xmx1g", "-Dspring.profiles.active=dev"]);
        assert_eq!(r.arg_words(), vec!["--debug", "x y"]);
        assert_eq!(r.env_prefix(), "env DB=local ");
        assert_eq!(c.for_class("com.ex.App").map(|x| x.name.as_str()), Some("Api (dev)"));
        assert!(c.for_class("com.ex.Outra").is_none());
        // Saved, it is read from .glove (the launch.json is not read again).
        let mut c2 = c.clone();
        c2.configurations[0].args = "--outro".into();
        c2.save(&d).unwrap();
        assert_eq!(RunConfigs::load(&d).configurations[0].args, "--outro");
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(RunConfig { profiles: "dev".into(), args: "--a b".into(), ..Default::default() }.build_options(false), " -Dspring-boot.run.profiles=dev -Dspring-boot.run.arguments='--a b' -Dexec.args='--a b'");
    }
}
