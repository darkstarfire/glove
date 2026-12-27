//! O supervisor dos serviços (`glove-init svc`, filho do PID 1; e `glove-init user`, um por
//! sessão, no lugar do `systemd --user`).
//!
//! Os estágios:
//! - `early`: a raiz gravável, o udev (o `systemd-udevd` roda sem o systemd como PID 1), o
//!   `fstab`, o swap, o `tmpfiles.d`, o `sysctl.d`, os módulos, o nome da máquina e a rede local;
//! - `system`: o D-Bus, o glove-seat e a tela de login primeiro (a tela aparece cedo), depois o
//!   que está ativado nos `*.wants` do systemd, pela ordem das dependências.
//!
//! Um serviço por vez, esperando ficar pronto (com prazo); o início em paralelo fica para depois
//! da medição (tarefa 6 do 02-glove-init).

use crate::sys;
use crate::units::{self, Comando, Reiniciar, Tipo, Unidade};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixDatagram, UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const SOCKET: &str = "/run/glove/svc.sock";
const NOTIFY: &str = "/run/glove/notify";
pub const SEAT_ATIVO: &str = "/run/glove/seat-active";
const LIB: &str = "/usr/lib/glove/glove-init";
const PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

/// O que não entra, mesmo ativado no systemd: as peças do próprio systemd (o Glove Init faz o
/// trabalho delas ou elas só fazem sentido com ele), os "espere a rede" e os terminais (o
/// Glove Init tem os seus).
fn fora(nome: &str) -> bool {
    nome.starts_with("systemd-") || nome.ends_with("-wait-online") || nome.starts_with("getty@") || nome.starts_with("serial-getty@") || nome.starts_with("autovt@") || matches!(nome, "dbus" | "display-manager" | "remote-fs" | "dbus-broker" | "glove-login")
}

/// O usuário: os serviços dele também saem disto (gpg-agent e companhia iniciam sozinhos
/// quando alguém os chama; o barramento da sessão é o do `dbus-run-session`).
fn fora_usuario(nome: &str) -> bool {
    nome.starts_with("systemd-") || nome.starts_with("dbus") || nome.starts_with("gpg-agent") || matches!(nome, "dirmngr" | "keyboxd" | "ssh-agent" | "at-spi-dbus-bus" | "obex")
}

#[derive(Debug, Clone, PartialEq)]
pub enum Estado {
    Parado,
    Rodando,
    /// Terminou bem (um `oneshot`, ou um serviço que termina sozinho).
    Feito,
    Falhou(String),
    NaoSuportado(String),
    Condicao,
}

impl Estado {
    pub fn texto(&self) -> String {
        match self {
            Estado::Parado => "parado".into(),
            Estado::Rodando => "rodando".into(),
            Estado::Feito => "feito".into(),
            Estado::Falhou(m) => format!("falhou: {m}"),
            Estado::NaoSuportado(m) => format!("não suportado: {m}"),
            Estado::Condicao => "pulado (condição)".into(),
        }
    }
}

struct Servico {
    u: Unidade,
    pid: Option<i32>,
    estado: Estado,
    quedas: Vec<u64>,
    reiniciar_em: Option<u64>,
}

pub struct Supervisor {
    usuario: bool,
    servicos: Vec<Servico>,
    ordem: Vec<String>,
    notify: Option<UnixDatagram>,
    logs: PathBuf,
    ambiente_base: BTreeMap<String, String>,
    parando: bool,
    mostrar_log: bool,
    prontos_notify: std::sync::Arc<std::sync::Mutex<Vec<i32>>>,
}

pub fn run() -> i32 {
    let sfd = sys::signalfd(&[libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGPIPE]);
    for d in ["/run/dbus", "/run/glove/log", "/run/user", "/run/lock"] {
        let _ = std::fs::create_dir_all(d);
    }
    // GLOVE_INIT_TESTE: o teste num sandbox (bwrap, o PID 1 de um namespace): sem o estágio
    // early, que mexe no sistema de verdade (o tmpfiles apaga o /tmp, o mount, o udev).
    if std::env::var_os("GLOVE_INIT_TESTE").is_none() {
        println!("glove-svc: o estágio early");
        early();
        log_no_disco();
        crate::grub::conferir_contagem();
        let _ = crate::grub::sincronizar_log(crate::config::ler().mostrar_log);
    }
    let mut s = Supervisor::novo(false);
    s.carregar_sistema();
    s.iniciar_todos();
    let ctl = abrir_controle();
    s.laco(sfd, ctl.as_ref())
}

/// O supervisor da sessão (`glove-init user`, iniciado pelo glove-session).
pub fn run_user() -> i32 {
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    let sfd = sys::signalfd(&[libc::SIGCHLD, libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGPIPE]);
    let mut s = Supervisor::novo(true);
    s.carregar_usuario();
    s.iniciar_todos();
    s.laco(sfd, None)
}

/// O que o supervisor iniciaria neste computador, sem iniciar nada (`glove-svc plano`).
pub fn plano(usuario: bool) -> i32 {
    let mut s = Supervisor { usuario, servicos: Vec::new(), ordem: Vec::new(), notify: None, logs: PathBuf::from("/tmp"), ambiente_base: BTreeMap::new(), parando: false, mostrar_log: false, prontos_notify: Default::default() };
    if usuario {
        s.carregar_usuario();
    } else {
        s.carregar_sistema();
    }
    for sv in &s.servicos {
        let e = match &sv.estado {
            Estado::NaoSuportado(m) => format!("NÃO SUPORTADO ({m})"),
            _ if !units::condicoes_ok(&sv.u) => "pulado (condição)".into(),
            _ => "inicia".into(),
        };
        let cmd = sv.u.iniciar.first().map(|c| c.args.join(" ")).unwrap_or_default();
        println!("{:<28} {:<10} {e}\n{:<28} {}", sv.u.nome, format!("{:?}", sv.u.tipo()).split('(').next().unwrap_or(""), "", cmd);
        if !sv.u.ignorado.is_empty() {
            println!("{:<28} sem o sandbox: {}", "", sv.u.ignorado.join(" "));
        }
    }
    0
}

// ---------------------------------------------------------------------------------------------
// O estágio early

fn rodar(args: &[&str]) -> bool {
    let t0 = sys::now_ms();
    let ok = Command::new(args[0]).args(&args[1..]).stdin(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    println!("glove-svc: {} → {} ({} ms)", args.join(" "), if ok { "ok" } else { "falhou" }, sys::now_ms() - t0);
    ok
}

/// Com a raiz gravável, o log do supervisor passa a ir para /var/log/glove/glove-svc.log (o
/// do boot anterior fica em .1), com o que já foi escrito em /run.
fn log_no_disco() {
    let p = "/var/log/glove/glove-svc.log";
    let _ = std::fs::create_dir_all("/var/log/glove");
    let _ = std::fs::rename(p, format!("{p}.1"));
    let antes = std::fs::read("/run/glove/log/glove-svc.log").unwrap_or_default();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = f.write_all(&antes);
        let fd = f.as_raw_fd();
        unsafe {
            libc::dup2(fd, 1);
            libc::dup2(fd, 2);
        }
    }
}

fn early() {
    rodar(&["/bin/mount", "-o", "remount,rw", "/"]);
    // Antes de qualquer driver de vídeo: um Plymouth que ainda esteja de pé (o GRUB do Glove
    // Init já o desliga, com plymouth.enable=0) sai, e o terminal 1 volta ao texto.
    encerrar_plymouth();
    for d in ["/run/dbus", "/run/glove/log", "/var/log/glove/services", "/run/user", "/run/lock"] {
        let _ = std::fs::create_dir_all(d);
    }
    // O udev: os dispositivos, as regras, os nomes em /dev/disk (o fstab usa os UUID).
    if Path::new("/usr/lib/systemd/systemd-udevd").exists() {
        rodar(&["/usr/lib/systemd/systemd-udevd", "--daemon"]);
        rodar(&["/usr/bin/udevadm", "trigger", "--type=subsystems", "--action=add"]);
        rodar(&["/usr/bin/udevadm", "trigger", "--type=devices", "--action=add"]);
        // A placa de vídeo, em paralelo com o resto do boot; a tela de login espera por ela.
        *VIDEO.lock().unwrap() = Some(std::thread::spawn(preparar_video));
        rodar(&["/usr/bin/udevadm", "settle", "--timeout=30"]);
    } else {
        *VIDEO.lock().unwrap() = Some(std::thread::spawn(preparar_video));
    }
    rodar(&["/usr/lib/systemd/systemd-modules-load"]);
    rodar(&["/bin/mount", "-a", "-t", "nonfs,nfs4,smbfs,cifs,ncp,ncpfs,coda,ocfs2,gfs,gfs2,ceph", "-O", "no_netdev"]);
    rodar(&["/sbin/swapon", "-a"]);
    rodar(&["/usr/bin/systemd-tmpfiles", "--create", "--remove", "--boot"]);
    // O tmpfiles cria o /run/nologin ("o sistema está iniciando") e, no systemd, o
    // systemd-user-sessions o apaga; aqui a tela de login já pode receber gente.
    let _ = std::fs::remove_file("/run/nologin");
    rodar(&["/usr/lib/systemd/systemd-sysctl"]);
    if let Ok(h) = std::fs::read_to_string("/etc/hostname") {
        let h = h.trim();
        if !h.is_empty() {
            unsafe { libc::sethostname(h.as_ptr() as *const libc::c_char, h.len()) };
        }
    }
    rodar(&["/sbin/ip", "link", "set", "lo", "up"]);
    pastas_de_usuario();
}

/// A preparação da placa de vídeo (preparar_video), esperada antes da tela de login.
static VIDEO: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);

const VT_ACTIVATE: libc::c_ulong = 0x5606;
const VT_SETMODE: libc::c_ulong = 0x5602;
const KDSETMODE: libc::c_ulong = 0x4B3A;

#[repr(C)]
struct VtMode {
    mode: libc::c_char,
    waitv: libc::c_char,
    relsig: libc::c_short,
    acqsig: libc::c_short,
    frsig: libc::c_short,
}

/// Os PIDs de um programa pelo nome (o /proc/PID/comm).
fn pids_de(nome: &str) -> Vec<i32> {
    let Ok(rd) = std::fs::read_dir("/proc") else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
        .filter(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.trim() == nome))
        .collect()
}

/// O Plymouth fora do caminho. Com o Glove Init ele não é usado: o GRUB passa
/// plymouth.enable=0 e o initramfs não o inicia. Se ainda assim houver um (um grub.cfg antigo,
/// a linha do kernel editada à mão), ele recebe o "quit" (sem --retain-splash: a imagem dele
/// ficava na tela por baixo do driver da NVIDIA, a tela preta com pixels soltos) com 3 s de
/// prazo e, se não sair, é encerrado à força; o terminal 1 volta ao modo texto.
fn encerrar_plymouth() {
    let pids = pids_de("plymouthd");
    if pids.is_empty() {
        return;
    }
    println!("glove-svc: o Plymouth estava de pé; encerrando");
    if let Ok(mut c) = Command::new("/usr/bin/plymouth").arg("quit").stdin(Stdio::null()).spawn() {
        let fim = sys::now_ms() + 3000;
        while sys::now_ms() < fim && c.try_wait().ok().flatten().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = c.kill();
        let _ = c.wait();
    }
    let fim = sys::now_ms() + 500;
    while sys::now_ms() < fim && pids.iter().any(|p| unsafe { libc::kill(*p, 0) } == 0) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    for p in &pids {
        if unsafe { libc::kill(*p, 0) } == 0 {
            println!("glove-svc: o Plymouth não saiu em 3 s; encerrado à força");
            unsafe { libc::kill(*p, libc::SIGKILL) };
        }
    }
    let _ = std::fs::remove_file("/run/plymouth/pid");
    if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty1") {
        let m = VtMode { mode: 0, waitv: 0, relsig: 0, acqsig: 0, frsig: 0 };
        unsafe {
            libc::ioctl(f.as_raw_fd(), VT_SETMODE, &m);
            libc::ioctl(f.as_raw_fd(), KDSETMODE, 0);
        }
    }
}

/// As placas de vídeo da NVIDIA (/sys/bus/pci/devices, fabricante 0x10de, classe 0x03…).
fn placas_nvidia() -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir("/sys/bus/pci/devices") else { return Vec::new() };
    rd.flatten()
        .map(|e| e.path())
        .filter(|d| {
            let ler = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default();
            ler("vendor").trim() == "0x10de" && ler("class").trim().starts_with("0x03")
        })
        .collect()
}

/// O cardN de uma placa, quando o driver já a entregou (/sys/…/drm/cardN e /dev/dri/cardN).
fn card_da_placa(placa: &Path) -> Option<String> {
    std::fs::read_dir(placa.join("drm")).ok()?.flatten().find_map(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        (n.starts_with("card") && Path::new("/dev/dri").join(&n).exists()).then_some(n)
    })
}

/// A placa de vídeo pronta antes da tela de login. Com uma NVIDIA, o driver inteiro (com a
/// parte da tela, o nvidia-drm, modeset=1 e fbdev=1 pelo glove-nvidia.conf) carrega aqui, e
/// a tela de login só começa quando o /dev/dri/cardN dela existe: o nvidia-drm assume o
/// console de texto ao carregar, e se isso acontecesse no meio da troca do greetd para o
/// terminal 7, a troca se perdia (a tela preta). Sem espera fixa: o que se espera é o
/// aparelho, com 15 s de limite.
fn preparar_video() {
    let t0 = sys::now_ms();
    let placas = placas_nvidia();
    if placas.is_empty() {
        return;
    }
    if !Path::new("/sys/module/nvidia_drm").exists() {
        let ok = ["nvidia-drm", "nvidia-current-drm"].iter().any(|m| Command::new("/sbin/modprobe").args(["-q", m]).stdin(Stdio::null()).status().is_ok_and(|s| s.success()));
        if !ok {
            println!("glove-svc: vídeo: há uma placa da NVIDIA, mas o driver dela (nvidia-drm) não carregou; a tela de login usa o que houver (o nouveau ou a imagem do UEFI). Veja: dmesg | grep -i nvidia");
            sys::console("o driver da NVIDIA não carregou (veja dmesg | grep -i nvidia)");
            return;
        }
    }
    let fim = t0 + 15_000;
    loop {
        if let Some(c) = placas.iter().find_map(|p| card_da_placa(p)) {
            if Path::new("/usr/bin/udevadm").exists() {
                // As permissões e as marcas (uaccess, seat) do udev no aparelho novo.
                let _ = Command::new("/usr/bin/udevadm").args(["settle", "--timeout=5"]).stdin(Stdio::null()).status();
            }
            println!("glove-svc: vídeo: NVIDIA pronta em /dev/dri/{c} ({} ms)", sys::now_ms() - t0);
            return;
        }
        if sys::now_ms() >= fim {
            println!("glove-svc: vídeo: o driver da NVIDIA carregou, mas a placa não apareceu em /dev/dri em 15 s");
            sys::console("a placa da NVIDIA não apareceu em /dev/dri em 15 s");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// A tela de login não veio: o terminal 2 (com o login de texto) vai para a frente, com um
/// aviso no console. Os logs ficam em /var/log/glove.
fn ir_para_o_texto(motivo: &str) {
    println!("glove-svc: {motivo}; indo para o terminal 2");
    sys::console(&format!("{motivo}. Entre pelo terminal (Ctrl+Alt+F2); os registros estão em /var/log/glove. Para voltar ao boot de antes: sudo glove-svc desativar"));
    if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty0") {
        unsafe { libc::ioctl(f.as_raw_fd(), VT_ACTIVATE, 2 as libc::c_int) };
    }
}

/// O /run/user/UID de quem pode entrar (o pam_systemd faz isso com o logind; sem ele, já no
/// boot): a tela de login e as contas de pessoas (UID 1000 em diante).
fn pastas_de_usuario() {
    for p in passwd() {
        let gente = p.uid >= 1000 && p.uid < 60000 && !p.shell.ends_with("nologin") && !p.shell.ends_with("false");
        if gente || is_greeter(&p.nome) {
            let d = format!("/run/user/{}", p.uid);
            let _ = std::fs::create_dir_all(&d);
            let c = std::ffi::CString::new(d).unwrap();
            unsafe {
                libc::chown(c.as_ptr(), p.uid, p.gid);
                libc::chmod(c.as_ptr(), 0o700);
            }
        }
    }
}

/// Os consoles seriais da linha do kernel (`console=ttyS0,115200` → ttyS0).
pub fn consoles_seriais(cmdline: &str) -> Vec<String> {
    let mut v: Vec<String> = cmdline
        .split_whitespace()
        .filter_map(|w| w.strip_prefix("console="))
        .map(|c| c.split(',').next().unwrap_or("").to_string())
        .filter(|t| t.starts_with("ttyS") || t.starts_with("ttyAMA") || t.starts_with("hvc"))
        .collect();
    v.dedup();
    v
}

pub fn is_greeter(nome: &str) -> bool {
    matches!(nome, "_greetd" | "greetd" | "greeter")
}

#[derive(Clone, Debug)]
pub struct Conta {
    pub nome: String,
    pub uid: u32,
    pub gid: u32,
    pub home: String,
    pub shell: String,
}

pub fn passwd() -> Vec<Conta> {
    passwd_de(&std::fs::read_to_string("/etc/passwd").unwrap_or_default())
}

pub fn passwd_de(t: &str) -> Vec<Conta> {
    t.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split(':').collect();
            (c.len() >= 7).then(|| Conta { nome: c[0].into(), uid: c[2].parse().unwrap_or(u32::MAX), gid: c[3].parse().unwrap_or(u32::MAX), home: c[5].into(), shell: c[6].into() })
        })
        .collect()
}

fn conta(nome: &str) -> Option<Conta> {
    passwd().into_iter().find(|c| c.nome == nome || c.uid.to_string() == nome)
}

pub fn gid_do_grupo(nome: &str) -> Option<u32> {
    std::fs::read_to_string("/etc/group").ok()?.lines().find_map(|l| {
        let c: Vec<&str> = l.split(':').collect();
        (c.len() >= 3 && (c[0] == nome || c[2] == nome)).then(|| c[2].parse().ok()).flatten()
    })
}

/// O usuário está no grupo (o principal ou como membro)?
pub fn no_grupo(uid: u32, grupo: &str) -> bool {
    let Some(c) = passwd().into_iter().find(|c| c.uid == uid) else { return false };
    let Ok(g) = std::fs::read_to_string("/etc/group") else { return false };
    g.lines().any(|l| {
        let f: Vec<&str> = l.split(':').collect();
        f.len() >= 4 && f[0] == grupo && (f[2].parse::<u32>().ok() == Some(c.gid) || f[3].split(',').any(|m| m == c.nome))
    })
}

// ---------------------------------------------------------------------------------------------
// As unidades

/// As unidades do próprio Glove Init (o formato próprio, embutido: o que o boot precisa não
/// depende de arquivo nenhum). `/usr/lib/glove/services/*.toml` e `/etc/glove/services/*.toml`
/// acrescentam ou trocam.
fn proprias() -> Vec<Unidade> {
    let mut v = Vec::new();
    let mut add = |nome: &str, toml: &str| match units::ler_proprio(nome, toml) {
        Ok(u) => v.push(u),
        Err(e) => eprintln!("glove-svc: {e}"),
    };
    add("dbus", "description = \"O barramento do sistema (D-Bus)\"\nexec = [\"/usr/bin/dbus-daemon\", \"--system\", \"--nofork\", \"--nopidfile\"]\nrestart = \"always\"\nready = \"path:/run/dbus/system_bus_socket\"\n");
    add("glove-seat", &format!("description = \"O assento do Glove (o protocolo do seatd)\"\nexec = [\"{LIB}\", \"seat\"]\nrestart = \"always\"\nready = \"path:/run/seatd.sock\"\n"));
    add("glove-login", "description = \"A tela de login do Glove (greetd)\"\nexec = [\"/usr/lib/glove/glove-login-greetd\"]\nrestart = \"always\"\nafter = [\"dbus\", \"glove-seat\"]\ncondition = [\"/usr/lib/glove/glove-login-greetd\"]\n");
    for n in 2..2 + crate::config::ler().terminais.min(10) {
        let t = format!("tty{n}");
        add(&format!("getty-{t}"), &format!("description = \"O terminal de texto {t}\"\nexec = [\"/sbin/agetty\", \"--noclear\", \"{t}\", \"linux\"]\nrestart = \"always\"\n"));
    }
    // O console serial do kernel (console=ttyS0, como em VMs e servidores) ganha um terminal,
    // como o systemd faz.
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    for t in consoles_seriais(&cmdline) {
        add(&format!("getty-{t}"), &format!("description = \"O terminal do console serial {t}\"\nexec = [\"/sbin/agetty\", \"-L\", \"115200\", \"{t}\", \"vt220\"]\nrestart = \"always\"\n"));
    }
    for d in ["/usr/lib/glove/services", "/etc/glove/services"] {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "toml") {
                let nome = p.file_stem().unwrap().to_string_lossy().to_string();
                match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| units::ler_proprio(&nome, &t)) {
                    Ok(u) => {
                        v.retain(|x: &Unidade| x.nome != u.nome);
                        v.push(u)
                    }
                    Err(e) => eprintln!("glove-svc: {}: {e}", p.display()),
                }
            }
        }
    }
    v
}

impl Supervisor {
    fn novo(usuario: bool) -> Supervisor {
        let logs = if usuario {
            PathBuf::from(std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_default()))).join("glove/services")
        } else if std::fs::create_dir_all("/var/log/glove/services").is_ok() {
            PathBuf::from("/var/log/glove/services")
        } else {
            PathBuf::from("/run/glove/log")
        };
        let _ = std::fs::create_dir_all(&logs);
        let mut ambiente_base = BTreeMap::new();
        if usuario {
            ambiente_base.extend(std::env::vars());
        } else {
            ambiente_base.insert("PATH".into(), PATH.into());
            for (k, v) in units::ler_ambiente(&std::fs::read_to_string("/etc/default/locale").unwrap_or_default()) {
                ambiente_base.insert(k, v);
            }
        }
        let notify_path = if usuario { format!("{}/glove-notify", std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())) } else { NOTIFY.to_string() };
        let _ = std::fs::remove_file(&notify_path);
        let notify = UnixDatagram::bind(&notify_path).ok();
        if let Some(n) = &notify {
            let _ = n.set_nonblocking(true);
            if let Ok(c) = std::ffi::CString::new(notify_path.clone()) {
                unsafe { libc::chmod(c.as_ptr(), 0o666) };
            }
            let um: libc::c_int = 1;
            unsafe { libc::setsockopt(n.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PASSCRED, &um as *const _ as *const libc::c_void, 4) };
            ambiente_base.insert("NOTIFY_SOCKET".into(), notify_path);
        }
        let mostrar_log = !usuario && crate::config::ler().mostrar_log;
        Supervisor { usuario, servicos: Vec::new(), ordem: Vec::new(), notify, logs, ambiente_base, parando: false, mostrar_log, prontos_notify: Default::default() }
    }

    fn adicionar(&mut self, u: Unidade) {
        if self.servicos.iter().any(|s| s.u.nome == u.nome) {
            return;
        }
        let estado = if let Some(m) = u.nao_suportado.first() {
            Estado::NaoSuportado(format!("{m}{}", u.nao_suportado[1..].iter().map(|x| format!(", {x}")).collect::<String>()))
        } else {
            Estado::Parado
        };
        if !u.ignorado.is_empty() {
            println!("glove-svc: {}: sem o sandbox do systemd ({})", u.nome, u.ignorado.join(" "));
        }
        self.servicos.push(Servico { u, pid: None, estado, quedas: Vec::new(), reiniciar_em: None });
    }

    fn carregar_sistema(&mut self) {
        let props = proprias();
        let primeiros = ["dbus", "glove-seat", "glove-login"];
        for n in primeiros {
            if let Some(u) = props.iter().find(|u| u.nome == n) {
                self.adicionar(u.clone());
            }
        }
        let dirs: Vec<PathBuf> = ["multi-user.target.wants", "graphical.target.wants", "default.target.wants"].iter().map(|w| Path::new("/etc/systemd/system").join(w)).collect();
        let mut nomes = units::ativados(&dirs);
        // O que um serviço ativado quer junto (wpa_supplicant.service.wants…).
        let mut i = 0;
        while i < nomes.len() {
            let extra = units::ativados(&[Path::new("/etc/systemd/system").join(format!("{}.service.wants", nomes[i]))]);
            for e in extra {
                if !nomes.contains(&e) {
                    nomes.push(e)
                }
            }
            i += 1;
        }
        let mut resto: Vec<Unidade> = props.into_iter().filter(|u| !primeiros.contains(&u.nome.as_str())).collect();
        for n in nomes.iter().filter(|n| !fora(n)) {
            if resto.iter().any(|u| &u.nome == n) {
                continue;
            }
            match units::carregar_systemd(n, false) {
                Some(u) => resto.push(u),
                None => println!("glove-svc: {n}: a unidade não foi achada"),
            }
        }
        self.ordenar_e_adicionar(resto);
    }

    fn carregar_usuario(&mut self) {
        let home = std::env::var("HOME").unwrap_or_default();
        let mut dirs = Vec::new();
        for base in ["/usr/lib/systemd/user", "/etc/systemd/user", &format!("{home}/.config/systemd/user")] {
            for w in ["default.target.wants", "graphical-session-pre.target.wants", "graphical-session.target.wants", "sockets.target.wants"] {
                dirs.push(Path::new(base).join(w));
            }
        }
        let mut nomes = units::ativados(&dirs);
        let mut i = 0;
        while i < nomes.len() {
            let extra: Vec<PathBuf> = ["/usr/lib/systemd/user", "/etc/systemd/user"].iter().map(|b| Path::new(b).join(format!("{}.service.wants", nomes[i]))).collect();
            for e in units::ativados(&extra) {
                if !nomes.contains(&e) {
                    nomes.push(e)
                }
            }
            i += 1;
        }
        let mut us = Vec::new();
        for n in nomes.iter().filter(|n| !fora_usuario(n)) {
            if let Some(u) = units::carregar_systemd(n, true) {
                us.push(u)
            }
        }
        self.ordenar_e_adicionar(us);
    }

    fn ordenar_e_adicionar(&mut self, us: Vec<Unidade>) {
        let (ordem, ciclo) = units::ordem(&us);
        if !ciclo.is_empty() {
            println!("glove-svc: dependências em ciclo, recusadas: {}", ciclo.join(" "));
        }
        for n in ordem.iter().chain(ciclo.iter()) {
            if let Some(u) = us.iter().find(|u| &u.nome == n) {
                let mut u = u.clone();
                if ciclo.contains(n) {
                    u.nao_suportado.push("dependências em ciclo".into());
                }
                self.adicionar(u);
            }
        }
    }

    /// Inicia tudo em paralelo: cada serviço sobe assim que as dependências dele ficaram
    /// prontas (ou falharam: quem depende não fica esperando para sempre). A tela de login
    /// depende só do D-Bus e do glove-seat, e aparece cedo.
    fn iniciar_todos(&mut self) {
        let cfg = if self.usuario { crate::config::Config::default() } else { crate::config::ler() };
        let nomes: Vec<String> = self.servicos.iter().map(|s| s.u.nome.clone()).collect();
        let mut pendentes: Vec<String> = Vec::new();
        for n in &nomes {
            let i = self.idx(n).unwrap();
            if cfg.pular.contains(n) {
                self.servicos[i].estado = Estado::Condicao;
                continue;
            }
            if let Estado::NaoSuportado(m) = &self.servicos[i].estado {
                self.console(n, &format!("não suportado ({m})"), false);
                continue;
            }
            if !units::condicoes_ok(&self.servicos[i].u) {
                self.servicos[i].estado = Estado::Condicao;
                continue;
            }
            pendentes.push(n.clone());
        }
        let no_conjunto = |d: &String| pendentes.contains(d);
        let deps: BTreeMap<String, Vec<String>> = pendentes
            .iter()
            .map(|n| {
                let u = &self.servicos[self.idx(n).unwrap()].u;
                let mut d: Vec<String> = u.depois.iter().chain(u.precisa.iter()).filter(|d| no_conjunto(d) && *d != n).cloned().collect();
                // Como no systemd: quem é do D-Bus vem depois do barramento.
                if matches!(u.tipo(), Tipo::Dbus(_)) && n != "dbus" && no_conjunto(&"dbus".to_string()) {
                    d.push("dbus".into());
                }
                (n.clone(), d)
            })
            .collect();
        let mut prontos: Vec<String> = Vec::new();
        let mut rodando: Vec<(String, u64, std::thread::JoinHandle<Result<Option<i32>, String>>)> = Vec::new();
        let ctx = self.ctx();
        loop {
            let podem: Vec<String> = pendentes.iter().filter(|n| deps[*n].iter().all(|d| prontos.contains(d))).cloned().collect();
            for n in podem {
                pendentes.retain(|x| x != &n);
                if self.servicos.iter().any(|s| s.u.nome != n && s.estado == Estado::Rodando && s.u.conflita.contains(&n)) {
                    prontos.push(n);
                    continue;
                }
                if n == "glove-login" && !self.usuario {
                    // A placa de vídeo pronta antes (preparar_video).
                    let h = VIDEO.lock().unwrap().take();
                    if let Some(h) = h {
                        let _ = h.join();
                    }
                    // E se em 30 s ninguém abrir o assento (a tela de login não apareceu), o
                    // terminal de texto: nunca uma tela preta sem saída.
                    std::thread::spawn(|| {
                        let fim = sys::now_ms() + 30_000;
                        while sys::now_ms() < fim {
                            if Path::new(SEAT_ATIVO).exists() {
                                return;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(250));
                        }
                        ir_para_o_texto("a tela de login não abriu em 30 s");
                    });
                }
                let u = self.servicos[self.idx(&n).unwrap()].u.clone();
                let c = ctx.clone();
                rodando.push((n, sys::now_ms(), std::thread::spawn(move || c.iniciar_unidade(&u))));
            }
            if rodando.is_empty() {
                if !pendentes.is_empty() {
                    // Não deve acontecer (os ciclos já foram recusados): sobe o resto em ordem.
                    let n = pendentes.remove(0);
                    prontos.push(n);
                    continue;
                }
                break;
            }
            ctx.ler_notify();
            let mut k = 0;
            while k < rodando.len() {
                if !rodando[k].2.is_finished() {
                    k += 1;
                    continue;
                }
                let (n, t0, h) = rodando.remove(k);
                let r = h.join().unwrap_or_else(|_| Err("o início falhou".into()));
                let i = self.idx(&n).unwrap();
                let tipo = self.servicos[i].u.tipo();
                let permanece = self.servicos[i].u.permanece;
                let s = &mut self.servicos[i];
                match r {
                    Ok(pid) => {
                        s.pid = pid;
                        s.estado = if pid.is_some() || tipo == Tipo::Bifurca || (tipo == Tipo::UmaVez && permanece) { Estado::Rodando } else { Estado::Feito };
                    }
                    Err(e) => s.estado = Estado::Falhou(e),
                }
                if !self.ordem.contains(&n) {
                    self.ordem.push(n.clone());
                }
                let ok = !matches!(self.servicos[i].estado, Estado::Falhou(_));
                let txt = format!("{} ({} ms)", self.servicos[i].estado.texto(), sys::now_ms() - t0);
                self.console(&n, &txt, ok);
                prontos.push(n);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let resumo: Vec<String> = self.servicos.iter().map(|s| format!("{} {}", s.u.nome, s.estado.texto())).collect();
        println!("glove-svc: o boot terminou ({} ms desde o kernel): {}", sys::now_ms(), resumo.join("; "));
        if !self.usuario && cfg.mostrar_log {
            sys::console_linha(&format!("o boot terminou em {:.1} s", sys::now_ms() as f64 / 1000.0));
        }
    }

    /// Uma linha no log e, com `mostrar_log`, no console (a pessoa vê o boot).
    fn console(&self, nome: &str, txt: &str, ok: bool) {
        println!("glove-svc: {nome}: {txt}");
        if !self.usuario && self.mostrar_log {
            sys::console_linha(&format!("[{}] {nome}: {txt}", if ok { " ok " } else { "ERRO" }));
        }
    }

    fn ctx(&self) -> Ctx {
        Ctx {
            usuario: self.usuario,
            logs: self.logs.clone(),
            ambiente_base: self.ambiente_base.clone(),
            notify: self.notify.as_ref().and_then(|n| n.try_clone().ok()).map(std::sync::Arc::new),
            prontos_notify: self.prontos_notify.clone(),
        }
    }

    fn idx(&self, nome: &str) -> Option<usize> {
        self.servicos.iter().position(|s| s.u.nome == nome)
    }

    /// Inicia um serviço (depois do boot: pelo controle e ao reiniciar um que caiu).
    fn iniciar(&mut self, nome: &str) {
        let Some(i) = self.idx(nome) else { return };
        if matches!(self.servicos[i].estado, Estado::NaoSuportado(_) | Estado::Rodando) {
            return;
        }
        let u = self.servicos[i].u.clone();
        if !units::condicoes_ok(&u) {
            self.servicos[i].estado = Estado::Condicao;
            return;
        }
        let t0 = sys::now_ms();
        let ctx = self.ctx();
        let h = std::thread::spawn(move || ctx.iniciar_unidade(&u));
        let c2 = self.ctx();
        while !h.is_finished() {
            c2.ler_notify();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let r = h.join().unwrap_or_else(|_| Err("o início falhou".into()));
        if !self.ordem.contains(&nome.to_string()) {
            self.ordem.push(nome.to_string());
        }
        let u = &self.servicos[i].u;
        let (tipo, permanece) = (u.tipo(), u.permanece);
        let s = &mut self.servicos[i];
        match r {
            Ok(pid) => {
                s.pid = pid;
                s.estado = if pid.is_some() || tipo == Tipo::Bifurca || (tipo == Tipo::UmaVez && permanece) { Estado::Rodando } else { Estado::Feito };
            }
            Err(e) => s.estado = Estado::Falhou(e),
        }
        println!("glove-svc: {nome}: {} ({} ms)", self.servicos[i].estado.texto(), sys::now_ms() - t0);
    }

    fn ambiente(&self, u: &Unidade) -> BTreeMap<String, String> {
        self.ctx().ambiente(u)
    }

    fn ate_o_fim(&self, u: &Unidade, c: &Comando, amb: &BTreeMap<String, String>, prazo_ms: u64) -> Result<(), String> {
        self.ctx().ate_o_fim(u, c, amb, prazo_ms)
    }
}

/// O que o início de um serviço precisa (vai para a thread de cada um).
#[derive(Clone)]
struct Ctx {
    usuario: bool,
    logs: PathBuf,
    ambiente_base: BTreeMap<String, String>,
    notify: Option<std::sync::Arc<UnixDatagram>>,
    /// Os PIDs que já mandaram READY=1.
    prontos_notify: std::sync::Arc<std::sync::Mutex<Vec<i32>>>,
}

impl Ctx {
    fn ambiente(&self, u: &Unidade) -> BTreeMap<String, String> {
        let mut a = self.ambiente_base.clone();
        for (f, opcional) in &u.arquivos_ambiente {
            match std::fs::read_to_string(f) {
                Ok(t) => a.extend(units::ler_ambiente(&t)),
                Err(e) if !opcional => println!("glove-svc: {}: {f}: {e}", u.nome),
                Err(_) => {}
            }
        }
        a.extend(u.ambiente.iter().cloned());
        a
    }

    fn log(&self, u: &Unidade) -> Option<std::fs::File> {
        let p = self.logs.join(format!("{}.log", u.nome));
        if std::fs::metadata(&p).is_ok_and(|m| m.len() > 1 << 20) {
            for k in (1..3).rev() {
                let _ = std::fs::rename(self.logs.join(format!("{}.log.{k}", u.nome)), self.logs.join(format!("{}.log.{}", u.nome, k + 1)));
            }
            let _ = std::fs::rename(&p, self.logs.join(format!("{}.log.1", u.nome)));
        }
        std::fs::OpenOptions::new().create(true).append(true).open(p).ok()
    }

    fn criar(&self, u: &Unidade, c: &Comando, amb: &BTreeMap<String, String>) -> Result<i32, String> {
        let args = units::expandir(&c.args, amb);
        let prog = args.first().ok_or("comando vazio")?;
        let mut cmd = Command::new(prog);
        cmd.args(&args[1..]).env_clear().envs(amb).stdin(Stdio::null());
        if let Some(a0) = &c.argv0 {
            cmd.arg0(a0);
        }
        if let Some(f) = self.log(u) {
            if let Ok(f2) = f.try_clone() {
                cmd.stdout(f).stderr(f2);
            }
        }
        if let Some(d) = &u.diretorio {
            let d = if d == "~" { std::env::var("HOME").unwrap_or("/".into()) } else { d.clone() };
            cmd.current_dir(d);
        }
        let quem = if c.root || self.usuario { None } else { u.usuario.as_deref().filter(|n| *n != "root" && *n != "0").map(|n| conta(n).ok_or(format!("o usuário {n} não existe"))).transpose()? };
        let grupo = u.grupo.as_deref().and_then(gid_do_grupo);
        if let Some(q) = &quem {
            cmd.env("USER", &q.nome).env("LOGNAME", &q.nome).env("HOME", &q.home);
        }
        let nome_c = quem.as_ref().map(|q| std::ffi::CString::new(q.nome.clone()).unwrap());
        let (uid, gid) = quem.as_ref().map_or((None, None), |q| (Some(q.uid), Some(grupo.unwrap_or(q.gid))));
        unsafe {
            cmd.pre_exec(move || {
                sys::unblock_all();
                libc::setsid();
                if let (Some(uid), Some(gid)) = (uid, gid) {
                    if let Some(n) = &nome_c {
                        libc::initgroups(n.as_ptr(), gid);
                    }
                    if libc::setgid(gid) != 0 || libc::setuid(uid) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        cmd.spawn().map(|ch| ch.id() as i32).map_err(|e| format!("{prog}: {e}"))
    }

    /// Roda um comando até o fim (os `ExecStartPre`, o `oneshot`, o `ExecStop`).
    fn ate_o_fim(&self, u: &Unidade, c: &Comando, amb: &BTreeMap<String, String>, prazo_ms: u64) -> Result<(), String> {
        let pid = self.criar(u, c, amb)?;
        match esperar_pid(pid, prazo_ms) {
            Some(st) if ok_status(st) || c.ignorar_falha => Ok(()),
            Some(st) => Err(format!("{} terminou com {}", c.args[0], status_texto(st))),
            None => {
                matar_grupo(pid, libc::SIGKILL);
                let _ = esperar_pid(pid, 1000);
                Err(format!("{} passou do prazo", c.args[0]))
            }
        }
    }

    fn iniciar_unidade(&self, u: &Unidade) -> Result<Option<i32>, String> {
        let amb = self.ambiente(u);
        let dono = u.usuario.as_deref().and_then(conta);
        for (base, ds) in [("/run", &u.diretorios_run), ("/var/lib", &u.diretorios_estado)] {
            for d in ds {
                let p = format!("{base}/{d}");
                let _ = std::fs::create_dir_all(&p);
                if let Some(c) = &dono {
                    let cs = std::ffi::CString::new(p).unwrap();
                    unsafe { libc::chown(cs.as_ptr(), c.uid, c.gid) };
                }
            }
        }
        let prazo = u.prazo_iniciar_ms.min(90_000);
        for c in &u.antes_de_iniciar {
            self.ate_o_fim(u, c, &amb, prazo)?;
        }
        let tipo = u.tipo();
        let mut principal = None;
        if tipo == Tipo::UmaVez {
            for c in &u.iniciar {
                self.ate_o_fim(u, c, &amb, prazo)?;
            }
        } else {
            let c = u.iniciar.first().ok_or("sem ExecStart")?;
            let pid = self.criar(u, c, &amb)?;
            match tipo {
                Tipo::Bifurca => match esperar_pid(pid, prazo) {
                    Some(st) if ok_status(st) => {
                        principal = u.pidfile.as_deref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| t.trim().parse().ok());
                    }
                    Some(st) => return Err(format!("terminou com {}", status_texto(st))),
                    None => return Err("o processo inicial não terminou no prazo".into()),
                },
                Tipo::Simples => principal = Some(pid),
                Tipo::Notify => {
                    principal = Some(pid);
                    let pr = self.prontos_notify.clone();
                    let sem_socket = self.notify.is_none();
                    esperar(pid, prazo.min(30_000), move || sem_socket || pr.lock().unwrap().contains(&pid))?;
                }
                Tipo::Dbus(ref nome) => {
                    principal = Some(pid);
                    let nome = nome.clone();
                    let mut ultimo = 0;
                    esperar(pid, prazo.min(20_000), move || {
                        let agora = sys::now_ms();
                        if agora - ultimo < 100 {
                            return false;
                        }
                        ultimo = agora;
                        nome_no_dbus(&nome)
                    })?;
                }
                Tipo::Caminho(ref p) => {
                    principal = Some(pid);
                    let p = p.clone();
                    esperar(pid, prazo.min(20_000), move || Path::new(&p).exists())?;
                }
                Tipo::UmaVez => unreachable!(),
            }
        }
        for c in &u.depois_de_iniciar {
            self.ate_o_fim(u, c, &amb, prazo)?;
        }
        Ok(principal)
    }

    /// As mensagens do NOTIFY_SOCKET (com o PID de quem mandou, pelo SO_PASSCRED).
    fn ler_notify(&self) {
        let Some(n) = &self.notify else { return };
        loop {
            let mut buf = [0u8; 4096];
            let mut cbuf = [0u8; 64];
            let mut iov = libc::iovec { iov_base: buf.as_mut_ptr() as *mut libc::c_void, iov_len: buf.len() };
            let mut h: libc::msghdr = unsafe { std::mem::zeroed() };
            h.msg_iov = &mut iov;
            h.msg_iovlen = 1;
            h.msg_control = cbuf.as_mut_ptr() as *mut libc::c_void;
            h.msg_controllen = cbuf.len();
            let k = unsafe { libc::recvmsg(n.as_raw_fd(), &mut h, libc::MSG_DONTWAIT) };
            if k <= 0 {
                return;
            }
            let t = String::from_utf8_lossy(&buf[..k as usize]).to_string();
            let mut pid = None;
            unsafe {
                let c = libc::CMSG_FIRSTHDR(&h);
                if !c.is_null() && (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_CREDENTIALS {
                    let cred: libc::ucred = std::ptr::read_unaligned(libc::CMSG_DATA(c) as *const libc::ucred);
                    pid = Some(cred.pid);
                }
            }
            let mainpid = t.lines().find_map(|l| l.strip_prefix("MAINPID=")).and_then(|v| v.parse::<i32>().ok());
            if t.lines().any(|l| l == "READY=1") {
                let mut p = self.prontos_notify.lock().unwrap();
                p.extend(pid.into_iter().chain(mainpid));
                // Um filho do serviço que avisa (o pai é o PID que o supervisor conhece).
                if let Some(pp) = pid.and_then(pai) {
                    p.push(pp);
                }
            }
        }
    }
}

/// O processo pai (do /proc), para o aviso que vem de um filho do serviço.
fn pai(pid: i32) -> Option<i32> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    s.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// Espera o serviço ficar pronto; se ele morre antes, a falha.
fn esperar(pid: i32, prazo: u64, mut pronto: impl FnMut() -> bool) -> Result<(), String> {
    let ate = sys::now_ms() + prazo;
    loop {
        if pronto() {
            return Ok(());
        }
        let mut st = 0;
        if unsafe { libc::waitpid(pid, &mut st, libc::WNOHANG) } == pid {
            return Err(format!("terminou antes de ficar pronto ({})", status_texto(st)));
        }
        if sys::now_ms() >= ate {
            // Fica rodando: muitos serviços funcionam mesmo sem avisar a tempo.
            println!("glove-svc: pid {pid}: não ficou pronto no prazo; seguindo");
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

impl Supervisor {
    // -----------------------------------------------------------------------------------------
    // O laço

    fn laco(&mut self, sfd: i32, ctl: Option<&UnixListener>) -> i32 {
        loop {
            let agora = sys::now_ms();
            let proximo = self.servicos.iter().filter_map(|s| s.reiniciar_em).min();
            let espera = proximo.map_or(-1, |t| t.saturating_sub(agora).min(60_000) as i32);
            let mut fds = vec![sys::pollfd(sfd)];
            if let Some(l) = ctl {
                fds.push(sys::pollfd(l.as_raw_fd()));
            }
            if let Some(n) = &self.notify {
                fds.push(sys::pollfd(n.as_raw_fd()));
            }
            sys::poll(&mut fds, espera);
            while let Some(info) = sys::read_signal(sfd) {
                match info.ssi_signo as i32 {
                    libc::SIGCHLD => self.recolher(),
                    libc::SIGTERM | libc::SIGHUP => return self.fim(crate::pid1::Fim::Desligar),
                    libc::SIGINT => return self.fim(crate::pid1::Fim::Reiniciar),
                    _ => {}
                }
            }
            if self.notify.is_some() {
                self.ctx().ler_notify(); // as mensagens depois do READY (STATUS=, WATCHDOG=1)
                self.prontos_notify.lock().unwrap().clear();
            }
            let agora = sys::now_ms();
            let vencidos: Vec<String> = self.servicos.iter().filter(|s| s.reiniciar_em.is_some_and(|t| t <= agora)).map(|s| s.u.nome.clone()).collect();
            for n in vencidos {
                if let Some(i) = self.idx(&n) {
                    self.servicos[i].reiniciar_em = None;
                    self.servicos[i].estado = Estado::Parado;
                }
                self.iniciar(&n);
            }
            if let Some(l) = ctl {
                while let Ok((c, _)) = l.accept() {
                    if let Some(fim) = self.controle(c) {
                        return self.fim(fim);
                    }
                }
            }
        }
    }

    fn recolher(&mut self) {
        loop {
            let mut st = 0;
            let pid = unsafe { libc::waitpid(-1, &mut st, libc::WNOHANG) };
            if pid <= 0 {
                return;
            }
            let Some(i) = self.servicos.iter().position(|s| s.pid == Some(pid)) else { continue };
            let agora = sys::now_ms();
            let s = &mut self.servicos[i];
            s.pid = None;
            if self.parando {
                s.estado = Estado::Parado;
                continue;
            }
            let falha = !ok_status(st);
            println!("glove-svc: {}: terminou ({})", s.u.nome, status_texto(st));
            let reinicia = match s.u.reiniciar.clone().unwrap_or(Reiniciar::Nunca) {
                Reiniciar::Sempre => true,
                Reiniciar::NaFalha => falha,
                Reiniciar::Nunca => false,
            };
            if !reinicia {
                s.estado = if falha { Estado::Falhou(status_texto(st)) } else { Estado::Feito };
                continue;
            }
            s.quedas.retain(|t| agora - t < 60_000);
            s.quedas.push(agora);
            if s.quedas.len() > 5 {
                println!("glove-svc: {}: caiu demais num minuto; desistindo", s.u.nome);
                s.estado = Estado::Falhou("caiu demais num minuto".into());
                if s.u.nome == "glove-login" && !self.usuario {
                    ir_para_o_texto("a tela de login caiu 5 vezes em um minuto");
                }
            } else {
                s.estado = Estado::Parado;
                s.reiniciar_em = Some(agora + s.u.reiniciar_ms.max(500));
            }
        }
    }

    fn parar(&mut self, nome: &str) {
        let Some(i) = self.idx(nome) else { return };
        let u = self.servicos[i].u.clone();
        self.servicos[i].reiniciar_em = None;
        let pid = self.servicos[i].pid;
        if !u.parar.is_empty() {
            let amb = self.ambiente(&u);
            for c in &u.parar {
                let _ = self.ate_o_fim(&u, c, &amb, u.prazo_parar_ms.min(5000));
            }
        }
        if let Some(pid) = pid {
            matar_grupo(pid, libc::SIGTERM);
            if esperar_pid(pid, u.prazo_parar_ms.min(5000)).is_none() {
                matar_grupo(pid, libc::SIGKILL);
                let _ = esperar_pid(pid, 1000);
            }
        }
        self.servicos[i].pid = None;
        self.servicos[i].estado = Estado::Parado;
    }

    /// Para tudo, do último ao primeiro, e avisa o PID 1.
    fn fim(&mut self, fim: crate::pid1::Fim) -> i32 {
        self.parando = true;
        println!("glove-svc: parando os serviços");
        let ordem: Vec<String> = self.ordem.iter().rev().cloned().collect();
        for n in ordem {
            if self.idx(&n).is_some_and(|i| self.servicos[i].estado == Estado::Rodando) {
                self.parar(&n);
            }
        }
        if !self.usuario {
            unsafe { libc::sync() };
            unsafe { libc::kill(1, if fim == crate::pid1::Fim::Reiniciar { libc::SIGUSR2 } else { libc::SIGUSR1 }) };
        }
        0
    }

    // -----------------------------------------------------------------------------------------
    // O controle

    /// Um pedido pelo socket. Devolve o fim, se foi pedido.
    fn controle(&mut self, c: UnixStream) -> Option<crate::pid1::Fim> {
        let _ = c.set_nonblocking(false);
        let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(2)));
        let uid = peer_uid(&c);
        let mut linha = String::new();
        let mut r = BufReader::new(&c);
        let _ = r.read_line(&mut linha);
        let mut w = &c;
        let ps: Vec<&str> = linha.split_whitespace().collect();
        let cmd = ps.first().copied().unwrap_or("");
        let pode_energia = uid == Some(0) || uid.is_some_and(pode_energia);
        let root = uid == Some(0);
        let resp: Result<String, String> = match cmd {
            "status" => Ok(self.servicos.iter().map(|s| format!("{}\t{}\t{}\n", s.u.nome, s.estado.texto(), s.u.descricao)).collect()),
            "poweroff" | "reboot" if pode_energia => {
                let _ = w.write_all(b"ok\n");
                return Some(if cmd == "reboot" { crate::pid1::Fim::Reiniciar } else { crate::pid1::Fim::Desligar });
            }
            "suspend" | "hibernate" | "suspend-then-hibernate" | "hybrid-sleep" if pode_energia => dormir(if cmd == "hibernate" { "hibernate" } else { "suspend" }),
            "confirm" if pode_energia => crate::grub::confirmar().map(|_| "ok\n".into()),
            "start" | "stop" | "restart" if root && ps.len() == 2 => {
                if self.idx(ps[1]).is_none() {
                    Err(format!("{}: não existe", ps[1]))
                } else {
                    if cmd != "start" {
                        self.parar(ps[1]);
                    }
                    if cmd != "stop" {
                        if let Some(i) = self.idx(ps[1]) {
                            self.servicos[i].quedas.clear();
                            if matches!(self.servicos[i].estado, Estado::Falhou(_) | Estado::Feito) {
                                self.servicos[i].estado = Estado::Parado;
                            }
                        }
                        self.iniciar(ps[1]);
                    }
                    Ok(self.idx(ps[1]).map(|i| format!("{}\n", self.servicos[i].estado.texto())).unwrap_or_default())
                }
            }
            "" => Err("pedido vazio".into()),
            _ => Err("sem permissão, ou pedido desconhecido".into()),
        };
        let _ = match resp {
            Ok(t) => w.write_all(if t.is_empty() { b"ok\n".to_vec() } else { t.into_bytes() }.as_slice()),
            Err(e) => w.write_all(format!("erro: {e}\n").as_bytes()),
        };
        None
    }
}

/// Quem pode desligar, reiniciar e suspender: a pessoa com a sessão ativa no assento (o
/// glove-seat a anota) e a tela de login.
fn pode_energia(uid: u32) -> bool {
    let ativo = std::fs::read_to_string(SEAT_ATIVO).ok().and_then(|t| t.trim().parse::<u32>().ok());
    ativo == Some(uid) || passwd().iter().any(|c| c.uid == uid && is_greeter(&c.nome))
}

pub fn peer_uid(c: &UnixStream) -> Option<u32> {
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let r = unsafe { libc::getsockopt(c.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut cred as *mut _ as *mut libc::c_void, &mut len) };
    (r == 0).then_some(cred.uid)
}

fn abrir_controle() -> Option<UnixListener> {
    let _ = std::fs::remove_file(SOCKET);
    let l = UnixListener::bind(SOCKET).ok()?;
    let _ = l.set_nonblocking(true);
    unsafe { libc::chmod(c"/run/glove/svc.sock".as_ptr(), 0o666) };
    Some(l)
}

/// O repouso: os ganchos de antes (os `systemd-suspend.service.wants` do Debian, como o do
/// NVIDIA, e o `system-sleep`), o kernel, e os ganchos de depois.
fn dormir(modo: &str) -> Result<String, String> {
    let alvo = if modo == "hibernate" { "systemd-hibernate" } else { "systemd-suspend" };
    let wants = units::ativados(&[Path::new("/etc/systemd/system").join(format!("{alvo}.service.wants"))]);
    let us: Vec<Unidade> = wants.iter().filter_map(|n| units::carregar_systemd(n, false)).collect();
    let (depois, antes): (Vec<&Unidade>, Vec<&Unidade>) = us.iter().partition(|u| u.depois.iter().any(|d| d == alvo));
    let ganchos = |fase: &str| {
        if let Ok(rd) = std::fs::read_dir("/usr/lib/systemd/system-sleep") {
            let mut ps: Vec<_> = rd.flatten().map(|e| e.path()).collect();
            ps.sort();
            for p in ps {
                let _ = Command::new(&p).args([fase, modo]).env("SYSTEMD_SLEEP_ACTION", modo).status();
            }
        }
    };
    let uma_vez = |u: &Unidade| {
        for c in &u.iniciar {
            let a = units::expandir(&c.args, &BTreeMap::new());
            let _ = Command::new(&a[0]).args(&a[1..]).status();
        }
    };
    for u in &antes {
        uma_vez(u);
    }
    ganchos("pre");
    unsafe { libc::sync() };
    let r = std::fs::write("/sys/power/state", if modo == "hibernate" { "disk" } else { "mem" });
    ganchos("post");
    for u in &depois {
        uma_vez(u);
    }
    r.map(|_| "ok\n".to_string()).map_err(|e| format!("o kernel não suspendeu: {e}"))
}

/// O nome está no D-Bus do sistema?
fn nome_no_dbus(nome: &str) -> bool {
    Command::new("dbus-send")
        .args(["--system", "--print-reply", "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.NameHasOwner", &format!("string:{nome}")])
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("boolean true"))
}

fn esperar_pid(pid: i32, ms: u64) -> Option<i32> {
    let ate = sys::now_ms() + ms;
    loop {
        let mut st = 0;
        let r = unsafe { libc::waitpid(pid, &mut st, libc::WNOHANG) };
        if r == pid {
            return Some(st);
        }
        if r < 0 {
            return Some(0); // já recolhido
        }
        if sys::now_ms() >= ate {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn matar_grupo(pid: i32, sinal: i32) {
    unsafe {
        libc::kill(-pid, sinal);
        libc::kill(pid, sinal);
    }
}

fn ok_status(st: i32) -> bool {
    libc::WIFEXITED(st) && libc::WEXITSTATUS(st) == 0
}

fn status_texto(st: i32) -> String {
    if libc::WIFEXITED(st) {
        format!("código {}", libc::WEXITSTATUS(st))
    } else if libc::WIFSIGNALED(st) {
        format!("sinal {}", libc::WTERMSIG(st))
    } else {
        format!("estado {st}")
    }
}

#[allow(dead_code)]
fn fd(raw: i32) -> OwnedFd {
    unsafe { OwnedFd::from_raw_fd(raw) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_que_fica_de_fora() {
        for n in ["systemd-timesyncd", "NetworkManager-wait-online", "getty@tty1", "dbus", "glove-login", "remote-fs"] {
            assert!(fora(n), "{n}");
        }
        for n in ["NetworkManager", "cron", "udisks2", "wpa_supplicant", "glove-battery", "nvidia-persistenced"] {
            assert!(!fora(n), "{n}");
        }
        assert!(fora_usuario("gpg-agent-ssh") && fora_usuario("dbus") && !fora_usuario("pipewire") && !fora_usuario("wireplumber"));
    }

    #[test]
    fn os_consoles_seriais() {
        assert_eq!(consoles_seriais("BOOT_IMAGE=/vmlinuz ro console=tty0 console=ttyS0,115200 quiet"), ["ttyS0"]);
        assert!(consoles_seriais("ro quiet splash").is_empty());
    }

    #[test]
    fn as_contas() {
        let p = passwd_de("root:x:0:0:root:/root:/bin/bash\n_greetd:x:101:102::/var/lib/greetd:/usr/sbin/nologin\nana:x:1000:1000:Ana,,,:/home/ana:/usr/bin/zsh\nruim\n");
        assert_eq!(p.len(), 3);
        assert_eq!((p[2].uid, p[2].home.as_str()), (1000, "/home/ana"));
        assert!(is_greeter(&p[1].nome));
    }

    #[test]
    fn as_proprias_sao_validas() {
        let ps = proprias();
        for n in ["dbus", "glove-seat", "glove-login", "getty-tty2"] {
            assert!(ps.iter().any(|u| u.nome == n), "{n}");
        }
        assert!(ps.iter().all(|u| u.nao_suportado.is_empty()));
    }

    /// A real start: a simple service, a oneshot and a failing one, without root.
    #[test]
    fn iniciar_e_parar_de_verdade() {
        let dir = std::env::temp_dir().join(format!("glove-svc-teste-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Supervisor::novo(true);
        s.logs = dir.clone();
        s.notify = None;
        let marca = dir.join("feito");
        s.adicionar(units::ler_systemd("um", &format!("[Service]\nType=oneshot\nExecStart=/bin/sh -c 'echo $$X > {}'\nEnvironment=X=ola\n", marca.display()), ""));
        s.adicionar(units::ler_systemd("longo", "[Service]\nExecStart=/bin/sleep 30\nRestart=always\n", ""));
        s.adicionar(units::ler_systemd("ruim", "[Service]\nType=oneshot\nExecStart=/bin/false\n", ""));
        s.adicionar(units::ler_systemd("meh", "[Service]\nType=oneshot\nExecStart=-/bin/false\n", ""));
        s.iniciar_todos();
        assert_eq!(std::fs::read_to_string(&marca).unwrap().trim(), "ola");
        let e = |s: &Supervisor, n: &str| s.servicos[s.idx(n).unwrap()].estado.clone();
        assert_eq!(e(&s, "um"), Estado::Feito);
        assert_eq!(e(&s, "longo"), Estado::Rodando);
        assert!(matches!(e(&s, "ruim"), Estado::Falhou(_)));
        assert_eq!(e(&s, "meh"), Estado::Feito);
        let pid = s.servicos[s.idx("longo").unwrap()].pid.unwrap();
        s.parar("longo");
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
