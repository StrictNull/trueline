//! The CSS variables that tokens become.

use serde_json::Value;
use std::collections::BTreeMap;
use trueline_tokens::dtcg::{Problem, Token, Tokens, font_weight, reference};
use trueline_tokens::names::{css_variable, is_private, namespace, theme_variable};
use trueline_tokens::{Color, EXTENSION};

/// What the variable of a colour holds, and what its class makes of that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// A complete colour: `var(--primary)`.
    Whole,
    /// Three numbers, as in themes for Tailwind 3: `hsl(var(--primary))`.
    Numbers,
    /// The same, and the class also follows `bg-opacity-50`.
    Opacity,
}

/// Where Tailwind has a variable, when the app that it comes from decides that. In all of them a mode only repeats it when
/// its own files set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// `@theme`: the class reads the variable, which gets its value once, on the page.
    Theme,
    /// `@theme inline`: the class has what the variable refers to.
    Inline,
    /// `@theme`, and on the page outside of it as well. Another stylesheet sets the variable there, and a theme is in a layer,
    /// which always loses.
    Both,
    /// Outside of the theme, so there is no class.
    Plain,
}

/// One CSS variable in one mode.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Variable {
    /// Refers to other variables where the token refers to other tokens.
    pub(crate) value: String,
    /// The same with every reference filled in.
    pub(crate) literal: String,
    /// Of a colour, which sits behind a class as `--color-<name>`.
    pub(crate) color: Option<Form>,
    pub(crate) place: Option<Place>,
}

impl Variable {
    /// The variable that Tailwind makes a class from: `--color-primary` for `--primary`.
    pub(crate) fn theme_name(&self, name: &str) -> String {
        theme_variable(name, if self.color.is_some() && self.place != Some(Place::Plain) { "color" } else { "" })
    }

    /// Start of the name that Tailwind 4 makes a class from, and the part that goes in the class.
    pub(crate) fn class(&self, name: &str) -> Option<(&'static str, String)> {
        if self.place == Some(Place::Plain) {
            return None;
        }
        let theme = self.theme_name(name);
        namespace(&theme).filter(|(_, rest)| !rest.contains("--")).map(|(space, rest)| (space, rest.to_string()))
    }
}

pub(crate) type Variables = BTreeMap<String, Variable>;

/// What ends a declaration or a rule. A design can come from somebody else, and nothing in it may add rules of its own.
pub(super) const ENDS: [char; 3] = ['{', '}', ';'];

/// A name also ends up in code, in the class helper.
fn is_name(name: &str) -> bool {
    name.strip_prefix("--").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
}

pub(crate) fn number(v: &Value) -> String {
    let n = v.as_f64().unwrap_or_default();
    ((n * 1e5).round() / 1e5).to_string()
}

fn measure(v: &Value) -> String {
    format!("{}{}", number(&v["value"]), v["unit"].as_str().unwrap_or("px"))
}

/// `source` is the value as written, `value` the same with references filled in.
pub(crate) fn css(kind: &str, source: &Value, value: &Value, var: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
    if let Some(path) = reference(source) {
        // Private and unknown targets are written out in full.
        return var(path).map_or_else(|| css(kind, value, value, &|_| None), Ok);
    }
    let field = |name: &str, kind: &str| css(kind, source.get(name).unwrap_or(&value[name]), &value[name], var);
    Ok(match kind {
        "color" => Color::from_token(value)?.css(),
        "dimension" | "duration" => measure(value),
        "number" => number(value),
        "fontWeight" => font_weight(value).unwrap_or(400.0).to_string(),
        "fontFamily" => {
            let quote = |v: &Value| {
                let name = v.as_str().unwrap_or_default();
                if name.contains(' ') && !name.contains('(') { format!("\"{name}\"") } else { name.to_string() }
            };
            value.as_array().map_or_else(|| quote(value), |a| a.iter().map(quote).collect::<Vec<_>>().join(", "))
        }
        "cubicBezier" => {
            let n: Vec<String> = value.as_array().into_iter().flatten().map(number).collect();
            format!("cubic-bezier({})", n.join(", "))
        }
        "shadow" => {
            if let Some(list) = value.as_array() {
                let all: Result<Vec<String>, String> =
                    list.iter().enumerate().map(|(i, v)| css(kind, source.get(i).unwrap_or(v), v, var)).collect();
                return Ok(all?.join(", "));
            }
            let inset = if value["inset"] == true { "inset " } else { "" };
            let d = |n| field(n, "dimension");
            format!("{inset}{} {} {} {} {}", d("offsetX")?, d("offsetY")?, d("blur")?, d("spread")?, field("color", "color")?)
        }
        "transition" => {
            format!("{} {} {}", field("duration", "duration")?, field("timingFunction", "cubicBezier")?, field("delay", "duration")?)
        }
        "border" => format!("{} {} {}", field("width", "dimension")?, field("style", "strokeStyle")?, field("color", "color")?),
        "strokeStyle" => value.as_str().unwrap_or("dashed").to_string(),
        "gradient" => {
            let stops: Result<Vec<String>, String> = value
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| Ok(format!("{} {}%", Color::from_token(&s["color"])?.css(), number(&s["position"]).parse::<f64>().unwrap_or(0.0) * 100.0)))
                .collect();
            stops?.join(", ")
        }
        other => return Err(format!("`{other}` has no CSS form")),
    })
}

/// The form of a colour. Themes for Tailwind 3 have numbers, and later ones complete colours, unless an app has it otherwise.
fn form(t: &Token, three: bool) -> Form {
    match t.extensions[EXTENSION]["form"].as_str() {
        Some("whole") => Form::Whole,
        Some("numbers") => Form::Numbers,
        Some("opacity") => Form::Opacity,
        _ if three => Form::Numbers,
        _ => Form::Whole,
    }
}

/// The numbers of a colour, when that is what its variable holds. `three` is for Tailwind 3.
fn numbers(t: &Token, three: bool) -> Option<String> {
    let holds = t.kind == "color" && form(t, three) != Form::Whole;
    holds.then(|| Some(Color::from_token(&t.value).ok()?.hsl_numbers()))?
}

pub(super) fn place(t: &Token) -> Option<Place> {
    match t.extensions[EXTENSION]["tailwind"].as_str()? {
        "theme" => Some(Place::Theme),
        "inline" => Some(Place::Inline),
        "both" => Some(Place::Both),
        "none" => Some(Place::Plain),
        _ => None,
    }
}

/// `"var": false` gives a variable the value itself and no `var()`, so that a script or another stylesheet can change the one behind
/// it without this one.
fn is_apart(t: &Token) -> bool {
    t.extensions[EXTENSION]["var"] == false
}

/// Whether a variable goes in the theme of Tailwind when no app has it somewhere else.
pub fn is_in_theme(name: &str, is_color: bool) -> bool {
    let is_known = namespace(name).is_some_and(|(space, _)| space != "--shadow-") || name == "--spacing";
    is_known && (!is_color || name.starts_with("--color-"))
}

/// With the sum that a token does with its value: `calc(var(--radius) - 2px)`.
fn summed(t: &Token, value: String) -> String {
    t.extensions[EXTENSION]["calc"].as_str().map_or(value.clone(), |rule| format!("calc({value} {rule})"))
}

/// What a sum is done with.
fn before_sum<'t>(tokens: &'t Tokens, t: &'t Token) -> &'t Value {
    let has_sum = t.extensions[EXTENSION]["calc"].is_string();
    let target = reference(&t.source).filter(|_| has_sum).and_then(|path| tokens.tokens.get(path));
    target.map_or(if has_sum { &t.source } else { &t.value }, |t| &t.value)
}

fn public<'t>(tokens: &'t Tokens, path: &str) -> Option<&'t Token> {
    tokens.tokens.get(path).filter(|_| !is_private(path))
}

/// What another value gets for a reference, with every variable filled in.
fn filled(tokens: &Tokens, path: &str, three: bool) -> Option<String> {
    let t = public(tokens, path)?;
    let whole = || css(&t.kind, &t.source, before_sum(tokens, t), &|path| filled(tokens, path, three)).ok().map(|v| summed(t, v));
    numbers(t, three).map_or_else(whole, |n| Some(format!("hsl({n})")))
}

/// What a value has for a reference: a variable. The class of a variable in `@theme inline` has what that one points at, so it
/// follows a part of a page that changes it, and the variable does not. `is_ours` is for a name that has to look like that class.
fn pointed(tokens: &Tokens, path: &str, three: bool, is_ours: bool) -> Option<String> {
    let t = public(tokens, path)?;
    let behind = reference(&t.source).filter(|_| is_ours && !is_apart(t) && place(t) == Some(Place::Inline));
    if let Some(value) = behind.and_then(|next| pointed(tokens, next, three, true)) {
        return Some(summed(t, value));
    }
    let var = format!("var({})", css_variable(path, &t.extensions));
    Some(if numbers(t, three).is_some() { format!("hsl({var})") } else { var })
}

pub(super) fn variables(tokens: &Tokens, three: bool) -> Result<Variables, Problem> {
    let mut out = Variables::new();
    for (path, t) in tokens.tokens.iter().filter(|(p, _)| !is_private(p)) {
        let name = css_variable(path, &t.extensions);
        let var = |to: &str| if is_apart(t) { filled(tokens, to, three) } else { pointed(tokens, to, three, place(t).is_none()) };
        let fail = |e| Problem::new(path, e);
        if !is_name(&name) {
            return Err(fail(format!(
                "`{name}` cannot be a name in CSS, which has only letters, digits, `-` and `_`. Rename the token, or give it a name with `css` in its `$extensions`"
            )));
        }
        if t.kind == "typography" {
            typography(&name, t, &var, &|path| filled(tokens, path, three), &mut out).map_err(fail)?;
            continue;
        }
        if let Some(literal) = numbers(t, three) {
            // A complete colour has no numbers to refer to.
            let target = reference(&t.source).filter(|_| !is_apart(t)).and_then(|path| Some((path, public(tokens, path).filter(|t| numbers(t, three).is_some())?)));
            let value = target.map_or_else(|| literal.clone(), |(path, t)| format!("var({})", css_variable(path, &t.extensions)));
            out.insert(name, Variable { value, literal, color: Some(form(t, three)), place: place(t) });
            continue;
        }
        let unit = t.extensions[EXTENSION]["unit"].as_str().filter(|_| t.kind == "number").unwrap_or("");
        let value = css(&t.kind, &t.source, before_sum(tokens, t), &var).map(|v| summed(t, v)).map_err(fail)?;
        let literal = css(&t.kind, &t.source, before_sum(tokens, t), &|path| filled(tokens, path, three)).map(|v| summed(t, v)).map_err(fail)?;
        let with_unit = |v: String| if v.starts_with("var(") { v } else { v + unit };
        out.insert(name, Variable { value: with_unit(value), literal: literal + unit, color: (t.kind == "color").then_some(Form::Whole), place: place(t) });
    }
    Ok(out)
}

/// Two tokens with one name in CSS and different values, of which a page can only show one: the name, and both paths. A colour
/// also takes the name behind its class, because `--muted` and `--color-muted` are both `bg-muted`.
pub fn clashes(tokens: &Tokens) -> Vec<(String, String, String)> {
    let look = |t: &Token| Color::from_token(&t.value).map_or_else(|_| t.value.to_string(), |c| c.hex());
    let (mut taken, mut out) = (BTreeMap::new(), Vec::<(String, String, String)>::new());
    for (path, t) in tokens.tokens.iter().filter(|(p, _)| !is_private(p)) {
        let name = css_variable(path, &t.extensions);
        let kind = if place(t) == Some(Place::Plain) { "" } else { &t.kind };
        for name in [theme_variable(&name, kind), name] {
            let before = taken.insert(name.clone(), (path, look(t))).filter(|(other, then)| *other != path && *then != look(t));
            if let Some((other, _)) = before {
                out.retain(|(_, a, b)| (a, b) != (other, path));
                out.push((name, other.clone(), path.clone()));
            }
        }
    }
    out
}

/// The text for a reference to another token.
type Fill<'f> = &'f dyn Fn(&str) -> Option<String>;

/// Tailwind reads one variable for the size and three beside it. The fifth is for our own classes.
fn typography(name: &str, t: &Token, var: Fill, filled: Fill, out: &mut Variables) -> Result<(), String> {
    for (field, kind, suffix) in [
        ("fontSize", "dimension", ""),
        ("lineHeight", "number", "--line-height"),
        ("letterSpacing", "dimension", "--letter-spacing"),
        ("fontWeight", "fontWeight", "--font-weight"),
        ("fontFamily", "fontFamily", "--font-family"),
    ] {
        let resolved = &t.value[field];
        let source = t.source.get(field).unwrap_or(resolved);
        let (mut value, mut literal) = (css(kind, source, resolved, var)?, css(kind, source, resolved, filled)?);
        if field == "fontSize"
            && let Some(size) = fluid(resolved, &t.extensions[EXTENSION]["fluid"])
        {
            (value, literal) = (size.clone(), size);
        }
        // Relative to the size, so text that shrinks on a small screen keeps its look.
        if field == "letterSpacing"
            && let (Some(space), Some(size)) = (rem(resolved), rem(&t.value["fontSize"]).filter(|n| *n != 0.0))
        {
            value = format!("{}em", ((space / size) * 1e4).round() / 1e4);
            literal = value.clone();
        }
        out.insert(format!("{name}{suffix}"), Variable { value, literal, color: None, place: None });
    }
    Ok(())
}

pub(super) fn rem(v: &Value) -> Option<f64> {
    let n = v["value"].as_f64()?;
    Some(if v["unit"] == "px" { n / 16.0 } else { n })
}

/// A size that grows with the screen: `min` below `from`, the token's own size above `to`.
/// Everything is in rem, so it also follows the reader's font size setting.
pub(crate) fn fluid(size: &Value, rule: &Value) -> Option<String> {
    let (max, min, from, to) = (rem(size)?, rem(&rule["min"])?, rem(&rule["from"])?, rem(&rule["to"])?);
    if to <= from {
        return None;
    }
    let slope = (max - min) / (to - from);
    let show = |v: f64| ((v * 1e4).round() / 1e4).to_string();
    Some(format!("clamp({}rem, {}rem + {}vw, {}rem)", show(min), show(min - slope * from), show(slope * 100.0), show(max)))
}

/// Names Tailwind has shadows for. They are cleared, so that ours are the only ones.
pub(super) const TAILWIND_SHADOWS: [&str; 9] = ["2xs", "xs", "sm", "md", "lg", "xl", "2xl", "inner", "none"];

/// The variables a value reads.
pub(super) fn references(value: &str) -> impl Iterator<Item = &str> {
    value.split("var(").skip(1).filter_map(|rest| rest.split([',', ')']).next())
}
