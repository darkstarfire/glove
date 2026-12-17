//! The pieces of the compositor painted by its GPU (PLANO, Fase 27.7): menus, menu bar,
//! Quick Search and title bars are recorded as a list of commands (`glove_paint::gpu`) and
//! drawn here straight into a texture with the painter of glove-paint, in the GL context of
//! the renderer: the CPU neither paints their pixels nor sends them. `GLOVE_NO_GPU_CHROME=1`
//! paints them on the CPU (the old way); with the GPU emulated on the CPU (llvmpipe) they
//! go back to the CPU by themselves (`GLOVE_GPU_PAINT_SOFTWARE=1` keeps them on it).

use glove_paint::gl::Painter;
use glove_paint::gpu::GCmd;
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::{
    element::texture::TextureBuffer,
    gles::{GlesRenderer, GlesTexture},
    Bind, Frame, Offscreen, Renderer,
};
use smithay::utils::{Buffer, Size, Transform};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// One painter per GL context (its program and textures belong to it); `None`: no GLES.
    static PAINTERS: RefCell<HashMap<usize, Option<Painter>>> = RefCell::new(HashMap::new());
}

thread_local! {
    /// The GPU could not paint a piece: they stay on the CPU even if the option changes.
    static FAILED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turns the GPU pieces on or off (at startup and when the configuration changes, on the
/// thread that draws them). `cpu_drawing`: Preferences ▸ Appearance ▸ "draw without the GPU".
pub fn apply(cpu_drawing: bool) {
    let on = !cpu_drawing && !FAILED.with(|f| f.get()) && std::env::var_os("GLOVE_NO_GPU_CHROME").is_none();
    glove_paint::chrome::set_chrome_gpu(on);
}

/// Draws `cmds` (a picture of `px` pixels) into a new texture. `None`: it could not (the
/// caller plays the list on the CPU and sends the pixels).
pub fn render(renderer: &mut GlesRenderer, cmds: &[GCmd], px: (i32, i32)) -> Option<(TextureBuffer<GlesTexture>, GlesTexture)> {
    let (w, h) = (px.0.max(1), px.1.max(1));
    let size = Size::<i32, Buffer>::from((w, h));
    let ctx = renderer.egl_context().get_context_handle() as usize;
    let mut tex: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, size).ok()?;
    let ok = {
        let mut fb = renderer.bind(&mut tex).ok()?;
        let mut frame = renderer.render(&mut fb, (w, h).into(), Transform::Normal).ok()?;
        let ok = frame
            .with_context(|_| {
                PAINTERS.with(|p| {
                    let mut p = p.borrow_mut();
                    let painter = p.entry(ctx).or_insert_with(|| {
                        let mut pt = Painter::load(|_| std::ptr::null());
                        match &mut pt {
                            // A GPU emulated on the CPU (llvmpipe) costs more than painting.
                            Some(pt) => pt.reject_software = true,
                            None => tracing::warn!("peças pela placa: sem GLES; pintadas pela CPU"),
                        }
                        pt
                    });
                    let Some(painter) = painter else { return false };
                    // The texture shows its first row on top: drawn flipped.
                    let ok = unsafe { painter.draw(w, h, cmds, true, true) };
                    // GLOVE_GPU_CHROME_DEBUG=DIR: each piece read back to DIR (for finding problems).
                    if let Some(dir) = std::env::var_os("GLOVE_GPU_CHROME_DEBUG") {
                        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let err = unsafe { painter.error() };
                        let name = unsafe { painter.renderer_name() };
                        tracing::info!("peça {n}: {w}x{h} {} comandos ok={ok} erro GL={err:#x} ({name})", cmds.len());
                        if n < 12 {
                            let px = unsafe { painter.read(w, h) };
                            if let Some(mut pm) = glove_paint::Pixmap::new(w as u32, h as u32) {
                                pm.data_mut().copy_from_slice(&px);
                                let _ = pm.save_png(std::path::Path::new(&dir).join(format!("peca-{n}.png")));
                            }
                        }
                    }
                    unsafe { painter.restore() };
                    ok
                })
            })
            .unwrap_or(false);
        let _ = frame.finish();
        ok
    };
    if !ok {
        // No GPU painter (or an emulated GPU): from now on the pieces are painted on the CPU.
        FAILED.with(|f| f.set(true));
        glove_paint::chrome::set_chrome_gpu(false);
        return None;
    }
    Some((TextureBuffer::from_texture(renderer, tex.clone(), 1, Transform::Normal, None), tex))
}

/// Runs `f` with this context's painter (made the first time); `None`: no GLES (or an
/// emulated GPU, refused).
fn with_painter<T>(ctx: usize, f: impl FnOnce(&mut Painter) -> T) -> Option<T> {
    PAINTERS.with(|p| {
        let mut p = p.borrow_mut();
        let painter = p.entry(ctx).or_insert_with(|| {
            let mut pt = Painter::load(|_| std::ptr::null());
            if let Some(pt) = &mut pt {
                pt.reject_software = true;
            }
            pt
        });
        painter.as_mut().map(f)
    })
}

/// One pass of a blur into a new texture of `out` pixels.
fn blur_pass(renderer: &mut GlesRenderer, src: &GlesTexture, src_px: (i32, i32), out: (i32, i32), step: glove_paint::gl::BlurStep) -> Option<GlesTexture> {
    let mut tex: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, Size::<i32, Buffer>::from(out)).ok()?;
    blur_pass_into(renderer, &mut tex, src, src_px, out, step).then_some(tex)
}

/// `blur` into textures kept in `keep` from one call to the next (a blur done at every frame:
/// none made again while the size stays). The result is one of them.
pub fn blur_kept(renderer: &mut GlesRenderer, src: &GlesTexture, src_px: (i32, i32), out: (i32, i32), sigma: f32, dim: f32, keep: &mut Vec<GlesTexture>) -> Option<GlesTexture> {
    use glove_paint::gl::BlurStep;
    let out = (out.0.max(1), out.1.max(1));
    let mut steps: Vec<((i32, i32), (i32, i32), BlurStep)> = Vec::new();
    let mut px = src_px;
    while px.0 > out.0 * 2 || px.1 > out.1 * 2 {
        let next = ((px.0 / 2).max(out.0), (px.1 / 2).max(out.1));
        steps.push((px, next, BlurStep::Down));
        px = next;
    }
    if px != out {
        steps.push((px, out, BlurStep::Down));
    }
    steps.push((out, out, BlurStep::Across(sigma)));
    steps.push((out, out, BlurStep::Down2(sigma, dim)));
    keep.truncate(steps.len());
    let mut cur = src.clone();
    for (k, (from, to, step)) in steps.into_iter().enumerate() {
        let size = |t: &GlesTexture| smithay::backend::renderer::Texture::size(t);
        if keep.get(k).is_none_or(|t| (size(t).w, size(t).h) != to) {
            let t: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, Size::<i32, Buffer>::from(to)).ok()?;
            if k < keep.len() {
                keep[k] = t;
            } else {
                keep.push(t);
            }
        }
        let mut t = keep[k].clone();
        if !blur_pass_into(renderer, &mut t, &cur, from, to, step) {
            return None;
        }
        cur = t;
    }
    Some(cur)
}

/// One pass of a blur into `tex` (`out` pixels).
fn blur_pass_into(renderer: &mut GlesRenderer, tex: &mut GlesTexture, src: &GlesTexture, src_px: (i32, i32), out: (i32, i32), step: glove_paint::gl::BlurStep) -> bool {
    let ctx = renderer.egl_context().get_context_handle() as usize;
    let id = src.tex_id();
    {
        let Ok(mut fb) = renderer.bind(tex) else { return false };
        let Ok(mut frame) = renderer.render(&mut fb, out.into(), Transform::Normal) else { return false };
        let ok = frame
            .with_context(|_| {
                with_painter(ctx, |p| {
                    let ok = unsafe { p.blur_pass(id, src_px.0, src_px.1, out.0, out.1, step) };
                    unsafe { p.restore() };
                    ok
                })
                .unwrap_or(false)
            })
            .unwrap_or(false);
        let _ = frame.finish();
        ok
    }
}

/// The picture of `src` (`src_px` pixels) blurred by the GPU into `out` pixels: halved
/// step by step down to the size, then the gaussian (`sigma` pixels of `out`) across and
/// down, darkened by `dim`. `None`: the GPU could not (the caller blurs on the CPU).
pub fn blur(renderer: &mut GlesRenderer, src: &GlesTexture, src_px: (i32, i32), out: (i32, i32), sigma: f32, dim: f32) -> Option<GlesTexture> {
    use glove_paint::gl::BlurStep;
    let out = (out.0.max(1), out.1.max(1));
    let mut cur = src.clone();
    let mut px = src_px;
    while px.0 > out.0 * 2 || px.1 > out.1 * 2 {
        let next = ((px.0 / 2).max(out.0), (px.1 / 2).max(out.1));
        cur = blur_pass(renderer, &cur, px, next, BlurStep::Down)?;
        px = next;
    }
    if px != out {
        cur = blur_pass(renderer, &cur, px, out, BlurStep::Down)?;
    }
    let across = blur_pass(renderer, &cur, out, out, BlurStep::Across(sigma))?;
    let done = blur_pass(renderer, &across, out, out, BlurStep::Down2(sigma, dim));
    tracing::debug!("desfoque pela GPU: {src_px:?} → {out:?} ok={}", done.is_some());
    done
}
