//! `pam_glove.so`: a finger instead of the password, for the screens of Glove.
//!
//! Before the modules that ask for the password:
//!
//! ```text
//! -auth [success=done default=ignore] /usr/lib/glove/pam_glove.so helper=/usr/lib/glove/glove-fingerprint-check
//! ```
//!
//! It runs the helper (which talks to fprintd) and, while the finger does not come, asks a
//! short question over and over: `glove-auth-method:STATE`. Who draws the screen answers
//! `fingerprint` to go on waiting; any other answer goes to the password at once. That is why
//! pam_fprintd does not serve: it stays quiet until its time is over, and greetd cannot
//! interrupt it. A program that does not know the question falls into the password too.
//!
//! In the Terminal (`terminal`), sudo is not a screen of Glove: there the module writes on the
//! terminal and takes a finger or the password, typed in the same line. The password goes on to
//! the modules that check it, as if it had been asked by them.
//!
//! Whatever goes wrong (no reader, no fprintd, no helper) also goes to the password: the
//! module only ever says "success" or "ignore me" (and, in the Terminal, "given up": Ctrl+C).
//!
//! It runs inside greetd, polkit and sudo, as root: no dependencies besides libc, and no
//! code that can panic (it would take the program down).

// Only Linux has the greetd and the fprintd it is for.
#![cfg(target_os = "linux")]

use libc::{c_char, c_int, c_void};
use std::ffi::{CStr, CString};

const PAM_SUCCESS: c_int = 0;
const PAM_IGNORE: c_int = 25;
const PAM_ABORT: c_int = 26;
const PAM_USER: c_int = 2;
const PAM_RHOST: c_int = 4;
const PAM_CONV: c_int = 5;
const PAM_AUTHTOK: c_int = 6;
const PAM_PROMPT_ECHO_ON: c_int = 2;

/// How the question starts.
pub const QUESTION: &str = "glove-auth-method:";
/// The answer that goes on waiting for the finger.
pub const FINGERPRINT: &str = "fingerprint";

/// Between two questions: how long the password button may take to answer.
const PACE_MS: c_int = 150;
/// In the Terminal, how long the finger is waited for: then, the password as always.
const TERMINAL_MS: c_int = 60_000;
/// How long the reader may take to be ready.
const START_MS: i32 = 6000;

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Response {
    text: *mut c_char,
    code: c_int,
}

#[repr(C)]
struct Conv {
    ask: Option<unsafe extern "C" fn(c_int, *mut *const Message, *mut *mut Response, *mut c_void) -> c_int>,
    data: *mut c_void,
}

type SetItem = unsafe extern "C" fn(*const c_void, c_int, *const c_void) -> c_int;
type GetItem = unsafe extern "C" fn(*const c_void, c_int, *mut *const c_void) -> c_int;

/// What the line in /etc/pam.d asks.
struct Options {
    helper: CString,
    /// Fingers not recognized before going to the password.
    tries: u32,
    /// Asks before looking for the reader, so that who already has the password does not wait.
    ask_first: bool,
    /// Only when the program that asks (the parent of this one) has one of these names: the
    /// others would show the question to the person. It is not a protection, only manners.
    asked_by: Option<Vec<String>>,
    /// Only for the person who is at the screen of this computer, asking for themselves. In
    /// polkit and in sudo anybody may start a request in the name of an administrator, also from
    /// far away (neither says PAM_RHOST), and wait for them to touch the reader for another
    /// reason. Without this, that touch would grant it. In the login nobody is in yet.
    local_session: bool,
    /// sudo in a terminal: the module itself talks to the person, in it.
    terminal: bool,
}

/// The value of `key` in a file of KEY=value lines (the ones of logind, written by root).
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
}

/// The session in the cgroup of a process, when it is in the one of a session.
fn session_of(cgroup: &str) -> Option<&str> {
    cgroup.lines().flat_map(|l| l.split('/')).find_map(|p| p.strip_prefix("session-")?.strip_suffix(".scope"))
}

/// The real account of a process, in its /proc/PID/status.
fn real_uid(status: &str) -> Option<u32> {
    status.lines().find_map(|l| l.strip_prefix("Uid:"))?.split_whitespace().next()?.parse().ok()
}

/// Whether the program that asks belongs to `user`, who is using the screen of this computer.
/// Anything unknown is a no (the password).
fn at_the_screen(user: &CStr) -> bool {
    let uid = unsafe {
        let pw = libc::getpwnam(user.as_ptr());
        if pw.is_null() {
            return false;
        }
        (*pw).pw_uid
    };
    // The parent, and not this process: sudo has already become root. If the parent is gone,
    // the new one is of the system.
    let parent = unsafe { libc::getppid() };
    let read = |p: String| std::fs::read_to_string(p).ok();
    if read(format!("/proc/{parent}/status")).and_then(|s| real_uid(&s)) != Some(uid) {
        return false;
    }
    let Some(cgroup) = read(format!("/proc/{parent}/cgroup")) else { return false };
    if let Some(id) = session_of(&cgroup) {
        if read(format!("/run/systemd/sessions/{id}")).as_deref().and_then(|s| value(s, "REMOTE")) != Some("0") {
            return false;
        }
    }
    let Ok(seats) = std::fs::read_dir("/run/systemd/seats") else { return false };
    let uid = uid.to_string();
    seats.flatten().filter_map(|s| std::fs::read_to_string(s.path()).ok()).any(|s| value(&s, "ACTIVE_UID") == Some(&uid))
}

/// The name of the program that started this one.
fn parent_name() -> Option<String> {
    let exe = std::fs::read_link(format!("/proc/{}/exe", unsafe { libc::getppid() })).ok()?;
    let name = exe.file_name()?.to_str()?;
    // Replaced by an update while it runs.
    Some(name.strip_suffix(" (deleted)").unwrap_or(name).to_string())
}

unsafe fn options(argc: c_int, argv: *const *const c_char) -> Option<Options> {
    let (mut helper, mut tries, mut ask_first, mut asked_by, mut local_session, mut terminal) = (None, 3, false, None, false, false);
    for i in 0..usize::try_from(argc).ok()? {
        let a = unsafe { CStr::from_ptr(*argv.add(i)) }.to_str().ok()?;
        if let Some(p) = a.strip_prefix("helper=") {
            helper = CString::new(p).ok();
        } else if let Some(n) = a.strip_prefix("tries=") {
            tries = n.parse().unwrap_or(3);
        } else if let Some(l) = a.strip_prefix("asked-by=") {
            asked_by = Some(l.split(',').map(str::to_string).collect());
        } else if a == "local-session" {
            local_session = true;
        } else if a == "terminal" {
            terminal = true;
        } else if a == "ask-first" {
            ask_first = true;
        }
    }
    Some(Options { helper: helper?, tries, ask_first, asked_by, local_session, terminal })
}

/// The transaction: what the module asks libpam.
struct Pam {
    handle: *const c_void,
    get_item: GetItem,
    set_item: SetItem,
}

impl Pam {
    /// libpam is already in the program (it loaded this module): only its address is needed,
    /// and Glove builds without the development files of PAM.
    unsafe fn new(handle: *const c_void) -> Option<Self> {
        unsafe {
            let lib = libc::dlopen(c"libpam.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_NOLOAD);
            if lib.is_null() {
                return None;
            }
            let f = libc::dlsym(lib, c"pam_get_item".as_ptr());
            let set = libc::dlsym(lib, c"pam_set_item".as_ptr());
            // Only the count of dlopen: the program keeps it loaded.
            libc::dlclose(lib);
            (!f.is_null() && !set.is_null()).then(|| Self { handle, get_item: std::mem::transmute::<*mut c_void, GetItem>(f), set_item: std::mem::transmute::<*mut c_void, SetItem>(set) })
        }
    }

    unsafe fn item(&self, which: c_int) -> *const c_void {
        let mut p: *const c_void = std::ptr::null();
        if unsafe { (self.get_item)(self.handle, which, &mut p) } == PAM_SUCCESS { p } else { std::ptr::null() }
    }

    unsafe fn text(&self, which: c_int) -> Option<&CStr> {
        let p = unsafe { self.item(which) } as *const c_char;
        (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }).filter(|t| !t.is_empty())
    }

    /// Asks the question with the state. Whether to go on waiting for the finger.
    unsafe fn go_on(&self, state: &str) -> bool {
        let Ok(text) = CString::new(format!("{QUESTION}{state}")) else { return false };
        unsafe {
            let conv = self.item(PAM_CONV) as *const Conv;
            let Some(ask) = conv.as_ref().and_then(|c| c.ask) else { return false };
            let msg = Message { style: PAM_PROMPT_ECHO_ON, text: text.as_ptr() };
            let mut msgs: *const Message = &msg;
            let mut resp: *mut Response = std::ptr::null_mut();
            let rc = ask(1, &mut msgs, &mut resp, (*conv).data);
            let Some(r) = resp.as_ref() else { return false };
            let yes = rc == PAM_SUCCESS && !r.text.is_null() && CStr::from_ptr(r.text).to_bytes() == FINGERPRINT.as_bytes();
            if !r.text.is_null() {
                // Who does not know the question may have answered with the password.
                libc::explicit_bzero(r.text as *mut c_void, libc::strlen(r.text));
                libc::free(r.text as *mut c_void);
            }
            libc::free(resp as *mut c_void);
            yes
        }
    }
}

/// The helper running: ends with it.
struct Helper {
    pid: libc::pid_t,
    out: c_int,
    buf: Vec<u8>,
}

impl Drop for Helper {
    fn drop(&mut self) {
        unsafe {
            libc::kill(self.pid, libc::SIGKILL);
            libc::close(self.out);
            while libc::waitpid(self.pid, std::ptr::null_mut(), 0) < 0 && *libc::__errno_location() == libc::EINTR {}
        }
    }
}

enum Line {
    Said(String),
    /// Something was typed in the terminal.
    Typed,
    /// Nothing in that time.
    Quiet,
    Ended,
}

impl Helper {
    unsafe fn start(path: &CStr, user: &CStr) -> Option<Self> {
        unsafe {
            let mut fds = [0; 2];
            if libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
                return None;
            }
            let args = [path.as_ptr(), user.as_ptr(), std::ptr::null()];
            // Nothing of the environment of who called (in sudo, it is the user's).
            let env = [c"PATH=/usr/sbin:/usr/bin:/sbin:/bin".as_ptr(), std::ptr::null()];
            let parent = libc::getpid();
            let pid = libc::fork();
            if pid == 0 {
                // Only calls that are safe between fork and exec.
                // Root for real (sudo and polkit's helper keep the user's real number).
                if libc::setresgid(0, 0, 0) != 0 || libc::setresuid(0, 0, 0) != 0 {
                    libc::_exit(1);
                }
                // greetd ends its worker when the login is given up: the reader goes free.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
                libc::dup2(null, 0);
                libc::dup2(null, 2);
                libc::dup2(fds[1], 1);
                libc::syscall(libc::SYS_close_range, 3 as libc::c_uint, libc::c_uint::MAX, 0 as libc::c_uint);
                libc::execve(path.as_ptr(), args.as_ptr(), env.as_ptr());
                libc::_exit(127);
            }
            libc::close(fds[1]);
            if pid < 0 {
                libc::close(fds[0]);
                return None;
            }
            Some(Self { pid, out: fds[0], buf: Vec::new() })
        }
    }

    /// `tty`: a terminal to watch too (-1: none).
    fn line(&mut self, wait_ms: c_int, tty: c_int) -> Line {
        loop {
            if let Some(n) = self.buf.iter().position(|b| *b == b'\n') {
                let rest = self.buf.split_off(n + 1);
                let line = std::mem::replace(&mut self.buf, rest);
                return Line::Said(String::from_utf8_lossy(&line).trim().to_string());
            }
            // poll leaves out the negative ones.
            let mut p = [self.out, tty].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
            match unsafe { libc::poll(p.as_mut_ptr(), 2, wait_ms) } {
                0 => return Line::Quiet,
                n if n < 0 => return if unsafe { *libc::__errno_location() } == libc::EINTR { Line::Quiet } else { Line::Ended },
                _ if p[1].revents != 0 => return Line::Typed,
                _ => {}
            }
            let mut b = [0u8; 256];
            let n = unsafe { libc::read(self.out, b.as_mut_ptr() as *mut c_void, b.len()) };
            match usize::try_from(n) {
                Ok(n) if n > 0 && self.buf.len() < 4096 => self.buf.extend(b.iter().take(n)),
                _ => return Line::Ended,
            }
        }
    }
}

/// The options of sudo, up to the command: one where nobody is there to touch the reader, or
/// where the password comes by another way (-n, -S, -A)? What is not understood counts as so.
fn sudo_asks_here(cmdline: &[u8]) -> bool {
    let mut args = cmdline.split(|b| *b == 0).skip(1);
    while let Some(a) = args.next() {
        let Some(o) = a.strip_prefix(b"-") else { break };
        if let Some(long) = o.strip_prefix(b"-") {
            if long.is_empty() {
                break;
            }
            // sudo takes any beginning of a long option too.
            if [&b"non-interactive"[..], b"stdin", b"askpass"].iter().any(|n| n.starts_with(long)) {
                return false;
            }
            // Its value, when it is the next argument, does not start with "-": it would end the
            // options here, before a later -S. So the ones that take a value are left out.
            if !long.contains(&b'=') && ![&b"background"[..], b"edit", b"login", b"list", b"reset-timestamp", b"preserve-env", b"set-home", b"shell", b"validate", b"preserve-groups", b"bell"].contains(&long) {
                return false;
            }
            continue;
        }
        for (i, c) in o.iter().enumerate() {
            match c {
                b'n' | b'S' | b'A' => return false,
                // These take a value: the rest of this argument, or the next one.
                b'C' | b'D' | b'g' | b'h' | b'p' | b'R' | b'r' | b'T' | b't' | b'U' | b'u' => {
                    if i + 1 == o.len() {
                        args.next();
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    true
}

/// The terminal of the person, without echo while this lives. A line ends with Enter or Ctrl+C.
struct Terminal {
    fd: c_int,
    before: libc::termios,
    portuguese: bool,
}

const CTRL_C: u8 = 3;

impl Terminal {
    unsafe fn open() -> Option<Self> {
        unsafe {
            let fd = libc::open(c"/dev/tty".as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
            if fd < 0 {
                return None;
            }
            let mut before: libc::termios = std::mem::zeroed();
            // In the background nobody is looking at it.
            if libc::tcgetpgrp(fd) != libc::getpgrp() || libc::tcgetattr(fd, &mut before) != 0 {
                libc::close(fd);
                return None;
            }
            let mut quiet = before;
            quiet.c_lflag &= !(libc::ECHO | libc::ECHOE | libc::ECHOK | libc::ECHONL | libc::ISIG);
            quiet.c_lflag |= libc::ICANON;
            quiet.c_cc[libc::VEOL] = CTRL_C;
            let lang = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty());
            let t = Self { fd, before, portuguese: lang.is_some_and(|l| l.starts_with("pt")) };
            (libc::tcsetattr(fd, libc::TCSADRAIN, &quiet) == 0).then_some(t)
        }
    }

    fn write(&self, text: &str) {
        unsafe { libc::write(self.fd, text.as_ptr() as *const c_void, text.len()) };
    }

    /// The line of the question, written again over the one that is there.
    fn ask(&self, pt: &str, en: &str) {
        self.write("\r\x1b[K");
        self.write(if self.portuguese { pt } else { en });
    }

    /// The line that was typed, without its end. None: given up.
    fn read(&self, line: &mut [u8; 512]) -> Option<usize> {
        let n = usize::try_from(unsafe { libc::read(self.fd, line.as_mut_ptr() as *mut c_void, line.len() - 1) }).unwrap_or(0);
        if line.iter().take(n).any(|b| *b == CTRL_C) {
            return None;
        }
        Some(line.iter().take(n).position(|b| *b == b'\n').unwrap_or(n))
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        unsafe {
            // With what was typed and not read: half a password would go to the shell.
            libc::tcsetattr(self.fd, libc::TCSAFLUSH, &self.before);
            libc::close(self.fd);
        }
    }
}

/// sudo in the Terminal: a finger, or the password in the same line.
unsafe fn in_the_terminal(pam: &Pam, o: &Options, user: &CStr) -> c_int {
    unsafe {
        if !std::fs::read("/proc/self/cmdline").is_ok_and(|c| sudo_asks_here(&c)) {
            return PAM_IGNORE;
        }
        let Some(mut helper) = Helper::start(&o.helper, user) else { return PAM_IGNORE };
        // Without a finger enrolled, nothing shows.
        if !matches!(helper.line(START_MS, -1), Line::Said(s) if s == "preparing") {
            return PAM_IGNORE;
        }
        let Some(tty) = Terminal::open() else { return PAM_IGNORE };
        tty.ask("Encoste o dedo no leitor, ou digite a senha: ", "Touch the fingerprint reader, or type the password: ");
        let (mut waited, mut wrong) = (0, 0);
        loop {
            let state = match helper.line(PACE_MS, tty.fd) {
                Line::Typed => {
                    let mut line = [0u8; 512];
                    let n = tty.read(&mut line);
                    tty.write("\n");
                    let r = match n {
                        // What Ctrl+C does to any command (sudo blocks it here, and would
                        // complain of PAM before it came).
                        None => {
                            drop(tty);
                            libc::signal(libc::SIGINT, libc::SIG_DFL);
                            let mut set: libc::sigset_t = std::mem::zeroed();
                            libc::sigemptyset(&mut set);
                            libc::sigaddset(&mut set, libc::SIGINT);
                            libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
                            libc::raise(libc::SIGINT);
                            return PAM_ABORT;
                        }
                        // Only Enter: the usual question of sudo.
                        Some(0) => PAM_IGNORE,
                        Some(n) => {
                            line[n] = 0;
                            (pam.set_item)(pam.handle, PAM_AUTHTOK, line.as_ptr() as *const c_void);
                            PAM_IGNORE
                        }
                    };
                    libc::explicit_bzero(line.as_mut_ptr() as *mut c_void, line.len());
                    return r;
                }
                Line::Quiet => {
                    waited += PACE_MS;
                    if waited < TERMINAL_MS {
                        continue;
                    }
                    "none".into()
                }
                Line::Ended => "none".into(),
                Line::Said(s) => s,
            };
            match state.as_str() {
                "match" => {
                    tty.ask("Digital reconhecida.\n", "Fingerprint recognized.\n");
                    return PAM_SUCCESS;
                }
                "nomatch" => {
                    wrong += 1;
                    if wrong < o.tries {
                        tty.ask("Dedo não reconhecido. Tente de novo, ou digite a senha: ", "Finger not recognized. Try again, or type the password: ");
                    }
                }
                s if s.starts_with("retry") => tty.ask("Não deu para ler. Tente de novo, ou digite a senha: ", "Could not read it. Try again, or type the password: "),
                _ => {}
            }
            if state == "none" || state == "rest" || wrong >= o.tries {
                tty.ask("", "");
                return PAM_IGNORE;
            }
        }
    }
}

unsafe fn authenticate(handle: *const c_void, argc: c_int, argv: *const *const c_char) -> Option<c_int> {
    unsafe {
        let o = options(argc, argv)?;
        if o.asked_by.as_ref().is_some_and(|l| !parent_name().is_some_and(|p| l.contains(&p))) {
            return None;
        }
        let pam = Pam::new(handle)?;
        let user = pam.text(PAM_USER)?;
        // Somebody far away has no finger to put here; and only root reads others' fingers.
        if pam.text(PAM_RHOST).is_some() || libc::geteuid() != 0 || user.to_bytes().first() == Some(&b'-') {
            return None;
        }
        if o.local_session && !at_the_screen(user) {
            return None;
        }
        if o.terminal {
            return Some(in_the_terminal(&pam, &o, user));
        }
        if o.ask_first && !pam.go_on("start") {
            return None;
        }
        let mut helper = Helper::start(&o.helper, user)?;
        let (mut ready, mut resting, mut waited, mut wrong) = (false, false, 0, 0);
        loop {
            let state = match helper.line(PACE_MS, -1) {
                Line::Ended | Line::Typed => return None,
                Line::Said(s) => s,
                Line::Quiet if resting => "rest".into(),
                Line::Quiet if ready => "waiting".into(),
                Line::Quiet => {
                    waited += PACE_MS;
                    if waited >= START_MS {
                        return None;
                    }
                    if !o.ask_first {
                        continue;
                    }
                    "start".into()
                }
            };
            match state.as_str() {
                "match" => return Some(PAM_SUCCESS),
                "none" => return None,
                "nomatch" => wrong += 1,
                "waiting" => (ready, resting) = (true, false),
                "rest" => resting = true,
                _ => {}
            }
            if !pam.go_on(&state) || wrong >= o.tries {
                return None;
            }
        }
    }
}

/// # Safety
/// Called by libpam.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pam_sm_authenticate(handle: *mut c_void, _flags: c_int, argc: c_int, argv: *const *const c_char) -> c_int {
    unsafe { authenticate(handle, argc, argv) }.unwrap_or(PAM_IGNORE)
}

/// # Safety
/// Called by libpam.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pam_sm_setcred(_handle: *mut c_void, _flags: c_int, _argc: c_int, _argv: *const *const c_char) -> c_int {
    PAM_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_asks_is_read_from_the_system() {
        assert_eq!(value("ACTIVE=2\nACTIVE_UID=1000\n", "ACTIVE_UID"), Some("1000"));
        assert_eq!(value("ACTIVE=2\nXACTIVE_UID=1000\n", "ACTIVE_UID"), None);
        assert_eq!(session_of("0::/user.slice/user-1000.slice/session-3.scope\n"), Some("3"));
        assert_eq!(session_of("0::/user.slice/user-1000.slice/user@1000.service/app.slice/x.scope\n"), None);
        // The real one, not the effective.
        assert_eq!(real_uid("Name:\tx\nUid:\t1002\t0\t0\t0\n"), Some(1002));
        assert_eq!(real_uid("Name:\tx\n"), None);
    }

    #[test]
    fn sudo_waits_for_a_finger_only_with_somebody_there() {
        let here = |l: &str| sudo_asks_here(l.replace(' ', "\0").as_bytes());
        for l in ["sudo ls", "sudo -v", "sudo -i", "sudo -u ana ls -S", "sudo -uSnA ls", "sudo -E -- ls -n", "sudo --user=ana ls", "sudo -k apt -S", "sudo --login", "sudoedit /etc/fstab"] {
            assert!(here(l), "{l}");
        }
        for l in ["sudo -S ls", "sudo -kS ls", "sudo -n true", "sudo -u ana -S ls", "sudo -A -v", "sudo --stdin ls", "sudo --std ls", "sudo --non-interactive ls", "sudo --askpass ls", "sudo --user ana -S ls"] {
            assert!(!here(l), "{l}");
        }
    }

    #[test]
    fn nobody_unknown_is_at_the_screen() {
        assert!(!at_the_screen(c"glove-no-such-user"));
    }
}
