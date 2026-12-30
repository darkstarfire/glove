use glove_config::tr;
use std::{ffi::OsString, sync::Arc};

use glove_paint::{Fonts, Theme, Variant};
use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{Seat, SeatState},
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, LoopHandle, LoopSignal, Mode, PostAction},
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
            Display, DisplayHandle,
        },
    },
    utils::{Logical, Point, Rectangle},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        fractional_scale::FractionalScaleManagerState,
        viewporter::ViewporterState,
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::{decoration::XdgDecorationState, XdgShellState},
        shm::ShmState,
        socket::ListeningSocketSource,
    },
};

use glove_config::Config;

use crate::{input::Binding, shell::Chrome, CalloopData};

/// A badge in the corner of a minimized window: the window, where it goes, its size now
/// (logical) and the picture.
pub type BadgePlace = (Window, (i32, i32), f32, std::rc::Rc<crate::shell::Tex>);

pub struct Glove {
    pub start_time: std::time::Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,
    pub space: Space<Window>,
    pub loop_signal: LoopSignal,
    pub loop_handle: LoopHandle<'static, CalloopData>,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_decoration_state: XdgDecorationState,
    /// As bordas pedidas pelo protocolo da KDE (o GTK 3 e o GTK 4 usam este): o Glove
    /// desenha as dele.
    pub kde_decoration_state: smithay::wayland::shell::kde::decoration::KdeDecorationState,
    pub fractional_scale_state: FractionalScaleManagerState,
    pub viewporter_state: ViewporterState,
    /// xdg-activation: the browser brings its window to the front when it gets a link.
    pub activation_state: smithay::wayland::xdg_activation::XdgActivationState,
    /// linux-dmabuf (anunciado pelo backend, que sabe qual é a placa).
    pub dmabuf_state: smithay::wayland::dmabuf::DmabufState,
    /// The mouse of the games (`pointer_lock`).
    pub pointer_lock: crate::pointer_lock::PointerLock,
    /// The keyboard of the games and the screen kept awake (`inhibit`).
    pub inhibit: crate::inhibit::Inhibit,
    /// The frame barriers of fifo and commit-timing when no frame comes (`frametime`).
    pub frame_pump: crate::frametime::Pump,
    pub dmabuf_global: Option<smithay::wayland::dmabuf::DmabufGlobal>,
    /// Sincronia explícita (só no DRM, com uma placa que a tenha).
    pub syncobj: Option<smithay::wayland::drm_syncobj::DrmSyncobjState>,
    /// Apps que já pediram rasgos (o log diz uma vez que segue com vsync).
    pub tearing_told: std::collections::HashSet<String>,
    /// O jogo em tela cheia na frente (modo jogo), se algum.
    pub game_mode: Option<crate::gamemode::GameMode>,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Glove>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,
    /// Grab do popup aberto (lista suspensa, menu de app): clicar fora fecha e o
    /// teclado vai para ele. Guardado para devolver o foco à janela assim que o app
    /// fecha o popup (sem esperar o próximo movimento do mouse).
    pub popup_grab: Option<smithay::desktop::PopupGrab<Glove>>,
    pub seat: Seat<Self>,

    pub config: Config,
    /// Atalhos já interpretados a partir da configuração.
    pub bindings: Vec<Binding>,
    pub theme: Theme,
    /// O tema das telas da sessão (abertura, bloqueio, saída): Preferências ▸ Telas do
    /// Sistema (ou a aparência, com "em todo o sistema").
    pub screen_theme: Theme,
    /// Muda a cada troca de tema, invalidando os caches de desenho.
    pub theme_gen: u64,
    pub fonts: Fonts,
    pub chrome: Chrome,

    /// Janelas minimizadas e onde estavam.
    pub minimized: Vec<(Window, Point<i32, Logical>)>,
    /// Janelas escondidas por "Ocultar" (não aparecem no Dock) e onde estavam.
    pub hidden: Vec<(Window, Point<i32, Logical>)>,
    /// Último clique numa barra de título (para o clique duplo).
    pub title_click: Option<(Window, std::time::Instant)>,
    /// Apertou o ícone do documento no título: (arquivo, onde). Andando, vira arrastar.
    pub proxy_press: Option<(std::path::PathBuf, smithay::utils::Point<f64, smithay::utils::Logical>)>,
    /// Há algo novo para desenhar.
    pub dirty: bool,
    /// Rodando dentro de outro desktop (atalhos usam Alt em vez de Super).
    pub nested: bool,
    pub suppressed_keys: Vec<u32>,
    pub pointer_pos: Point<f64, Logical>,
    /// Apps conectados para mostrar seus menus na barra.
    pub menu_clients: Vec<crate::menus::MenuClient>,
    pub menu_seq: u64,
    pub menu_socket: Option<std::path::PathBuf>,
    /// Itens Recentes do menu principal.
    pub recent: crate::recent::Recent,
    /// Pedido de captura de tela (salva no próximo quadro).
    pub screenshot_request: Option<std::path::PathBuf>,
    /// Abrir a captura no Visualizador depois de salvar.
    pub open_after_shot: bool,
    /// The thumbnail of the last screenshot in the corner of the screen.
    pub shot_thumb: Option<crate::shot_thumb::ShotThumb>,
    /// The clipboard kept by Glove and its history.
    pub clip: crate::clipboard::Clipboard,
    /// Cursor pedido pelo app sob o ponteiro (desenhado só na sessão própria).
    pub cursor_status: smithay::input::pointer::CursorImageStatus,
    /// Ícone do que está sendo arrastado entre apps (segue o mouse).
    pub dnd_icon: Option<smithay::reexports::wayland_server::protocol::wl_surface::WlSurface>,
    /// A seta padrão, desenhada na escala atual.
    pub cursor_tex: Option<crate::shell::Tex>,
    /// Mãozinha (links) e a barra de texto, pedidas pelos apps (cursor-shape).
    /// The other cursors the apps ask for by name (hand, text, resize, copy…).
    pub named_cursors: std::collections::HashMap<glove_paint::cursors::Shape, crate::shell::Tex>,
    pub _cursor_shape: smithay::wayland::cursor_shape::CursorShapeManagerState,
    pub cursor_tex_scale: f64,
    /// Setas de redimensionar: ↔, ↕, ⤡ e ⤢ (na mesma escala da seta).
    pub resize_cursors: [Option<crate::shell::Tex>; 4],
    /// O mouse está sobre uma borda de janela que redimensiona (quais lados).
    pub resize_hover: Option<crate::grabs::ResizeEdge>,
    /// Uma janela está sendo redimensionada (quais lados).
    pub resize_active: Option<crate::grabs::ResizeEdge>,
    /// Protetor de tela na tela.
    pub saver: Option<crate::saver::ScreenSaver>,
    /// Escolhendo a área de uma captura.
    pub region: Option<crate::region::RegionSel>,
    /// Captura de área pedida: o próximo quadro congela a tela e começa a seleção.
    pub region_pending: Option<(bool, bool)>,
    /// A área escolhida agora é para gravar (e não para uma captura).
    pub region_gravar: bool,
    /// Gravação de tela em andamento (ver gravar.rs).
    pub gravacao: Option<crate::gravar::Gravacao>,
    /// The screens shared by the portal (see screencast.rs).
    #[cfg(target_os = "linux")]
    pub casts: Vec<crate::screencast::Cast>,
    /// The camera bubble of the screen recording (see camera.rs).
    pub camera: crate::camera::Bolha,
    /// O ffmpeg está subindo (a gravação ainda não começou).
    pub gravacao_iniciando: bool,
    /// Áudio escolhido no painel: (do sistema, microfone); sem ele, o dos ajustes guardados.
    pub gravacao_audio: Option<(bool, bool)>,
    /// Parts of the recording already stopped because the card's encoder failed: joined
    /// into one file when the recording stops (see gravar.rs).
    pub gravacao_trechos: Vec<std::thread::JoinHandle<glove_recorder::Encerramento>>,
    /// The quality and the start of the recording whose card failed (for the joining and
    /// the time in the menu bar of the continuation).
    pub gravacao_qualidade: glove_recorder::Quality,
    pub gravacao_inicio: Option<std::time::Instant>,
    /// Já há um tique de redesenho da barra agendado (ver gravar.rs).
    pub gravacao_tique: bool,
    /// A tela congelada durante a seleção.
    pub freeze: Option<crate::region::Frozen>,
    /// Área (lógica) da próxima captura; None = a tela inteira.
    pub screenshot_crop: Option<smithay::utils::Rectangle<i32, smithay::utils::Logical>>,
    /// Textura e programa dos efeitos do Acesso Universal.
    pub effects: std::cell::RefCell<crate::render::EffectCache>,
    /// Changing the theme: a picture of the screen as it was, fading out over the new one.
    pub theme_fade: Option<crate::render::ThemeFade>,
    /// The desk of this computer leaving its monitors, or coming back, when it is used from
    /// another one; and the pictures for that, just before it goes.
    #[cfg(target_os = "linux")]
    pub far_leave: Option<crate::far_leave::FarLeave>,
    #[cfg(target_os = "linux")]
    pub far_leave_snaps: Vec<crate::far_leave::Snap>,
    /// The desk of another computer coming to a monitor, or leaving it.
    #[cfg(target_os = "linux")]
    pub far_slide: std::cell::RefCell<Option<crate::far_slide::FarSlide>>,
    /// The monitors were checked again once the GPU drew the screen (native resolution,
    /// automatic scale): until then the session's opening panel stays.
    pub display_checked: bool,
    /// Ctrl+Alt+F1…F12 na sessão própria: trocar para esse console.
    pub vt_request: Option<i32>,
    /// Fim de sessão em andamento.
    pub ending: Option<crate::ending::Ending>,
    /// Pings aos apps (detecta quem não responde).
    pub pinger: crate::forcequit::Pinger,
    /// Painel Forçar Encerrar aberto.
    pub force_quit: Option<crate::forcequit::ForceQuit>,
    pub wait_cursor: crate::forcequit::WaitCursor,
    /// The arrow hidden while typing (it sat over the text): back on moving the mouse, a
    /// click, a scroll or a while after the last key.
    pub typing_hide: bool,
    /// The computers around this one (see nearby.rs).
    pub nearby: crate::nearby::Nearby,
    pub last_typed: std::time::Instant,
    pub typing_timer: bool,
    /// The arrow hidden over a game (game mode): gone on entering it, back while the mouse
    /// moves, gone again a while after it stops. Clicks and scrolls leave it hidden.
    pub game_cursor_hidden: bool,
    pub last_game_motion: std::time::Instant,
    pub game_cursor_timer: bool,
    /// The game being measured (game mode), for its summary (`partidas`).
    pub partida: Option<crate::partidas::Partida>,
    /// The last time the windows behind a fullscreen game were told to draw.
    pub covered_frame_last: std::time::Instant,
    /// A frame is coming for the windows behind the game (they waited for their turn).
    pub covered_timer: bool,
    /// Volume, bateria, controle de volume e aviso na tela.
    pub extras: crate::extras::Extras,
    /// Tela bloqueada (painel de senha).
    pub lock: Option<crate::lock::Lock>,
    /// Pedido ao sistema para esperar o Glove antes de suspender ou hibernar (dá tempo
    /// de bloquear e mostrar o bloqueio); soltar o descritor libera o repouso.
    pub sleep_hold: Option<zbus::zvariant::OwnedFd>,
    /// Tempo parado e tela apagada.
    pub idle: crate::lock::Idle,
    /// O clique que acendeu a tela não vai para os apps (nem o soltar dele).
    pub swallow_wake_release: bool,
    /// Painel "Iniciando sessão" (só na entrada).
    pub startup: Option<crate::startup::Startup>,
    /// Busca Rápida.
    pub search: crate::search::Search,
    /// A mesa: itens da pasta Mesa e discos (ver desk.rs).
    pub desk: crate::desk::Desk,
    /// Painel de Widgets (F12).
    pub dashboard: crate::dashboard::Dashboard,
    pub grade: crate::grade::Grade,
    /// Papel de parede de cada monitor (igual, por monitor, panorama, animado).
    pub papel: crate::papel::Papel,
    /// Tela cheia: o mouse encostou no alto e a barra de menu apareceu.
    pub bar_peek: bool,
    /// A central de controle aberta.
    pub control: Option<crate::controle::ControlPanel>,
    /// A pilha de Downloads do Dock, aberta.
    pub pilha: Option<crate::pilha::Pilha>,
    /// O que a central viu na última leitura (Wi-Fi, Bluetooth) e a leitura em curso.
    pub control_seen: crate::controle::ControlSeen,
    /// Gesto do touchpad em andamento.
    pub gesto: Option<crate::gestos::Gesto>,
    /// Avisos (notificações) e a central.
    pub avisos: crate::avisos::Avisos,
    pub bandeja: crate::bandeja::Bandeja,
    /// Mesas virtuais.
    pub mesas: crate::mesas::Mesas,
    /// Exposé em andamento.
    pub expose: Option<crate::expose::Expose>,
    /// O mouse saiu dos cantos desde o último disparo.
    pub corner_armed: bool,
    /// Troca de apps (Super+Tab) aberta.
    pub switcher: Option<crate::switcher::Switcher>,
    /// A faixa das janelas do mesmo app (Alt+Tab).
    pub win_switcher: Option<crate::switcher::WinSwitcher>,
    /// Soltou o Alt com a faixa das janelas aberta: troca depois de entregar a tecla.
    pub win_switcher_commit: bool,
    /// Apps (pid) do usado mais recentemente para o mais antigo.
    pub app_mru: Vec<u32>,
    /// O Super foi solto com a troca aberta: trocar depois de entregar a tecla.
    pub switcher_commit: bool,
    /// Apps abrindo pelo Dock: (app_id, início, fim do último pulo).
    pub launching: Vec<(String, std::time::Instant, Option<std::time::Instant>)>,
    /// Janelas indo para o Dock ou voltando dele.
    pub min_anims: Vec<crate::minimize::MinAnim>,
    /// Janelas que acabaram de fechar, sumindo (`closeanim`).
    pub close_anims: Vec<crate::closeanim::CloseAnim>,
    /// O fundo desfocado atrás das janelas que pedem (`fundo`), entre os quadros.
    pub blur_caches: std::cell::RefCell<crate::fundo::Caches>,
    /// O contexto da placa em que as janelas são desenhadas (para achar as texturas delas).
    pub gl_ctx: std::cell::RefCell<Option<smithay::backend::renderer::ContextId<smithay::backend::renderer::gles::GlesTexture>>>,
    pub min_anim_timer_on: bool,
    /// Windows gliding to a new size or place (zoom, tiling).
    pub geo_anims: Vec<crate::geoanim::GeoAnim>,
    /// Lugar no Dock de onde cada janela está voltando.
    pub restore_slots: Vec<(Window, smithay::utils::Rectangle<f64, Logical>)>,
    /// Ícones de app já desenhados para o canto das miniaturas.
    pub badges: Vec<((String, i32, u32, u64), std::rc::Rc<crate::shell::Tex>)>,
    pub badge_places: Vec<BadgePlace>,
    /// Último quadro entregue às minimizadas e se há um agendado.
    pub min_frame_last: std::time::Instant,
    pub min_frame_timer: bool,
    /// Uma minimizada mudou desde o último quadro entregue a elas.
    pub min_commit_pending: bool,
    /// Quando o clique no Dock começou (para o clique segurado abrir o menu).
    pub dock_press_at: Option<std::time::Instant>,
    /// Modo quiosque da tela de login (glove --greeter).
    pub greeter: bool,
    /// Processo do app de login: quando ele termina, o Glove termina.
    pub greeter_child: Option<u32>,
    /// Login screen: the monitor with the login (the one with the mouse) and, while it
    /// goes to another, (from, to, since when).
    pub greeter_area: Option<smithay::utils::Rectangle<i32, smithay::utils::Logical>>,
    pub greeter_move: Option<(smithay::utils::Rectangle<i32, smithay::utils::Logical>, smithay::utils::Rectangle<i32, smithay::utils::Logical>, std::time::Instant)>,
    /// Apps X11: o gerenciador de janelas do Xwayland e o número do display (:N).
    pub xwm: Option<smithay::xwayland::X11Wm>,
    pub xdisplay: Option<u32>,
    /// The Xwayland client (its scale: the X11 apps in the screen's real pixels).
    pub xwayland_client: Option<smithay::reexports::wayland_server::Client>,
    /// The menus and tooltips of X11 apps with the geometry they were born with (`x11_geometry`).
    pub x11_born: std::collections::HashMap<u32, Rectangle<i32, Logical>>,
    pub xwayland_shell_state: smithay::wayland::xwayland_shell::XWaylandShellState,
    /// Janelas X11 que se posicionam sozinhas (menus, dicas): fora do espaço das janelas.
    pub x11_overlays: Vec<Window>,
    /// Nome do monitor principal (barra de menu e Dock); os outros estendem a mesa.
    pub primary_output: Option<String>,
    /// Nome e área de cada monitor antes da mudança em curso (ver `snapshot_outputs`).
    pub outputs_before: Vec<(String, Rectangle<i32, Logical>)>,
    /// Monitor de mentira dos testes (comando `fakeout` do modo de depuração).
    pub debug_output: Option<smithay::output::Output>,
    /// The virtual monitor of the ScreenCast portal (see virtual_head.rs).
    pub virtual_head: Option<crate::virtual_head::VirtualHead>,
    /// It came, went or changed: the list of monitors has to be written again.
    pub virtual_changed: bool,
    /// The desk is used from another computer (see far_desk.rs).
    pub far_desk: Option<crate::far_desk::FarDesk>,
    /// The desk of another computer is shown on a monitor of this one (see far_view.rs).
    #[cfg(target_os = "linux")]
    pub far_view: Option<crate::far_view::FarView>,
    /// Tampa do notebook fechada (com monitor externo, a tela embutida desliga).
    pub lid_closed: bool,
    /// The lid taken over from logind (a "block" lock on handle-lid-switch): Glove decides
    /// what closing it does. `None`: logind handles it.
    pub lid_hold: Option<zbus::zvariant::OwnedFd>,
    /// Where each note of the Notes app was left (read from its file the first time it is needed).
    pub note_places: Option<std::collections::HashMap<u32, crate::stickies::Place>>,
    /// Os controles do Vídeo presos sobre a imagem do mpv (`videohud`).
    pub video_pins: Vec<crate::videohud::Pin>,
    /// O relógio que esconde os controles do Vídeo parados está ligado.
    pub video_timer: bool,
    /// Os monitores precisam ser reorganizados (a tampa abriu ou fechou).
    pub reconfigure_outputs: bool,
    /// The monitors asked about in this session (the question is open or was answered):
    /// asked once, not at every change of the settings.
    pub asked_monitors: Vec<String>,
    /// Depuração: capturar a imagem que um monitor extra mostraria (arquivo, área, escala).
    pub extra_shot: Option<(std::path::PathBuf, smithay::utils::Rectangle<i32, Logical>, f64)>,
}

impl Glove {
    /// Sharing the screen is only there with PipeWire (see screencast.rs).
    #[cfg(not(target_os = "linux"))]
    pub fn sharing(&self) -> bool {
        false
    }

    pub fn new(event_loop: &mut EventLoop<'static, CalloopData>, display: Display<Self>) -> Self {
        let dh = display.handle();

        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&dh);
        let kde_decoration_state = smithay::wayland::shell::kde::decoration::KdeDecorationState::new::<Self>(
            &dh,
            smithay::reexports::wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration_manager::Mode::Server,
        );
        let fractional_scale_state = FractionalScaleManagerState::new::<Self>(&dh);
        let cursor_shape = smithay::wayland::cursor_shape::CursorShapeManagerState::new::<Self>(&dh);
        // The gestures of the touchpad for the apps (the pinch zooms in them).
        let _ = smithay::wayland::pointer_gestures::PointerGesturesState::new::<Self>(&dh);
        // The mouse of the games: locked or confined pointer and relative motion.
        let _ = smithay::wayland::pointer_constraints::PointerConstraintsState::new::<Self>(&dh);
        let _ = smithay::wayland::relative_pointer::RelativePointerManagerState::new::<Self>(&dh);
        let viewporter_state = ViewporterState::new::<Self>(&dh);
        crate::fundo::create_global(&dh);
        let activation_state = smithay::wayland::xdg_activation::XdgActivationState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let mut seat_state = SeatState::new();
        let inhibit = crate::inhibit::Inhibit::new(&dh);
        // The timing of frames: presentation feedback, fifo, commit timing, content type.
        crate::frametime::create_globals(&dh);
        crate::tearing::create_global(&dh);
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let xwayland_shell_state = smithay::wayland::xwayland_shell::XWaylandShellState::new::<Self>(&dh);

        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "seat0");
        seat.add_keyboard(Default::default(), 300, 30).expect("teclado");
        seat.add_pointer();

        let socket_name = Self::init_wayland_listener(display, event_loop);
        let config = Config::load();
        glove_paint::icons::set_theme(&config.appearance.icon_theme);
        let theme = Theme::new(Variant::from_config(&config.theme));
        glove_paint::theme::set_style(&theme);
        // O tema das telas chega pronto (`screen_theme`): o moderno delas vale sempre que
        // o tema escolhido é moderno.
        glove_paint::theme::set_system_screens(true);
        let screen_theme = Theme::new(Variant::from_config(&config.screen_theme(glove_config::Screen::Session)));
        let fonts = Fonts::load_system().expect("nenhuma fonte encontrada (instale fonts-dejavu)");

        Self {
            start_time: std::time::Instant::now(),
            socket_name,
            display_handle: dh,
            space: Space::default(),
            loop_signal: event_loop.get_signal(),
            loop_handle: event_loop.handle(),
            compositor_state,
            xdg_shell_state,
            xdg_decoration_state,
            kde_decoration_state,
            fractional_scale_state,
            viewporter_state,
            activation_state,
            dmabuf_state: smithay::wayland::dmabuf::DmabufState::new(),
            pointer_lock: Default::default(),
            inhibit,
            frame_pump: Default::default(),
            dmabuf_global: None,
            syncobj: None,
            tearing_told: Default::default(),
            game_mode: None,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            popups: PopupManager::default(),
            popup_grab: None,
            seat,
            bindings: crate::input::parse_bindings(&config),
            config,
            theme,
            screen_theme,
            theme_gen: 0,
            fonts,
            chrome: Chrome::default(),
            minimized: Vec::new(),
            hidden: Vec::new(),
            title_click: None,
            proxy_press: None,
            dirty: true,
            nested: false,
            suppressed_keys: Vec::new(),
            pointer_pos: (0.0, 0.0).into(),
            screenshot_request: None,
            open_after_shot: false,
            shot_thumb: None,
            clip: Default::default(),
            cursor_status: smithay::input::pointer::CursorImageStatus::default_named(),
            dnd_icon: None,
            cursor_tex: None,
            named_cursors: Default::default(),
            _cursor_shape: cursor_shape,
            cursor_tex_scale: 0.0,
            resize_cursors: Default::default(),
            resize_hover: None,
            resize_active: None,
            effects: Default::default(),
            theme_fade: None,
            #[cfg(target_os = "linux")]
            far_leave: None,
            #[cfg(target_os = "linux")]
            far_leave_snaps: Vec::new(),
            #[cfg(target_os = "linux")]
            far_slide: Default::default(),
            display_checked: true,
            saver: None,
            region: None,
            region_pending: None,
            region_gravar: false,
            gravacao_audio: None,
            camera: Default::default(),
            gravacao_trechos: Vec::new(),
            gravacao_qualidade: Default::default(),
            gravacao_inicio: None,
            gravacao_tique: false,
            gravacao: None,
            #[cfg(target_os = "linux")]
            casts: Vec::new(),
            gravacao_iniciando: false,
            freeze: None,
            screenshot_crop: None,
            ending: None,
            pinger: Default::default(),
            force_quit: None,
            wait_cursor: Default::default(),
            typing_hide: false,
            nearby: Default::default(),
            last_typed: std::time::Instant::now(),
            typing_timer: false,
            game_cursor_hidden: false,
            last_game_motion: std::time::Instant::now(),
            game_cursor_timer: false,
            partida: None,
            covered_frame_last: std::time::Instant::now(),
            covered_timer: false,
            extras: Default::default(),
            lock: None,
            sleep_hold: None,
            idle: Default::default(),
            swallow_wake_release: false,
            startup: None,
            search: Default::default(),
            desk: Default::default(),
            dashboard: Default::default(),
            grade: Default::default(),
            papel: Default::default(),
            bar_peek: false,
            control: None,
            pilha: None,
            control_seen: Default::default(),
            gesto: None,
            avisos: Default::default(),
            bandeja: Default::default(),
            mesas: Default::default(),
            expose: None,
            corner_armed: true,
            switcher: None,
            win_switcher: None,
            win_switcher_commit: false,
            app_mru: Vec::new(),
            switcher_commit: false,
            launching: Vec::new(),
            min_anims: Vec::new(),
            close_anims: Vec::new(),
            blur_caches: Default::default(),
            gl_ctx: Default::default(),
            min_anim_timer_on: false,
            geo_anims: Vec::new(),
            restore_slots: Vec::new(),
            badges: Vec::new(),
            badge_places: Vec::new(),
            min_frame_last: std::time::Instant::now(),
            min_frame_timer: false,
            min_commit_pending: false,
            dock_press_at: None,
            greeter: false,
            greeter_child: None,
            greeter_area: None,
            greeter_move: None,
            vt_request: None,
            menu_clients: Vec::new(),
            menu_seq: 0,
            menu_socket: None,
            recent: crate::recent::Recent::load(),
            xwm: None,
            xwayland_client: None,
            x11_born: std::collections::HashMap::new(),
            xdisplay: None,
            xwayland_shell_state,
            x11_overlays: Vec::new(),
            primary_output: None,
            outputs_before: Vec::new(),
            debug_output: None,
            virtual_head: None,
            virtual_changed: false,
            far_desk: None,
            #[cfg(target_os = "linux")]
            far_view: None,
            lid_closed: false,
            lid_hold: None,
            note_places: None,
            video_pins: Vec::new(),
            video_timer: false,
            reconfigure_outputs: false,
            asked_monitors: Vec::new(),
            extra_shot: None,
        }
    }

    fn init_wayland_listener(display: Display<Glove>, event_loop: &mut EventLoop<CalloopData>) -> OsString {
        let listening_socket = ListeningSocketSource::new_auto().expect("socket wayland");
        let socket_name = listening_socket.socket_name().to_os_string();
        let handle = event_loop.handle();

        handle
            .insert_source(listening_socket, |stream, _, data| {
                if let Err(e) = data.state.display_handle.insert_client(stream, Arc::new(ClientState::default())) {
                    tracing::warn!("cliente recusado: {e}");
                }
            })
            .expect("fonte de eventos do socket");

        handle
            .insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, display, data| {
                // Segurança: o Display nunca é descartado enquanto o loop roda.
                unsafe {
                    display.get_mut().dispatch_clients(&mut data.state).unwrap();
                }
                Ok(PostAction::Continue)
            })
            .expect("fonte de eventos do display");

        socket_name
    }

    /// Superfície de app sob o ponteiro (nunca as peças desenhadas pelo Glove).
    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        match self.hit_test(pos) {
            crate::shell::Hit::Client(window) => {
                // Menus X11 ficam fora do espaço das janelas: a posição é a deles.
                let loc = match self.space.element_location(&window) {
                    Some(l) => l,
                    None => self.x11_geometry(window.x11_surface()?).loc,
                } - window.geometry().loc;
                window
                    .surface_under(pos - loc.to_f64(), WindowSurfaceType::ALL)
                    .map(|(s, p)| (s, (p + loc).to_f64()))
            }
            _ => None,
        }
    }

    /// Captura de tela para Imagens/Capturas de tela.
    pub fn request_screenshot(&mut self) {
        self.screenshot_request = Some(self.screenshot_path());
        self.dirty = true;
    }

    /// Onde vai a captura: Imagens/Capturas de tela (criada se faltar), com a data e a hora.
    pub fn screenshot_path(&self) -> std::path::PathBuf {
        let dir = glove_config::arquivos::screenshots_dir();
        let name = unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&t, &mut tm);
            tr!("Captura de tela {} às {}.png", format!("{}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday), format!("{:02}.{:02}.{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec))
        };
        dir.join(name)
    }

    /// Relê a configuração (as Preferências mudaram algo) e aplica. Devolve se mudou.
    /// Puts the look of the chosen visual on the apps from outside Glove (GTK, Qt, KDE), or
    /// gives back what they had with "Usar a aparência nos apps GTK e Qt" off. Done by the
    /// glove-apptheme program (it draws the controls of every visual: in its own process the
    /// look of Glove is never touched, and a crash there takes nothing down), one at a time.
    /// A test session (nested) does it only with GLOVE_APPTHEME_TEST, and then never in the
    /// GSettings of the real session.
    pub fn apply_app_theme(&self) {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let nested = self.nested;
        if nested && std::env::var_os("GLOVE_APPTHEME_TEST").is_none() {
            return;
        }
        let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-apptheme"))).filter(|p| p.exists()).unwrap_or_else(|| "glove-apptheme".into());
        std::thread::spawn(move || {
            let _one_at_a_time = LOCK.lock();
            let mut cmd = std::process::Command::new(&exe);
            if nested {
                cmd.env("GLOVE_APPTHEME_KEYFILE", "1");
            }
            match cmd.status() {
                Ok(s) if s.success() => tracing::info!("aparência dos apps GTK e Qt aplicada"),
                Ok(s) => tracing::warn!("aparência dos apps GTK e Qt: glove-apptheme saiu com {s}"),
                Err(e) => tracing::warn!("aparência dos apps GTK e Qt: {e}"),
            }
        });
    }

    /// The settings on disk have another theme (or highlight color) than the one shown;
    /// not on the login or lock screen, nor with the screen off.
    pub fn theme_will_change(&self) -> bool {
        if self.greeter || self.lock.is_some() || self.saver.is_some() || self.idle.screen_off {
            return false;
        }
        let new = Config::load();
        (&new.theme, &new.appearance.highlight) != (&self.config.theme, &self.config.appearance.highlight)
    }

    pub fn reload_config(&mut self) -> bool {
        let new = Config::load();
        if new == self.config {
            return false;
        }
        let old = std::mem::replace(&mut self.config, new);
        self.keep_game_mode_effects();
        if old.clipboard != self.config.clipboard && !self.greeter {
            self.clip_apply_prefs();
        }
        if (&old.theme, &old.appearance.highlight, old.appearance.app_theming) != (&self.config.theme, &self.config.appearance.highlight, self.config.appearance.app_theming) && !self.greeter {
            self.apply_app_theme();
        }
        glove_paint::icons::set_theme(&self.config.appearance.icon_theme);
        self.screen_theme = Theme::new(Variant::from_config(&self.config.screen_theme(glove_config::Screen::Session)));
        if old.theme != self.config.theme || old.wallpaper != self.config.wallpaper || old.appearance.icon_theme != self.config.appearance.icon_theme || old.appearance.system_theme != self.config.appearance.system_theme || old.appearance.screen_session != self.config.appearance.screen_session {
            self.theme = Theme::new(Variant::from_config(&self.config.theme));
            glove_paint::theme::set_style(&self.theme);
            self.theme_gen += 1;
        }
        if old.appearance.cpu_drawing != self.config.appearance.cpu_drawing {
            // Menus, barra e títulos repintados pelo caminho novo.
            crate::gpuchrome::apply(self.config.appearance.cpu_drawing);
            self.theme_gen += 1;
        }
        if old.keyboard != self.config.keyboard {
            self.apply_keyboard();
            // The preference switched: it is seen at once, not only in the next session.
            if old.keyboard.num_lock != self.config.keyboard.num_lock {
                self.set_num_lock(self.config.keyboard.num_lock);
            }
        }
        self.bindings = crate::input::parse_bindings(&self.config);
        if old.desktops != self.config.desktops {
            self.fit_desks();
        }
        // A barra ou o Dock entraram ou saíram dos outros monitores: as janelas em zoom
        // de lá acompanham a área útil nova.
        let (a, b) = (&old.monitor, &self.config.monitor);
        if (a.menubar_all, a.dock_all) != (b.menubar_all, b.dock_all) {
            self.refit_zoomed();
        }
        self.dirty = true;
        // Segundos ou dois-pontos piscando: um relógio de segundo em segundo já agora
        // (o de minuto só passaria a cada segundo na virada do próximo minuto).
        if Self::clock_every_second(&self.config) && !Self::clock_every_second(&old) {
            self.loop_handle
                .insert_source(smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_secs(1)), |_, _, data| {
                    data.state.dirty = true;
                    if Self::clock_every_second(&data.state.config) {
                        smithay::reexports::calloop::timer::TimeoutAction::ToDuration(std::time::Duration::from_secs(1))
                    } else {
                        smithay::reexports::calloop::timer::TimeoutAction::Drop
                    }
                })
                .ok();
        }
        tracing::info!("configuração recarregada");
        true
    }

    /// Muda o Acesso Universal pelas teclas: vale na hora e fica salvo.
    pub fn change_access(&mut self, f: impl FnOnce(&mut glove_config::Access)) {
        f(&mut self.config.access);
        let mut c = Config::load();
        c.access = self.config.access.clone();
        if let Err(e) = c.save() {
            tracing::warn!("não salvou o acesso universal: {e}");
        }
        self.dirty = true;
    }

    /// O relógio da barra precisa mudar a cada segundo?
    pub fn clock_every_second(c: &Config) -> bool {
        c.clock.show && !c.clock.analog && (c.clock.seconds || c.clock.blink)
    }

    /// Seta do cursor na escala da tela (refeita só quando a escala muda).
    pub fn prepare_cursor(&mut self) {
        // Escala da tela × tamanho do cursor (Acesso Universal).
        let k = self.config.access.cursor_size.clamp(1.0, 4.0) as f64;
        let key = self.scale() * k;
        if self.cursor_tex.is_none() || self.cursor_tex_scale != key {
            use glove_paint::cursors::{draw, Shape};
            let up = |c: glove_paint::draw::Canvas| {
                let mut t = crate::shell::to_tex(c);
                t.size = t.size.to_f64().upscale(k).to_i32_round();
                t
            };
            self.cursor_tex = draw(Shape::Arrow, key as f32).map(up);
            self.named_cursors = Shape::ALL.into_iter().filter(|s| *s != Shape::Arrow).filter_map(|s| draw(s, key as f32).map(|c| (s, up(c)))).collect();
            for (i, s) in [Shape::ResizeEw, Shape::ResizeNs, Shape::ResizeNwse, Shape::ResizeNesw].into_iter().enumerate() {
                self.resize_cursors[i] = draw(s, key as f32).map(up);
            }
            self.cursor_tex_scale = key;
        }
    }

    /// A seta de redimensionar a mostrar agora (índice em `resize_cursors`), se houver.
    pub fn resize_cursor(&self) -> Option<usize> {
        use crate::grabs::ResizeEdge as E;
        let e = self.resize_active.or(self.resize_hover)?;
        let (h, v) = (e.intersects(E::LEFT | E::RIGHT), e.intersects(E::TOP | E::BOTTOM));
        Some(match (h, v) {
            (true, false) => 0,
            (false, true) => 1,
            // ⤡: canto de cima à esquerda ou de baixo à direita.
            (true, true) if e.contains(E::TOP) == e.contains(E::LEFT) => 2,
            (true, true) => 3,
            _ => return None,
        })
    }

    /// Depois de trocar de resolução, o ponteiro volta para dentro da tela.
    pub fn keep_pointer_inside(&mut self) {
        self.pointer_pos = self.clamp_to_outputs(self.pointer_pos);
    }

    /// O monitor principal (barra de menu e Dock).
    pub fn primary(&self) -> Option<&smithay::output::Output> {
        let mut outs = self.space.outputs();
        match &self.primary_output {
            Some(n) => self.space.outputs().find(|o| o.name() == *n).or_else(|| outs.next()),
            None => outs.next(),
        }
    }

    /// Retângulo (lógico) do monitor em que está o ponto.
    pub fn output_rect_at(&self, p: Point<f64, Logical>) -> Option<smithay::utils::Rectangle<i32, Logical>> {
        self.space.outputs().filter_map(|o| self.space.output_geometry(o)).find(|g| g.to_f64().contains(p))
    }

    /// O ponto, trazido para dentro de algum monitor (o mais perto).
    pub fn clamp_to_outputs(&self, p: Point<f64, Logical>) -> Point<f64, Logical> {
        if self.output_rect_at(p).is_some() {
            return p;
        }
        let rects: Vec<_> = self.space.outputs().filter_map(|o| self.space.output_geometry(o)).collect();
        if rects.is_empty() {
            let (w, h) = self.output_size();
            return (p.x.clamp(0.0, w as f64 - 1.0), p.y.clamp(0.0, h as f64 - 1.0)).into();
        }
        rects
            .iter()
            .map(|g| {
                let g = g.to_f64();
                let q: Point<f64, Logical> = (p.x.clamp(g.loc.x, g.loc.x + g.size.w - 1.0), p.y.clamp(g.loc.y, g.loc.y + g.size.h - 1.0)).into();
                let d = (q.x - p.x).powi(2) + (q.y - p.y).powi(2);
                (d, q)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, q)| q)
            .unwrap_or(p)
    }

    /// Guarda onde está cada monitor antes de uma mudança (um saiu do cabo, as
    /// Preferências mudaram): `rescue_windows` usa para saber de onde veio cada janela.
    pub fn snapshot_outputs(&mut self) {
        if self.outputs_before.is_empty() {
            self.outputs_before = self.space.outputs().filter_map(|o| Some((o.name(), self.space.output_geometry(o)?))).collect();
        }
    }

    /// Os monitores mudaram. As janelas de um monitor que continua acompanham a
    /// nova posição dele. As de um monitor que saiu vão para o principal, no centro:
    /// as maiores que ele encolhem (até 90% da área útil), as em zoom continuam em
    /// zoom, ocupando a área útil dele, e as em tela cheia, a tela inteira.
    pub fn rescue_windows(&mut self) {
        let now: Vec<(String, Rectangle<i32, Logical>)> = self.space.outputs().filter_map(|o| Some((o.name(), self.space.output_geometry(o)?))).collect();
        if now.is_empty() {
            return;
        }
        let before = std::mem::take(&mut self.outputs_before);
        let area = self.work_area();
        let full = self.primary().and_then(|o| self.space.output_geometry(o)).unwrap_or(area);
        let ctx = Rehome { before: &before, now: &now, area, full };
        // As que estão na tela, de baixo para cima (recolocar todas mantém a ordem).
        let wins: Vec<(Window, Point<i32, Logical>)> = self.space.elements().filter_map(|w| Some((w.clone(), self.space.element_location(w)?))).collect();
        let moved: Vec<Option<Point<i32, Logical>>> = wins.iter().map(|(w, loc)| ctx.apply(w, *loc)).collect();
        let mut changed = moved.iter().any(|m| m.is_some());
        if changed {
            for ((w, loc), new) in wins.iter().zip(&moved) {
                self.space.map_element(w.clone(), new.unwrap_or(*loc), false);
            }
        }
        // As que estão guardadas (minimizadas, ocultas, em outra mesa) voltam no lugar certo.
        for (w, loc) in self.minimized.iter_mut().chain(self.hidden.iter_mut()) {
            if let Some(new) = ctx.apply(w, *loc) {
                *loc = new;
                changed = true;
            }
        }
        for (w, loc, _) in self.mesas.away.iter_mut() {
            if let Some(new) = ctx.apply(w, *loc) {
                *loc = new;
                changed = true;
            }
        }
        if changed {
            self.refit_zoomed();
            self.dirty = true;
        }
    }

    /// Dentro de outro desktop: a "tela" é a janela do Glove.
    pub fn write_outputs_info_nested(&self, output: &smithay::output::Output) {
        let mode = output.current_mode().map(|m| format!("{}x{}@{}", m.size.w, m.size.h, (m.refresh + 500) / 1000)).unwrap_or_default();
        let scale = output.current_scale().fractional_scale();
        glove_config::OutputsInfo {
            nested: true,
            explicit_sync: self.syncobj.is_some(),
            outputs: std::iter::once(glove_config::OutputInfo {
                name: output.name(),
                description: tr!("Janela do Glove").into(),
                size_mm: (0, 0),
                active: true,
                primary: true,
                current: mode.clone(),
                preferred: mode.clone(),
                modes: vec![mode],
                scale,
                auto_scale: scale,
                rect: {
                    let s = output.current_mode().map(|m| m.size).unwrap_or_default();
                    (0, 0, (s.w as f64 / scale).round() as i32, (s.h as f64 / scale).round() as i32)
                },
                vrr: false,
                ..Default::default()
            })
            .chain(self.virtual_info())
            .collect(),
        }
        .save();
    }

    /// Layout e repetição do teclado.
    pub fn apply_keyboard(&mut self) {
        let k = self.config.keyboard.clone();
        let keyboard = self.seat.get_keyboard().unwrap();
        let num = keyboard.modifier_state().num_lock;
        let xkb = smithay::input::keyboard::XkbConfig { layout: &k.layout, variant: &k.variant, ..Default::default() };
        if let Err(e) = keyboard.set_xkb_config(self, xkb) {
            tracing::warn!("layout de teclado inválido ({}): {e:?}", k.layout);
        }
        // A new layout starts with every lock off: Num Lock stays as it was.
        self.set_num_lock(num);
        keyboard.change_repeat_info(k.repeat_rate as i32, k.repeat_delay as i32);
    }

    /// Abre um programa conectado a este compositor.
    pub fn spawn(&self, command: &str) {
        // Programas do Glove instalados ao lado do executável principal.
        let first = command.split_whitespace().next().unwrap_or("");
        let command = if first.starts_with("glove-") {
            command.replacen(first, &crate::shell::sibling_binary(first), 1)
        } else {
            command.to_string()
        };
        let _ = self.run_command(&command, false);
    }

    /// Abre um programa só (sem `&&`) e devolve o pid dele (o `sh` vira o programa).
    pub fn spawn_child(&self, command: &str) -> Option<u32> {
        let first = command.split_whitespace().next().unwrap_or("");
        let command = if first.starts_with("glove-") {
            command.replacen(first, &crate::shell::sibling_binary(first), 1)
        } else {
            command.to_string()
        };
        self.run_command(&command, true)
    }

    /// The scale the X11 apps are in (`update_xwayland_scale`): the screen's with `x11_native`,
    /// else 1.
    pub fn x11_scale(&self) -> f64 {
        if self.config.x11_native && self.config.x11_apps { self.scale().max(1.0) } else { 1.0 }
    }

    fn run_command(&self, command: &str, exec: bool) -> Option<u32> {
        // A NVIDIA without explicit sync (driver before 555): the Xwayland apps that draw on
        // the card may show a frame before it is done. The Steam web pages (the store, the
        // library) came garbled: it opens with them composed without the card.
        let nvidia_unsynced = self.syncobj.is_none() && std::path::Path::new("/sys/module/nvidia_drm").exists();
        let quirked = app_quirks(command, nvidia_unsynced);
        let command = quirked.as_str();
        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c")
            .arg(if exec { format!("exec {command}") } else { command.to_string() })
            .env("WAYLAND_DISPLAY", &self.socket_name)
            // Wayland primeiro; sem suporte (ou sem o plugin do Qt), cai no Xwayland.
            .env("GDK_BACKEND", "wayland,x11")
            .env("QT_QPA_PLATFORM", "wayland;xcb")
            .env("SDL_VIDEODRIVER", "wayland,x11")
            .env("MOZ_ENABLE_WAYLAND", "1")
            .env("GLOVE_MENU_SOCKET", self.menu_socket.clone().unwrap_or_default());
        // Qt apps in the Kvantum theme of the visual (only with the option on and the plugin
        // installed; a value of the user's own stays).
        let plugin = glove_apptheme::kvantum::plugin_present(&glove_apptheme::kvantum::plugin_dirs(std::env::var_os("QT_PLUGIN_PATH").as_deref()));
        if let Some(style) = glove_apptheme::kvantum::style_override(std::env::var_os("QT_STYLE_OVERRIDE").as_deref(), self.config.appearance.app_theming && !self.greeter, plugin) {
            cmd.env("QT_STYLE_OVERRIDE", style);
        }
        // The cursors of Glove in the apps that draw their own (X11, Qt, GTK on XWayland),
        // with the option on; a theme the user set in the environment stays.
        if self.config.appearance.app_theming && !self.greeter && std::env::var_os("XCURSOR_THEME").is_none() {
            cmd.env("XCURSOR_THEME", glove_apptheme::cursors::THEME);
            // The X11 apps in the screen's real pixels (`x11_native`): the arrow as big as the
            // screen's.
            let size = (24.0 * self.config.access.cursor_size.clamp(1.0, 4.0) * self.x11_scale() as f32).round() as u32;
            cmd.env("XCURSOR_SIZE", size.to_string());
        }
        // Steam in the screen's real pixels: its own scale follows the screen's (a value of the
        // user's own stays).
        let x11 = self.x11_scale();
        if x11 > 1.0 && std::env::var_os("STEAM_FORCE_DESKTOPUI_SCALING").is_none() {
            cmd.env("STEAM_FORCE_DESKTOPUI_SCALING", format!("{x11}"));
        }
        // The login app: the wallpaper behind is drawn here, on every monitor.
        if self.greeter {
            cmd.env("GLOVE_GREETER", "1");
        }
        // Apps X11 vão para o Xwayland do Glove (nunca para o X de fora, na janela aninhada).
        match self.xdisplay {
            Some(n) => cmd.env("DISPLAY", format!(":{n}")),
            None => cmd.env_remove("DISPLAY"),
        };
        match cmd.spawn() {
            Ok(c) => {
                crate::reap::detach(c.id());
                Some(c.id())
            }
            Err(e) => {
                tracing::warn!("não consegui abrir '{command}': {e}");
                None
            }
        }
    }
}

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, client_id: ClientId, _reason: DisconnectReason) {
        // The clipboard takes over what this app had copied (if it is the owner).
        if let Ok(g) = crate::clipboard::GONE.lock() {
            if let Some(tx) = g.as_ref() {
                let _ = tx.send(client_id);
            }
        }
    }
}

/// Sessão própria: os serviços do usuário (portais, chaveiro…) que o systemd e o
/// D-Bus abrem sob demanda passam a conhecer esta tela. Sem isso o portal GTK sai
/// com "cannot open display" e cada app GTK/Electron espera ~25 s ao abrir.
pub fn export_session_env(wayland: &std::ffi::OsStr, xdisplay: Option<u32>) {
    let mut vars = vec![format!("WAYLAND_DISPLAY={}", wayland.to_string_lossy()), "XDG_CURRENT_DESKTOP=Glove".into(), "XDG_SESSION_TYPE=wayland".into(), "XDG_SESSION_DESKTOP=glove".into()];
    if let Some(n) = xdisplay {
        vars.push(format!("DISPLAY=:{n}"));
    }
    // Portais: os do sistema mais o do Glove (escolher arquivo com a janela do Glove).
    if let Some(dir) = setup_portal_dir() {
        vars.push(format!("XDG_DESKTOP_PORTAL_DIR={}", dir.display()));
    }
    let first = xdisplay.is_none();
    std::thread::spawn(move || {
        let ok = std::process::Command::new("dbus-update-activation-environment").arg("--systemd").args(&vars).status().is_ok_and(|s| s.success());
        if !ok {
            let names: Vec<&str> = vars.iter().filter_map(|v| v.split('=').next()).collect();
            let _ = std::process::Command::new("systemctl").args(["--user", "import-environment"]).args(&names).status();
        }
        if first {
            // As pastas padrão da conta (Downloads, Imagens…), no idioma da sessão: sem
            // elas, a barra lateral do Arquivos não mostra os atalhos de sempre.
            let _ = std::process::Command::new("xdg-user-dirs-update").status();
            gtk_window_buttons();
            // Portais de uma sessão anterior (o systemd do usuário continua de pé
            // entre logins) guardam a tela velha: saem e voltam sob demanda.
            let _ = std::process::Command::new("systemctl")
                .args(["--user", "stop", "xdg-desktop-portal.service", "xdg-desktop-portal-gtk.service", "xdg-desktop-portal-gnome.service"])
                .stderr(std::process::Stdio::null())
                .status();
            let _ = std::process::Command::new("systemctl").args(["--user", "reset-failed"]).stderr(std::process::Stdio::null()).status();
        }
    });
}

/// The portals folder of the session, inside the data folder of the user.
const PORTAL_DIR: &str = "glove/portals";
/// Its name up to Glove 0.15.1.
const OLD_PORTAL_DIR: &str = "glove/portais";

/// The portals folder is built again at every session, so the one an older version left in
/// the data folder `data` is not moved: it is deleted, with the links in it (never what
/// they point to). Says whether there was one.
fn remove_old_portal_dir(data: &std::path::Path) -> bool {
    let old = data.join(OLD_PORTAL_DIR);
    std::fs::symlink_metadata(&old).is_ok() && std::fs::remove_dir_all(&old).is_ok()
}

/// Pasta de portais da sessão (~/.local/share/glove/portals): atalhos para os do
/// sistema e o do Glove (`glove.portal`), e o serviço do D-Bus que inicia o
/// `glove-portal` sob demanda. O xdg-desktop-portal lê essa pasta pela variável
/// XDG_DESKTOP_PORTAL_DIR (sem precisar instalar nada no sistema).
fn setup_portal_dir() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?.parent()?.join("glove-portal");
    if !exe.is_file() {
        return None;
    }
    let data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))?;
    remove_old_portal_dir(&data);
    let dir = data.join(PORTAL_DIR);
    std::fs::create_dir_all(&dir).ok()?;
    let system = std::path::Path::new("/usr/share/xdg-desktop-portal/portals");
    if let Ok(rd) = std::fs::read_dir(system) {
        for e in rd.flatten() {
            let link = dir.join(e.file_name());
            if e.file_name() != "glove.portal" && std::fs::symlink_metadata(&link).is_err() {
                let _ = std::os::unix::fs::symlink(e.path(), link);
            }
        }
    }
    // With XDG_DESKTOP_PORTAL_DIR set, xdg-desktop-portal reads portals.conf only from this
    // folder, not from ~/.config: without a copy here it takes glove.portal alone for the
    // settings (by UseIn) and the GTK apps lose the theme the GTK portal gives them.
    if let Some(conf) = write_portals_conf() {
        let _ = std::fs::copy(conf, dir.join("glove-portals.conf"));
    }
    let _ = std::fs::write(dir.join("glove.portal"), "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.glove\nInterfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.ScreenCast;\nUseIn=Glove\n");
    let services = data.join("dbus-1/services");
    std::fs::create_dir_all(&services).ok()?;
    let _ = std::fs::write(
        services.join("org.freedesktop.impl.portal.desktop.glove.service"),
        format!("[D-BUS Service]\nName=org.freedesktop.impl.portal.desktop.glove\nExec={}\n", exe.display()),
    );
    // "Mostrar na pasta" dos apps (Firefox, VS Code…): o Arquivos do Glove.
    let _ = std::fs::write(services.join("org.freedesktop.FileManager1.service"), format!("[D-BUS Service]\nName=org.freedesktop.FileManager1\nExec={}\n", exe.display()));
    Some(dir)
}

/// Os botões das janelas que se desenham sozinhas (GTK: Firefox, apps do GNOME):
/// fechar, minimizar e maximizar à esquerda, como no Glove. Sem isso o GTK mostra só
/// o de fechar. Não mexe numa escolha que a pessoa já tenha feito.
fn gtk_window_buttons() {
    const LAYOUT: &str = "close,minimize,maximize:";
    let Some(base) = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))) else { return };
    for v in ["gtk-3.0", "gtk-4.0"] {
        let file = base.join(v).join("settings.ini");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        if text.contains("gtk-decoration-layout") {
            continue;
        }
        let new = if text.contains("[Settings]") {
            text.replacen("[Settings]", &format!("[Settings]\ngtk-decoration-layout={LAYOUT}"), 1)
        } else {
            format!("{text}{}[Settings]\ngtk-decoration-layout={LAYOUT}\n", if text.is_empty() || text.ends_with('\n') { "" } else { "\n" })
        };
        if std::fs::create_dir_all(file.parent().unwrap()).is_ok() {
            let _ = std::fs::write(&file, new);
        }
    }
    // Pelo portal, os apps GTK 4 e o Firefox também leem o do GNOME (se ainda for o padrão).
    let get = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.wm.preferences", "button-layout"]).output();
    if let Ok(o) = get {
        let cur = String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string();
        if o.status.success() && (cur == "appmenu:close" || cur == ":close" || cur.is_empty()) {
            let _ = std::process::Command::new("gsettings").args(["set", "org.gnome.desktop.wm.preferences", "button-layout", LAYOUT]).status();
        }
    }
}

/// How a `glove-portals.conf` written by Glove starts.
const PORTALS_MARK: &str = "# Generated by Glove";
/// The same up to Glove 0.15.1. A file that starts like this is still one of ours: it is
/// only written again when it lacks a Glove portal, so the old mark stays on disk for good.
const OLD_PORTALS_MARK: &str = "# Gerado pelo Glove";

/// Whether Glove may write over a `glove-portals.conf` with this text: only over one it
/// wrote itself (it starts with the mark, today's or the old one) before the Glove portal
/// answered the settings (light or dark, accent). Anything else belongs to the user, who
/// edited it.
fn may_rewrite_portals_conf(existing: &str) -> bool {
    (existing.starts_with(PORTALS_MARK) || existing.starts_with(OLD_PORTALS_MARK)) && !existing.contains("impl.portal.Settings")
}

/// Sharing the screen: only Glove can (the portals of other desktops ask their own
/// compositor).
const SCREENCAST_LINE: &str = "org.freedesktop.impl.portal.ScreenCast=glove;\n";

/// A `glove-portals.conf` of Glove from before it shared the screen, with that line added:
/// the rest stays as it is, with what the user edited. `None` = nothing to add, or a file
/// that is not Glove's.
fn with_screencast(existing: &str) -> Option<String> {
    const SECTION: &str = "[preferred]\n";
    if !(existing.starts_with(PORTALS_MARK) || existing.starts_with(OLD_PORTALS_MARK)) || existing.contains("impl.portal.ScreenCast") {
        return None;
    }
    let at = existing.find(SECTION)? + SECTION.len();
    Some(format!("{}{SCREENCAST_LINE}{}", &existing[..at], &existing[at..]))
}

/// The `glove-portals.conf` Glove writes: `gtk` and `keyring` say whether the system has
/// the GTK portal and the one of the GNOME keyring.
fn portals_conf_text(gtk: bool, keyring: bool) -> String {
    let mut text = format!("{PORTALS_MARK}. You can edit it: Glove does not write over it.\n[preferred]\n");
    text.push_str(if gtk { "default=gtk;\n" } else { "default=*;\n" });
    text.push_str("org.freedesktop.impl.portal.FileChooser=glove;gtk;\n");
    // Glove answers light or dark, the accent and the window buttons; the GTK portal the
    // other settings.
    text.push_str("org.freedesktop.impl.portal.Settings=glove;gtk;\n");
    text.push_str(SCREENCAST_LINE);
    if keyring {
        text.push_str("org.freedesktop.impl.portal.Secret=gnome-keyring;\n");
    }
    text
}

/// Quais portais o Glove usa (`glove-portals.conf`): o Glove para escolher arquivo,
/// o do GTK para o resto (escolher app…) e o chaveiro do GNOME para senhas.
fn write_portals_conf() -> Option<std::path::PathBuf> {
    let Some(base) = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))) else { return None };
    let dir = base.join("xdg-desktop-portal");
    let file = dir.join("glove-portals.conf");
    // O arquivo é do usuário se ele editou (sem a marca do Glove ou já com o portal novo).
    if let Ok(old) = std::fs::read_to_string(&file) {
        if !may_rewrite_portals_conf(&old) {
            if let Some(new) = with_screencast(&old) {
                let _ = std::fs::write(&file, new);
            }
            return Some(file);
        }
    }
    let portals = std::path::Path::new("/usr/share/xdg-desktop-portal/portals");
    let text = portals_conf_text(portals.join("gtk.portal").exists(), portals.join("gnome-keyring.portal").exists());
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::write(&file, text).ok()?;
    Some(file)
}

/// Para onde vai uma janela quando os monitores mudam (ver `Glove::rescue_windows`).
struct Rehome<'a> {
    before: &'a [(String, Rectangle<i32, Logical>)],
    now: &'a [(String, Rectangle<i32, Logical>)],
    /// Área útil e área inteira do monitor principal de agora.
    area: Rectangle<i32, Logical>,
    full: Rectangle<i32, Logical>,
}

impl Rehome<'_> {
    /// Novo lugar da janela (que está, ou estava guardada, em `loc`); `None` se fica
    /// onde está. Pede o tamanho novo ao app quando ele muda.
    fn apply(&self, w: &Window, loc: Point<i32, Logical>) -> Option<Point<i32, Logical>> {
        let size = w.geometry().size;
        if size.w <= 0 || size.h <= 0 {
            return None;
        }
        let top = crate::shell::deco_top(w);
        let geo = Rectangle::new(loc, size);
        let center: Point<i32, Logical> = (loc.x + size.w / 2, loc.y + size.h / 2).into();
        // O monitor em que ela estava: o do centro ou, fora de todos, o que mais a cobria.
        let home = self.before.iter().find(|(_, r)| r.contains(center)).or_else(|| {
            self.before.iter().filter(|(_, r)| r.overlaps(geo)).max_by_key(|(_, r)| r.intersection(geo).map_or(0, |i| i.size.w as i64 * i.size.h as i64))
        });
        if let Some((name, old)) = home {
            if let Some((_, new)) = self.now.iter().find(|(n, _)| n == name) {
                // O monitor continua: ela acompanha a posição dele. (Se ele mudou de
                // tamanho, o zoom e a tela cheia são refeitos por quem chamou.)
                let d = new.loc - old.loc;
                let moved: Point<i32, Logical> = loc + d;
                let inside = Rectangle::new(moved, size).overlaps(*new);
                if inside {
                    return (d.x != 0 || d.y != 0).then_some(moved);
                }
            }
        } else if self.now.iter().any(|(_, r)| r.overlaps(geo)) {
            // Não se sabe de onde veio, mas está à vista: fica.
            return None;
        }
        // O monitor dela saiu: vai para o principal.
        if crate::shell::is_fullscreen(w) {
            configure(w, self.full);
            return Some(self.full.loc);
        }
        if let Some(restore) = crate::shell::zoom_restore(w) {
            // Em zoom: ocupa a área útil; o tamanho "de antes" também passa a caber.
            let (rloc, rsize) = fit(restore.size, top, self.area, true);
            crate::shell::set_zoom_restore(w, Rectangle::new(rloc, rsize));
            let rect = Rectangle::new((self.area.loc.x, self.area.loc.y + top).into(), (self.area.size.w, self.area.size.h - top).into());
            configure(w, rect);
            return Some(rect.loc);
        }
        let (new_loc, new_size) = fit(size, top, self.area, !crate::shell::fixed_size(w));
        if new_size != size {
            configure(w, Rectangle::new(new_loc, new_size));
        } else if let Some(x) = w.x11_surface() {
            let _ = x.configure(Rectangle::new(new_loc, size));
        }
        (new_loc != loc || new_size != size).then_some(new_loc)
    }
}

/// Pede ao app a área nova (posição só vale para X11; no Wayland, o tamanho).
pub(crate) fn configure(w: &Window, rect: Rectangle<i32, Logical>) {
    if let Some(x) = w.x11_surface() {
        let _ = x.configure(rect);
    } else if let Some(t) = w.toplevel() {
        t.with_pending_state(|s| s.size = Some(rect.size));
        t.send_pending_configure();
    }
}

/// Centraliza uma janela de tamanho `size` (mais `top` de barra de título) na
/// área útil. Se ela é maior que a área (e pode mudar de tamanho), encolhe para
/// no máximo 90% dela. Devolve a posição e o tamanho do conteúdo.
fn fit(size: smithay::utils::Size<i32, Logical>, top: i32, area: Rectangle<i32, Logical>, resizable: bool) -> (Point<i32, Logical>, smithay::utils::Size<i32, Logical>) {
    let (mut w, mut h) = (size.w, size.h + top);
    if resizable {
        if w > area.size.w {
            w = area.size.w * 9 / 10;
        }
        if h > area.size.h {
            h = area.size.h * 9 / 10;
        }
    }
    let x = area.loc.x + (area.size.w - w) / 2;
    // Nunca acima da área útil: a barra de título tem de ficar ao alcance.
    let y = (area.loc.y + (area.size.h - h) / 2).max(area.loc.y);
    ((x, y + top).into(), (w, (h - top).max(1)).into())
}

#[cfg(test)]
mod rehome_tests {
    use super::*;

    #[test]
    fn cabe_no_monitor_menor() {
        let area = Rectangle::new((0, 22).into(), (1366, 680).into());
        // Menor que a área: só centraliza.
        let (loc, size) = fit((800, 500).into(), 22, area, true);
        assert_eq!(size, (800, 500).into());
        assert_eq!(loc, ((1366 - 800) / 2, 22 + (680 - 522) / 2 + 22).into());
        // Maior: encolhe para 90% da área (com a barra de título dentro) e centraliza.
        let (loc, size) = fit((2400, 1300).into(), 22, area, true);
        assert_eq!(size, (1366 * 9 / 10, 680 * 9 / 10 - 22).into());
        assert_eq!(loc.x, (1366 - 1366 * 9 / 10) / 2);
        assert!(loc.y - 22 >= area.loc.y && loc.y + size.h <= area.loc.y + area.size.h);
        // Só a altura passa: a largura fica.
        let (_, size) = fit((900, 1000).into(), 0, area, true);
        assert_eq!(size, (900, 612).into());
        // Tamanho fixo: não encolhe, e a barra de título não sobe além da área.
        let (loc, size) = fit((900, 1000).into(), 22, area, false);
        assert_eq!(size, (900, 1000).into());
        assert_eq!(loc.y, 22 + 22);
    }
}

#[cfg(test)]
mod stored_names_tests {
    use super::*;

    /// An empty folder of its own for a test (never the real home).
    fn test_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glove-portals-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn old_portal_dir_is_deleted_once() {
        let data = test_dir("old");
        let old = data.join("glove/portais");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("glove.portal"), "[portal]\n").unwrap();
        // A link like the ones to the portals of the system: the link goes, not what it points to.
        let system = data.join("gtk.portal");
        std::fs::write(&system, "[portal]\n").unwrap();
        std::os::unix::fs::symlink(&system, old.join("gtk.portal")).unwrap();
        // Today's folder and the rest of the data folder are not touched.
        let new = data.join(PORTAL_DIR);
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("glove.portal"), "mine").unwrap();
        assert!(remove_old_portal_dir(&data));
        assert!(!old.exists());
        assert!(system.is_file());
        assert_eq!(std::fs::read_to_string(new.join("glove.portal")).unwrap(), "mine");
        assert_eq!(new, data.join("glove/portals"));
        // The second time there is nothing left to do.
        assert!(!remove_old_portal_dir(&data));
        assert!(new.join("glove.portal").is_file());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn portals_conf_of_glove_is_known_by_both_marks() {
        // Written by Glove before it had its own portal: written again, with either mark.
        assert!(may_rewrite_portals_conf("# Gerado pelo Glove. Pode editar: ele não grava por cima.\n[preferred]\ndefault=gtk;\n"));
        assert!(may_rewrite_portals_conf("# Generated by Glove. You can edit it: Glove does not write over it.\n[preferred]\ndefault=gtk;\n"));
        // With the file chooser of Glove but not its settings (0.15.1 to 0.15.54): written again.
        assert!(may_rewrite_portals_conf("# Gerado pelo Glove. Pode editar: ele não grava por cima.\n[preferred]\ndefault=gtk;\norg.freedesktop.impl.portal.FileChooser=glove;gtk;\n"));
        // Already with the settings: left as it is.
        assert!(!may_rewrite_portals_conf("# Generated by Glove. You can edit it: Glove does not write over it.\n[preferred]\ndefault=gtk;\norg.freedesktop.impl.portal.FileChooser=glove;gtk;\norg.freedesktop.impl.portal.Settings=glove;gtk;\n"));
        // The user's own file, with or without the mark further down, and an empty one.
        assert!(!may_rewrite_portals_conf("[preferred]\ndefault=kde;\n"));
        assert!(!may_rewrite_portals_conf("[preferred]\n# Generated by Glove\n"));
        assert!(!may_rewrite_portals_conf(""));
    }

    #[test]
    fn portals_conf_is_written_with_todays_mark() {
        let text = portals_conf_text(true, true);
        assert!(text.starts_with("# Generated by Glove. "));
        assert!(!text.contains("Gerado"));
        assert_eq!(text.lines().skip(1).collect::<Vec<_>>(), ["[preferred]", "default=gtk;", "org.freedesktop.impl.portal.FileChooser=glove;gtk;", "org.freedesktop.impl.portal.Settings=glove;gtk;", "org.freedesktop.impl.portal.ScreenCast=glove;", "org.freedesktop.impl.portal.Secret=gnome-keyring;"]);
        assert_eq!(portals_conf_text(false, false).lines().skip(1).collect::<Vec<_>>(), ["[preferred]", "default=*;", "org.freedesktop.impl.portal.FileChooser=glove;gtk;", "org.freedesktop.impl.portal.Settings=glove;gtk;", "org.freedesktop.impl.portal.ScreenCast=glove;"]);
        // What Glove writes today is never written again: from then on the file is the user's.
        assert!(!may_rewrite_portals_conf(&text));
        assert_eq!(with_screencast(&text), None);
    }

    #[test]
    fn portals_conf_gains_the_screen_and_keeps_the_rest() {
        // The file of a version before, edited by the user (another file chooser).
        let old = "# Generated by Glove. You can edit it: Glove does not write over it.\n[preferred]\ndefault=gtk;\norg.freedesktop.impl.portal.FileChooser=kde;\norg.freedesktop.impl.portal.Settings=glove;gtk;\n";
        let new = with_screencast(old).unwrap();
        assert_eq!(new.replace(SCREENCAST_LINE, ""), old);
        assert!(new.contains(&format!("[preferred]\n{SCREENCAST_LINE}")));
        // Once only, and never in a file that is not Glove's or that already says who does it.
        assert_eq!(with_screencast(&new), None);
        assert_eq!(with_screencast("[preferred]\ndefault=kde;\n"), None);
        assert_eq!(with_screencast(&format!("{PORTALS_MARK}\n[preferred]\norg.freedesktop.impl.portal.ScreenCast=none\n")), None);
    }
}

/// Steam's web pages (CEF) on a NVIDIA without explicit sync come garbled (Xwayland shows
/// them before the card has drawn them): Steam opens with `-cef-disable-gpu-compositing`.
/// Only the program `steam` itself (`/usr/games/steam`, `steam`), with its other arguments
/// kept; a flag already there is not added twice.
pub fn app_quirks(command: &str, nvidia_unsynced: bool) -> String {
    const FLAG: &str = "-cef-disable-gpu-compositing";
    let first = command.split_whitespace().next().unwrap_or("");
    let is_steam = first.rsplit('/').next() == Some("steam");
    if !nvidia_unsynced || !is_steam || command.contains(FLAG) {
        return command.to_string();
    }
    let rest = command[first.len()..].trim_start();
    if rest.is_empty() { format!("{first} {FLAG}") } else { format!("{first} {FLAG} {rest}") }
}

#[cfg(test)]
mod quirk_tests {
    use super::app_quirks;

    #[test]
    fn steam_on_an_unsynced_nvidia_composes_its_pages_without_the_card() {
        assert_eq!(app_quirks("/usr/games/steam", true), "/usr/games/steam -cef-disable-gpu-compositing");
        assert_eq!(app_quirks("steam steam://open/games", true), "steam -cef-disable-gpu-compositing steam://open/games");
        assert_eq!(app_quirks("/usr/games/steam -cef-disable-gpu-compositing", true), "/usr/games/steam -cef-disable-gpu-compositing");
        assert_eq!(app_quirks("/usr/games/steam", false), "/usr/games/steam");
        assert_eq!(app_quirks("steamcmd", true), "steamcmd");
        assert_eq!(app_quirks("glove-term", true), "glove-term");
    }
}
