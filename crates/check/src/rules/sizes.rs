//! Sizes that are not on the scale, and text that is hard to read.

use super::colors::{passes_on, raw_color};
use super::{Report, negate, rewrite};
use crate::class::{self, Class, classes, is_size_prefix, is_spacing_prefix};
use crate::finding::{By, Fix, Level};
use crate::source::{Element, Text};
use trueline_tokens::Color;

/// A length in pixels, for absolute units only. Percentages and viewport units describe layout.
pub(super) fn absolute(value: &str) -> Option<(f64, &'static str)> {
    for (unit, scale) in [("rem", 16.0), ("em", 16.0), ("px", 1.0), ("pt", 4.0 / 3.0)] {
        if let Some(n) = value.strip_suffix(unit) {
            return n.trim().parse::<f64>().ok().map(|n| (n * scale, unit));
        }
    }
    None
}

/// The same for `calc()` with two parts, as in `calc(0.625rem - 2px)`.
pub(super) fn pixels(value: &str) -> Option<f64> {
    let Some(sum) = value.strip_prefix("calc(").and_then(|v| v.strip_suffix(')')) else { return Some(absolute(value)?.0) };
    let (a, rest) = sum.trim().split_once(' ')?;
    let (sign, b) = rest.trim().split_once(' ')?;
    let (a, b) = (absolute(a)?.0, b.trim());
    match sign {
        "+" => Some(a + absolute(b)?.0),
        "-" => Some(a - absolute(b)?.0),
        "*" => Some(a * b.parse::<f64>().ok()?),
        "/" => Some(a / b.parse::<f64>().ok()?),
        _ => None,
    }
}

/// Words behind `text-` that are no colour.
pub(super) const SIZES: [&str; 14] = ["xs", "sm", "base", "lg", "xl", "left", "center", "right", "justify", "start", "end", "balance", "pretty", "nowrap"];

pub(super) fn scale_step(px: f64, tailwind: u32) -> Option<String> {
    if px == 1.0 {
        return Some("px".into());
    }
    let step = px / 4.0;
    let on_scale = if tailwind >= 4 {
        (step * 2.0).fract() == 0.0
    } else {
        [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 20.0,
         24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0, 52.0, 56.0, 60.0, 64.0, 72.0, 80.0, 96.0].contains(&step)
    };
    (on_scale && step >= 0.0).then(|| format!("{step}"))
}

const TEXT_SIZES: [(&str, f64); 13] = [
    ("xs", 12.0), ("sm", 14.0), ("base", 16.0), ("lg", 18.0), ("xl", 20.0), ("2xl", 24.0), ("3xl", 30.0),
    ("4xl", 36.0), ("5xl", 48.0), ("6xl", 60.0), ("7xl", 72.0), ("8xl", 96.0), ("9xl", 128.0),
];

/// Text styles for something that stands above other things.
pub(super) fn is_for_titles(style: &str) -> bool {
    style.split('-').any(|word| matches!(word, "heading" | "title" | "display"))
}

/// A heading, or a component or part of one that is called a title.
pub(super) fn is_title(e: &Element) -> bool {
    let is_named = |name: &str| ["title", "heading"].iter().any(|word| name.to_ascii_lowercase().ends_with(word));
    matches!(e.name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "legend") || is_named(&e.name) || e.text("data-slot").is_some_and(is_named)
}

/// The weight of `font-medium` as Tailwind has it.
fn usual_weight(class: &str) -> Option<f64> {
    const WEIGHTS: [&str; 9] = ["thin", "extralight", "light", "normal", "medium", "semibold", "bold", "extrabold", "black"];
    let name = class.strip_prefix("font-")?;
    WEIGHTS.iter().position(|w| *w == name).map(|i| (i as f64 + 1.0) * 100.0)
}

/// The size of `text-sm` as Tailwind has it.
pub(super) fn usual_size(class: &str) -> Option<f64> {
    TEXT_SIZES.iter().find(|(name, _)| class.strip_prefix("text-") == Some(*name)).map(|(_, px)| *px)
}

/// Tailwind 3 has these from `sm` to `3xl`, with other sizes for the smallest ones.
pub(super) const RADIUS: [(&str, f64); 8] =
    [("xs", 2.0), ("sm", 4.0), ("md", 6.0), ("lg", 8.0), ("xl", 12.0), ("2xl", 16.0), ("3xl", 24.0), ("4xl", 32.0)];

pub(super) const TRACKING: [(&str, f64); 6] =
    [("tighter", -0.05), ("tight", -0.025), ("normal", 0.0), ("wide", 0.025), ("wider", 0.05), ("widest", 0.1)];

pub(super) fn size_name(prefix: &str, px: f64, unit: &str) -> Option<String> {
    let same = |v: f64, w: f64| (v - w).abs() < 1e-6;
    match prefix {
        "text" => TEXT_SIZES.iter().find(|(_, v)| same(*v, px)).map(|(n, _)| format!("text-{n}")),
        "tracking" if unit == "em" => {
            TRACKING.iter().find(|(_, v)| same(*v * 16.0, px)).map(|(n, _)| format!("tracking-{n}"))
        }
        _ => None,
    }
}

impl Report<'_> {
    pub(super) fn arbitrary(&mut self, c: &Class<'_>, at: usize) {
        let Some((prefix, value)) = c.arbitrary() else { return };
        let value = value.as_ref();
        self.variable_uses(value, at);

        if let Some(var) = passes_on(value) {
            if class::COLOR_PREFIXES.contains(&prefix) && self.context.variables.contains(var) {
                let class_of = |name: &str| self.context.class_of(prefix, name);
                // Two names can have one colour. The one that is written here comes first, and then those that point at it. Its class
                // reads the variable, and with `inline` it has the value instead. Then it stays behind where something changes the variable.
                let own = self.context.theme.cascade.theme.get(var);
                let own = own.and_then(|entry| Some((value == format!("var({var})") && !entry.inline && !entry.is_reference, class_of(var)?)));
                let aliases = self.context.theme.utilities.iter().filter(|(_, v)| passes_on(v) == Some(var));
                let aliases = aliases.filter_map(|(k, v)| Some((*v == value && self.context.follows(k, var), class_of(k)?)));
                let alias = own.into_iter().chain(aliases).min_by_key(|(same, _)| !same);
                // A variable that the code sets itself has no class, or one that is called after something else.
                if self.context.set_apart.contains(var) {
                    return;
                }
                // `shadow-[var(--x)]` is the whole shadow in Tailwind 4, and `shadow-x` only its colour.
                let is_shadow = prefix.ends_with("shadow") && !c.base.contains("color:") && (prefix != "shadow" || self.context.tailwind >= 4);
                let fix = match alias {
                    Some((true, class)) if !is_shadow => Fix::replace(By::Trueline, rewrite(c, &class)),
                    // `var(--primary)` shows nothing where the variable holds three numbers, and its class does. Or a part of
                    // the page has another value for the variable.
                    Some((_, class)) => Fix::replace(By::Agent, rewrite(c, &class)),
                    None => Fix::by(By::Agent),
                };
                self.add("token-syntax", Level::Warn, at, c.full, "This is already a token. Give it a class name so it reads like the others.").fix = fix;
            }
            return;
        }
        // Of a colour in a mask only the opacity counts.
        if value.starts_with("url(") || prefix == "mask" || prefix.starts_with("mask-") {
            return;
        }
        if let Some(color) = raw_color(value) {
            let own = Color::parse_css(&color.replace('_', " ")).filter(|_| color == value && class::COLOR_PREFIXES.contains(&prefix) && c.modifier.is_none());
            let own = own.and_then(|color| Some((self.shade(&color, None, c).filter(|(own, far)| *far == 0.0 && self.context.has_class_for(prefix, own))?.0, color)));
            let hint = own.as_ref().map_or("Use a colour token.".to_string(), |(own, color)| format!("{}.", self.same_color(own, color, c)));
            let own = own.map(|(own, _)| own);
            let fix = own.map_or_else(|| Fix::by(By::Agent), |own| Fix::replace(By::Agent, rewrite(c, &format!("{prefix}-{own}"))));
            self.add("raw-color", Level::Block, at, c.full, format!("`{color}` bypasses the theme. {hint}")).fix = fix;
            return;
        }
        if !is_size_prefix(prefix) {
            return;
        }
        if prefix == "leading" && value.parse::<f64>().is_ok() {
            self.add("raw-size", Level::Block, at, c.full, "Line height outside the type scale.").fix = Fix::by(By::Agent);
            return;
        }
        let Some((px, unit)) = absolute(value) else { return };
        if px == 0.0 {
            return;
        }
        // `mt-[-1rem]` is `-mt-4`. Letter spacing has names of its own below zero.
        let size = if prefix == "tracking" { px } else { px.abs() };
        let is_turned = size != px;
        let exists = !is_turned || class::can_be_negative(prefix);
        let space = is_spacing_prefix(prefix).then(|| self.sizes.entry(prefix.to_string()).or_insert_with(|| self.context.sizes(prefix)));
        let space = space.and_then(|sizes| self.context.space_class(prefix, size, sizes));
        let is_known_space = space.as_ref().is_none_or(|(_, is_certain)| is_certain.is_some());
        let is_same_space = space.as_ref().is_some_and(|(_, is_certain)| *is_certain == Some(true));
        // Tailwind 4 has every whole number of pixels for a line, as in `ring-3`.
        let is_line = self.context.tailwind >= 4 && unit == "px" && px.fract() == 0.0 && class::is_line_prefix(prefix);
        let name = match prefix {
            "text" => self.context.text_class(px),
            _ if is_line => Some(format!("{prefix}-{size}")),
            _ => space.map(|(name, _)| name).or_else(|| size_name(prefix, size, unit).filter(|n| self.context.has(n))),
        };
        let closest = self.context.closest(prefix, px);
        let is_same = |size: f64| (size - px).abs() < 1e-6;
        let name = closest.iter().find(|(_, size)| is_same(*size)).map(|(n, _)| n.clone()).or(name).filter(|_| exists);
        // A size in `em` follows the text around it.
        let is_exact = |n: &&str| match prefix {
            "tracking" => true,
            "text" => unit != "em" && self.context.is_text_size(n, px),
            _ => unit != "em" && is_known_space,
        };
        let minus = if is_turned != c.full.contains(&format!("-{}", c.base)) { "-" } else { "" };
        let same = name.as_deref().filter(is_exact).map(|n| format!("`{value}` has a name on the scale: `{minus}{n}`."));
        let other = name.as_deref().filter(|_| prefix == "text" && unit != "em").map_or(String::new(), |style| self.context.other_size(style, px));
        // Before 3.4 these had no steps from the spacing scale.
        let recent = self.context.tailwind < 4 && matches!(prefix, "min-w" | "min-h" | "max-w" | "size");
        let is_free = |class: &str| !self.context.is_own_class(class);
        let fix = match name.map(|n| if is_turned { negate(c, &n) } else { rewrite(c, &n) }) {
            // Text sizes also carry a line height, and px does not follow the user's font size.
            Some(n) if unit == "rem" && px.abs() != 1.0 && is_same_space && !recent && is_free(class::parse(&n, 0).base) => Fix::replace(By::Trueline, n),
            Some(n) => Fix::replace(By::Agent, n),
            None => Fix::by(By::Agent),
        };
        let hint = closest.filter(|_| fix.as_ref().is_none_or(|f| f.replace.is_none())).map_or(String::new(), |(name, size)| {
            let size = if unit == "em" { format!("{}em", (size / 16.0 * 1000.0).round() / 1000.0) } else { format!("{size}px") };
            format!(" The closest is `{name}` with {size}.")
        });
        let message = same.unwrap_or_else(|| format!("`{value}` is not on the scale. Use a size token.{hint}{other}"));
        self.add("raw-size", Level::Block, at, c.full, message).fix = fix;
        if prefix == "text" && px < 12.0 {
            self.add("small-text", Level::Warn, at, c.full, format!("Text at {px:.0} px is hard to read for many people. WCAG sets no minimum."));
        }
    }

    /// Tailwind's own sizes, in a project that has text styles for that.
    pub(super) fn text_size(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let is_own = |c: &Class<'_>| self.context.theme.defines(&format!("--{}", c.base));
        if is_own(c) {
            return;
        }
        let why = "Tailwind's own size, which stays the same when the type of this project changes. Use a text style. It sets weight and line height too.";
        // `text-4xl sm:text-6xl` is one style that grows with the screen, when the project has that.
        let on_width = |c: &Class<'_>| matches!(c.variants.as_slice(), [one] if self.context.is_width(one));
        let sizes = classes(&text.text).filter(|other| (other.variants.is_empty() || on_width(other)) && !is_own(other)).filter_map(|other| Some((usual_size(other.base)?, other)));
        let (wide, phone): (Vec<_>, Vec<_>) = sizes.partition(|(_, other)| !other.variants.is_empty());
        let largest = wide.iter().map(|(px, _)| *px).fold(0.0, f64::max);
        let across = phone.last().filter(|(px, _)| *px < largest).and_then(|(px, first)| Some((first.start, *px, self.context.style_across(*px, largest)?)));
        if let Some((first, px, style)) = across.filter(|_| c.variants.is_empty() || on_width(c)) {
            if first == c.start {
                let others: Vec<String> = wide.iter().map(|(_, other)| format!("`{}`", other.full)).collect();
                let all = format!("{why} `{style}` goes from {px}px to {largest}px here, so {} can go too.", others.join(" and "));
                self.add("text-size", Level::Warn, at, c.full, all).fix = Fix::replace(By::Agent, rewrite(c, &style));
            }
            return;
        }
        let weight = classes(&text.text).filter(|other| other.variants == c.variants).find_map(|other| usual_weight(other.base));
        let is_title = text.element.is_some_and(|i| is_title(&self.facts.elements[i]));
        let exact = weight.and_then(|w| self.context.style_with(c.base, w, is_title));
        if let Some(style) = exact.or_else(|| self.context.text_style(c.base).map(str::to_string)) {
            let other = usual_size(c.base).map_or(String::new(), |now| self.context.other_size(&style, now));
            self.add("text-size", Level::Warn, at, c.full, format!("{why}{other}")).fix = Fix::replace(By::Agent, rewrite(c, &style));
        }
    }

    /// Thin letters. Light ones are fine when they are large.
    pub(super) fn thin_text(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let Some(weight) = usual_weight(c.base).filter(|w| *w < 400.0) else { return };
        let is_light = weight >= 300.0;
        let is_large = || {
            let words: Vec<Class<'_>> = classes(&text.text).collect();
            self.context.is_large(&words) || text.element.is_some_and(|i| is_title(&self.facts.elements[i]))
        };
        if is_light && is_large() {
            return;
        }
        let limit = if is_light { " under 24 px" } else { "" };
        let message = format!("Letters this thin{limit} are hard to read for many people. Use weight 400 or more.");
        self.add("thin-text", Level::Warn, at, c.full, message).fix = Fix::by(By::Person);
    }
}
