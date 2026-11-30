//! Ambientes gráficos instalados (os .desktop de wayland-sessions e xsessions),
//! para escolher na tela de login. O Glove vem primeiro; a última escolha fica
//! guardada na pasta do usuário da tela de login.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Nome do arquivo sem ".desktop" (ex.: "glove", "zorin-xorg").
    pub id: String,
    pub name: String,
    /// The Exec line of the .desktop as written (its words come from `exec_words`).
    pub exec: String,
    pub x11: bool,
    pub desktop_names: String,
}

impl Session {
    /// Command and variables for greetd to start this session. X11 sessions go up through
    /// `startx` (greetd only starts programs; startx is what opens the X server).
    ///
    /// greetd (0.10) does not run the list as arguments: it joins the parts with spaces,
    /// unquoted, and runs `/bin/sh -c '…; exec <joined parts>'`. So each part carries the
    /// shell quotes it needs, and there is no `sh -c` of ours in between (the inner one got
    /// just "exec" as its script, left with 0 and the login screen came back).
    pub fn command(&self) -> (Vec<String>, Vec<String>) {
        let mut env = vec![format!("XDG_SESSION_DESKTOP={}", self.id), format!("XDG_SESSION_TYPE={}", if self.x11 { "x11" } else { "wayland" })];
        if !self.desktop_names.is_empty() {
            env.push(format!("XDG_CURRENT_DESKTOP={}", self.desktop_names.trim_end_matches(';').replace(';', ":")));
        }
        let mut words = exec_words(&self.exec);
        let cmd: Vec<String> = if self.x11 {
            // startx takes the first argument as the session program only when it is a
            // path ("/…" or "./…"); otherwise it hands it to the default xinitrc.
            if let Some((first, full)) = words.first_mut().and_then(|f| find_in_path(f).map(|p| (f, p))) {
                *first = full.to_string_lossy().into_owned();
            }
            std::iter::once("startx".to_string()).chain(words).chain(["--".to_string(), "-keeptty".to_string()]).collect()
        } else {
            words
        };
        (cmd.iter().map(|w| sh_word(w)).collect(), env)
    }
}

/// The words of a .desktop Exec (per the spec: split on spaces, double quotes around the
/// ones with spaces, and `\` escaping `"`, `` ` ``, `$` and `\` inside them). Field codes
/// (`%f`, `%U`…) are dropped and `%%` becomes `%`.
fn exec_words(exec: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted, mut any) = (String::new(), false, false);
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            '\\' if quoted => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter()
        .filter(|w| !(w.len() == 2 && w.starts_with('%') && w != "%%"))
        .map(|w| w.replace("%%", "%"))
        .collect()
}

/// A word ready for the shell: as it is when it only has characters the shell leaves
/// alone; otherwise in single quotes.
fn sh_word(w: &str) -> String {
    if !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c)) {
        w.to_string()
    } else {
        format!("'{}'", w.replace('\'', "'\\''"))
    }
}

/// The full path of a program (as given when it has a "/"; otherwise through the PATH).
fn find_in_path(p: &str) -> Option<PathBuf> {
    if p.contains('/') {
        return Path::new(p).is_file().then(|| PathBuf::from(p));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(p)).find(|f| f.is_file())
}

/// Lê um .desktop de sessão (None se escondido ou se o programa não existe).
pub fn parse(id: &str, text: &str, x11: bool) -> Option<Session> {
    let (mut name, mut name_pt, mut exec, mut try_exec, mut names) = (None, None, None, None, String::new());
    let mut in_entry = false;
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "Name" => name = Some(v.trim().to_string()),
                "Name[pt_BR]" | "Name[pt]" => name_pt = name_pt.or(Some(v.trim().to_string())),
                "Exec" => exec = Some(v.trim().to_string()),
                "TryExec" => try_exec = Some(v.trim().to_string()),
                "DesktopNames" => names = v.trim().to_string(),
                "Hidden" | "NoDisplay" if v.trim() == "true" => return None,
                _ => {}
            }
        }
    }
    if let Some(t) = try_exec {
        if !in_path(&t) {
            return None;
        }
    }
    // As written in the file (quotes included); field codes (%f, %U…) go in `exec_words`.
    let exec = exec?;
    let mut name = name_pt.or(name)?;
    if x11 && !name.to_lowercase().contains("x") {
        name.push_str(" (X11)");
    }
    Some(Session { id: id.to_string(), name, exec, x11, desktop_names: names })
}

fn in_path(p: &str) -> bool {
    find_in_path(p).is_some()
}

/// As sessões instaladas, o Glove primeiro (com o comando de `glove_cmd`).
pub fn list(glove_cmd: &[String]) -> Vec<Session> {
    let mut out = vec![Session { id: "glove".into(), name: "Glove".into(), exec: glove_cmd.join(" "), x11: false, desktop_names: "Glove".into() }];
    let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let has_x = in_path("startx");
    for base in data.split(':').filter(|d| !d.is_empty()) {
        for (sub, x11) in [("wayland-sessions", false), ("xsessions", true)] {
            if x11 && !has_x {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(Path::new(base).join(sub)) else { continue };
            let mut found: Vec<Session> = rd
                .flatten()
                .filter_map(|e| {
                    let f = e.file_name().to_string_lossy().into_owned();
                    let id = f.strip_suffix(".desktop")?.to_string();
                    let text = std::fs::read_to_string(e.path()).ok()?;
                    parse(&id, &text, x11)
                })
                .filter(|s| s.id != "glove" && !s.name.eq_ignore_ascii_case("glove"))
                .collect();
            found.sort_by_key(|s| s.name.to_lowercase());
            for s in found {
                if !out.iter().any(|o| o.id == s.id && o.x11 == s.x11) {
                    out.push(s);
                }
            }
        }
    }
    out
}

/// The file with the last choice, in the cache folder of the login screen's user.
const MEMORY: &str = "glove-login-session";
/// Its name up to Glove 0.15.1.
const OLD_MEMORY: &str = "glove-login-sessao";

fn cache_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(home.join(".cache"))
}

fn memory() -> Option<PathBuf> {
    Some(cache_dir()?.join(MEMORY))
}

/// A sessão escolhida da última vez (id e se é X11).
pub fn last() -> Option<(String, bool)> {
    last_in(&cache_dir()?)
}

/// The last choice kept in `dir`. The file an older version left there takes today's name
/// first; it happens once: after that there is nothing left to move.
fn last_in(dir: &Path) -> Option<(String, bool)> {
    glove_config::move_stored(&dir.join(OLD_MEMORY), &dir.join(MEMORY));
    let t = std::fs::read_to_string(dir.join(MEMORY)).ok()?;
    let (id, kind) = t.trim().split_once(' ').unwrap_or((t.trim(), "wayland"));
    Some((id.to_string(), kind == "x11"))
}

pub fn remember(s: &Session) {
    if let Some(p) = memory() {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, format!("{} {}\n", s.id, if s.x11 { "x11" } else { "wayland" }));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn le_sessao() {
        let t = "[Desktop Entry]\nName=Zorin Desktop on Xorg\nExec=env A=b /usr/bin/gnome-session --session=zorin %U\nDesktopNames=zorin;GNOME;\n";
        let s = super::parse("zorin-xorg", t, true).unwrap();
        assert_eq!(s.exec, "env A=b /usr/bin/gnome-session --session=zorin %U");
        let (cmd, env) = s.command();
        assert_eq!(cmd[0], "startx");
        assert!(env.contains(&"XDG_CURRENT_DESKTOP=zorin:GNOME".to_string()));
        assert!(super::parse("x", "[Desktop Entry]\nName=X\nExec=x\nNoDisplay=true\n", false).is_none());
    }

    /// What greetd 0.10 does with the list: the parts joined with spaces, no quotes, after
    /// an `exec` in a `/bin/sh -c` (its reading of the profiles left out). `path` goes first
    /// in the PATH of that shell.
    fn run_like_greetd(cmd: &[String], path: &std::path::Path) -> String {
        let script = format!("exec {}", cmd.join(" "));
        let out = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .env("PATH", format!("{}:{}", path.display(), std::env::var("PATH").unwrap_or_default()))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// A program that says it ran and prints its arguments ("RODOU|a|b").
    fn args_printer(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join(name);
        std::fs::write(&p, "#!/bin/sh\nprintf RODOU\nfor a; do printf '|%s' \"$a\"; done\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    /// A Wayland session other than the Glove (like "clover", Exec=clover-session) has to
    /// run: it used to go as `sh -c "exec clover-session"`, and greetd joining it made the
    /// inner shell run just "exec" and leave, back to the login screen.
    #[test]
    fn wayland_session_runs_under_greetd() {
        let d = test_dir("wayland");
        args_printer(&d, "clover-session");
        let s = super::parse("clover", "[Desktop Entry]\nName=Clover\nExec=clover-session\n", false);
        // TryExec is not set: the session is listed even with the program out of the PATH.
        let s = s.unwrap();
        assert_eq!(s.command().0, vec!["clover-session"]);
        assert_eq!(run_like_greetd(&s.command().0, &d), "RODOU");
        // Arguments with spaces, quotes and field codes, as the Exec of a .desktop writes them.
        let p = args_printer(&d, "with args");
        let t = format!("[Desktop Entry]\nName=W\nExec=\"{}\" --a=\"x y\" \"it's\" 100%% %U\n", p.display());
        let s = super::parse("w", &t, false).unwrap();
        assert_eq!(run_like_greetd(&s.command().0, &d), "RODOU|--a=x y|it's|100%");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// X11: `startx` with the program by its full path (otherwise startx hands the words to
    /// the default xinitrc) and its arguments, each one arriving whole.
    #[test]
    fn x11_session_reaches_startx_whole() {
        let d = test_dir("x11");
        args_printer(&d, "startx");
        let t = "[Desktop Entry]\nName=Zorin\nExec=env A=b /usr/bin/gnome-session \"--name=Zorin Desktop\" %U\n";
        let s = super::parse("zorin-xorg", t, true).unwrap();
        let cmd = s.command().0;
        let env = super::find_in_path("env").unwrap();
        assert_eq!(run_like_greetd(&cmd, &d), format!("RODOU|{}|A=b|/usr/bin/gnome-session|--name=Zorin Desktop|--|-keeptty", env.display()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn exec_words_follow_the_desktop_spec() {
        assert_eq!(super::exec_words(r#"sh -c "echo \"oi\" \$HOME" %f 100%%"#), vec!["sh", "-c", r#"echo "oi" $HOME"#, "100%"]);
        assert_eq!(super::exec_words("  a   b  "), vec!["a", "b"]);
        assert_eq!(super::exec_words(r#"a """#), vec!["a", ""]);
    }

    /// An empty folder of its own for a test (never the real home).
    fn test_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glove-login-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn old_choice_takes_todays_name_once() {
        let d = test_dir("old");
        std::fs::write(d.join("glove-login-sessao"), "zorin-xorg x11\n").unwrap();
        assert_eq!(super::last_in(&d), Some(("zorin-xorg".to_string(), true)));
        assert!(!d.join("glove-login-sessao").exists());
        assert_eq!(std::fs::read_to_string(d.join("glove-login-session")).unwrap(), "zorin-xorg x11\n");
        // The second time there is nothing left to do.
        assert_eq!(super::last_in(&d), Some(("zorin-xorg".to_string(), true)));
        assert_eq!(std::fs::read_to_string(d.join("glove-login-session")).unwrap(), "zorin-xorg x11\n");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn todays_choice_is_left_alone() {
        let d = test_dir("new");
        // The file in use wins: an old one beside it stays where it is.
        std::fs::write(d.join("glove-login-session"), "glove wayland\n").unwrap();
        std::fs::write(d.join("glove-login-sessao"), "zorin-xorg x11\n").unwrap();
        assert_eq!(super::last_in(&d), Some(("glove".to_string(), false)));
        assert_eq!(std::fs::read_to_string(d.join("glove-login-session")).unwrap(), "glove wayland\n");
        assert!(d.join("glove-login-sessao").exists());
        // Nothing chosen yet: nothing is created.
        let empty = test_dir("empty");
        assert_eq!(super::last_in(&empty), None);
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }
}
