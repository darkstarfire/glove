//! The / ? key of the Brazilian ThinkPads.
//!
//! In these notebooks the key sits where the right Ctrl usually is, and sends the code of the
//! right Ctrl: with the ABNT2 layout it wrote nothing. Here it becomes the / ? key of the
//! ABNT2 (KEY_RO), which writes / ? ° ¿ in every variant of the layout. It is done in the key
//! and not in the layout (the "thinkpad" variant of xkb) so that nobody has to choose it, and
//! so that the right Ctrl of an external keyboard stays a Ctrl.

use std::sync::OnceLock;

/// Keycodes of xkb (evdev + 8).
const RIGHT_CTRL: u32 = 97 + 8;
pub const SLASH: u32 = 89 + 8;

/// The code of a key of `device`, already changed when it is the / ? of a ThinkPad.
/// `slash_down`: the / ? is held (its release follows the press, even if the layout changed).
pub fn key(code: u32, pressed: bool, device: impl FnOnce() -> String, layout: &str, variant: &str, slash_down: impl FnOnce() -> bool) -> u32 {
    if code != RIGHT_CTRL || !is_thinkpad() || !built_in(&device()) {
        return code;
    }
    translate(pressed, layout, variant, slash_down)
}

fn translate(pressed: bool, layout: &str, variant: &str, slash_down: impl FnOnce() -> bool) -> u32 {
    let slash = if pressed { abnt2(layout, variant) } else { slash_down() };
    if slash { SLASH } else { RIGHT_CTRL }
}

/// The layouts of Brazil with the / ? in KEY_RO. The "thinkpad" variant already writes it with
/// the right Ctrl; the others (Dvorak, Nativo…) are not ABNT2.
fn abnt2(layout: &str, variant: &str) -> bool {
    layout == "br" && matches!(variant, "" | "nodeadkeys")
}

/// The keyboard of the notebook itself (the kernel's atkbd), not one plugged in.
fn built_in(device: &str) -> bool {
    device.starts_with("AT ") && device.contains("keyboard")
}

fn is_thinkpad() -> bool {
    static IS: OnceLock<bool> = OnceLock::new();
    *IS.get_or_init(|| ["product_family", "product_version"].iter().any(|f| std::fs::read_to_string(format!("/sys/class/dmi/id/{f}")).is_ok_and(|t| t.contains("ThinkPad"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::input::keyboard::xkb;

    #[test]
    fn only_with_the_abnt2_layout() {
        assert_eq!(translate(true, "br", "", || false), SLASH);
        assert_eq!(translate(true, "br", "nodeadkeys", || false), SLASH);
        assert_eq!(translate(true, "br", "thinkpad", || false), RIGHT_CTRL);
        assert_eq!(translate(true, "us", "intl", || false), RIGHT_CTRL);
    }

    #[test]
    fn the_release_follows_the_press() {
        // The layout changed with the key held: it is still the / ? that goes up.
        assert_eq!(translate(false, "us", "", || true), SLASH);
        assert_eq!(translate(false, "br", "", || false), RIGHT_CTRL);
    }

    #[test]
    fn only_the_keyboard_of_the_notebook() {
        assert!(built_in("AT Translated Set 2 keyboard"));
        assert!(!built_in("Logitech USB Keyboard"));
        assert_eq!(key(RIGHT_CTRL, true, || "Logitech USB Keyboard".into(), "br", "", || false), RIGHT_CTRL);
        assert_eq!(key(38, true, || unreachable!(), "br", "", || false), 38);
    }

    #[test]
    fn writes_the_slash_and_the_question_mark() {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        for variant in ["", "nodeadkeys"] {
            let map = xkb::Keymap::new_from_names(&ctx, "", "", "br", variant, None, xkb::KEYMAP_COMPILE_NO_FLAGS).unwrap();
            let sym = |level| xkb::keysym_to_utf8(map.key_get_syms_by_level(xkb::Keycode::new(SLASH), 0, level)[0]).trim_end_matches('\0').to_string();
            assert_eq!([sym(0), sym(1), sym(2)], ["/", "?", "°"], "{variant}");
        }
    }
}
