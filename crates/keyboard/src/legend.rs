//! What is written on a key: the keyboard sends places, and the layout in use in the system
//! says which letter each one gives.

use std::collections::HashMap;

use xkbcommon::xkb;

use crate::extras::Step;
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

/// The keys that write in the US layout, from usage 0x04, without and with Shift. The
/// firmware writes the text of a macro with them, whatever the layout of the system.
const US: [(u8, &str, &str); 3] = [
    (0x04, "abcdefghijklmnopqrstuvwxyz1234567890", "ABCDEFGHIJKLMNOPQRSTUVWXYZ!@#$%^&*()"),
    (0x2C, " -=[]\\", " _+{}|"),
    (0x33, ";'`,./", ":\"~<>?"),
];

/// A key with the modifiers that change what it writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Press {
    key: u8,
    mods: u8,
}

const ALTGR: u8 = ALT | RIGHT;

fn us_press(c: char) -> Option<Press> {
    US.iter().find_map(|(first, plain, shift)| {
        let at = |s: &str| s.chars().position(|x| x == c).map(|i| first + i as u8);
        at(plain).map(|key| Press { key, mods: 0 }).or_else(|| at(shift).map(|key| Press { key, mods: SHIFT }))
    })
}

fn us_char(p: Press) -> Option<char> {
    US.iter().find_map(|(first, plain, shift)| {
        let s = match p.mods {
            0 => plain,
            SHIFT if p.key != 0x2C => shift,
            _ => return None,
        };
        s.chars().nth(p.key.checked_sub(*first)? as usize)
    })
}

/// The letters an accent key makes: the accent, the letters after it and what they become.
const ACCENTS: [(&str, &str, &str); 6] = [
    ("´", "aeiouycnszlrAEIOUYCNSZLR", "áéíóúýćńśźĺŕÁÉÍÓÚÝĆŃŚŹĹŔ"),
    ("`", "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
    ("^", "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
    ("~", "aonAON", "ãõñÃÕÑ"),
    ("¨", "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
    ("¸", "cC", "çÇ"),
];

fn accented(accent: &str, letter: char) -> Option<char> {
    if letter == ' ' {
        // The accent alone, as the plain character where there is one.
        return match accent {
            "´" => Some('\''),
            "¨" => Some('"'),
            a => a.chars().next(),
        };
    }
    let (_, from, to) = ACCENTS.iter().find(|a| a.0 == accent)?;
    to.chars().nth(from.chars().position(|c| c == letter)?)
}

/// What a press writes in the layout.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Writes {
    Char(char),
    /// An accent that waits for the next letter.
    Accent(String),
}

/// A macro the way it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// Text in the layout in use.
    Text(String),
    /// Anything but a `Type`.
    Step(Step),
}

/// The legends in one layout of the system.
#[derive(Clone, Default)]
pub struct Legends {
    keys: HashMap<u8, (String, String)>,
    writes: HashMap<Press, Writes>,
    /// The shortest way to write each character.
    typed: HashMap<char, Vec<Press>>,
}

impl Legends {
    /// As the compositor makes the keymap: layout and variant of the configuration.
    pub fn new(layout: &str, variant: &str) -> Self {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let Some(map) = xkb::Keymap::new_from_names(&ctx, "", "", layout, variant, None, xkb::KEYMAP_COMPILE_NO_FLAGS) else { return Self::default() };
        let sym = |code: u32, level: u32| map.key_get_syms_by_level(xkb::Keycode::new(code + 8), 0, level).first().map(|s| symbol(*s)).unwrap_or_default();
        let keys = (0x04..=0x89u8).filter_map(|u| evdev(u).map(|e| (u, (sym(e, 0), sym(e, 1))))).filter(|(_, t)| !t.0.is_empty()).collect();
        let mut writes = HashMap::from([(Press { key: 0x2C, mods: 0 }, Writes::Char(' '))]);
        let mut order = vec![Press { key: 0x2C, mods: 0 }];
        for (level, mods) in [(0, 0), (1, SHIFT), (2, ALTGR)] {
            for key in 0x04..=0x89u8 {
                let Some(s) = evdev(key).and_then(|e| map.key_get_syms_by_level(xkb::Keycode::new(e + 8), 0, level).first().copied()) else { continue };
                let t = symbol(s);
                let w = if xkb::keysym_get_name(s).starts_with("dead_") {
                    Writes::Accent(t)
                } else {
                    let mut c = t.chars();
                    match (c.next(), c.next()) {
                        (Some(c), None) => Writes::Char(c),
                        _ => continue,
                    }
                };
                let p = Press { key, mods };
                writes.insert(p, w);
                order.push(p);
            }
        }
        let mut typed: HashMap<char, Vec<Press>> = HashMap::new();
        for p in &order {
            if let Writes::Char(c) = &writes[p] {
                typed.entry(*c).or_insert_with(|| vec![*p]);
            }
        }
        let plain = typed.clone();
        for p in &order {
            let Writes::Accent(a) = &writes[p] else { continue };
            for (c, how) in &plain {
                if let (Some(out), [last]) = (accented(a, *c), how.as_slice()) {
                    typed.entry(out).or_insert_with(|| vec![*p, *last]);
                }
            }
        }
        Self { keys, writes, typed }
    }

    /// The keys that write a text in this layout; the character that no key writes, if any.
    pub fn type_out(&self, text: &str) -> Result<Vec<Step>, char> {
        let mut out: Vec<Step> = Vec::new();
        for c in text.chars() {
            for p in self.typed.get(&c).ok_or(c)? {
                match (us_char(*p), out.last_mut()) {
                    (Some(u), Some(Step::Type(s))) => s.push(u),
                    (Some(u), _) => out.push(Step::Type(u.into())),
                    (None, _) => out.push(Step::Tap(if p.mods == 0 { Code::Named(p.key as u16) } else { Code::Mods { mods: p.mods, key: p.key } })),
                }
            }
        }
        Ok(out)
    }

    /// The other way: what the keys of a macro write in this layout.
    pub fn read_back(&self, m: &[Step]) -> Vec<Piece> {
        // What was not text goes with the step it came from.
        let mut flat: Vec<Result<Press, Step>> = Vec::new();
        for s in m {
            match s {
                Step::Type(t) => {
                    for c in t.chars() {
                        flat.push(us_press(c).ok_or_else(|| match c {
                            '\n' => Step::Tap(Code::Named(0x28)),
                            '\x1b' => Step::Tap(Code::Named(0x29)),
                            '\x08' => Step::Tap(Code::Named(0x2A)),
                            '\t' => Step::Tap(Code::Named(0x2B)),
                            c => Step::Raw(vec![c as u8]),
                        }));
                    }
                }
                Step::Tap(Code::Named(v)) if *v < 0x100 && self.writes.contains_key(&Press { key: *v as u8, mods: 0 }) => flat.push(Ok(Press { key: *v as u8, mods: 0 })),
                Step::Tap(Code::Mods { mods, key }) if self.writes.contains_key(&Press { key: *key, mods: *mods }) => flat.push(Ok(Press { key: *key, mods: *mods })),
                s => flat.push(Err(s.clone())),
            }
        }
        let mut out: Vec<Piece> = Vec::new();
        let mut it = flat.into_iter().peekable();
        while let Some(f) = it.next() {
            let c = match &f {
                Ok(p) => match self.writes.get(p) {
                    Some(Writes::Char(c)) => Some(*c),
                    Some(Writes::Accent(a)) => {
                        let next = it.peek().and_then(|n| n.as_ref().ok()).and_then(|n| self.writes.get(n));
                        let made = if let Some(Writes::Char(n)) = next { accented(a, *n) } else { None };
                        if made.is_some() {
                            it.next();
                        }
                        made
                    }
                    None => None,
                },
                Err(_) => None,
            };
            match (c, f) {
                (Some(c), _) => match out.last_mut() {
                    Some(Piece::Text(t)) => t.push(c),
                    _ => out.push(Piece::Text(c.into())),
                },
                (None, Ok(p)) => out.push(Piece::Step(Step::Tap(if p.mods == 0 { Code::Named(p.key as u16) } else { Code::Mods { mods: p.mods, key: p.key } }))),
                (None, Err(s)) => out.push(Piece::Step(s)),
            }
        }
        out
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

    /// Text written in each layout goes to the keys and comes back.
    #[test]
    fn texts() {
        let br = Legends::new("br", "");
        // One byte each: the place of the ç is the ; of the US layout.
        assert_eq!(br.type_out("aço"), Ok(vec![Step::Type("a;o".into())]));
        assert_eq!(br.type_out("não é"), Ok(vec![Step::Type("n'ao [e".into())]));
        // The key the US layout does not have.
        assert_eq!(br.type_out("/"), Ok(vec![Step::Tap(key("KC_INTERNATIONAL_1"))]));
        assert_eq!(br.type_out("日"), Err('日'));
        for (layout, variant, text) in [
            ("br", "", "Olá, Ação! São 10% de R$ 5,00 @ [x] {y} \\ | / ? ~ ^ ü À ; : < > \" ' `"),
            ("us", "", "Hello, World! ~/a_b [x] {y} \\ | \" ' ` ^ #1;"),
            ("us", "intl", "Olá, Ação! \" ' ` ~ ^"),
            ("de", "", "Grüße, y z ß ä @ { } \\ ~ é"),
            ("fr", "", "Été: ça va 123 @ # à"),
        ] {
            let l = Legends::new(layout, variant);
            let steps = l.type_out(text).unwrap_or_else(|c| panic!("{layout} {variant}: {c}"));
            assert_eq!(l.read_back(&steps), [Piece::Text(text.into())], "{layout} {variant} {steps:?}");
            let bytes = crate::extras::encode(&steps, crate::keycodes::Proto::New).unwrap();
            let again = crate::extras::decode_all(&bytes, 1, crate::keycodes::Proto::New);
            assert_eq!(l.read_back(&again[0]), [Piece::Text(text.into())]);
        }
    }

    #[test]
    fn texts_with_keys() {
        let l = Legends::new("br", "");
        let m = vec![Step::Type("oi\n".into()), Step::Pause(500), Step::Tap(key("KC_F5")), Step::Tap(Code::Mods { mods: CTRL, key: 6 }), Step::Type("[".into())];
        let p = l.read_back(&m);
        assert_eq!(
            p,
            [
                Piece::Text("oi".into()),
                Piece::Step(Step::Tap(key("KC_ENTER"))),
                Piece::Step(Step::Pause(500)),
                Piece::Step(Step::Tap(key("KC_F5"))),
                Piece::Step(Step::Tap(Code::Mods { mods: CTRL, key: 6 })),
                // An accent with no letter after it.
                Piece::Step(Step::Tap(key("KC_LEFT_BRACKET"))),
            ]
        );
    }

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
