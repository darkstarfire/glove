//! A imagem do vídeo dentro da janela do Vídeo (como o IINA): o mpv roda dentro do app,
//! pela libmpv, e desenha cada quadro pela placa de vídeo (a API de desenho OpenGL da
//! libmpv) numa `wl_subsurface` embaixo da janela; a janela abre um buraco transparente
//! onde a imagem aparece e desenha os controles por cima. O desenho roda numa linha de
//! execução só dele, com o contexto EGL dele: a janela não espera pelos quadros, nem os
//! quadros por ela.
//!
//! A libmpv, o EGL e o wayland-egl são abertos na hora (sem dependência na compilação):
//! sem eles, o Vídeo usa o mpv de fora, numa janela dele (`videohud` no compositor).
//! O app fala com este mpv pelo mesmo soquete JSON (`input-ipc-server`).

use glove_ui::wayland_client::{
    self as wl,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry, wl_subcompositor::WlSubcompositor, wl_subsurface::WlSubsurface, wl_surface::WlSurface},
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
};
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use wayland_protocols::wp::content_type::v1::client::{wp_content_type_manager_v1::WpContentTypeManagerV1, wp_content_type_v1::{self, WpContentTypeV1}};
use wayland_protocols::wp::idle_inhibit::zv1::client::{zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

/// A biblioteca do mpv (o pacote libmpv2).
const LIBMPV: &str = "libmpv.so.2";

/// Há a libmpv para pôr a imagem dentro da janela?
pub fn available() -> bool {
    std::env::var_os("GLOVE_VIDEO_EXTERNAL").is_none() && unsafe { Library::new(LIBMPV) }.is_ok()
}

#[derive(Clone, Copy)]
struct Ptr(*mut c_void);
unsafe impl Send for Ptr {}
unsafe impl Sync for Ptr {}

#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    reply: u64,
    data: *mut c_void,
}

#[repr(C)]
struct GlInit {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    ctx: *mut c_void,
}

#[repr(C)]
struct Fbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

const P_API_TYPE: c_int = 1;
const P_OPENGL_INIT: c_int = 2;
const P_OPENGL_FBO: c_int = 3;
const P_FLIP_Y: c_int = 4;
const P_WL_DISPLAY: c_int = 9;
const EVENT_SHUTDOWN: c_int = 1;
const UPDATE_FRAME: u64 = 1;

macro_rules! fns {
    ($name:ident { $($f:ident = $sym:literal : fn($($a:ty),*) $(-> $r:ty)?;)* }) => {
        struct $name { $($f: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        impl $name {
            /// # Safety
            /// The library has to be the one with these functions.
            unsafe fn load(lib: &Library) -> Option<Self> {
                Some(Self { $($f: unsafe { *lib.get::<unsafe extern "C" fn($($a),*) $(-> $r)?>($sym.as_bytes()).ok()? },)* })
            }
        }
    };
}

fns!(MpvFns {
    create = "mpv_create\0": fn() -> *mut c_void;
    initialize = "mpv_initialize\0": fn(*mut c_void) -> c_int;
    set_option_string = "mpv_set_option_string\0": fn(*mut c_void, *const c_char, *const c_char) -> c_int;
    command = "mpv_command\0": fn(*mut c_void, *const *const c_char) -> c_int;
    wait_event = "mpv_wait_event\0": fn(*mut c_void, f64) -> *const Event;
    wakeup = "mpv_wakeup\0": fn(*mut c_void);
    terminate_destroy = "mpv_terminate_destroy\0": fn(*mut c_void);
    rc_create = "mpv_render_context_create\0": fn(*mut *mut c_void, *mut c_void, *const Param) -> c_int;
    rc_set_update_callback = "mpv_render_context_set_update_callback\0": fn(*mut c_void, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
    rc_update = "mpv_render_context_update\0": fn(*mut c_void) -> u64;
    rc_render = "mpv_render_context_render\0": fn(*mut c_void, *const Param) -> c_int;
    rc_report_swap = "mpv_render_context_report_swap\0": fn(*mut c_void);
    rc_free = "mpv_render_context_free\0": fn(*mut c_void);
});

struct Mpv {
    _lib: Library,
    f: MpvFns,
    h: Ptr,
}

impl Mpv {
    fn command(&self, args: &[&str]) {
        let c: Vec<CString> = args.iter().filter_map(|a| CString::new(*a).ok()).collect();
        let mut p: Vec<*const c_char> = c.iter().map(|s| s.as_ptr()).collect();
        p.push(std::ptr::null());
        unsafe { (self.f.command)(self.h.0, p.as_ptr()) };
    }
}

type EglDisplay = *mut c_void;

fns!(EglFns {
    get_proc_address = "eglGetProcAddress\0": fn(*const c_char) -> *mut c_void;
    get_display = "eglGetDisplay\0": fn(*mut c_void) -> EglDisplay;
    initialize = "eglInitialize\0": fn(EglDisplay, *mut i32, *mut i32) -> u32;
    bind_api = "eglBindAPI\0": fn(u32) -> u32;
    choose_config = "eglChooseConfig\0": fn(EglDisplay, *const i32, *mut *mut c_void, i32, *mut i32) -> u32;
    get_config_attrib = "eglGetConfigAttrib\0": fn(EglDisplay, *mut c_void, i32, *mut i32) -> u32;
    create_context = "eglCreateContext\0": fn(EglDisplay, *mut c_void, *mut c_void, *const i32) -> *mut c_void;
    destroy_context = "eglDestroyContext\0": fn(EglDisplay, *mut c_void) -> u32;
    create_window_surface = "eglCreateWindowSurface\0": fn(EglDisplay, *mut c_void, *mut c_void, *const isize) -> *mut c_void;
    destroy_surface = "eglDestroySurface\0": fn(EglDisplay, *mut c_void) -> u32;
    make_current = "eglMakeCurrent\0": fn(EglDisplay, *mut c_void, *mut c_void, *mut c_void) -> u32;
    swap_buffers = "eglSwapBuffers\0": fn(EglDisplay, *mut c_void) -> u32;
    swap_interval = "eglSwapInterval\0": fn(EglDisplay, i32) -> u32;
    query_string = "eglQueryString\0": fn(EglDisplay, i32) -> *const c_char;
});

fns!(WlEglFns {
    window_create = "wl_egl_window_create\0": fn(*mut c_void, i32, i32) -> *mut c_void;
    window_resize = "wl_egl_window_resize\0": fn(*mut c_void, i32, i32, i32, i32);
    window_destroy = "wl_egl_window_destroy\0": fn(*mut c_void);
});

const EGL_NONE: i32 = 0x3038;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_ALPHA_SIZE: i32 = 0x3021;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_WINDOW_BIT: i32 = 0x0004;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_OPENGL_BIT: i32 = 0x0008;
const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
const EGL_OPENGL_API: u32 = 0x30A2;
const EGL_OPENGL_ES_API: u32 = 0x30A0;
const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
const EGL_PLATFORM_WAYLAND_KHR: u32 = 0x31D8;
const EGL_VENDOR: i32 = 0x3053;

/// O que a janela pede ao desenho: o tamanho (pixels e pontos) e quando parar.
#[derive(Default)]
struct Wants {
    /// O mpv tem um quadro novo.
    update: bool,
    px: (i32, i32),
    pt: (i32, i32),
    stop: bool,
}

#[derive(Default)]
struct Signal {
    m: Mutex<Wants>,
    cv: Condvar,
}

unsafe extern "C" fn on_update(data: *mut c_void) {
    let s = unsafe { &*(data as *const Signal) };
    s.m.lock().unwrap().update = true;
    s.cv.notify_one();
}

struct Q;

impl Dispatch<WlRegistry, GlobalListContents> for Q {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
wl::delegate_noop!(Q: WlCompositor);
wl::delegate_noop!(Q: WlSubcompositor);
wl::delegate_noop!(Q: WlSubsurface);
wl::delegate_noop!(Q: WlRegion);
wl::delegate_noop!(Q: WpViewporter);
wl::delegate_noop!(Q: WpViewport);
wl::delegate_noop!(Q: ignore WlSurface);
wl::delegate_noop!(Q: ZwpIdleInhibitManagerV1);
wl::delegate_noop!(Q: WpContentTypeManagerV1);
wl::delegate_noop!(Q: WpContentTypeV1);
wl::delegate_noop!(Q: ZwpIdleInhibitorV1);

/// O mpv dentro da janela, com a imagem embaixo dela.
pub struct Embed {
    mpv: Arc<Mpv>,
    signal: Arc<Signal>,
    render: Option<std::thread::JoinHandle<()>>,
    events: Option<std::thread::JoinHandle<()>>,
    shutdown: Arc<AtomicBool>,
    /// O desenho parou sozinho (sem EGL ou sem o OpenGL da libmpv).
    broken: Arc<AtomicBool>,
    done: std::sync::mpsc::Receiver<()>,
    queue: EventQueue<Q>,
    surface: WlSurface,
    sub: WlSubsurface,
    viewport: WpViewport,
    conn: Connection,
    /// A tela acesa enquanto o vídeo toca (o mpv embutido não pede sozinho).
    idle: Option<ZwpIdleInhibitManagerV1>,
    awake: Option<ZwpIdleInhibitorV1>,
    /// A janela diz que é um vídeo (`wp_content_type_v1`): em tela cheia, o Glove pode
    /// ligar a taxa de atualização variável.
    kind: Option<WpContentTypeV1>,
}

impl Embed {
    /// O mpv dentro da janela `parent` (a superfície da janela do app), com as opções
    /// `opts` (nome, valor). `None`: sem a libmpv ou sem o que a janela precisa.
    pub fn new(conn: &Connection, parent: &WlSurface, opts: &[(String, String)]) -> Option<Self> {
        let lib = unsafe { Library::new(LIBMPV) }.ok()?;
        let f = unsafe { MpvFns::load(&lib) }?;
        let (globals, queue) = registry_queue_init::<Q>(conn).ok()?;
        let qh = queue.handle();
        let compositor: WlCompositor = globals.bind(&qh, 1..=4, ()).ok()?;
        let subc: WlSubcompositor = globals.bind(&qh, 1..=1, ()).ok()?;
        let viewporter: WpViewporter = globals.bind(&qh, 1..=1, ()).ok()?;
        let idle: Option<ZwpIdleInhibitManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
        let kind = globals.bind::<WpContentTypeManagerV1, _, _>(&qh, 1..=1, ()).ok().map(|m| {
            let k = m.get_surface_content_type(parent, &qh, ());
            k.set_content_type(wp_content_type_v1::Type::Video);
            m.destroy();
            k
        });
        let h = unsafe { (f.create)() };
        if h.is_null() {
            return None;
        }
        let set = |k: &str, v: &str| {
            if let (Ok(k), Ok(v)) = (CString::new(k), CString::new(v)) {
                unsafe { (f.set_option_string)(h, k.as_ptr(), v.as_ptr()) };
            }
        };
        set("vo", "libmpv");
        for (k, v) in opts {
            set(k, v);
        }
        if unsafe { (f.initialize)(h) } < 0 {
            unsafe { (f.terminate_destroy)(h) };
            return None;
        }
        let mpv = Arc::new(Mpv { _lib: lib, f, h: Ptr(h) });
        // A superfície da imagem: embaixo da janela, sem receber o mouse (é da janela), e
        // com os quadros dela entregues na hora (não esperam pela janela).
        let surface = compositor.create_surface(&qh, ());
        let sub = subc.get_subsurface(&surface, parent, &qh, ());
        sub.place_below(parent);
        sub.set_position(0, 0);
        sub.set_desync();
        let empty = compositor.create_region(&qh, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        let viewport = viewporter.get_viewport(&surface, &qh, ());
        let _ = conn.flush();

        let signal = Arc::new(Signal::default());
        let shutdown = Arc::new(AtomicBool::new(false));
        let broken = Arc::new(AtomicBool::new(false));
        let (tx, done) = std::sync::mpsc::channel();
        let events = {
            let (mpv, shutdown) = (mpv.clone(), shutdown.clone());
            std::thread::Builder::new()
                .name("mpv-events".into())
                .spawn(move || loop {
                    let ev = unsafe { (mpv.f.wait_event)(mpv.h.0, -1.0) };
                    let id = if ev.is_null() { EVENT_SHUTDOWN } else { unsafe { (*ev).id } };
                    if id == EVENT_SHUTDOWN || shutdown.load(Ordering::Relaxed) {
                        let _ = tx.send(());
                        break;
                    }
                })
                .ok()
        };
        let (ready_tx, ready) = std::sync::mpsc::channel();
        let render = {
            let (mpv, signal, broken) = (mpv.clone(), signal.clone(), broken.clone());
            let display = Ptr(conn.backend().display_ptr() as *mut c_void);
            let surf = Ptr(surface.id().as_ptr() as *mut c_void);
            let (viewport, conn) = (viewport.clone(), conn.clone());
            std::thread::Builder::new().name("mpv-render".into()).spawn(move || {
                if !render_loop(&mpv, &signal, display, surf, &viewport, &conn, ready_tx) {
                    broken.store(true, Ordering::Relaxed);
                }
            })
            .ok()
        };
        let me = Self { mpv, signal, render, events, shutdown, broken, done, queue, surface, sub, viewport, conn: conn.clone(), idle, awake: None, kind };
        // Sem o desenho pronto, o mpv de fora (o `Drop` desfaz tudo).
        if !ready.recv_timeout(Duration::from_secs(5)).unwrap_or(false) {
            return None;
        }
        Some(me)
    }

    /// O desenho parou sozinho: o app volta ao mpv de fora.
    pub fn broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }

    /// Um comando do mpv (como `loadfile`), na hora.
    pub fn command(&self, args: &[&str]) {
        self.mpv.command(args);
    }

    /// Tocando, a tela fica acesa (sem protetor, sem apagar): pede ao compositor pelo
    /// `zwp_idle_inhibit_manager_v1`, na superfície da imagem.
    pub fn keep_awake(&mut self, on: bool) {
        if on == self.awake.is_some() {
            return;
        }
        if on {
            if let Some(m) = &self.idle {
                self.awake = Some(m.create_inhibitor(&self.surface, &self.queue.handle(), ()));
            }
        } else if let Some(a) = self.awake.take() {
            a.destroy();
        }
        let _ = self.conn.flush();
    }

    /// A imagem do tamanho da janela: `w`×`h` pontos na escala `scale`.
    pub fn fit(&mut self, w: f32, h: f32, scale: f32) {
        let pt = (w.round() as i32, h.round() as i32);
        let px = ((w * scale).round() as i32, (h * scale).round() as i32);
        let mut m = self.signal.m.lock().unwrap();
        if m.px != px || m.pt != pt {
            m.px = px;
            m.pt = pt;
            self.signal.cv.notify_one();
        }
        drop(m);
        // Os eventos da superfície da imagem (entrar e sair da tela) não juntam.
        let _ = self.queue.dispatch_pending(&mut Q);
    }
}

impl Drop for Embed {
    fn drop(&mut self) {
        // "quit" deixa o mpv guardar a posição (continuar de onde parou).
        self.mpv.command(&["quit"]);
        if self.done.recv_timeout(Duration::from_secs(3)).is_err() {
            self.shutdown.store(true, Ordering::Relaxed);
            unsafe { (self.mpv.f.wakeup)(self.mpv.h.0) };
        }
        if let Some(t) = self.events.take() {
            let _ = t.join();
        }
        {
            let mut m = self.signal.m.lock().unwrap();
            m.stop = true;
            self.signal.cv.notify_one();
        }
        if let Some(t) = self.render.take() {
            let _ = t.join();
        }
        unsafe { (self.mpv.f.terminate_destroy)(self.mpv.h.0) };
        if let Some(a) = self.awake.take() {
            a.destroy();
        }
        if let Some(k) = self.kind.take() {
            k.destroy();
        }
        self.viewport.destroy();
        self.sub.destroy();
        self.surface.destroy();
        let _ = self.conn.flush();
    }
}

/// O EGL do desenho: a tela, o contexto (OpenGL, ou OpenGL ES sem ele) e a configuração.
struct Gl {
    _libs: (Library, Library),
    egl: EglFns,
    wl: WlEglFns,
    dpy: EglDisplay,
    cfg: *mut c_void,
    ctx: *mut c_void,
    nvidia: bool,
}

static GET_PROC: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

unsafe extern "C" fn get_proc(_: *mut c_void, name: *const c_char) -> *mut c_void {
    match GET_PROC.get() {
        Some(f) => {
            let f: unsafe extern "C" fn(*const c_char) -> *mut c_void = unsafe { std::mem::transmute(*f) };
            unsafe { f(name) }
        }
        None => std::ptr::null_mut(),
    }
}

impl Gl {
    unsafe fn open(display: *mut c_void) -> Option<Self> {
        unsafe {
            let le = Library::new("libEGL.so.1").ok()?;
            let lw = Library::new("libwayland-egl.so.1").ok()?;
            let egl = EglFns::load(&le)?;
            let wl = WlEglFns::load(&lw)?;
            let _ = GET_PROC.set(egl.get_proc_address as usize);
            type GetPlatform = unsafe extern "C" fn(u32, *mut c_void, *const isize) -> EglDisplay;
            let gp = (egl.get_proc_address)(c"eglGetPlatformDisplay".as_ptr());
            let gp = if gp.is_null() { (egl.get_proc_address)(c"eglGetPlatformDisplayEXT".as_ptr()) } else { gp };
            let dpy = if gp.is_null() { (egl.get_display)(display) } else { std::mem::transmute::<*mut c_void, GetPlatform>(gp)(EGL_PLATFORM_WAYLAND_KHR, display, std::ptr::null()) };
            if dpy.is_null() || (egl.initialize)(dpy, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return None;
            }
            // O OpenGL de mesa primeiro (o do mpv; a placa decodifica direto para ele), o ES
            // sem ele.
            for (api, bit, attrs) in [(EGL_OPENGL_API, EGL_OPENGL_BIT, vec![EGL_NONE]), (EGL_OPENGL_ES_API, EGL_OPENGL_ES2_BIT, vec![EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE]), (EGL_OPENGL_ES_API, EGL_OPENGL_ES2_BIT, vec![EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE])] {
                if (egl.bind_api)(api) == 0 {
                    continue;
                }
                let want = [EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, bit, EGL_NONE];
                let mut cfgs = [std::ptr::null_mut(); 64];
                let mut n = 0;
                if (egl.choose_config)(dpy, want.as_ptr(), cfgs.as_mut_ptr(), 64, &mut n) == 0 || n < 1 {
                    continue;
                }
                // Sem alfa: a imagem é opaca (o Glove não precisa misturar o que há embaixo).
                let cfg = cfgs[..n as usize]
                    .iter()
                    .copied()
                    .find(|c| {
                        let mut a = 0;
                        (egl.get_config_attrib)(dpy, *c, EGL_ALPHA_SIZE, &mut a) != 0 && a == 0
                    })
                    .unwrap_or(cfgs[0]);
                let ctx = (egl.create_context)(dpy, cfg, std::ptr::null_mut(), attrs.as_ptr());
                if ctx.is_null() {
                    continue;
                }
                let vendor = (egl.query_string)(dpy, EGL_VENDOR);
                let nvidia = !vendor.is_null() && std::ffi::CStr::from_ptr(vendor).to_string_lossy().to_ascii_lowercase().contains("nvidia");
                return Some(Self { _libs: (le, lw), egl, wl, dpy, cfg, ctx, nvidia });
            }
            None
        }
    }
}

/// O desenho: espera um quadro novo do mpv ou um tamanho novo da janela, desenha e entrega.
/// `false`: parou sem que pedissem (sem EGL, sem a janela EGL ou sem o OpenGL da libmpv).
/// `ready` recebe se o desenho ficou pronto: o mpv só pode abrir um vídeo depois disso
/// (aberto antes, ele toca só o som).
fn render_loop(mpv: &Mpv, signal: &Arc<Signal>, display: Ptr, surface: Ptr, viewport: &WpViewport, conn: &Connection, ready: std::sync::mpsc::Sender<bool>) -> bool {
    let debug = std::env::var_os("GLOVE_VIDEO_DEBUG").is_some();
    let Some(gl) = (unsafe { Gl::open(display.0) }) else {
        eprintln!("glove-video: sem EGL para a imagem");
        let _ = ready.send(false);
        return false;
    };
    // A janela EGL nasce com um pixel (ainda sem quadro), para o contexto do mpv já existir.
    let mut cur = (1, 1);
    let mut win = unsafe { (gl.wl.window_create)(surface.0, 1, 1) };
    let mut surf = if win.is_null() { std::ptr::null_mut() } else { unsafe { (gl.egl.create_window_surface)(gl.dpy, gl.cfg, win, std::ptr::null()) } };
    let mut rc: *mut c_void = std::ptr::null_mut();
    let started = !surf.is_null()
        && unsafe { (gl.egl.make_current)(gl.dpy, surf, surf, gl.ctx) } != 0
        && {
            // Sem esperar pelo Glove: o mpv já entrega cada quadro na hora dele.
            unsafe { (gl.egl.swap_interval)(gl.dpy, 0) };
            let mut init = GlInit { get_proc_address: get_proc, ctx: std::ptr::null_mut() };
            let api = c"opengl";
            let params = [
                Param { kind: P_API_TYPE, data: api.as_ptr() as *mut c_void },
                Param { kind: P_OPENGL_INIT, data: &mut init as *mut GlInit as *mut c_void },
                Param { kind: P_WL_DISPLAY, data: display.0 },
                Param { kind: 0, data: std::ptr::null_mut() },
            ];
            unsafe { (mpv.f.rc_create)(&mut rc, mpv.h.0, params.as_ptr()) >= 0 }
        };
    let mut ok = false;
    if started {
        unsafe { (mpv.f.rc_set_update_callback)(rc, Some(on_update), Arc::as_ptr(signal) as *mut c_void) };
    } else {
        eprintln!("glove-video: a libmpv não desenhou pelo OpenGL");
        rc = std::ptr::null_mut();
    }
    let _ = ready.send(started);
    let mut frames = 0u64;
    let mut shown = false;
    loop {
        if !started {
            break;
        }
        let (px, pt) = {
            let mut m = signal.m.lock().unwrap();
            while !m.stop && !m.update && (m.px == cur || m.px.0 < 1 || m.px.1 < 1) {
                m = signal.cv.wait(m).unwrap();
            }
            if m.stop {
                ok = true;
                break;
            }
            m.update = false;
            (m.px, m.pt)
        };
        let mut resized = false;
        if px != cur && px.0 > 0 && px.1 > 0 {
            unsafe {
                if gl.nvidia {
                    // NVIDIA: depois de mudar o tamanho do wl_egl_window, ele ainda entrega
                    // um quadro do tamanho antigo; uma janela EGL nova não tem isso.
                    (gl.egl.make_current)(gl.dpy, std::ptr::null_mut(), std::ptr::null_mut(), gl.ctx);
                    (gl.egl.destroy_surface)(gl.dpy, surf);
                    (gl.wl.window_destroy)(win);
                    win = (gl.wl.window_create)(surface.0, px.0, px.1);
                    surf = if win.is_null() { std::ptr::null_mut() } else { (gl.egl.create_window_surface)(gl.dpy, gl.cfg, win, std::ptr::null()) };
                    if surf.is_null() || (gl.egl.make_current)(gl.dpy, surf, surf, gl.ctx) == 0 {
                        eprintln!("glove-video: a janela EGL da imagem não abriu");
                        break;
                    }
                    (gl.egl.swap_interval)(gl.dpy, 0);
                } else {
                    (gl.wl.window_resize)(win, px.0, px.1, 0, 0);
                }
            }
            viewport.set_destination(pt.0.max(1), pt.1.max(1));
            cur = px;
            resized = true;
            shown = true;
        }
        let flags = unsafe { (mpv.f.rc_update)(rc) };
        if shown && (flags & UPDATE_FRAME != 0 || resized) {
            let mut fbo = Fbo { fbo: 0, w: cur.0, h: cur.1, internal_format: 0 };
            let mut flip: c_int = 1;
            let params = [
                Param { kind: P_OPENGL_FBO, data: &mut fbo as *mut Fbo as *mut c_void },
                Param { kind: P_FLIP_Y, data: &mut flip as *mut c_int as *mut c_void },
                Param { kind: 0, data: std::ptr::null_mut() },
            ];
            frames += 1;
            if debug && frames % 60 == 1 {
                eprintln!("glove-video: quadro {frames} em {cur:?} ({pt:?} pontos)");
            }
            unsafe {
                (mpv.f.rc_render)(rc, params.as_ptr());
                (gl.egl.swap_buffers)(gl.dpy, surf);
                (mpv.f.rc_report_swap)(rc);
            }
            let _ = conn.flush();
        }
    }
    unsafe {
        if !rc.is_null() {
            (mpv.f.rc_free)(rc);
        }
        (gl.egl.make_current)(gl.dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        if !surf.is_null() {
            (gl.egl.destroy_surface)(gl.dpy, surf);
        }
        if !win.is_null() {
            (gl.wl.window_destroy)(win);
        }
        (gl.egl.destroy_context)(gl.dpy, gl.ctx);
    }
    ok
}
