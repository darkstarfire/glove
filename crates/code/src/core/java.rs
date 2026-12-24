//! Java projects: creating them as the Eclipse does (a plain Java project with `.project` and
//! `.classpath`, Maven, Gradle, Spring Boot from the Spring Initializr), the new Java file with
//! its package, the main class and the commands of the build tools.

use glove_config::tr;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A Java project of the Eclipse (`src/`, `bin/`, `.project`, `.classpath`).
    Plain,
    Maven,
    Gradle,
    Spring,
}

#[derive(Clone, Debug)]
pub struct NewProject {
    pub kind: Kind,
    pub name: String,
    /// The folder the project goes in (the project is `parent/name`).
    pub parent: PathBuf,
    pub group: String,
    pub package: String,
    pub java: u32,
    /// Spring: build with Gradle instead of Maven.
    pub spring_gradle: bool,
    pub boot: String,
    pub deps: Vec<String>,
}

/// A name of a project that is also a valid Maven artifact and folder.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 100 && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !n.starts_with('.')
}

pub fn valid_package(p: &str) -> bool {
    const KEYWORDS: &[&str] = &["abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "continue", "default", "do", "double", "else", "enum", "extends", "final", "finally", "float", "for", "goto", "if", "implements", "import", "instanceof", "int", "interface", "long", "native", "new", "package", "private", "protected", "public", "return", "short", "static", "strictfp", "super", "switch", "synchronized", "this", "throw", "throws", "transient", "try", "void", "volatile", "while", "true", "false", "null"];
    !p.is_empty() && p.split('.').all(|s| valid_identifier(s) && !KEYWORDS.contains(&s))
}

pub fn valid_identifier(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_alphabetic() || f == '_' || f == '$') && c.all(|x| x.is_alphanumeric() || x == '_' || x == '$')
}

/// The package from the name of the group and of the project ("com.exemplo" + "minha-api" →
/// "com.exemplo.minhaapi").
pub fn package_for(group: &str, name: &str) -> String {
    let tail: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    let tail = if tail.chars().next().is_some_and(|c| c.is_ascii_digit()) { format!("_{tail}") } else { tail };
    if group.is_empty() {
        tail
    } else if tail.is_empty() {
        group.to_string()
    } else {
        format!("{group}.{tail}")
    }
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, text)
}

fn main_class(package: &str) -> String {
    format!("package {package};\n\npublic class App {{\n    public static void main(String[] args) {{\n        System.out.println(\"Olá, mundo!\");\n    }}\n}}\n")
}

fn test_class(package: &str) -> String {
    format!(
        "package {package};\n\nimport static org.junit.jupiter.api.Assertions.assertTrue;\n\nimport org.junit.jupiter.api.Test;\n\nclass AppTest {{\n    @Test\n    void funciona() {{\n        assertTrue(true);\n    }}\n}}\n"
    )
}

const GITIGNORE_MAVEN: &str = "target/\n.classpath\n.project\n.settings/\n.factorypath\n*.class\n.idea/\n*.iml\n";
const GITIGNORE_GRADLE: &str = ".gradle/\nbuild/\nbin/\n.classpath\n.project\n.settings/\n*.class\n.idea/\n*.iml\n";
const JUNIT: &str = "5.12.2";

/// Writes the project (Spring asks the Initializr: call it in a thread). Returns its folder and
/// the file to open.
pub fn create(np: &NewProject) -> Result<(PathBuf, PathBuf), String> {
    if !valid_name(&np.name) {
        return Err(tr!("O nome do projeto só pode ter letras, números, - _ e .").to_string());
    }
    if !valid_package(&np.package) {
        return Err(tr!("“{}” não é um nome de pacote do Java.", np.package).to_string());
    }
    let dir = np.parent.join(&np.name);
    if dir.exists() && std::fs::read_dir(&dir).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(tr!("Já existe uma pasta {} com arquivos: escolha outro nome.", np.name).to_string());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let pkg_path = np.package.replace('.', "/");
    let e = |r: std::io::Result<()>| r.map_err(|e| e.to_string());
    let j = np.java;
    match np.kind {
        Kind::Plain => {
            e(write(&dir.join(".project"), &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<projectDescription>\n\t<name>{}</name>\n\t<comment></comment>\n\t<projects>\n\t</projects>\n\t<buildSpec>\n\t\t<buildCommand>\n\t\t\t<name>org.eclipse.jdt.core.javabuilder</name>\n\t\t\t<arguments>\n\t\t\t</arguments>\n\t\t</buildCommand>\n\t</buildSpec>\n\t<natures>\n\t\t<nature>org.eclipse.jdt.core.javanature</nature>\n\t</natures>\n</projectDescription>\n",
                np.name
            )))?;
            e(write(&dir.join(".classpath"), &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<classpath>\n\t<classpathentry kind=\"src\" path=\"src\"/>\n\t<classpathentry kind=\"con\" path=\"org.eclipse.jdt.launching.JRE_CONTAINER/org.eclipse.jdt.internal.debug.ui.launcher.StandardVMType/JavaSE-{j}\"/>\n\t<classpathentry kind=\"output\" path=\"bin\"/>\n</classpath>\n"
            )))?;
            e(write(&dir.join(".settings/org.eclipse.jdt.core.prefs"), &format!(
                "eclipse.preferences.version=1\norg.eclipse.jdt.core.compiler.codegen.targetPlatform={j}\norg.eclipse.jdt.core.compiler.compliance={j}\norg.eclipse.jdt.core.compiler.source={j}\norg.eclipse.jdt.core.compiler.release=enabled\n"
            )))?;
            e(write(&dir.join(".gitignore"), "bin/\n*.class\n"))?;
            std::fs::create_dir_all(dir.join("lib")).map_err(|e| e.to_string())?;
            let main = dir.join("src").join(&pkg_path).join("App.java");
            e(write(&main, &main_class(&np.package)))?;
            Ok((dir, main))
        }
        Kind::Maven => {
            e(write(&dir.join("pom.xml"), &format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0"
         xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
         xsi:schemaLocation="http://maven.apache.org/POM/4.0.0 https://maven.apache.org/xsd/maven-4.0.0.xsd">
  <modelVersion>4.0.0</modelVersion>

  <groupId>{group}</groupId>
  <artifactId>{name}</artifactId>
  <version>1.0-SNAPSHOT</version>
  <packaging>jar</packaging>

  <properties>
    <maven.compiler.release>{j}</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
    <exec.mainClass>{pkg}.App</exec.mainClass>
  </properties>

  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>org.junit</groupId>
        <artifactId>junit-bom</artifactId>
        <version>{JUNIT}</version>
        <type>pom</type>
        <scope>import</scope>
      </dependency>
    </dependencies>
  </dependencyManagement>

  <dependencies>
    <dependency>
      <groupId>org.junit.jupiter</groupId>
      <artifactId>junit-jupiter</artifactId>
      <scope>test</scope>
    </dependency>
  </dependencies>

  <build>
    <plugins>
      <plugin>
        <groupId>org.apache.maven.plugins</groupId>
        <artifactId>maven-surefire-plugin</artifactId>
        <version>3.5.3</version>
      </plugin>
    </plugins>
  </build>
</project>
"#,
                group = np.group,
                name = np.name,
                pkg = np.package
            )))?;
            e(write(&dir.join(".gitignore"), GITIGNORE_MAVEN))?;
            let main = dir.join("src/main/java").join(&pkg_path).join("App.java");
            e(write(&main, &main_class(&np.package)))?;
            e(write(&dir.join("src/test/java").join(&pkg_path).join("AppTest.java"), &test_class(&np.package)))?;
            std::fs::create_dir_all(dir.join("src/main/resources")).map_err(|e| e.to_string())?;
            Ok((dir, main))
        }
        Kind::Gradle => {
            e(write(&dir.join("settings.gradle"), &format!("rootProject.name = '{}'\n", np.name)))?;
            e(write(&dir.join("build.gradle"), &format!(
                "plugins {{\n    id 'java'\n    id 'application'\n}}\n\ngroup = '{group}'\nversion = '1.0-SNAPSHOT'\n\njava {{\n    sourceCompatibility = JavaVersion.VERSION_{j}\n    targetCompatibility = JavaVersion.VERSION_{j}\n}}\n\nrepositories {{\n    mavenCentral()\n}}\n\ndependencies {{\n    testImplementation platform('org.junit:junit-bom:{JUNIT}')\n    testImplementation 'org.junit.jupiter:junit-jupiter'\n    testRuntimeOnly 'org.junit.platform:junit-platform-launcher'\n}}\n\napplication {{\n    mainClass = '{pkg}.App'\n}}\n\ntest {{\n    useJUnitPlatform()\n}}\n",
                group = np.group,
                pkg = np.package
            )))?;
            // The wrapper's properties: the IDE (Buildship) downloads that Gradle.
            let version = gradle_version();
            e(write(&dir.join("gradle/wrapper/gradle-wrapper.properties"), &format!(
                "distributionBase=GRADLE_USER_HOME\ndistributionPath=wrapper/dists\ndistributionUrl=https\\://services.gradle.org/distributions/gradle-{version}-bin.zip\nzipStoreBase=GRADLE_USER_HOME\nzipStorePath=wrapper/dists\n"
            )))?;
            e(write(&dir.join(".gitignore"), GITIGNORE_GRADLE))?;
            // gradlew and its jar: from a Gradle of the computer, or as the Initializr gives them.
            wrapper_scripts(&dir);
            let main = dir.join("src/main/java").join(&pkg_path).join("App.java");
            e(write(&main, &main_class(&np.package)))?;
            e(write(&dir.join("src/test/java").join(&pkg_path).join("AppTest.java"), &test_class(&np.package)))?;
            std::fs::create_dir_all(dir.join("src/main/resources")).map_err(|e| e.to_string())?;
            Ok((dir, main))
        }
        Kind::Spring => {
            let url = initializr_url(np);
            let tgz = dir.join(".starter.tgz");
            let out = std::process::Command::new("curl").args(["-fsSL", "--max-time", "120", "-o"]).arg(&tgz).arg(&url).output().map_err(|e| e.to_string())?;
            if !out.status.success() {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(tr!("O Spring Initializr não respondeu: {}", String::from_utf8_lossy(&out.stderr).trim()).to_string());
            }
            let st = std::process::Command::new("tar").arg("xzf").arg(&tgz).arg("-C").arg(&dir).stderr(std::process::Stdio::null()).status().map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&tgz);
            if !st.success() {
                return Err(tr!("Não deu para abrir o projeto do Spring Initializr.").to_string());
            }
            // The class of the application, to open.
            let app = find_main(&dir.join("src/main/java")).unwrap_or_else(|| dir.join(if np.spring_gradle { "build.gradle" } else { "pom.xml" }));
            Ok((dir, app))
        }
    }
}

/// Writes `gradlew`, `gradlew.bat` and `gradle/wrapper/gradle-wrapper.jar` in a Gradle project
/// (keeping its `gradle-wrapper.properties`). Without them the project still opens (the IDE
/// downloads the Gradle of the properties); best effort.
pub fn wrapper_scripts(dir: &Path) {
    if cfg!(test) {
        return;
    }
    let props = dir.join("gradle/wrapper/gradle-wrapper.properties");
    let keep = std::fs::read(&props).ok();
    // A Gradle of the computer makes them.
    let gradle = crate::core::servers::find_program("gradle").or_else(downloaded_gradle);
    if let Some(g) = gradle {
        let version = keep.as_deref().and_then(|p| String::from_utf8_lossy(p).split("gradle-").nth(1).and_then(|v| v.split("-bin").next()).map(String::from));
        let mut c = std::process::Command::new(g);
        c.arg("wrapper").arg("-q").arg("--offline");
        if let Some(v) = version {
            c.arg("--gradle-version").arg(v);
        }
        let ok = c.current_dir(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if ok && dir.join("gradlew").is_file() {
            if let Some(k) = &keep {
                let _ = std::fs::write(&props, k);
            }
            return;
        }
    }
    // Else the Initializr: a Gradle project of it has them.
    let tmp = dir.join(".wrapper.tgz");
    let url = "https://start.spring.io/starter.tgz?type=gradle-project&language=java&dependencies=&baseDir=w";
    let got = std::process::Command::new("curl").args(["-fsSL", "--max-time", "60", "-o"]).arg(&tmp).arg(url).status().is_ok_and(|s| s.success());
    if got {
        let x = std::process::Command::new("tar").arg("xzf").arg(&tmp).arg("-C").arg(dir).args(["--strip-components=1", "w/gradlew", "w/gradlew.bat", "w/gradle/wrapper/gradle-wrapper.jar"]).stderr(std::process::Stdio::null()).status();
        if x.is_ok_and(|s| s.success()) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir.join("gradlew"), std::fs::Permissions::from_mode(0o755));
        }
    }
    let _ = std::fs::remove_file(&tmp);
    if let Some(k) = &keep {
        let _ = std::fs::write(&props, k);
    }
}

fn gradle_version() -> String {
    let out = std::process::Command::new("curl").args(["-fsSL", "--max-time", "8", "https://services.gradle.org/versions/current"]).output();
    out.ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok())
        .and_then(|v| v["version"].as_str().map(str::to_string))
        .filter(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .unwrap_or_else(|| "9.9.4".to_string())
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn initializr_url(np: &NewProject) -> String {
    let kind = if np.spring_gradle { "gradle-project" } else { "maven-project" };
    let mut u = format!(
        "https://start.spring.io/starter.tgz?type={kind}&language=java&groupId={}&artifactId={}&name={}&packageName={}&javaVersion={}&packaging=jar",
        enc(&np.group),
        enc(&np.name),
        enc(&np.name),
        enc(&np.package),
        np.java
    );
    if !np.boot.is_empty() {
        u.push_str(&format!("&bootVersion={}", enc(&np.boot)));
    }
    if !np.deps.is_empty() {
        u.push_str(&format!("&dependencies={}", np.deps.iter().map(|d| enc(d)).collect::<Vec<_>>().join(",")));
    }
    u
}

/// What the Spring Initializr offers.
#[derive(Clone, Debug, Default)]
pub struct Initializr {
    pub boots: Vec<(String, String)>,
    pub boot_default: String,
    pub javas: Vec<u32>,
    /// (group, id, name, description).
    pub deps: Vec<(String, String, String, String)>,
}

pub fn initializr_metadata() -> Result<Initializr, String> {
    let out = std::process::Command::new("curl").args(["-fsSL", "--max-time", "20", "-H", "Accept: application/vnd.initializr.v2.2+json", "https://start.spring.io/metadata/client"]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(tr!("Sem resposta do Spring Initializr (start.spring.io).").to_string());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(parse_initializr(&v))
}

pub fn parse_initializr(v: &Value) -> Initializr {
    let mut m = Initializr { boot_default: v["bootVersion"]["default"].as_str().unwrap_or("").to_string(), ..Default::default() };
    for b in v["bootVersion"]["values"].as_array().into_iter().flatten() {
        let id = b["id"].as_str().unwrap_or("").to_string();
        // Only the released versions (no SNAPSHOT, M1, RC).
        if id.contains("SNAPSHOT") || id.contains("-M") || id.contains("-RC") {
            continue;
        }
        m.boots.push((id, b["name"].as_str().unwrap_or("").to_string()));
    }
    m.javas = v["javaVersion"]["values"].as_array().into_iter().flatten().filter_map(|j| j["id"].as_str()?.parse().ok()).collect();
    for g in v["dependencies"]["values"].as_array().into_iter().flatten() {
        let group = g["name"].as_str().unwrap_or("").to_string();
        for d in g["values"].as_array().into_iter().flatten() {
            m.deps.push((group.clone(), d["id"].as_str().unwrap_or("").to_string(), d["name"].as_str().unwrap_or("").to_string(), d["description"].as_str().unwrap_or("").to_string()));
        }
    }
    m
}

// ----------------------------------------------------------------------
// Files
// ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
    Test,
    /// `package-info.java` (the documentation and the annotations of the package).
    PackageInfo,
    /// `module-info.java` at the source folder.
    ModuleInfo,
}

/// The package of a folder: what comes after the source folder (`src/main/java`,
/// `src/test/java`, or the `src` of an Eclipse project).
pub fn package_of_dir(dir: &Path) -> String {
    let parts: Vec<String> = dir.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    // The last source folder in the path.
    let mut start = None;
    for i in 0..parts.len() {
        if parts[i] == "java" && i >= 2 && parts[i - 2] == "src" && (parts[i - 1] == "main" || parts[i - 1] == "test") {
            start = Some(i + 1);
        }
    }
    if start.is_none() {
        if let Some(i) = parts.iter().rposition(|p| p == "src") {
            start = Some(i + 1);
        }
    }
    match start {
        Some(s) => parts[s..].iter().filter(|p| valid_identifier(p)).cloned().collect::<Vec<_>>().join("."),
        None => String::new(),
    }
}

pub fn file_text(kind: FileKind, package: &str, name: &str) -> String {
    let head = if package.is_empty() { String::new() } else { format!("package {package};\n\n") };
    let body = match kind {
        FileKind::Class => format!("public class {name} {{\n    \n}}\n"),
        FileKind::Interface => format!("public interface {name} {{\n    \n}}\n"),
        FileKind::Enum => format!("public enum {name} {{\n    \n}}\n"),
        FileKind::Record => format!("public record {name}() {{\n    \n}}\n"),
        FileKind::Annotation => format!("import java.lang.annotation.ElementType;\nimport java.lang.annotation.Retention;\nimport java.lang.annotation.RetentionPolicy;\nimport java.lang.annotation.Target;\n\n@Retention(RetentionPolicy.RUNTIME)\n@Target(ElementType.TYPE)\npublic @interface {name} {{\n    \n}}\n"),
        FileKind::PackageInfo => return format!("/**\n * \n */\npackage {package};\n"),
        FileKind::ModuleInfo => return format!("module {name} {{\n    \n}}\n"),
        FileKind::Test => format!("import static org.junit.jupiter.api.Assertions.*;\n\nimport org.junit.jupiter.api.Test;\n\nclass {name} {{\n\n    @Test\n    void teste() {{\n        \n    }}\n}}\n"),
    };
    format!("{head}{body}")
}

// ----------------------------------------------------------------------
// Running
// ----------------------------------------------------------------------

/// The class of a source: its package and name ("com.ex.App"), when it has a `main`.
pub fn main_of(text: &str, file: &Path) -> Option<String> {
    let has_main = text.lines().any(|l| {
        let l = l.trim();
        !l.starts_with("//") && !l.starts_with('*') && l.contains("void main(")
    });
    if !has_main {
        return None;
    }
    Some(class_of(text, file))
}

pub fn class_of(text: &str, file: &Path) -> String {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let pkg = text.lines().map(str::trim).find_map(|l| l.strip_prefix("package ").map(|p| p.trim_end_matches(';').trim().to_string()));
    match pkg {
        Some(p) if !p.is_empty() => format!("{p}.{stem}"),
        _ => stem,
    }
}

/// The first source with a `main` under a folder (the class of a Spring application).
pub fn find_main(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "java") {
                seen += 1;
                if seen > 5000 {
                    return None;
                }
                if let Ok(t) = std::fs::read_to_string(&p) {
                    if main_of(&t, &p).is_some() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

/// Where to type in a new file: the line (from 1) and the column (from 1) of its empty body.
pub fn body_position(text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    (1..lines.len()).find(|&i| !lines[i].is_empty() && lines[i].trim().is_empty() && lines[i - 1].trim_end().ends_with('{')).map(|i| (i + 1, lines[i].chars().count() + 1))
}

/// What a ▶ in the gutter runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunMark {
    /// The `main` of a class (its full name).
    Main(String),
    /// All the tests of a class.
    Tests(String),
    /// One test: the class and the method.
    Test(String, String),
    /// A ▶ of another language (Rust, Go, Python…): its command.
    Other(super::runner::Mark),
}

/// The lines (from 0) with a ▶: `main`, the class with tests and each `@Test`.
pub fn run_marks(text: &str, file: &Path) -> Vec<(usize, RunMark)> {
    let class = class_of(text, file);
    let mut out = Vec::new();
    let mut test_pending = false;
    let mut in_comment = false;
    let has_tests = text.contains("@Test") || text.contains("@ParameterizedTest") || text.contains("@RepeatedTest");
    let mut class_marked = false;
    let (mut depth, mut nested, mut pending): (i32, Vec<(String, i32)>, Option<String>) = (0, Vec::new(), None);
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if in_comment {
            if l.contains("*/") {
                in_comment = false;
            }
            continue;
        }
        if l.starts_with("/*") && !l.contains("*/") {
            in_comment = true;
            continue;
        }
        if l.starts_with("//") || l.starts_with('*') {
            continue;
        }
        // The class of the tests here: a nested one (`@Nested class Erros`) is `Outer$Erros`, as
        // the reports and the filters of Maven and Gradle name it.
        let cur = if nested.is_empty() { class.clone() } else { format!("{class}${}", nested.iter().map(|n| n.0.as_str()).collect::<Vec<_>>().join("$")) };
        if depth >= 1 {
            if let Some(n) = type_declared(l) {
                pending = Some(n);
            }
        }
        for c in code_chars(l) {
            match c {
                '{' => {
                    depth += 1;
                    if let Some(n) = pending.take() {
                        nested.push((n, depth));
                    }
                }
                '}' => {
                    if nested.last().is_some_and(|n| n.1 == depth) {
                        nested.pop();
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        if has_tests && !class_marked && (l.contains(&format!("class {stem}")) || l.contains(&format!("record {stem}"))) && !l.starts_with('@') {
            class_marked = true;
            out.push((i, RunMark::Tests(class.clone())));
            continue;
        }
        if ["@Test", "@ParameterizedTest", "@RepeatedTest", "@TestFactory"].iter().any(|a| annotation_is(l, a)) {
            test_pending = true;
            // The method on the same line: `@Test void x() {`.
            let rest = l.split_once(')').map(|(_, r)| r).filter(|_| l.starts_with("@ParameterizedTest") || l.starts_with("@RepeatedTest")).unwrap_or(l.trim_start_matches("@Test"));
            if let Some(m) = method_name(rest) {
                out.push((i, RunMark::Test(cur.clone(), m)));
                test_pending = false;
            }
            continue;
        }
        if test_pending && !l.starts_with('@') && !l.is_empty() {
            if let Some(m) = method_name(l) {
                out.push((i, RunMark::Test(cur.clone(), m)));
            }
            test_pending = false;
            continue;
        }
        if l.contains("void main(") && (l.contains("static") || !text.contains("static void main(")) {
            out.push((i, RunMark::Main(class.clone())));
        }
    }
    out
}

/// The line starts with this annotation, the whole word (`@Test`, not `@Testcontainers`).
fn annotation_is(l: &str, a: &str) -> bool {
    l.strip_prefix(a).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// The type a line declares (`static class Erros {` → `Erros`).
fn type_declared(l: &str) -> Option<String> {
    let words: Vec<&str> = l.split(|c: char| c.is_whitespace() || c == '{' || c == '<' || c == '(').filter(|w| !w.is_empty()).collect();
    let i = words.iter().position(|w| ["class", "interface", "enum", "record"].contains(w))?;
    // `Foo.class` is not one, nor is `@interface`.
    let name = words.get(i + 1)?;
    (name.chars().next()?.is_alphabetic() && !l.contains(".class")).then(|| name.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect())
}

/// The characters of a line outside its strings and characters (to count the braces).
fn code_chars(l: &str) -> impl Iterator<Item = char> + '_ {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let line = l.split("//").next().unwrap_or(l);
    line.chars().filter(move |&c| {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            return false;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
            return false;
        }
        true
    })
}

/// The name of the method a declaration line has (`void deveSomar() {` → `deveSomar`).
fn method_name(l: &str) -> Option<String> {
    let before = l.split('(').next()?;
    let name = before.split_whitespace().last()?;
    (valid_identifier(name) && l.contains('(')).then(|| name.to_string())
}

/// A place in the code that a line of output names, and how to find its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRef {
    /// A path the line has (absolute, or relative to the project).
    pub path: Option<PathBuf>,
    /// A frame of a stack trace: the package of the class and the name of the file.
    pub package: Option<String>,
    pub file: String,
    pub line: usize,
    pub col: Option<usize>,
}

/// The place in the code at (or nearest to) the byte `at` of an output line:
/// `at com.ex.App.main(App.java:12)`, `src/com/ex/App.java:12: error`,
/// `[ERROR] /p/src/main/java/com/ex/App.java:[12,5] …`, `App.java:12:5`.
pub fn source_ref(line: &str, at: usize) -> Option<SourceRef> {
    let mut found: Vec<(usize, SourceRef)> = Vec::new();
    let bytes = line.as_bytes();
    let mut search = 0;
    while let Some(k) = line[search..].find(".java:").map(|k| k + search) {
        search = k + 6;
        // The file name: back to a space, a ( or the start.
        let start = line[..k].rfind(|c: char| c.is_whitespace() || c == '(' || c == '"' || c == '\'').map_or(0, |s| s + 1);
        let name = &line[start..k + 5];
        // The line and the column: `12`, `12:5` or `[12,5]`.
        let rest = &line[k + 6..];
        let (rest, bracket) = match rest.strip_prefix('[') {
            Some(r) => (r, true),
            None => (rest, false),
        };
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(l) = digits.parse::<usize>() else { continue };
        let after = &rest[digits.len()..];
        let sep = if bracket { ',' } else { ':' };
        let col = after.strip_prefix(sep).and_then(|a| a.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok());
        let end = k + 6 + digits.len();
        let file = name.rsplit('/').next().unwrap_or(name).to_string();
        let mut r = SourceRef { path: None, package: None, file, line: l, col };
        if name.contains('/') {
            r.path = Some(PathBuf::from(name));
        } else if start > 0 && bytes[start - 1] == b'(' {
            // A frame: `at pkg.Class.method(File.java:N)` (or `at module/pkg.Class…`).
            let head = line[..start - 1].trim_end();
            let qual = head.rsplit(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
            let mut parts: Vec<&str> = qual.split('.').collect();
            // Off: the method, then the class (and the inner classes: `Outer$Inner`).
            parts.pop();
            parts.pop();
            if !parts.is_empty() && parts.iter().all(|p| valid_identifier(p)) {
                r.package = Some(parts.join("."));
            }
        }
        let dist = if at < start { start - at } else { at.saturating_sub(end) };
        found.push((dist, r));
    }
    found.into_iter().min_by_key(|(d, _)| *d).map(|(_, r)| r)
}

/// The file of a `SourceRef` in the project `root` (and its folders of code).
pub fn resolve_source(r: &SourceRef, root: &Path) -> Option<PathBuf> {
    if let Some(p) = &r.path {
        let p = if p.is_absolute() { p.clone() } else { root.join(p) };
        return p.is_file().then_some(p);
    }
    let pkg = r.package.as_deref().unwrap_or("").replace('.', "/");
    for src in ["src/main/java", "src/test/java", "src", ""] {
        let p = root.join(src).join(&pkg).join(&r.file);
        if p.is_file() {
            return Some(p);
        }
    }
    // Modules of a build with many: `*/src/main/java/...`.
    for d in std::fs::read_dir(root).ok()?.flatten() {
        for src in ["src/main/java", "src/test/java"] {
            let p = d.path().join(src).join(&pkg).join(&r.file);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Maven,
    Gradle,
    Eclipse,
}

/// The build of the project of a file: the nearest `pom.xml` or `build.gradle` above it.
pub fn build_of(file: &Path) -> Option<(Build, PathBuf)> {
    let mut d = file.parent();
    while let Some(dir) = d {
        if dir.join("pom.xml").is_file() {
            return Some((Build::Maven, dir.to_path_buf()));
        }
        if dir.join("build.gradle").is_file() || dir.join("build.gradle.kts").is_file() {
            // The root of a multi-project build has the settings.
            let mut root = dir.to_path_buf();
            let mut up = dir.parent();
            while let Some(u) = up {
                if u.join("settings.gradle").is_file() || u.join("settings.gradle.kts").is_file() {
                    root = u.to_path_buf();
                }
                up = u.parent();
            }
            return Some((Build::Gradle, root));
        }
        // The Eclipse, or the IntelliJ without Maven or Gradle: javac, as the Eclipse's.
        if dir.join(".classpath").is_file() || dir.join(".idea").is_dir() {
            return Some((Build::Eclipse, dir.to_path_buf()));
        }
        d = dir.parent();
    }
    None
}

pub fn sh_quote(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The program of the build: its wrapper when the project has one.
pub fn tool(build: Build, root: &Path) -> String {
    match build {
        Build::Maven if root.join("mvnw").is_file() => "./mvnw".into(),
        Build::Maven => "mvn".into(),
        Build::Gradle if root.join("gradlew").is_file() => "./gradlew".into(),
        Build::Gradle if crate::core::servers::find_program("gradle").is_some() => "gradle".into(),
        // The Gradle the language server downloaded for the project (the wrapper's).
        Build::Gradle => downloaded_gradle().map(|g| sh_quote(&g.display().to_string())).unwrap_or_else(|| "gradle".into()),
        Build::Eclipse => String::new(),
    }
}

/// The runtime classpath of a Maven project by Maven itself (the scopes compile and runtime):
/// jdtls leaves out the `runtime` dependencies (the H2 and the drivers of the databases, which a
/// Spring Boot application needs to start). Kept until the pom.xml changes. Slow the first time
/// (Maven starts): run it off the window.
pub fn maven_runtime_classpath(root: &Path) -> Option<Vec<String>> {
    use std::hash::{Hash, Hasher};
    let pom = root.join("pom.xml");
    let pom_time = std::fs::metadata(&pom).and_then(|m| m.modified()).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    let out = crate::core::servers::cache_dir().join("run").join(format!("{:016x}.classpath", h.finish()));
    let fresh = std::fs::metadata(&out).and_then(|m| m.modified()).is_ok_and(|t| t >= pom_time);
    if !fresh {
        let _ = std::fs::create_dir_all(out.parent()?);
        let cmd = format!("{} -q -B dependency:build-classpath -DincludeScope=runtime -Dmdep.outputFile={}", tool(Build::Maven, root), sh_quote(&out.display().to_string()));
        let ok = std::process::Command::new("sh").arg("-c").arg(&cmd).current_dir(root).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok {
            let _ = std::fs::remove_file(&out);
            return None;
        }
    }
    let text = std::fs::read_to_string(&out).ok()?;
    Some(text.trim().split(':').filter(|p| !p.is_empty()).map(String::from).collect())
}

/// The newest Gradle in `~/.gradle/wrapper/dists` (`gradle-X-bin/<hash>/gradle-X/bin/gradle`).
fn downloaded_gradle() -> Option<PathBuf> {
    let home = std::env::var_os("GRADLE_USER_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".gradle"));
    let mut found: Vec<PathBuf> = Vec::new();
    for dist in std::fs::read_dir(home.join("wrapper/dists")).ok()?.flatten() {
        for hash in std::fs::read_dir(dist.path()).into_iter().flatten().flatten() {
            for g in std::fs::read_dir(hash.path()).into_iter().flatten().flatten() {
                let bin = g.path().join("bin/gradle");
                if bin.is_file() {
                    found.push(bin);
                }
            }
        }
    }
    let version = |p: &PathBuf| -> Vec<u32> { p.iter().rev().nth(2).map(|n| n.to_string_lossy().trim_start_matches("gradle-").split('.').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default() };
    found.into_iter().max_by_key(version)
}

/// The command that runs the tests of a class (or all of them), in the root of the build.
pub fn test_command(build: Build, root: &Path, class: Option<&str>) -> Option<String> {
    let t = tool(build, root);
    match (build, class) {
        (Build::Maven, Some(c)) => Some(format!("{t} test -Dtest={}", sh_quote(c.rsplit('.').next().unwrap_or(c)))),
        (Build::Maven, None) => Some(format!("{t} test")),
        (Build::Gradle, Some(c)) => Some(format!("{t} test --tests {}", sh_quote(&c.replace('#', ".")))),
        (Build::Gradle, None) => Some(format!("{t} test")),
        (Build::Eclipse, _) => None,
    }
}

/// `java -cp … Class`, with the classpath the language server gives. A long classpath goes in
/// an argument file (`java @file`), so the terminal shows a short line.
pub fn run_command(java: &str, classpath: &[String], modulepath: &[String], class: &str) -> String {
    run_command_with(java, classpath, modulepath, class, &[], &[])
}

/// [`run_command`] with options of the VM (in the argument file too) and of the program.
pub fn run_command_with(java: &str, classpath: &[String], modulepath: &[String], class: &str, vm: &[String], program: &[String]) -> String {
    let tail: String = program.iter().map(|a| format!(" {}", sh_quote(a))).collect();
    let mut args = String::new();
    for v in vm {
        args.push_str(&argfile_quote(v));
        args.push('\n');
    }
    if !modulepath.is_empty() {
        args.push_str(&format!("--module-path {}\n", argfile_quote(&modulepath.join(":"))));
    }
    if !classpath.is_empty() {
        args.push_str(&format!("-cp {}\n", argfile_quote(&classpath.join(":"))));
    }
    let dir = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")).join("glove/code/run");
    let file = dir.join(format!("{class}.args"));
    if args.len() > 200 && std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&file, &args).is_ok() {
        return format!("{} {} {}{tail}", sh_quote(java), sh_quote(&format!("@{}", file.display())), sh_quote(class));
    }
    let mut c = sh_quote(java);
    for v in vm {
        c.push(' ');
        c.push_str(&sh_quote(v));
    }
    if !modulepath.is_empty() {
        c.push_str(&format!(" --module-path {}", sh_quote(&modulepath.join(":"))));
    }
    if !classpath.is_empty() {
        c.push_str(&format!(" -cp {}", sh_quote(&classpath.join(":"))));
    }
    c.push(' ');
    c.push_str(&sh_quote(class));
    c.push_str(&tail);
    c
}

/// A value in a `java @file`: in double quotes, the backslashes doubled.
fn argfile_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_packages() {
        assert!(valid_name("minha-api") && !valid_name("a b") && !valid_name(""));
        assert!(valid_package("com.exemplo.app") && !valid_package("com.class") && !valid_package("com..x") && !valid_package("1com"));
        assert_eq!(package_for("com.exemplo", "Minha-API"), "com.exemplo.minhaapi");
        assert_eq!(package_for("com.ex", "2fa"), "com.ex._2fa");
    }

    #[test]
    fn packages_of_folders() {
        assert_eq!(package_of_dir(Path::new("/p/demo/src/main/java/com/ex/web")), "com.ex.web");
        assert_eq!(package_of_dir(Path::new("/p/demo/src/test/java")), "");
        assert_eq!(package_of_dir(Path::new("/p/eclipse/src/org/app")), "org.app");
        assert_eq!(package_of_dir(Path::new("/p/nada")), "");
    }

    #[test]
    fn marks_of_the_gutter() {
        let t = "package com.ex;\n\nimport org.junit.jupiter.api.Test;\n\nclass ContaTest {\n    // @Test comentado\n    @Test\n    void deveSomar() {\n    }\n\n    @ParameterizedTest\n    @ValueSource(ints = {1})\n    public void comValor(int x) {}\n}\n";
        let m = run_marks(t, Path::new("/p/ContaTest.java"));
        assert_eq!(m, vec![(4, RunMark::Tests("com.ex.ContaTest".into())), (7, RunMark::Test("com.ex.ContaTest".into(), "deveSomar".into())), (12, RunMark::Test("com.ex.ContaTest".into(), "comValor".into()))]);
        // `@Testcontainers` is not `@Test`; the tests of a `@Nested` class are `Outer$Inner`.
        let t = "package p;\n@Testcontainers(disabledWithoutDocker = true)\nclass PetTests {\n    @Test\n    void a() { String s = \"{\"; }\n    @Nested\n    class Erros {\n        @Test\n        void b() {\n        }\n    }\n    @Test\n    void c() {}\n}\n";
        let m = run_marks(t, Path::new("/x/PetTests.java"));
        let tests: Vec<String> = m.iter().filter_map(|(_, r)| if let RunMark::Test(c, n) = r { Some(format!("{c}#{n}")) } else { None }).collect();
        assert_eq!(tests, vec!["p.PetTests#a", "p.PetTests$Erros#b", "p.PetTests#c"]);
        let a = "package x;\npublic class App {\n    public static void main(String[] args) {}\n}\n";
        assert_eq!(run_marks(a, Path::new("App.java")), vec![(2, RunMark::Main("x.App".into()))]);
        assert_eq!(test_command(Build::Maven, Path::new("/nada"), Some("com.ex.ContaTest#deveSomar")).unwrap(), "mvn test -Dtest='ContaTest#deveSomar'");
        assert!(test_command(Build::Gradle, Path::new("/nada"), Some("com.ex.ContaTest#deveSomar")).unwrap().ends_with("test --tests com.ex.ContaTest.deveSomar"));
    }

    #[test]
    fn places_in_the_output() {
        let t = "\tat com.ex.web.Conta$Inner.sacar(Conta.java:42) ~[classes/:na]";
        let r = source_ref(t, 10).unwrap();
        assert_eq!((r.package.as_deref(), r.file.as_str(), r.line), (Some("com.ex.web"), "Conta.java", 42));
        let r = source_ref("[ERROR] /p/d/src/main/java/com/ex/App.java:[12,5] cannot find symbol", 0).unwrap();
        assert_eq!((r.path, r.line, r.col), (Some(PathBuf::from("/p/d/src/main/java/com/ex/App.java")), 12, Some(5)));
        let r = source_ref("src/com/ex/App.java:7: error: ';' expected", 3).unwrap();
        assert_eq!((r.path, r.line), (Some(PathBuf::from("src/com/ex/App.java")), 7));
        assert_eq!(source_ref("nada aqui", 0), None);
        // The nearest of two.
        let two = "at a.B.c(B.java:1) at x.Y.z(Y.java:2)";
        assert_eq!(source_ref(two, two.len() - 3).unwrap().file, "Y.java");
    }

    #[test]
    fn new_files() {
        let t = file_text(FileKind::Class, "com.ex", "Cliente");
        assert!(t.starts_with("package com.ex;\n\npublic class Cliente {"));
        assert_eq!(body_position(&t), Some((4, 5)));
        assert_eq!(body_position(&file_text(FileKind::Test, "", "XTest")), Some((9, 9)));
    }

    #[test]
    fn main_classes_and_commands() {
        let t = "package com.ex;\n\npublic class App {\n    public static void main(String[] args) {}\n}\n";
        assert_eq!(main_of(t, Path::new("/x/App.java")).as_deref(), Some("com.ex.App"));
        assert_eq!(main_of("class A {}", Path::new("A.java")), None);
        assert_eq!(run_command("/usr/bin/java", &["/a/b c".into(), "/d".into()], &[], "com.ex.App"), "/usr/bin/java -cp '/a/b c:/d' com.ex.App");
        assert_eq!(test_command(Build::Maven, Path::new("/nada"), Some("com.ex.AppTest")).unwrap(), "mvn test -Dtest=AppTest");
        assert!(test_command(Build::Gradle, Path::new("/nada"), Some("com.ex.AppTest")).unwrap().ends_with("gradle test --tests com.ex.AppTest"));
    }

    #[test]
    fn creates_the_projects() {
        let base = std::env::temp_dir().join(format!("glove-code-java-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for kind in [Kind::Plain, Kind::Maven, Kind::Gradle] {
            let np = NewProject { kind, name: format!("{kind:?}").to_lowercase(), parent: base.clone(), group: "com.ex".into(), package: "com.ex.app".into(), java: 21, spring_gradle: false, boot: String::new(), deps: vec![] };
            let (dir, main) = create(&np).unwrap();
            assert!(main.is_file(), "{kind:?}");
            assert_eq!(main_of(&std::fs::read_to_string(&main).unwrap(), &main).as_deref(), Some("com.ex.app.App"));
            match kind {
                Kind::Plain => assert!(std::fs::read_to_string(dir.join(".classpath")).unwrap().contains("JavaSE-21")),
                Kind::Maven => assert!(std::fs::read_to_string(dir.join("pom.xml")).unwrap().contains("<maven.compiler.release>21</maven.compiler.release>")),
                _ => assert!(dir.join("gradle/wrapper/gradle-wrapper.properties").is_file()),
            }
            // Not over a folder with files.
            assert!(create(&np).is_err());
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_initializr() {
        let np = NewProject { kind: Kind::Spring, name: "minha-api".into(), parent: PathBuf::new(), group: "com.ex".into(), package: "com.ex.minhaapi".into(), java: 21, spring_gradle: false, boot: "4.2.1".into(), deps: vec!["web".into(), "data-jpa".into()] };
        let u = initializr_url(&np);
        assert!(u.contains("type=maven-project") && u.contains("dependencies=web,data-jpa") && u.contains("bootVersion=4.2.1"));
        let v = serde_json::json!({ "bootVersion": { "default": "4.2.1", "values": [{ "id": "4.2.2-SNAPSHOT", "name": "x" }, { "id": "4.2.1", "name": "4.2.1" }] }, "javaVersion": { "values": [{ "id": "25" }, { "id": "21" }] }, "dependencies": { "values": [{ "name": "Web", "values": [{ "id": "web", "name": "Spring Web", "description": "d" }] }] } });
        let m = parse_initializr(&v);
        assert_eq!(m.boots.len(), 1);
        assert_eq!(m.javas, vec![25, 21]);
        assert_eq!(m.deps[0].1, "web");
    }
}
