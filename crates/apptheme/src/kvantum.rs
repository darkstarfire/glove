//! The Qt themes: a Kvantum theme `Glove-<id>` for each visual. The `.kvconfig` has the
//! colors and sizes; the `.svg` has the controls, found by id (`button-normal`,
//! `button-normal-top`…): the gel drawings of Glove cut in nine pieces and kept inside as PNG,
//! and plain shapes for the flat parts (menus, fields, lists).

use std::fmt::Write;
use std::path::PathBuf;

use glove_paint::draw::{darken, mix, rgba, with_alpha};
use glove_paint::theme::Theme;
use glove_paint::tiny_skia::{IntRect, Pixmap};
use glove_paint::Color;

use crate::images::{images, BUTTON, BUTTON_BODY};
use crate::{hex, theme_name, ThemeFile, MARK};

const EDGES: [&str; 8] = ["top", "bottom", "left", "right", "topleft", "topright", "bottomleft", "bottomright"];

/// Base64 for the images kept inside the SVG.
fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Writes the SVG pieces of one element, placed from `y` down: returns the next free `y`.
struct Svg {
    body: String,
    y: f32,
}

/// The insets of the nine-piece cut of an image, in points: top, right, bottom, left.
#[derive(Clone, Copy)]
struct Cut(f32, f32, f32, f32);

impl Svg {
    fn new() -> Self {
        Svg { body: String::new(), y: 0.0 }
    }

    fn image(&mut self, id: &str, x: f32, y: f32, w: f32, h: f32, pm: &Pixmap) {
        let Ok(png) = pm.encode_png() else { return };
        let _ = writeln!(self.body, r#"<image id="{id}" x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="none" xlink:href="data:image/png;base64,{}"/>"#, base64(&png));
    }

    fn rect(&mut self, id: &str, x: f32, y: f32, w: f32, h: f32, fill: Color) {
        let c = fill.to_color_u8();
        let _ = writeln!(self.body, r#"<rect id="{id}" x="{x}" y="{y}" width="{w}" height="{h}" fill="{}" fill-opacity="{:.3}"/>"#, hex(fill), c.alpha() as f32 / 255.0);
    }

    /// Element `name` in state `state` from a 2× image of `size` points cut by `cut`.
    fn sliced(&mut self, name: &str, state: &str, png2: &[u8], size: (f32, f32), cut: Cut) {
        let Ok(pm) = Pixmap::decode_png(png2) else { return };
        let k = pm.width() as f32 / size.0;
        let Cut(t, r, b, l) = cut;
        let (w, h) = size;
        let xs = [0.0, l, w - r, w];
        let ys = [0.0, t, h - b, h];
        let (ox, oy) = (0.0, self.y);
        let piece = |col: usize, row: usize| -> Option<(f32, f32, f32, f32, Pixmap)> {
            let (x0, x1, y0, y1) = (xs[col], xs[col + 1], ys[row], ys[row + 1]);
            let r = IntRect::from_xywh((x0 * k).round() as i32, (y0 * k).round() as i32, (((x1 - x0) * k).round() as u32).max(1), (((y1 - y0) * k).round() as u32).max(1))?;
            Some((x0, y0, x1 - x0, y1 - y0, pm.clone_rect(r)?))
        };
        let parts = [("topleft", 0, 0), ("top", 1, 0), ("topright", 2, 0), ("left", 0, 1), ("", 1, 1), ("right", 2, 1), ("bottomleft", 0, 2), ("bottom", 1, 2), ("bottomright", 2, 2)];
        for (edge, col, row) in parts {
            if let Some((x, y, pw, ph, p)) = piece(col, row) {
                let id = if edge.is_empty() { format!("{name}-{state}") } else { format!("{name}-{state}-{edge}") };
                self.image(&id, ox + x, oy + y, pw, ph, &p);
            }
        }
        self.y += h + 4.0;
    }

    /// Element `name` in state `state`: a plain fill with a 1-point border (`None` = none).
    fn flat(&mut self, name: &str, state: &str, fill: Color, border: Option<Color>) {
        let (w, h, e) = (20.0, 20.0, 1.0);
        let y = self.y;
        self.rect(&format!("{name}-{state}"), e, y + e, w - 2.0 * e, h - 2.0 * e, fill);
        let edge = border.unwrap_or(fill);
        let pieces = [
            ("top", e, 0.0, w - 2.0 * e, e),
            ("bottom", e, h - e, w - 2.0 * e, e),
            ("left", 0.0, e, e, h - 2.0 * e),
            ("right", w - e, e, e, h - 2.0 * e),
            ("topleft", 0.0, 0.0, e, e),
            ("topright", w - e, 0.0, e, e),
            ("bottomleft", 0.0, h - e, e, e),
            ("bottomright", w - e, h - e, e, e),
        ];
        for (edge_name, x, py, pw, ph) in pieces {
            self.rect(&format!("{name}-{state}-{edge_name}"), x, y + py, pw, ph, edge);
        }
        self.y += h + 4.0;
    }

    fn finish(self) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- {MARK} -->\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"64\" height=\"{}\">\n{}</svg>\n",
            self.y.ceil(),
            self.body
        )
    }
}

/// The `.svg` of theme `t`.
pub fn svg(t: &Theme) -> String {
    let imgs = images(t);
    let png = |n: &str| imgs.iter().find(|i| i.name == n).map(|i| i.png2.clone());
    let mut s = Svg::new();
    let side = ((BUTTON.0 - 8.0) / 2.0).floor();
    let top = (BUTTON_BODY / 2.0).floor();
    let button_cut = Cut(top, side, BUTTON.1 - top - 1.0, side);
    // Push buttons and tabs: the gel, the pressed one darker, the checked one in the accent.
    for name in ["button", "tab"] {
        for (state, img) in [("normal", "button"), ("focused", "button"), ("pressed", "button-active"), ("toggled", "button-default"), ("disabled", "button")] {
            if let Some(p) = png(img) {
                s.sliced(name, state, &p, BUTTON, button_cut);
            }
        }
    }
    // Scrollbars (the aqua ones in the classic visuals, a thin plain bar in the modern ones).
    if let (Some(thumb), Some(trough)) = (png("scroll-thumb-v"), png("scroll-trough-v")) {
        let size = crate::images::SCROLL;
        let cut = Cut(7.0, 7.0, 7.0, 7.0);
        for state in ["normal", "focused", "pressed"] {
            s.sliced("scrollbarslider", state, &thumb, size, cut);
        }
        s.sliced("scrollbargroove", "normal", &trough, size, cut);
    } else {
        let thumb = with_alpha(t.text_dim, 0.6);
        for state in ["normal", "focused", "pressed"] {
            s.flat("scrollbarslider", state, thumb, None);
        }
        s.flat("scrollbargroove", "normal", with_alpha(t.list_bg, 0.0), None);
    }
    // The flat parts.
    let border = t.control_border;
    s.flat("lineedit", "normal", t.list_bg, Some(border));
    s.flat("lineedit", "focused", t.list_bg, Some(t.accent));
    s.flat("common", "normal", t.list_bg, Some(t.separator));
    s.flat("menu", "normal", t.menu_bg_b, Some(t.separator));
    s.flat("menuitem", "focused", t.menu_hot, None);
    s.flat("menubaritem", "focused", t.menu_hot, None);
    s.flat("itemview", "focused", mix(t.list_bg, t.highlight, 0.4), None);
    s.flat("itemview", "toggled", t.highlight, None);
    s.flat("itemview", "pressed", t.highlight, None);
    s.flat("header", "normal", t.body_b, Some(t.separator));
    s.flat("header", "pressed", darken(t.body_b, 0.08), Some(t.separator));
    s.flat("progress", "normal", t.accent, None);
    s.flat("progress-pattern", "normal", t.accent, None);
    s.flat("tooltip", "normal", rgba(255, 255, 210, 255), Some(t.control_border));
    s.flat("checkbox", "normal", t.control_bg, Some(border));
    s.flat("checkbox", "toggled", t.accent, Some(darken(t.accent, 0.2)));
    s.flat("radio", "normal", t.control_bg, Some(border));
    s.flat("radio", "toggled", t.accent, Some(darken(t.accent, 0.2)));
    s.flat("slider", "normal", t.separator, None);
    s.flat("slidercursor", "normal", t.control_bg, Some(border));
    s.finish()
}

fn c(col: Color) -> String {
    hex(col)
}

/// The `.kvconfig` of theme `t`.
pub fn kvconfig(t: &Theme) -> String {
    let fg = c(t.text);
    let button_fg = if t.dark { fg.clone() } else { c(rgba(20, 20, 24, 255)) };
    let toggled_fg = if t.modern { "#ffffff".to_string() } else { button_fg.clone() };
    let sel_fg = c(crate::text_on(t.highlight));
    let mut s = String::new();
    let _ = writeln!(s, "# {MARK}");
    let _ = writeln!(
        s,
        "[%General]\nauthor=Glove\ncomment=The {} visual of Glove\nleft_tabs=false\nattach_active_tab=false\nembedded_tabs=true\ngroup_toolbar_buttons=false\ncomposite=true\nmenu_shadow_depth=6\ntooltip_shadow_depth=4\nscroll_width={}\nscroll_arrows=false\nscroll_min_extent=36\ntransient_scrollbar={}\ncheck_size=14\nmenubar_mouse_tracking=true\ntoolbutton_style=0\ntranslucent_windows=false\nblurring=false\npopup_blurring=false\nspread_menuitems=true\ncombo_as_lineedit=true\ncombo_menu=true\ninline_spin_indicators=true\nanimate_states=false\nbutton_icon_size=16\nsmall_icon_size=16\nlarge_icon_size=32\ntoolbar_icon_size=22\n",
        theme_name(t.variant),
        if t.modern { 10 } else { 15 },
        t.modern
    );
    let _ = writeln!(
        s,
        "[GeneralColors]\nwindow.color={}\nbase.color={}\nalt.base.color={}\nbutton.color={}\nlight.color={}\nmid.light.color={}\ndark.color={}\nmid.color={}\nhighlight.color={}\ninactive.highlight.color={}\ntext.color={fg}\nwindow.text.color={fg}\nbutton.text.color={button_fg}\ndisabled.text.color={}\ntooltip.text.color=#000000\nhighlight.text.color={sel_fg}\nlink.color={}\nlink.visited.color={}\nprogress.indicator.text.color=#ffffff\n",
        c(t.body_a),
        c(t.list_bg),
        c(if t.dark { darken(t.list_bg, -0.05) } else { t.body_b }),
        c(crate::images::button_gray()),
        c(if t.dark { rgba(90, 90, 96, 255) } else { rgba(255, 255, 255, 255) }),
        c(t.body_b),
        c(t.control_border),
        c(t.separator),
        c(t.highlight),
        c(mix(t.highlight, t.body_a, 0.5)),
        c(t.text_dim),
        c(t.accent),
        c(darken(t.accent, 0.25)),
    );
    let _ = writeln!(s, "[Hacks]\nrespect_darkness=true\nno_selection_tint=true\n");
    let _ = writeln!(
        s,
        "[PanelButtonCommand]\nframe=true\nframe.element=button\nframe.top={top}\nframe.bottom={bottom}\nframe.left={side}\nframe.right={side}\ninterior=true\ninterior.element=button\nindicator.size=9\ntext.normal.color={button_fg}\ntext.focus.color={button_fg}\ntext.press.color={button_fg}\ntext.toggle.color={toggled_fg}\ntext.margin.top=1\ntext.margin.bottom=3\ntext.margin.left=8\ntext.margin.right=8\nmin_height=22\n",
        top = (BUTTON_BODY / 2.0).floor(),
        bottom = BUTTON.1 - (BUTTON_BODY / 2.0).floor() - 1.0,
        side = ((BUTTON.0 - 8.0) / 2.0).floor(),
    );
    let _ = writeln!(s, "[PanelButtonTool]\ninherits=PanelButtonCommand\n");
    let _ = writeln!(s, "[ToolbarButton]\ninherits=PanelButtonCommand\nframe=false\ninterior=false\n");
    let _ = writeln!(s, "[Tab]\ninherits=PanelButtonCommand\nframe.element=tab\ninterior.element=tab\ntext.toggle.color={toggled_fg}\n");
    let _ = writeln!(s, "[TabFrame]\ninherits=GenericFrame\n");
    let _ = writeln!(s, "[ComboBox]\ninherits=PanelButtonCommand\n");
    let _ = writeln!(s, "[Scrollbar]\ninherits=PanelButtonCommand\nframe=false\ninterior=false\n");
    let _ = writeln!(s, "[ScrollbarSlider]\nframe=true\nframe.element=scrollbarslider\nframe.top=7\nframe.bottom=7\nframe.left=7\nframe.right=7\ninterior=true\ninterior.element=scrollbarslider\n");
    let _ = writeln!(s, "[ScrollbarGroove]\nframe=true\nframe.element=scrollbargroove\nframe.top=7\nframe.bottom=7\nframe.left=7\nframe.right=7\ninterior=true\ninterior.element=scrollbargroove\n");
    let _ = writeln!(s, "[GenericFrame]\nframe=true\nframe.element=common\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=false\n");
    // Without its own section the group box falls to Kvantum's default (a thick black frame).
    let _ = writeln!(s, "[GroupBox]\ninherits=GenericFrame\nframe=true\nframe.element=common\ninterior=false\ntext.normal.color={fg}\ntext.focus.color={fg}\ntext.bold=false\n");
    let _ = writeln!(s, "[LineEdit]\nframe=true\nframe.element=lineedit\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=true\ninterior.element=lineedit\ntext.margin.left=3\ntext.margin.right=3\n");
    let _ = writeln!(s, "[Menu]\nframe=true\nframe.element=menu\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=true\ninterior.element=menu\ntext.normal.color={}\n", c(t.menu_text));
    let _ = writeln!(s, "[MenuItem]\nframe=false\ninterior=true\ninterior.element=menuitem\ntext.normal.color={}\ntext.focus.color=#ffffff\ntext.margin.top=2\ntext.margin.bottom=2\ntext.margin.left=8\ntext.margin.right=8\n", c(t.menu_text));
    let _ = writeln!(s, "[MenuBar]\nframe=false\ninterior=false\n");
    let _ = writeln!(s, "[MenuBarItem]\nframe=false\ninterior=true\ninterior.element=menubaritem\ntext.normal.color={fg}\ntext.focus.color=#ffffff\ntext.margin.left=6\ntext.margin.right=6\n");
    let _ = writeln!(s, "[ItemView]\nframe=false\ninterior=true\ninterior.element=itemview\ntext.normal.color={fg}\ntext.focus.color={fg}\ntext.press.color={fg}\ntext.toggle.color={sel_fg}\n");
    let _ = writeln!(s, "[HeaderSection]\nframe=true\nframe.element=header\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=true\ninterior.element=header\ntext.normal.color={fg}\ntext.margin.left=6\ntext.margin.right=6\n");
    let _ = writeln!(s, "[Progressbar]\ninherits=GenericFrame\n");
    let _ = writeln!(s, "[ProgressbarContents]\nframe=false\ninterior=true\ninterior.element=progress\n");
    let _ = writeln!(s, "[ToolTip]\nframe=true\nframe.element=tooltip\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=true\ninterior.element=tooltip\ntext.normal.color=#000000\n");
    let _ = writeln!(s, "[CheckBox]\nframe=true\nframe.element=checkbox\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=true\ninterior.element=checkbox\ntext.normal.color={fg}\n");
    let _ = writeln!(s, "[RadioButton]\ninherits=CheckBox\nframe.element=radio\ninterior.element=radio\n");
    let _ = writeln!(s, "[Slider]\nframe=false\ninterior=true\ninterior.element=slider\n");
    let _ = writeln!(s, "[SliderCursor]\nframe=true\nframe.element=slidercursor\nframe.top=1\nframe.bottom=1\nframe.left=1\nframe.right=1\ninterior=true\ninterior.element=slidercursor\n");
    let _ = writeln!(s, "[Toolbar]\nframe=false\ninterior=false\n");
    let _ = writeln!(s, "[Window]\ninterior=false\nframe=false\n");
    s
}

/// The files of the Kvantum theme of `t`, under `.config/Kvantum/Glove-<id>/`.
pub fn kvantum_theme(t: &Theme) -> Vec<ThemeFile> {
    let name = theme_name(t.variant);
    let dir = PathBuf::from(".config/Kvantum").join(&name);
    vec![
        ThemeFile { path: dir.join(format!("{name}.kvconfig")), data: kvconfig(t).into_bytes() },
        ThemeFile { path: dir.join(format!("{name}.svg")), data: svg(t).into_bytes() },
    ]
}

/// The element ids every theme has (one per drawn state), checked by the tests.
pub fn required_ids() -> Vec<String> {
    let mut v = Vec::new();
    for name in ["button", "tab"] {
        for state in ["normal", "pressed", "toggled"] {
            v.push(format!("{name}-{state}"));
            v.extend(EDGES.iter().map(|e| format!("{name}-{state}-{e}")));
        }
    }
    for id in ["common-normal", "scrollbarslider-normal", "scrollbargroove-normal", "lineedit-normal", "menu-normal", "menuitem-focused", "itemview-toggled", "header-normal", "progress-normal"] {
        v.push(id.to_string());
        v.extend(EDGES.iter().map(|e| format!("{id}-{e}")));
    }
    v
}

/// Where Qt looks for style plugins: the folders of `QT_PLUGIN_PATH`, then the system ones.
pub fn plugin_dirs(qt_plugin_path: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = qt_plugin_path.map(|p| std::env::split_paths(p).collect()).unwrap_or_default();
    for lib in ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib", "/usr/lib64"] {
        for qt in ["qt6", "qt5"] {
            dirs.push(PathBuf::from(lib).join(qt).join("plugins"));
        }
    }
    dirs
}

/// Whether the Kvantum style plugin is in one of `dirs`.
pub fn plugin_present(dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|d| d.join("styles/libkvantum.so").is_file())
}

/// The `QT_STYLE_OVERRIDE` Glove gives the apps it opens: `kvantum` only with the option on,
/// the plugin installed and no value of the user's own (`user`, which then stays as it is).
pub fn style_override(user: Option<&std::ffi::OsStr>, app_theming: bool, plugin: bool) -> Option<&'static str> {
    (user.is_none_or(|u| u.is_empty()) && app_theming && plugin).then_some("kvantum")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use glove_paint::theme::Variant;

    #[test]
    fn base64_as_the_standard_says() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn every_visual_has_the_elements_kvantum_looks_for() {
        for v in Variant::ALL {
            let t = theme(v, "blue");
            let svg = svg(&t);
            for id in required_ids() {
                assert!(svg.contains(&format!("id=\"{id}\"")), "{v:?}: {id} missing");
            }
            // Every id once.
            let ids: Vec<&str> = svg.split("id=\"").skip(1).map(|r| r.split('"').next().unwrap()).collect();
            let mut sorted = ids.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), ids.len(), "{v:?}: repeated ids");
        }
    }

    #[test]
    fn kvconfig_with_the_colors_of_the_visual() {
        let t = theme(Variant::Grafite, "green");
        let k = kvconfig(&t);
        assert!(k.contains(&format!("window.color={}", hex(t.body_a))));
        assert!(k.contains("highlight.color=#c4f0b4"));
        // Black text on the pastel selection, also in the dark visual.
        assert!(kvconfig(&theme(Variant::ModernoEscuro, "blue")).contains("highlight.text.color=#000000"));
        assert!(k.contains(&format!("link.color={}", hex(t.accent))));
        let dark = kvconfig(&theme(Variant::ModernoEscuro, "blue"));
        assert!(dark.contains(&format!("text.color={}", hex(Theme::new(Variant::ModernoEscuro).text))));
        // Sections Qt widgets need, or Kvantum draws its own default (the black group frame).
        for sec in ["[PanelButtonCommand]", "[Tab]", "[GroupBox]", "[GenericFrame]", "[LineEdit]", "[ComboBox]", "[Window]"] {
            assert!(k.contains(sec), "{sec} missing");
        }
        let files = kvantum_theme(&t);
        assert_eq!(files[0].path, PathBuf::from(".config/Kvantum/Glove-graphite/Glove-graphite.kvconfig"));
        assert_eq!(files[1].path, PathBuf::from(".config/Kvantum/Glove-graphite/Glove-graphite.svg"));
    }

    #[test]
    fn style_override_rule() {
        use std::ffi::OsStr;
        assert_eq!(style_override(None, true, true), Some("kvantum"));
        assert_eq!(style_override(None, true, false), None, "no plugin: Qt keeps its own style");
        assert_eq!(style_override(None, false, true), None, "option off");
        assert_eq!(style_override(Some(OsStr::new("Fusion")), true, true), None, "the user's value stays");
        assert_eq!(style_override(Some(OsStr::new("")), true, true), Some("kvantum"));
    }

    #[test]
    fn plugin_in_a_folder() {
        let dir = std::env::temp_dir().join(format!("glove-kv-plugin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dirs = plugin_dirs(Some(dir.as_os_str()));
        assert_eq!(dirs[0], dir);
        let only = vec![dir.clone()];
        assert!(!plugin_present(&only));
        std::fs::create_dir_all(dir.join("styles")).unwrap();
        std::fs::write(dir.join("styles/libkvantum.so"), b"").unwrap();
        assert!(plugin_present(&only));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
