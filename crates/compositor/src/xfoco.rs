//! O foco do teclado dos apps X11 que o pedem a si mesmos (WM_HINTS input=False com
//! WM_TAKE_FOCUS, o "globally active" do ICCCM: o Wine e o Proton). O Glove só pode pedir
//! (WM_TAKE_FOCUS), e o app decide: o Wine recusa o pedido enquanto espera a confirmação de
//! uma mudança de estado que pediu (a janela que nasce minimizada e volta do Dock, a que
//! entra em tela cheia), e o pedido não se repete: o jogo fica na frente, desenhando, sem o
//! teclado e sem o clique. E a Steam, maximizada atrás do jogo, às vezes toma o foco do X
//! para uma janela dela (o steamwebhelper) com o jogo na frente. Aqui, enquanto uma dessas
//! janelas tem o foco do Glove, ele confere onde está o foco do X (bem seguido logo depois de
//! focar, depois uma vez por segundo, e na hora a cada clique na janela) e repete o pedido
//! quando o foco não está no app.
//! Tudo numa linha à parte, com a sua própria conexão ao Xwayland: nada espera o X no
//! desenho da tela nem nos quadros do jogo.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use smithay::reexports::x11rb;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask};

/// A janela X11 que tem o foco do Glove agora (0: nenhuma dessas).
static FOCADA: AtomicU32 = AtomicU32::new(0);
static LINHA: OnceLock<Mutex<Sender<(u32, u32)>>> = OnceLock::new();

/// As primeiras conferências, logo depois de focar; depois, uma por segundo.
const PRIMEIRAS: [u64; 5] = [150, 250, 400, 700, 1000];
const DEPOIS: u64 = 1000;

/// O Glove deu o foco a `window` (ou a outra coisa, com `None`).
pub fn focou(display: Option<u32>, window: Option<u32>) {
    FOCADA.store(window.unwrap_or(0), Ordering::Relaxed);
    let (Some(d), Some(w)) = (display, window) else { return };
    let tx = LINHA.get_or_init(|| {
        let (tx, rx) = channel::<(u32, u32)>();
        let _ = std::thread::Builder::new().name("glove-xfoco".into()).spawn(move || {
            let mut conexao: Option<(u32, x11rb::rust_connection::RustConnection, u32, u32)> = None;
            let mut proximo: Option<(u32, u32)> = None;
            loop {
                let pedido = match proximo.take() {
                    Some(p) => p,
                    None => match rx.recv() {
                        Ok(p) => p,
                        Err(_) => return,
                    },
                };
                // Só o último pedido vale (os de antes já são de outro foco).
                let (d, w) = rx.try_iter().last().unwrap_or(pedido);
                if conexao.as_ref().is_none_or(|c| c.0 != d) {
                    conexao = conectar(d);
                }
                let Some((_, conn, protocols, take)) = conexao.as_ref() else { continue };
                let mut ok = true;
                let mascara = !conn.setup().resource_id_mask;
                let mut avisou = false;
                let mut i = 0;
                loop {
                    // Um pedido novo acorda a conferência na hora: o clique no jogo confere
                    // o foco no mesmo instante; outro foco encerra esta.
                    match rx.recv_timeout(Duration::from_millis(PRIMEIRAS.get(i).copied().unwrap_or(DEPOIS))) {
                        Ok(p) => {
                            let p = rx.try_iter().last().unwrap_or(p);
                            if p != (d, w) {
                                proximo = Some(p);
                                break;
                            }
                            i = 0;
                        }
                        Err(RecvTimeoutError::Timeout) => i += 1,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    if FOCADA.load(Ordering::Relaxed) != w {
                        break;
                    }
                    let Ok(Ok(foco)) = conn.get_input_focus().map(|c| c.reply()) else { ok = false; break };
                    // O foco numa janela do próprio app (a de dentro, um diálogo dele) já vale.
                    if foco.focus > 1 && foco.focus & mascara == w & mascara {
                        avisou = false;
                        continue;
                    }
                    if !avisou {
                        tracing::info!("X11: o app não está com o teclado (foco 0x{:x}); pedindo de novo", foco.focus);
                        avisou = true;
                    }
                    let ev = ClientMessageEvent::new(32, w, *protocols, [*take, x11rb::CURRENT_TIME, 0, 0, 0]);
                    if conn.send_event(false, w, EventMask::NO_EVENT, ev).is_err() || conn.flush().is_err() {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    conexao = None;
                }
            }
        });
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send((d, w));
    }
}

fn conectar(d: u32) -> Option<(u32, x11rb::rust_connection::RustConnection, u32, u32)> {
    let (conn, _) = x11rb::rust_connection::RustConnection::connect(Some(&format!(":{d}"))).ok()?;
    let protocols = conn.intern_atom(false, b"WM_PROTOCOLS").ok()?.reply().ok()?.atom;
    let take = conn.intern_atom(false, b"WM_TAKE_FOCUS").ok()?.reply().ok()?.atom;
    Some((d, conn, protocols, take))
}
