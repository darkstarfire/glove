//! game-probe: o cliente de prova da mudança `games` do OpenSpec. Um cliente Wayland
//! pequeno que pede ao compositor o que um jogo pede e escreve, em JSON, o que recebeu:
//! quem julga o compositor sem olhar o código dele.
//!
//!   game-probe globals                 os globais do compositor (nome e versão)
//!   game-probe relative [SEG]          uma janela que só soma o movimento relativo
//!   game-probe lock [SEG]              prende o ponteiro (persistente) e soma o relativo
//!   game-probe confine [SEG]           confina o ponteiro à janela e soma o relativo
//!   game-probe inhibit-keys [SEG] [full] pede todas as teclas (em tela cheia, com `full`)
//!                                      e anota as que chegam
//!   game-probe inhibit-idle [SEG]      pede a tela acesa enquanto roda
//!   game-probe present [N] [full]      N quadros no ritmo dos avisos de quadro, cada um com
//!                                      o retorno de apresentação (presented ou discarded);
//!                                      com `full`, em tela cheia e dito jogo (o modo jogo)
//!   game-probe fifo [N]                N quadros de uma vez, segurados pelo wp_fifo (sem
//!                                      ele, quase todos seriam descartados)
//!   game-probe timing                  um quadro com hora marcada (300 ms adiante)
//!   game-probe content [SEG]           diz que a janela é um jogo (wp_content_type)
//!   game-probe tearing [SEG]           aceita rasgos (wp_tearing_control, dica async)
//!
//! O relatório vai para `$GAME_PROBE_OUT` (ou a saída padrão no fim), reescrito a cada
//! mudança. Sem `SEG`, roda 10 segundos.

use std::io::Write;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use serde_json::json;
use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface},
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols::wp::pointer_constraints::zv1::client::{
    zwp_confined_pointer_v1::{self, ZwpConfinedPointerV1},
    zwp_locked_pointer_v1::{self, ZwpLockedPointerV1},
    zwp_pointer_constraints_v1::{Lifetime, ZwpPointerConstraintsV1},
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
    zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1,
    zwp_keyboard_shortcuts_inhibitor_v1::{self, ZwpKeyboardShortcutsInhibitorV1},
};
use wayland_protocols::wp::commit_timing::v1::client::{wp_commit_timer_v1::WpCommitTimerV1, wp_commit_timing_manager_v1::WpCommitTimingManagerV1};
use wayland_protocols::wp::tearing_control::v1::client::{wp_tearing_control_manager_v1::WpTearingControlManagerV1, wp_tearing_control_v1};
use wayland_protocols::wp::content_type::v1::client::{wp_content_type_manager_v1::WpContentTypeManagerV1, wp_content_type_v1};
use wayland_protocols::wp::fifo::v1::client::{wp_fifo_manager_v1::WpFifoManagerV1, wp_fifo_v1::WpFifoV1};
use wayland_protocols::wp::presentation_time::client::{wp_presentation::WpPresentation, wp_presentation_feedback};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wayland_client::protocol::wl_callback;

const W: i32 = 480;
const H: i32 = 320;

#[derive(Default)]
struct Report {
    configured: bool,
    locked: bool,
    lock_events: u32,
    unlock_events: u32,
    confined: bool,
    confine_events: u32,
    unconfine_events: u32,
    rel: (f64, f64),
    rel_unaccel: (f64, f64),
    rel_events: u32,
    motion_events: u32,
    pointer: (f64, f64),
    enter: u32,
    leave: u32,
    closed: bool,
    keys_active: bool,
    keys_active_events: u32,
    keys_inactive_events: u32,
    /// As teclas que chegaram (códigos do evdev, ao apertar).
    keys: Vec<u32>,
    keyboard_enter: u32,
    idle_inhibitor: bool,
    fullscreen: bool,
    frames_sent: u32,
    presented: u32,
    discarded: u32,
    /// As horas dos `presented` sempre crescem.
    times_grow: bool,
    first_ns: u64,
    last_ns: u64,
    /// As marcas de todos os `presented` (o OU delas) e as de pelo menos um.
    flags_all: u32,
    flags_any: u32,
    refresh_ns: u32,
    /// O modo `timing`: quanto depois da hora pedida o quadro apareceu (ms; negativo = antes).
    timing_delay_ms: Option<f64>,
    timing_target_ns: u64,
}

struct Probe {
    mode: String,
    r: Report,
    changed: bool,
    surface: Option<wl_surface::WlSurface>,
    pointer: Option<wl_pointer::WlPointer>,
    constraints: Option<ZwpPointerConstraintsV1>,
    relative: Option<ZwpRelativePointerManagerV1>,
    shortcuts: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    idle: Option<ZwpIdleInhibitManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    asked: bool,
    /// Esperando o aviso de quadro (modo `present`).
    waiting_frame: bool,
}

impl Probe {
    fn json(&self) -> serde_json::Value {
        let r = &self.r;
        json!({
            "mode": self.mode,
            "configured": r.configured,
            "locked": r.locked, "lock_events": r.lock_events, "unlock_events": r.unlock_events,
            "confined": r.confined, "confine_events": r.confine_events, "unconfine_events": r.unconfine_events,
            "rel": [r.rel.0, r.rel.1], "rel_unaccel": [r.rel_unaccel.0, r.rel_unaccel.1], "rel_events": r.rel_events,
            "motion_events": r.motion_events, "pointer": [r.pointer.0, r.pointer.1],
            "enter": r.enter, "leave": r.leave, "closed": r.closed,
            "keys_active": r.keys_active, "keys_active_events": r.keys_active_events,
            "keys_inactive_events": r.keys_inactive_events, "keys": r.keys, "keyboard_enter": r.keyboard_enter,
            "idle_inhibitor": r.idle_inhibitor, "fullscreen": r.fullscreen,
            "frames_sent": r.frames_sent, "presented": r.presented, "discarded": r.discarded,
            "times_grow": r.times_grow, "first_ns": r.first_ns, "last_ns": r.last_ns,
            "span_ms": (r.last_ns.saturating_sub(r.first_ns)) as f64 / 1e6,
            "flags_all": r.flags_all, "flags_any": r.flags_any, "refresh_ns": r.refresh_ns,
            "timing_delay_ms": r.timing_delay_ms,
        })
    }

    /// A trava, quando já há janela e ponteiro (uma vez).
    fn ask(&mut self, qh: &QueueHandle<Self>) {
        if self.asked {
            return;
        }
        if !self.r.configured {
            return;
        }
        let Some(s) = self.surface.clone() else { return };
        match self.mode.as_str() {
            "inhibit-keys" => {
                let (Some(m), Some(seat)) = (&self.shortcuts, &self.seat) else { return };
                m.inhibit_shortcuts(&s, seat, qh, ());
                self.asked = true;
                return;
            }
            "inhibit-idle" => {
                if let Some(m) = &self.idle {
                    m.create_inhibitor(&s, qh, ());
                    self.r.idle_inhibitor = true;
                    self.changed = true;
                }
                self.asked = true;
                return;
            }
            _ => {}
        }
        let Some(p) = self.pointer.clone() else { return };
        self.asked = true;
        if let Some(m) = &self.relative {
            m.get_relative_pointer(&p, qh, ());
        }
        if let Some(c) = &self.constraints {
            match self.mode.as_str() {
                "lock" => {
                    c.lock_pointer(&s, &p, None, Lifetime::Persistent, qh, ());
                }
                "confine" => {
                    c.confine_pointer(&s, &p, None, Lifetime::Persistent, qh, ());
                }
                _ => {}
            }
        }
    }
}

fn write_report(p: &Probe) {
    let text = p.json().to_string();
    if let Some(path) = std::env::var_os("GAME_PROBE_OUT") {
        let tmp = std::path::PathBuf::from(&path).with_extension("tmp");
        if std::fs::write(&tmp, &text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

/// Um buffer cinza do tamanho da janela (pela memória compartilhada).
fn gray_buffer(shm: &wl_shm::WlShm, qh: &QueueHandle<Probe>) -> Option<wl_buffer::WlBuffer> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let path = dir.join(format!("game-probe-{}.shm", std::process::id()));
    let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let px: Vec<u8> = std::iter::repeat_n([0x50u8, 0x40, 0x30, 0xff], (W * H) as usize).flatten().collect();
    f.write_all(&px).ok()?;
    let pool = shm.create_pool(f.as_fd(), W * H * 4, qh, ());
    let b = pool.create_buffer(0, W, H, W * 4, wl_shm::Format::Argb8888, qh, ());
    pool.destroy();
    Some(b)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "globals".into());
    let secs: f64 = args.next().and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("game-probe: sem Wayland: {e}");
            std::process::exit(2);
        }
    };
    let (globals, mut queue) = registry_queue_init::<Probe>(&conn).expect("registro");
    let qh = queue.handle();
    if mode == "globals" {
        let list: Vec<serde_json::Value> = globals.contents().clone_list().iter().map(|g| json!({ "interface": g.interface, "version": g.version })).collect();
        let text = json!({ "globals": list }).to_string();
        match std::env::var_os("GAME_PROBE_OUT") {
            Some(p) => {
                let _ = std::fs::write(p, &text);
            }
            None => println!("{text}"),
        }
        return;
    }
    let compositor: wl_compositor::WlCompositor = globals.bind(&qh, 4..=6, ()).expect("wl_compositor");
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).expect("wl_shm");
    let wm: xdg_wm_base::XdgWmBase = globals.bind(&qh, 1..=5, ()).expect("xdg_wm_base");
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=8, ()).expect("wl_seat");
    let constraints: Option<ZwpPointerConstraintsV1> = globals.bind(&qh, 1..=1, ()).ok();
    let relative: Option<ZwpRelativePointerManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let shortcuts: Option<ZwpKeyboardShortcutsInhibitManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let idle: Option<ZwpIdleInhibitManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let full = args.next().as_deref() == Some("full");
    let presentation: Option<WpPresentation> = globals.bind(&qh, 1..=2, ()).ok();
    let fifo_mgr: Option<WpFifoManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let timing_mgr: Option<WpCommitTimingManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let content_mgr: Option<WpContentTypeManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let tearing_mgr: Option<WpTearingControlManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    // Os modos de quadros contam quadros, não segundos.
    let frames_mode = matches!(mode.as_str(), "present" | "fifo" | "timing");
    let nframes = if mode == "timing" { 1 } else { secs as u32 };
    let secs = if frames_mode { 30.0 } else { secs };
    let surface = compositor.create_surface(&qh, ());
    let xs = wm.get_xdg_surface(&surface, &qh, ());
    let top = xs.get_toplevel(&qh, ());
    top.set_title("game-probe".into());
    top.set_app_id("glove.GameProbe".into());
    if full {
        top.set_fullscreen(None);
    }
    surface.commit();
    let mut p = Probe {
        mode: mode.clone(),
        r: Report::default(),
        changed: true,
        surface: Some(surface.clone()),
        pointer: None,
        constraints,
        relative,
        shortcuts,
        idle,
        seat: Some(seat),
        keyboard: None,
        asked: false,
        waiting_frame: false,
    };
    p.r.times_grow = true;
    p.r.flags_all = u32::MAX;
    let fifo = if mode == "fifo" { fifo_mgr.as_ref().map(|m| m.get_fifo(&surface, &qh, ())) } else { None };
    let timer = if mode == "timing" { timing_mgr.as_ref().map(|m| m.get_timer(&surface, &qh, ())) } else { None };
    if mode == "tearing"
        && let Some(m) = &tearing_mgr
    {
        let t = m.get_tearing_control(&surface, &qh, ());
        t.set_presentation_hint(wp_tearing_control_v1::PresentationHint::Async);
    }
    // In fullscreen, the frame modes are a game too (game mode measures them).
    if (mode == "content" || (frames_mode && full))
        && let Some(m) = &content_mgr
    {
        let c = m.get_surface_content_type(&surface, &qh, ());
        c.set_content_type(wp_content_type_v1::Type::Game);
    }
    let buffer = gray_buffer(&shm, &qh);
    let mut attached = false;
    let end = Instant::now() + Duration::from_secs_f64(secs);
    while Instant::now() < end && !p.r.closed {
        if p.r.configured && !attached {
            if let Some(b) = &buffer {
                surface.attach(Some(b), 0, 0);
                surface.damage_buffer(0, 0, W, H);
                surface.commit();
            }
            attached = true;
        }
        p.ask(&qh);
        // Os quadros com o retorno de apresentação.
        if frames_mode
            && attached
            && p.r.frames_sent < nframes
            && let Some(pres) = &presentation
        {
            let burst = if mode == "fifo" { nframes } else { 1 };
            if !p.waiting_frame {
                for _ in 0..burst {
                    if let Some(b) = &buffer {
                        surface.attach(Some(b), 0, 0);
                        surface.damage_buffer(0, 0, W, H);
                    }
                    pres.feedback(&surface, &qh, ());
                    if let Some(f) = &fifo {
                        f.wait_barrier();
                        f.set_barrier();
                    }
                    if let Some(t) = &timer {
                        let target = mono_ns() + 300_000_000;
                        p.r.timing_target_ns = target;
                        let secs = target / 1_000_000_000;
                        t.set_timestamp((secs >> 32) as u32, secs as u32, (target % 1_000_000_000) as u32);
                    }
                    if mode == "present" {
                        surface.frame(&qh, ());
                        p.waiting_frame = true;
                    }
                    surface.commit();
                    p.r.frames_sent += 1;
                }
                p.changed = true;
            }
        }
        // Todos os retornos chegaram: o relatório está pronto.
        if frames_mode && p.r.frames_sent == nframes && p.r.presented + p.r.discarded >= nframes {
            break;
        }
        let _ = queue.flush();
        let _ = queue.dispatch_pending(&mut p);
        if let Some(guard) = queue.prepare_read() {
            let fd = guard.connection_fd();
            let mut pfd = libc::pollfd { fd: std::os::fd::AsRawFd::as_raw_fd(&fd), events: libc::POLLIN, revents: 0 };
            let n = unsafe { libc::poll(&mut pfd, 1, 50) };
            if n > 0 {
                let _ = guard.read();
            }
        }
        let _ = queue.dispatch_pending(&mut p);
        if std::mem::take(&mut p.changed) {
            write_report(&p);
        }
    }
    write_report(&p);
    if std::env::var_os("GAME_PROBE_OUT").is_none() {
        println!("{}", p.json());
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Probe {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

wayland_client::delegate_noop!(Probe: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(Probe: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(Probe: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(Probe: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(Probe: ignore wl_buffer::WlBuffer);
wayland_client::delegate_noop!(Probe: ignore ZwpPointerConstraintsV1);
wayland_client::delegate_noop!(Probe: ignore ZwpRelativePointerManagerV1);
wayland_client::delegate_noop!(Probe: ignore ZwpKeyboardShortcutsInhibitManagerV1);
wayland_client::delegate_noop!(Probe: ignore WpPresentation);
wayland_client::delegate_noop!(Probe: ignore WpFifoManagerV1);
wayland_client::delegate_noop!(Probe: ignore WpFifoV1);
wayland_client::delegate_noop!(Probe: ignore WpCommitTimingManagerV1);
wayland_client::delegate_noop!(Probe: ignore WpCommitTimerV1);
wayland_client::delegate_noop!(Probe: ignore WpContentTypeManagerV1);
wayland_client::delegate_noop!(Probe: ignore WpTearingControlManagerV1);
wayland_client::delegate_noop!(Probe: ignore wp_tearing_control_v1::WpTearingControlV1);
wayland_client::delegate_noop!(Probe: ignore wp_content_type_v1::WpContentTypeV1);

/// A hora de agora no CLOCK_MONOTONIC (ns), o relógio do `wp_presentation` do Glove.
fn mono_ns() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

impl Dispatch<wl_callback::WlCallback, ()> for Probe {
    fn event(p: &mut Self, _: &wl_callback::WlCallback, e: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_callback::Event::Done { .. } = e {
            p.waiting_frame = false;
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, ()> for Probe {
    fn event(p: &mut Self, _: &wp_presentation_feedback::WpPresentationFeedback, e: wp_presentation_feedback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wp_presentation_feedback::Event::Presented { tv_sec_hi, tv_sec_lo, tv_nsec, refresh, flags, .. } => {
                let ns = ((tv_sec_hi as u64) << 32 | tv_sec_lo as u64) * 1_000_000_000 + tv_nsec as u64;
                let r = &mut p.r;
                if r.presented == 0 {
                    r.first_ns = ns;
                } else if ns < r.last_ns {
                    r.times_grow = false;
                }
                r.last_ns = ns;
                r.presented += 1;
                r.refresh_ns = refresh;
                let f = match flags {
                    WEnum::Value(f) => f.bits(),
                    WEnum::Unknown(b) => b,
                };
                r.flags_all &= f;
                r.flags_any |= f;
                if r.timing_target_ns > 0 {
                    r.timing_delay_ms = Some((ns as f64 - r.timing_target_ns as f64) / 1e6);
                }
            }
            wp_presentation_feedback::Event::Discarded => p.r.discarded += 1,
            _ => return,
        }
        p.changed = true;
    }
}
wayland_client::delegate_noop!(Probe: ignore ZwpIdleInhibitManagerV1);
wayland_client::delegate_noop!(Probe: ignore ZwpIdleInhibitorV1);

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Probe {
    fn event(p: &mut Self, _: &wl_keyboard::WlKeyboard, e: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wl_keyboard::Event::Enter { .. } => p.r.keyboard_enter += 1,
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => p.r.keys.push(key),
            _ => return,
        }
        p.changed = true;
    }
}

impl Dispatch<ZwpKeyboardShortcutsInhibitorV1, ()> for Probe {
    fn event(p: &mut Self, _: &ZwpKeyboardShortcutsInhibitorV1, e: zwp_keyboard_shortcuts_inhibitor_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Active => {
                p.r.keys_active = true;
                p.r.keys_active_events += 1;
            }
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Inactive => {
                p.r.keys_active = false;
                p.r.keys_inactive_events += 1;
            }
            _ => return,
        }
        p.changed = true;
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Probe {
    fn event(_: &mut Self, wm: &xdg_wm_base::XdgWmBase, e: xdg_wm_base::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_wm_base::Event::Ping { serial } = e {
            wm.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for Probe {
    fn event(p: &mut Self, xs: &xdg_surface::XdgSurface, e: xdg_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_surface::Event::Configure { serial } = e {
            xs.ack_configure(serial);
            if !p.r.configured {
                p.r.configured = true;
                p.changed = true;
            }
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for Probe {
    fn event(p: &mut Self, _: &xdg_toplevel::XdgToplevel, e: xdg_toplevel::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            xdg_toplevel::Event::Close => p.r.closed = true,
            xdg_toplevel::Event::Configure { states, .. } => {
                let full = states.as_chunks::<4>().0.iter().any(|c| u32::from_ne_bytes(*c) == xdg_toplevel::State::Fullscreen as u32);
                if full != p.r.fullscreen {
                    p.r.fullscreen = full;
                    p.changed = true;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Probe {
    fn event(p: &mut Self, seat: &wl_seat::WlSeat, e: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(c) } = e {
            if c.contains(wl_seat::Capability::Pointer) && p.pointer.is_none() {
                p.pointer = Some(seat.get_pointer(qh, ()));
            }
            if c.contains(wl_seat::Capability::Keyboard) && p.keyboard.is_none() {
                p.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Probe {
    fn event(p: &mut Self, _: &wl_pointer::WlPointer, e: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wl_pointer::Event::Enter { surface_x, surface_y, .. } => {
                p.r.enter += 1;
                p.r.pointer = (surface_x, surface_y);
            }
            wl_pointer::Event::Leave { .. } => p.r.leave += 1,
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                p.r.motion_events += 1;
                p.r.pointer = (surface_x, surface_y);
            }
            _ => return,
        }
        p.changed = true;
    }
}

impl Dispatch<ZwpRelativePointerV1, ()> for Probe {
    fn event(p: &mut Self, _: &ZwpRelativePointerV1, e: zwp_relative_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, dx_unaccel, dy_unaccel, .. } = e {
            p.r.rel.0 += dx;
            p.r.rel.1 += dy;
            p.r.rel_unaccel.0 += dx_unaccel;
            p.r.rel_unaccel.1 += dy_unaccel;
            p.r.rel_events += 1;
            p.changed = true;
        }
    }
}

impl Dispatch<ZwpLockedPointerV1, ()> for Probe {
    fn event(p: &mut Self, _: &ZwpLockedPointerV1, e: zwp_locked_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            zwp_locked_pointer_v1::Event::Locked => {
                p.r.locked = true;
                p.r.lock_events += 1;
            }
            zwp_locked_pointer_v1::Event::Unlocked => {
                p.r.locked = false;
                p.r.unlock_events += 1;
            }
            _ => return,
        }
        p.changed = true;
    }
}

impl Dispatch<ZwpConfinedPointerV1, ()> for Probe {
    fn event(p: &mut Self, _: &ZwpConfinedPointerV1, e: zwp_confined_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            zwp_confined_pointer_v1::Event::Confined => {
                p.r.confined = true;
                p.r.confine_events += 1;
            }
            zwp_confined_pointer_v1::Event::Unconfined => {
                p.r.confined = false;
                p.r.unconfine_events += 1;
            }
            _ => return,
        }
        p.changed = true;
    }
}
