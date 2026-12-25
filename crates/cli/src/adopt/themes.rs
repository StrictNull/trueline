//! Makes the other themes follow what the app decided, and keeps their text readable.

use super::document::{at, put, remove};
use super::{CHOSEN, EDGE, LINK, MARKER, SEMANTIC, Themes};
use crate::design::project::resolver;
use crate::look::purpose::{self, CARD, MAIN, MUTED, OVERLAY, PAGE, TEXT};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use trueline_tokens::Color;
use trueline_tokens::contrast::{ratio, ratio_on};
use trueline_tokens::dtcg::{Pair, Tokens, reference};
use trueline_tokens::resolver::{Input, Resolver};

pub(super) fn resolve(r: &Resolver, input: &Input) -> Result<Tokens, String> {
    r.resolve(input).map_err(|p| format!("{}: {}", p.path, p.message))
}

/// Hover and pressed colours for the colours of the app. Apps like these use the colour at 90% over the page.
pub(super) fn follow(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    let mut found: Vec<(String, Vec<(String, Value)>)> = Vec::new();
    {
        let r = resolver(files)?;
        for (input, file, decided) in themes {
            let all = resolve(&r, input)?;
            if let Some(p) = all.problems.first() {
                return Err(format!("the imported theme does not fit together. {}: {}", p.path, p.message));
            }
            let get = |path: &str| all.color(path);
            let Some(page) = get("color.surface.page") else { continue };
            let mut out: Vec<(String, Value)> = Vec::new();
            // As it is written, because rounding can take the last bit of contrast away.
            let mix = |c: &Color, amount: f64, below: &Color| {
                let mixed = Color { alpha: amount, ..*c }.over(below);
                Color::parse_css(&mixed.hex()).unwrap_or(mixed)
            };
            // A colour that moves away from its text always stays readable.
            let away = |text: &Color, bg: &Color| if text.oklch()[0] > bg.oklch()[0] { Color::BLACK } else { Color::WHITE };
            // As far as the text on it stays readable, or as weak as it was.
            let reads = |fg: &Color, c: &Color, before: &Color| ratio(fg, c) >= ratio(fg, before).min(4.5);
            let steps = |to: &Color, amount: f64, from: &Color| [1.0, 0.7, 0.45].map(|part| mix(to, amount * part, from));
            // On white there is nothing further away from the text, and then a button that reacts matters more.
            let retreat = |fg: &Color, from: &Color, amount: f64| {
                Some(mix(&away(fg, from), amount, from)).filter(|c| purpose::distance(c, from) >= 0.01).unwrap_or_else(|| mix(fg, amount, from))
            };
            let nearer = |fg: &Color, from: &Color, amount: f64| steps(fg, amount, from).into_iter().find(|c| reads(fg, c, from)).unwrap_or_else(|| retreat(fg, from, amount));
            // What comes after the colour under the pointer: further in the same direction. When the text has no room there it is the
            // usual one, or one on the way back.
            let beyond = |fg: &Color, rest: &Color, hover: &Color, usual: &Color| {
                let is_lighter = |a: &Color, b: &Color| a.oklch()[0] > b.oklch()[0];
                let mut ways = [(*fg, 0.08), (away(fg, hover), 0.12)];
                if is_lighter(hover, rest) != is_lighter(fg, hover) {
                    ways.reverse();
                }
                let shows = |c: &Color| purpose::distance(c, rest).min(purpose::distance(c, hover));
                let [on, back] = ways.map(|(to, amount)| [1.0, 2.0].map(|part| steps(&to, amount * part, hover)).concat());
                let half = mix(rest, 0.5, hover);
                let all: Vec<Color> = on.into_iter().chain([*usual]).chain(back).chain([half]).filter(|c| reads(fg, c, hover)).collect();
                let best = all.iter().find(|c| shows(c) >= 0.02).or_else(|| all.iter().max_by(|a, b| shows(a).total_cmp(&shows(b))));
                best.copied().filter(|c| purpose::distance(c, hover) >= 0.01).unwrap_or_else(|| retreat(fg, hover, 0.12))
            };
            // The text on a colour of the app: its own, or whichever is readable there when it has no name for that.
            let mut text = |path: String, bg: &Color| {
                let own = get(&path).unwrap_or(Color::BLACK);
                if decided.contains(&path) || ratio(&own, bg) >= 4.5 {
                    return own;
                }
                let sides = ["primitive.neutral.0", "primitive.neutral.950"].map(|p| (p, get(p).unwrap_or(Color::BLACK)));
                let (step, best) = sides.into_iter().max_by(|(_, a), (_, b)| ratio(a, bg).total_cmp(&ratio(b, bg))).expect("there are two");
                out.push((path, json!(format!("{{{step}}}"))));
                best
            };
            let mut new: Vec<(String, Color)> = Vec::new();
            for name in ["primary", "secondary", "danger"] {
                let path = |slot: &str| format!("color.action.{name}.{slot}");
                let Some(bg) = get(&path("bg")).filter(|_| decided.contains(&path("bg"))) else { continue };
                let bg = bg.over(&page);
                let rest = text(path("fg"), &bg);
                let fg = get(&path("fg-hover")).filter(|_| decided.contains(&path("fg-hover"))).unwrap_or(rest);
                // A pale colour would disappear in the page, so it goes towards its text instead. Where the text would be hard to read on
                // that, it goes along, unless the app decides one of the two.
                let is_pale = ratio(&bg, &page) < 1.3;
                let goes_along = is_pale && !["bg-hover", "fg-hover"].iter().any(|slot| decided.contains(&path(slot)));
                // These are new here, so they may not make the text harder to read.
                let shows = |c: &Color| (c.oklch()[0] - bg.oklch()[0]).abs() >= 0.01;
                let still = |c: Color, amount: f64| if shows(&c) && ratio(&fg, &c) >= 4.5 { c } else { mix(&away(&fg, &bg), amount, &bg) };
                let [hover, mut pressed] = match (goes_along, is_pale) {
                    (true, _) => [0.06, 0.12].map(|amount| mix(&fg, amount, &bg)),
                    (_, true) => [0.06, 0.12].map(|amount| nearer(&fg, &bg, amount)),
                    _ => [still(mix(&bg, 0.9, &page), 0.06), still(mix(&bg, 0.8, &page), 0.12)],
                };
                let reads_on_both = |text: &Color| ratio(text, &hover).min(ratio(text, &pressed)) >= 4.5;
                if goes_along && !reads_on_both(&fg) {
                    let to = away(&bg, &fg);
                    new.push((path("fg-hover"), (1..20).map(|i| mix(&to, f64::from(i) * 0.05, &fg)).find(reads_on_both).unwrap_or(to)));
                }
                if let Some(own) = get(&path("bg-hover")).filter(|_| decided.contains(&path("bg-hover"))) {
                    let own = own.over(&page);
                    let [rest, now, then] = [bg, own, pressed].map(|c| c.oklch()[0]);
                    let turns = (now - rest).abs() >= 0.01 && (then - now) * (now - rest) < 0.0;
                    // With another text under the pointer, the colour below it is what goes on while the button is pressed. A colour
                    // that is nearly the one under the pointer would not show that anything happens, and one that hides the text is worse.
                    if turns || purpose::distance(&pressed, &own) < 0.025 || !reads(&fg, &pressed, &own) || !is_pale && decided.contains(&path("fg-hover")) {
                        pressed = beyond(&fg, &bg, &own, &pressed);
                    }
                }
                new.extend([(path("bg-hover"), hover), (path("bg-pressed"), pressed)]);
            }
            let quiet = |slot: &str| format!("color.action.ghost.{slot}");
            if let Some(hover) = get(&quiet("bg-hover")).filter(|_| decided.contains(&quiet("bg-hover"))) {
                let hover = hover.over(&page);
                let fg = text(quiet("fg-hover"), &hover);
                let towards = mix(&fg, 0.08, &hover);
                let spoils = ratio(&fg, &towards) < 4.5 && ratio(&fg, &hover) >= 4.5;
                new.push((quiet("bg-pressed"), if spoils { mix(&away(&fg, &hover), 0.08, &hover) } else { towards }));
            }
            out.extend(new.into_iter().filter(|(path, _)| !decided.contains(path)).map(|(path, color)| (path, color.to_token())));
            // Text of the app can be weaker than Trueline's supporting text, which would then stand out more.
            let strength = |path: &str| get(path).map_or(0.0, |c| ratio(&c.over(&page), &page));
            if decided.contains(TEXT) && !decided.contains(MUTED) && strength(MUTED) > strength(TEXT) {
                out.push((MUTED.into(), json!(format!("{{{TEXT}}}"))));
            }
            found.push((file.clone(), out));
        }
    }
    let base: BTreeMap<String, Value> = found.first().map(|(_, l)| l.iter().cloned().collect()).unwrap_or_default();
    let usual = |path: &String| Some((path.clone(), at(&files[SEMANTIC], &format!("{path}.$value"))?.clone()));
    let usual: Vec<(String, Value)> = base.keys().filter(|path| path.ends_with(".fg-hover")).filter_map(usual).collect();
    for (i, (file, list)) in found.into_iter().enumerate() {
        let doc = files.get_mut(&file).ok_or("a mode has no file")?;
        // The text that goes along with a pale button in the first theme says nothing about the button in another one.
        for (path, value) in usual.iter().filter(|(path, _)| i > 0 && !list.iter().any(|(own, _)| own == path)) {
            if at(doc, &format!("{path}.$value")).is_none() {
                put(doc, &format!("{path}.$value"), value.clone());
            }
        }
        for (path, value) in list {
            if path.ends_with(".fg-hover") && value.is_object() {
                put(doc, &format!("{path}.$description"), json!("Text under the pointer and while it is pressed. Made from the text of the button, so change both together."));
            }
            if i > 0 && base.get(&path) == Some(&value) {
                remove(doc, &path);
            } else {
                put(doc, &format!("{path}.$value"), value);
            }
        }
    }
    Ok(())
}

/// The ramp of the palette that a colour comes from, unless the app decides it. True when it names the step itself.
fn ramp(raw: &Value, path: &str, decided: &BTreeSet<String>) -> Option<(String, bool)> {
    // The brand has the colour of the main button.
    if path == EDGE && !decided.contains(EDGE) {
        return Some(("brand".into(), true));
    }
    let mut path = path.to_string();
    for step in 0..8 {
        let to = reference(&at(raw, &path).filter(|_| !decided.contains(&path))?["$value"])?.to_string();
        if let Some((ramp, _)) = to.strip_prefix("primitive.").and_then(|p| p.split_once('.')) {
            return Some((ramp.to_string(), step == 0));
        }
        path = to;
    }
    None
}

/// The next colour of Trueline's own that is not readable in a theme, and the nearest step of its ramp that is.
fn unreadable(files: &BTreeMap<String, Value>, input: &Input, decided: &BTreeSet<String>, tried: &BTreeSet<String>) -> Result<Option<(String, Option<String>)>, String> {
    let r = resolver(files)?;
    let (all, raw) = (resolve(&r, input)?, r.merged(input).map_err(|p| format!("{}: {}", p.path, p.message))?);
    let page = all.color("color.surface.page").map_or(Color::WHITE, |c| c.over(&Color::WHITE));
    let (pairs, _) = all.contrast("color.surface.page");
    let sides = pairs.iter().filter(|p| !p.passes()).flat_map(|p| [&p.foreground, &p.background]);
    let ours = sides.filter(|p| !tried.contains(*p)).filter_map(|p| Some((p.clone(), ramp(&raw, p, decided)?)));
    // One that only follows another colour comes last, because that one may move too.
    let Some((path, (own, _))) = ours.min_by_key(|(_, (_, direct))| !direct) else { return Ok(None) };
    let steps = |ramp: &str| -> Vec<(String, Color)> {
        let names = at(&raw, &format!("primitive.{ramp}")).and_then(Value::as_object).into_iter().flatten().map(|(step, _)| format!("primitive.{ramp}.{step}"));
        names.filter_map(|name| all.color(&name).map(|c| (name, c))).collect()
    };
    let shows = |p: &Pair, fg: &Color, bg: &Color| ratio_on(fg, bg, &page) >= p.min;
    // What is written on this colour and nowhere else can still go from white to black.
    let has_text = |p: &Pair, bg: &Color| {
        let is_only_here = p.background == path && pairs.iter().all(|other| other.foreground != p.foreground || other.background == path);
        let text = ramp(&raw, &p.foreground, decided).filter(|_| is_only_here && !tried.contains(&p.foreground));
        text.is_some_and(|(ramp, _)| steps(&ramp).iter().any(|(_, fg)| shows(p, fg, bg)))
    };
    let passes = |c: &Color, with_text: bool| {
        let side = |name: &String| if *name == path { Some(*c) } else { all.color(name) };
        let mut mine = pairs.iter().filter(|p| p.foreground == path || p.background == path);
        mine.all(|p| side(&p.foreground).zip(side(&p.background)).is_some_and(|(fg, bg)| shows(p, &fg, &bg)) || with_text && has_text(p, c))
    };
    let (all_steps, now) = (steps(&own), all.color(&path));
    let away = |c: &Color| now.map_or(0.0, |n| (n.oklch()[0] - c.oklch()[0]).abs());
    let from = (0..all_steps.len()).min_by(|a, b| away(&all_steps[*a].1).total_cmp(&away(&all_steps[*b].1))).unwrap_or(0);
    // A light surface does not become black because the quiet text of the app is weak on all of them.
    let is_surface = pairs.iter().all(|p| p.foreground != path);
    let is_dark = |c: &Color| c.oklch()[0] < 0.5;
    let stays = |c: &Color| !is_surface || now.is_none_or(|now| is_dark(c) == is_dark(&now)) || is_dark(c) == is_dark(&page);
    let near = |with_text: bool| (0..all_steps.len()).filter(|i| stays(&all_steps[*i].1) && passes(&all_steps[*i].1, with_text)).min_by_key(|i| i.abs_diff(from));
    let step = near(false).or_else(|| near(true)).map(|i| all_steps[i].0.clone());
    Ok(Some((path, step)))
}

/// What Trueline adds has to be readable on the colours of the app, and its palette was made for other ones.
/// The colours of the app stay as they are, readable or not.
pub(super) fn readable(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    for (input, file, decided) in themes {
        let mut tried = BTreeSet::new();
        while let Some((path, step)) = unreadable(files, input, decided, &tried)? {
            if let Some(step) = step {
                put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{path}.$value"), json!(format!("{{{step}}}")));
            }
            tried.insert(path);
        }
    }
    Ok(())
}

/// A chosen row has to show on a page, on a card and in a menu. An app can have the very colour there that the palette gives to what is
/// chosen, and then the next step of the palette takes over. The palette of a nearly black button has none that fits in a dark theme, and
/// the greys do.
pub(super) fn chosen(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    let mut found = Vec::new();
    let r = resolver(files)?;
    for (input, file, decided) in themes.iter().filter(|(_, _, decided)| !decided.contains(CHOSEN)) {
        let (all, raw) = (resolve(&r, input)?, r.merged(input).map_err(|p| format!("{}: {}", p.path, p.message))?);
        let (Some(now), Some((ramp, _))) = (all.color(CHOSEN), ramp(&raw, CHOSEN, decided)) else { continue };
        let page = all.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        let around: Vec<Color> = [PAGE, CARD, OVERLAY].iter().filter_map(|path| all.color(path)).map(|c| c.over(&page)).collect();
        // Nobody sees less than this.
        let shows = |c: &Color| around.iter().all(|on| purpose::distance(c, on) >= 0.02);
        if shows(&now) {
            continue;
        }
        let (pairs, _) = all.contrast("color.surface.page");
        let reads = |c: &Color| pairs.iter().filter(|p| p.background == CHOSEN).all(|p| all.color(&p.foreground).is_some_and(|fg| ratio_on(&fg, c, &page) >= p.min.min(p.ratio)));
        let nearest = |ramp: &str| {
            let steps = at(&raw, &format!("primitive.{ramp}")).and_then(Value::as_object).into_iter().flatten().map(|(step, _)| format!("primitive.{ramp}.{step}"));
            let fits = steps.filter_map(|name| all.color(&name).map(|c| (name, c))).filter(|(_, c)| shows(c) && reads(c));
            fits.min_by(|(_, a), (_, b)| purpose::distance(a, &now).total_cmp(&purpose::distance(b, &now)))
        };
        found.extend(nearest(&ramp).or_else(|| nearest("neutral")).map(|(step, _)| (file, step)));
    }
    drop(r);
    for (file, step) in found {
        put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{CHOSEN}.$value"), json!(format!("{{{step}}}")));
    }
    Ok(())
}

/// Whether links can have the colour of the main button in every theme. One that only has another button, such as an accent, can lie
/// over a dark page as well as over a light one.
fn links_can_follow(files: &BTreeMap<String, Value>, themes: &Themes) -> Result<bool, String> {
    let r = resolver(files)?;
    let all = themes.iter().map(|(input, ..)| resolve(&r, input)).collect::<Result<Vec<_>, _>>()?;
    let page = |theme: &Tokens| theme.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
    let accents = all.iter().zip(themes).skip(1).filter(|(theme, (_, _, decided))| decided.contains(MAIN) && !decided.contains(LINK) && page(theme).hex() == page(&all[0]).hex());
    Ok(accents.filter_map(|(theme, _)| theme.color(MAIN)).all(|button| all.iter().all(|under| {
        let (pairs, _) = under.contrast(PAGE);
        pairs.iter().filter(|p| p.foreground == LINK).all(|p| under.color(&p.background).is_some_and(|on| ratio_on(&button, &on, &page(under)) >= p.min))
    })))
}

/// Marks, such as the line under a chosen tab, have the colour of the main button of the app wherever that shows well enough. Links
/// that have it already change along with it.
pub(super) fn marks(files: &mut BTreeMap<String, Value>, themes: &Themes) -> Result<(), String> {
    let links_follow = links_can_follow(files, themes)?;
    for (input, file, decided) in themes.iter().filter(|(_, _, decided)| decided.contains(MAIN)) {
        let all = resolve(&resolver(files)?, input)?;
        if links_follow && !decided.contains(LINK) && all.color(LINK).zip(all.color(MAIN)).is_some_and(|(link, button)| link.hex() == button.hex()) {
            put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{LINK}.$value"), json!(format!("{{{MAIN}}}")));
        }
        if decided.contains(MARKER) {
            continue;
        }
        let page = all.color("color.surface.page").map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        let Some(button) = all.color(MAIN) else { continue };
        let (pairs, _) = all.contrast("color.surface.page");
        let shows = |p: &Pair| all.color(&p.background).is_some_and(|on| ratio_on(&button, &on, &page) >= p.min);
        if pairs.iter().filter(|p| p.foreground == MARKER).all(shows) {
            put(files.get_mut(file).ok_or("a mode has no file")?, &format!("{MARKER}.$value"), json!(format!("{{{MAIN}}}")));
        }
    }
    Ok(())
}
