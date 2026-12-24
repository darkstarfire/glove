//! What the Java panel shows of a project: the tasks of its build, its tests and their results
//! (the JUnit reports of Maven and Gradle), the endpoints and beans of Spring, read from the
//! sources (no server needed).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::java::{self, Build, RunMark};

/// What one source file has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileFacts {
    /// The full name of its class.
    pub class: String,
    /// The line (from 0) of the class with tests, and its test methods with their lines.
    pub tests: Option<(usize, Vec<(String, usize)>)>,
    pub main: Option<usize>,
    pub endpoints: Vec<Endpoint>,
    pub beans: Vec<Bean>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// GET, POST… (`*` for a `@RequestMapping` with no method).
    pub method: String,
    pub path: String,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bean {
    /// Controller, Service, Repository, Component, Configuration, Bean.
    pub kind: String,
    pub name: String,
    pub line: usize,
}

/// The sources of a project, read again only when they change.
#[derive(Default)]
pub struct Scan {
    pub files: HashMap<PathBuf, (SystemTime, FileFacts)>,
}

const SKIP: &[&str] = &["target", "build", "bin", "out", "node_modules", ".git", ".gradle", ".idea", ".settings", ".mvn"];

fn java_files(dir: &Path, out: &mut Vec<(PathBuf, SystemTime)>, depth: usize) {
    if depth > 24 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        let name = e.file_name();
        let name = name.to_string_lossy();
        if ft.is_dir() {
            if !name.starts_with('.') && !SKIP.contains(&name.as_ref()) {
                java_files(&p, out, depth + 1);
            }
        } else if name.ends_with(".java") {
            if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                out.push((p, m));
            }
        }
    }
}

impl Scan {
    /// Reads the files of `root` that changed since the last time; true when something did.
    pub fn refresh(&mut self, root: &Path) -> bool {
        let mut found = Vec::new();
        java_files(root, &mut found, 0);
        let mut changed = found.len() != self.files.len();
        let mut next = HashMap::with_capacity(found.len());
        for (p, m) in found {
            match self.files.remove(&p) {
                Some((old, facts)) if old == m => {
                    next.insert(p, (old, facts));
                }
                _ => {
                    changed = true;
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    let facts = file_facts(&text, &p);
                    next.insert(p, (m, facts));
                }
            }
        }
        changed |= !self.files.is_empty();
        self.files = next;
        changed
    }

    /// The files in order of their class.
    pub fn sorted(&self) -> Vec<(&PathBuf, &FileFacts)> {
        let mut v: Vec<_> = self.files.iter().map(|(p, (_, f))| (p, f)).collect();
        v.sort_by(|a, b| a.1.class.cmp(&b.1.class));
        v
    }
}

/// The value of the first string of an annotation's arguments (`("/x")`, `(value = "/x")`,
/// `(path = {"/x"})`); empty without one.
fn annotation_path(l: &str) -> String {
    let Some(args) = l.split_once('(').map(|(_, a)| a) else { return String::new() };
    let pick = |s: &str| -> Option<String> {
        let a = s.find('"')?;
        let b = s[a + 1..].find('"')?;
        Some(s[a + 1..a + 1 + b].to_string())
    };
    for key in ["value", "path"] {
        if let Some(i) = args.find(key) {
            let rest = &args[i + key.len()..];
            if rest.trim_start().starts_with('=') {
                return pick(rest).unwrap_or_default();
            }
        }
    }
    if args.trim_start().starts_with('"') || args.trim_start().starts_with('{') {
        return pick(args).unwrap_or_default();
    }
    String::new()
}

fn join_path(a: &str, b: &str) -> String {
    let a = a.trim_end_matches('/');
    let b = b.trim_start_matches('/');
    let p = match (a.is_empty(), b.is_empty()) {
        (true, true) => String::new(),
        (true, false) => b.to_string(),
        (false, true) => a.trim_start_matches('/').to_string(),
        (false, false) => format!("{}/{b}", a.trim_start_matches('/')),
    };
    format!("/{p}")
}

/// The name of the type a declaration line has (`public class Foo implements …` → Foo).
fn type_name(l: &str) -> Option<String> {
    let words: Vec<&str> = l.split(|c: char| c.is_whitespace() || c == '{' || c == '<' || c == '(').filter(|w| !w.is_empty()).collect();
    let i = words.iter().position(|w| ["class", "interface", "record", "enum"].contains(w))?;
    words.get(i + 1).map(|s| s.to_string())
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// What a Java file has: tests, `main`, endpoints and beans of Spring.
pub fn file_facts(text: &str, file: &Path) -> FileFacts {
    let mut f = FileFacts { class: java::class_of(text, file), ..Default::default() };
    for (line, m) in java::run_marks(text, file) {
        match m {
            RunMark::Main(_) => f.main = f.main.or(Some(line)),
            RunMark::Tests(_) => f.tests.get_or_insert((line, Vec::new())).0 = line,
            // A test of a nested class keeps its class: `Interna$metodo`.
            RunMark::Test(c, name) => {
                let name = match c.strip_prefix(&f.class).and_then(|r| r.strip_prefix('$')) {
                    Some(inner) => format!("{inner}${name}"),
                    None => name,
                };
                f.tests.get_or_insert((0, Vec::new())).1.push((name, line))
            }
            RunMark::Other(_) => {}
        }
    }
    if !text.contains('@') && !text.contains("Repository") {
        return f;
    }
    // Spring: the annotations before the class and its methods.
    let mut pending: Vec<String> = Vec::new();
    let mut class_prefix = String::new();
    let mut in_class = false;
    let mut controller = false;
    let mut in_comment = false;
    let mut depth: i32 = 0;
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if in_comment {
            in_comment = !l.contains("*/");
            continue;
        }
        if l.starts_with("/*") && !l.contains("*/") {
            in_comment = true;
            continue;
        }
        if l.starts_with("//") || l.starts_with('*') || l.is_empty() {
            continue;
        }
        let top = depth == 0 || (in_class && depth == 1);
        if l.starts_with('@') && top {
            pending.push(l.to_string());
            // An annotation and the declaration on one line.
            if !(l.contains(" class ") || l.contains(" interface ") || l.contains(" record ") || l.contains('(') && l.contains(')') && l.contains('{') && !l.starts_with("@RequestMapping")) {
                depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
                continue;
            }
        }
        if !in_class && depth == 0 && type_name(l).is_some() {
            let name = type_name(l).unwrap_or_default();
            in_class = true;
            for a in &pending {
                let an = a.trim_start_matches('@').split(|c: char| c == '(' || c.is_whitespace()).next().unwrap_or("");
                let kind = match an {
                    "RestController" | "Controller" => {
                        controller = true;
                        "Controller"
                    }
                    "Service" => "Service",
                    "Repository" => "Repository",
                    "Component" => "Component",
                    "Configuration" | "SpringBootApplication" | "AutoConfiguration" => "Configuration",
                    "RequestMapping" => {
                        class_prefix = annotation_path(a);
                        continue;
                    }
                    _ => continue,
                };
                if !f.beans.iter().any(|b| b.line == i) {
                    f.beans.push(Bean { kind: kind.into(), name: lower_first(&name), line: i });
                }
            }
            // A Spring Data interface is a bean too.
            if l.contains("interface ") && (l.contains("Repository<") || l.contains("JpaRepository") || l.contains("CrudRepository")) && !f.beans.iter().any(|b| b.line == i) {
                f.beans.push(Bean { kind: "Repository".into(), name: lower_first(&name), line: i });
            }
            pending.clear();
        } else if in_class && depth == 1 && !pending.is_empty() && l.contains('(') && !l.starts_with('@') {
            for a in &pending {
                let an = a.trim_start_matches('@').split(|c: char| c == '(' || c.is_whitespace()).next().unwrap_or("");
                let method = match an {
                    "GetMapping" => "GET",
                    "PostMapping" => "POST",
                    "PutMapping" => "PUT",
                    "DeleteMapping" => "DELETE",
                    "PatchMapping" => "PATCH",
                    "RequestMapping" => {
                        let m = ["GET", "POST", "PUT", "DELETE", "PATCH"].into_iter().find(|m| a.contains(&format!("RequestMethod.{m}")));
                        m.unwrap_or("*")
                    }
                    "Bean" => {
                        let name = annotation_path(a);
                        let name = if name.is_empty() { l.split('(').next().and_then(|b| b.split_whitespace().last()).unwrap_or("").to_string() } else { name };
                        f.beans.push(Bean { kind: "Bean".into(), name, line: i });
                        continue;
                    }
                    _ => continue,
                };
                if controller {
                    f.endpoints.push(Endpoint { method: method.into(), path: join_path(&class_prefix, &annotation_path(a)), line: i });
                }
            }
            pending.clear();
        } else if !l.starts_with('@') {
            pending.clear();
        }
        depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
        if depth <= 0 && in_class && l.contains('}') {
            in_class = false;
            depth = 0;
        }
    }
    f
}

/// How a test ended, as the report of the build says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed { message: String, trace: String },
    Skipped,
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e < 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let c = match ent {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let end = tag[i..].find('"')?;
    Some(unescape(&tag[i..i + end]))
}

/// The results of a JUnit XML report (Surefire, Gradle): `Class#method` → how it ended.
pub fn parse_report(xml: &str, out: &mut HashMap<String, Outcome>) {
    let mut rest = xml;
    while let Some(i) = rest.find("<testcase") {
        rest = &rest[i..];
        let Some(tag_end) = rest.find('>') else { break };
        let tag = &rest[..tag_end];
        let closed = tag.ends_with('/');
        let (body, next) = if closed {
            ("", &rest[tag_end + 1..])
        } else {
            match rest.find("</testcase>") {
                Some(e) => (&rest[tag_end + 1..e], &rest[e + 11..]),
                None => (&rest[tag_end + 1..], ""),
            }
        };
        let (Some(name), Some(class)) = (attr(tag, "name"), attr(tag, "classname")) else {
            rest = next;
            continue;
        };
        // A parameterized test is named `metodo(int)[1]` (Gradle) or `metodo{int}[1]`.
        let method = name.split(['(', '{', '[']).next().unwrap_or(&name).trim().to_string();
        let outcome = if let Some(f) = body.find("<failure").or_else(|| body.find("<error")) {
            let ftag = &body[f..body[f..].find('>').map(|e| f + e).unwrap_or(body.len())];
            let message = attr(ftag, "message").unwrap_or_default();
            let trace_start = f + ftag.len() + 1;
            let trace_end = body[trace_start.min(body.len())..].find("</").map(|e| trace_start + e).unwrap_or(body.len());
            let mut trace = unescape(body.get(trace_start..trace_end).unwrap_or(""));
            if let Some(c) = trace.strip_prefix("<![CDATA[") {
                trace = c.trim_end_matches("]]>").to_string();
            }
            Outcome::Failed { message, trace }
        } else if body.contains("<skipped") {
            Outcome::Skipped
        } else {
            Outcome::Passed
        };
        let key = format!("{class}#{method}");
        // A parameterized test failed when any of its runs did.
        if !matches!(out.get(&key), Some(Outcome::Failed { .. })) {
            out.insert(key, outcome);
        }
        rest = next;
    }
}

/// The folders where the builds of `root` (and of its modules) write their test reports.
pub fn report_dirs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(d: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        for sub in ["target/surefire-reports", "target/failsafe-reports", "build/test-results/test"] {
            let p = d.join(sub);
            if p.is_dir() {
                out.push(p);
            }
        }
        if depth >= 3 {
            return;
        }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if e.file_type().is_ok_and(|t| t.is_dir()) && !name.starts_with('.') && !SKIP.contains(&name.as_ref()) && name != "src" {
                let p = e.path();
                if p.join("pom.xml").is_file() || p.join("build.gradle").is_file() || p.join("build.gradle.kts").is_file() {
                    walk(&p, out, depth + 1);
                }
            }
        }
    }
    walk(root, &mut out, 0);
    out
}

/// When the reports last changed (to read them again).
pub fn reports_stamp(dirs: &[PathBuf]) -> Vec<(PathBuf, SystemTime)> {
    let mut v = Vec::new();
    for d in dirs {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "xml") {
                if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                    v.push((p, m));
                }
            }
        }
    }
    v.sort();
    v
}

pub fn read_reports(stamp: &[(PathBuf, SystemTime)]) -> HashMap<String, Outcome> {
    let mut out = HashMap::new();
    for (p, _) in stamp {
        if let Ok(x) = std::fs::read_to_string(p) {
            parse_report(&x, &mut out);
        }
    }
    out
}

/// The command that runs these tests (`Class` or `Class#method`), in the root of the build.
pub fn tests_command(build: Build, root: &Path, filters: &[String]) -> Option<String> {
    if filters.is_empty() {
        return java::test_command(build, root, None);
    }
    let t = java::tool(build, root);
    match build {
        Build::Maven => {
            // -Dtest=A#m1+m2,B
            let mut by_class: Vec<(String, Vec<String>)> = Vec::new();
            for f in filters {
                let (c, m) = f.split_once('#').map(|(c, m)| (c, Some(m))).unwrap_or((f, None));
                let simple = c.rsplit('.').next().unwrap_or(c).to_string();
                match by_class.iter_mut().find(|(k, _)| *k == simple) {
                    Some((_, ms)) => ms.extend(m.map(String::from)),
                    None => by_class.push((simple, m.map(String::from).into_iter().collect())),
                }
            }
            let spec: Vec<String> = by_class.into_iter().map(|(c, ms)| if ms.is_empty() { c } else { format!("{c}#{}", ms.join("+")) }).collect();
            Some(format!("{t} test -Dtest={} -Dsurefire.failIfNoSpecifiedTests=false", java::sh_quote(&spec.join(","))))
        }
        Build::Gradle => Some(format!("{t} test {}", filters.iter().map(|f| format!("--tests {}", java::sh_quote(&f.replace('#', ".")))).collect::<Vec<_>>().join(" "))),
        Build::Eclipse => None,
    }
}

/// The goals and tasks the panel offers, with their command line (after the tool).
pub fn build_tasks(build: Build, spring: bool) -> Vec<&'static str> {
    match build {
        Build::Maven => {
            let mut v = vec!["clean", "validate", "compile", "test", "package", "verify", "install", "clean install", "dependency:tree"];
            if spring {
                v.push("spring-boot:run");
            }
            v
        }
        Build::Gradle => {
            let mut v = vec!["clean", "build", "assemble", "check", "test", "jar", "dependencies"];
            if spring {
                v.extend(["bootRun", "bootJar"]);
            }
            v
        }
        Build::Eclipse => Vec::new(),
    }
}

/// The tasks `gradle tasks --all` lists (`nome - descrição`, under the group headers).
pub fn parse_gradle_tasks(out: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let mut lines = out.lines().peekable();
    while let Some(l) = lines.next() {
        // A group: its name and a line of dashes.
        if lines.peek().is_some_and(|n| !n.is_empty() && n.chars().all(|c| c == '-')) && !l.is_empty() {
            lines.next();
            for t in lines.by_ref() {
                if t.trim().is_empty() {
                    break;
                }
                let (name, desc) = t.split_once(" - ").unwrap_or((t, ""));
                let name = name.trim();
                if !name.is_empty() && !name.contains(' ') {
                    v.push((name.to_string(), desc.trim().to_string()));
                }
            }
        }
    }
    v
}

/// The port a Spring Boot application said it listens on.
pub fn spring_port(output: &str) -> Option<u16> {
    let mut port = None;
    for l in output.lines() {
        for key in ["started on port(s): ", "started on port ", "started on ports "] {
            if let Some(i) = l.find(key) {
                let digits: String = l[i + key.len()..].trim_start_matches('(').chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(p) = digits.parse() {
                    port = Some(p);
                }
            }
        }
    }
    port
}

/// The project uses Spring Boot.
pub fn is_spring(root: &Path) -> bool {
    ["pom.xml", "build.gradle", "build.gradle.kts"].iter().any(|f| std::fs::read_to_string(root.join(f)).is_ok_and(|t| t.contains("spring-boot")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_of_the_sources() {
        let t = r#"package com.ex.web;

import org.springframework.web.bind.annotation.*;

@RestController
@RequestMapping("/api/clientes")
public class ClienteController {
    private final ClienteService service;

    @GetMapping
    public List<Cliente> todos() { return service.todos(); }

    @GetMapping("/{id}")
    public Cliente um(@PathVariable Long id) {
        return service.um(id);
    }

    @PostMapping(value = "/novo")
    public Cliente novo(@RequestBody Cliente c) {
        return service.salvar(c);
    }

    @RequestMapping(path = "/velho", method = RequestMethod.DELETE)
    void velho() {}
}
"#;
        let f = file_facts(t, Path::new("/p/src/main/java/com/ex/web/ClienteController.java"));
        assert_eq!(f.class, "com.ex.web.ClienteController");
        let e: Vec<(String, String, usize)> = f.endpoints.iter().map(|e| (e.method.clone(), e.path.clone(), e.line)).collect();
        assert_eq!(
            e,
            vec![
                ("GET".into(), "/api/clientes".into(), 10),
                ("GET".into(), "/api/clientes/{id}".into(), 13),
                ("POST".into(), "/api/clientes/novo".into(), 18),
                ("DELETE".into(), "/api/clientes/velho".into(), 23),
            ]
        );
        assert_eq!(f.beans, vec![Bean { kind: "Controller".into(), name: "clienteController".into(), line: 6 }]);
        let c = "package a;\n@Configuration\npublic class Conf {\n    @Bean\n    public RestClient restClient() {\n        return RestClient.create();\n    }\n}\n";
        let f = file_facts(c, Path::new("/p/src/a/Conf.java"));
        assert_eq!(f.beans.iter().map(|b| (b.kind.as_str(), b.name.as_str())).collect::<Vec<_>>(), vec![("Configuration", "conf"), ("Bean", "restClient")]);
        let r = "package a;\nimport org.springframework.data.jpa.repository.JpaRepository;\npublic interface ClienteRepository extends JpaRepository<Cliente, Long> {\n}\n";
        assert_eq!(file_facts(r, Path::new("/p/ClienteRepository.java")).beans[0].kind, "Repository");
    }

    #[test]
    fn tests_and_reports() {
        let t = "package a;\nclass ContaTest {\n    @Test\n    void soma() {}\n    @Test void subtrai() {}\n}\n";
        let f = file_facts(t, Path::new("/p/ContaTest.java"));
        assert_eq!(f.tests, Some((1, vec![("soma".into(), 3), ("subtrai".into(), 4)])));
        let xml = r#"<?xml version="1.0"?>
<testsuite name="a.ContaTest" tests="3">
  <testcase name="soma" classname="a.ContaTest" time="0.01"/>
  <testcase name="subtrai" classname="a.ContaTest" time="0.02">
    <failure message="expected: &lt;1&gt; but was: &lt;2&gt;" type="org.opentest4j.AssertionFailedError"><![CDATA[org.opentest4j.AssertionFailedError: expected
	at a.ContaTest.subtrai(ContaTest.java:5)
]]></failure>
  </testcase>
  <testcase name="pula()" classname="a.ContaTest"><skipped/></testcase>
</testsuite>"#;
        let mut out = HashMap::new();
        parse_report(xml, &mut out);
        assert_eq!(out["a.ContaTest#soma"], Outcome::Passed);
        assert_eq!(out["a.ContaTest#pula"], Outcome::Skipped);
        match &out["a.ContaTest#subtrai"] {
            Outcome::Failed { message, trace } => {
                assert_eq!(message, "expected: <1> but was: <2>");
                assert!(trace.contains("ContaTest.java:5"), "{trace}");
            }
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn commands_and_tasks() {
        let root = Path::new("/nao/existe");
        assert_eq!(tests_command(Build::Maven, root, &["a.ContaTest#soma".into(), "a.ContaTest#subtrai".into(), "b.OutroTest".into()]).unwrap(), "mvn test -Dtest='ContaTest#soma+subtrai,OutroTest' -Dsurefire.failIfNoSpecifiedTests=false");
        assert!(tests_command(Build::Gradle, root, &["a.ContaTest#soma".into()]).unwrap().ends_with("test --tests a.ContaTest.soma"));
        let out = "\n> Task :tasks\n\nBuild tasks\n-----------\nassemble - Assembles the outputs.\nbuild - Assembles and tests.\n\nHelp tasks\n----------\nhelp - Displays a help message.\n\nOther tasks\n-----------\ncompileJava - Compiles main Java source.\n";
        let t = parse_gradle_tasks(out);
        assert_eq!(t.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), vec!["assemble", "build", "help", "compileJava"]);
        assert_eq!(spring_port("2026 INFO  o.s.b.w.e.tomcat.TomcatWebServer  : Tomcat started on port 8080 (http) with context path '/'"), Some(8080));
        assert_eq!(spring_port("Netty started on port 9090 (http)"), Some(9090));
        assert_eq!(spring_port("nada"), None);
    }
}
