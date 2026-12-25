//! The web projects (code-06): the official creators (Next.js, Vite with its templates,
//! Angular, SvelteKit, Nuxt) as command lines that ask nothing, the package manager of the
//! machine, what is done to the project after its creator (Tailwind in a Vite project) and
//! the full stack: a Spring Boot in `backend/` and a front-end in `frontend/`, with the proxy
//! of the development server to the API, the CORS of Spring for it and "Rodar tudo".

use glove_config::tr;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Creator {
    Next,
    Vite,
    Angular,
    SvelteKit,
    Nuxt,
}

pub const CREATORS: [Creator; 5] = [Creator::Next, Creator::Vite, Creator::Angular, Creator::SvelteKit, Creator::Nuxt];

/// The frameworks of `create vite`: (template, name).
pub const VITE: [(&str, &str); 7] = [("react", "React"), ("vue", "Vue"), ("svelte", "Svelte"), ("preact", "Preact"), ("solid", "Solid"), ("lit", "Lit"), ("vanilla", "JavaScript puro")];

impl Creator {
    pub fn name(self) -> &'static str {
        match self {
            Creator::Next => "Next.js",
            Creator::Vite => "Vite",
            Creator::Angular => "Angular",
            Creator::SvelteKit => "SvelteKit",
            Creator::Nuxt => "Nuxt",
        }
    }

    /// The port of its development server.
    pub fn port(self) -> u16 {
        match self {
            Creator::Next | Creator::Nuxt => 3000,
            Creator::Vite | Creator::SvelteKit => 5173,
            Creator::Angular => 4200,
        }
    }

    pub fn has_typescript_choice(self) -> bool {
        matches!(self, Creator::Next | Creator::Vite | Creator::SvelteKit)
    }

    pub fn has_tailwind(self) -> bool {
        matches!(self, Creator::Next | Creator::Vite | Creator::SvelteKit)
    }

    /// The oldest Node.js its current version runs on.
    pub fn min_node(self) -> (u32, u32) {
        match self {
            Creator::SvelteKit => (22, 17),
            Creator::Next => (20, 9),
            _ => (20, 19),
        }
    }

    pub fn has_eslint(self) -> bool {
        matches!(self, Creator::Next | Creator::SvelteKit)
    }
}

/// The version of the Node.js of the machine (`node --version`), None without it.
pub fn node_version() -> Option<(u32, u32)> {
    let out = std::process::Command::new("node").arg("--version").output().ok()?;
    let v = String::from_utf8_lossy(&out.stdout);
    let mut it = v.trim().trim_start_matches('v').split('.').map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next()??))
}

/// The package managers the machine has (npm first).
pub fn package_managers() -> Vec<&'static str> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    ["npm", "pnpm", "yarn", "bun"].into_iter().filter(|p| std::env::split_paths(&path).any(|d| d.join(p).is_file())).collect()
}

#[derive(Clone, Debug)]
pub struct WebOptions {
    pub creator: Creator,
    pub name: String,
    pub parent: PathBuf,
    pub pm: String,
    pub typescript: bool,
    pub tailwind: bool,
    pub eslint: bool,
    /// Next: the App Router and the `src/` folder.
    pub app_router: bool,
    pub src_dir: bool,
    /// Vite: the template (react, vue…).
    pub vite: String,
    /// Angular: the style (css, scss) and the routes.
    pub style: String,
    pub routing: bool,
    /// The creator makes a git repository (not in the frontend/ of a full stack).
    pub git: bool,
    /// The Node.js of the machine (the Angular 22 wants the 22.22: an older one gets the 21).
    pub node: Option<(u32, u32)>,
}

impl WebOptions {
    pub fn new(creator: Creator, name: &str, parent: &Path) -> Self {
        WebOptions {
            creator,
            name: name.into(),
            parent: parent.into(),
            pm: package_managers().first().copied().unwrap_or("npm").into(),
            typescript: true,
            tailwind: true,
            eslint: true,
            app_router: true,
            src_dir: true,
            vite: "react".into(),
            style: "css".into(),
            routing: true,
            git: true,
            node: node_version(),
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.parent.join(&self.name)
    }
}

/// `npx pkg` in the package manager.
fn exec(pm: &str, pkg: &str) -> String {
    match pm {
        "pnpm" => format!("pnpm dlx {pkg}"),
        "yarn" => format!("yarn dlx {pkg}"),
        "bun" => format!("bunx {pkg}"),
        _ => format!("npx --yes {pkg}"),
    }
}

/// `npm create x` in the package manager (npm passes the options after `--`).
fn create(pm: &str, pkg: &str, args: &str) -> String {
    match pm {
        "npm" => format!("npm create --yes {pkg} -- {args}"),
        _ => format!("{pm} create {pkg} {args}"),
    }
}

fn install(pm: &str, dev: &[&str]) -> String {
    let pkgs = dev.join(" ");
    match pm {
        "npm" => format!("npm install -D {pkgs}"),
        "bun" => format!("bun add -d {pkgs}"),
        _ => format!("{pm} add -D {pkgs}"),
    }
}

fn q(s: &str) -> String {
    crate::core::java::sh_quote(s)
}

/// The command line (for the shell, in the parent folder) that creates the project, asking
/// nothing.
pub fn command(o: &WebOptions) -> String {
    let n = q(&o.name);
    let pm = o.pm.as_str();
    let yn = |b: bool, yes: &str, no: &str| if b { yes.to_string() } else { no.to_string() };
    match o.creator {
        Creator::Next => {
            let mut a = vec![n.clone(), yn(o.typescript, "--ts", "--js"), yn(o.tailwind, "--tailwind", "--no-tailwind"), yn(o.eslint, "--eslint", "--no-eslint"), yn(o.app_router, "--app", "--no-app"), yn(o.src_dir, "--src-dir", "--no-src-dir")];
            a.push("--import-alias '@/*'".into());
            a.push(format!("--use-{pm}"));
            if !o.git {
                a.push("--disable-git".into());
            }
            a.push("--yes".into());
            format!("{} {}", exec(pm, "create-next-app@latest"), a.join(" "))
        }
        Creator::Vite => {
            let t = if o.typescript && o.vite != "vanilla" { format!("{}-ts", o.vite) } else if o.vite == "vanilla" && o.typescript { "vanilla-ts".into() } else { o.vite.clone() };
            let mut c = format!("{} && cd {n} && {pm} install", create(pm, "vite@latest", &format!("{n} --template {t} --no-interactive")));
            if o.tailwind {
                c.push_str(&format!(" && {}", install(pm, &["tailwindcss", "@tailwindcss/vite"])));
            }
            c
        }
        Creator::Angular => {
            let mut a = vec![n.clone(), "--defaults".into(), format!("--style={}", o.style), "--ssr=false".into(), format!("--package-manager={pm}"), "--interactive=false".into()];
            a.push(yn(o.routing, "--routing", "--routing=false"));
            if !o.git {
                a.push("--skip-git".into());
            }
            let cli = if o.node.is_some_and(|n| n < (22, 22)) { "@angular/cli@21" } else { "@angular/cli@latest" };
            // The npm 9 (the Debian's) breaks installing the Angular ("edgesOut"): it installs
            // after, without the strict peers.
            if pm == "npm" {
                a.push("--skip-install".into());
                return format!("{} new {} && cd {n} && npm install --legacy-peer-deps", exec(pm, cli), a.join(" "));
            }
            format!("{} new {}", exec(pm, cli), a.join(" "))
        }
        Creator::SvelteKit => {
            let mut adds = Vec::new();
            if o.tailwind {
                adds.push("tailwindcss=plugins:none");
            }
            if o.eslint {
                adds.push("eslint");
            }
            let add = if adds.is_empty() { "--no-add-ons".to_string() } else { format!("--add {}", adds.join(" ")) };
            format!("{} create {n} --template minimal --types {} {add} --install {pm}", exec(pm, "sv@latest"), if o.typescript { "ts" } else { "jsdoc" })
        }
        Creator::Nuxt => format!("{} {n} --template minimal --packageManager {pm} --gitInit {} --no-modules", exec(pm, "create-nuxt@latest"), o.git),
    }
}

/// Inserts `what` right after the first `marker` of the file (the object of the
/// configuration). False when the marker is not there.
fn insert_after(path: &Path, marker: &str, what: &str) -> bool {
    let Ok(t) = std::fs::read_to_string(path) else { return false };
    let Some(k) = t.find(marker) else { return false };
    let at = k + marker.len();
    let new = format!("{}{what}{}", &t[..at], &t[at..]);
    std::fs::write(path, new).is_ok()
}

fn first_file(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    names.iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// What is done after the creator: Tailwind CSS in a Vite project (the plugin and the
/// `@import`).
pub fn after_create(o: &WebOptions) -> Result<(), String> {
    let dir = o.dir();
    if !dir.join("package.json").is_file() {
        return Err(tr!("O criador não terminou: falta o package.json.").to_string());
    }
    if o.creator == Creator::Vite && o.tailwind {
        if let Some(cfg) = first_file(&dir, &["vite.config.ts", "vite.config.js", "vite.config.mts", "vite.config.mjs"]) {
            let t = std::fs::read_to_string(&cfg).unwrap_or_default();
            if !t.contains("@tailwindcss/vite") {
                let t = format!("import tailwindcss from '@tailwindcss/vite'\n{t}");
                let t = t.replacen("plugins: [", "plugins: [tailwindcss(), ", 1);
                std::fs::write(&cfg, t).map_err(|e| e.to_string())?;
            }
        }
        // The first CSS the template imports.
        let css = first_file(&dir, &["src/index.css", "src/style.css", "src/app.css", "src/styles.css"]);
        match css {
            Some(c) => {
                let t = std::fs::read_to_string(&c).unwrap_or_default();
                if !t.contains("@import \"tailwindcss\"") {
                    std::fs::write(&c, format!("@import \"tailwindcss\";\n\n{t}")).map_err(|e| e.to_string())?;
                }
            }
            None => {
                let _ = std::fs::create_dir_all(dir.join("src"));
                std::fs::write(dir.join("src/tailwind.css"), "@import \"tailwindcss\";\n").map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// The first file to open in a new project.
pub fn main_file(o: &WebOptions) -> PathBuf {
    let dir = o.dir();
    let cands: &[&str] = match o.creator {
        Creator::Next => &["src/app/page.tsx", "app/page.tsx", "src/app/page.js", "app/page.js", "src/pages/index.tsx", "pages/index.tsx", "src/pages/index.js", "pages/index.js"],
        Creator::Vite => &["src/App.tsx", "src/App.jsx", "src/App.vue", "src/App.svelte", "src/app.tsx", "src/app.jsx", "src/main.ts", "src/main.js", "src/my-element.ts", "src/my-element.js", "index.html"],
        Creator::Angular => &["src/app/app.ts", "src/app/app.component.ts", "src/main.ts"],
        Creator::SvelteKit => &["src/routes/+page.svelte"],
        Creator::Nuxt => &["app/app.vue", "app.vue"],
    };
    first_file(&dir, cands).unwrap_or_else(|| dir.join("package.json"))
}

// ----------------------------------------------------------------------
// Full stack
// ----------------------------------------------------------------------

/// Wires a full stack project (`dir/backend` with Spring Boot, `dir/frontend` with the
/// front-end): the proxy of `/api` to the port 8080, the CORS of Spring in the `dev`
/// profile, an example endpoint, and "Rodar tudo" in `.glove/code/run.json`.
pub fn wire_full_stack(dir: &Path, front: Creator, package: &str, pm: &str) -> Result<(), String> {
    let fe = dir.join("frontend");
    let be = dir.join("backend");
    let api = "http://localhost:8080";
    // The proxy of the development server.
    match front {
        Creator::Next => {
            let cfg = first_file(&fe, &["next.config.ts", "next.config.mjs", "next.config.js"]).ok_or("next.config")?;
            let rewrites = format!("\n  async rewrites() {{\n    return [{{ source: \"/api/:path*\", destination: \"{api}/api/:path*\" }}];\n  }},");
            let t = std::fs::read_to_string(&cfg).unwrap_or_default();
            if !t.contains("rewrites") {
                let marker = if t.contains("NextConfig = {") { "NextConfig = {" } else { "nextConfig = {" };
                if !insert_after(&cfg, marker, &rewrites) {
                    return Err(format!("{}: no config object", cfg.display()));
                }
            }
        }
        Creator::Vite | Creator::SvelteKit => {
            let cfg = first_file(&fe, &["vite.config.ts", "vite.config.js", "vite.config.mts", "vite.config.mjs"]).ok_or("vite.config")?;
            let t = std::fs::read_to_string(&cfg).unwrap_or_default();
            if !t.contains("proxy") && !insert_after(&cfg, "defineConfig({", &format!("\n  server: {{ proxy: {{ \"/api\": \"{api}\" }} }},")) {
                return Err(format!("{}: no defineConfig", cfg.display()));
            }
        }
        Creator::Angular => {
            std::fs::write(fe.join("proxy.conf.json"), serde_json::to_string_pretty(&json!({ "/api": { "target": api, "secure": false } })).unwrap()).map_err(|e| e.to_string())?;
            let p = fe.join("angular.json");
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            if let Some(projects) = v["projects"].as_object_mut() {
                for (_, proj) in projects.iter_mut() {
                    let serve = &mut proj["architect"]["serve"];
                    if serve.is_object() {
                        if !serve["options"].is_object() {
                            serve["options"] = json!({});
                        }
                        serve["options"]["proxyConfig"] = json!("proxy.conf.json");
                    }
                }
            }
            std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap() + "\n").map_err(|e| e.to_string())?;
        }
        Creator::Nuxt => {
            let cfg = first_file(&fe, &["nuxt.config.ts", "nuxt.config.js"]).ok_or("nuxt.config")?;
            if !insert_after(&cfg, "defineNuxtConfig({", &format!("\n  routeRules: {{ \"/api/**\": {{ proxy: \"{api}/api/**\" }} }},")) {
                return Err(format!("{}: no defineNuxtConfig", cfg.display()));
            }
        }
    }
    // Spring: the example endpoint and the CORS of the dev profile.
    let pkg_dir = be.join("src/main/java").join(package.replace('.', "/"));
    std::fs::create_dir_all(&pkg_dir).map_err(|e| e.to_string())?;
    let port = front.port();
    std::fs::write(
        pkg_dir.join("ApiController.java"),
        format!(
            "package {package};\n\nimport java.util.Map;\n\nimport org.springframework.web.bind.annotation.GetMapping;\nimport org.springframework.web.bind.annotation.RequestMapping;\nimport org.springframework.web.bind.annotation.RestController;\n\n@RestController\n@RequestMapping(\"/api\")\npublic class ApiController {{\n\n    @GetMapping(\"/hello\")\n    public Map<String, String> hello() {{\n        return Map.of(\"message\", \"Olá do Spring Boot\");\n    }}\n}}\n"
        ),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        pkg_dir.join("DevCorsConfig.java"),
        format!(
            "package {package};\n\nimport org.springframework.context.annotation.Configuration;\nimport org.springframework.context.annotation.Profile;\nimport org.springframework.web.servlet.config.annotation.CorsRegistry;\nimport org.springframework.web.servlet.config.annotation.WebMvcConfigurer;\n\n/** O servidor de desenvolvimento do front-end pode chamar a API (só no perfil dev). */\n@Configuration\n@Profile(\"dev\")\npublic class DevCorsConfig implements WebMvcConfigurer {{\n\n    @Override\n    public void addCorsMappings(CorsRegistry registry) {{\n        registry.addMapping(\"/api/**\").allowedOrigins(\"http://localhost:{port}\").allowedMethods(\"*\");\n    }}\n}}\n"
        ),
    )
    .map_err(|e| e.to_string())?;
    // "Rodar tudo": the back-end with the dev profile and the development server.
    let back = if be.join("mvnw").is_file() {
        "./mvnw spring-boot:run -Dspring-boot.run.profiles=dev".to_string()
    } else if be.join("gradlew").is_file() {
        "./gradlew bootRun --args='--spring.profiles.active=dev'".to_string()
    } else {
        "mvn spring-boot:run -Dspring-boot.run.profiles=dev".to_string()
    };
    let front_cmd = format!("{pm} run dev");
    let mut confs = crate::core::runconf::RunConfigs::load(dir);
    confs.compounds.retain(|c| c.name != run_all());
    confs.compounds.push(crate::core::runconf::Compound {
        name: run_all().into(),
        parts: vec![
            crate::core::runconf::Part { name: "backend".into(), dir: "backend".into(), command: back },
            crate::core::runconf::Part { name: "frontend".into(), dir: "frontend".into(), command: front_cmd },
        ],
    });
    confs.save(dir).map_err(|e| e.to_string())?;
    // A README that says how.
    let readme = dir.join("README.md");
    if !readme.exists() {
        let _ = std::fs::write(
            &readme,
            format!(
                "# {}\n\n{}\n",
                dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                tr!("- `backend/`: Spring Boot (porta 8080), com a API em `/api`.\n- `frontend/`: {} (porta {}); o servidor de desenvolvimento repassa `/api` ao back-end.\n\nNo Glove Code: PROJETO ▸ {} liga os dois.", front.name(), port, run_all())
            ),
        );
    }
    let gi = dir.join(".gitignore");
    if !gi.exists() {
        let _ = std::fs::write(gi, "node_modules/\ntarget/\nbuild/\n.next/\ndist/\n.glove/\n");
    }
    Ok(())
}

/// The name of the compound of a full stack (in the language of the person).
pub fn run_all() -> &'static str {
    tr!("Rodar tudo")
}

/// The address of a development server in what the terminal shows (`Local: http://localhost:5173/`).
pub fn dev_url(text: &str) -> Option<String> {
    let mut found = None;
    for l in text.lines() {
        let l = strip_ansi(l);
        for pre in ["http://localhost:", "http://127.0.0.1:", "https://localhost:", "http://[::1]:", "http://0.0.0.0:"] {
            if let Some(k) = l.find(pre) {
                let rest = &l[k..];
                let end = rest.find(|c: char| c.is_whitespace() || c == ')' || c == ']' && !rest.starts_with("http://[") || c == '"' || c == '\'' || c == ',').unwrap_or(rest.len());
                let url = rest[..end].trim_end_matches(['.', ',', ';']).replace("0.0.0.0", "localhost");
                let port_ok = url.split(':').nth(2).map(|p| p.chars().take_while(|c| c.is_ascii_digit()).count() > 0).unwrap_or(false);
                if port_ok && !url.contains(":8080/api") {
                    found = Some(url);
                }
            }
        }
    }
    found
}

/// Whether something answers at the port of the address (on this machine).
pub fn listening(url: &str) -> bool {
    let Some(port) = url.rsplit_once(':').map(|(_, p)| p.chars().take_while(char::is_ascii_digit).collect::<String>()).and_then(|p| p.parse::<u16>().ok()) else { return false };
    let t = std::time::Duration::from_millis(40);
    ["127.0.0.1", "::1"].iter().any(|h| h.parse::<std::net::IpAddr>().is_ok_and(|ip| std::net::TcpStream::connect_timeout(&std::net::SocketAddr::new(ip, port), t).is_ok()))
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            if c.is_ascii_alphabetic() {
                esc = false;
            }
            continue;
        }
        if c == '\u{1b}' {
            esc = true;
            continue;
        }
        out.push(c);
    }
    out
}

/// A place in the code in a line of the output of a web tool: `src/app/page.tsx:12:5`,
/// `src/main.ts(12,5)` (tsc), `./src/App.vue:3:1`, `at file:///…/x.js:4:2`. The file, its
/// line and its column (1-based), relative to the folder the tool ran in.
pub fn web_source_ref(line: &str, at: usize) -> Option<(PathBuf, usize, Option<usize>)> {
    const EXTS: [&str; 16] = [".tsx", ".ts", ".jsx", ".js", ".mjs", ".cjs", ".mts", ".cts", ".vue", ".svelte", ".astro", ".css", ".scss", ".less", ".html", ".json"];
    let line = strip_ansi(line);
    let mut best: Option<(usize, (PathBuf, usize, Option<usize>))> = None;
    for ext in EXTS {
        let mut from = 0;
        while let Some(k) = line[from..].find(ext).map(|k| k + from) {
            from = k + ext.len();
            let end = k + ext.len();
            let rest = &line[end..];
            let (sep, close) = match rest.chars().next() {
                Some(':') => (':', None),
                Some('(') => (',', Some(')')),
                _ => continue,
            };
            let rest = &rest[1..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let Ok(l) = digits.parse::<usize>() else { continue };
            let after = &rest[digits.len()..];
            let col = after.strip_prefix(sep).and_then(|a| a.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok());
            let _ = close;
            let start = line[..k].rfind(|c: char| c.is_whitespace() || c == '(' || c == '"' || c == '\'' || c == '[').map_or(0, |s| s + 1);
            let name = line[start..end].trim_start_matches("file://");
            if name.is_empty() || name.starts_with("http") {
                continue;
            }
            let dist = if at < start { start - at } else { at.saturating_sub(end + digits.len() + 1) };
            if best.as_ref().is_none_or(|b| dist < b.0) {
                best = Some((dist, (PathBuf::from(name.trim_start_matches("./")), l, col)));
            }
        }
    }
    best.map(|b| b.1)
}

/// The packages of a monorepo (the workspaces of npm and yarn, the pnpm-workspace.yaml) and
/// the folders right under the project with their own package.json (`frontend/`).
pub fn packages(root: &Path) -> Vec<PathBuf> {
    let mut globs: Vec<String> = Vec::new();
    if let Some(v) = std::fs::read_to_string(root.join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let ws = v.get("workspaces").map(|w| if w.is_array() { w.clone() } else { w["packages"].clone() });
        globs.extend(ws.and_then(|w| w.as_array().cloned()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)));
    }
    if let Ok(t) = std::fs::read_to_string(root.join("pnpm-workspace.yaml")) {
        let mut inside = false;
        for l in t.lines() {
            let tl = l.trim();
            if tl.starts_with("packages:") {
                inside = true;
                continue;
            }
            if inside {
                if let Some(g) = tl.strip_prefix("- ") {
                    globs.push(g.trim().trim_matches(['"', '\'']).to_string());
                } else if !tl.is_empty() && !tl.starts_with('#') && !l.starts_with(' ') {
                    inside = false;
                }
            }
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for g in globs {
        if g.starts_with('!') {
            continue;
        }
        let g = g.trim_end_matches('/');
        if let Some(base) = g.strip_suffix("/**").or(g.strip_suffix("/*")) {
            for e in std::fs::read_dir(root.join(base)).into_iter().flatten().flatten() {
                if e.path().join("package.json").is_file() {
                    out.push(e.path());
                }
            }
        } else if root.join(g).join("package.json").is_file() {
            out.push(root.join(g));
        }
    }
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let p = e.path();
        let n = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() && n != "node_modules" && !n.starts_with('.') && p.join("package.json").is_file() && !out.contains(&p) {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// The Prettier of a project: `node_modules/prettier` from the file's folder up, when the
/// project has a configuration of it or names it in its package.json.
pub fn prettier_of(file: &Path) -> Option<PathBuf> {
    const CONF: [&str; 12] = [".prettierrc", ".prettierrc.json", ".prettierrc.yml", ".prettierrc.yaml", ".prettierrc.json5", ".prettierrc.js", ".prettierrc.cjs", ".prettierrc.mjs", "prettier.config.js", "prettier.config.cjs", "prettier.config.mjs", ".prettierrc.toml"];
    let mut d = file.parent();
    let mut wanted = false;
    while let Some(p) = d {
        if CONF.iter().any(|c| p.join(c).is_file()) || std::fs::read_to_string(p.join("package.json")).is_ok_and(|t| t.contains("\"prettier\"")) {
            wanted = true;
        }
        let lib = p.join("node_modules/prettier");
        if wanted && lib.join("package.json").is_file() {
            return Some(lib);
        }
        if p.join(".git").exists() && !wanted {
            return None;
        }
        d = p.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_lines_ask_nothing() {
        let mut o = WebOptions::new(Creator::Next, "loja", Path::new("/tmp"));
        o.pm = "npm".into();
        assert_eq!(command(&o), "npx --yes create-next-app@latest loja --ts --tailwind --eslint --app --src-dir --import-alias '@/*' --use-npm --yes");
        o.creator = Creator::Vite;
        o.vite = "vue".into();
        assert_eq!(command(&o), "npm create --yes vite@latest -- loja --template vue-ts --no-interactive && cd loja && npm install && npm install -D tailwindcss @tailwindcss/vite");
        o.creator = Creator::Angular;
        o.node = Some((24, 15));
        assert!(command(&o).starts_with("npx --yes @angular/cli@latest new loja --defaults --style=css"));
        o.pm = "pnpm".into();
        o.creator = Creator::SvelteKit;
        assert_eq!(command(&o), "pnpm dlx sv@latest create loja --template minimal --types ts --add tailwindcss=plugins:none eslint --install pnpm");
    }

    #[test]
    fn finds_the_address_and_the_places_in_the_output() {
        assert_eq!(dev_url("  \u{1b}[32m➜\u{1b}[39m  Local:   \u{1b}[36mhttp://localhost:\u{1b}[1m5173\u{1b}[22m/\u{1b}[39m\n"), Some("http://localhost:5173/".into()));
        assert_eq!(dev_url("   - Local:        http://localhost:3000\n   - Network: http://192.168.0.2:3000"), Some("http://localhost:3000".into()));
        assert_eq!(web_source_ref("./src/app/page.tsx:12:5", 3), Some((PathBuf::from("src/app/page.tsx"), 12, Some(5))));
        assert_eq!(web_source_ref("src/main.ts(7,3): error TS2322: Type", 2), Some((PathBuf::from("src/main.ts"), 7, Some(3))));
        assert_eq!(web_source_ref("Error: x at file:///home/a/app.js:4:2", 20), Some((PathBuf::from("/home/a/app.js"), 4, Some(2))));
    }

    #[test]
    fn wires_a_vite_full_stack() {
        let d = std::env::temp_dir().join(format!("glove-web-fs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("frontend")).unwrap();
        std::fs::create_dir_all(d.join("backend")).unwrap();
        std::fs::write(d.join("frontend/vite.config.ts"), "import { defineConfig } from 'vite'\nexport default defineConfig({\n  plugins: [react()],\n})\n").unwrap();
        wire_full_stack(&d, Creator::Vite, "com.ex.loja", "npm").unwrap();
        let v = std::fs::read_to_string(d.join("frontend/vite.config.ts")).unwrap();
        assert!(v.contains("server: { proxy: { \"/api\": \"http://localhost:8080\" } },"), "{v}");
        assert!(std::fs::read_to_string(d.join("backend/src/main/java/com/ex/loja/DevCorsConfig.java")).unwrap().contains("http://localhost:5173"));
        let c = crate::core::runconf::RunConfigs::load(&d);
        assert_eq!(c.compounds[0].parts.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_packages_of_a_monorepo() {
        let d = std::env::temp_dir().join(format!("glove-web-mono-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for p in ["packages/a", "packages/b", "apps/web", "node_modules/x"] {
            std::fs::create_dir_all(d.join(p)).unwrap();
            std::fs::write(d.join(p).join("package.json"), "{}").unwrap();
        }
        std::fs::write(d.join("package.json"), r#"{"workspaces": ["packages/*"]}"#).unwrap();
        std::fs::write(d.join("pnpm-workspace.yaml"), "packages:\n  - 'apps/*'\n").unwrap();
        let p: Vec<String> = packages(&d).iter().map(|p| p.strip_prefix(&d).unwrap().display().to_string()).collect();
        assert_eq!(p, vec!["apps/web", "packages/a", "packages/b"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
