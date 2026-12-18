//! glove-greetd: the login service of Glove OS on the BSD base (as loginwindow on the Mac).
//!
//! It runs as root (from /usr/local/etc/rc.d/glove_login) and speaks the greetd
//! protocol, the one the Glove login screen (`glove --greeter`) already speaks on Linux:
//! JSON messages preceded by their length (u32 in the processor's order) over the socket
//! in $GREETD_SOCK. In a loop:
//!
//! 1. At the first start of a boot, if /etc/glove/autologin names an account (the live
//!    system), that account's session starts right away, without the login screen.
//! 2. Otherwise the login screen starts as the greeter account; it asks for the account
//!    and the password (checked by PAM) and the session to start.
//! 3. When the login screen exits, the session starts as the account (its own process
//!    group, login name, groups and runtime folder) and is waited for; then back to 2.
//!
//! Usage: glove-greetd [--greeter-user NAME] [--vt N] [--session CMD] -- GREETER-CMD...

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const RUN_DIR: &str = "/var/run/glove-greetd";
const AUTOLOGIN: &str = "/etc/glove/autologin";
const PATH_VAR: &str = "/sbin:/bin:/usr/sbin:/usr/bin:/usr/local/sbin:/usr/local/bin";

// --- the protocol ------------------------------------------------------------------

/// What the login screen asked for, after a request.
#[derive(Debug, PartialEq)]
pub enum Pending {
    None,
    /// Start this session (as `user`) once the login screen exits.
    Session { user: String, cmd: Vec<String>, env: Vec<String> },
}

/// The conversation with the login screen.
#[derive(Default)]
pub struct Conversation {
    user: Option<String>,
    authenticated: bool,
}

fn auth_message(kind: &str, text: &str) -> Value {
    json!({"type": "auth_message", "auth_message_type": kind, "auth_message": text})
}

fn error(auth: bool, description: &str) -> Value {
    json!({"type": "error", "error_type": if auth { "auth_error" } else { "error" }, "description": description})
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

impl Conversation {
    /// Answers one request. `check` confirms the account and the password.
    pub fn handle(&mut self, request: &Value, check: &dyn Fn(&str, &str) -> bool, exists: &dyn Fn(&str) -> bool) -> (Value, Pending) {
        let success = json!({"type": "success"});
        match request.get("type").and_then(Value::as_str).unwrap_or("") {
            "create_session" => {
                let user = request.get("username").and_then(Value::as_str).unwrap_or("").to_string();
                if self.user.is_some() {
                    return (error(false, "a session is already being created"), Pending::None);
                }
                if user.is_empty() || !exists(&user) {
                    // The same answer as a wrong password: no telling which accounts exist.
                    return (error(true, "authentication failed"), Pending::None);
                }
                self.user = Some(user);
                self.authenticated = false;
                (auth_message("secret", "Password:"), Pending::None)
            }
            "post_auth_message_response" => {
                let Some(user) = self.user.clone() else { return (error(false, "no session"), Pending::None) };
                let password = request.get("response").and_then(Value::as_str).unwrap_or("");
                if check(&user, password) {
                    self.authenticated = true;
                    (success, Pending::None)
                } else {
                    self.user = None;
                    (error(true, "authentication failed"), Pending::None)
                }
            }
            "start_session" => {
                let (Some(user), true) = (self.user.clone(), self.authenticated) else {
                    return (error(false, "not authenticated"), Pending::None);
                };
                let cmd = strings(&request["cmd"]);
                if cmd.is_empty() {
                    return (error(false, "no command"), Pending::None);
                }
                let env = strings(&request["env"]).into_iter().filter(|e| e.contains('=')).collect();
                self.user = None;
                self.authenticated = false;
                (success, Pending::Session { user, cmd, env })
            }
            "cancel_session" => {
                self.user = None;
                self.authenticated = false;
                (success, Pending::None)
            }
            _ => (error(false, "unknown request"), Pending::None),
        }
    }
}

fn read_frame(s: &mut UnixStream) -> std::io::Result<Value> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let n = u32::from_ne_bytes(len) as usize;
    if n > 1 << 16 {
        return Err(std::io::Error::other("request too big"));
    }
    let mut buf = vec![0u8; n];
    s.read_exact(&mut buf)?;
    let v = serde_json::from_slice(&buf).map_err(std::io::Error::other);
    buf.iter_mut().for_each(|b| *b = 0);
    v
}

fn write_frame(s: &mut UnixStream, v: &Value) -> std::io::Result<()> {
    let text = v.to_string();
    s.write_all(&(text.len() as u32).to_ne_bytes())?;
    s.write_all(text.as_bytes())
}

// --- accounts ----------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Account {
    name: String,
    uid: u32,
    gid: u32,
    home: String,
    shell: String,
}

fn account(name: &str) -> Option<Account> {
    let c = CString::new(name).ok()?;
    unsafe {
        let pw = libc::getpwnam(c.as_ptr());
        if pw.is_null() {
            return None;
        }
        let s = |p: *const c_char| if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
        Some(Account { name: name.to_string(), uid: (*pw).pw_uid, gid: (*pw).pw_gid, home: s((*pw).pw_dir), shell: s((*pw).pw_shell) })
    }
}

/// An account people log into (not root, not a service account without a shell).
fn can_log_in(name: &str) -> bool {
    account(name).is_some_and(|a| a.uid >= 1000 && a.uid < 60000 && !a.shell.ends_with("nologin") && !a.shell.is_empty())
}

// --- PAM (loaded with dlopen: libpam.so.6 on FreeBSD, .0 on Linux) -----------------------

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    appdata: *mut c_void,
}

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;

extern "C" fn conversation(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse, appdata: *mut c_void) -> c_int {
    if n <= 0 || n > 32 || msgs.is_null() || resp.is_null() {
        return PAM_CONV_ERR;
    }
    unsafe {
        let out = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if out.is_null() {
            return PAM_BUF_ERR;
        }
        let password = &*(appdata as *const CString);
        for i in 0..n as usize {
            let m = &**msgs.add(i);
            (*out.add(i)).resp = match m.msg_style {
                PAM_PROMPT_ECHO_OFF => libc::strdup(password.as_ptr()),
                PAM_PROMPT_ECHO_ON => libc::strdup(c"".as_ptr()),
                _ => std::ptr::null_mut(),
            };
        }
        *resp = out;
    }
    PAM_SUCCESS
}

/// The PAM library of the system.
pub fn libpam() -> *mut c_void {
    for name in [c"libpam.so.6", c"libpam.so.0", c"libpam.so"] {
        let lib = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if !lib.is_null() {
            return lib;
        }
    }
    std::ptr::null_mut()
}

/// The PAM service: Glove's own login one, if installed (the package puts it in
/// /usr/local/etc/pam.d on the BSD base, which OpenPAM also reads), or the system's login.
fn pam_service() -> &'static CStr {
    if ["/etc/pam.d/glove-login", "/usr/local/etc/pam.d/glove-login"].iter().any(|p| Path::new(p).exists()) { c"glove-login" } else { c"login" }
}

fn pam_check(user: &str, password: &str) -> bool {
    type Start = unsafe extern "C" fn(*const c_char, *const c_char, *const PamConv, *mut *mut c_void) -> c_int;
    type Call = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    let (Ok(secret), Ok(cuser)) = (CString::new(password), CString::new(user)) else { return false };
    let rc = unsafe {
        let lib = libpam();
        if lib.is_null() {
            eprintln!("glove-greetd: no PAM library");
            return false;
        }
        let sym = |name: &CStr| libc::dlsym(lib, name.as_ptr());
        let (start, auth, acct, end) = (sym(c"pam_start"), sym(c"pam_authenticate"), sym(c"pam_acct_mgmt"), sym(c"pam_end"));
        if start.is_null() || auth.is_null() || acct.is_null() || end.is_null() {
            return false;
        }
        let start: Start = std::mem::transmute(start);
        let auth: Call = std::mem::transmute(auth);
        let acct: Call = std::mem::transmute(acct);
        let end: Call = std::mem::transmute(end);
        let conv = PamConv { conv: conversation, appdata: &secret as *const CString as *mut c_void };
        let mut h: *mut c_void = std::ptr::null_mut();
        let mut rc = start(pam_service().as_ptr(), cuser.as_ptr(), &conv, &mut h);
        if rc == PAM_SUCCESS {
            rc = auth(h, 0);
            if rc == PAM_SUCCESS {
                rc = acct(h, 0);
            }
            end(h, rc);
        }
        rc
    };
    let mut raw = secret.into_bytes();
    raw.iter_mut().for_each(|b| *b = 0);
    rc == PAM_SUCCESS
}

// --- processes ---------------------------------------------------------------------

struct Options {
    greeter_user: String,
    vt: String,
    session: Vec<String>,
    greeter: Vec<String>,
}

fn options() -> Options {
    let mut o = Options { greeter_user: "greeter".into(), vt: "1".into(), session: vec!["/usr/local/bin/glove-session".into()], greeter: Vec::new() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--greeter-user" => o.greeter_user = args.next().unwrap_or_default(),
            "--vt" => o.vt = args.next().unwrap_or_default(),
            "--session" => o.session = args.next().unwrap_or_default().split_whitespace().map(str::to_string).collect(),
            "--" => o.greeter = args.by_ref().collect(),
            _ => {}
        }
    }
    if o.greeter.is_empty() {
        o.greeter = vec!["/usr/local/bin/glove".into(), "--greeter".into()];
    }
    o
}

/// The account's runtime folder (XDG_RUNTIME_DIR), empty and its own.
fn runtime_dir(a: &Account) -> PathBuf {
    let dir = PathBuf::from(format!("/var/run/user/{}", a.uid));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    unsafe {
        if let Ok(c) = CString::new(dir.as_os_str().as_encoded_bytes()) {
            libc::chown(c.as_ptr(), a.uid, a.gid);
        }
    }
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    dir
}

/// A process as the account: its own session, login name, groups and folder.
fn as_account(cmd: &[String], a: &Account, vt: &str, extra: &[(String, String)]) -> Command {
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]);
    let run = runtime_dir(a);
    c.env_clear()
        .env("HOME", &a.home)
        .env("USER", &a.name)
        .env("LOGNAME", &a.name)
        .env("SHELL", &a.shell)
        .env("PATH", PATH_VAR)
        .env("LANG", std::env::var("LANG").unwrap_or_else(|_| "pt_BR.UTF-8".into()))
        .env("MM_CHARSET", "UTF-8")
        .env("XDG_RUNTIME_DIR", run)
        .env("XDG_SEAT", "seat0")
        .env("XDG_VTNR", vt);
    for (k, v) in extra {
        c.env(k, v);
    }
    let dir = if Path::new(&a.home).is_dir() { a.home.clone() } else { "/".into() };
    c.current_dir(dir);
    let (uid, gid) = (a.uid, a.gid);
    let name = CString::new(a.name.clone()).unwrap_or_default();
    unsafe {
        c.pre_exec(move || {
            libc::setsid();
            #[cfg(target_os = "freebsd")]
            libc::setlogin(name.as_ptr());
            if libc::initgroups(name.as_ptr(), gid as _) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    c
}

fn log_file(name: &str) -> Stdio {
    std::fs::File::create(format!("/var/log/{name}.log")).map(Stdio::from).unwrap_or_else(|_| Stdio::null())
}

/// Runs a session to its end.
fn run_session(user: &str, cmd: &[String], env: &[String], o: &Options) {
    let Some(a) = account(user) else { return };
    let extra: Vec<(String, String)> = env.iter().filter_map(|e| e.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    match as_account(cmd, &a, &o.vt, &extra).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut child) => {
            let _ = child.wait();
        }
        Err(e) => eprintln!("glove-greetd: session of {user}: {e}"),
    }
    let _ = std::fs::remove_dir_all(format!("/var/run/user/{}", a.uid));
}

/// The account of the automatic login, once per boot.
fn autologin() -> Option<String> {
    let done = Path::new(RUN_DIR).join("autologin-done");
    if done.exists() {
        return None;
    }
    let name: String = std::fs::read_to_string(AUTOLOGIN).ok()?.lines().next()?.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    let _ = std::fs::write(done, "");
    can_log_in(&name).then_some(name)
}

/// Runs the login screen until it exits; the session it asked for, if any.
fn run_greeter(o: &Options) -> Option<(String, Vec<String>, Vec<String>)> {
    let greeter = account(&o.greeter_user)?;
    let sock = Path::new(RUN_DIR).join("greeter.sock");
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).ok()?;
    unsafe {
        if let Ok(c) = CString::new(sock.as_os_str().as_encoded_bytes()) {
            libc::chown(c.as_ptr(), greeter.uid, greeter.gid);
        }
    }
    let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
    let _ = listener.set_nonblocking(true);
    let extra = vec![("GREETD_SOCK".to_string(), sock.to_string_lossy().into_owned()), ("GLOVE_SESSION".to_string(), o.session.join(" "))];
    let mut child: Child = as_account(&o.greeter, &greeter, &o.vt, &extra).stdin(Stdio::null()).stdout(log_file("glove-greeter")).stderr(log_file("glove-greeter")).spawn().ok()?;
    let mut conv = Conversation::default();
    let mut pending = Pending::None;
    let mut asked_at: Option<Instant> = None;
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        // The login screen exits after asking for a session; if it does not, it is closed.
        if asked_at.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        match listener.accept() {
            Ok((mut s, _)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_read_timeout(Some(Duration::from_secs(120)));
                while let Ok(req) = read_frame(&mut s) {
                    let (reply, p) = conv.handle(&req, &pam_check, &can_log_in);
                    if let Pending::Session { .. } = p {
                        pending = p;
                        asked_at = Some(Instant::now());
                    }
                    if write_frame(&mut s, &reply).is_err() {
                        break;
                    }
                }
                // A closed connection drops a half-made session.
                conv = Conversation::default();
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let _ = std::fs::remove_file(&sock);
    match pending {
        Pending::Session { user, cmd, env } => Some((user, cmd, env)),
        Pending::None => None,
    }
}

fn main() {
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("glove-greetd: runs as root (the login service of Glove OS)");
        std::process::exit(1);
    }
    let o = options();
    let _ = std::fs::create_dir_all(RUN_DIR);
    let _ = std::fs::set_permissions(RUN_DIR, std::fs::Permissions::from_mode(0o755));
    if let Some(user) = autologin() {
        run_session(&user, &o.session, &[], &o);
    }
    let mut failures = 0u32;
    loop {
        let started = Instant::now();
        match run_greeter(&o) {
            Some((user, cmd, env)) => {
                failures = 0;
                run_session(&user, &cmd, &env, &o);
            }
            None => {
                // A login screen that dies at once again and again: wait longer each time.
                failures = if started.elapsed() < Duration::from_secs(10) { failures + 1 } else { 0 };
                std::thread::sleep(Duration::from_secs(u64::from(failures.min(30))));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(u: &str, p: &str) -> bool {
        u == "ana" && p == "certa"
    }
    fn exists(u: &str) -> bool {
        u == "ana"
    }

    #[test]
    fn logs_in_with_the_right_password() {
        let mut c = Conversation::default();
        let (r, _) = c.handle(&json!({"type": "create_session", "username": "ana"}), &ok, &exists);
        assert_eq!(r["auth_message_type"], "secret");
        let (r, _) = c.handle(&json!({"type": "post_auth_message_response", "response": "certa"}), &ok, &exists);
        assert_eq!(r["type"], "success");
        let (r, p) = c.handle(&json!({"type": "start_session", "cmd": ["glove-session"], "env": ["XDG_SESSION_DESKTOP=glove", "bad"]}), &ok, &exists);
        assert_eq!(r["type"], "success");
        assert_eq!(p, Pending::Session { user: "ana".into(), cmd: vec!["glove-session".into()], env: vec!["XDG_SESSION_DESKTOP=glove".into()] });
    }

    #[test]
    fn a_wrong_password_or_account_starts_nothing() {
        let mut c = Conversation::default();
        c.handle(&json!({"type": "create_session", "username": "ana"}), &ok, &exists);
        let (r, _) = c.handle(&json!({"type": "post_auth_message_response", "response": "errada"}), &ok, &exists);
        assert_eq!(r["error_type"], "auth_error");
        let (r, p) = c.handle(&json!({"type": "start_session", "cmd": ["sh"]}), &ok, &exists);
        assert_eq!(r["type"], "error");
        assert_eq!(p, Pending::None);
        // An account that does not exist gets the same answer as a wrong password.
        let mut c = Conversation::default();
        let (r, _) = c.handle(&json!({"type": "create_session", "username": "root"}), &ok, &exists);
        assert_eq!(r["error_type"], "auth_error");
    }

    #[test]
    fn speaks_the_greetd_frames() {
        let (mut a, mut b) = UnixStream::pair().unwrap();
        write_frame(&mut a, &json!({"type": "cancel_session"})).unwrap();
        assert_eq!(read_frame(&mut b).unwrap()["type"], "cancel_session");
    }

    #[test]
    fn finds_the_pam_library() {
        assert!(!libpam().is_null());
    }
}
