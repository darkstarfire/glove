//! Chamadas ao sistema usadas por todas as partes (montar, sinais, mensagens no console).

use std::ffi::CString;
use std::io::Write;

/// Monta, ignorando o que já está montado (o initramfs monta o /proc, o /sys, o /dev e o /run
/// e os passa para a raiz).
pub fn mount(src: &str, target: &str, fstype: &str, flags: libc::c_ulong, data: &str) -> bool {
    let _ = std::fs::create_dir_all(target);
    if is_mounted(target) {
        return true;
    }
    let (s, t, f, d) = (CString::new(src).unwrap(), CString::new(target).unwrap(), CString::new(fstype).unwrap(), CString::new(data).unwrap());
    let r = unsafe { libc::mount(s.as_ptr(), t.as_ptr(), f.as_ptr(), flags, if data.is_empty() { std::ptr::null() } else { d.as_ptr() as *const libc::c_void }) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EBUSY)
}

/// O ponto está montado? (Pelo /proc/self/mounts; sem o /proc, não.)
pub fn is_mounted(target: &str) -> bool {
    std::fs::read_to_string("/proc/self/mounts").is_ok_and(|m| mount_points(&m).iter().any(|p| p == target))
}

/// Os pontos de montagem de um /proc/self/mounts (com os espaços do kernel desfeitos: `\040`).
pub fn mount_points(mounts: &str) -> Vec<String> {
    mounts.lines().filter_map(|l| l.split_whitespace().nth(1)).map(unescape).collect()
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Um conjunto de sinais.
pub fn sigset(sigs: &[libc::c_int]) -> libc::sigset_t {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in sigs {
            libc::sigaddset(&mut set, *s);
        }
        set
    }
}

/// Bloqueia os sinais e os entrega por um signalfd (lido no laço de quem chama).
pub fn signalfd(sigs: &[libc::c_int]) -> libc::c_int {
    let set = sigset(sigs);
    unsafe {
        libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        libc::signalfd(-1, &set, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK)
    }
}

/// O próximo sinal do signalfd (None se não há).
pub fn read_signal(fd: libc::c_int) -> Option<libc::signalfd_siginfo> {
    let mut info: libc::signalfd_siginfo = unsafe { std::mem::zeroed() };
    let n = unsafe { libc::read(fd, &mut info as *mut _ as *mut libc::c_void, std::mem::size_of::<libc::signalfd_siginfo>()) };
    (n == std::mem::size_of::<libc::signalfd_siginfo>() as isize).then_some(info)
}

/// Desbloqueia todos os sinais (no filho, antes do exec: os serviços nascem com os sinais
/// normais).
pub fn unblock_all() {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigprocmask(libc::SIG_SETMASK, &set, std::ptr::null_mut());
        for s in [libc::SIGPIPE, libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGUSR1, libc::SIGUSR2] {
            libc::signal(s, libc::SIG_DFL);
        }
    }
}

/// Espera um descritor ficar legível, até `ms` milissegundos (-1: sem prazo).
pub fn poll(fds: &mut [libc::pollfd], ms: i32) -> i32 {
    unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) }
}

pub fn pollfd(fd: libc::c_int) -> libc::pollfd {
    libc::pollfd { fd, events: libc::POLLIN, revents: 0 }
}

/// Uma linha no console (as mensagens do boot, para quem está olhando a tela).
pub fn console(msg: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("/dev/console") {
        let _ = writeln!(f, "glove-init: {msg}");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("/dev/kmsg") {
        let _ = write!(f, "glove-init: {msg}\n");
    }
}

/// Uma linha só no console (as mensagens do boot que a pessoa escolheu ver).
pub fn console_linha(msg: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("/dev/console") {
        let _ = writeln!(f, "{msg}");
    }
}

/// O instante de agora, em milissegundos desde o boot (o relógio que não volta).
pub fn now_ms() -> u64 {
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1_000_000
}

#[cfg(test)]
mod tests {
    #[test]
    fn os_pontos_de_montagem() {
        let m = "proc /proc proc rw 0 0\n/dev/sda2 / ext4 rw 0 0\n/dev/sdb1 /media/Meu\\040Disco vfat rw 0 0\n";
        assert_eq!(super::mount_points(m), vec!["/proc", "/", "/media/Meu Disco"]);
    }
}
