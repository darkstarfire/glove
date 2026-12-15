//! Screen recording frames in NV12, converted by the card. The screen drawn for the
//! recording (RGBA) goes through this texture program into a smaller RGBA texture whose
//! bytes, read back, already are the NV12 frame: the rows of luma (4 pixels in each texel)
//! and then the rows of chroma (the U,V pairs of 2 pixels in each texel, each pair the
//! average of a 2×2 block). The readback is 1.5 bytes a pixel instead of 4, and ffmpeg
//! encodes it as it comes, with no conversion (it was about half of its CPU in 1080p).
//!
//! Colours: BT.601, limited range, the same as ffmpeg's conversion from RGBA did before,
//! so recordings look the same.

use smithay::backend::renderer::gles::{GlesRenderer, GlesTexProgram, UniformName, UniformType};

/// The program: each fragment of the output (one texel = 4 bytes of the NV12 frame) reads
/// its pixels of the screen. `v_coords` says where the fragment is in the output.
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

// The screen texture size in pixels.
uniform vec2 screen;
// The area recorded (x, y, width, height) in pixels of the screen; width a multiple of 4,
// height even.
uniform vec4 area;

vec3 at(vec2 p) {
    return texture2D(tex, p / screen).rgb;
}

float luma(vec3 c) {
    return (16.0 + 65.481 * c.r + 128.553 * c.g + 24.966 * c.b) / 255.0;
}

vec2 chroma(vec3 c) {
    return vec2(128.0 - 37.797 * c.r - 74.203 * c.g + 112.0 * c.b,
                128.0 + 112.0 * c.r - 93.786 * c.g - 18.214 * c.b) / 255.0;
}

void main() {
    vec2 out_size = vec2(area.z / 4.0, area.w * 1.5);
    vec2 o = floor(v_coords * out_size);
    vec4 color;
    if (o.y < area.w) {
        // Four luma samples: pixels 4x .. 4x+3 of row y (at their centres).
        vec2 p = area.xy + vec2(o.x * 4.0 + 0.5, o.y + 0.5);
        color = vec4(luma(at(p)), luma(at(p + vec2(1.0, 0.0))),
                     luma(at(p + vec2(2.0, 0.0))), luma(at(p + vec2(3.0, 0.0))));
    } else {
        // Two chroma pairs: the 2×2 blocks at pixels 4x and 4x+2 of rows 2j, 2j+1. A sample
        // at the corner shared by the four pixels is their average.
        float j = o.y - area.w;
        vec2 p = area.xy + vec2(o.x * 4.0 + 1.0, j * 2.0 + 1.0);
        color = vec4(chroma(at(p)), chroma(at(p + vec2(2.0, 0.0))));
    }
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}
"#;

pub fn compile(renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
    let names = [UniformName::new("screen", UniformType::_2f), UniformName::new("area", UniformType::_4f)];
    match renderer.compile_custom_texture_shader(SHADER, &names) {
        Ok(p) => Some(p),
        Err(e) => {
            tracing::warn!("gravação: conversão para NV12 não compilou ({e:?}); convertendo fora da placa");
            None
        }
    }
}

/// The output texture of the program for an area `w × h` (w a multiple of 4, h even).
pub fn output_size(w: usize, h: usize) -> (i32, i32) {
    ((w / 4) as i32, (h * 3 / 2) as i32)
}

/// The same conversion without the card, for when the program does not compile: `rgba`
/// is `w × h` pixels (w and h even).
pub fn from_rgba(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let px = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        (rgba[i] as f32 / 255.0, rgba[i + 1] as f32 / 255.0, rgba[i + 2] as f32 / 255.0)
    };
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    for y in 0..h {
        for x in 0..w {
            let (r, g, b) = px(x, y);
            out.push(byte(16.0 + 65.481 * r + 128.553 * g + 24.966 * b));
        }
    }
    for j in 0..h / 2 {
        for i in 0..w / 2 {
            let mut c = (0.0, 0.0, 0.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (r, g, b) = px(i * 2 + dx, j * 2 + dy);
                c = (c.0 + r / 4.0, c.1 + g / 4.0, c.2 + b / 4.0);
            }
            out.push(byte(128.0 - 37.797 * c.0 - 74.203 * c.1 + 112.0 * c.2));
            out.push(byte(128.0 + 112.0 * c.0 - 93.786 * c.1 - 18.214 * c.2));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_black_and_red_land_on_the_limited_range() {
        // 4×2: two white, two black on top; red below.
        let mut rgba = Vec::new();
        for (r, g, b) in [(255, 255, 255), (255, 255, 255), (0, 0, 0), (0, 0, 0)] {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        for _ in 0..4 {
            rgba.extend_from_slice(&[255, 0, 0, 255]);
        }
        let f = from_rgba(&rgba, 4, 2);
        assert_eq!(f.len(), 4 * 2 * 3 / 2);
        assert_eq!(&f[..4], &[235, 235, 16, 16]);
        assert_eq!(f[4], 81); // red luma
        // Left block: half white, half red. Right: half black, half red.
        let (u, v) = (f[8], f[9]);
        assert!((u as i32 - 109).abs() <= 1 && (v as i32 - 184).abs() <= 1, "{u} {v}");
        assert_eq!(output_size(1280, 800), (320, 1200));
    }
}
