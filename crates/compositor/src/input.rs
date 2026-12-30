//! Teclado, mouse e atalhos.

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Device, Event, GestureBeginEvent, GestureEndEvent, GesturePinchUpdateEvent, GestureSwipeUpdateEvent, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, Focus, GrabStartData, MotionEvent},
    },
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
};

use glove_paint::chrome;

use crate::{
    grabs::{MoveSurfaceGrab, ResizeSurfaceGrab},
    nearby::Scroll,
    shell::{deco_top, Hit, MenuKey},
    state::Glove,
};

const BTN_LEFT: u32 = 0x110;
/// The arrow hidden while typing comes back this long after the last key.
const TYPING_HIDE: std::time::Duration = std::time::Duration::from_secs(3);
/// Over a game, the arrow goes away this long after the mouse stops.
const GAME_CURSOR_IDLE: std::time::Duration = std::time::Duration::from_secs(3);
const BTN_RIGHT: u32 = 0x111;

#[derive(Clone, Copy, Debug, PartialEq)]
enum KeyAction {
    /// Esc com a pilha de Downloads aberta.
    StackClose,
    StackKey(crate::lock::LockKey),
    Terminal,
    Close,
    Minimize,
    Zoom,
    Cycle,
    Preferences,
    Screenshot,
    /// Captura de uma área (Shift+Print).
    ScreenshotArea,
    /// The clipboard history next to where one is typing (choosing pastes).
    ClipboardHistory,
    /// Gravar a tela inteira (Shift+Super+3).
    RecordScreen,
    /// Gravar uma área, escolhida na tela (Shift+Super+4).
    RecordArea,
    /// Parar a gravação em andamento (Shift+Super+5). O menu flutuante ainda não existe.
    RecordToggle,
    /// Esc com a área da captura sendo escolhida.
    RegionEsc,
    ForceQuit,
    Hide,
    HideOthers,
    Quit,
    /// Trocar para o console N (Ctrl+Alt+F1…F12, só na sessão própria).
    Vt(i32),
    /// Ctrl+F2: abre a barra de menu pelo teclado.
    MenuBar,
    Lock,
    /// Próximo layout do Menu de Entrada.
    InputNext,
    ZoomToggle,
    ZoomIn,
    ZoomOut,
    InvertColors,
    /// Tecla com a troca de apps aberta (ou Super+Shift+Tab para abrir voltando).
    Switcher(crate::switcher::SwitcherKey),
    SwitcherBack,
    ExposeAll,
    ExposeApp,
    ExposeDesktop,
    ExposeEsc,
    /// Super+Espaço: abre ou fecha a Busca Rápida.
    Search,
    SearchKey(crate::lock::LockKey),
    PasteSequence,
    /// The Quick Search on "Emoji and Symbols" and on "Search Snippets".
    EmojiPicker,
    Snippets,
    /// Arranging the window in use (halves, thirds, maximise…).
    Tile(crate::tile::Tile),
    SearchMove(i32),
    SearchCmd(crate::search::SearchCmd),
    /// Tecla com a tela bloqueada.
    LockKey(crate::lock::LockKey),
    /// Tecla com um menu aberto.
    Menu(MenuKey),
    /// Tecla com o painel Forçar Encerrar aberto (nome xkb).
    ForceQuitKey(&'static str),
    VolumeUp,
    VolumeDown,
    Mute,
    BrightnessUp,
    BrightnessDown,
    /// Luz do teclado: mais, menos, liga/desliga.
    KbdLightUp,
    KbdLightDown,
    KbdLightToggle,
    /// Tecla com a mesa em foco.
    Desk(crate::desk::DeskKey),
    /// F12: abre ou fecha o Painel de Widgets.
    Dashboard,
    /// Alt+Tab: a faixa das janelas do mesmo app.
    CycleWindows,
    /// Tecla com a faixa das janelas aberta.
    WinSwitcher(crate::switcher::SwitcherKey),
    /// Tecla com o Painel aberto.
    DashKey(crate::desk::DeskKey),
    /// F4: abre ou fecha a grade de apps.
    Grade,
    /// Tecla com a grade aberta.
    GradeKey(crate::grade::GradeKey),
    /// Fecha a central de avisos.
    AvisosClose,
    /// Ctrl+Super+F: tela cheia da janela da frente.
    Fullscreen,
    /// Mesas virtuais: (direção, levar a janela da frente).
    VirtualDesk(i32, bool),
}

impl KeyAction {
    fn from_id(s: &str) -> Option<Self> {
        Some(match s {
            "terminal" => Self::Terminal,
            "close" => Self::Close,
            "minimize" => Self::Minimize,
            "zoom" => Self::Zoom,
            "cycle" => Self::Cycle,
            "preferences" => Self::Preferences,
            "screenshot" => Self::Screenshot,
            "screenshot_area" => Self::ScreenshotArea,
            "clipboard_history" => Self::ClipboardHistory,
            "paste_sequence" => Self::PasteSequence,
            "emoji_picker" => Self::EmojiPicker,
            "snippets" => Self::Snippets,
            id if id.starts_with("tile_") => Self::Tile(crate::tile::Tile::from_id(id)?),
            "record_screen" => Self::RecordScreen,
            "record_area" => Self::RecordArea,
            "record_toggle" => Self::RecordToggle,
            "force_quit" => Self::ForceQuit,
            "hide" => Self::Hide,
            "lock" => Self::Lock,
            "input_next" => Self::InputNext,
            "zoom_toggle" => Self::ZoomToggle,
            "zoom_in" => Self::ZoomIn,
            "zoom_out" => Self::ZoomOut,
            "invert_colors" => Self::InvertColors,
            "search" => Self::Search,
            "expose_all" => Self::ExposeAll,
            "expose_app" => Self::ExposeApp,
            "expose_desktop" => Self::ExposeDesktop,
            "dashboard" => Self::Dashboard,
            "apps" => Self::Grade,
            "fullscreen" => Self::Fullscreen,
            "desk_prev" => Self::VirtualDesk(-1, false),
            "desk_next" => Self::VirtualDesk(1, false),
            "desk_move_prev" => Self::VirtualDesk(-1, true),
            "desk_move_next" => Self::VirtualDesk(1, true),
            "cycle_windows" => Self::CycleWindows,
            "hide_others" => Self::HideOthers,
            "quit" => Self::Quit,
            _ => return None,
        })
    }
}

/// Um atalho já interpretado: modificadores + nome da tecla (minúsculo).
#[derive(Clone, Debug)]
pub struct Binding {
    ctrl: bool,
    alt: bool,
    shift: bool,
    logo: bool,
    key: String,
    action: KeyAction,
}

/// "Super+Shift+Q" → [Ctrl, Alt, Shift, Super] and the key, by its name in xkb, in lowercase.
pub fn combo(keys: &str) -> Option<([bool; 4], String)> {
    let (mut mods, mut key) = ([false; 4], String::new());
    for part in keys.split('+').map(str::trim) {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => mods[0] = true,
            "alt" => mods[1] = true,
            "shift" => mods[2] = true,
            "super" | "logo" | "meta" | "win" => mods[3] = true,
            "" => {}
            k => key = k.to_string(),
        }
    }
    (!key.is_empty()).then_some((mods, key))
}

/// "Super+Shift+Q" → Binding. Nomes de tecla seguem o xkb (Return, Tab, Up, comma…).
pub fn parse_bindings(c: &glove_config::Config) -> Vec<Binding> {
    let mut out = Vec::new();
    for s in &c.shortcuts {
        let Some(action) = KeyAction::from_id(&s.action) else { continue };
        if let Some(([ctrl, alt, shift, logo], key)) = combo(&s.keys) {
            out.push(Binding { ctrl, alt, shift, logo, key, action });
        }
    }
    // The Print key keeps taking pictures of the screen (PC keyboards), unless the user
    // gave it to something else.
    for (shift, action) in [(false, KeyAction::Screenshot), (true, KeyAction::ScreenshotArea)] {
        if !out.iter().any(|b| b.key == "print" && b.shift == shift && !b.ctrl && !b.alt && !b.logo) {
            out.push(Binding { ctrl: false, alt: false, shift, logo: false, key: "print".into(), action });
        }
    }
    out
}

impl Glove {
    /// Solta todas as teclas pressionadas (evita Ctrl/Shift "presos").
    pub fn release_all_keys(&mut self) {
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        let t = self.start_time.elapsed().as_millis() as u32;
        for code in keyboard.pressed_keys() {
            self.on_key(code.raw(), KeyState::Released, t);
        }
        self.suppressed_keys.clear();
    }

    /// Pastes in the window in focus: Ctrl+V (Ctrl+Shift+V in a terminal), sent as if
    /// typed (straight to the app: none of Glove's shortcuts).
    pub fn inject_paste(&mut self, shift: bool) {
        use smithay::input::keyboard::FilterResult;
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        // evdev codes; the keyboard takes them + 8 (xkb).
        const CTRL: u32 = 29;
        const SHIFT: u32 = 42;
        const V: u32 = 47;
        let mut keys = vec![CTRL];
        if shift {
            keys.push(SHIFT);
        }
        let t = self.start_time.elapsed().as_millis() as u32;
        let send = |st: &mut Self, code: u32, state: KeyState| {
            let serial = smithay::utils::SERIAL_COUNTER.next_serial();
            keyboard.input::<(), _>(st, (code + 8).into(), state, serial, t, |_, _, _| FilterResult::Forward);
        };
        for &k in &keys {
            send(self, k, KeyState::Pressed);
        }
        send(self, V, KeyState::Pressed);
        send(self, V, KeyState::Released);
        for &k in keys.iter().rev() {
            send(self, k, KeyState::Released);
        }
    }

    /// Comandos de teste (ver GLOVE_DEBUG_CTL em main.rs).
    pub fn debug_command(&mut self, line: &str) {
        let mut it = line.split_whitespace();
        let t = self.start_time.elapsed().as_millis() as u32;
        match it.next() {
            // As janelas (de baixo para cima): app_id, lugar, tamanho e processo, no log.
            Some("windows") => {
                for w in self.space.elements() {
                    let (title, id) = crate::shell::window_info(w);
                    tracing::info!("janela: {id} ({:?}) “{title}” em {:?} {:?} pid {:?} ssd {} tipo {:?} rasgos {}", crate::videohud::raw_app_id(w), self.space.element_location(w), w.geometry().size, self.window_pid(w), crate::shell::is_ssd(w), crate::frametime::content_type_name(crate::frametime::content_type(w)), crate::tearing::wants_tearing(w));
                }
                tracing::info!("vídeo: {} pares", self.video_pins.len());
            }
            Some("shot") => {
                if let Some(p) = it.next() {
                    self.screenshot_request = Some(p.into());
                    self.dirty = true;
                }
            }
            // "close": closes the active window, as its red button does.
            Some("close") => {
                if let Some(w) = self.focused_window() {
                    self.close_window(&w);
                }
            }
            Some("move") => {
                let x = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let y = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                self.on_motion((x, y).into(), t);
            }
            // "shot2 CAMINHO X Y L A ESCALA": o que um monitor extra nessa área mostraria.
            Some("shot2") => {
                let p = it.next().map(std::path::PathBuf::from);
                let n: Vec<f64> = it.filter_map(|v| v.parse().ok()).collect();
                if let (Some(p), [x, y, w, h, sc]) = (p, n.as_slice()) {
                    let area = smithay::utils::Rectangle::new((*x as i32, *y as i32).into(), (*w as i32, *h as i32).into());
                    self.extra_shot = Some((p, area, *sc));
                    self.dirty = true;
                }
            }
            // "mem": quanto ocupa cada cache e o heap (no registro). "trim": devolve
            // ao sistema a memória livre que o malloc segura, e mede de novo.
            Some(cmd @ ("mem" | "trim")) => {
                // The heap figures are glibc's; elsewhere (the BSDs' jemalloc) they read 0.
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                let mi = {
                    if cmd == "trim" {
                        unsafe { libc::malloc_trim(0) };
                    }
                    let m = unsafe { libc::mallinfo2() };
                    HeapInfo { arena: m.arena, uordblks: m.uordblks, fordblks: m.fordblks, hblkhd: m.hblkhd }
                };
                #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
                let mi = {
                    let _ = cmd;
                    HeapInfo::default()
                };
                let rss = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS")).map(|l| l.to_string())).unwrap_or_default();
                let kb = |b: usize| b / 1024;
                let (gn, gb) = self.fonts.glyph_bytes();
                let (sn, sb) = glove_paint::chrome::shadow_bytes();
                let (mn, mb) = glove_paint::draw::metal_bytes();
                let (rn, rb) = glove_paint::sysicons::raster_bytes();
                #[cfg(feature = "memstats")]
                tracing::info!("mem rust: vivo {} KB, pico {} KB", kb(crate::memstats::LIVE.load(std::sync::atomic::Ordering::Relaxed)), kb(crate::memstats::PEAK.load(std::sync::atomic::Ordering::Relaxed)));
                tracing::info!(
                    "mem: {rss}; heap total {} KB, em uso {} KB, livre retido {} KB, mmap {} KB; ícones {} KB; sombras {sn} = {} KB; metal {mn} = {} KB; tema {rn} = {} KB; letras {gn} = {} KB",
                    kb(mi.arena), kb(mi.uordblks), kb(mi.fordblks), kb(mi.hblkhd),
                    kb(glove_paint::icons::cache_bytes()), kb(sb), kb(mb), kb(rb), kb(gb)
                );
            }
            // "fardesk W H SCALE": the desk is used from a monitor like that. "fardesk off": the end.
            Some("fardesk") => {
                let mut n = || it.next().and_then(|v| v.parse::<f64>().ok());
                match (n(), n(), n()) {
                    (Some(w), Some(h), Some(s)) => tracing::info!("fardesk: {}", self.far_desk_begin(None, w as i32, h as i32, s)),
                    _ => self.far_desk_end(),
                }
                for w in self.space.elements() {
                    tracing::info!("fardesk: janela {:?} zoom={}", self.space.element_geometry(w), crate::shell::zoom_restore(w).is_some());
                }
            }
            // "fakeout add L A [left]": liga um monitor de mentira à direita do de verdade
            // (ou, com "left", no lugar dele, como principal: o de verdade vai para a direita).
            // "fakeout to": a janela ativa vai para ele. "fakeout remove": ele sai do cabo.
            Some("fakeout") => {
                use smithay::output::{Mode, Output, PhysicalProperties, Scale, Subpixel};
                let real: Vec<Output> = self.space.outputs().filter(|o| Some(*o) != self.debug_output.as_ref()).cloned().collect();
                let Some(real) = real.first().cloned() else { return };
                match it.next() {
                    Some("add") if self.debug_output.is_none() => {
                        let w: i32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(1920);
                        let h: i32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(1080);
                        let left = it.next() == Some("left");
                        self.snapshot_outputs();
                        let out = Output::new("fake-1".into(), PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "Glove".into(), model: "Teste".into() });
                        let mode = Mode { size: (w, h).into(), refresh: 60_000 };
                        let rw = self.space.output_geometry(&real).map_or(1280, |g| g.size.w);
                        let pos = if left { (0, 0) } else { (rw, 0) };
                        out.change_current_state(Some(mode), None, Some(Scale::Integer(1)), Some(pos.into()));
                        self.space.map_output(&out, pos);
                        if left {
                            real.change_current_state(None, None, None, Some((w, 0).into()));
                            self.space.map_output(&real, (w, 0));
                            self.primary_output = Some(out.name());
                        }
                        self.debug_output = Some(out);
                        self.rescue_windows();
                    }
                    Some("to") => {
                        if let (Some(w), Some(g)) = (self.focused_window(), self.debug_output.as_ref().or(self.virtual_output()).and_then(|o| self.space.output_geometry(o))) {
                            let top = crate::shell::deco_top(&w);
                            self.space.map_element(w.clone(), (g.loc.x + 80, g.loc.y + 80 + top), true);
                            self.sync_x11(&w);
                        }
                    }
                    Some("remove") => {
                        if let Some(out) = self.debug_output.take() {
                            self.snapshot_outputs();
                            self.space.unmap_output(&out);
                            real.change_current_state(None, None, None, Some((0, 0).into()));
                            self.space.map_output(&real, (0, 0));
                            self.primary_output = Some(real.name());
                            self.rescue_windows();
                        }
                    }
                    _ => {}
                }
                for w in self.space.elements() {
                    tracing::info!("fakeout: janela {:?} zoom={} cheia={}", self.space.element_geometry(w), crate::shell::zoom_restore(w).is_some(), crate::shell::is_fullscreen(w));
                }
                self.dirty = true;
            }
            // "run comando": abre um programa nesta sessão (como o Dock abriria).
            Some("run") => {
                let cmd = line.splitn(2, ' ').nth(1).unwrap_or("").trim();
                if !cmd.is_empty() {
                    self.spawn(cmd);
                }
            }
            // "shrink": a janela ativa vai para o tamanho mínimo que o app pediu.
            Some("shrink") => {
                if let Some(t) = self.focused_window().and_then(|w| w.toplevel().cloned()) {
                    let min = smithay::wayland::compositor::with_states(t.wl_surface(), |st| {
                        st.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>().current().min_size
                    });
                    t.with_pending_state(|s| s.size = Some(min));
                    t.send_pending_configure();
                    self.dirty = true;
                }
            }
            // "sleepev going|woke": o que o logind avisaria ao suspender e ao voltar.
            Some("sleepev") => match it.next() {
                Some("going") => self.sleep_event(crate::lock::SleepEvent::Going),
                Some("woke") => self.sleep_event(crate::lock::SleepEvent::Woke),
                _ => tracing::info!("sleepev: segurando o repouso = {}", self.sleep_hold.is_some()),
            },
            // "rel DX DY": um movimento relativo, como o do mouse de verdade (o jogo recebe o
            // relativo; com o mouse preso, o ponteiro fica parado).
            Some("rel") => {
                let dx: f64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let dy: f64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let d: Point<f64, Logical> = (dx, dy).into();
                self.relative_mouse_motion(d, d, t as u64 * 1000, t);
            }
            // "idle MIN": finge MIN minutos parado e confere o repouso (o protetor, apagar a
            // tela); o log diz o que aconteceu.
            Some("idle") => {
                let min: u64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                self.debug_idle(min);
            }
            Some("down") => self.on_button(BTN_LEFT, ButtonState::Pressed, t),
            Some("up") => self.on_button(BTN_LEFT, ButtonState::Released, t),
            Some("type") => {
                let text: String = line.splitn(2, ' ').nth(1).unwrap_or("").to_string();
                for ch in text.chars() {
                    let (code, shift) = debug_keycode(&ch.to_string());
                    if code == 0 {
                        continue;
                    }
                    if shift {
                        self.on_key(42 + 8, KeyState::Pressed, t);
                    }
                    self.on_key(code + 8, KeyState::Pressed, t);
                    self.on_key(code + 8, KeyState::Released, t);
                    if shift {
                        self.on_key(42 + 8, KeyState::Released, t);
                    }
                }
            }
            Some("key") => {
                // ex.: "key ctrl+shift+z", "key enter", "key left"
                let combo = it.next().unwrap_or("");
                let parts: Vec<&str> = combo.split('+').collect();
                let mut held = Vec::new();
                for m in &parts[..parts.len().saturating_sub(1)] {
                    let code = match *m {
                        "ctrl" => 29,
                        "shift" => 42,
                        "alt" => 56,
                        "super" => 125,
                        _ => 0,
                    };
                    if code != 0 {
                        self.on_key(code + 8, KeyState::Pressed, t);
                        held.push(code);
                    }
                }
                let (code, _) = debug_keycode(parts.last().copied().unwrap_or(""));
                if code != 0 {
                    self.on_key(code + 8, KeyState::Pressed, t);
                    self.on_key(code + 8, KeyState::Released, t);
                }
                for code in held.into_iter().rev() {
                    self.on_key(code + 8, KeyState::Released, t);
                }
            }
            // "press super" / "release super": segura e solta uma tecla.
            Some(cmd @ ("press" | "release")) => {
                let name = it.next().unwrap_or("");
                let code = match name {
                    "ctrl" => 29,
                    "shift" => 42,
                    "alt" => 56,
                    "super" => 125,
                    k => debug_keycode(k).0,
                };
                if code != 0 {
                    let st = if cmd == "press" { KeyState::Pressed } else { KeyState::Released };
                    self.on_key(code + 8, st, t);
                }
            }
            Some("scroll") => {
                // ex.: "scroll 30" (para baixo) ou "scroll -30"
                let v: f64 = it.next().and_then(|n| n.parse().ok()).unwrap_or(15.0);
                self.on_scroll(&Scroll { wheel: true, by: [0.0, v], ..Scroll::default() }, t);
            }
            // Where the arrow is and what is down, in the log.
            Some("nearby") => self.nearby_log(),
            Some("end") => {
                let w = it.next().unwrap_or("logout").to_string();
                self.end_session(&w);
            }
            Some("mclick") => {
                self.on_button(0x112, ButtonState::Pressed, t);
                self.on_button(0x112, ButtonState::Released, t + 1);
            }
            // Audit (tools/gpu-audit): "profmark NAME" starts a scenario, "profdump" logs its numbers.
            Some("profmark") => crate::prof::mark(it.next().unwrap_or("?")),
            Some("profdump") => crate::prof::dump(),
            // "keydown ctrl" / "keyup ctrl": a modifier held (for a click with it).
            Some(cmd @ ("keydown" | "keyup")) => {
                let code = match it.next().unwrap_or("") {
                    "ctrl" => 29,
                    "shift" => 42,
                    "alt" => 56,
                    "super" => 125,
                    _ => 0,
                };
                if code != 0 {
                    self.on_key(code + 8, if cmd == "keydown" { KeyState::Pressed } else { KeyState::Released }, t);
                }
            }
            Some("rclick") => {
                self.on_button(BTN_RIGHT, ButtonState::Pressed, t);
                self.on_button(BTN_RIGHT, ButtonState::Released, t + 1);
            }
            Some("click") => {
                self.on_button(BTN_LEFT, ButtonState::Pressed, t);
                self.on_button(BTN_LEFT, ButtonState::Released, t + 1);
            }
            _ => {}
        }
    }

    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        use InputEvent as E;
        // The arrow is on another computer: a gesture is not for this one.
        if self.nearby.away()
            && matches!(event, E::GestureSwipeBegin { .. } | E::GestureSwipeUpdate { .. } | E::GestureSwipeEnd { .. } | E::GesturePinchBegin { .. } | E::GesturePinchUpdate { .. } | E::GesturePinchEnd { .. } | E::PointerMotionAbsolute { .. })
        {
            return;
        }
        match event {
            InputEvent::Keyboard { event, .. } => {
                let (k, state) = (&self.config.keyboard, event.state());
                let slash_down = || self.seat.get_keyboard().is_some_and(|kb| kb.pressed_keys().iter().any(|c| c.raw() == crate::thinkpad::SLASH));
                let code = crate::thinkpad::key(event.key_code().raw(), state == KeyState::Pressed, || event.device().name(), &k.layout, &k.variant, slash_down);
                self.on_key(code, state, event.time_msec());
            }
            InputEvent::PointerMotionAbsolute { event, .. } => {
                let Some(output) = self.primary() else { return };
                let Some(geo) = self.space.output_geometry(output) else { return };
                let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
                self.on_motion(pos, event.time_msec());
            }
            // Mouse e touchpad de verdade (sessão própria): movimento relativo.
            InputEvent::PointerMotion { event, .. } => {
                // Hidden while typing (or over a game, standing still): a real move brings the
                // arrow back, not the jitter of a finger resting on the touchpad. Only the arrow:
                // every move goes the one way, with the relative motion and through the game's
                // lock. (A path of its own for the small moves sent the pointer's place alone,
                // past the lock, and a game's camera jumped when keys and the mouse went
                // together.)
                let mut quiet = false;
                if self.typing_hide || self.game_cursor_hidden {
                    let d = event.delta();
                    let moved = TYPING_MOVED.get() + (d.x * d.x + d.y * d.y).sqrt();
                    TYPING_MOVED.set(moved);
                    quiet = moved < 12.0;
                }
                // Pode passar de um monitor para o outro; nunca sai de todos. O app sob o
                // ponteiro recebe o movimento relativo; um jogo que prendeu o mouse o
                // segura (`pointer_lock`).
                QUIET_MOTION.set(quiet);
                self.relative_mouse_motion(event.delta(), event.delta_unaccel(), event.time(), event.time_msec());
                QUIET_MOTION.set(false);
            }
            InputEvent::PointerButton { event, .. } => self.on_button(event.button_code(), event.state(), event.time_msec()),
            // Gestos do touchpad (sessão própria): somados até o fim e decididos ao soltar.
            InputEvent::GestureSwipeBegin { event } => self.gesture_begin(crate::gestos::Kind::Swipe, event.fingers()),
            InputEvent::GestureSwipeUpdate { event } => self.gesture_swipe(event.delta_x(), event.delta_y()),
            InputEvent::GestureSwipeEnd { event } => self.gesture_end(event.cancelled()),
            // A pinch the system does not take (two fingers) goes to the window under the
            // pointer: zoom in the apps.
            InputEvent::GesturePinchBegin { event } => {
                self.gesture_begin(crate::gestos::Kind::Pinch, event.fingers());
                if self.gesto.is_none()
                    && !self.locked()
                    && let Some(p) = self.seat.get_pointer()
                {
                    PINCH_TO_APP.set(true);
                    p.gesture_pinch_begin(self, &smithay::input::pointer::GesturePinchBeginEvent { serial: SERIAL_COUNTER.next_serial(), time: event.time_msec(), fingers: event.fingers() });
                }
            }
            InputEvent::GesturePinchUpdate { event } => {
                self.gesture_pinch(event.delta_x(), event.delta_y(), event.scale());
                if PINCH_TO_APP.get()
                    && let Some(p) = self.seat.get_pointer()
                {
                    p.gesture_pinch_update(self, &smithay::input::pointer::GesturePinchUpdateEvent { time: event.time_msec(), delta: (event.delta_x(), event.delta_y()).into(), scale: event.scale(), rotation: event.rotation() });
                }
            }
            InputEvent::GesturePinchEnd { event } => {
                if PINCH_TO_APP.replace(false)
                    && let Some(p) = self.seat.get_pointer()
                {
                    p.gesture_pinch_end(self, &smithay::input::pointer::GesturePinchEndEvent { serial: SERIAL_COUNTER.next_serial(), time: event.time_msec(), cancelled: event.cancelled() });
                }
                self.gesture_end(event.cancelled());
            }
            InputEvent::SwitchToggle { event } => {
                use smithay::backend::input::{Switch, SwitchState, SwitchToggleEvent};
                if event.switch() == Some(Switch::Lid) {
                    self.lid(event.state() == SwitchState::On);
                }
            }
            InputEvent::PointerAxis { event, .. } => {
                let source = event.source();
                // Na sessão própria quem inverte é o libinput (mouse e touchpad separados).
                let sign = if self.nested && self.config.pointer.natural_scroll { -1.0 } else { 1.0 };
                // Velocidade de rolagem das Preferências (só nos valores contínuos;
                // os "cliques" da roda continuam sendo um clique cada).
                let speed = self.config.pointer.scroll_speed.clamp(0.25, 4.0);
                let axes = [Axis::Horizontal, Axis::Vertical];
                let finger = source == AxisSource::Finger;
                let scroll = Scroll {
                    finger,
                    wheel: matches!(source, AxisSource::Wheel | AxisSource::WheelTilt),
                    by: axes.map(|a| sign * speed * event.amount(a).unwrap_or_else(|| event.amount_v120(a).unwrap_or(0.0) * 15.0 / 120.0)),
                    v120: axes.map(|a| event.amount_v120(a).map(|d| (sign * d) as i32)),
                    stop: axes.map(|a| finger && event.amount(a) == Some(0.0)),
                };
                self.on_scroll(&scroll, event.time_msec());
            }
            _ => {}
        }
    }

    /// The wheel or two fingers, of this computer or of another one (nearby.rs).
    pub(crate) fn on_scroll(&mut self, s: &Scroll, time: u32) {
        if !self.nearby.remote() && self.nearby_scroll(s) {
            return;
        }
        self.show_after_typing();
        if self.note_input() || self.locked() {
            return;
        }
        let [across, down] = s.by;
        // A pilha de Downloads sob o mouse: a rolagem é dela.
        if self.pilha.is_some() {
            let pos = self.seat.get_pointer().map(|p| p.current_location());
            if pos.is_some_and(|pos| self.pilha_over(pos)) {
                self.pilha_scroll(down + across);
                return;
            }
        }
        // Central de avisos aberta: a rolagem é dela.
        if self.avisos.center.is_some() {
            self.avisos_scroll(down);
            return;
        }
        // Grade aberta: a rolagem troca de página (vertical ou horizontal).
        if self.grade_active() {
            self.grade_scroll(down + across);
            return;
        }
        let source = if s.finger { AxisSource::Finger } else if s.wheel { AxisSource::Wheel } else { AxisSource::Continuous };
        let mut frame = AxisFrame::new(time).source(source);
        for (k, axis) in [Axis::Horizontal, Axis::Vertical].into_iter().enumerate() {
            if s.by[k] != 0.0 {
                frame = frame.value(axis, s.by[k]);
                if let Some(d) = s.v120[k] {
                    frame = frame.v120(axis, d);
                }
            }
            if s.stop[k] {
                frame = frame.stop(axis);
            }
        }
        let pointer = self.seat.get_pointer().unwrap();
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    pub(crate) fn on_key(&mut self, code: u32, state: KeyState, time: u32) {
        if self.nearby_key(code, state) {
            return;
        }
        self.on_key_inner(code, state, time);
        // Um atalho do Glove (Exposé, Grade, um menu, a troca de apps) solta na hora o mouse
        // que um jogo prendeu e devolve as teclas que ele pediu.
        if self.pointer_constrained() {
            self.update_pointer_constraint();
        }
        self.update_key_inhibit();
    }

    fn on_key_inner(&mut self, code: u32, state: KeyState, time: u32) {
        // Tela de encerramento: nada mais responde.
        if self.ending_screen_shown() {
            return;
        }
        if state == KeyState::Pressed {
            self.note_input();
        }
        // Iniciando sessão: as teclas esperam a mesa aparecer.
        if self.startup_covering() {
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        let keyboard = self.seat.get_keyboard().unwrap();
        let action = keyboard.input::<Option<KeyAction>, _>(self, code.into(), state, serial, time, |st, mods, handle| {
            if state == KeyState::Released {
                // Soltou o Super com a troca de apps aberta: troca (depois de entregar a tecla).
                if st.switcher.is_some() && !mods.logo && !(st.nested && mods.alt) {
                    st.switcher_commit = true;
                }
                // Soltou o modificador do atalho com a faixa das janelas aberta: troca.
                if st.win_switcher.is_some() && !mods.alt && !mods.logo && !mods.ctrl {
                    st.win_switcher_commit = true;
                }
                if let Some(i) = st.suppressed_keys.iter().position(|k| *k == code) {
                    st.suppressed_keys.remove(i);
                    return FilterResult::Intercept(None);
                }
                return FilterResult::Forward;
            }
            // Scroll Lock: no keyboard layout switches it, so it is switched here.
            if handle.modified_sym().raw() == 0xff14 {
                st.scroll_lock_pressed();
            }
            // Typing text (a letter, digit, space, Backspace, Enter; no Ctrl, Alt or Super)
            // hides the arrow until the mouse moves; shortcuts and arrows keep it.
            let sym = handle.modified_sym();
            let text_key = sym.key_char().is_some_and(|c| !c.is_control() || c == '\r' || c == '\x08')
                || matches!(sym.raw(), 0xff08 | 0xff0d | 0xff8d | 0xffff);
            // Not over a game or an X11 window (Proton, Wine): W, A, S, D are not typing, and
            // the arrow is the game's.
            if text_key && !mods.ctrl && !mods.alt && !mods.logo && !st.pointer_held() && !st.game_mode_on() && !st.focused_is_x11() {
                st.hide_for_typing();
            }
            // Ctrl+Alt+F1…F12 (o xkb já entrega como XF86Switch_VT_N).
            let vt = handle.modified_sym().raw();
            if !st.nested && (0x1008FE01..=0x1008FE0C).contains(&vt) {
                st.suppressed_keys.push(code);
                // Not from another computer: the screen here would go without who sees it.
                let vt = (!st.nearby.remote()).then_some(KeyAction::Vt((vt - 0x1008FE00) as i32));
                return FilterResult::Intercept(vt);
            }
            // Tela de login: nenhum atalho; tudo vai para o app de login.
            if st.greeter {
                return FilterResult::Forward;
            }
            // Super+Esc solta o mouse que um jogo prendeu e devolve os atalhos que ele
            // tomou (nenhum app pega esta tecla).
            if mods.logo && handle.modified_sym().raw() == 0xff1b {
                let mouse = st.release_pointer_constraint();
                let keys = st.release_key_inhibit();
                let notice = match (mouse, keys) {
                    (true, true) => Some(glove_config::tr!("O mouse e os atalhos estão livres")),
                    (true, false) => Some(glove_config::tr!("O mouse está livre")),
                    (false, true) => Some(glove_config::tr!("Os atalhos do Glove voltaram")),
                    _ => None,
                };
                if let Some(n) = notice {
                    st.show_text_notice(n.to_string());
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(None);
                }
            }
            // Nome da tecla sem modificadores (independe do layout para letras).
            let raw = handle.raw_latin_sym_or_raw_current_sym().unwrap_or_else(|| handle.modified_sym());
            let name = smithay::input::keyboard::xkb::keysym_get_name(raw).to_lowercase();
            // Teclas de volume e brilho (valem sempre).
            let media = match name.as_str() {
                "xf86audioraisevolume" => Some(KeyAction::VolumeUp),
                "xf86audiolowervolume" => Some(KeyAction::VolumeDown),
                "xf86audiomute" => Some(KeyAction::Mute),
                // Ctrl + brilho da tela = luz do teclado (como no Chromebook e no Mide).
                "xf86monbrightnessup" if mods.ctrl => Some(KeyAction::KbdLightUp),
                "xf86monbrightnessdown" if mods.ctrl => Some(KeyAction::KbdLightDown),
                "xf86monbrightnessup" => Some(KeyAction::BrightnessUp),
                "xf86monbrightnessdown" => Some(KeyAction::BrightnessDown),
                "xf86kbdbrightnessup" => Some(KeyAction::KbdLightUp),
                "xf86kbdbrightnessdown" => Some(KeyAction::KbdLightDown),
                "xf86kbdlightonoff" => Some(KeyAction::KbdLightToggle),
                _ => None,
            };
            if media.is_some() {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(media);
            }
            // Bloqueada: toda tecla vai para o campo de senha (nada para os apps,
            // nenhum atalho; só a troca de console e as de volume/brilho, acima).
            if st.lock.is_some() {
                let k = match name.as_str() {
                    "backspace" => Some(crate::lock::LockKey::Backspace),
                    "return" | "kp_enter" => Some(crate::lock::LockKey::Enter),
                    "escape" => Some(crate::lock::LockKey::Escape),
                    _ => handle.modified_sym().key_char().map(crate::lock::LockKey::Char),
                };
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(k.map(KeyAction::LockKey));
            }
            // Um jogo recebe todas as teclas (`inhibit`): só Forçar Encerrar fica com o
            // Glove (além de Super+Esc, da troca de console e de volume e brilho, acima).
            if st.keys_inhibited() {
                let force_quit = (mods.ctrl && mods.alt && name == "delete")
                    || st.bindings.iter().any(|b| b.action == KeyAction::ForceQuit && b.key == name && b.ctrl == mods.ctrl && b.shift == mods.shift && b.logo == mods.logo && b.alt == mods.alt);
                if force_quit {
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(Some(KeyAction::ForceQuit));
                }
                return FilterResult::Forward;
            }
            // Troca de apps aberta: as teclas são dela.
            if st.switcher.is_some() {
                use crate::switcher::SwitcherKey as K;
                let k = match name.as_str() {
                    "tab" | "iso_left_tab" if mods.shift => Some(K::Prev),
                    "tab" | "right" => Some(K::Next),
                    "iso_left_tab" | "left" => Some(K::Prev),
                    "q" => Some(K::Quit),
                    "h" => Some(K::Hide),
                    "escape" => Some(K::Cancel),
                    _ => None,
                };
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(k.map(KeyAction::Switcher));
            }
            // Faixa das janelas do app aberta: as teclas são dela.
            if st.win_switcher.is_some() {
                use crate::switcher::SwitcherKey as K;
                let k = match name.as_str() {
                    "tab" | "iso_left_tab" if mods.shift => Some(K::Prev),
                    "tab" | "right" => Some(K::Next),
                    "iso_left_tab" | "left" => Some(K::Prev),
                    "q" => Some(K::Quit),
                    "escape" => Some(K::Cancel),
                    "return" | "kp_enter" => Some(K::Commit),
                    _ => None,
                };
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(k.map(KeyAction::WinSwitcher));
            }
            // Super+Shift+Tab: abre voltando.
            if (mods.logo || (st.nested && mods.alt)) && mods.shift && matches!(name.as_str(), "tab" | "iso_left_tab") {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::SwitcherBack));
            }
            // Escolhendo a área da captura: Esc cancela.
            if st.region.is_some() && name == "escape" {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::RegionEsc));
            }
            // Painel aberto: F12 fecha; as outras teclas vão para o widget escolhido.
            if st.dashboard.open && !mods.logo && !(st.nested && mods.alt) {
                if name == "f12" {
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(Some(KeyAction::Dashboard));
                }
                let ch = handle.modified_sym().key_char();
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(crate::desk::desk_key_of(&name, ch, mods.ctrl, mods.shift, true).map(KeyAction::DashKey));
            }
            // Central de avisos: Esc fecha.
            if st.avisos.center.is_some() && name == "escape" {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::AvisosClose));
            }
            // Grade de apps aberta: o texto vai para a busca; as teclas F seguem
            // para os atalhos (F4 fecha, F12 troca pelo Painel…).
            if st.grade.open && !mods.logo && !mods.ctrl && !(st.nested && mods.alt) {
                use crate::grade::GradeKey as G;
                let fkey = name.len() > 1 && name.starts_with('f') && name[1..].chars().all(|c| c.is_ascii_digit());
                if !fkey {
                    let k = match name.as_str() {
                        "left" | "kp_left" => Some(G::Move(-1, 0)),
                        "right" | "kp_right" => Some(G::Move(1, 0)),
                        "up" | "kp_up" => Some(G::Move(0, -1)),
                        "down" | "kp_down" => Some(G::Move(0, 1)),
                        "prior" | "kp_prior" => Some(G::Page(-1)),
                        "next" | "kp_next" => Some(G::Page(1)),
                        "backspace" => Some(G::Backspace),
                        "return" | "kp_enter" => Some(G::Enter),
                        "escape" => Some(G::Escape),
                        _ => handle.modified_sym().key_char().map(G::Char),
                    };
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(k.map(KeyAction::GradeKey));
                }
            }
            // Exposé: Esc volta.
            if st.expose.is_some() && name == "escape" {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::ExposeEsc));
            }
            // Quick Search open: Ctrl+Enter, Ctrl+K, Ctrl+Y and Ctrl+P are the panel's.
            if st.search.open && mods.ctrl && !mods.logo && !mods.alt && !mods.shift {
                use crate::search::SearchCmd;
                let k = match name.as_str() {
                    "return" | "kp_enter" => Some(SearchCmd::Second),
                    "k" => Some(SearchCmd::Actions),
                    "y" => Some(SearchCmd::QuickLook),
                    "p" => Some(SearchCmd::Filter),
                    // Ctrl+1 … Ctrl+9 and Ctrl+0: the pinned copies of the clipboard history.
                    d if st.search.on_clipboard() && d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => Some(SearchCmd::Pinned((d.as_bytes()[0] - b'0' + 9) as usize % 10)),
                    _ => None,
                };
                if let Some(k) = k {
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(Some(KeyAction::SearchCmd(k)));
                }
            }
            // Busca Rápida aberta: o texto vai para o campo (atalhos com Super/Ctrl seguem).
            if st.search.open && !mods.logo && !mods.ctrl && !(st.nested && mods.alt) {
                let k = match name.as_str() {
                    "up" => Some(KeyAction::SearchMove(-1)),
                    "down" => Some(KeyAction::SearchMove(1)),
                    "tab" => Some(KeyAction::SearchCmd(crate::search::SearchCmd::Tab)),
                    "left" if st.search.grid() => Some(KeyAction::SearchCmd(crate::search::SearchCmd::Side(-1))),
                    "right" if st.search.grid() => Some(KeyAction::SearchCmd(crate::search::SearchCmd::Side(1))),
                    "backspace" => Some(KeyAction::SearchKey(crate::lock::LockKey::Backspace)),
                    "return" | "kp_enter" => Some(KeyAction::SearchKey(crate::lock::LockKey::Enter)),
                    "escape" => Some(KeyAction::SearchKey(crate::lock::LockKey::Escape)),
                    _ => handle.modified_sym().key_char().map(|c| KeyAction::SearchKey(crate::lock::LockKey::Char(c))),
                };
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(k);
            }
            // Pilha de Downloads aberta (sem menu por cima): em grade, o texto vai para a
            // busca dela (atalhos com Super/Ctrl seguem); Esc fecha.
            if st.pilha_grid() && st.chrome.menu.is_none() && !mods.logo && !mods.ctrl && !(st.nested && mods.alt) {
                let k = match name.as_str() {
                    "backspace" => Some(KeyAction::StackKey(crate::lock::LockKey::Backspace)),
                    "return" | "kp_enter" => Some(KeyAction::StackKey(crate::lock::LockKey::Enter)),
                    "escape" => Some(KeyAction::StackKey(crate::lock::LockKey::Escape)),
                    _ => handle.modified_sym().key_char().filter(|c| !c.is_control()).map(|c| KeyAction::StackKey(crate::lock::LockKey::Char(c))),
                };
                if k.is_some() {
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(k);
                }
            }
            if st.pilha.is_some() && st.chrome.menu.is_none() && name == "escape" {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::StackClose));
            }
            // A menu open: the shortcuts of screenshots and recordings still work (the menu
            // goes in the picture, as on the Mac).
            if st.chrome.menu.is_some() {
                let capture = st
                    .bindings
                    .iter()
                    .find_map(|b| (b.key == name && b.ctrl == mods.ctrl && b.shift == mods.shift && b.logo == mods.logo && b.alt == mods.alt).then_some(b.action))
                    .filter(|a| matches!(a, KeyAction::Screenshot | KeyAction::ScreenshotArea | KeyAction::RecordScreen | KeyAction::RecordArea | KeyAction::RecordToggle));
                if capture.is_some() {
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(capture);
                }
            }
            // Menu aberto: as teclas são dele (setas, Enter, Esc).
            if st.chrome.menu.is_some() {
                let k = match name.as_str() {
                    "up" | "kp_up" => MenuKey::Up,
                    "down" | "kp_down" => MenuKey::Down,
                    "left" | "kp_left" => MenuKey::Left,
                    "right" | "kp_right" => MenuKey::Right,
                    "return" | "kp_enter" | "space" => MenuKey::Activate,
                    "escape" => MenuKey::Close,
                    _ if mods.ctrl && name == "f2" => MenuKey::Close,
                    _ => MenuKey::Other,
                };
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::Menu(k)));
            }
            // Painel Forçar Encerrar: setas, Enter e Esc são dele.
            if st.force_quit.is_some() && !mods.ctrl && !mods.alt && !mods.logo {
                let k = match name.as_str() {
                    "up" => Some("up"),
                    "down" => Some("down"),
                    "return" | "kp_enter" => Some("return"),
                    "escape" => Some("escape"),
                    _ => None,
                };
                if let Some(k) = k {
                    st.suppressed_keys.push(code);
                    return FilterResult::Intercept(Some(KeyAction::ForceQuitKey(k)));
                }
            }
            // Ctrl+F2: barra de menu pelo teclado (como no Mac OS X).
            if mods.ctrl && !mods.alt && !mods.shift && !mods.logo && name == "f2" {
                st.suppressed_keys.push(code);
                return FilterResult::Intercept(Some(KeyAction::MenuBar));
            }
            // Primeiro o atalho exato (Super+Alt+espaço não vira Super+espaço).
            let exact = st.bindings.iter().find_map(|b| (b.key == name && b.ctrl == mods.ctrl && b.shift == mods.shift && b.logo == mods.logo && b.alt == mods.alt).then_some(b.action));
            let action = exact.or_else(|| {
                st.bindings.iter().find_map(|b| {
                    // Dentro de outro desktop o Super costuma ser capturado: Alt vale como Super.
                    let logo_ok = if b.logo { mods.logo || (st.nested && mods.alt && !b.alt) } else { !mods.logo };
                    let alt_ok = if b.logo && st.nested && !b.alt { true } else { b.alt == mods.alt };
                    (b.key == name && b.ctrl == mods.ctrl && b.shift == mods.shift && logo_ok && alt_ok).then_some(b.action)
                })
            });
            match action {
                Some(a) => {
                    st.suppressed_keys.push(code);
                    FilterResult::Intercept(Some(a))
                }
                // Mesa em foco (nenhuma janela): as teclas do Arquivos valem para ela.
                None if st.desk_active() && !mods.alt && !mods.logo => {
                    let ch = handle.modified_sym().key_char();
                    match crate::desk::desk_key_of(&name, ch, mods.ctrl, mods.shift, st.desk.rename.is_some()) {
                        Some(k) => {
                            st.suppressed_keys.push(code);
                            FilterResult::Intercept(Some(KeyAction::Desk(k)))
                        }
                        None => FilterResult::Forward,
                    }
                }
                None => FilterResult::Forward,
            }
        });

        if std::mem::take(&mut self.switcher_commit) {
            self.switcher_key(crate::switcher::SwitcherKey::Commit);
        }
        if std::mem::take(&mut self.win_switcher_commit) {
            self.win_switcher_key(crate::switcher::SwitcherKey::Commit);
        }
        // Tecla entregue a um app: aproveita para ver se ele responde.
        if state == KeyState::Pressed && action.as_ref().is_some_and(|a| a.is_none()) {
            if let Some(w) = self.focused_window() {
                self.ping_window(&w);
            }
        }
        match action.flatten() {
            Some(KeyAction::Terminal) => {
                let t = self.config.terminal.clone();
                self.spawn(&t);
            }
            Some(KeyAction::Close) => {
                if let Some(w) = self.focused_window() {
                    self.close_window(&w);
                }
            }
            Some(KeyAction::Minimize) => {
                if let Some(w) = self.focused_window() {
                    self.minimize_window(&w);
                }
            }
            Some(KeyAction::Cycle) => self.switcher_open_or_next(false),
            Some(KeyAction::SwitcherBack) => self.switcher_open_or_next(true),
            Some(KeyAction::Switcher(k)) => self.switcher_key(k),
            Some(KeyAction::Zoom) => {
                if let Some(w) = self.focused_window() {
                    self.toggle_zoom(&w);
                }
            }
            Some(KeyAction::Preferences) => self.open_preferences(),
            Some(KeyAction::Screenshot) => self.request_screenshot(),
            Some(KeyAction::ScreenshotArea) => self.start_region_shot(false, false),
            Some(KeyAction::ClipboardHistory) => self.open_clipboard_search(),
            Some(KeyAction::PasteSequence) => self.clip_paste_next(),
            Some(KeyAction::EmojiPicker) => self.open_emoji_search(),
            Some(KeyAction::Snippets) => self.open_snippets_search(),
            Some(KeyAction::Tile(t)) => self.tile_window(t),
            Some(KeyAction::RecordScreen) => self.gravar_tela(),
            Some(KeyAction::RecordArea) => self.gravar_area(false),
            Some(KeyAction::RecordToggle) => self.gravar_alternar(),
            Some(KeyAction::RegionEsc) => self.cancel_region(),
            Some(KeyAction::Hide) => {
                if let Some(pid) = self.focused_pid() {
                    self.hide_pid(pid);
                }
            }
            Some(KeyAction::HideOthers) => {
                if let Some(pid) = self.focused_pid() {
                    self.hide_others(pid);
                }
            }
            Some(KeyAction::ForceQuit) => self.run_menu_action(crate::shell::MenuAction::ForceQuit),
            Some(KeyAction::Quit) => self.loop_signal.stop(),
            Some(KeyAction::Vt(n)) => self.vt_request = Some(n),
            Some(KeyAction::MenuBar) => self.open_menubar_by_key(),
            Some(KeyAction::Lock) => self.lock_screen(),
            Some(KeyAction::ZoomToggle) => self.change_access(|a| a.zoom = !a.zoom),
            Some(KeyAction::ZoomIn) => self.change_access(|a| {
                a.zoom = true;
                a.zoom_level = (a.zoom_level * 1.25).min(8.0);
            }),
            Some(KeyAction::ZoomOut) => self.change_access(|a| {
                a.zoom_level = (a.zoom_level / 1.25).max(1.0);
                if a.zoom_level < 1.05 {
                    a.zoom = false;
                    a.zoom_level = 2.0;
                }
            }),
            Some(KeyAction::InvertColors) => self.change_access(|a| a.invert = !a.invert),
            Some(KeyAction::InputNext) => {
                if let Some((l, v)) = glove_config::next_layout(&self.config.keyboard) {
                    self.set_layout(&l, &v);
                }
            }
            Some(KeyAction::Search) => self.toggle_search(),
            Some(KeyAction::ExposeAll) => self.toggle_expose(crate::expose::ExposeMode::All),
            Some(KeyAction::ExposeApp) => self.toggle_expose(crate::expose::ExposeMode::App),
            Some(KeyAction::ExposeDesktop) => self.toggle_expose(crate::expose::ExposeMode::Desktop),
            Some(KeyAction::ExposeEsc) => self.leave_expose(None),
            Some(KeyAction::SearchKey(k)) => self.search_key(k),
            Some(KeyAction::StackClose) => self.close_pilha(),
            Some(KeyAction::StackKey(k)) => self.pilha_key(k),
            Some(KeyAction::Desk(k)) => self.desk_key(k),
            Some(KeyAction::Dashboard) => self.toggle_dashboard(),
            Some(KeyAction::Grade) => self.toggle_grade(),
            Some(KeyAction::AvisosClose) => self.toggle_avisos_center(),
            Some(KeyAction::Fullscreen) => self.toggle_fullscreen_focused(),
            // No Exposé, troca de mesa e continua nele (as janelas deslizam).
            Some(KeyAction::VirtualDesk(d, false)) if self.expose.as_ref().is_some_and(|e| e.mode == crate::expose::ExposeMode::All && !e.is_leaving()) => {
                let j = self.mesas.cur as i32 + d;
                if j < 0 {
                    self.show_desk_hud();
                } else {
                    self.expose_go_desk(j as usize);
                }
            }
            Some(KeyAction::VirtualDesk(d, carry)) => self.step_desk(d, carry),
            Some(KeyAction::GradeKey(k)) => self.grade_key(k),
            Some(KeyAction::CycleWindows) => self.win_switcher_open_or_next(false),
            Some(KeyAction::WinSwitcher(k)) => self.win_switcher_key(k),
            Some(KeyAction::DashKey(k)) => self.dashboard_key(k),
            Some(KeyAction::SearchMove(d)) => self.search_move(d),
            Some(KeyAction::SearchCmd(c)) => self.search_cmd(c),
            Some(KeyAction::LockKey(k)) => self.lock_key(k),
            Some(KeyAction::Menu(k)) => self.menu_key(k),
            Some(KeyAction::VolumeUp) => self.step_volume(1.0),
            Some(KeyAction::VolumeDown) => self.step_volume(-1.0),
            Some(KeyAction::Mute) => self.toggle_mute(),
            Some(KeyAction::BrightnessUp) => self.step_brightness(1.0),
            Some(KeyAction::BrightnessDown) => self.step_brightness(-1.0),
            Some(KeyAction::KbdLightUp) => self.step_kbd_light(Some(true)),
            Some(KeyAction::KbdLightDown) => self.step_kbd_light(Some(false)),
            Some(KeyAction::KbdLightToggle) => self.step_kbd_light(None),
            Some(KeyAction::ForceQuitKey(k)) => {
                self.force_quit_key(k);
            }
            None => {}
        }
    }

    pub(crate) fn update_hover(&mut self, pos: Point<f64, Logical>) {
        self.camera_motion(pos);
        if self.shot_thumb.is_some() {
            self.shot_thumb_motion(pos);
        }
        // Arrastando o controle de volume: segue o mouse mesmo fora dele.
        if self.control.as_ref().is_some_and(|c| c.drag.is_some()) {
            let x = (pos.x - self.control.as_ref().unwrap().origin.x as f64) as f32;
            self.control_drag(x, false);
        }
        if self.extras.slider.as_ref().is_some_and(|s| s.dragging) {
            let x = (pos.x - self.extras.slider.as_ref().unwrap().origin.x as f64) as f32;
            self.volume_slider_drag(x, false);
            return;
        }
        if self.extras.slider.is_some() {
            self.volume_slider_hover(pos);
        }
        // The mouse on the Dock of another monitor: that one becomes the live Dock (each
        // monitor has its own, with the windows minimized there).
        if let Some(a) = self.dock_area_under(pos) {
            if Some(a) != self.live_dock_area() {
                self.chrome.dock_zoom_area = Some(a);
                self.chrome.dock_hover = None;
                self.prepare_dock();
                self.dirty = true;
            }
        }
        let hit = self.hit_test(pos);

        // Borda de janela que redimensiona: a seta vira a de duas pontas.
        let edge = match &hit {
            Hit::Resize(_, e) => Some(*e),
            _ => None,
        };
        if edge != self.resize_hover {
            self.resize_hover = edge;
            self.dirty = true;
        }

        // Menu aberto
        // Menu aberto: passar sobre outro título troca de menu (como na época).
        if let (Some(cur), Hit::MenuBar { target: Some(t) }) = (self.chrome.menu.as_ref().map(|m| m.target), &hit) {
            if *t != cur {
                self.open_bar_menu(*t);
            }
        }
        if let Some(m) = &mut self.chrome.menu {
            match &hit {
                Hit::Menu(l, i) => self.menu_hover(*l, *i),
                _ => {
                    // Fora dos menus: apaga só o realce do painel mais interno (os
                    // outros continuam marcando o item que abriu o submenu).
                    if let Some(lv) = m.levels.last_mut() {
                        if lv.hover.take().is_some() {
                            self.dirty = true;
                        }
                    }
                }
            }
        }

        // Pilha de Downloads: o item sob o mouse acende.
        if self.pilha.is_some() {
            let part = if let Hit::Stack(p) = hit { p } else { None };
            self.pilha_motion(part);
        }

        // Busca Rápida: o mouse escolhe a linha.
        if let Hit::Search(Some(i)) = hit {
            if self.search.selected != Some(i) {
                self.search.selected = Some(i);
                self.dirty = true;
            }
        }

        // Painel Forçar Encerrar: realce dos botões da barra de título.
        let fq_hover = matches!(hit, Hit::ForceQuit(chrome::FqHit::Title(_)));
        if let Some(fq) = &mut self.force_quit {
            if fq.title_hover != fq_hover {
                fq.title_hover = fq_hover;
                self.dirty = true;
            }
        }

        // App travado sob o mouse: cursor de espera (e um ping de vez em quando).
        let under = match &hit {
            Hit::Client(w) | Hit::Title { window: w, .. } => Some(w.clone()),
            _ => None,
        };
        if let Some(w) = &under {
            self.ping_window(w);
        }
        self.update_wait_cursor(under.as_ref());

        // Dock (ampliação segue o mouse); no Dock de um monitor extra, pelo ponto
        // equivalente no principal.
        let cpos = self.chrome_translate(pos).map(|t| t.0).unwrap_or(pos);
        match &hit {
            Hit::Dock(i) => {
                self.chrome.dock_zoom_area = self.output_rect_at(pos);
                let d = self.chrome.dock_pos();
                let (lx, ly) = ((cpos.x - d.x as f64) as f32, (cpos.y - d.y as f64) as f32);
                // Ao longo do Dock: x embaixo, y nas laterais.
                let along = if self.chrome.dock_side.vertical() { ly } else { lx };
                self.chrome.dock_hover_x = Some(along);
                self.chrome.dock_last_x = along;
                self.chrome.animate_dock_zoom(1.0);
                // Recalcula já para o item sob o mouse ficar certo.
                self.prepare_dock();
                let d = self.chrome.dock_pos();
                let idx = self
                    .chrome
                    .dock_layout
                    .as_ref()
                    .and_then(|l| chrome::dock_item_at(l, (cpos.x - d.x as f64) as f32, (cpos.y - d.y as f64) as f32))
                    .or(*i);
                self.chrome.dock_hover = idx;
                self.dirty = true;
            }
            _ => {
                if self.chrome.dock_hover_x.take().is_some() {
                    self.chrome.dock_hover = None;
                    self.chrome.animate_dock_zoom(0.0);
                    self.dirty = true;
                }
            }
        }

        // Ocultar automaticamente: aparece com o mouse na borda, some ao sair.
        if self.config.dock.autohide {
            // A borda do monitor do mouse (com o Dock em todos) ou a do principal.
            let (w, h) = self.output_size();
            let principal = self.primary().and_then(|o| self.space.output_geometry(o));
            let tela_area = self
                .output_rect_at(pos)
                .filter(|_| self.config.monitor.dock_all)
                .or(principal)
                .unwrap_or(smithay::utils::Rectangle::new((0, 0).into(), (w, h).into()));
            let tela = tela_area.to_f64();
            let at_edge = match self.chrome.dock_side {
                chrome::DockSide::Bottom => pos.y >= tela.loc.y + tela.size.h - 2.0,
                chrome::DockSide::Left => pos.x <= tela.loc.x + 1.0,
                chrome::DockSide::Right => pos.x >= tela.loc.x + tela.size.w - 2.0,
            };
            // Revelado na borda de outro monitor: passa para lá (sobe só ali, do zero).
            let reveal = (Some(tela_area) != principal).then_some(tela_area);
            // The hidden Dock comes up after the mouse rests a moment on the edge (as on the
            // Mac); already up (or coming up) here, the edge keeps it.
            const REVEAL_DELAY: std::time::Duration = std::time::Duration::from_millis(500);
            let showing = self.chrome.dock_hide_anim.map(|a| a.1).unwrap_or(self.chrome.dock_hide) < 0.5 && reveal == self.chrome.dock_reveal;
            let edge_ok = if at_edge {
                let since = *self.chrome.dock_edge_since.get_or_insert_with(std::time::Instant::now);
                let ok = showing || since.elapsed() >= REVEAL_DELAY;
                if !ok && !self.chrome.dock_edge_timer {
                    // The mouse may stay still: check again when the moment is over.
                    self.chrome.dock_edge_timer = true;
                    let wait = REVEAL_DELAY.saturating_sub(since.elapsed()) + std::time::Duration::from_millis(5);
                    let _ = self.loop_handle.insert_source(smithay::reexports::calloop::timer::Timer::from_duration(wait), |_, _, data| {
                        let st = &mut data.state;
                        st.chrome.dock_edge_timer = false;
                        let p = st.pointer_pos;
                        st.update_hover(p);
                        smithay::reexports::calloop::timer::TimeoutAction::Drop
                    });
                }
                ok
            } else {
                self.chrome.dock_edge_since = None;
                false
            };
            if edge_ok && reveal != self.chrome.dock_reveal {
                self.chrome.dock_reveal = reveal;
                self.chrome.dock_hide = 1.0;
                self.chrome.dock_hide_anim = None;
            }
            // The Downloads stack open from the Dock keeps it in view until it closes.
            let pointer_keep = edge_ok || matches!(hit, Hit::Dock(_)) || self.dock_menu_open() || self.pilha.is_some() || self.chrome.dock_pressed.is_some();
            self.chrome.dock_keep_pointer = pointer_keep;
            // Intellihide: with no window in its place, it stays in view.
            let keep = pointer_keep || (self.config.dock.smart_hide && !self.dock_blocked());
            self.chrome.animate_dock_hide(if keep { 0.0 } else { 1.0 });
            self.dirty = true;
        }

        // Símbolos nos botões da janela
        let hb = match &hit {
            Hit::Title { window, group: true, .. } => Some(window.clone()),
            _ => None,
        };
        if self.chrome.hover_buttons != hb {
            self.chrome.hover_buttons = hb;
            self.dirty = true;
        }
    }

    /// A mouse button is down (a drag, a selection): the arrow stays.
    fn pointer_held(&self) -> bool {
        self.seat.get_pointer().is_some_and(|p| p.is_grabbed())
    }

    /// The window in front is an X11 one (Proton, Wine, the old apps).
    fn focused_is_x11(&self) -> bool {
        self.focused_window().is_some_and(|w| w.x11_surface().is_some())
    }

    /// Typing: the arrow goes away; it comes back a while after the last key (or at once
    /// with the mouse, `show_after_typing`).
    fn hide_for_typing(&mut self) {
        self.last_typed = std::time::Instant::now();
        TYPING_MOVED.set(0.0);
        if !self.typing_hide {
            self.typing_hide = true;
            self.dirty = true;
        }
        if !self.typing_timer {
            self.typing_timer = true;
            use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
            let _ = self.loop_handle.insert_source(Timer::from_duration(TYPING_HIDE), |_, _, data| {
                let st = &mut data.state;
                let left = TYPING_HIDE.saturating_sub(st.last_typed.elapsed());
                if st.typing_hide && !left.is_zero() {
                    return TimeoutAction::ToDuration(left);
                }
                st.typing_timer = false;
                st.show_after_typing();
                TimeoutAction::Drop
            });
        }
    }

    /// Over a game the mouse moved: the arrow back, and gone again once it stands still.
    fn game_mouse_moved(&mut self) {
        self.last_game_motion = std::time::Instant::now();
        TYPING_MOVED.set(0.0);
        if self.game_cursor_hidden {
            self.game_cursor_hidden = false;
            self.dirty = true;
        }
        if !self.game_cursor_timer {
            self.game_cursor_timer = true;
            use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
            let _ = self.loop_handle.insert_source(Timer::from_duration(GAME_CURSOR_IDLE), |_, _, data| {
                let st = &mut data.state;
                if !st.game_mode_on() {
                    st.game_cursor_timer = false;
                    return TimeoutAction::Drop;
                }
                let left = GAME_CURSOR_IDLE.saturating_sub(st.last_game_motion.elapsed());
                if !left.is_zero() || st.pointer_held() {
                    return TimeoutAction::ToDuration(left.max(std::time::Duration::from_millis(200)));
                }
                st.game_cursor_timer = false;
                st.hide_game_cursor(true);
                TimeoutAction::Drop
            });
        }
    }

    /// Into a game (or out of it): the arrow goes away (or comes back).
    pub fn hide_game_cursor(&mut self, hide: bool) {
        if self.game_cursor_hidden != hide {
            self.game_cursor_hidden = hide;
            TYPING_MOVED.set(0.0);
            self.dirty = true;
        }
    }

    /// The arrow back (the mouse moved, a click or a scroll, or the time ran out).
    pub fn show_after_typing(&mut self) {
        if self.typing_hide {
            self.typing_hide = false;
            self.dirty = true;
        }
    }

    /// Um movimento relativo do mouse (o do libinput, ou o `rel` do comando de teste).
    pub(crate) fn relative_mouse_motion(&mut self, delta: Point<f64, Logical>, unaccel: Point<f64, Logical>, utime: u64, time: u32) {
        if self.nearby_motion(delta) {
            return;
        }
        // O Exposé ou um menu aberto pelo teclado soltam o mouse preso.
        if self.pointer_constrained() {
            self.update_pointer_constraint();
        }
        self.apply_lock_hint();
        let to = self.clamp_to_outputs(self.pointer_pos + delta);
        if self.nearby_push(self.pointer_pos, delta, to) {
            return;
        }
        let pos = self.constrain_motion(to, delta, unaccel, utime);
        if pos == self.pointer_pos && self.pointer_constrained() {
            self.note_input();
            if let Some(p) = self.seat.get_pointer() {
                p.frame(self);
            }
            return;
        }
        self.on_motion(pos, time);
        self.dirty = true;
    }

    pub(crate) fn on_motion(&mut self, pos: Point<f64, Logical>, time: u32) {
        self.note_input();
        // A small move with the arrow hidden: it stays hidden (the move itself goes on).
        if !QUIET_MOTION.get() {
            self.show_after_typing();
            if self.game_mode_on() {
                self.game_mouse_moved();
            }
        }
        // Into another monitor with the login or the lock screen: they go there now.
        if (self.greeter || self.lock.is_some()) && self.output_rect_at(pos) != self.output_rect_at(self.pointer_pos) {
            self.dirty = true;
        }
        self.pointer_pos = pos;
        // Who sees this screen elsewhere sees the arrow move.
        if self.sharing() {
            self.dirty = true;
        }
        self.video_hud_motion(pos);
        // Escolhendo a área da captura: o mouse só desenha o retângulo.
        if self.region.is_some() {
            self.region_motion(pos);
            return;
        }
        // Com zoom, a tela acompanha o mouse.
        if self.config.access.zoom {
            self.dirty = true;
        }
        // Tela cheia: encostar no alto mostra a barra de menu (até sair dela, sem menu aberto).
        // In a game the edges are the game's: the bar, the Dock and the corners stay away
        // (they took the mouse from it, and the bar resized the game's window).
        let game = self.game_mode_on();
        if self.fullscreen_top() && !game {
            let peek = if pos.y <= 1.0 { true } else if pos.y > (glove_paint::theme::MENUBAR_H + 6) as f64 && self.chrome.menu.is_none() { false } else { self.bar_peek };
            if peek != self.bar_peek {
                self.bar_peek = peek;
                self.fullscreen_peek(peek);
                self.dirty = true;
            }
        } else if self.bar_peek {
            self.bar_peek = false;
            if self.fullscreen_top() {
                self.fullscreen_peek(false);
                self.dirty = true;
            }
        }
        if !self.locked() && !self.greeter && !game {
            self.hot_corner(pos);
        }
        if self.grade_active() {
            // Grade aberta: nenhum app vê o mouse (o menu do botão direito acende).
            if self.chrome.menu.is_some() {
                self.update_hover(pos);
            } else {
                self.grade_motion(pos);
            }
            let pointer = self.seat.get_pointer().unwrap();
            let serial = SERIAL_COUNTER.next_serial();
            pointer.motion(self, None, &MotionEvent { location: pos, serial, time });
            pointer.frame(self);
            return;
        }
        if self.dashboard_active() {
            // Painel aberto: o mouse é dele (arrastar widgets).
            self.dashboard_motion(pos);
            let pointer = self.seat.get_pointer().unwrap();
            let serial = SERIAL_COUNTER.next_serial();
            pointer.motion(self, None, &MotionEvent { location: pos, serial, time });
            pointer.frame(self);
            return;
        }
        if self.expose_active() {
            // Nenhum app vê o mouse durante o Exposé.
            self.expose_motion(pos);
            let pointer = self.seat.get_pointer().unwrap();
            let serial = SERIAL_COUNTER.next_serial();
            pointer.motion(self, None, &MotionEvent { location: pos, serial, time });
            pointer.frame(self);
            self.dirty = true;
            return;
        }
        if self.locked() {
            // Nenhum app vê o mouse com a tela bloqueada.
            let pointer = self.seat.get_pointer().unwrap();
            let serial = SERIAL_COUNTER.next_serial();
            pointer.motion(self, None, &MotionEvent { location: pos, serial, time });
            pointer.frame(self);
            // Out of what was pressed: letting go no longer counts.
            let on = self.lock_hit(pos.x, pos.y);
            if let Some(l) = &mut self.lock {
                l.pressed = l.pressed.filter(|h| on == Some(*h));
            }
            self.dirty = true;
            return;
        }
        // Arrastando o ícone do documento (do título): vira arrastar do sistema.
        if let Some((doc, at)) = self.proxy_press.clone() {
            if (pos.x - at.x).powi(2) + (pos.y - at.y).powi(2) > 25.0 {
                self.proxy_press = None;
                self.desk_start_drag(vec![doc], at);
            }
        }
        self.desk_motion(pos);
        let pointer = self.seat.get_pointer().unwrap();
        if !pointer.is_grabbed() {
            self.update_hover(pos);
        }
        let under = self.surface_under(pos);
        let serial = SERIAL_COUNTER.next_serial();
        pointer.motion(self, under, &MotionEvent { location: pos, serial, time });
        pointer.frame(self);
        self.update_pointer_constraint();
    }

    pub(crate) fn on_button(&mut self, button: u32, state: ButtonState, time: u32) {
        if self.nearby_button(button, state) {
            return;
        }
        self.show_after_typing();
        if state == ButtonState::Pressed {
            self.pointer_constraint_click();
            self.key_inhibit_click();
        }
        if self.ending_screen_shown() {
            return;
        }
        if self.startup_covering() {
            return;
        }
        // O clique que acende a tela só acende.
        if state == ButtonState::Pressed && self.note_input() {
            self.swallow_wake_release = true;
            return;
        }
        if self.region.is_some() {
            if button == BTN_LEFT {
                self.region_button(state == ButtonState::Pressed);
            }
            return;
        }
        if state == ButtonState::Released && std::mem::take(&mut self.swallow_wake_release) {
            return;
        }
        // The camera bubble of the screen recording: dragged anywhere.
        if button == BTN_LEFT && !self.locked() && (state == ButtonState::Released || !self.camera_dragging()) {
            let pos = self.pointer_pos;
            if self.camera_button(state == ButtonState::Pressed, pos) {
                return;
            }
        }
        // The thumbnail of a screenshot: a click opens it to draw; a drag carries it.
        if button == BTN_LEFT && !self.locked() && self.shot_thumb.is_some() {
            let pos = self.pointer_pos;
            if self.shot_thumb_button(state == ButtonState::Pressed, pos) {
                return;
            }
        }
        // Balões de aviso e a central.
        if button == BTN_LEFT && state == ButtonState::Pressed && !self.locked() {
            let pos = self.pointer_pos;
            if self.avisos_click(pos) {
                self.swallow_wake_release = true;
                return;
            }
        }
        if self.grade_active() {
            // O Dock continua na frente da grade e responde ao clique.
            let pos = self.pointer_pos;
            let on_dock = button == BTN_LEFT && state == ButtonState::Pressed && !self.grade_busy() && matches!(self.hit_test(pos), Hit::Dock(_));
            let dock_release = state == ButtonState::Released && self.chrome.dock_pressed.is_some();
            if !on_dock && !dock_release {
                // The menu of the right click: a click on it chooses (on letting go), out of
                // it closes.
                if self.chrome.menu.is_some() {
                    let hit = self.hit_test(pos);
                    match (state, hit) {
                        (ButtonState::Released, Hit::Menu(l, Some(i))) => self.menu_activate(l, i),
                        (ButtonState::Pressed, Hit::Menu(..)) | (ButtonState::Released, _) => {}
                        (ButtonState::Pressed, _) => self.close_menu(),
                    }
                    self.dirty = true;
                    return;
                }
                if button == BTN_RIGHT && state == ButtonState::Pressed && !self.grade_busy() && !self.grade_dragging() {
                    self.grade_menu(pos);
                    return;
                }
                if button == BTN_LEFT {
                    if state == ButtonState::Pressed {
                        self.grade_press(pos);
                        // Fechou no aperto: o soltar não vai para o app de baixo.
                        if !self.grade_active() {
                            self.swallow_wake_release = true;
                        }
                    } else {
                        self.grade_release(pos);
                    }
                }
                return;
            }
        }
        if self.dashboard_active() {
            if button == BTN_LEFT {
                let pos = self.pointer_pos;
                self.dashboard_button(pos, state == ButtonState::Pressed);
            }
            return;
        }
        if self.expose_active() {
            if button == BTN_LEFT {
                let pos = self.pointer_pos;
                if state == ButtonState::Pressed {
                    self.expose_press(pos);
                    // Saindo do Exposé: o soltar não vai para o app que ficar embaixo.
                    if self.expose.as_ref().is_none_or(|e| e.is_leaving()) {
                        self.swallow_wake_release = true;
                    }
                } else {
                    self.expose_release(pos);
                }
            }
            return;
        }
        if self.locked() {
            let pos = self.pointer_pos;
            let on = self.lock_hit(pos.x, pos.y);
            if let Some(l) = &mut self.lock {
                match state {
                    ButtonState::Pressed => l.pressed = on,
                    ButtonState::Released => {
                        if let Some(hit) = l.pressed.take().filter(|h| on == Some(*h)) {
                            self.lock_click(hit);
                        }
                    }
                }
            }
            self.dirty = true;
            return;
        }
        let pointer = self.seat.get_pointer().unwrap();
        let serial = SERIAL_COUNTER.next_serial();
        let pos = pointer.current_location();
        let mut swallow = false;

        enum Then {
            Nothing,
            Move(smithay::desktop::Window),
            Resize(smithay::desktop::Window, crate::grabs::ResizeEdge),
        }
        let mut then = Then::Nothing;

        if state == ButtonState::Pressed && !pointer.is_grabbed() && self.search.open {
            // Busca aberta: clique num resultado abre; na lupa ou fora, fecha.
            match self.hit_test(pos) {
                Hit::Search(Some(i)) => self.search_open_result(i),
                Hit::Search(None) => {}
                _ => self.close_search(),
            }
            self.chrome.swallow_release = true;
            return;
        }
        // Pilha de Downloads aberta (sem menu por cima): clicar nela age; fora, fecha
        // (no próprio ícone dela, só fecha).
        if state == ButtonState::Pressed && !pointer.is_grabbed() && self.pilha.is_some() && self.chrome.menu.is_none() {
            match self.hit_test(pos) {
                Hit::Stack(part) => self.pilha_press(part, button == BTN_RIGHT, pos),
                Hit::Dock(Some(i)) if self.chrome.dock_actions.get(i) == Some(&crate::shell::DockAction::Stack) => self.close_pilha(),
                // A confirmação de Apagar Imediatamente: o clique vai para ela e a pilha fica.
                Hit::Client(w) if self.pilha_keeps_for(&w) => {
                    let keep = self.pilha.take();
                    self.on_button(button, state, time);
                    self.pilha = keep;
                    return;
                }
                _ => {
                    self.close_pilha();
                    // O clique continua valendo para o que está embaixo (outro ícone do
                    // Dock, uma janela).
                    return self.on_button(button, state, time);
                }
            }
            self.chrome.swallow_release = true;
            return;
        }
        // Central de controle aberta: clicar nela age; fora (menos noutro título), fecha.
        if state == ButtonState::Pressed && !pointer.is_grabbed() && self.control.is_some() {
            match self.hit_test(pos) {
                Hit::Control(Some(part), x) => self.control_press(part, x),
                Hit::Control(None, _) => {}
                Hit::MenuBar { target: Some(crate::shell::BarTarget::Extra(k)) } if self.control.as_ref().is_some_and(|c| c.extra == k) => self.close_control(),
                Hit::MenuBar { target: Some(t) } => {
                    self.close_control();
                    self.open_bar_menu(t);
                }
                _ => self.close_control(),
            }
            self.chrome.swallow_release = true;
            return;
        }
        if state == ButtonState::Released && self.control.as_ref().is_some_and(|c| c.drag.is_some()) {
            let x = (pos.x - self.control.as_ref().unwrap().origin.x as f64) as f32;
            self.control_drag(x, true);
            return;
        }
        if state == ButtonState::Pressed && !pointer.is_grabbed() && self.extras.slider.is_some() {
            // Controle de volume aberto: clicar nele ajusta; fora, fecha.
            match self.hit_test(pos) {
                Hit::VolumeSlider(x, y) => self.volume_slider_press(x, y),
                Hit::MenuBar { target: Some(t) } if Some(t) != self.volume_extra_index().map(crate::shell::BarTarget::Extra) => {
                    self.open_bar_menu(t);
                }
                _ => self.close_volume_slider(),
            }
            self.chrome.swallow_release = true;
            return;
        }
        if state == ButtonState::Released && self.extras.slider.as_ref().is_some_and(|s| s.dragging) {
            let x = (pos.x - self.extras.slider.as_ref().unwrap().origin.x as f64) as f32;
            self.volume_slider_drag(x, true);
            if let Some(s) = &mut self.extras.slider {
                s.dragging = false;
            }
            return;
        }
        if state == ButtonState::Pressed && !pointer.is_grabbed() {
            let hit = self.hit_test(pos);
            if let Some(cur) = self.chrome.menu.as_ref().map(|m| m.target) {
                // Com o menu aberto: clicar no mesmo título fecha, em outro troca;
                // fora dos menus, só fecha.
                match hit {
                    Hit::Menu(..) | Hit::VolumeSlider(..) | Hit::Control(..) | Hit::Search(_) | Hit::Stack(_) => {}
                    Hit::Dock(Some(i)) if button == BTN_RIGHT => self.open_dock_menu(i),
                    Hit::MenuBar { target: Some(crate::shell::BarTarget::Extra(k)) } if button == BTN_RIGHT && self.tray_index(k).is_some() => {
                        self.close_menu();
                        self.bandeja_menu(self.tray_index(k).unwrap(), k);
                    }
                    Hit::MenuBar { target: Some(t) } if t != cur => self.open_bar_menu(t),
                    _ => self.close_menu(),
                }
                swallow = true;
            } else {
                match hit {
                    Hit::SearchButton => {
                        self.open_search();
                        swallow = true;
                    }
                    Hit::MenuBar { target } => {
                        match (target, button) {
                            // Botão direito num ícone da bandeja: o menu do app.
                            (Some(crate::shell::BarTarget::Extra(k)), BTN_RIGHT) if self.tray_index(k).is_some() => {
                                self.bandeja_menu(self.tray_index(k).unwrap(), k);
                            }
                            (Some(t), BTN_LEFT) => self.open_bar_menu(t),
                            _ => {}
                        }
                        swallow = true;
                    }
                    Hit::Dock(Some(i)) if button == BTN_RIGHT => {
                        self.open_dock_menu(i);
                        swallow = true;
                    }
                    Hit::Dock(i) => {
                        self.chrome.dock_pressed = i;
                        // Clique segurado: abre o menu do ícone (e soltar não abre o app).
                        if let Some(i) = i {
                            let at = std::time::Instant::now();
                            self.dock_press_at = Some(at);
                            let _ = self.loop_handle.insert_source(smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_millis(600)), move |_, _, data| {
                                let st = &mut data.state;
                                if st.dock_press_at == Some(at) && st.chrome.dock_pressed == Some(i) {
                                    st.chrome.dock_pressed = None;
                                    st.open_dock_menu(i);
                                }
                                smithay::reexports::calloop::timer::TimeoutAction::Drop
                            });
                        }
                        swallow = true;
                    }
                    // Pílula: esconde/mostra a barra de ferramentas do app.
                    Hit::Title { window, pill: true, .. } => {
                        self.focus_window(Some(window.clone()));
                        if let Some(pid) = self.window_pid(&window) {
                            if let Some(c) = self.menu_clients.iter_mut().rev().find(|c| c.pid == pid) {
                                c.activate("toggle-toolbar");
                            }
                        }
                        swallow = true;
                    }
                    // Ícone do documento: Ctrl+clique mostra as pastas do caminho; arrastar leva o arquivo.
                    Hit::Title { window, proxy: Some(doc), button: None, .. } => {
                        self.focus_window(Some(window.clone()));
                        let ctrl = self.seat.get_keyboard().is_some_and(|k| k.modifier_state().ctrl || k.modifier_state().logo);
                        if ctrl || button == BTN_RIGHT {
                            self.open_path_menu(&doc, pos);
                        } else if button == BTN_LEFT {
                            self.proxy_press = Some((doc, pos));
                        }
                        swallow = true;
                    }
                    Hit::Title { window, button: Some(b), .. } => {
                        self.focus_window(Some(window.clone()));
                        self.chrome.pressed_button = Some((window, b));
                        swallow = true;
                    }
                    Hit::Title { window, button: None, .. } => {
                        self.focus_window(Some(window.clone()));
                        if button == BTN_LEFT {
                            // Clique duplo na barra de título minimiza (se ligado em Aparência).
                            let now = std::time::Instant::now();
                            let double = self.title_click.as_ref().is_some_and(|(w, t)| *w == window && now.duration_since(*t).as_millis() < self.config.pointer.double_click_ms as u128);
                            if double && self.config.appearance.double_click_minimizes {
                                self.title_click = None;
                                self.minimize_window(&window);
                                swallow = true;
                            } else {
                                self.title_click = Some((window.clone(), now));
                                then = Then::Move(window);
                            }
                        }
                    }
                    Hit::Resize(window, edges) => {
                        self.focus_window(Some(window.clone()));
                        if button == BTN_LEFT {
                            then = Then::Resize(window, edges);
                        }
                    }
                    Hit::ForceQuit(h) => {
                        self.force_quit_press(h);
                        swallow = true;
                    }
                    Hit::Client(window) => {
                        self.ping_window(&window);
                        if self.focused_window().as_ref() != Some(&window) {
                            self.focus_window(Some(window));
                        } else if let Some(x) = window.x11_surface().filter(|x| x.hints().is_some_and(|h| h.input == Some(false))) {
                            // Um clique no jogo (Wine, Proton) já em foco: o Glove confere na hora
                            // se o teclado está com ele e pede de novo se não está (xfoco.rs).
                            crate::xfoco::focou(self.xdisplay, Some(x.window_id()));
                        }
                    }
                    Hit::DesktopIcon(i) => {
                        self.focus_window(None);
                        self.desk_press(Some(i), button, pos);
                        swallow = true;
                    }
                    // Tela de login: o app de login nunca perde o foco.
                    Hit::Desktop if self.greeter => {}
                    Hit::Desktop => {
                        self.focus_window(None);
                        self.desk_press(None, button, pos);
                    }
                    Hit::Menu(..) | Hit::VolumeSlider(..) | Hit::Control(..) | Hit::Search(_) | Hit::Stack(_) => {}
                }
            }
            self.chrome.swallow_release = swallow;
        } else if state == ButtonState::Released {
            self.proxy_press = None;
            self.desk_release();
            let hit = self.hit_test(pos);
            // Menu: escolher um item ao soltar
            if let (Some(_), Hit::Menu(l, Some(i))) = (&self.chrome.menu, &hit) {
                self.menu_activate(*l, *i);
            }
            if self.force_quit.as_ref().is_some_and(|f| f.pressed.is_some()) {
                let h = if let Hit::ForceQuit(h) = hit { Some(h) } else { None };
                self.force_quit_release(h);
            }
            if let Some(p) = self.chrome.dock_pressed.take() {
                if let Hit::Dock(Some(i)) = hit {
                    if i == p {
                        if let Some(a) = self.chrome.dock_actions.get(i).cloned() {
                            self.run_dock_action(a);
                        }
                    }
                }
                self.dirty = true;
            }
            if let Some((w, b)) = self.chrome.pressed_button.take() {
                if let Hit::Title { window, button: Some(b2), .. } = &hit {
                    if *window == w && *b2 == b {
                        match b {
                            chrome::TitleButton::Close => self.close_window(&w),
                            chrome::TitleButton::Minimize => self.minimize_window(&w),
                            chrome::TitleButton::Zoom => self.toggle_zoom(&w),
                        }
                    }
                }
                self.dirty = true;
            }
            swallow = std::mem::take(&mut self.chrome.swallow_release);
        }

        if !swallow {
            pointer.button(self, &ButtonEvent { button, state, serial, time });
        }
        pointer.frame(self);

        let start = |location| GrabStartData { focus: None, button, location };
        match then {
            Then::Move(window) => {
                let Some(loc) = self.space.element_location(&window) else { return };
                let min_y = glove_paint::theme::MENUBAR_H + deco_top(&window);
                let grab = MoveSurfaceGrab::new(start(pos), window, loc, min_y);
                pointer.set_grab(self, grab, serial, Focus::Clear);
            }
            Then::Resize(window, edges) => {
                let Some(loc) = self.space.element_location(&window) else { return };
                let size = window.geometry().size;
                if let Some(t) = window.toplevel() {
                    t.with_pending_state(|s| {
                        s.states.set(xdg_toplevel::State::Resizing);
                    });
                    t.send_pending_configure();
                }
                let grab = ResizeSurfaceGrab::start(start(pos), window, edges, Rectangle::new(loc, size));
                self.resize_active = Some(edges);
                pointer.set_grab(self, grab, serial, Focus::Clear);
            }
            Then::Nothing => {}
        }
    }
}

impl Glove {
    /// Arrastar a janela a pedido do app (apps X11 que movem a si mesmos).
    pub fn start_move(&mut self, window: smithay::desktop::Window, serial: smithay::utils::Serial) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let Some(loc) = self.space.element_location(&window) else { return };
        let pos = pointer.current_location();
        let min_y = glove_paint::theme::MENUBAR_H + deco_top(&window);
        let start_data = GrabStartData { focus: None, button: 0x110, location: pos };
        let grab = MoveSurfaceGrab::new(start_data, window, loc, min_y);
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    /// Redimensionar a pedido do app (apps X11 com bordas próprias).
    pub fn start_resize(&mut self, window: smithay::desktop::Window, edges: crate::grabs::ResizeEdge, serial: smithay::utils::Serial) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let Some(loc) = self.space.element_location(&window) else { return };
        let size = window.geometry().size;
        let pos = pointer.current_location();
        let start_data = GrabStartData { focus: None, button: 0x110, location: pos };
        let grab = ResizeSurfaceGrab::start(start_data, window, edges, Rectangle::new(loc, size));
        // Enquanto redimensiona (inclusive pelo puxador do app), a seta é a de duas pontas.
        self.resize_active = Some(edges);
        self.dirty = true;
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }
}

/// Código evdev de uma tecla (layout EUA), para o modo de depuração.
fn debug_keycode(k: &str) -> (u32, bool) {
    const ROW: [(&str, u32); 48] = [
        ("1", 2), ("2", 3), ("3", 4), ("4", 5), ("5", 6), ("6", 7), ("7", 8), ("8", 9), ("9", 10), ("0", 11),
        ("q", 16), ("w", 17), ("e", 18), ("r", 19), ("t", 20), ("y", 21), ("u", 22), ("i", 23), ("o", 24), ("p", 25),
        ("a", 30), ("s", 31), ("d", 32), ("f", 33), ("g", 34), ("h", 35), ("j", 36), ("k", 37), ("l", 38),
        ("z", 44), ("x", 45), ("c", 46), ("v", 47), ("b", 48), ("n", 49), ("m", 50),
        (" ", 57), ("space", 57), ("enter", 28), ("backspace", 14), ("tab", 15), ("esc", 1),
        ("left", 105), ("right", 106), ("up", 103), ("down", 108), ("home", 102), ("insert", 110),
    ];
    if k == "end" {
        return (107, false);
    }
    match k {
        "capslock" => return (58, false),
        "numlock" => return (69, false),
        "scrolllock" => return (70, false),
        _ => {}
    }
    if k == "print" {
        return (99, false);
    }
    if k == "delete" {
        return (111, false);
    }
    if k == "." {
        return (52, false);
    }
    if k == "," {
        return (51, false);
    }
    match k {
        "-" => return (12, false),
        "=" => return (13, false),
        "/" => return (53, false),
        "|" => return (43, true),
        // Shift+3 and Shift+8 (the same in the US and the ABNT2 layouts).
        "#" => return (4, true),
        "*" => return (9, true),
        // The marks of Markdown (ABNT2 layout, as the hidden session has).
        "[" => return (27, false),
        "]" => return (43, false),
        ">" => return (52, true),
        "<" => return (51, true),
        "\"" => return (41, true),
        "'" => return (41, false),
        "(" => return (10, true),
        ")" => return (11, true),
        "{" => return (27, true),
        "}" => return (43, true),
        ";" => return (53, false),
        ":" => return (53, true),
        "$" => return (5, true),
        "!" => return (2, true),
        "f1" => return (59, false),
        "f2" => return (60, false),
        "f3" => return (61, false),
        "f4" => return (62, false),
        "f5" => return (63, false),
        "f6" => return (64, false),
        "f7" => return (65, false),
        "f8" => return (66, false),
        "f9" => return (67, false),
        "f10" => return (68, false),
        "f11" => return (87, false),
        "f12" => return (88, false),
        "mute" => return (113, false),
        "voldown" => return (114, false),
        "volup" => return (115, false),
        "brightdown" => return (224, false),
        "brightup" => return (225, false),
        _ => {}
    }
    let lower = k.to_lowercase();
    let shift = k.chars().count() == 1 && k != lower;
    ROW.iter().find(|(n, _)| *n == lower).map(|(_, c)| (*c, shift)).unwrap_or((0, false))
}

thread_local! {
    /// How far the mouse moved since the arrow was hidden for typing.
    static TYPING_MOVED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    /// The move going on is a small one with the arrow hidden: the arrow stays hidden.
    static QUIET_MOTION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The pinch going on goes to the window under the pointer (not taken by the system).
    static PINCH_TO_APP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What the "mem" debug command tells of the heap (glibc's mallinfo2, in bytes).
#[derive(Default)]
struct HeapInfo {
    arena: usize,
    uordblks: usize,
    fordblks: usize,
    hblkhd: usize,
}
