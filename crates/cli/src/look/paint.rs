//! What one class or one line of CSS says about looks.

use crate::design::values::{Length, length, length_on};
use std::collections::BTreeMap;
use trueline_check::class::{Class, classes};
use trueline_tokens::Color;
use trueline_tokens::css::Theme;

/// What the names in classes stand for.
pub struct Names<'t> {
    /// Variables by the name in a class: `plum` and `--color-plum`, `font-display` and `--font-display`.
    pub variables: BTreeMap<String, String>,
    /// A piece of CSS with the values of the default theme in place of its variables.
    pub plain: &'t dyn Fn(&str) -> Option<String>,
    /// How many pixels 1rem is, which the page can change.
    pub page: f64,
    /// The widths of a screen that classes can name, in pixels: `md` and `--breakpoint-md`.
    pub widths: BTreeMap<String, f64>,
}

/// The widths of a screen that a class such as `md:flex` can name, where the theme has these variables.
pub fn widths<'n>(names: impl Iterator<Item = &'n String>, plain: &dyn Fn(&str) -> Option<String>) -> BTreeMap<String, f64> {
    // For the width of a screen 1rem is always what the browser has.
    let width = |name: &String| Some((name.strip_prefix("--breakpoint-")?.to_string(), length(&plain(&format!("var({name})"))?)?.rem() * 16.0));
    let found: BTreeMap<_, _> = names.filter_map(width).collect();
    let usual = || WIDTHS.map(|(name, width)| (name.to_string(), width)).into();
    if found.is_empty() { usual() } else { found }
}

impl Names<'_> {
    pub fn get(&self, name: &str) -> Option<&String> {
        self.variables.get(name)
    }

    pub fn rem(&self, css: &str) -> Option<f64> {
        self.length(&(self.plain)(css)?).map(Length::rem)
    }

    /// Tokens have their sizes in rem, so 48px is `4.8rem` on a page where 1rem is 10px.
    pub fn length(&self, plain: &str) -> Option<Length> {
        length_on(plain, self.page)
    }

    /// A length that a token can hold, as text. A sum or a variable gives what comes out of it.
    fn size(&self, css: &str) -> Option<String> {
        let rem = self.rem(css)?;
        let is_plain = pixels(css).is_some() && (self.page == 16.0 || css.ends_with("rem"));
        Some(if is_plain { css.into() } else { in_rem(rem) })
    }

    /// Steps of the scale for sizes, in rem: `9` in `h-9`.
    pub fn steps(&self, n: &str) -> Option<f64> {
        n.parse::<f64>().ok().map(|n| n * self.rem("var(--spacing)").unwrap_or(0.25))
    }
}

pub fn in_rem(n: f64) -> String {
    format!("{}rem", (n * 1e4).round() / 1e4)
}

/// What everything on a page is in, the inner one first.
pub const WHOLE: [&str; 5] = ["body", "Body", "html", "Html", ":root"];
/// The class for the font of titles. A rule of the app with this name decides how they look.
pub const TITLE: &str = ".font-heading";
pub const TITLES: [&str; 4] = ["h1", "h2", "h3", "h4"];
/// What stands for a fully round corner, because no token has that value for buttons.
pub const PILL: &str = "pill";
/// The font of what is around it. For one that only the framework knows the name of.
pub const INHERIT: &str = "inherit";
/// What the description of its token says then.
pub const FROM_FILE: &str = "A font from a file, which Next.js sets.";
/// Stands for a colour that lets something through, such as `white/70`. What people see depends on what is below. A shadow that is
/// written out in a rule has it too, because no class gives the same one.
pub const MIXED: &str = "mixed";
/// Stands for no shadow.
pub const NONE: &str = "none";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Background,
    Text,
    Border,
    Outline,
    Font,
    /// Of text.
    Size,
    /// Of text on a wide screen, when it grows with it.
    Wide,
    /// The height of a line of text, from a rule.
    Line,
    Capitals,
    /// Between letters, as a part of the size of the text: `-0.02em`.
    Spacing,
    Weight,
    Corner,
    Height,
    /// Space inside a box.
    Room,
    /// Around a box: the class for it, or `NONE`.
    Shadow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    pub slot: Slot,
    /// Only under the pointer.
    pub hover: bool,
    /// Only in the dark theme.
    pub dark: bool,
    /// A variable, or a colour or length as text. `None` for one that says nothing on its own, such as `bg-transparent`.
    pub value: Option<String>,
}

/// Browsers use 16 px for 1 rem unless the reader chose another size.
pub fn pixels(length: &str) -> Option<f64> {
    match length.strip_suffix("rem") {
        Some(n) => n.parse::<f64>().ok().map(|n| n * 16.0),
        None => length.strip_suffix("px")?.parse().ok(),
    }
}

/// The variable in `var(--x)` and in `1px solid var(--x)`.
fn variable(value: &str, own: &Names) -> Option<String> {
    let rest = &value[value.find("var(--")? + 4..];
    let name = rest[..rest.find([')', ','])?].trim();
    // `--color-coal` can pass on `--coal`, and then that is the one to change. A mix of colours is not that colour.
    let first = name.strip_prefix("--color-").and_then(|n| own.get(n)).map_or(name, String::as_str);
    (value.matches('(').count() == 1).then(|| first.to_string())
}

/// A variable, or a colour that is written out. White has one spelling, because it is counted.
fn color(value: &str, own: &Names) -> Option<String> {
    let written = || Color::parse_css(&value.replace('_', " ")).filter(|c| c.alpha == 1.0).map(|c| c.hex());
    variable(value, own).or_else(written).map(|v| if v == "#ffffff" { "white".into() } else { v })
}

/// The first colour of `linear-gradient(90deg, var(--a), var(--b) 80%)`. One that ends in nothing is a shade over
/// something else.
fn gradient(value: &str, own: &Names) -> Option<String> {
    let inside = value.strip_prefix("linear-gradient(").filter(|rest| !rest.contains("transparent"))?;
    let mut depth = 0;
    let stops = inside.split(|c: char| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        c == ',' && depth == 0 || depth < 0
    });
    stops.map(str::trim).find_map(|stop| color(stop, own).or_else(|| color(stop.rsplit_once(' ')?.0, own)))
}

/// Tokens hold corners in pixels and rem. In `em` they depend on the text, and in percent on the size.
fn corner(value: &str, own: &Names) -> Option<String> {
    let plain = (own.plain)(value)?;
    let number = plain.trim_end_matches(|c: char| c.is_alphabetic() || c == '%').parse::<f64>();
    if number.is_ok_and(|n| n >= 99.0) || plain.contains("infinity") {
        return Some(PILL.into());
    }
    if plain == "0" {
        return Some("0px".into());
    }
    // One in pixels is the same on every page.
    let size = if pixels(value).is_some() { value.to_string() } else { own.size(value)? };
    Some(variable(value, own).unwrap_or(size))
}

/// Space between letters. In pixels it depends on the text.
fn spacing(value: &str, own: &Names) -> Option<String> {
    let plain = (own.plain)(value)?;
    let em = if matches!(plain.as_str(), "0" | "0px" | "normal") { "0" } else { plain.strip_suffix("em").filter(|n| !n.ends_with('r'))? };
    em.parse::<f64>().ok().map(|n| format!("{n}em"))
}

/// `font-[550]`, `font-['Nunito']` and `font-[family-name:var(--font-text)]`.
fn font(value: &str, own: &Names) -> Option<(Slot, Option<String>)> {
    let name = value.trim_start_matches("family-name:").trim();
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return Some((Slot::Weight, Some(name.into())));
    }
    Some((Slot::Font, if name.contains("var(") { variable(name, own) } else { Some(name.into()) }))
}

/// What the class `rounded` gives: the variable that the theme of the app has for it, or the length in Tailwind's. A `--radius`
/// on the page, which shadcn has, is no part of that.
pub fn rounded(theme: &Theme) -> String {
    match theme.cascade.theme.get("--radius") {
        Some(entry) if entry.is_reference => entry.value.clone(),
        Some(_) => "var(--radius)".into(),
        None => "0.25rem".into(),
    }
}

/// The size in `text-[18px]`, and nothing in its place for one that depends on the screen, such as `text-[18vw]`. None for a colour.
fn text_size(value: &str, own: &Names) -> Option<Option<String>> {
    // `text-[length:var(--title)]` says that this is no colour.
    let value = value.trim_start_matches("length:");
    let is_length = value.starts_with(|c: char| c.is_ascii_digit() || c == '.') || ["calc(", "min(", "max(", "clamp("].iter().any(|f| value.starts_with(f));
    own.size(value).map(Some).or(is_length.then_some(None))
}

/// Both ends of a size that follows the screen: `clamp(2rem, 6vw, 4rem)` is 2rem on a phone.
pub fn ends(value: &str, own: &Names) -> Option<[Paint; 2]> {
    let inside = value.strip_prefix("clamp(")?.strip_suffix(')')?.replace('_', " ");
    let (from, to) = (inside.split(',').next()?.trim(), inside.rsplit(',').next()?.trim());
    let paint = |slot: Slot, css: &str| Some(Paint { slot, hover: false, dark: false, value: Some(own.size(css)?) });
    Some([paint(Slot::Size, from)?, paint(Slot::Wide, to)?])
}

/// The theme has a shadow for this class. `shadow-black` only gives one its colour.
fn has_shadow(class: &str, own: &Names) -> bool {
    own.get(class).is_some_and(|name| name.starts_with("--shadow-"))
}

/// The corner, height, font or weight in a class.
fn shape(class: &Class, own: &Names) -> Option<(Slot, Option<String>)> {
    if let Some((prefix, value)) = class.arbitrary() {
        return match prefix {
            "font" => font(&value, own),
            "rounded" => Some((Slot::Corner, corner(&value, own))),
            "h" | "min-h" => Some((Slot::Height, Some(own.size(&value)?))),
            "p" => Some((Slot::Room, Some(own.size(&value)?))),
            "text" => text_size(&value, own).map(|size| (Slot::Size, size)),
            "tracking" => Some((Slot::Spacing, spacing(&value, own))),
            "shadow" => Color::parse_css(&value.replace('_', " ")).is_none().then(|| (Slot::Shadow, Some(class.base.into()))),
            _ => None,
        };
    }
    let (prefix, name) = class.base.split_once('-').unwrap_or((class.base, ""));
    let steps = |n: &str| own.steps(n).filter(|n| *n > 0.0).map(in_rem);
    let (slot, value) = match (prefix, name) {
        ("rounded", "") => (Slot::Corner, corner(own.get("rounded")?, own)?),
        ("rounded", "full") => (Slot::Corner, PILL.into()),
        ("rounded", "none") => (Slot::Corner, "0px".into()),
        ("rounded", name) => (Slot::Corner, corner(&format!("var(--radius-{name})"), own)?),
        ("h", n) => (Slot::Height, steps(n)?),
        ("min", n) => (Slot::Height, steps(n.strip_prefix("h-")?)?),
        ("p", n) => (Slot::Room, steps(n)?),
        ("text", _) => (Slot::Size, own.size(&format!("var(--{})", class.base))?),
        ("uppercase", "") => (Slot::Capitals, class.base.into()),
        ("shadow", "none") => (Slot::Shadow, NONE.into()),
        ("shadow", name) if matches!(name, "" | "inner") || has_shadow(class.base, own) => (Slot::Shadow, class.base.into()),
        ("tracking", _) => return Some((Slot::Spacing, spacing(&format!("var(--{})", class.base), own))),
        ("font", name) => match ["normal", "medium", "semibold", "bold", "extrabold", "black"].iter().position(|w| *w == name) {
            Some(i) => (Slot::Weight, format!("{}00", i + 4)),
            None => (Slot::Font, own.get(class.base).filter(|n| n.starts_with("--font-"))?.clone()),
        },
        _ => return None,
    };
    Some((slot, Some(value)))
}

/// The colour in a class. `None` in its place for one that lets something else through.
fn hue(class: &Class, own: &Names) -> Option<(Slot, Option<String>)> {
    let (prefix, value) = match (class.arbitrary(), class.color_name()) {
        (Some((prefix, value)), _) => match color(&value, own) {
            None if Color::parse_css(&value.replace('_', " ")).is_none() => return None,
            value => (prefix, value),
        },
        (None, Some((prefix, "white"))) => (prefix, Some("white".into())),
        (None, Some((prefix, "transparent" | "current" | "inherit"))) => (prefix, None),
        (None, Some((prefix, name))) => (prefix, Some(own.get(name)?.clone())),
        _ => return None,
    };
    let slot = match prefix {
        "bg" | "from" => Slot::Background,
        "text" => Slot::Text,
        "outline" => Slot::Outline,
        p if p.starts_with("border") || p == "divide" => Slot::Border,
        _ => return None,
    };
    // White and black only make a line lighter or darker than what is below it, and that is a colour of its own.
    let hairline = |modifier: &str| {
        let percent = modifier.trim_matches(['[', ']', '%']).parse::<f64>().ok().map(|n| if modifier.contains('.') && !modifier.ends_with("%]") { n * 100.0 } else { n })?;
        let level = match value.as_deref().filter(|_| slot == Slot::Border)? {
            "white" => 255,
            "--color-black" => 0,
            _ => return None,
        };
        Some(format!("rgb({level} {level} {level} / {percent}%)"))
    };
    let mixed = class.modifier.map(|m| hairline(m).unwrap_or_else(|| MIXED.into()));
    Some((slot, mixed.or(value)))
}

/// Tailwind's own widths of a screen in pixels, for a theme that does not name them.
const WIDTHS: [(&str, f64); 5] = [("sm", 640.0), ("md", 768.0), ("lg", 1024.0), ("xl", 1280.0), ("2xl", 1536.0)];
/// No phone is wider than this when somebody holds it upright, and a class for smaller screens says nothing about most of them.
const PHONE: f64 = 480.0;

/// The width in `md`, or in `[900px]`.
fn width_of(name: &str, own: &Names) -> Option<f64> {
    match name.strip_prefix('[').and_then(|value| value.strip_suffix(']')) {
        Some(value) => length(value).map(|l| l.rem() * 16.0),
        None => own.widths.get(name).copied(),
    }
}

/// From which width on a class counts, in pixels: 0 for all screens. The widest one wins, wherever it stands in the list.
pub fn width(class: &Class, own: &Names) -> f64 {
    let [one] = class.variants.as_slice() else { return 0.0 };
    width_of(one.strip_prefix("min-").unwrap_or(one), own).filter(|_| !one.starts_with('[')).unwrap_or(0.0)
}

/// Up to which width a class counts, as in `max-sm:px-4`, when that takes in every phone.
pub fn up_to(class: &Class, own: &Names) -> Option<f64> {
    let [one] = class.variants.as_slice() else { return None };
    width_of(one.strip_prefix("max-")?, own).filter(|width| *width >= PHONE)
}

/// `h-11 md:h-9` is higher for a finger. The other height counts, unless it is only for a very wide screen.
pub fn is_usual_on_wide(class: &Class, own: &Names) -> bool {
    (1.0..=1024.0).contains(&width(class, own))
}

/// What a list of classes paints, always, under the pointer or in the dark theme.
pub fn paints(text: &str, own: &Names) -> Vec<Paint> {
    let mut list: Vec<Class> = classes(text).collect();
    list.sort_by(|a, b| width(a, own).total_cmp(&width(b, own)));
    let size_of = |class: &Class| shape(class, own).filter(|(slot, _)| *slot == Slot::Size).map(|(_, value)| value);
    let sized = |slot: Slot, value: Option<String>| Paint { slot, hover: false, dark: false, value };
    // `text-4xl max-md:text-2xl` says the size on a wide screen first, and the narrowest of the others is the one on a phone.
    let narrow = list.iter().filter_map(|c| Some((up_to(c, own)?, size_of(c)?)));
    let narrow = narrow.min_by(|(a, _), (b, _)| a.total_cmp(b)).map(|(_, value)| value);
    let any = |start: &str| list.iter().any(|c| c.base.starts_with(start));
    // The first colour of a gradient is that of the whole, unless there is one below it or the text is cut out of it. One
    // that ends in nothing is a shade over something else.
    let is_gradient = (any("bg-gradient-to-") || any("bg-linear-")) && !any("bg-clip-text");
    let is_shade = any("to-transparent");
    let mut out: Vec<Paint> = Vec::new();
    for class in &list {
        let (hover, dark) = match class.variants.as_slice() {
            [] => (false, false),
            ["hover"] => (true, false),
            ["dark"] => (false, true),
            ["dark", "hover"] | ["hover", "dark"] => (true, true),
            // Trueline's buttons are higher for a finger by themselves, so the other height counts. A dialog with `sm:rounded-lg` fills
            // the screen of a phone.
            [_] if is_usual_on_wide(class, own) && (class.base.starts_with("h-") || class.base.starts_with("rounded")) => (false, false),
            [_] if width(class, own) > 0.0 => {
                out.extend(size_of(class).map(|value| sized(Slot::Wide, value)));
                continue;
            }
            _ => continue,
        };
        let is_size = |(prefix, _): &(&str, _)| *prefix == "text" && !hover && !dark;
        if let Some(both) = class.arbitrary().filter(is_size).and_then(|(_, value)| ends(&value, own)) {
            out.extend(both);
            continue;
        }
        if narrow.is_some() && class.variants.is_empty() && let Some(value) = size_of(class) {
            out.push(sized(Slot::Wide, value));
            continue;
        }
        let is_start = class.base.starts_with("from-");
        let is_below = |p: &Paint| (p.slot, p.hover, p.dark) == (Slot::Background, hover, dark);
        if is_start && (!is_gradient || out.iter().any(is_below)) {
            continue;
        }
        if let Some((slot, value)) = shape(class, own).or_else(|| hue(class, own)) {
            out.push(Paint { slot, hover, dark, value: value.filter(|_| !(is_start && is_shade)) });
        }
    }
    out.extend(narrow.map(|value| sized(Slot::Size, value)));
    out
}

/// The fonts in `600 15px / 1.5 var(--sans)`: what comes after the size, and after the height of a line when it is there.
fn family(font: &str) -> Option<&str> {
    let is_size = |word: &str| word.starts_with(|c: char| c.is_ascii_digit() || c == '.') && word.contains(|c: char| c.is_alphabetic() || c == '%');
    let size = font.split_whitespace().find(|word| is_size(word)).filter(|word| !word.contains([',', ')']))?;
    let rest = &font[font.find(size)? + size.len()..];
    let rest = rest.trim_start();
    let line = rest.strip_prefix('/').or(size.ends_with('/').then_some(rest)).map(str::trim_start);
    let family = line.map_or(rest, |line| line.split_once(' ').map_or("", |(_, family)| family)).trim();
    (!family.is_empty()).then_some(family)
}

/// What one line of a stylesheet paints.
pub fn painted(selector: &str, name: &str, value: &str, own: &Names) -> Option<(Slot, Option<String>)> {
    Some(match name {
        "background" | "background-color" => (Slot::Background, color(value, own).or_else(|| gradient(value, own))),
        "background-image" => (Slot::Background, Some(gradient(value, own)?)),
        "color" => (Slot::Text, color(value, own)),
        "border" | "border-color" => (Slot::Border, color(value, own)),
        "outline" | "outline-color" => (Slot::Outline, color(value, own)),
        // In a list of several fonts the first one counts, and that is not the variable.
        "font-family" if value.starts_with("var(") => (Slot::Font, variable(value, own)),
        // Titles that ask for the font around them have none of their own.
        "font-family" if TITLES.contains(&selector) && value == INHERIT => (Slot::Font, None),
        "font-family" if selector == TITLE || WHOLE.contains(&selector) || TITLES.contains(&selector) => (Slot::Font, Some(value.into())),
        "font" => return painted(selector, "font-family", family(value)?, own),
        "font-size" => (Slot::Size, own.size(value)),
        "line-height" => (Slot::Line, Some(value.into())),
        "text-transform" => (Slot::Capitals, (value == "uppercase").then(|| value.into())),
        "letter-spacing" => (Slot::Spacing, spacing(value, own)),
        "font-weight" => (Slot::Weight, Some(value.into())),
        "border-radius" => (Slot::Corner, corner(value, own)),
        "height" | "min-height" => (Slot::Height, Some(own.size(value)?)),
        "padding" => (Slot::Room, Some(own.size(value)?)),
        "box-shadow" if value == "none" => (Slot::Shadow, Some(NONE.into())),
        "box-shadow" => {
            let class = variable(value, own).map(|name| name[2..].to_string()).filter(|class| has_shadow(class, own));
            (Slot::Shadow, Some(class.unwrap_or_else(|| MIXED.into())))
        }
        _ => return None,
    })
}

/// The names of a small theme, for tests.
#[cfg(test)]
pub fn with<T>(css: &str, test: impl Fn(&Names) -> T) -> T {
    let theme = Theme::read(&[crate::adopt::TAILWIND, css]);
    let modes = theme.modes(|_| true);
    let short = |name: &String| name.trim_start_matches("--color-").trim_start_matches("--").to_string();
    let variables = theme.utilities.keys().map(|name| (short(name), name.clone())).chain([("rounded".to_string(), rounded(&theme))]).collect();
    let plain = |css: &str| theme.expand(&modes[0], css);
    let page = crate::app::styles::rem(&[crate::app::styles::Sheet::new("app.css", css, crate::app::styles::Origin::App)]).map_or(16.0, |(_, pixels)| pixels);
    test(&Names { variables, page, widths: widths(theme.cascade.theme.keys(), &plain), plain: &plain })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_that_a_token_can_hold() {
        let css = ":root { --r: 0.625rem; --round: 999px; --soft: 0.5em; --none: 0; }";
        let corner = |value: &str| with(css, |own| corner(value, own));
        for (value, want) in [
            ("10px", "10px"), ("var(--r)", "--r"), ("calc(var(--r) - 2px)", "0.5rem"), ("0", "0px"), ("var(--none)", "0px"),
            ("999px", PILL), ("var(--round)", PILL), ("100%", PILL), ("calc(infinity * 1px)", PILL),
        ] {
            assert_eq!(corner(value).as_deref(), Some(want), "{value}");
        }
        for value in ["0.5em", "var(--soft)", "50%", "1vw", "8px 8px 0 0", "var(--gone)", "inherit"] {
            assert_eq!(corner(value), None, "{value}");
        }
    }

    #[test]
    fn the_first_colour_of_a_gradient() {
        let first = |value: &str| with("", |own| gradient(value, own));
        assert_eq!(first("linear-gradient(135deg, #7C3AED, #2563eb)").as_deref(), Some("#7c3aed"));
        assert_eq!(first("linear-gradient(to right, rgb(124 58 237) 10%, white 80%)").as_deref(), Some("#7c3aed"));
        assert_eq!(first("linear-gradient(var(--plum), var(--fern))").as_deref(), Some("--plum"));
        assert_eq!(first("linear-gradient(#000, transparent), url(a.jpg)"), None, "a shade over a picture");
        assert_eq!(first("url(a.png)"), None);
    }

    #[test]
    fn the_font_in_a_line_with_more() {
        for (font, want) in [
            ("600 15px / 1 var(--sans)", Some("var(--sans)")), ("18px/145% var(--sans)", Some("var(--sans)")), ("1rem/ 1.5 Inter", Some("Inter")),
            ("italic 1.5em \"Crimson Pro\", serif", Some("\"Crimson Pro\", serif")), ("inherit", None), ("16px/1.5", None), ("clamp(1rem, 2vw, 2rem) Inter", None),
        ] {
            assert_eq!(family(font), want, "{font}");
        }
    }
}
