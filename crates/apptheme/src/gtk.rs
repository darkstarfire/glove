//! The GTK themes: a GTK 3 theme `Glove-<id>` for each visual (the Adwaita that comes inside
//! GTK, with the colors and the drawn controls of the visual on top), and the colors of the
//! visual for GTK 4/libadwaita, which takes no theme.

use std::path::PathBuf;

use glove_paint::theme::Theme;

use crate::images::{images, BUTTON, BUTTON_BODY, SCROLL};
use crate::{hex, theme_name, ThemeFile, MARK};

/// The first line of every gtk.css of Glove: the version and the selection color, so that
/// the themes are made again only when one of them changes.
pub fn stamp(highlight: &str) -> String {
    format!("/* {MARK}; highlight={highlight} */")
}

fn rgba_css(c: glove_paint::Color, a: f32) -> String {
    let (r, g, b) = crate::rgb8(c);
    format!("rgba({r},{g},{b},{a})")
}

fn scaled(name: &str) -> String {
    format!("-gtk-scaled(url(\"assets/{name}.png\"), url(\"assets/{name}@2.png\"))")
}

/// A border image cut around the round ends of a gel of `size` points.
/// GTK 3 draws only the edges of a border image, never its middle (not even with `fill`):
/// the middle gets the color of the image there, painted inside the edges only, or the
/// window showed through as a dark bar across every button (seen in the Eclipse).
fn gel_border(name: &str, size: (f32, f32), body: f32, center: [u8; 4]) -> String {
    let side = ((size.0 - 8.0) / 2.0).floor();
    let top = (body / 2.0).floor();
    let bottom = (size.1 - top - 1.0).max(1.0);
    let [r, g, b, a] = center;
    format!(
        "border-image: {} {top} {side} {bottom} {side} / {top}px {side}px {bottom}px {side}px stretch; background-color: rgba({r}, {g}, {b}, {:.3}); background-clip: padding-box;",
        scaled(name),
        a as f32 / 255.0
    )
}

/// The gtk.css of theme `t` (made with the selection color `highlight`).
pub fn gtk3_css(t: &Theme, highlight: &str) -> String {
    let all = images(t);
    let imgs: Vec<&str> = all.iter().map(|i| i.name).collect();
    let center = |name: &str| all.iter().find(|i| i.name == name).map_or([0, 0, 0, 0], |i| i.center);
    let bg = hex(t.body_a);
    let fg = hex(t.text);
    let base = hex(t.list_bg);
    let sel = hex(t.highlight);
    let sel_fg = hex(crate::text_on(t.highlight));
    let accent = hex(t.accent);
    let border = hex(t.control_border);
    let sep = hex(t.separator);
    let dim = hex(t.text_dim);
    let menu_bg = hex(t.menu_bg_b);
    let menu_fg = hex(t.menu_text);
    let hot = hex(t.menu_hot);
    let default_fg = if t.modern { "#ffffff".to_string() } else { fg.clone() };
    let button_fg = if t.dark { fg.clone() } else { hex(glove_paint::draw::rgba(20, 20, 24, 255)) };
    let mut s = String::new();
    s.push_str(&stamp(highlight));
    s.push('\n');
    s.push_str(&format!(
        "@import url(\"resource:///org/gtk/libgtk/theme/Adwaita/gtk-contained{}.css\");\n\n",
        if t.dark { "-dark" } else { "" }
    ));
    // The named colors (read by apps and by parts of Adwaita).
    for (n, c) in [
        ("theme_bg_color", &bg),
        ("theme_fg_color", &fg),
        ("theme_base_color", &base),
        ("theme_text_color", &fg),
        ("theme_selected_bg_color", &sel),
        ("theme_selected_fg_color", &sel_fg),
        ("insensitive_fg_color", &dim),
        ("borders", &border),
        ("accent_color", &accent),
        ("accent_bg_color", &accent),
        ("window_bg_color", &bg),
        ("window_fg_color", &fg),
        ("view_bg_color", &base),
        ("view_fg_color", &fg),
        ("headerbar_bg_color", &bg),
        ("headerbar_fg_color", &fg),
        ("popover_bg_color", &menu_bg),
        ("popover_fg_color", &menu_fg),
    ] {
        s.push_str(&format!("@define-color {n} {c};\n"));
    }
    s.push('\n');
    // Windows: the body of the visual (pinstripes in Listras and Grafite).
    let stripes = if imgs.contains(&"stripes") { format!(" background-image: {};", scaled("stripes")) } else { String::new() };
    s.push_str(&format!("window, .background, dialog, messagedialog {{ background-color: {bg}; color: {fg};{stripes} }}\n"));
    // Bars: brushed metal in Metal, the body color in the others.
    let bars = if imgs.contains(&"metal") {
        format!("background-color: {bg}; background-image: {}; background-size: 100% 100%;", scaled("metal"))
    } else {
        format!("background-color: {bg}; background-image: none;")
    };
    s.push_str(&format!("headerbar, .titlebar, toolbar, .toolbar, menubar, .primary-toolbar {{ {bars} color: {fg}; border-color: {sep}; box-shadow: none; }}\n"));
    // Views, entries and lists.
    s.push_str(&format!(".view, textview text, treeview.view, iconview, list, row, entry, spinbutton:not(.vertical) {{ background-color: {base}; color: {fg}; }}\n"));
    s.push_str(&format!("entry, spinbutton {{ border-color: {border}; box-shadow: none; }}\n"));
    s.push_str(&format!("entry:focus, spinbutton:focus {{ border-color: {accent}; box-shadow: 0 0 0 2px {}; }}\n", rgba_css(t.accent, 0.35)));
    // The selection color chosen in Appearance.
    s.push_str(&format!("selection, *:selected, .view:selected, treeview.view:selected, row:selected, iconview:selected, entry selection, textview text selection {{ background-color: {sel}; color: {sel_fg}; }}\n"));
    // Menus.
    s.push_str(&format!("menu, .menu, .context-menu, popover, popover.background, popover.menu {{ background-color: {menu_bg}; color: {menu_fg}; border-color: {sep}; }}\n"));
    s.push_str(&format!("menu menuitem:hover, .menu menuitem:hover, menubar > menuitem:hover, popover modelbutton:hover {{ background-color: {hot}; color: #ffffff; }}\n"));
    s.push_str(&format!("menu separator, popover separator, separator {{ background-color: {sep}; }}\n"));
    // Buttons: the gel of Glove (flat in the modern visuals), the default one in the accent.
    let button = gel_border("button", BUTTON, BUTTON_BODY, center("button"));
    let pressed = gel_border("button-active", BUTTON, BUTTON_BODY, center("button-active"));
    let default = gel_border("button-default", BUTTON, BUTTON_BODY, center("button-default"));
    let default_pressed = gel_border("button-default-active", BUTTON, BUTTON_BODY, center("button-default-active"));
    let reset = "background: none; background-image: none; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; border-style: solid; outline-color: transparent;";
    let plain = "button:not(.flat):not(.titlebutton), combobox button, notebook > header > tabs > tab";
    s.push_str(&format!("{plain} {{ {reset} {button} color: {button_fg}; min-height: 16px; padding: 2px 12px 4px 12px; }}\n"));
    s.push_str(&format!("button:not(.flat):hover, combobox button:hover {{ {button} }}\n"));
    s.push_str(&format!("button:not(.flat):active, button:not(.flat):checked, combobox button:active, notebook > header > tabs > tab:active {{ {reset} {pressed} }}\n"));
    s.push_str(&format!(
        "button.default, button.suggested-action, button.default:hover, button.suggested-action:hover, notebook > header > tabs > tab:checked {{ {reset} {default} color: {default_fg}; }}\n"
    ));
    s.push_str(&format!("button.default:active, button.suggested-action:active, notebook > header > tabs > tab:checked:active {{ {reset} {default_pressed} }}\n"));
    s.push_str("button:disabled, combobox button:disabled { opacity: 0.55; }\n");
    s.push_str(&format!("button.flat:hover {{ background-color: {}; }}\n", rgba_css(t.accent, 0.12)));
    // Notebook tabs side by side, as the segments of Glove.
    s.push_str("notebook > header > tabs > tab { margin: 0 1px; }\n");
    // Check boxes, radios and switches in the accent.
    s.push_str(&format!(
        "check:checked, radio:checked, checkbutton check:checked, radiobutton radio:checked, switch:checked, progressbar progress, scale highlight, levelbar block.filled {{ background-image: none; background-color: {accent}; border-color: {}; color: #ffffff; }}\n",
        hex(glove_paint::draw::darken(t.accent, 0.2))
    ));
    // List headers: a light gradient with a separator line.
    s.push_str(&format!(
        "treeview.view header button:not(.flat):not(.titlebutton), treeview.view header button:not(.flat):hover, treeview.view header button:not(.flat):active, list header, columnview header button:not(.flat):not(.titlebutton) {{ {reset} border-image: none; border-width: 0 1px 1px 0; border-color: {sep}; border-radius: 0; background-image: linear-gradient(to bottom, {}, {}); color: {fg}; padding: 1px 6px; }}\n",
        hex(t.body_b),
        hex(glove_paint::draw::darken(t.body_a, 0.06))
    ));
    s.push_str(&format!("link, *:link, button.link {{ color: {accent}; }}\n"));
    // The aqua scrollbars in the classic visuals (always shown, as on the Mac of the time).
    if imgs.contains(&"scroll-thumb-v") {
        let w = SCROLL.0;
        let cut = (w / 2.0).floor();
        let edge = |name: &str| format!("border-image: {} {cut} {cut} {cut} {cut} / {cut}px {cut}px {cut}px {cut}px stretch;", scaled(name));
        s.push_str("scrollbar { background: none; background-image: none; border: none; -GtkScrollbar-has-backward-stepper: false; -GtkScrollbar-has-forward-stepper: false; }\n");
        s.push_str(&format!("scrollbar.vertical trough {{ {} background: none; min-width: {}px; }}\n", edge("scroll-trough-v"), w as i32));
        s.push_str(&format!("scrollbar.horizontal trough {{ {} background: none; min-height: {}px; }}\n", edge("scroll-trough-h"), w as i32));
        s.push_str(&format!("scrollbar.vertical slider {{ {} background: none; border-radius: 0; min-width: {}px; min-height: 30px; margin: 0; }}\n", edge("scroll-thumb-v"), w as i32 - 2));
        s.push_str(&format!("scrollbar.horizontal slider {{ {} background: none; border-radius: 0; min-height: {}px; min-width: 30px; margin: 0; }}\n", edge("scroll-thumb-h"), w as i32 - 2));
    }
    s
}

/// The files of the GTK 3 theme of `t`, under `.local/share/themes/Glove-<id>/`.
pub fn gtk3_theme(t: &Theme, highlight: &str) -> Vec<ThemeFile> {
    let dir = PathBuf::from(".local/share/themes").join(theme_name(t.variant));
    let mut out = vec![
        ThemeFile {
            path: dir.join("index.theme"),
            data: format!("[Desktop Entry]\nType=X-GNOME-Metatheme\nName={}\nComment={MARK}\nEncoding=UTF-8\n\n[X-GNOME-Metatheme]\nGtkTheme={}\n", theme_name(t.variant), theme_name(t.variant)).into_bytes(),
        },
        ThemeFile { path: dir.join("gtk-3.0/gtk.css"), data: gtk3_css(t, highlight).into_bytes() },
    ];
    for i in images(t) {
        out.push(ThemeFile { path: dir.join(format!("gtk-3.0/assets/{}.png", i.name)), data: i.png1 });
        out.push(ThemeFile { path: dir.join(format!("gtk-3.0/assets/{}@2.png", i.name)), data: i.png2 });
    }
    out
}

/// Where Glove's part of the gtk.css of GTK 4 starts and ends.
pub const GTK4_BEGIN: &str = "/* Glove: begin (made by Glove from the chosen visual; edit outside this block) */";
pub const GTK4_END: &str = "/* Glove: end */";

/// The accent of the visual for GTK 4/libadwaita (its named colors).
pub fn gtk4_block(t: &Theme) -> String {
    // Only the accent. GTK 4 reads this file once, when the app opens, and has no media query
    // for light or dark (4.18): a background or text color here would stay in an open app when
    // the portal switches it to dark or light, and leave it half and half. Light or dark, with
    // their backgrounds, texts and selections, come from the portal.
    let a = hex(t.accent);
    format!(
        "{GTK4_BEGIN}\n@define-color accent_color {a};\n@define-color accent_bg_color {a};\n@define-color accent_fg_color #ffffff;\n:root {{ --accent-bg-color: {a}; --accent-color: {a}; --accent-fg-color: #ffffff; }}\n{GTK4_END}\n"
    )
}

/// `existing` (the gtk.css of GTK 4) with Glove's block put in place of the old one, or at
/// the end; `None` takes the block away. The lines of the user stay as they were.
pub fn with_gtk4_block(existing: &str, block: Option<&str>) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in existing.lines() {
        if line.trim() == GTK4_BEGIN {
            inside = true;
            // The blank line Glove put before its block goes with it.
            if out.ends_with("\n\n") {
                out.pop();
            }
            continue;
        }
        if inside {
            if line.trim() == GTK4_END {
                inside = false;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    let kept = out.trim_end_matches('\n');
    let mut out = if kept.is_empty() { String::new() } else { format!("{kept}\n") };
    if let Some(b) = block {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use glove_paint::theme::Variant;

    #[test]
    fn css_of_each_visual() {
        for v in Variant::ALL {
            let t = theme(v, "green");
            let css = gtk3_css(&t, "green");
            assert!(css.starts_with(&stamp("green")), "{v:?}");
            assert_eq!(css.contains("gtk-contained-dark.css"), v == Variant::ModernoEscuro, "{v:?}");
            assert!(css.contains(&format!("@define-color theme_selected_bg_color {};", hex(t.highlight))), "{v:?}");
            assert!(css.contains("#c4f0b4"), "{v:?}: the green selection");
            assert!(css.contains("@define-color theme_selected_fg_color #000000;"), "{v:?}: dark text on the pastel selection");
            assert!(css.contains(&format!("@define-color accent_color {};", hex(t.accent))), "{v:?}");
            assert!(css.contains("assets/button-default.png"), "{v:?}");
            assert_eq!(css.contains("assets/stripes.png"), matches!(v, Variant::Listras | Variant::Grafite), "{v:?}");
            assert_eq!(css.contains("assets/metal.png"), v == Variant::Metal, "{v:?}");
            assert_eq!(css.contains("scroll-thumb-v"), !t.modern, "{v:?}");
            // Every image the CSS names is in the theme.
            let files: Vec<String> = gtk3_theme(&t, "green").iter().map(|f| f.path.to_string_lossy().into_owned()).collect();
            for name in css.split("assets/").skip(1).map(|r| r.split('"').next().unwrap()) {
                assert!(files.iter().any(|f| f.ends_with(&format!("gtk-3.0/assets/{name}"))), "{v:?}: {name} missing");
            }
        }
    }

    /// GTK 3 only takes one simple selector inside `:not()`; a compound one drops the whole rule.
    #[test]
    fn not_takes_simple_selectors() {
        for v in Variant::ALL {
            let css = gtk3_css(&theme(v, "blue"), "blue");
            for inner in css.split(":not(").skip(1).map(|r| r.split(')').next().unwrap()) {
                let body = inner.trim_start_matches(['.', ':']);
                assert!(body.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{v:?}: :not({inner})");
            }
        }
    }

    #[test]
    fn theme_files_in_place() {
        let files = gtk3_theme(&theme(Variant::Grafite, "blue"), "blue");
        let paths: Vec<String> = files.iter().map(|f| f.path.to_string_lossy().into_owned()).collect();
        assert!(paths.contains(&".local/share/themes/Glove-graphite/index.theme".to_string()));
        assert!(paths.contains(&".local/share/themes/Glove-graphite/gtk-3.0/gtk.css".to_string()));
        assert!(paths.contains(&".local/share/themes/Glove-graphite/gtk-3.0/assets/button@2.png".to_string()));
    }

    #[test]
    fn gtk4_block_keeps_the_users_rules() {
        let mine = "/* mine */\nwindow { font-size: 12px; }\n";
        let t = theme(Variant::Grafite, "blue");
        let once = with_gtk4_block(mine, Some(&gtk4_block(&t)));
        assert!(once.starts_with(mine));
        assert!(once.contains(&hex(t.accent)));
        let other = theme(Variant::ModernoEscuro, "blue");
        let twice = with_gtk4_block(&once, Some(&gtk4_block(&other)));
        assert_eq!(twice.matches(GTK4_BEGIN).count(), 1);
        assert!(twice.contains(&hex(other.accent)));
        // No background or text colors: they would not follow a live switch to dark.
        assert!(!twice.contains("window_bg_color") && !twice.contains("view_bg_color"), "{twice}");
        assert!(twice.starts_with(mine));
        let after = format!("{twice}.mine-after {{ color: red; }}\n");
        let again = with_gtk4_block(&after, Some(&gtk4_block(&t)));
        assert!(again.contains(".mine-after { color: red; }"));
        assert_eq!(with_gtk4_block(&again, None), format!("{mine}.mine-after {{ color: red; }}\n"));
    }
}
