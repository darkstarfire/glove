//! What is written on a key: the keyboard sends places, and the layout in use in the system
//! says which letter each one gives.

use std::collections::HashMap;

use xkbcommon::xkb;

use crate::keycodes::{Code, LayerOp, ALT, BELOW, CTRL, NONE, RIGHT, SHIFT, SUPER};

/// The texts of a key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Label {
    pub main: String,
    /// With Shift.
    pub shift: String,
    /// When held.
    pub hold: String,
}

/// The Linux key of each HID usage that may write something (`hid_keyboard` of the kernel,
/// drivers/hid/hid-input.c), from usage 0x04.
const EVDEV: [u16; 53] = [
    30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 0, 0,
    0, 0, 12, 13, 26, 27, 43, 43, 39, 40, 41, 51, 52, 53,
];

fn evdev(usage: u8) -> Option<u32> {
    let k = match usage {
        0x04..=0x38 => EVDEV[usage as usize - 4],
        0x64 => 86,
        0x85 => 121,
        // The extra keys of the ABNT2 and the Japanese keyboards.
        0x87 => 89,
        0x89 => 124,
        _ => 0,
    };
    (k != 0).then_some(k as u32)
}

/// The keys that do not write a letter: short texts, the same in every language.
fn short(name: &str) -> Option<&'static str> {
    Some(match name {
        "KC_ENTER" => "Enter",
        "KC_ESCAPE" => "Esc",
        "KC_BACKSPACE" => "Bksp",
        "KC_TAB" => "Tab",
        "KC_SPACE" => "␣",
        "KC_CAPS_LOCK" => "Caps",
        "KC_PRINT_SCREEN" => "PrtSc",
        "KC_SCROLL_LOCK" => "ScrLk",
        "KC_PAUSE" => "Pause",
        "KC_INSERT" => "Ins",
        "KC_HOME" => "Home",
        "KC_PAGE_UP" => "PgUp",
        "KC_DELETE" => "Del",
        "KC_END" => "End",
        "KC_PAGE_DOWN" => "PgDn",
        "KC_RIGHT" => "→",
        "KC_LEFT" => "←",
        "KC_DOWN" => "↓",
        "KC_UP" => "↑",
        "KC_NUM_LOCK" => "Num",
        "KC_KP_SLASH" => "Num /",
        "KC_KP_ASTERISK" => "Num *",
        "KC_KP_MINUS" => "Num -",
        "KC_KP_PLUS" => "Num +",
        "KC_KP_ENTER" => "Num ↵",
        "KC_KP_DOT" => "Num .",
        "KC_KP_EQUAL" => "Num =",
        "KC_KP_COMMA" => "Num ,",
        "KC_APPLICATION" => "Menu",
        "KC_LEFT_CTRL" | "KC_RIGHT_CTRL" => "Ctrl",
        "KC_LEFT_SHIFT" | "KC_RIGHT_SHIFT" => "Shift",
        "KC_LEFT_ALT" => "Alt",
        "KC_RIGHT_ALT" => "AltGr",
        "KC_LEFT_GUI" | "KC_RIGHT_GUI" => "Super",
        "KC_AUDIO_MUTE" => "Mute",
        "KC_AUDIO_VOL_UP" => "Vol+",
        "KC_AUDIO_VOL_DOWN" => "Vol−",
        "KC_MEDIA_NEXT_TRACK" => "Next",
        "KC_MEDIA_PREV_TRACK" => "Prev",
        "KC_MEDIA_STOP" => "Stop",
        "KC_MEDIA_PLAY_PAUSE" => "Play",
        "KC_MEDIA_SELECT" => "Media",
        "KC_MEDIA_EJECT" => "Eject",
        "KC_MAIL" => "Mail",
        "KC_CALCULATOR" => "Calc",
        "KC_MY_COMPUTER" => "Files",
        "KC_WWW_SEARCH" => "Search",
        "KC_WWW_HOME" => "Web",
        "KC_WWW_BACK" => "Back",
        "KC_WWW_FORWARD" => "Fwd",
        "KC_WWW_STOP" => "WStop",
        "KC_WWW_REFRESH" => "Reload",
        "KC_WWW_FAVORITES" => "Favs",
        "KC_BRIGHTNESS_UP" => "Lum+",
        "KC_BRIGHTNESS_DOWN" => "Lum−",
        "KC_SYSTEM_POWER" => "Power",
        "KC_SYSTEM_SLEEP" => "Sleep",
        "KC_SYSTEM_WAKE" => "Wake",
        "QK_MOUSE_CURSOR_UP" => "Ms ↑",
        "QK_MOUSE_CURSOR_DOWN" => "Ms ↓",
        "QK_MOUSE_CURSOR_LEFT" => "Ms ←",
        "QK_MOUSE_CURSOR_RIGHT" => "Ms →",
        "QK_MOUSE_WHEEL_UP" => "Wh ↑",
        "QK_MOUSE_WHEEL_DOWN" => "Wh ↓",
        "QK_MOUSE_WHEEL_LEFT" => "Wh ←",
        "QK_MOUSE_WHEEL_RIGHT" => "Wh →",
        "QK_BOOTLOADER" => "Boot",
        "QK_REBOOT" => "Reboot",
        "QK_CLEAR_EEPROM" => "Clear",
        "QK_GRAVE_ESCAPE" => "Esc `",
        "QK_CAPS_WORD_TOGGLE" => "CapsW",
        "QK_REPEAT_KEY" => "Repeat",
        "QK_ALT_REPEAT_KEY" => "AltRep",
        "QK_LAYER_LOCK" => "LLock",
        "QK_SPACE_CADET_LEFT_SHIFT_PARENTHESIS_OPEN" => "Shift (",
        "QK_SPACE_CADET_RIGHT_SHIFT_PARENTHESIS_CLOSE" => "Shift )",
        "QK_SPACE_CADET_RIGHT_SHIFT_ENTER" => "Shift ↵",
        "QK_BACKLIGHT_TOGGLE" => "BL",
        "QK_BACKLIGHT_UP" => "BL+",
        "QK_BACKLIGHT_DOWN" => "BL−",
        "QK_BACKLIGHT_STEP" => "BL ↻",
        "QK_UNDERGLOW_TOGGLE" => "RGB",
        "QK_UNDERGLOW_MODE_NEXT" => "RGB →",
        "QK_UNDERGLOW_MODE_PREVIOUS" => "RGB ←",
        "QK_UNDERGLOW_HUE_UP" => "Hue+",
        "QK_UNDERGLOW_HUE_DOWN" => "Hue−",
        "QK_UNDERGLOW_SATURATION_UP" => "Sat+",
        "QK_UNDERGLOW_SATURATION_DOWN" => "Sat−",
        "QK_UNDERGLOW_VALUE_UP" => "Val+",
        "QK_UNDERGLOW_VALUE_DOWN" => "Val−",
        "QK_UNDERGLOW_SPEED_UP" => "Spd+",
        "QK_UNDERGLOW_SPEED_DOWN" => "Spd−",
        _ => return None,
    })
}

fn mods(m: u8) -> String {
    let names = [(CTRL, "Ctrl"), (SHIFT, "Shift"), (ALT, if m & RIGHT != 0 { "AltGr" } else { "Alt" }), (SUPER, "Super")];
    names.iter().filter(|(b, _)| m & b != 0).map(|x| x.1).collect::<Vec<_>>().join("+")
}

/// What a keysym writes; for a dead key, its accent alone.
fn symbol(s: xkb::Keysym) -> String {
    let name = xkb::keysym_get_name(s);
    if let Some(d) = name.strip_prefix("dead_") {
        return match d {
            "grave" => "`",
            "acute" => "´",
            "circumflex" => "^",
            "tilde" => "~",
            "diaeresis" => "¨",
            "cedilla" => "¸",
            "ring" | "abovering" => "°",
            "macron" => "¯",
            "caron" => "ˇ",
            "breve" => "˘",
            "ogonek" => "˛",
            "doubleacute" => "˝",
            "abovedot" => "˙",
            "stroke" => "/",
            _ => "◌",
        }
        .into();
    }
    xkb::keysym_to_utf8(s).chars().filter(|c| !c.is_control() && *c != '\0').collect()
}

/// The legends in one layout of the system.
#[derive(Clone, Default)]
pub struct Legends {
    keys: HashMap<u8, (String, String)>,
}

impl Legends {
    /// As the compositor makes the keymap: layout and variant of the configuration.
    pub fn new(layout: &str, variant: &str) -> Self {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let Some(map) = xkb::Keymap::new_from_names(&ctx, "", "", layout, variant, None, xkb::KEYMAP_COMPILE_NO_FLAGS) else { return Self::default() };
        let sym = |code: u32, level: u32| map.key_get_syms_by_level(xkb::Keycode::new(code + 8), 0, level).first().map(|s| symbol(*s)).unwrap_or_default();
        let keys = (0x04..=0x89u8).filter_map(|u| evdev(u).map(|e| (u, (sym(e, 0), sym(e, 1))))).filter(|(_, t)| !t.0.is_empty()).collect();
        Self { keys }
    }

    /// The Shift text is only there when it is not just the capital letter.
    pub fn label(&self, c: Code) -> Label {
        let key = |k: u8| self.named(k as u16);
        match c {
            NONE => Label::default(),
            BELOW => Label { main: "▽".into(), ..Default::default() },
            Code::Named(v) => self.named(v),
            Code::Mods { mods: SHIFT, key: k } if !key(k).shift.is_empty() => Label { main: key(k).shift, ..Default::default() },
            Code::Mods { mods: m, key: k } => Label { main: key(k).main, shift: mods(m), hold: String::new() },
            Code::ModTap { mods: m, key: k } => Label { hold: mods(m), ..key(k) },
            Code::LayerTap { layer, key: k } => Label { hold: format!("L{layer}"), ..key(k) },
            Code::LayerMod { layer, mods: m } => Label { main: format!("L{layer}"), shift: mods(m), hold: String::new() },
            Code::Layer(op, l) => {
                let (main, how) = match op {
                    LayerOp::Hold => (format!("L{l}"), ""),
                    LayerOp::To => (format!("→ L{l}"), ""),
                    LayerOp::Toggle => (format!("L{l}"), "on/off"),
                    LayerOp::OneShot => (format!("L{l}"), "1×"),
                    LayerOp::TapToggle => (format!("L{l}"), "tap"),
                    LayerOp::Default => (format!("L{l}"), "base"),
                    LayerOp::KeptDefault => (format!("L{l}"), "base ●"),
                };
                Label { main, shift: String::new(), hold: how.into() }
            }
            Code::OneShotMod(m) => Label { main: mods(m), shift: String::new(), hold: "1×".into() },
            Code::TapDance(n) => Label { main: format!("TD{n}"), ..Default::default() },
            Code::Raw(v) => Label { main: format!("{v:04X}"), ..Default::default() },
        }
    }

    fn named(&self, v: u16) -> Label {
        if let Some((a, b)) = u8::try_from(v).ok().and_then(|u| self.keys.get(&u)) {
            let up = a.to_uppercase();
            if up == *b || up.to_lowercase() == *b {
                return Label { main: up, ..Default::default() };
            }
            return Label { main: a.clone(), shift: b.clone(), hold: String::new() };
        }
        let name = Code::Named(v).name();
        let main = short(&name).map(String::from).unwrap_or_else(|| {
            // F13, Num 7, button and macro numbers: what is left of the name.
            let t = name.trim_start_matches("KC_").trim_start_matches("QK_");
            match t.strip_prefix("KP_") {
                Some(n) => format!("Num {n}"),
                None => match t.strip_prefix("MOUSE_BUTTON_") {
                    Some(n) => format!("Btn {n}"),
                    None => match t.strip_prefix("MACRO_") {
                        Some(n) => format!("M{n}"),
                        None => t.replace('_', " "),
                    },
                },
            }
        });
        Label { main, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keycodes::key;

    #[test]
    fn abnt2() {
        let l = Legends::new("br", "");
        assert_eq!(l.label(key("KC_SEMICOLON")).main, "Ç");
        assert_eq!(l.label(key("KC_A")).main, "A");
        let two = l.label(key("KC_2"));
        assert_eq!((two.main.as_str(), two.shift.as_str()), ("2", "@"));
        // The accents are dead keys.
        assert_eq!(l.label(key("KC_LEFT_BRACKET")).main, "´");
        assert_eq!(l.label(key("KC_QUOTE")).main, "~");
        assert_eq!(l.label(key("KC_INTERNATIONAL_1")).main, "/");
    }

    #[test]
    fn us() {
        let l = Legends::new("us", "");
        let k = l.label(key("KC_SEMICOLON"));
        assert_eq!((k.main.as_str(), k.shift.as_str()), (";", ":"));
        assert_eq!(l.label(Code::Mods { mods: SHIFT, key: 0x1F }).main, "@");
        let k = l.label(Code::ModTap { mods: CTRL | SHIFT, key: 4 });
        assert_eq!((k.main.as_str(), k.hold.as_str()), ("A", "Ctrl+Shift"));
        assert_eq!(l.label(key("KC_KP_7")).main, "Num 7");
        assert_eq!(l.label(key("KC_F13")).main, "F13");
        assert_eq!(l.label(Code::Raw(0x9999)).main, "9999");
    }

    #[test]
    fn unknown_layout_still_has_the_other_keys() {
        let l = Legends::new("no-such-layout", "");
        assert_eq!(l.label(key("KC_ENTER")).main, "Enter");
        assert_eq!(l.label(key("KC_A")).main, "A");
    }
}
