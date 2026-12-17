//! Painel "Iniciando sessão" ao entrar: passos com barra de progresso sobre o papel
//! de parede; os itens de início (comandos -c) abrem no último passo e, no fim, o
//! painel some suave e a mesa aparece.

use std::time::{Duration, Instant};

use glove_paint::chrome;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::{
    shell::{to_tex, Tex},
    state::Glove,
};

/// (início do passo em segundos, texto).
const STEPS: [(f32, &str); 4] = [
    (0.0, "Preparando a área de trabalho…"),
    (0.35, "Iniciando a barra de menu…"),
    (0.7, "Iniciando o Dock…"),
    (1.05, "Abrindo os itens de início…"),
];
/// A barra chega ao fim aqui; depois o painel some.
const DONE: f32 = 1.4;
const FADE: f32 = 0.35;
/// The longest the splash waits at the end of the bar for what it readies (the monitors,
/// the wallpaper, the preloading): after it, the desk shows and the rest goes on behind.
const WAIT_MAX: Duration = Duration::from_secs(4);
/// What a frame of the splash gives to the preloading (see `Glove::startup_preload`).
const PRELOAD_BUDGET: Duration = Duration::from_millis(6);
/// What a frame of the splash gives to sending pictures to the GPU ahead.
const UPLOAD_BUDGET: Duration = Duration::from_millis(4);

pub struct Startup {
    /// Começa no primeiro quadro com o painel (não na abertura do Glove): o primeiro
    /// quadro pode demorar, e antes o painel passava inteiro com a tela ainda preta.
    since: Option<Instant>,
    /// Comandos a abrir no último passo.
    commands: Vec<String>,
    launched: bool,
    /// The panel drawn once for each step with the bar empty (step, theme), and the same
    /// panel with the bar full and half full (theme): the bar moves on the GPU, as pieces
    /// of those (see `Glove::startup_parts`).
    base: Vec<((usize, u64), Tex)>,
    full: Option<(u64, Tex)>,
    half: Option<(u64, Tex)>,
    bar: chrome::StartupBar,
    /// The real start (the bar waits; this does not): for `WAIT_MAX`.
    opened: Instant,
    /// The next preloading step (see `Glove::startup_preload`); `PRELOAD_DONE` at the end.
    pub preload: usize,
    /// The Modern look: the photo, the name and a thin bar over the wallpaper (as on the
    /// Mac), instead of the panel with the steps.
    pub modern: bool,
    login: String,
    name: String,
    photo: Option<glove_paint::Pixmap>,
}

impl Startup {
    fn t(&self) -> f32 {
        self.since.map_or(0.0, |s| s.elapsed().as_secs_f32())
    }
    /// O passo atual (0 enquanto o painel ainda não apareceu).
    pub fn step(&self) -> usize {
        let t = self.t();
        STEPS.iter().rposition(|(start, _)| t >= *start).unwrap_or(0)
    }
    /// O painel ainda não foi desenhado nenhuma vez.
    pub fn first_frame(&self) -> bool {
        self.since.is_none()
    }
    /// Opacidade do painel (1 até o fim da barra; some depois).
    pub fn alpha(&self) -> f32 {
        (1.0 - (self.t() - DONE) / FADE).clamp(0.0, 1.0)
    }
    /// A mesa ainda está escondida (painel sobre o papel de parede apenas).
    pub fn covering(&self) -> bool {
        self.t() < DONE
    }
    /// Shown at all (its first picture is ready).
    pub fn shown(&self) -> bool {
        !self.base.is_empty()
    }
}

/// `Startup::preload` once everything is ready.
pub const PRELOAD_DONE: usize = usize::MAX;

impl Glove {
    /// Começa a abertura. `commands` abrem no passo "Abrindo os itens de início".
    pub fn start_session_panel(&mut self, commands: Vec<String>) {
        let modern = self.screen_theme.modern;
        let login = glove_config::login_wallpaper::current_login().unwrap_or_default();
        let photo = if modern { crate::lock::user_photo(&login) } else { None };
        let bar = if modern { glove_paint::screens::startup_modern_bar() } else { chrome::startup_bar() };
        self.startup = Some(Startup { since: None, commands, launched: false, base: Vec::new(), full: None, half: None, bar, opened: Instant::now(), preload: 0, modern, login, name: crate::shell::user_full_name(), photo });
        self.dirty = true;
        // The wallpapers' pictures open on a thread of their own while the splash moves, and
        // the disk reads ahead what the first app will want.
        self.prefetch_wallpapers();
        if !self.nested {
            read_ahead(&self.config.appearance.icon_theme);
        }
        self.loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(33)), |_, _, data| {
                if data.state.startup_tick() { TimeoutAction::ToDuration(Duration::from_millis(33)) } else { TimeoutAction::Drop }
            })
            .ok();
    }

    fn startup_tick(&mut self) -> bool {
        let wallpaper = self.wallpaper_pending();
        let Some(s) = &mut self.startup else { return false };
        self.dirty = true;
        // The monitors are still being checked, or what the desk uses is still being readied:
        // the bar waits just before the end (at most `WAIT_MAX`).
        let hold = DONE - 0.05;
        let waiting = !self.display_checked || s.preload != PRELOAD_DONE || wallpaper || self.chrome.dock_incomplete;
        if waiting && s.t() > hold && s.opened.elapsed() < WAIT_MAX {
            s.since = Some(Instant::now() - Duration::from_secs_f32(hold));
        }
        let t = s.t();
        if !s.launched && t >= STEPS[3].0 {
            s.launched = true;
            for c in std::mem::take(&mut s.commands) {
                self.spawn(&c);
            }
            // Itens de Início (autostart do XDG que vale no Glove). Dentro de outro
            // desktop, não: os de lá já estão rodando e viriam em dobro.
            if !self.greeter && !self.nested {
                for c in glove_config::inicio::commands() {
                    tracing::info!("item de início: {c}");
                    self.spawn(&c);
                }
            }
            // O agente do polkit (a janela de senha do sistema). Dentro de outro desktop,
            // o agente de lá já atende.
            if !self.greeter && !self.nested {
                self.spawn("glove-auth");
                // O verificador de atualizações do Glove (avisa quando sai versão nova).
                self.spawn("glove-prefs --check-updates");
            }
            // The notes that were on the desk come back to their places (inside another
            // desktop only in the test session, as the other session pieces do).
            if !self.greeter && (!self.nested || std::env::var_os("GLOVE_DEBUG_CTL").is_some()) {
                self.restore_notes();
            }
            // Primeira vez: o assistente de boas-vindas.
            if !self.config.welcome_done {
                self.spawn("glove-welcome");
            }
        }
        if t >= DONE + FADE {
            self.startup = None;
            return false;
        }
        true
    }

    /// Mouse e teclado esperam a mesa aparecer.
    pub fn startup_covering(&self) -> bool {
        self.startup.as_ref().is_some_and(|s| s.covering())
    }

    pub fn prepare_startup(&mut self) {
        // While it shows, every frame of the screen (the timer only runs its steps).
        if self.startup.is_some() {
            self.dirty = true;
        }
        let sc = self.scale() as f32;
        let tgen = self.theme_gen ^ sc.to_bits() as u64;
        let Some(s) = &mut self.startup else { return };
        // The pictures: the panel of this step with the bar empty (the Modern one has no
        // steps), and once the bar full and half full. The bar itself moves on the GPU.
        let step = if s.modern { 0 } else { s.step() };
        let draw = |s: &Startup, p: f32, step: usize| {
            if s.modern {
                glove_paint::screens::startup_modern(&self.fonts, &s.login, &s.name, s.photo.as_ref(), p, sc)
            } else {
                chrome::startup_panel(&self.fonts, &self.screen_theme, &glove_config::tr_dyn(STEPS[step].1), p, sc)
            }
        };
        // The panel of each step, one a frame ahead (the step's own first): changing step
        // then draws nothing.
        s.base.retain(|b| b.0 .1 == tgen);
        let steps = if s.modern { 1 } else { STEPS.len() };
        let missing = std::iter::once(step).chain(0..steps).find(|k| !s.base.iter().any(|b| b.0 .0 == *k));
        let first = s.since.is_none();
        let mut drew = false;
        if let Some(k) = missing.filter(|k| *k == step || !first) {
            if let Some(c) = draw(s, 0.0, k) {
                s.base.push(((k, tgen), to_tex(c)));
            }
            drew = true;
        }
        let first = first || drew;
        // (One picture a frame: no long frame.)
        if !first && s.full.as_ref().map(|f| f.0) != Some(tgen) {
            s.full = draw(s, 1.0, 0).map(|c| (tgen, to_tex(c)));
        } else if !first && s.half.as_ref().map(|f| f.0) != Some(tgen) {
            s.half = draw(s, 0.5, 0).map(|c| (tgen, to_tex(c)));
        }
        if s.since.is_none() && !s.base.is_empty() {
            s.since = Some(Instant::now());
        }
    }

    /// A wallpaper's picture is still being opened (by `wallpaper::prefetch`).
    pub fn wallpaper_pending(&self) -> bool {
        use glove_paint::wallpaper::pending;
        pending(&self.config.wallpaper) || self.config.wallpapers.values().any(|w| pending(w))
    }

    /// While the splash covers the screen: the wallpaper waits for its picture (opened on a
    /// thread of its own) instead of stopping the splash to open it.
    pub fn wallpaper_waits(&self) -> bool {
        self.startup_covering() && self.wallpaper_pending()
    }

    /// While the splash covers the screen (from the Dock's step on), readies what the desk
    /// will show at the first use, in steps, up to `PRELOAD_BUDGET` of the frame begun at
    /// `t0`: the menus (their letters and icons), the Dashboard's widgets and the
    /// Launchpad's icons and background.
    pub fn startup_preload(&mut self, t0: Instant) {
        if !self.startup.as_ref().is_some_and(|s| s.covering() && s.preload != PRELOAD_DONE) {
            return;
        }
        while t0.elapsed() < PRELOAD_BUDGET {
            let Some(k) = self.startup.as_ref().map(|s| s.preload) else { return };
            let next = self.preload_step(k);
            if let Some(s) = &mut self.startup {
                s.preload = next;
            }
            if next == k || next == PRELOAD_DONE {
                break;
            }
        }
    }

    /// One step of `startup_preload`; the next step (the same: still waiting).
    fn preload_step(&mut self, k: usize) -> usize {
        use crate::shell::BarTarget;
        // The main menu, the app's menu and the menus of the bar's titles.
        let menus = 2 + self.bar_menus().len();
        if k < menus {
            let target = match k {
                0 => BarTarget::Logo,
                1 => BarTarget::Title(0),
                i => BarTarget::Title(i - 1),
            };
            self.preload_menu(target);
            return k + 1;
        }
        if k == menus {
            // A widget or two a frame.
            self.dash_load();
            return if self.dashboard_build_widgets(Some(Duration::from_millis(3))) { k + 1 } else { k };
        }
        // The Launchpad readies itself (`grade_start_prewarm`): waits for it.
        if self.grade_preload_ready() {
            PRELOAD_DONE
        } else {
            k
        }
    }

    /// While the splash covers the screen: sends to the GPU, ahead, the pictures the desk
    /// will show first (the wallpapers, the bar, the Dock, page 1 of the Launchpad, the
    /// Dashboard's widgets), up to `UPLOAD_BUDGET` a frame. Else the first frame after the
    /// splash (and the first opening) would upload them all at once.
    pub fn startup_warm_gpu(&self, renderer: &mut smithay::backend::renderer::gles::GlesRenderer) {
        if !self.startup_covering() {
            return;
        }
        let t0 = Instant::now();
        let mut list: Vec<&Tex> = Vec::new();
        list.extend(self.chrome.wallpaper.as_ref());
        list.extend(self.papel.texs.values());
        list.extend(self.chrome.menubar.as_ref());
        list.extend(self.chrome.dock_gpu.textures());
        list.extend(self.grade_warm_textures());
        list.extend(self.dashboard.widgets.iter().filter_map(|w| w.tex.as_ref().map(|t| &t.1)));
        for t in list {
            if t0.elapsed() >= UPLOAD_BUDGET {
                break;
            }
            if t.needs_upload() {
                t.upload(renderer);
            }
        }
    }

    /// The splash's pieces, front first: (picture, corner on the screen, the part of the
    /// picture (x, y, w, h in points; None = all), size): the end of the bar (from the half
    /// full one, with its round end), the bar's body (from the full one) and the panel.
    pub fn startup_parts(&self) -> Vec<(&Tex, (f32, f32), Option<(f32, f32, f32, f32)>, f32)> {
        let mut out = Vec::new();
        let Some(s) = &self.startup else { return out };
        let step = if s.modern { 0 } else { s.step() };
        let Some((_, base)) = s.base.iter().find(|b| b.0 .0 == step) else { return out };
        let (x, y) = self.startup_pos();
        let m = if s.modern { 0.0 } else { chrome::STARTUP_SHADOW };
        let o = (x as f32 - m, y as f32 - m);
        let a = s.alpha();
        let p = (s.t() / DONE).clamp(0.0, 1.0);
        if let (Some((_, full)), Some((_, half)), true) = (&s.full, &s.half, p > 0.0) {
            let b = s.bar;
            let end = b.end(p);
            let half_end = b.end(0.5);
            // The end: its last columns and a little after (the soft edge over the track).
            let cw = b.h.max(6.0).min(end - b.x);
            let tail = 2.0;
            out.push((half, (o.0 + end - cw, o.1 + b.y), Some((half_end - cw, b.y, cw + tail, b.h)), a));
            if end - cw > b.x {
                out.push((full, (o.0 + b.x, o.1 + b.y), Some((b.x, b.y, end - cw - b.x, b.h)), a));
            }
        }
        out.push((base, o, None, a));
        out
    }

    /// Enquanto o painel cobre a tela, a mesa é preparada aos poucos, um pedaço por
    /// passo: no 1º quadro só o painel, depois o papel de parede, a barra de menu e,
    /// do passo do Dock em diante, tudo. `None` = sem abertura (prepara tudo).
    pub fn startup_stage(&self) -> Option<usize> {
        let s = self.startup.as_ref().filter(|s| s.covering())?;
        Some(if s.first_frame() { 0 } else { s.step() + 1 })
    }

    /// Canto do painel (sem a sombra).
    pub fn startup_pos(&self) -> (i32, i32) {
        let (w, h) = self.output_size();
        if self.startup.as_ref().is_some_and(|s| s.modern) {
            return (((w as f32 - glove_paint::screens::STARTUP_MODERN_W) / 2.0) as i32, (h as f32 * 0.36) as i32);
        }
        (((w as f32 - chrome::STARTUP_W) / 2.0) as i32, ((h as f32 - chrome::STARTUP_H) / 2.0 - h as f32 * 0.06) as i32)
    }
}

/// Reads ahead, on a thread at the lowest priority (processor and disk), what the first app
/// opened will read: the program of the Glove's apps and the icon theme's index and caches.
/// On a cold start the first window then does not wait for the disk.
fn read_ahead(icon_theme: &str) {
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    if let Some(apps) = std::env::current_exe().ok().map(|e| e.with_file_name("glove-apps")).filter(|p| p.exists()) {
        files.push(apps);
    }
    let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for d in data.split(':').filter(|d| !d.is_empty()) {
        for theme in [icon_theme, "hicolor"] {
            let root = std::path::Path::new(d).join("icons").join(theme);
            for f in ["index.theme", "icon-theme.cache"] {
                let p = root.join(f);
                if p.exists() {
                    files.push(p);
                }
            }
        }
    }
    std::thread::Builder::new()
        .name("read-ahead".into())
        .spawn(move || {
            // The lowest priority: the idle class of the disk and nice 19 (this thread only).
            // (The disk's idle class is Linux's; the BSDs have only the nice.)
            #[cfg(target_os = "linux")]
            unsafe {
                libc::syscall(libc::SYS_ioprio_set, 1, 0, 3 << 13);
            }
            unsafe {
                libc::setpriority(libc::PRIO_PROCESS, 0, 19);
            }
            for f in files {
                if let Ok(file) = std::fs::File::open(&f) {
                    use std::os::fd::AsRawFd;
                    let len = file.metadata().map(|m| m.len()).unwrap_or(0) as libc::off_t;
                    unsafe {
                        libc::posix_fadvise(file.as_raw_fd(), 0, len, libc::POSIX_FADV_WILLNEED);
                    }
                }
            }
        })
        .ok();
}
