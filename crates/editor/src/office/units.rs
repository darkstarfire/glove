//! Units. The Editor keeps every length in points (f32); the formats use twips (1/20 pt), EMU
//! (1/12700 pt), half-points, eighths of a point, fiftieths of a percent and ODF lengths with a
//! unit ("2.5cm", "0.1965in", "12pt").

pub const PT_PER_CM: f32 = 72.0 / 2.54;
pub const PT_PER_MM: f32 = 72.0 / 25.4;
pub const PT_PER_IN: f32 = 72.0;
pub const EMU_PER_PT: f32 = 12700.0;

/// Twips (OOXML page sizes, margins, indents, spacing) to points.
pub fn pt_from_twips(t: i64) -> f32 {
    t as f32 / 20.0
}

/// Points to twips, rounded to the nearest twip.
pub fn twips(pt: f32) -> i64 {
    (f64::from(pt) * 20.0).round() as i64
}

/// EMU (DrawingML sizes and offsets) to points.
pub fn pt_from_emu(e: i64) -> f32 {
    (e as f64 / f64::from(EMU_PER_PT)) as f32
}

pub fn emu(pt: f32) -> i64 {
    (f64::from(pt) * f64::from(EMU_PER_PT)).round() as i64
}

/// Half-points (`w:sz`, font sizes) to points.
pub fn pt_from_half_points(h: i64) -> f32 {
    h as f32 / 2.0
}

pub fn half_points(pt: f32) -> i64 {
    (f64::from(pt) * 2.0).round() as i64
}

/// Eighths of a point (`w:sz` of borders).
pub fn pt_from_eighths(e: i64) -> f32 {
    e as f32 / 8.0
}

pub fn eighths(pt: f32) -> i64 {
    (f64::from(pt) * 8.0).round() as i64
}

/// An ODF length ("2.5cm", "25mm", "0.98in", "12pt", "1pc", "16px") to points; `None` for a
/// percentage, a bare number or anything else.
pub fn pt_from_odf(v: &str) -> Option<f32> {
    let v = v.trim();
    let split = v.find(|c: char| c.is_ascii_alphabetic())?;
    let (num, unit) = v.split_at(split);
    let n: f64 = num.trim().parse().ok()?;
    let pt = match unit {
        "pt" => n,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "in" | "inch" => n * 72.0,
        "pc" => n * 12.0,
        "px" => n * 0.75,
        _ => return None,
    };
    Some(pt as f32)
}

/// Points as an ODF length in centimetres, like LibreOffice writes them: up to four decimals,
/// trailing zeros dropped ("2.5cm", "0.4233cm", "0cm").
pub fn odf_cm(pt: f32) -> String {
    let cm = f64::from(pt) / (72.0 / 2.54);
    let mut s = format!("{cm:.4}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    s + "cm"
}

/// Points as an ODF length in points ("12pt", "10.5pt"), for font sizes.
pub fn odf_pt(pt: f32) -> String {
    let mut s = format!("{:.2}", f64::from(pt));
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s + "pt"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twips_round_trip() {
        assert_eq!(twips(72.0), 1440);
        assert_eq!(pt_from_twips(1440), 72.0);
        // A4 width, 595.28 pt, is 11906 twips (Word writes 11906).
        assert_eq!(twips(595.28), 11906);
        assert_eq!(twips(0.024), 0);
        assert_eq!(twips(0.026), 1);
        assert_eq!(twips(-36.0), -720);
        for t in [-567, 0, 1, 283, 567, 1134, 11906, 16838] {
            assert_eq!(twips(pt_from_twips(t)), t, "{t}");
        }
    }

    #[test]
    fn emu_and_points() {
        assert_eq!(emu(1.0), 12700);
        assert_eq!(emu(72.0), 914_400);
        assert_eq!(pt_from_emu(914_400), 72.0);
        // 3 cm, a common picture width, in EMU.
        assert_eq!(emu(3.0 * PT_PER_CM), 1_080_000);
    }

    #[test]
    fn half_points_and_eighths() {
        assert_eq!(half_points(11.0), 22);
        assert_eq!(half_points(10.5), 21);
        assert_eq!(half_points(10.26), 21);
        assert_eq!(pt_from_half_points(23), 11.5);
        assert_eq!(eighths(0.5), 4);
        assert_eq!(pt_from_eighths(12), 1.5);
    }

    #[test]
    fn odf_lengths() {
        assert!((pt_from_odf("2.54cm").unwrap() - 72.0).abs() < 1e-4);
        assert!((pt_from_odf("25.4mm").unwrap() - 72.0).abs() < 1e-4);
        assert_eq!(pt_from_odf("1in"), Some(72.0));
        assert_eq!(pt_from_odf("12pt"), Some(12.0));
        assert_eq!(pt_from_odf("1pc"), Some(12.0));
        assert_eq!(pt_from_odf("-0.5cm").map(|v| (v * 100.0).round()), Some(-1417.0));
        assert_eq!(pt_from_odf("115%"), None);
        assert_eq!(pt_from_odf("3"), None);
        assert_eq!(odf_cm(72.0), "2.54cm");
        assert_eq!(odf_cm(2.5 * PT_PER_CM), "2.5cm");
        assert_eq!(odf_cm(0.0), "0cm");
        assert_eq!(odf_cm(-0.00001), "0cm");
        assert_eq!(odf_cm(12.0), "0.4233cm");
        assert_eq!(odf_pt(12.0), "12pt");
        assert_eq!(odf_pt(10.5), "10.5pt");
        // Written and read back, a length keeps its twip.
        for t in [1, 7, 283, 567, 1134, 11906] {
            let pt = pt_from_twips(t);
            assert_eq!(twips(pt_from_odf(&odf_cm(pt)).unwrap()), t, "{t}");
        }
    }
}
