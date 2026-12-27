//! The icon of a window that no .desktop gives (the Dock, the app switcher, Force Quit): the
//! games of Steam and the programs of X11 showed the white window with the first letter.
//! In order:
//! 1. a Steam game (the `steam_app_<n>` of Proton, or the number Steam gives the process of a
//!    native game): the big icon Steam installs with the game's shortcut
//!    (`steam_icon_<n>` in hicolor);
//! 2. the icon the window itself brings (`_NET_WM_ICON`: Wine takes it from the .exe, SDL and
//!    the toolkits set it), the biggest up to 256 px;
//! 3. the Steam game's small icon in Steam's library cache (`appcache/librarycache/<n>/`).
//!
//! 2 and 3 are read in a thread of their own (its own connection to Xwayland) and saved as a
//! PNG in the cache: the Dock never waits for X11 nor for the disk, and shows the letter until
//! the picture is ready (a fraction of a second, once per window).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use smithay::reexports::x11rb;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

/// The pictures already looked for, by window (`None`: being looked for, or there is none).
fn done() -> &'static Mutex<HashMap<String, Option<PathBuf>>> {
    static DONE: OnceLock<Mutex<HashMap<String, Option<PathBuf>>>> = OnceLock::new();
    DONE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The Steam game of a window: `steam_app_<n>` (Proton) or the number in its process.
fn steam_id(app: &str, pid: Option<u32>) -> Option<String> {
    if let Some(n) = app.strip_prefix("steam_app_").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Some(n.to_string());
    }
    if app.to_ascii_lowercase().starts_with("steam") {
        return None;
    }
    pid.and_then(crate::gamemode::game_id).filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

/// The icon (a name of the icon theme or the path of a PNG) of the window of `app`, or `None`
/// (not yet, or nothing has one). `x11`: the display and the window, for an X11 window.
pub fn icon(app: &str, pid: Option<u32>, x11: Option<(u32, u32)>) -> Option<String> {
    let id = steam_id(app, pid);
    if let Some(id) = &id {
        let name = format!("steam_icon_{id}");
        if glove_paint::sysicons::find("hicolor", &name, 128).is_some() {
            return Some(name);
        }
    }
    let key = match (x11, &id) {
        (Some((_, w)), _) => format!("x{w:x}-{app}"),
        (None, Some(id)) => format!("s{id}"),
        (None, None) => return None,
    };
    let mut map = done().lock().ok()?;
    if let Some(found) = map.get(&key) {
        return found.as_ref().map(|p| p.to_string_lossy().into_owned());
    }
    if map.len() > 512 {
        map.clear();
    }
    map.insert(key.clone(), None);
    drop(map);
    let _ = std::thread::Builder::new().name("glove-winicon".into()).spawn(move || {
        let png = cache_dir().join(format!("{key}.png"));
        let pic = x11.and_then(|(d, w)| window_icon(d, w)).or_else(|| id.as_deref().and_then(library_icon));
        let found = pic.and_then(|p| {
            std::fs::create_dir_all(png.parent()?).ok()?;
            let data = p.encode_png().ok()?;
            std::fs::write(&png, data).ok()?;
            Some(png)
        });
        if let Ok(mut map) = done().lock() {
            map.insert(key, found);
        }
    });
    None
}

fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"))
        .join("glove/window-icons")
}

/// The biggest picture of `_NET_WM_ICON` up to 256 px (or the smallest above it).
fn window_icon(display: u32, window: u32) -> Option<glove_paint::Pixmap> {
    let (conn, _) = x11rb::rust_connection::RustConnection::connect(Some(&format!(":{display}"))).ok()?;
    let atom = conn.intern_atom(false, b"_NET_WM_ICON").ok()?.reply().ok()?.atom;
    let reply = conn.get_property(false, window, atom, AtomEnum::CARDINAL, 0, 4 * 1024 * 1024).ok()?.reply().ok()?;
    let data: Vec<u32> = reply.value32()?.collect();
    best_icon(&data)
}

/// `_NET_WM_ICON` is a list of (width, height, width × height ARGB pixels).
fn best_icon(data: &[u32]) -> Option<glove_paint::Pixmap> {
    let mut best: Option<(u32, u32, usize)> = None;
    let mut i = 0;
    while i + 2 <= data.len() {
        let (w, h) = (data[i], data[i + 1]);
        let n = (w as usize).checked_mul(h as usize)?;
        if w == 0 || h == 0 || i + 2 + n > data.len() {
            break;
        }
        let side = w.max(h);
        let better = match best {
            None => true,
            Some((bw, bh, _)) => {
                let b = bw.max(bh);
                if b > 256 { side < b } else { side <= 256 && side > b }
            }
        };
        if better {
            best = Some((w, h, i + 2));
        }
        i += 2 + n;
    }
    let (w, h, start) = best?;
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for p in &data[start..start + w as usize * h as usize] {
        let a = (p >> 24) & 0xff;
        let pre = |c: u32| ((c * a + 127) / 255) as u8;
        rgba.extend_from_slice(&[pre((p >> 16) & 0xff), pre((p >> 8) & 0xff), pre(p & 0xff), a as u8]);
    }
    glove_paint::Pixmap::from_vec(rgba, glove_paint::tiny_skia::IntSize::from_wh(w, h)?)
}

/// The small icon of a Steam game in Steam's library cache (a JPEG named by its hash).
fn library_icon(id: &str) -> Option<glove_paint::Pixmap> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let roots = [".steam/steam", ".local/share/Steam", ".steam/debian-installation", ".var/app/com.valvesoftware.Steam/.local/share/Steam"];
    for root in roots {
        let dir = home.join(root).join("appcache/librarycache").join(id);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for f in rd.flatten() {
            let p = f.path();
            if is_hash_jpg(&p) {
                if let Ok(img) = glove_paint::image::decode(&p) {
                    return Some(img);
                }
            }
        }
    }
    None
}

fn is_hash_jpg(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "jpg") && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_biggest_icon_up_to_256() {
        // 2x2, then 4x4 (the one chosen), then 300x1 (above 256).
        let mut d = vec![2, 2];
        d.extend([0xff00_00ffu32; 4]);
        d.extend([4, 4]);
        d.extend([0x80ff_0000u32; 16]);
        d.extend([300, 1]);
        d.extend([0u32; 300]);
        let p = super::best_icon(&d).unwrap();
        assert_eq!((p.width(), p.height()), (4, 4));
        // Red at half alpha, premultiplied.
        assert_eq!(&p.data()[..4], &[128, 0, 0, 128]);
        assert_eq!(super::steam_id("steam_app_8870", None).as_deref(), Some("8870"));
        assert!(super::steam_id("steam", None).is_none());
    }
}
