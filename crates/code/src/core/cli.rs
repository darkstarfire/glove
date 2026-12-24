//! The command line of `gcode` (as the `code` of the VS Code): folders, files and
//! `file:line:column`, `-n` (new window), `-w` (wait for the tab to close, for `git commit`),
//! `-d a b` (compare), `-` (read the standard input). With a Glove Code already open, the
//! request goes to it through a socket in `$XDG_RUNTIME_DIR` and the command ends at once.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A file to open, with the place of the cursor (from 1, as typed).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub path: PathBuf,
    pub line: Option<usize>,
    pub col: Option<usize>,
}

/// What the command line asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// The folder to open as the project (the first folder given).
    pub folder: Option<PathBuf>,
    pub files: Vec<Target>,
    pub new_window: bool,
    pub reuse_window: bool,
    pub wait: bool,
    pub diff: Option<(PathBuf, PathBuf)>,
    /// Only the window that already has the folder (or the files, in one of its projects)
    /// takes it; the others answer "new".
    #[serde(default)]
    pub owner_only: bool,
    /// A project to add to the window (Arquivo ▸ Adicionar Pasta ao Projeto).
    #[serde(default)]
    pub add: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Open(Request),
    Version,
    Help,
    /// `-` : the text of the standard input, to open in a new tab.
    Stdin(Request),
    Error(String),
}

/// `path:line:col`, `path:line` or `path`. A file whose name really has the colons wins
/// (it exists as typed).
pub fn split_position(arg: &str, cwd: &Path) -> Target {
    let abs = |p: &str| -> PathBuf {
        let p = Path::new(p);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            cwd.join(p)
        }
    };
    if abs(arg).exists() {
        return Target { path: abs(arg), line: None, col: None };
    }
    let parts: Vec<&str> = arg.rsplitn(3, ':').collect();
    match parts.as_slice() {
        [c, l, p] if l.parse::<usize>().is_ok() && c.parse::<usize>().is_ok() => Target { path: abs(p), line: l.parse().ok(), col: c.parse().ok() },
        [l, p] if l.parse::<usize>().is_ok() => Target { path: abs(p), line: l.parse().ok(), col: None },
        [l, p, ..] if l.parse::<usize>().is_ok() => Target { path: abs(p), line: l.parse().ok(), col: None },
        _ => Target { path: abs(arg), line: None, col: None },
    }
}

/// Clean path: no `.` or `..` parts (without touching the disk).
pub fn clean(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn parse(args: &[String], cwd: &Path) -> Parsed {
    let mut r = Request::default();
    let mut stdin = false;
    let mut i = 0;
    let mut rest_are_paths = false;
    while i < args.len() {
        let a = args[i].as_str();
        if !rest_are_paths {
            match a {
                "--" => {
                    rest_are_paths = true;
                    i += 1;
                    continue;
                }
                "-v" | "--version" => return Parsed::Version,
                "-h" | "--help" => return Parsed::Help,
                "-n" | "--new-window" => {
                    r.new_window = true;
                    i += 1;
                    continue;
                }
                "-a" | "--add" => {
                    r.add = true;
                    i += 1;
                    continue;
                }
                "-r" | "--reuse-window" => {
                    r.reuse_window = true;
                    i += 1;
                    continue;
                }
                "-w" | "--wait" => {
                    r.wait = true;
                    i += 1;
                    continue;
                }
                // -g is what the VS Code needs for file:line; here it is always on.
                "-g" | "--goto" => {
                    i += 1;
                    continue;
                }
                "-d" | "--diff" => {
                    if i + 2 >= args.len() {
                        return Parsed::Error(glove_config::tr!("-d precisa de dois arquivos").to_string());
                    }
                    let a = split_position(&args[i + 1], cwd).path;
                    let b = split_position(&args[i + 2], cwd).path;
                    r.diff = Some((clean(&a), clean(&b)));
                    i += 3;
                    continue;
                }
                "-" => {
                    stdin = true;
                    i += 1;
                    continue;
                }
                s if s.starts_with('-') && s.len() > 1 => {
                    return Parsed::Error(glove_config::tr!("opção desconhecida: {}", s).to_string());
                }
                _ => {}
            }
        }
        let mut t = split_position(a, cwd);
        t.path = clean(&t.path);
        if t.path.is_dir() {
            if r.folder.is_none() {
                r.folder = Some(t.path);
            }
        } else {
            r.files.push(t);
        }
        i += 1;
    }
    if stdin {
        Parsed::Stdin(r)
    } else {
        Parsed::Open(r)
    }
}

pub fn help_text() -> String {
    glove_config::tr!(
        "Uso: gcode [opções] [pastas e arquivos…]\n\n\
         Abre o Glove Code. Uma pasta vira o projeto; arquivos abrem em abas\n\
         (arquivo:linha:coluna põe o cursor no lugar).\n\n\
         Opções:\n\
         \x20 -n, --new-window     abre outra janela\n\
         \x20 -a, --add            acrescenta a pasta aos projetos da janela aberta\n\
         \x20 -r, --reuse-window   usa a janela aberta, mesmo com outra pasta\n\
         \x20 -w, --wait           espera a aba fechar (para o git commit)\n\
         \x20 -d, --diff A B       compara dois arquivos\n\
         \x20 -                    lê o texto da entrada padrão\n\
         \x20 -v, --version        mostra a versão\n\
         \x20 -h, --help           mostra esta ajuda\n"
    )
    .to_string()
}

/// The socket of the open Glove Code.
pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join("glove-code.sock")
}

/// What the open Glove Code answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// Opened there.
    Done,
    /// The window has another folder: start a window of its own.
    NewWindow,
    /// Nobody is listening (no Glove Code open, or a dead socket).
    Nobody,
}

/// The socket of this window: the first window takes `glove-code.sock`, the others one with
/// their process number.
pub fn window_socket_path(pid: u32) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join(format!("glove-code-{pid}.sock"))
}

/// The sockets of the open windows: the first window's, then the others' (newest first).
pub fn all_sockets() -> Vec<PathBuf> {
    let main = socket_path();
    let dir = main.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut others: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("glove-code-") && e.file_name().to_string_lossy().ends_with(".sock"))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
        .collect();
    others.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = vec![main];
    out.extend(others.into_iter().map(|o| o.1));
    out
}

/// Sends the request to the open windows. The window that has the folder (or the files) takes
/// it; a folder nobody has, or `gcode` alone with a project in every window, starts a window
/// of its own (`NewWindow`); files of no project go to the first window. With `wait`, returns
/// only when the tab closes.
pub fn send(req: &Request) -> Reply {
    let socks = all_sockets();
    if req.reuse_window {
        return socks.iter().map(|s| send_to(s, req)).find(|r| *r != Reply::Nobody).unwrap_or(Reply::Nobody);
    }
    let mut anyone = false;
    let mut probe = req.clone();
    probe.owner_only = true;
    for s in &socks {
        match send_to(s, &probe) {
            Reply::Done => return Reply::Done,
            Reply::NewWindow => anyone = true,
            Reply::Nobody => {}
        }
    }
    if !anyone {
        return Reply::Nobody;
    }
    if req.folder.is_some() || req.files.is_empty() && req.diff.is_none() {
        return Reply::NewWindow;
    }
    // Loose files: the first window that answers.
    for s in &socks {
        match send_to(s, req) {
            Reply::Nobody => continue,
            r => return r,
        }
    }
    Reply::Nobody
}

pub fn send_to(sock: &Path, req: &Request) -> Reply {
    use std::io::{BufRead, BufReader, Write};
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(sock) else {
        // The socket of a window that is gone.
        if sock.file_name().is_some_and(|n| n.to_string_lossy().starts_with("glove-code-")) {
            let _ = std::fs::remove_file(sock);
        }
        return Reply::Nobody;
    };
    let line = serde_json::to_string(req).unwrap_or_default();
    if s.write_all(format!("{line}\n").as_bytes()).is_err() {
        return Reply::Nobody;
    }
    let mut r = BufReader::new(s);
    let mut answer = String::new();
    if r.read_line(&mut answer).unwrap_or(0) == 0 {
        return Reply::Nobody;
    }
    match answer.trim() {
        "new" => Reply::NewWindow,
        _ => {
            if req.wait {
                // The second line comes when the tab of the file closes.
                let mut done = String::new();
                let _ = r.read_line(&mut done);
            }
            Reply::Done
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn positions_and_folders() {
        let dir = std::env::temp_dir().join(format!("glove-code-cli-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/Main.java"), "x").unwrap();
        let Parsed::Open(r) = parse(&args(&[".", "src/Main.java:10:5", "novo.txt"]), &dir) else { panic!() };
        assert_eq!(r.folder.as_deref(), Some(dir.as_path()));
        assert_eq!(r.files[0], Target { path: dir.join("src/Main.java"), line: Some(10), col: Some(5) });
        assert_eq!(r.files[1].path, dir.join("novo.txt"));
        let Parsed::Open(r) = parse(&args(&["-w", "src/Main.java:3"]), &dir) else { panic!() };
        assert!(r.wait);
        assert_eq!(r.files[0].line, Some(3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn options() {
        let cwd = Path::new("/tmp");
        assert_eq!(parse(&args(&["--version"]), cwd), Parsed::Version);
        assert_eq!(parse(&args(&["-h"]), cwd), Parsed::Help);
        assert!(matches!(parse(&args(&["-x"]), cwd), Parsed::Error(_)));
        let Parsed::Open(r) = parse(&args(&["-d", "a.txt", "b.txt"]), cwd) else { panic!() };
        assert_eq!(r.diff, Some((PathBuf::from("/tmp/a.txt"), PathBuf::from("/tmp/b.txt"))));
        assert!(matches!(parse(&args(&["-"]), cwd), Parsed::Stdin(_)));
        let Parsed::Open(r) = parse(&args(&["-n", "--", "-arquivo"]), cwd) else { panic!() };
        assert!(r.new_window);
        assert_eq!(r.files[0].path, PathBuf::from("/tmp/-arquivo"));
    }

    #[test]
    fn the_request_goes_through_the_socket() {
        // A listener on a socket of its own: the request arrives whole, and --wait returns
        // only after the second line.
        let dir = std::env::temp_dir().join(format!("glove-code-sock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("glove-code.sock");
        let _ = std::fs::remove_file(&sock);
        let l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        let t = std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            let (s, _) = l.accept().unwrap();
            let mut line = String::new();
            BufReader::new(s.try_clone().unwrap()).read_line(&mut line).unwrap();
            let req: Request = serde_json::from_str(line.trim()).unwrap();
            let mut s = s;
            s.write_all(b"ok\n").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            s.write_all(b"closed\n").unwrap();
            req
        });
        let req = Request { files: vec![Target { path: "/x/y.rs".into(), line: Some(2), col: None }], wait: true, ..Default::default() };
        assert_eq!(send_to(&sock, &req), Reply::Done);
        assert_eq!(t.join().unwrap(), req);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
