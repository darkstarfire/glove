//! Glove: ambiente gráfico leve com visual da era "gel".

mod reap;
mod xfoco;
mod winicon;
mod partidas;
mod registro;
mod prof;
mod grabs;
mod gpuchrome;
mod handlers;
mod input;
mod frametime;
mod gamemode;
mod scanout;
mod syncobj;
mod tearing;
mod thinkpad;
mod vrr;
mod inhibit;
mod pilha;
mod pointer_lock;
mod appmenu;
mod dashboard;
mod desk;
mod dockmenu;
mod ending;
mod expose;
mod avisos;
mod bandeja;
mod camera;
mod cantos;
mod clipboard;
mod clipstore;
mod tile;
mod geoanim;
mod closeanim;
mod fundo;
mod gestos;
mod dmabuf;
mod grade;
mod papel;
mod mesas;
mod lock;
mod extras;
mod controle;
mod forcequit;
mod menus;
mod minimize;
mod recent;
mod render;
mod shell;
mod shot_thumb;
mod nearby;
mod search;
mod region;
mod gravar;
#[cfg(target_os = "linux")]
mod screencast;
mod nv12;
mod saver;
mod startup;
mod stickies;
mod state;
mod switcher;
mod telas;
mod udev;
mod videohud;
// Only the ScreenCast portal (Linux) asks for one.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod far_arrow;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod far_desk;
#[cfg(target_os = "linux")]
mod far_leave;
#[cfg(target_os = "linux")]
mod far_slide;
#[cfg(target_os = "linux")]
mod far_view;
mod virtual_head;
mod winit;

use std::time::Duration;

use smithay::{
    backend::{renderer::{damage::OutputDamageTracker, gles::GlesRenderer}, winit::WinitGraphicsBackend},
    output::Output,
    utils::IsAlive,
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        wayland_server::{Display, DisplayHandle},
    },
};

pub use state::Glove;

pub struct CalloopData {
    pub state: Glove,
    pub display_handle: DisplayHandle,
    pub backend: Backend,
}

/// Onde o Glove desenha: numa janela dentro de outro desktop, ou direto na tela.
/// The settings changed on disk: apply them. A new theme fades in over a picture of the
/// screen in the old one (open apps redraw in the new theme behind it).
fn reload_config(data: &mut CalloopData) {
    if data.state.theme_will_change() {
        let renderer = render::backend_renderer(&mut data.backend);
        render::start_theme_fade(&mut data.state, renderer);
    }
    if data.state.reload_config() {
        udev::config_changed(data);
    }
}

pub enum Backend {
    Winit(WinitBackend),
    Drm(Box<udev::Drm>),
}

pub struct WinitBackend {
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    pub output: Output,
    pub damage_tracker: OutputDamageTracker,
}

/// Sessão própria (direto na tela) ou janela dentro do desktop atual.
fn want_drm() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--window" || a == "--winit") {
        return false;
    }
    if args.iter().any(|a| a == "--session" || a == "--drm") {
        return true;
    }
    match std::env::var("GLOVE_BACKEND").as_deref() {
        Ok("drm") => true,
        Ok("winit") => false,
        // Sem outro desktop por baixo: é a sessão própria.
        _ => std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none(),
    }
}

/// Segundos até a virada do próximo minuto (para o relógio).
fn secs_to_next_minute() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    60 - (now % 60)
}

/// Contador das alocações feitas pelo Rust (compilação de medição: `--features memstats`).
#[cfg(feature = "memstats")]
pub mod memstats {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering};
    pub static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);
    pub struct Counting;
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            let p = unsafe { System.alloc(l) };
            if !p.is_null() {
                let n = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
                PEAK.fetch_max(n, Ordering::Relaxed);
            }
            p
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) };
            LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            let q = unsafe { System.realloc(p, l, n) };
            if !q.is_null() {
                LIVE.fetch_sub(l.size(), Ordering::Relaxed);
                let v = LIVE.fetch_add(n, Ordering::Relaxed) + n;
                PEAK.fetch_max(v, Ordering::Relaxed);
            }
            q
        }
    }
    #[global_allocator]
    static A: Counting = Counting;
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The session log (glove-session): before anything else, a process of its own.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--log") {
        return registro::run(&args[2..]);
    }
    if let Ok(filter) = tracing_subscriber::EnvFilter::try_from_default_env() {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    } else {
        tracing_subscriber::fmt().with_env_filter("glove=info,smithay=warn").init();
    }

    glove_config::tune_memory();
    gpuchrome::apply(glove_config::Config::load().appearance.cpu_drawing);

    if std::env::args().any(|a| a == "--displays") {
        return udev::probe(&glove_config::Config::load());
    }


    // Tela de login (greetd): quiosque, com a configuração do sistema.
    let greeter = std::env::args().any(|a| a == "--greeter");
    if greeter {
        // Seguro: ainda não há outras threads.
        unsafe { std::env::set_var("GLOVE_CONFIG_DIR", std::env::var_os("GLOVE_CONFIG_DIR").unwrap_or_else(|| "/etc/glove/login".into())) };
    }

    let mut event_loop: EventLoop<CalloopData> = EventLoop::try_new()?;
    let display: Display<Glove> = Display::new()?;
    let display_handle = display.handle();
    let mut state = Glove::new(&mut event_loop, display);

    let backend = if want_drm() {
        // The lid is Glove's from the start (before the first screens are lit): logind does
        // not suspend on its own while the screens change hands at login.
        let (hold, closed) = lock::take_lid();
        state.lid_hold = hold;
        state.lid_closed = closed;
        Backend::Drm(udev::init(&mut event_loop, &mut state, &display_handle)?)
    } else {
        let (backend, output) = winit::init(&mut event_loop, &mut state, &display_handle)?;
        let damage_tracker = OutputDamageTracker::from_output(&output);
        state.write_outputs_info_nested(&output);
        Backend::Winit(WinitBackend { backend, output, damage_tracker })
    };
    // Os apps abertos pela sessão falam com este compositor.
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", &state.socket_name);
    }

    tracing::info!("Glove rodando em WAYLAND_DISPLAY={}", state.socket_name.to_string_lossy());
    if !greeter && matches!(backend, Backend::Drm(_)) {
        state::export_session_env(&state.socket_name, None);
    }
    // The apps from outside Glove with the look of the chosen visual.
    if !greeter {
        state.apply_app_theme();
    }
    // Visualizador, Editor, Vídeo… em "Abrir com" (fora da tela de login).
    if !greeter {
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            glove_config::register_file_apps(&dir);
        }
    }
    // Apps X11 (Xwayland), se instalado e ligado na configuração.
    state.start_xwayland();

    state.refresh_extras();
    // A central de controle já abre sabendo do Bluetooth e do nome da rede (lidos à parte).
    if !greeter {
        state.refresh_control();
    }
    state.start_idle_timer();
    // Bloqueio antes de qualquer repouso ou hibernação do sistema. Dentro de outro desktop
    // quem bloqueia é ele (só liga ali para os testes, com o modo de depuração).
    if !greeter && (!state.nested || std::env::var_os("GLOVE_DEBUG_CTL").is_some()) {
        state.watch_sleep();
    }
    // Avisos dos apps (notify-send e cia.).
    if !greeter {
        state.start_avisos();
        // A bandeja de ícones (Telegram, Discord, Steam…) na barra de menu.
        state.start_bandeja();
        // The photo of ~/.face for the login screen too (it cannot read a closed home).
        if !state.nested {
            std::thread::spawn(lock::share_photo);
            // FreeBSD: the USB drives already plugged in mount for this person now (the
            // ones plugged in later, by devd).
            if cfg!(target_os = "freebsd") {
                std::thread::spawn(|| {
                    if let Err(e) = glove_config::discos::bsd_media(&["scan"]) {
                        tracing::warn!("pendrives: {e}");
                    }
                });
            }
        }
        // Cópias de Segurança: confere de hora em hora (o app sai na hora se estiver
        // desligado, sem disco ou com uma cópia recente). A primeira, 10 min depois de entrar.
        event_loop.handle().insert_source(Timer::from_duration(Duration::from_secs(600)), |_, _, data| {
            data.state.spawn("glove-backup --auto");
            TimeoutAction::ToDuration(Duration::from_secs(3600))
        }).ok();
    }
    // A grade de apps: os apps instalados lidos numa thread, para a primeira abertura.
    state.grade_preload();
    // Mesa: confere a cada segundo os discos montados (lê /proc/mounts) e se a
    // pasta Mesa mudou (só a data dela; a pasta só é relida quando muda).
    state.refresh_desk_items();
    // Os documentos recentes do menu da luva: lidos numa thread (o menu não espera por um
    // disco de rede ou dormindo); a batida só confere se o xbel mudou.
    state.recent.refresh_documents(false);
    event_loop.handle().insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, data| {
        data.state.refresh_desk_items();
        data.state.recent.refresh_documents(false);
        TimeoutAction::ToDuration(Duration::from_secs(1))
    })?;

    // Relógio: acorda só uma vez por minuto.
    event_loop
        .handle()
        .insert_source(Timer::from_duration(Duration::from_secs(secs_to_next_minute())), |_, _, data| {
            data.state.dirty = true;
            // Bateria, volume e Wi-Fi mudam devagar (ou por fora): relidos uma vez por minuto.
            let left = secs_to_next_minute();
            if left >= 59 || data.state.config.clock.analog || !(data.state.config.clock.seconds || data.state.config.clock.blink) {
                data.state.refresh_extras();
            }
            // Com segundos ou dois-pontos piscando, o relógio acorda a cada segundo.
            let c = &data.state.config.clock;
            let every_second = c.show && !c.analog && (c.seconds || c.blink);
            TimeoutAction::ToDuration(Duration::from_secs(if every_second { 1 } else { left }))
        })?;

    // Modo de depuração (GLOVE_DEBUG_CTL=1): lê comandos de $XDG_RUNTIME_DIR/glove-ctl.
    // Comandos: "shot CAMINHO", "move X Y", "click", "down", "up". Desligado por padrão.
    if std::env::var_os("GLOVE_DEBUG_CTL").is_some() {
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
            let ctl = std::path::PathBuf::from(dir).join("glove-ctl");
            event_loop.handle().insert_source(Timer::from_duration(Duration::from_millis(100)), move |_, _, data| {
                if let Ok(text) = std::fs::read_to_string(&ctl) {
                    let _ = std::fs::remove_file(&ctl);
                    for line in text.lines() {
                        data.state.debug_command(line.trim());
                    }
                }
                TimeoutAction::ToDuration(Duration::from_millis(100))
            })?;
        }
    }

    // Recarrega a configuração quando as Preferências salvam (inotify: zero CPU parado).
    if let Some(fd) = glove_config::watch_fd() {
        event_loop.handle().insert_source(
            smithay::reexports::calloop::generic::Generic::new(fd, smithay::reexports::calloop::Interest::READ, smithay::reexports::calloop::Mode::Level),
            |_, fd, data| {
                if glove_config::drain_watch(fd) {
                    reload_config(data);
                }
                Ok(smithay::reexports::calloop::PostAction::Continue)
            },
        )?;
    } else {
        // Sem o inotify (o limite de vigias do sistema cheio, por exemplo): confere a data
        // do arquivo a cada 250 ms (os apps esperam a mudança ter 300 ms: a foto do
        // tema antigo para o esmaecimento sai antes de eles trocarem).
        tracing::warn!("configuração: sem o inotify; conferindo o arquivo a cada 250 ms");
        let mtime = || std::fs::metadata(glove_config::path()).and_then(|m| m.modified()).ok();
        let mut last = mtime();
        event_loop.handle().insert_source(Timer::from_duration(Duration::from_millis(250)), move |_, _, data| {
            let now = mtime();
            if now != last {
                last = now;
                reload_config(data);
            }
            TimeoutAction::ToDuration(Duration::from_millis(250))
        })?;
    }
    camera::watch(&event_loop.handle());
    state.camera_settings_changed();
    state.apply_keyboard();
    // The clipboard history kept between sessions, for who chose that.
    if !state.greeter {
        state.clip_apply_prefs();
    }
    // Num Lock as the person left it in Keyboard (off unless chosen).
    if state.config.keyboard.num_lock {
        state.set_num_lock(true);
    }

    // Menus dos apps na barra global.
    if let Some(path) = menus::socket_path(&state.socket_name) {
        match menus::listen(&event_loop.handle(), &path) {
            Ok(()) => state.menu_socket = Some(path),
            Err(e) => tracing::warn!("socket de menus: {e}"),
        }
    }

    // The screen for the portal that shares it (not at the login).
    #[cfg(target_os = "linux")]
    if !greeter {
        if let Some(path) = screencast::socket_path(&state.socket_name) {
            if let Err(e) = screencast::listen(&event_loop.handle(), &path) {
                tracing::warn!("socket de compartilhar a tela: {e}");
            }
        }
    }

    // The input for the computers around this one (not at the login).
    if !greeter
        && let Some(path) = nearby::socket_path(&state.socket_name)
        && let Err(e) = nearby::listen(&event_loop.handle(), &path)
    {
        tracing::warn!("socket dos aparelhos por perto: {e}");
    }

    // Itens de início (-c): abrem no último passo do painel "Iniciando sessão".
    let mut args = std::env::args().skip(1);
    let mut commands = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "-c" || arg == "--command" {
            if let Some(cmd) = args.next() {
                commands.push(cmd);
            }
        }
    }
    if greeter {
        // Só o app de login (ou o comando dado), e o Glove termina junto com ele.
        state.greeter = true;
        let cmd = commands.first().cloned().unwrap_or_else(|| "glove-login".into());
        state.greeter_child = state.spawn_child(&cmd);
        if state.greeter_child.is_none() {
            tracing::error!("modo login: não consegui abrir '{cmd}'");
            return Ok(());
        }
    } else {
        state.start_session_panel(commands);
    }

    let mut data = CalloopData { state, display_handle, backend };
    if matches!(data.backend, Backend::Drm(_)) {
        udev::render_drm(&mut data);
    }

    event_loop.run(None, &mut data, |data| {
        // Recolhe apps que terminaram (sem zumbis). Não usamos SIGCHLD = SIG_IGN:
        // ele impede esperar por comandos (wpctl, systemctl) e passaria para os apps.
        // Only the programs Glove let go (`reap`): the ones it waits for, it takes back itself.
        let mut ended = Vec::new();
        reap::reap(|pid, status| ended.push((pid, status)));
        for (pid, status) in ended {
            // O alerta "permitir todas as teclas": a resposta é o código de saída.
            data.state.key_alert_done(pid, status);
            // Tela de login: o app de login terminou (sessão iniciada ou erro).
            if data.state.greeter_child == Some(pid) {
                tracing::info!("app de login terminou");
                data.state.loop_signal.stop();
            }
        }
        virtual_head::settle(data);
        data.state.space.refresh();
        data.state.popups.cleanup();
        data.state.end_popup_grab();
        data.state.minimized.retain(|(w, _)| w.alive());
        data.state.hidden.retain(|(w, _)| w.alive());
        data.state.mesas.away.retain(|(w, _, _)| w.alive());
        let _ = data.display_handle.flush_clients();
        // Só redesenha quando algo mudou: sem trabalho, sem CPU.
        if let Some(vt) = data.state.vt_request.take() {
            if let Backend::Drm(drm) = &mut data.backend {
                use smithay::backend::session::Session;
                if let Err(e) = drm.session.change_vt(vt) {
                    tracing::warn!("troca para o console {vt}: {e}");
                }
            }
        }
        if data.state.dirty {
            match &mut data.backend {
                Backend::Winit(w) => w.backend.window().request_redraw(),
                Backend::Drm(_) => udev::render_drm(data),
            }
        }
    })?;

    Ok(())
}
