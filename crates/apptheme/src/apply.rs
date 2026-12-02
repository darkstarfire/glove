//! Putting the look of the chosen visual on the apps from outside Glove, or giving back what
//! they had before ("Usar a aparência nos apps GTK e Qt" off).

use std::path::Path;

use glove_paint::theme::Variant;

use crate::backup::{self, GSettings};
use crate::{accent_name, gtk, ini, kde, kvantum, rgb8, theme, theme_name, ThemeFile};

/// What is applied: the visual, the selection color and the option.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub variant: Variant,
    pub highlight: String,
    pub app_theming: bool,
}

impl Choice {
    pub fn from_config(c: &glove_config::Config) -> Self {
        Choice { variant: Variant::from_config(&c.theme), highlight: c.appearance.highlight.clone(), app_theming: c.appearance.app_theming }
    }
}

/// Light or dark and the accent in the GSettings (`org.gnome.desktop.interface`).
pub fn gsettings_look(gs: &dyn GSettings, v: Variant) {
    let t = theme(v, "blue");
    gs.set("color-scheme", if t.dark { "'prefer-dark'" } else { "'prefer-light'" });
    gs.set("accent-color", &format!("'{}'", accent_name(rgb8(t.accent))));
    gs.set("gtk-theme", &format!("'{}'", theme_name(v)));
}

/// Writes theme files under `home`.
pub fn write_files(home: &Path, files: &[ThemeFile]) -> std::io::Result<()> {
    for f in files {
        let p = home.join(&f.path);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(p, &f.data)?;
    }
    Ok(())
}

/// Whether the themes of every visual are there, made by this version of Glove with this
/// selection color.
pub fn themes_current(home: &Path, highlight: &str) -> bool {
    // The whole CSS, not only the stamp: a change in the generator rewrites the themes even
    // within one version. The CSS is cheap to make; the images are not.
    Variant::ALL.into_iter().all(|v| {
        let css = home.join(".local/share/themes").join(theme_name(v)).join("gtk-3.0/gtk.css");
        std::fs::read_to_string(css).is_ok_and(|t| t == gtk::gtk3_css(&theme(v, highlight), highlight))
    })
}

/// Makes the themes of every visual (only when they are missing or old).
pub fn write_themes(home: &Path, highlight: &str) -> std::io::Result<bool> {
    if themes_current(home, highlight) {
        return Ok(false);
    }
    for v in Variant::ALL {
        let t = theme(v, highlight);
        write_files(home, &kvantum::kvantum_theme(&t))?;
        // The gtk.css last: its first line says the themes are complete.
        write_files(home, &gtk::gtk3_theme(&t, highlight))?;
    }
    Ok(true)
}

/// The Kvantum theme of the visual in kvantum.kvconfig.
fn set_kvantum(home: &Path, v: Variant) -> std::io::Result<()> {
    let p = backup::kvantum_config_path(home);
    let t = std::fs::read_to_string(&p).unwrap_or_default();
    backup::write(&p, &ini::set(&t, "General", "theme", Some(&theme_name(v))))
}

pub fn gtk4_css_path(home: &Path) -> std::path::PathBuf {
    home.join(".config/gtk-4.0/gtk.css")
}

/// Puts (or with `None` takes away) Glove's block in the gtk.css of GTK 4.
fn set_gtk4_block(home: &Path, block: Option<&str>) -> std::io::Result<()> {
    let p = gtk4_css_path(home);
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    if block.is_none() && !old.contains(gtk::GTK4_BEGIN) {
        return Ok(());
    }
    let new = gtk::with_gtk4_block(&old, block);
    if new != old {
        backup::write(&p, &new)?;
    }
    Ok(())
}

/// The GTK 3 theme in the settings.ini (read by the apps through XWayland, and by GTK when
/// there is no GSettings).
fn set_settings_ini(home: &Path, v: Variant) -> std::io::Result<()> {
    let p = backup::settings_ini_path(home);
    let mut t = std::fs::read_to_string(&p).unwrap_or_default();
    t = ini::set(&t, "Settings", "gtk-theme-name", Some(&theme_name(v)));
    t = ini::set(&t, "Settings", "gtk-application-prefer-dark-theme", Some(if theme(v, "blue").dark { "true" } else { "false" }));
    backup::write(&p, &t)
}

/// The colors of the visual in the kdeglobals of the KDE apps.
fn set_kde_colors(home: &Path, c: &Choice) -> std::io::Result<()> {
    let p = backup::kdeglobals_path(home);
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    let new = kde::with_colors(&old, &theme(c.variant, &c.highlight));
    if new != old {
        backup::write(&p, &new)?;
    }
    Ok(())
}

/// Applies `c`: with the option on, keeps what there was (the first time) and puts the
/// themes; with it off, gives back what there was.
pub fn apply(home: &Path, gs: &dyn GSettings, c: &Choice) -> std::io::Result<()> {
    if !c.app_theming {
        backup::restore(home, gs)?;
        set_gtk4_block(home, None)?;
        return Ok(());
    }
    backup::save(home, gs)?;
    write_themes(home, &c.highlight)?;
    set_settings_ini(home, c.variant)?;
    set_kvantum(home, c.variant)?;
    set_kde_colors(home, c)?;
    set_gtk4_block(home, Some(&gtk::gtk4_block(&theme(c.variant, &c.highlight))))?;
    gsettings_look(gs, c.variant);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::tests::{temp_home, FakeGSettings};

    fn choice(v: Variant, on: bool) -> Choice {
        Choice { variant: v, highlight: "blue".into(), app_theming: on }
    }

    /// GLOVE_HOME=<folder> GLOVE_VISUAL=<id>: applies there (with GSettings in memory), to
    /// prepare a test home by hand.
    #[test]
    #[ignore]
    fn apply_to_a_test_home() {
        let home = std::path::PathBuf::from(std::env::var("GLOVE_HOME").unwrap());
        let v = Variant::from_config(&std::env::var("GLOVE_VISUAL").unwrap());
        apply(&home, &FakeGSettings::default(), &choice(v, true)).unwrap();
    }

    #[test]
    fn gsettings_follow_the_visual() {
        let home = temp_home("apply-gs");
        let gs = FakeGSettings::default();
        apply(&home, &gs, &choice(Variant::ModernoEscuro, true)).unwrap();
        assert_eq!(gs.get("color-scheme").as_deref(), Some("'prefer-dark'"));
        assert_eq!(gs.get("accent-color").as_deref(), Some("'blue'"));
        assert_eq!(gs.get("gtk-theme").as_deref(), Some("'Glove-modern-dark'"));
        apply(&home, &gs, &choice(Variant::Grafite, true)).unwrap();
        assert_eq!(gs.get("color-scheme").as_deref(), Some("'prefer-light'"));
        assert_eq!(gs.get("accent-color").as_deref(), Some("'slate'"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn option_off_gives_back_and_leaves_alone() {
        let home = temp_home("apply-off");
        let gs = FakeGSettings::default();
        gs.set("gtk-theme", "'Mint-Y-Dark-Blue'");
        gs.set("color-scheme", "'prefer-dark'");
        apply(&home, &gs, &choice(Variant::Claro, true)).unwrap();
        assert_eq!(gs.get("gtk-theme").as_deref(), Some("'Glove-light'"));
        apply(&home, &gs, &choice(Variant::Claro, false)).unwrap();
        assert_eq!(gs.get("gtk-theme").as_deref(), Some("'Mint-Y-Dark-Blue'"));
        assert_eq!(gs.get("color-scheme").as_deref(), Some("'prefer-dark'"));
        // Off, a new visual changes nothing.
        apply(&home, &gs, &choice(Variant::Listras, false)).unwrap();
        assert_eq!(gs.get("gtk-theme").as_deref(), Some("'Mint-Y-Dark-Blue'"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn from_another_desktop_to_glove_and_back() {
        let home = temp_home("apply-files");
        let gs = FakeGSettings::default();
        gs.set("gtk-theme", "'Mint-Y-Dark-Blue'");
        backup::write(&backup::settings_ini_path(&home), "[Settings]\ngtk-theme-name=Breeze\ngtk-application-prefer-dark-theme=true\ngtk-font-name=Noto Sans,  10\n").unwrap();
        backup::write(&gtk4_css_path(&home), "/* mine */\n").unwrap();
        let kde_before = "[General]\nColorScheme=BreezeDark\nfont=Noto Sans,10\n\n[Colors:Window]\nBackgroundNormal=49,54,59\n\n[Shortcuts]\nCopy=Ctrl+C\n";
        backup::write(&backup::kdeglobals_path(&home), kde_before).unwrap();

        apply(&home, &gs, &choice(Variant::Grafite, true)).unwrap();
        for v in Variant::ALL {
            assert!(home.join(format!(".local/share/themes/Glove-{}/gtk-3.0/gtk.css", v.id())).is_file(), "{v:?}");
            assert!(home.join(format!(".config/Kvantum/Glove-{0}/Glove-{0}.svg", v.id())).is_file(), "{v:?}");
        }
        assert_eq!(ini::get(&std::fs::read_to_string(backup::kvantum_config_path(&home)).unwrap(), "General", "theme").as_deref(), Some("Glove-graphite"));
        let ini_text = std::fs::read_to_string(backup::settings_ini_path(&home)).unwrap();
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-theme-name").as_deref(), Some("Glove-graphite"));
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-application-prefer-dark-theme").as_deref(), Some("false"));
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-font-name").as_deref(), Some("Noto Sans,  10"));
        let css4 = std::fs::read_to_string(gtk4_css_path(&home)).unwrap();
        assert!(css4.starts_with("/* mine */\n") && css4.contains(gtk::GTK4_BEGIN));
        let kde_text = std::fs::read_to_string(backup::kdeglobals_path(&home)).unwrap();
        assert_eq!(ini::get(&kde_text, "General", "ColorScheme").as_deref(), Some("Glove-graphite"));
        assert_eq!(ini::get(&kde_text, "Shortcuts", "Copy").as_deref(), Some("Ctrl+C"));
        assert_ne!(ini::get(&kde_text, "Colors:Window", "BackgroundNormal").as_deref(), Some("49,54,59"));
        assert!(themes_current(&home, "blue"));
        assert!(!themes_current(&home, "green"), "another selection color makes them again");
        assert!(!write_themes(&home, "blue").unwrap(), "current themes are not written again");

        apply(&home, &gs, &choice(Variant::ModernoEscuro, true)).unwrap();
        let ini_text = std::fs::read_to_string(backup::settings_ini_path(&home)).unwrap();
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-application-prefer-dark-theme").as_deref(), Some("true"));

        apply(&home, &gs, &choice(Variant::ModernoEscuro, false)).unwrap();
        let ini_text = std::fs::read_to_string(backup::settings_ini_path(&home)).unwrap();
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-theme-name").as_deref(), Some("Breeze"));
        assert_eq!(gs.get("gtk-theme").as_deref(), Some("'Mint-Y-Dark-Blue'"));
        assert_eq!(std::fs::read_to_string(gtk4_css_path(&home)).unwrap(), "/* mine */\n");
        let kde_text = std::fs::read_to_string(backup::kdeglobals_path(&home)).unwrap();
        assert_eq!(ini::get(&kde_text, "General", "ColorScheme").as_deref(), Some("BreezeDark"));
        assert_eq!(ini::get(&kde_text, "Colors:Window", "BackgroundNormal").as_deref(), Some("49,54,59"));
        assert_eq!(ini::get(&kde_text, "Colors:View", "BackgroundNormal"), None, "Glove's sections are gone");
        assert_eq!(ini::get(&kde_text, "Shortcuts", "Copy").as_deref(), Some("Ctrl+C"));
        let _ = std::fs::remove_dir_all(&home);
    }
}
