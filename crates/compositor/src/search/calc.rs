//! The calculator of the Quick Search: sums, percentages and unit conversions typed in the
//! search line ("(12+3)*4", "15% de 240", "10 km em milhas", "72 f em c"). A text that is
//! not a sum gives no answer, so the name of an app with digits in it stays a search.

/// The answer for `text`, with a decimal comma when `comma` (the Portuguese way).
pub fn answer(text: &str, comma: bool) -> Option<String> {
    let t = super::normalize(text.trim().trim_end_matches('=').trim());
    if t.is_empty() || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(a) = conversion(&t, comma) {
        return Some(a);
    }
    let mut p = Parser::new(&t);
    let v = p.expr()?;
    (p.at_end() && p.ops > 0).then(|| format(v.plain(), comma)).flatten()
}

// ---------------------------------------------------------------------------
// Sums

#[derive(Clone, Copy)]
struct Value {
    v: f64,
    /// A bare percentage ("15%"): what it means depends on what comes before it.
    pct: bool,
}

impl Value {
    fn plain(self) -> f64 {
        if self.pct { self.v / 100.0 } else { self.v }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    /// Operations found: a number alone is not a sum.
    ops: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self { s: s.as_bytes(), i: 0, ops: 0 }
    }

    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| *c == b' ') {
            self.i += 1;
        }
    }

    fn at_end(&mut self) -> bool {
        self.ws();
        self.i == self.s.len()
    }

    fn eat(&mut self, t: &str) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(t.as_bytes()) {
            self.i += t.len();
            true
        } else {
            false
        }
    }

    /// A word operator ("x", "de"): a space on each side.
    fn eat_word(&mut self, t: &str) -> bool {
        let before = self.i > 0 && self.s[self.i - 1] == b' ';
        self.ws();
        let before = before || (self.i > 0 && self.s[self.i - 1] == b' ');
        let end = self.i + t.len();
        if before && self.s[self.i..].starts_with(t.as_bytes()) && self.s.get(end) == Some(&b' ') {
            self.i = end;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<Value> {
        let mut a = self.term()?;
        loop {
            let sign = if self.eat("+") {
                1.0
            } else if self.eat("-") || self.eat("−") {
                -1.0
            } else {
                return Some(a);
            };
            self.ops += 1;
            let b = self.term()?;
            // "240 + 15%": fifteen per cent of what came before.
            let v = if b.pct { a.plain() * (1.0 + sign * b.v / 100.0) } else { a.plain() + sign * b.v };
            a = Value { v, pct: false };
        }
    }

    fn term(&mut self) -> Option<Value> {
        let mut a = self.unary()?;
        loop {
            let mul = if self.eat("**") {
                return None;
            } else if self.eat("*") || self.eat("×") || self.eat("·") || self.eat_word("x") {
                true
            } else if self.eat("/") || self.eat("÷") {
                false
            } else {
                return Some(a);
            };
            self.ops += 1;
            let b = self.unary()?.plain();
            a = Value { v: if mul { a.plain() * b } else { a.plain() / b }, pct: false };
        }
    }

    fn unary(&mut self) -> Option<Value> {
        if self.eat("-") || self.eat("−") {
            let v = self.unary()?;
            return Some(Value { v: -v.v, pct: v.pct });
        }
        if self.eat("+") {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> Option<Value> {
        let base = self.postfix()?;
        if self.eat("^") {
            self.ops += 1;
            let e = self.unary()?.plain();
            return Some(Value { v: base.plain().powf(e), pct: false });
        }
        Some(base)
    }

    fn postfix(&mut self) -> Option<Value> {
        let v = self.primary()?;
        if !self.eat("%") {
            return Some(Value { v, pct: false });
        }
        // "15% de 240"
        if self.eat_word("de") || self.eat_word("of") {
            self.ops += 1;
            let whole = self.unary()?.plain();
            return Some(Value { v: v / 100.0 * whole, pct: false });
        }
        Some(Value { v, pct: true })
    }

    fn primary(&mut self) -> Option<f64> {
        self.ws();
        if self.eat("(") {
            let v = self.expr()?.plain();
            return self.eat(")").then_some(v);
        }
        for (name, f) in [("sqrt", f64::sqrt as fn(f64) -> f64), ("raiz", f64::sqrt), ("abs", f64::abs)] {
            if self.s[self.i..].starts_with(name.as_bytes()) {
                self.i += name.len();
                if !self.eat("(") {
                    return None;
                }
                let v = self.expr()?.plain();
                self.ops += 1;
                return self.eat(")").then(|| f(v));
            }
        }
        if self.s[self.i..].starts_with(b"pi") && !self.s.get(self.i + 2).is_some_and(|c| c.is_ascii_alphanumeric()) {
            self.i += 2;
            return Some(std::f64::consts::PI);
        }
        self.number()
    }

    /// "1234", "1,5", "1.5", "1.234,56" and "1,234.56": with both marks, the last one is
    /// the decimal; one mark more than once separates thousands.
    fn number(&mut self) -> Option<f64> {
        let start = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'.' || *c == b',') {
            self.i += 1;
        }
        let raw = std::str::from_utf8(&self.s[start..self.i]).ok()?;
        if !raw.starts_with(|c: char| c.is_ascii_digit()) || !raw.ends_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let (dots, commas) = (raw.matches('.').count(), raw.matches(',').count());
        let decimal = match (dots, commas) {
            (0, 0) => None,
            (1, 0) => Some('.'),
            (0, 1) => Some(','),
            (_, 0) | (0, _) => None,
            _ => Some(if raw.rfind('.') > raw.rfind(',') { '.' } else { ',' }),
        };
        // The decimal mark comes once, after the thousands.
        if let Some(d) = decimal {
            if raw.matches(d).count() != 1 {
                return None;
            }
        }
        // Thousands come in groups of three ("1.000.000"; "1..2" is not a number).
        let whole = decimal.and_then(|d| raw.split(d).next()).unwrap_or(raw);
        let groups: Vec<&str> = whole.split(['.', ',']).collect();
        if groups.len() > 1 && (groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3)) {
            return None;
        }
        let clean: String = raw.chars().filter_map(|c| if Some(c) == decimal { Some('.') } else if c.is_ascii_digit() { Some(c) } else { None }).collect();
        clean.parse().ok()
    }
}

/// Up to ten significant digits, without zeros at the end.
fn format(v: f64, comma: bool) -> Option<String> {
    if !v.is_finite() {
        return None;
    }
    let v = if v == 0.0 { 0.0 } else { v };
    let a = v.abs();
    let mut s = if a != 0.0 && !(1e-9..1e15).contains(&a) {
        format!("{v:e}")
    } else {
        let whole = if a < 1.0 { 0 } else { a.log10().floor() as i32 + 1 };
        let decimals = (10 - whole).clamp(0, 10) as usize;
        let s = format!("{v:.decimals$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    };
    if s == "-0" {
        s = "0".into();
    }
    Some(if comma { s.replace('.', ",") } else { s })
}

// ---------------------------------------------------------------------------
// Conversions

#[derive(Clone, Copy, PartialEq)]
enum Dim {
    Length,
    Mass,
    Volume,
    Area,
    Speed,
    Time,
    Data,
    Temp,
}

/// (dimension, symbol shown, names, factor to the base unit). Temperatures have no factor.
const UNITS: &[(Dim, &str, &[&str], f64)] = &[
    (Dim::Length, "mm", &["mm", "milimetro", "milimetros", "millimeter", "millimeters"], 0.001),
    (Dim::Length, "cm", &["cm", "centimetro", "centimetros", "centimeter", "centimeters"], 0.01),
    (Dim::Length, "m", &["m", "metro", "metros", "meter", "meters"], 1.0),
    (Dim::Length, "km", &["km", "quilometro", "quilometros", "kilometer", "kilometers"], 1000.0),
    (Dim::Length, "in", &["in", "pol", "polegada", "polegadas", "inch", "inches"], 0.0254),
    (Dim::Length, "ft", &["ft", "pe", "pes", "foot", "feet"], 0.3048),
    (Dim::Length, "yd", &["yd", "jarda", "jardas", "yard", "yards"], 0.9144),
    (Dim::Length, "mi", &["mi", "milha", "milhas", "mile", "miles"], 1609.344),
    (Dim::Mass, "mg", &["mg", "miligrama", "miligramas", "milligram", "milligrams"], 0.001),
    (Dim::Mass, "g", &["g", "grama", "gramas", "gram", "grams"], 1.0),
    (Dim::Mass, "kg", &["kg", "quilo", "quilos", "quilograma", "quilogramas", "kilo", "kilos", "kilogram", "kilograms"], 1000.0),
    (Dim::Mass, "t", &["t", "tonelada", "toneladas", "tonne", "tonnes"], 1_000_000.0),
    (Dim::Mass, "oz", &["oz", "onca", "oncas", "ounce", "ounces"], 28.349523125),
    (Dim::Mass, "lb", &["lb", "lbs", "libra", "libras", "pound", "pounds"], 453.59237),
    (Dim::Volume, "ml", &["ml", "mililitro", "mililitros", "milliliter", "milliliters"], 0.001),
    (Dim::Volume, "l", &["l", "litro", "litros", "liter", "liters"], 1.0),
    (Dim::Volume, "m³", &["m3", "metro cubico", "metros cubicos", "cubic meter", "cubic meters"], 1000.0),
    (Dim::Volume, "gal", &["gal", "galao", "galoes", "gallon", "gallons"], 3.785411784),
    (Dim::Volume, "fl oz", &["fl oz", "floz"], 0.0295735295625),
    (Dim::Volume, "cup", &["xicara", "xicaras", "cup", "cups"], 0.2365882365),
    (Dim::Area, "cm²", &["cm2"], 0.0001),
    (Dim::Area, "m²", &["m2", "metro quadrado", "metros quadrados", "square meter", "square meters"], 1.0),
    (Dim::Area, "km²", &["km2"], 1_000_000.0),
    (Dim::Area, "ha", &["ha", "hectare", "hectares"], 10_000.0),
    (Dim::Area, "ac", &["ac", "acre", "acres"], 4046.8564224),
    (Dim::Area, "ft²", &["ft2"], 0.09290304),
    (Dim::Speed, "m/s", &["m/s"], 1.0),
    (Dim::Speed, "km/h", &["km/h", "kmh"], 1.0 / 3.6),
    (Dim::Speed, "mph", &["mph", "mi/h"], 0.44704),
    (Dim::Speed, "kn", &["kn", "no", "nos", "knot", "knots"], 1852.0 / 3600.0),
    (Dim::Time, "ms", &["ms", "milissegundo", "milissegundos", "millisecond", "milliseconds"], 0.001),
    (Dim::Time, "s", &["s", "seg", "segundo", "segundos", "sec", "second", "seconds"], 1.0),
    (Dim::Time, "min", &["min", "minuto", "minutos", "minute", "minutes"], 60.0),
    (Dim::Time, "h", &["h", "hora", "horas", "hour", "hours"], 3600.0),
    (Dim::Time, "d", &["d", "dia", "dias", "day", "days"], 86_400.0),
    (Dim::Time, "sem", &["sem", "semana", "semanas", "week", "weeks"], 604_800.0),
    (Dim::Time, "a", &["ano", "anos", "year", "years"], 31_536_000.0),
    (Dim::Data, "bit", &["bit", "bits"], 0.125),
    (Dim::Data, "B", &["b", "byte", "bytes"], 1.0),
    (Dim::Data, "kB", &["kb"], 1e3),
    (Dim::Data, "MB", &["mb"], 1e6),
    (Dim::Data, "GB", &["gb"], 1e9),
    (Dim::Data, "TB", &["tb"], 1e12),
    (Dim::Data, "KiB", &["kib"], 1024.0),
    (Dim::Data, "MiB", &["mib"], 1_048_576.0),
    (Dim::Data, "GiB", &["gib"], 1_073_741_824.0),
    (Dim::Data, "TiB", &["tib"], 1_099_511_627_776.0),
    (Dim::Temp, "°C", &["c", "celsius", "grau celsius", "graus celsius"], 0.0),
    (Dim::Temp, "°F", &["f", "fahrenheit", "grau fahrenheit", "graus fahrenheit"], 0.0),
    (Dim::Temp, "K", &["k", "kelvin"], 0.0),
];

fn unit(name: &str) -> Option<&'static (Dim, &'static str, &'static [&'static str], f64)> {
    let n: String = name.trim().replace('°', "").replace('²', "2").replace('³', "3").split_whitespace().collect::<Vec<_>>().join(" ");
    UNITS.iter().find(|u| u.2.contains(&n.as_str()))
}

fn to_kelvin(v: f64, symbol: &str) -> f64 {
    match symbol {
        "°C" => v + 273.15,
        "°F" => (v - 32.0) * 5.0 / 9.0 + 273.15,
        _ => v,
    }
}

fn from_kelvin(k: f64, symbol: &str) -> f64 {
    match symbol {
        "°C" => k - 273.15,
        "°F" => (k - 273.15) * 9.0 / 5.0 + 32.0,
        _ => k,
    }
}

/// "<sum> <unit> em <unit>" (also "para", "to", "in", "->").
fn conversion(t: &str, comma: bool) -> Option<String> {
    for sep in [" em ", " para ", " to ", " in ", "->", "=>"] {
        for at in (0..t.len()).filter(|i| t.is_char_boundary(*i) && t[*i..].starts_with(sep)) {
            let (left, right) = (t[..at].trim(), t[at + sep.len()..].trim());
            let Some(to) = unit(right) else { continue };
            // The longest ending of the left side that names a unit, after a sum.
            for (i, _) in left.char_indices().skip(1) {
                let Some(from) = unit(&left[i..]) else { continue };
                if from.0 != to.0 {
                    continue;
                }
                let mut p = Parser::new(left[..i].trim());
                let Some(v) = p.expr().filter(|_| p.at_end()).map(Value::plain) else { continue };
                let out = if from.0 == Dim::Temp { from_kelvin(to_kelvin(v, from.1), to.1) } else { v * from.3 / to.3 };
                return format(out, comma).map(|s| format!("{s} {}", to.1));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::answer;

    /// The corpus of the calculator: (text, answer with a decimal comma). The answers were
    /// worked out apart from this code (by hand and with `bc`).
    const SUMS: &[(&str, &str)] = &[
        ("1+1", "2"),
        ("2 + 2", "4"),
        ("10-3", "7"),
        ("3-10", "-7"),
        ("6*7", "42"),
        ("6 × 7", "42"),
        ("6 x 7", "42"),
        ("84/2", "42"),
        ("84 ÷ 2", "42"),
        ("1/2", "0,5"),
        ("1/3", "0,3333333333"),
        ("2/3", "0,6666666667"),
        ("10/4", "2,5"),
        ("(12+3)*4", "60"),
        ("12+3*4", "24"),
        ("(1+2)*(3+4)", "21"),
        ("((2))+1", "3"),
        ("2^10", "1024"),
        ("2^3^2", "512"),
        ("-2^2", "-4"),
        ("(-2)^2", "4"),
        ("2^-1", "0,5"),
        ("9^0,5", "3"),
        ("1,5+1,5", "3"),
        ("1.5+1.5", "3"),
        ("0,1+0,2", "0,3"),
        ("1.234,56+1", "1235,56"),
        ("1,234.56+1", "1235,56"),
        ("1.000.000/4", "250000"),
        ("1,000,000/4", "250000"),
        ("100-0,01", "99,99"),
        ("3*-2", "-6"),
        ("-3*-2", "6"),
        ("--3+1", "4"),
        ("+3+1", "4"),
        ("10 - 2 - 3", "5"),
        ("100/10/2", "5"),
        ("2*3+4*5", "26"),
        ("2*(3+4)*5", "70"),
        ("1+2+3+4+5+6+7+8+9+10", "55"),
        ("1000000*1000000", "1000000000000"),
        ("0,5*0,5", "0,25"),
        ("7/7", "1"),
        ("0*5", "0"),
        ("5-5", "0"),
        ("-5+5", "0"),
        ("12345679*9", "111111111"),
        ("99999*99999", "9999800001"),
        ("1/8", "0,125"),
        ("22/7", "3,142857143"),
        ("15% de 240", "36"),
        ("15% of 240", "36"),
        ("50% de 50", "25"),
        ("12,5% de 80", "10"),
        ("240 + 15%", "276"),
        ("240 - 15%", "204"),
        ("200 * 10%", "20"),
        ("200 / 50%", "400"),
        ("100 + 10% + 10%", "121"),
        ("1000 - 25%", "750"),
        ("50% + 1", "1,5"),
        ("sqrt(16)", "4"),
        ("raiz(81)", "9"),
        ("sqrt(2)", "1,414213562"),
        ("sqrt(16)+1", "5"),
        ("abs(-3)", "3"),
        ("2*pi", "6,283185307"),
        ("pi*2^2", "12,56637061"),
        ("2024-12-14", "1998"),
        ("1+1=", "2"),
        ("  3 * 3  ", "9"),
        ("1e3+1", ""),
        ("10 km em milhas", "6,213711922 mi"),
        ("10 km em m", "10000 m"),
        ("1 milha em km", "1,609344 km"),
        ("5 mi to km", "8,04672 km"),
        ("100 cm em m", "1 m"),
        ("1 m em cm", "100 cm"),
        ("12 in in cm", "30,48 cm"),
        ("1 pé em cm", "30,48 cm"),
        ("6 ft em m", "1,8288 m"),
        ("3 jardas em m", "2,7432 m"),
        ("2,5 km em m", "2500 m"),
        ("1500 m para km", "1,5 km"),
        ("1 polegada em mm", "25,4 mm"),
        ("1 kg em g", "1000 g"),
        ("500 g em kg", "0,5 kg"),
        ("1 lb em kg", "0,45359237 kg"),
        ("10 kg em libras", "22,04622622 lb"),
        ("16 oz em lb", "1 lb"),
        ("2 t em kg", "2000 kg"),
        ("1 l em ml", "1000 ml"),
        ("750 ml em l", "0,75 l"),
        ("1 gal em l", "3,785411784 l"),
        ("1 m3 em l", "1000 l"),
        ("1 ha em m2", "10000 m²"),
        ("1 km² em ha", "100 ha"),
        ("1 acre em m2", "4046,856422 m²"),
        ("100 km/h em m/s", "27,77777778 m/s"),
        ("60 mph em km/h", "96,56064 km/h"),
        ("10 m/s em km/h", "36 km/h"),
        ("2 h em min", "120 min"),
        ("90 min em h", "1,5 h"),
        ("1 dia em horas", "24 h"),
        ("1 semana em dias", "7 d"),
        ("3600 s em h", "1 h"),
        ("1 ano em dias", "365 d"),
        ("1500 ms em s", "1,5 s"),
        ("1 gb em mb", "1000 MB"),
        ("1 gib em mib", "1024 MiB"),
        ("8 bits em bytes", "1 B"),
        ("1 tb em gb", "1000 GB"),
        ("72 f em c", "22,22222222 °C"),
        ("100 c em f", "212 °F"),
        ("0 c em k", "273,15 K"),
        ("0 °C em °F", "32 °F"),
        ("-40 f em c", "-40 °C"),
        ("300 k em c", "26,85 °C"),
        ("(2+3) km em m", "5000 m"),
        ("1/2 h em min", "30 min"),
        ("10 km -> mi", "6,213711922 mi"),
        ("2 horas para minutos", "120 min"),
        // Not sums: no answer.
        ("7zip", ""),
        ("firefox", ""),
        ("2024", ""),
        ("-5", ""),
        ("c++", ""),
        ("1+", ""),
        ("a4", ""),
        ("mp3", ""),
        ("3d max", ""),
        ("10 km", ""),
        ("h264", ""),
        ("win32", ""),
        ("x", ""),
        ("", ""),
        ("()", ""),
        ("1..2+3", ""),
        ("km em m", ""),
        ("10 kg em km", ""),
        ("1/0", ""),
        ("abc + 1", ""),
        ("50%", ""),
        ("pi", ""),
        ("foo(2)", ""),
        ("2 ** 3", ""),
        ("10 em cm", ""),
        ("nota 10", ""),
        ("relatorio 2026", ""),
        ("v1.2.3", ""),
        ("192.168.0.1", ""),
        ("12:30", ""),
        ("#123", ""),
        ("2x", ""),
        ("r2d2", ""),
        ("4x4", ""),
        ("(1+2", ""),
        ("1+2)", ""),
    ];

    #[test]
    fn the_corpus_of_the_calculator() {
        assert!(SUMS.len() >= 120, "{} texts", SUMS.len());
        assert!(SUMS.iter().filter(|(_, a)| a.is_empty()).count() >= 30);
        let wrong: Vec<String> = SUMS.iter().filter(|(t, a)| answer(t, true).unwrap_or_default() != *a).map(|(t, a)| format!("{t:?}: {:?}, expected {a:?}", answer(t, true))).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_decimal_point_of_other_languages() {
        assert_eq!(answer("1/2", false).as_deref(), Some("0.5"));
        assert_eq!(answer("10 km em m", false).as_deref(), Some("10000 m"));
    }
}
