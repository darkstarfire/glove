//! O glove-seat: o assento (a placa de vídeo, o teclado, o mouse) para a sessão gráfica, no
//! protocolo do seatd, em `/run/seatd.sock`. O libseat (que o compositor usa pelo Smithay) acha
//! o socket sozinho e fala com ele como falaria com o seatd; sem o Glove Init, o socket não
//! existe e o libseat usa o logind, como antes.
//!
//! O que ele faz:
//! - abre os dispositivos (só `/dev/dri/*`, `/dev/input/event*` e `/dev/hidraw*`) para a sessão
//!   ativa e passa o descritor (SCM_RIGHTS);
//! - na troca de terminal (Ctrl+Alt+F2, o `chvt 63` do driver da NVIDIA ao suspender), tira o
//!   mestre da DRM e revoga a entrada (`EVIOCREVOKE`) antes de liberar o terminal, e devolve ao
//!   voltar;
//! - anota em `/run/glove/seat-active` o UID da sessão ativa (quem pode desligar e suspender).
//!
//! Quem pode usar: root, a tela de login e quem está no grupo `video`.

use crate::sys;
use std::collections::BTreeMap;
use std::io::Read;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};

pub const SOCK: &str = "/run/seatd.sock";

/// O socket (`SEATD_SOCK` muda, para testar sem root).
fn sock() -> String {
    std::env::var("SEATD_SOCK").unwrap_or_else(|_| SOCK.to_string())
}
const SEAT: &str = "seat0";

pub const CLIENT_OPEN_SEAT: u16 = 1;
pub const CLIENT_CLOSE_SEAT: u16 = 2;
pub const CLIENT_OPEN_DEVICE: u16 = 3;
pub const CLIENT_CLOSE_DEVICE: u16 = 4;
pub const CLIENT_DISABLE_SEAT: u16 = 5;
pub const CLIENT_SWITCH_SESSION: u16 = 6;
pub const CLIENT_PING: u16 = 7;
const S: u16 = 1 << 15;
pub const SERVER_SEAT_OPENED: u16 = S + 1;
pub const SERVER_SEAT_CLOSED: u16 = S + 2;
pub const SERVER_DEVICE_OPENED: u16 = S + 3;
pub const SERVER_DEVICE_CLOSED: u16 = S + 4;
pub const SERVER_DISABLE_SEAT: u16 = S + 5;
pub const SERVER_ENABLE_SEAT: u16 = S + 6;
pub const SERVER_PONG: u16 = S + 7;
pub const SERVER_SESSION_SWITCHED: u16 = S + 8;
pub const SERVER_SEAT_DISABLED: u16 = S + 9;
pub const SERVER_ERROR: u16 = S + 0x7FFF;

// As ioctls (linux/vt.h, linux/kd.h, drm.h, input.h, hidraw.h).
const VT_GETSTATE: libc::c_ulong = 0x5603;
const VT_SETMODE: libc::c_ulong = 0x5602;
const VT_ACTIVATE: libc::c_ulong = 0x5606;
const VT_RELDISP: libc::c_ulong = 0x5605;
const VT_ACKACQ: libc::c_int = 2;
const VT_AUTO: libc::c_char = 0;
const VT_PROCESS: libc::c_char = 1;
const KDSETMODE: libc::c_ulong = 0x4B3A;
const KD_TEXT: libc::c_int = 0;
const KD_GRAPHICS: libc::c_int = 1;
const KDSKBMODE: libc::c_ulong = 0x4B45;
const K_UNICODE: libc::c_int = 3;
const K_OFF: libc::c_int = 4;
const DRM_IOCTL_SET_MASTER: libc::c_ulong = 0x641e;
const DRM_IOCTL_DROP_MASTER: libc::c_ulong = 0x641f;
const EVIOCREVOKE: libc::c_ulong = 0x40044591;
const HIDIOCREVOKE: libc::c_ulong = 0x4004480d;

#[repr(C)]
struct VtMode {
    mode: libc::c_char,
    waitv: libc::c_char,
    relsig: libc::c_short,
    acqsig: libc::c_short,
    frsig: libc::c_short,
}

#[repr(C)]
#[derive(Default)]
struct VtStat {
    v_active: libc::c_ushort,
    v_signal: libc::c_ushort,
    v_state: libc::c_ushort,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TipoDev {
    Drm,
    Evdev,
    Hidraw,
}

pub fn tipo_do_caminho(p: &str) -> Option<TipoDev> {
    if p.starts_with("/dev/input/event") {
        Some(TipoDev::Evdev)
    } else if p.starts_with("/dev/dri/") {
        Some(TipoDev::Drm)
    } else if p.starts_with("/dev/hidraw") {
        Some(TipoDev::Hidraw)
    } else {
        None
    }
}

struct Dev {
    id: i32,
    caminho: String,
    fd: RawFd,
    tipo: TipoDev,
    refs: u32,
    ativo: bool,
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum EstadoCli {
    Novo,
    Ativo,
    EsperandoDesativar,
    Desativado,
    Fechado,
}

struct Cliente {
    s: UnixStream,
    uid: u32,
    buf: Vec<u8>,
    no_assento: bool,
    sessao: i32,
    estado: EstadoCli,
    devs: Vec<Dev>,
}

struct Assento {
    acl_uid: Option<u32>,
    acl_feitos: Vec<String>,
    clientes: BTreeMap<u64, Cliente>,
    ativo: Option<u64>,
    proximo: Option<u64>,
    vt_atual: i32,
    vt: bool,
}

pub fn run() -> i32 {
    let sfd = sys::signalfd(&[libc::SIGUSR1, libc::SIGUSR2, libc::SIGTERM, libc::SIGINT, libc::SIGPIPE]);
    let sock = sock();
    let _ = std::fs::remove_file(&sock);
    let l = match UnixListener::bind(&sock) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("glove-seat: {sock}: {e}");
            return 1;
        }
    };
    if let Ok(c) = std::ffi::CString::new(sock.clone()) {
        unsafe { libc::chmod(c.as_ptr(), 0o666) };
    }
    let _ = l.set_nonblocking(true);
    let _ = std::fs::remove_file(crate::svc::SEAT_ATIVO);
    let mut a = Assento { acl_uid: None, acl_feitos: Vec::new(), clientes: BTreeMap::new(), ativo: None, proximo: None, vt_atual: -1, vt: std::env::var("SEATD_VTBOUND").map_or(true, |v| v == "1") };
    a.atualizar_vt();
    println!("glove-seat: pronto em {sock} (terminal {})", a.vt_atual);
    let mut prox_id = 1u64;
    loop {
        let ids: Vec<u64> = a.clientes.keys().copied().collect();
        let mut fds = vec![sys::pollfd(sfd), sys::pollfd(l.as_raw_fd())];
        fds.extend(ids.iter().map(|i| sys::pollfd(a.clientes[i].s.as_raw_fd())));
        sys::poll(&mut fds, 5000);
        // Um aparelho plugado com a sessão ativa (uma câmera USB) também ganha o acesso.
        if a.acl_uid.is_some() {
            let uid = a.acl_uid;
            acls(uid, &mut a.acl_feitos);
        }
        while let Some(info) = sys::read_signal(sfd) {
            match info.ssi_signo as i32 {
                libc::SIGUSR1 => a.vt_liberar(),
                libc::SIGUSR2 => a.vt_adquirir(),
                libc::SIGTERM | libc::SIGINT => {
                    for id in a.clientes.keys().copied().collect::<Vec<_>>() {
                        a.remover(id);
                    }
                    let _ = std::fs::remove_file(&sock);
                    return 0;
                }
                _ => {}
            }
        }
        while let Ok((s, _)) = l.accept() {
            let uid = crate::svc::peer_uid(&s).unwrap_or(u32::MAX);
            if !pode_usar(uid) {
                eprintln!("glove-seat: UID {uid} sem permissão (precisa do grupo video)");
                continue;
            }
            let _ = s.set_nonblocking(true);
            a.clientes.insert(prox_id, Cliente { s, uid, buf: Vec::new(), no_assento: false, sessao: -1, estado: EstadoCli::Novo, devs: Vec::new() });
            prox_id += 1;
        }
        for (k, id) in ids.iter().enumerate() {
            let rev = fds[k + 2].revents;
            if rev == 0 {
                continue;
            }
            let mut fechar = rev & (libc::POLLHUP | libc::POLLERR) != 0;
            if rev & libc::POLLIN != 0 {
                if let Some(c) = a.clientes.get_mut(id) {
                    let mut b = [0u8; 4096];
                    loop {
                        match c.s.read(&mut b) {
                            Ok(0) => {
                                fechar = true;
                                break;
                            }
                            Ok(n) => c.buf.extend_from_slice(&b[..n]),
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(_) => {
                                fechar = true;
                                break;
                            }
                        }
                    }
                }
                while let Some((op, corpo)) = a.clientes.get_mut(id).and_then(|c| proxima_msg(&mut c.buf)) {
                    if a.tratar(*id, op, &corpo).is_err() {
                        fechar = true;
                        break;
                    }
                }
            }
            if fechar {
                a.remover(*id);
            }
        }
    }
}

fn pode_usar(uid: u32) -> bool {
    uid == 0 || crate::svc::no_grupo(uid, "video") || crate::svc::passwd().iter().any(|c| c.uid == uid && crate::svc::is_greeter(&c.nome))
}

/// A próxima mensagem inteira do buffer: (opcode, corpo).
pub fn proxima_msg(buf: &mut Vec<u8>) -> Option<(u16, Vec<u8>)> {
    if buf.len() < 4 {
        return None;
    }
    let op = u16::from_ne_bytes([buf[0], buf[1]]);
    let tam = u16::from_ne_bytes([buf[2], buf[3]]) as usize;
    if buf.len() < 4 + tam {
        return None;
    }
    let corpo = buf[4..4 + tam].to_vec();
    buf.drain(..4 + tam);
    Some((op, corpo))
}

pub fn msg(op: u16, corpo: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(4 + corpo.len());
    v.extend_from_slice(&op.to_ne_bytes());
    v.extend_from_slice(&(corpo.len() as u16).to_ne_bytes());
    v.extend_from_slice(corpo);
    v
}

fn int(b: &[u8]) -> Option<i32> {
    (b.len() == 4).then(|| i32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
}

/// Manda uma mensagem (e um descritor, se houver).
fn enviar(s: &UnixStream, dados: &[u8], fd: Option<RawFd>) -> bool {
    unsafe {
        let mut iov = libc::iovec { iov_base: dados.as_ptr() as *mut libc::c_void, iov_len: dados.len() };
        let mut hdr: libc::msghdr = std::mem::zeroed();
        hdr.msg_iov = &mut iov;
        hdr.msg_iovlen = 1;
        let mut cbuf = [0u8; 64];
        if let Some(fd) = fd {
            let espaco = libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) as usize;
            hdr.msg_control = cbuf.as_mut_ptr() as *mut libc::c_void;
            hdr.msg_controllen = espaco;
            let c = libc::CMSG_FIRSTHDR(&hdr);
            (*c).cmsg_level = libc::SOL_SOCKET;
            (*c).cmsg_type = libc::SCM_RIGHTS;
            (*c).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as usize;
            std::ptr::write_unaligned(libc::CMSG_DATA(c) as *mut RawFd, fd);
        }
        libc::sendmsg(s.as_raw_fd(), &hdr, libc::MSG_NOSIGNAL) == dados.len() as isize
    }
}

fn abrir_tty(vt: i32) -> Option<RawFd> {
    let p = std::ffi::CString::new(format!("/dev/tty{vt}")).ok()?;
    let fd = unsafe { libc::open(p.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
    (fd >= 0).then_some(fd)
}

fn modo_processo(fd: RawFd, sim: bool) {
    let m = VtMode { mode: if sim { VT_PROCESS } else { VT_AUTO }, waitv: 0, relsig: if sim { libc::SIGUSR1 as i16 } else { 0 }, acqsig: if sim { libc::SIGUSR2 as i16 } else { 0 }, frsig: 0 };
    unsafe { libc::ioctl(fd, VT_SETMODE, &m) };
}

/// O terminal para a sessão gráfica: a troca passa por nós, o teclado de texto desligado e o
/// modo gráfico (o console não desenha por cima).
fn vt_abrir(vt: i32) -> bool {
    let Some(fd) = abrir_tty(vt) else { return false };
    modo_processo(fd, true);
    unsafe {
        libc::ioctl(fd, KDSKBMODE, K_OFF);
        libc::ioctl(fd, KDSETMODE, KD_GRAPHICS);
        libc::close(fd);
    }
    true
}

/// O terminal de volta ao texto.
fn vt_fechar(vt: i32) {
    let Some(fd) = abrir_tty(vt) else { return };
    modo_processo(fd, false);
    unsafe {
        libc::ioctl(fd, KDSKBMODE, K_UNICODE);
        libc::ioctl(fd, KDSETMODE, KD_TEXT);
        libc::close(fd);
    }
}

fn ativar_dev(d: &mut Dev) -> bool {
    if d.ativo {
        return true;
    }
    match d.tipo {
        TipoDev::Drm => {
            unsafe { libc::ioctl(d.fd, DRM_IOCTL_SET_MASTER, 0) };
            d.ativo = true;
            true
        }
        // Revogado não volta: a sessão abre de novo.
        TipoDev::Evdev | TipoDev::Hidraw => false,
    }
}

fn desativar_dev(d: &mut Dev) {
    if !d.ativo {
        return;
    }
    unsafe {
        match d.tipo {
            TipoDev::Drm => libc::ioctl(d.fd, DRM_IOCTL_DROP_MASTER, 0),
            TipoDev::Evdev => libc::ioctl(d.fd, EVIOCREVOKE, 0),
            TipoDev::Hidraw => libc::ioctl(d.fd, HIDIOCREVOKE, 0),
        };
    }
    d.ativo = false;
}

impl Assento {
    fn atualizar_vt(&mut self) {
        let Some(fd) = abrir_tty(0) else { return };
        let mut st = VtStat::default();
        if unsafe { libc::ioctl(fd, VT_GETSTATE, &mut st) } == 0 {
            self.vt_atual = st.v_active as i32;
        }
        unsafe { libc::close(fd) };
    }

    fn anotar_ativo(&mut self) {
        let uid = self.ativo.and_then(|i| self.clientes.get(&i)).map(|c| c.uid);
        match uid {
            Some(u) => {
                let _ = std::fs::write(crate::svc::SEAT_ATIVO, format!("{u}\n"));
            }
            None => {
                let _ = std::fs::remove_file(crate::svc::SEAT_ATIVO);
            }
        }
        // Os aparelhos da pessoa à frente do computador (o "uaccess" do udev: a placa de
        // vídeo para os apps, o som, a câmera), como o logind faz: só ela, só enquanto ativa.
        if uid != self.acl_uid {
            self.acl_uid = uid.filter(|u| *u != 0);
            self.acl_feitos.clear();
            acls(self.acl_uid, &mut self.acl_feitos);
        }
    }

    fn erro(&self, id: u64, errno: i32) -> Result<(), ()> {
        let c = self.clientes.get(&id).ok_or(())?;
        enviar(&c.s, &msg(SERVER_ERROR, &errno.to_ne_bytes()), None).then_some(()).ok_or(())
    }

    fn responder(&self, id: u64, op: u16, corpo: &[u8], fd: Option<RawFd>) -> Result<(), ()> {
        let c = self.clientes.get(&id).ok_or(())?;
        enviar(&c.s, &msg(op, corpo), fd).then_some(()).ok_or(())
    }

    fn tratar(&mut self, id: u64, op: u16, corpo: &[u8]) -> Result<(), ()> {
        match op {
            CLIENT_OPEN_SEAT if corpo.is_empty() => {
                if let Err(e) = self.adicionar(id) {
                    return self.erro(id, e);
                }
                let mut b = ((SEAT.len() + 1) as u16).to_ne_bytes().to_vec();
                b.extend_from_slice(SEAT.as_bytes());
                b.push(0);
                self.responder(id, SERVER_SEAT_OPENED, &b, None)?;
                self.abrir_cliente(id);
                Ok(())
            }
            CLIENT_CLOSE_SEAT if corpo.is_empty() => {
                if !self.clientes.get(&id).is_some_and(|c| c.no_assento) {
                    return Err(());
                }
                self.tirar_do_assento(id);
                self.responder(id, SERVER_SEAT_CLOSED, &[], None)
            }
            CLIENT_OPEN_DEVICE if corpo.len() >= 2 => {
                let n = u16::from_ne_bytes([corpo[0], corpo[1]]) as usize;
                if n != corpo.len() - 2 || n == 0 || n > 256 || corpo[corpo.len() - 1] != 0 || corpo[2..corpo.len() - 1].contains(&0) {
                    return Err(());
                }
                let caminho = String::from_utf8_lossy(&corpo[2..corpo.len() - 1]).to_string();
                match self.abrir_dev(id, &caminho) {
                    Ok((dev_id, fd)) => self.responder(id, SERVER_DEVICE_OPENED, &dev_id.to_ne_bytes(), Some(fd)),
                    Err(e) => self.erro(id, e),
                }
            }
            CLIENT_CLOSE_DEVICE => {
                let dev_id = int(corpo).ok_or(())?;
                let c = self.clientes.get_mut(&id).ok_or(())?;
                if !c.no_assento {
                    return Err(());
                }
                match c.devs.iter().position(|d| d.id == dev_id) {
                    Some(k) => {
                        fechar_dev(c, k);
                        self.responder(id, SERVER_DEVICE_CLOSED, &[], None)
                    }
                    None => self.erro(id, libc::EBADF),
                }
            }
            CLIENT_SWITCH_SESSION => {
                let s = int(corpo).ok_or(())?;
                match self.trocar_sessao(id, s) {
                    Ok(()) => self.responder(id, SERVER_SESSION_SWITCHED, &[], None),
                    Err(e) => self.erro(id, e),
                }
            }
            CLIENT_DISABLE_SEAT if corpo.is_empty() => {
                let c = self.clientes.get_mut(&id).ok_or(())?;
                if c.estado != EstadoCli::EsperandoDesativar {
                    return self.erro(id, libc::EBUSY);
                }
                c.estado = EstadoCli::Desativado;
                if self.ativo == Some(id) {
                    self.ativo = None;
                    self.anotar_ativo();
                    self.ativar_algum();
                }
                self.responder(id, SERVER_SEAT_DISABLED, &[], None)
            }
            CLIENT_PING if corpo.is_empty() => self.responder(id, SERVER_PONG, &[], None),
            _ => Err(()),
        }
    }

    fn adicionar(&mut self, id: u64) -> Result<(), i32> {
        let ativo_ocupado = self.ativo.and_then(|a| self.clientes.get(&a)).is_some_and(|c| c.estado != EstadoCli::EsperandoDesativar);
        if self.clientes.get(&id).is_some_and(|c| c.no_assento) {
            return Err(libc::EBUSY);
        }
        let sessao = if self.vt {
            if ativo_ocupado {
                return Err(libc::EBUSY);
            }
            self.atualizar_vt();
            if self.vt_atual <= 0 {
                return Err(libc::EINVAL);
            }
            self.vt_atual
        } else {
            let mut n = 1;
            while self.clientes.values().any(|c| c.no_assento && c.sessao == n) {
                n += 1;
            }
            n
        };
        let c = self.clientes.get_mut(&id).ok_or(libc::EINVAL)?;
        c.no_assento = true;
        c.sessao = sessao;
        Ok(())
    }

    fn abrir_cliente(&mut self, id: u64) {
        let Some(c) = self.clientes.get(&id) else { return };
        if !matches!(c.estado, EstadoCli::Novo | EstadoCli::Desativado) || self.ativo.is_some() {
            return;
        }
        if self.vt && !vt_abrir(c.sessao) {
            eprintln!("glove-seat: não abriu o terminal {}", c.sessao);
            return;
        }
        let c = self.clientes.get_mut(&id).unwrap();
        for d in c.devs.iter_mut() {
            ativar_dev(d);
        }
        if !enviar(&c.s, &msg(SERVER_ENABLE_SEAT, &[]), None) {
            for d in c.devs.iter_mut() {
                desativar_dev(d);
            }
            if self.vt {
                vt_fechar(c.sessao);
            }
            return;
        }
        c.estado = EstadoCli::Ativo;
        self.ativo = Some(id);
        println!("glove-seat: a sessão do UID {} está ativa (terminal {})", c.uid, c.sessao);
        self.anotar_ativo();
    }

    fn desativar_cliente(&mut self, id: u64) {
        let Some(c) = self.clientes.get_mut(&id) else { return };
        if c.estado != EstadoCli::Ativo {
            return;
        }
        for d in c.devs.iter_mut() {
            desativar_dev(d);
        }
        c.estado = EstadoCli::EsperandoDesativar;
        let _ = enviar(&c.s, &msg(SERVER_DISABLE_SEAT, &[]), None);
    }

    fn ativar_algum(&mut self) {
        if self.ativo.is_some() {
            return;
        }
        let alvo = if let Some(p) = self.proximo.take() {
            Some(p)
        } else if self.vt {
            if self.vt_atual == -1 {
                None
            } else {
                self.clientes.iter().find(|(_, c)| c.no_assento && c.sessao == self.vt_atual).map(|(i, _)| *i)
            }
        } else {
            self.clientes.iter().find(|(_, c)| c.no_assento).map(|(i, _)| *i)
        };
        if let Some(a) = alvo {
            self.abrir_cliente(a);
        }
    }

    fn abrir_dev(&mut self, id: u64, caminho: &str) -> Result<(i32, RawFd), i32> {
        let c = self.clientes.get_mut(&id).ok_or(libc::EINVAL)?;
        if !c.no_assento || c.estado != EstadoCli::Ativo {
            return Err(libc::EPERM);
        }
        let real = std::fs::canonicalize(caminho).map_err(|e| e.raw_os_error().unwrap_or(libc::ENOENT))?.to_string_lossy().to_string();
        let tipo = tipo_do_caminho(&real).ok_or(libc::ENOENT)?;
        if let Some(d) = c.devs.iter_mut().find(|d| d.caminho == real) {
            d.refs += 1;
            return Ok((d.id, d.fd));
        }
        if c.devs.len() >= 128 {
            return Err(libc::EMFILE);
        }
        let id_dev = c.devs.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        let cs = std::ffi::CString::new(real.clone()).map_err(|_| libc::EINVAL)?;
        let fd = unsafe { libc::open(cs.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO));
        }
        if tipo == TipoDev::Drm {
            unsafe { libc::ioctl(fd, DRM_IOCTL_SET_MASTER, 0) };
        }
        c.devs.push(Dev { id: id_dev, caminho: real, fd, tipo, refs: 1, ativo: true });
        Ok((id_dev, fd))
    }

    fn trocar_sessao(&mut self, id: u64, s: i32) -> Result<(), i32> {
        let c = self.clientes.get(&id).ok_or(libc::EINVAL)?;
        if c.estado != EstadoCli::Ativo {
            return Err(libc::EPERM);
        }
        if s <= 0 {
            return Err(libc::EINVAL);
        }
        if s == c.sessao || self.proximo.is_some() {
            return Ok(());
        }
        if self.vt {
            let fd = abrir_tty(self.vt_atual).ok_or(libc::EIO)?;
            modo_processo(fd, true);
            unsafe {
                libc::ioctl(fd, VT_ACTIVATE, s);
                libc::close(fd);
            }
            return Ok(());
        }
        let alvo = self.clientes.iter().find(|(_, c)| c.no_assento && c.sessao == s).map(|(i, _)| *i).ok_or(libc::EINVAL)?;
        self.proximo = Some(alvo);
        self.desativar_cliente(id);
        Ok(())
    }

    /// O kernel quer trocar de terminal: a sessão solta tudo, e só então liberamos.
    fn vt_liberar(&mut self) {
        if !self.vt {
            return;
        }
        self.atualizar_vt();
        if let Some(a) = self.ativo {
            self.desativar_cliente(a);
        }
        if let Some(fd) = abrir_tty(self.vt_atual) {
            unsafe {
                libc::ioctl(fd, VT_RELDISP, 1);
                libc::close(fd);
            }
        }
        self.vt_atual = -1;
    }

    /// Voltamos ao terminal: a sessão dele volta.
    fn vt_adquirir(&mut self) {
        if !self.vt {
            return;
        }
        self.atualizar_vt();
        if let Some(fd) = abrir_tty(self.vt_atual) {
            unsafe {
                libc::ioctl(fd, VT_RELDISP, VT_ACKACQ);
                libc::close(fd);
            }
        }
        self.ativar_algum();
    }

    fn tirar_do_assento(&mut self, id: u64) {
        if self.proximo == Some(id) {
            self.proximo = None;
        }
        let Some(c) = self.clientes.get_mut(&id) else { return };
        if !c.no_assento {
            return;
        }
        while !c.devs.is_empty() {
            let k = c.devs.len() - 1;
            c.devs[k].refs = 1;
            fechar_dev(c, k);
        }
        let sessao = c.sessao;
        let estado = c.estado;
        c.no_assento = false;
        c.sessao = -1;
        c.estado = EstadoCli::Fechado;
        let era_ativo = self.ativo == Some(id);
        if era_ativo {
            self.ativo = None;
            self.ativar_algum();
            self.anotar_ativo();
        }
        if self.vt && ((era_ativo && self.ativo.is_none()) || (!era_ativo && estado != EstadoCli::Fechado && estado != EstadoCli::Novo)) {
            vt_fechar(sessao);
        }
    }

    fn remover(&mut self, id: u64) {
        self.tirar_do_assento(id);
        self.clientes.remove(&id);
    }
}

/// Os nós de /dev marcados "uaccess" pelo udev (/run/udev/tags/uaccess/c226:128…).
fn uaccess() -> Vec<String> {
    let Ok(rd) = std::fs::read_dir("/run/udev/tags/uaccess") else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let (tipo, num) = (n.get(..1)?, n.get(1..)?);
            let classe = if tipo == "c" { "char" } else if tipo == "b" { "block" } else { return None };
            let ev = std::fs::read_to_string(format!("/sys/dev/{classe}/{num}/uevent")).ok()?;
            ev.lines().find_map(|l| l.strip_prefix("DEVNAME=")).map(|d| format!("/dev/{d}"))
        })
        .collect()
}

/// A ACL de um arquivo (o atributo system.posix_acl_access): o dono, o grupo e os outros
/// como no modo, mais `uid` com leitura e escrita. None: só o modo (a ACL sai).
pub fn acl_bytes(modo: u32, uid: Option<u32>) -> Option<Vec<u8>> {
    let uid = uid?;
    let mut v = 2u32.to_le_bytes().to_vec();
    let mut e = |tag: u16, perm: u16, id: u32| {
        v.extend_from_slice(&tag.to_le_bytes());
        v.extend_from_slice(&perm.to_le_bytes());
        v.extend_from_slice(&id.to_le_bytes());
    };
    let g = ((modo >> 3) & 7) as u16;
    e(0x01, ((modo >> 6) & 7) as u16, u32::MAX);
    e(0x02, 6, uid);
    e(0x04, g, u32::MAX);
    e(0x10, g | 6, u32::MAX);
    e(0x20, (modo & 7) as u16, u32::MAX);
    Some(v)
}

fn acls(uid: Option<u32>, feitos: &mut Vec<String>) {
    use std::os::unix::fs::MetadataExt;
    if cfg!(test) {
        return; // os testes não mexem nos aparelhos do computador
    }
    let nomes: Vec<String> = uaccess().into_iter().filter(|p| uid.is_none() || !feitos.contains(p)).collect();
    for p in &nomes {
        let Ok(m) = std::fs::metadata(p) else { continue };
        let Ok(c) = std::ffi::CString::new(p.as_str()) else { continue };
        match acl_bytes(m.mode(), uid) {
            Some(b) => unsafe {
                libc::setxattr(c.as_ptr(), c"system.posix_acl_access".as_ptr(), b.as_ptr() as *const libc::c_void, b.len(), 0);
            },
            None => unsafe {
                libc::removexattr(c.as_ptr(), c"system.posix_acl_access".as_ptr());
            },
        }
        feitos.push(p.clone());
    }
    if uid.is_none() {
        feitos.clear();
    }
}

fn fechar_dev(c: &mut Cliente, k: usize) {
    c.devs[k].refs -= 1;
    if c.devs[k].refs > 0 {
        return;
    }
    let mut d = c.devs.remove(k);
    desativar_dev(&mut d);
    unsafe { libc::close(d.fd) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_mensagens() {
        let mut b = msg(CLIENT_OPEN_DEVICE, &[11, 0, b'/', b'd', b'e', b'v', b'/', b'd', b'r', b'i', b'/', b'x', 0]);
        b.extend(msg(CLIENT_PING, &[]));
        b.extend_from_slice(&[3, 0]); // a metade de um cabeçalho
        let (op, c) = proxima_msg(&mut b).unwrap();
        assert_eq!((op, c.len()), (CLIENT_OPEN_DEVICE, 13));
        assert_eq!(proxima_msg(&mut b), Some((CLIENT_PING, vec![])));
        assert_eq!(proxima_msg(&mut b), None);
        assert_eq!(b.len(), 2);
        assert_eq!(SERVER_ERROR, 0xFFFF);
        assert_eq!(SERVER_SEAT_DISABLED, 0x8009);
    }

    #[test]
    fn a_acl() {
        let b = acl_bytes(0o660, Some(1000)).unwrap();
        assert_eq!(b.len(), 4 + 5 * 8);
        assert_eq!(&b[..4], &[2, 0, 0, 0]);
        // ACL_USER 1000 rw, depois do dono.
        assert_eq!(&b[12..20], &[2, 0, 6, 0, 0xe8, 3, 0, 0]);
        assert!(acl_bytes(0o660, None).is_none());
    }

    #[test]
    fn os_dispositivos_aceitos() {
        assert_eq!(tipo_do_caminho("/dev/dri/card1"), Some(TipoDev::Drm));
        assert_eq!(tipo_do_caminho("/dev/input/event3"), Some(TipoDev::Evdev));
        assert_eq!(tipo_do_caminho("/dev/hidraw0"), Some(TipoDev::Hidraw));
        assert_eq!(tipo_do_caminho("/dev/input/mice"), None);
        assert_eq!(tipo_do_caminho("/dev/sda"), None);
        assert_eq!(tipo_do_caminho("/etc/shadow"), None);
    }

    /// The protocol end to end, without a VT (SEATD_VTBOUND=0) and with /dev/null-like
    /// devices refused: open the seat, get ENABLE_SEAT, ping, an unknown device refused.
    #[test]
    fn o_protocolo_de_ponta_a_ponta() {
        let (a, b) = UnixStream::pair().unwrap();
        let mut s = Assento { acl_uid: None, acl_feitos: Vec::new(), clientes: BTreeMap::new(), ativo: None, proximo: None, vt_atual: -1, vt: false };
        s.clientes.insert(1, Cliente { s: a, uid: 0, buf: Vec::new(), no_assento: false, sessao: -1, estado: EstadoCli::Novo, devs: Vec::new() });
        s.tratar(1, CLIENT_OPEN_SEAT, &[]).unwrap();
        s.tratar(1, CLIENT_PING, &[]).unwrap();
        let mut p = b"/dev/null".to_vec();
        p.push(0);
        let mut corpo = (p.len() as u16).to_ne_bytes().to_vec();
        corpo.extend(&p);
        s.tratar(1, CLIENT_OPEN_DEVICE, &corpo).unwrap();
        // A malformed message closes the client.
        assert!(s.tratar(1, CLIENT_OPEN_DEVICE, &[5, 0, b'x']).is_err());
        let mut buf = vec![0u8; 256];
        let mut b = b;
        b.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();
        let n = b.read(&mut buf).unwrap();
        let mut v = buf[..n].to_vec();
        let (op, c) = proxima_msg(&mut v).unwrap();
        assert_eq!(op, SERVER_SEAT_OPENED);
        assert_eq!(&c[2..], b"seat0\0");
        assert_eq!(proxima_msg(&mut v).map(|m| m.0), Some(SERVER_ENABLE_SEAT));
        assert_eq!(proxima_msg(&mut v).map(|m| m.0), Some(SERVER_PONG));
        let (op, c) = proxima_msg(&mut v).unwrap();
        assert_eq!((op, int(&c)), (SERVER_ERROR, Some(libc::ENOENT)));
        assert_eq!(s.ativo, Some(1));
        s.remover(1);
        assert_eq!(s.ativo, None);
    }
}
