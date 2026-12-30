//! Sessão própria: o Glove desenha direto na placa de vídeo (DRM/KMS) e lê teclado,
//! mouse e touchpad pelo libinput. É o que roda quando se escolhe "Glove" na tela de
//! login (ou ao iniciar de um console de texto).
//!
//! Vários monitores: o principal (o escolhido nas Preferências, ou o externo, ou o do
//! notebook) tem a barra de menu e o Dock; os outros estendem a mesa ao lado dele,
//! espelham a mesma imagem ou ficam apagados ("um"). Cada tela desenha só quando algo
//! mudou, no ritmo dela (vblank).

use glove_config::tr;
use std::time::{Duration, Instant};

use glove_config::{auto_scale, parse_mode, OutputInfo, OutputsInfo};
use smithay::{
    backend::{
        allocator::{
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
            Fourcc,
        },
        drm::{
            compositor::{DrmCompositor, FrameFlags, PrimaryPlaneElement},
            exporter::gbm::GbmFramebufferExporter,
            DrmDevice, DrmDeviceFd, DrmEvent,
        },
        egl::{EGLContext, EGLDisplay},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::gles::GlesRenderer,
        session::{libseat::LibSeatSession, Event as SessionEvent, Session},
        udev::{self, UdevBackend, UdevEvent},
    },
    output::{Mode as OutputMode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop, RegistrationToken,
        },
        drm::control::{connector, crtc, Mode as DrmMode, ModeTypeFlags},
        input::{self as libinput, AccelProfile, ClickMethod, Libinput},
        rustix::fs::OFlags,
        wayland_server::{backend::GlobalId, DisplayHandle},
    },
    utils::{DeviceFd, Transform},
};

use crate::{render, Backend, CalloopData, Glove};

/// Each frame carries the presentation feedback of the apps in it, answered at its vblank.
type GbmDrmCompositor = DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, Option<smithay::desktop::utils::OutputPresentationFeedback>, DrmDeviceFd>;

/// Um monitor ligado.
struct Head {
    compositor: GbmDrmCompositor,
    connector: connector::Handle,
    crtc: crtc::Handle,
    name: String,
    mode: DrmMode,
    output: Output,
    global: GlobalId,
    /// Um quadro foi entregue e espera o vblank desta tela desde este instante.
    pending: Option<Instant>,
    /// Algo mudou desde o último quadro desta tela.
    needs_frame: bool,
    /// What this screen may show straight from an app's buffer, without composing: the
    /// pointer on its plane, and a fullscreen window (see `scanout`). Each frame the GPU
    /// refuses takes one step away (no window, then no pointer either). Without this the
    /// same arrangement was tried again every frame and the screen froze.
    cursor_plane: bool,
    direct: crate::scanout::Direct,
    /// The app shown straight from its buffer in the last frame (logged when it changes).
    direct_app: Option<String>,
    /// O último motivo dito de uma tela cheia composta (scanout::why_composed).
    direct_why: Option<String>,
    /// Variable refresh: whether the screen can switch it without a modeset, and whether
    /// it is on now (only for a fullscreen game or video, see `vrr`).
    vrr: smithay::backend::drm::VrrSupport,
    vrr_on: bool,
    /// Frames the GPU refused in the current trouble (logged and recovered from, not
    /// retried the same way forever). Not reset by one frame that goes through: a GPU that
    /// refuses most frames and takes some stutters without ever refusing many in a row.
    refusals: u32,
    /// When the GPU last refused a frame of this screen: the trouble is over after
    /// `CALM` without refusals.
    last_refusal: Option<Instant>,
    /// When this screen was last set up from scratch because of refusals.
    rebuilt: Option<Instant>,
    /// An extra screen (not a mirror) whose frame sent nothing: its windows hear "draw the
    /// next one" one refresh later, from this timer (one at a time).
    idle: Option<RegistrationToken>,
}

/// Time without refused frames after which a screen counts as well again.
const CALM: Duration = Duration::from_secs(10);
/// Refusals in one trouble after which the screen is set up from scratch (as at login).
const REBUILD_AFTER: u32 = 24;
/// Least time between two set-ups from scratch of the same screen.
const REBUILD_GAP: Duration = Duration::from_secs(5);

/// Whether the next frame of a screen goes out whole (every pixel counted as changed),
/// after `refusals` refused frames, the last one `since_refusal` ago. The kernel refuses a
/// frame whose list of changed areas has a rectangle it does not accept (an empty one, or
/// one past the screen); a whole frame carries no such list, so it goes through, and the
/// screen is not set up from scratch (which blanks it) for a frame that was only described
/// wrong.
fn whole_frames(refusals: u32, since_refusal: Option<Duration>) -> bool {
    refusals >= 2 && since_refusal.is_some_and(|d| d < CALM)
}

/// Takes out the pieces that cover no pixel at `scale` (no width or no height): they show
/// nothing, and the changed area they report is an empty rectangle, which makes the kernel
/// refuse the whole frame (`EINVAL`). Returns the first one taken out, for the log.
fn drop_empty<E: smithay::backend::renderer::element::Element>(elements: &mut Vec<E>, scale: f64) -> Option<smithay::utils::Rectangle<i32, smithay::utils::Physical>> {
    let mut first = None;
    elements.retain(|e| {
        let g = e.geometry(smithay::utils::Scale::from(scale));
        let empty = g.size.w <= 0 || g.size.h <= 0;
        if empty && first.is_none() {
            first = Some(g);
        }
        !empty
    });
    first
}

/// What to do about the `n`th frame the GPU refused in one trouble.
#[derive(Debug, PartialEq, Eq)]
enum Recovery {
    /// Try again (with less shown straight from the apps' buffers, if any still is).
    Retry,
    /// Make the buffers of the screen again.
    NewBuffers,
    /// Also forget what the screen is thought to show (the next frame sets it all).
    ResetState,
    /// Set the screen up from scratch: a new surface and a full mode set, as at login.
    Rebuild,
}

fn recovery(n: u32, since_rebuild: Option<Duration>) -> Recovery {
    if n >= REBUILD_AFTER && since_rebuild.is_none_or(|d| d >= REBUILD_GAP) {
        Recovery::Rebuild
    } else if n >= 8 && n % 8 == 0 {
        Recovery::ResetState
    } else if n >= 3 {
        Recovery::NewBuffers
    } else {
        Recovery::Retry
    }
}

pub struct Drm {
    pub session: LibSeatSession,
    drm: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    pub renderer: GlesRenderer,
    /// Monitores ligados; o primeiro é o principal (barra de menu e Dock).
    heads: Vec<Head>,
    /// The monitors of the last `configure`, for the list the Preferences read.
    listed: Vec<Connected>,
    /// Os outros monitores mostram a mesma imagem do principal.
    mirror: bool,
    /// A sessão está ativa (não trocou para outro console).
    pub active: bool,
    /// Teclados, mouses e touchpads (para reaplicar as preferências).
    devices: Vec<libinput::Device>,
    cursor_size: (u32, u32),
    /// Tela apagada (DPMS): o próximo quadro acende de novo.
    blanked: bool,
    /// A frame without changes on screen while an animation still wants frames: a timer
    /// draws again (no vblank comes for a frame not sent).
    retry: bool,
    /// A frame that sent nothing to the main screen: the apps hear "draw the next one" one
    /// refresh later, from this timer (one at a time). Told at once, an app that keeps
    /// drawing where it does not show (a video under another window) and the compositor
    /// went round without a vblank to pace them, at hundreds of frames a second.
    idle_frame: Option<RegistrationToken>,
}

/// Um conector com monitor ligado.
#[derive(Clone)]
struct Connected {
    handle: connector::Handle,
    name: String,
    size_mm: (u32, u32),
    modes: Vec<DrmMode>,
    /// Controladores (CRTC) que esse conector consegue usar.
    crtcs: Vec<crtc::Handle>,
    /// O monitor tem taxa de atualização variável (`vrr_capable`).
    vrr: bool,
    /// Who the monitor is (EDID: maker, model, serial; the connector without one) and its
    /// own name.
    id: String,
    model: String,
}

/// The EDID of the connector, if the monitor gave one.
fn edid_of(dev: &impl smithay::reexports::drm::control::Device, h: connector::Handle) -> Option<Vec<u8>> {
    let props = dev.get_properties(h).ok()?;
    let (ids, values) = props.as_props_and_values();
    let (_, v) = ids.iter().zip(values).find(|(id, _)| dev.get_property(**id).is_ok_and(|p| p.name().to_bytes() == b"EDID"))?;
    if *v == 0 {
        return None;
    }
    dev.get_property_blob(*v).ok()
}

/// (id, name) from an EDID block: the maker's three letters, the product code and the
/// serial (the number, or the serial text when the number is zero), and the name in its
/// descriptor. `None` when it is not an EDID.
pub fn edid_identity(e: &[u8]) -> Option<(String, String)> {
    if e.len() < 128 || e[..8] != [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00] {
        return None;
    }
    let m = u16::from_be_bytes([e[8], e[9]]);
    let letter = |v: u16| (b'A' + (v & 0x1f) as u8 - 1) as char;
    let maker: String = [letter(m >> 10), letter(m >> 5), letter(m)].iter().collect();
    let product = u16::from_le_bytes([e[10], e[11]]);
    let serial = u32::from_le_bytes([e[12], e[13], e[14], e[15]]);
    // The descriptors: 0xFC the name, 0xFF the serial text.
    let text = |tag: u8| {
        (0..4).map(|i| 54 + i * 18).find_map(|o| {
            let d = &e[o..o + 18];
            (d[0] == 0 && d[1] == 0 && d[3] == tag).then(|| String::from_utf8_lossy(&d[5..18]).split('\n').next().unwrap_or("").trim().to_string())
        })
    };
    let name = text(0xfc).unwrap_or_default();
    let serial = if serial != 0 { serial.to_string() } else { text(0xff).unwrap_or_default() };
    Some((format!("{maker}-{product:04x}-{serial}"), name))
}

/// A propriedade `vrr_capable` do conector (o monitor e o cabo aceitam taxa variável).
fn vrr_capable(dev: &impl smithay::reexports::drm::control::Device, h: connector::Handle) -> bool {
    let Ok(props) = dev.get_properties(h) else { return false };
    let (ids, values) = props.as_props_and_values();
    ids.iter().zip(values).any(|(id, v)| *v != 0 && dev.get_property(*id).is_ok_and(|p| p.name().to_bytes() == b"vrr_capable"))
}

fn connector_name(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// Tela embutida (notebook): fica em segundo plano quando há uma externa.
fn is_internal(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
}

fn mode_string(m: &DrmMode) -> String {
    let (w, h) = m.size();
    format!("{w}x{h}@{}", m.vrefresh())
}

/// Qual monitor usar: o escolhido, senão o externo, senão o primeiro.
fn choose_connector<'a>(list: &'a [Connected], wanted: &str) -> Option<&'a Connected> {
    list.iter()
        .find(|c| !wanted.is_empty() && c.name == wanted)
        .or_else(|| list.iter().find(|c| !is_internal(&c.name)))
        .or_else(|| list.first())
}

/// Qual resolução usar: a escolhida (se o monitor tiver), senão a recomendada.
fn choose_mode(modes: &[DrmMode], wanted: &str) -> Option<DrmMode> {
    if let Some((w, h, hz)) = parse_mode(wanted) {
        let mut same: Vec<&DrmMode> = modes.iter().filter(|m| m.size() == (w as u16, h as u16)).collect();
        same.sort_by_key(|m| (m.vrefresh() as i64 - hz as i64).abs());
        if let Some(m) = same.first() {
            return Some(**m);
        }
    }
    modes.iter().find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED)).or_else(|| modes.first()).copied()
}

/// Conectores com monitor ligado (funciona também sem ser o dono da placa).
fn connected_on(dev: &impl smithay::reexports::drm::control::Device) -> Vec<Connected> {
    let Ok(res) = dev.resource_handles() else { return Vec::new() };
    let mut out = Vec::new();
    for &h in res.connectors() {
        let Ok(info) = dev.get_connector(h, true) else { continue };
        if info.state() != connector::State::Connected || info.modes().is_empty() {
            continue;
        }
        // Controladores (CRTC) que esse conector consegue usar.
        let mut crtcs: Vec<crtc::Handle> = Vec::new();
        for c in info.encoders().iter().filter_map(|e| dev.get_encoder(*e).ok()).flat_map(|e| res.filter_crtcs(e.possible_crtcs())) {
            if !crtcs.contains(&c) {
                crtcs.push(c);
            }
        }
        let mut modes = info.modes().to_vec();
        modes.retain(|m| !m.flags().contains(smithay::reexports::drm::control::ModeFlags::INTERLACE));
        let name = connector_name(&info);
        let (id, model) = edid_of(dev, h).and_then(|e| edid_identity(&e)).unwrap_or_else(|| (name.clone(), String::new()));
        out.push(Connected { handle: h, name, size_mm: info.size().unwrap_or((0, 0)), modes, crtcs, vrr: vrr_capable(dev, h), id, model });
    }
    out
}

/// A maior resolução que todos os monitores têm (para espelhar).
pub fn common_size(lists: &[Vec<(u16, u16)>]) -> Option<(u16, u16)> {
    let first = lists.first()?;
    let mut ok: Vec<(u16, u16)> = first.iter().copied().filter(|s| lists.iter().all(|l| l.contains(s))).collect();
    ok.sort_by_key(|(w, h)| std::cmp::Reverse(*w as u32 * *h as u32));
    ok.first().copied()
}

/// Posição (lógica) dos monitores extras, cada um no lado dele do principal (que fica em
/// 0,0): à direita, à esquerda, acima ou abaixo. Vários do mesmo lado ficam um depois do
/// outro, para fora.
pub fn place_extra(primary: (i32, i32), extras: &[((i32, i32), &str)]) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let (mut right, mut left, mut above, mut below) = (primary.0, 0, 0, primary.1);
    for &((w, h), side) in extras {
        match side {
            "left" => {
                left -= w;
                out.push((left, 0));
            }
            "above" => {
                above -= h;
                out.push((0, above));
            }
            "below" => {
                out.push((0, below));
                below += h;
            }
            _ => {
                out.push((right, 0));
                right += w;
            }
        }
    }
    out
}

/// Um monitor a ligar: conector, controlador, resolução, escala e posição.
struct Plan {
    c: Connected,
    crtc: crtc::Handle,
    mode: DrmMode,
    scale: f64,
    pos: (i32, i32),
}

/// The resolution and scale asked for the monitor `name`. The `mode`/`scale` of the
/// configuration belong to the main monitor it names (`output`): when that one is not
/// connected and another takes its place, the other keeps its own settings (`others`),
/// or its native resolution and the automatic scale. Before, the resolution of the
/// laptop screen (1920x1080) went to a 4K monitor connected alone.
fn wanted_for(cfg: &glove_config::Monitor, name: &str, first: bool) -> (String, f64) {
    if first && (cfg.output.is_empty() || cfg.output == name) {
        return (cfg.mode.clone(), cfg.scale);
    }
    let other = cfg.others.get(name).cloned().unwrap_or_default();
    (other.mode, other.scale)
}

/// The login screen follows the rules of the screen itself: each monitor in its native
/// resolution and with the automatic scale (resolution × size), whatever was copied
/// there when the login screen was installed. Which monitor is the main one, the
/// arrangement and the side stay.
pub fn login_rules(cfg: &glove_config::Monitor) -> glove_config::Monitor {
    let mut m = cfg.clone();
    m.mode.clear();
    m.scale = 0.0;
    // Each monitor's side stays (where it is on the desk); its resolution and scale go.
    m.others.retain(|_, o| !o.side.is_empty());
    for o in m.others.values_mut() {
        o.mode.clear();
        o.scale = 0.0;
    }
    m
}

/// O que ligar com esta configuração: o principal primeiro.
fn plan(list: &[Connected], cfg: &glove_config::Monitor, keep: &[(connector::Handle, crtc::Handle)]) -> (Vec<Plan>, bool) {
    let Some(primary) = choose_connector(list, &cfg.output).cloned() else { return (Vec::new(), false) };
    let mut order = vec![primary.clone()];
    if cfg.arrangement != "single" {
        order.extend(list.iter().filter(|c| c.handle != primary.handle).cloned());
    }
    // Controladores diferentes para cada tela (quem já tem um, fica com ele).
    let mut used: Vec<crtc::Handle> = Vec::new();
    let mut chosen: Vec<(Connected, crtc::Handle)> = Vec::new();
    for c in order {
        let kept = keep.iter().find(|(h, _)| *h == c.handle).map(|(_, k)| *k).filter(|k| c.crtcs.contains(k) && !used.contains(k));
        let Some(crtc) = kept.or_else(|| c.crtcs.iter().copied().find(|k| !used.contains(k) && !keep.iter().any(|(h, kk)| kk == k && *h != c.handle))).or_else(|| c.crtcs.iter().copied().find(|k| !used.contains(k))) else {
            tracing::warn!("{}: sem controlador de vídeo livre", c.name);
            continue;
        };
        used.push(crtc);
        chosen.push((c, crtc));
    }
    if chosen.is_empty() {
        return (Vec::new(), false);
    }
    // Espelhar: a mesma resolução (a maior que todos têm) e a mesma escala.
    if cfg.arrangement == "mirror" && chosen.len() > 1 {
        let sizes: Vec<Vec<(u16, u16)>> = chosen.iter().map(|(c, _)| c.modes.iter().map(|m| m.size()).collect()).collect();
        if let Some((w, h)) = common_size(&sizes) {
            let p = chosen[0].0.clone();
            let pm = choose_mode(&p.modes, &format!("{w}x{h}@0")).unwrap_or(p.modes[0]);
            let scale = if cfg.scale > 0.0 { cfg.scale } else { auto_scale((w as u32, h as u32), p.size_mm) };
            let plans = chosen
                .into_iter()
                .filter_map(|(c, crtc)| {
                    let mode = c.modes.iter().filter(|m| m.size() == (w, h)).max_by_key(|m| m.vrefresh()).copied().or(if c.handle == p.handle { Some(pm) } else { None })?;
                    Some(Plan { c, crtc, mode, scale, pos: (0, 0) })
                })
                .collect();
            return (plans, true);
        }
        tracing::warn!("sem resolução em comum para espelhar: os monitores ficam lado a lado");
    }
    // Estender (ou um só): cada tela com a resolução e a escala dela.
    let mut plans: Vec<Plan> = Vec::new();
    for (i, (c, crtc)) in chosen.into_iter().enumerate() {
        // O principal usa `mode`/`scale`; os outros, o ajuste de cada um (`others`).
        let (wanted, want_scale) = wanted_for(cfg, &c.name, i == 0);
        let Some(mode) = choose_mode(&c.modes, &wanted) else { continue };
        let (pw, ph) = mode.size();
        let scale = if want_scale > 0.0 { want_scale } else { auto_scale((pw as u32, ph as u32), c.size_mm) };
        plans.push(Plan { c, crtc, mode, scale, pos: (0, 0) });
    }
    if let Some(first) = plans.first() {
        let logical = |p: &Plan| ((p.mode.size().0 as f64 / p.scale).round() as i32, (p.mode.size().1 as f64 / p.scale).round() as i32);
        let primary = logical(first);
        let extras: Vec<((i32, i32), &str)> = plans.iter().skip(1).map(|p| (logical(p), cfg.side_of(&p.c.name))).collect();
        let pos = place_extra(primary, &extras);
        for (p, xy) in plans.iter_mut().skip(1).zip(pos) {
            p.pos = xy;
        }
    }
    (plans, false)
}

/// `glove --displays`: mostra o que a sessão escolheria, sem tocar na tela.
pub fn probe(config: &glove_config::Config) -> Result<(), Box<dyn std::error::Error>> {
    let path = udev::primary_gpu("seat0")?.or_else(|| udev::all_gpus("seat0").ok()?.into_iter().next()).ok_or("nenhuma placa de vídeo encontrada")?;
    let file = std::fs::File::open(&path)?;
    let fd = DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file)));
    println!("{}", tr!("Placa de vídeo: {}", path.display()));
    match crate::syncobj::support(&fd) {
        Ok(()) => println!("  {}", tr!("Sincronia explícita: sim")),
        Err(why) => println!("  {}", tr!("Sincronia explícita: não ({})", why)),
    }
    let list = connected_on(&fd);
    for c in &list {
        let pref = choose_mode(&c.modes, "").map(|m| mode_string(&m)).unwrap_or_default();
        let auto = choose_mode(&c.modes, "").map(|m| auto_scale((m.size().0 as u32, m.size().1 as u32), c.size_mm)).unwrap_or(1.0);
        println!("  {}", tr!("{}  {} mm × {} mm  recomendada {}  escala automática {}  ({} resoluções)", describe(&c.name), c.size_mm.0, c.size_mm.1, pref, auto, c.modes.len()));
        println!("    {}", if c.vrr { tr!("Taxa de atualização variável: sim") } else { tr!("Taxa de atualização variável: não") });
    }
    let (plans, mirror) = plan(&list, &config.monitor, &[]);
    if plans.is_empty() {
        println!("{}", tr!("Nenhum monitor conectado."));
    }
    for (i, p) in plans.iter().enumerate() {
        let (w, h) = p.mode.size();
        let papel = if i == 0 { tr!("principal") } else if mirror { tr!("espelho") } else { tr!("extra") };
        println!(
            "{}",
            tr!(
            "A sessão usaria ({}): {} em {} com escala {} (área de {} × {} pontos, em {}, {})",
            papel,
            p.c.name,
            mode_string(&p.mode),
            p.scale,
            (w as f64 / p.scale).round(),
            (h as f64 / p.scale).round(),
            p.pos.0,
            p.pos.1
            )
        );
    }
    Ok(())
}

impl Drm {
    fn connected(&self) -> Vec<Connected> {
        connected_on(&self.drm)
    }

    /// Liga, ajusta ou desliga os monitores conforme a configuração. Os que já
    /// estão ligados só mudam o que for preciso (resolução, escala, posição).
    fn configure(&mut self, state: &mut Glove, dh: &DisplayHandle) {
        let mut list = self.connected();
        self.listed = list.clone();
        self.write_info(state);
        // Tampa fechada com monitor externo: a tela embutida fica de fora.
        if state.lid_closed && list.iter().any(|c| !is_internal(&c.name)) {
            list.retain(|c| !is_internal(&c.name));
        }
        let keep: Vec<(connector::Handle, crtc::Handle)> = self.heads.iter().map(|h| (h.connector, h.crtc)).collect();
        let monitor = if state.greeter { login_rules(&state.config.monitor) } else { state.config.monitor.clone() };
        let (plans, mirror) = plan(&list, &monitor, &keep);
        if plans.is_empty() {
            tracing::warn!("nenhum monitor conectado");
            return;
        }
        self.mirror = mirror;
        state.snapshot_outputs();

        // Desliga os que saíram do plano (ou trocaram de controlador).
        let mut i = 0;
        while i < self.heads.len() {
            let h = &self.heads[i];
            if plans.iter().any(|p| p.c.handle == h.connector && p.crtc == h.crtc) {
                i += 1;
                continue;
            }
            let mut old = self.heads.remove(i);
            let _ = old.compositor.clear();
            state.space.unmap_output(&old.output);
            state.far_desk_forget(&old.output);
            crate::virtual_head::retire(&state.loop_handle, &dh, old.global);
            tracing::info!("monitor {} desligado", old.name);
        }

        let mut ordered: Vec<Head> = Vec::new();
        for p in plans {
            let existing = self.heads.iter().position(|h| h.connector == p.c.handle).map(|i| self.heads.remove(i));
            let head = match existing {
                Some(mut head) => {
                    if head.mode != p.mode {
                        match head.compositor.use_mode(p.mode) {
                            Ok(()) => {
                                head.mode = p.mode;
                                head.output.change_current_state(Some(OutputMode::from(p.mode)), None, None, None);
                                tracing::info!("{}: resolução {}", head.name, mode_string(&p.mode));
                            }
                            Err(e) => tracing::warn!("{}: não consegui usar {}: {e}", head.name, mode_string(&p.mode)),
                        }
                    }
                    if head.output.current_scale().fractional_scale() != p.scale {
                        head.output.change_current_state(None, None, Some(Scale::Fractional(p.scale)), None);
                    }
                    if head.output.current_location() != p.pos.into() {
                        head.output.change_current_state(None, None, None, Some(p.pos.into()));
                    }
                    state.space.map_output(&head.output, p.pos);
                    head.needs_frame = true;
                    head
                }
                None => match self.start_head(&p, state, dh) {
                    Some(h) => h,
                    None => continue,
                },
            };
            ordered.push(head);
        }
        self.heads = ordered;
        state.primary_output = self.heads.first().map(|h| h.output.name());
        state.place_virtual();
        state.rescue_windows();
        state.update_client_scales();
        state.keep_pointer_inside();
        state.dirty = true;
        self.listed = list.clone();
        self.write_info(state);
        let ids: Vec<(String, String)> = list.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
        state.ask_new_monitors(&ids);
    }

    /// Tells the Preferences which monitors there are, the virtual one too.
    pub fn write_info(&self, state: &Glove) {
        write_outputs_info(&self.listed, &self.heads, state.virtual_info(), state.syncobj.is_some());
    }

    /// Liga um monitor novo.
    fn start_head(&mut self, p: &Plan, state: &mut Glove, dh: &DisplayHandle) -> Option<Head> {
        let c = &p.c;
        let output = Output::new(
            c.name.clone(),
            PhysicalProperties { size: (c.size_mm.0 as i32, c.size_mm.1 as i32).into(), subpixel: Subpixel::Unknown, make: "Glove".into(), model: c.name.clone() },
        );
        let global = output.create_global::<Glove>(dh);
        let omode = OutputMode::from(p.mode);
        output.change_current_state(Some(omode), Some(Transform::Normal), Some(Scale::Fractional(p.scale)), Some(p.pos.into()));
        output.set_preferred(omode);

        let compositor = match self.new_compositor(p.crtc, p.mode, c.handle, &output) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("{}: não consegui ligar a tela: {e}", c.name);
                crate::virtual_head::retire(&state.loop_handle, &dh, global);
                return None;
            }
        };
        state.space.map_output(&output, p.pos);
        tracing::info!("monitor {} em {} (escala {}, posição {},{})", c.name, mode_string(&p.mode), p.scale, p.pos.0, p.pos.1);
        let vrr = compositor.vrr_supported(c.handle).unwrap_or(smithay::backend::drm::VrrSupport::NotSupported);
        match vrr {
            smithay::backend::drm::VrrSupport::Supported => tracing::info!("{}: taxa de atualização variável disponível (em jogos e vídeos em tela cheia, se ligada nas Preferências)", c.name),
            smithay::backend::drm::VrrSupport::RequiresModeset => tracing::info!("{}: taxa variável só refazendo o modo da tela (a tela piscaria): não usada", c.name),
            smithay::backend::drm::VrrSupport::NotSupported => tracing::info!("{}: sem taxa de atualização variável", c.name),
        }
        Some(Head { compositor, connector: c.handle, crtc: p.crtc, name: c.name.clone(), mode: p.mode, output, global, pending: None, needs_frame: true, cursor_plane: scanout_flags(&self.drm).0, direct: scanout_flags(&self.drm).1, direct_app: None, direct_why: None, vrr, vrr_on: false, refusals: 0, last_refusal: None, rebuilt: None, idle: None })
    }

    /// The part of a screen that talks to the GPU: a surface on `crtc` (its first frame
    /// sets the mode in full) and the compositor that puts frames on it.
    fn new_compositor(&mut self, crtc: crtc::Handle, mode: DrmMode, connector: connector::Handle, output: &Output) -> Result<GbmDrmCompositor, String> {
        let surface = self.drm.create_surface(crtc, mode, &[connector]).map_err(|e| e.to_string())?;
        let allocator = GbmAllocator::new(self.gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
        let exporter = GbmFramebufferExporter::new(self.gbm.clone(), None);
        let formats = self.renderer.egl_context().dmabuf_render_formats().clone();
        DrmCompositor::new(output, surface, None, allocator, exporter, [Fourcc::Xrgb8888, Fourcc::Argb8888], formats, self.cursor_size.into(), Some(self.gbm.clone()))
            .map_err(|e| e.to_string())
    }

    /// Sets screen `i` up from scratch, keeping its output (the apps and the windows on it
    /// notice nothing but a blink): what logging out and in again did when the GPU kept
    /// refusing its frames. When it cannot be set up again it is left out, and its output
    /// and global come back to be taken off the desk.
    fn rebuild_head(&mut self, i: usize) -> Result<(), (Output, GlobalId)> {
        let head = self.heads.remove(i);
        // The old surface goes first: it holds the planes of the controller (and turns it off).
        drop(head.compositor);
        match self.new_compositor(head.crtc, head.mode, head.connector, &head.output) {
            Ok(compositor) => {
                tracing::warn!("{}: tela ligada de novo do zero depois de {} recusas", head.name, head.refusals);
                let now = Instant::now();
                self.heads.insert(i, Head { compositor, pending: None, needs_frame: true, last_refusal: Some(now), rebuilt: Some(now), ..head });
                Ok(())
            }
            Err(e) => {
                tracing::warn!("{}: não consegui ligar a tela de novo: {e}", head.name);
                Err((head.output, head.global))
            }
        }
    }

    pub fn output(&self) -> Option<&Output> {
        self.heads.first().map(|h| &h.output)
    }

    /// Reaplica velocidade, toque para clicar etc. (as Preferências mudaram).
    pub fn apply_input_config(&mut self, config: &glove_config::Config) {
        for d in &mut self.devices {
            configure_device(d, config);
        }
    }
}

/// Onde o monitor fica na mesa e o tamanho lógico dele.
fn output_rect(o: &Output) -> (i32, i32, i32, i32) {
    let loc = o.current_location();
    let scale = o.current_scale().fractional_scale();
    let s = o.current_mode().map(|m| m.size).unwrap_or_default();
    (loc.x, loc.y, (s.w as f64 / scale).round() as i32, (s.h as f64 / scale).round() as i32)
}

/// Avisa as Preferências sobre os monitores e resoluções disponíveis.
fn write_outputs_info(list: &[Connected], heads: &[Head], extra: Option<OutputInfo>, explicit_sync: bool) {
    let outputs = list
        .iter()
        .map(|c| {
            let head = heads.iter().find(|h| h.connector == c.handle);
            let active = head.is_some();
            let mut modes: Vec<String> = Vec::new();
            for m in &c.modes {
                let s = mode_string(m);
                if !modes.contains(&s) {
                    modes.push(s);
                }
            }
            let preferred = choose_mode(&c.modes, "").map(|m| mode_string(&m)).unwrap_or_default();
            let auto = choose_mode(&c.modes, "").map(|m| auto_scale((m.size().0 as u32, m.size().1 as u32), c.size_mm)).unwrap_or(1.0);
            OutputInfo {
                name: c.name.clone(),
                id: c.id.clone(),
                model: c.model.clone(),
                description: describe(&c.name),
                size_mm: c.size_mm,
                active,
                primary: heads.first().is_some_and(|h| h.connector == c.handle),
                current: head.map(|h| mode_string(&h.mode)).unwrap_or_default(),
                preferred,
                modes,
                scale: head.map(|h| h.output.current_scale().fractional_scale()).unwrap_or(auto),
                auto_scale: auto,
                rect: head.map(|h| output_rect(&h.output)).unwrap_or_default(),
                vrr: c.vrr,
            }
        })
        .chain(extra)
        .collect();
    OutputsInfo { nested: false, outputs, explicit_sync }.save();
}

fn describe(name: &str) -> String {
    let kind = if is_internal(name) {
        tr!("Tela embutida")
    } else if name.starts_with("HDMI") {
        tr!("Monitor HDMI")
    } else if name.starts_with("DP") {
        tr!("Monitor DisplayPort")
    } else if name.starts_with("DVI") {
        tr!("Monitor DVI")
    } else if name.starts_with("VGA") {
        tr!("Monitor VGA")
    } else {
        tr!("Monitor|tela")
    };
    format!("{kind} ({name})")
}

/// Preferências de mouse e touchpad num aparelho do libinput.
fn configure_device(d: &mut libinput::Device, config: &glove_config::Config) {
    let touchpad = d.config_tap_finger_count() > 0;
    if touchpad {
        let t = &config.touchpad;
        let _ = d.config_tap_set_enabled(t.tap_to_click);
        let _ = d.config_tap_set_drag_enabled(t.tap_drag);
        if d.config_accel_is_available() {
            let _ = d.config_accel_set_speed(t.speed.clamp(-1.0, 1.0));
        }
        if d.config_scroll_has_natural_scroll() {
            let _ = d.config_scroll_set_natural_scroll_enabled(t.natural_scroll);
        }
        if d.config_dwt_is_available() {
            let _ = d.config_dwt_set_enabled(t.disable_while_typing);
        }
        let method = if t.two_finger_right_click { ClickMethod::Clickfinger } else { ClickMethod::ButtonAreas };
        if d.config_click_methods().contains(&method) {
            let _ = d.config_click_set_method(method);
        }
    } else {
        let p = &config.pointer;
        if d.config_accel_is_available() {
            let _ = d.config_accel_set_speed(p.speed.clamp(-1.0, 1.0));
            let profile = if p.acceleration { AccelProfile::Adaptive } else { AccelProfile::Flat };
            if d.config_accel_profiles().contains(&profile) {
                let _ = d.config_accel_set_profile(profile);
            }
        }
        if d.config_scroll_has_natural_scroll() {
            let _ = d.config_scroll_set_natural_scroll_enabled(p.natural_scroll);
        }
    }
    if d.config_left_handed_is_available() {
        let _ = d.config_left_handed_set(config.pointer.left_handed);
    }
}

/// Espera a sessão ficar ativa (algumas telas de login entregam antes de ativar).
/// O estado só muda processando os avisos do libseat, por isso o laço próprio.
fn wait_active(
    session: &LibSeatSession,
    notifier: smithay::backend::session::libseat::LibSeatSessionNotifier,
) -> Result<smithay::backend::session::libseat::LibSeatSessionNotifier, Box<dyn std::error::Error>> {
    use smithay::reexports::calloop::Dispatcher;
    if session.is_active() {
        return Ok(notifier);
    }
    tracing::info!("esperando a sessão ficar ativa");
    let mut waiting: EventLoop<()> = EventLoop::try_new()?;
    let dispatcher = Dispatcher::new(notifier, |_, _, _: &mut ()| {});
    let token = waiting.handle().register_dispatcher(dispatcher.clone())?;
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !session.is_active() && std::time::Instant::now() < deadline {
        waiting.dispatch(Some(Duration::from_millis(100)), &mut ())?;
    }
    waiting.handle().remove(token);
    drop(waiting);
    if !session.is_active() {
        return Err("a sessão não ficou ativa em 10 s (outro programa está com a tela?)".into());
    }
    Ok(dispatcher.into_source_inner())
}

/// What to say when the card gives no control of the screen. The NVIDIA driver loaded
/// without modeset is the usual case (Debian's default, and FreeBSD's): it says how to
/// turn it on.
fn no_screen_control(err: &str) -> String {
    nvidia_without_modeset(nvidia_modeset().as_deref())
        .map(|hint| format!("{err}\n\n{hint}"))
        .unwrap_or_else(|| err.to_string())
}

/// The modeset parameter of the loaded nvidia-drm, "Y" or "N"; None when it is not loaded.
#[cfg(target_os = "linux")]
fn nvidia_modeset() -> Option<String> {
    std::fs::read_to_string("/sys/module/nvidia_drm/parameters/modeset").ok()
}

/// The modeset parameter of the loaded nvidia-drm (the `hw.nvidiadrm.modeset` sysctl),
/// "Y" or "N"; None when it is not loaded.
#[cfg(target_os = "freebsd")]
fn nvidia_modeset() -> Option<String> {
    let mut v: libc::c_int = 0;
    let mut len = std::mem::size_of::<libc::c_int>();
    // SAFETY: an int-sized buffer, with its size.
    let r = unsafe { libc::sysctlbyname(c"hw.nvidiadrm.modeset".as_ptr(), (&mut v as *mut libc::c_int).cast(), &mut len, std::ptr::null(), 0) };
    (r == 0).then(|| if v != 0 { "Y" } else { "N" }.to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn nvidia_modeset() -> Option<String> {
    None
}

/// How to turn modeset on, on this system.
#[cfg(not(target_os = "freebsd"))]
const MODESET_HINT: &str = "O driver da NVIDIA está carregado sem o controle da tela (modeset), que o Glove precisa.\nPara ligar, num console de texto (Ctrl+Alt+F3), entre e rode:\n\nprintf 'options nvidia-drm modeset=1 fbdev=1\\noptions nvidia-current-drm modeset=1 fbdev=1\\n' | sudo tee /etc/modprobe.d/glove-nvidia.conf\nsudo apt install libnvidia-allocator1 libegl-nvidia0 libnvidia-egl-gbm1 libnvidia-egl-wayland1\nsudo update-initramfs -u\nsudo reboot";
#[cfg(target_os = "freebsd")]
const MODESET_HINT: &str = "O driver da NVIDIA está carregado sem o controle da tela (modeset), que o Glove precisa.\nPara ligar, num console de texto (Ctrl+Alt+F3), entre como root e rode:\n\nsysrc -f /boot/loader.conf hw.nvidiadrm.modeset=1\nsysrc kld_list+=nvidia-drm\nreboot";

/// The hint for the NVIDIA driver without modeset (`modeset` is the parameter of nvidia_drm,
/// "N" when off; None when the driver is not loaded).
fn nvidia_without_modeset(modeset: Option<&str>) -> Option<&'static str> {
    (modeset?.trim() == "N").then_some(MODESET_HINT)
}

/// Where the GBM backend of the NVIDIA driver lives (Debian, Fedora, Arch; FreeBSD).
const NVIDIA_GBM_BACKENDS: [&str; 5] = [
    "/usr/lib/x86_64-linux-gnu/gbm/nvidia-drm_gbm.so",
    "/usr/lib/aarch64-linux-gnu/gbm/nvidia-drm_gbm.so",
    "/usr/lib64/gbm/nvidia-drm_gbm.so",
    "/usr/lib/gbm/nvidia-drm_gbm.so",
    "/usr/local/lib/gbm/nvidia-drm_gbm.so",
];

/// How to install the GBM backend, on this system.
#[cfg(not(target_os = "freebsd"))]
const GBM_HINT: &str = "O driver da NVIDIA está sem a peça que liga o GBM à placa (nvidia-drm_gbm.so): a tela vai ser desenhada pelo processador. Para resolver, num console de texto (Ctrl+Alt+F3): sudo apt install libnvidia-allocator1 libegl-nvidia0 libnvidia-egl-gbm1 libnvidia-egl-wayland1 && sudo reboot";
#[cfg(target_os = "freebsd")]
const GBM_HINT: &str = "O driver da NVIDIA está sem a peça que liga o GBM à placa (nvidia-drm_gbm.so): a tela vai ser desenhada pelo processador. Para resolver, num console de texto (Ctrl+Alt+F3), como root: pkg install nvidia-driver-580 nvidia-drm-kmod-580 egl-wayland && reboot";

/// The hint for the NVIDIA driver without its GBM backend: GBM falls back to Mesa and the
/// screen is drawn by the processor (llvmpipe), slow and fragile at high resolutions.
fn nvidia_without_gbm(nvidia_loaded: bool, backend_exists: bool) -> Option<&'static str> {
    (nvidia_loaded && !backend_exists).then_some(GBM_HINT)
}

pub fn init(event_loop: &mut EventLoop<CalloopData>, state: &mut Glove, dh: &DisplayHandle) -> Result<Box<Drm>, Box<dyn std::error::Error>> {
    let (mut session, notifier) = LibSeatSession::new().map_err(|e| format!("sem sessão (entre pela tela de login ou por um console de texto): {e}"))?;
    let seat = session.seat();
    let notifier = wait_active(&session, notifier)?;

    let path = udev::primary_gpu(&seat)?
        .or_else(|| udev::all_gpus(&seat).ok()?.into_iter().next())
        .ok_or("nenhuma placa de vídeo encontrada")?;
    tracing::info!("placa de vídeo: {}", path.display());
    // A tela de login pode levar um instante para soltar a placa: tenta por até 3 s.
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let fd = loop {
        match session.open(&path, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK) {
            Ok(fd) => break fd,
            Err(e) if std::time::Instant::now() < deadline => {
                tracing::debug!("placa ainda ocupada: {e}");
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(format!("não consegui abrir {}: {e}", path.display()).into()),
        }
    };
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm, drm_notifier) = DrmDevice::new(fd.clone(), true).map_err(|e| no_screen_control(&e.to_string()))?;
    if let Some(hint) = nvidia_without_gbm(nvidia_modeset().is_some(), NVIDIA_GBM_BACKENDS.iter().any(|p| std::path::Path::new(p).exists())) {
        tracing::warn!("{hint}");
    }
    let gbm = GbmDevice::new(fd.clone())?;
    // SAFETY: o display EGL guarda uma cópia do GBM, que vive junto com ele.
    let egl = unsafe { EGLDisplay::new(gbm.clone())? };
    let context = EGLContext::new(&egl)?;
    // SAFETY: contexto recém-criado, usado só por este renderizador.
    let renderer = unsafe { GlesRenderer::new(context)? };
    crate::dmabuf::init(state, dh, &renderer, Some(&path));
    crate::syncobj::init(state, dh, &fd);

    let cursor_size = {
        use smithay::reexports::drm::{Device as _, DriverCapability};
        let w = drm.get_driver_capability(DriverCapability::CursorWidth).unwrap_or(64) as u32;
        let h = drm.get_driver_capability(DriverCapability::CursorHeight).unwrap_or(64) as u32;
        (w.clamp(32, 512), h.clamp(32, 512))
    };

    let mut backend = Box::new(Drm { session: session.clone(), drm, gbm, renderer, heads: Vec::new(), listed: Vec::new(), mirror: false, active: true, devices: Vec::new(), cursor_size, blanked: false, retry: false, idle_frame: None });
    backend.configure(state, dh);
    if backend.heads.is_empty() {
        return Err("nenhum monitor pôde ser ligado".into());
    }
    // Once the GPU is drawing, every monitor is checked again: the size of the screen
    // (EDID) may come late at boot, and the resolution and the automatic scale depend on
    // it. The opening panel of the session waits for this check.
    state.display_checked = false;
    let _ = state.loop_handle.insert_source(Timer::from_duration(DISPLAY_CHECK), |_, _, data| {
        display_check(data);
        TimeoutAction::Drop
    });

    // O ponteiro começa no meio da tela.
    let (w, h) = state.output_size();
    state.pointer_pos = (w as f64 / 2.0, h as f64 / 2.0).into();

    let handle = event_loop.handle();

    // Vblank: o quadro foi para a tela; desenha o próximo se algo mudou.
    handle.insert_source(drm_notifier, |event, meta, data| {
        let Backend::Drm(drm) = &mut data.backend else { return };
        match event {
            DrmEvent::VBlank(crtc) => {
                if let Some(head) = drm.heads.iter_mut().find(|h| h.crtc == crtc) {
                    match head.compositor.frame_submitted() {
                        // The apps in this frame hear when it reached the screen: the vblank's
                        // time and sequence (or now, without a monotonic time from the driver).
                        Ok(Some(Some(mut feedback))) => {
                            let (time, seq) = match meta.as_ref() {
                                Some(m) => (
                                    match m.time {
                                        smithay::backend::drm::DrmEventTime::Monotonic(d) if !d.is_zero() => d,
                                        _ => Duration::from(crate::frametime::now()),
                                    },
                                    m.sequence as u64,
                                ),
                                None => (Duration::from(crate::frametime::now()), 0),
                            };
                            use smithay::reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind;
                            let refresh = smithay::wayland::presentation::Refresh::fixed(frame_time(&head.mode));
                            feedback.presented::<_, smithay::utils::Monotonic>(time, refresh, seq, Kind::Vsync | Kind::HwClock | Kind::HwCompletion);
                        }
                        Ok(_) => {}
                        Err(e) => tracing::warn!("vblank: {e}"),
                    }
                    head.pending = None;
                }
                if data.state.dirty || drm.heads.iter().any(|h| h.needs_frame) {
                    render_drm(data);
                }
            }
            DrmEvent::Error(e) => tracing::warn!("erro do DRM: {e}"),
        }
    })?;

    // Rede de segurança: se um vblank se perder (suspensão, driver), a tela não congela.
    handle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, data| {
        if let Backend::Drm(drm) = &mut data.backend {
            if drm.active {
                // Só quando o quadro espera de fato há 1 s: o flip normal leva ~16 ms, e
                // liberar uma tela ocupada joga fora o quadro em curso (tranco ao arrastar).
                for h in drm.heads.iter_mut().filter(|h| h.pending.is_some_and(|t| t.elapsed() >= Duration::from_secs(1))) {
                    tracing::warn!("{}: sem vblank há mais de 1 s; liberando a tela", h.name);
                    h.pending = None;
                    let _ = h.compositor.reset_state();
                    data.state.dirty = true;
                }
            }
        }
        TimeoutAction::ToDuration(Duration::from_secs(1))
    })?;

    // Teclado, mouse e touchpad.
    let mut li = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    li.udev_assign_seat(&seat).map_err(|_| "libinput: não consegui usar o assento")?;
    let input = LibinputInputBackend::new(li.clone());
    handle.insert_source(input, |mut event, _, data| {
        if let Backend::Drm(drm) = &mut data.backend {
            match &mut event {
                InputEvent::DeviceAdded { device } => {
                    configure_device(device, &data.state.config);
                    tracing::info!("aparelho de entrada: {}", device.name());
                    drm.devices.push(device.clone());
                }
                InputEvent::DeviceRemoved { device } => drm.devices.retain(|d| d != device),
                _ => {}
            }
        }
        data.state.process_input_event(event);
        // The lock keys changed: the lights of every keyboard follow.
        if let Some(l) = data.state.extras.leds_pending.take() {
            if let Backend::Drm(drm) = &mut data.backend {
                let mut leds = libinput::Led::empty();
                leds.set(libinput::Led::CAPSLOCK, l.caps.unwrap_or(false));
                leds.set(libinput::Led::NUMLOCK, l.num.unwrap_or(false));
                leds.set(libinput::Led::SCROLLLOCK, l.scroll.unwrap_or(false));
                for d in &mut drm.devices {
                    if d.has_capability(libinput::DeviceCapability::Keyboard) {
                        d.led_update(leds);
                    }
                }
            }
        }
        // A tampa abriu ou fechou com monitor externo: reorganiza as telas.
        if std::mem::take(&mut data.state.reconfigure_outputs) {
            let dh = data.display_handle.clone();
            if let Backend::Drm(drm) = &mut data.backend {
                drm.configure(&mut data.state, &dh);
            }
        }
    })?;

    // Troca de console (Ctrl+Alt+F1…) e volta: larga e retoma a placa e a entrada.
    handle.insert_source(notifier, move |event, _, data| {
        let Backend::Drm(drm) = &mut data.backend else { return };
        match event {
            SessionEvent::PauseSession => {
                tracing::info!("sessão em segundo plano");
                li.suspend();
                drm.drm.pause();
                drm.active = false;
                data.state.release_all_keys();
            }
            SessionEvent::ActivateSession => {
                tracing::info!("sessão de volta");
                if li.resume().is_err() {
                    tracing::warn!("libinput não voltou");
                }
                if let Err(e) = drm.drm.activate(false) {
                    tracing::warn!("placa de vídeo não voltou: {e}");
                }
                drm.active = true;
                for h in &mut drm.heads {
                    h.pending = None;
                    h.needs_frame = true;
                    let _ = h.compositor.reset_state();
                }
                data.state.dirty = true;
                render_drm(data);
            }
        }
    })?;

    // Monitor ligado ou desligado do cabo.
    let udev = UdevBackend::new(&seat)?;
    handle.insert_source(udev, |event, _, data| {
        if let UdevEvent::Changed { .. } = event {
            let dh = data.display_handle.clone();
            if let Backend::Drm(drm) = &mut data.backend {
                // Monitores que saíram do cabo: tira da mesa (as janelas voltam ao principal).
                data.state.snapshot_outputs();
                let list = drm.connected();
                let mut i = 0;
                while i < drm.heads.len() {
                    if list.iter().any(|c| c.handle == drm.heads[i].connector) {
                        i += 1;
                        continue;
                    }
                    let old = drm.heads.remove(i);
                    data.state.space.unmap_output(&old.output);
                    data.state.far_desk_forget(&old.output);
                    crate::virtual_head::retire(&data.state.loop_handle, &dh, old.global);
                    tracing::info!("monitor {} saiu", old.name);
                }
                drm.configure(&mut data.state, &dh);
                // O monitor externo saiu com a tampa fechada: vale como fechar a tampa sem
                // ele (apaga a tela e bloqueia), em vez de religar a tela embutida fechada.
                if lid_alone(data.state.lid_closed, data.state.idle.screen_off, list.iter().map(|c| c.name.as_str())) {
                    tracing::info!("tampa fechada e sem monitor externo");
                    data.state.lid_alone();
                }
            }
            render_drm(data);
        }
    })?;

    Ok(backend)
}

/// Tampa fechada, tela ainda acesa e nenhum monitor externo no cabo.
fn lid_alone<'a>(lid_closed: bool, screen_off: bool, mut connected: impl Iterator<Item = &'a str>) -> bool {
    lid_closed && !screen_off && !connected.any(|n| !is_internal(n))
}

/// How long after the first frame the monitors are checked again.
const DISPLAY_CHECK: Duration = Duration::from_millis(400);

/// The check of the monitors after the GPU starts drawing: each in its native resolution
/// (unless the user chose another) with the automatic scale (unless the user chose one).
fn display_check(data: &mut CalloopData) {
    let dh = data.display_handle.clone();
    if let Backend::Drm(drm) = &mut data.backend {
        let before: Vec<(String, (u16, u16), f64)> = drm.heads.iter().map(|h| (h.name.clone(), h.mode.size(), h.output.current_scale().fractional_scale())).collect();
        drm.configure(&mut data.state, &dh);
        let after: Vec<(String, (u16, u16), f64)> = drm.heads.iter().map(|h| (h.name.clone(), h.mode.size(), h.output.current_scale().fractional_scale())).collect();
        if before != after {
            tracing::info!("monitores conferidos e ajustados: {before:?} -> {after:?}");
        } else {
            tracing::info!("monitores conferidos: {after:?}");
        }
    }
    data.state.display_checked = true;
    // The splash still shows: the wallpapers for the monitors as they are now.
    if data.state.startup_covering() {
        data.state.prefetch_wallpapers();
    }
    data.state.dirty = true;
}

/// As Preferências mudaram: monitor, mouse e touchpad.
pub fn config_changed(data: &mut CalloopData) {
    let dh = data.display_handle.clone();
    if let Backend::Drm(drm) = &mut data.backend {
        drm.apply_input_config(&data.state.config);
        drm.configure(&mut data.state, &dh);
    }
}

/// What to do about the monitors connected now, by their (id, connector): `Seen` the ones
/// to note without asking, `Ask` the one to ask about.
#[derive(Debug, PartialEq)]
pub enum NewMonitors {
    Nothing,
    /// Noted as seen, no question: the first session that keeps the list, or a monitor
    /// connected alone (there is nothing to place it next to).
    Seen(Vec<String>),
    /// This connector (a monitor never seen) is asked about.
    Ask(String),
}

pub fn new_monitors(seen: &[String], asked: &[String], connected: &[(String, String)]) -> NewMonitors {
    let unseen: Vec<&(String, String)> = connected.iter().filter(|(id, _)| !seen.contains(id)).collect();
    if unseen.is_empty() {
        return NewMonitors::Nothing;
    }
    if seen.is_empty() || connected.len() < 2 {
        return NewMonitors::Seen(unseen.iter().map(|(id, _)| id.clone()).collect());
    }
    match unseen.iter().find(|(id, _)| !asked.contains(id)) {
        Some((_, name)) => NewMonitors::Ask(name.clone()),
        None => NewMonitors::Nothing,
    }
}

impl Glove {
    /// A monitor never seen, connected next to others: the question of where it goes
    /// (`glove-prefs --new-monitor`), in a window of its own. Not on the login screen.
    pub fn ask_new_monitors(&mut self, connected: &[(String, String)]) {
        if self.greeter {
            return;
        }
        let asked: Vec<String> = self.asked_monitors.clone();
        match new_monitors(&self.config.monitor.seen, &asked, connected) {
            NewMonitors::Nothing => {}
            NewMonitors::Seen(ids) => {
                self.config.monitor.seen.extend(ids);
                let _ = self.config.save();
            }
            NewMonitors::Ask(name) => {
                if let Some((id, _)) = connected.iter().find(|(_, n)| *n == name) {
                    self.asked_monitors.push(id.clone());
                }
                tracing::info!("monitor novo ({name}): perguntando onde ele fica");
                self.spawn(&format!("glove-prefs --new-monitor {name}"));
            }
        }
    }
}

/// Desenha um quadro em cada tela livre (sem quadro esperando o vblank) que precise.
pub fn render_drm(data: &mut CalloopData) {
    let CalloopData { state, backend, display_handle: data_dh, .. } = data;
    let Backend::Drm(drm) = backend else { return };
    if !drm.active || drm.heads.is_empty() {
        return;
    }
    // Parado: desliga as telas (DPMS). O próximo quadro de verdade as liga de novo.
    if state.idle.screen_off {
        if !drm.blanked {
            for h in &mut drm.heads {
                if let Err(e) = h.compositor.clear() {
                    tracing::warn!("apagar a tela {}: {e}", h.name);
                }
                h.pending = None;
                h.needs_frame = false;
            }
            drm.blanked = true;
        }
        if state.dirty {
            crate::virtual_head::arm(state);
        }
        state.dirty = false;
        return;
    }
    // Every screen still waits for its vblank: no frame can go out before it, and the vblank
    // renders when something changed (`dirty` stays set for it). Preparing now was thrown
    // away: a fast mouse or apps drawing prepared everything many times per frame.
    if state.dirty && !drm.blanked && drm.heads.iter().all(|h| h.pending.is_some()) {
        return;
    }
    if state.dirty || drm.blanked {
        drm.blanked = false;
        state.dirty = false;
        crate::virtual_head::arm(state);
        let t0 = std::time::Instant::now();
        state.prepare_chrome();
        state.prepare_cursor();
        if crate::prof::on() {
            crate::prof::prep(t0.elapsed());
        }
        for h in &mut drm.heads {
            h.needs_frame = true;
        }
    }
    let mirror = drm.mirror;
    let Drm { heads, renderer, .. } = &mut **drm;
    let mut refused = false;
    let mut rebuild = Vec::new();
    let mut idle_main: Option<(Output, Duration)> = None;
    let mut main_presented = false;
    for (i, head) in heads.iter_mut().enumerate() {
        if head.pending.is_some() || !head.needs_frame {
            continue;
        }
        head.needs_frame = false;
        // O principal (e os espelhos) mostram a mesa inteira; os extras, a parte deles.
        let t1 = std::time::Instant::now();
        let mut elements = if state.far_desk() {
            // The desk is in another computer: here it leaves.
            #[cfg(target_os = "linux")]
            let left = state.far_leave_elements(renderer, &head.output, i == 0 || mirror);
            #[cfg(not(target_os = "linux"))]
            let left = Vec::new();
            left
        } else if i == 0 || mirror {
            state.build_elements(renderer, true)
        } else {
            let geo = state.space.output_geometry(&head.output).unwrap_or_default();
            state.build_extra_elements(renderer, geo, head.output.current_scale().fractional_scale(), true)
        };
        #[cfg(target_os = "linux")]
        if !state.far_desk()
            && let Some(e) = state.far_back_elements(renderer, &head.output, i == 0 || mirror)
        {
            elements = e;
        }
        if let Some(g) = drop_empty(&mut elements, head.output.current_scale().fractional_scale()) {
            static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
                tracing::warn!("{}: peça sem tamanho deixada fora do quadro ({},{} {}x{})", head.name, g.loc.x, g.loc.y, g.size.w, g.size.h);
            }
        }
        // After refused frames, whole frames for a while (see `whole_frames`).
        if whole_frames(head.refusals, head.last_refusal.map(|t| t.elapsed())) {
            head.compositor.reset_buffers();
        }
        let t2 = std::time::Instant::now();
        // Variable refresh: on only while a fullscreen game or video is on this screen.
        if head.vrr == smithay::backend::drm::VrrSupport::Supported {
            let app = state.wants_vrr(&head.output);
            if app.is_some() != head.vrr_on {
                match head.compositor.use_vrr(app.is_some()) {
                    Ok(()) => {
                        head.vrr_on = app.is_some();
                        match &app {
                            Some(a) => tracing::info!("{}: taxa variável ligada ({a})", head.name),
                            None => tracing::info!("{}: taxa variável desligada", head.name),
                        }
                    }
                    Err(e) => {
                        tracing::warn!("{}: a taxa variável não ligou ({e}); fica desligada nesta tela", head.name);
                        head.vrr = smithay::backend::drm::VrrSupport::NotSupported;
                    }
                }
            }
        }
        state.note_tearing(&head.output);
        let (flags, go) = crate::scanout::decide(head.cursor_plane, head.direct, state.direct_candidate(&head.output));
        let rendered = head.compositor.render_frame(renderer, &elements, [0.0, 0.0, 0.0, 1.0], flags);
        let glove_time = t1.elapsed();
        if crate::prof::on() {
            crate::prof::build(t2 - t1);
            crate::prof::render(t2.elapsed());
        }
        let mut presented = false;
        match rendered {
            Ok(r) => {
                let shown = match go {
                    Ok(app) if matches!(r.primary_element, PrimaryPlaneElement::Element(_)) => Ok(app),
                    Ok(_) => Err("o buffer não serve para a tela".to_string()),
                    Err(why) => Err(why),
                };
                if let Some(line) = crate::scanout::transition(&head.name, head.direct_app.as_deref(), &shown) {
                    tracing::info!("{line}");
                }
                if let Some(line) = crate::scanout::why_composed(&head.name, &mut head.direct_why, &shown) {
                    tracing::info!("{line}");
                }
                let direct = shown.is_ok();
                head.direct_app = shown.ok();
                if !r.is_empty {
                    state.partida_screen_frame(&head.output, direct, glove_time);
                }
                // Without a fence for the screen (the NVIDIA driver before 560.35.3: smithay
                // leaves IN_FENCE_FD out, the commit fails with it), the frame would go to the
                // screen while the GPU still draws it, and the screen flashes torn: wait for it
                // here, as smithay's own DrmOutput does. With a fence (Intel, AMD) nothing waits.
                if !r.is_empty && r.needs_sync() {
                    if let PrimaryPlaneElement::Swapchain(e) = &r.primary_element {
                        let _ = e.sync.wait();
                    }
                }
                if !r.is_empty {
                    let feedback = if i == 0 || !mirror { Some(state.take_presentation_feedback(&head.output, &r.states)) } else { None };
                    match head.compositor.queue_frame(feedback) {
                        Ok(()) => {
                            presented = true;
                            head.pending = Some(Instant::now());
                            if head.refusals > 0 && head.last_refusal.is_none_or(|t| t.elapsed() >= CALM) {
                                tracing::info!("{}: quadros entregues de novo, depois de {} recusados", head.name, head.refusals);
                                head.refusals = 0;
                            }
                        }
                        Err(e) => {
                            // A refusal long after the last one starts a new trouble.
                            if head.last_refusal.is_some_and(|t| t.elapsed() >= CALM) {
                                head.refusals = 0;
                            }
                            head.refusals += 1;
                            head.last_refusal = Some(Instant::now());
                            // Logged the first time and then now and again (a GPU that keeps
                            // refusing wrote thousands of lines a minute).
                            if head.refusals.is_power_of_two() {
                                tracing::warn!("{}: entrega do quadro ({}ª recusa): {e}", head.name, head.refusals);
                            }
                            // The GPU refused how the planes were arranged: the next frame
                            // shows less straight from the apps' buffers, and comes now.
                            // (Steps away from what this frame tried: the window, then the pointer.)
                            if flags.contains(FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT) {
                                head.direct = crate::scanout::Direct::Off;
                                head.direct_app = None;
                                tracing::warn!("{}: sem scanout direto (a placa recusou)", head.name);
                            } else if head.cursor_plane {
                                head.cursor_plane = false;
                                tracing::warn!("{}: o ponteiro também composto (a placa recusou)", head.name);
                            }
                            // Refused again: the buffers are made again, then the screen state
                            // is forgotten, and at last the screen is set up from scratch.
                            match recovery(head.refusals, head.rebuilt.map(|t| t.elapsed())) {
                                Recovery::Retry => {}
                                Recovery::NewBuffers => head.compositor.reset_buffers(),
                                Recovery::ResetState => {
                                    head.compositor.reset_buffers();
                                    if let Err(e) = head.compositor.reset_state() {
                                        tracing::warn!("{}: reiniciar a tela: {e}", head.name);
                                    }
                                }
                                Recovery::Rebuild => rebuild.push(i),
                            }
                            head.needs_frame = true;
                            refused = true;
                        }
                    }
                }
            }
            Err(e) => tracing::warn!("{}: desenho: {e}", head.name),
        }
        if i == 0 {
            let output = head.output.clone();
            if presented {
                main_presented = true;
                render::after_frame(state, renderer, &output);
            } else {
                // Nothing went to the screen (no vblank comes): told one refresh later.
                idle_main = Some((output, frame_time(&head.mode)));
            }
        } else if !mirror {
            // An extra screen (not a mirror): the windows on it are told at its own rhythm.
            let output = head.output.clone();
            if presented {
                if let Some(t) = head.idle.take() {
                    state.loop_handle.remove(t);
                }
                render::frames_on(state, &output);
            } else if head.idle.is_none() {
                head.idle = state
                    .loop_handle
                    .insert_source(Timer::from_duration(frame_time(&head.mode)), move |_, _, data| {
                        let CalloopData { state, backend, .. } = data;
                        if let Backend::Drm(drm) = backend {
                            if let Some(h) = drm.heads.iter_mut().find(|h| h.output == output) {
                                h.idle = None;
                            }
                            if drm.active {
                                render::frames_on(state, &output);
                            }
                        }
                        TimeoutAction::Drop
                    })
                    .ok();
            }
        }
    }
    // Screens the GPU keeps refusing: set up from scratch (the next try draws on them).
    for &i in rebuild.iter().rev() {
        if let Err((output, global)) = drm.rebuild_head(i) {
            state.snapshot_outputs();
            state.space.unmap_output(&output);
            state.far_desk_forget(&output);
            crate::virtual_head::retire(&state.loop_handle, &data_dh, global);
            state.primary_output = drm.heads.first().map(|h| h.output.name());
            state.place_virtual();
            state.rescue_windows();
            state.keep_pointer_inside();
        }
    }
    let Drm { heads, retry, idle_frame, .. } = &mut **drm;
    // One refresh of the main screen (the tries below come at its rhythm).
    let tick = heads.first().map_or(Duration::from_millis(16), |h| frame_time(&h.mode));
    if main_presented {
        // A frame went to the main screen: the apps were told with it.
        if let Some(t) = idle_frame.take() {
            state.loop_handle.remove(t);
        }
    }
    if let Some((output, wait)) = idle_main {
        if idle_frame.is_none() {
            *idle_frame = state
                .loop_handle
                .insert_source(Timer::from_duration(wait), move |_, _, data| {
                    let CalloopData { state, backend, .. } = data;
                    if let Backend::Drm(drm) = backend {
                        drm.idle_frame = None;
                        if drm.active {
                            render::after_frame(state, &mut drm.renderer, &output);
                        }
                    }
                    TimeoutAction::Drop
                })
                .ok();
        }
    }
    // Something still animates (the Dock coming up: its first frames are still out of the
    // screen, nothing changes) but no frame went to any screen, so no vblank will come to
    // ask for the next one: without this the animation stood still until the next event
    // and then jumped to the end (seen with no window open).
    // A frame refused by the GPU: no vblank comes for it; one more try soon.
    if refused && !*retry {
        *retry = true;
        let _ = state.loop_handle.insert_source(Timer::from_duration(tick), |_, _, data| {
            if let Backend::Drm(drm) = &mut data.backend {
                drm.retry = false;
            }
            render_drm(data);
            TimeoutAction::Drop
        });
    }
    let animating = state.chrome.dock_hide_anim.is_some() || state.chrome.dock_zoom_anim.is_some() || state.chrome.peek_anim.is_some() || !state.min_anims.is_empty() || !state.geo_anims.is_empty() || !state.close_anims.is_empty();
    if state.dirty && animating && !*retry && heads.iter().all(|h| h.pending.is_none()) {
        *retry = true;
        let _ = state.loop_handle.insert_source(Timer::from_duration(tick), |_, _, data| {
            if let Backend::Drm(drm) = &mut data.backend {
                drm.retry = false;
            }
            // Also a screen whose frame the GPU refused (it waits with `needs_frame`).
            render_drm(data);
            TimeoutAction::Drop
        });
    }
}

/// One refresh of a screen in `mode` (24 to 360 Hz).
fn frame_time(mode: &DrmMode) -> Duration {
    Duration::from_micros(1_000_000 / mode.vrefresh().clamp(24, 360) as u64)
}

/// What the screens may show straight from the apps' buffers at first.
/// GLOVE_NO_SCANOUT=1: nothing (every frame composed).
fn scanout_flags(drm: &DrmDevice) -> (bool, crate::scanout::Direct) {
    use smithay::reexports::drm::Device as _;
    let driver = drm.get_driver().map(|d| d.name().to_string_lossy().into_owned()).unwrap_or_default();
    let flags = scanout_for(&driver, std::env::var_os("GLOVE_NO_SCANOUT").is_some());
    static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let what = match flags {
            (false, _) => "tudo composto (GLOVE_NO_SCANOUT)",
            (_, crate::scanout::Direct::WithSyncobj) => "scanout direto só com sincronia explícita",
            _ => "scanout direto em tela cheia",
        };
        tracing::info!("placa {driver}: {what}");
    }
    flags
}

/// The NVIDIA driver puts no fence on the apps' buffers (no implicit sync): shown straight
/// on a plane, a buffer the app is still drawing appears torn. There a fullscreen window
/// goes straight only when it sends explicit sync points (Glove waits for the acquire
/// point before the buffer counts); otherwise it is composed, the GPU waiting in order.
/// The pointer (Glove's own buffer) stays on its plane.
fn scanout_for(driver: &str, off: bool) -> (bool, crate::scanout::Direct) {
    use crate::scanout::Direct;
    if off {
        (false, Direct::Off)
    } else if driver.starts_with("nvidia") {
        (true, Direct::WithSyncobj)
    } else {
        (true, Direct::Always)
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_nvidia_driver_composes_the_apps_buffers() {
        use crate::scanout::Direct;
        assert_eq!(super::scanout_for("nvidia-drm", false), (true, Direct::WithSyncobj));
        assert_eq!(super::scanout_for("i915", false), (true, Direct::Always));
        assert_eq!(super::scanout_for("amdgpu", true), (false, Direct::Off));
    }

    #[test]
    fn the_nvidia_driver_without_its_gbm_backend_is_explained() {
        #[cfg(target_os = "linux")]
        assert!(super::nvidia_without_gbm(true, false).is_some_and(|h| h.contains("libnvidia-allocator1")));
        #[cfg(target_os = "freebsd")]
        assert!(super::nvidia_without_gbm(true, false).is_some_and(|h| h.contains("nvidia-driver-580")));
        assert_eq!(super::nvidia_without_gbm(true, true), None);
        assert_eq!(super::nvidia_without_gbm(false, false), None);
    }

    #[test]
    fn the_nvidia_driver_without_modeset_is_explained() {
        assert!(super::nvidia_without_modeset(Some("N\n")).is_some_and(|h| h.contains("modeset=1")));
        #[cfg(target_os = "freebsd")]
        assert!(super::nvidia_without_modeset(Some("N")).is_some_and(|h| h.contains("hw.nvidiadrm.modeset=1")));
        assert_eq!(super::nvidia_without_modeset(Some("Y\n")), None);
        assert_eq!(super::nvidia_without_modeset(None), None);
    }

    /// The settings of the laptop screen do not go to a monitor that takes its place.
    #[test]
    fn settings_stay_with_their_monitor() {
        let mut m = glove_config::Monitor { output: "eDP-1".into(), mode: "1920x1080@60".into(), scale: 1.25, ..Default::default() };
        assert_eq!(super::wanted_for(&m, "eDP-1", true), ("1920x1080@60".to_string(), 1.25));
        assert_eq!(super::wanted_for(&m, "HDMI-A-1", true), (String::new(), 0.0));
        m.others.insert("HDMI-A-1".into(), glove_config::OtherMonitor { mode: "2560x1440@60".into(), scale: 1.0, side: String::new() });
        assert_eq!(super::wanted_for(&m, "HDMI-A-1", true), ("2560x1440@60".to_string(), 1.0));
        m.output.clear();
        assert_eq!(super::wanted_for(&m, "HDMI-A-1", true), ("1920x1080@60".to_string(), 1.25));
        // The login screen: native resolution and automatic scale on every monitor.
        let l = super::login_rules(&m);
        assert_eq!((l.mode.as_str(), l.scale, l.others.len()), ("", 0.0, 0));
    }

    /// A monitor never seen asks where it goes; the first session and a monitor alone
    /// only note it; one already asked in this session is not asked again.
    #[test]
    fn new_monitors_ask_once() {
        use super::{new_monitors, NewMonitors};
        let c = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let two = c(&[("DEL-a0c4-1", "DP-1"), ("SAM-0f00-9", "HDMI-A-1")]);
        assert_eq!(new_monitors(&[], &[], &two), NewMonitors::Seen(vec!["DEL-a0c4-1".into(), "SAM-0f00-9".into()]));
        let seen = vec!["DEL-a0c4-1".to_string()];
        assert_eq!(new_monitors(&seen, &[], &two), NewMonitors::Ask("HDMI-A-1".into()));
        assert_eq!(new_monitors(&seen, &["SAM-0f00-9".into()], &two), NewMonitors::Nothing);
        assert_eq!(new_monitors(&seen, &[], &c(&[("SAM-0f00-9", "HDMI-A-1")])), NewMonitors::Seen(vec!["SAM-0f00-9".into()]));
        assert_eq!(new_monitors(&["DEL-a0c4-1".into(), "SAM-0f00-9".into()], &[], &two), NewMonitors::Nothing);
    }

    /// An EDID says who the monitor is: maker, product, serial and its name.
    #[test]
    fn edid_identity() {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]);
        e[8..10].copy_from_slice(&0x10acu16.to_be_bytes());
        e[10..12].copy_from_slice(&0xa0c4u16.to_le_bytes());
        let desc = |e: &mut Vec<u8>, at: usize, tag: u8, text: &str| {
            e[at + 3] = tag;
            let mut t = text.as_bytes().to_vec();
            t.push(b'\n');
            t.resize(13, b' ');
            e[at + 5..at + 18].copy_from_slice(&t);
        };
        desc(&mut e, 54, 0xff, "ABC123");
        desc(&mut e, 72, 0xfc, "DELL U2720Q");
        assert_eq!(super::edid_identity(&e), Some(("DEL-a0c4-ABC123".to_string(), "DELL U2720Q".to_string())));
        e[12] = 7;
        assert_eq!(super::edid_identity(&e).unwrap().0, "DEL-a0c4-7");
        assert_eq!(super::edid_identity(&[0u8; 128]), None);
    }

    /// Tampa fechada e o monitor externo saiu: apaga e bloqueia (uma vez só).
    #[test]
    fn tampa_fechada_sem_externo() {
        use super::lid_alone;
        assert!(lid_alone(true, false, ["eDP-1"].into_iter()));
        assert!(lid_alone(true, false, std::iter::empty()));
        // Ainda há um externo: a mesa continua nele.
        assert!(!lid_alone(true, false, ["eDP-1", "HDMI-A-1"].into_iter()));
        // Tampa aberta, ou tela já apagada: nada a fazer.
        assert!(!lid_alone(false, false, ["eDP-1"].into_iter()));
        assert!(!lid_alone(true, true, ["eDP-1"].into_iter()));
    }

    use super::*;

    #[test]
    fn whole_frames_after_refusals() {
        use super::{whole_frames, CALM};
        use std::time::Duration;
        // One refusal is retried as it is; from the second on, whole frames until calm.
        assert!(!whole_frames(0, None));
        assert!(!whole_frames(1, Some(Duration::ZERO)));
        assert!(whole_frames(2, Some(Duration::from_millis(5))));
        assert!(whole_frames(40, Some(CALM - Duration::from_millis(1))));
        assert!(!whole_frames(40, Some(CALM)));
    }

    /// A piece with no height (or no width) does not go into the frame: the area it
    /// reports as changed is an empty rectangle, and the kernel refuses the frame.
    #[test]
    fn pieces_without_size_stay_out() {
        use smithay::backend::renderer::element::{solid::SolidColorRenderElement, Id, Kind};
        use smithay::utils::{Physical, Rectangle};
        let piece = |x, y, w, h| SolidColorRenderElement::new(Id::new(), Rectangle::<i32, Physical>::new((x, y).into(), (w, h).into()), 0usize, [0.0, 0.0, 0.0, 1.0], Kind::Unspecified);
        // The rectangle the screen kept refusing: 77 wide and no height.
        let mut v = vec![piece(0, 0, 10, 10), piece(2755, 2074, 77, 0), piece(5, 5, 0, 9), piece(1, 1, 1, 1)];
        let first = super::drop_empty(&mut v, 1.5);
        assert_eq!(v.len(), 2);
        assert_eq!(first.map(|g| (g.loc.x, g.loc.y, g.size.w, g.size.h)), Some((2755, 2074, 77, 0)));
        assert!(super::drop_empty(&mut v, 1.5).is_none());
    }

    #[test]
    fn recovery_steps() {
        use super::{recovery, Recovery::*, REBUILD_AFTER, REBUILD_GAP};
        use std::time::Duration;
        assert_eq!(recovery(1, None), Retry);
        assert_eq!(recovery(2, None), Retry);
        assert_eq!(recovery(3, None), NewBuffers);
        assert_eq!(recovery(8, None), ResetState);
        assert_eq!(recovery(9, None), NewBuffers);
        assert_eq!(recovery(16, None), ResetState);
        assert_eq!(recovery(REBUILD_AFTER, None), Rebuild);
        // Set up from scratch just now: not again before the gap, the lighter steps go on.
        assert_eq!(recovery(REBUILD_AFTER + 1, Some(Duration::from_secs(1))), NewBuffers);
        assert_eq!(recovery(32, Some(Duration::from_secs(1))), ResetState);
        assert_eq!(recovery(500, Some(REBUILD_GAP)), Rebuild);
    }

    #[test]
    fn nomes_de_tela() {
        assert!(is_internal("eDP-1"));
        assert!(!is_internal("HDMI-A-1"));
        assert_eq!(describe("HDMI-A-1"), format!("{} (HDMI-A-1)", tr!("Monitor HDMI")));
    }

    #[test]
    fn resolucao_em_comum() {
        let a = vec![(1920, 1080), (1280, 720), (1024, 768)];
        let b = vec![(1024, 768), (1280, 720), (800, 600)];
        assert_eq!(common_size(&[a.clone(), b]), Some((1280, 720)));
        assert_eq!(common_size(&[a, vec![(640, 480)]]), None);
    }

    #[test]
    fn posicao_dos_extras() {
        assert_eq!(place_extra((1280, 800), &[((1920, 1080), "right")]), vec![(1280, 0)]);
        assert_eq!(place_extra((1280, 800), &[((1920, 1080), "left"), ((800, 600), "left")]), vec![(-1920, 0), (-2720, 0)]);
        assert_eq!(place_extra((1280, 800), &[((1920, 1080), "below")]), vec![(0, 800)]);
        // Each on its own side; above goes up from the top of the main one.
        assert_eq!(place_extra((1280, 800), &[((1920, 1080), "above"), ((800, 600), "right"), ((640, 480), "above")]), vec![(0, -1080), (1280, 0), (0, -1560)]);
    }
}
