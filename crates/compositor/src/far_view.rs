//! The desk of another computer on a monitor of this one, while the arrow is there (far_desk.rs is
//! the other side). `glove-nearby-screen` gives its pictures, in the shared memory of the
//! screencast socket, and the card turns each one into colours here. Going back takes it away at
//! once, without waiting for that program.

use std::cell::RefCell;
use std::io::Write;
use std::os::unix::net::UnixStream;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType};
use smithay::backend::renderer::{Bind, Frame, ImportMem, Offscreen, Renderer};
use smithay::utils::{Logical, Physical, Rectangle, Transform};

use crate::nearby::Side;
use crate::screencast::Memory;
use crate::state::Glove;

/// The way back of nv12.rs: each texel of `tex` has 4 bytes of the NV12 picture.
const SHADER: &str = r#"#version 100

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

// The picture in pixels.
uniform vec2 size;

// At the centre of a texel, so that no other is mixed in.
vec4 texel(vec2 p) {
    return texture2D(tex, (p + 0.5) / vec2(size.x / 4.0, size.y * 1.5));
}

void main() {
    vec2 p = floor(v_coords * size);
    vec4 four = texel(vec2(floor(p.x / 4.0), p.y));
    float n = mod(p.x, 4.0);
    float y = n < 0.5 ? four.r : (n < 1.5 ? four.g : (n < 2.5 ? four.b : four.a));
    four = texel(vec2(floor(p.x / 4.0), size.y + floor(p.y / 2.0)));
    vec2 c = (n < 1.5 ? four.rg : four.ba) * 255.0 - 128.0;
    y = (y * 255.0 - 16.0) / 219.0;
    vec3 rgb = vec3(y + c.y / 112.0 * 0.701,
                    y - c.x / 112.0 * 0.344136 * 0.5 - c.y / 112.0 * 0.714136 * 0.5,
                    y + c.x / 112.0 * 0.886);
    gl_FragColor = vec4(clamp(rgb, 0.0, 1.0), 1.0) * alpha;
}
"#;

#[derive(Default)]
struct Drawn {
    /// The picture that came and was not drawn yet.
    next: Option<usize>,
    slots: Vec<Memory>,
    /// None: not compiled yet. Some(None): it does not compile.
    program: Option<Option<GlesTexProgram>>,
    packed: Option<GlesTexture>,
    out: Option<GlesTexture>,
    /// Another one for each picture: the whole of it is drawn again.
    id: Option<Id>,
}

impl Drawn {
    fn picture(&self) -> Option<(Id, GlesTexture)> {
        Some((self.id.clone()?, self.out.clone()?))
    }
}

pub struct FarView {
    /// The connection that gives the pictures (`screencast::Cast`).
    owner: u64,
    to: UnixStream,
    /// The monitor where it is shown.
    area: Rectangle<i32, Logical>,
    /// Where that computer is: its desk comes from there.
    side: Side,
    size: (i32, i32),
    drawn: RefCell<Drawn>,
}

impl FarView {
    pub fn new(owner: u64, to: UnixStream, area: Rectangle<i32, Logical>, side: Side, size: (i32, i32), slots: Vec<Memory>) -> Self {
        Self { owner, to, area, side, size, drawn: RefCell::new(Drawn { slots, ..Drawn::default() }) }
    }

    pub fn owner(&self) -> u64 {
        self.owner
    }

    /// Picture `n` came. False: there is no such one.
    pub fn came(&self, n: usize) -> bool {
        let mut d = self.drawn.borrow_mut();
        if n >= d.slots.len() {
            return false;
        }
        // Only the newest is of use.
        d.next.replace(n).is_none_or(|old| old != n && self.free(old))
    }

    fn free(&self, n: usize) -> bool {
        (&self.to).write_all(format!("FREE\t{n}\n").as_bytes()).is_ok()
    }

    /// The picture that waits goes to the card.
    fn draw(&self, renderer: &mut GlesRenderer) -> Result<(), Box<dyn std::error::Error>> {
        let mut d = self.drawn.borrow_mut();
        let d = &mut *d;
        let Some(n) = d.next.take() else { return Ok(()) };
        let (w, h) = self.size;
        let packed = crate::nv12::output_size(w as usize, h as usize).into();
        let r = match &d.packed {
            Some(t) => renderer.update_memory(t, d.slots[n].bytes(), Rectangle::from_size(packed)),
            None => renderer.import_memory(d.slots[n].bytes(), Fourcc::Abgr8888, packed, false).map(|t| d.packed = Some(t)),
        };
        self.free(n);
        r?;
        let program = d.program.get_or_insert_with(|| {
            let names = [UniformName::new("size", UniformType::_2f)];
            renderer.compile_custom_texture_shader(SHADER, &names).inspect_err(|e| tracing::warn!("a mesa do outro computador: {e:?}")).ok()
        });
        let program = program.as_ref().ok_or("sem o programa da placa")?;
        if d.out.is_none() {
            d.out = Some(renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?);
        }
        let (Some(from), Some(out)) = (&d.packed, &mut d.out) else { return Ok(()) };
        let whole = Rectangle::<i32, Physical>::from_size((w, h).into());
        let mut fb = renderer.bind(out)?;
        let mut frame = renderer.render(&mut fb, (w, h).into(), Transform::Normal)?;
        frame.render_texture_from_to(from, Rectangle::from_size(packed.to_f64()), whole, &[whole], &[whole], Transform::Normal, 1.0, Some(program), &[Uniform::new("size", [w as f32, h as f32])])?;
        let _ = frame.finish()?;
        d.id = Some(Id::new());
        Ok(())
    }
}

impl Glove {
    /// The desk of the other computer, that covers all of this monitor. None: this one shows its
    /// own (until the first picture comes too).
    pub fn far_view_picture(&self, renderer: &mut GlesRenderer, area: Rectangle<i32, Logical>) -> Option<(Id, GlesTexture)> {
        let v = self.far_view.as_ref().filter(|v| v.area == area && self.nearby.away() && !self.locked())?;
        let before = v.drawn.borrow().id.is_some();
        if let Err(e) = v.draw(renderer) {
            tracing::warn!("a mesa do outro computador: {e}");
        }
        let now = v.drawn.borrow().picture()?;
        if !before {
            self.far_slide_start(area, v.side, true, None);
        }
        Some(now)
    }

    /// After each round of the event loop: it ends with the arrow back here, or with who gives it.
    pub fn far_view_settle(&mut self) {
        let Some(v) = &self.far_view else { return };
        let owner = v.owner;
        if self.nearby.away() && self.casts.iter().any(|c| c.key() == owner) {
            return;
        }
        self.casts.retain(|c| c.key() != owner);
        if let Some(v) = self.far_view.take()
            && let Some(last) = v.drawn.borrow().picture()
        {
            self.far_slide_start(v.area, v.side, false, Some(last));
        }
        self.dirty = true;
        tracing::info!("a mesa do outro computador saiu deste monitor");
    }
}
