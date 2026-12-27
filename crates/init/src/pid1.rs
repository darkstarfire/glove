//! O PID 1: monta o básico, recolhe os órfãos, inicia o supervisor (e o inicia de novo se
//! ele cair) e desliga. Não lê configuração e não fala com a rede: quanto menos ele faz,
//! menos ele quebra. Uma falha aqui termina o programa (o `panic = "abort"`), o kernel
//! entra em pânico e reinicia em 10 s (`panic=10`), e o GRUB já descontou a tentativa.
//!
//! Os sinais:
//! - do kernel: SIGCHLD (um filho terminou), SIGINT (Ctrl+Alt+Del);
//! - ao supervisor: SIGTERM (desligar com calma), SIGINT (reiniciar com calma);
//! - do supervisor, quando os serviços já pararam: SIGUSR1 (desligar), SIGUSR2 (reiniciar).

use crate::sys;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

const SUPERVISOR: &str = "/usr/lib/glove/glove-init";
/// O supervisor que cai mais que isso num minuto leva ao modo de emergência.
const MAX_QUEDAS: usize = 5;
/// O prazo para o supervisor parar os serviços depois de um pedido de desligar.
const PRAZO_SUPERVISOR_MS: u64 = 20_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fim {
    Desligar,
    Reiniciar,
}

pub fn run() -> ! {
    montar();
    let _ = std::fs::create_dir_all("/run/glove");
    let _ = std::fs::write("/run/glove/init", "glove-init\n");
    sys::console("o Glove Init começou (PID 1)");
    // Ctrl+Alt+Del: o kernel manda SIGINT ao PID 1 em vez de reiniciar na hora.
    unsafe { libc::reboot(libc::LINUX_REBOOT_CMD_CAD_OFF) };
    let sfd = sys::signalfd(&[libc::SIGCHLD, libc::SIGINT, libc::SIGTERM, libc::SIGUSR1, libc::SIGUSR2, libc::SIGHUP, libc::SIGPWR]);
    let mut sup = iniciar_supervisor();
    let mut quedas: Vec<u64> = Vec::new();
    // Um pedido de desligar em curso: o que fazer e até quando esperar o supervisor.
    let mut pedido: Option<(Fim, u64)> = None;
    loop {
        let espera = pedido.map_or(-1, |(_, ate)| ate.saturating_sub(sys::now_ms()).min(1000) as i32);
        let mut fds = [sys::pollfd(sfd)];
        sys::poll(&mut fds, espera);
        if let Some((fim, ate)) = pedido {
            if sys::now_ms() >= ate {
                sys::console("o supervisor não terminou a tempo; desligando assim mesmo");
                finalizar(fim);
            }
        }
        while let Some(info) = sys::read_signal(sfd) {
            match info.ssi_signo as libc::c_int {
                libc::SIGCHLD => {
                    for pid in recolher() {
                        if Some(pid) == sup && pedido.is_none() {
                            let agora = sys::now_ms();
                            quedas.retain(|t| agora - t < 60_000);
                            quedas.push(agora);
                            if quedas.len() > MAX_QUEDAS {
                                emergencia("o supervisor dos serviços caiu muitas vezes");
                            }
                            sys::console("o supervisor dos serviços caiu; iniciando de novo");
                            sup = iniciar_supervisor();
                        }
                    }
                }
                libc::SIGUSR1 => finalizar(Fim::Desligar),
                libc::SIGUSR2 => finalizar(Fim::Reiniciar),
                // Ctrl+Alt+Del, ou um pedido de fora (SIGTERM ao PID 1): o supervisor para os
                // serviços com calma e depois avisa.
                s @ (libc::SIGINT | libc::SIGTERM | libc::SIGPWR) if pedido.is_none() => {
                    let fim = if s == libc::SIGINT { Fim::Reiniciar } else { Fim::Desligar };
                    pedido = Some((fim, sys::now_ms() + PRAZO_SUPERVISOR_MS));
                    match sup {
                        Some(p) => unsafe {
                            libc::kill(p as libc::pid_t, if fim == Fim::Reiniciar { libc::SIGINT } else { libc::SIGTERM });
                        },
                        None => finalizar(fim),
                    }
                }
                _ => {}
            }
        }
    }
}

/// /proc, /sys, /dev, /run e o que todo programa espera achar.
fn montar() {
    let nosuid = libc::MS_NOSUID | libc::MS_NODEV;
    sys::mount("proc", "/proc", "proc", nosuid | libc::MS_NOEXEC, "");
    sys::mount("sysfs", "/sys", "sysfs", nosuid | libc::MS_NOEXEC, "");
    sys::mount("devtmpfs", "/dev", "devtmpfs", libc::MS_NOSUID, "mode=0755");
    sys::mount("devpts", "/dev/pts", "devpts", libc::MS_NOSUID | libc::MS_NOEXEC, "gid=5,mode=620,ptmxmode=000");
    sys::mount("tmpfs", "/dev/shm", "tmpfs", nosuid, "mode=1777");
    sys::mount("tmpfs", "/run", "tmpfs", nosuid, "mode=0755,size=20%");
    sys::mount("cgroup2", "/sys/fs/cgroup", "cgroup2", nosuid | libc::MS_NOEXEC, "");
    sys::mount("efivarfs", "/sys/firmware/efi/efivars", "efivarfs", nosuid | libc::MS_NOEXEC, "");
    for d in ["/run/lock", "/run/user", "/run/glove/log"] {
        let _ = std::fs::create_dir_all(d);
    }
    unsafe { libc::chmod(c"/run/lock".as_ptr(), 0o1777) };
}

fn iniciar_supervisor() -> Option<u32> {
    let log = std::fs::OpenOptions::new().create(true).append(true).open("/run/glove/log/glove-svc.log");
    let mut c = Command::new(SUPERVISOR);
    c.arg("svc").stdin(Stdio::null());
    if let Ok(f) = log {
        if let Ok(f2) = f.try_clone() {
            c.stdout(f).stderr(f2);
        }
    }
    unsafe {
        c.pre_exec(|| {
            sys::unblock_all();
            libc::setsid();
            Ok(())
        });
    }
    match c.spawn() {
        Ok(ch) => Some(ch.id()),
        Err(e) => {
            sys::console(&format!("não deu para iniciar o supervisor: {e}"));
            None
        }
    }
}

/// Os filhos que terminaram (os órfãos de todo o sistema chegam aqui).
fn recolher() -> Vec<u32> {
    let mut out = Vec::new();
    loop {
        let mut st = 0;
        let pid = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
        if pid <= 0 {
            return out;
        }
        out.push(pid as u32);
    }
}

/// O fim: os processos que sobraram, os discos gravados e desmontados, e o kernel.
pub fn finalizar(fim: Fim) -> ! {
    sys::console(if fim == Fim::Reiniciar { "reiniciando" } else { "desligando" });
    unsafe { libc::kill(-1, libc::SIGTERM) };
    esperar_todos(3000);
    unsafe { libc::kill(-1, libc::SIGKILL) };
    esperar_todos(1000);
    // O glove-init foi atualizado enquanto rodava: o executável antigo, apagado e ainda aberto,
    // impede a raiz de ficar só para leitura (o disco ficaria com o journal pendente). O novo
    // assume só esta etapa final.
    if std::fs::read_link("/proc/self/exe").is_ok_and(|p| p.to_string_lossy().ends_with(" (deleted)")) {
        use std::os::unix::process::CommandExt;
        let e = Command::new(SUPERVISOR).arg(if fim == Fim::Reiniciar { "fim-reiniciar" } else { "fim-desligar" }).exec();
        sys::console(&format!("não deu para trocar pelo glove-init novo no fim ({e})"));
    }
    fim_discos(fim)
}

/// A parte final, também pelo glove-init novo depois de um exec (`fim-desligar`).
pub fn fim_discos(fim: Fim) -> ! {
    unsafe { libc::sync() };
    desmontar();
    unsafe {
        libc::sync();
        libc::reboot(if fim == Fim::Reiniciar { libc::LINUX_REBOOT_CMD_RESTART } else { libc::LINUX_REBOOT_CMD_POWER_OFF });
    }
    // O reboot não volta; se voltar (sem permissão), fica parado em vez de sair (o PID 1
    // que sai é um pânico do kernel). No teste em sandbox, sai.
    if std::env::var_os("GLOVE_INIT_TESTE").is_some() {
        std::process::exit(if fim == Fim::Reiniciar { 3 } else { 4 });
    }
    loop {
        unsafe { libc::pause() };
    }
}

/// Espera os processos terminarem (todos recolhidos), até `ms`.
fn esperar_todos(ms: u64) {
    let ate = sys::now_ms() + ms;
    while sys::now_ms() < ate {
        let mut st = 0;
        let pid = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
        if pid < 0 {
            return; // ECHILD: não sobrou ninguém
        }
        if pid == 0 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// O swap desligado e tudo desmontado, do mais fundo para a raiz; o que não sai (ocupado)
/// fica só para leitura, e a raiz também.
fn desmontar() {
    if let Ok(s) = std::fs::read_to_string("/proc/swaps") {
        for l in s.lines().skip(1) {
            if let Some(dev) = l.split_whitespace().next() {
                if let Ok(c) = std::ffi::CString::new(dev) {
                    unsafe { libc::swapoff(c.as_ptr()) };
                }
            }
        }
    }
    let pontos = std::fs::read_to_string("/proc/self/mounts").map(|m| sys::mount_points(&m)).unwrap_or_default();
    for p in pontos.iter().rev() {
        if manter_montado(p) {
            continue;
        }
        let c = std::ffi::CString::new(p.as_str()).unwrap();
        if unsafe { libc::umount2(c.as_ptr(), 0) } != 0 {
            unsafe { libc::mount(std::ptr::null(), c.as_ptr(), std::ptr::null(), libc::MS_REMOUNT | libc::MS_RDONLY, std::ptr::null()) };
        }
    }
    if unsafe { libc::mount(std::ptr::null(), c"/".as_ptr(), std::ptr::null(), libc::MS_REMOUNT | libc::MS_RDONLY, std::ptr::null()) } != 0 {
        sys::console(&format!("a raiz não ficou só para leitura: {}", std::io::Error::last_os_error()));
    }
}

/// Os sistemas de arquivos do kernel (e a raiz, que só vai para leitura): nada a gravar neles.
pub fn manter_montado(p: &str) -> bool {
    p == "/" || ["/proc", "/sys", "/dev", "/run"].iter().any(|k| p == *k || p.starts_with(&format!("{k}/")))
}

/// O modo de emergência: o motivo no console, Enter abre um shell de root; sem ninguém em
/// 60 s, o computador volta ao init anterior (a marca no grubenv) e reinicia.
fn emergencia(motivo: &str) -> ! {
    sys::console(&format!("EMERGÊNCIA: {motivo}."));
    sys::console("Enter: um shell de root (ao sair dele, o computador reinicia). Sem tecla em 60 s: reinicia pelo init anterior.");
    let tty = std::fs::OpenOptions::new().read(true).open("/dev/console");
    let tecla = tty.as_ref().is_ok_and(|f| {
        use std::os::fd::AsRawFd;
        let mut fds = [sys::pollfd(f.as_raw_fd())];
        sys::poll(&mut fds, 60_000) > 0
    });
    if tecla {
        // Um shell com o console como terminal de controle (o Ctrl+C funciona nele).
        if Command::new("/usr/bin/setsid").args(["-c", "/bin/sh"]).status().is_err() {
            let _ = Command::new("/bin/sh").status();
        }
    } else {
        crate::grub::voltar_ao_anterior();
    }
    finalizar(Fim::Reiniciar)
}

#[cfg(test)]
mod tests {
    #[test]
    fn o_que_fica_montado_no_fim() {
        for p in ["/", "/proc", "/sys/fs/cgroup", "/dev/pts", "/run", "/run/user/1000"] {
            assert!(super::manter_montado(p), "{p}");
        }
        for p in ["/home", "/boot/efi", "/media/x", "/runner", "/devices"] {
            assert!(!super::manter_montado(p), "{p}");
        }
    }
}
