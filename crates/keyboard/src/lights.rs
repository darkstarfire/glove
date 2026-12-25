//! The lights a keyboard says it has. What is set is seen at once; it is only kept when
//! saved. Brightness comes back rounded or cut to what the keyboard allows, so what is read
//! after a change is what is shown.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Which kinds the description declares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Declared {
    pub back: bool,
    pub glow: bool,
    /// One light for each key, with the effects told by the keyboard.
    pub matrix: bool,
    /// The names of the effects of the glow, when the description brings its own.
    pub effects: Vec<(String, u8)>,
}

impl Declared {
    pub(crate) fn parse(v: &Value) -> Self {
        let kind = v.as_str().or_else(|| v["extends"].as_str()).unwrap_or("none");
        let effects = v["underglowEffects"].as_array().map(|a| {
            a.iter()
                .take(256)
                .filter_map(|e| Some((e.get(0)?.as_str()?.chars().take(40).collect(), u8::try_from(e.get(2).or(e.get(1))?.as_u64()?).ok()?)))
                .collect()
        });
        Self {
            back: kind.contains("backlight"),
            glow: kind.contains("rgblight"),
            matrix: kind.ends_with("rgb"),
            effects: effects.unwrap_or_default(),
        }
    }
}

/// A single color light behind the keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Back {
    pub level: u8,
    pub breathing: bool,
}

/// Colored lights. Hue, saturation and brightness go from 0 to 255.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    /// 0 is off.
    pub effect: u16,
    pub speed: u8,
    pub hue: u8,
    pub saturation: u8,
    pub brightness: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lights {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Back>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matrix: Option<Color>,
}

impl Lights {
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Only the parts that `has` has too, the others as they are there.
    pub fn for_keyboard(&self, has: &Lights) -> Lights {
        fn one<T>(new: Option<T>, has: Option<T>) -> Option<T> {
            has.map(|h| new.unwrap_or(h))
        }
        Lights { back: one(self.back, has.back), glow: one(self.glow, has.glow), matrix: one(self.matrix, has.matrix) }
    }

    /// Did the keyboard take it? Off, the colors do not matter; the brightness is rounded.
    pub(crate) fn taken(&self, got: &Lights) -> bool {
        let color = |a: Option<Color>, b: Option<Color>| match (a, b) {
            (Some(a), Some(b)) => a.effect == b.effect && (a.effect == 0 || (a.speed, a.hue, a.saturation) == (b.speed, b.hue, b.saturation)),
            (a, b) => a.is_none() && b.is_none(),
        };
        self.back.is_some() == got.back.is_some() && color(self.glow, got.glow) && color(self.matrix, got.matrix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared() {
        let of = |s: &str| Declared::parse(&serde_json::from_str(s).unwrap());
        let kinds = |s: &str| {
            let d = of(s);
            (d.back, d.glow, d.matrix)
        };
        assert_eq!(kinds("null"), (false, false, false));
        assert_eq!(kinds("\"none\""), (false, false, false));
        assert_eq!(kinds("\"qmk_backlight\""), (true, false, false));
        assert_eq!(kinds("\"qmk_rgblight\""), (false, true, false));
        assert_eq!(kinds("\"qmk_backlight_rgblight\""), (true, true, false));
        let d = of(r#"{"extends":"qmk_rgblight","underglowEffects":[["Off",0],["Waves",7],["Bad"],[1,2]]}"#);
        assert!(d.glow);
        assert_eq!(d.effects, [("Off".to_string(), 0), ("Waves".to_string(), 7)]);
        assert_eq!(kinds("[1]"), (false, false, false));
    }
}
