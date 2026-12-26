//! The icons of the files in the tree, the search and the recent projects: those of the icon
//! theme chosen (an extension of the Zed's), or the Glove's: the folders of the Glove and, for
//! the files, the pictures of each kind (the Material Icon Theme's, MIT, with the table of names
//! and endings of the Zed's extension, Apache 2.0) that come inside the program
//! (`data/fileicons.tar.gz`, made by `tools/fileicons.py`) and open, the first time, in the
//! cache. Each picture of the theme is made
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
    /// The name the theme was set with (`None`: not yet).
    static NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The icon theme by its name (empty: the Glove's icons; one that is not installed any more,
/// too).
pub fn set(name: &str) {
    if NAME.with(|n| n.borrow().as_deref() == Some(name)) {
        return;
    }
    NAME.with(|n| *n.borrow_mut() = Some(name.to_string()));
    let theme = if name.is_empty() { builtin() } else { icontheme::all().into_iter().find(|t| t.name == name).or_else(builtin) };
    THEME.with(|t| *t.borrow_mut() = theme);
    PICS.with(|p| p.borrow_mut().clear());
}

/// The pictures of the files that come with the program, opened in the cache (once per version
/// of the pack: its folder has the pack's hash).
const PACK: &[u8] = include_bytes!("../../data/fileicons.tar.gz");

fn builtin() -> Option<IconTheme> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    PACK.hash(&mut h);
    let dir = crate::core::servers::cache_dir().join(format!("fileicons-{:x}", h.finish()));
    if !dir.join("theme.json").exists() {
        let tmp = dir.with_extension("tmp");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).ok()?;
        let archive = tmp.join("pack.tar.gz");
        std::fs::write(&archive, PACK).ok()?;
        let ok = std::process::Command::new("tar").arg("-xzf").arg(&archive).arg("-C").arg(&tmp).status().is_ok_and(|s| s.success());
        let _ = std::fs::remove_file(&archive);
        if !ok || std::fs::rename(&tmp, &dir).is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
            return None;
        }
    }
    let text = std::fs::read_to_string(dir.join("theme.json")).ok()?;
    icontheme::parse(&text, &dir).into_iter().next()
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
