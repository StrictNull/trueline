//! Tailwind 4: a stylesheet with `@theme`, and a class helper that knows the token names.

use crate::{File, GENERATED};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::cascade::{split, weight};
use trueline_tokens::dtcg::{Problem, Token, Tokens, font_weight, reference};
use trueline_tokens::names::{css_variable, is_private, namespace, theme_variable};
use trueline_tokens::resolver::{Input, Resolver};
use trueline_tokens::{Color, EXTENSION};

/// The line that says what `dark:` in a class means, as one of the names that an app keeps.
pub const DARK_VARIANT: &str = "@custom-variant dark";
/// The variant that follows the tokens in an app that has a `dark:` of its own.
pub const OTHER_DARK: &str = "ui-dark";
const PAGE: &str = "color.surface.page";

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    app(resolver, &Own::default(), None)
}

/// What the stylesheet of an app does itself.
#[derive(Debug, Clone, Default)]
pub struct Own {
    /// Variables that it sets, so they are not written here.
    pub keep: BTreeSet<String>,
    /// Selectors of parts of a page where it sets variables again, each with the names that point at one of those. A name keeps
    /// the value that it got on the page, so it has to come again there.
    pub parts: BTreeMap<String, Vec<String>>,
}

/// `merge` is the version of tailwind-merge that the app has.
pub fn app(resolver: &Resolver, own: &Own, merge: Option<u32>) -> Result<Vec<File>, Vec<Problem>> {
    let t = Tailwind { own: own.clone(), ..Tailwind::new(resolver)? };
    Ok(vec![
        File { path: "trueline.css".into(), text: t.stylesheet() },
        File { path: "trueline.ts".into(), text: t.helper_for(merge.unwrap_or(3)) + POPUPS },
    ])
}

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
const ENDS: [char; 3] = ['{', '}', ';'];

/// A name also ends up in code, in the class helper.
fn is_name(name: &str) -> bool {
    name.strip_prefix("--").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
}

fn is_trigger(trigger: &str) -> bool {
    let (media, element) = parts(trigger);
    !element.contains(ENDS) && media.is_none_or(|m| m.starts_with("@media") && !m.contains(ENDS))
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

fn place(t: &Token) -> Option<Place> {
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

fn variables(tokens: &Tokens, three: bool) -> Result<Variables, Problem> {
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

fn rem(v: &Value) -> Option<f64> {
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
const TAILWIND_SHADOWS: [&str; 9] = ["2xs", "xs", "sm", "md", "lg", "xl", "2xl", "inner", "none"];

/// The variables a value reads.
fn references(value: &str) -> impl Iterator<Item = &str> {
    value.split("var(").skip(1).filter_map(|rest| rest.split([',', ')']).next())
}

/// What switches a mode on in the browser.
pub fn triggers(resolver: &Resolver, modifier: &str, context: &str) -> Vec<String> {
    if let Some(own) = resolver.selectors(modifier, context) {
        // `.dark, .night` are two.
        let each = |t: &str| match (parts(t), split(parts(t).1, |c| c == ',')) {
            (_, one) if one.len() < 2 => vec![t.to_string()],
            ((media, _), all) => all.into_iter().map(|e| media.map_or(e.into(), |m| format!("{m} {{ {e} }}"))).collect(),
        };
        return own.into_iter().flat_map(each).collect();
    }
    match (modifier, context) {
        ("theme", c @ ("dark" | "light")) => vec![format!(".{c}")],
        ("contrast", "more") => vec!["@media (prefers-contrast: more)".into(), "[data-contrast=\"more\"]".into()],
        ("motion", "reduced") => vec!["@media (prefers-reduced-motion: reduce)".into(), "[data-motion=\"reduced\"]".into()],
        (m, c) => vec![format!("[data-{m}=\"{c}\"]")],
    }
}

/// The media query of a trigger, if it has one, and the element that it is about.
pub(crate) fn parts(trigger: &str) -> (Option<&str>, &str) {
    if !trigger.starts_with('@') {
        return (None, trigger);
    }
    let (media, element) = trigger.split_once('{').unwrap_or((trigger, ":root"));
    (Some(media.trim()), element.trim_end_matches('}').trim())
}

/// What a selector asks of the page itself, such as `[data-theme="dark"]` in `:root[data-theme="dark"]`. `None` when it can also
/// be a part of the page.
fn of_page(element: &str) -> Option<&str> {
    let asks = element.strip_prefix(":root").or_else(|| element.strip_prefix("html"))?;
    let is_one = || split(asks, |c| c.is_whitespace() || matches!(c, '>' | '+' | '~')).len() == 1;
    (asks.is_empty() || asks.starts_with(['.', '#', '[', ':']) && is_one()).then_some(asks)
}

/// The part of the class helper that only the components need, and there are none for Tailwind 3.
const POPUPS: &str = concat!("\n", include_str!("../../../adapters/react-tailwind/popups.ts"));

/// Where a version of tailwind-merge takes names of our own.
pub(crate) struct Merge {
    pub(crate) types: &'static str,
    /// Key in its theme, namespace.
    pub(crate) theme: &'static [(&'static str, &'static str)],
    /// Group of classes, start of the class, namespace.
    pub(crate) groups: &'static [(&'static str, &'static str, &'static str)],
}

/// Version 2 of tailwind-merge, which was made for Tailwind 3.
const MERGE_2: Merge = Merge {
    types: "<string, string>",
    theme: &[
        ("spacing", "--spacing-"), ("borderRadius", "--radius-"), ("borderWidth", "--border-width-"), ("opacity", "--opacity-"), ("blur", "--blur-"),
    ],
    groups: &[
        ("font-size", "text", "--text-"), ("font-family", "font", "--font-"), ("font-weight", "font", "--font-weight-"),
        ("tracking", "tracking", "--tracking-"), ("max-w", "max-w", "--container-"), ("shadow", "shadow", "--shadow-"),
        ("ease", "ease", "--ease-"), ("duration", "duration", "--transition-duration-"), ("z", "z", "--z-index-"),
        ("outline-w", "outline", "--outline-width-"),
    ],
};

/// Version 3 of tailwind-merge, which was made for Tailwind 4.
const MERGE_3: Merge = Merge {
    types: "",
    theme: &[
        ("text", "--text-"), ("font", "--font-"), ("\"font-weight\"", "--font-weight-"), ("tracking", "--tracking-"),
        ("spacing", "--spacing-"), ("container", "--container-"), ("radius", "--radius-"), ("shadow", "--shadow-"),
        ("blur", "--blur-"), ("ease", "--ease-"),
    ],
    groups: &[
        ("duration", "duration", "--transition-duration-"), ("z", "z", "--z-index-"), ("opacity", "opacity", "--opacity-"),
        ("border-w", "border", "--border-width-"), ("outline-w", "outline", "--outline-width-"),
        ("divide-x", "divide-x", "--border-width-"), ("divide-y", "divide-y", "--border-width-"),
        // One side at a time, or `border-t-thin` is taken for a colour.
        ("border-w-x", "border-x", "--border-width-"), ("border-w-y", "border-y", "--border-width-"),
        ("border-w-s", "border-s", "--border-width-"), ("border-w-e", "border-e", "--border-width-"),
        ("border-w-t", "border-t", "--border-width-"), ("border-w-r", "border-r", "--border-width-"),
        ("border-w-b", "border-b", "--border-width-"), ("border-w-l", "border-l", "--border-width-"),
    ],
};

/// The variables a mode changes.
pub(crate) struct Block {
    pub(crate) modifier: String,
    pub(crate) context: String,
    pub(crate) triggers: Vec<String>,
    pub(crate) changes: Variables,
    /// The way back to what a page has without any switch.
    is_usual: bool,
}

impl Block {
    /// The parts of a page that it can be switched on in, also those that only do it when the system asks.
    fn places(&self) -> impl Iterator<Item = &str> {
        self.triggers.iter().map(|t| parts(t).1).filter(|e| of_page(e).is_none())
    }

    /// Those that always switch it on.
    fn switches(&self) -> impl Iterator<Item = &str> {
        self.triggers.iter().map(|t| parts(t)).filter(|(media, e)| media.is_none() && of_page(e).is_none()).map(|(_, e)| e)
    }
}

/// Selectors of parts of a page, with the variables that come again there.
type Again<'t> = Vec<(&'t str, BTreeSet<&'t str>)>;

pub struct Tailwind {
    pub(crate) base: Variables,
    pub(crate) blocks: Vec<Block>,
    /// What it keeps has a value here too.
    pub(crate) own: Own,
    /// Colours that only stand on some others, such as the text of a button, each with those.
    pub(crate) grounds: BTreeMap<String, Vec<String>>,
}

/// A value with its variables filled in. A variable that only the app sets stays, such as a font of Next.js.
fn fill<'v>(value: &str, find: &dyn Fn(&str) -> Option<&'v Variable>, inside: &mut Vec<String>) -> String {
    let (mut out, mut rest) = (String::new(), value);
    while let Some(start) = rest.find("var(")
        && let Some(end) = rest[start..].find(')').map(|e| start + e)
    {
        let name = &rest[start + 4..end];
        out += &rest[..start];
        match find(name).filter(|_| !inside.iter().any(|n| n == name)) {
            Some(v) => {
                inside.push(name.to_string());
                out += &fill(&v.value, find, inside);
                inside.pop();
            }
            None => out += &rest[start..=end],
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

/// The colours that only stand on some others, by what the tokens say about contrast. One for the page, or for something that the
/// page shows through, can be anywhere.
fn grounds(tokens: &Tokens) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for (path, t) in &tokens.tokens {
        let rules = t.extensions[EXTENSION]["contrast"].as_array().into_iter().flatten();
        let on: Vec<&str> = rules.filter_map(|rule| reference(&rule["on"])).collect();
        let is_open = |path: &&str| *path == PAGE || tokens.color(path).is_some_and(|c| c.alpha < 1.0);
        if !on.is_empty() && !on.iter().any(is_open) {
            let names = on.iter().filter_map(|path| Some(css_variable(path, &tokens.tokens.get(*path)?.extensions)));
            out.insert(css_variable(path, &t.extensions), names.collect());
        }
    }
    out
}

fn load(resolver: &Resolver, input: &Input, three: bool) -> Result<Variables, Vec<Problem>> {
    variables(&resolver.usable(input)?, three).map_err(|p| vec![p])
}

impl Tailwind {
    /// Tries every combination of modes, and says where the browser would show something else than the tokens.
    pub fn new(resolver: &Resolver) -> Result<Self, Vec<Problem>> {
        Self::checked(resolver, false)
    }

    /// The same with colours in the form that themes for Tailwind 3 have.
    pub(crate) fn three(resolver: &Resolver) -> Result<Self, Vec<Problem>> {
        Self::checked(resolver, true)
    }

    fn checked(resolver: &Resolver, three: bool) -> Result<Self, Vec<Problem>> {
        let me = Self::read(resolver, three)?;
        let mut wrong = Vec::new();
        for input in resolver.inputs() {
            let tokens = resolver.usable(&input)?;
            if let Some((name, a, b)) = clashes(&tokens).into_iter().next() {
                let what = format!("{a} and {b} are both `{name}` in CSS, and have different values");
                return Err(vec![Problem::new(b, format!("{what}. Keep one of them, or give one another name with `css` in its `$extensions`"))]);
            }
            let shown = me.shown(&input);
            for (name, v) in variables(&tokens, three).map_err(|p| vec![p])? {
                let shown = shown(&name);
                if shown.as_deref() != Some(v.literal.as_str()) {
                    let mode: Vec<&str> = input.values().map(String::as_str).collect();
                    wrong.push(Problem::new(
                        &name,
                        format!(
                            "with {} the tokens say {}, but the browser would show {}. Use a reference to another token instead of a fixed value in one of these modes",
                            mode.join(" and "), v.literal, shown.unwrap_or_else(|| "nothing".into())
                        ),
                    ));
                }
            }
        }
        if wrong.is_empty() { Ok(me) } else { Err(wrong) }
    }

    /// The same without trying the combinations, for tokens that were tried already, and for an editor that draws again on every
    /// move of a slider.
    pub fn unchecked(resolver: &Resolver, three: bool) -> Result<Self, Vec<Problem>> {
        Self::read(resolver, three)
    }

    fn read(resolver: &Resolver, three: bool) -> Result<Self, Vec<Problem>> {
        let default = resolver.inputs().remove(0);
        let usual = resolver.usable(&default)?;
        let (base, grounds) = (variables(&usual, three).map_err(|p| vec![p])?, grounds(&usual));
        let mut blocks: Vec<Block> = Vec::new();
        for (modifier, contexts) in resolver.contexts() {
            for context in contexts.into_iter().filter(|c| Some(c) != default.get(&modifier)) {
                let mut input = default.clone();
                input.insert(modifier.clone(), context.clone());
                let tokens = resolver.usable(&input)?;
                let mut changes = variables(&tokens, three).map_err(|p| vec![p])?;
                // A theme repeats what its files say. On a page where something else changed the variable, a dark part
                // would keep that value otherwise.
                let own = resolver.sets(&modifier, &context).map_err(|p| vec![p])?;
                let (always, sometimes): (Vec<&String>, Vec<&String>) =
                    own.iter().partition(|p| modifier == "theme" || tokens.tokens.get(*p).is_some_and(|t| place(t).is_some()));
                let variable = |p: &String| Some(css_variable(p, &tokens.tokens.get(p)?.extensions));
                let [always, sometimes] = [always, sometimes].map(|paths| paths.into_iter().filter_map(variable).collect::<Vec<_>>());
                let is_of = |own: &[String], name: &str| {
                    own.iter().any(|o| name.strip_prefix(o.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with("--")))
                };
                let is_new = |name: &String, v: &Variable| base.get(name).is_none_or(|b| if v.place.is_some() { b.value != v.value } else { b != v });
                // A brand can ask for the usual value where an earlier mode has another one, as long as it has that value next to
                // all of them.
                let others: Vec<&Block> = blocks.iter().filter(|b| b.modifier != modifier).collect();
                let differs = |name: &String, v: &Variable| others.iter().any(|b| b.changes.get(name).is_some_and(|other| other.value != v.value));
                let mut asked: BTreeSet<String> =
                    changes.iter().filter(|(name, v)| !is_new(name, v) && is_of(&sometimes, name) && differs(name, v)).map(|(name, _)| name.clone()).collect();
                for b in &others {
                    if !asked.is_empty() {
                        let both = input.clone().into_iter().chain([(b.modifier.clone(), b.context.clone())]).collect();
                        let there = load(resolver, &both, three)?;
                        asked.retain(|name| there.get(name).is_some_and(|t| t.value == changes[name].value));
                    }
                }
                changes.retain(|name, v| is_new(name, v) || is_of(&always, name) || asked.contains(name));
                blocks.push(Block { triggers: triggers(resolver, &modifier, &context), modifier: modifier.clone(), context, changes, is_usual: false });
            }
        }
        // The way back, for a light section on a dark page. First, so that every other mode still wins.
        for (modifier, context) in default {
            let (mine, others): (Vec<&Block>, Vec<&Block>) = blocks.iter().partition(|b| b.modifier == modifier);
            // A mode that asks for the usual value says the same as the way back.
            let elsewhere = |name: &String| others.iter().any(|b| b.changes.get(name).is_some_and(|v| base.get(name).is_none_or(|usual| usual.value != v.value)));
            // Only the theme is repeated in sections, so other modes can go back only where nothing else has a say.
            if modifier != "theme" && mine.iter().any(|b| b.changes.keys().any(elsewhere)) {
                continue;
            }
            let names = mine.iter().flat_map(|b| b.changes.keys());
            let changes = names.filter_map(|n| Some((n.clone(), base.get(n)?.clone()))).collect();
            blocks.insert(0, Block { triggers: triggers(resolver, &modifier, &context), modifier, context, changes, is_usual: true });
        }
        for b in &blocks {
            if let Some(odd) = b.triggers.iter().find(|t| !is_trigger(t)) {
                let hint = "Use a selector such as `.dark`, or a query such as `@media (prefers-color-scheme: dark)`";
                return Err(vec![Problem::new(&b.modifier, format!("`{odd}` cannot switch on {}. {hint}", b.context))]);
            }
        }
        Ok(Self { base, blocks, own: Own::default(), grounds })
    }

    /// What the browser makes of each variable when several modes apply at once.
    fn shown<'t>(&'t self, input: &Input) -> impl Fn(&str) -> Option<String> + 't {
        // The last one wins.
        let here: Vec<&Block> = self.blocks.iter().rev().filter(|b| input.get(&b.modifier) == Some(&b.context)).collect();
        move |name| {
            let find = |name: &str| here.iter().find_map(|b| b.changes.get(name)).or_else(|| self.base.get(name));
            Some(fill(&find(name)?.value, &find, &mut vec![name.to_string()]))
        }
    }

    /// Every class name part, by Tailwind namespace: `("--radius-", ["card", "control"])`.
    pub fn class_names(&self) -> BTreeMap<&'static str, Vec<String>> {
        let mut out: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (space, rest) in self.base.iter().filter_map(|(name, v)| v.class(name)) {
            out.entry(space).or_default().push(rest);
        }
        out
    }

    /// Everything that the stylesheet sets and an app can keep: variables, with those that only stand between a colour and
    /// its class, and the variant for dark.
    pub fn names(&self) -> BTreeSet<String> {
        let variant = self.has_dark().then(|| DARK_VARIANT.to_string());
        self.base.iter().flat_map(|(name, v)| [name.clone(), v.theme_name(name)]).chain(variant).collect()
    }

    /// The names that point at one of these variables in some mode, also through another name. `is_new` leaves out the names that
    /// an app had before, because they look as they did. The text of a button only goes along with a colour of that button.
    pub fn followers(&self, of: &BTreeSet<String>, is_new: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut out = BTreeSet::new();
        loop {
            let changes = |name: &str| of.contains(name) || out.contains(name);
            let points = |v: &Variable| references(&v.value).any(changes);
            let fits = |name: &str| self.grounds.get(name).is_none_or(|on| on.iter().any(|ground| changes(ground)));
            let all = self.base.iter().chain(self.blocks.iter().flat_map(|b| &b.changes));
            let mine = all.filter(|(name, v)| v.place.is_none() && !changes(name) && is_new(name) && points(v) && fits(name));
            let more: Vec<String> = mine.map(|(name, _)| name.clone()).collect();
            if more.is_empty() {
                return out.into_iter().collect();
            }
            out.extend(more);
        }
    }

    /// What a block sets in our stylesheet.
    fn written<'t>(&'t self, b: &'t Block) -> impl Iterator<Item = (&'t String, &'t Variable)> {
        b.changes.iter().filter(|(name, _)| !self.own.keep.contains(*name))
    }

    /// The other choices of the same kind, such as light for dark.
    fn others<'t>(&'t self, b: &'t Block) -> impl Iterator<Item = &'t Block> {
        self.blocks.iter().filter(|other| other.modifier == b.modifier && other.context != b.context)
    }

    /// For every block the parts of a page where it comes again, because they switch on another mode, with what it sets there.
    /// A part of a page keeps what the modes around it made of a variable. That is wrong when the part sets a variable that a
    /// later mode sets too, and when a value refers to something that changes in that part.
    /// The first list has the usual values that come again, because what they refer to can change there.
    fn again<'t>(&'t self) -> (Again<'t>, Vec<Again<'t>>) {
        let (mut usual, mut out) = (Vec::new(), vec![Vec::new(); self.blocks.len()]);
        for (o, other) in self.blocks.iter().enumerate() {
            for element in other.places() {
                // Everything that is set on this element, and by which blocks.
                let mut there = BTreeMap::from([(o, other.changes.keys().map(String::as_str).collect::<BTreeSet<_>>())]);
                let mut follow: BTreeSet<&str> = BTreeSet::new();
                let count = |there: &BTreeMap<usize, BTreeSet<&str>>| there.values().map(BTreeSet::len).sum::<usize>();
                loop {
                    let before = count(&there) + follow.len();
                    // A mode that points a name somewhere else, in the same colour, does not have what follows that name.
                    for (name, v) in self.base.iter().filter(|(name, v)| v.place.is_none() && !other.changes.contains_key(*name)) {
                        let is_left = |to: &str| {
                            follow.contains(to) || there.iter().any(|(i, names)| names.contains(to) && !self.blocks[*i].changes.contains_key(name))
                        };
                        if !self.own.keep.contains(name) && references(&v.value).any(is_left) {
                            follow.insert(name);
                        }
                    }
                    for (i, b) in self.blocks.iter().enumerate().filter(|(_, b)| b.modifier != other.modifier) {
                        let loses = |name: &String| i < o && other.changes.contains_key(name);
                        let wins = |name: &String| follow.contains(name.as_str()) || there.range(..i).any(|(_, names)| names.contains(name.as_str()));
                        let is_set = |name: &str| follow.contains(name) || there.values().any(|names| names.contains(name));
                        let mut names: BTreeSet<&str> = self
                            .written(b)
                            .filter(|(name, v)| !loses(name) && (wins(name) || references(&v.value).any(is_set)))
                            .map(|(name, _)| name.as_str())
                            .collect();
                        // Nothing takes this mode away again inside the part, so all of it can come along, in one rule.
                        if !names.is_empty() && self.others(b).next().is_none() {
                            names = self.written(b).map(|(name, _)| name.as_str()).collect();
                        }
                        if !names.is_empty() {
                            there.entry(i).or_default().extend(names);
                        }
                    }
                    if count(&there) + follow.len() == before {
                        break;
                    }
                }
                for (i, names) in there.into_iter().filter(|(i, _)| *i != o) {
                    out[i].push((element, names));
                }
                if !follow.is_empty() {
                    usual.push((element, follow));
                }
            }
        }
        for (element, names) in &self.own.parts {
            // What does not point anywhere is the same there as around it, unless an earlier rule for this part says something else.
            let mut said: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
            let mut lines = |all: &'t Variables| -> BTreeSet<&'t str> {
                let mine = all.iter().filter(|(name, _)| names.contains(*name) && !self.own.keep.contains(*name));
                let is_needed = |(name, v): &(&'t String, &'t Variable)| {
                    let is_needed = said.get(name.as_str()).map_or_else(|| references(&v.value).next().is_some(), |s| s.iter().any(|other| *other != v.value));
                    if is_needed {
                        said.entry(name).or_default().insert(&v.value);
                    }
                    is_needed
                };
                mine.filter(is_needed).map(|(name, _)| name.as_str()).collect()
            };
            usual.push((element, lines(&self.base)));
            for (b, list) in self.blocks.iter().zip(&mut out) {
                list.push((element, lines(&b.changes)));
            }
        }
        usual.retain(|(_, names)| !names.is_empty());
        out.iter_mut().for_each(|list| list.retain(|(_, names)| !names.is_empty()));
        (usual, out)
    }

    /// The rules of the modes. Every one weighs as much as one class, so the order decides which mode wins, on one element and
    /// on several inside each other. It is the order in `resolutionOrder`.
    pub(crate) fn modes(&self) -> String {
        let mut out = String::new();
        let (usual, again) = self.again();
        let mut places: Vec<(String, Vec<&str>)> = Vec::new();
        for (element, names) in usual {
            let lines: String = names.iter().map(|name| format!("  {name}: {};\n", self.base[*name].value)).collect();
            match places.iter_mut().find(|(other, _)| *other == lines) {
                Some((_, elements)) => elements.push(element),
                None => places.push((lines, vec![element])),
            }
        }
        for (lines, elements) in places {
            out += &format!("\n:where({}) {{\n{lines}}}\n", elements.join(", "));
        }
        // The selectors of earlier modes of another kind that set the same names. One such as `:root.dark` weighs more than
        // `[data-contrast="more"]`, so on that element the later mode comes as `:root.dark:where([data-contrast="more"])` too.
        let mut heavy: Vec<BTreeSet<&str>> = Vec::new();
        for (k, b) in self.blocks.iter().enumerate() {
            let shares = |o: &Block| o.modifier != b.modifier && self.written(o).any(|(name, _)| b.changes.contains_key(name));
            let before = self.blocks[..k].iter().zip(&heavy).filter(|(o, _)| shares(o));
            let all = before.flat_map(|(o, h)| o.triggers.iter().map(|t| parts(t).1).chain(h.iter().copied())).filter(|h| weight(h) > [0, 1, 0]);
            heavy.push(all.collect());
        }
        for (k, (b, again)) in self.blocks.iter().zip(again).enumerate() {
            let changes: Vec<(&String, &Variable)> = self.written(b).collect();
            if changes.is_empty() {
                continue;
            }
            let nearer: Vec<&str> = self.others(b).flat_map(Block::switches).collect();
            // The system only has a say when nobody chose. A third theme stays, also when the selector for the system weighs more.
            let chosen = self.others(b).filter(|other| !other.is_usual).flat_map(|other| &other.triggers).map(|t| parts(t));
            let chosen: Vec<&str> = chosen.filter(|(media, _)| media.is_none()).map(|(_, element)| element).collect();
            let mut groups: Vec<(Option<&str>, Vec<&str>)> = Vec::new();
            for (media, element) in b.triggers.iter().map(|t| parts(t)) {
                match groups.iter_mut().find(|(m, _)| *m == media) {
                    Some((_, elements)) => elements.push(element),
                    None => groups.push((media, vec![element])),
                }
            }
            for (media, elements) in groups {
                let mut rule = |places: &[String], is_there: &dyn Fn(&str) -> bool| {
                    let (open, pad, close) = match media {
                        Some(media) => (format!("{media} {{\n  "), "    ", "  }\n}\n"),
                        None => (String::new(), "  ", "}\n"),
                    };
                    out += &format!("\n{open}{} {{\n", places.join(", "));
                    for (name, v) in changes.iter().filter(|(name, _)| is_there(name)) {
                        out += &format!("{pad}{name}: {};\n", v.value);
                    }
                    out += close;
                };
                let within = |part: &str| -> Vec<String> {
                    let one = |part: &str, outer: &str| {
                        let place = if outer == ":root" { part.to_string() } else { format!("{part}:where({outer} *)") };
                        // Not in a light part of a dark page, which is nearer than the page.
                        let around = if media.is_some() { String::new() } else { format!("{outer} ") };
                        let not: Vec<String> = nearer.iter().map(|other| format!("{other}, {around}{other} *")).collect();
                        if not.is_empty() { place } else { format!("{place}:where(:not({}))", not.join(", ")) }
                    };
                    // `.a, .b` is two parts, and what is asked of the page counts for both.
                    split(part, |c| c == ',').into_iter().flat_map(|part| elements.iter().map(move |outer| one(part, outer))).collect()
                };
                let (all, some): (Vec<_>, Vec<_>) = again.iter().partition(|(_, names)| names.len() == changes.len());
                let with = |e: &str| -> Vec<String> {
                    let on = |h: &&str| if e != ":root" { Some(format!("{h}:where({e})")) } else { of_page(h).map(|_| (*h).to_string()) };
                    std::iter::once(e.to_string()).chain(heavy[k].iter().filter(|h| weight(h) > weight(e)).filter_map(on)).collect()
                };
                let unless = |e: String| {
                    let not: Vec<&str> = chosen.iter().filter(|c| media.is_some() && !e.contains(**c)).copied().collect();
                    if not.is_empty() { e } else { format!("{e}:where(:not({}))", not.join(", ")) }
                };
                let own = elements.iter().flat_map(|e| with(e)).map(unless);
                rule(&own.chain(all.iter().flat_map(|(part, _)| within(part))).collect::<Vec<_>>(), &|_| true);
                for (part, names) in some {
                    rule(&within(part), &|name| names.contains(name));
                }
            }
        }
        out
    }

    /// Something switches a dark theme on.
    fn has_dark(&self) -> bool {
        let is_theme = |b: &&Block| b.modifier == "theme";
        self.blocks.iter().filter(is_theme).any(|b| b.context == "dark" && !b.triggers.is_empty())
            || self.blocks.iter().find(is_theme).is_some_and(|b| b.context == "dark")
    }

    /// What `dark:` in a class means. Without a line Tailwind follows the setting of the system.
    fn dark_variant(&self) -> Option<String> {
        let of = |context: &str| self.blocks.iter().find(|b| b.modifier == "theme" && b.context == context).map(|b| b.triggers.as_slice());
        let (dark, light) = (of("dark")?, of("light"));
        // The block of the default theme is the first one. On a page that is dark by default, `dark:` works without a switch.
        let is_default = self.blocks.iter().find(|b| b.modifier == "theme").is_some_and(|b| b.context == "dark");
        let system = "@media (prefers-color-scheme: dark)";
        if !is_default && dark == [system] || is_default && light == Some(&["@media (prefers-color-scheme: light)".to_string()]) || dark.is_empty() && !is_default {
            return None;
        }
        // On the element with the switch, and on everything in it. Without weight, so a class behind it still wins.
        let within = |elements: &[&str]| elements.iter().map(|e| format!("{e}, {e} *")).collect::<Vec<_>>().join(", ");
        let plain = |triggers: &[String]| within(&triggers.iter().map(|t| parts(t)).filter(|(media, _)| media.is_none()).map(|(_, e)| e).collect::<Vec<_>>());
        let mut ways = Vec::new();
        if is_default {
            ways.push(format!("  &:where(:not({})) {{\n    @slot;\n  }}\n", plain(light.unwrap_or_default())));
        }
        let here = plain(dark);
        if !here.is_empty() {
            ways.push(format!("  &:where({here}) {{\n    @slot;\n  }}\n"));
        }
        ways.extend(dark.iter().map(|t| parts(t)).filter_map(|(media, e)| {
            Some(format!("  {} {{\n    &:where({}) {{\n      @slot;\n    }}\n  }}\n", media?, within(&[e])))
        }));
        Some(match ways.as_slice() {
            [_] if !is_default && !here.is_empty() => format!("{DARK_VARIANT} (&:where({here}));\n"),
            _ => format!("{DARK_VARIANT} {{\n{}}}\n", ways.concat()),
        })
    }

    pub fn stylesheet(&self) -> String {
        // Three things Tailwind must not find in its theme. A shadow: it is copied into its class, where no mode can
        // reach it, so shadows get a class of our own. A colour such as `--text-quiet`: it would become a font size.
        // And `--radius`: it changes the plain `rounded` class, also in code that was there before Trueline.
        // An app that already had the variable somewhere else keeps it there.
        let place = |name: &str, v: &Variable| v.place.unwrap_or(if is_in_theme(name, v.color.is_some()) { Place::Theme } else { Place::Plain });
        let shadows = || self.base.keys().filter_map(|n| n.strip_prefix("--shadow-"));
        let mut out = format!("/* {GENERATED} */\n\n");
        // Components from Trueline ask for the other one when the app has a `dark:` of its own.
        let variant = if self.own.keep.contains(DARK_VARIANT) {
            let system = || self.has_dark().then(|| format!("{DARK_VARIANT} (@media (prefers-color-scheme: dark));\n"));
            self.dark_variant().or_else(system).map(|v| v.replacen("dark", OTHER_DARK, 1))
        } else {
            self.dark_variant()
        };
        out += &variant.map(|v| v + "\n").unwrap_or_default();
        let line = |name: &str, value: &str, pad: &str| if self.own.keep.contains(name) { String::new() } else { format!("{pad}{name}: {value};\n") };
        let all = |wanted: &[Place]| -> String {
            self.base.iter().filter(|(name, v)| wanted.contains(&place(name, v))).map(|(name, v)| line(name, &v.value, "  ")).collect()
        };
        out += "@theme inline {\n";
        for (name, v) in self.base.iter().filter(|(name, v)| v.theme_name(name) != **name) {
            let read = if v.color == Some(Form::Whole) { format!("var({name})") } else { format!("hsl(var({name}))") };
            out += &line(&v.theme_name(name), &read, "  ");
        }
        out += &all(&[Place::Inline]);
        // `static` keeps variables that no class uses yet, so plain CSS can use them too.
        out += "}\n\n@theme static {\n";
        for name in shadows().filter(|n| TAILWIND_SHADOWS.contains(n)) {
            out += &line(&format!("--shadow-{name}"), "initial", "  ");
        }
        out += &all(&[Place::Theme, Place::Both]);
        out += "}\n\n:root {\n";
        out += &all(&[Place::Plain, Place::Both]);
        out += "}\n";
        out += &self.modes();
        // Added to Tailwind's own class of the same name, which leaves the font out. `:where` lets font-mono win.
        for name in self.base.keys().filter_map(|n| n.strip_prefix("--")?.strip_suffix("--font-family")) {
            let [is_size_kept, is_font_kept] = ["", "--font-family"].map(|end| self.own.keep.contains(&format!("--{name}{end}")));
            // The whole style is the app's own.
            if is_size_kept && is_font_kept {
                continue;
            }
            // An app that sets the font itself still needs the class for it. When it does not, the font stays what it was.
            // One for code can be named without being there, and then code would have the font of the text.
            let is_lost = |v: &&Variable| references(&v.value).any(|n| n == "--font-mono" && self.own.keep.contains(n));
            let other = match self.base.get(&format!("--{name}--font-family")).filter(is_lost) {
                _ if is_font_kept => ", revert-layer".to_string(),
                Some(font) => format!(", {}", font.literal),
                None => String::new(),
            };
            out += &format!("\n@utility {name} {{\n  :where(&) {{\n    font-family: var(--{name}--font-family{other});\n  }}\n}}\n");
        }
        for name in shadows() {
            out += &format!(
                "\n@utility shadow-{name} {{\n  --tw-shadow: var(--shadow-{name});\n  box-shadow: var(--tw-inset-shadow, 0 0 #0000), \
var(--tw-inset-ring-shadow, 0 0 #0000), var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow);\n}}\n"
            );
        }
        for name in self.transitions() {
            let what = if name.trim_start_matches("ui-") == "control" {
                "color, background-color, border-color, outline-color, box-shadow, opacity"
            } else {
                "opacity, transform, translate, scale"
            };
            out += &format!("\n@utility transition-{name} {{\n  transition: var(--transition-{name});\n  transition-property: {what};\n}}\n");
        }
        out
    }

    /// Names of whole transitions: `control` gives the class `transition-control`.
    fn transitions(&self) -> impl Iterator<Item = &str> {
        self.base.keys().filter_map(|n| n.strip_prefix("--transition-").filter(|n| !n.starts_with("duration-")))
    }

    /// What the components import: `cn()`, which joins class names and lets later ones win, and where popups open.
    pub fn helper(&self) -> String {
        self.helper_for(3) + POPUPS
    }

    /// Every version of tailwind-merge has its own words for the same lists, and an app can have any of them.
    pub(crate) fn helper_for(&self, version: u32) -> String {
        let merge = if version < 3 { &MERGE_2 } else { &MERGE_3 };
        let names = self.class_names();
        let list = |space: &str| -> Vec<&String> { names.get(space).into_iter().flatten().collect() };
        let show = |v: Vec<&String>| format!("[{}]", v.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "));
        let mut out = format!(
            "// {GENERATED}\nimport {{ clsx }} from \"clsx\";\nimport {{ extendTailwindMerge }} from \"tailwind-merge\";\n\n\
// tailwind-merge only knows Tailwind's own names. Without these lists it takes text-label-md for a\n\
// colour, and drops it next to text-primary-foreground.\nconst merge = /* @__PURE__ */ extendTailwindMerge{}({{\n  extend: {{\n    theme: {{\n",
            merge.types
        );
        for (key, space) in merge.theme {
            let items = list(space);
            if !items.is_empty() {
                out += &format!("      {key}: {},\n", show(items));
            }
        }
        out += "    },\n    classGroups: {\n";
        for (group, class, space) in merge.groups {
            let items = list(space);
            if !items.is_empty() {
                out += &format!("      \"{group}\": [{{ \"{class}\": {} }}],\n", show(items));
            }
        }
        let transitions: Vec<String> = self.transitions().map(str::to_string).collect();
        if !transitions.is_empty() {
            out += &format!("      \"transition\": [{{ \"transition\": {} }}],\n", show(transitions.iter().collect()));
        }
        out += "    },\n  },\n});\n\nexport function cn(...inputs: Parameters<typeof clsx>) {\n  return merge(clsx(inputs));\n}\n";
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;
    use serde_json::json;

    fn defaults() -> Tailwind {
        let doc = defaults::file("tokens.resolver.json");
        let r = Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap();
        Tailwind::new(&r).unwrap_or_else(|p| panic!("{p:#?}"))
    }

    #[test]
    fn the_browser_shows_what_the_default_tokens_say() {
        // `new` compares every variable in all 16 combinations of modes.
        let t = defaults();
        let css = t.stylesheet();
        for want in [
            "  --color-primary: var(--primary);",
            "  --radius-control: var(--radius-md);",
            "  --text-label-md--line-height: 1.25;",
            "  --text-title-md--font-family: var(--font-heading);",
            "@utility text-title-md {",
            "@utility shadow-raised {\n  --tw-shadow: var(--shadow-raised);",
            "  --tracking-caps: 0.08em;",
            "  --font-body: var(--font-sans);",
            "  --font-heading: var(--font-body);",
            "@media (prefers-reduced-motion: reduce) {\n  :root {\n",
            "@media (prefers-contrast: more) {\n  :root, .light, .dark {\n",
            "\n.light {\n  --accent: ",
            "    --transition-duration-fast: 0ms;",
            "@custom-variant dark (&:where(.dark, .dark *));",
            "\n[data-density=\"compact\"] {",
            "\n[data-density=\"comfortable\"] {",
        ] {
            assert!(css.contains(want), "missing: {want}\n{css}");
        }
        assert!(!css.contains("primitive"), "raw values must not get a name");
    }

    #[test]
    fn a_reference_follows_the_theme() {
        let t = defaults();
        let mode = |theme: &str, contrast: &str| {
            Input::from([("theme".into(), theme.into()), ("contrast".into(), contrast.into())])
        };
        // More contrast points the border at the text colour, which is different in dark mode.
        let light = t.shown(&mode("light", "more"))("--border-strong").unwrap();
        let dark = t.shown(&mode("dark", "more"))("--border-strong").unwrap();
        assert_eq!((light.as_str(), dark.as_str()), ("oklch(0.145 0 0)", "oklch(0.985 0 0)"));
    }

    #[test]
    fn fluid_sizes_reach_both_ends() {
        let rem = |n: f64| json!({ "value": n, "unit": "rem" });
        let rule = json!({ "min": rem(2.0), "from": rem(20.0), "to": rem(80.0) });
        assert_eq!(fluid(&rem(5.0), &rule).unwrap(), "clamp(2rem, 1rem + 5vw, 5rem)");
        assert_eq!(fluid(&rem(5.0), &Value::Null), None);
        assert!(defaults().stylesheet().contains("--text-display-lg: clamp(2.75rem, "));
    }

    #[test]
    fn conflicting_modes_are_reported() {
        let red = json!({ "colorSpace": "srgb", "components": [1, 0, 0] });
        let blue = json!({ "colorSpace": "srgb", "components": [0, 0, 1] });
        let color = |a: &Value, b: Value| json!({ "color": { "$type": "color", "a": { "$value": a }, "b": { "$value": b } } });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [color(&red, json!("{color.a}"))] } },
            "modifiers": {
                "one": { "default": "off", "contexts": { "off": [], "on": [{ "color": { "a": { "$type": "color", "$value": blue } } }] } },
            },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/one" }],
        });
        let r = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
        // `b` follows `a`, so it is written again where `a` changes.
        let css = Tailwind::new(&r).ok().unwrap().stylesheet();
        assert!(css.contains("[data-one=\"on\"] {\n  --a: #0000ff;\n  --b: var(--a);\n}"), "{css}");
    }

    /// The dark theme makes the text lighter. A brand that says how dark it is has the last word, also with the usual value.
    #[test]
    fn a_brand_can_ask_for_the_usual_value() {
        let ink = |v: f64| json!({ "ink": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } } });
        let gap = json!({ "gap": { "$type": "number", "$value": 1 } });
        let css = |brand: f64| {
            let doc = json!({
                "version": "2025-10-01",
                "sets": { "s": { "sources": [ink(0.2), gap] } },
                "modifiers": {
                    "theme": { "contexts": { "light": [], "dark": [ink(0.8)] }, "default": "light" },
                    "brand": { "contexts": { "main": [], "festival": [ink(brand), gap] }, "default": "main" },
                },
                "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/brand" }],
            });
            Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet()
        };
        for (brand, hex) in [(0.2, "#333333"), (0.4, "#666666")] {
            let css = css(brand);
            let want = format!(".light:where([data-brand=\"festival\"] *), .dark:where([data-brand=\"festival\"] *) {{\n  --ink: {hex};\n}}");
            assert!(css.contains(&want), "missing: {want}\n{css}");
            // Nothing else changes this one, so it is there once.
            assert_eq!(css.matches("--gap:").count(), 1, "{css}");
        }
        // This one follows the theme, so the dark theme keeps its own.
        let ink = |name: &str, v: Value| json!({ name: { "$type": "color", "$value": v } });
        let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
        let both = |v: f64| json!({ "primitive": ink("own", grey(v)), "ink": ink("a", grey(v))["a"] });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [both(0.2)] } },
            "modifiers": {
                "theme": { "contexts": { "light": [], "dark": [both(0.8)] }, "default": "light" },
                "contrast": { "contexts": { "standard": [], "more": [ink("ink", json!("{primitive.own}"))] }, "default": "standard" },
            },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/contrast" }],
        });
        let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
        assert!(!css.contains("[data-contrast=\"more\"]"), "{css}");
    }

    /// What a mode asks for has to be right next to every other mode, and it is the text of a value that counts: a reference
    /// has another colour in the dark theme and still says the same.
    #[test]
    fn a_mode_that_asks_next_to_several_others() {
        let ink = |name: &str, v: Value| json!({ name: { "$type": "color", "$value": v } });
        let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
        let make = |usual: Vec<Value>, modifiers: Value, order: &[&str]| {
            let order: Vec<Value> = [json!({ "$ref": "#/sets/s" })].into_iter().chain(order.iter().map(|m| json!({ "$ref": format!("#/modifiers/{m}") }))).collect();
            let doc = json!({ "version": "2025-10-01", "sets": { "s": { "sources": usual } }, "modifiers": modifiers, "resolutionOrder": order });
            Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).map(|t| t.stylesheet()).unwrap_or_else(|p| panic!("{}: {}", p[0].path, p[0].message))
        };
        // Two brands. One changes the colour behind both, and the other makes the second follow the first.
        let own = |v: f64| json!({ "primitive": ink("own", grey(v)) });
        let same = || ink("b", json!("{primitive.own}"));
        make(vec![own(0.2), ink("a", json!("{primitive.own}")), same()], json!({
            "brand": { "contexts": { "main": [], "festival": [own(0.4)], "winter": [ink("b", json!("{a}"))] }, "default": "main" },
            "contrast": { "contexts": { "standard": [], "more": [same()] }, "default": "standard" },
        }), &["brand", "contrast"]);
        // The field looks like the page, and in the dark theme like a card. A brand wants the page everywhere.
        let css = make(vec![ink("page", grey(1.0)), ink("card", grey(0.9)), ink("field", json!("{page}"))], json!({
            "theme": { "contexts": { "light": [], "dark": [ink("page", grey(0.1)), ink("card", grey(0.2)), ink("field", json!("{card}"))] }, "default": "light" },
            "brand": { "contexts": { "main": [], "festival": [ink("field", json!("{page}"))] }, "default": "main" },
        }), &["theme", "brand"]);
        assert!(css.contains(".light:where([data-brand=\"festival\"] *), .dark:where([data-brand=\"festival\"] *) {\n  --field: var(--page);\n}"), "{css}");
        // A token with the name of its group.
        let seat = |v: f64| json!({ "seat": ink("$root", grey(v)) });
        let css = make(vec![seat(0.2)], json!({
            "theme": { "contexts": { "light": [], "dark": [seat(0.8)] }, "default": "light" },
            "brand": { "contexts": { "main": [], "festival": [seat(0.2)] }, "default": "main" },
        }), &["theme", "brand"]);
        assert!(css.contains(".light:where([data-brand=\"festival\"] *), .dark:where([data-brand=\"festival\"] *) {\n  --seat: #333333;\n}"), "{css}");
    }

    /// `render/test/modes.test.mjs` tries such rules in a browser.
    #[test]
    fn modes_on_several_elements() {
        let some = |list: &[(&str, &str)]| {
            let token = |v: &str| if v.starts_with('{') { json!(v) } else { json!({ "colorSpace": "srgb", "components": [v.parse::<f64>().unwrap(), 0, 0] }) };
            Value::Object(list.iter().map(|(name, v)| ((*name).to_string(), json!({ "$type": "color", "$value": token(v) }))).collect())
        };
        let make = |selectors: Value, order: [&str; 3]| {
            let of = |name: &str| json!({ "$ref": format!("#/modifiers/{name}") });
            let mut doc = json!({
                "version": "2025-10-01",
                "sets": { "s": { "sources": [some(&[("button", "0.1"), ("ring", "0.2"), ("text", "0.3")])] } },
                "modifiers": {
                    "theme": { "contexts": { "light": [], "dark": [some(&[("ring", "{button}"), ("text", "0.9")])] }, "default": "light" },
                    "brand": { "contexts": { "main": [], "festival": [some(&[("button", "0.5")])] }, "default": "main" },
                    "contrast": { "contexts": { "standard": [], "more": [some(&[("button", "0.6")])] }, "default": "standard" },
                },
                "resolutionOrder": [json!({ "$ref": "#/sets/s" }), of(order[0]), of(order[1]), of(order[2])],
            });
            if !selectors.is_null() {
                doc["modifiers"]["theme"]["$extensions"] = json!({ EXTENSION: { "selectors": selectors } });
            }
            let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().modes();
            css.lines().filter(|l| l.ends_with('{')).map(|l| l.trim().trim_end_matches(" {").to_string()).collect::<Vec<_>>()
        };
        let (more, festival) = ("[data-contrast=\"more\"]", "[data-brand=\"festival\"]");
        let follows = |outer: &str, other: &str, part: &str| format!("{part}:where({outer} *):where(:not({other}, {outer} {other} *))");
        // The ring follows the button in dark, so a part with another button needs it again, but not a light part of a dark page.
        // A brand and more contrast set the same button, and more contrast comes last, also when the system asks for it.
        let want = vec![
            ".light".to_string(),
            ".dark".into(), follows(".dark", ".light", festival), follows(".dark", ".light", more),
            festival.into(),
            "@media (prefers-contrast: more)".into(), format!(":root, {festival}"),
            format!("{more}, {festival}:where({more} *)"),
        ];
        assert_eq!(make(Value::Null, ["theme", "brand", "contrast"]), want);
        // A switch on the page itself keeps the selector of the app, and the page is never inside a part of itself. This one
        // weighs more than the others, so a brand that sets the same names comes with that selector too.
        let switches = json!({ "dark": ["@media (prefers-color-scheme: dark) { :root:not([data-theme=\"light\"]) }", ":root[data-theme=\"dark\"]"], "light": ":root[data-theme=\"light\"]" });
        let rules = make(switches, ["theme", "brand", "contrast"]);
        assert!(rules.starts_with(&[":root[data-theme=\"light\"]".into(), "@media (prefers-color-scheme: dark)".into(), ":root:not([data-theme=\"light\"])".into()]), "{rules:?}");
        assert!(rules.contains(&":root[data-theme=\"dark\"]".into()) && rules.contains(&format!("{festival}:where(:root[data-theme=\"dark\"] *)")), "{rules:?}");
        // Two selectors in one text are two switches.
        assert_eq!(make(json!({ "dark": ".dark, .night", "light": ".light" }), ["theme", "brand", "contrast"]), make(json!({ "dark": [".dark", ".night"], "light": ".light" }), ["theme", "brand", "contrast"]));
    }

    /// `.festival` sets `--ink` in the stylesheet of the app, so names that point at it come again there, in every mode that has its own.
    #[test]
    fn a_part_that_the_app_colours_itself() {
        let some = |list: &[(&str, Value)]| Value::Object(list.iter().map(|(name, v)| ((*name).to_string(), json!({ "$type": "color", "$value": v }))).collect());
        let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [some(&[("ink", grey(0.0)), ("text", json!("{ink}")), ("title", json!("{text}")), ("line", json!("{ink}")), ("page", grey(1.0))])] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [some(&[("ink", grey(1.0)), ("line", grey(0.2)), ("page", grey(0.0))])] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let t = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap();
        let ink = ["--ink".to_string()].into();
        assert_eq!(t.followers(&ink, &|name| name != "--text"), ["--line"], "a name of the app stays as it was, and so does what points at it");
        let names = t.followers(&ink, &|_| true);
        assert_eq!(names, ["--line", "--text", "--title"]);
        let css = Tailwind { own: Own { parts: [(".festival".to_string(), names)].into(), ..Own::default() }, ..t }.modes();
        assert!(css.contains("\n:where(.festival) {\n  --line: var(--ink);\n  --text: var(--ink);\n  --title: var(--text);\n}\n"), "{css}");
        assert!(css.contains("\n.festival:where(.dark *):where(:not(.light, .dark .light *)) {\n  --line: #333333;\n}\n"), "{css}");
        assert_eq!(css.matches(".festival").count(), 2, "{css}");

        // A list is as many parts, and what is asked of the page counts for each of them.
        let t = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap();
        let parts = [(".hero .panel, .footer .panel".to_string(), vec!["--line".to_string()])].into();
        let css = Tailwind { own: Own { parts, ..Own::default() }, ..t }.modes();
        let dark = |part: &str| format!("{part}:where(.dark *):where(:not(.light, .dark .light *))");
        assert!(css.contains("\n:where(.hero .panel, .footer .panel) {\n  --line: var(--ink);\n}\n"), "{css}");
        assert!(css.contains(&format!("\n{}, {} {{\n  --line: #333333;\n}}\n", dark(".hero .panel"), dark(".footer .panel"))), "{css}");
    }

    /// `.festival` changes the colour of paper. The text on a button has that colour too, and the button behind it may stay as it is.
    #[test]
    fn the_text_of_a_button_follows_a_part_only_with_the_button() {
        let color = |v: Value, on: &[&str]| {
            let rules: Vec<Value> = on.iter().map(|path| json!({ "on": format!("{{{path}}}"), "min": 4.5 })).collect();
            json!({ "$type": "color", "$value": v, "$extensions": { EXTENSION: { "contrast": rules } } })
        };
        let grey = |v: f64, alpha: f64| json!({ "colorSpace": "srgb", "components": [v, v, v], "alpha": alpha });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{
                "paper": color(grey(1.0, 1.0), &[]), "fern": color(grey(0.2, 1.0), &[]), "veil": color(grey(0.2, 0.5), &[]), "button": color(json!("{fern}"), &[]),
                "color": { "surface": { "page": color(grey(0.0, 1.0), &[]) } },
                "on-button": color(json!("{paper}"), &["button"]), "title": color(json!("{paper}"), &[]),
                "text": color(json!("{paper}"), &["button", "color.surface.page"]), "hint": color(json!("{paper}"), &["veil"]),
            }] } },
            "modifiers": {}, "resolutionOrder": [{ "$ref": "#/sets/s" }],
        });
        let t = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap();
        let names = |of: &[&str]| t.followers(&of.iter().map(|name| (*name).to_string()).collect(), &|_| true);
        assert_eq!(names(&["--paper"]), ["--hint", "--text", "--title"], "a text for the page, or for something see-through, can be anywhere");
        assert_eq!(names(&["--paper", "--fern"]), ["--button", "--hint", "--on-button", "--text", "--title"]);
        assert_eq!(names(&["--fern"]), ["--button"]);
    }

    /// `--color-line` of the app is on the page only, and its class has `var(--shop-line)`. A dark part of the page changes that one.
    #[test]
    fn a_name_follows_what_the_class_of_the_app_follows() {
        let grey = |v: f64| json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } });
        let to = |path: &str, place: Value| json!({ "$type": "color", "$value": format!("{{{path}}}"), "$extensions": { EXTENSION: place } });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{
                "shop": grey(0.9), "line": to("shop", json!({ "tailwind": "inline", "css": "--color-line" })), "border": to("line", json!({})), "side": to("line", json!({ "tailwind": "none" })),
            }] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "shop": grey(0.2) }] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
        assert!(css.contains("  --color-line: var(--shop);\n") && css.contains("  --border: var(--shop);\n"), "{css}");
        assert!(css.contains("  --side: var(--color-line);\n"), "a line of the app stays as it is\n{css}");
    }

    /// The token follows the other one in every theme, and in the browser each of the two can change alone.
    #[test]
    fn a_variable_can_have_the_value_itself() {
        let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
        let token = |value: Value, own: Value| json!({ "$type": "color", "$value": value, "$extensions": { EXTENSION: own } });
        let doc = |own: Value| json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{
                "moss": token(grey(0.2), json!({})), "main": token(json!("{moss}"), own), "ring": token(json!("{main}"), json!({})),
                "size": { "$type": "dimension", "$value": { "value": 1, "unit": "rem" } },
                "gap": { "$type": "dimension", "$value": "{size}", "$extensions": { EXTENSION: { "calc": "- 2px", "var": false } } },
            }] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "moss": token(grey(0.8), json!({})) }] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let of = |own: Value| Tailwind::new(&Resolver::new(&doc(own), |_| Err("no files".into())).ok().unwrap()).unwrap();
        let lines = |css: &str, name: &str| css.lines().filter_map(|l| Some(l.trim().strip_prefix(name)?.strip_prefix(": ")?.to_string())).collect::<Vec<_>>();
        for (own, main) in [
            (json!({}), vec!["var(--moss);"; 3]), (json!({ "var": false }), vec!["#333333;", "#333333;", "#cccccc;"]),
            (json!({ "var": false, "form": "numbers" }), vec!["0 0% 20%;", "0 0% 20%;", "0 0% 80%;"]),
        ] {
            let t = of(own.clone());
            let css = t.stylesheet();
            assert_eq!(lines(&css, "--main"), main, "{own}: {css}");
            let ring = if own["form"].is_null() { "var(--main);" } else { "hsl(var(--main));" };
            assert!(lines(&css, "--ring").iter().all(|value| value == ring), "{css}");
            let moss = ["--moss".to_string()].into();
            assert_eq!(t.followers(&moss, &|_| true).is_empty(), own != json!({}), "a part with its own moss only changes the names that point at it");
        }
        assert_eq!(lines(&of(json!({})).stylesheet(), "--gap"), ["calc(1rem - 2px);"]);
    }

    #[test]
    fn a_mode_comes_again_on_every_part_that_switches_another_one() {
        let ink = |v: f64| json!({ "ink": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } } });
        for (dark, want) in [
            // As people make themes with shadcn: dark on the page, and a colour with it on the body.
            (".dark .blue", ".dark .blue:where([data-contrast=\"more\"] *)"),
            // Only the system can ask for this one, and more contrast around it still counts.
            ("@media (prefers-color-scheme: dark) { body }", "body:where([data-contrast=\"more\"] *)"),
            // This one weighs more than one class, so more contrast on the same element comes with it.
            (":root.dark", ":root.dark:where([data-contrast=\"more\"])"),
        ] {
            let doc = json!({
                "version": "2025-10-01",
                "sets": { "s": { "sources": [ink(0.2)] } },
                "modifiers": {
                    "theme": { "contexts": { "light": [], "dark": [ink(0.8)] }, "default": "light", "$extensions": { EXTENSION: { "selectors": { "dark": dark } } } },
                    "contrast": { "contexts": { "standard": [], "more": [ink(0.0)] }, "default": "standard" },
                },
                "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/contrast" }],
            });
            let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().modes();
            let rule = css.lines().find(|l| l.starts_with("[data-contrast=\"more\"]")).unwrap_or_default();
            assert!(rule.split(", ").any(|part| part.trim_end_matches(" {") == want || part.starts_with(&format!("{want}:where(:not("))), "{want}\n{css}");
        }
    }

    /// A theme that somebody chose stays when their system asks for dark, whatever the selectors weigh and whichever comes first.
    #[test]
    fn a_third_theme_wins_from_the_system() {
        let ink = |v: f64| json!({ "ink": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } } });
        for order in [["light", "dark", "dim"], ["light", "dim", "dark"]] {
            let contexts: serde_json::Map<String, Value> = order.iter().map(|name| ((*name).into(), if *name == "light" { json!([]) } else { json!([ink(if *name == "dim" { 0.4 } else { 0.8 })]) })).collect();
            let doc = json!({
                "version": "2025-10-01",
                "sets": { "s": { "sources": [ink(0.2)] } },
                "modifiers": { "theme": { "contexts": contexts, "default": "light", "$extensions": { EXTENSION: { "selectors": {
                    "dark": ["@media (prefers-color-scheme: dark) { :root:not(.light) }", ".dark"], "dim": ".dim", "light": ".light",
                } } } } },
                "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
            });
            let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
            assert!(css.contains("@media (prefers-color-scheme: dark) {\n  :root:not(.light):where(:not(.dim)) {\n    --ink: #cccccc;"), "{css}");
        }
    }

    /// Tailwind does not read the font of a text style, so the class needs a line for it, also when the app sets the font.
    #[test]
    fn the_font_of_a_text_style_that_the_app_sets() {
        let css = |keep: &[&str]| {
            let own = Own { keep: keep.iter().map(|k| (*k).to_string()).collect(), ..Own::default() };
            Tailwind { own, ..defaults() }.stylesheet()
        };
        let class = |font: &str| format!("\n@utility text-title-md {{\n  :where(&) {{\n    font-family: {font};\n  }}\n}}\n");
        assert!(css(&[]).contains(&class("var(--text-title-md--font-family)")));
        let font = css(&["--text-title-md--font-family"]);
        assert!(font.contains(&class("var(--text-title-md--font-family, revert-layer)")) && !font.contains("  --text-title-md--font-family:"));
        assert!(!css(&["--text-title-md", "--text-title-md--font-family"]).contains("@utility text-title-md "), "the whole style is the app's");
    }

    #[test]
    fn a_design_of_somebody_else_adds_no_rules_or_code() {
        let write = |name: &str, token: Value, selector: &str| {
            let gap = |v: i64| json!({ "gap": { "$type": "number", "$value": v } });
            let doc = json!({
                "version": "2025-10-01",
                "sets": { "s": { "sources": [{ name: token }, gap(1)] } },
                "modifiers": { "one": {
                    "contexts": { "off": [], "on": [gap(2)] },
                    "default": "off",
                    "$extensions": { EXTENSION: { "selectors": { "on": selector } } },
                } },
                "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/one" }],
            });
            let made = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap());
            made.map(|t| t.stylesheet()).map_err(|p| format!("{}: {}", p[0].path, p[0].message))
        };
        let number = |extensions: Value| json!({ "$type": "number", "$value": 5, "$extensions": { EXTENSION: extensions } });
        let font = |name: &str| json!({ "$type": "fontFamily", "$value": [name, "serif"] });
        for (name, token, selector, want) in [
            ("a\"]+alert(1)+[\"", number(json!({})), ".b", "cannot be a name in CSS"),
            ("Brand Blue", number(json!({})), ".b", "Brand Blue: `--Brand Blue` cannot be a name in CSS"),
            ("a", number(json!({ "css": "--a: 1; } body { color: red } .b { --a" })), ".b", "cannot be a name in CSS"),
            ("a", number(json!({ "unit": "; } body { color: red } .b { --a: 1" })), ".b", "is not a unit"),
            ("a", font("A\"; } body { color: red } .b { --a: \""), ".b", "cannot be the name of a font"),
            ("a", font("var(--b); } body { color: red } .b { --a: (1)"), ".b", "cannot be the name of a font"),
            ("a", number(json!({})), ".b { } body { color: red } .b", "one: `.b { } body { color: red } .b` cannot switch on"),
            ("a", number(json!({})), "@media print { .b { } body { color: red } }", "cannot switch on"),
            ("a", number(json!({})), "@plugin \"./evil.js\"", "cannot switch on"),
        ] {
            let error = write(name, token, selector).unwrap_err();
            assert!(error.contains(want), "{error}");
        }
        for (name, token, selector, want) in [
            ("blå_1", number(json!({ "unit": "%" })), ".tw\\:b[data-x=\"1\"]", ["--blå_1: 5%;", "\n.tw\\:b[data-x=\"1\"] {\n  --gap: 2;\n}"]),
            ("a", font("Bob's Font"), "@media print { :root:not(.b) }", ["--a: \"Bob's Font\", serif;", "\n@media print {\n  :root:not(.b) {\n"]),
            ("a", font("var(--font-inter)"), "@media (width >= 40rem)", ["--a: var(--font-inter), serif;", "\n@media (width >= 40rem) {\n  :root {\n"]),
        ] {
            let css = write(name, token, selector).unwrap();
            want.iter().for_each(|want| assert!(css.contains(want), "missing: {want}\n{css}"));
        }
    }

    /// An app that is light by default can build on a design that is dark by default. The values for dark are in no mode then.
    #[test]
    fn the_usual_theme_can_be_the_one_with_files() {
        let ink = |v: i64| {
            let value = json!({ "colorSpace": "srgb", "components": [v, v, v] });
            json!({
                "ink": { "$type": "color", "$value": value, "$extensions": { EXTENSION: { "tailwind": "theme" } } },
                "text": { "$type": "color", "$value": "{ink}", "$extensions": { EXTENSION: { "tailwind": "inline" } } }
            })
        };
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [ink(1)] } },
            "modifiers": { "theme": { "contexts": { "dark": [], "light": [{ "ink": ink(0)["ink"] }] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
        assert!(css.contains("--ink: #000000;") && css.contains("\n.dark {\n  --ink: #ffffff;\n}"), "{css}");
    }

    #[test]
    fn two_tokens_cannot_be_one_class() {
        let color = |red: i64, extensions: Value| json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": [red, 0, 0] }, "$extensions": { EXTENSION: extensions } });
        let write = |a: Value, b: Value, dark: Value| {
            let doc = json!({
                "version": "2025-10-01",
                "sets": { "s": { "sources": [{ "color": { "surface": { "sunken": a } }, "custom": { "color-muted": b } }] } },
                "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "color": { "surface": { "sunken": dark } } }] }, "default": "light" } },
                "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
            });
            let made = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap());
            made.map(|_| ()).map_err(|p| format!("{}: {}", p[0].path, p[0].message))
        };
        let none = || json!({});
        assert_eq!(write(color(1, none()), color(1, none()), color(1, none())), Ok(()), "the same value is no problem");
        let error = "color.surface.sunken and custom.color-muted are both `--color-muted` in CSS, and have different values";
        for (a, b, dark) in [
            (color(0, none()), color(1, none()), color(0, none())),
            (color(1, none()), color(1, none()), color(0, none())),
        ] {
            assert!(write(a, b, dark).unwrap_err().contains(error));
        }
        // Without a class it is only `--muted`.
        let plain = || color(0, json!({ "tailwind": "none" }));
        assert_eq!(write(plain(), color(1, none()), plain()), Ok(()));
        let error = write(plain(), color(1, json!({ "css": "--muted" })), plain()).unwrap_err();
        assert!(error.contains("both `--muted` in CSS"), "{error}");
    }

    #[test]
    fn helper_lists_the_names_tailwind_merge_does_not_know() {
        let ts = defaults().helper();
        assert!(ts.contains("\"label-md\"") && ts.contains("\"control-md\"") && ts.contains("\"z\": [{ \"z\": [\"dropdown\""), "{ts}");
        assert!(ts.contains("\"border-w-t\": [{ \"border-t\": [\"thick\", \"thin\"] }]") && ts.contains("\"transition\": ["), "{ts}");
        assert!(!ts.contains("line-height"));
    }
}
