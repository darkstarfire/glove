//! The language servers Glove Code knows: how to find each one, how to start it (with the
//! options it needs) and how to install it in the user's folder
//! (`~/.local/share/glove/code/servers/`), without the administrator password.
//!
//! The Java one (jdtls, from the Eclipse) starts with `java` directly, with a workspace of its
//! own per project in `~/.cache/glove/code/jdtls/` and the Lombok agent (Spring projects use it).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    /// An npm package (installed with its own prefix).
    Npm(&'static str),
    /// The Eclipse JDT language server, with Lombok.
    Jdtls,
    /// Only by hand (the hint says how).
    Manual(&'static str),
    /// Inside the Glove Code itself (it starts itself as the server).
    Builtin,
    /// From a Zed extension: its code says the command (and downloads the server).
    Extension,
}

pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub langs: &'static [&'static str],
    /// The program, by name (found in the PATH or in the folder of the servers).
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub install: Install,
}

pub const KNOWN: &[Spec] = &[
    Spec { id: "jdtls", name: "Eclipse JDT (Java)", langs: &["java"], program: "java", args: &[], install: Install::Jdtls },
    Spec { id: "typescript", name: "TypeScript e JavaScript", langs: &["typescript", "javascript"], program: "typescript-language-server", args: &["--stdio"], install: Install::Npm("typescript-language-server typescript") },
    Spec { id: "vue", name: "Vue", langs: &["vue"], program: "vue-language-server", args: &["--stdio"], install: Install::Npm("@vue/language-server @vue/typescript-plugin typescript-language-server typescript") },
    Spec { id: "svelte", name: "Svelte", langs: &["svelte"], program: "svelteserver", args: &["--stdio"], install: Install::Npm("svelte-language-server") },
    Spec { id: "css", name: "CSS", langs: &["css"], program: "vscode-css-language-server", args: &["--stdio"], install: Install::Npm("vscode-langservers-extracted") },
    Spec { id: "html", name: "HTML", langs: &["html"], program: "vscode-html-language-server", args: &["--stdio"], install: Install::Npm("vscode-langservers-extracted") },
    Spec { id: "json", name: "JSON", langs: &["json", "jsonc"], program: "vscode-json-language-server", args: &["--stdio"], install: Install::Npm("vscode-langservers-extracted") },
    Spec { id: "yaml", name: "YAML", langs: &["yaml"], program: "yaml-language-server", args: &["--stdio"], install: Install::Npm("yaml-language-server") },
    Spec { id: "bash", name: "Bash", langs: &["shellscript"], program: "bash-language-server", args: &["start"], install: Install::Npm("bash-language-server") },
    Spec { id: "python", name: "Python (Pyright)", langs: &["python"], program: "pyright-langserver", args: &["--stdio"], install: Install::Npm("pyright") },
    Spec { id: "rust", name: "Rust", langs: &["rust"], program: "rust-analyzer", args: &[], install: Install::Manual("rustup component add rust-analyzer") },
    Spec { id: "go", name: "Go", langs: &["go"], program: "gopls", args: &[], install: Install::Manual("go install golang.org/x/tools/gopls@latest") },
    Spec { id: "clangd", name: "C e C++", langs: &["c", "cpp"], program: "clangd", args: &[], install: Install::Manual("apt install clangd") },
    Spec { id: "kotlin", name: "Kotlin", langs: &["kotlin"], program: "kotlin-language-server", args: &[], install: Install::Manual("") },
    Spec { id: "lemminx", name: "XML", langs: &["xml"], program: "lemminx", args: &[], install: Install::Manual("") },
    Spec { id: "spring-properties", name: "Spring Boot (propriedades)", langs: &["spring-properties"], program: "spring-properties", args: &[], install: Install::Builtin },
    Spec { id: "dockerfile", name: "Dockerfile", langs: &["dockerfile"], program: "docker-langserver", args: &["--stdio"], install: Install::Npm("dockerfile-language-server-nodejs") },
];

/// The servers that go with the main one of a file, when the project uses them: their
/// problems, completions and fixes are given with the main one's.
pub const EXTRA: &[Spec] = &[
    Spec { id: "eslint", name: "ESLint", langs: &["javascript", "typescript"], program: "vscode-eslint-language-server", args: &["--stdio"], install: Install::Npm("vscode-langservers-extracted") },
    // The TypeScript of a .vue: the tsserver of the project with the plugin of the Vue (the
    // Vue server asks it what it needs).
    Spec { id: "typescript", name: "TypeScript e JavaScript", langs: &["vue"], program: "typescript-language-server", args: &["--stdio"], install: Install::Npm("typescript-language-server typescript") },
    Spec { id: "angular", name: "Angular", langs: &["typescript", "html"], program: "ngserver", args: &["--stdio"], install: Install::Npm("@angular/language-server") },
    Spec { id: "tailwindcss", name: "Tailwind CSS", langs: &["html", "css", "javascript", "typescript", "vue", "svelte"], program: "tailwindcss-language-server", args: &["--stdio"], install: Install::Npm("@tailwindcss/language-server") },
];

const ESLINT_FLAT: &[&str] = &["eslint.config.js", "eslint.config.mjs", "eslint.config.cjs", "eslint.config.ts", "eslint.config.mts", "eslint.config.cts"];
const ESLINT_OLD: &[&str] = &[".eslintrc", ".eslintrc.js", ".eslintrc.cjs", ".eslintrc.json", ".eslintrc.yml", ".eslintrc.yaml"];
const TAILWIND: &[&str] = &["tailwind.config.js", "tailwind.config.cjs", "tailwind.config.mjs", "tailwind.config.ts"];

/// The folder (from the file up to the project) that has one of these files, or a
/// package.json that names `dep`.
fn uses(path: &Path, root: &Path, files: &[&str], dep: &str) -> Option<PathBuf> {
    let mut d = path.parent();
    while let Some(p) = d {
        if files.iter().any(|f| p.join(f).is_file()) || std::fs::read_to_string(p.join("package.json")).is_ok_and(|t| t.contains(dep)) {
            return Some(p.to_path_buf());
        }
        if p == root {
            break;
        }
        d = p.parent();
    }
    None
}

/// The extra servers of a file: ESLint in a project with its configuration, Tailwind CSS in
/// one that uses it.
pub fn extras_for(path: &Path, lang: &str, root: &Path) -> Vec<&'static Spec> {
    EXTRA
        .iter()
        .filter(|s| s.langs.contains(&lang))
        .filter(|s| match s.id {
            "eslint" => uses(path, root, &[ESLINT_FLAT, ESLINT_OLD].concat(), "\"eslintConfig\"").is_some(),
            "tailwindcss" => uses(path, root, TAILWIND, "\"tailwindcss\"").is_some(),
            "typescript" => true,
            "angular" => uses(path, root, &["angular.json"], "\"@angular/core\"").is_some(),
            _ => false,
        })
        .collect()
}

/// The settings of ESLint as the VS Code sends them (it asks them with the section "").
fn eslint_settings(root: &Path) -> Value {
    let flat = ESLINT_FLAT.iter().any(|f| root.join(f).is_file());
    // The experimental way (FlatESLint) is only for the ESLint before 8.57: the 10 does not
    // have it any more, and the server then lints nothing.
    let version: Vec<u32> = root
        .ancestors()
        .find_map(|d| std::fs::read_to_string(d.join("node_modules/eslint/package.json")).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["version"].as_str().map(|s| s.split('.').filter_map(|x| x.parse().ok()).collect()))
        .unwrap_or_default();
    let old = version.len() >= 2 && (version[0], version[1]) < (8, 57);
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    json!({
        "validate": "on",
        "packageManager": "npm",
        "useESLintClass": false,
        "experimental": { "useFlatConfig": flat && old },
        "useFlatConfig": flat,
        "codeAction": { "disableRuleComment": { "enable": true, "location": "separateLine" }, "showDocumentation": { "enable": true } },
        "codeActionOnSave": { "enable": false, "mode": "all" },
        "format": false,
        "quiet": false,
        "onIgnoredFiles": "off",
        "options": {},
        "rulesCustomizations": [],
        "run": "onType",
        "problems": { "shortenToSingleLine": false },
        "nodePath": null,
        "workspaceFolder": { "name": name, "uri": super::lsp::uri(root) },
        "workingDirectory": { "mode": "location" },
    })
}

/// The schemas of the configuration files of the web (as the VS Code knows them): what each
/// key is, the completion of the keys and the errors of the values.
fn json_schemas() -> Value {
    const S: &[(&[&str], &str)] = &[
        (&["package.json"], "https://json.schemastore.org/package.json"),
        (&["tsconfig.json", "tsconfig.*.json", "tsconfig-*.json"], "https://json.schemastore.org/tsconfig.json"),
        (&["jsconfig.json", "jsconfig.*.json"], "https://json.schemastore.org/jsconfig.json"),
        (&[".eslintrc", ".eslintrc.json"], "https://json.schemastore.org/eslintrc.json"),
        (&[".prettierrc", ".prettierrc.json"], "https://json.schemastore.org/prettierrc.json"),
        (&[".babelrc", ".babelrc.json", "babel.config.json"], "https://json.schemastore.org/babelrc.json"),
        (&["vercel.json"], "https://openapi.vercel.sh/vercel.json"),
        (&["turbo.json"], "https://turborepo.com/schema.json"),
        (&["angular.json"], "https://raw.githubusercontent.com/angular/angular-cli/main/packages/angular/cli/lib/config/schema.json"),
        (&["nest-cli.json"], "https://json.schemastore.org/nest-cli.json"),
        (&["deno.json", "deno.jsonc"], "https://raw.githubusercontent.com/denoland/deno/main/cli/schemas/config-file.v1.json"),
        (&["composer.json"], "https://getcomposer.org/schema.json"),
        (&[".swcrc"], "https://swc.rs/schema.json"),
        (&["lerna.json"], "https://json.schemastore.org/lerna.json"),
        (&["components.json"], "https://ui.shadcn.com/schema.json"),
    ];
    Value::Array(S.iter().map(|(files, url)| json!({ "fileMatch": files, "url": url })).collect())
}

pub fn for_lang(lang: &str) -> Option<&'static Spec> {
    KNOWN.iter().find(|s| s.langs.contains(&lang)).or_else(|| extension_servers().into_iter().find(|s| s.langs.contains(&lang)))
}

/// The servers the installed extensions bring (`[language_servers.<id>]` of an extension with
/// code): the program of each is `<extension>/<server>`.
static EXT_SERVERS: std::sync::RwLock<Vec<&'static Spec>> = std::sync::RwLock::new(Vec::new());

pub fn extension_servers() -> Vec<&'static Spec> {
    EXT_SERVERS.read().map(|v| v.clone()).unwrap_or_default()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Reads the servers of the extensions again (at the start and after the store changes).
pub fn reload_extension_servers() {
    let old = extension_servers();
    let mut out: Vec<&'static Spec> = Vec::new();
    for ext in super::extensions::installed() {
        if !ext.has_code() {
            continue;
        }
        for (sid, entry) in &ext.manifest.language_servers {
            let program = format!("{}/{sid}", ext.manifest.id);
            let langs: Vec<String> = entry.all_languages().iter().map(|n| super::extensions::lang_id(n)).collect();
            if let Some(o) = old.iter().find(|o| o.program == program && o.langs.iter().map(|x| x.to_string()).eq(langs.iter().cloned())) {
                out.push(o);
                continue;
            }
            let name = if entry.name.is_empty() { sid.clone() } else { entry.name.clone() };
            let langs: Vec<&'static str> = langs.into_iter().map(leak).collect();
            out.push(Box::leak(Box::new(Spec {
                id: leak(format!("ext:{program}")),
                name: leak(name),
                langs: Box::leak(langs.into_boxed_slice()),
                program: leak(program),
                args: &[],
                install: Install::Extension,
            })));
        }
    }
    if let Ok(mut v) = EXT_SERVERS.write() {
        *v = out;
    }
}

/// Where the command an extension gave for a server is kept (`work/<extension>/`).
fn ext_cache(spec: &Spec) -> Option<PathBuf> {
    let (ext, server) = spec.program.split_once('/')?;
    Some(super::wasm_ext::work_dir(ext)?.join(format!(".glove-server-{server}.json")))
}

/// The extension's code runs (it may download the server) and its command is kept.
fn install_from_extension(spec: &Spec, say: &dyn Fn(String)) -> Result<(), String> {
    let (ext_id, server) = spec.program.split_once('/').ok_or("servidor de extensão sem nome")?;
    let ext = super::extensions::installed().into_iter().find(|e| e.manifest.id == ext_id).ok_or_else(|| format!("a extensão {ext_id} não está instalada"))?;
    say(format!("Rodando a extensão {}…", ext.manifest.name));
    let engine = wasmtime::Engine::default();
    let root = home();
    let mut w = super::wasm_ext::WasmExtension::load(&engine, ext_id, &ext.dir, &root).map_err(|e| format!("a extensão {ext_id} não carregou: {e}"))?;
    say(format!("Instalando {} (pela extensão)…", spec.name));
    let (program, args, env) = w.language_server_command(server).map_err(|e| {
        let st = w.status().join("; ");
        if st.is_empty() { e } else { format!("{e} ({st})") }
    })?;
    let init = w.initialization_options(server).unwrap_or(Value::Null);
    let settings = w.workspace_configuration(server).unwrap_or(Value::Null);
    let cache = ext_cache(spec).ok_or("sem pasta de dados")?;
    let v = json!({ "program": program, "args": args, "env": env, "init": init, "settings": settings });
    std::fs::write(&cache, serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())
}

/// The command kept for a server of an extension.
fn ext_launch(spec: &Spec) -> Option<Launch> {
    let v: Value = serde_json::from_slice(&std::fs::read(ext_cache(spec)?).ok()?).ok()?;
    let program = PathBuf::from(v["program"].as_str()?);
    let program = if program.is_absolute() { program } else { find_program(&program.to_string_lossy())? };
    if !program.is_file() {
        return None;
    }
    let args = v["args"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let mut env: Vec<(String, String)> = vec![("PATH".to_string(), server_path_env())];
    if let Some(a) = v["env"].as_array() {
        for p in a {
            if let (Some(k), Some(val)) = (p[0].as_str(), p[1].as_str()) {
                env.retain(|(x, _)| x != k);
                env.push((k.to_string(), val.to_string()));
            }
        }
    }
    Some(Launch { program, args, env, init: v["init"].clone(), settings: v["settings"].clone() })
}

/// The server of a file: by its language, but the properties of Spring Boot have their own.
pub fn for_file(path: &Path, lang: &str) -> Option<&'static Spec> {
    if super::springls::is_spring_config(path) {
        return by_id("spring-properties");
    }
    for_lang(lang)
}

pub fn by_id(id: &str) -> Option<&'static Spec> {
    KNOWN.iter().chain(EXTRA).find(|s| s.id == id).or_else(|| extension_servers().into_iter().find(|s| s.id == id))
}

/// A path of the settings: `~/` is the home.
pub fn expand_home(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(p),
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// `~/.local/share/glove/code/servers`.
pub fn servers_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("glove/code/servers")
}

pub fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("glove/code")
}

/// The folders where programs are looked for: the npm prefix of the servers, then the PATH
/// and the usual places of the tools (cargo, go, ~/.local/bin).
fn search_path() -> Vec<PathBuf> {
    let mut v = vec![servers_dir().join("npm/bin")];
    if let Some(p) = std::env::var_os("PATH") {
        v.extend(std::env::split_paths(&p));
    }
    let h = home();
    v.extend([h.join(".local/bin"), h.join(".cargo/bin"), h.join("go/bin"), PathBuf::from("/usr/local/bin"), PathBuf::from("/usr/bin")]);
    v
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return p.is_file().then_some(p);
    }
    search_path().into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// PATH for the servers (npm servers run with `node`, found there too).
pub fn server_path_env() -> String {
    std::env::join_paths(search_path()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// How to start a server.
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub init: Value,
    pub settings: Value,
}

/// The jdtls installed by Glove Code (the newest folder), or one in the system.
pub fn jdtls_home() -> Option<PathBuf> {
    let base = servers_dir().join("jdtls");
    let cur = base.join("current");
    if cur.join("plugins").is_dir() {
        return Some(cur);
    }
    for sys in ["/usr/share/java/jdtls", "/opt/jdtls", "/usr/lib/jdtls"] {
        let p = PathBuf::from(sys);
        if p.join("plugins").is_dir() {
            return Some(p);
        }
    }
    None
}

/// The Java version jdtls needs to run (its bundles of the Eclipse platform ask for it).
pub const JDTLS_JAVA: u32 = 25;

/// The major version of a `java` (`java -version` says `version "21.0.5"`), once per path.
pub fn java_major(java: &Path) -> Option<u32> {
    use std::sync::Mutex;
    static CACHE: Mutex<Vec<(PathBuf, Option<u32>)>> = Mutex::new(Vec::new());
    if let Some((_, v)) = CACHE.lock().ok()?.iter().find(|(p, _)| p == java) {
        return *v;
    }
    let out = std::process::Command::new(java).arg("-version").output().ok();
    let v = out.and_then(|o| {
        let text = String::from_utf8_lossy(&o.stderr).into_owned();
        let q = text.split('"').nth(1)?.to_string();
        let mut parts = q.split(['.', '-', '+']);
        let first: u32 = parts.next()?.parse().ok()?;
        // "1.8.0" is Java 8.
        if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
    });
    if let Ok(mut c) = CACHE.lock() {
        c.push((java.to_path_buf(), v));
    }
    v
}

/// The Java that runs jdtls: the one Glove Code installed with it, or the system's when it
/// is new enough.
pub fn jdtls_java() -> Option<PathBuf> {
    let own = servers_dir().join("jdtls/jre/bin/java");
    if own.is_file() {
        return Some(own);
    }
    find_program("java").filter(|j| java_major(j).is_some_and(|v| v >= JDTLS_JAVA))
}

/// The JDKs of the system (`/usr/lib/jvm`), for the projects to build with: (major, folder),
/// the one of the `java` in the PATH first.
pub fn system_jdks() -> Vec<(u32, PathBuf)> {
    let mut out: Vec<(u32, PathBuf)> = Vec::new();
    let default = find_program("java").and_then(|j| std::fs::canonicalize(j).ok()).and_then(|j| j.parent()?.parent().map(Path::to_path_buf));
    // Where the JDKs are: the packages of the system, SDKMAN!, the IntelliJ (~/.jdks), /opt
    // and JAVA_HOME.
    let mut places: Vec<PathBuf> = Vec::new();
    let mut parents = vec![PathBuf::from("/usr/lib/jvm"), PathBuf::from("/opt"), PathBuf::from("/usr/local")];
    let home = home();
    parents.push(home.join(".sdkman/candidates/java"));
    parents.push(home.join(".jdks"));
    parents.push(home.join(".local/share/glove/code/jdks"));
    for p in parents {
        for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
            places.push(e.path());
        }
    }
    if let Some(j) = std::env::var_os("JAVA_HOME") {
        places.push(PathBuf::from(j));
    }
    for e in places {
        let Ok(dir) = std::fs::canonicalize(&e) else { continue };
        if out.iter().any(|(_, d)| *d == dir) || !dir.join("bin/javac").is_file() {
            continue;
        }
        let release = std::fs::read_to_string(dir.join("release")).unwrap_or_default();
        let Some(v) = release.lines().find_map(|l| l.strip_prefix("JAVA_VERSION=")) else { continue };
        let v = v.trim_matches('"');
        let major = v.split('.').next().and_then(|x| x.parse::<u32>().ok()).map(|m| if m == 1 { v.split('.').nth(1).and_then(|x| x.parse().ok()).unwrap_or(m) } else { m });
        if let Some(m) = major {
            out.push((m, dir));
        }
    }
    out.sort_by_key(|(m, d)| (Some(d) != default.as_ref(), std::cmp::Reverse(*m)));
    out
}

fn launcher_jar(home: &Path) -> Option<PathBuf> {
    std::fs::read_dir(home.join("plugins")).ok()?.flatten().map(|e| e.path()).find(|p| {
        let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        n.starts_with("org.eclipse.equinox.launcher_") && n.ends_with(".jar")
    })
}

fn maven_over_gradle(root: &Path) -> bool {
    root.join("pom.xml").is_file() && ["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"].iter().any(|f| root.join(f).is_file())
}

/// A short name of the project folder for its jdtls workspace (the folder name and a hash).
fn workspace_for(root: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    // Maven chosen over Gradle (see `jdtls_settings`): a workspace of its own, so that one
    // imported with Gradle before is imported again.
    if maven_over_gradle(root) {
        "maven".hash(&mut h);
    }
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "root".into());
    cache_dir().join("jdtls").join(format!("{name}-{:016x}", h.finish()))
}

/// The options of jdtls as the VS Code extension sends them (`java.*`).
pub fn java_settings() -> Value {
    let jdks = system_jdks();
    let runtimes: Vec<Value> = jdks.iter().enumerate().map(|(i, (m, d))| json!({ "name": if *m <= 8 { format!("JavaSE-1.{m}") } else { format!("JavaSE-{m}") }, "path": d, "default": i == 0 })).collect();
    let mut v = java_settings_base();
    v["java"]["configuration"]["runtimes"] = Value::Array(runtimes);
    if let Some((_, d)) = jdks.first() {
        v["java"]["jdt"]["ls"]["java"]["home"] = json!(d);
    }
    v
}

/// The settings of jdtls for a folder: an IntelliJ project without Maven or Gradle gets where
/// its modules have the code and the libraries.
pub fn jdtls_settings(root: &Path) -> Value {
    let mut settings = java_settings();
    // Maven and Gradle in the same folder (the spring-petclinic): Maven, as the Java panel. The
    // Gradle one may want a toolchain that the machine lacks (Java 17 with only 21), and then
    // nothing works; the Maven one builds with the JDK there is.
    if maven_over_gradle(root) {
        settings["java"]["import"]["gradle"]["enabled"] = json!(false);
    }
    if let Some(p) = super::intellij::settings(root) {
        for (k, v) in p.as_object().into_iter().flatten() {
            settings["java"]["project"][k] = v.clone();
        }
    }
    settings
}

fn java_settings_base() -> Value {
    json!({
        "java": {
            "import": { "maven": { "enabled": true }, "gradle": { "enabled": true, "wrapper": { "enabled": true } }, "exclusions": ["**/node_modules/**", "**/.metadata/**", "**/archetype-resources/**", "**/META-INF/maven/**"] },
            "configuration": { "updateBuildConfiguration": "automatic" },
            "autobuild": { "enabled": true },
            "maven": { "downloadSources": true },
            "eclipse": { "downloadSources": true },
            "referencesCodeLens": { "enabled": true },
            "implementationsCodeLens": { "enabled": true },
            "signatureHelp": { "enabled": true, "description": { "enabled": true } },
            "contentProvider": { "preferred": "fernflower" },
            "format": { "enabled": true, "insertSpaces": true, "tabSize": 4 },
            "saveActions": { "organizeImports": false },
            "sources": { "organizeImports": { "starThreshold": 99, "staticStarThreshold": 99 } },
            "completion": {
                "enabled": true,
                "guessMethodArguments": "insertBestGuessedArguments",
                "importOrder": ["#", "java", "javax", "org", "com", ""],
                "favoriteStaticMembers": [
                    "org.junit.Assert.*", "org.junit.Assume.*", "org.junit.jupiter.api.Assertions.*", "org.junit.jupiter.api.Assumptions.*",
                    "org.junit.jupiter.api.DynamicContainer.*", "org.junit.jupiter.api.DynamicTest.*", "org.mockito.Mockito.*", "org.mockito.ArgumentMatchers.*",
                    "org.mockito.Answers.*", "org.hamcrest.Matchers.*", "org.assertj.core.api.Assertions.*",
                    "org.springframework.test.web.servlet.request.MockMvcRequestBuilders.*", "org.springframework.test.web.servlet.result.MockMvcResultMatchers.*"
                ],
                "filteredTypes": ["java.awt.*", "com.sun.*", "sun.*", "jdk.*", "org.graalvm.*", "io.micrometer.shaded.*"],
                "postfix": { "enabled": true },
                "chain": { "enabled": false },
                "matchCase": "firstLetter",
                "lazyResolveTextEdit": { "enabled": true }
            },
            "inlayHints": { "parameterNames": { "enabled": "literals" } },
            "codeGeneration": { "generateComments": false, "useBlocks": true, "hashCodeEquals": { "useJava7Objects": true }, "toString": { "codeStyle": "STRING_CONCATENATION" } },
            "errors": { "incompleteClasspath": { "severity": "warning" } },
            "symbols": { "includeSourceMethodDeclarations": true },
            "edit": { "validateAllOpenBuffersOnChanges": true }
        }
    })
}

pub fn launch(spec: &Spec, root: &Path) -> Option<Launch> {
    let mut env = vec![("PATH".to_string(), server_path_env())];
    // The projects build with the JDK of the system (jdtls may run on its own Java).
    if spec.install == Install::Jdtls {
        if let Some((_, d)) = system_jdks().first() {
            env.push(("JAVA_HOME".to_string(), d.display().to_string()));
        }
    }
    if spec.install == Install::Jdtls {
        let home = jdtls_home()?;
        let java = jdtls_java()?;
        let jar = launcher_jar(&home)?;
        let ws = workspace_for(root);
        let _ = std::fs::create_dir_all(&ws);
        // The configuration folder is written by jdtls: a copy of its own per user install.
        let config = home.join("config_linux");
        let mut args = vec![
            "-Declipse.application=org.eclipse.jdt.ls.core.id1".to_string(),
            "-Dosgi.bundles.defaultStartLevel=4".into(),
            "-Declipse.product=org.eclipse.jdt.ls.core.product".into(),
            "-Dosgi.checkConfiguration=true".into(),
            "-Dlog.level=ERROR".into(),
            "-Xms256m".into(),
            "-Xmx2G".into(),
            "-XX:+UseParallelGC".into(),
            "-XX:GCTimeRatio=4".into(),
            "-XX:AdaptiveSizePolicyWeight=90".into(),
            "-Dsun.zip.disableMemoryMapping=true".into(),
        ];
        let lombok = servers_dir().join("jdtls/lombok.jar");
        if lombok.is_file() {
            args.push(format!("-javaagent:{}", lombok.display()));
        }
        args.extend(["--add-modules=ALL-SYSTEM".to_string(), "--add-opens".into(), "java.base/java.util=ALL-UNNAMED".into(), "--add-opens".into(), "java.base/java.lang=ALL-UNNAMED".into()]);
        args.extend(["-jar".to_string(), jar.display().to_string(), "-configuration".into(), config.display().to_string(), "-data".into(), ws.display().to_string()]);
        let settings = jdtls_settings(root);
        let init = json!({
            "bundles": [],
            "workspaceFolders": [super::lsp::uri(root)],
            "settings": settings,
            "extendedClientCapabilities": {
                "progressReportProvider": false,
                "classFileContentsSupport": true,
                "overrideMethodsPromptSupport": true,
                "hashCodeEqualsPromptSupport": true,
                "advancedOrganizeImportsSupport": false,
                "generateToStringPromptSupport": true,
                "advancedGenerateAccessorsSupport": true,
                "generateConstructorsPromptSupport": true,
                "generateDelegateMethodsPromptSupport": true,
                "advancedExtractRefactoringSupport": false,
                "moveRefactoringSupport": true,
                "clientHoverProvider": false,
                "clientDocumentSymbolProvider": false,
                "gradleChecksumWrapperPromptSupport": false,
                "resolveAdditionalTextEditsSupport": true,
                "inferSelectionSupport": [],
                "onCompletionItemSelectedCommand": null
            },
            "triggerFiles": []
        });
        return Some(Launch { program: java, args, env, init, settings });
    }
    if spec.install == Install::Extension {
        return ext_launch(spec);
    }
    if spec.install == Install::Builtin {
        env.push(("GLOVE_CODE_SERVER".to_string(), spec.program.to_string()));
        return Some(Launch { program: std::env::current_exe().ok()?, args: Vec::new(), env, init: Value::Null, settings: Value::Null });
    }
    let program = find_program(spec.program)?;
    let mut init = Value::Null;
    // The TypeScript server looks for the tsserver only in the project and beside itself: a
    // project without its own typescript uses the one installed with the server. The
    // TypeScript 7 has no tsserver: it is a server itself (`tsc --lsp --stdio`).
    if spec.id == "typescript" && !root.join("node_modules/typescript/lib/tsserver.js").is_file() {
        if let Some(lib) = tsserver_lib(&program) {
            init = json!({ "tsserver": { "path": lib.join("tsserver.js") } });
        } else if let Some(native) = ts_native(&root.join("node_modules")).or_else(|| ts_installed(&program).and_then(|m| ts_native(&m))) {
            return Some(Launch { program: native, args: vec!["--lsp".into(), "--stdio".into()], env, init, settings: Value::Null });
        }
    }
    // A project of the Vue: the tsserver with the plugin of the Vue (from the project, or the
    // one installed with the Vue server).
    if spec.id == "typescript" && std::fs::read_to_string(root.join("package.json")).is_ok_and(|t| t.contains("\"vue\"")) {
        let plugin_dir = |base: &Path| base.ancestors().find(|p| p.join("node_modules/@vue/typescript-plugin/package.json").is_file()).map(Path::to_path_buf);
        let loc = plugin_dir(&root.join("x")).or_else(|| find_program("vue-language-server").and_then(|p| std::fs::canonicalize(p).ok()).and_then(|p| plugin_dir(&p)));
        if let Some(loc) = loc {
            if !init.is_object() {
                init = json!({});
            }
            init["plugins"] = json!([{ "name": "@vue/typescript-plugin", "location": loc, "languages": ["vue"] }]);
        }
    }
    // The Angular server finds the typescript and itself by the folders it is given.
    if spec.id == "angular" {
        let own = std::fs::canonicalize(&program).ok().and_then(|p| p.ancestors().find(|a| a.file_name().is_some_and(|n| n == "node_modules")).map(Path::to_path_buf)).unwrap_or_default();
        let modules = root.join("node_modules");
        let probe = format!("{},{}", modules.display(), own.display());
        let args = vec!["--stdio".into(), "--tsProbeLocations".into(), probe.clone(), "--ngProbeLocations".into(), probe];
        return Some(Launch { program, args, env, init, settings: Value::Null });
    }
    let settings = match spec.id {
        // ESLint works from the folder of its configuration.
        "eslint" => eslint_settings(&uses(&root.join("x"), root, &[ESLINT_FLAT, ESLINT_OLD].concat(), "\"eslintConfig\"").unwrap_or_else(|| root.to_path_buf())),
        "tailwindcss" => json!({ "tailwindCSS": { "emmetCompletions": false, "validate": true }, "editor": { "tabSize": 2 } }),
        // The servers of the VS Code ask their settings and break on none (the CSS one does
        // not give the problems): the defaults of the VS Code.
        "css" => {
            let lint = json!({ "validate": true, "lint": { "compatibleVendorPrefixes": "ignore", "vendorPrefix": "warning", "duplicateProperties": "ignore", "emptyRules": "warning", "importStatement": "ignore", "boxModel": "ignore", "universalSelector": "ignore", "zeroUnits": "ignore", "fontFaceProperties": "warning", "hexColorLength": "error", "argumentsInColorFunction": "error", "unknownProperties": "warning", "validProperties": [], "ieHack": "ignore", "unknownVendorSpecificProperties": "ignore", "propertyIgnoredDueToDisplay": "warning", "important": "ignore", "float": "ignore", "idSelector": "ignore", "unknownAtRules": "warning" } });
            let mut lint = lint;
            lint["format"] = json!({ "enable": true, "newlineBetweenSelectors": true, "newlineBetweenRules": true, "spaceAroundSelectorSeparator": false, "braceStyle": "collapse", "preserveNewLines": true });
            json!({ "css": lint, "scss": lint, "less": lint })
        }
        "html" => json!({ "html": { "validate": { "scripts": true, "styles": true }, "autoClosingTags": true, "suggest": { "html5": true }, "format": { "enable": true, "wrapLineLength": 120, "unformatted": "wbr", "indentInnerHtml": false, "preserveNewLines": true, "indentHandlebars": false, "endWithNewline": false, "extraLiners": "head, body, /html", "wrapAttributes": "auto" } }, "css": { "validate": true }, "javascript": { "validate": { "enable": true } } }),
        "json" => json!({ "json": { "validate": { "enable": true }, "format": { "enable": true }, "schemas": json_schemas() }, "http": { "proxy": "", "proxyStrictSSL": true } }),
        _ => Value::Null,
    };
    // The servers of the VS Code format only when asked to at the start.
    let init = match spec.id {
        // The JSON one fetches the schemas of the web by itself (else it asks the client).
        "json" if init.is_null() => json!({ "provideFormatter": true, "handledSchemaProtocols": ["file", "http", "https"] }),
        "css" | "html" if init.is_null() => json!({ "provideFormatter": true }),
        _ => init,
    };
    Some(Launch { program, args: spec.args.iter().map(|a| a.to_string()).collect(), env, init, settings })
}

/// The `node_modules` with the typescript installed beside the server.
fn ts_installed(program: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(program).unwrap_or_else(|_| program.to_path_buf());
    real.ancestors().find(|p| p.file_name().is_some_and(|n| n == "node_modules") && p.join("typescript/package.json").is_file()).map(Path::to_path_buf)
}

/// The program of the TypeScript 7 (native) in a `node_modules`: the `@typescript/typescript-<os>-<arch>`
/// beside the typescript or inside it.
fn ts_native(modules: &Path) -> Option<PathBuf> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        a => a,
    };
    let name = format!("typescript-{}-{arch}", std::env::consts::OS);
    [modules.join("typescript/node_modules/@typescript").join(&name), modules.join("@typescript").join(&name)].into_iter().map(|d| d.join("lib/tsc")).find(|p| p.is_file())
}

/// The `lib` of the typescript installed beside the server (`…/lib/node_modules/typescript/lib`).
fn tsserver_lib(program: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(program).unwrap_or_else(|_| program.to_path_buf());
    let mut d = real.parent();
    while let Some(p) = d {
        let lib = p.join("typescript/lib");
        if p.file_name().is_some_and(|n| n == "node_modules") && lib.join("tsserver.js").is_file() {
            return Some(lib);
        }
        let lib = p.join("lib/node_modules/typescript/lib");
        if lib.join("tsserver.js").is_file() {
            return Some(lib);
        }
        d = p.parent();
    }
    None
}

pub fn installed(spec: &Spec) -> bool {
    match spec.install {
        Install::Jdtls => jdtls_home().is_some() && jdtls_java().is_some(),
        Install::Builtin => true,
        Install::Extension => ext_launch(spec).is_some(),
        _ => find_program(spec.program).is_some(),
    }
}

/// Runs a command and gives its error output when it fails.
fn run(cmd: &mut std::process::Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string())
    }
}

fn fetch(url: &str) -> Result<String, String> {
    let out = std::process::Command::new("curl").args(["-fsSL", "--max-time", "60", url]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("{url}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The newest version of the milestones of jdtls (as "1.64.0"), from the list of the folder.
pub fn newest_version(listing: &str) -> Option<String> {
    let mut best: Option<(Vec<u32>, String)> = None;
    for part in listing.split(['"', '\'', '>', '<', '/']) {
        let nums: Vec<u32> = part.split('.').map(|x| x.parse().unwrap_or(u32::MAX)).collect();
        if nums.len() == 3 && nums.iter().all(|n| *n != u32::MAX) && best.as_ref().is_none_or(|b| nums > b.0) {
            best = Some((nums, part.to_string()));
        }
    }
    best.map(|b| b.1)
}

/// Installs the server (blocking: call it in a thread). `say` tells how it goes.
pub fn install(spec: &Spec, say: &dyn Fn(String)) -> Result<(), String> {
    match spec.install {
        Install::Manual(hint) => Err(if hint.is_empty() { format!("{}: instale pelo gerenciador de pacotes", spec.name) } else { hint.to_string() }),
        Install::Npm(pkgs) => {
            let npm = find_program("npm").ok_or("npm não encontrado (instale o Node.js)")?;
            let prefix = servers_dir().join("npm");
            std::fs::create_dir_all(&prefix).map_err(|e| e.to_string())?;
            say(format!("npm install {pkgs}"));
            run(std::process::Command::new(npm).arg("install").arg("-g").arg("--prefix").arg(&prefix).args(pkgs.split_whitespace()).env("PATH", server_path_env()))
        }
        Install::Jdtls => {
            let base = "https://download.eclipse.org/jdtls/milestones/";
            say("Procurando a versão mais nova do jdtls…".into());
            let version = newest_version(&fetch(base)?).ok_or("não achei as versões do jdtls")?;
            let dir = servers_dir().join("jdtls");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            if !dir.join(&version).join("plugins").is_dir() {
                let listing = fetch(&format!("{base}{version}/"))?;
                let tar = listing.split(['"', '\'', '>', '<']).find(|p| p.starts_with("jdt-language-server-") && p.ends_with(".tar.gz")).ok_or("não achei o arquivo do jdtls")?.to_string();
                let sum = fetch(&format!("{base}{version}/{tar}.sha256"))?;
                let sum = sum.split_whitespace().next().unwrap_or("").to_lowercase();
                let file = dir.join(&tar);
                say(format!("Baixando o jdtls {version} (50 MB)…"));
                run(std::process::Command::new("curl").args(["-fsSL", "--max-time", "900", "-o"]).arg(&file).arg(format!("{base}{version}/{tar}")))?;
                let got = std::process::Command::new("sha256sum").arg(&file).output().map_err(|e| e.to_string())?;
                let got = String::from_utf8_lossy(&got.stdout).split_whitespace().next().unwrap_or("").to_string();
                if sum.len() == 64 && got != sum {
                    let _ = std::fs::remove_file(&file);
                    return Err("o arquivo baixado do jdtls não confere com a soma da Eclipse".into());
                }
                say("Descompactando…".into());
                let dest = dir.join(&version);
                let _ = std::fs::remove_dir_all(&dest);
                std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
                run(std::process::Command::new("tar").arg("xzf").arg(&file).arg("-C").arg(&dest))?;
                let _ = std::fs::remove_file(&file);
                let cur = dir.join("current");
                let _ = std::fs::remove_file(&cur);
                std::os::unix::fs::symlink(&version, &cur).map_err(|e| e.to_string())?;
            }
            // jdtls runs on a recent Java: when the system's is older, a JRE of its own.
            let system_ok = find_program("java").is_some_and(|j| java_major(&j).is_some_and(|v| v >= JDTLS_JAVA));
            if !system_ok && !dir.join("jre/bin/java").is_file() {
                install_jre(&dir, say)?;
            }
            say("Baixando o Lombok…".into());
            let part = dir.join("lombok.jar.part");
            match run(std::process::Command::new("curl").args(["-fsSL", "--max-time", "300", "-o"]).arg(&part).arg("https://projectlombok.org/downloads/lombok.jar")) {
                Ok(()) => {
                    let _ = std::fs::rename(&part, dir.join("lombok.jar"));
                }
                Err(_) => {
                    let _ = std::fs::remove_file(&part);
                }
            }
            // Old versions go away.
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if n != version && n != "current" && n != "lombok.jar" && n != "jre" && e.path().is_dir() {
                        let _ = std::fs::remove_dir_all(e.path());
                    }
                }
            }
            Ok(())
        }
        Install::Builtin => Ok(()),
        Install::Extension => install_from_extension(spec, say),
    }
}

/// A Temurin JRE (Adoptium) in `dir/jre`, checked by its sum.
fn install_jre(dir: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "aarch64",
        a => return Err(format!("sem Java {JDTLS_JAVA} para {a}")),
    };
    say(format!("Procurando o Java {JDTLS_JAVA} (Temurin) para o jdtls…"));
    let api = format!("https://api.adoptium.net/v3/assets/latest/{JDTLS_JAVA}/hotspot?os=linux&architecture={arch}&image_type=jre&vendor=eclipse");
    let v: Value = serde_json::from_str(&fetch(&api)?).map_err(|e| e.to_string())?;
    let pkg = &v[0]["binary"]["package"];
    let (Some(link), Some(sum)) = (pkg["link"].as_str(), pkg["checksum"].as_str()) else { return Err("a Adoptium não deu o Java".into()) };
    let mb = pkg["size"].as_u64().unwrap_or(0) / 1_048_576;
    let file = dir.join("jre.tar.gz");
    say(format!("Baixando o Java {JDTLS_JAVA} ({mb} MB)…"));
    run(std::process::Command::new("curl").args(["-fsSL", "--max-time", "1200", "-o"]).arg(&file).arg(link))?;
    let got = std::process::Command::new("sha256sum").arg(&file).output().map_err(|e| e.to_string())?;
    let got = String::from_utf8_lossy(&got.stdout).split_whitespace().next().unwrap_or("").to_string();
    if got != sum.to_lowercase() {
        let _ = std::fs::remove_file(&file);
        return Err("o Java baixado não confere com a soma da Adoptium".into());
    }
    say("Descompactando o Java…".into());
    let dest = dir.join("jre");
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let r = run(std::process::Command::new("tar").arg("xzf").arg(&file).arg("-C").arg(&dest).arg("--strip-components=1"));
    let _ = std::fs::remove_file(&file);
    r?;
    if !dest.join("bin/java").is_file() {
        return Err("o Java baixado veio sem bin/java".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_milestone() {
        let html = "<a href='1.9.0/'>1.9.0/</a> <a href='1.64.0/'>1.64.0/</a> <a href='1.62.0/'>1.62.0</a> <a href='latest.txt'>";
        assert_eq!(newest_version(html).as_deref(), Some("1.64.0"));
    }

    #[test]
    fn the_extra_servers_go_with_the_projects_that_use_them() {
        let d = std::env::temp_dir().join(format!("gcode-extras-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        let f = d.join("src/a.ts");
        assert!(extras_for(&f, "typescript", &d).is_empty());
        std::fs::write(d.join("eslint.config.js"), "export default []").unwrap();
        std::fs::write(d.join("package.json"), r#"{ "devDependencies": { "tailwindcss": "4" } }"#).unwrap();
        let ids: Vec<&str> = extras_for(&f, "typescript", &d).iter().map(|s| s.id).collect();
        assert_eq!(ids, vec!["eslint", "tailwindcss"]);
        assert_eq!(extras_for(&d.join("src/a.css"), "css", &d).iter().map(|s| s.id).collect::<Vec<_>>(), vec!["tailwindcss"]);
        assert_eq!(eslint_settings(&d)["useFlatConfig"], true);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_language_has_one_server() {
        assert_eq!(for_lang("java").unwrap().id, "jdtls");
        assert_eq!(for_lang("javascript").unwrap().id, "typescript");
        let mut seen = std::collections::HashSet::new();
        for s in KNOWN {
            assert!(seen.insert(s.id));
            // The built-in ones go by the name of the file (application.properties).
            if s.install == Install::Builtin {
                continue;
            }
            for l in s.langs {
                assert!(crate::core::lang::by_id(l).is_some(), "{l} is not a language");
            }
        }
        assert_eq!(for_file(Path::new("/p/src/main/resources/application-dev.yml"), "yaml").unwrap().id, "spring-properties");
        assert_eq!(for_file(Path::new("/p/config.yml"), "yaml").unwrap().id, "yaml");
        // The TypeScript of a .vue is the same server (the same id) as that of the .ts.
        for s in EXTRA.iter().filter(|s| s.id != "typescript") {
            assert!(seen.insert(s.id));
        }
    }
}
