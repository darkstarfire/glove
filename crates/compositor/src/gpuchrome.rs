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
pub fn render(renderer: &mut GlesRenderer, cmds: &[GCmd], px: (i32, i32)) -> Option<TextureBuffer<GlesTexture>> {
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
    Some(TextureBuffer::from_texture(renderer, tex, 1, Transform::Normal, None))
}
