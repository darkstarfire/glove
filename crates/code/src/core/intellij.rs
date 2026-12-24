//! IntelliJ projects without Maven or Gradle (`.idea/`, `*.iml`): the Java server does not read
//! them, so the source folders, the libraries and the output folder of the modules go to it as
//! the settings of a folder without a build (`java.project.sourcePaths`, `referencedLibraries`,
//! `outputPath`), as the VS Code does for an unmanaged folder.

use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq)]
pub struct Layout {
    /// Relative to the root.
    pub sources: Vec<String>,
    pub tests: Vec<String>,
    /// Absolute, the jars.
    pub libraries: Vec<String>,
    pub output: Option<String>,
    /// `project-jdk-name` of `.idea/misc.xml` ("21", "corretto-17").
    pub jdk: Option<String>,
}

/// A project of the IntelliJ that only the IntelliJ builds.
pub fn is_intellij_only(root: &Path) -> bool {
    let build = ["pom.xml", "build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts", ".classpath"].iter().any(|f| root.join(f).exists());
    !build && (root.join(".idea").is_dir() || !modules(root).is_empty())
}

/// The `.iml` of the project: those `.idea/modules.xml` lists, or those at the root and one level
/// below.
fn modules(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(text) = std::fs::read_to_string(root.join(".idea/modules.xml")) {
        for tag in tags(&text, "module") {
            if let Some(p) = attr(tag, "filepath") {
                let p = PathBuf::from(expand(&p, root, root));
                if p.is_file() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    if out.is_empty() {
        let mut look = |d: &Path| {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "iml") {
                    out.push(p);
                }
            }
        };
        look(root);
        look(&root.join(".idea"));
        for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
            if e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.') {
                look(&e.path());
            }
        }
    }
    out
}

pub fn read(root: &Path) -> Layout {
    let mut l = Layout::default();
    let rel = |p: &str| -> Option<String> { Path::new(p).strip_prefix(root).ok().map(|r| r.to_string_lossy().into_owned()).map(|r| if r.is_empty() { ".".into() } else { r }) };
    for iml in modules(root) {
        let Ok(text) = std::fs::read_to_string(&iml) else { continue };
        let dir = iml.parent().unwrap_or(root).to_path_buf();
        for tag in tags(&text, "sourceFolder") {
            let Some(url) = attr(tag, "url") else { continue };
            // Resources are not sources.
            let kind = attr(tag, "type").unwrap_or_default();
            if kind.contains("resource") {
                continue;
            }
            let Some(p) = rel(&expand(&url, &dir, root)) else { continue };
            let test = attr(tag, "isTestSource").as_deref() == Some("true") || kind.contains("test");
            let list = if test { &mut l.tests } else { &mut l.sources };
            if !list.contains(&p) {
                list.push(p);
            }
        }
        if l.output.is_none() {
            if let Some(url) = tags(&text, "output").first().and_then(|t| attr(t, "url")) {
                l.output = rel(&expand(&url, &dir, root));
            }
        }
        // The libraries of the module, and those of the project it names.
        for jar in roots(&text, &dir, root) {
            if !l.libraries.contains(&jar) {
                l.libraries.push(jar);
            }
        }
        for tag in tags(&text, "orderEntry") {
            if attr(tag, "type").as_deref() != Some("library") || attr(tag, "level").as_deref() != Some("project") {
                continue;
            }
            let Some(name) = attr(tag, "name") else { continue };
            for f in std::fs::read_dir(root.join(".idea/libraries")).into_iter().flatten().flatten() {
                let Ok(lib) = std::fs::read_to_string(f.path()) else { continue };
                if tags(&lib, "library").first().and_then(|t| attr(t, "name")).as_deref() == Some(&name) {
                    for jar in roots(&lib, root, root) {
                        if !l.libraries.contains(&jar) {
                            l.libraries.push(jar);
                        }
                    }
                }
            }
        }
    }
    if let Ok(misc) = std::fs::read_to_string(root.join(".idea/misc.xml")) {
        for tag in tags(&misc, "component") {
            if attr(tag, "name").as_deref() == Some("ProjectRootManager") {
                l.jdk = attr(tag, "project-jdk-name");
            }
        }
        if l.output.is_none() {
            if let Some(url) = tags(&misc, "output").first().and_then(|t| attr(t, "url")) {
                l.output = rel(&expand(&url, root, root));
            }
        }
    }
    // A module of the IntelliJ with no source folder says src.
    if l.sources.is_empty() && root.join("src").is_dir() {
        l.sources.push("src".into());
    }
    l
}

/// The jars in `<CLASSES><root url="jar://…!/"/>` (a folder of jars counts all of them).
fn roots(text: &str, dir: &Path, root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("<CLASSES>") {
        let block = &rest[i..];
        let end = block.find("</CLASSES>").unwrap_or(block.len());
        for tag in tags(&block[..end], "root") {
            if let Some(url) = attr(tag, "url") {
                let p = expand(&url, dir, root);
                if Path::new(&p).is_dir() {
                    for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                        if e.path().extension().is_some_and(|x| x == "jar") {
                            out.push(e.path().to_string_lossy().into_owned());
                        }
                    }
                } else {
                    out.push(p);
                }
            }
        }
        rest = &block[end..];
    }
    // `<jarDirectory url="file://$MODULE_DIR$/lib" recursive="false"/>`
    for tag in tags(text, "jarDirectory") {
        if let Some(url) = attr(tag, "url") {
            let d = expand(&url, dir, root);
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.path().extension().is_some_and(|x| x == "jar") {
                    let p = e.path().to_string_lossy().into_owned();
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

/// `file://$MODULE_DIR$/src`, `jar://$PROJECT_DIR$/lib/a.jar!/` → the path.
fn expand(url: &str, module: &Path, project: &Path) -> String {
    let s = url.trim_start_matches("file://").trim_start_matches("jar://");
    let s = s.strip_suffix("!/").unwrap_or(s);
    let s = s.replace("$MODULE_DIR$", &module.to_string_lossy()).replace("$PROJECT_DIR$", &project.to_string_lossy()).replace("$USER_HOME$", &std::env::var("HOME").unwrap_or_default());
    // `a/../b`
    let mut parts: Vec<&str> = Vec::new();
    for p in s.split('/') {
        match p {
            ".." => {
                parts.pop();
            }
            "." => {}
            _ => parts.push(p),
        }
    }
    parts.join("/")
}

/// The opening tags `<name …>` (their text, attributes included).
fn tags<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(&open) {
        let s = at + i;
        let after = text[s + open.len()..].chars().next().unwrap_or('>');
        let e = text[s..].find('>').map_or(text.len(), |e| s + e + 1);
        if after.is_whitespace() || after == '>' || after == '/' {
            out.push(&text[s..e]);
        }
        at = e;
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let e = tag[i..].find('"')?;
    Some(tag[i..i + e].replace("&amp;", "&").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">"))
}

/// The settings for jdtls (merged into `java_settings`).
pub fn settings(root: &Path) -> Option<serde_json::Value> {
    if !is_intellij_only(root) {
        return None;
    }
    let l = read(root);
    let mut sources = l.sources.clone();
    sources.extend(l.tests.iter().cloned());
    let mut v = serde_json::json!({ "sourcePaths": sources, "referencedLibraries": { "include": l.libraries, "exclude": [], "sources": {} } });
    if let Some(o) = &l.output {
        v["outputPath"] = serde_json::json!(o);
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_of_intellij() {
        let root = std::env::temp_dir().join(format!("gcode-idea-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".idea/libraries")).unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("lib/gson.jar"), "").unwrap();
        std::fs::write(root.join("lib/junit.jar"), "").unwrap();
        std::fs::write(root.join(".idea/modules.xml"), r#"<project><component name="ProjectModuleManager"><modules><module fileurl="file://$PROJECT_DIR$/app.iml" filepath="$PROJECT_DIR$/app.iml" /></modules></component></project>"#).unwrap();
        std::fs::write(root.join(".idea/misc.xml"), r#"<project><component name="ProjectRootManager" version="2" languageLevel="JDK_21" project-jdk-name="21" project-jdk-type="JavaSDK"><output url="file://$PROJECT_DIR$/out" /></component></project>"#).unwrap();
        std::fs::write(root.join(".idea/libraries/gson.xml"), r#"<component name="libraryTable"><library name="gson"><CLASSES><root url="jar://$PROJECT_DIR$/lib/gson.jar!/" /></CLASSES><JAVADOC /><SOURCES /></library></component>"#).unwrap();
        std::fs::write(
            root.join("app.iml"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<module type="JAVA_MODULE" version="4">
  <component name="NewModuleRootManager" inherit-compiler-output="true">
    <exclude-output />
    <content url="file://$MODULE_DIR$">
      <sourceFolder url="file://$MODULE_DIR$/src" isTestSource="false" />
      <sourceFolder url="file://$MODULE_DIR$/test" isTestSource="true" />
      <sourceFolder url="file://$MODULE_DIR$/res" type="java-resource" />
    </content>
    <orderEntry type="inheritedJdk" />
    <orderEntry type="sourceFolder" forTests="false" />
    <orderEntry type="library" name="gson" level="project" />
    <orderEntry type="module-library" scope="TEST"><library><CLASSES><root url="jar://$MODULE_DIR$/lib/junit.jar!/" /></CLASSES></library></orderEntry>
  </component>
</module>"#,
        )
        .unwrap();
        assert!(is_intellij_only(&root));
        let l = read(&root);
        assert_eq!(l.sources, vec!["src"]);
        assert_eq!(l.tests, vec!["test"]);
        assert_eq!(l.output.as_deref(), Some("out"));
        assert_eq!(l.jdk.as_deref(), Some("21"));
        let libs: Vec<String> = l.libraries.iter().map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(libs, vec!["junit.jar", "gson.jar"]);
        let s = settings(&root).unwrap();
        assert_eq!(s["sourcePaths"], serde_json::json!(["src", "test"]));
        std::fs::write(root.join("pom.xml"), "<project/>").unwrap();
        assert!(settings(&root).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
