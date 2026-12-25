//! Colours that are written out, or taken from the palette of Tailwind, and contrast.

use super::elements::{is_button_like, is_field};
use super::palette::{distance, is_palette, palette_of};
use super::sizes::absolute;
use super::{Draft, Report, is_dark, rewrite, unseen_note};
use crate::class::{Class, classes};
use crate::finding::{By, Fix, Level};
use crate::source::{Content, Element, Place, Text};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::css::{self, Mode};
use trueline_tokens::{Color, contrast, shadcn};

/// A strong colour with a name, in every mode, and the hue of Tailwind that it is closest to.
pub(super) struct Shade {
    pub(super) name: String,
    pub(super) hue: &'static str,
    pub(super) colors: Vec<Option<Color>>,
}

/// First literal colour in a CSS value, or `None` when it only uses variables.
pub fn raw_color(value: &str) -> Option<String> {
    let value = &*css::without_strings(value);
    let bytes = value.as_bytes();
    // `var(--x, #fff)` only falls back to the literal, and `url(#id)` is a reference.
    let excused = |i: usize| {
        let before = &value[..i];
        before.ends_with("url(") || before.rfind("var(").is_some_and(|v| !before[v..].contains(')'))
    };
    let joined = |i: usize| i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || matches!(bytes[i - 1], b'/' | b'&' | b'-'));
    for (i, _) in value.match_indices('#') {
        let len = bytes[i + 1..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
        let continues = bytes.get(i + 1 + len).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-');
        if matches!(len, 3 | 4 | 6 | 8) && !continues && !joined(i) && !excused(i) {
            return Some(value[i..i + 1 + len].to_string());
        }
    }
    for f in ["rgba(", "rgb(", "hsla(", "hsl(", "oklch(", "oklab(", "hwb(", "lab(", "lch("] {
        for (i, _) in value.match_indices(f) {
            let end = value[i..].find(')').map_or(value.len(), |e| i + e + 1);
            let literal = value[i + f.len()..end].starts_with(|c: char| c.is_ascii_digit() || c == '.');
            if literal && !joined(i) && !excused(i) {
                return Some(value[i..end].to_string());
            }
        }
    }
    None
}

/// The variable in `var(--primary)` and in `hsl(var(--primary))`, which is how a theme for Tailwind 3 uses three numbers.
pub(super) fn passes_on(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("hsl(").and_then(|v| v.strip_suffix(')')).unwrap_or(value);
    let var = inner.strip_prefix("var(")?.strip_suffix(')')?;
    (var.starts_with("--") && !var.contains([',', '('])).then_some(var)
}

/// Whether text in this shade is for a tint. A light one in light mode is for the filled colour.
fn is_on_tint(shade: u32, dark: bool) -> bool {
    shade > 200 || dark
}

/// Whether a background is a tint of a status. The text on it tells, because the two have to go together. Without that, it is how
/// light the background is and how much of the page shows through.
fn is_tint(text: &Text, role: &str, shade: u32, c: &Class<'_>) -> bool {
    let dark = c.has_variant(|v| v == "dark");
    let by_text = classes(&text.text).filter(|t| t.variants == c.variants).find_map(|t| match t.color_name()? {
        ("text", "white") => (!dark).then_some(false),
        ("text", name) => {
            let (hue, shade) = name.rsplit_once('-')?;
            (status_role(hue) == Some(role)).then(|| is_on_tint(shade.parse().unwrap_or(500), dark))
        }
        _ => None,
    });
    let faint = c.opacity().is_some_and(|o| o <= 0.2 || o <= 0.5 && shade <= 400);
    by_text.unwrap_or(faint || shade <= 200 || shade >= 900 && dark)
}

/// What a status is called in a design of Trueline, by how a class uses it: as text, as a tint, around it, or filled.
fn status_name(role: &str, prefix: &str, shade: u32, is_tint: bool, c: &Class<'_>) -> String {
    match prefix {
        "text" if !is_on_tint(shade, c.has_variant(|v| v == "dark")) => format!("{role}-foreground"),
        "text" => format!("{role}-subtle-foreground"),
        "bg" if is_tint => format!("{role}-subtle"),
        p if p.starts_with("border") || p == "divide" => format!("{role}-border"),
        _ => role.to_string(),
    }
}

fn status_role(hue: &str) -> Option<&'static str> {
    Some(match hue {
        "emerald" | "green" | "lime" | "teal" => "success",
        "amber" | "yellow" | "orange" => "warning",
        "red" | "rose" => "destructive",
        "blue" | "sky" | "cyan" | "indigo" => "info",
        _ => return None,
    })
}

fn neutral_name(prefix: &str, shade: u32) -> Option<&'static str> {
    match prefix {
        "text" if shade >= 600 => Some("foreground"),
        "text" if shade >= 400 => Some("muted-foreground"),
        "bg" if shade <= 100 => Some("muted"),
        p if p.starts_with("border") || p == "divide" => (shade <= 300).then_some("border"),
        _ => None,
    }
}

impl Report<'_> {
    /// The name that this theme has for a status, and the word for it in a sentence.
    fn status(&self, role: &'static str, text: &Text, prefix: &str, shade: u32, c: &Class<'_>) -> (&'static str, String) {
        // In a design of Trueline `destructive` is a button, and `danger` tells how something went.
        let own = if role == "destructive" { "danger" } else { role };
        let is_tint = prefix == "bg" && is_tint(text, role, shade, c);
        let here = |name: String| self.context.name_here(&name);
        if !self.has_utility(&here(format!("{own}-subtle-foreground"))) {
            let tint = if is_tint { "/10" } else { "" };
            return (role, format!("{role}{tint}"));
        }
        let in_button = text.element.is_some_and(|i| is_button_like(&self.facts.elements[i]));
        if own != role && in_button && prefix == "bg" && !is_tint {
            let on = if c.has_variant(|v| v.ends_with("hover")) { "-hover" } else { "" };
            return (role, here(format!("{role}{on}")));
        }
        (own, here(status_name(own, prefix, shade, is_tint, c)))
    }

    /// What the app calls the colour that is closest to this one, of those with the same hue, and how far away that is.
    pub(super) fn shade(&mut self, color: &Color, hue: Option<&str>, c: &Class<'_>) -> Option<(String, f64)> {
        let context = self.context;
        let dark = c.has_variant(|v| v == "dark");
        let mode = context.modes.iter().position(|m| is_dark(m) == dark).unwrap_or(0);
        let shades = self.shades.get_or_insert_with(|| context.shades()).iter().filter(|s| hue.is_none_or(|hue| s.hue == hue));
        let far = |s: &Shade| s.colors.get(mode).copied().flatten().map(|own| if own.hex() == color.hex() { 0.0 } else { distance(&own, color) });
        shades.filter_map(|s| Some((s.name.clone(), far(s)?))).min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    /// `primary` has this colour, and in which themes when it is not the same in all of them.
    pub(super) fn same_color(&mut self, own: &str, color: &Color, c: &Class<'_>) -> String {
        let context = self.context;
        let is_only_dark = c.has_variant(|v| v == "dark");
        let shades = self.shades.get_or_insert_with(|| context.shades());
        let colors = shades.iter().find(|s| s.name == own).map_or(&[][..], |s| &s.colors);
        let themes = context.modes.iter().zip(colors).filter(|(m, _)| !m.is_setting() && !context.unseen.contains(&m.name) && (!is_only_dark || is_dark(m)));
        let (same, other): (Vec<_>, Vec<_>) = themes.partition(|(_, own)| own.is_some_and(|own| own.hex() == color.hex()));
        match same.first() {
            Some((mode, _)) if !other.is_empty() => format!("`{own}` has the same colour in {} mode", mode.name),
            _ => format!("`{own}` has the same colour here"),
        }
    }

    /// `bg-orange-500` in an app that is orange itself is hardly a warning. What to say about it, and the name to use.
    fn own_shade(&mut self, text: &Text, c: &Class<'_>, prefix: &str, name: &str) -> Option<(String, Option<String>)> {
        let hue = name.split('-').next()?;
        let palette = palette_of(self.context.tailwind);
        let (own, far) = self.shade(palette.get(name)?, Some(hue), c).filter(|(own, _)| self.context.has_class_for(prefix, own))?;
        if far == 0.0 && c.modifier.is_none() {
            let is_faint = prefix == "text" && !self.context.is_text_color(&own, c);
            let more = if is_faint { ", but as text it is too faint on the page. Add a colour to the theme for text" } else { "" };
            return Some((format!("{}{more}.", self.same_color(&own, palette.get(name)?, c)), (!is_faint).then_some(own)));
        }
        // Under the pointer the main button has a colour of its own.
        let state = c.variants.iter().find_map(|v| match *v { "hover" => Some("hover"), "active" => Some("pressed"), _ => None });
        if let Some(state) = state {
            let is_rest = |other: &Class<'_>| other.variants.iter().eq(c.variants.iter().filter(|v| !matches!(**v, "hover" | "active")));
            let at_rest: Vec<&Color> = classes(&text.text).filter(is_rest).filter_map(|other| other.color_name().filter(|(p, _)| *p == prefix).and_then(|(_, name)| palette.get(name))).collect();
            let rest = at_rest.into_iter().find_map(|color| self.shade(color, None, c).filter(|(_, far)| *far == 0.0));
            if let Some((rest, then)) = rest.map(|(rest, _)| (rest.clone(), format!("{rest}-{state}"))).filter(|(_, then)| self.context.has_color(then)) {
                return Some((format!("`{then}` goes with `{rest}` here."), Some(then)));
            }
        }
        let near = if far < 0.07 { format!(", and `{own}` is the closest.") } else { format!(", `{own}`. Add a colour to the theme for another shade of it.") };
        Some((format!("This app has its own {hue}{near}"), None))
    }

    pub(super) fn palette(&mut self, text: &Text, c: &Class<'_>, at: usize) {
        let Some((prefix, name)) = c.color_name() else { return };
        if matches!(name, "white" | "black") {
            // Shadows and overlays are black in every theme.
            if matches!(prefix, "bg" | "text" | "border") && c.modifier.is_none() && !c.has_variant(|v| v == "dark") {
                self.add("palette-class", Level::Warn, at, c.full, "Stays the same in every theme. Use a surface or text token.");
            }
            return;
        }
        if !is_palette(name) {
            return;
        }
        let (hue, shade) = name.rsplit_once('-').expect("palette names have a shade");
        let shade: u32 = shade.parse().unwrap_or(500);
        let status = status_role(hue).map(|role| self.status(role, text, prefix, shade, c));
        let exists = |t: &str| self.has_utility(t.trim_end_matches("/10"));
        let mut message = match &status {
            Some((role, t)) if !exists(t) => format!("Raw palette colour. If it means {role}, add a `{role}` token and use it. The theme has none yet."),
            Some((role, _)) => format!("Raw palette colour. Use the `{role}` token if that is what it means."),
            None => "Raw palette colour. Use a theme colour.".to_string(),
        };
        let neutral = || neutral_name(prefix, shade).map(|usual| self.context.name_here(if self.context.is_muted(prefix, name, c) { "muted-foreground" } else { usual }));
        let known = status.as_ref().filter(|(_, t)| exists(t)).map(|(role, _)| *role);
        let mut target = status.clone().map(|(_, t)| t).or_else(neutral).filter(|t| exists(t));
        if let Some((words, own)) = status.as_ref().and_then(|_| self.own_shade(text, c, prefix, name)) {
            let role = known.map(|role| format!(" Use the `{role}` token only if that is what it means.")).unwrap_or_default();
            let replace = own.map(|t| rewrite(c, &format!("{prefix}-{t}")));
            self.add("palette-class", Level::Block, at, c.full, format!("Raw palette colour. {words}{role}")).fix = Some(Fix { by: By::Agent, replace, options: Vec::new() });
            return;
        }
        // Text on a filled colour is not on the page, so nobody knows yet whether it can be read there.
        if let Some(t) = target.take_if(|t| prefix == "text" && !t.ends_with("-foreground") && !self.context.is_text_color(t, c)) {
            message = format!("Raw palette colour. `{t}` has this meaning, but as text it is too faint on the page. Add a colour to the theme for text with this meaning.");
        }
        let variants: String = c.variants.iter().map(|v| format!("{v}:")).collect();
        let replace = target.map(|t| format!("{variants}{prefix}-{t}"));
        let fix = Fix { by: By::Agent, replace, options: Vec::new() };
        self.add("palette-class", Level::Block, at, c.full, message).fix = Some(fix);
    }

    /// Text and background set in the same class list, measured in every theme.
    pub(super) fn class_contrast(&mut self, text: &Text) {
        if text.open_start || text.open_end {
            return;
        }
        let words: Vec<Class<'_>> = classes(&text.text).collect();
        if words.iter().any(|c| c.base.starts_with("bg-gradient") || c.base.starts_with("bg-linear") || c.base == "bg-clip-text" || c.base == "text-transparent") {
            return;
        }
        let context = self.context;
        let element = text.element.map(|i| &self.facts.elements[i]);
        // An element without content shows no text, for example a coloured dot.
        if element.is_some_and(|e| e.content == Content::Empty && e.is_native() && !is_field(e)) || text.element.is_some_and(|i| self.is_always_off(i)) {
            return;
        }
        let icon_only = element.is_some_and(|e| matches!(e.content, Content::Icon | Content::Graphic));
        // The last colour class wins. `None` inside means it is set to something unreadable.
        let plain = |prefix: &str, dark: bool, mode: &Mode| {
            words.iter().rev().find_map(|c| {
                let right_mode = if dark { c.variants == ["dark"] } else { c.variants.is_empty() };
                if !right_mode {
                    return None;
                }
                if let Some((p, value)) = c.arbitrary().filter(|(p, _)| *p == prefix) {
                    // `text-[13px]` is a size, not a colour.
                    let sized = p == "text" && (absolute(&value).is_some() || value.starts_with("clamp(") || value.starts_with("length:"));
                    // A variable that the code sets itself has another colour there than in the theme.
                    let color = match passes_on(&value) {
                        Some(var) => (!context.set_apart.contains(var)).then(|| context.theme.color(mode, &value)).flatten(),
                        None => context.theme.color(mode, &value.replace('_', " ")),
                    };
                    return (!sized).then_some((c, color));
                }
                let (p, name) = c.color_name().filter(|(p, _)| *p == prefix)?;
                // One that only this kind of class has can be unreadable, and then the class still wins.
                let color = context.shown(mode, p, name);
                (color.is_some() || context.special(p, name).is_some()).then_some((c, color))
            })
        };
        let min = if icon_only || context.is_large(&words) { 3.0 } else { 4.5 };
        let mut worst: Vec<(bool, Draft)> = Vec::new();
        // A pair is reported once: the worst that people see, and when they see none, the worst of the others.
        let (unseen, seen): (Vec<&Mode>, Vec<&Mode>) = context.modes.iter().partition(|m| context.unseen.contains(&m.name));
        for mode in seen.into_iter().chain(unseen) {
            let dark = is_dark(mode);
            let pick = |p: &str| dark.then(|| plain(p, true, mode)).flatten().or_else(|| plain(p, false, mode));
            let (Some((fg, Some(mut f))), Some((bg, Some(mut b)))) = (pick("text"), pick("bg")) else { continue };
            let name = |c: &Class<'_>| c.color_name().map_or(String::new(), |(_, n)| n.to_string());
            let plain = fg.modifier.is_none() && bg.modifier.is_none();
            let at_tokens = || context.design.as_ref().is_some_and(|d| d.is_measured(self.file, &name(fg), &name(bg), min));
            if plain && (shadcn::is_known_pair(&name(fg), &name(bg)) || at_tokens()) {
                continue;
            }
            let (Some(fa), Some(ba)) = (fg.opacity(), bg.opacity()) else { continue };
            f.alpha *= fa;
            b.alpha *= ba;
            // What lies under a transparent background is unknown, so it has to fail on everything.
            let page = context.page(mode).unwrap_or(Color::WHITE);
            let below = if b.alpha < 1.0 { vec![page, Color::WHITE, Color::BLACK] } else { vec![page] };
            let best = below.iter().map(|under| contrast::ratio_on(&f, &b, under)).fold(0.0, f64::max);
            let hidden = context.unseen.contains(&mode.name);
            let found = format!("{} on {}", fg.full, bg.full);
            let known = worst.iter().position(|(_, d)| d.found == found);
            if best >= min || known.is_some_and(|i| worst[i].0 != hidden || worst[i].1.ratio <= Some(best)) {
                continue;
            }
            let options = if b.alpha >= 1.0 { contrast::options(&f, &b, &page, min) } else { Vec::new() };
            let what = if icon_only { "Icon" } else { "Text" };
            // Outside a control an icon is often decoration, which has no minimum.
            let certain = !hidden && (!icon_only || element.is_some_and(is_button_like));
            let note = if hidden { unseen_note(if mode.is_dark() { "dark" } else { "light" }) } else { String::new() };
            let draft = Draft {
                rule: if icon_only { "contrast-ui" } else { "contrast-text" },
                level: if certain { Level::Block } else { Level::Warn },
                start: text.start + fg.start,
                found,
                message: format!("{what} contrast is {:.2}:1 in {} mode and needs {min}:1.{note}", (best * 100.0).floor() / 100.0, mode.name),
                wcag: Some(if icon_only { "1.4.11 AA" } else { "1.4.3 AA" }),
                fix: Some(Fix { by: By::Agent, replace: None, options }),
                ratio: Some(best),
            };
            match known {
                Some(i) => worst[i].1 = draft,
                None => worst.push((hidden, draft)),
            }
        }
        self.out.extend(worst.into_iter().map(|(_, draft)| draft));
    }

    pub(super) fn raw_values(&mut self, text: &Text, illustrations: &BTreeSet<usize>) {
        const ATTRS: [&str; 9] =
            ["fill", "stroke", "color", "stopColor", "stop-color", "floodColor", "backgroundColor", "bgcolor", "borderColor"];
        let (level, context) = match &text.place {
            Place::Style(_) => (Level::Block, "inline style"),
            Place::Attribute(a) if ATTRS.contains(&a.as_str()) => {
                let element = text.element.map(|i| &self.facts.elements[i]);
                if element.is_some_and(Element::is_in_scene) {
                    return;
                }
                let native = element.is_some_and(Element::is_native);
                // On a component it can be data, such as another company's brand colour.
                (if native { Level::Block } else { Level::Warn }, "attribute")
            }
            Place::Property(k) => {
                let k = k.to_ascii_lowercase();
                if !["color", "fill", "stroke", "background", "border"].iter().any(|w| k.contains(w)) {
                    return;
                }
                // Could be a chart or a style, but also data such as a user's chosen colour.
                (Level::Warn, "object")
            }
            _ => return,
        };
        self.variable_uses(&text.text, text.start);
        let Some(color) = raw_color(&text.text).filter(|_| !self.is_in_mask(text)) else { return };
        let art = text.element.is_some_and(|i| illustrations.contains(&i));
        let (level, message) = if art {
            (Level::Warn, "Fixed colour in an illustration with several colours. Fine for a logo.".to_string())
        } else {
            (level, format!("Literal colour in {context}. Use a colour token."))
        };
        self.add("raw-color", level, text.start, color, message).fix = Fix::by(By::Agent);
    }

    /// Elements inside an svg that uses three or more colours of its own.
    pub(super) fn illustrations(&self) -> BTreeSet<usize> {
        let mut colors: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        let mut members: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for t in &self.facts.texts {
            let (Some(i), Some(c)) = (t.element, raw_color(&t.text)) else { continue };
            let mut at = Some(i);
            let mut root = None;
            while let Some(p) = at {
                if self.facts.elements[p].name == "svg" {
                    root = Some(p);
                }
                at = self.facts.elements[p].parent;
            }
            if let Some(root) = root {
                colors.entry(root).or_default().insert(c.to_ascii_lowercase());
                members.entry(root).or_default().insert(i);
            }
        }
        colors.iter().filter(|(_, c)| c.len() >= 3).flat_map(|(r, _)| members[r].clone()).collect()
    }
}
