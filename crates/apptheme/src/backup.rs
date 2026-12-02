//! What the GTK, Qt and KDE settings were before Glove put its themes on them, kept to be
//! given back when "Usar a aparência nos apps GTK e Qt" is turned off.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ini;

/// The `org.gnome.desktop.interface` keys of the GSettings (behind a trait so that tests
/// never touch the real settings of the session).
pub trait GSettings {
    /// The value as `gsettings get` prints it (`'Adwaita'`), or `None` when the key is missing.
    fn get(&self, key: &str) -> Option<String>;
    /// Sets the value, given as `gsettings set` takes it (the printed form works).
    fn set(&self, key: &str, value: &str);
}

/// The real GSettings, through the `gsettings` program. With `keyfile`, the values go to a
/// file in the home folder (`GSETTINGS_BACKEND=keyfile`) and never to the dconf of the
/// session: for the test sessions, which share the D-Bus of the user's real session.
pub struct SystemGSettings {
    pub keyfile: bool,
}

const SCHEMA: &str = "org.gnome.desktop.interface";

impl SystemGSettings {
    fn command(&self) -> std::process::Command {
        let mut c = std::process::Command::new("gsettings");
        if self.keyfile {
            c.env("GSETTINGS_BACKEND", "keyfile");
        }
        c
    }
}

impl GSettings for SystemGSettings {
    fn get(&self, key: &str) -> Option<String> {
        let o = self.command().args(["get", SCHEMA, key]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    }
    fn set(&self, key: &str, value: &str) {
        let _ = self.command().args(["set", SCHEMA, key, value]).status();
    }
}

/// The GSettings keys Glove changes.
pub const GSETTINGS_KEYS: [&str; 3] = ["gtk-theme", "color-scheme", "accent-color"];
/// The settings.ini keys (GTK 3) Glove changes.
pub const INI_KEYS: [&str; 2] = ["gtk-theme-name", "gtk-application-prefer-dark-theme"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// GSettings key → value as printed (missing keys are left out).
    pub gsettings: BTreeMap<String, String>,
    /// settings.ini key → value (missing keys are left out).
    pub settings_ini: BTreeMap<String, String>,
    /// The Kvantum theme in kvantum.kvconfig, if there was one.
    pub kvantum_theme: Option<String>,
    /// The color sections of kdeglobals, whole, and its color scheme name.
    pub kde_colors: String,
    pub kde_scheme: Option<String>,
}

pub fn backup_path(home: &Path) -> PathBuf {
    home.join(".local/state/glove/app-theme-backup.toml")
}
pub fn settings_ini_path(home: &Path) -> PathBuf {
    home.join(".config/gtk-3.0/settings.ini")
}
pub fn kvantum_config_path(home: &Path) -> PathBuf {
    home.join(".config/Kvantum/kvantum.kvconfig")
}
pub fn kdeglobals_path(home: &Path) -> PathBuf {
    home.join(".config/kdeglobals")
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

/// Writes `text` to `p`, making its folder.
pub fn write(p: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, text)
}

/// The settings as they are now.
pub fn collect(home: &Path, gs: &dyn GSettings) -> Backup {
    let ini_text = read(&settings_ini_path(home));
    let kde = read(&kdeglobals_path(home));
    Backup {
        gsettings: GSETTINGS_KEYS.iter().filter_map(|k| gs.get(k).map(|v| (k.to_string(), v))).collect(),
        settings_ini: INI_KEYS.iter().filter_map(|k| ini::get(&ini_text, "Settings", k).map(|v| (k.to_string(), v))).collect(),
        kvantum_theme: ini::get(&read(&kvantum_config_path(home)), "General", "theme"),
        kde_colors: ini::take_sections(&kde, "Colors:"),
        kde_scheme: ini::get(&kde, "General", "ColorScheme"),
    }
}

/// Keeps the settings as they are now, unless a backup is already kept (turning the option
/// on and off many times keeps the first one). True when it was written now.
pub fn save(home: &Path, gs: &dyn GSettings) -> std::io::Result<bool> {
    let p = backup_path(home);
    if p.exists() {
        return Ok(false);
    }
    let b = collect(home, gs);
    write(&p, &toml::to_string(&b).map_err(std::io::Error::other)?)?;
    Ok(true)
}

/// Gives back the kept settings and forgets them. False when nothing was kept.
pub fn restore(home: &Path, gs: &dyn GSettings) -> std::io::Result<bool> {
    let p = backup_path(home);
    let Ok(text) = std::fs::read_to_string(&p) else { return Ok(false) };
    let b: Backup = toml::from_str(&text).map_err(std::io::Error::other)?;
    for k in GSETTINGS_KEYS {
        match b.gsettings.get(k) {
            Some(v) => gs.set(k, v),
            // Missing before (an older GNOME): nothing to give back.
            None => {}
        }
    }
    let ini_p = settings_ini_path(home);
    if ini_p.exists() || !b.settings_ini.is_empty() {
        let mut t = read(&ini_p);
        for k in INI_KEYS {
            t = ini::set(&t, "Settings", k, b.settings_ini.get(k).map(String::as_str));
        }
        write(&ini_p, &t)?;
    }
    let kv = kvantum_config_path(home);
    if kv.exists() {
        write(&kv, &ini::set(&read(&kv), "General", "theme", b.kvantum_theme.as_deref()))?;
    }
    let kde = kdeglobals_path(home);
    if kde.exists() {
        let t = ini::put_sections(&read(&kde), "Colors:", &b.kde_colors);
        write(&kde, &ini::set(&t, "General", "ColorScheme", b.kde_scheme.as_deref()))?;
    }
    std::fs::remove_file(&p)?;
    Ok(true)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    /// GSettings kept in memory.
    #[derive(Default)]
    pub struct FakeGSettings(pub RefCell<BTreeMap<String, String>>);

    impl GSettings for FakeGSettings {
        fn get(&self, key: &str) -> Option<String> {
            self.0.borrow().get(key).cloned()
        }
        fn set(&self, key: &str, value: &str) {
            self.0.borrow_mut().insert(key.into(), value.into());
        }
    }

    /// A fresh home folder for one test.
    pub fn temp_home(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-apptheme-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn saves_once_and_gives_everything_back() {
        let home = temp_home("backup");
        let gs = FakeGSettings::default();
        gs.set("gtk-theme", "'Mint-Y-Dark-Blue'");
        gs.set("color-scheme", "'prefer-dark'");
        write(&settings_ini_path(&home), "[Settings]\ngtk-theme-name=Breeze\ngtk-application-prefer-dark-theme=true\ngtk-font-name=Noto Sans,  10\n").unwrap();
        write(&kdeglobals_path(&home), "[General]\nColorScheme=BreezeDark\nfont=Noto\n\n[Colors:Window]\nBackgroundNormal=1,2,3\n").unwrap();
        write(&kvantum_config_path(&home), "[General]\ntheme=KvArc\n").unwrap();

        assert!(save(&home, &gs).unwrap());
        // Glove puts its themes.
        gs.set("gtk-theme", "'Glove-light'");
        gs.set("color-scheme", "'prefer-light'");
        gs.set("accent-color", "'blue'");
        write(&settings_ini_path(&home), "[Settings]\ngtk-theme-name=Glove-light\ngtk-application-prefer-dark-theme=false\ngtk-font-name=Noto Sans,  10\n").unwrap();
        write(&kdeglobals_path(&home), "[General]\nColorScheme=Glove\nfont=Noto\n\n[Colors:Window]\nBackgroundNormal=9,9,9\n").unwrap();
        write(&kvantum_config_path(&home), "[General]\ntheme=Glove-light\n").unwrap();
        // A second save keeps the first state.
        assert!(!save(&home, &gs).unwrap());

        assert!(restore(&home, &gs).unwrap());
        assert_eq!(gs.get("gtk-theme").as_deref(), Some("'Mint-Y-Dark-Blue'"));
        assert_eq!(gs.get("color-scheme").as_deref(), Some("'prefer-dark'"));
        let ini_text = read(&settings_ini_path(&home));
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-theme-name").as_deref(), Some("Breeze"));
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-application-prefer-dark-theme").as_deref(), Some("true"));
        assert_eq!(ini::get(&ini_text, "Settings", "gtk-font-name").as_deref(), Some("Noto Sans,  10"));
        let kde = read(&kdeglobals_path(&home));
        assert_eq!(ini::get(&kde, "Colors:Window", "BackgroundNormal").as_deref(), Some("1,2,3"));
        assert_eq!(ini::get(&kde, "General", "ColorScheme").as_deref(), Some("BreezeDark"));
        assert_eq!(ini::get(&kde, "General", "font").as_deref(), Some("Noto"));
        assert_eq!(ini::get(&read(&kvantum_config_path(&home)), "General", "theme").as_deref(), Some("KvArc"));
        assert!(!backup_path(&home).exists());
        assert!(!restore(&home, &gs).unwrap());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn keys_missing_before_are_taken_away_again() {
        let home = temp_home("missing");
        let gs = FakeGSettings::default();
        assert!(save(&home, &gs).unwrap());
        write(&settings_ini_path(&home), "[Settings]\ngtk-theme-name=Glove-light\n").unwrap();
        write(&kvantum_config_path(&home), "[General]\ntheme=Glove-light\n").unwrap();
        assert!(restore(&home, &gs).unwrap());
        assert_eq!(ini::get(&read(&settings_ini_path(&home)), "Settings", "gtk-theme-name"), None);
        assert_eq!(ini::get(&read(&kvantum_config_path(&home)), "General", "theme"), None);
        let _ = std::fs::remove_dir_all(&home);
    }
}
