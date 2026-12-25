//! Which step of which range each semantic colour uses, in light and in dark mode.
//!
//! The templates give every colour its usual step. The recipe changes some of them, and `repair` moves
//! any text, line or icon that is not readable to the nearest step that is.

use crate::paint::{limit, oklch};
use crate::palette::{Palette, value};
use crate::vision::Views;
use crate::{Lines, MainAction, Recipe, Surfaces};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trueline_tokens::contrast::ratio;
use trueline_tokens::dtcg::reference;
use trueline_tokens::{Color, EXTENSION};

/// Lines, icons and focus rings, in every recipe: WCAG 1.4.11.
const SHAPES: f64 = 3.0;
/// How different is different enough for the next chart colour, where 1 is easy to tell apart. Asking
/// for less at first can leave more room for the last ones, so each is tried.
const ENOUGH: [f64; 4] = [1.6, 1.3, 1.1, 0.95];

#[derive(Debug, Clone, PartialEq)]
enum Source {
    Step(String, u16),
    Token(String),
    Fixed(Color),
}

fn step(ramp: &str, step: u16) -> Source {
    Source::Step(ramp.into(), step)
}

fn token(path: &str) -> Source {
    Source::Token(path.into())
}

struct Rule {
    text: String,
    on: String,
    min: f64,
}

/// A filled area with text on it, and what happens to it under the pointer.
struct Fill {
    rest: u16,
    hover: u16,
    pressed: u16,
    text: Source,
}

pub struct Scheme<'p> {
    palette: &'p Palette,
    dark: bool,
    /// Contrast that text needs.
    text: f64,
    tokens: BTreeMap<String, Source>,
    rules: Vec<Rule>,
}

/// Calls `f` for every token under `node`.
fn walk(node: &Value, path: &str, f: &mut impl FnMut(&str, &Value)) {
    if node.get("$value").is_some() {
        return f(path, node);
    }
    for (key, child) in node.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('$')) {
        walk(child, &format!("{path}.{key}"), f);
    }
}

pub fn at_mut<'v>(root: &'v mut Value, path: &str) -> &'v mut Value {
    path.split('.').fold(root, |v, key| &mut v[key])
}

fn at<'v>(root: &'v Value, path: &str) -> &'v Value {
    path.split('.').fold(root, |v, key| &v[key])
}

impl<'p> Scheme<'p> {
    /// Reads the usual colours from the merged token file of one theme.
    fn read(file: &Value, palette: &'p Palette, dark: bool, text: f64) -> Self {
        let (mut tokens, mut rules) = (BTreeMap::new(), Vec::new());
        walk(&file["color"], "color", &mut |path, node| {
            let source = match reference(&node["$value"]) {
                Some(to) => match to.strip_prefix("primitive.").and_then(|p| p.split_once('.')) {
                    Some((ramp, s)) => step(ramp, s.parse().unwrap_or_default()),
                    None => token(to),
                },
                None => Source::Fixed(Color::from_token(&node["$value"]).unwrap_or(Color::BLACK)),
            };
            tokens.insert(path.to_string(), source);
            for rule in node["$extensions"][EXTENSION]["contrast"].as_array().into_iter().flatten() {
                if let (Some(on), Some(min)) = (reference(&rule["on"]), rule["min"].as_f64()) {
                    rules.push(Rule { text: path.into(), on: on.into(), min });
                }
            }
        });
        Self { palette, dark, text, tokens, rules }
    }

    fn set(&mut self, path: &str, source: Source) {
        self.tokens.insert(path.into(), source);
    }

    fn step(&self, ramp: &str, step: u16) -> Color {
        let found = self.palette.ramps.get(ramp).and_then(|r| r.iter().find(|(s, _)| *s == step));
        found.map_or(Color::BLACK, |(_, c)| *c)
    }

    fn color(&self, source: &Source) -> Color {
        match source {
            Source::Step(ramp, s) => self.step(ramp, *s),
            Source::Token(path) => self.at(path),
            Source::Fixed(c) => *c,
        }
    }

    fn at(&self, path: &str) -> Color {
        self.tokens.get(path).map_or(Color::BLACK, |s| self.color(s))
    }

    fn page(&self) -> Color {
        self.at("color.surface.page")
    }

    /// Lowest contrast of a colour on the page and on cards.
    fn on_surfaces(&self, color: &Color) -> f64 {
        ratio(color, &self.page()).min(ratio(color, &self.at("color.surface.raised")))
    }

    /// Light or dark text for a step, whichever is readable, with steps for hover and pressed on which
    /// it stays readable.
    fn fill(&self, ramp: &str, rest: u16) -> Option<Fill> {
        let steps = self.palette.ramps.get(ramp)?;
        let at = steps.iter().position(|(s, _)| *s == rest)?;
        let choices = [step("neutral", 0), step("neutral", 950), Source::Fixed(oklch(0.0, 0.0, 0.0))];
        let text = choices.into_iter().find(|t| ratio(&self.color(t), &steps[at].1) >= self.text)?;
        let ink = self.color(&text);
        let two = |down: bool| -> Option<[u16; 2]> {
            let next = |by: usize| steps.get(if down { at + by } else { at.checked_sub(by)? });
            let [a, b] = [next(1)?, next(2)?];
            [a, b].iter().all(|(_, c)| ratio(&ink, c) >= self.text).then_some([a.0, b.0])
        };
        // Away from the page first, so the area stands out more, not less.
        let [hover, pressed] = two(!self.dark).or_else(|| two(self.dark))?;
        Some(Fill { rest, hover, pressed, text })
    }

    fn set_action(&mut self, name: &str, ramp: &str, fill: &Fill) {
        let path = |slot: &str| format!("color.action.{name}.{slot}");
        self.set(&path("bg"), step(ramp, fill.rest));
        self.set(&path("bg-hover"), step(ramp, fill.hover));
        self.set(&path("bg-pressed"), step(ramp, fill.pressed));
        self.set(&path("fg"), fill.text.clone());
    }

    fn surfaces(&mut self, recipe: &Recipe) {
        let plain = ["page", "raised", "overlay", "sunken", "field"];
        // Hover must show on the page as well as on cards.
        let (ramp, steps, [hover, pressed]) = match (recipe.surfaces, self.dark) {
            (Surfaces::Flat, _) | (Surfaces::Layered, true) => return,
            (Surfaces::Layered, false) => ("neutral", [100, 0, 0, 200, 0], [200, 300]),
            (Surfaces::Tinted, false) => ("tint", [50, 0, 0, 100, 0], [200, 300]),
            (Surfaces::Tinted, true) => ("tint", [950, 900, 900, 800, 900], [800, 700]),
        };
        for (name, s) in plain.iter().zip(steps) {
            self.set(&format!("color.surface.{name}"), step(if s == 0 { "neutral" } else { ramp }, s));
        }
        self.set("color.action.ghost.bg-hover", step(ramp, hover));
        self.set("color.action.ghost.bg-pressed", step(ramp, pressed));
        if recipe.surfaces == Surfaces::Tinted {
            let card = self.tokens["color.surface.raised"].clone();
            self.set("color.sidebar.bg", card.clone());
            self.set("color.sidebar.accent", step(ramp, hover));
            self.set("color.action.secondary.bg", card);
            self.set("color.action.secondary.bg-hover", step(ramp, hover));
            self.set("color.action.secondary.bg-pressed", step(ramp, pressed));
        }
    }

    fn lines(&mut self, recipe: &Recipe) {
        let tinted = recipe.surfaces == Surfaces::Tinted;
        let source = match (recipe.border.lines, self.dark) {
            (Lines::Faint | Lines::Normal, true) if tinted => step("tint", 800),
            (Lines::Faint, false) if recipe.surfaces == Surfaces::Flat => step("neutral", 100),
            (Lines::Faint, true) => step("neutral", 900),
            (Lines::Faint | Lines::Normal, false) => step("neutral", 200),
            (Lines::Normal, true) => step("neutral", 800),
            (Lines::Strong, false) => step("neutral", 400),
            (Lines::Strong, true) => step("neutral", 600),
            (Lines::Ink, _) => token("color.text.default"),
        };
        if recipe.border.lines == Lines::Ink {
            for path in ["color.border.strong", "color.border.control", "color.action.primary.border", "color.action.danger.border"] {
                self.set(path, source.clone());
            }
        }
        self.set("color.border.default", source.clone());
        self.set("color.sidebar.border", source);
    }

    fn main_action(&mut self, recipe: &Recipe, notes: &mut Vec<String>) {
        let (name, own) = (recipe.brand.hex(), self.palette.brand_step);
        let brand = self.step("brand", own);
        if recipe.main_action == MainAction::Ink {
            let rest = if self.dark { 50 } else { 900 };
            if let Some(mut fill) = self.fill("neutral", rest) {
                if self.dark {
                    (fill.hover, fill.pressed) = (200, 300);
                } else {
                    (fill.hover, fill.pressed) = (800, 700);
                }
                self.set_action("primary", "neutral", &fill);
            }
            return;
        }
        let steps = &self.palette.ramps["brand"];
        let index = |s: u16| steps.iter().position(|(x, _)| *x == s).unwrap_or(0);
        let mut order: Vec<u16> = steps.iter().map(|(s, _)| *s).collect();
        order.sort_by_key(|s| index(*s).abs_diff(index(own)));
        let visible = |s: u16| !self.dark || self.on_surfaces(&self.step("brand", s)) >= SHAPES;
        let hidden = !visible(own);
        let Some(fill) = order.into_iter().filter(|s| visible(*s)).find_map(|s| self.fill("brand", s)) else { return };
        let way = if index(fill.rest) > index(own) { "darker" } else { "lighter" };
        self.set_action("primary", "brand", &fill);

        let white = ratio(&Color::WHITE, &brand);
        if hidden {
            let least = show(self.on_surfaces(&brand));
            notes.push(format!("In dark mode buttons use a {way} step of your brand colour, because {name} is only {least} on dark surfaces."));
        } else if fill.rest != own {
            let mode = if self.dark { "In dark mode buttons" } else { "Buttons" };
            let (best, need) = (show(white.max(ratio(&Color::BLACK, &brand))), self.text);
            notes.push(format!("{mode} use a {way} step than {name}. Text on that colour reaches {best} at most, and you asked for {need}:1."));
        } else if fill.text != step("neutral", 0) && !self.dark {
            notes.push(format!("White text on {name} would be {}, so the text on your brand colour is dark.", show(white)));
        }
    }

    /// Marks, such as the line under a chosen tab, have the colour of the main button, and so has the edge
    /// of that button. Where the button itself is too faint for that, both get the nearest step that is not.
    fn mark(&mut self, recipe: &Recipe, notes: &mut Vec<String>) {
        let button = "color.action.primary.bg";
        let (Some(Source::Step(ramp, rest)), Some(needs)) = (self.tokens.get(button).cloned(), self.needs().remove(button)) else { return };
        let Some(s) = self.nearest(&ramp, rest, |c| passes(c, &needs)).filter(|s| *s != rest) else { return };
        for path in ["color.marker", "color.action.primary.border"] {
            if self.tokens.get(path) == Some(&token(button)) {
                self.set(path, step(&ramp, s));
            }
        }
        let color = self.step(&ramp, rest);
        let on_page = ratio(&color, &self.page());
        if !self.dark && on_page < SHAPES {
            // A button can have another step than the brand colour itself.
            let is_brand = ramp == "brand" && rest == self.palette.brand_step;
            let name = if is_brand { recipe.brand.hex() } else { format!("The colour of the buttons, {},", color.hex()) };
            // With the strongest lines the edge of the button has the colour of text.
            let has_edge = self.tokens.get("color.action.primary.border") == self.tokens.get("color.marker");
            let how = if has_edge { "buttons get a darker edge, and marks get that colour too" } else { "marks get a darker colour" };
            notes.push(format!("{name} is hard to see on the page, at {}, so {how}.", show(on_page)));
        }
    }

    /// The brand colour itself where it is readable, or else the usual step.
    fn links(&mut self, notes: &mut Vec<String>) {
        let own = self.palette.brand_step;
        let brand = self.step("brand", own);
        let needs = self.needs();
        let [link, focus] = ["color.text.link", "color.focus.ring"].map(|path| {
            let fits = needs.get(path).is_some_and(|n| passes(&brand, n));
            if fits {
                self.set(path, step("brand", own));
            }
            fits
        });
        let what = match (link, focus) {
            (false, false) => "Links and the focus ring use",
            (false, true) => "Links use",
            (true, false) => "The focus ring uses",
            _ => return,
        };
        let (mode, way) = if self.dark { ("In dark mode ", "lighter") } else { ("", "darker") };
        let what = if self.dark { what.replacen(&what[..1], &what[..1].to_lowercase(), 1) } else { what.into() };
        let on_page = ratio(&brand, &self.page());
        let why = if on_page < if link { SHAPES } else { self.text } {
            format!("the brand colour itself is {} on the page", show(on_page))
        } else {
            "the brand colour itself is too faint on some backgrounds".into()
        };
        notes.push(format!("{mode}{what} a {way} step, because {why}."));
    }

    /// The second colour marks what is chosen, and is the second colour in charts.
    fn accent(&mut self) {
        for path in ["color.surface.selected", "color.text.on-selected", "color.selection.bg"] {
            if let Some(Source::Step(_, s)) = self.tokens.get(path) {
                self.set(path, step("accent", *s));
            }
        }
    }

    /// Strong fills for each status. They differ in lightness as well as hue, so they can be told apart
    /// from each other and from the brand without seeing red and green.
    fn statuses(&mut self, notes: &mut Vec<String>) {
        // The steps that suit each status, best first.
        let usual: [(&str, &str, [u16; 6]); 4] = if self.dark {
            [
                ("danger", "red", [600, 500, 700, 400, 800, 300]), ("warning", "amber", [300, 400, 200, 500, 600, 100]),
                ("success", "green", [500, 400, 600, 300, 700, 800]), ("info", "blue", [500, 400, 600, 300, 700, 800]),
            ]
        } else {
            [
                ("danger", "red", [600, 700, 500, 800, 400, 900]), ("warning", "amber", [300, 400, 200, 500, 600, 100]),
                ("success", "green", [600, 500, 700, 400, 800, 300]), ("info", "blue", [600, 500, 700, 400, 800, 300]),
            ]
        };
        let options = usual.map(|(_, ramp, steps)| {
            // The danger colour is also the edge of a field with a mistake.
            let seen = steps.into_iter().filter(|s| ramp != "red" || self.on_surfaces(&self.step(ramp, *s)) >= SHAPES);
            let fills = seen.filter_map(|s| Some((Views::new(&self.step(ramp, s)), self.fill(ramp, s)?)));
            fills.collect::<Vec<_>>()
        });
        // The brand as this theme shows it.
        let brand = ["color.action.primary.bg", "color.focus.ring"].map(|path| Views::new(&self.at(path)));

        // Every combination. Being easy to tell apart weighs most, and then staying close to the usual steps.
        let mut best: (f64, [usize; 4]) = (f64::MAX, [0; 4]);
        let mut pick = [0; 4];
        loop {
            let chosen: Vec<&Views> = brand.iter().chain(options.iter().zip(pick).filter_map(|(o, i)| Some(&o.get(i)?.0))).collect();
            // A status is easier to mistake for another status than for the brand, so that counts for more.
            let pairs = (2..chosen.len()).flat_map(|i| (0..i).map(move |j| (i, j, if j < 2 { 1.4 } else { 1.0 })));
            // Squared, so that one pair that looks alike costs more than a few that are a bit close.
            let alike: f64 = pairs.map(|(i, j, ease)| (1.0 - chosen[i].apart(chosen[j]) * ease).max(0.0).powi(2)).sum();
            // The danger colour is also a button, so it is the last to move.
            let moved = 3 * pick[0] * pick[0] + pick.iter().map(|i| i * i).sum::<usize>();
            let cost = alike + 0.004 * moved as f64;
            if cost < best.0 {
                best = (cost, pick);
            }
            let Some(slot) = (0..4).find(|i| pick[*i] + 1 < options[*i].len()) else { break };
            pick[slot] += 1;
            pick[..slot].fill(0);
        }
        for (((name, ramp, _), fills), i) in usual.iter().zip(&options).zip(best.1) {
            let Some((_, fill)) = fills.get(i) else { continue };
            self.set(&format!("color.status.{name}.solid"), step(ramp, fill.rest));
            self.set(&format!("color.status.{name}.on-solid"), fill.text.clone());
            if *name == "danger" {
                self.set_action(name, ramp, fill);
            }
        }
        if brand[0].apart(&Views::new(&self.at("color.status.danger.solid"))) < 0.5 {
            let mode = if self.dark { "In dark mode your" } else { "Your" };
            notes.push(format!("{mode} main button and the delete button look much the same. A main button in ink sets them apart."));
        }
    }

    /// Eight colours that stay apart for everyone, starting with the brand.
    fn charts(&mut self) {
        let (page, raised) = (self.page(), self.at("color.surface.raised"));
        let visible = |c: &Color| ratio(c, &page).min(ratio(c, &raised)) >= SHAPES;
        let usual = if self.dark { 400 } else { 600 };
        let first = |ramp: &str, own: u16| {
            let from = if visible(&self.step(ramp, own)) { own } else { usual };
            step(ramp, self.nearest(ramp, from, visible).unwrap_or(from))
        };
        let mut chosen = vec![first("brand", self.palette.brand_step)];
        let mut seen = vec![Views::new(&self.color(&chosen[0]))];
        if let Some(accent) = self.palette.accent_step.map(|s| first("accent", s)) {
            let views = Views::new(&self.color(&accent));
            if views.apart(&seen[0]) >= 1.0 {
                chosen.push(accent);
                seen.push(views);
            }
        }
        let lightness: &[f64] = if self.dark { &[0.7, 0.62, 0.55, 0.78, 0.86] } else { &[0.6, 0.53, 0.46, 0.66, 0.38] };
        let strength = self.palette.character.max(0.75);
        let mut pool: Vec<(Color, Views)> = Vec::new();
        for l in lightness {
            for h in (0..360).step_by(15).map(f64::from) {
                let c = oklch(*l, (strength * limit(*l, h)).min(0.2), h);
                if visible(&c) && c.components[1] >= 0.07 {
                    pool.push((c, Views::new(&c)));
                }
            }
        }
        let tries = ENOUGH.map(|enough| spread(&seen, &pool, 8 - chosen.len(), enough));
        let best = tries.into_iter().reduce(|best, next| if next.0 > best.0 { next } else { best });
        chosen.extend(best.into_iter().flat_map(|(_, picks)| picks).map(|i| Source::Fixed(pool[i].0)));
        for (i, source) in chosen.into_iter().enumerate() {
            self.set(&format!("color.chart.{}", i + 1), source);
        }
        for (name, status) in [("positive", "success"), ("negative", "danger")] {
            if let Some(Source::Step(ramp, s)) = self.tokens.get(&format!("color.status.{status}.solid")).cloned() {
                let s = self.nearest(&ramp, s, visible).unwrap_or(s);
                self.set(&format!("color.chart.{name}"), Source::Step(ramp, s));
            }
        }
    }

    /// The step closest to `from` that passes.
    fn nearest(&self, ramp: &str, from: u16, passes: impl Fn(&Color) -> bool) -> Option<u16> {
        let steps = self.palette.ramps.get(ramp)?;
        let at = steps.iter().position(|(s, _)| *s == from)?;
        let fits = steps.iter().enumerate().filter(|(_, (_, c))| passes(c));
        fits.min_by_key(|(i, _)| i.abs_diff(at)).map(|(_, (s, _))| *s)
    }

    /// What each colour has to be readable on. A token that points to another one asks it of that one.
    fn needs(&self) -> BTreeMap<String, Vec<(Color, f64)>> {
        let mut out: BTreeMap<String, Vec<(Color, f64)>> = BTreeMap::new();
        for rule in &self.rules {
            let mut path = &rule.text;
            while let Some(Source::Token(next)) = self.tokens.get(path) {
                path = next;
            }
            out.entry(path.clone()).or_default().push((self.at(&rule.on).over(&self.page()), rule.min));
        }
        out
    }

    /// Moves every colour that is too faint for one of its backgrounds.
    fn repair(&mut self) {
        for (path, needs) in self.needs() {
            let Some(Source::Step(ramp, from)) = self.tokens.get(&path).cloned() else { continue };
            let passes = |c: &Color| passes(c, &needs);
            if passes(&self.step(&ramp, from)) {
                continue;
            }
            let found = self.nearest(&ramp, from, passes).map(|s| step(&ramp, s));
            let ink = || self.nearest("neutral", if self.dark { 50 } else { 950 }, passes).map(|s| step("neutral", s));
            if let Some(source) = found.or_else(ink) {
                self.set(&path, source);
            }
        }
    }

    /// Everything the recipe says about colour, for one theme.
    pub fn new(recipe: &Recipe, palette: &'p Palette, file: &Value, dark: bool, notes: &mut Vec<String>) -> Self {
        let mut me = Self::read(file, palette, dark, recipe.contrast.text());
        me.surfaces(recipe);
        me.lines(recipe);
        if me.dark {
            me.set("color.surface.selected", step("brand", 950));
        }
        me.main_action(recipe, notes);
        if palette.accent_step.is_some() {
            me.accent();
        }
        me.mark(recipe, notes);
        me.links(notes);
        me.statuses(notes);
        me.charts();
        me.repair();
        me
    }

    /// Writes the light theme into `semantic.json`.
    pub fn write(&self, semantic: &mut Value) {
        for (path, source) in &self.tokens {
            at_mut(semantic, path)["$value"] = written(source);
        }
    }

    /// Writes the dark theme into `modes/dark.json`: what is there already, and what differs from light.
    pub fn write_over(&self, light: &Self, mode: &mut Value) {
        for (path, source) in &self.tokens {
            if !at(mode, path).is_null() || light.tokens.get(path) != Some(source) {
                at_mut(mode, path)["$value"] = written(source);
            }
        }
    }
}

fn passes(color: &Color, needs: &[(Color, f64)]) -> bool {
    needs.iter().all(|(on, min)| ratio(color, on) >= *min)
}

/// Picks colours that differ from `seen` and from each other. Returns the smallest difference as well.
/// Where several differ enough, the first in the pool wins.
fn spread(seen: &[Views], pool: &[(Color, Views)], count: usize, enough: f64) -> (f64, Vec<usize>) {
    let distance = |views: &Views| seen.iter().map(|s| s.apart(views)).fold(f64::MAX, f64::min);
    let mut nearest: Vec<f64> = pool.iter().map(|(_, views)| distance(views)).collect();
    let (mut least, mut picks) = (f64::MAX, Vec::new());
    for _ in 0..count {
        let Some(pick) = (0..pool.len()).rev().max_by(|a, b| nearest[*a].min(enough).total_cmp(&nearest[*b].min(enough))) else { break };
        least = least.min(nearest[pick]);
        picks.push(pick);
        for (d, (_, views)) in nearest.iter_mut().zip(pool) {
            *d = d.min(views.apart(&pool[pick].1));
        }
    }
    (least, picks)
}

fn written(source: &Source) -> Value {
    match source {
        Source::Step(ramp, s) => json!(format!("{{primitive.{ramp}.{s}}}")),
        Source::Token(path) => json!(format!("{{{path}}}")),
        Source::Fixed(c) => value(c),
    }
}

/// `2.1:1`, rounded down so that a failing ratio never looks like a passing one.
fn show(ratio: f64) -> String {
    format!("{}:1", (ratio * 10.0).floor() / 10.0)
}

/// What to say about hues that moved to stay clear of the brand.
pub fn moved(palette: &Palette) -> Option<String> {
    let use_of = |name: &str| match name {
        "green" => "success",
        "amber" => "warnings",
        "red" => "errors",
        "blue" => "information",
        _ => "visited links",
    };
    let list: Vec<&str> = palette.moved.iter().map(|n| use_of(n)).collect();
    let (last, rest) = list.split_last()?;
    let what = if rest.is_empty() { format!("colour for {last}") } else { format!("colours for {} and {last}", rest.join(", ")) };
    Some(format!("The {what} moved a little, to stay different from your brand colour."))
}
