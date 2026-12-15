//! The Settings portal of Glove: whether the visual is light or dark, its accent and the
//! contrast (`org.freedesktop.appearance`), read by GTK 4/libadwaita, Qt 6, Firefox and others,
//! with `SettingChanged` when the visual changes in Preferences, and the window buttons of
//! the GTK apps (`org.gnome.desktop.wm.preferences` `button-layout`). The other namespaces
//! (fonts, cursor…) stay with the GTK portal (glove-portals.conf lists both).

use std::collections::HashMap;

use glove_apptheme::{look, look_changes, Look};
use glove_paint::theme::Variant;
use zbus::zvariant::{OwnedValue, Value};

pub const NAMESPACE: &str = "org.freedesktop.appearance";
pub const PATH: &str = "/org/freedesktop/portal/desktop";

pub struct Settings;

/// The look of the visual chosen now.
pub fn current() -> Look {
    look(Variant::from_config(&glove_config::Config::load().theme))
}

/// The value of one key of a look, as the portal sends it.
pub fn value(l: &Look, key: &str) -> Option<Value<'static>> {
    match key {
        "color-scheme" => Some(Value::from(l.color_scheme)),
        "accent-color" => Some(Value::from(l.accent)),
        "contrast" => Some(Value::from(l.contrast)),
        _ => None,
    }
}

const KEYS: [&str; 3] = ["color-scheme", "accent-color", "contrast"];

/// The window buttons of the apps that draw their own title bar (GTK 3 and 4: Firefox,
/// the GNOME apps): GTK on Wayland reads them from the portal, not from settings.ini, and
/// without an answer it shows only the close button. Glove answers it itself, so it does
/// not depend on the GTK portal nor on dconf being installed.
pub const WM_NAMESPACE: &str = "org.gnome.desktop.wm.preferences";
/// Close, minimize and maximize on the left, as in Glove.
const BUTTONS: &str = "close,minimize,maximize:";

/// The layout of the buttons: the one in `~/.config/gtk-3.0/settings.ini` (written by Glove
/// on the first session, or changed by the person), or Glove's.
pub fn button_layout(settings_ini: &str) -> String {
    settings_ini
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "gtk-decoration-layout").then(|| v.trim().to_string())
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| BUTTONS.to_string())
}

fn current_button_layout() -> String {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    button_layout(&base.and_then(|b| std::fs::read_to_string(b.join("gtk-3.0/settings.ini")).ok()).unwrap_or_default())
}

/// Whether a namespace pattern list of ReadAll takes `ns`.
fn wants_ns(patterns: &[String], ns: &str) -> bool {
    patterns.is_empty() || patterns.iter().any(|p| p.is_empty() || p == ns || p.strip_suffix('*').is_some_and(|pre| ns.starts_with(pre)))
}

/// Whether a namespace pattern of ReadAll (an exact name, or a prefix ending in `*`; empty =
/// all) takes ours.
pub fn wants(patterns: &[String]) -> bool {
    wants_ns(patterns, NAMESPACE)
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Settings")]
impl Settings {
    fn read_all(&self, namespaces: Vec<String>) -> HashMap<String, HashMap<String, OwnedValue>> {
        let mut out = HashMap::new();
        if wants(&namespaces) {
            let l = current();
            let keys: HashMap<String, OwnedValue> = KEYS.iter().filter_map(|k| Some((k.to_string(), OwnedValue::try_from(value(&l, k)?).ok()?))).collect();
            out.insert(NAMESPACE.to_string(), keys);
        }
        if wants_ns(&namespaces, WM_NAMESPACE) {
            if let Ok(v) = OwnedValue::try_from(Value::from(current_button_layout())) {
                out.insert(WM_NAMESPACE.to_string(), HashMap::from([("button-layout".to_string(), v)]));
            }
        }
        out
    }

    fn read(&self, namespace: String, key: String) -> zbus::fdo::Result<OwnedValue> {
        if namespace == WM_NAMESPACE && key == "button-layout" {
            return OwnedValue::try_from(Value::from(current_button_layout())).map_err(|e| zbus::fdo::Error::Failed(e.to_string()));
        }
        if namespace != NAMESPACE {
            return Err(zbus::fdo::Error::Failed("Requested setting not found".into()));
        }
        let v = value(&current(), &key).ok_or_else(|| zbus::fdo::Error::Failed("Requested setting not found".into()))?;
        OwnedValue::try_from(v).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    #[zbus(signal)]
    async fn setting_changed(emitter: &zbus::object_server::SignalEmitter<'_>, namespace: &str, key: &str, value: Value<'_>) -> zbus::Result<()>;

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

/// Watches the configuration (once a second: a stat, no reading while it does not change)
/// and sends `SettingChanged` for the keys whose value changed.
pub fn watch(conn: zbus::blocking::Connection) {
    std::thread::spawn(move || {
        let path = glove_config::path();
        let stamp = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut last_stamp = stamp();
        let mut last = current();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let now_stamp = stamp();
            if now_stamp == last_stamp {
                continue;
            }
            last_stamp = now_stamp;
            let now = current();
            for key in look_changes(&last, &now) {
                if let (Some(v), Ok(emitter)) = (value(&now, key), zbus::object_server::SignalEmitter::new(conn.inner(), PATH)) {
                    let _ = zbus::block_on(Settings::setting_changed(&emitter, NAMESPACE, key, v));
                }
            }
            last = now;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_as_the_portal_sends_them() {
        let dark = look(Variant::ModernoEscuro);
        assert_eq!(value(&dark, "color-scheme"), Some(Value::from(1u32)));
        assert_eq!(value(&look(Variant::Listras), "color-scheme"), Some(Value::from(2u32)));
        assert_eq!(value(&dark, "contrast"), Some(Value::from(0u32)));
        assert!(matches!(value(&dark, "accent-color"), Some(Value::Structure(_))));
        assert_eq!(value(&dark, "other"), None);
    }

    #[test]
    fn namespace_patterns() {
        assert!(wants(&[]));
        assert!(wants(&["org.freedesktop.appearance".into()]));
        assert!(wants(&["org.freedesktop.*".into()]));
        assert!(!wants(&["org.gnome.desktop.interface".into()]));
        assert!(wants_ns(&["org.gnome.*".into()], WM_NAMESPACE));
        assert!(!wants_ns(&["org.gnome.desktop.interface".into()], WM_NAMESPACE));
    }

    #[test]
    fn firefox_gets_the_three_buttons() {
        assert_eq!(button_layout(""), "close,minimize,maximize:");
        assert_eq!(button_layout("[Settings]\ngtk-theme-name=Adwaita\n"), "close,minimize,maximize:");
        assert_eq!(button_layout("[Settings]\ngtk-decoration-layout = :minimize,maximize,close\n"), ":minimize,maximize,close");
    }
}
