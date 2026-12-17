//! A transição entre as visões, como no Finder: cada item sai de onde estava (o ícone
//! grande na grade, a linha da Lista, a coluna) e desliza até o lugar dele na visão
//! nova, mudando de tamanho no caminho. Ao abrir uma pasta, os itens novos crescem
//! até o lugar deles, um depois do outro. O resto da visão nova aparece por baixo
//! no fim do movimento.

use std::collections::HashMap;
use std::path::PathBuf;

use glove_ui::paint::draw::*;
use glove_ui::paint::{tiny_skia, Color};
use glove_ui::{Rect, Ui};

use crate::Entry;

/// Onde um item foi desenhado: o ícone (canto e lado) e o nome (começo, linha de base e
/// tamanho da letra), em coordenadas da janela.
#[derive(Clone)]
pub struct Spot {
    pub entry: Entry,
    pub x: f32,
    pub y: f32,
    pub s: f32,
    pub lx: f32,
    pub ly: f32,
    pub px: f32,
    pub name: String,
}

/// Quanto dura a troca de visão e a entrada dos itens de outra pasta.
pub const MORPH_MS: u64 = 380;
pub const ENTER_MS: u64 = 300;
/// O atraso máximo entre o primeiro e o último item que entra.
const STAGGER: f32 = 0.35;

/// Acelera e freia suave (cúbica), como os movimentos do Mac.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// O lugar de um item no andamento `t` (0 a 1) entre `from` e `to`.
pub fn between(from: &Spot, to: &Spot, t: f32) -> (f32, f32, f32, f32, f32, f32) {
    (lerp(from.x, to.x, t), lerp(from.y, to.y, t), lerp(from.s, to.s, t), lerp(from.lx, to.lx, t), lerp(from.ly, to.ly, t), lerp(from.px, to.px, t))
}

/// O andamento do item `i` de `n` que entra (os primeiros saem antes).
pub fn staggered(k: f32, i: usize, n: usize) -> f32 {
    let d = if n > 1 { STAGGER * i as f32 / (n - 1) as f32 } else { 0.0 };
    ((k - d) / (1.0 - STAGGER)).clamp(0.0, 1.0)
}

/// A picture of an item made once per transition: the icon (or the name) is drawn a
/// single time and every frame only moves and scales it. Drawing the icon again at each
/// in-between size rasterized it anew every frame (and gave the GPU a new picture each
/// time), and its corner was rounded to the pixel, so it moved in steps.
pub struct Sprite {
    pm: tiny_skia::Pixmap,
    /// The picture's pixels and name for the GPU (which keeps it as a texture, sent once).
    data: std::rc::Rc<Vec<u8>>,
    id: u64,
    /// The side (icon) or the letter size (name) it was drawn at, in points.
    size: f32,
}

impl Sprite {
    fn new(pm: tiny_skia::Pixmap, size: f32) -> Self {
        // Every picture its own name: the GPU tells them apart by it.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = 0x6d6f_7270_0000_0000 | NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self { data: std::rc::Rc::new(pm.data().to_vec()), id, pm, size }
    }
}

/// The pictures of the items, kept from one transition to the next: switching Icons and
/// List back and forth draws each icon once, not again at the start of every switch (the
/// first frame of a switch drew them all: tens of milliseconds in a large window). By
/// everything that decides the pixels (the file as it is now, the size, the scale, dark),
/// so a changed file or another size makes a new one. One left out of two transitions in a
/// row (another folder) goes, and so do the oldest past `KEEP_BYTES`.
#[derive(Default)]
pub struct Sprites {
    icons: HashMap<u64, (Sprite, u32)>,
    names: HashMap<u64, (Sprite, u32)>,
    /// The transition now (counts them).
    turn: u32,
}

/// The most the kept pictures take (RGBA).
const KEEP_BYTES: usize = 96 << 20;

impl Sprites {
    /// The running transition ended: the next one is another turn.
    pub fn transition_done(&mut self) {
        let turn = self.turn;
        self.icons.retain(|_, v| v.1 + 1 >= turn);
        self.names.retain(|_, v| v.1 + 1 >= turn);
        let bytes = |m: &HashMap<u64, (Sprite, u32)>| m.values().map(|v| v.0.data.len()).sum::<usize>();
        while bytes(&self.icons) + bytes(&self.names) > KEEP_BYTES {
            let oldest = self.icons.iter().map(|(k, v)| (v.1, *k, true)).chain(self.names.iter().map(|(k, v)| (v.1, *k, false))).min();
            match oldest {
                Some((_, k, true)) => self.icons.remove(&k),
                Some((_, k, false)) => self.names.remove(&k),
                None => break,
            };
        }
        self.turn += 1;
    }

    fn icon(&mut self, key: u64) -> Option<&Sprite> {
        let turn = self.turn;
        self.icons.get_mut(&key).map(|v| {
            v.1 = turn;
            &v.0
        })
    }

    fn name(&mut self, key: u64) -> Option<&Sprite> {
        let turn = self.turn;
        self.names.get_mut(&key).map(|v| {
            v.1 = turn;
            &v.0
        })
    }
}

fn icon_key(entry: &Entry, side: f32, ui: &Ui) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&entry.path, entry.modified, entry.size, entry.link, entry.label, side.to_bits(), ui.c.scale.to_bits(), ui.c.dark_remap).hash(&mut h);
    h.finish()
}

fn name_key(entry: &Entry, name: &str, px: f32, ui: &Ui) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&entry.path, name, px.to_bits(), ui.c.scale.to_bits(), ui.c.dark_remap).hash(&mut h);
    h.finish()
}

/// The margin around an icon's picture (shadow, alias badge), as a share of the side.
const PAD: f32 = 0.08;
/// The margin around a name's picture, in points.
const NAME_PAD: f32 = 2.0;

fn icon_sprite(ui: &mut Ui, entry: &Entry, side: f32) -> Option<Sprite> {
    let pad = (side * PAD).ceil();
    let mut cv = Canvas::new(side + pad * 2.0, side + pad * 2.0, ui.c.scale)?;
    entry.draw_icon(&mut cv, ui.fonts, pad, pad, side);
    Some(Sprite::new(cv.pm, side))
}

fn name_sprite(ui: &mut Ui, name: &str, px: f32, ink: Color) -> Option<Sprite> {
    let w = ui.fonts.measure(name, px, false);
    let h = px * 1.6;
    let mut cv = Canvas::new(w + NAME_PAD * 2.0, h + NAME_PAD * 2.0, ui.c.scale)?;
    cv.dark_remap = ui.c.dark_remap;
    ui.fonts.draw(&mut cv, name, NAME_PAD, NAME_PAD + px * 1.2, px, false, ink);
    Some(Sprite::new(cv.pm, px))
}

/// Draws a picture with its top left (of the content, past the margin) at `(x, y)` points,
/// scaled by `f`, without rounding to the pixel.
fn blit(ui: &mut Ui, sp: &Sprite, pad: f32, x: f32, y: f32, f: f32) {
    ui.c.draw_sprite(sp.id, sp.pm.as_ref(), &sp.data, x - pad * f, y - pad * f, f);
}

/// Desenha cada item no lugar do momento, por cima da visão nova (que, durante o
/// movimento, é desenhada sem os ícones e os nomes). Sem véu: o resto da visão já está
/// lá, e os itens chegam para formá-la.
pub fn draw(ui: &mut Ui, area: Rect, from: &HashMap<PathBuf, Spot>, to: &[Spot], k: f32, sprites: &mut Sprites) {
    let t = ease_in_out(k);
    let old_clip = ui.c.clip();
    let sc = ui.c.scale;
    ui.c.set_clip(Some([(area.x * sc).floor() as i32, (area.y * sc).floor() as i32, ((area.x + area.w) * sc).ceil() as i32, ((area.y + area.h) * sc).ceil() as i32]));
    let ink = rgba(20, 20, 20, 255);
    let n = to.len();
    for (i, spot) in to.iter().enumerate() {
        let start = from.get(&spot.entry.path);
        let (x, y, s, lx, ly, name) = match start {
            Some(f) => {
                let (x, y, s, lx, ly, _) = between(f, spot, t);
                (x, y, s, lx, ly, true)
            }
            None => {
                // Entra crescendo a partir do meio do ícone.
                let ti = ease_in_out(staggered(k, i, n));
                if ti <= 0.0 {
                    continue;
                }
                let g = 0.6 + 0.4 * ti;
                let (cx, cy) = (spot.x + spot.s / 2.0, spot.y + spot.s / 2.0);
                let s = spot.s * g;
                let drop = (1.0 - ti) * 8.0;
                (cx - s / 2.0, cy - s / 2.0 + drop, s, spot.lx, spot.ly + drop, ti > 0.5)
            }
        };
        if !(x + s >= area.x - 8.0 && x <= area.x + area.w + 8.0 && y + s >= area.y - 8.0 && y <= area.y + area.h + 8.0) {
            continue;
        }
        // The picture at the largest size of the way (scaling down stays sharp).
        let side = start.map_or(spot.s, |f| f.s.max(spot.s));
        let key = icon_key(&spot.entry, side, ui);
        if sprites.icon(key).is_none() {
            // A text page still being made: drawn now, kept only once it is ready.
            if let Some(sp) = icon_sprite(ui, &spot.entry, side) {
                if glove_ui::paint::textpage::pending() {
                    let pad = (side * PAD).ceil();
                    blit(ui, &sp, pad, x, y, s / side);
                    ui.wake_after(std::time::Duration::from_millis(16));
                } else {
                    sprites.icons.insert(key, (sp, sprites.turn));
                }
            }
        }
        if let Some(sp) = sprites.icon(key) {
            let pad = (sp.size * PAD).ceil();
            blit(ui, sp, pad, x, y, s / sp.size);
        }
        if name {
            let key = name_key(&spot.entry, &spot.name, spot.px, ui);
            if sprites.name(key).is_none() {
                if let Some(sp) = name_sprite(ui, &spot.name, spot.px, ink) {
                    sprites.names.insert(key, (sp, sprites.turn));
                }
            }
            if let Some(sp) = sprites.name(key) {
                blit(ui, sp, NAME_PAD, lx, ly - spot.px * 1.2, 1.0);
            }
        }
    }
    ui.c.set_clip(old_clip);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_is_symmetric() {
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6);
        assert!(ease_in_out(0.25) < 0.25 && ease_in_out(0.75) > 0.75);
    }

    #[test]
    fn the_pictures_stay_for_the_next_switch() {
        let pic = || Sprite::new(tiny_skia::Pixmap::new(4, 4).unwrap(), 4.0);
        let mut sp = Sprites::default();
        sp.icons.insert(1, (pic(), sp.turn));
        sp.icons.insert(2, (pic(), sp.turn));
        sp.transition_done();
        // Back to the other view: the same picture, not made again.
        assert!(sp.icon(1).is_some());
        // Not used in two switches in a row (another folder): it goes; one used in the last
        // switch stays.
        sp.transition_done();
        sp.transition_done();
        assert!(sp.icon(2).is_none());
        assert!(sp.icons.contains_key(&1));
        sp.transition_done();
        assert!(!sp.icons.contains_key(&1));
    }

    #[test]
    fn stagger_spreads_the_start() {
        assert_eq!(staggered(0.0, 0, 10), 0.0);
        assert!(staggered(0.2, 0, 10) > staggered(0.2, 9, 10));
        assert_eq!(staggered(0.2, 9, 10), 0.0);
        assert_eq!(staggered(1.0, 9, 10), 1.0);
        assert_eq!(staggered(1.0, 0, 1), 1.0);
    }
}
