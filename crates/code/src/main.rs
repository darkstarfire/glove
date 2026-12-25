//! Glove Code (`gcode`): the code editor and IDE of the Glove OS.
//!
//! `gcode [pasta] [arquivo[:linha[:coluna]]]…` works as the `code` of the VS Code: with a
//! Glove Code already open the request goes to it (through a socket) and the command ends
//! at once; with none, the window starts detached from the terminal. `-w` waits for the tab
//! to close (for `git commit`), `-n` opens another window, `-` reads the standard input.

pub mod core;
mod app;

use crate::core::cli::{self, Parsed, Reply, Request, Target};
use glove_ui::{run, WindowOptions};
use std::os::unix::net::UnixListener;
use std::os::unix::process::CommandExt;
use std::time::{Duration, Instant};

const DETACHED: &str = "GLOVE_CODE_DETACHED";
const REQUEST: &str = "GLOVE_CODE_REQUEST";

pub fn main() {
    // The built-in language servers (started by the window itself).
    if std::env::var("GLOVE_CODE_SERVER").is_ok_and(|v| v == "spring-properties") {
        core::springls::serve();
        return;
    }
    // The Claude Code through `claude -p`, and the MCP server of the editor (for the agent).
    match std::env::var("GLOVE_CODE_SERVER").as_deref() {
        Ok("claude-p") => return core::claudep::serve(),
        Ok("mcp") => {
            let a: Vec<String> = std::env::args().collect();
            if let Some(k) = a.iter().position(|x| x == "--mcp-editor") {
                core::mcp::serve(a.get(k + 1).map(String::as_str).unwrap_or(""));
            }
            return;
        }
        _ => {}
    }
    // The window itself (started by the command, detached; or the CPU audit of the apps).
    if std::env::var_os("GLOVE_CPU_AUDIT").is_some() {
        window(Request::default());
        return;
    }
    if std::env::var_os(DETACHED).is_some() {
        let req: Request = std::env::var(REQUEST).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // Single thread here, before the window starts any.
        unsafe {
            std::env::remove_var(DETACHED);
            std::env::remove_var(REQUEST);
        }
        window(req);
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().unwrap_or_else(|_| "/".into());
    let req = match cli::parse(&args, &cwd) {
        Parsed::Help => {
            println!("{}", cli::help_text());
            return;
        }
        Parsed::Version => {
            println!("Glove Code {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Parsed::Error(e) => {
            eprintln!("gcode: {e}");
            eprintln!("{}", cli::help_text());
            std::process::exit(2);
        }
        Parsed::Open(r) => r,
        Parsed::Stdin(mut r) => {
            // The text of the pipe goes to a file of its own, opened like any other.
            let mut text = Vec::new();
            let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut text);
            let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
            let p = dir.join(format!("gcode-stdin-{}.txt", std::process::id()));
            if std::fs::write(&p, &text).is_err() {
                eprintln!("gcode: não deu para guardar a entrada padrão");
                std::process::exit(1);
            }
            r.files.push(Target { path: p, line: None, col: None });
            r
        }
    };
    let mut req = req;
    if !req.new_window {
        match cli::send(&req) {
            Reply::Done => return,
            // Every window has its projects: a new one, empty (not the last session).
            Reply::NewWindow => req.new_window = true,
            Reply::Nobody => {}
        }
    }
    start_detached(&req);
}

/// Starts the window as a process of its own, out of the terminal (it keeps going when the
/// terminal closes). With `-w`, the command then waits for the tab to close.
fn start_detached(req: &Request) {
    let exe = std::env::current_exe().unwrap_or_else(|_| "glove-apps".into());
    let mut first = req.clone();
    let wait = first.wait;
    first.wait = false;
    let mut c = std::process::Command::new(exe);
    c.arg0("gcode")
        .env(DETACHED, "1")
        .env(REQUEST, serde_json::to_string(&first).unwrap_or_default())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    // For measuring (GLOVE_PROF and the others): the errors of the window in a file.
    if let Some(f) = std::env::var_os("GLOVE_CODE_STDERR").and_then(|p| std::fs::File::create(p).ok()) {
        c.stderr(f);
    }
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    if let Err(e) = c.spawn() {
        eprintln!("gcode: {e}");
        std::process::exit(1);
    }
    if wait && !req.files.is_empty() {
        // The window opens the files; then the waiting goes through the socket.
        let mut again = req.clone();
        again.folder = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(100));
            if cli::send(&again) == Reply::Done {
                return;
            }
        }
    }
}

/// The window: listens to the other `gcode` commands (the first window takes the socket).
fn window(req: Request) {
    let listener = listen();
    let app = app::CodeApp::new(req, listener);
    let opts = WindowOptions { title: "Glove Code".into(), app_id: "glove.Code".into(), size: window_size(), fixed: false, min_size: Some((560, 360)) };
    if let Err(e) = run(opts, app) {
        eprintln!("gcode: {e}");
    }
}

/// 1280×820, or 90% of the main screen when it is smaller (the menu bar and the dock
/// take the rest).
fn window_size() -> (u32, u32) {
    let screen = glove_config::OutputsInfo::load()
        .and_then(|o| o.outputs.into_iter().find(|o| o.primary && o.active).map(|o| (o.rect.2, o.rect.3)))
        .filter(|(w, h)| *w > 0 && *h > 0);
    match screen {
        Some((w, h)) => ((w as f32 * 0.9).min(1280.0) as u32, ((h as f32 - 90.0) * 0.95).clamp(360.0, 820.0) as u32),
        None => (1280, 820),
    }
}

/// The socket of the window: the first window takes `glove-code.sock`; with it taken, one of
/// its own (`glove-code-<pid>.sock`), so `gcode pasta` finds the window of each project.
fn listen() -> Option<UnixListener> {
    let p = cli::socket_path();
    let l = match UnixListener::bind(&p) {
        Ok(l) => l,
        Err(_) => {
            if std::os::unix::net::UnixStream::connect(&p).is_ok() {
                // Another window keeps the main one.
                let own = cli::window_socket_path(std::process::id());
                let _ = std::fs::remove_file(&own);
                UnixListener::bind(&own).ok()?
            } else {
                let _ = std::fs::remove_file(&p);
                UnixListener::bind(&p).ok()?
            }
        }
    };
    let _ = l.set_nonblocking(true);
    Some(l)
}
