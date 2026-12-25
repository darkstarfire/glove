#!/usr/bin/env python3
"""Makes crates/keyboard/src/table.rs from the constants QMK publishes (GPL-2.0-or-later).

    tools/keycode-table.py NEW OLD_QUANTUM OLD_BASIC [--check]

NEW          quantum/keycodes.h of the current QMK (extended protocol 6)
OLD_QUANTUM  quantum/quantum_keycodes.h of QMK 0.17.9 (extended protocol up to 5)
OLD_BASIC    quantum/keycode.h of QMK 0.17.9

https://raw.githubusercontent.com/qmk/qmk_firmware/{master,0.17.9}/quantum/...
The old values come from the C compiler reading the header, with the options the
configurable keyboards use. --check only says whether table.rs is up to date.
"""
import os, re, subprocess, sys, tempfile

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "crates/keyboard/src/table.rs")
# The steno keys are left out: nobody edits them one by one, and a code without a name is kept as it is.
SKIP = re.compile(r"^(QK_STENO|QK_\w+_MAX$)")
OLD = {
    "QK_BOOTLOADER": "QK_BOOTLOADER", "QK_CLEAR_EEPROM": "QK_CLEAR_EEPROM", "QK_DEBUG_TOGGLE": "QK_DEBUG_TOGGLE", "QK_GRAVE_ESCAPE": "QK_GRAVE_ESCAPE",
    "QK_SPACE_CADET_LEFT_SHIFT_PARENTHESIS_OPEN": "KC_LSPO", "QK_SPACE_CADET_RIGHT_SHIFT_PARENTHESIS_CLOSE": "KC_RSPC",
    "QK_SPACE_CADET_LEFT_CTRL_PARENTHESIS_OPEN": "KC_LCPO", "QK_SPACE_CADET_RIGHT_CTRL_PARENTHESIS_CLOSE": "KC_RCPC",
    "QK_SPACE_CADET_LEFT_ALT_PARENTHESIS_OPEN": "KC_LAPO", "QK_SPACE_CADET_RIGHT_ALT_PARENTHESIS_CLOSE": "KC_RAPC",
    "QK_SPACE_CADET_RIGHT_SHIFT_ENTER": "KC_SFTENT",
    "QK_BACKLIGHT_ON": "BL_ON", "QK_BACKLIGHT_OFF": "BL_OFF", "QK_BACKLIGHT_TOGGLE": "BL_TOGG", "QK_BACKLIGHT_DOWN": "BL_DEC",
    "QK_BACKLIGHT_UP": "BL_INC", "QK_BACKLIGHT_STEP": "BL_STEP", "QK_BACKLIGHT_TOGGLE_BREATHING": "BL_BRTG",
    "QK_UNDERGLOW_TOGGLE": "RGB_TOG", "QK_UNDERGLOW_MODE_NEXT": "RGB_MODE_FORWARD", "QK_UNDERGLOW_MODE_PREVIOUS": "RGB_MODE_REVERSE",
    "QK_UNDERGLOW_HUE_UP": "RGB_HUI", "QK_UNDERGLOW_HUE_DOWN": "RGB_HUD", "QK_UNDERGLOW_SATURATION_UP": "RGB_SAI",
    "QK_UNDERGLOW_SATURATION_DOWN": "RGB_SAD", "QK_UNDERGLOW_VALUE_UP": "RGB_VAI", "QK_UNDERGLOW_VALUE_DOWN": "RGB_VAD",
    "QK_UNDERGLOW_SPEED_UP": "RGB_SPI", "QK_UNDERGLOW_SPEED_DOWN": "RGB_SPD",
    "QK_COMBO_ON": "CMB_ON", "QK_COMBO_OFF": "CMB_OFF", "QK_COMBO_TOGGLE": "CMB_TOG",
    "QK_AUTO_SHIFT_ON": "KC_ASON", "QK_AUTO_SHIFT_OFF": "KC_ASOFF", "QK_AUTO_SHIFT_TOGGLE": "KC_ASTG",
    "QK_MAGIC_TOGGLE_NKRO": "MAGIC_TOGGLE_NKRO", "QK_MAGIC_TOGGLE_ALT_GUI": "MAGIC_TOGGLE_ALT_GUI", "QK_MAGIC_TOGGLE_CTL_GUI": "MAGIC_TOGGLE_CTL_GUI",
    "QK_DYNAMIC_MACRO_RECORD_START_1": "DYN_REC_START1", "QK_DYNAMIC_MACRO_RECORD_START_2": "DYN_REC_START2",
    "QK_DYNAMIC_MACRO_RECORD_STOP": "DYN_REC_STOP", "QK_DYNAMIC_MACRO_PLAY_1": "DYN_MACRO_PLAY1", "QK_DYNAMIC_MACRO_PLAY_2": "DYN_MACRO_PLAY2",
    "QK_MOUSE_CURSOR_UP": "KC_MS_UP", "QK_MOUSE_CURSOR_DOWN": "KC_MS_DOWN", "QK_MOUSE_CURSOR_LEFT": "KC_MS_LEFT", "QK_MOUSE_CURSOR_RIGHT": "KC_MS_RIGHT",
    "QK_MOUSE_BUTTON_1": "KC_MS_BTN1", "QK_MOUSE_BUTTON_2": "KC_MS_BTN2", "QK_MOUSE_BUTTON_3": "KC_MS_BTN3", "QK_MOUSE_BUTTON_4": "KC_MS_BTN4", "QK_MOUSE_BUTTON_5": "KC_MS_BTN5",
    "QK_MOUSE_WHEEL_UP": "KC_MS_WH_UP", "QK_MOUSE_WHEEL_DOWN": "KC_MS_WH_DOWN", "QK_MOUSE_WHEEL_LEFT": "KC_MS_WH_LEFT", "QK_MOUSE_WHEEL_RIGHT": "KC_MS_WH_RIGHT",
    "QK_MOUSE_ACCELERATION_0": "KC_MS_ACCEL0", "QK_MOUSE_ACCELERATION_1": "KC_MS_ACCEL1", "QK_MOUSE_ACCELERATION_2": "KC_MS_ACCEL2",
}


def main():
    new, oldq, oldk = sys.argv[1:4]
    body = re.search(r"enum qk_keycode_defines \{(.*?)\n\}", open(new).read(), re.S).group(1)
    names = [(n, int(v, 16)) for n, v in re.findall(r"^\s*(\w+)\s*=\s*(0x[0-9A-Fa-f]+),", body, re.M) if not SKIP.match(n)]
    # The usages of the HID standard have the same number and mostly the same name in both; the ones
    # QMK added later (from the mouse range on) are only in the new one, unless listed in OLD.
    same = [n for n, v in names if 0 <= v <= 0xBE or 0xE0 <= v <= 0xE7]
    old = {}
    with tempfile.TemporaryDirectory() as d:
        text = re.sub(r"#\s*include.*", "", open(oldk).read() + "\n" + open(oldq).read())
        known = [n for n in same if re.search(r"\b%s\b" % n, text)]
        c = "#include <stdio.h>\n#include <stdint.h>\n#include <stdbool.h>\n#define VIA_ENABLE\n#define MOUSEKEY_ENABLE\n"
        # Sizes of another header: they only move values after the ones used here.
        c += "#define SEQUENCER_STEPS 16\n#define SEQUENCER_TRACKS 8\n#define SEQUENCER_RESOLUTIONS 13\n" + text.replace("#pragma once", "")
        c += "\nint main(void){\n" + "".join(f'printf("{n} %u\\n",(unsigned)({o}));\n' for n, o in [(n, n) for n in known] + list(OLD.items())) + "return 0;}\n"
        open(d + "/a.c", "w").write(c)
        subprocess.run(["cc", "-w", "-o", d + "/a", d + "/a.c"], check=True)
        for line in subprocess.run([d + "/a"], capture_output=True, text=True, check=True).stdout.splitlines():
            n, v = line.split()
            old[n] = int(v)
    missing = [n for n in same if n not in old]
    if missing:
        print("only in the new QMK:", " ".join(missing), file=sys.stderr)
    out = ["//! Names and values of the keys, made by `tools/keycode-table.py` from the constants of QMK",
           "//! (GPL-2.0-or-later, https://github.com/qmk/qmk_firmware). Do not edit by hand.", "",
           "/// Name, value in the extended protocol 6, value up to the protocol 5.",
           "pub const TABLE: &[(&str, u16, Option<u16>)] = &["]
    for n, v in names:
        o = old.get(n)
        out.append(f'    ("{n}", 0x{v:04X}, {"None" if o is None else f"Some(0x{o:04X})"}),')
    out = "\n".join(out + ["];", ""])
    if "--check" in sys.argv:
        ok = os.path.exists(OUT) and open(OUT).read() == out
        print("table.rs", "ok" if ok else "differs")
        sys.exit(not ok)
    open(OUT, "w").write(out)
    print(len(names), "keys,", sum(n in old for n, _ in names), "also in the old protocol")


main()
