//! Tudo que o Glove desenha por conta própria (barra de menu, Dock, menus,
//! barras de título e sombras) e as ações de janela (foco, minimizar, zoom).
//!
//! Os desenhos ficam em cache e só são refeitos quando algo visível muda.

use glove_config::tr;
use std::cell::RefCell;

use glove_paint::{
    chrome::{self, DockItem, DockLayout, MenuItem, TitleBarState, TitleButton, MENU_SHADOW},
    icons::Icon,
    theme::{MENUBAR_H, TITLE_H},
    draw::Canvas,
    wallpaper, Theme, Variant,
};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::texture::TextureBuffer,
            gles::{GlesRenderer, GlesTexture},
        },
    },
    desktop::{Window, WindowSurfaceType},
    reexports::{
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecoMode,
            shell::server::xdg_toplevel,
        },
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, Rectangle, Size, Transform, SERIAL_COUNTER},
    wayland::{compositor::with_states, shell::xdg::{SurfaceCachedState, XdgToplevelSurfaceData}},
};

use crate::{grabs::ResizeEdge, state::Glove};

/// Largura da borda invisível para redimensionar.
const RESIZE_BORDER: i32 = 6;
/// A este tanto de um canto, a borda redimensiona na diagonal.
const RESIZE_CORNER: i32 = 18;

/// Uma peça desenhada: os pixels vão para a GPU no próximo quadro e a cópia
/// na memória é descartada logo em seguida (nada fica duplicado na RAM).
pub struct Tex {
    pending: RefCell<Option<Canvas>>,
    /// Recorded for the GPU (PLANO, Fase 27.7): drawn straight into the texture.
    cmds: RefCell<Option<Vec<glove_paint::gpu::GCmd>>>,
    gpu: RefCell<Option<TextureBuffer<GlesTexture>>>,
    pub size: Size<i32, Logical>,
    /// Tamanho real em pixels.
    pub px: (i32, i32),
    /// A picture that changes every frame (the animated wallpaper): its GPU texture is kept
    /// and each new frame goes into it, instead of a new texture each frame.
    live: Option<RefCell<Live>>,
    /// The GPU texture itself (to be read by another one: the blurred backgrounds).
    raw: RefCell<Option<GlesTexture>>,
    /// To be made by the GPU at the upload: a blurred picture.
    blur: RefCell<Option<BlurJob>>,
}

/// What a blurred texture is made of.
pub enum BlurSrc {
    /// A texture already on the GPU (the wallpaper of a screen), of these pixels.
    Gpu(GlesTexture, (i32, i32)),
    /// A picture still on the CPU (sent once, then blurred by the GPU).
    Pixels(glove_paint::Pixmap),
}

/// A blur for the GPU: the source, the gaussian (`sigma`, in pixels of the result) and how
/// much darker (`dim`, 0 to 1).
pub struct BlurJob {
    pub src: BlurSrc,
    pub sigma: f32,
    pub dim: f32,
}

/// The pixels of the next frame of a live texture and the GPU texture they go into.
struct Live {
    /// RGBA, `px` pixels; kept between frames (filled again in place).
    data: Vec<u8>,
    /// New pixels not sent yet.
    fresh: bool,
    texture: Option<GlesTexture>,
}

impl Tex {
    /// Envia para a GPU (se ainda não foi) e devolve a textura.
    /// Still to be sent to the GPU (drawn on the CPU or recorded, not uploaded yet).
    pub fn needs_upload(&self) -> bool {
        self.pending.borrow().is_some() || self.cmds.borrow().is_some() || self.blur.borrow().is_some()
    }

    /// A picture blurred by the GPU (at the upload) of `px` pixels, shown at `size`. Without
    /// the GPU, a picture on the CPU is blurred there instead.
    pub fn blurred(job: BlurJob, px: (i32, i32), size: Size<i32, Logical>) -> Tex {
        Tex { pending: RefCell::new(None), cmds: RefCell::new(None), gpu: RefCell::new(None), size, px, live: None, raw: RefCell::new(None), blur: RefCell::new(Some(job)) }
    }

    /// The texture on the GPU (after the upload).
    pub fn gl_texture(&self) -> Option<GlesTexture> {
        if let Some(l) = &self.live {
            if let Some(t) = &l.borrow().texture {
                return Some(t.clone());
            }
        }
        self.raw.borrow().clone()
    }

    pub fn upload(&self, renderer: &mut GlesRenderer) -> Option<TextureBuffer<GlesTexture>> {
        if let Some(job) = self.blur.borrow_mut().take() {
            use smithay::backend::renderer::ImportMem;
            let src = match &job.src {
                BlurSrc::Gpu(t, px) => Some((t.clone(), *px)),
                BlurSrc::Pixels(pm) => renderer.import_memory(pm.data(), Fourcc::Abgr8888, (pm.width() as i32, pm.height() as i32).into(), false).ok().map(|t| (t, (pm.width() as i32, pm.height() as i32))),
            };
            match src.and_then(|(t, px)| crate::gpuchrome::blur(renderer, &t, px, self.px, job.sigma, job.dim)) {
                Some(t) => {
                    *self.gpu.borrow_mut() = Some(TextureBuffer::from_texture(renderer, t.clone(), 1, Transform::Normal, None));
                    *self.raw.borrow_mut() = Some(t);
                }
                None => {
                    // The GPU could not: a picture on the CPU is blurred there.
                    if let BlurSrc::Pixels(pm) = job.src {
                        tracing::info!("desfoque: pela CPU");
                        *self.pending.borrow_mut() = cpu_blurred(pm, self.px, job.sigma, job.dim);
                    }
                }
            }
        }
        if let Some(cmds) = self.cmds.borrow_mut().take() {
            match crate::gpuchrome::render(renderer, &cmds, self.px) {
                Some((t, raw)) => {
                    *self.gpu.borrow_mut() = Some(t);
                    *self.raw.borrow_mut() = Some(raw);
                }
                None => {
                    // No GPU painter: the list played on the CPU, and sent as pixels.
                    if let Some(mut c) = Canvas::new(self.px.0 as f32, self.px.1 as f32, 1.0) {
                        glove_paint::gpu::replay(&cmds, &mut c.pm);
                        *self.pending.borrow_mut() = Some(c);
                    }
                }
            }
        }
        if let Some(c) = self.pending.borrow_mut().take() {
            use smithay::backend::renderer::ImportMem;
            match renderer.import_memory(c.data(), Fourcc::Abgr8888, self.px.into(), false) {
                Ok(t) => {
                    *self.gpu.borrow_mut() = Some(TextureBuffer::from_texture(renderer, t.clone(), 1, Transform::Normal, None));
                    *self.raw.borrow_mut() = Some(t);
                }
                Err(e) => tracing::warn!("textura: {e:?}"),
            }
        }
        if let Some(live) = &self.live {
            let mut l = live.borrow_mut();
            if l.fresh {
                l.fresh = false;
                use smithay::backend::renderer::{ImportMem, Texture};
                // The whole texture at once (no row length to set, as in GLES2), into the one
                // already on the GPU when it has this size; the GPU waits for the frames still
                // reading it, the CPU does not.
                let same = l.texture.as_ref().is_some_and(|t| (t.width() as i32, t.height() as i32) == self.px);
                let updated = same && l.texture.as_ref().is_some_and(|t| renderer.update_memory(t, &l.data, Rectangle::from_size(self.px.into())).is_ok());
                if !updated {
                    match renderer.import_memory(&l.data, Fourcc::Abgr8888, self.px.into(), false) {
                        Ok(t) => l.texture = Some(t),
                        Err(e) => tracing::warn!("textura: {e:?}"),
                    }
                }
                // A new buffer for the same texture: its contents changed, so the screen is
                // drawn again where it shows.
                if let Some(t) = &l.texture {
                    *self.gpu.borrow_mut() = Some(TextureBuffer::from_texture(renderer, t.clone(), 1, Transform::Normal, None));
                }
            }
        }
        self.gpu.borrow().clone()
    }

    /// A texture for pictures that change every frame (`set_frame`), `px` pixels shown at
    /// the logical size `size`.
    pub fn live(px: (i32, i32), size: Size<i32, Logical>) -> Tex {
        let live = Live { data: Vec::new(), fresh: false, texture: None };
        Tex { pending: RefCell::new(None), cmds: RefCell::new(None), gpu: RefCell::new(None), size, px, live: Some(RefCell::new(live)), raw: RefCell::new(None), blur: RefCell::new(None) }
    }

    /// Made by `live` (and still of `px` pixels): it takes new frames in place.
    pub fn takes_frames(&self, px: (i32, i32)) -> bool {
        self.live.is_some() && self.px == px
    }

    /// The next frame: `fill` writes its RGBA pixels into the buffer kept from the frame
    /// before (no new allocation); they go to the GPU at the next upload.
    pub fn set_frame(&self, fill: impl FnOnce(&mut Vec<u8>)) {
        if glove_paint::audit::on() {
            glove_paint::audit::painted_on_cpu([0, 0, self.px.0, self.px.1]);
        }
        if let Some(live) = &self.live {
            let mut l = live.borrow_mut();
            fill(&mut l.data);
            l.fresh = true;
        }
    }

    #[cfg(test)]
    pub(crate) fn frame_data(&self) -> Option<Vec<u8>> {
        self.live.as_ref().map(|l| l.borrow().data.clone())
    }
}

/// Janela de tamanho fixo (mínimo = máximo): sem zoom.
pub fn fixed_size(w: &Window) -> bool {
    if let Some(x) = w.x11_surface() {
        return x.min_size().is_some_and(|m| m.w > 0 && Some(m) == x.max_size());
    }
    let Some(t) = w.toplevel() else { return false };
    let (min, max) = with_states(t.wl_surface(), |st| {
        let mut c = st.cached_state.get::<SurfaceCachedState>();
        let d = c.current();
        (d.min_size, d.max_size)
    });
    min.w > 0 && min == max
}

/// The CPU's blur (when the GPU cannot): the picture fitted to `px`, box-blurred three
/// times (about the same gaussian) and darkened.
fn cpu_blurred(pm: glove_paint::Pixmap, px: (i32, i32), sigma: f32, dim: f32) -> Option<Canvas> {
    let mut c = Canvas::new(px.0 as f32, px.1 as f32, 1.0)?;
    let t = glove_paint::tiny_skia::Transform::from_scale(px.0 as f32 / pm.width() as f32, px.1 as f32 / pm.height() as f32);
    let paint = glove_paint::tiny_skia::PixmapPaint { quality: glove_paint::tiny_skia::FilterQuality::Bilinear, ..Default::default() };
    c.pm.draw_pixmap(0, 0, pm.as_ref(), &paint, t, None);
    // Three boxes of width 2r+1 make a gaussian of sigma² = r(r+1).
    let r = ((sigma * sigma + 0.25).sqrt() - 0.5).round().max(1.0) as usize;
    glove_paint::screens::blur_box(&mut c.pm, r);
    if dim > 0.0 {
        let k = 1.0 - dim.clamp(0.0, 1.0);
        for p in c.pm.data_mut().chunks_exact_mut(4) {
            for v in &mut p[..3] {
                *v = (*v as f32 * k) as u8;
            }
        }
    }
    Some(c)
}

pub fn to_tex(mut c: Canvas) -> Tex {
    let size = (c.w.round() as i32, c.h.round() as i32).into();
    let px = (c.px_width() as i32, c.px_height() as i32);
    if c.gpu_on() {
        // Recorded for the GPU: only the list is kept (the canvas has no pixels).
        let cmds = c.take_gpu();
        return Tex { pending: RefCell::new(None), cmds: RefCell::new(Some(cmds)), gpu: RefCell::new(None), size, px, live: None, raw: RefCell::new(None), blur: RefCell::new(None) };
    }
    // Painted on the CPU and sent as pixels (the audit counts it where it was made).
    if glove_paint::audit::on() {
        glove_paint::audit::painted_on_cpu([0, 0, px.0, px.1]);
    }
    Tex { pending: RefCell::new(Some(c)), cmds: RefCell::new(None), gpu: RefCell::new(None), size, px, live: None, raw: RefCell::new(None), blur: RefCell::new(None) }
}

// ---------------------------------------------------------------------------
// Informações das janelas
// ---------------------------------------------------------------------------

pub fn window_surface(w: &Window) -> Option<&WlSurface> {
    w.toplevel().map(|t| t.wl_surface())
}

/// A window of the system's password (glove-auth).
pub fn is_auth(w: &Window) -> bool {
    window_info(w).1 == "glove.Auth"
}

pub fn window_info(w: &Window) -> (String, String) {
    // App X11: o título e a "classe" (que faz as vezes do app_id).
    if let Some(x) = w.x11_surface() {
        let class = x.class();
        // A imagem do Vídeo pelo X11: o nome que o Vídeo deu ao mpv.
        let id = if x.instance() == crate::videohud::SCREEN_ID || class.is_empty() { x.instance() } else { class };
        return (x.title(), canonical_app_id(id));
    }
    let Some(s) = window_surface(w) else { return Default::default() };
    let (title, id) = with_states(s, |st| {
        st.data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|d| d.lock().ok().map(|d| (d.title.clone().unwrap_or_default(), d.app_id.clone().unwrap_or_default())))
            .unwrap_or_default()
    });
    (title, canonical_app_id(id))
}

/// The browsers the glove-browser opens (the Firefox, the default; the NetSurf with little
/// memory) count as the "Navegador" of the Dock.
pub fn canonical_app_id(id: String) -> String {
    match id.to_ascii_lowercase().as_str() {
        "firefox" | "firefox-esr" | "firefox_firefox" | "org.mozilla.firefox" | "netsurf" | "netsurf-gtk" | "netsurf-gtk3" => "glove.Browser".into(),
        // Each note of the Notes app has an app_id of its own (`glove.Notes.<n>`): one app.
        _ if note_number(&id).is_some() => NOTES_APP.into(),
        // A imagem do Vídeo (o mpv que ele abre) é do Vídeo: o nome, o ícone e o Dock dele.
        "glove.videoscreen" => crate::videohud::VIDEO_ID.into(),
        _ => id,
    }
}

/// The app id of the Notes app (each of its notes is `glove.Notes.<n>`).
pub const NOTES_APP: &str = "glove.Notes";

/// The note's number in an app id `glove.Notes.<n>`.
pub fn note_number(app_id: &str) -> Option<u32> {
    app_id.strip_prefix(NOTES_APP)?.strip_prefix('.')?.parse().ok()
}

/// The note shown by `w` (a window of the Notes app on the desk's layer), if it is one.
pub fn note_id(w: &Window) -> Option<u32> {
    if w.x11_surface().is_some() {
        return None;
    }
    let s = window_surface(w)?;
    let id = with_states(s, |st| st.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| d.lock().ok().and_then(|d| d.app_id.clone())))?;
    note_number(&id)
}

/// A janela pediu (e recebeu) bordas desenhadas pelo Glove?
/// Janela em tela cheia: guarda onde estava (sem a barra de título) para voltar.
pub struct Fullscreen(pub RefCell<Option<Rectangle<i32, Logical>>>);

pub fn is_fullscreen(w: &Window) -> bool {
    w.user_data().get::<Fullscreen>().is_some_and(|f| f.0.borrow().is_some())
}

pub fn is_ssd(w: &Window) -> bool {
    // Em tela cheia não há moldura.
    if is_fullscreen(w) {
        return false;
    }
    // The Video's picture (mpv): no title bar, its buttons float over the picture.
    if crate::videohud::raw_app_id(w).as_deref() == Some(crate::videohud::SCREEN_ID) {
        return false;
    }
    // App X11: moldura do Glove, menos quando o app desenha a dele.
    if let Some(x) = w.x11_surface() {
        return !x.is_override_redirect() && !x.is_decorated();
    }
    w.toplevel().map(|t| t.current_state().decoration_mode == Some(DecoMode::ServerSide)).unwrap_or(false)
}

/// O tamanho "de antes" de uma janela em zoom (`None`: não está em zoom).
pub fn zoom_restore(w: &Window) -> Option<Rectangle<i32, Logical>> {
    w.user_data().get::<RefCell<Restore>>().and_then(|r| r.borrow().0)
}

/// The window is no longer in zoom (it was arranged some other way).
pub fn clear_zoom_restore(w: &Window) {
    if let Some(r) = w.user_data().get::<RefCell<Restore>>() {
        r.borrow_mut().0 = None;
    }
}

/// Troca o tamanho "de antes" de uma janela em zoom.
pub fn set_zoom_restore(w: &Window, rect: Rectangle<i32, Logical>) {
    if let Some(r) = w.user_data().get::<RefCell<Restore>>() {
        r.borrow_mut().0 = Some(rect);
    }
}

/// Janela sem moldura de ninguém: sem a barra do Glove e sem a sombra do próprio app
/// (a geometria é a superfície inteira) — ex.: os alertas do glove-ui e a Jangada, que
/// põe os botões da janela na barra de ferramentas. O Glove dá a sombra e, no Moderno,
/// os quatro cantos arredondados.
pub fn bare_dialog(w: &Window) -> bool {
    if w.toplevel().is_none() {
        return false;
    }
    !is_ssd(w) && !is_fullscreen(w) && w.geometry().loc == (0, 0).into() && w.bbox().size == w.geometry().size
}

/// O que se sabe de uma janela: se ela é de um app que pediu a moldura do Glove (o
/// número da vez em que se conferiu, o resultado).
pub struct MolduraGlove(pub std::cell::Cell<Option<(u64, bool)>>);

pub fn deco_top(w: &Window) -> i32 {
    if is_ssd(w) { TITLE_H } else { 0 }
}

/// A Lixeira ($XDG_DATA_HOME/Trash/files) tem algum item?
/// Quantos itens há na lixeira (contando até o que enche o ícone).
pub fn trash_count() -> u8 {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")));
    let full = glove_paint::TRASH_FULL_AT as usize;
    base.and_then(|b| std::fs::read_dir(b.join("Trash/files")).ok()).map_or(0, |d| d.take(full).count() as u8)
}

/// The hash of a wallpaper style, for the keys that redraw it (no copy of the text).
pub fn wallpaper_style_key(style: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut k = std::collections::hash_map::DefaultHasher::new();
    style.hash(&mut k);
    k.finish()
}

/// Apps com janela "unificada" (título em metal emendado na barra de ferramentas).
pub const UNIFIED_APPS: [&str; 1] = ["glove.Files"];

/// Nome do app de uma janela, para mostrar ao usuário.
pub fn app_display_name(w: &Window) -> String {
    let (title, id) = window_info(w);
    if id.is_empty() { title } else { pretty_app_name(&id) }
}

/// Nome curto e bonito a partir do app_id ("org.gnome.TextEditor" → "TextEditor").
pub(crate) fn pretty_app_name(app_id: &str) -> String {
    // Apps do próprio Glove têm nomes em português.
    match app_id {
        "glove.Preferences" => return tr!("Preferências").into(),
        "glove.Calculator" => return tr!("Calculadora").into(),
        "glove.Clock" => return tr!("Relógio").into(),
        "glove.TextEditor" => return "Glove Writer".into(),
        "glove.Code" => return "Glove Code".into(),
        "glove.Forms" => return "Glove Forms".into(),
        "glove.Files" => return tr!("Arquivos").into(),
        "glove.Viewer" => return tr!("Visualizador").into(),
        "glove.Terminal" => return tr!("Terminal").into(),
        "glove.Notes" => return tr!("Lembretes").into(),
        "glove.Monitor" => return tr!("Monitor").into(),
        "glove.Shot" => return tr!("Captura").into(),
        "glove.Chars" => return tr!("Caracteres").into(),
        "glove.Find" => return tr!("Busca").into(),
        "glove.Disks" => return tr!("Discos").into(),
        "glove.Chess" => return tr!("Xadrez").into(),
        "glove.Archive" => return tr!("Utilitário de Arquivo").into(),
        "glove.Auth" => return tr!("Autenticação").into(),
        "glove.Browser" => return tr!("Navegador").into(),
        "glove.Music" => return tr!("Música").into(),
        "glove.Contacts" => return tr!("Contatos").into(),
        "glove.Calendar" => return tr!("Agenda").into(),
        "glove.Video" => return tr!("Vídeo").into(),
        "glove.Console" => return tr!("Registros").into(),
        "glove.Info" => return tr!("Informações do Sistema").into(),
        "glove.Help" => return tr!("Ajuda").into(),
        "glove.Dictionary" => return tr!("Dicionário").into(),
        "glove.Fonts" => return tr!("Livro de Fontes").into(),
        "glove.Mail" => return tr!("Correio").into(),
        "glove.Welcome" => return tr!("Bem-vindo").into(),
        id if id.starts_with("glove.") => return "Glove".into(),
        _ => {}
    }
    let last = app_id.rsplit('.').next().unwrap_or(app_id);
    let mut c = last.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Cache por janela das peças desenhadas.
#[derive(Default)]
pub struct Deco {
    title_key: Option<(i32, TitleBarState, String, u64, Option<std::path::PathBuf>)>,
    pub title: Option<Tex>,
    shadow_key: Option<(i32, i32, bool, u64)>,
    pub shadows: Vec<(i32, i32, Tex)>,
    /// The Video's picture: the three window buttons floating over it (no title bar).
    buttons_key: Option<(TitleBarState, u64)>,
    pub buttons: Option<Tex>,
}

/// Posição e tamanho antes do zoom.
#[derive(Default)]
struct Restore(Option<Rectangle<i32, Logical>>);

/// Marca que a janela já foi posicionada na primeira exibição: quando, e onde
/// o Glove a deixou (para centralizar de novo se o app mudar o tamanho logo depois).
pub struct Placed(std::cell::Cell<Option<(std::time::Instant, Point<i32, Logical>)>>);

/// Deslocamento de cada degrau da cascata (janelas do mesmo app).
const CASCADE: i32 = 26;
const CASCADE_STEPS: i32 = 6;

/// Primeiro degrau livre da cascata, dados os ocupados; com todos ocupados, recomeça.
pub fn cascade_step(taken: &[i32]) -> i32 {
    (0..CASCADE_STEPS).find(|k| !taken.contains(k)).unwrap_or(taken.len() as i32 % CASCADE_STEPS)
}

/// Degrau da cascata em que está uma janela deslocada `(dx, dy)` do centro, se
/// estiver em algum (com folga de poucos pixels: a área útil e a barra de título
/// mudam um pouco entre uma janela e outra).
pub fn cascade_slot(dx: i32, dy: i32) -> Option<i32> {
    let k = (dx + CASCADE / 2).div_euclid(CASCADE);
    ((0..CASCADE_STEPS).contains(&k) && (dx - k * CASCADE).abs() <= 6 && (dy - k * CASCADE).abs() <= 6).then_some(k)
}

/// Canto de uma janela de tamanho `size` (sem a barra de título, de altura `top`)
/// centralizada na área útil. Se não couber, encosta em cima e à esquerda.
pub fn centered(size: Size<i32, Logical>, top: i32, area: Rectangle<i32, Logical>) -> Point<i32, Logical> {
    let x = area.loc.x + ((area.size.w - size.w) / 2).max(0);
    let y = area.loc.y + top + ((area.size.h - top - size.h) / 2).max(0);
    (x, y).into()
}

/// Último tamanho visto da janela (para saber quando o app mudou o tamanho dela).
struct LastSize(std::cell::Cell<(i32, i32)>);

// ---------------------------------------------------------------------------
// Peças globais (barra de menu, Dock, menu aberto, papel de parede)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    About,
    /// All Apps: open an app (its index), uninstall one (its launcher).
    GradeLaunch(usize),
    Uninstall(std::path::PathBuf),
    /// The clipboard history: make an entry the clipboard; that and paste it; delete one;
    /// clear the history.
    ClipUse(u64),
    ClipPaste(u64),
    ClipDelete(u64),
    ClipClear,
    /// Um item do menu de um app da bandeja: (a chave do ícone, o id do item).
    Bandeja(String, i32),
    /// Para a gravação de tela em andamento (o item do indicador na barra).
    StopRecording,
    /// Abre a Ajuda do Glove.
    Help,
    Preferences,
    /// Liga/desliga a ampliação do Dock.
    DockMagnification,
    DockAutohide,
    /// "left", "bottom" ou "right".
    SetDockSide(String),
    DockPreferences,
    /// Abre um app dos Itens Recentes (app_id).
    RecentApp(String),
    /// Abre um documento dos Itens Recentes.
    RecentDocument(std::path::PathBuf),
    ClearRecent,
    ForceQuit,
    Lock,
    Sleep,
    Restart,
    ShutDown,
    LogOut,
    /// "Sobre <app>" genérico dos apps do Glove: (app_id, nome).
    AboutApp(String, String),
    /// Esconde as janelas do app em foco.
    HideApp(u32),
    HideOthers(u32),
    ShowAll,
    MinimizeWindow(Window),
    ZoomWindow(Window),
    FullscreenWindow(Window),
    BringAllToFront(u32),
    /// Janela escolhida na lista do menu Janela.
    FocusWindow(Window),
    /// Menu do Dock: fixar/tirar o app (app_id, pid de uma janela dele).
    ToggleKeepInDock(String, u32),
    /// Abre no Arquivos a pasta do programa (comando do app).
    ShowInFiles(String),
    DockRun(DockAction),
    /// Abre mais uma instância do app (comando, app_id), mesmo já aberto.
    NewInstance(String, String),
    /// Esvaziar a Lixeira (com confirmação, no Arquivos).
    EmptyTrash,
    /// Pilha de Downloads: abrir o item, mostrá-lo no Arquivos, mandar para o Lixo ou
    /// apagar (com confirmação, no Arquivos).
    StackOpen(std::path::PathBuf),
    StackReveal(std::path::PathBuf),
    StackTrash(std::path::PathBuf),
    StackDelete(std::path::PathBuf),
    /// Como a pilha abre: em leque (true) ou em grade.
    StackView(bool),
    /// Tira a pilha de Downloads do Dock.
    RemoveStack,
    /// Menu do monitor: (saída, "LxA@Hz").
    SetMode(String, String),
    ToggleBatteryPercent,
    /// Abre as Preferências num painel.
    OpenPrefs(String),
    /// Troca rápida de usuário: bloqueia e vai para o console da sessão dele.
    SwitchToVt(u32),
    /// Troca rápida de usuário: bloqueia e mostra a tela de entrar.
    LoginWindow,
    /// Liga (true) ou desliga o Wi-Fi.
    SetWifi(bool),
    /// Relógio da barra com ponteiros (true) ou números.
    ClockAnalog(bool),
    /// Layout de teclado do Menu de Entrada ("us:intl").
    SetLayout(String),
    /// Entrar numa rede: (nome, pede senha).
    JoinWifi(String, bool),
    /// Fecha todas as janelas do app em foco.
    QuitApp(u32),
    /// Item de um menu do próprio app.
    Client(u32, String),
    /// Comando da mesa (menus da mesa e a barra com a mesa em foco).
    Desk(crate::desk::DeskCmd),
}

/// Qual menu da barra está aberto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarTarget {
    Logo,
    /// 0 = menu com o nome do app; 1.. = menus do app.
    Title(usize),
    /// Extra da barra (volume, bateria, monitor), pela posição.
    Extra(usize),
    /// Menu de um ícone do Dock (pela posição no Dock).
    Dock(usize),
    /// Menu de contexto (botão direito na mesa).
    Context,
}

/// Item de menu com o que ele faz e, se for submenu, os filhos.
#[derive(Clone, Debug)]
pub struct MenuNode {
    pub item: MenuItem,
    pub action: Option<MenuAction>,
    pub sub: Vec<MenuNode>,
}

impl MenuNode {
    pub fn new(item: MenuItem, action: Option<MenuAction>) -> Self {
        Self { item, action, sub: Vec::new() }
    }
    pub fn sep() -> Self {
        Self::new(MenuItem::sep(), None)
    }
    pub fn submenu(label: impl Into<String>, sub: Vec<MenuNode>) -> Self {
        Self { item: MenuItem::sub(label), action: None, sub }
    }
    /// Pode ser escolhido (pelo mouse ou pelas setas).
    fn selectable(&self) -> bool {
        !self.item.separator && self.item.enabled
    }
}

/// Um painel do menu aberto: o menu da barra ou um submenu.
pub struct MenuLevel {
    pub nodes: Vec<MenuNode>,
    pub items: Vec<MenuItem>,
    /// Posição do conteúdo (sem a margem de sombra).
    pub origin: Point<i32, Logical>,
    pub size: Size<i32, Logical>,
    pub hover: Option<usize>,
    /// Item do nível anterior que abriu este submenu.
    pub parent: Option<usize>,
    key: Option<(Option<usize>, u64)>,
    pub buffer: Option<Tex>,
}

impl MenuLevel {
    pub fn buffer_pos(&self) -> Point<i32, Logical> {
        (self.origin.x - MENU_SHADOW, self.origin.y).into()
    }
    /// Próximo item escolhível a partir do atual, na direção `dir` (±1), dando a volta.
    fn step(&self, dir: i32) -> Option<usize> {
        let n = self.nodes.len() as i32;
        let start = self.hover.map(|h| h as i32).unwrap_or(if dir > 0 { -1 } else { n });
        (1..=n).map(|k| (start + dir * k).rem_euclid(n) as usize).find(|&i| self.nodes[i].selectable())
    }
}

/// Menu aberto: o painel da barra e os submenus abertos a partir dele.
pub struct OpenMenu {
    pub target: BarTarget,
    pub levels: Vec<MenuLevel>,
    /// Menus do Dock: posição do bico (relativa ao conteúdo).
    pub pointer_x: Option<f32>,
}

/// Teclas que os menus abertos tratam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuKey {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Close,
    /// Qualquer outra tecla: engolida enquanto o menu está aberto.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockAction {
    App(usize),
    /// App aberto que não está fixo no Dock (pelo app_id).
    Running(String),
    Restore(usize),
    /// A pilha de Downloads (a pasta em grade, acima do ícone).
    Stack,
    Trash,
}

/// Peças do Dock como texturas. Cada ícone (com a sombra) é desenhado uma vez
/// por faixa de tamanho e a GPU o escala; a prateleira só é refeita quando muda
/// de tamanho. Assim a ampliação quase não gasta CPU.
/// The Dock of a monitor that is not the live one: its own items (the minimized windows
/// of that monitor), drawn without zoom.
pub struct StillDock {
    pub area: Rectangle<i32, Logical>,
    pub layout: DockLayout,
    pub gpu: DockGpu,
}

impl DockGpu {
    /// Every picture of this Dock (to send them to the GPU ahead: see `startup_warm_gpu`).
    pub fn textures(&self) -> Vec<&Tex> {
        let mut v: Vec<&Tex> = self.shelf.iter().map(|s| &s.1).collect();
        v.extend(self.seps.iter().map(|s| &s.1));
        v.extend(self.inds.iter().map(|s| &s.1));
        v.extend(self.icons.iter().map(|e| &*e.tex));
        v
    }
}

#[derive(Default)]
pub struct DockGpu {
    /// Tema, ícones, desenho e escala das peças guardadas (mudou → refaz tudo).
    stamp: u64,
    shelf: Option<((u32, u32, u8), Tex)>,
    seps: Vec<((u32, u8), Tex)>,
    inds: Vec<(u8, Tex)>,
    label: Option<(String, Tex)>,
    /// (ícone, pixels, cópia) → textura, margem e lado lógicos, último quadro usado.
    icons: Vec<IconTex>,
    frame: u64,
    /// O que desenhar no quadro atual (coordenadas relativas ao Dock).
    pub scene: Option<chrome::DockScene>,
    /// (textura, x, y, largura, altura) de cada ícone.
    pub icon_places: Vec<(std::rc::Rc<Tex>, f64, f64, f64, f64)>,
}

struct IconTex {
    key: (String, u32, u32),
    tex: std::rc::Rc<Tex>,
    pad: f32,
    side: f32,
    used: u64,
}

impl DockGpu {
    /// Uma textura por instância: a mesma peça duas vezes no quadro precisa de
    /// duas (o controle de dano da GPU identifica cada elemento pela textura).
    pub fn seps(&self) -> impl Iterator<Item = &Tex> {
        self.seps.iter().map(|(_, t)| t)
    }
    pub fn inds(&self) -> impl Iterator<Item = &Tex> {
        self.inds.iter().map(|(_, t)| t)
    }
    pub fn shelf(&self) -> Option<&Tex> {
        self.shelf.as_ref().map(|(_, t)| t)
    }
    pub fn label(&self) -> Option<&Tex> {
        self.label.as_ref().map(|(_, t)| t)
    }
}

#[derive(Default)]
pub struct Chrome {
    pub out_size: (i32, i32),
    /// The size, the scale, the theme's colors and the style (hashed) of `wallpaper`.
    wallpaper_key: Option<(i32, i32, u32, &'static str, u64)>,
    /// A área útil do último quadro: mudou (o Dock mudou de tamanho, de lado, ou a
    /// ocultação automática foi ligada ou desligada), as janelas em zoom acompanham.
    pub last_work_area: Option<Rectangle<i32, Logical>>,
    pub wallpaper: Option<Tex>,
    menubar_key: Option<(i32, Vec<String>, Vec<chrome::Extra>, String, Option<BarTarget>, Option<usize>, bool, u64)>,
    pub menubar: Option<Tex>,
    pub logo_range: (f32, f32),
    /// Faixas dos títulos de menu (o primeiro é o nome do app).
    pub title_ranges: Vec<(f32, f32)>,
    /// Faixas dos extras da barra (volume, bateria, monitor).
    pub extra_ranges: Vec<(f32, f32)>,
    /// Faixa da lupa da Busca Rápida.
    pub search_range: (f32, f32),
    /// A barra de cada monitor extra (mesa estendida).
    pub extra_bars: Vec<crate::telas::ExtraBar>,

    pub dock_items: Vec<DockItem>,
    pub dock_actions: Vec<DockAction>,
    pub dock_layout: Option<DockLayout>,
    pub dock_hover_x: Option<f32>,
    /// Última posição do mouse no Dock (a ampliação some a partir dela ao sair).
    pub dock_last_x: f32,
    /// Força da ampliação (0 a 1) e a animação em curso: (de, para, início).
    pub dock_zoom: f32,
    pub dock_zoom_anim: Option<(f32, f32, std::time::Instant)>,
    /// The size of the Dock's icons as drawn (0 before the first frame): it follows the
    /// setting with a short animation (`dock_size_step`), with the one under way.
    pub dock_base: f32,
    pub dock_base_anim: Option<(f32, f32, std::time::Instant)>,
    /// Borda em que o Dock fica.
    pub dock_side: chrome::DockSide,
    /// Ocultar automaticamente: 0 = à vista, 1 = escondido; e a animação (de, para, início).
    pub dock_hide: f32,
    pub dock_hide_anim: Option<(f32, f32, std::time::Instant)>,
    /// Tela cheia: a barra de menu e o Dock entram juntos (0 = fora, 1 = à vista) e
    /// a animação; `fs` = a janela de cima está em tela cheia.
    pub peek: f32,
    pub peek_anim: Option<(f32, f32, std::time::Instant)>,
    pub fs: bool,
    /// A Lixeira tem itens (e quando foi conferido).
    pub trash_full: (u8, Option<std::time::Instant>),
    pub dock_hover: Option<usize>,
    pub dock_pressed: Option<usize>,
    /// O Dock em peças na GPU: a ampliação só muda posições e tamanhos.
    pub dock_gpu: DockGpu,
    /// Some of the Dock's icons are still to be drawn (the session's splash waits for them).
    pub dock_incomplete: bool,
    /// The Docks of the other monitors, drawn still (each with its own minimized
    /// windows); the one under the mouse is the live one above.
    pub dock_stills: Vec<StillDock>,
    /// The monitor of the live Dock (the one under the mouse, which zooms and answers
    /// clicks); None = the main one.
    pub dock_zoom_area: Option<Rectangle<i32, Logical>>,
    /// Ocultar automaticamente, com o Dock em todos os monitores: o monitor em que ele foi
    /// revelado (só lá ele aparece e responde ao mouse). None = o principal.
    pub dock_reveal: Option<Rectangle<i32, Logical>>,
    /// Since when the mouse rests on the edge (the hidden Dock comes up after a moment,
    /// as on the Mac: a click near the edge does not bring it), and the timer to check.
    pub dock_edge_since: Option<std::time::Instant>,
    pub dock_edge_timer: bool,
    /// The mouse keeps the hidden Dock in view (on the edge, on the Dock, its menu).
    pub dock_keep_pointer: bool,
    /// Escala usada no último desenho (mudou → refaz tudo).
    pub last_scale: f64,

    pub menu: Option<OpenMenu>,
    /// Janela com o mouse sobre os botões (mostra os símbolos).
    pub hover_buttons: Option<Window>,
    pub pressed_button: Option<(Window, TitleButton)>,
    /// Engole o próximo "soltar" do mouse (o clique foi do Glove).
    pub swallow_release: bool,
}

/// Duração da entrada e da saída da ampliação do Dock.
pub const DOCK_ZOOM_SECS: f32 = 0.16;

/// How long the Dock takes to reach a new size. The same interval the Preferences save
/// at while a slider is dragged: step after step, it moves without stopping.
pub const DOCK_SIZE_SECS: f32 = 0.15;

/// The Dock's size going to `target` (the setting): the size to draw now and the
/// animation still under way. The slider of the Preferences changes the setting in steps
/// (one save every 150 ms); the Dock goes from where it is to each one in a straight line,
/// so it grows and shrinks along with the slider. Before the first frame, or reducing
/// effects, at once.
pub fn dock_size_step(now: f32, anim: Option<(f32, f32, std::time::Instant)>, target: f32, at: std::time::Instant, reduce: bool) -> (f32, Option<(f32, f32, std::time::Instant)>) {
    if now <= 0.0 || reduce {
        return (target, None);
    }
    let anim = match anim {
        Some(a) if a.1 == target => Some(a),
        _ if now != target => Some((now, target, at)),
        _ => None,
    };
    let Some((from, to, start)) = anim else { return (now, None) };
    let t = (at.saturating_duration_since(start).as_secs_f32() / DOCK_SIZE_SECS).min(1.0);
    if t >= 1.0 {
        (to, None)
    } else {
        (from + (to - from) * t, Some((from, to, start)))
    }
}

/// Whether the windows in zoom follow a new useful area now. Not while the Dock is
/// changing size or a button is held (a slider of the Preferences being dragged: a window
/// in zoom moved at each step, and the slider ran from under the mouse): the area stays
/// noted as not followed yet, and they follow it once it settles. Returns (follow now,
/// the area to note as followed).
pub fn follow_work_area(last: Option<Rectangle<i32, Logical>>, area: Rectangle<i32, Logical>, waiting: bool) -> (bool, Option<Rectangle<i32, Logical>>) {
    match last {
        None => (false, Some(area)),
        Some(a) if a == area => (false, last),
        Some(_) if waiting => (false, last),
        Some(_) => (true, Some(area)),
    }
}

impl Chrome {
    /// Começa a animar a ampliação até `to` (1 ao entrar no Dock, 0 ao sair).
    pub fn animate_dock_zoom(&mut self, to: f32) {
        let current_to = self.dock_zoom_anim.map(|a| a.1).unwrap_or(self.dock_zoom);
        if current_to != to {
            self.dock_zoom_anim = Some((self.dock_zoom, to, std::time::Instant::now()));
        }
    }

    pub fn dock_pos(&self) -> Point<i32, Logical> {
        self.dock_pos_for(self.out_size)
    }

    /// Onde fica o Dock numa tela de tamanho (w, h), relativo a ela.
    pub fn dock_pos_for(&self, size: (i32, i32)) -> Point<i32, Logical> {
        match &self.dock_layout {
            Some(l) => self.dock_pos_layout(l, size),
            None => (0, size.1).into(),
        }
    }

    /// Onde fica um Dock com o desenho `l` numa tela de tamanho (w, h).
    pub fn dock_pos_layout(&self, l: &DockLayout, size: (i32, i32)) -> Point<i32, Logical> {
        // Escondido: desliza para fora pela borda (sobra só a sombra da prateleira). Em
        // tela cheia, entra e sai junto com a barra de menu.
        let hide = if self.fs { self.dock_hide.max(1.0 - self.peek) } else { self.dock_hide };
        self.dock_pos_hidden(l, size, hide)
    }

    /// Where a Dock with the layout `l` sits, `hide` of the way out (0 = shown, 1 = hidden).
    pub fn dock_pos_hidden(&self, l: &DockLayout, (w, h): (i32, i32), hide: f32) -> Point<i32, Logical> {
        let (lw, lh) = (l.width as i32, l.height as i32);
        match self.dock_side {
            chrome::DockSide::Bottom => {
                let out = (hide * l.height as f32) as i32;
                ((w - lw) / 2, h - lh + out).into()
            }
            chrome::DockSide::Left => {
                let out = (hide * l.width as f32) as i32;
                (-out, (h - lh) / 2).into()
            }
            chrome::DockSide::Right => {
                let out = (hide * l.width as f32) as i32;
                (w - lw + out, (h - lh) / 2).into()
            }
        }
    }

    /// Começa a esconder (1) ou mostrar (0) o Dock.
    pub fn animate_dock_hide(&mut self, to: f32) {
        let current_to = self.dock_hide_anim.map(|a| a.1).unwrap_or(self.dock_hide);
        if current_to != to {
            self.dock_hide_anim = Some((self.dock_hide, to, std::time::Instant::now()));
        }
    }
}

// ---------------------------------------------------------------------------
// Teste de clique
// ---------------------------------------------------------------------------

pub enum Hit {
    /// Menu aberto: (nível, item).
    Menu(usize, Option<usize>),
    /// Painel Forçar Encerrar.
    ForceQuit(chrome::FqHit),
    /// Controle de volume (y relativo ao conteúdo).
    /// The sound menu (the point relative to its content).
    VolumeSlider(f32, f32),
    /// Central de controle: a parte sob o mouse (None = o fundo) e o x relativo.
    Control(Option<chrome::ControlPart>, f32),
    /// Lupa da Busca Rápida na barra.
    SearchButton,
    /// Painel da Busca Rápida (linha sob o mouse).
    Search(Option<usize>),
    MenuBar { target: Option<BarTarget> },
    Dock(Option<usize>),
    /// A pilha de Downloads aberta (a parte sob o mouse).
    Stack(Option<chrome::StackPart>),
    Title { window: Window, button: Option<TitleButton>, group: bool, pill: bool, proxy: Option<std::path::PathBuf> },
    Resize(Window, ResizeEdge),
    Client(Window),
    /// Ícone na mesa (o disco ou um removível).
    DesktopIcon(usize),
    Desktop,
}

impl Glove {
    pub fn output_size(&self) -> (i32, i32) {
        self.primary()
            .and_then(|o| self.space.output_geometry(o))
            .map(|g| (g.size.w, g.size.h))
            .unwrap_or((1280, 800))
    }

    pub fn hit_test(&self, pos: Point<f64, Logical>) -> Hit {
        // A barra ou o Dock de um monitor extra: vale o ponto equivalente no principal.
        if let Some((q, _)) = self.chrome_translate(pos) {
            return self.hit_test(q);
        }
        let (px, py) = (pos.x, pos.y);
        // Tela de login: só a janela do app de login responde.
        if self.greeter {
            return self.space.element_under(pos).map(|(w, _)| Hit::Client(w.clone())).unwrap_or(Hit::Desktop);
        }

        if let Some(m) = &self.chrome.menu {
            // O submenu mais interno fica por cima.
            for (l, lv) in m.levels.iter().enumerate().rev() {
                if Rectangle::new(lv.origin, lv.size).to_f64().contains(pos) {
                    return Hit::Menu(l, chrome::menu_item_at(&lv.items, (py - lv.origin.y as f64) as f32));
                }
            }
        }
        if let Some((part, x)) = self.control_hit(pos) {
            return Hit::Control(part, x);
        }
        if let Some((x, y)) = self.volume_slider_y(pos) {
            return Hit::VolumeSlider(x, y);
        }
        if let Some(r) = self.search_hit(pos) {
            return Hit::Search(r);
        }
        if let Some(r) = self.pilha_hit(pos) {
            return Hit::Stack(r);
        }
        if let Some(h) = self.force_quit_hit(pos) {
            return Hit::ForceQuit(h);
        }
        for w in self.x11_overlays.iter().rev() {
            if let Some(x) = w.x11_surface() {
                // A window with nothing drawn (the InputOnly one Wine maps over the whole
                // screen to confine the mouse when a game holds it) is not under the mouse: it
                // took every click and every movement from the game below.
                if x.wl_surface().is_none() {
                    continue;
                }
                let g = self.x11_geometry(x);
                // Only where it takes input (its input region, a buffer there).
                if g.to_f64().contains(pos) && w.surface_under(pos - g.loc.to_f64(), WindowSurfaceType::ALL).is_some() {
                    return Hit::Client(w.clone());
                }
            }
        }
        let (ow, _) = self.output_size();
        let covered = self.fullscreen_cover();
        if !covered && py >= 0.0 && py < MENUBAR_H as f64 && px >= 0.0 && px < ow as f64 {
            let (a, b) = self.chrome.logo_range;
            if px >= a as f64 && px < b as f64 {
                return Hit::MenuBar { target: Some(BarTarget::Logo) };
            }
            let (sa, sb) = self.chrome.search_range;
            if px >= sa as f64 && px < sb as f64 {
                return Hit::SearchButton;
            }
            if let Some(k) = self.chrome.extra_ranges.iter().position(|(a, b)| px >= *a as f64 && px < *b as f64) {
                return Hit::MenuBar { target: Some(BarTarget::Extra(k)) };
            }
            let t = self.chrome.title_ranges.iter().position(|(a, b)| px >= *a as f64 && px < *b as f64);
            return Hit::MenuBar { target: t.map(BarTarget::Title) };
        }
        // Only the live Dock answers here (the one of the monitor under the mouse; on an
        // extra monitor, through the translated point).
        let real = self.output_rect_at(self.pointer_pos);
        let dock_aqui = self.dock_shown_on(real) && (real.is_none() || real == self.live_dock_area());
        if let Some(l) = self.chrome.dock_layout.as_ref().filter(|_| dock_aqui && self.chrome.dock_hide < 0.5 && !covered && !(self.chrome.fs && self.chrome.peek < 0.5)) {
            let d = self.chrome.dock_pos();
            let (lx, ly) = ((px - d.x as f64) as f32, (py - d.y as f64) as f32);
            if chrome::dock_contains(l, lx, ly) {
                return Hit::Dock(chrome::dock_item_at(l, lx, ly));
            }
        }

        for w in self.space.elements().rev() {
            let Some(geo) = self.space.element_geometry(w) else { continue };
            let ssd = is_ssd(w);
            let top = if ssd { TITLE_H } else { 0 };
            // Popups da janela (lista suspensa, menu) ficam por cima da barra de título
            // dela e podem passar das bordas: valem antes da barra.
            let render_loc = geo.loc - w.geometry().loc;
            if w.surface_under(pos - render_loc.to_f64(), WindowSurfaceType::POPUP).is_some() {
                return Hit::Client(w.clone());
            }
            // The Video's picture: its buttons floating over it, while they show.
            if let Some(r) = self.video_buttons_rect(w) {
                if r.to_f64().contains(pos) {
                    let (tx, ty) = ((px - r.loc.x as f64) as f32, (py - r.loc.y as f64) as f32);
                    return Hit::Title { window: w.clone(), button: chrome::title_button_at(tx, ty), group: chrome::over_button_group(tx, ty), pill: false, proxy: None };
                }
            }
            if ssd {
                let title = Rectangle::new((geo.loc.x, geo.loc.y - top).into(), (geo.size.w, top).into()).to_f64();
                if title.contains(pos) {
                    let (tx, ty) = ((px - title.loc.x) as f32, (py - title.loc.y) as f32);
                    let (pill, doc) = self.window_extras(w);
                    let (bx, by, bw, bh) = chrome::title_pill_rect(geo.size.w as f32);
                    let pill = pill && tx >= bx - 3.0 && tx <= bx + bw + 3.0 && ty >= by - 3.0 && ty <= by + bh + 3.0;
                    let proxy = doc.filter(|_| {
                        let (ix, _, _) = chrome::title_layout(&self.fonts, geo.size.w as f32, &window_info(w).0, true);
                        ix.is_some_and(|ix| tx >= ix - 2.0 && tx <= ix + 18.0)
                    });
                    return Hit::Title {
                        window: w.clone(),
                        button: chrome::title_button_at(tx, ty),
                        group: chrome::over_button_group(tx, ty),
                        pill,
                        proxy,
                    };
                }
            }
            if w.surface_under(pos - render_loc.to_f64(), WindowSurfaceType::ALL).is_some() {
                return Hit::Client(w.clone());
            }
            // The border to resize, just outside the window: also for the windows that draw
            // their own title bar (the Jangada, apps without the GTK frame), which had no way
            // to be resized. A frame drawn by the app with its shadow is part of its surface
            // and was answered above.
            if !fixed_size(w) {
                let frame = Rectangle::new((geo.loc.x, geo.loc.y - top).into(), (geo.size.w, geo.size.h + top).into());
                let b = RESIZE_BORDER as f64;
                let f = frame.to_f64();
                let outer = Rectangle::new((f.loc.x - b, f.loc.y - b).into(), (f.size.w + 2.0 * b, f.size.h + 2.0 * b).into());
                if outer.contains(pos) && !f.contains(pos) {
                    let mut e = ResizeEdge::empty();
                    if px < f.loc.x {
                        e |= ResizeEdge::LEFT;
                    }
                    if px >= f.loc.x + f.size.w {
                        e |= ResizeEdge::RIGHT;
                    }
                    if py < f.loc.y {
                        e |= ResizeEdge::TOP;
                    }
                    if py >= f.loc.y + f.size.h {
                        e |= ResizeEdge::BOTTOM;
                    }
                    // Perto de um canto, a borda redimensiona nas duas direções.
                    let c = RESIZE_CORNER as f64;
                    if e.intersects(ResizeEdge::LEFT | ResizeEdge::RIGHT) {
                        if py < f.loc.y + c {
                            e |= ResizeEdge::TOP;
                        } else if py >= f.loc.y + f.size.h - c {
                            e |= ResizeEdge::BOTTOM;
                        }
                    }
                    if e.intersects(ResizeEdge::TOP | ResizeEdge::BOTTOM) {
                        if px < f.loc.x + c {
                            e |= ResizeEdge::LEFT;
                        } else if px >= f.loc.x + f.size.w - c {
                            e |= ResizeEdge::RIGHT;
                        }
                    }
                    return Hit::Resize(w.clone(), e);
                }
            }
        }
        if !self.greeter {
            if let Some(i) = self.desk_item_at(pos) {
                return Hit::DesktopIcon(i);
            }
        }
        Hit::Desktop
    }

    /// Pendrives e pasta Mesa (chamado pelo relógio de 1 s).
    pub fn refresh_desk_items(&mut self) {
        self.refresh_desk(false);
    }

    // -----------------------------------------------------------------------
    // Foco e ações de janela
    // -----------------------------------------------------------------------

    pub fn focused_window(&self) -> Option<Window> {
        use crate::handlers::focus::KbFocus;
        let focus = self.seat.get_keyboard()?.current_focus()?;
        // Popup com o teclado (lista suspensa aberta): a janela é a dona dele, que
        // continua ativa (barra de título acesa) enquanto o popup está aberto.
        let focus = match focus {
            KbFocus::Wl(s) => KbFocus::Wl(self.popups.find_popup(&s).and_then(|p| smithay::desktop::find_popup_root_surface(&p).ok()).unwrap_or(s)),
            f => f,
        };
        self.space
            .elements()
            .find(|w| match &focus {
                KbFocus::Wl(s) => window_surface(w) == Some(s),
                KbFocus::X11(x) => w.x11_surface() == Some(x),
            })
            .cloned()
    }

    /// Põe por cima de `w` as janelas que têm `w` como dona (xdg `set_parent`), e as
    /// delas, na ordem em que estavam.
    pub(crate) fn raise_children(&mut self, w: &Window) {
        let mut owners: Vec<smithay::reexports::wayland_server::protocol::wl_surface::WlSurface> = w.toplevel().map(|t| t.wl_surface().clone()).into_iter().collect();
        // Poucos níveis (um alerta de um diálogo): o limite só evita uma volta sem fim.
        for _ in 0..4 {
            if owners.is_empty() {
                break;
            }
            let kids: Vec<Window> = self.space.elements().filter(|e| e.toplevel().and_then(|t| t.parent()).is_some_and(|p| owners.contains(&p))).cloned().collect();
            owners = kids.iter().filter_map(|k| k.toplevel().map(|t| t.wl_surface().clone())).collect();
            for k in kids {
                self.space.raise_element(&k, false);
            }
        }
    }

    pub fn focus_window(&mut self, window: Option<Window>) {
        self.focus_window_inner(window);
        // A trava do mouse e as teclas dos jogos só valem na janela em foco.
        self.update_pointer_constraint();
        self.update_key_inhibit();
    }

    fn focus_window_inner(&mut self, window: Option<Window>) {
        let serial = SERIAL_COUNTER.next_serial();
        let keyboard = self.seat.get_keyboard().unwrap();
        match window {
            // Menus e dicas X11 nunca levam o foco.
            Some(w) if self.x11_overlays.contains(&w) => return,
            Some(w) => {
                // Janela de outra mesa virtual: vai até lá primeiro.
                if self.desk_of(&w).is_some() {
                    self.reveal_window(&w);
                }
                // Renomeando na mesa e clicou numa janela: o nome novo vale.
                self.desk_commit_rename();
                self.space.raise_element(&w, true);
                // Os diálogos da janela (alerta, Abrir/Salvar, confirmação) ficam por cima
                // dela: um clique na dona não os esconde atrás. O teclado fica com a
                // clicada (uma janela com dona também pode ser uma janela solta de um app GTK).
                self.raise_children(&w);
                // O vídeo e os controles presos nele vêm juntos (os controles por cima).
                self.raise_video_pair(&w);
                // A note stays on the desk's layer, under the other windows, even with the keyboard.
                self.sink_notes();
                // The system's password window stays above the other windows: an app that
                // maps after it (the one that asked) does not cover it.
                self.raise_auth();
                self.note_app_used(&w);
                if let Some(x) = w.x11_surface() {
                    if let Some(wm) = self.xwm.as_mut() {
                        let _ = wm.raise_window(x);
                    }
                }
                // A imagem do Vídeo: o teclado vai para os controles presos nela (os atalhos e
                // os menus são do Vídeo; o mpv não os conhece).
                let kb = self.video_pins.iter().find(|p| p.screen == w).map(|p| p.hud.clone()).unwrap_or_else(|| w.clone());
                let target = match kb.x11_surface() {
                    Some(x) => Some(crate::handlers::focus::KbFocus::X11(x.clone())),
                    None => window_surface(&kb).cloned().map(Into::into),
                };
                // O Wine e o Proton pegam o teclado eles mesmos (WM_TAKE_FOCUS) e às vezes
                // recusam o pedido: o Glove confere e pede de novo (xfoco.rs).
                let pede = kb.x11_surface().filter(|x| x.hints().is_some_and(|h| h.input == Some(false))).map(|x| x.window_id());
                crate::xfoco::focou(self.xdisplay, pede);
                keyboard.set_focus(self, target, serial);
            }
            None => {
                for w in self.space.elements() {
                    w.set_activated(false);
                }
                crate::xfoco::focou(self.xdisplay, None);
                keyboard.set_focus(self, None, serial);
            }
        }
        for w in self.space.elements() {
            if let Some(t) = w.toplevel() {
                t.send_pending_configure();
            }
        }
        self.dirty = true;
    }

    /// A janela começou a ser arrastada ou redimensionada: os menus abertos dela fecham
    /// (senão ficam parados no meio da tela, longe da janela). Os popups Wayland
    /// recebem `popup_done`. Os menus X11 (override-redirect) não podem ser fechados
    /// nem movidos pelo compositor (e o Java não os fecha ao perder o foco): os do mesmo
    /// app saem de cena (nem desenho nem mouse), e o app os fecha no próximo clique na
    /// janela; se ele os mostrar de novo, voltam. Os de outros apps ficam como estão.
    pub fn dismiss_menus_for_move(&mut self, window: &Window) {
        if let Some(surface) = window.toplevel().map(|t| t.wl_surface().clone()) {
            let popups: Vec<smithay::desktop::PopupKind> = smithay::desktop::PopupManager::popups_for_surface(&surface).map(|(p, _)| p).collect();
            for popup in popups {
                if let smithay::desktop::PopupKind::Xdg(ref xdg) = popup {
                    xdg.send_popup_done();
                }
                let _ = smithay::desktop::PopupManager::dismiss_popup(&surface, &popup);
            }
        }
        let Some(x) = window.x11_surface().cloned() else { return };
        let pid = x.pid();
        let mine = pid.is_some() && self.x11_overlays.iter().any(|o| o.x11_surface().and_then(|s| s.pid()) == pid);
        if mine {
            self.x11_overlays.retain(|o| o.x11_surface().and_then(|s| s.pid()) != pid);
            self.dirty = true;
        }
    }

    /// Dá foco à janela mais alta que sobrou (depois de fechar/minimizar).
    pub fn focus_topmost(&mut self, except: Option<&WlSurface>) {
        let next = self.space.elements().rev().find(|w| except.is_none() || window_surface(w) != except).cloned();
        self.focus_window(next);
    }

    pub fn close_window(&mut self, w: &Window) {
        if let Some(t) = w.toplevel() {
            t.send_close();
        } else if let Some(x) = w.x11_surface() {
            let _ = x.close();
        }
    }

    /// A janela de cima está em tela cheia: a barra de menu e o Dock saem de cena
    /// (e já terminaram de sair).
    pub fn fullscreen_cover(&self) -> bool {
        self.fullscreen_top() && !self.bar_peek && self.chrome.peek <= 0.0
    }

    /// Tela cheia: a barra de menu e o Dock aparecem (encostar no alto) ou somem. A
    /// janela não fica por baixo deles: ganha de uma vez o tamanho entre os dois
    /// (sem mudar a cada quadro, o que faria apps pesados redesenharem sem parar) e
    /// volta à tela inteira quando eles saem, enquanto eles deslizam.
    pub fn fullscreen_peek(&mut self, show: bool) {
        let to = if show { 1.0 } else { 0.0 };
        if glove_config::reduce_effects() {
            self.chrome.peek = to;
            self.chrome.peek_anim = None;
        } else {
            let current_to = self.chrome.peek_anim.map(|a| a.1).unwrap_or(self.chrome.peek);
            if current_to != to {
                self.chrome.peek_anim = Some((self.chrome.peek, to, std::time::Instant::now()));
            }
        }
        let Some(w) = self.top_window().filter(is_fullscreen) else { return };
        let Some(geo) = self.space.element_geometry(&w) else { return };
        let center: Point<f64, Logical> = ((geo.loc.x + geo.size.w / 2) as f64, (geo.loc.y + geo.size.h / 2) as f64).into();
        let Some(out) = self.output_rect_at(center) else { return };
        // A barra e o Dock só existem no monitor principal; nos outros, nada muda.
        if self.primary().and_then(|o| self.space.output_geometry(o)) != Some(out) {
            return;
        }
        let rect = if show {
            // Entre a barra de menu e o Dock (o Dock aparece mesmo com "ocultar sozinho").
            let shelf = match &self.chrome.dock_layout {
                Some(l) if l.side.vertical() => l.shelf.2,
                Some(l) => l.shelf.3,
                None => chrome::dock_shelf_thickness(self.config.dock.size.clamp(24, 128) as f32),
            }
            .ceil() as i32;
            let (x, y, w, h) = (out.loc.x, out.loc.y + MENUBAR_H, out.size.w, out.size.h - MENUBAR_H);
            match chrome::DockSide::from_config(&self.config.dock.position) {
                chrome::DockSide::Bottom => Rectangle::new((x, y).into(), (w, (h - shelf).max(100)).into()),
                chrome::DockSide::Left => Rectangle::new((x + shelf, y).into(), ((w - shelf).max(100), h).into()),
                chrome::DockSide::Right => Rectangle::new((x, y).into(), ((w - shelf).max(100), h).into()),
            }
        } else {
            out
        };
        if geo == rect {
            return;
        }
        if let Some(x) = w.x11_surface() {
            let _ = x.configure(rect);
        } else if let Some(t) = w.toplevel() {
            // Continua em tela cheia (sem moldura); só o tamanho muda.
            t.with_pending_state(|s| s.size = Some(rect.size));
            t.send_pending_configure();
        }
        self.space.map_element(w, rect.loc, false);
        self.dirty = true;
    }

    /// A janela de cima está em tela cheia (com ou sem a barra espiando).
    pub fn fullscreen_top(&self) -> bool {
        self.top_window().is_some_and(|w| is_fullscreen(&w)) && self.expose.is_none()
    }

    /// A janela de cima da pilha (os controles do Vídeo presos na imagem não contam: eles
    /// ficam por cima do vídeo em tela cheia sem tirar a tela cheia dele).
    pub fn top_window(&self) -> Option<Window> {
        self.space.elements().rev().find(|w| !self.is_video_hud(w)).cloned()
    }

    /// Entra ou sai da tela cheia (atalho, menu Janela ou pedido do app).
    pub fn set_fullscreen(&mut self, w: &Window, on: bool) {
        if on == is_fullscreen(w) {
            return;
        }
        w.user_data().insert_if_missing(|| Fullscreen(RefCell::new(None)));
        let cell = &w.user_data().get::<Fullscreen>().unwrap().0;
        if on {
            let Some(geo) = self.space.element_geometry(w) else { return };
            // O monitor onde está o meio da janela.
            let center: Point<f64, Logical> = ((geo.loc.x + geo.size.w / 2) as f64, (geo.loc.y + geo.size.h / 2) as f64).into();
            let Some(out) = self.output_rect_at(center).or_else(|| self.primary().and_then(|o| self.space.output_geometry(o))) else { return };
            *cell.borrow_mut() = Some(geo);
            if let Some(x) = w.x11_surface() {
                let _ = x.set_fullscreen(true);
                let _ = x.configure(out);
            } else if let Some(t) = w.toplevel() {
                t.with_pending_state(|s| {
                    s.states.set(xdg_toplevel::State::Fullscreen);
                    s.size = Some(out.size);
                });
                t.send_pending_configure();
            }
            self.space.map_element(w.clone(), out.loc, true);
            self.focus_window(Some(w.clone()));
        } else {
            let Some(prev) = cell.borrow_mut().take() else { return };
            if let Some(x) = w.x11_surface() {
                let _ = x.set_fullscreen(false);
                let _ = x.configure(prev);
            } else if let Some(t) = w.toplevel() {
                t.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Fullscreen);
                    s.size = Some(prev.size);
                });
                t.send_pending_configure();
            }
            self.space.map_element(w.clone(), prev.loc, true);
        }
        self.dirty = true;
        // Em tela cheia, um jogo recebe todas as teclas que pediu; fora dela, só se permitido.
        self.update_key_inhibit();
    }

    pub fn toggle_fullscreen_focused(&mut self) {
        if let Some(w) = self.focused_window().filter(|w| self.space.element_location(w).is_some()) {
            let on = !is_fullscreen(&w);
            self.set_fullscreen(&w, on);
        }
    }

    pub fn minimize_window(&mut self, w: &Window) {
        let Some(loc) = self.space.element_location(w) else { return };
        // Sai de ativa (e o app fica sabendo): ao voltar, a ativação é uma mudança de
        // verdade e o app recebe uma configuração nova.
        w.set_activated(false);
        if let Some(t) = w.toplevel() {
            t.send_pending_configure();
        }
        // An X11 window learns it too (WM_STATE iconic, as ICCCM asks): Wine waits for it
        // after asking to minimize, and until then turns down the keyboard (WM_TAKE_FOCUS).
        if let Some(x) = w.x11_surface() {
            let _ = x.set_mapped(false);
            let _ = x.set_suspended(true);
        }
        self.space.unmap_elem(w);
        self.minimized.push((w.clone(), loc));
        self.animate_minimize(w, loc);
        self.focus_topmost(None);
    }

    pub fn restore_minimized(&mut self, idx: usize) {
        if idx >= self.minimized.len() {
            return;
        }
        let slot = self.dock_slot(&self.minimized[idx].0);
        let (w, loc) = self.minimized.remove(idx);
        if let Some(x) = w.x11_surface() {
            let _ = x.set_mapped(true);
            let _ = x.set_suspended(false);
        }
        self.space.map_element(w.clone(), loc, true);
        self.animate_restore(&w, loc, slot);
        self.focus_window(Some(w.clone()));
        // A área útil pode ter mudado enquanto ela estava no Dock.
        self.refit_window(&w);
        // Apps Chromium/Electron (VS Code, navegadores) que pediram para minimizar só
        // voltam a desenhar quando recebem uma configuração nova: manda sempre uma.
        if let Some(t) = w.toplevel() {
            t.send_configure();
        }
    }

    /// Área para o zoom da janela: num monitor extra, ele inteiro (lá não há
    /// barra de menu nem Dock); no principal, a área útil.
    pub fn zoom_area(&self, w: &Window) -> Rectangle<i32, Logical> {
        let primary = self.primary().and_then(|o| self.space.output_geometry(o));
        if let Some(g) = self.space.element_geometry(w) {
            let center: Point<f64, Logical> = ((g.loc.x + g.size.w / 2) as f64, (g.loc.y + g.size.h / 2) as f64).into();
            if let Some(r) = self.output_rect_at(center) {
                if Some(r) != primary {
                    return self.work_area_of(r);
                }
            }
        }
        self.work_area()
    }

    /// Área útil: abaixo da barra de menu e acima do Dock.
    pub fn work_area(&self) -> Rectangle<i32, Logical> {
        self.work_area_with(!self.config.dock.autohide)
    }

    /// The useful area with the room of the Dock taken out or not, whatever its setting:
    /// All Apps shows the Dock even when it hides, and keeps its apps clear of it.
    pub fn work_area_with(&self, dock_shown: bool) -> Rectangle<i32, Logical> {
        let (w, h) = self.output_size();
        // Tela de login: o monitor inteiro onde está o login (o do mouse).
        if self.greeter {
            return self.greeter_area.unwrap_or_else(|| Rectangle::new((0, 0).into(), (w, h).into()));
        }
        // Espaço reservado para o Dock (tamanho dos ícones + prateleira); escondido, nada.
        // A espessura exata da prateleira: a janela maximizada encosta nela, sem cobrir.
        // Vale a prateleira que está na tela (o Dock encolhe quando não cabe na borda).
        let shelf = match &self.chrome.dock_layout {
            Some(l) if l.side.vertical() => l.shelf.2,
            Some(l) => l.shelf.3,
            None => chrome::dock_shelf_thickness(self.config.dock.size.clamp(24, 128) as f32),
        };
        let reserve = if dock_shown { shelf.ceil() as i32 } else { 0 };
        match chrome::DockSide::from_config(&self.config.dock.position) {
            chrome::DockSide::Bottom => Rectangle::new((0, MENUBAR_H).into(), (w, (h - MENUBAR_H - reserve).max(100)).into()),
            chrome::DockSide::Left => Rectangle::new((reserve, MENUBAR_H).into(), ((w - reserve).max(100), h - MENUBAR_H).into()),
            chrome::DockSide::Right => Rectangle::new((0, MENUBAR_H).into(), ((w - reserve).max(100), h - MENUBAR_H).into()),
        }
    }

    pub fn toggle_zoom(&mut self, w: &Window) {
        if w.x11_surface().is_some() {
            self.toggle_zoom_x11(w);
            return;
        }
        let Some(t) = w.toplevel().cloned() else { return };
        // Janelas de tamanho fixo não têm zoom.
        if fixed_size(w) {
            return;
        }
        let Some(geo) = self.space.element_geometry(w) else { return };
        w.user_data().insert_if_missing(|| RefCell::new(Restore::default()));
        let restore = w.user_data().get::<RefCell<Restore>>().unwrap();
        let prev = restore.borrow_mut().0.take();
        match prev {
            Some(r) => {
                t.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Maximized);
                    s.size = Some(r.size);
                });
                self.space.map_element(w.clone(), r.loc, true);
            }
            None => {
                restore.borrow_mut().0 = Some(geo);
                let top = deco_top(w);
                let area = self.zoom_area(w);
                t.with_pending_state(|s| {
                    s.states.set(xdg_toplevel::State::Maximized);
                    s.size = Some((area.size.w, area.size.h - top).into());
                });
                self.space.map_element(w.clone(), (area.loc.x, area.loc.y + top), true);
            }
        }
        t.send_pending_configure();
        self.glide_from(w, geo);
        self.dirty = true;
    }

    /// Arrastar uma janela em zoom: ela sai do zoom e volta ao tamanho de antes
    /// (como no Mac). Devolve o tamanho de antes, se estava em zoom.
    pub fn unzoom_for_drag(&mut self, w: &Window) -> Option<Size<i32, Logical>> {
        let restore = w.user_data().get::<RefCell<Restore>>()?;
        let r = restore.borrow_mut().0.take()?;
        if let Some(x) = w.x11_surface() {
            let _ = x.set_maximized(false);
            let loc = self.space.element_location(w).unwrap_or(r.loc);
            let _ = x.configure(Rectangle::new(loc, r.size));
        } else if let Some(t) = w.toplevel() {
            t.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Maximized);
                s.size = Some(r.size);
            });
            t.send_pending_configure();
        }
        self.dirty = true;
        Some(r.size)
    }

    /// Novo tamanho pedido no meio de um arrasto (a janela não cabia no monitor).
    pub fn resize_for_drag(&mut self, w: &Window, size: Size<i32, Logical>) {
        if let Some(x) = w.x11_surface() {
            let loc = self.space.element_location(w).unwrap_or_default();
            let _ = x.configure(Rectangle::new(loc, size));
        } else if let Some(t) = w.toplevel() {
            t.with_pending_state(|s| s.size = Some(size));
            t.send_pending_configure();
        }
        self.dirty = true;
    }

    /// Zoom de um app X11: ocupa a área útil (abaixo da barra de título) ou volta.
    fn toggle_zoom_x11(&mut self, w: &Window) {
        let Some(x) = w.x11_surface().cloned() else { return };
        if fixed_size(w) {
            return;
        }
        let Some(geo) = self.space.element_geometry(w) else { return };
        w.user_data().insert_if_missing(|| RefCell::new(Restore::default()));
        let restore = w.user_data().get::<RefCell<Restore>>().unwrap();
        let prev = restore.borrow_mut().0.take();
        let rect = match prev {
            Some(r) => {
                let _ = x.set_maximized(false);
                Rectangle::new(r.loc, r.size)
            }
            None => {
                restore.borrow_mut().0 = Some(geo);
                let top = deco_top(w);
                let area = self.zoom_area(w);
                let _ = x.set_maximized(true);
                Rectangle::new((area.loc.x, area.loc.y + top).into(), (area.size.w, area.size.h - top).into())
            }
        };
        let _ = x.configure(rect);
        self.space.map_element(w.clone(), rect.loc, true);
        let top = deco_top(w);
        let framed = |r: Rectangle<i32, Logical>| Rectangle::new((r.loc.x, r.loc.y - top).into(), (r.size.w, r.size.h + top).into());
        self.animate_geometry(w, framed(geo), framed(rect));
        self.dirty = true;
    }

    /// The window (Wayland) was just told its new size and place: it glides there from
    /// `geo`, the area it had. The new size is the one asked of it.
    fn glide_from(&mut self, w: &Window, geo: Rectangle<i32, Logical>) {
        let Some(loc) = self.space.element_location(w) else { return };
        let Some(size) = w.toplevel().and_then(|t| t.with_pending_state(|s| s.size)) else { return };
        let top = deco_top(w);
        let framed = |r: Rectangle<i32, Logical>| Rectangle::new((r.loc.x, r.loc.y - top).into(), (r.size.w, r.size.h + top).into());
        self.animate_geometry(w, framed(geo), framed(Rectangle::new(loc, size)));
    }

    /// A área útil mudou (o Dock mudou de tamanho ou de lado, ou deixou de se esconder):
    /// as janelas em zoom voltam a ocupar a área inteira, encostadas no Dock, e as outras
    /// que agora passam por baixo dele sobem (e encolhem, se não cabem).
    pub fn refit_zoomed(&mut self) {
        let wins: Vec<Window> = self.space.elements().cloned().collect();
        for w in wins {
            self.refit_window(&w);
        }
        self.dirty = true;
    }

    /// Uma janela de volta à mesa (do Dock, de Ocultar, de outra mesa virtual): ela
    /// estava fora quando a área útil mudou, então se ajeita agora.
    pub fn refit_window(&mut self, w: &Window) {
        if is_fullscreen(w) || self.is_video_hud(w) || self.x11_overlays.contains(w) || crate::shell::note_id(w).is_some() {
            return;
        }
        let zoomed = w.user_data().get::<RefCell<Restore>>().is_some_and(|r| r.borrow().0.is_some());
        let top = deco_top(w);
        let rect = if zoomed {
            let area = self.zoom_area(w);
            Rectangle::new((area.loc.x, area.loc.y + top).into(), (area.size.w, area.size.h - top).into())
        } else {
            let Some(g) = self.space.element_geometry(w) else { return };
            let Some(monitor) = self.output_rect_at(((g.loc.x + g.size.w / 2) as f64, (g.loc.y + g.size.h / 2) as f64).into()) else { return };
            let area = self.work_area_of(monitor);
            let bottom = area.loc.y + area.size.h;
            if g.loc.y + g.size.h <= bottom {
                return;
            }
            // Sobe até caber (sem passar da barra de menu); mais alta que a área, encolhe
            // (as de tamanho fixo só sobem).
            let ny = (bottom - g.size.h).max(area.loc.y + top);
            let nh = if fixed_size(w) { g.size.h } else { g.size.h.min(bottom - ny) };
            Rectangle::new((g.loc.x, ny).into(), (g.size.w, nh).into())
        };
        if self.space.element_geometry(w) == Some(rect) {
            return;
        }
        let size_changed = self.space.element_geometry(w).is_none_or(|g| g.size != rect.size);
        if let Some(x) = w.x11_surface() {
            let _ = x.configure(rect);
        } else if size_changed && let Some(t) = w.toplevel() {
            t.with_pending_state(|s| s.size = Some(rect.size));
            t.send_pending_configure();
        }
        self.space.map_element(w.clone(), rect.loc, false);
        self.dirty = true;
    }

    /// Janela que já nasce maximizada: o posicionamento a põe na área útil inteira.
    pub fn mark_born_zoomed(&self, w: &Window) {
        w.user_data().insert_if_missing(|| RefCell::new(Restore::default()));
        if let Some(r) = w.user_data().get::<RefCell<Restore>>() {
            r.borrow_mut().0.get_or_insert(Rectangle::default());
        }
    }

    /// O app mudou o tamanho da janela (ex.: as Preferências crescem com o painel) e
    /// ela passou do fim da área útil: sobe o que for preciso (sem passar da barra de
    /// menu). Não mexe enquanto o usuário arrasta ou redimensiona, nem em tela cheia.
    pub fn keep_on_screen_after_resize(&mut self, w: &Window) {
        // Os controles do Vídeo presos na imagem: quem os põe no lugar é o `videohud`.
        if self.is_video_hud(w) {
            return;
        }
        let size = w.geometry().size;
        if size.w <= 0 || size.h <= 0 || w.user_data().get::<Placed>().is_none() {
            return;
        }
        let now = (size.w, size.h);
        w.user_data().insert_if_missing(|| LastSize(std::cell::Cell::new(now)));
        let Some(last) = w.user_data().get::<LastSize>() else { return };
        if last.0.replace(now) == now {
            return;
        }
        if is_fullscreen(w) || self.seat.get_pointer().is_some_and(|p| p.is_grabbed()) {
            return;
        }
        let Some(loc) = self.space.element_location(w) else { return };
        // The useful area of the monitor it is on.
        let Some(monitor) = self.output_rect_at(((loc.x + size.w / 2) as f64, (loc.y + size.h / 2) as f64).into()) else { return };
        let area = self.work_area_of(monitor);
        let bottom = area.loc.y + area.size.h;
        if loc.y + size.h > bottom {
            let ny = (bottom - size.h).max(area.loc.y + deco_top(w));
            if ny < loc.y {
                self.space.map_element(w.clone(), (loc.x, ny), false);
                self.dirty = true;
            }
        }
    }

    /// Muitos apps (X11 principalmente) aparecem com um tamanho e mudam para o
    /// definitivo logo em seguida. Enquanto a janela é recém-aberta e continua onde
    /// o Glove a pôs, ela é centralizada de novo com o tamanho novo.
    pub fn recenter_if_fresh(&mut self, w: &Window) {
        let Some(placed) = w.user_data().get::<Placed>() else { return };
        let Some((when, at)) = placed.0.get() else { return };
        if when.elapsed() > std::time::Duration::from_millis(2500) || self.space.element_location(w) != Some(at) {
            placed.0.set(None);
            return;
        }
        if is_fullscreen(w) || zoom_restore(w).is_some() || self.seat.get_pointer().is_some_and(|p| p.is_grabbed()) {
            return;
        }
        let size = w.geometry().size;
        if size.w <= 0 || size.h <= 0 {
            return;
        }
        let loc = self.new_window_loc(w, size);
        if loc != at {
            placed.0.set(Some((when, loc)));
            self.space.map_element(w.clone(), loc, false);
            if self.focused_window().as_ref() == Some(w) {
                self.space.raise_element(w, true);
            }
            self.sync_x11(w);
            self.dirty = true;
        }
    }

    /// The useful area of the monitor where a new window opens: everything floating
    /// (windows, dialogs, alerts, confirmations) opens on the monitor with the mouse.
    pub fn origin_area(&self, _w: &Window) -> Rectangle<i32, Logical> {
        self.work_area_of(self.pointer_area())
    }

    /// The area for placing `w`: where it already is (placed a moment ago and being
    /// centered again) or where it belongs (`origin_area`).
    fn placement_area(&self, w: &Window, size: Size<i32, Logical>) -> Rectangle<i32, Logical> {
        if let Some((_, at)) = w.user_data().get::<Placed>().and_then(|p| p.0.get()) {
            if let Some(r) = self.output_rect_at(((at.x + size.w / 2) as f64, (at.y + size.h / 2) as f64).into()) {
                return self.work_area_of(r);
            }
        }
        self.origin_area(w)
    }

    /// Onde uma janela nova aparece: no centro da área útil (entre a barra de menu e o Dock)
    /// do monitor do app que a abriu.
    fn new_window_loc(&self, w: &Window, size: Size<i32, Logical>) -> Point<i32, Logical> {
        let area = if self.greeter { self.work_area() } else { self.placement_area(w, size) };
        if self.greeter {
            // Tela de login: o painel no centro, um pouco acima do meio.
            return (area.loc.x + (area.size.w - size.w) / 2, area.loc.y + ((area.size.h - size.h) as f32 * 0.42) as i32).into();
        }
        let top = deco_top(w);
        let center = centered(size, top, area);
        // Diálogos (janelas com dona) ficam sempre no centro.
        let child = w.toplevel().is_some_and(|t| t.parent().is_some()) || w.x11_surface().is_some_and(|x| x.is_transient_for().is_some());
        // Diálogo de um app (alerta, confirmação, Abrir/Salvar): uma janela própria no
        // centro da tela do mouse, não grudada na dona.
        if child {
            return center;
        }
        // Outras janelas do mesmo app: a nova desce um degrau da cascata para cada
        // degrau já ocupado (o primeiro degrau é o centro).
        let app = window_info(w).1;
        let taken: Vec<i32> = self
            .space
            .elements()
            .filter(|o| *o != w && !app.is_empty() && window_info(o).1 == app)
            .filter_map(|o| {
                let d = self.space.element_location(o)? - centered(o.geometry().size, deco_top(o), area);
                cascade_slot(d.x, d.y)
            })
            .collect();
        let step = cascade_step(&taken);
        let loc = center + Point::from((step * CASCADE, step * CASCADE));
        // Se o degrau faria a janela sair da área útil, fica no centro.
        if loc.x + size.w > area.loc.x + area.size.w || loc.y + size.h > area.loc.y + area.size.h {
            return center;
        }
        loc
    }

    /// Posiciona uma janela nova no centro da área útil.
    /// The windows of the system's password (glove-auth) on top of the others.
    pub fn raise_auth(&mut self) {
        let auth: Vec<Window> = self.space.elements().filter(|w| is_auth(w)).cloned().collect();
        for a in auth {
            self.space.raise_element(&a, false);
        }
    }

    /// A password window of the system is open (the first one).
    pub fn auth_window(&self) -> Option<Window> {
        self.space.elements().find(|w| is_auth(w)).cloned()
    }

    pub fn place_new_window(&mut self, w: &Window) {
        self.place_new_window_inner(w);
        // An X11 window born as big as a monitor (a game in the old full screen): the full
        // screen, not a window hanging past the bottom of the screen.
        if let Some(x) = w.x11_surface()
            && !x.is_override_redirect()
            && x.is_transient_for().is_none()
            && !is_fullscreen(w)
            && self.space.element_location(w).is_some()
            && self.covers_a_monitor(w.geometry().size)
        {
            tracing::info!("X11: {} nasce do tamanho do monitor: tela cheia", x.title());
            self.set_fullscreen(w, true);
        }
        // Placing raises it: a window of another program stays behind the game in front.
        if let Some(g) = self.game_window().cloned()
            && g != *w
            && self.focused_window().as_ref() == Some(&g)
        {
            self.space.raise_element(&g, true);
        }
    }

    fn place_new_window_inner(&mut self, w: &Window) {
        // Tela de login com uma janela que pode crescer (o login dos temas modernos): a
        // tela inteira.
        if self.greeter && !fixed_size(w) {
            if let Some(t) = w.toplevel() {
                let area = self.work_area();
                if w.geometry().size != area.size {
                    t.with_pending_state(|s| {
                        s.states.set(xdg_toplevel::State::Fullscreen);
                        s.size = Some(area.size);
                    });
                    t.send_pending_configure();
                }
                if self.space.element_location(w) != Some(area.loc) {
                    self.space.map_element(w.clone(), area.loc, false);
                    self.dirty = true;
                }
                w.user_data().insert_if_missing(|| Placed(std::cell::Cell::new(None)));
                return;
            }
        }
        if w.user_data().get::<Placed>().is_some() {
            self.recenter_if_fresh(w);
            // Moving a window (map_element) raises it: the password window goes back on top.
            if !is_auth(w) && self.space.elements().last().is_some_and(|top| !is_auth(top)) {
                self.raise_auth();
            }
            return;
        }
        let size = w.geometry().size;
        if size.w <= 0 || size.h <= 0 {
            return;
        }
        // A note of the Notes app: where it was left (a new one: in the cascade, and that
        // becomes its place), on the desk's layer.
        if let Some(n) = note_id(w) {
            w.user_data().insert_if_missing(|| Placed(std::cell::Cell::new(None)));
            self.stop_bounce(NOTES_APP);
            let stored = self.note_stored_loc(n, size);
            let loc = stored.unwrap_or_else(|| self.new_window_loc(w, size));
            self.space.map_element(w.clone(), loc, false);
            if stored.is_none() {
                self.note_moved(w);
            }
            self.sink_notes();
            self.dirty = true;
            return;
        }
        w.user_data().insert_if_missing(|| Placed(std::cell::Cell::new(None)));
        // Itens Recentes: só apps que o Glove sabe abrir de novo.
        let app_id = window_info(w).1;
        // A janela apareceu: o ícone para de pular (no fim do pulo atual).
        self.stop_bounce(&app_id);
        if self.config.dock_apps.iter().any(|a| a.app_id == app_id) {
            self.recent.add_app(&app_id);
        }
        let top = deco_top(w);
        // O app pediu para abrir maximizado (lembrou do estado ao fechar): ocupa
        // a área útil de agora. Como ainda não tinha tamanho, o
        // tamanho de "voltar" passa a ser 2/3 da área, centralizado.
        if let Some(restore) = w.user_data().get::<RefCell<Restore>>() {
            let saved = restore.borrow().0;
            if let Some(r) = saved {
                // On the monitor of the app that opened it.
                let zarea = self.origin_area(w);
                if r.size.w <= 0 || r.size.h <= 0 {
                    let (rw, rh) = (zarea.size.w * 2 / 3, (zarea.size.h - top) * 2 / 3);
                    let loc = (zarea.loc.x + (zarea.size.w - rw) / 2, zarea.loc.y + top + (zarea.size.h - top - rh) / 3);
                    restore.replace(Restore(Some(Rectangle::new(loc.into(), (rw, rh).into()))));
                }
                let rect = Rectangle::new((zarea.loc.x, zarea.loc.y + top).into(), (zarea.size.w, zarea.size.h - top).into());
                if size != rect.size {
                    if let Some(x) = w.x11_surface() {
                        let _ = x.configure(rect);
                    } else if let Some(t) = w.toplevel() {
                        t.with_pending_state(|s| {
                            s.states.set(xdg_toplevel::State::Maximized);
                            s.size = Some(rect.size);
                        });
                        t.send_pending_configure();
                    }
                }
                self.space.map_element(w.clone(), rect.loc, false);
                if self.focused_window().as_ref() == Some(w) {
                    self.space.raise_element(w, true);
                }
                self.raise_auth();
                self.dirty = true;
                return;
            }
        }
        let loc = self.new_window_loc(w, size);
        if let Some(placed) = w.user_data().get::<Placed>() {
            placed.0.set(Some((std::time::Instant::now(), loc)));
        }
        // Só posiciona: não muda a ordem nem o foco.
        self.space.map_element(w.clone(), loc, false);
        if self.focused_window().as_ref() == Some(w) {
            self.space.raise_element(w, true);
        }
        // Placed now (the first frame): the system's password window stays above it.
        self.raise_auth();
        self.dirty = true;
    }

    // -----------------------------------------------------------------------
    // Menu principal e Dock
    // -----------------------------------------------------------------------

    /// Processo dono da janela em foco (para achar os menus dele).
    pub fn focused_pid(&self) -> Option<u32> {
        let w = self.focused_window()?;
        // A imagem do Vídeo é do mpv: os menus são os do Vídeo, que o abriu.
        if crate::videohud::raw_app_id(&w).as_deref() == Some(crate::videohud::SCREEN_ID) {
            if let Some(p) = self.video_owner_pid(&w) {
                return Some(p);
            }
        }
        // Apps X11: o processo do próprio app (o cliente Wayland é o Xwayland).
        if let Some(x) = w.x11_surface() {
            return x.pid();
        }
        let surface = window_surface(&w)?;
        use smithay::reexports::wayland_server::Resource;
        let client = self.display_handle.get_client(surface.id()).ok()?;
        client.get_credentials(&self.display_handle).ok().map(|c| c.pid as u32)
    }

    pub(crate) fn focused_app_name(&self) -> String {
        match self.focused_window() {
            Some(win) => {
                let (title, app_id) = window_info(&win);
                glove_config::known_app(&self.config.dock_apps, &app_id)
                    .map(|a| a.name)
                    .unwrap_or_else(|| if app_id.is_empty() { title } else { pretty_app_name(&app_id) })
            }
            None if self.desk_active() => tr!("Arquivos").to_string(),
            None => "Glove".to_string(),
        }
    }

    /// Menus enviados pelo app em foco.
    pub(crate) fn focused_menus(&self) -> Vec<crate::menus::AppMenu> {
        let Some(pid) = self.focused_pid() else { return Vec::new() };
        self.menu_clients.iter().rev().find(|c| c.pid == pid).map(|c| c.menus.clone()).unwrap_or_default()
    }

    /// Títulos da barra: nome do app + menus dele.
    pub fn bar_titles(&self) -> Vec<String> {
        let mut t = vec![self.focused_app_name()];
        t.extend(self.bar_menus().into_iter().map(|m| match m {
            crate::appmenu::BarMenu::Client(m) => m.title,
            crate::appmenu::BarMenu::Window(_) => tr!("Janela").to_string(),
            crate::appmenu::BarMenu::Desk(t) => t,
        }));
        t
    }

    pub fn open_bar_menu(&mut self, target: BarTarget) {
        self.close_volume_slider();
        self.close_control();
        self.close_search();
        match target {
            BarTarget::Extra(k) => self.open_extra(k),
            BarTarget::Dock(i) => self.open_dock_menu(i),
            BarTarget::Context => {}
            BarTarget::Logo => self.open_main_menu(),
            BarTarget::Title(0) => self.open_app_menu(),
            BarTarget::Title(i) => {
                let pid = self.focused_pid().unwrap_or(0);
                let nodes = match self.bar_menus().into_iter().nth(i - 1) {
                    Some(crate::appmenu::BarMenu::Client(m)) => client_nodes(pid, m.items),
                    Some(crate::appmenu::BarMenu::Window(extra)) => self.window_menu_nodes(extra),
                    Some(crate::appmenu::BarMenu::Desk(title)) => self.desk_bar_nodes(&title),
                    None => return,
                };
                self.show_menu(target, nodes);
            }
        }
    }

    /// Menu de ícone do Dock: logo acima do ícone, com o bico em `center`.
    pub(crate) fn show_dock_menu(&mut self, i: usize, nodes: Vec<MenuNode>, center: f32, top: f32) {
        self.close_menu();
        let mut level = self.menu_level(nodes, (0, 0).into());
        let (sw, _) = self.output_size();
        let x = ((center - level.size.w as f32 / 2.0) as i32).clamp(4, (sw - level.size.w - 4).max(4));
        let y = (top as i32 - level.size.h - 12).max(MENUBAR_H + 4);
        level.origin = (x, y).into();
        self.shift_menu_level(&mut level);
        self.chrome.menu = Some(OpenMenu { target: BarTarget::Dock(i), levels: vec![level], pointer_x: Some(center - x as f32) });
        self.dirty = true;
    }

    /// Menu de ícone com o Dock na lateral: ao lado do ícone (x, y, tamanho).
    pub(crate) fn show_dock_menu_side(&mut self, i: usize, nodes: Vec<MenuNode>, icon: (f32, f32, f32)) {
        self.close_menu();
        let mut level = self.menu_level(nodes, (0, 0).into());
        let (sw, sh) = self.output_size();
        let (ix, iy, s) = icon;
        let x = if self.chrome.dock_side == chrome::DockSide::Left { (ix + s + 12.0) as i32 } else { (ix - 12.0) as i32 - level.size.w };
        let y = ((iy + s / 2.0) as i32 - level.size.h / 2).clamp(MENUBAR_H + 4, (sh - level.size.h - 4).max(MENUBAR_H + 4));
        level.origin = (x.clamp(0, (sw - level.size.w).max(0)), y).into();
        self.shift_menu_level(&mut level);
        self.chrome.menu = Some(OpenMenu { target: BarTarget::Dock(i), levels: vec![level], pointer_x: None });
        self.dirty = true;
    }

    pub(crate) fn show_menu(&mut self, target: BarTarget, nodes: Vec<MenuNode>) {
        let x = match target {
            BarTarget::Logo => self.chrome.logo_range.0,
            BarTarget::Title(i) => self.chrome.title_ranges.get(i).map(|r| r.0).unwrap_or(0.0),
            BarTarget::Extra(k) => self.chrome.extra_ranges.get(k).map(|r| r.0).unwrap_or(0.0),
            BarTarget::Dock(_) | BarTarget::Context => 0.0,
        };
        let mut level = self.menu_level(nodes, (x as i32, MENUBAR_H).into());
        // Menus dos extras ficam encostados à direita se não couberem.
        let (sw, _) = self.output_size();
        level.origin.x = level.origin.x.min(sw - level.size.w).max(0);
        self.shift_menu_level(&mut level);
        self.chrome.menu = Some(OpenMenu { target, levels: vec![level], pointer_x: None });
        self.dirty = true;
    }

    pub(crate) fn new_menu_level(&self, nodes: Vec<MenuNode>) -> MenuLevel {
        self.menu_level(nodes, (0, 0).into())
    }

    fn menu_level(&self, nodes: Vec<MenuNode>, origin: Point<i32, Logical>) -> MenuLevel {
        let items: Vec<MenuItem> = nodes.iter().map(|n| n.item.clone()).collect();
        let (w, h) = chrome::menu_content_size(&self.fonts, &items);
        MenuLevel { nodes, items, origin, size: (w as i32, h as i32).into(), hover: None, parent: None, key: None, buffer: None }
    }

    /// Draws a menu of the bar hidden, once (the session start): its letters and icons are
    /// then ready for the first opening.
    pub(crate) fn preload_menu(&mut self, target: BarTarget) {
        let saved = self.chrome.menu.take();
        self.open_bar_menu(target);
        if let Some(m) = self.chrome.menu.take() {
            let sc = self.scale() as f32;
            for lv in &m.levels {
                let _ = chrome::menu(&self.fonts, &self.theme, &lv.items, None, sc);
            }
        }
        self.chrome.menu = saved;
    }

    /// Menu principal, como o da era: Sobre, Preferências, Dock ▸, Itens Recentes ▸,
    /// Forçar Encerrar, Repouso, Reiniciar, Desligar e Encerrar Sessão.
    pub fn open_main_menu(&mut self) {
        let item = |label: &str, a: MenuAction| MenuNode::new(MenuItem::item(label), Some(a));
        let mag = if self.config.dock.magnification { tr!("Desativar Ampliação") } else { tr!("Ativar Ampliação") };
        let hide = if self.config.dock.autohide { tr!("Desativar Ocultação") } else { tr!("Ativar Ocultação") };
        let pos = |label: &str, word: &str| MenuNode::new(MenuItem::check(label, self.config.dock.position == word || (word == "bottom" && !matches!(self.config.dock.position.as_str(), "esquerda" | "direita"))), Some(MenuAction::SetDockSide(word.to_string())));
        let dock = vec![
            item(hide, MenuAction::DockAutohide),
            item(mag, MenuAction::DockMagnification),
            MenuNode::sep(),
            pos(tr!("Posição à Esquerda"), "left"),
            pos(tr!("Posição Embaixo"), "bottom"),
            pos(tr!("Posição à Direita"), "right"),
            MenuNode::sep(),
            item(tr!("Preferências do Dock…"), MenuAction::DockPreferences),
        ];
        let logout = if self.nested { tr!("Sair do Glove…").to_string() } else { tr!("Encerrar Sessão de {}…", user_full_name()) };
        let nodes = vec![
            item(tr!("Sobre Este Computador"), MenuAction::About),
            item(tr!("Ajuda do Glove"), MenuAction::Help),
            MenuNode::sep(),
            MenuNode::new(MenuItem::item(tr!("Preferências…")).with_shortcut(self.binding("preferences")), Some(MenuAction::Preferences)),
            MenuNode::submenu(tr!("Dock"), dock),
            MenuNode::sep(),
            MenuNode::submenu(tr!("Itens Recentes"), self.recent_nodes()),
            MenuNode::sep(),
            MenuNode::new(MenuItem::item(tr!("Forçar Encerrar…")).with_shortcut(self.binding("force_quit")), Some(MenuAction::ForceQuit)),
            MenuNode::sep(),
            MenuNode::new(MenuItem::item(tr!("Bloquear Tela")).with_shortcut(self.binding("lock")), Some(MenuAction::Lock)),
            item(tr!("Repouso"), MenuAction::Sleep),
            item(tr!("Reiniciar…"), MenuAction::Restart),
            item(tr!("Desligar…"), MenuAction::ShutDown),
            MenuNode::sep(),
            item(&logout, MenuAction::LogOut),
        ];
        self.show_menu(BarTarget::Logo, nodes);
        // The documents shown came from the last reading; a new one starts in a thread,
        // for the next time the menu opens.
        self.recent.refresh_documents(true);
    }

    /// Atalho configurado para uma ação (texto vazio se não houver).
    pub(crate) fn binding(&self, action: &str) -> String {
        self.config.shortcuts.iter().find(|s| s.action == action).map(|s| s.keys.clone()).unwrap_or_default()
    }

    /// Submenu Itens Recentes: títulos "Aplicativos" e "Documentos" (desativados,
    /// como na era), as listas e "Limpar Menu".
    fn recent_nodes(&self) -> Vec<MenuNode> {
        let header = |t: &str| MenuNode::new(MenuItem::item(t).disabled(), None);
        let none = || MenuNode::new(MenuItem::item(tr!("Nenhum")).disabled(), None);
        let mut v = vec![header(tr!("Aplicativos"))];
        let apps: Vec<MenuNode> = self
            .recent
            .apps
            .iter()
            .filter_map(|id| self.config.dock_apps.iter().find(|a| &a.app_id == id))
            .take(self.config.appearance.recent_apps as usize)
            .map(|a| MenuNode::new(MenuItem::item(format!("  {}", a.name)), Some(MenuAction::RecentApp(a.app_id.clone()))))
            .collect();
        let has_apps = !apps.is_empty();
        if has_apps { v.extend(apps) } else { v.push(none()) }
        v.push(MenuNode::sep());
        v.push(header(tr!("Documentos")));
        let docs: Vec<_> = self.recent.documents().into_iter().take(self.config.appearance.recent_docs as usize).collect();
        let has_docs = !docs.is_empty();
        for p in docs {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            v.push(MenuNode::new(MenuItem::item(format!("  {name}")), Some(MenuAction::RecentDocument(p))));
        }
        if !has_docs {
            v.push(none());
        }
        v.push(MenuNode::sep());
        let clear = MenuItem::item(tr!("Limpar Menu"));
        v.push(MenuNode::new(if has_apps || has_docs { clear } else { clear.disabled() }, Some(MenuAction::ClearRecent)));
        v
    }

    pub fn close_menu(&mut self) {
        if self.chrome.menu.take().is_some() {
            self.dirty = true;
        }
    }

    /// Mouse (ou teclado) sobre o item `hover` do nível `level`: realça, fecha os
    /// submenus de outros itens e abre o submenu deste, se houver.
    pub fn menu_hover(&mut self, level: usize, hover: Option<usize>) {
        let Some(m) = &mut self.chrome.menu else { return };
        let Some(lv) = m.levels.get_mut(level) else { return };
        let hover = hover.filter(|&i| lv.nodes.get(i).is_some_and(MenuNode::selectable));
        if lv.hover != hover {
            lv.hover = hover;
            self.dirty = true;
        }
        if m.levels.len() > level + 1 {
            // Submenu já aberto deste mesmo item: fica.
            if hover.is_some() && m.levels[level + 1].parent == hover {
                return;
            }
            m.levels.truncate(level + 1);
            self.dirty = true;
        }
        self.open_submenu(level);
    }

    /// Abre o submenu do item realçado no nível `level` (se ele tiver um).
    fn open_submenu(&mut self, level: usize) -> bool {
        let Some(m) = &self.chrome.menu else { return false };
        if m.levels.len() > level + 1 {
            return false;
        }
        let lv = &m.levels[level];
        let Some(i) = lv.hover else { return false };
        let node = &lv.nodes[i];
        if node.sub.is_empty() || !node.selectable() {
            return false;
        }
        let top = chrome::menu_item_top(&lv.items, i) - chrome::menu_item_top(&lv.items, 0);
        let (px, py, pw) = (lv.origin.x, lv.origin.y + top as i32, lv.size.w);
        let mut sub = self.menu_level(node.sub.clone(), (0, 0).into());
        // Dentro do monitor do menu que abriu o submenu.
        let (sw, sh) = self.output_size();
        let mon = self.output_rect_at((px as f64 + 1.0, py as f64 + 1.0).into()).unwrap_or(smithay::utils::Rectangle::new((0, 0).into(), (sw, sh).into()));
        let (mx, my, mw, mh) = (mon.loc.x, mon.loc.y, mon.size.w, mon.size.h);
        // À direita do menu; sem espaço, à esquerda (como no Mac OS X).
        let mut x = px + pw - 1;
        if x + sub.size.w > mx + mw {
            x = (px - sub.size.w + 1).max(mx);
        }
        let y = py.min(my + mh - sub.size.h).max(my + MENUBAR_H);
        sub.origin = (x, y).into();
        sub.parent = Some(i);
        if let Some(m) = &mut self.chrome.menu {
            m.levels.push(sub);
        }
        self.dirty = true;
        true
    }

    /// Escolhe o item `i` do nível `level`: submenu abre, ação roda e o menu fecha.
    pub fn menu_activate(&mut self, level: usize, i: usize) {
        let Some(node) = self.chrome.menu.as_ref().and_then(|m| m.levels.get(level)).and_then(|lv| lv.nodes.get(i)).cloned() else { return };
        if !node.selectable() {
            return;
        }
        if !node.sub.is_empty() {
            // Submenu: só abre (o mouse em cima já abriu).
            self.menu_hover(level, Some(i));
            return;
        }
        self.close_menu();
        if let Some(a) = node.action {
            self.run_menu_action(a);
        }
    }

    /// Abre a barra de menu pelo teclado, com o primeiro item realçado.
    pub fn open_menubar_by_key(&mut self) {
        self.open_bar_menu(BarTarget::Logo);
        self.menu_key(MenuKey::Down);
    }

    /// Navegação pelo teclado no menu aberto.
    pub fn menu_key(&mut self, k: MenuKey) {
        let Some(m) = &self.chrome.menu else { return };
        let target = m.target;
        let depth = m.levels.len() - 1;
        let deepest = &m.levels[depth];
        match k {
            MenuKey::Up | MenuKey::Down => {
                let next = deepest.step(if k == MenuKey::Down { 1 } else { -1 });
                // Só realça: o submenu abre com → ou Enter.
                if let Some(m) = &mut self.chrome.menu {
                    m.levels[depth].hover = next;
                }
                self.dirty = true;
            }
            MenuKey::Right => {
                if self.open_submenu(depth) {
                    if let Some(m) = &mut self.chrome.menu {
                        let lv = m.levels.last_mut().unwrap();
                        lv.hover = lv.step(1);
                    }
                } else {
                    self.menu_neighbor(target, 1);
                }
            }
            MenuKey::Left => {
                if depth > 0 {
                    if let Some(m) = &mut self.chrome.menu {
                        m.levels.truncate(depth);
                    }
                    self.dirty = true;
                } else {
                    self.menu_neighbor(target, -1);
                }
            }
            MenuKey::Activate => match deepest.hover {
                Some(i) if !deepest.nodes[i].sub.is_empty() => self.menu_key(MenuKey::Right),
                Some(i) => self.menu_activate(depth, i),
                None => self.close_menu(),
            },
            MenuKey::Close => self.close_menu(),
            MenuKey::Other => {}
        }
    }

    /// Abre o menu vizinho na barra (dir = ±1), dando a volta, com o primeiro item realçado.
    fn menu_neighbor(&mut self, target: BarTarget, dir: i32) {
        let n = self.bar_titles().len() as i32 + 1; // logotipo + títulos
        let idx = match target {
            BarTarget::Logo | BarTarget::Extra(_) | BarTarget::Dock(_) | BarTarget::Context => 0,
            BarTarget::Title(i) => i as i32 + 1,
        };
        let next = (idx + dir).rem_euclid(n);
        let t = if next == 0 { BarTarget::Logo } else { BarTarget::Title(next as usize - 1) };
        self.open_bar_menu(t);
        if let Some(m) = &mut self.chrome.menu {
            let lv = &mut m.levels[0];
            lv.hover = lv.step(1);
        }
    }

    pub fn run_menu_action(&mut self, a: MenuAction) {
        match a {
            MenuAction::About => self.spawn("glove-about"),
            MenuAction::Bandeja(key, id) => self.bandeja_evento(key, id),
            MenuAction::StopRecording => self.parar_gravacao(),
            MenuAction::Preferences => self.open_preferences(),
            MenuAction::Help => self.spawn("glove-help"),
            MenuAction::DockMagnification => {
                self.config.dock.magnification = !self.config.dock.magnification;
                let _ = self.config.save();
                self.dirty = true;
            }
            MenuAction::DockPreferences => self.spawn("glove-prefs dock"),
            MenuAction::DockAutohide => {
                self.config.dock.autohide = !self.config.dock.autohide;
                let _ = self.config.save();
                self.dirty = true;
            }
            MenuAction::SetDockSide(side) => {
                self.config.dock.position = side;
                let _ = self.config.save();
                self.dirty = true;
            }
            MenuAction::RecentApp(id) => {
                if let Some(i) = self.config.dock_apps.iter().position(|a| a.app_id == id) {
                    self.run_dock_action(DockAction::App(i));
                }
            }
            MenuAction::RecentDocument(p) => {
                let _ = std::process::Command::new("xdg-open")
                    .arg(p)
                    .env("WAYLAND_DISPLAY", &self.socket_name)
                    .spawn()
                    .map(crate::reap::detached);
            }
            MenuAction::ClearRecent => self.recent.clear(),
            MenuAction::ForceQuit => self.open_force_quit(),
            MenuAction::Lock => self.lock_screen(),
            MenuAction::Sleep => self.sleep(),
            MenuAction::Restart => self.spawn("glove-logout restart"),
            MenuAction::ShutDown => self.spawn("glove-logout shutdown"),
            MenuAction::LogOut => self.spawn(if self.nested { "glove-logout quit" } else { "glove-logout logout" }),
            MenuAction::AboutApp(id, name) => self.spawn(&format!("glove-about --app {id} '{}'", name.replace('\'', ""))),
            MenuAction::HideApp(pid) => self.hide_pid(pid),
            MenuAction::HideOthers(pid) => self.hide_others(pid),
            MenuAction::ShowAll => {
                // Volta tudo, sem trocar o app da frente.
                let front = self.focused_window();
                self.unhide_where(|_| true);
                self.focus_window(front);
            }
            MenuAction::MinimizeWindow(w) => self.minimize_window(&w),
            MenuAction::ZoomWindow(w) => self.toggle_zoom(&w),
            MenuAction::FullscreenWindow(w) => {
                let on = !is_fullscreen(&w);
                self.set_fullscreen(&w, on);
            }
            MenuAction::BringAllToFront(pid) => self.bring_all_to_front(pid),
            MenuAction::FocusWindow(w) => self.bring_window(w),
            MenuAction::ToggleKeepInDock(id, pid) => self.toggle_keep_in_dock(&id, pid),
            MenuAction::ShowInFiles(cmd) => self.show_in_files(&cmd),
            MenuAction::GradeLaunch(a) => self.grade_launch(a),
            MenuAction::Uninstall(p) => self.grade_uninstall(&p),
            MenuAction::DockRun(a) => self.run_dock_action(a),
            a @ (MenuAction::StackOpen(_) | MenuAction::StackReveal(_) | MenuAction::StackTrash(_) | MenuAction::StackDelete(_) | MenuAction::StackView(_)) => self.pilha_action(&a),
            MenuAction::RemoveStack => {
                self.config.dock.downloads_stack = false;
                let _ = self.config.save();
                self.close_pilha();
                self.dirty = true;
            }
            MenuAction::EmptyTrash => {
                self.spawn("glove-files --empty-trash");
                self.chrome.trash_full.1 = None;
            }
            MenuAction::SetMode(output, mode) => {
                // Grava uma cópia: ao recarregar, o Glove vê a diferença e troca a
                // resolução (mudar a memória antes fazia a recarga achar que nada mudou).
                let primary = glove_config::OutputsInfo::load().and_then(|i| i.outputs.into_iter().find(|o| o.primary)).map(|o| o.name);
                let mut c = self.config.clone();
                if primary.as_deref().is_none_or(|p| p == output) {
                    c.monitor.mode = mode;
                } else {
                    c.monitor.others.entry(output).or_default().mode = mode;
                }
                let _ = c.save();
            }
            MenuAction::ToggleBatteryPercent => {
                self.config.battery_percent = !self.config.battery_percent;
                let _ = self.config.save();
                self.dirty = true;
            }
            MenuAction::OpenPrefs(pane) => self.spawn(&format!("glove-prefs {pane}")),
            MenuAction::ClipUse(id) => self.clip_use(id),
            MenuAction::ClipPaste(id) => self.clip_paste(id),
            MenuAction::ClipDelete(id) => self.clip_delete(id),
            MenuAction::ClipClear => self.clip_clear(),
            MenuAction::SetWifi(on) => self.set_wifi(on),
            MenuAction::SetLayout(id) => {
                let (l, v) = glove_config::split_layout(&id);
                let (l, v) = (l.to_string(), v.to_string());
                self.set_layout(&l, &v);
            }
            MenuAction::SwitchToVt(vt) => {
                self.lock_screen();
                self.vt_request = Some(vt as i32);
            }
            MenuAction::LoginWindow => self.login_window(),
            MenuAction::ClockAnalog(on) => {
                let mut c = self.config.clone();
                c.clock.analog = on;
                if let Err(e) = c.save() {
                    tracing::warn!("não salvou o relógio: {e}");
                }
                self.config.clock.analog = on;
                self.dirty = true;
            }
            MenuAction::JoinWifi(ssid, secure) => self.join_wifi(&ssid, secure),
            MenuAction::QuitApp(pid) => {
                for w in self.windows_of_pid(pid) {
                    self.close_window(&w);
                }
            }
            MenuAction::Client(pid, id) => {
                if let Some(c) = self.menu_clients.iter_mut().rev().find(|c| c.pid == pid) {
                    c.activate(&id);
                }
            }
            MenuAction::Desk(c) => self.desk_cmd(c),
            MenuAction::NewInstance(cmd, id) => {
                self.spawn(&cmd);
                self.start_bounce(&id);
            }
        }
    }

    /// As janelas do app `pid` na mesa. O pid de cada uma é o de `window_pid`: num app X11,
    /// o que a janela anuncia (o do cliente Wayland é o do Xwayland, o mesmo para todos).
    pub(crate) fn windows_of_pid(&self, pid: u32) -> Vec<Window> {
        self.space.elements().filter(|w| self.window_pid(w) == Some(pid)).cloned().collect()
    }

    /// Abre as Preferências (ou traz para frente se já estiverem abertas).
    pub fn open_preferences(&mut self) {
        match self.windows_of_app("glove.Preferences").pop() {
            Some(w) => self.focus_window(Some(w)),
            None => self.spawn("glove-prefs"),
        }
    }

    pub fn set_theme(&mut self, v: Variant) {
        self.theme = Theme::new(v);
        self.theme_gen += 1;
        self.config.set_appearance(v.id());
        self.screen_theme = Theme::new(Variant::from_config(&self.config.screen_theme(glove_config::Screen::Session)));
        let _ = self.config.save();
        self.dirty = true;
    }

    pub(crate) fn windows_of_app(&self, app_id: &str) -> Vec<Window> {
        if app_id.is_empty() {
            return Vec::new();
        }
        self.space.elements().filter(|w| window_info(w).1.eq_ignore_ascii_case(app_id)).cloned().collect()
    }

    pub fn run_dock_action(&mut self, a: DockAction) {
        // A grade de apps é desenhada pelo próprio Glove (não abre programa).
        if let DockAction::App(i) = &a {
            if self.config.dock_apps.get(*i).is_some_and(|d| d.app_id == glove_config::ALL_APPS_ID) {
                self.toggle_grade();
                return;
            }
        }
        // Outro item do Dock com a grade aberta: a grade sai da frente.
        self.close_grade();
        // Ctrl (ou Super) + clique num app: abre mais uma instância dele, mesmo já aberto.
        let extra = self.seat.get_keyboard().is_some_and(|k| {
            let m = k.modifier_state();
            m.ctrl || m.logo || (self.nested && m.alt)
        });
        if extra {
            let command = match &a {
                DockAction::App(i) => self.config.dock_apps.get(*i).map(|app| (app.command.clone(), app.app_id.clone())),
                DockAction::Running(id) => self.every_window_pid(id).and_then(crate::dockmenu::command_of_pid).map(|c| (c, id.clone())),
                _ => None,
            };
            if let Some((cmd, id)) = command.filter(|(c, _)| !c.is_empty()) {
                self.spawn(&cmd);
                self.start_bounce(&id);
                return;
            }
        }
        match a {
            DockAction::App(i) => {
                let Some(app) = self.config.dock_apps.get(i).cloned() else { return };
                // Se já está aberto, traz para frente (ou mostra, se estava oculto); senão, abre.
                let id = app.app_id.clone();
                // Notes: its app brings every note kept back to the desk (the ones closed
                // too), so it is always asked; a note already there takes the keyboard.
                if id == NOTES_APP {
                    self.spawn(&app.command);
                    match self.windows_of_app(&id).pop() {
                        Some(w) => self.focus_window(Some(w)),
                        None => self.start_bounce(&id),
                    }
                    return;
                }
                let was_hidden = !id.is_empty() && self.hidden.iter().any(|(w, _)| window_info(w).1.eq_ignore_ascii_case(&id));
                if was_hidden {
                    self.unhide_where(|w| window_info(w).1.eq_ignore_ascii_case(&id));
                } else if !id.is_empty() && self.reveal_app(|w| window_info(w).1.eq_ignore_ascii_case(&id)) {
                    // Estava em outra mesa virtual: já foi até lá.
                } else if let Some(w) = self.windows_of_app(&app.app_id).pop() {
                    self.focus_window(Some(w));
                } else if let Some(idx) = self.minimized.iter().position(|(w, _)| window_info(w).1.eq_ignore_ascii_case(&app.app_id) && !app.app_id.is_empty()) {
                    self.restore_minimized(idx);
                } else {
                    self.spawn(&app.command);
                    self.start_bounce(&app.app_id);
                }
            }
            DockAction::Restore(i) => self.restore_minimized(i),
            DockAction::Running(id) => {
                let pid = self.every_window_pid(&id);
                if let Some(pid) = pid {
                    self.activate_app(pid);
                }
            }
            DockAction::Stack => {
                if let Some(i) = self.chrome.dock_actions.iter().position(|x| *x == DockAction::Stack) {
                    self.toggle_pilha(i);
                }
            }
            DockAction::Trash => {
                let c = self.config.trash_command.clone();
                self.spawn(&c);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Preparação dos desenhos (antes de cada quadro)
    // -----------------------------------------------------------------------

    /// Escala da tela (1.0, 1.5, 2.0…).
    pub fn scale(&self) -> f64 {
        self.primary().map(|o| o.current_scale().fractional_scale()).unwrap_or(1.0)
    }

    pub fn prepare_chrome(&mut self) {
        // The notes stay under the other windows, whatever raised one of them.
        self.sink_notes();
        self.pin_video_huds();
        let t0 = std::time::Instant::now();
        self.greeter_follow();
        let scale = self.scale();
        if scale != self.chrome.last_scale {
            self.chrome.last_scale = scale;
            self.theme_gen += 1;
        }
        let sc = scale as f32;
        let (w, h) = self.output_size();
        self.chrome.out_size = (w, h);
        let tgen = self.theme_gen;
        // Abertura: o painel primeiro, e a mesa por etapas (ver `startup_stage`).
        let stage = self.startup_stage();
        if stage == Some(0) {
            self.prepare_startup();
            return;
        }

        // Papel de parede. Redrawn only when what it shows changes (size, scale, the theme's
        // colors, the style): `theme_gen` also goes up with the icons, the look of the
        // screens or CPU drawing, and choosing a wallpaper saves the settings several times;
        // each of those redrew the whole screen on the CPU (up to ~116 ms in one frame).
        let key = (w, h, sc.to_bits(), self.theme.variant.id(), wallpaper_style_key(&self.config.wallpaper));
        // (During the splash, while its picture is still being opened, it waits.)
        if self.chrome.wallpaper_key != Some(key) && !self.wallpaper_waits() {
            // Drawn by code: recorded for the GPU; a picture: placed (in its thread).
            self.chrome.wallpaper = wallpaper::render_part_gpu(&self.theme, &self.config.wallpaper, w as f32, h as f32, sc).or_else(|| wallpaper::render_style(&self.theme, &self.config.wallpaper, w as f32, h as f32, sc)).map(to_tex);
            self.chrome.wallpaper_key = Some(key);
        }
        // O papel de cada monitor (o modo, o ajuste e os animados).
        if !self.wallpaper_waits() {
            self.prepare_wallpapers();
        }
        if stage == Some(1) {
            self.prepare_startup();
            return;
        }

        // Barra de menu (nome do app + menus dele)
        let titles = self.bar_titles();
        // O relógio vai como o último extra (clicável); aqui fica vazio.
        let clock = String::new();
        let open = self.chrome.menu.as_ref().and_then(|m| match m.target {
            BarTarget::Logo => Some(0),
            BarTarget::Title(i) => Some(i + 1),
            BarTarget::Extra(_) | BarTarget::Dock(_) | BarTarget::Context => None,
        });
        let open_extra = match self.chrome.menu.as_ref().map(|m| m.target) {
            Some(BarTarget::Extra(k)) => Some(k),
            _ => self.control.as_ref().map(|c| c.extra).or(self.extras.slider.as_ref().and(self.volume_extra_index())),
        };
        let extras = self.extras_for_bar();
        let search_open = self.search.open;
        // O item aceso (menu, central, Busca Rápida) só na barra do monitor em que foi
        // aberto: as outras ficam paradas (antes todas acendiam juntas e piscavam).
        let dona = self.bar_owner();
        let principal_area = self.primary().and_then(|o| self.space.output_geometry(o));
        let nesta = dona.is_none() || dona == principal_area;
        let (open_p, open_extra_p, search_p) = if nesta { (open, open_extra, search_open) } else { (None, None, false) };
        let open_t = self.chrome.menu.as_ref().map(|m| m.target).filter(|_| nesta);
        let (open, open_extra, search_open) = (open_p, open_extra_p, search_p);
        let key = (w, titles.clone(), extras.clone(), clock.clone(), open_t, open_extra, search_open, tgen);
        if self.chrome.menubar_key.as_ref() != Some(&key) {
            if let Some((pm, layout)) = chrome::menubar(&self.fonts, &self.theme, w as f32, &titles, &extras, &clock, open, open_extra, search_open, sc) {
                self.chrome.menubar = Some(to_tex(pm));
                self.chrome.logo_range = layout.logo;
                self.chrome.title_ranges = layout.titles;
                self.chrome.extra_ranges = layout.extras;
                self.chrome.search_range = layout.search;
            }
            self.chrome.menubar_key = Some(key);
        }
        // A mesma barra nos monitores extras (pintada na largura de cada um).
        self.prepare_extra_bars(&titles, &extras, tgen);
        if stage == Some(2) {
            self.prepare_startup();
            return;
        }

        // Menu aberto
        if let Some(m) = &mut self.chrome.menu {
            let pointer = m.pointer_x;
            for (l, lv) in m.levels.iter_mut().enumerate() {
                let key = (lv.hover, tgen);
                if lv.key != Some(key) {
                    lv.buffer = match pointer.filter(|_| l == 0) {
                        Some(px) => chrome::menu_with_pointer(&self.fonts, &self.theme, &lv.items, lv.hover, px, sc),
                        None => chrome::menu(&self.fonts, &self.theme, &lv.items, lv.hover, sc),
                    }
                    .map(to_tex);
                    lv.key = Some(key);
                }
            }
        }

        // Tela de encerramento
        let nested = self.nested;
        if let Some(e) = &mut self.ending {
            if e.screen_since.is_some() {
                let key = (w, h, tgen);
                if e.bg_key != Some(key) {
                    e.bg = chrome::ending_screen(&self.fonts, &self.screen_theme, w as f32, h as f32, e.kind.label(nested), sc).map(to_tex);
                    e.bg_key = Some(key);
                }
                let key = (e.spinner_step(), tgen);
                if e.spinner_key != Some(key) {
                    e.spinner = chrome::ending_spinner(&self.screen_theme, key.0 as f32 / 12.0, sc).map(to_tex);
                    e.spinner_key = Some(key);
                }
            }
        }

        // Ícones da mesa
        self.prepare_desk();
        self.prepare_dashboard();
        self.prepare_grade();
        self.prepare_mesas();
        self.prepare_avisos();
        // Animations that follow the screen's vblank (their timers only back them up): the
        // notices, the thumbnail of a screenshot and the icon hopping in the Dock.
        if self.avisos_animating() || self.shot_thumb_animating() || !self.launching.is_empty() {
            self.dirty = true;
        }

        self.prepare_force_quit();
        self.prepare_startup();
        self.prepare_search();
        self.prepare_expose();
        self.prepare_pilha();
        self.prepare_switcher();
        self.prepare_win_switcher();
        self.prepare_lock();
        self.prepare_extras();
        self.prepare_wait_cursor();
        self.prepare_dock();
        self.prepare_minimized();
        self.prepare_decorations();
        // The session's splash: what the first use will show, readied in the frame's time left.
        self.startup_preload(t0);
    }

    /// The items of the Dock of the monitor `area`: the same apps on every monitor, and
    /// only the windows minimized there.
    fn dock_model(&self, area: Option<Rectangle<i32, Logical>>) -> (Vec<DockItem>, Vec<DockAction>) {
        let mut items = Vec::new();
        let mut actions = Vec::new();
        let running: Vec<String> = self
            .space
            .elements()
            .chain(self.stashed())
            .map(|w| window_info(w).1.to_lowercase())
            .collect();
        for (i, app) in self.config.dock_apps.iter().enumerate() {
            let mut icon = Icon::from_name(&app.icon);
            // App de fora mantido no Dock: o ícone dele no tema do sistema.
            if matches!(icon, Icon::Window | Icon::Generic) {
                if let Some(n) = glove_config::desktop_icon(&app.app_id) {
                    icon = Icon::from_name(&n);
                }
            }
            if let Icon::Clock(..) = icon {
                let (h, m) = local_hm();
                icon = Icon::Clock(h, m);
            }
            items.push(DockItem {
                icon,
                label: glove_config::tr_dyn(&app.name),
                letter: glove_config::tr_dyn(&app.name).chars().next(),
                running: !app.app_id.is_empty() && running.contains(&app.app_id.to_lowercase()),
                separator_before: false,
                bounce: self.dock_bounce(&app.app_id, self.config.dock.size.clamp(24, 128) as f32),
                thumbnail: false,
            });
            actions.push(DockAction::App(i));
        }
        // Apps abertos que não estão fixos: depois dos fixos.
        for (id, w) in self.running_unpinned() {
            let name = app_display_name(&w);
            let app_id = window_info(&w).1;
            // O mesmo ícone da troca de apps e do Forçar Encerrar (inclui os dos utilitários
            // do Glove sem atalho, como a janela de senha com o chaveiro).
            let icon = Icon::from_name(&self.window_icon_name(&w));
            // A new window asked with Ctrl+click bounces here too.
            let bounce = self.dock_bounce(&app_id, self.config.dock.size.clamp(24, 128) as f32);
            items.push(DockItem { icon, letter: name.chars().next(), label: name, running: true, separator_before: false, bounce, thumbnail: false });
            actions.push(DockAction::Running(id));
        }
        let mut any_min = false;
        for (i, (w, _)) in self.minimized.iter().enumerate() {
            if self.minimized_area(i) != area {
                continue;
            }
            let (title, app_id) = window_info(w);
            let label = if title.is_empty() { pretty_app_name(&app_id) } else { title };
            items.push(DockItem {
                icon: Icon::Window,
                letter: label.chars().next(),
                label,
                running: false,
                separator_before: !any_min,
                bounce: 0.0,
                thumbnail: true,
            });
            actions.push(DockAction::Restore(i));
            any_min = true;
        }
        // A pilha de Downloads: do outro lado do separador, antes da Lixeira.
        if self.config.dock.downloads_stack {
            items.push(DockItem { icon: Icon::SpecialFolder(glove_paint::icons::FolderKind::Downloads), label: tr!("Downloads").into(), letter: None, running: false, separator_before: !any_min, bounce: 0.0, thumbnail: false });
            actions.push(DockAction::Stack);
            any_min = true;
        }
        // Lixeira sempre no fim, do outro lado do separador.
        let trash_icon = if self.chrome.trash_full.0 > 0 { Icon::TrashFull(self.chrome.trash_full.0) } else { Icon::Trash };
        // Arrastando só discos da mesa: o Lixo vira Ejetar (como no Tiger).
        let (trash_icon, trash_label) = if self.desk_dragging_disks() { (Icon::Eject, tr!("Ejetar")) } else { (trash_icon, tr!("Lixeira")) };
        items.push(DockItem { icon: trash_icon, label: trash_label.into(), letter: None, running: false, separator_before: !any_min, bounce: 0.0, thumbnail: false });
        actions.push(DockAction::Trash);
        (items, actions)
    }

    pub fn prepare_dock(&mut self) {
        // Lixeira cheia ou vazia: confere no máximo uma vez por segundo.
        if self.chrome.trash_full.1.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(1)) {
            self.chrome.trash_full = (trash_count(), Some(std::time::Instant::now()));
        }
        let live = self.live_dock_area();
        let (items, actions) = self.dock_model(live);
        let d = &self.config.dock;
        let reduce = glove_config::reduce_effects();
        // The size follows the setting with a short animation (the slider of the
        // Preferences moves it in steps): drawn by the GPU from the icons kept, as in the
        // magnification, and sharp again at the end.
        let (base, size_anim) = dock_size_step(self.chrome.dock_base, self.chrome.dock_base_anim, d.size.clamp(24, 128) as f32, std::time::Instant::now(), reduce);
        let max = if d.magnification && !reduce { (d.max_size as f32).max(base) } else { base };
        self.chrome.dock_base = base;
        self.chrome.dock_base_anim = size_anim;
        let resizing = size_anim.is_some();
        if resizing {
            self.dirty = true;
        }
        // Animação da ampliação: avança pelo relógio e pede outro quadro até acabar.
        if let Some((from, to, start)) = self.chrome.dock_zoom_anim {
            let t = (start.elapsed().as_secs_f32() / DOCK_ZOOM_SECS).min(1.0);
            // Começa e termina devagar.
            let e = t * t * (3.0 - 2.0 * t);
            self.chrome.dock_zoom = from + (to - from) * e;
            if t >= 1.0 {
                self.chrome.dock_zoom_anim = None;
            } else {
                self.dirty = true;
            }
        }
        // Tela cheia: a barra e o Dock entram e saem juntos.
        self.chrome.fs = self.fullscreen_top();
        if let Some((from, to, start)) = self.chrome.peek_anim {
            let t = (start.elapsed().as_secs_f32() / 0.2).min(1.0);
            let e = t * t * (3.0 - 2.0 * t);
            self.chrome.peek = from + (to - from) * e;
            if t >= 1.0 {
                self.chrome.peek_anim = None;
            } else {
                self.dirty = true;
            }
        }
        if !self.chrome.fs && self.chrome.peek_anim.is_none() {
            self.chrome.peek = 0.0;
        }
        // Ocultar automaticamente: desliza pelo relógio, como a ampliação.
        if let Some((from, to, start)) = self.chrome.dock_hide_anim {
            let t = (start.elapsed().as_secs_f32() / 0.22).min(1.0);
            let e = t * t * (3.0 - 2.0 * t);
            self.chrome.dock_hide = from + (to - from) * e;
            if t >= 1.0 {
                self.chrome.dock_hide_anim = None;
            } else {
                self.dirty = true;
            }
        }
        if !self.config.dock.autohide && self.chrome.dock_hide != 0.0 && self.chrome.dock_hide_anim.is_none() {
            self.chrome.dock_hide = 0.0;
        }
        // Intellihide: with no window in its place the Dock stays in view; a window dragged
        // there, maximized or in full screen hides it (the mouse on the edge still brings it).
        if self.config.dock.autohide && self.config.dock.smart_hide && !self.greeter {
            let show = self.chrome.dock_keep_pointer || !self.dock_blocked();
            self.chrome.animate_dock_hide(if show { 0.0 } else { 1.0 });
            if self.chrome.dock_hide_anim.is_some() {
                self.dirty = true;
            }
        }
        self.chrome.dock_side = chrome::DockSide::from_config(&self.config.dock.position);
        // Muitos ícones: encolhe até caber na borda (como no Mac).
        let side = self.chrome.dock_side;
        let fit = |items: &[DockItem], (sw, sh): (i32, i32)| {
            let room = if side.vertical() { sh - MENUBAR_H - 8 } else { sw - 8 } as f32;
            let (mut base, mut max) = (base, max);
            while base > 16.0 && chrome::dock_length(items, base, max) > room {
                let k = (base - 1.0) / base;
                base -= 1.0;
                max = (max * k).max(base);
            }
            (base, max)
        };
        let live_size = live.map_or(self.output_size(), |a| (a.size.w, a.size.h));
        let (base_l, max_l) = fit(&items, live_size);
        let zoom = self.chrome.dock_zoom;
        let hover_x = self.chrome.dock_hover_x.or((zoom > 0.0).then_some(self.chrome.dock_last_x));
        let layout = chrome::dock_layout_on(&items, hover_x, zoom, base_l, max_l, side);
        // Com o menu de um ícone aberto, o nome sob o mouse some (o menu já diz qual é).
        let hover = if self.dock_menu_open() { None } else { self.chrome.dock_hover };
        let zooming = zoom > 0.0 || self.chrome.dock_zoom_anim.is_some() || resizing;
        let mut g = std::mem::take(&mut self.chrome.dock_gpu);
        let complete = self.fill_dock_gpu(&mut g, &items, &layout, hover, zooming);
        self.chrome.dock_gpu = g;
        self.chrome.dock_incomplete = !complete;
        if !complete {
            self.dirty = true;
        }
        // The Docks of the other monitors: still, each with its own minimized windows.
        let mut old = std::mem::take(&mut self.chrome.dock_stills);
        let mut stills = Vec::new();
        for area in self.dock_areas() {
            if Some(area) == live {
                continue;
            }
            let (mut its, _) = self.dock_model(Some(area));
            // The bounce of an app opening shows only on the Dock in use (the live one).
            for it in &mut its {
                it.bounce = 0.0;
            }
            let (b, m) = fit(&its, (area.size.w, area.size.h));
            let l = chrome::dock_layout_on(&its, None, 0.0, b, m, side);
            let mut gpu = old.iter().position(|s| s.area == area).map(|i| old.remove(i).gpu).unwrap_or_default();
            if !self.fill_dock_gpu(&mut gpu, &its, &l, None, resizing) {
                self.chrome.dock_incomplete = true;
                self.dirty = true;
            }
            stills.push(StillDock { area, layout: l, gpu });
        }
        self.chrome.dock_stills = stills;
        self.chrome.dock_items = items;
        self.chrome.dock_actions = actions;
        self.chrome.dock_layout = Some(layout);
        // Compara com a do quadro anterior (e não só com a de antes deste Dock): ligar a
        // ocultação automática muda a área sem mudar o desenho do Dock.
        let area = self.work_area();
        let waiting = resizing || self.seat.get_pointer().is_some_and(|p| p.is_grabbed());
        let (follow, noted) = follow_work_area(self.chrome.last_work_area, area, waiting);
        if follow {
            self.refit_zoomed();
        }
        self.chrome.last_work_area = noted;
    }

    /// Garante as texturas das peças do Dock e calcula onde vai cada uma.
    /// False: some icons were left for the next frames (only while the session's splash
    /// covers the Dock: the first one draws them a few at a time, without a long frame).
    fn fill_dock_gpu(&self, g: &mut DockGpu, items: &[DockItem], layout: &DockLayout, hover: Option<usize>, zooming: bool) -> bool {
        let sc = self.scale() as f32;
        let t0 = std::time::Instant::now();
        let spread = self.startup_covering();
        let mut complete = true;
        // What the pieces show: the theme's colors, the icon theme, the drawing path and the
        // scale. Not `theme_gen`: it also goes up when only the wallpaper changes, and each
        // time every icon of the Dock was drawn again on the CPU (7–10 ms in one frame).
        let stamp = {
            use std::hash::{Hash, Hasher};
            let mut k = std::collections::hash_map::DefaultHasher::new();
            let a = &self.config.appearance;
            (self.theme.variant.id(), &a.icon_theme, a.cpu_drawing, sc.to_bits()).hash(&mut k);
            k.finish()
        };
        if g.stamp != stamp {
            *g = DockGpu { stamp, ..DockGpu::default() };
        }
        g.frame += 1;
        let frame = g.frame;
        let scene = chrome::dock_scene(&self.fonts, items, layout, hover);
        let side = layout.side as u8;
        // Prateleira: refeita só quando muda de tamanho.
        let (_, _, sw, sh) = scene.shelf;
        let key = ((sw * sc).round() as u32, (sh * sc).round() as u32, side);
        if g.shelf.as_ref().map(|(k, _)| *k) != Some(key) {
            g.shelf = chrome::dock_shelf(&self.theme, layout, &scene, sc).map(|c| (key, to_tex(c)));
        }
        // Divisórias e indicadores: uma textura para cada um que aparece.
        let thick = if layout.side.vertical() { layout.shelf.2 } else { layout.shelf.3 };
        let skey = ((thick * sc).round() as u32, side);
        g.seps.retain(|(k, _)| *k == skey);
        while g.seps.len() < scene.separators.len() {
            let Some(c) = chrome::dock_separator(layout.side, thick, sc) else { break };
            g.seps.push((skey, to_tex(c)));
        }
        g.inds.retain(|(k, _)| *k == side);
        while g.inds.len() < scene.indicators.len() {
            let Some(c) = chrome::dock_indicator(layout.side, sc) else { break };
            g.inds.push((side, to_tex(c)));
        }
        // O nome sob o mouse.
        match scene.label.map(|_| &scene.name) {
            Some(text) if g.label.as_ref().map(|(t, _)| t) != Some(text) => {
                g.label = chrome::dock_label(&self.fonts, text, sc).map(|c| (text.clone(), to_tex(c)));
            }
            None => g.label = None,
            _ => {}
        }
        // Ícones: parados, no tamanho exato (nítidos); ampliando, em faixas de 16
        // pixels que a GPU reduz um pouco.
        g.icon_places.clear();
        let mut seen: Vec<(String, u32)> = Vec::new();
        for &(i, x, y, s) in &scene.icons {
            let it = &items[i];
            let need = s * sc;
            let px = if zooming { ((need / 16.0).ceil() * 16.0) as u32 } else { need.round().max(1.0) as u32 };
            let name = format!("{:?}{:?}", it.icon, it.letter);
            let copy = seen.iter().filter(|k| k.0 == name && k.1 == px).count() as u32;
            seen.push((name.clone(), px));
            let key = (name, px, copy);
            let pos = g.icons.iter().position(|e| e.key == key);
            let idx = match pos {
                Some(p) => p,
                None => {
                    if spread && t0.elapsed() > std::time::Duration::from_millis(4) {
                        complete = false;
                        continue;
                    }
                    let lside = px as f32 / sc;
                    let Some((c, pad)) = chrome::dock_icon(&self.fonts, it.icon, it.letter, lside, sc) else { continue };
                    g.icons.push(IconTex { key, tex: std::rc::Rc::new(to_tex(c)), pad, side: lside, used: frame });
                    g.icons.len() - 1
                }
            };
            let e = &mut g.icons[idx];
            e.used = frame;
            let k = (s / e.side) as f64;
            let (w, h) = (e.tex.px.0 as f64 / sc as f64 * k, e.tex.px.1 as f64 / sc as f64 * k);
            let pad = e.pad as f64 * k;
            g.icon_places.push((e.tex.clone(), x as f64 - pad, y as f64 - pad, w, h));
        }
        // The elements go front first: the biggest (magnified) icon over its neighbours.
        g.icon_places.sort_by(|a, b| b.3.total_cmp(&a.3));
        // No máximo uns 48 MB de texturas: saem as usadas há mais tempo.
        let mut bytes: usize = g.icons.iter().map(|e| (e.tex.px.0 * e.tex.px.1 * 4) as usize).sum();
        while bytes > 48 << 20 {
            let Some(old) = g.icons.iter().enumerate().filter(|(_, e)| e.used != frame).min_by_key(|(_, e)| e.used).map(|(i, _)| i) else { break };
            let e = g.icons.remove(old);
            bytes -= (e.tex.px.0 * e.tex.px.1 * 4) as usize;
        }
        g.scene = Some(scene);
        complete
    }

    /// O que o app da janela contou ao Glove: se tem barra de ferramentas (o item
    /// "toggle-toolbar" nos menus) e o documento aberto.
    pub fn window_extras(&self, w: &Window) -> (bool, Option<std::path::PathBuf>) {
        let Some(c) = self.window_pid(w).and_then(|pid| self.menu_clients.iter().rev().find(|c| c.pid == pid)) else { return (false, None) };
        fn has(items: &[crate::menus::Entry]) -> bool {
            items.iter().any(|e| e.id == "toggle-toolbar" || has(&e.sub))
        }
        (c.menus.iter().any(|m| has(&m.items)), c.doc.clone())
    }

    fn prepare_decorations(&mut self) {
        let sc = self.scale() as f32;
        let focused = self.focused_window();
        let tgen = self.theme_gen;
        for w in self.space.elements() {
            w.user_data().insert_if_missing(|| RefCell::new(Deco::default()));
            let mut deco = w.user_data().get::<RefCell<Deco>>().unwrap().borrow_mut();
            // The Video's picture: the round buttons over it and its shadow (no title bar).
            if self.is_video_screen(w) {
                deco.title = None;
                deco.title_key = None;
                let size = w.geometry().size;
                if is_fullscreen(w) || size.w <= 0 || size.h <= 0 {
                    deco.buttons = None;
                    deco.buttons_key = None;
                    deco.shadows.clear();
                    deco.shadow_key = None;
                    continue;
                }
                let active = focused.as_ref() == Some(w) || focused.as_ref().is_some_and(|f| self.video_partner(f).as_ref() == Some(w));
                let st = TitleBarState {
                    active,
                    hover: self.chrome.hover_buttons.as_ref() == Some(w),
                    pressed: self.chrome.pressed_button.as_ref().filter(|(pw, _)| pw == w).map(|(_, b)| *b),
                    zoom_enabled: !fixed_size(w),
                    edited: false,
                    pill: false,
                };
                let bkey = (st.clone(), tgen);
                if deco.buttons_key.as_ref() != Some(&bkey) {
                    deco.buttons = video_buttons(&self.theme, &st, sc).map(to_tex);
                    deco.buttons_key = Some(bkey);
                }
                let reduce = glove_config::reduce_effects();
                let skey = (size.w, size.h, active && !reduce, tgen ^ u64::from(reduce) ^ 0x51d);
                if deco.shadow_key != Some(skey) {
                    deco.shadows = if reduce {
                        Vec::new()
                    } else {
                        chrome::window_shadow(size.w, size.h, active, sc).into_iter().map(|(x, y, p)| (x, y + TITLE_H, to_tex(p))).collect()
                    };
                    deco.shadow_key = Some(skey);
                }
                continue;
            }
            // Diálogo sem moldura (alerta): só a sombra, colada na própria janela.
            if !self.greeter && self.bare_window(w) {
                deco.title = None;
                // Os controles do Vídeo sobre a imagem: sem sombra (eles esmaecem; a sombra
                // ficaria inteira).
                if self.is_video_hud(w) {
                    deco.shadows.clear();
                    deco.shadow_key = None;
                    continue;
                }
                let size = w.geometry().size;
                let active = focused.as_ref() == Some(w);
                let reduce = glove_config::reduce_effects();
                let skey = (size.w, size.h, active && !reduce, tgen ^ u64::from(reduce) ^ 0xb4e);
                if deco.shadow_key != Some(skey) && size.w > 0 && size.h > 0 {
                    deco.shadows = if reduce {
                        Vec::new()
                    } else {
                        chrome::window_shadow(size.w, size.h, active, sc).into_iter().map(|(x, y, p)| (x, y + TITLE_H, to_tex(p))).collect()
                    };
                    deco.shadow_key = Some(skey);
                }
                continue;
            }
            if !is_ssd(w) {
                if deco.title.is_some() || !deco.shadows.is_empty() {
                    *deco = Deco::default();
                }
                continue;
            }
            let size = w.geometry().size;
            if size.w <= 0 || size.h <= 0 {
                continue;
            }
            // A imagem do Vídeo continua ativa com o foco nos controles presos nela.
            let active = focused.as_ref() == Some(w) || focused.as_ref().is_some_and(|f| self.video_partner(f).as_ref() == Some(w));
            let (pill, doc) = self.window_extras(w);
            let edited = self.window_pid(w).and_then(|pid| self.menu_clients.iter().rev().find(|c| c.pid == pid)).is_some_and(|c| c.edited);
            let st = TitleBarState {
                active,
                hover: self.chrome.hover_buttons.as_ref() == Some(w),
                pressed: self.chrome.pressed_button.as_ref().filter(|(pw, _)| pw == w).map(|(_, b)| *b),
                zoom_enabled: !fixed_size(w),
                edited,
                pill,
            };
            let (title, app_id) = window_info(w);
            let tkey = (size.w, st.clone(), title.clone(), tgen, doc.clone());
            if deco.title_key.as_ref() != Some(&tkey) {
                // Janelas "unificadas" do Tiger (o Arquivos): título em metal escovado,
                // emendado na barra de ferramentas do app, em qualquer tema.
                let metal;
                // No moderno, todas as janelas são lisas (sem o metal).
                let theme = if UNIFIED_APPS.contains(&app_id.as_str()) && !self.theme.modern {
                    metal = Theme::new(Variant::Metal);
                    &metal
                } else {
                    &self.theme
                };
                let doc_icon = doc.as_ref().map(|p| glove_paint::icons::file_icon(p, p.is_dir()));
                deco.title = chrome::titlebar(&self.fonts, theme, size.w as f32, &title, &st, doc_icon, sc).map(to_tex);
                deco.title_key = Some(tkey);
            }
            // Reduzir efeitos: sem sombra (cada sombra é uma área grande misturada a cada quadro).
            let reduce = glove_config::reduce_effects();
            let skey = (size.w, size.h, active && !reduce, tgen ^ u64::from(reduce));
            if deco.shadow_key != Some(skey) {
                deco.shadows = if reduce {
                    Vec::new()
                } else {
                    chrome::window_shadow(size.w, size.h + TITLE_H, active, sc).into_iter().map(|(x, y, p)| (x, y, to_tex(p))).collect()
                };
                deco.shadow_key = Some(skey);
            }
        }
    }
}

/// The three window buttons of the Video's picture, on a dark round pill that floats over
/// the picture (in its top left corner, see [`crate::videohud::BUTTONS_SIZE`]).
fn video_buttons(theme: &Theme, st: &TitleBarState, sc: f32) -> Option<glove_paint::draw::Canvas> {
    use glove_paint::draw::{rgba, rrect, solid};
    let (w, h) = (crate::videohud::BUTTONS_SIZE.0 as f32, crate::videohud::BUTTONS_SIZE.1 as f32);
    let mut c = chrome::gpu_canvas(w, h, sc)?;
    c.fill(rrect(0.0, 0.0, w, h, h / 2.0), &solid(rgba(16, 16, 20, 165)));
    c.stroke(rrect(0.5, 0.5, w - 1.0, h - 1.0, (h - 1.0) / 2.0), &solid(rgba(255, 255, 255, 38)), 1.0);
    chrome::title_buttons(&mut c, theme, 0.0, h / 2.0, st);
    Some(c)
}

/// Caminho de um programa do Glove instalado ao lado do executável principal.
pub fn sibling_binary(name: &str) -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string())
}

/// (hora, minuto) locais.
fn local_hm() -> (u8, u8) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_hour as u8, tm.tm_min as u8)
    }
}

/// Hora local: (dia da semana, dia, mês 1-12, ano, hora, minuto, segundo).
pub fn local_now() -> (u32, u32, u32, i32, u32, u32, u32) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_wday as u32, tm.tm_mday as u32, tm.tm_mon as u32 + 1, tm.tm_year + 1900, tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32)
    }
}

/// "Ter 19:47" no horário local, como a aba Relógio pede.
pub fn clock_text(c: &glove_config::Clock) -> String {
    let (wd, d, mo, _, h, m, s) = local_now();
    c.text(wd, d, mo, h, m, s)
}

/// Itens do menu de um app (com submenus) já ligados às ações.
pub(crate) fn client_nodes(pid: u32, entries: Vec<crate::menus::Entry>) -> Vec<MenuNode> {
    entries
        .into_iter()
        .map(|e| {
            if e.separator {
                return MenuNode::sep();
            }
            if e.is_sub {
                let mut n = MenuNode::submenu(e.label, client_nodes(pid, e.sub));
                if !e.enabled {
                    n.item = n.item.disabled();
                }
                return n;
            }
            let mut it = MenuItem::check(e.label, e.checked).with_shortcut(e.shortcut);
            if let Some((r, g, b)) = e.swatch {
                it.swatch = Some(glove_paint::draw::rgba(r, g, b, 255));
            }
            if !e.enabled {
                it = it.disabled();
            }
            let action = e.enabled.then(|| MenuAction::Client(pid, e.id));
            MenuNode::new(it, action)
        })
        .collect()
}

/// Nome completo do usuário (campo de comentário do /etc/passwd) ou o login.
pub(crate) fn user_full_name() -> String {
    let uid = unsafe { libc::getuid() };
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let entry = passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.len() > 4 && f[2].parse() == Ok(uid));
    let login = std::env::var("USER").unwrap_or_default();
    match entry {
        Some(f) => {
            let full = f[4].split(',').next().unwrap_or("").trim();
            if full.is_empty() { f[0].to_string() } else { full.to_string() }
        }
        None => login,
    }
}

// ---------------------------------------------------------------------------
// Ícone que pula no Dock enquanto o app abre
// ---------------------------------------------------------------------------

/// Um pulo (subida e descida).
const HOP: f32 = 0.55;
/// Para de pular se a janela não aparecer nesse tempo.
const BOUNCE_MAX: std::time::Duration = std::time::Duration::from_secs(8);

impl Glove {
    pub fn start_bounce(&mut self, app_id: &str) {
        if app_id.is_empty() || !self.config.dock.animate_launch || glove_config::reduce_effects() || self.launching.iter().any(|l| l.0.eq_ignore_ascii_case(app_id)) {
            return;
        }
        self.launching.push((app_id.to_string(), std::time::Instant::now(), None));
        if self.launching.len() == 1 {
            self.loop_handle
                .insert_source(smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_millis(16)), |_, _, data| {
                    let st = &mut data.state;
                    let now = std::time::Instant::now();
                    st.launching.retain(|(_, start, end)| end.map_or(start.elapsed() < BOUNCE_MAX, |e| now < e));
                    st.dirty = true;
                    if st.launching.is_empty() {
                        smithay::reexports::calloop::timer::TimeoutAction::Drop
                    } else {
                        smithay::reexports::calloop::timer::TimeoutAction::ToDuration(std::time::Duration::from_millis(16))
                    }
                })
                .ok();
        }
    }

    /// A janela do app apareceu: termina o pulo atual e para.
    pub fn stop_bounce(&mut self, app_id: &str) {
        for (id, start, end) in &mut self.launching {
            if end.is_none() && id.eq_ignore_ascii_case(app_id) {
                let t = start.elapsed().as_secs_f32();
                let left = HOP - t % HOP;
                *end = Some(std::time::Instant::now() + std::time::Duration::from_secs_f32(left));
            }
        }
    }

    /// Altura do pulo do ícone agora (parábola: sobe rápido, freia no alto, cai).
    pub fn dock_bounce(&self, app_id: &str, icon: f32) -> f32 {
        let Some((_, start, end)) = self.launching.iter().find(|l| !app_id.is_empty() && l.0.eq_ignore_ascii_case(app_id)) else { return 0.0 };
        if end.is_some_and(|e| std::time::Instant::now() >= e) {
            return 0.0;
        }
        let f = (start.elapsed().as_secs_f32() / HOP).fract();
        icon * 0.5 * 4.0 * f * (1.0 - f)
    }
}


#[cfg(test)]
mod centered_tests {
    use super::*;

    #[test]
    fn o_dock_acompanha_o_slider_sem_pular() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        // First frame: at once.
        assert_eq!(dock_size_step(0.0, None, 48.0, t0, false), (48.0, None));
        // A step of the slider (48 → 60): in a straight line over 150 ms.
        let (s, a) = dock_size_step(48.0, None, 60.0, t0, false);
        assert_eq!(s, 48.0);
        assert!(a.is_some());
        let (s, a) = dock_size_step(s, a, 60.0, ms(75), false);
        assert!((s - 54.0).abs() < 0.01, "metade do caminho: {s}");
        // The next step arrives midway (60 → 66): it goes on from where it is, no jump back.
        let (s, a) = dock_size_step(s, a, 66.0, ms(75), false);
        assert!((s - 54.0).abs() < 0.01);
        let (s, a) = dock_size_step(s, a, 66.0, ms(150), false);
        assert!((s - 60.0).abs() < 0.01, "metade do novo caminho: {s}");
        // It arrives, and stops (no more frames asked for).
        assert_eq!(dock_size_step(s, a, 66.0, ms(300), false), (66.0, None));
        assert_eq!(dock_size_step(66.0, None, 66.0, ms(400), false), (66.0, None));
        // Reducing effects: at once.
        assert_eq!(dock_size_step(48.0, None, 60.0, t0, true), (60.0, None));
    }

    #[test]
    fn as_janelas_em_zoom_so_acompanham_a_area_quando_ela_assenta() {
        let area = |h: i32| Rectangle::new((0, 24).into(), (1000, h).into());
        // First frame: noted, nothing to follow.
        assert_eq!(follow_work_area(None, area(700), false), (false, Some(area(700))));
        // The Dock grows while the slider is dragged: they wait, the old area stays noted.
        assert_eq!(follow_work_area(Some(area(700)), area(690), true), (false, Some(area(700))));
        assert_eq!(follow_work_area(Some(area(700)), area(680), true), (false, Some(area(700))));
        // Released: they follow the area once.
        assert_eq!(follow_work_area(Some(area(700)), area(680), false), (true, Some(area(680))));
        assert_eq!(follow_work_area(Some(area(680)), area(680), false), (false, Some(area(680))));
    }

    #[test]
    fn cascata_do_mesmo_app() {
        assert_eq!(cascade_step(&[]), 0);
        assert_eq!(cascade_step(&[0]), 1);
        assert_eq!(cascade_step(&[0, 1, 2]), 3);
        // A primeira foi movida ou fechada: a nova volta para o centro.
        assert_eq!(cascade_step(&[1, 2]), 0);
        assert_eq!(cascade_step(&[0, 1, 2, 3, 4, 5]), 0);
        assert_eq!(cascade_step(&[0, 1, 2, 3, 4, 5, 0]), 1);
        assert_eq!(cascade_slot(0, -2), Some(0));
        assert_eq!(cascade_slot(26, 28), Some(1));
        assert_eq!(cascade_slot(52, 52), Some(2));
        // Movida pelo usuário: não conta.
        assert_eq!(cascade_slot(40, 40), None);
        assert_eq!(cascade_slot(26, 120), None);
        assert_eq!(cascade_slot(-200, 0), None);
    }

    #[test]
    fn janela_nova_no_centro() {
        let area = Rectangle::new((0, 22).into(), (1280, 700).into());
        // Sobra igual dos dois lados e, contando a barra de título, em cima e embaixo.
        assert_eq!(centered((800, 500).into(), 22, area), Point::from((240, 22 + 22 + 89)));
        // Em outro monitor, a conta parte do canto dele.
        let right = Rectangle::new((1280, 0).into(), (1920, 1080).into());
        assert_eq!(centered((920, 580).into(), 0, right), Point::from((1780, 250)));
        // Maior que a área: encosta no canto, sem sair por cima nem pela esquerda.
        assert_eq!(centered((2000, 900).into(), 22, area), Point::from((0, 44)));
    }
}
