//! The colors of a visual for the KDE apps (`~/.config/kdeglobals`): the `[Colors:*]`
//! sections and `[General] ColorScheme`. The other sections of the file (fonts, shortcuts…)
//! are left as they are.

use glove_paint::draw::{darken, mix};
use glove_paint::theme::Theme;
use glove_paint::Color;

use crate::{ini, rgb8, theme_name};

fn c(col: Color) -> String {
    let (r, g, b) = rgb8(col);
    format!("{r},{g},{b}")
}

/// The `[Colors:*]` sections of the visual of `t`.
pub fn colors(t: &Theme) -> String {
    let window = t.body_b;
    let view = t.list_bg;
    let button = t.control_bg;
    let alt = mix(view, t.text, 0.04);
    let dim = t.text_dim;
    let accent = t.accent;
    let groups: [(&str, Color, Color, Color); 6] = [
        ("Window", window, darken(window, 0.04), t.text),
        ("View", view, alt, t.text),
        ("Button", button, darken(button, 0.04), t.text),
        ("Selection", t.highlight, t.highlight, crate::text_on(t.highlight)),
        ("Tooltip", t.menu_bg_a, t.menu_bg_b, t.menu_text),
        ("Header", window, darken(window, 0.04), t.text),
    ];
    let mut s = String::new();
    for (name, bg, bg_alt, fg) in groups {
        s.push_str(&format!(
            "[Colors:{name}]\nBackgroundNormal={}\nBackgroundAlternate={}\nForegroundNormal={}\nForegroundInactive={}\nForegroundActive={}\nForegroundLink={}\nDecorationFocus={}\nDecorationHover={}\n\n",
            c(bg),
            c(bg_alt),
            c(fg),
            c(dim),
            c(accent),
            c(accent),
            c(accent),
            c(accent)
        ));
    }
    s
}

/// `text` (a kdeglobals) with the colors of `t` in place of the ones it had.
pub fn with_colors(text: &str, t: &Theme) -> String {
    let out = ini::put_sections(text, "Colors:", &colors(t));
    ini::set(&out, "General", "ColorScheme", Some(&theme_name(t.variant)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use glove_paint::theme::Variant;

    #[test]
    fn colors_of_each_visual() {
        for v in Variant::ALL {
            let t = theme(v, "blue");
            let s = colors(&t);
            for g in ["Window", "View", "Button", "Selection", "Tooltip", "Header"] {
                assert_eq!(ini::get(&s, &format!("Colors:{g}"), "ForegroundNormal").is_some(), true, "{v:?} {g}");
            }
            assert_eq!(ini::get(&s, "Colors:View", "BackgroundNormal"), Some(c(t.list_bg)), "{v:?}");
            assert_eq!(ini::get(&s, "Colors:Selection", "BackgroundNormal"), Some(c(t.highlight)), "{v:?}");
        }
    }

    #[test]
    fn keeps_fonts_and_shortcuts() {
        let kde = "[General]\nfont=Noto Sans,10\nColorScheme=BreezeDark\n\n[Colors:Window]\nBackgroundNormal=1,2,3\n\n[Shortcuts]\nCopy=Ctrl+C\n\n[KDE]\nSingleClick=false\n";
        let t = theme(Variant::ModernoEscuro, "blue");
        let out = with_colors(kde, &t);
        assert_eq!(ini::get(&out, "General", "font").as_deref(), Some("Noto Sans,10"));
        assert_eq!(ini::get(&out, "General", "ColorScheme").as_deref(), Some("Glove-modern-dark"));
        assert_eq!(ini::get(&out, "Shortcuts", "Copy").as_deref(), Some("Ctrl+C"));
        assert_eq!(ini::get(&out, "KDE", "SingleClick").as_deref(), Some("false"));
        assert_eq!(ini::get(&out, "Colors:Window", "BackgroundNormal"), Some(c(t.body_b)));
        // Again, with another visual: still one set of color sections.
        let again = with_colors(&out, &theme(Variant::Claro, "blue"));
        assert_eq!(again.matches("[Colors:Window]").count(), 1);
        assert_eq!(ini::get(&again, "Shortcuts", "Copy").as_deref(), Some("Ctrl+C"));
    }
}
