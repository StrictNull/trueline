//! Reads the `design` folder of a project that has adopted Trueline.

use crate::component::{Component, Design, contract_name};
use crate::finding::{By, Contrast, Finding, Fix, Level, Status};
use crate::project::{is_ignored, relative};
use crate::rules;
use crate::source::Facts;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use trueline_contracts::words::UNFINISHED;
use trueline_contracts::{Contract, Mode, line, modes};
use trueline_export::tailwind::Tailwind;
use trueline_export::{guide, tailwind3};
use trueline_project::output::{CSS, torn};
use trueline_project::settings::BESIDE;
use trueline_project::{LOCK, Output, SETTINGS as CONFIG, Settings, State, document, shared};
use trueline_tokens::color::Color;
use trueline_tokens::contrast::Option_;
use trueline_tokens::dtcg::{Problem, reference};
use trueline_tokens::names::is_private;
use trueline_tokens::resolver::{Input, Layer, Resolver};
use trueline_tokens::shadcn;

const RESOLVER: &str = "design/tokens.resolver.json";
const CONTRACTS: &str = "design/contracts";
const COPIES: &str = "design/shared/";

#[derive(Debug, Default)]
pub struct Loaded {
    pub design: Design,
    /// Pairs of colours measured in every mode.
    pub pairs: usize,
    pub findings: Vec<Finding>,
    /// The fonts that the text styles ask for first, and where the tokens name them.
    pub fonts: BTreeMap<String, Place>,
    /// Variables that the app goes on setting itself, and a stylesheet with what the tokens say about them.
    pub keep: BTreeSet<String>,
    pub kept: String,
    /// Such as light and dark.
    pub themes: Vec<String>,
    /// What goes on top of a theme and has colours of its own, such as `contrast-more`.
    pub settings: Vec<String>,
    pub faint: Vec<Faint>,
    /// The theme that a page starts with. `None` when the design has only one.
    pub first: Option<String>,
}

/// A pair of colours in the tokens that has too little contrast in one theme.
#[derive(Debug, Clone)]
pub struct Faint {
    /// Its name in the baseline.
    pub name: String,
    pub foreground: String,
    pub background: String,
    /// More than one when it is see-through, because a field has a colour of its own behind its edge.
    pub inks: Vec<Color>,
    pub on: Color,
    pub min: f64,
}

impl Faint {
    /// Whether this is the pair that a browser shows, within what rounding can change.
    pub fn shows(&self, ink: &str, on: &str) -> bool {
        let same = |a: &Color, b: &str| {
            let channels = |c: &Color| c.srgb().map(|v| v * 255.0);
            Color::parse_css(b).is_some_and(|b| channels(a).iter().zip(channels(&b)).all(|(a, b)| (a - b).abs() <= 3.0))
        };
        self.inks.iter().any(|own| same(own, ink)) && same(&self.on, on)
    }
}

/// A file of the app: its path from the app folder, its text, what is in it.
pub type Source<'a> = (&'a str, &'a Facts);

/// Nothing when the project has not adopted Trueline.
pub fn settings(root: &Path) -> Result<Option<Settings>, String> {
    json(root, CONFIG)?.map(Settings::read).transpose()
}

/// The names of the themes, such as `light`, `dark` and `party`. A page has one of them at a time.
pub fn themes(root: &Path, settings: &Settings) -> Vec<String> {
    let doc = document(settings, |name| json(root, &format!("design/{name}"))).unwrap_or_default();
    doc["modifiers"]["theme"]["contexts"].as_object().into_iter().flat_map(|all| all.keys().cloned()).collect()
}

/// The names of what goes on top of a theme, such as `more` and `festival`.
pub fn choices(root: &Path, settings: &Settings) -> Vec<String> {
    let doc = document(settings, |name| json(root, &format!("design/{name}"))).unwrap_or_default();
    let others = doc["modifiers"].as_object().into_iter().flatten().filter(|(name, _)| *name != "theme");
    others.filter_map(|(_, m)| m["contexts"].as_object()).flat_map(|all| all.keys().cloned()).collect()
}

/// The files with contracts, in the order of their names.
fn contracts(root: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(root.join(CONTRACTS)).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = all.filter(|p| p.extension().is_some_and(|e| e == "yaml" || e == "yml")).collect();
    all.sort();
    all
}

pub fn load(root: &Path, settings: &Settings, sources: &[Source], unseen: &BTreeSet<String>) -> Result<Loaded, String> {
    let lock = fs::read_to_string(root.join(LOCK)).ok().map(|text| trueline_project::lock(&text)).transpose()?.unwrap_or_default();
    let mut out = Loaded { findings: copies(root, settings, &lock), ..Loaded::default() };
    // The names tell which components are ours, also when the tokens cannot be read.
    out.design.contracts = contracts(root).iter().map(|p| stem(&relative(root, p)).to_string()).collect();
    if out.findings.iter().any(|f| !root.join(&f.file).is_file()) {
        return Ok(out);
    }
    let doc = document(settings, |name| json(root, &format!("design/{name}")))?;
    let files = Files { root, read: RefCell::default(), order: RefCell::default() };
    let resolver = match Resolver::new(&doc, |f| files.load(f)) {
        Ok(r) => r,
        Err(problems) => {
            out.findings.extend(problems.iter().map(|p| broken((RESOLVER.into(), 1, 1), p)));
            return Ok(out);
        }
    };
    let modes = modes(&resolver).unwrap_or_else(|_| {
        let mut told = BTreeSet::new();
        for input in resolver.inputs() {
            for p in resolver.resolve(&input).map_or_else(|p| vec![p], |tokens| tokens.problems) {
                let place = files.place(&resolver, &input, &p.path);
                if told.insert((place.clone(), p.message.clone())) {
                    out.findings.push(broken(place, &p));
                }
            }
        }
        Vec::new()
    });
    out.themes = resolver.contexts().into_iter().find(|(name, _)| name == "theme").map(|(_, all)| all).unwrap_or_default();
    let has_colors = |doc: &Value| doc["color"].as_object().is_some_and(|all| all.keys().any(|k| !k.starts_with('$')));
    out.settings = resolver.layers().unwrap_or_default().into_iter().filter_map(|(layer, doc)| match layer {
        Layer::Mode(name, context) if name != "theme" && has_colors(&doc) => Some(format!("{name}-{context}")),
        _ => None,
    }).collect();
    if let Some(mode) = modes.first() {
        out.first = mode.input.get("theme").cloned();
        (out.design.colors, out.design.private) = names(mode);
        let first = |v: &Value| v.as_array().map_or(v, |list| &list[0]).as_str().map(str::to_string);
        let of = |kind: &'static str| mode.tokens.tokens.iter().filter(move |(_, t)| t.kind == kind);
        let used: BTreeSet<String> = of("typography").filter_map(|(_, t)| first(&t.value["fontFamily"])).collect();
        for (path, token) in of("fontFamily") {
            if let Some(name) = first(&token.value).filter(|n| used.contains(n)) {
                out.fonts.entry(name).or_insert_with(|| files.place(&resolver, &mode.input, path));
            }
        }
    }
    components(root, settings, sources, modes.first(), &mut out)?;
    let place = |mode: &Mode, path: &str| files.place(&resolver, &mode.input, path);
    contrast(&modes, unseen, &place, &mut out);
    if let Some(mode) = modes.first() {
        out.findings.extend(advice(mode, &|path| place(mode, path)));
    }
    if !modes.is_empty() {
        generated(root, settings, &settings.outputs(&resolver)?, &lock, &mut out);
        out.keep = settings.react().map(|t| t.keep.iter().cloned().collect()).unwrap_or_default();
        if !out.keep.is_empty() {
            let is_three = settings.tailwind() == 3;
            let mut all = Tailwind::unchecked(&resolver, is_three).map_err(trueline_project::explain)?;
            out.kept = if is_three { tailwind3::section(&mut all) } else { all.stylesheet() };
        }
    }
    Ok(out)
}

fn json(root: &Path, name: &str) -> Result<Option<Value>, String> {
    let path = root.join(name);
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
    trueline_project::json(&text).map(Some).map_err(|e| format!("{name} {e}"))
}

/// Copies of shared designs: still the same, and of the designs that the settings name.
fn copies(root: &Path, settings: &Settings, lock: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    for source in &settings.extends {
        for (path, state) in shared::faults(root, source, lock) {
            let (rule, message) = match state {
                State::Edited => ("generated-edited", format!(
                    "This file is a copy from the shared design {source}. Someone changed it here, and the next `trueline sync` would \
                     undo that. Change it there, or give this app its own value in design/tokens, then run `trueline sync`.",
                )),
                State::Missing => ("generated-stale", format!("This copy from the shared design {source} is missing. Run `trueline sync`.")),
                _ => ("generated-stale", format!("The settings name the shared design {source}, and this copy is of another one. Run `trueline sync`.")),
            };
            let file = format!("design/{}/{path}", shared::folder(&source.name));
            out.push(finding(rule, (file.clone(), 1, 1), file, message));
        }
    }
    out
}

/// The typeface behind a name: `Archivo Variable` and `Archivo Expanded` are both Archivo.
fn typeface(name: &str) -> &str {
    let name = name.strip_suffix(" Variable").unwrap_or(name);
    let widths = ["Condensed", "Expanded", "Narrow"].iter().find_map(|w| name.strip_suffix(w)?.strip_suffix(' '));
    let name = widths.unwrap_or(name);
    ["Semi", "Extra", "Ultra"].iter().find_map(|w| widths.and(name.strip_suffix(w)?.strip_suffix(' '))).unwrap_or(name)
}

/// What designers agree on about the text styles: two fonts, no thin letters, and text to read that is large enough.
fn advice(mode: &Mode, place: &dyn Fn(&str) -> Place) -> Vec<Finding> {
    // Code and numbers under each other need a font of their own.
    let is_code = |path: &str| path.split('.').any(|part| matches!(part, "code" | "mono"));
    let first = |v: &Value| v.as_array().map_or(v, |list| &list[0]).as_str().map(str::to_string);
    let styles = || mode.tokens.tokens.iter().filter(|(path, t)| t.kind == "typography" && !is_code(path));
    let mut out = Vec::new();
    let mut add = |rule, path: &str, found: String, message: String| {
        let mut f = finding(rule, place(path), found, message);
        (f.level, f.fix) = (Level::Warn, Fix::by(By::Person));
        out.push(f);
    };
    let mut fonts: BTreeMap<String, (usize, &str)> = BTreeMap::new();
    // Not every font with a name, because a design can have one that no text style uses.
    for (name, path) in styles().filter_map(|(path, t)| Some((first(&t.value["fontFamily"])?, path))) {
        fonts.entry(typeface(&name).to_string()).or_insert((0, path.as_str())).0 += 1;
    }
    let mut fonts: Vec<_> = fonts.into_iter().collect();
    fonts.sort_by_key(|(_, (uses, _))| std::cmp::Reverse(*uses));
    if let Some((_, (_, path))) = fonts.get(2) {
        let names: Vec<&str> = fonts.iter().map(|(name, _)| name.as_str()).collect();
        let message = format!("This design has {} fonts, without the one for code. Use one for headings and one for text, or one for both.", names.len());
        add("font-count", path, names.join(", "), message);
    }
    for (path, t) in styles() {
        let size = |unit: &str| t.value["fontSize"]["value"].as_f64().filter(|_| t.value["fontSize"]["unit"] == unit);
        let Some(px) = size("px").or(size("rem").map(|n| n * 16.0)) else { continue };
        let weight = &t.value["fontWeight"];
        let weight = weight.as_f64().or(match weight.as_str() {
            Some("thin" | "hairline") => Some(100.0),
            Some("extra-light" | "ultra-light") => Some(200.0),
            Some("light") => Some(300.0),
            _ => None,
        });
        if let Some(weight) = weight.filter(|w| *w < 300.0 || *w < 400.0 && px < 24.0) {
            let message = format!("Letters with weight {weight} at {px} px are hard to read for many people. Use weight 400 or more.");
            add("thin-text", path, path.clone(), message);
        }
        if path == "type.body.md" && px < 16.0 {
            add("body-size", path, path.clone(), format!("Normal reading text is {px} px here. Use at least 16 px, and a smaller style for tables and notes."));
        }
    }
    out
}

/// What is wrong with a value in a copy cannot be put right in that file.
pub fn say_where_from(settings: &Settings, findings: &mut [Finding]) {
    for f in findings.iter_mut().filter(|f| !f.rule.starts_with("generated-")) {
        let name = f.file.strip_prefix(COPIES).and_then(|rest| rest.split('/').next());
        if let Some(source) = settings.extends.iter().find(|s| Some(s.name.as_str()) == name) {
            f.message += &format!(
                " The value comes from the shared design {source}. Change it there, or give this app its own value in design/tokens, \
                 then run `trueline sync`.",
            );
        }
    }
}

/// The token files, and the order in which a mode puts them on top of each other.
struct Files<'a> {
    root: &'a Path,
    read: RefCell<BTreeMap<String, (String, Value)>>,
    order: RefCell<Vec<String>>,
}

impl Files<'_> {
    fn load(&self, name: &str) -> Result<Value, String> {
        self.order.borrow_mut().push(name.to_string());
        if let Some((_, v)) = self.read.borrow().get(name) {
            return Ok(v.clone());
        }
        let text = fs::read_to_string(self.root.join("design").join(name)).map_err(|e| e.to_string())?;
        let value = trueline_project::json(&text).map_err(|e| format!("the file {e}"))?;
        self.read.borrow_mut().insert(name.to_string(), (text, value.clone()));
        Ok(value)
    }

    /// File, line and column of the token that applies in a mode: the last file that sets it wins.
    fn place(&self, resolver: &Resolver, input: &Input, path: &str) -> Place {
        self.order.borrow_mut().clear();
        // Only fails for a file that cannot be read, and then the files before it still count.
        let _ = resolver.merged(input);
        let read = self.read.borrow();
        let find = |name: &String| {
            let text = &read.get(name)?.0;
            let (line, column) = rules::position(text, offset(text, path)?);
            Some((format!("design/{name}"), line, column))
        };
        self.order.borrow().iter().rev().find_map(find).unwrap_or((RESOLVER.into(), 1, 1))
    }
}

/// Where the key of a JSON path such as `color.text.muted` starts.
fn offset(json: &str, path: &str) -> Option<usize> {
    let (mut open, mut text, mut start) = (Vec::<String>::new(), String::new(), 0);
    let mut chars = json.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                (text, start) = (String::new(), i);
                while let Some((_, c)) = chars.next().filter(|(_, c)| *c != '"') {
                    text.extend(if c == '\\' { chars.next().map(|(_, c)| c) } else { Some(c) });
                }
            }
            ':' => {
                let parents = open.iter().skip(1).map(|p| format!("{p}.")).collect::<String>();
                if format!("{parents}{text}") == path {
                    return Some(start);
                }
            }
            '{' | '[' => open.push(std::mem::take(&mut text)),
            '}' | ']' => {
                open.pop();
            }
            // An object in a list has no name of its own.
            ',' => text.clear(),
            _ => {}
        }
    }
    None
}

pub type Place = (String, usize, usize);

fn finding(rule: &'static str, (file, line, column): Place, found: impl Into<String>, message: impl Into<String>) -> Finding {
    Finding {
        rule, level: Level::Block, status: Status::New, file, line, column, found: found.into(), message: message.into(), wcag: None,
        fix: Fix::by(By::Agent), contrast: None,
    }
}

fn broken(place: Place, p: &Problem) -> Finding {
    finding("token-invalid", place, &p.path, format!("This token cannot be used: {}.", p.message))
}

type Names = (BTreeMap<String, String>, BTreeMap<String, Vec<String>>);

/// The class names of the colours, and those of the raw values behind them.
fn names(mode: &Mode) -> Names {
    let (mut colors, mut private) = Names::default();
    for (path, token) in mode.tokens.tokens.iter().filter(|(_, t)| t.kind == "color") {
        if is_private(path) {
            private.entry(path.split('.').skip(1).collect::<Vec<_>>().join("-")).or_default();
            continue;
        }
        let Some(name) = guide::name(path, token) else { continue };
        if let Some(raw) = reference(&token.source).filter(|r| is_private(r)) {
            private.entry(raw.split('.').skip(1).collect::<Vec<_>>().join("-")).or_default().push(name.clone());
        }
        colors.insert(name, path.clone());
    }
    (colors, private)
}

fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.split('.').next().unwrap_or(name)
}

fn is_component(file: &str) -> bool {
    file.ends_with(".tsx") || file.ends_with(".jsx")
}

/// Reads the contracts and finds the component of each.
fn components(root: &Path, settings: &Settings, sources: &[Source], mode: Option<&Mode>, out: &mut Loaded) -> Result<(), String> {
    let folders = settings.targets.iter().map(|t| t.components.as_str()).filter(|f| !f.is_empty());
    let folders: Vec<String> = folders.map(|f| format!("{}/", f.trim_start_matches("./").trim_end_matches('/'))).collect();
    // No contract is about a part of Trueline's components that stands beside the one of the project.
    let beside: Vec<String> = folders.iter().map(|f| format!("{f}{BESIDE}/")).collect();
    let is_beside = |file: &str| beside.iter().any(|f| file.starts_with(f));
    let is_ours = |file: &str| is_component(file) && folders.iter().any(|f| file.starts_with(f)) && !is_beside(file);
    let named: Vec<(&Source, String)> = sources.iter().filter(|(f, _)| is_component(f)).map(|s| (s, contract_name(s.0))).collect();
    let find = |name: &str, fits: &dyn Fn(&str) -> bool| named.iter().map(|(s, _)| *s).find(|(f, _)| stem(f) == name && fits(f));
    // `PriceTag/index.tsx` can do no more than pass on what is in `PriceTag/PriceTag.tsx`.
    let find_like = |name: &str, fits: &dyn Fn(&str) -> bool| {
        let all: Vec<&Source> = named.iter().filter(|(s, own)| *own == contract_name(name) && fits(s.0)).map(|(s, _)| *s).collect();
        all.iter().find(|s| !s.1.elements.is_empty()).or(all.first()).copied()
    };
    // The folder for shared components first, then any other component with the same name. `product-card` is also `ProductCard.tsx`.
    let is_other = |file: &str| file.contains("components/") && !is_beside(file);
    let component = |name: &str| find(name, &is_ours).or_else(|| find(name, &is_other)).or_else(|| find_like(name, &is_ours)).or_else(|| find_like(name, &is_other));
    let imported = |import: &str| match import.rsplit('/').nth(1) {
        Some(BESIDE) => find(stem(import), &is_beside),
        _ => component(stem(import)),
    };
    for path in contracts(root) {
        let file = relative(root, &path);
        let name = stem(&file).to_string();
        let yaml = fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
        let mut report = |p: &Problem| {
            let found = if p.path.is_empty() { &name } else { &p.path };
            out.findings.push(finding("contract-invalid", (file.clone(), line(&yaml, &p.path), 1), found, &p.message));
        };
        let contract = match Contract::parse(&yaml) {
            Ok(c) => c,
            Err(problems) => {
                problems.iter().for_each(&mut report);
                continue;
            }
        };
        if contract.name != name {
            report(&Problem::new("name", format!("The file is called {name}, so the name has to be `{name}` too.")));
        }
        if contract.summary == UNFINISHED {
            report(&Problem::new("summary", "This is still the draft. Say what the component is for, and what to use instead when it does not fit."));
        }
        if let Some(mode) = mode {
            contract.validate(&mode.tokens).iter().for_each(&mut report);
        }
        let Some((source, _)) = component(&name) else { continue };
        out.design.components.insert((*source).to_string(), Component { contract, file, borrowed: BTreeSet::new() });
    }
    for (file, facts) in sources.iter().filter(|(f, facts)| is_ours(f) && !facts.elements.is_empty()) {
        // For Tailwind 3 there are no components, and no brief to write one from.
        let name = contract_name(file);
        if settings.tailwind() >= 4 && !out.design.contracts.iter().any(|c| contract_name(c) == name) {
            let mut f = finding("contract-missing", ((*file).to_string(), 1, 1), &name, format!(
                "This component has no contract, so nothing says what it should look like. Run `trueline new {name}`, or write {CONTRACTS}/{name}.yaml.",
            ));
            f.level = Level::Warn;
            out.findings.push(f);
        }
        // A dialog that renders a button shows the colours of that button.
        let others = facts.imports.iter().filter_map(|i| imported(i));
        let used: BTreeSet<String> = others.flat_map(|(_, f)| out.design.colors_in(f)).collect();
        if let Some(c) = out.design.components.get_mut(*file) {
            c.borrowed = used;
        }
    }
    Ok(())
}

/// A pair of colour tokens that has to be readable.
struct Pair {
    foreground: String,
    background: String,
    ratio: f64,
    min: f64,
    options: Vec<Option_>,
    note: String,
}

/// Measures what the tokens and the contracts say must be readable, in every mode.
fn contrast(modes: &[Mode], unseen: &BTreeSet<String>, place: &dyn Fn(&Mode, &str) -> Place, out: &mut Loaded) {
    // A pair usually fails in the same way when another setting changes too. So each theme gets the worst.
    let mut failing: Vec<(&str, &Mode, Pair)> = Vec::new();
    // Tomorrow another setting can be the worst for these two, so it is not in the name.
    let name = |p: &Pair, theme: &str| format!("{} on {} ({theme})", p.foreground, p.background);
    let mut told = BTreeSet::new();
    for mode in modes {
        let theme = mode.input.get("theme").map_or("default", String::as_str);
        let (declared, mistakes) = mode.tokens.contrast("color.surface.page");
        for p in mistakes {
            // A mode keeps the rules of the token, so there the same mistake comes again.
            if told.insert((p.path.clone(), p.message.clone())) {
                out.findings.push(finding("token-invalid", place(mode, &p.path), &p.path, format!("The contrast of this token cannot be measured: {}.", p.message)));
            }
        }
        let mut pairs: Vec<Pair> = declared
            .into_iter()
            .map(|p| Pair { foreground: p.foreground, background: p.background, ratio: p.ratio, min: p.min, options: p.options, note: String::new() })
            .collect();
        for c in out.design.components.values() {
            pairs.extend(c.contract.measure(mode).into_iter().map(|m| Pair {
                note: format!(" The contract of {} needs this for {}.", c.contract.name, m.pair.part),
                foreground: m.pair.foreground, background: m.pair.background, ratio: m.ratio, min: m.pair.min, options: m.options,
            }));
        }
        // Too faint for text says it all, also when a component has the same two for an icon.
        let mut most: BTreeMap<(String, String), f64> = BTreeMap::new();
        for p in &pairs {
            let needs = most.entry((p.foreground.clone(), p.background.clone())).or_default();
            *needs = needs.max(p.min);
        }
        pairs.retain(|p| {
            let key = (p.foreground.clone(), p.background.clone());
            most.get(&key) == Some(&p.min) && most.remove(&key).is_some()
        });
        for p in &pairs {
            let needs = out.design.measured.entry((p.foreground.clone(), p.background.clone())).or_default();
            *needs = needs.max(p.min);
        }
        out.pairs += pairs.len();
        let page = mode.tokens.color("color.surface.page").map_or(Color::WHITE, |c| c.over(&Color::WHITE));
        for p in pairs.into_iter().filter(|p| p.ratio < p.min) {
            if let (Some(ink), Some(on)) = (mode.tokens.color(&p.foreground), mode.tokens.color(&p.background)) {
                let on = on.over(&page);
                let surfaces = mode.tokens.tokens.keys().filter(|path| ink.alpha < 1.0 && path.starts_with("color.surface."));
                let behind = surfaces.filter_map(|path| Some(mode.tokens.color(path)?.over(&page)));
                let inks = std::iter::once(on).chain(behind).map(|fill| ink.over(&fill)).collect();
                let (foreground, background) = (p.foreground.clone(), p.background.clone());
                out.faint.push(Faint { name: name(&p, theme), foreground, background, inks, on, min: p.min });
            }
            let is_same = |(of, _, o): &&mut (&str, &Mode, Pair)| *of == theme && (&o.foreground, &o.background, o.min) == (&p.foreground, &p.background, p.min);
            match failing.iter_mut().find(is_same) {
                Some(found) if p.ratio < found.2.ratio => *found = (theme, mode, p),
                Some(_) => {}
                None => failing.push((theme, mode, p)),
            }
        }
    }
    // Of the backgrounds of a colour, the worst first.
    failing.sort_by(|(a, _, p), (b, _, q)| (a, &p.foreground).cmp(&(b, &q.foreground)).then(p.ratio.total_cmp(&q.ratio)));
    for (theme, mode, p) in failing {
        let hidden = unseen.contains(theme);
        let certain = shadcn::is_certain(&p.foreground);
        let (rule, wcag) = if p.min >= 4.5 { ("contrast-text", "1.4.3 AA") } else { ("contrast-ui", "1.4.11 AA") };
        let mut message = format!("Contrast is {:.2}:1 and needs {}:1.{}", p.ratio, p.min, p.note);
        if !certain {
            message += rules::BORDER_NOTE;
        }
        if hidden {
            message += &rules::unseen_note(theme);
        }
        let mut f = finding(rule, place(mode, &p.foreground), format!("{} on {} ({})", p.foreground, p.background, mode.name), message);
        f.level = if certain && !hidden { Level::Block } else { Level::Warn };
        f.wcag = Some(wcag);
        f.contrast = Some(Contrast { ratio: p.ratio, group: Some(format!("{} ({theme})", p.foreground)), name: Some(name(&p, theme)) });
        f.fix = Some(Fix { by: By::Person, replace: None, options: p.options });
        out.findings.push(f);
    }
}

/// Files that Trueline wrote: still the same, and still what the tokens say.
fn generated(root: &Path, settings: &Settings, outputs: &BTreeMap<String, Output>, lock: &Value, out: &mut Loaded) {
    for (path, output) in outputs {
        let now = fs::read(root.join(path)).ok().map(|text| String::from_utf8_lossy(&text).into_owned());
        let known = lock["generated"][path].as_str();
        // The class helper needs two packages, and comes with the first component.
        if now.is_none() && known.is_none() && settings.react().is_some_and(|t| t.helper == *path) {
            continue;
        }
        // Of a stylesheet that the app had, only a part is ours.
        let what = if matches!(output, Output::Section(_)) { "the generated part of this file" } else { "this file" };
        let start = format!("{}{}", what[..1].to_uppercase(), &what[1..]);
        // The app works without a guide for agents, so nobody has to stop because git does not bring it.
        if now.is_none() && path.ends_with(".md") && is_ignored(root, path) {
            let message = "Git ignores this file, so a new copy of the project does not have it. Run `trueline sync` to write it.";
            let mut f = finding("generated-stale", (path.clone(), 1, 1), path, message);
            f.level = Level::Warn;
            out.findings.push(f);
            continue;
        }
        // `sync` does not write over a file of somebody else.
        if known.is_none() && now.as_deref().is_some_and(|now| output.is_theirs(now)) {
            let message = "Trueline writes a file with this name, and somebody else wrote this one. Rename it, and run `trueline sync`.";
            out.findings.push(finding("generated-stale", (path.clone(), 1, 1), path, message));
            continue;
        }
        let torn = now.as_deref().filter(|_| matches!(output, Output::Section(_))).and_then(|now| torn(now, CSS));
        if let Some(why) = torn {
            out.findings.push(finding("generated-edited", (path.clone(), 1, 1), path, format!("This file {why}, and run `trueline sync`.")));
            continue;
        }
        let (rule, message) = match output.state(now.as_deref(), known) {
            State::Fresh => continue,
            State::Missing => ("generated-stale", format!("{start} is missing. Run `trueline sync` to write it.")),
            State::Edited => (
                "generated-edited",
                format!(
                    "Someone changed {what} by hand, and the next `trueline sync` would undo that. Make the change in design/tokens, then \
run `trueline sync`."
                ),
            ),
            State::Stale => ("generated-stale", format!("{start} no longer matches the tokens. Run `trueline sync`.")),
        };
        out.findings.push(finding(rule, (path.clone(), 1, 1), path, message));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_line_of_a_token() {
        let json = r#"{
  "color": {
    "$type": "color",
    "text": {
      "muted": { "$value": "a: \"b\"", "list": [{ "color": 1 }, { "text": 2 }] },
      "link": { "$value": "{color.text.muted}" }
    }
  },
  "text": { "muted": 1 }
}"#;
        let line = |path: &str| offset(json, path).map(|o| rules::position(json, o));
        assert_eq!(line("color.text.muted"), Some((5, 7)));
        assert_eq!(line("color.text.link"), Some((6, 7)));
        assert_eq!(line("text.muted"), Some((9, 13)));
        assert_eq!(line("color.text"), Some((4, 5)));
        assert_eq!(line("color.text.gone"), None);
    }
}
