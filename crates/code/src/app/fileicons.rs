//! The icons of the files in the tree, the search and the recent projects: those of the icon
//! theme chosen (an extension of the Zed's), or the Glove's. Each picture of the theme is made
//! once per size (the SVG) and kept by the GPU (a sprite): nothing is painted per frame.

use crate::core::icontheme::{self, IconTheme};
use glove_ui::paint::{icons, sysicons, Pixmap};
use glove_ui::Ui;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type Pic = Option<(Rc<Pixmap>, Rc<Vec<u8>>, u64)>;

thread_local! {
    static THEME: RefCell<Option<IconTheme>> = const { RefCell::new(None) };
    static PICS: RefCell<HashMap<(PathBuf, u32), Pic>> = RefCell::new(HashMap::new());
}

/// The icon theme by its name (empty: the Glove's icons).
pub fn set(name: &str) {
    let now = THEME.with(|t| t.borrow().as_ref().map(|t| t.name.clone()).unwrap_or_default());
    if now == name {
        return;
    }
    let theme = if name.is_empty() { None } else { icontheme::all().into_iter().find(|t| t.name == name) };
    THEME.with(|t| *t.borrow_mut() = theme);
    PICS.with(|p| p.borrow_mut().clear());
}

fn pic(file: &Path, px: u32) -> Pic {
    PICS.with(|p| {
        p.borrow_mut()
            .entry((file.to_path_buf(), px))
            .or_insert_with(|| {
                let img = sysicons::rasterize_file(file, px)?;
                let data = Rc::new(img.data().to_vec());
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                ("gcode-icon", file, px).hash(&mut h);
                Some((Rc::new(img), data, h.finish()))
            })
            .clone()
    })
}

/// Draws the icon of `path` in the square (x, y, s).
pub fn draw(ui: &mut Ui, path: &Path, is_dir: bool, open: bool, x: f32, y: f32, s: f32) {
    let file = THEME.with(|t| t.borrow().as_ref().and_then(|t| t.icon(path, is_dir, open)));
    if let Some(file) = file {
        let k = ui.c.scale;
        let px = (s * k).round().max(1.0) as u32;
        if let Some((img, data, id)) = pic(&file, px) {
            ui.c.draw_sprite(id, img.as_ref().as_ref(), &data, (x * k).round() / k, (y * k).round() / k, 1.0);
            return;
        }
    }
    icons::draw(ui.c, ui.fonts, icons::file_icon(path, is_dir), x, y, s, None);
}
