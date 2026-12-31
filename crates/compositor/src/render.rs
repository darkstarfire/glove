//! Monta a lista de elementos do quadro (da frente para o fundo) e desenha.
//! O rastreador de danos só redesenha os pedaços que mudaram.

use std::cell::RefCell;
use std::time::Duration;

use glove_paint::theme::TITLE_H;
use smithay::{
    backend::allocator::Fourcc,
    backend::renderer::{
        damage::OutputDamageTracker,
        element::Id,
        gles::{element::TextureShaderElement, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType},
        Frame, Renderer,
        Bind, ExportMem, Offscreen,
        element::{
            texture::TextureRenderElement,
            surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
            solid::{SolidColorRenderElement},
            utils::RescaleRenderElement,
            AsRenderElements, Kind,
        },
        gles::GlesRenderer,
    },
    render_elements,
    utils::{Logical, Point, Rectangle, Scale, Transform},
};

use crate::{shell::{Deco, Tex}, state::Glove, Backend, CalloopData, WinitBackend};

render_elements! {
    pub GloveElement<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Texture=TextureRenderElement<GlesTexture>,
    Scaled=RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    ScaledTexture=RescaleRenderElement<TextureRenderElement<GlesTexture>>,
    Solid=SolidColorRenderElement,
    Shader=TextureShaderElement,
    Rounded=crate::cantos::Rounded,
    RoundedScaled=crate::cantos::Rounded<RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>>,
    RoundedTexture=crate::cantos::Rounded<TextureRenderElement<GlesTexture>>,
}

/// Efeitos do Acesso Universal: escala de cinza, contraste e cores invertidas,
/// aplicados à tela inteira já desenhada (num passo extra).
const EFFECT_SHADER: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision mediump float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform float invert;
uniform float gray;
uniform float contrast;

void main() {
    vec3 c = texture2D(tex, v_coords).rgb;
    if (gray > 0.5) {
        float l = dot(c, vec3(0.299, 0.587, 0.114));
        c = vec3(l);
    }
    c = clamp((c - 0.5) * (1.0 + contrast * 1.5) + 0.5, 0.0, 1.0);
    if (invert > 0.5) {
        c = vec3(1.0) - c;
    }
    gl_FragColor = vec4(c, 1.0) * alpha;
}
"#;

/// Textura fora da tela e o programa do efeito (guardados entre quadros).
#[derive(Default)]
pub struct EffectCache {
    tex: Option<(GlesTexture, (i32, i32))>,
    program: Option<GlesTexProgram>,
    /// Programa da Lâmpada Mágica.
    genie: Option<GlesTexProgram>,
    /// Programa dos cantos de baixo arredondados (Moderno); `Some(None)` = não compilou.
    cantos: Option<Option<GlesTexProgram>>,
    /// Program that turns and grows a tile of All Apps in edit mode; `Some(None)` = it did
    /// not compile.
    jiggle: Option<Option<GlesTexProgram>>,
    /// Program that turns the pieces of the Downloads fan; `Some(None)` = it did not compile.
    fan: Option<Option<GlesTexProgram>>,
}

/// A piece of the Downloads fan: the texture (`tex` pixels) turned by `angle` (radians,
/// clockwise) around `pivot_tex` and drawn with that point at `pivot` inside the element
/// (`size` pixels, the box of the turned piece). The texture has a transparent margin, so
/// the edges come out smooth.
const FAN_SHADER: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec2 size;
uniform vec2 pivot;
uniform vec2 tex_size;
uniform vec2 pivot_tex;
uniform float angle;
uniform float zoom;

void main() {
    vec2 p = v_coords * size - pivot;
    float c = cos(angle);
    float s = sin(angle);
    vec2 q = vec2(c * p.x + s * p.y, -s * p.x + c * p.y) / zoom + pivot_tex;
    vec2 uv = q / tex_size;
    if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) {
        gl_FragColor = vec4(0.0);
        return;
    }
    vec4 color = texture2D(tex, uv);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0) * alpha;
#else
    color = color * alpha;
#endif
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}
"#;

/// A tile of All Apps in edit mode: the texture turned by `angle` (radians) and grown by
/// `zoom` around `center`; `size` is the size drawn, all in pixels. The texture has a
/// transparent margin, so the turned tile is not cut at the edges.
const JIGGLE_SHADER: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec2 size;
uniform vec2 center;
uniform float angle;
uniform float zoom;

void main() {
    vec2 p = v_coords * size - center;
    float c = cos(angle);
    float s = sin(angle);
    vec2 q = vec2(c * p.x + s * p.y, -s * p.x + c * p.y) / zoom + center;
    vec2 uv = q / size;
    if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) {
        gl_FragColor = vec4(0.0);
        return;
    }
    vec4 color = texture2D(tex, uv);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    color = color * alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}
"#;

/// Lâmpada Mágica: para cada ponto da área da animação, de onde ele vem na foto
/// da janela. `fr`/`sl` = janela e ícone (x, y, largura, altura, em pontos da área
/// `bx`); `anim` = (quanto os lados já curvaram, quanto a janela já escorreu).
const GENIE_SHADER: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec4 fr;
uniform vec4 sl;
uniform vec2 anim;
uniform vec2 bx;
// Lado do Dock: 0 embaixo, 1 à esquerda, 2 à direita. Nas laterais a conta é a mesma, num
// espaço girado em que o Dock fica embaixo (fr e sl já chegam nesse espaço).
uniform float dir;

void main() {
    vec2 s = v_coords * bx;
    vec2 p = s;
    if (dir > 1.5) {
        p = vec2(s.y, s.x);
    } else if (dir > 0.5) {
        p = vec2(s.y, bx.x - s.x);
    }
    float bottom = sl.y + sl.w;
    // Duas etapas, como no Mac. anim.x: a parte de baixo da janela estica até o ícone e
    // afina no funil (a lâmpada), com o topo parado. anim.y: o topo desce até o ícone e a
    // janela escorre pelo funil para dentro dele.
    float bot = mix(fr.y + fr.w, bottom, anim.x);
    float top = mix(fr.y, bottom, anim.y);
    float hh = max(bot - top, 0.5);
    // Linha da janela neste ponto.
    float v = (p.y - top) / hh;
    // Borda do funil nesta altura: da janela até o ícone, em "S".
    float f = smoothstep(0.0, 1.0, (p.y - fr.y) / max(sl.y - fr.y, 1.0));
    float l = mix(fr.x, mix(fr.x, sl.x, f), anim.x);
    float wd = mix(fr.z, mix(fr.z, sl.z, f), anim.x);
    float u = (p.x - l) / max(wd, 0.5);
    // Bordas suaves (meio ponto de cada lado) e nada abaixo do ícone.
    float edge = clamp(min(p.x - l, l + wd - p.x) + 0.5, 0.0, 1.0)
        * clamp(min(p.y - top, bot - p.y) + 0.5, 0.0, 1.0)
        * clamp(bottom - p.y + 0.5, 0.0, 1.0);
    if (edge <= 0.0 || u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0) {
        gl_FragColor = vec4(0.0);
        return;
    }
    // De volta ao espaço da janela para pegar o pixel certo dela.
    vec2 uv = vec2(u, v);
    if (dir > 1.5) {
        uv = vec2(v, u);
    } else if (dir > 0.5) {
        uv = vec2(1.0 - v, u);
    }
    gl_FragColor = texture2D(tex, uv) * alpha * edge;
}
"#;

fn mem(renderer: &mut GlesRenderer, loc: Point<i32, Logical>, tex: &Tex, scale: f64) -> Option<GloveElement> {
    mem_alpha(renderer, loc, tex, scale, None)
}

fn mem_alpha(renderer: &mut GlesRenderer, loc: Point<i32, Logical>, tex: &Tex, scale: f64, alpha: Option<f32>) -> Option<GloveElement> {
    let buf = tex.upload(renderer)?;
    // Origem = a textura inteira (em pixels); destino = tamanho lógico.
    let src = Rectangle::from_size((tex.px.0 as f64, tex.px.1 as f64).into());
    Some(GloveElement::Texture(TextureRenderElement::from_texture_buffer(
        loc.to_f64().to_physical(scale),
        &buf,
        alpha,
        Some(src),
        Some(tex.size),
        Kind::Unspecified,
    )))
}

/// Um pedaço (faixa horizontal) de uma textura, em `loc` com o tamanho lógico `size`:
/// `crop` = (começo, altura) da faixa em pontos lógicos da textura; None = inteira.
fn mem_part(renderer: &mut GlesRenderer, loc: (f32, f32), tex: &Tex, scale: f64, alpha: f32, crop: Option<(f32, f32)>, size: (f32, f32)) -> Option<GloveElement> {
    let buf = tex.upload(renderer)?;
    let k = tex.px.1 as f64 / tex.size.h.max(1) as f64;
    let src = match crop {
        Some((y0, h)) => Rectangle::new((0.0, y0 as f64 * k).into(), (tex.px.0 as f64, (h as f64 * k).max(1.0)).into()),
        None => Rectangle::from_size((tex.px.0 as f64, tex.px.1 as f64).into()),
    };
    let p = Point::<f64, Logical>::from((loc.0 as f64, loc.1 as f64)).to_physical(scale);
    let size = smithay::utils::Size::<i32, Logical>::from((size.0.round().max(1.0) as i32, size.1.round().max(1.0) as i32));
    Some(GloveElement::Texture(TextureRenderElement::from_texture_buffer((p.x.round(), p.y.round()), &buf, Some(alpha), Some(src), Some(size), Kind::Unspecified)))
}

/// A rectangle of a texture (x, y, w, h in points; None = all of it) at `loc`, in its size.
fn mem_rect(renderer: &mut GlesRenderer, loc: (f32, f32), tex: &Tex, scale: f64, alpha: f32, part: Option<(f32, f32, f32, f32)>) -> Option<GloveElement> {
    let buf = tex.upload(renderer)?;
    let k = tex.px.0 as f64 / tex.size.w.max(1) as f64;
    let (src, size) = match part {
        Some((x, y, w, h)) => (Rectangle::new((x as f64 * k, y as f64 * k).into(), ((w as f64 * k).max(1.0), (h as f64 * k).max(1.0)).into()), (w, h)),
        None => (Rectangle::from_size((tex.px.0 as f64, tex.px.1 as f64).into()), (tex.size.w as f32, tex.size.h as f32)),
    };
    let p = Point::<f64, Logical>::from((loc.0 as f64, loc.1 as f64)).to_physical(scale);
    let size = smithay::utils::Size::<i32, Logical>::from((size.0.round().max(1.0) as i32, size.1.round().max(1.0) as i32));
    Some(GloveElement::Texture(TextureRenderElement::from_texture_buffer((p.x.round(), p.y.round()), &buf, Some(alpha), Some(src), Some(size), Kind::Unspecified)))
}

/// Textura esticada para um retângulo lógico (os ícones do Dock na ampliação), com a
/// transparência (o Dock de um monitor sem o foco).
fn mem_scaled_alpha(renderer: &mut GlesRenderer, loc: (f64, f64), size: (f64, f64), tex: &Tex, scale: f64, alpha: Option<f32>) -> Option<GloveElement> {
    let buf = tex.upload(renderer)?;
    let src = Rectangle::from_size((tex.px.0 as f64, tex.px.1 as f64).into());
    let p = Point::<f64, Logical>::from(loc).to_physical(scale);
    let size = smithay::utils::Size::<i32, Logical>::from((size.0.round().max(1.0) as i32, size.1.round().max(1.0) as i32));
    Some(GloveElement::Texture(TextureRenderElement::from_texture_buffer((p.x.round(), p.y.round()), &buf, alpha, Some(src), Some(size), Kind::Unspecified)))
}

/// `tex` turned by `angle` (radians, clockwise) on the GPU (`FAN_SHADER`): the texture's
/// corner, unturned, at `at` and the point it turns around at `pivot` (pixels of the
/// screen), grown by `zoom` (screen pixels per texture pixel). `screen` (pixels) leaves out
/// what falls outside. The Downloads fan and the hands of the Dashboard clock.
#[allow(clippy::too_many_arguments)]
fn turned(renderer: &mut GlesRenderer, prog: &GlesTexProgram, tex: &Tex, at: (f64, f64), pivot: (f64, f64), angle: f64, zoom: f64, alpha: f32, sc: f64, screen: Option<(f64, f64)>) -> Option<GloveElement> {
    let (tw, th) = (tex.px.0 as f64, tex.px.1 as f64);
    let (c, s) = (angle.cos(), angle.sin());
    // The box of the turned piece, in whole pixels (one more around, for the smooth edge).
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (cx, cy) in [(0.0, 0.0), (tw, 0.0), (0.0, th), (tw, th)] {
        let (dx, dy) = (at.0 + cx * zoom - pivot.0, at.1 + cy * zoom - pivot.1);
        let (x, y) = (pivot.0 + c * dx - s * dy, pivot.1 + s * dx + c * dy);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let (x0, y0) = (x0.floor() - 1.0, y0.floor() - 1.0);
    let (x1, y1) = (x1.ceil() + 1.0, y1.ceil() + 1.0);
    if screen.is_some_and(|(w, h)| x1 < 0.0 || y1 < 0.0 || x0 > w || y0 > h) {
        return None;
    }
    let buf = tex.upload(renderer)?;
    let src = Rectangle::from_size((tw, th).into());
    let lw = ((x1 - x0) / sc).ceil().max(1.0) as i32;
    let lh = ((y1 - y0) / sc).ceil().max(1.0) as i32;
    // The size the element takes on the screen (as smithay rounds it).
    let pw = (x0 + lw as f64 * sc).round() - x0;
    let ph = (y0 + lh as f64 * sc).round() - y0;
    let el = TextureRenderElement::from_texture_buffer((x0, y0), &buf, Some(alpha), Some(src), Some((lw, lh).into()), Kind::Unspecified);
    let uniforms = vec![
        Uniform::new("size", [pw as f32, ph as f32]),
        Uniform::new("pivot", [(pivot.0 - x0) as f32, (pivot.1 - y0) as f32]),
        Uniform::new("tex_size", [tw as f32, th as f32]),
        Uniform::new("pivot_tex", [((pivot.0 - at.0) / zoom) as f32, ((pivot.1 - at.1) / zoom) as f32]),
        Uniform::new("angle", angle as f32),
        Uniform::new("zoom", zoom as f32),
    ];
    Some(GloveElement::Shader(TextureShaderElement::new(el, prog.clone(), uniforms)))
}

impl Glove {
    /// The program that turns textures (`FAN_SHADER`), compiled the first time; `None` if
    /// it does not compile (the turn is then also known to the Dashboard clock, which goes
    /// back to drawing its hands on the CPU).
    pub(crate) fn turn_program(&self, renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
        let mut cache = self.effects.borrow_mut();
        let p = cache
            .fan
            .get_or_insert_with(|| {
                let names = [
                    UniformName::new("size", UniformType::_2f),
                    UniformName::new("pivot", UniformType::_2f),
                    UniformName::new("tex_size", UniformType::_2f),
                    UniformName::new("pivot_tex", UniformType::_2f),
                    UniformName::new("angle", UniformType::_1f),
                    UniformName::new("zoom", UniformType::_1f),
                ];
                renderer.compile_custom_texture_shader(FAN_SHADER, &names).map_err(|e| tracing::warn!("textura girada não compilou: {e:?}")).ok()
            })
            .clone();
        self.dashboard.turn_failed.set(p.is_none());
        p
    }
}

impl Glove {
    /// O Dock montado na GPU, da frente para o fundo: nome, indicadores, ícones,
    /// divisórias e a prateleira.
    fn dock_elements(&self, renderer: &mut GlesRenderer, sc: f64, out: &mut Vec<GloveElement>) {
        let principal = self.primary().and_then(|o| self.space.output_geometry(o));
        // Ocultando automaticamente: só no monitor em que foi revelado.
        if !self.dock_shown_on(principal) {
            return;
        }
        let alpha = self.dock_alpha(principal);
        match self.chrome.dock_stills.iter().find(|s| Some(s.area) == principal) {
            Some(s) => self.dock_elements_at(renderer, sc, self.chrome.dock_pos_layout(&s.layout, self.chrome.out_size), &s.gpu, alpha, out),
            None => self.dock_elements_at(renderer, sc, self.chrome.dock_pos(), &self.chrome.dock_gpu, alpha, out),
        }
    }

    /// O Dock com o canto em `o` (no principal, a posição dele; num monitor extra,
    /// relativa a esse monitor), com as peças de `g` (o Dock vivo ou o parado de um monitor).
    fn dock_elements_at(&self, renderer: &mut GlesRenderer, sc: f64, o: Point<i32, Logical>, g: &crate::shell::DockGpu, alpha: Option<f32>, out: &mut Vec<GloveElement>) {
        let Some(scene) = &g.scene else { return };
        let at = |x: f32, y: f32| Point::<i32, Logical>::from((o.x + x.round() as i32, o.y + y.round() as i32));
        // With the Downloads stack open its name is not shown (as on the Mac).
        if let (Some((_, x, y)), Some(t), false) = (scene.label, g.label(), self.pilha.is_some()) {
            out.extend(mem_alpha(renderer, at(x, y), t, sc, alpha));
        }
        for (&(x, y), t) in scene.indicators.iter().zip(g.inds()) {
            out.extend(mem_alpha(renderer, at(x, y), t, sc, alpha));
        }
        for (t, x, y, w, h) in &g.icon_places {
            out.extend(mem_scaled_alpha(renderer, (o.x as f64 + x, o.y as f64 + y), (*w, *h), t, sc, alpha));
        }
        for (&(x, y), t) in scene.separators.iter().zip(g.seps()) {
            out.extend(mem_alpha(renderer, at(x, y), t, sc, alpha));
        }
        if let Some(t) = g.shelf() {
            out.extend(mem_alpha(renderer, at(scene.shelf.0, scene.shelf.1), t, sc, alpha));
        }
    }

    /// Um monitor extra (mesa estendida): o cursor, as janelas que passam por
    /// ele e o papel de parede. Barra de menu e Dock só no principal.
    /// The windows of the login screen where they are drawn now (going to another monitor:
    /// sliding or fading), relative to `origin`; what falls outside the monitor is cut.
    fn greeter_windows(&self, renderer: &mut GlesRenderer, origin: Point<i32, Logical>, sc: f64, out: &mut Vec<GloveElement>) {
        let ((dx, dy), a) = self.greeter_motion();
        for w in self.space.elements().rev() {
            let Some(loc) = self.space.element_location(w) else { continue };
            let render_loc = loc - w.geometry().loc - origin + Point::from((dx, dy));
            out.extend(w.render_elements::<GloveElement>(renderer, render_loc.to_physical_precise_round(sc), Scale::from(sc), a));
        }
    }

    /// O painel de senha (e, no Moderno, o relógio) onde está agora, relativo a `origin`.
    fn lock_elements(&self, renderer: &mut GlesRenderer, l: &crate::lock::Lock, origin: Point<i32, Logical>, sc: f64, out: &mut Vec<GloveElement>) {
        let ((dx, dy), a) = self.lock_motion();
        let alpha = (a < 1.0).then_some(a);
        if let Some(t) = &l.tex {
            let (x, y) = self.lock_panel_pos();
            let m = if l.modern { 0 } else { glove_paint::chrome::LOCK_SHADOW as i32 };
            out.extend(mem_alpha(renderer, (x - m + dx - origin.x, y - m + dy - origin.y).into(), t, sc, alpha));
        }
        if l.modern {
            if let Some((_, t)) = &l.clock {
                let (x, y) = self.lock_clock_pos(t.px.0 as f32 / sc as f32);
                out.extend(mem_alpha(renderer, (x + dx - origin.x, y + dy - origin.y).into(), t, sc, alpha));
            }
        }
    }

    /// `cursor` = with the mouse (a recording can leave it out).
    pub fn build_extra_elements(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>, sc: f64, cursor: bool) -> Vec<GloveElement> {
        #[cfg(target_os = "linux")]
        if let Some(e) = self.far_scene(renderer, area, sc, cursor) {
            return e;
        }
        // Changing the theme: the old picture of this screen over everything but the mouse.
        if let Some(f) = self.theme_fade_element(renderer, area) {
            let mut out = Vec::new();
            if cursor && area.to_f64().contains(self.pointer_pos) {
                self.cursor_elements_at(renderer, sc, area.loc, &mut out);
            }
            out.push(f);
            out.extend(self.build_area_elements(renderer, area, sc, false));
            return out;
        }
        self.build_area_elements(renderer, area, sc, cursor)
    }

    /// The desk of this computer in a monitor, whatever another one shows there, and without the
    /// mouse.
    pub fn own_elements(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>, sc: f64) -> Vec<GloveElement> {
        if area == self.primary_area() { self.build_effects_scene(renderer, false) } else { self.build_area_elements(renderer, area, sc, false) }
    }

    /// The picture of `area` taken when the theme changed, with the transparency of now.
    fn theme_fade_element(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>) -> Option<GloveElement> {
        let f = self.theme_fade.as_ref()?;
        let alpha = f.alpha();
        let (_, tex) = f.snaps.iter().find(|(a, _)| *a == area)?;
        // A new id each frame: the whole picture is redrawn with the new transparency.
        let size = smithay::backend::renderer::Texture::size(tex);
        let all = Rectangle::from_size((size.w as f64, size.h as f64).into());
        let el = TextureRenderElement::from_static_texture(Id::new(), renderer.context_id(), (0.0, 0.0), tex.clone(), 1, Transform::Normal, Some(alpha), Some(all), Some(area.size), None, Kind::Unspecified);
        Some(GloveElement::Texture(el))
    }

    /// The main screen's area (where the menu bar and the Dock are).
    fn primary_area(&self) -> Rectangle<i32, Logical> {
        let (w, h) = self.output_size();
        self.primary().and_then(|o| self.space.output_geometry(o)).map(|g| Rectangle::new(g.loc, (w, h).into())).unwrap_or_else(|| Rectangle::from_size((w, h).into()))
    }

    /// O que aparece na área (de um monitor extra): `cursor` = com o mouse e a película
    /// da captura de área (a foto de uma área vai sem eles).
    pub fn build_area_elements(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>, sc: f64, cursor: bool) -> Vec<GloveElement> {
        let mut out = Vec::new();
        let origin = area.loc;
        let mut blur_jobs: Vec<crate::fundo::Job> = Vec::new();
        if self.saver.is_some() || self.idle.screen_off {
            return out;
        }
        if cursor && area.to_f64().contains(self.pointer_pos) {
            self.cursor_elements_at(renderer, sc, origin, &mut out);
        }
        self.camera_elements(renderer, sc, origin, area, &mut out);
        if cursor {
            if let Some((p, t)) = self.shot_thumb_place(area) {
                out.extend(mem(renderer, p, t, sc));
            }
        }
        // Forçar Encerrar e as trocas de apps e de janelas abertas neste monitor (o do
        // mouse quando abriram).
        if let Some(fq) = self.force_quit.as_ref().filter(|f| f.area == area) {
            if let Some(t) = &fq.tex {
                let m = glove_paint::chrome::FQ_SHADOW as i32;
                out.extend(mem(renderer, (fq.origin.x - m - origin.x, fq.origin.y - m - origin.y).into(), t, sc));
            }
        }
        if let (Some(s), Some((x, y))) = (self.switcher.as_ref().filter(|s| s.area == area), self.switcher_pos()) {
            if let Some(t) = &s.tex {
                out.extend(mem(renderer, (x - origin.x, y - origin.y).into(), t, sc));
            }
        }
        if let (Some(s), Some((x, y))) = (self.win_switcher.as_ref().filter(|s| s.area == area), self.win_switcher_pos()) {
            for (w, sl) in s.windows.iter().zip(&s.slots) {
                let r = Rectangle::new(((x - origin.x) as f64 + sl[0] as f64, (y - origin.y) as f64 + sl[1] as f64).into(), (sl[2] as f64, sl[3] as f64).into());
                self.push_scaled_window(renderer, w, r, sc, &mut out);
            }
            if let Some(t) = &s.tex {
                out.extend(mem(renderer, (x - origin.x, y - origin.y).into(), t, sc));
            }
        }
        // A pilha de Downloads aberta pelo Dock deste monitor (por baixo dos menus).
        // Menus (de contexto, do Dock) abertos neste monitor, por cima das janelas.
        if let Some(m) = &self.chrome.menu {
            for lv in m.levels.iter().rev() {
                let r = Rectangle::new(lv.buffer_pos(), (lv.size.w + 2 * glove_paint::chrome::MENU_SHADOW, lv.size.h + glove_paint::chrome::MENU_SHADOW).into());
                if let Some(b) = lv.buffer.as_ref().filter(|_| r.overlaps(area)) {
                    out.extend(mem(renderer, lv.buffer_pos() - origin, b, sc));
                }
            }
        }
        self.pilha_elements(renderer, sc, origin, Some(area), &mut out);
        if cursor {
            self.region_elements_at(sc, origin, (area.size.w, area.size.h), &mut out);
        }
        // Bloqueada ou encerrando: só o papel de parede (nada das janelas).
        let covered = self.lock.is_some() || self.greeter || self.ending.as_ref().is_some_and(|e| e.screen_since.is_some()) || self.startup.as_ref().is_some_and(|s| s.covering());
        // Os painéis da barra abertos neste monitor (Busca Rápida, central de controle,
        // volume), por cima de tudo menos dos menus.
        let aqui = |p: Point<i32, Logical>| area.contains(p);
        if self.search.open {
            if let Some(t) = &self.search.tex {
                let o = self.search_origin();
                if aqui(o) {
                    let (mx, my) = glove_paint::chrome::quick_search_margin();
                    out.extend(mem(renderer, (o.x - mx as i32 - origin.x, o.y - my as i32 - origin.y).into(), t, sc));
                }
            }
        }
        if let Some(cp) = self.control.as_ref().filter(|c| aqui(c.origin)) {
            if let Some(t) = &cp.tex {
                out.extend(mem(renderer, (cp.origin.x - glove_paint::chrome::MENU_SHADOW - origin.x, cp.origin.y - origin.y).into(), t, sc));
            }
        }
        if let Some(s) = self.extras.slider.as_ref().filter(|s| aqui(s.origin)) {
            if let Some(t) = &s.tex {
                out.extend(mem(renderer, (s.origin.x - glove_paint::chrome::MENU_SHADOW - origin.x, s.origin.y - origin.y).into(), t, sc));
            }
        }
        // A barra de menu e o Dock deste monitor (as cópias dos do principal), por cima
        // das janelas; somem com uma janela em tela cheia aqui.
        if !covered && !self.area_fullscreen(area) {
            if let Some(t) = self.chrome.extra_bars.iter().find(|b| b.area == area).and_then(|b| b.tex.as_ref()) {
                out.extend(mem_alpha(renderer, (0, 0).into(), t, sc, self.bar_alpha(Some(area))));
            }
            // The windows minimizing on this monitor (also with the auto-hiding Dock hidden
            // here) and the thumbnails of its Dock, in front of it.
            if self.grade.alpha <= 0.0 && self.config.monitor.dock_all {
                self.minimized_elements(renderer, sc, Some(area), &mut out);
            }
            if self.grade.alpha <= 0.0 && self.dock_shown_on(Some(area)) && self.config.monitor.dock_all {
                let alpha = self.dock_alpha(Some(area));
                match self.chrome.dock_stills.iter().find(|s| s.area == area) {
                    Some(s) => {
                        let o = self.chrome.dock_pos_layout(&s.layout, (area.size.w, area.size.h));
                        self.dock_elements_at(renderer, sc, o, &s.gpu, alpha, &mut out);
                    }
                    None => {
                        if let Some(o) = self.extra_dock_origin(area) {
                            self.dock_elements_at(renderer, sc, o - origin, &self.chrome.dock_gpu, alpha, &mut out);
                        }
                    }
                }
            }
        }
        if !covered {
            for w in self.x11_overlays.iter().rev() {
                let Some(x) = w.x11_surface() else { continue };
                let g = self.x11_geometry(x);
                if g.overlaps(area) {
                    out.extend(w.render_elements::<GloveElement>(renderer, (g.loc - origin).to_physical_precise_round(sc), Scale::from(sc), 1.0));
                }
            }
            self.closing_elements(renderer, origin, sc, &mut out);
            for w in self.space.elements().rev() {
                if self.min_animating(w) {
                    continue;
                }
                let Some(geo) = self.space.element_geometry(w) else { continue };
                let framed = Rectangle::new((geo.loc.x - 30, geo.loc.y - TITLE_H - 30).into(), (geo.size.w + 60, geo.size.h + TITLE_H + 60).into());
                // Os popups (listas suspensas) podem passar das bordas da janela.
                let mut with_popups = w.bbox_with_popups();
                with_popups.loc += geo.loc - w.geometry().loc;
                // Gliding from another monitor: it shows on the ones in the way.
                let gliding = self.geo_anim_span(w).is_some_and(|r| r.overlaps(area.to_f64()));
                if !framed.overlaps(area) && !with_popups.overlaps(area) && !gliding {
                    continue;
                }
                if let Some(mut r) = self.geo_anim_rect(w) {
                    r.loc -= origin.to_f64();
                    self.push_stretched_window(renderer, w, r, sc, &mut out);
                    continue;
                }
                let first = out.len();
                out.extend(self.window_elements(renderer, w, geo.loc - origin, sc));
                if let Some(b) = self.video_buttons_element(renderer, w, geo.loc - origin, sc) {
                    out.insert(first, b);
                }
                let insert_at = out.len();
                if let Some(deco) = w.user_data().get::<RefCell<Deco>>() {
                    let d = deco.borrow();
                    let top = (geo.loc.x - origin.x, geo.loc.y - TITLE_H - origin.y);
                    if let Some(t) = &d.title {
                        out.extend(mem(renderer, top.into(), t, sc));
                    }
                    for (sx, sy, s) in &d.shadows {
                        out.extend(mem(renderer, (top.0 + sx, top.1 + sy).into(), s, sc));
                    }
                }
                if crate::fundo::region_of(w).is_some() {
                    blur_jobs.push(crate::fundo::Job { window: w.clone(), insert_at, below_from: out.len(), origin: geo.loc - origin - w.geometry().loc, monitor: (origin.x, origin.y) });
                }
            }
        }
        // Bloqueada: o painel de senha vai no monitor do mouse (deslizando ou esvanecendo
        // quando muda; o que cai fora desta tela não aparece), sobre o papel desta tela
        // desfocado.
        if let Some(l) = &self.lock {
            self.lock_elements(renderer, l, origin, sc, &mut out);
            let nome = self.space.outputs().find(|o| self.space.output_geometry(o) == Some(area)).map(|o| o.name());
            if let Some((t, (w, h))) = nome.and_then(|n| l.bg.get(&n)) {
                out.extend(mem_scaled_alpha(renderer, (0.0, 0.0), (*w as f64, *h as f64), t, sc, None));
                return out;
            }
        }
        // Login screen: the login, when it is on this monitor (or passing by).
        if self.greeter {
            self.greeter_windows(renderer, origin, sc, &mut out);
        }
        // O papel desta tela (o dela, o pedaço do panorama ou o da principal esticado).
        let own = self.space.outputs().find(|o| self.space.output_geometry(o) == Some(area)).and_then(|o| self.wallpaper_of(&o.name()));
        if let Some(t) = own.or(self.chrome.wallpaper.as_ref()) {
            if let Some(buf) = t.upload(renderer) {
                let src = Rectangle::from_size((t.px.0 as f64, t.px.1 as f64).into());
                out.push(GloveElement::Texture(TextureRenderElement::from_texture_buffer((0.0, 0.0), &buf, None, Some(src), Some(area.size), Kind::Unspecified)));
            }
        }
        self.blur_behind(renderer, sc, &mut out, blur_jobs, (origin.x, origin.y));
        out
    }

    /// Elementos do quadro, da frente para o fundo. `cursor`: desenhar o cursor
    /// (na sessão própria; dentro de outro desktop o cursor é o dele).
    pub fn build_elements(&self, renderer: &mut GlesRenderer, cursor: bool) -> Vec<GloveElement> {
        #[cfg(target_os = "linux")]
        if let Some(e) = self.far_scene(renderer, self.primary_area(), self.scale(), cursor) {
            return e;
        }
        // Changing the theme: the old picture over everything but the mouse.
        if let Some(f) = self.theme_fade_element(renderer, self.primary_area()) {
            let mut out = Vec::new();
            if cursor {
                self.cursor_elements(renderer, self.scale(), &mut out);
            }
            out.push(f);
            out.extend(self.build_effects_scene(renderer, false));
            return out;
        }
        self.build_effects_scene(renderer, cursor)
    }

    /// The frame's elements with the Universal Access effects (zoom, colors) applied.
    fn build_effects_scene(&self, renderer: &mut GlesRenderer, cursor: bool) -> Vec<GloveElement> {
        let scene = self.build_scene(renderer, cursor);
        if !self.config.access.screen_effects() || self.greeter {
            return scene;
        }
        match self.apply_effects(renderer, &scene) {
            Some(e) => vec![e],
            None => scene,
        }
    }

    /// Acesso Universal: desenha a cena numa textura e devolve um elemento só,
    /// com o zoom (um recorte em volta do mouse esticado na tela) e o efeito de cor.
    fn apply_effects(&self, renderer: &mut GlesRenderer, scene: &[GloveElement]) -> Option<GloveElement> {
        let a = &self.config.access;
        let (lw, lh) = self.output_size();
        let sc = self.scale();
        let (w, h) = ((lw as f64 * sc).round() as i32, (lh as f64 * sc).round() as i32);
        let mut cache = self.effects.borrow_mut();
        if cache.tex.as_ref().map(|t| t.1) != Some((w, h)) {
            let t: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into()).ok()?;
            cache.tex = Some((t, (w, h)));
        }
        if cache.program.is_none() {
            let names = [UniformName::new("invert", UniformType::_1f), UniformName::new("gray", UniformType::_1f), UniformName::new("contrast", UniformType::_1f)];
            match renderer.compile_custom_texture_shader(EFFECT_SHADER, &names) {
                Ok(p) => cache.program = Some(p),
                Err(e) => {
                    tracing::warn!("efeito de tela não compilou: {e:?}");
                    return None;
                }
            }
        }
        let (mut tex, _) = cache.tex.clone()?;
        {
            let mut fb = renderer.bind(&mut tex).ok()?;
            let mut dt = OutputDamageTracker::new((w, h), sc, Transform::Normal);
            dt.render_output(renderer, &mut fb, 0, scene, [0.0, 0.0, 0.0, 1.0]).ok()?;
        }
        // Zoom: recorte do tamanho da tela ÷ nível, centrado no mouse (sem sair da tela).
        let z = if a.zoom { a.zoom_level.clamp(1.0, 8.0) as f64 } else { 1.0 };
        let (vw, vh) = (w as f64 / z, h as f64 / z);
        let (px, py) = (self.pointer_pos.x * sc, self.pointer_pos.y * sc);
        // O ponto sob o mouse fica sob o mouse (como no zoom "acompanhar o ponteiro").
        let x0 = (px - px / z).clamp(0.0, w as f64 - vw);
        let y0 = (py - py / z).clamp(0.0, h as f64 - vh);
        let src = Rectangle::new((x0, y0).into(), (vw, vh).into());
        let el = TextureRenderElement::from_static_texture(Id::new(), renderer.context_id(), (0.0, 0.0), tex, 1, Transform::Normal, None, Some(src), Some((lw, lh).into()), None, Kind::Unspecified);
        let on = |b: bool| if b { 1.0f32 } else { 0.0 };
        let uniforms = vec![Uniform::new("invert", on(a.invert)), Uniform::new("gray", on(a.grayscale)), Uniform::new("contrast", a.contrast.clamp(0.0, 1.0))];
        Some(GloveElement::Shader(TextureShaderElement::new(el, cache.program.clone()?, uniforms)))
    }

    /// The Video's picture: its window buttons floating over it (`at` is its top left
    /// corner), as faded as its controls.
    fn video_buttons_element(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, at: Point<i32, Logical>, sc: f64) -> Option<GloveElement> {
        let a = self.video_buttons_alpha(w);
        if a <= 0.0 {
            return None;
        }
        let deco = w.user_data().get::<RefCell<Deco>>()?;
        let d = deco.borrow();
        let t = d.buttons.as_ref()?;
        let inset = crate::videohud::BUTTONS_INSET;
        mem_alpha(renderer, at + Point::from((inset, inset)), t, sc, Some(a))
    }

    /// Que cantos da janela arredondar, e com que raio (em pontos).
    fn corner_mode(&self, w: &smithay::desktop::Window) -> Option<(crate::cantos::Cantos, f64)> {
        // Moderno: os cantos de baixo (os de cima vêm da barra de título) ou os quatro
        // (janela sem barra). Clássico: só as janelas sem barra, nos cantos de cima (como
        // a barra de título clássica; embaixo ela é reta).
        let bare = !self.greeter && self.bare_window(w);
        let cheia = crate::shell::is_fullscreen(w);
        if cheia {
            None
        } else if self.is_video_screen(w) {
            // The Video's picture, with no title bar: the four corners round.
            Some((crate::cantos::Cantos::Todos, 10.0))
        } else if self.is_video_hud(w) {
            // Os controles do Vídeo sobre a imagem: um painel com os quatro cantos redondos.
            Some((crate::cantos::Cantos::Todos, 10.0))
        } else if bare && crate::shell::note_id(w).is_some() {
            // A note: a sheet with its four corners round, in every theme.
            Some((crate::cantos::Cantos::Todos, crate::stickies::NOTE_RADIUS))
        } else if self.theme.modern {
            Some((if bare { crate::cantos::Cantos::Todos } else { crate::cantos::Cantos::Baixo }, crate::cantos::RAIO))
        } else if bare && self.pede_moldura(w) {
            // A janela inteira de um app com moldura própria (a Jangada): os quatro cantos.
            Some((crate::cantos::Cantos::Todos, 6.0))
        } else if bare && w.toplevel().is_some_and(|t| t.parent().is_none()) {
            Some((crate::cantos::Cantos::Cima, 6.0))
        } else {
            None
        }
    }

    /// O programa dos cantos arredondados (compilado na primeira vez).
    pub(crate) fn rounder(&self, renderer: &mut GlesRenderer, want: bool) -> Option<smithay::backend::renderer::gles::GlesTexProgram> {
        if !want {
            return None;
        }
        let mut cache = self.effects.borrow_mut();
        cache.cantos.get_or_insert_with(|| crate::cantos::compile(renderer)).clone()
    }

    /// Elementos da cena, da frente para o fundo (sem os efeitos de tela).
    /// As superfícies de uma janela cuja área (geometria) começa em `loc` (pontos, na
    /// tela). No Moderno, as que encostam nos cantos de baixo saem arredondadas.
    /// The windows that just closed, shrinking a little and fading (`closeanim`), from their
    /// last pictures; `origin`: the corner of this monitor.
    fn closing_elements(&self, renderer: &mut GlesRenderer, origin: Point<i32, Logical>, sc: f64, out: &mut Vec<GloveElement>) {
        use smithay::backend::renderer::element::Kind;
        for a in self.close_anims.iter().rev() {
            let (k, alpha) = a.zoom_alpha();
            if alpha <= 0.0 {
                continue;
            }
            let f = a.frame;
            let (cx, cy) = (f.loc.x + f.size.w / 2.0 - origin.x as f64, f.loc.y + f.size.h / 2.0 - origin.y as f64);
            // A point of the screen, shrunk toward the middle of the window.
            let at = |x: f64, y: f64| (cx + (x - origin.x as f64 - cx) * k, cy + (y - origin.y as f64 - cy) * k);
            let modo = self.corner_mode(&a.window);
            let rounder = self.rounder(renderer, modo.is_some());
            let geo = a.window.geometry();
            let (wx, wy) = at((a.loc.x + geo.loc.x) as f64, (a.loc.y + geo.loc.y) as f64);
            let win = Rectangle::<f64, Logical>::new((wx, wy).into(), (geo.size.w as f64 * k, geo.size.h as f64 * k).into()).to_physical(sc).to_i32_round();
            for p in a.pieces.iter().rev() {
                let (x, y) = at((a.loc.x + p.at.x) as f64, (a.loc.y + p.at.y) as f64);
                let size = smithay::utils::Size::<i32, Logical>::from(((p.size.w as f64 * k).round().max(1.0) as i32, (p.size.h as f64 * k).round().max(1.0) as i32));
                let el = TextureRenderElement::from_static_texture(Id::new(), renderer.context_id(), Point::<f64, Logical>::from((x, y)).to_physical(sc), p.tex.clone(), p.scale, p.transform, Some(alpha), Some(p.src), Some(size), None, Kind::Unspecified);
                match (&rounder, modo) {
                    (Some(pr), Some((cantos, raio))) => match crate::cantos::Rounded::wrap(el, pr, win, sc, cantos, raio * k) {
                        Ok(r) => out.push(GloveElement::RoundedTexture(r)),
                        Err(e) => out.push(GloveElement::Texture(e)),
                    },
                    _ => out.push(GloveElement::Texture(el)),
                }
            }
            // The blurred background it had, behind it.
            if let Some((tex, r)) = &a.blur {
                let (x, y) = at((a.loc.x + r.loc.x) as f64, (a.loc.y + r.loc.y) as f64);
                let size = smithay::utils::Size::<i32, Logical>::from(((r.size.w as f64 * k).round().max(1.0) as i32, (r.size.h as f64 * k).round().max(1.0) as i32));
                let ts = smithay::backend::renderer::Texture::size(tex);
                let src = Rectangle::<f64, Logical>::from_size((ts.w as f64, ts.h as f64).into());
                let el = TextureRenderElement::from_static_texture(Id::new(), renderer.context_id(), Point::<f64, Logical>::from((x, y)).to_physical(sc), tex.clone(), 1, smithay::utils::Transform::Normal, Some(alpha), Some(src), Some(size), None, Kind::Unspecified);
                match (&rounder, modo) {
                    (Some(pr), Some((cantos, raio))) => match crate::cantos::Rounded::wrap(el, pr, win, sc, cantos, raio * k) {
                        Ok(r) => out.push(GloveElement::RoundedTexture(r)),
                        Err(e) => out.push(GloveElement::Texture(e)),
                    },
                    _ => out.push(GloveElement::Texture(el)),
                }
            }
            if let Some(deco) = a.window.user_data().get::<RefCell<Deco>>() {
                let d = deco.borrow();
                if let Some(t) = &d.title {
                    let (x, y) = at(f.loc.x, f.loc.y);
                    out.extend(mem_scaled_alpha(renderer, (x, y), (f.size.w * k, t.size.h as f64 * k), t, sc, Some(alpha)));
                }
                for (sx, sy, s) in &d.shadows {
                    let (x, y) = at(f.loc.x + *sx as f64, f.loc.y + *sy as f64);
                    out.extend(mem_scaled_alpha(renderer, (x, y), (s.size.w as f64 * k, s.size.h as f64 * k), s, sc, Some(alpha)));
                }
            }
        }
    }

    fn window_elements(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, loc: Point<i32, Logical>, sc: f64) -> Vec<GloveElement> {
        // Where the windows' textures are (`closeanim` finds them with it).
        if self.gl_ctx.borrow().is_none() {
            *self.gl_ctx.borrow_mut() = Some(renderer.context_id());
        }
        let els = self.window_elements_of(renderer, w, loc, sc);
        // Its pictures now, for when it closes (`closeanim`).
        if let Some(ctx) = self.gl_ctx.borrow().as_ref() {
            crate::closeanim::remember(w, ctx);
        }
        els
    }

    fn window_elements_of(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, loc: Point<i32, Logical>, sc: f64) -> Vec<GloveElement> {
        let render_loc = (loc - w.geometry().loc).to_physical_precise_round(sc);
        // Os controles do Vídeo aparecendo e sumindo esmaecem.
        let alpha = self.window_alpha(w);
        let modo = self.corner_mode(w);
        let rounder = self.rounder(renderer, modo.is_some());
        let (Some(program), Some((cantos, raio))) = (rounder, modo) else {
            return w.render_elements::<GloveElement>(renderer, render_loc, Scale::from(sc), alpha);
        };
        let win = Rectangle::new(loc.to_physical_precise_round(sc), w.geometry().size.to_physical_precise_round(sc));
        w.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(renderer, render_loc, Scale::from(sc), alpha)
            .into_iter()
            .map(|e| match crate::cantos::Rounded::wrap(e, &program, win, sc, cantos, raio) {
                Ok(r) => GloveElement::Rounded(r),
                Err(e) => GloveElement::Surface(e),
            })
            .collect()
    }

    fn build_scene(&self, renderer: &mut GlesRenderer, cursor: bool) -> Vec<GloveElement> {
        let mut out = Vec::new();
        let c = &self.chrome;
        let sc = self.scale();

        // Protetor de tela: cobre tudo (e esconde o cursor); nada por baixo precisa ser desenhado.
        if let Some(t) = self.saver.as_ref().and_then(|s| s.tex.as_ref()) {
            out.extend(mem(renderer, (0, 0).into(), t, sc));
            return out;
        }

        // A lock key switched: the notice over everything — the login screen and the locked
        // screen too.
        let key_osd = |renderer: &mut GlesRenderer, out: &mut Vec<GloveElement>| {
            if let (Some(o), Some(p)) = (&self.extras.key_osd, self.key_osd_pos()) {
                if let Some(t) = &o.tex {
                    out.extend(mem_alpha(renderer, p, t, sc, Some(o.alpha)));
                }
            }
        };
        if !cursor {
            key_osd(renderer, &mut out);
        }
        if cursor {
            self.cursor_elements(renderer, sc, &mut out);
            key_osd(renderer, &mut out);
        }
        // The camera bubble of the screen recording: over everything but the mouse, in the
        // pictures of the screen too (it is in the video).
        self.camera_elements(renderer, sc, Point::from((0, 0)), self.primary_area(), &mut out);
        if cursor {
            // The thumbnail of the last screenshot (in the corner, or under the mouse); not
            // in pictures of the screen.
            if let Some(area) = self.primary().and_then(|o| self.space.output_geometry(o)) {
                if let Some((p, t)) = self.shot_thumb_place(area) {
                    out.extend(mem(renderer, p, t, sc));
                }
            }
        }
        // Grade de apps: por cima de tudo (menos do cursor e do Dock), sobre o papel de
        // parede desfocado. Aberta de todo, nada mais aparece embaixo.
        let g = &self.grade;
        if g.alpha > 0.0 {
            let a = Some(g.alpha);
            // The menu of the right click on an app, over the grid.
            if let Some(m) = &self.chrome.menu {
                for lv in m.levels.iter().rev() {
                    if let Some(b) = &lv.buffer {
                        out.extend(mem(renderer, lv.buffer_pos(), b, sc));
                    }
                }
            }
            // The Dock stays over All Apps: with the live thumbnails of its minimized
            // windows (they were left under the grid, leaving empty places in the Dock).
            self.minimized_elements(renderer, sc, self.primary().and_then(|o| self.space.output_geometry(o)), &mut out);
            self.dock_elements(renderer, sc, &mut out);
            // While an app is dragged toward it, the Trash takes the search field's place.
            let trash = g.trash_tex.as_ref().zip(self.grade_trash_rect());
            if let Some((_, t)) = g.field_tex.as_ref().filter(|_| trash.is_none()) {
                out.extend(mem_alpha(renderer, self.grade_field_pos(), t, sc, a));
            }
            if let Some((_, t)) = &g.dots_tex {
                out.extend(mem_alpha(renderer, self.grade_dots_pos(), t, sc, a));
            }
            if let (Some((_, t)), Some(p)) = (&g.fdots_tex, self.grade_fdots_pos()) {
                out.extend(mem_alpha(renderer, p, t, sc, a));
            }
            let pos = self.grade_grid_pos();
            if let Some(fg) = g.fold_gpu.as_ref().filter(|_| g.fold_gpu_on) {
                // A folder open (or opening): the apps of its page as tiles of their own (cut
                // to the band; in the edit mode turned by the GPU, the dragged one in front),
                // the highlight, then the ready layers, moved and cut.
                if self.grade_has_jiggle() {
                    self.jiggle_elements(renderer, sc, g.alpha, &mut out);
                }
                for (t, at, crop, size, alpha) in self.grade_band_parts(false) {
                    out.extend(mem_part(renderer, at, t, sc, alpha * g.alpha, crop, size));
                }
                if let Some((t, at)) = self.grade_highlight() {
                    out.extend(mem_part(renderer, at, t, sc, g.alpha, None, (t.size.w as f32, t.size.h as f32)));
                }
                use crate::grade::FoldPart;
                for (part, at, crop, size, alpha) in self.fold_gpu_parts() {
                    let t = match part {
                        FoldPart::Rest => match &fg.rest {
                            Some(t) => t,
                            None => continue,
                        },
                        FoldPart::Tile => match &fg.tile {
                            Some((t, _)) => t,
                            None => continue,
                        },
                        FoldPart::Body => &fg.body,
                        FoldPart::Bottom => &fg.bottom,
                        FoldPart::Glow => &fg.glow,
                        FoldPart::Title => match &g.rename_tex {
                            Some((_, t)) => t,
                            None => continue,
                        },
                    };
                    out.extend(mem_part(renderer, at, t, sc, alpha * g.alpha, crop, size));
                }
                // Behind the band: the page's tiles, moved and dimmed.
                for (t, at, crop, size, alpha) in self.grade_band_parts(true) {
                    out.extend(mem_part(renderer, at, t, sc, alpha * g.alpha, crop, size));
                }
            } else if g.jiggle_on {
                self.jiggle_elements(renderer, sc, g.alpha, &mut out);
            }
            // Behind the dragged app (it goes over the Trash), over the grid.
            if let Some(((_, t), r)) = trash {
                out.extend(mem_alpha(renderer, (r.loc.x as i32, r.loc.y as i32).into(), t, sc, a));
            }
            // A search with nothing found: its message.
            if let Some((_, t)) = &g.grid_tex {
                out.extend(mem_alpha(renderer, pos, t, sc, a));
            }
            if let Some((_, t)) = &g.bg {
                out.extend(mem_alpha(renderer, (0, 0).into(), t, sc, a));
            }
            if g.alpha >= 1.0 && g.bg.is_some() {
                return out;
            }
        }
        // Painel de Widgets: por cima de tudo (menos do cursor), sobre a tela escurecida.
        let dash = &self.dashboard;
        if dash.alpha > 0.0 {
            let a = Some(dash.alpha);
            if let Some((_, t)) = &dash.button_tex {
                out.extend(mem_alpha(renderer, self.dash_button_pos(), t, sc, a));
            }
            if let (true, Some((_, t))) = (dash.bar, &dash.close_tex) {
                for w in dash.widgets.iter().rev() {
                    let c = glove_paint::widgets::CLOSE as i32;
                    out.extend(mem_alpha(renderer, (w.x - c / 2 + 2, w.y - c / 2 + 2).into(), t, sc, a));
                }
            }
            if let (true, Some((_, t))) = (dash.bar, &dash.bar_tex) {
                let (_, sh) = self.output_size();
                out.extend(mem_alpha(renderer, (0, sh - glove_paint::widgets::BAR_H as i32).into(), t, sc, a));
            }
            let m = glove_paint::widgets::M as i32;
            // The clock's hands, turned by the GPU over its face (the CPU draws nothing a second).
            let turn = dash.clock_parts.as_ref().filter(|_| !dash.turn_failed.get()).and_then(|p| Some((p, self.turn_program(renderer)?)));
            for w in dash.widgets.iter().rev() {
                if let (glove_paint::widgets::WidgetKind::Clock, Some(((_, parts), prog))) = (w.kind, &turn) {
                    let at = (w.x - m, w.y - m);
                    out.extend(mem_alpha(renderer, at.into(), &parts.glass, sc, a));
                    let (cx, cy) = glove_paint::widgets::clock_center();
                    let pivot = ((at.0 as f64 + cx as f64) * sc, (at.1 as f64 + cy as f64) * sc);
                    let n = crate::shell::local_now();
                    let angles = glove_paint::widgets::clock_angles(n.4, n.5, n.6);
                    // Second hand on top, the hour hand at the bottom.
                    for k in (0..parts.hands.len()).rev() {
                        let (tex, (px, py)) = &parts.hands[k];
                        let corner = (pivot.0 - *px as f64 * sc, pivot.1 - *py as f64 * sc);
                        out.extend(turned(renderer, prog, tex, corner, pivot, angles[k] as f64, 1.0, dash.alpha, sc, None));
                    }
                }
                if let Some((_, t)) = &w.tex {
                    out.extend(mem_alpha(renderer, (w.x - m, w.y - m).into(), t, sc, a));
                }
            }
            if let Some(d) = &dash.dim {
                out.push(GloveElement::Solid(SolidColorRenderElement::from_buffer(d, (0, 0), sc, 1.0, Kind::Unspecified)));
            }
        }
        // Ícones da mesa sendo arrastados: translúcidos, seguindo o mouse.
        if let Some(off) = self.desk_drag_offset() {
            for p in self.desk.drag.as_ref().map(|d| d.paths.as_slice()).unwrap_or_default() {
                if let (Some(i), Some((_, t))) = (self.desk.index_of(p), self.desk.texs.get(p)) {
                    out.extend(mem_alpha(renderer, self.desk.rects[i].loc + off, t, sc, Some(0.6)));
                }
            }
        }
        // Escolhendo a área de uma captura: a película fica por cima de tudo (menos do cursor),
        // e, logo atrás dela, a tela congelada do momento em que a seleção começou.
        self.region_elements(sc, &mut out);
        if self.region.is_some() {
            if let Some(f) = &self.freeze {
                out.extend(mem(renderer, (0, 0).into(), &f.tex, sc));
            }
        }

        // Tela de login: só as janelas (o app de login) sobre o papel de parede.
        if self.greeter {
            if !self.idle.screen_off {
                let origin = self.primary().and_then(|o| self.space.output_geometry(o)).map(|g| g.loc).unwrap_or_default();
                self.greeter_windows(renderer, origin, sc, &mut out);
                // The wallpaper of this monitor, blurred (the login app's window is clear).
                let own = self.primary().and_then(|o| self.wallpaper_of(&o.name()));
                if let Some(b) = own.or(c.wallpaper.as_ref()) {
                    out.extend(mem(renderer, (0, 0).into(), b, sc));
                }
            }
            return out;
        }

        // Troca de apps por cima de tudo (menos o cursor).
        if let (Some(s), Some((x, y))) = (&self.switcher, self.switcher_pos()) {
            if let Some(t) = &s.tex {
                out.extend(mem(renderer, (x, y).into(), t, sc));
            }
        }
        // As janelas do app (Alt+Tab): as miniaturas por cima do fundo da faixa.
        if let (Some(s), Some((x, y))) = (&self.win_switcher, self.win_switcher_pos()) {
            for (w, sl) in s.windows.iter().zip(&s.slots) {
                let r = Rectangle::new((x as f64 + sl[0] as f64, y as f64 + sl[1] as f64).into(), (sl[2] as f64, sl[3] as f64).into());
                self.push_scaled_window(renderer, w, r, sc, &mut out);
            }
            if let Some(t) = &s.tex {
                out.extend(mem(renderer, (x, y).into(), t, sc));
            }
        }
        // Tela apagada: nada (na sessão própria a tela nem recebe quadros).
        if self.idle.screen_off {
            return out;
        }
        // Bloqueada: só o painel de senha sobre o papel de parede; nenhuma janela.
        if let Some(l) = &self.lock {
            // O painel (no monitor do mouse; fora desta tela não aparece) e o papel desta
            // tela desfocado atrás.
            let origin = self.primary().and_then(|o| self.space.output_geometry(o)).map(|g| g.loc).unwrap_or_default();
            self.lock_elements(renderer, l, origin, sc, &mut out);
            if let Some((t, (w, h))) = self.primary().map(|o| o.name()).and_then(|n| l.bg.get(&n)) {
                out.extend(mem_scaled_alpha(renderer, (0.0, 0.0), (*w as f64, *h as f64), t, sc, None));
                return out;
            }
            if let Some(b) = &c.wallpaper {
                out.extend(mem(renderer, (0, 0).into(), b, sc));
            }
            return out;
        }

        // Iniciando sessão: o painel por cima; enquanto cobre, só o papel de parede embaixo.
        if let Some(s) = &self.startup {
            // The panel and its bar as pieces (the bar moves on the GPU: `startup_parts`).
            for (t, at, part, alpha) in self.startup_parts() {
                out.extend(mem_rect(renderer, at, t, sc, alpha, part));
            }
            if s.covering() {
                if let Some(b) = &c.wallpaper {
                    out.extend(mem(renderer, (0, 0).into(), b, sc));
                }
                self.startup_warm_gpu(renderer);
                return out;
            }
        }

        // Tela de encerramento: cobre tudo (menos o cursor).
        if let Some(e) = self.ending.as_ref().filter(|e| e.screen_since.is_some()) {
            let (w, h) = c.out_size;
            let (cx, cy) = glove_paint::chrome::ending_spinner_center(w as f32, h as f32);
            let half = glove_paint::chrome::ENDING_SPINNER / 2.0;
            if let Some(t) = &e.spinner {
                out.extend(mem(renderer, ((cx - half).round() as i32, (cy - half).round() as i32).into(), t, sc));
            }
            if let Some(t) = &e.bg {
                out.extend(mem(renderer, (0, 0).into(), t, sc));
            }
            return out;
        }

        // Central de avisos e os balões.
        if let Some((_, t)) = self.avisos.center.as_ref().and_then(|c| c.tex.as_ref()) {
            out.extend(mem(renderer, self.center_origin(), t, sc));
        }
        for (p, t, a) in self.bubble_draws() {
            out.extend(mem_alpha(renderer, p, t, sc, Some(a)));
        }
        // Aviso da troca de mesa virtual.
        if let (Some((_, t)), Some(p)) = (&self.mesas.hud, self.desk_hud_pos()) {
            out.extend(mem_alpha(renderer, p, t, sc, Some(self.mesas.hud_alpha)));
        }
        // Aviso de volume/brilho por cima de tudo (menos o cursor).
        if let Some((t, a)) = self.extras.osd.as_ref().and_then(|o| Some((o.tex.as_ref()?, o.alpha))) {
            out.extend(mem_alpha(renderer, self.osd_pos(), t, sc, Some(a)));
        }
        if self.search.open {
            if let Some(t) = &self.search.tex {
                let o = self.search_origin();
                let (mx, my) = glove_paint::chrome::quick_search_margin();
                out.extend(mem(renderer, (o.x - mx as i32, o.y - my as i32).into(), t, sc));
            }
        }
        if let Some(cp) = &self.control {
            if let Some(t) = &cp.tex {
                out.extend(mem(renderer, (cp.origin.x - glove_paint::chrome::MENU_SHADOW, cp.origin.y).into(), t, sc));
            }
        }
        if let Some(s) = &self.extras.slider {
            if let Some(t) = &s.tex {
                out.extend(mem(renderer, (s.origin.x - glove_paint::chrome::MENU_SHADOW, s.origin.y).into(), t, sc));
            }
        }
        if let Some(m) = &c.menu {
            // Submenus por cima do menu que os abriu.
            for lv in m.levels.iter().rev() {
                if let Some(b) = &lv.buffer {
                    out.extend(mem(renderer, lv.buffer_pos(), b, sc));
                }
            }
        }
        // A pilha de Downloads, acima do Dock (e embaixo do menu de um item dela).
        self.pilha_elements(renderer, sc, Point::from((0, 0)), None, &mut out);
        if let Some(fq) = &self.force_quit {
            if let Some(t) = &fq.tex {
                let m = glove_paint::chrome::FQ_SHADOW as i32;
                out.extend(mem(renderer, (fq.origin.x - m, fq.origin.y - m).into(), t, sc));
            }
        }
        let covered = self.fullscreen_cover();
        if let Some(b) = c.menubar.as_ref().filter(|_| !covered) {
            // Em tela cheia, a barra desce do alto (e sobe ao sair).
            let y = if c.fs { -(((1.0 - c.peek) * glove_paint::theme::MENUBAR_H as f32).round() as i32) } else { 0 };
            let principal = self.primary().and_then(|o| self.space.output_geometry(o));
            out.extend(mem_alpha(renderer, (0, y).into(), b, sc, self.bar_alpha(principal)));
        }
        // Menus e dicas de apps X11: por cima das janelas, na posição que o app escolheu.
        for w in self.x11_overlays.iter().rev() {
            let Some(x) = w.x11_surface() else { continue };
            let loc = self.x11_geometry(x).loc;
            out.extend(w.render_elements::<GloveElement>(renderer, loc.to_physical_precise_round(sc), Scale::from(sc), 1.0));
        }
        // Janelas indo para o Dock ou voltando e as miniaturas das minimizadas deste monitor
        // (com Todos os Apps aberto, já foram desenhadas junto com o Dock, por cima dele).
        if self.grade.alpha <= 0.0 {
            self.minimized_elements(renderer, sc, self.primary().and_then(|o| self.space.output_geometry(o)), &mut out);
        }
        if !covered && self.grade.alpha <= 0.0 {
            self.dock_elements(renderer, sc, &mut out);
        }

        let mut blur_jobs: Vec<crate::fundo::Job> = Vec::new();
        if self.expose.is_some() {
            self.expose_elements(renderer, sc, &mut out);
        } else {
        // Trocando de mesa virtual: as janelas novas entram de lado e as antigas saem.
        let slide = self.desk_slide_offsets();
        let (dx_in, dx_out) = slide.unwrap_or((0, 0));
        let outgoing: Vec<(&smithay::desktop::Window, Point<i32, Logical>)> = match (&self.mesas.slide, slide) {
            (Some(s), Some(_)) => s.out.iter().rev().map(|(w, l)| (w, *l + Point::from((dx_out, 0)))).collect(),
            _ => Vec::new(),
        };
        // The notes lie on the desk: they stay put while the desks slide.
        let incoming = self.space.elements().rev().filter_map(|w| self.space.element_location(w).map(|l| (w, if crate::shell::note_id(w).is_some() { l } else { l + Point::from((dx_in, 0)) })));
        self.closing_elements(renderer, (0, 0).into(), sc, &mut out);
        for (w, loc) in incoming.collect::<Vec<_>>().into_iter().chain(outgoing) {
            // Voltando do Dock: desenhada pela animação, acima.
            if self.min_animating(w) {
                continue;
            }
            // Gliding to a new size or place: stretched onto the frame of the moment.
            if let Some(mut r) = self.geo_anim_rect(w) {
                if let Some(real) = self.space.element_location(w) {
                    r.loc += (loc - real).to_f64();
                }
                self.push_stretched_window(renderer, w, r, sc, &mut out);
                continue;
            }
            let first = out.len();
            out.extend(self.window_elements(renderer, w, loc, sc));
            if let Some(b) = self.video_buttons_element(renderer, w, loc + w.geometry().loc, sc) {
                out.insert(first, b);
            }
            let insert_at = out.len();
            if let Some(deco) = w.user_data().get::<RefCell<Deco>>() {
                let d = deco.borrow();
                let top = (loc.x, loc.y - TITLE_H);
                if let Some(t) = &d.title {
                    out.extend(mem(renderer, top.into(), t, sc));
                }
                for (sx, sy, s) in &d.shadows {
                    out.extend(mem(renderer, (top.0 + sx, top.1 + sy).into(), s, sc));
                }
            }
            // A translucent window asking for its background blurred (`fundo`): done when the
            // scene is whole (what is behind it comes later in the list).
            if crate::fundo::region_of(w).is_some() {
                blur_jobs.push(crate::fundo::Job { window: w.clone(), insert_at, below_from: out.len(), origin: loc - w.geometry().loc, monitor: (0, 0) });
            }
        }
        }

        // Mesa: o retângulo de escolher por cima dos ícones.
        if let (Some((a, b)), Some((_, t))) = (self.desk.rubber, &self.desk.rubber_tex) {
            out.extend(mem(renderer, (a.x.min(b.x).round() as i32, a.y.min(b.y).round() as i32).into(), t, sc));
        }
        for (it, r) in self.desk.items.iter().zip(&self.desk.rects) {
            if let Some((_, t)) = self.desk.texs.get(&it.path) {
                out.extend(mem(renderer, r.loc, t, sc));
            }
        }
        // O papel da tela principal (o próprio dela, animado ou não).
        let own = self.primary().and_then(|o| self.wallpaper_of(&o.name()));
        if let Some(b) = own.or(c.wallpaper.as_ref()) {
            out.extend(mem(renderer, (0, 0).into(), b, sc));
        }
        self.blur_behind(renderer, sc, &mut out, blur_jobs, (0, 0));
        out
    }

    /// The blurred backgrounds of `jobs` put into `out`, each right behind its window (the
    /// frontmost last, so that it blurs the ones behind with theirs).
    fn blur_behind(&self, renderer: &mut GlesRenderer, sc: f64, out: &mut Vec<GloveElement>, mut jobs: Vec<crate::fundo::Job>, monitor: (i32, i32)) {
        let mut caches = self.blur_caches.borrow_mut();
        jobs.sort_by_key(|j| std::cmp::Reverse(j.insert_at));
        for j in &jobs {
            let Some((el, _)) = crate::fundo::blurred_behind(renderer, &mut caches, sc, out, j) else { continue };
            let modo = self.corner_mode(&j.window);
            let rounder = self.rounder(renderer, modo.is_some());
            let geo = j.window.geometry();
            let win = Rectangle::<i32, Logical>::new(j.origin + geo.loc, geo.size).to_physical_precise_round(sc);
            let el = match (&rounder, modo) {
                (Some(p), Some((cantos, raio))) => match crate::cantos::Rounded::wrap(el, p, win, sc, cantos, raio) {
                    Ok(r) => GloveElement::RoundedTexture(r),
                    Err(e) => GloveElement::Texture(e),
                },
                _ => GloveElement::Texture(el),
            };
            out.insert(j.insert_at.min(out.len()), el);
        }
        crate::fundo::sweep(&mut caches, monitor);
    }
}

impl Glove {
    /// Janelas no Exposé: encolhidas e movidas conforme a animação; fundo escurecido.
    fn expose_elements(&self, renderer: &mut GlesRenderer, sc: f64, out: &mut Vec<GloveElement>) {
        use smithay::backend::renderer::element::Kind;
        let Some(e) = &self.expose else { return };
        // O × de fechar, no canto da janela sob o mouse (na frente de tudo).
        if let (Some(i), Some((_, t))) = (e.close_shown(), &e.close_tex) {
            let r = crate::expose::close_rect(e.shown(i));
            out.extend(mem(renderer, (r.loc.x.round() as i32, r.loc.y.round() as i32).into(), t, sc));
        }
        // Título da janela sob o mouse, no meio dela.
        if let (Some((i, t)), Some(_)) = (&e.label, e.hover) {
            let r = e.current(*i);
            let x = (r.loc.x + (r.size.w - t.size.w as f64) / 2.0).round() as i32;
            let y = (r.loc.y + r.size.h / 2.0 - t.size.h as f64 / 2.0).round() as i32;
            out.extend(mem(renderer, (x, y).into(), t, sc));
        }
        // A janela arrastada fica por cima de tudo, até da faixa.
        let dragged = e.drag.filter(|d| d.3).map(|d| d.0);
        if let Some(i) = dragged {
            self.push_scaled_window(renderer, &e.items[i].window, e.shown(i), sc, out);
        }
        // Faixa das mesas virtuais: em cada miniatura, as janelas da mesa sobre o fundo.
        let rects = self.expose_desk_rects();
        if !rects.is_empty() {
            let (sw, _) = self.output_size();
            for (d, r) in rects.iter().enumerate() {
                let k = r.size.w / sw as f64;
                for (w, loc) in self.desk_windows(d).into_iter().rev() {
                    let top = crate::shell::deco_top(&w) as f64;
                    let size = w.geometry().size;
                    let fr = Rectangle::new((r.loc.x + loc.x as f64 * k, r.loc.y + (loc.y as f64 - top) * k).into(), (size.w as f64 * k, (size.h as f64 + top) * k).into());
                    self.push_scaled_window(renderer, &w, fr, sc, out);
                }
                if let Some(b) = &self.chrome.wallpaper {
                    self.push_scaled_tex(renderer, b, *r, sc, out);
                }
            }
            if let Some((_, o, t)) = &e.strip {
                out.extend(mem(renderer, *o, t, sc));
            }
        }
        for w in self.space.elements().rev() {
            let Some(i) = e.item_of(w) else { continue };
            if Some(i) == dragged {
                continue;
            }
            self.push_scaled_window(renderer, w, e.current(i), sc, out);
        }
        // Trocando de mesa: as da mesa que ficou saem pelo outro lado.
        for (w, r) in e.leaving_desk() {
            self.push_scaled_window(renderer, &w, r, sc, out);
        }
        // Fundo escurecido (menos no modo mesa); no modo app, as outras janelas ficam embaixo dele.
        // The notes lie on the desk: in the desk mode they stay in view, where they are.
        let desk_mode = e.mode == crate::expose::ExposeMode::Desktop;
        if !desk_mode {
            out.push(GloveElement::Solid(SolidColorRenderElement::from_buffer(&e.dim, (0, 0), sc, 1.0, Kind::Unspecified)));
        }
        {
            for w in self.space.elements().rev() {
                if e.item_of(w).is_some() || (desk_mode && crate::shell::note_id(w).is_none()) {
                    continue;
                }
                let Some(loc) = self.space.element_location(w) else { continue };
                out.extend(self.window_elements(renderer, w, loc, sc));
                if let Some(deco) = w.user_data().get::<RefCell<Deco>>() {
                    if let Some(t) = &deco.borrow().title {
                        out.extend(mem(renderer, (loc.x, loc.y - TITLE_H).into(), t, sc));
                    }
                }
            }
        }
    }

    /// Desenha a textura encolhida (ou esticada) para caber em `r`.
    fn push_scaled_tex(&self, renderer: &mut GlesRenderer, t: &Tex, r: Rectangle<f64, Logical>, sc: f64, out: &mut Vec<GloveElement>) {
        use smithay::backend::renderer::element::Kind;
        if t.size.w <= 0 {
            return;
        }
        let s = r.size.w / t.size.w as f64;
        let o = Point::<f64, Logical>::from((r.loc.x, r.loc.y)).to_physical(sc).to_i32_round();
        if let Some(buf) = t.upload(renderer) {
            let src = Rectangle::from_size((t.px.0 as f64, t.px.1 as f64).into());
            let el = TextureRenderElement::from_texture_buffer(o.to_f64(), &buf, None, Some(src), Some(t.size), Kind::Unspecified);
            out.push(GloveElement::ScaledTexture(RescaleRenderElement::from_element(el, o, s)));
        }
    }

    /// Desenha a janela (com a barra de título) encolhida para caber em `r`
    /// (a moldura inteira, na mesma proporção).
    /// On the monitor `area`: the windows going to its Dock or coming back, and the live
    /// thumbnails of the windows minimized there (with the app icon in the corner). Drawn
    /// relative to the monitor (the main one is at the origin of the space).
    fn minimized_elements(&self, renderer: &mut GlesRenderer, sc: f64, area: Option<Rectangle<i32, Logical>>, out: &mut Vec<GloveElement>) {
        let Some(area) = area else { return };
        let main = Some(area) == self.primary().and_then(|o| self.space.output_geometry(o));
        let shift = if main { Point::<f64, Logical>::from((0.0, 0.0)) } else { area.loc.to_f64() };
        let move_r = |r: Rectangle<f64, Logical>| Rectangle::new(r.loc - shift, r.size);
        // On this monitor: the one nearest to the middle of `r` (the place in an auto-hiding
        // Dock is just past the edge of the screen, outside every monitor).
        let outputs: Vec<Rectangle<i32, Logical>> = self.space.outputs().filter_map(|o| self.space.output_geometry(o)).collect();
        let here = |r: Rectangle<f64, Logical>| {
            let mid: Point<f64, Logical> = (r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0).into();
            let dist = |a: &Rectangle<i32, Logical>| {
                let a = a.to_f64();
                let dx = (a.loc.x - mid.x).max(mid.x - (a.loc.x + a.size.w)).max(0.0);
                let dy = (a.loc.y - mid.y).max(mid.y - (a.loc.y + a.size.h)).max(0.0);
                dx * dx + dy * dy
            };
            outputs.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))).map_or(main, |a| *a == area)
        };
        // Going or coming: on the monitor of the window (its Dock is on the same one).
        for a in &self.min_anims {
            // By the place in the Dock (the window flies to the Dock of its monitor, or to
            // the main one when its monitor has none).
            let slot = self.restore_slots.iter().find(|(x, _)| x == &a.window).map(|(_, r)| *r).or_else(|| self.dock_slot(&a.window));
            if !slot.map_or(main, here) {
                continue;
            }
            if let Some((frame, slot, p)) = self.genie_params(&a.window) {
                self.push_genie_window(renderer, &a.window, move_r(frame), move_r(slot), p, sc, out);
            } else if let Some(r) = self.min_anim_rect(&a.window) {
                self.push_scaled_window(renderer, &a.window, move_r(r), sc, out);
            }
        }
        // With the auto-hiding Dock revealed on another monitor, they do not show here.
        if !self.dock_shown_on(Some(area)) {
            return;
        }
        let ox = shift.x.round() as i32;
        let oy = shift.y.round() as i32;
        for (w, (x, y), size, t) in &self.badge_places {
            let r = Rectangle::new((*x as f64, *y as f64).into(), (1.0, 1.0).into());
            if !self.min_animating(w) && here(r) {
                // At the size of now: the picture may be the larger one of the magnification.
                let s = *size as f64;
                out.extend(mem_scaled_alpha(renderer, ((*x - ox) as f64, (*y - oy) as f64), (s, s), t, sc, None));
            }
        }
        for (w, _) in &self.minimized {
            if self.min_animating(w) {
                continue;
            }
            if let Some(r) = self.thumbnail_rect(w).filter(|r| here(*r)) {
                self.push_scaled_window(renderer, w, move_r(r), sc, out);
            }
        }
    }

    fn push_scaled_window(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, r: Rectangle<f64, Logical>, sc: f64, out: &mut Vec<GloveElement>) {
        use smithay::backend::renderer::element::Kind;
        // The size the window says it has; when what it draws is much bigger (Chromium and
        // Electron apps, like VS Code, after a monitor with another scale), what it draws:
        // the picture always fits the place (it covered the next icons of the Dock).
        let declared = w.geometry();
        let drawn = w.bbox();
        let (frame_w, geo) = if drawn.size.w as f64 > declared.size.w as f64 * 1.25 { (drawn.size.w as f64, drawn.loc.to_f64()) } else { (declared.size.w as f64, declared.loc.to_f64()) };
        if frame_w <= 0.0 {
            return;
        }
        let s = (r.size.w / frame_w).max(0.01);
        let top = crate::shell::deco_top(w) as f64;
        // Conteúdo: desenhado num ponto P e encolhido em volta dele.
        let px = r.loc.x - geo.x * s;
        let py = r.loc.y + top * s - geo.y * s;
        let origin = Point::<f64, Logical>::from((px, py)).to_physical(sc).to_i32_round();
        let surf = w.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(renderer, origin, Scale::from(sc), 1.0);
        // Os cantos arredondados de sempre, encolhidos junto com a janela.
        let modo = self.corner_mode(w);
        let rounder = self.rounder(renderer, modo.is_some());
        let win = Rectangle::<f64, Logical>::new((r.loc.x, r.loc.y + top * s).into(), (frame_w * s, w.geometry().size.h as f64 * s).into()).to_physical(sc).to_i32_round();
        out.extend(surf.into_iter().map(|el| {
            let el = RescaleRenderElement::from_element(el, origin, s);
            match (&rounder, modo) {
                (Some(p), Some((cantos, raio))) => match crate::cantos::Rounded::wrap(el, p, win, sc, cantos, raio * s) {
                    Ok(r) => GloveElement::RoundedScaled(r),
                    Err(e) => GloveElement::Scaled(e),
                },
                _ => GloveElement::Scaled(el),
            }
        }));
        // A window with its background blurred (`fundo`): the last blurred background, shrunk
        // with it (what is behind it here is not what the blur was made of, but frosted glass
        // is what it shows).
        out.extend(self.kept_blur(renderer, w, (px, py), (s, s), win, sc, s));
        if let Some(deco) = w.user_data().get::<RefCell<Deco>>() {
            if let Some(t) = &deco.borrow().title {
                let o = Point::<f64, Logical>::from((r.loc.x, r.loc.y)).to_physical(sc).to_i32_round();
                if let Some(buf) = t.upload(renderer) {
                    let src = Rectangle::from_size((t.px.0 as f64, t.px.1 as f64).into());
                    let el = TextureRenderElement::from_texture_buffer(o.to_f64(), &buf, None, Some(src), Some(t.size), Kind::Unspecified);
                    out.push(GloveElement::ScaledTexture(RescaleRenderElement::from_element(el, o, s)));
                }
            }
        }
    }

    /// The last blurred background of `w` (`fundo::kept`), for a window drawn moved and
    /// scaled by `k` from the point `p` (logical) instead of in its place: nothing blurred
    /// again. `None`: no blur asked or none made yet.
    #[allow(clippy::too_many_arguments)]
    fn kept_blur(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, p: (f64, f64), k: (f64, f64), win: Rectangle<i32, smithay::utils::Physical>, sc: f64, radius_k: f64) -> Option<GloveElement> {
        use smithay::backend::renderer::element::Kind;
        let surface = w.toplevel().map(|t| t.wl_surface().clone())?;
        // The region it asks now (a window gliding to another size has asked the new one):
        // the blurred picture kept is stretched over it.
        let br = crate::fundo::region(&surface)?;
        let (tex, id, _) = crate::fundo::kept(&mut self.blur_caches.borrow_mut(), &surface)?;
        let o = Point::<f64, Logical>::from((p.0 + br.loc.x as f64 * k.0, p.1 + br.loc.y as f64 * k.1));
        let size = smithay::utils::Size::<i32, Logical>::from(((br.size.w as f64 * k.0).round().max(1.0) as i32, (br.size.h as f64 * k.1).round().max(1.0) as i32));
        let ts = smithay::backend::renderer::Texture::size(&tex);
        let src = Rectangle::<f64, Logical>::from_size((ts.w as f64, ts.h as f64).into());
        let el = TextureRenderElement::from_static_texture(id, renderer.context_id(), o.to_physical(sc), tex, 1, smithay::utils::Transform::Normal, None, Some(src), Some(size), None, Kind::Unspecified);
        let modo = self.corner_mode(w);
        Some(match (self.rounder(renderer, modo.is_some()), modo) {
            (Some(pr), Some((cantos, raio))) => match crate::cantos::Rounded::wrap(el, &pr, win, sc, cantos, raio * radius_k) {
                Ok(r) => GloveElement::RoundedTexture(r),
                Err(e) => GloveElement::Texture(e),
            },
            _ => GloveElement::Texture(el),
        })
    }

    /// A window gliding to a new size or place (`geoanim`): what it has drawn, its title
    /// bar and its shadow stretched by the GPU onto the frame `r` (with the title bar; the
    /// bar keeps its height). Nothing is drawn again: the same textures, another size.
    fn push_stretched_window(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, r: Rectangle<f64, Logical>, sc: f64, out: &mut Vec<GloveElement>) {
        let geo = w.geometry();
        if geo.size.w <= 0 || geo.size.h <= 0 {
            return;
        }
        let top = crate::shell::deco_top(w) as f64;
        let (kx, ky) = ((r.size.w / geo.size.w as f64).max(0.01), ((r.size.h - top).max(1.0) / geo.size.h as f64).max(0.01));
        // The surfaces: drawn at a point P and stretched around it.
        let px = r.loc.x - geo.loc.x as f64 * kx;
        let py = r.loc.y + top - geo.loc.y as f64 * ky;
        let origin = Point::<f64, Logical>::from((px, py)).to_physical(sc).to_i32_round();
        let surf = w.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(renderer, origin, Scale::from(sc), 1.0);
        let modo = self.corner_mode(w);
        let rounder = self.rounder(renderer, modo.is_some());
        let win = Rectangle::<f64, Logical>::new((r.loc.x, r.loc.y + top).into(), (r.size.w, (r.size.h - top).max(1.0)).into()).to_physical(sc).to_i32_round();
        out.extend(surf.into_iter().map(|el| {
            let el = RescaleRenderElement::from_element(el, origin, Scale::from((kx, ky)));
            match (&rounder, modo) {
                (Some(p), Some((cantos, raio))) => match crate::cantos::Rounded::wrap(el, p, win, sc, cantos, raio) {
                    Ok(r) => GloveElement::RoundedScaled(r),
                    Err(e) => GloveElement::Scaled(e),
                },
                _ => GloveElement::Scaled(el),
            }
        }));
        // Its blurred background, stretched with it (`fundo`).
        out.extend(self.kept_blur(renderer, w, (px, py), (kx, ky), win, sc, 1.0));
        let Some(deco) = w.user_data().get::<RefCell<Deco>>() else { return };
        let d = deco.borrow();
        // The bar and the shadow were painted for the size the window has now.
        let Some(t) = &d.title else { return };
        let painted = (t.size.w.max(1) as f64, (geo.size.h as f64 + top).max(1.0));
        let (fx, fy) = (r.size.w / painted.0, r.size.h / painted.1);
        out.extend(mem_scaled_alpha(renderer, (r.loc.x, r.loc.y), (r.size.w, t.size.h as f64), t, sc, None));
        for (sx, sy, s) in &d.shadows {
            out.extend(mem_scaled_alpha(renderer, (r.loc.x + *sx as f64 * fx, r.loc.y + *sy as f64 * fy), (s.size.w as f64 * fx, s.size.h as f64 * fy), s, sc, None));
        }
    }

    /// Efeito Lâmpada Mágica: a foto da janela deformada pela placa de vídeo. Os lados
    /// se curvam num funil até o ícone e a janela escorre por ele (`p`: 0 = na tela,
    /// 1 = no Dock). Cada pixel acha de onde vem na janela (curvas lisas, sem degraus).
    fn push_genie_window(&self, renderer: &mut GlesRenderer, w: &smithay::desktop::Window, frame: Rectangle<f64, Logical>, slot: Rectangle<f64, Logical>, p: f64, sc: f64, out: &mut Vec<GloveElement>) {
        use smithay::backend::renderer::element::Kind;
        let Some(a) = self.min_anims.iter().find(|a| &a.window == w) else { return };
        // A foto da janela (barra de título + conteúdo), uma vez só por animação.
        if a.snapshot.borrow().is_none() {
            let (tw, th) = ((frame.size.w * sc).round() as i32, (frame.size.h * sc).round() as i32);
            if tw <= 0 || th <= 0 {
                return;
            }
            let Ok(mut tex) = renderer.create_buffer(Fourcc::Abgr8888, (tw, th).into()) else { return };
            let mut els: Vec<GloveElement> = Vec::new();
            let deco = crate::shell::deco_top(w);
            let geo = w.geometry().loc;
            let origin = Point::<i32, Logical>::from((-geo.x, deco - geo.y)).to_physical_precise_round(sc);
            els.extend(w.render_elements::<GloveElement>(renderer, origin, Scale::from(sc), 1.0));
            if let Some(deco_cell) = w.user_data().get::<RefCell<Deco>>() {
                if let Some(t) = &deco_cell.borrow().title {
                    els.extend(mem(renderer, (0, 0).into(), t, sc));
                }
            }
            {
                let Ok(mut fb) = renderer.bind(&mut tex) else { return };
                let mut dt = OutputDamageTracker::new((tw, th), sc, Transform::Normal);
                if dt.render_output(renderer, &mut fb, 0, &els, [0.0, 0.0, 0.0, 0.0]).is_err() {
                    return;
                }
            }
            *a.snapshot.borrow_mut() = Some(tex);
        }
        let Some(tex) = a.snapshot.borrow().clone() else { return };
        let mut cache = self.effects.borrow_mut();
        if cache.genie.is_none() {
            let names = [
                UniformName::new("fr", UniformType::_4f),
                UniformName::new("sl", UniformType::_4f),
                UniformName::new("anim", UniformType::_2f),
                UniformName::new("bx", UniformType::_2f),
                UniformName::new("dir", UniformType::_1f),
            ];
            match renderer.compile_custom_texture_shader(GENIE_SHADER, &names) {
                Ok(pr) => cache.genie = Some(pr),
                Err(e) => {
                    tracing::warn!("Lâmpada Mágica não compilou: {e:?}");
                    return;
                }
            }
        }
        let Some(program) = cache.genie.clone() else { return };
        drop(cache);
        let smooth = |t: f64| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // Duas fases (p é o tempo, sem suavizar): primeiro o funil, só a parte de baixo
        // (~100 ms, o topo parado), depois a janela é sugada para o ícone, acelerando.
        let cut = crate::minimize::GENIE_FUNNEL_MS as f64 / crate::minimize::GENIE_MS as f64;
        let bend = smooth(p / cut);
        let q = ((p - cut) / (1.0 - cut)).clamp(0.0, 1.0);
        let slide = q * q * (3.0 - 2.0 * q);
        // Área que a animação ocupa: da janela até o ícone.
        let bb = frame.merge(slot);
        let bb = Rectangle::new((bb.loc.x.floor() - 2.0, bb.loc.y.floor() - 2.0).into(), (bb.size.w.ceil() + 4.0, bb.size.h.ceil() + 4.0).into());
        let rel = |r: Rectangle<f64, Logical>| ((r.loc.x - bb.loc.x) as f32, (r.loc.y - bb.loc.y) as f32, r.size.w as f32, r.size.h as f32);
        // Dock nas laterais: a janela e o ícone no espaço girado em que o Dock fica embaixo
        // (à direita, x e y trocados; à esquerda, também espelhado).
        let bw = bb.size.w as f32;
        let (dir, girar): (f32, Box<dyn Fn((f32, f32, f32, f32)) -> (f32, f32, f32, f32)>) = match self.chrome.dock_side {
            glove_paint::chrome::DockSide::Bottom => (0.0, Box::new(|r| r)),
            glove_paint::chrome::DockSide::Left => (1.0, Box::new(move |(x, y, w, h)| (y, bw - (x + w), h, w))),
            glove_paint::chrome::DockSide::Right => (2.0, Box::new(|(x, y, w, h)| (y, x, h, w))),
        };
        let (fx, fy, fw, fh) = girar(rel(frame));
        let (sx, sy, sw, sh) = girar(rel(slot));
        let size = smithay::backend::renderer::Texture::size(&tex);
        let src = Rectangle::from_size((size.w as f64, size.h as f64).into());
        let el = TextureRenderElement::from_static_texture(
            Id::new(),
            renderer.context_id(),
            bb.loc.to_physical(sc),
            tex,
            1,
            Transform::Normal,
            None,
            Some(src),
            Some(smithay::utils::Size::from((bb.size.w.round() as i32, bb.size.h.round() as i32))),
            None,
            Kind::Unspecified,
        );
        let uniforms = vec![
            Uniform::new("fr", [fx, fy, fw, fh]),
            Uniform::new("sl", [sx, sy, sw, sh]),
            Uniform::new("anim", [bend as f32, slide as f32]),
            Uniform::new("bx", [bb.size.w as f32, bb.size.h as f32]),
            Uniform::new("dir", dir),
        ];
        out.push(GloveElement::Shader(TextureShaderElement::new(el, program, uniforms)));
    }

    /// All Apps on the GPU: each tile moved (and turned in the edit mode) by the GPU (see
    /// `grade_build_tiles`), with the highlight under the item of the mouse.
    /// The Downloads stack on a screen that starts at `origin` (logical): the grid's
    /// picture, or the fan's pieces, each turned on the GPU (only the small pictures of the
    /// labels and icons go to the GPU, once; each frame only moves and turns them). `area`
    /// (the screen, logical) leaves out what is not on it.
    fn pilha_elements(&self, renderer: &mut GlesRenderer, sc: f64, origin: Point<i32, Logical>, area: Option<Rectangle<i32, Logical>>, out: &mut Vec<GloveElement>) {
        let Some(p) = self.pilha.as_ref() else { return };
        if let Some((at, t)) = self.pilha_tex_pos() {
            let r = Rectangle::<i32, Logical>::new(at, ((t.px.0 as f64 / sc) as i32, (t.px.1 as f64 / sc) as i32).into());
            if area.is_none_or(|a| r.overlaps(a)) {
                out.extend(mem(renderer, at - origin, t, sc));
            }
            return;
        }
        if p.pieces.is_empty() {
            return;
        }
        let program = self.turn_program(renderer);
        let m = glove_paint::chrome::STACK_SHADOW as f64;
        // The fan's corner (with the shadow margin) on this screen, in pixels.
        let base = ((p.origin.x - origin.x) as f64 - m, (p.origin.y - origin.y) as f64 - m);
        let screen = area.map(|a| (a.size.w as f64 * sc, a.size.h as f64 * sc));
        // Top piece first (the first in the list is drawn on top).
        for slot in p.pieces.iter().rev() {
            let Some(tex) = p.piece_tex.get(&slot.id) else { continue };
            let k = f32::from_bits(slot.id.1) as f64;
            let zoom = sc / k;
            let (tw, th) = (tex.px.0 as f64, tex.px.1 as f64);
            let at = ((base.0 + slot.at.0 as f64) * sc, (base.1 + slot.at.1 as f64) * sc);
            let piv = ((base.0 + slot.pivot.0 as f64) * sc, (base.1 + slot.pivot.1 as f64) * sc);
            let a = (slot.deg as f64).to_radians();
            match &program {
                Some(prog) => out.extend(turned(renderer, prog, tex, at, piv, a, zoom, slot.alpha, sc, screen)),
                // Without the program: the pieces straight, in their places.
                None => out.extend(mem_part(renderer, ((at.0 / sc) as f32, (at.1 / sc) as f32), tex, sc, slot.alpha, None, ((tw / k) as f32, (th / k) as f32))),
            }
        }
    }

    fn jiggle_elements(&self, renderer: &mut GlesRenderer, sc: f64, alpha: f32, out: &mut Vec<GloveElement>) {
        let program = {
            let mut cache = self.effects.borrow_mut();
            cache
                .jiggle
                .get_or_insert_with(|| {
                    let names = [UniformName::new("size", UniformType::_2f), UniformName::new("center", UniformType::_2f), UniformName::new("angle", UniformType::_1f), UniformName::new("zoom", UniformType::_1f)];
                    renderer.compile_custom_texture_shader(JIGGLE_SHADER, &names).map_err(|e| tracing::warn!("balanço dos ícones não compilou: {e:?}")).ok()
                })
                .clone()
        };
        let (parts, merge) = self.grade_jiggle_parts();
        for (tex, at, angle, zoom, a, center) in parts {
            let Some(buf) = tex.upload(renderer) else { continue };
            let loc = Point::<f64, Logical>::from((at.0 as f64, at.1 as f64)).to_physical(sc);
            let src = Rectangle::from_size((tex.px.0 as f64, tex.px.1 as f64).into());
            let el = TextureRenderElement::from_texture_buffer((loc.x.round(), loc.y.round()), &buf, Some(a * alpha), Some(src), Some(tex.size), Kind::Unspecified);
            // Still (not turned nor grown): a plain texture, the same element each frame, so
            // only what moved is drawn again (the shader makes a new element each frame).
            let still = angle == 0.0 && zoom == 1.0;
            match program.as_ref().filter(|_| !still) {
                Some(p) => {
                    let uniforms = vec![
                        Uniform::new("size", [tex.px.0 as f32, tex.px.1 as f32]),
                        Uniform::new("center", [center.0, center.1]),
                        Uniform::new("angle", angle.to_radians()),
                        Uniform::new("zoom", zoom),
                    ];
                    out.push(GloveElement::Shader(TextureShaderElement::new(el, p.clone(), uniforms)));
                }
                // Still, or without the program: the tile in its place.
                None => out.push(GloveElement::Texture(el)),
            }
        }
        if let Some((t, at)) = merge {
            out.extend(mem_part(renderer, at, t, sc, alpha, None, (t.size.w as f32, t.size.h as f32)));
        }
        if let Some((t, at)) = self.grade_highlight() {
            out.extend(mem_part(renderer, at, t, sc, alpha, None, (t.size.w as f32, t.size.h as f32)));
        }
    }

    fn cursor_elements(&self, renderer: &mut GlesRenderer, sc: f64, out: &mut Vec<GloveElement>) {
        self.cursor_elements_at(renderer, sc, Point::from((0, 0)), out);
    }

    /// Cursor numa tela que começa em `origin` (lógico).
    pub fn cursor_elements_at(&self, renderer: &mut GlesRenderer, sc: f64, origin: Point<i32, Logical>, out: &mut Vec<GloveElement>) {
        use smithay::input::pointer::{CursorImageStatus, CursorImageSurfaceData};
        // Hidden while typing (`typing_hide`).
        if self.typing_hide || self.game_cursor_hidden || self.nearby.away() {
            return;
        }
        // The mouse held in place by an app (a game reading only how it moves): the arrow
        // would stand still in the middle of the game, so none — whatever cursor the game
        // asked for (a game under Wine can leave the system's arrow on).
        if self.pointer_constrained_locked() {
            return;
        }
        let pos = self.pointer_pos - origin.to_f64();
        // App sem responder sob o mouse: cursor de espera, girando.
        // Over a game, its own arrow stays: no Glove arrows in its place (a game loading
        // does not answer for a while; it is not hung).
        let game = self.game_mode_on();
        if self.wait_cursor.shown && !game {
            if let Some(t) = &self.wait_cursor.tex {
                let half = glove_paint::chrome::WAIT_CURSOR_SIZE as f64 / 2.0;
                let loc = Point::<f64, Logical>::from((pos.x - half, pos.y - half));
                if let Some(buf) = t.upload(renderer) {
                    let src = Rectangle::from_size((t.px.0 as f64, t.px.1 as f64).into());
                    out.push(GloveElement::Texture(TextureRenderElement::from_texture_buffer(loc.to_physical(sc), &buf, None, Some(src), Some(t.size), Kind::Cursor)));
                }
                return;
            }
        }
        // Arrastando entre apps: o ícone do app, colado ao cursor (antes dele na lista = por cima).
        if let Some(icon) = self.dnd_icon.as_ref().filter(|i| smithay::reexports::wayland_server::Resource::is_alive(*i)) {
            // Where the app placed it (the offset of its surface: the item held at the point
            // where it was grabbed); without one, a little below and right of the arrow.
            let delta = smithay::wayland::compositor::with_states(icon, |s| s.cached_state.get::<smithay::wayland::compositor::SurfaceAttributes>().current().buffer_delta);
            let off = delta.map_or((6.0, 6.0), |d| (d.x as f64, d.y as f64));
            let loc = (pos + Point::<f64, Logical>::from(off)).to_physical(sc).to_i32_round();
            out.extend(render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(renderer, icon, loc, sc, 0.9, Kind::Cursor).into_iter().map(GloveElement::Surface));
        }
        // The other computer, that sees this desk, draws it there.
        if self.far_desk() && self.nearby.arrow_apart() {
            return;
        }
        // Na borda de uma janela (ou redimensionando): a seta de duas pontas, no
        // lugar do cursor que o app tiver pedido.
        if let Some(t) = self.resize_cursor().filter(|_| !game).and_then(|i| self.resize_cursors[i].as_ref()) {
            let k = self.config.access.cursor_size.clamp(1.0, 4.0) as f64;
            let half = glove_paint::cursors::SIDE as f64 * k / 2.0;
            let loc = Point::<f64, Logical>::from((pos.x - half, pos.y - half));
            if let Some(buf) = t.upload(renderer) {
                let src = Rectangle::from_size((t.px.0 as f64, t.px.1 as f64).into());
                out.push(GloveElement::Texture(TextureRenderElement::from_texture_buffer(loc.to_physical(sc), &buf, None, Some(src), Some(t.size), Kind::Cursor)));
                return;
            }
        }
        match &self.cursor_status {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(surface) => {
                let hotspot = smithay::wayland::compositor::with_states(surface, |s| {
                    s.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap().hotspot).unwrap_or_default()
                });
                // Cursor maior (Acesso Universal): o dos apps também cresce.
                let k = self.config.access.cursor_size.clamp(1.0, 4.0) as f64;
                let loc = (pos - hotspot.to_f64().upscale(k)).to_physical(sc).to_i32_round();
                out.extend(
                    render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(renderer, surface, loc, sc * k, 1.0, Kind::Cursor)
                        .into_iter()
                        .map(GloveElement::Surface),
                );
            }
            CursorImageStatus::Named(icon) => out.extend(self.named_cursor(renderer, *icon, pos, sc)),
        }
    }

    /// One of the cursors of Glove, that clicks at `pos`.
    pub fn named_cursor(&self, renderer: &mut GlesRenderer, icon: smithay::input::pointer::CursorIcon, pos: Point<f64, Logical>, sc: f64) -> Option<GloveElement> {
        let shape = cursor_shape(icon);
        let tex = match shape {
            glove_paint::cursors::Shape::Arrow => self.cursor_tex.as_ref(),
            s => self.named_cursors.get(&s).or(self.cursor_tex.as_ref()),
        }?;
        let (hx, hy) = if self.named_cursors.contains_key(&shape) { shape.hotspot() } else { glove_paint::cursors::Shape::Arrow.hotspot() };
        let k = self.config.access.cursor_size.clamp(1.0, 4.0) as f64;
        cursor_tex(renderer, tex, (pos.x - hx as f64 * k, pos.y - hy as f64 * k).into(), tex.size, sc)
    }
}

/// The picture of a cursor, with its corner at `at`.
pub fn cursor_tex(renderer: &mut GlesRenderer, t: &crate::shell::Tex, at: Point<f64, Logical>, size: smithay::utils::Size<i32, Logical>, sc: f64) -> Option<GloveElement> {
    let buf = t.upload(renderer)?;
    let src = Rectangle::from_size((t.px.0 as f64, t.px.1 as f64).into());
    Some(GloveElement::Texture(TextureRenderElement::from_texture_buffer(at.to_physical(sc), &buf, None, Some(src), Some(size), Kind::Cursor)))
}

/// The drawing for a cursor an app asks for by name (the one-way resizes show the two-way
/// arrow, as the edges of the windows).
fn cursor_shape(icon: smithay::input::pointer::CursorIcon) -> glove_paint::cursors::Shape {
    use glove_paint::cursors::Shape as S;
    use smithay::input::pointer::CursorIcon as C;
    match icon {
        C::Pointer => S::Hand,
        C::Text => S::Text,
        C::VerticalText => S::VerticalText,
        C::Crosshair => S::Crosshair,
        C::Cell => S::Cell,
        C::Grab => S::OpenHand,
        C::Grabbing => S::Grabbing,
        C::Move | C::AllScroll => S::Move,
        C::NotAllowed | C::NoDrop => S::NotAllowed,
        C::Copy => S::Copy,
        C::Alias => S::Alias,
        C::ContextMenu => S::ContextMenu,
        C::Help => S::Help,
        C::ZoomIn => S::ZoomIn,
        C::ZoomOut => S::ZoomOut,
        C::Progress => S::Progress,
        C::Wait => S::Wait,
        C::ColResize => S::ColResize,
        C::RowResize => S::RowResize,
        C::EResize | C::WResize | C::EwResize => S::ResizeEw,
        C::NResize | C::SResize | C::NsResize => S::ResizeNs,
        C::NwResize | C::SeResize | C::NwseResize => S::ResizeNwse,
        C::NeResize | C::SwResize | C::NeswResize => S::ResizeNesw,
        _ => S::Arrow,
    }
}

pub fn render_frame(data: &mut CalloopData) {
    let CalloopData { state, backend, .. } = data;
    let Backend::Winit(WinitBackend { backend, output, damage_tracker }) = backend else { return };
    state.dirty = false;
    crate::virtual_head::arm(state);
    let t0 = std::time::Instant::now();
    state.prepare_chrome();
    // The arrow itself is the host desktop's here, but the screen recordings draw it, and so
    // does a shared screen.
    if state.gravacao.is_some() || state.sharing() {
        state.prepare_cursor();
    }
    if crate::prof::on() {
        crate::prof::prep(t0.elapsed());
    }

    // Depuração (janela dentro de outro desktop): as setas só são preparadas na
    // sessão de verdade; com GLOVE_SHOT_CURSOR, aqui também, para a captura.
    if std::env::var_os("GLOVE_SHOT_CURSOR").is_some() {
        state.prepare_cursor();
    }
    let age = backend.buffer_age().unwrap_or(0);
    let mut feedback = None;
    let damage = {
        let (renderer, mut fb) = match backend.bind() {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("bind falhou: {e:?}");
                return;
            }
        };
        let t1 = std::time::Instant::now();
        let elements = state.build_elements(renderer, false);
        let t2 = std::time::Instant::now();
        let r = damage_tracker.render_output(renderer, &mut fb, age, &elements, [0.0, 0.0, 0.0, 1.0]);
        if crate::prof::on() {
            crate::prof::build(t2 - t1);
            crate::prof::render(t2.elapsed());
        }
        let glove_time = t1.elapsed();
        match r {
            Ok(r) => {
                if r.damage.is_some_and(|d| !d.is_empty()) {
                    feedback = Some(state.take_presentation_feedback(output, &r.states));
                    // In a window of another desktop every frame is composed.
                    state.partida_screen_frame(output, false, glove_time);
                }
                r.damage.cloned()
            }
            Err(e) => {
                tracing::warn!("render falhou: {e:?}");
                None
            }
        }
    };
    if let Some(d) = damage {
        if !d.is_empty() {
            match backend.submit(Some(&d)) {
                // Na janela de outro desktop: a hora é a do fim do quadro, sem vsync.
                Ok(()) => {
                    if let Some(mut f) = feedback.take() {
                        let refresh = smithay::wayland::presentation::Refresh::fixed(state.refresh_time());
                        f.presented(crate::frametime::now(), refresh, 0, smithay::reexports::wayland_protocols::wp::presentation_time::server::wp_presentation_feedback::Kind::empty());
                    }
                }
                Err(e) => tracing::warn!("submit falhou: {e:?}"),
            }
        }
    }

    if let Some(mut f) = feedback {
        f.discarded();
    }
    let output = output.clone();
    after_frame(state, backend.renderer(), &output);
}

/// The screen whose frames pace a window: the one showing most of it (the main one on a tie,
/// so with mirrors or a single screen it is always the main one; also when it is on none).
pub(crate) fn frame_output(state: &Glove, w: &smithay::desktop::Window) -> Option<smithay::output::Output> {
    let primary = state.primary()?.clone();
    let Some(bbox) = state.space.element_bbox(w) else { return Some(primary) };
    let area = |o: &smithay::output::Output| state.space.output_geometry(o).and_then(|g| g.intersection(bbox)).map_or(0, |r| r.size.w as i64 * r.size.h as i64);
    let mut best = (area(&primary), primary);
    for o in state.space.outputs() {
        let a = area(o);
        if a > best.0 {
            best = (a, o.clone());
        }
    }
    Some(best.1)
}

/// After a frame of an extra screen (not a mirror): the windows on it hear "draw the next one".
pub fn frames_on(state: &mut Glove, output: &smithay::output::Output) {
    #[cfg(target_os = "linux")]
    crate::screencast::drawn(state, output);
    let time = state.start_time.elapsed();
    for w in state.space.elements().filter(|w| frame_output(state, w).is_some_and(|o| o == *output)) {
        w.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
}

/// Behind a fullscreen game, the windows are told to draw at most this often.
const COVERED_FRAME: Duration = Duration::from_secs(1);

/// Depois de cada quadro: captura de tela pedida e aviso de quadro aos apps.
pub fn after_frame(state: &mut Glove, renderer: &mut GlesRenderer, output: &smithay::output::Output) {
    state.update_game_mode();
    if let Some((path, area, sc)) = state.extra_shot.take() {
        match extra_screenshot(state, renderer, &path, area, sc) {
            Ok(()) => tracing::info!("captura do monitor extra em {}", path.display()),
            Err(e) => tracing::warn!("captura do monitor extra falhou: {e}"),
        }
    }
    // Captura de área pedida: congela a tela (sem a película) e começa a seleção.
    if state.region_pending.is_some() {
        let frozen = grab(state, renderer, false).ok().and_then(|(pix, sc)| {
            let (lw, lh) = state.output_size();
            let mut c = glove_paint::draw::Canvas::new(lw as f32, lh as f32, sc as f32)?;
            c.pm.draw_pixmap(0, 0, pix.as_ref(), &glove_paint::tiny_skia::PixmapPaint::default(), glove_paint::tiny_skia::Transform::identity(), None);
            Some(crate::region::Frozen { pix, tex: crate::shell::to_tex(c), scale: sc })
        });
        state.begin_region(frozen);
    }
    // Gravação em andamento: manda a tela deste quadro para o ffmpeg.
    crate::gravar::quadro(state, renderer);
    #[cfg(target_os = "linux")]
    crate::screencast::drawn(state, output);
    if let Some(path) = state.screenshot_request.take() {
        let crop = state.screenshot_crop.take();
        match screenshot(state, renderer, &path, crop) {
            Ok(()) => {
                tracing::info!("captura salva em {}", path.display());
                // Já vai para a área de transferência (é só colar) e a miniatura aparece no
                // canto; pedida pelo app Captura com "abrir", abre pronta para desenhar.
                let open = std::mem::take(&mut state.open_after_shot);
                state.shot_saved(&path, crop, None, open);
            }
            Err(e) => tracing::warn!("captura falhou: {e}"),
        }
    }

    // The barriers of fifo and commit timing: the frame went out.
    let refresh = output.current_mode().filter(|m| m.refresh > 0).map_or(Duration::from_micros(16_667), |m| Duration::from_secs_f64(1000.0 / m.refresh as f64));
    state.release_frame_barriers(refresh);
    let time = state.start_time.elapsed();
    // Only the windows on this screen: those on an extra screen are told by its frames.
    // Behind a fullscreen game nothing is seen: those windows draw at most once a second
    // (a video or an animated page behind the game used the GPU at the screen's rate).
    let game = state.game_covering(output);
    let covered_due = game.is_none() || state.covered_frame_last.elapsed() >= COVERED_FRAME;
    if game.is_some() && covered_due {
        state.covered_frame_last = std::time::Instant::now();
    }
    let mut skipped = false;
    for w in state.space.elements().filter(|w| frame_output(state, w).is_none_or(|o| o == *output)) {
        if game.as_ref().is_some_and(|g| g != w) && !covered_due {
            skipped = true;
            continue;
        }
        w.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
    // Their turn comes even if nothing else is drawn by then (a game standing still).
    if skipped && !state.covered_timer {
        state.covered_timer = true;
        let left = COVERED_FRAME.saturating_sub(state.covered_frame_last.elapsed());
        let _ = state.loop_handle.insert_source(smithay::reexports::calloop::timer::Timer::from_duration(left), |_, _, data| {
            data.state.covered_timer = false;
            data.state.dirty = true;
            smithay::reexports::calloop::timer::TimeoutAction::Drop
        });
    }
    // Menus, dicas e listas de apps X11 (override-redirect): o Xwayland só manda o
    // próximo quadro depois deste aviso; sem ele, o menu ficava no primeiro (um
    // retângulo vazio, como nos menus do Arduino IDE e de outros apps Java).
    for w in &state.x11_overlays {
        w.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
    // Minimizadas (miniatura viva no Dock): quadros no máximo 2×/s. Se for cedo,
    // agenda um quadro para quando der (só acontece se algo foi redesenhado).
    if !state.minimized.is_empty() && state.min_commit_pending {
        let since = state.min_frame_last.elapsed();
        if since >= crate::minimize::MINIMIZED_FRAME {
            state.min_frame_last = std::time::Instant::now();
            state.min_commit_pending = false;
            for (w, _) in &state.minimized {
                w.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
            }
        } else if !state.min_frame_timer {
            state.min_frame_timer = true;
            let left = crate::minimize::MINIMIZED_FRAME - since;
            let _ = state.loop_handle.insert_source(smithay::reexports::calloop::timer::Timer::from_duration(left), |_, _, data| {
                data.state.min_frame_timer = false;
                data.state.dirty = true;
                smithay::reexports::calloop::timer::TimeoutAction::Drop
            });
        }
    }
    if let smithay::input::pointer::CursorImageStatus::Surface(s) = &state.cursor_status {
        smithay::desktop::utils::send_frames_surface_tree(s, output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
    if let Some(s) = &state.dnd_icon {
        smithay::desktop::utils::send_frames_surface_tree(s, output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
    }
}

/// Desenha a tela inteira numa textura fora da tela e salva como PNG.
/// Depuração: desenha o que um monitor extra (na área dada) mostraria e salva em PNG.
fn extra_screenshot(state: &Glove, renderer: &mut GlesRenderer, path: &std::path::Path, area: Rectangle<i32, Logical>, sc: f64) -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = ((area.size.w as f64 * sc).round() as i32, (area.size.h as f64 * sc).round() as i32);
    let mut tex: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?;
    let elements = state.build_extra_elements(renderer, area, sc, true);
    let mut fb = renderer.bind(&mut tex)?;
    let mut dt = OutputDamageTracker::new((w, h), sc, Transform::Normal);
    dt.render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 1.0])?;
    let mapping = renderer.copy_framebuffer(&fb, Rectangle::from_size((w, h).into()), Fourcc::Abgr8888)?;
    let data = renderer.map_texture(&mapping)?.to_vec();
    let size = glove_paint::tiny_skia::IntSize::from_wh(w as u32, h as u32).ok_or("tamanho inválido")?;
    let pm = glove_paint::Pixmap::from_vec(data, size).ok_or("dados inválidos")?;
    pm.save_png(path)?;
    Ok(())
}

/// A tela principal inteira, como está agora, em pixels reais. `cursor`: com o mouse (as
/// gravações de tela o mostram; as capturas, como no Mac, não).
pub(crate) fn grab(state: &Glove, renderer: &mut GlesRenderer, cursor: bool) -> Result<(glove_paint::Pixmap, f64), Box<dyn std::error::Error>> {
    let (lw, lh) = state.output_size();
    let sc = state.scale();
    let (w, h) = ((lw as f64 * sc).round() as i32, (lh as f64 * sc).round() as i32);
    let mut tex: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?;
    let elements = state.build_elements(renderer, cursor);
    let mut fb = renderer.bind(&mut tex)?;
    let mut dt = OutputDamageTracker::new((w, h), sc, Transform::Normal);
    dt.render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 1.0])?;
    let mapping = renderer.copy_framebuffer(&fb, Rectangle::from_size((w, h).into()), Fourcc::Abgr8888)?;
    let data = renderer.map_texture(&mapping)?.to_vec();
    let size = glove_paint::tiny_skia::IntSize::from_wh(w as u32, h as u32).ok_or("tamanho inválido")?;
    let pm = glove_paint::Pixmap::from_vec(data, size).ok_or("dados inválidos")?;
    Ok((pm, sc))
}

/// What a recording keeps between frames: the texture the screen is drawn into, the
/// damage tracker that knows what it already holds, the NV12 conversion (program and
/// output texture) and the readback started on the last frame (still on its way).
#[derive(Default)]
pub(crate) struct RecordingCanvas {
    tex: Option<GlesTexture>,
    damage: Option<OutputDamageTracker>,
    /// None = not compiled yet; Some(None) = it did not compile (converted off the card).
    nv12: Option<Option<GlesTexProgram>>,
    out: Option<GlesTexture>,
    pub(crate) pending: Option<PendingFrame>,
}

/// A frame on its way from the card: NV12 already, or RGBA of `w × h` to convert.
pub(crate) struct PendingFrame {
    mapping: smithay::backend::renderer::gles::GlesMapping,
    rgba: Option<(usize, usize)>,
}

/// A frame of the recording, in NV12. The whole screen (with the mouse) is drawn into the
/// kept texture, but only what changed since the last frame (the damage tracker remembers
/// what the texture holds); with nothing changed in the area, nothing more is done and the
/// recorder repeats the last frame. Otherwise the card converts the rectangle
/// `(x, y, width, height)` (physical pixels; width a multiple of 4) to NV12 and the copy is
/// started now and read on the next frame (`read_grab`): the card does it meanwhile, so
/// the frame never waits for it. Before, each frame redrew everything, stalled on reading
/// 4 bytes a pixel and left the conversion to ffmpeg.
/// `Ok(false)`: the rectangle does not fit the screen.
/// `fonte`: another monitor (its area and scale) instead of the main screen.
pub(crate) fn grab_area(state: &Glove, renderer: &mut GlesRenderer, canvas: &mut RecordingCanvas, (x, y, cw, ch): (usize, usize, usize, usize), fonte: crate::gravar::Fonte, cursor: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let ((lw, lh), sc) = match fonte {
        Some((area, sc)) => ((area.size.w, area.size.h), sc),
        None => (state.output_size(), state.scale()),
    };
    let pixels = ((lw as f64 * sc).round() as i32, (lh as f64 * sc).round() as i32);
    grab_pixels(state, renderer, canvas, (x, y, cw, ch), pixels, sc, fonte.map(|f| f.0), cursor)
}

/// `grab_area` of a monitor of `pixels`. A change leaves a new `pending`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn grab_pixels(state: &Glove, renderer: &mut GlesRenderer, canvas: &mut RecordingCanvas, (x, y, cw, ch): (usize, usize, usize, usize), (w, h): (i32, i32), sc: f64, extra: Option<Rectangle<i32, Logical>>, cursor: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let (pw, ph) = (w as usize, h as usize);
    if x + cw > pw || y + ch > ph || cw % 4 != 0 || ch % 2 != 0 {
        return Ok(false);
    }
    if canvas.tex.as_ref().is_none_or(|t| smithay::backend::renderer::Texture::size(t) != (w, h).into()) {
        canvas.tex = None;
        canvas.damage = None;
        canvas.tex = Some(renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?);
    }
    // Age 1: the texture still holds the last frame. A new tracker draws it all (age 0).
    let age = if canvas.damage.is_some() { 1 } else { 0 };
    let dt = canvas.damage.get_or_insert_with(|| OutputDamageTracker::new((w, h), sc, Transform::Normal));
    let Some(tex) = canvas.tex.as_mut() else { return Ok(false) };
    let elements = match extra {
        Some(area) => state.build_extra_elements(renderer, area, sc, cursor),
        None => state.build_elements(renderer, cursor),
    };
    let crop = Rectangle::<i32, smithay::utils::Physical>::new((x as i32, y as i32).into(), (cw as i32, ch as i32).into());
    let changed = {
        let mut fb = renderer.bind(tex)?;
        let r = dt.render_output(renderer, &mut fb, age, &elements, [0.0, 0.0, 0.0, 1.0])?;
        r.damage.is_some_and(|d| d.iter().any(|r| r.overlaps(crop)))
    };
    if !changed && age != 0 {
        return Ok(true);
    }
    let program = canvas.nv12.get_or_insert_with(|| crate::nv12::compile(renderer)).clone();
    let Some(program) = program else {
        // Without the program: the rectangle as it is, converted when read.
        let Some(tex) = canvas.tex.as_mut() else { return Ok(false) };
        let fb = renderer.bind(tex)?;
        let mapping = renderer.copy_framebuffer(&fb, Rectangle::new((x as i32, y as i32).into(), (cw as i32, ch as i32).into()), Fourcc::Abgr8888)?;
        canvas.pending = Some(PendingFrame { mapping, rgba: Some((cw, ch)) });
        return Ok(true);
    };
    let (ow, oh) = crate::nv12::output_size(cw, ch);
    if canvas.out.as_ref().is_none_or(|t| smithay::backend::renderer::Texture::size(t) != (ow, oh).into()) {
        canvas.out = None;
        canvas.out = Some(renderer.create_buffer(Fourcc::Abgr8888, (ow, oh).into())?);
    }
    let (Some(screen), Some(out)) = (canvas.tex.as_ref(), canvas.out.as_mut()) else { return Ok(false) };
    let whole = Rectangle::<i32, smithay::utils::Physical>::from_size((ow, oh).into());
    let mut fb = renderer.bind(out)?;
    {
        let mut frame = renderer.render(&mut fb, (ow, oh).into(), Transform::Normal)?;
        frame.render_texture_from_to(
            screen,
            Rectangle::from_size((w as f64, h as f64).into()),
            whole,
            &[whole],
            &[whole],
            Transform::Normal,
            1.0,
            Some(&program),
            &[Uniform::new("screen", [w as f32, h as f32]), Uniform::new("area", [x as f32, y as f32, cw as f32, ch as f32])],
        )?;
        let _ = frame.finish()?;
    }
    let mapping = renderer.copy_framebuffer(&fb, Rectangle::from_size((ow, oh).into()), Fourcc::Abgr8888)?;
    canvas.pending = Some(PendingFrame { mapping, rgba: None });
    Ok(true)
}

/// The NV12 bytes of a frame started by `grab_area` (waits only if the card is not done).
pub(crate) fn read_grab(renderer: &mut GlesRenderer, f: &PendingFrame) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let bytes = renderer.map_texture(&f.mapping)?;
    Ok(match f.rgba {
        Some((w, h)) => crate::nv12::from_rgba(bytes, w, h),
        None => bytes.to_vec(),
    })
}

/// `read_grab` straight to where it goes, that has the size of the frame.
#[cfg(target_os = "linux")]
pub(crate) fn read_grab_into(renderer: &mut GlesRenderer, f: &PendingFrame, out: &mut [u8]) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = renderer.map_texture(&f.mapping)?;
    let made = f.rgba.map(|(w, h)| crate::nv12::from_rgba(bytes, w, h));
    let bytes = made.as_deref().unwrap_or(bytes);
    if bytes.len() != out.len() {
        return Err("quadro de outro tamanho".into());
    }
    out.copy_from_slice(bytes);
    Ok(())
}

fn screenshot(state: &Glove, renderer: &mut GlesRenderer, path: &std::path::Path, crop: Option<Rectangle<i32, Logical>>) -> Result<(), Box<dyn std::error::Error>> {
    let (lw, lh) = state.output_size();
    // Área fora do monitor principal (outro monitor): desenha só ela, na escala dele.
    if let Some(c) = crop.filter(|c| !Rectangle::from_size((lw, lh).into()).contains_rect(*c)) {
        let center = c.loc.to_f64() + c.size.to_f64().downscale(2.0).to_point();
        let out = state.space.outputs().find(|o| state.space.output_geometry(o).is_some_and(|g| g.to_f64().contains(center))).cloned();
        let (geo, sc) = match &out {
            Some(o) => (state.space.output_geometry(o).unwrap_or(c), o.current_scale().fractional_scale()),
            None => (c, state.scale()),
        };
        let Some(area) = c.intersection(geo) else { return Err("área fora dos monitores".into()) };
        let (w, h) = ((area.size.w as f64 * sc).round() as i32, (area.size.h as f64 * sc).round() as i32);
        let mut tex: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?;
        // GLOVE_SHOT_CURSOR (tests): the mouse in the picture too.
        let elements = state.build_area_elements(renderer, area, sc, std::env::var_os("GLOVE_SHOT_CURSOR").is_some());
        let mut fb = renderer.bind(&mut tex)?;
        let mut dt = OutputDamageTracker::new((w, h), sc, Transform::Normal);
        dt.render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 1.0])?;
        let mapping = renderer.copy_framebuffer(&fb, Rectangle::from_size((w, h).into()), Fourcc::Abgr8888)?;
        let data = renderer.map_texture(&mapping)?.to_vec();
        let size = glove_paint::tiny_skia::IntSize::from_wh(w as u32, h as u32).ok_or("tamanho inválido")?;
        let pm = glove_paint::Pixmap::from_vec(data, size).ok_or("dados inválidos")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        pm.save_png(path)?;
        return Ok(());
    }
    let sc = state.scale();
    let (w, h) = ((lw as f64 * sc).round() as i32, (lh as f64 * sc).round() as i32);
    let mut tex: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?;
    // Depuração: GLOVE_SHOT_CURSOR=1 põe o cursor na captura (para conferir as setas).
    let mut elements = state.build_elements(renderer, std::env::var_os("GLOVE_SHOT_CURSOR").is_some());
    // GLOVE_SHOT_REAL=1: as the real monitor is seen, without its desk when it is elsewhere.
    #[cfg(all(debug_assertions, target_os = "linux"))]
    if let (Some(_), Some(o)) = (std::env::var_os("GLOVE_SHOT_REAL"), state.primary()) {
        if state.far_desk() {
            elements = state.far_leave_elements(renderer, o, true);
        } else if let Some(e) = state.far_back_elements(renderer, o, true) {
            elements = e;
        }
    }
    let mut fb = renderer.bind(&mut tex)?;
    let mut dt = OutputDamageTracker::new((w, h), sc, Transform::Normal);
    dt.render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 1.0])?;
    // Área escolhida (em pixels reais, dentro da tela) ou a tela inteira.
    let area = match crop {
        Some(c) => {
            let x0 = ((c.loc.x as f64 * sc).round() as i32).clamp(0, w - 1);
            let y0 = ((c.loc.y as f64 * sc).round() as i32).clamp(0, h - 1);
            let x1 = (((c.loc.x + c.size.w) as f64 * sc).round() as i32).clamp(x0 + 1, w);
            let y1 = (((c.loc.y + c.size.h) as f64 * sc).round() as i32).clamp(y0 + 1, h);
            Rectangle::new((x0, y0).into(), (x1 - x0, y1 - y0).into())
        }
        None => Rectangle::from_size((w, h).into()),
    };
    let mapping = renderer.copy_framebuffer(&fb, area, Fourcc::Abgr8888)?;
    let data = renderer.map_texture(&mapping)?.to_vec();
    let size = glove_paint::tiny_skia::IntSize::from_wh(area.size.w as u32, area.size.h as u32).ok_or("tamanho inválido")?;
    let pm = glove_paint::Pixmap::from_vec(data, size).ok_or("dados inválidos")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    pm.save_png(path)?;
    Ok(())
}

/// Changing the theme (`Glove::theme_fade`): a picture of each screen as it was, shown in
/// front at full strength for a moment and then fading, while the bar, the Dock, the
/// windows and the apps redraw in the new theme behind it.
pub struct ThemeFade {
    /// The picture of each screen (logical area) in real pixels.
    snaps: Vec<(Rectangle<i32, Logical>, GlesTexture)>,
    start: std::time::Instant,
}

impl ThemeFade {
    /// Fully covering: the apps get the time to redraw before the fade starts.
    const HOLD: Duration = Duration::from_millis(150);
    const FADE: Duration = Duration::from_millis(450);

    fn alpha(&self) -> f32 {
        let t = self.start.elapsed().saturating_sub(Self::HOLD).as_secs_f32() / Self::FADE.as_secs_f32();
        let t = t.clamp(0.0, 1.0);
        // Ease in and out.
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    fn done(&self) -> bool {
        self.start.elapsed() >= Self::HOLD + Self::FADE
    }
}

/// The theme is about to change: pictures of every screen as they are now (the old theme),
/// faded out over the next frames. Mirrored screens show the main one's picture.
pub fn start_theme_fade(state: &mut Glove, renderer: &mut GlesRenderer) {
    let mut snaps = Vec::new();
    let primary = state.primary_area();
    let mut areas = vec![(primary, state.scale())];
    for o in state.space.outputs() {
        if let Some(g) = state.space.output_geometry(o) {
            if g.loc != primary.loc {
                areas.push((g, o.current_scale().fractional_scale()));
            }
        }
    }
    for (i, (area, sc)) in areas.into_iter().enumerate() {
        let (w, h) = ((area.size.w as f64 * sc).round() as i32, (area.size.h as f64 * sc).round() as i32);
        let Ok(mut tex) = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into()) else { continue };
        let cur = std::env::var_os("GLOVE_SHOT_CURSOR").is_some();
        let elements = if i == 0 { state.build_elements(renderer, cur) } else { state.build_area_elements(renderer, area, sc, cur) };
        let ok = renderer.bind(&mut tex).ok().and_then(|mut fb| {
            let mut dt = OutputDamageTracker::new((w, h), sc, Transform::Normal);
            dt.render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 1.0]).is_ok().then_some(())
        });
        if ok.is_some() {
            snaps.push((area, tex));
        }
    }
    if snaps.is_empty() {
        return;
    }
    let running = state.theme_fade.is_some();
    state.theme_fade = Some(ThemeFade { snaps, start: std::time::Instant::now() });
    state.dirty = true;
    if running {
        return;
    }
    // A frame every 16 ms until the old picture is gone.
    state
        .loop_handle
        .insert_source(smithay::reexports::calloop::timer::Timer::from_duration(Duration::from_millis(16)), |_, _, data| {
            let st = &mut data.state;
            st.dirty = true;
            if st.theme_fade.as_ref().is_none_or(|f| f.done()) {
                st.theme_fade = None;
                return smithay::reexports::calloop::timer::TimeoutAction::Drop;
            }
            smithay::reexports::calloop::timer::TimeoutAction::ToDuration(Duration::from_millis(16))
        })
        .ok();
}

/// The GPU renderer of the backend in use.
pub fn backend_renderer(backend: &mut Backend) -> &mut GlesRenderer {
    match backend {
        Backend::Winit(w) => w.backend.renderer(),
        Backend::Drm(d) => &mut d.renderer,
    }
}
