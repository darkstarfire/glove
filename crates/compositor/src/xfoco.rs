//! O foco do teclado dos apps X11 que o pedem a si mesmos (WM_HINTS input=False com
//! WM_TAKE_FOCUS, o "globally active" do ICCCM: o Wine e o Proton). O Glove só pode pedir
//! (WM_TAKE_FOCUS), e o app decide: o Wine recusa o pedido enquanto espera a confirmação de
//! uma mudança de estado que pediu (a janela que nasce minimizada e volta do Dock, a que
//! entra em tela cheia), e o pedido não se repete: o jogo fica na frente, desenhando, sem o
//! teclado e sem o clique. Aqui, logo depois de dar o foco a uma dessas janelas, o Glove
//! confere algumas vezes onde está o foco do X e repete o pedido enquanto ele não chegou.
//! Tudo numa linha à parte, com a sua própria conexão ao Xwayland: nada espera o X no
//! desenho da tela nem nos quadros do jogo.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use smithay::reexports::x11rb;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask};

/// A janela X11 que tem o foco do Glove agora (0: nenhuma dessas).
static FOCADA: AtomicU32 = AtomicU32::new(0);
static LINHA: OnceLock<Mutex<Sender<(u32, u32)>>> = OnceLock::new();

/// Quanto esperar antes de cada conferência (somadas, uns 4 s).
const ESPERAS: [u64; 6] = [150, 250, 400, 700, 1000, 1500];

/// O Glove deu o foco a `window` (ou a outra coisa, com `None`).
pub fn focou(display: Option<u32>, window: Option<u32>) {
    FOCADA.store(window.unwrap_or(0), Ordering::Relaxed);
    let (Some(d), Some(w)) = (display, window) else { return };
    let tx = LINHA.get_or_init(|| {
        let (tx, rx) = channel::<(u32, u32)>();
        let _ = std::thread::Builder::new().name("glove-xfoco".into()).spawn(move || {
            let mut conexao: Option<(u32, x11rb::rust_connection::RustConnection, u32, u32)> = None;
            while let Ok((d, w)) = rx.recv() {
                if conexao.as_ref().is_none_or(|c| c.0 != d) {
                    conexao = conectar(d);
                }
                let Some((_, conn, protocols, take)) = conexao.as_ref() else { continue };
                let mut ok = true;
                for espera in ESPERAS {
                    std::thread::sleep(Duration::from_millis(espera));
                    if FOCADA.load(Ordering::Relaxed) != w {
                        break;
                    }
                    let Ok(Ok(foco)) = conn.get_input_focus().map(|c| c.reply()) else { ok = false; break };
                    if foco.focus == w || dentro(conn, foco.focus, w) {
                        break;
                    }
                    tracing::info!("X11: o app ainda não pegou o teclado (foco 0x{:x}); pedindo de novo", foco.focus);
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

/// O foco do X está numa janela filha de `w` (o Wine às vezes foca a janela de dentro).
fn dentro(conn: &impl Connection, mut janela: u32, w: u32) -> bool {
    for _ in 0..8 {
        if janela <= 1 {
            return false;
        }
        let Ok(Ok(arvore)) = conn.query_tree(janela).map(|c| c.reply()) else { return false };
        if arvore.parent == w {
            return true;
        }
        if arvore.parent == arvore.root {
            return false;
        }
        janela = arvore.parent;
    }
    false
}
