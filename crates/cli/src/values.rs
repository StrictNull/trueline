//! CSS values as token values, and whether two of them look the same.

use serde_json::{Map, Value, json};
use trueline_tokens::dtcg::families;
use trueline_tokens::{Color, EXTENSION};

/// A size in px, where one rem is 16 px, and whether it was written in rem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length {
    px: f64,
    rem: bool,
}

/// Whole numbers without a decimal point.
pub fn number(n: f64) -> Value {
    let n = (n * 1e5).round() / 1e5;
    if n.fract() == 0.0 { json!(n as i64) } else { json!(n) }
}

/// Works out sums such as `calc(0.625rem - 4px)`. Not a size when it holds no unit, or one that depends on the screen.
pub fn length(text: &str) -> Option<Length> {
    length_on(text, 16.0)
}

/// The same for a page where 1rem is another number of pixels. The rem in it stays, and the px become that many of these.
pub fn length_on(text: &str, page: f64) -> Option<Length> {
    struct Sum<'t> {
        rest: &'t str,
        page: f64,
        rem: bool,
        unit: bool,
    }
    impl Sum<'_> {
        fn eat(&mut self, c: char) -> bool {
            self.rest = self.rest.trim_start();
            let hit = self.rest.starts_with(c);
            if hit {
                self.rest = &self.rest[c.len_utf8()..];
            }
            hit
        }

        fn add(&mut self) -> Option<f64> {
            let mut n = self.multiply()?;
            loop {
                if self.eat('+') {
                    n += self.multiply()?;
                } else if self.eat('-') {
                    n -= self.multiply()?;
                } else {
                    return Some(n);
                }
            }
        }

        fn multiply(&mut self) -> Option<f64> {
            let mut n = self.one()?;
            loop {
                if self.eat('*') {
                    n *= self.one()?;
                } else if self.eat('/') {
                    n /= self.one()?;
                } else {
                    return Some(n);
                }
            }
        }

        fn one(&mut self) -> Option<f64> {
            self.rest = self.rest.trim_start();
            self.rest = self.rest.strip_prefix("calc").unwrap_or(self.rest);
            if self.eat('(') {
                let n = self.add()?;
                return self.eat(')').then_some(n);
            }
            let in_number = |i: usize, c: char| c.is_ascii_digit() || c == '.' || i == 0 && matches!(c, '-' | '+');
            let end = self.rest.char_indices().find(|(i, c)| !in_number(*i, *c)).map_or(self.rest.len(), |(i, _)| i);
            let n: f64 = self.rest[..end].parse().ok()?;
            let unit: String = self.rest[end..].chars().take_while(|c| c.is_ascii_alphabetic() || *c == '%').collect();
            self.rest = &self.rest[end + unit.len()..];
            match unit.as_str() {
                "" => return Some(n),
                "px" => self.unit = true,
                "rem" => (self.unit, self.rem) = (true, true),
                _ => return None,
            }
            Some(match unit.as_str() {
                "rem" => n * 16.0,
                _ if self.page == 16.0 => n,
                _ => n * 16.0 / self.page,
            })
        }
    }
    let mut sum = Sum { rest: text, page, rem: false, unit: false };
    let px = sum.add()?;
    (sum.unit && sum.rest.trim().is_empty() && px.is_finite()).then_some(Length { px, rem: sum.rem })
}

impl Length {
    pub fn rem(self) -> f64 {
        self.px / 16.0
    }

    fn token(self) -> Value {
        let (n, unit) = if self.rem { (self.px / 16.0, "rem") } else { (self.px, "px") };
        json!({ "value": number(n), "unit": unit })
    }
}

/// A token type, its value, and the unit when the format has none for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Literal {
    pub kind: String,
    pub value: Value,
    pub unit: Option<&'static str>,
}

/// Reads a CSS value. `None` when the token format has no form for it.
pub fn literal(name: &str, text: &str) -> Option<Literal> {
    let make = |kind: &str, value: Value| Some(Literal { kind: kind.into(), value, unit: None });
    if let Some(c) = Color::parse_css(text) {
        return make("color", c.to_token());
    }
    if let Some(l) = length(text) {
        return make("dimension", l.token());
    }
    for unit in ["ms", "s"] {
        if let Some(n) = text.strip_suffix(unit).and_then(|n| n.trim().parse::<f64>().ok()) {
            return make("duration", json!({ "value": number(n), "unit": unit }));
        }
    }
    if let Some(n) = text.strip_suffix("em").and_then(|n| n.parse::<f64>().ok()) {
        return Some(Literal { kind: "number".into(), value: number(n), unit: Some("em") });
    }
    if let Ok(n) = text.parse::<f64>() {
        return make(if name.starts_with("--font-weight-") { "fontWeight" } else { "number" }, number(n));
    }
    if let Some(body) = text.strip_prefix("cubic-bezier(").and_then(|v| v.strip_suffix(')')) {
        let n: Vec<f64> = body.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        return (n.len() == 4).then(|| make("cubicBezier", json!(n)))?;
    }
    if name.starts_with("--font-") && !text.contains('(') {
        return make("fontFamily", json!(families(text)?));
    }
    None
}

impl Literal {
    /// The same value as another type, where that means the same: a `0` can be a size.
    pub fn fits(self, kind: &str, unit: Option<&str>) -> Option<Self> {
        if self.kind == kind && self.unit == unit {
            return Some(self);
        }
        let zero = self.kind == "number" && self.value.as_f64() == Some(0.0);
        match (zero, kind) {
            (true, "dimension") => Some(Self { kind: kind.into(), value: json!({ "value": 0, "unit": "px" }), unit: None }),
            (true, "number") => Some(Self { unit: unit.map(|_| "em"), ..self }),
            _ => None,
        }
    }

    pub fn extensions(&self) -> Option<Value> {
        self.unit.map(|u| json!({ EXTENSION: { "unit": u } }))
    }
}

/// The value of a token with one way of writing for everything that looks the same.
pub fn plain(v: &Value) -> Value {
    match v {
        Value::Object(_) if Color::from_token(v).is_ok() => json!(Color::from_token(v).map(|c| c.hex()).unwrap_or_default()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), plain(v))).collect::<Map<_, _>>()),
        Value::Array(a) => a.iter().map(plain).collect(),
        Value::Number(n) => number(n.as_f64().unwrap_or_default()),
        _ => v.clone(),
    }
}

/// Whether two values are the same on every screen. Two colours that a common screen cannot show can have the same hex value.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => match (Color::from_token(a), Color::from_token(b)) {
            (Ok(a), Ok(b)) => a.css() == b.css() || a.hex() == b.hex() && a.in_srgb() && b.in_srgb(),
            _ => x.len() == y.len() && x.iter().all(|(key, a)| y.get(key).is_some_and(|b| same(a, b))),
        },
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Value::Number(_), Value::Number(_)) => plain(a) == plain(b),
        _ => a == b,
    }
}

/// The value of a token in a few words: `#1d4ed8`, `0.875rem`, `Inter 1rem/1.5 400`.
pub fn show(v: &Value) -> String {
    match &plain(v) {
        Value::Object(m) if m.contains_key("unit") => format!("{}{}", show(&m["value"]), show(&m["unit"])),
        Value::Object(m) if m.contains_key("fontSize") => {
            let spacing = Some(show(&m["letterSpacing"])).filter(|s| !s.starts_with("0r") && !s.starts_with("0p"));
            let start = format!("{} {}/{} {}", show(&m["fontFamily"]), show(&m["fontSize"]), show(&m["lineHeight"]), show(&m["fontWeight"]));
            spacing.map_or(start.clone(), |s| format!("{start} spaced {s}"))
        }
        Value::Object(m) if m.contains_key("blur") => {
            if m["color"].as_str().is_some_and(|c| c.len() == 9 && c.ends_with("00")) {
                return "none".into();
            }
            let inset = if m.get("inset") == Some(&json!(true)) { "inset " } else { "" };
            format!("{inset}{}", ["offsetX", "offsetY", "blur", "spread", "color"].map(|k| show(&m[k])).join(" "))
        }
        Value::Object(m) => m.values().map(show).collect::<Vec<_>>().join(" "),
        // The first font is the choice, and the others are for when it is missing.
        Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_string) => show(&a[0]),
        Value::Array(a) => {
            let seen: Vec<String> = a.iter().map(show).filter(|s| s != "none").collect();
            if seen.is_empty() { "none".into() } else { seen.join(", ") }
        }
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// One way of writing for everything that looks the same, so two values can be compared.
pub fn normal(text: &str) -> String {
    if let Some(px) = length(text).map(|l| l.px).or((text == "0").then_some(0.0)) {
        return format!("{}px", (px * 1e3).round() / 1e3);
    }
    if let Some(c) = Color::parse_css(text) {
        return c.hex();
    }
    let (mut out, mut rest) = (String::new(), text.trim());
    while let Some(c) = rest.chars().next() {
        // A colour inside a longer value, such as a shadow.
        let word = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '#' | '-' | '.' | '%'))).unwrap_or(rest.len());
        let call = if word > 0 && rest[word..].starts_with('(') { rest.find(')').map(|e| e + 1) } else { None };
        if let Some((color, end)) = [call, Some(word)].into_iter().flatten().find_map(|e| Some((Color::parse_css(rest[..e].trim()).filter(|_| e > 0)?, e))) {
            out += &color.hex();
            rest = &rest[end..];
        } else if word > 0 {
            out += &rest[..word].parse::<f64>().map_or_else(|_| rest[..word].to_string(), |n| n.to_string());
            rest = &rest[word..];
        } else {
            let gap = rest.find(|c: char| !(c.is_whitespace() || c == ',')).unwrap_or(rest.len());
            if gap > 0 {
                out.push(if rest[..gap].contains(',') { ',' } else { ' ' });
                rest = &rest[gap..];
                continue;
            }
            if !matches!(c, '"' | '\'') {
                out.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(text: &str) -> Value {
        length(text).unwrap_or_else(|| panic!("{text}")).token()
    }

    #[test]
    fn sums() {
        assert_eq!(token("calc(0.625rem - 4px)"), json!({ "value": 0.375, "unit": "rem" }));
        assert_eq!(token("calc((0.625rem - 2px) + 0.5rem * 2)"), json!({ "value": 1.5, "unit": "rem" }));
        assert_eq!(token("calc(0.625rem * 1.4)"), json!({ "value": 0.875, "unit": "rem" }));
        assert_eq!(token("-2px"), json!({ "value": -2, "unit": "px" }));
        for not in ["5", "calc(1px + 2vw)", "1px solid", "calc(1px", "calc(infinity * 1px)", "auto", "", "50%", "1px / 0"] {
            assert_eq!(length(not), None, "{not}");
        }
    }

    #[test]
    fn values_get_a_type() {
        let kind = |name: &str, text: &str| literal(name, text).map(|l| l.kind);
        for (name, text, want) in [
            ("--x", "#fff", "color"), ("--x", "24.6 95% 53.1%", "color"), ("--x", "2px", "dimension"), ("--x", "120ms", "duration"),
            ("--x", "0.2s", "duration"), ("--x", "3", "number"), ("--x", "-0.02em", "number"), ("--ease-x", "cubic-bezier(0.2, 0, 0, 1)", "cubicBezier"),
            ("--font-x", "'Inter Tight', sans-serif", "fontFamily"), ("--font-weight-x", "550", "fontWeight"),
        ] {
            assert_eq!(kind(name, text).as_deref(), Some(want), "{text}");
        }
        for text in ["0 1px 2px #000", "rise 1s both", "url(x)", "999px 999px 0 0"] {
            assert_eq!(kind("--x", text), None, "{text}");
        }
        for text in ["\"rlig\" 1, \"calt\" 1", "\"opsz\" 144", "Inter, Bob's Font", "\"A\\\"B\""] {
            assert_eq!(kind("--font-features", text), None, "{text}");
        }
        assert_eq!(literal("--font-x", "\"Bob's Font\", Inter Tight , serif").unwrap().value, json!(["Bob's Font", "Inter Tight", "serif"]));
        assert_eq!(literal("--x", "0").unwrap().fits("dimension", None).unwrap().value, json!({ "value": 0, "unit": "px" }));
        assert_eq!(literal("--x", "#fff").unwrap().fits("dimension", None), None);
    }

    #[test]
    fn values_that_are_the_same() {
        let color = |text: &str| Color::parse_css(text).unwrap().to_token();
        let border = |width: Value, c: &str| json!({ "width": { "value": width, "unit": "px" }, "color": color(c), "style": "solid" });
        for (a, b) in [
            (color("#fff"), color("oklch(1 0 0)")),
            (border(json!(1), "#0a0a0a"), border(json!(1.0), "oklch(0.145 0 0)")),
            (json!(["Inter", "sans-serif"]), json!(["Inter", "sans-serif"])),
        ] {
            assert!(same(&a, &b), "{a} and {b}");
        }
        for (a, b) in [
            (color("#fff"), color("#fefefe")),
            // Both are #ff0000 for a screen that shows no more than that.
            (color("oklch(0.65 0.3 29)"), color("oklch(0.65 0.35 29)")),
            (border(json!(1), "#fff"), border(json!(2), "#fff")),
            (json!({ "value": 1, "unit": "rem" }), json!({ "value": 16, "unit": "px" })),
            (json!(["Inter", "sans-serif"]), json!(["Inter"])),
        ] {
            assert!(!same(&a, &b), "{a} and {b}");
        }
    }

    #[test]
    fn what_looks_the_same() {
        for (a, b) in [
            ("#fff", "oklch(1 0 0)"),
            ("calc(0.625rem - 2px)", "0.5rem"),
            ("'Inter' , sans-serif", "Inter,  sans-serif"),
            ("0", "0px"),
            ("inset 0 1px 0 rgb(255 255 255 / 0.85),\n 0 2px #fff", "inset 0 1px 0 #ffffffd9, 0 2px white"),
            ("cubic-bezier(0.2,0,0,1)", "cubic-bezier(.2, 0, 0, 1)"),
        ] {
            assert_eq!(normal(a), normal(b), "{a} and {b}");
        }
        assert_ne!(normal("#fff"), normal("#fefefe"));
        assert_ne!(normal("0 0 0 2px #fff"), normal("0 0 0 3px #fff"));
    }
}
