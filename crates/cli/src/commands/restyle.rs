//! `trueline restyle`: another design for a project that has one already.

use crate::adopt::{MADE_FROM, NOT_THESE, SHRINKS};
use crate::app::App;
use crate::commands::check::print_options;
use crate::commands::diff::{self, Pair, contracts, measure, modes};
use crate::design::entries::{Entry, all, put};
use crate::design::project::{self, New, Project, RESOLVER, sources};
use crate::look::purpose::MAIN;
use crate::commands::sync::Update;
use crate::design::values::{plain, show};
use crate::count;
use crate::design::shared;
use crate::app::styles;
use clap::Args;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use trueline_check::project::loads;
use trueline_contracts::{Contract, Mode};
use trueline_contracts::words::suggest;
use trueline_recipe::{Paint, Recipe, presets};
use trueline_tokens::dtcg::{self, Tokens};
use trueline_tokens::resolver::{Input, Resolver};
use trueline_tokens::EXTENSION;

#[derive(Args)]
pub struct RestyleArgs {
    /// A code from the editor on the website, or a preset such as `poster`
    code: String,
    /// Show what would change, and write nothing
    #[arg(long)]
    dry_run: bool,
}

const PRIMITIVE: &str = "tokens/primitive.json";
const SEMANTIC: &str = "tokens/semantic.json";
const DARK: &str = "tokens/modes/dark.json";

/// Free fonts that Fontsource has, with the weights it has them in, in hundreds.
const FONTS: [(&str, &str); 37] = [
    ("Archivo", "123456789"), ("Atkinson Hyperlegible Next", "2345678"), ("Bitter", "123456789"), ("Bricolage Grotesque", "2345678"),
    ("DM Sans", "123456789"), ("Figtree", "3456789"), ("Fira Code", "34567"), ("Fraunces", "123456789"), ("Geist", "123456789"),
    ("Geist Mono", "123456789"), ("IBM Plex Mono", "1234567"), ("IBM Plex Sans", "1234567"), ("IBM Plex Serif", "1234567"),
    ("Inter", "123456789"), ("JetBrains Mono", "12345678"), ("Lato", "13479"), ("Lora", "4567"), ("Manrope", "2345678"),
    ("Martian Mono", "12345678"), ("Merriweather", "3456789"), ("Montserrat", "123456789"), ("Newsreader", "2345678"),
    ("Nunito", "23456789"), ("Open Sans", "345678"), ("Oswald", "234567"), ("Outfit", "123456789"), ("Playfair Display", "456789"),
    ("Plus Jakarta Sans", "2345678"), ("Poppins", "123456789"), ("Public Sans", "123456789"), ("Roboto", "123456789"),
    ("Roboto Mono", "1234567"), ("Source Sans 3", "23456789"), ("Source Serif 4", "23456789"), ("Space Grotesk", "34567"),
    ("Space Mono", "47"), ("Work Sans", "123456789"),
];

fn find<'e>(list: &'e [Entry], path: &str) -> Option<&'e Entry> {
    list.iter().find(|e| e.path == path)
}

/// Removes a token, and the groups that are empty without it.
fn remove(doc: &mut Value, path: &str) {
    let Some(group) = doc.as_object_mut() else { return };
    match path.split_once('.') {
        None => _ = group.shift_remove(path),
        Some((key, rest)) => {
            let Some(child) = group.get_mut(key) else { return };
            remove(child, rest);
            if child.as_object().is_some_and(|c| c.keys().all(|k| k.starts_with('$'))) {
                group.shift_remove(key);
            }
        }
    }
}

/// Where a project keeps what a recipe makes.
struct Places {
    /// Files that apply in every mode.
    base: Vec<String>,
    /// The default theme is the dark one.
    dark_first: bool,
    /// The file of the opposite theme, and the mode it belongs to.
    other: Option<(String, Input)>,
    /// Files of other modes that a recipe makes too, with a mode in which they apply.
    modes: Vec<(String, Input)>,
}

fn is_dark(tokens: &Tokens) -> bool {
    tokens.color("color.surface.page").is_some_and(|c| c.oklch()[0] < 0.5)
}

impl Places {
    fn new(project: &Project, resolver: &Resolver, recipe: &BTreeMap<String, Value>) -> Result<Self, String> {
        let doc = &project.files[RESOLVER];
        let in_modes = sources(&doc["modifiers"]);
        let base: Vec<String> = project.files.keys().filter(|f| *f != RESOLVER && !in_modes.contains(f)).cloned().collect();
        if let Some(name) = [PRIMITIVE, SEMANTIC].iter().find(|f| !base.iter().any(|b| b == *f)) {
            return Err(format!("design/{RESOLVER} does not name {name}, where a new design goes. Add it to the sets and try again"));
        }
        let usual = resolver.inputs().swap_remove(0);
        let dark_first = is_dark(&diff::mode(resolver, usual.clone())?.tokens);
        let (mut other, mut modes) = (None, Vec::new());
        for (modifier, contexts) in resolver.contexts() {
            for context in contexts.iter().filter(|c| usual.get(&modifier) != Some(c)) {
                let Some(file) = sources(&doc["modifiers"][&modifier]["contexts"][context]).into_iter().next() else { continue };
                let mut input = usual.clone();
                input.insert(modifier.clone(), context.clone());
                if modifier != "theme" {
                    if recipe.contains_key(&file) {
                        modes.push((file, input));
                    }
                    continue;
                }
                let is_opposite = is_dark(&diff::mode(resolver, input.clone())?.tokens) != dark_first;
                if is_opposite && (other.is_none() || matches!(context.as_str(), "dark" | "light")) {
                    other = Some((file, input));
                }
            }
        }
        Ok(Self { base, dark_first, other, modes })
    }

    /// What a recipe says for the base, and for each file of a mode.
    fn arrange(&self, recipe: &BTreeMap<String, Value>) -> Laid {
        let file = |name: &str| recipe.get(name).map(all).unwrap_or_default();
        let (mut base, dark) = (file(PRIMITIVE), file(DARK));
        let light = file(SEMANTIC);
        let of_light: Vec<Entry> = dark.iter().filter_map(|d| find(&light, &d.path).cloned()).collect();
        base.extend(light);
        if self.dark_first {
            for entry in &mut base {
                if let Some(d) = find(&dark, &entry.path) {
                    entry.token["$value"] = d.token["$value"].clone();
                }
            }
        }
        let theme = self.other.iter().map(|(name, _)| (name.clone(), if self.dark_first { of_light.clone() } else { dark.clone() }));
        let modes = theme.chain(self.modes.iter().map(|(name, _)| (name.clone(), file(name)))).collect();
        Laid { base, modes }
    }
}

/// A recipe in the files of one project.
struct Laid {
    base: Vec<Entry>,
    modes: BTreeMap<String, Vec<Entry>>,
}

impl Laid {
    /// The tokens for one file. All of the base for a file that is not a mode.
    fn file(&self, name: &str) -> &[Entry] {
        self.modes.get(name).unwrap_or(&self.base)
    }
}

/// A token with the value of the new design, and everything else as the project has it.
fn restyled(mine: &Value, new: &Value, old: Option<&Value>, known: &[&Value]) -> Value {
    let mut out = mine.clone();
    let fields = out.as_object_mut().expect("a token is an object");
    fields.shift_remove("$ref");
    fields.insert("$value".into(), new["$value"].clone());
    // A colour that the app chose itself was made from nothing, and from now on it is.
    let is_usual = |k: &&Value| k["$description"] == mine["$description"] || k["$description"].as_str().and_then(|d| d.split(MADE_FROM).next()) == mine["$description"].as_str();
    if known.iter().any(is_usual) && !new["$description"].is_null() {
        fields.insert("$description".into(), new["$description"].clone());
    }
    let of = |token: &Value| token["$extensions"][EXTENSION].as_object().cloned().unwrap_or_default();
    let mut own = of(mine);
    // `+ 4px` belongs to the value that it was added to.
    own.shift_remove("calc");
    own.extend(of(new).into_iter().filter(|(k, _)| k != "css"));
    // How a size shrinks belongs to the size, with the words for it.
    if of(new).get("fluid").is_none() && own.shift_remove("fluid").is_some() && let Some(about) = fields.get("$description").and_then(Value::as_str) {
        match about.replace(SHRINKS, "").trim() {
            "" => _ = fields.shift_remove("$description"),
            rest => _ = fields.insert("$description".into(), json!(rest)),
        }
    }
    let pairs = |token: &Value| token["$extensions"][EXTENSION]["contrast"].as_array().cloned().unwrap_or_default();
    let mut rules = pairs(new);
    for rule in pairs(mine) {
        let min = |list: &[Value]| list.iter().find(|r| r["on"] == rule["on"]).and_then(|r| r["min"].as_f64());
        let asks = rule["min"].as_f64();
        match rules.iter_mut().find(|r| r["on"] == rule["on"]) {
            // Only a project asks for more than its recipe did.
            Some(r) if old.is_some_and(|o| asks > min(&pairs(o))) && asks > r["min"].as_f64() => *r = rule,
            Some(_) => {}
            None if known.iter().any(|k| min(&pairs(k)).is_some()) => {}
            None => rules.push(rule),
        }
    }
    if rules.is_empty() { own.shift_remove("contrast") } else { own.insert("contrast".into(), rules.into()) };
    let mut extensions = out["$extensions"].as_object().cloned().unwrap_or_default();
    if own.is_empty() { extensions.shift_remove(EXTENSION) } else { extensions.insert(EXTENSION.into(), Value::Object(own)) };
    let fields = out.as_object_mut().expect("a token is an object");
    if extensions.is_empty() { fields.shift_remove("$extensions") } else { fields.insert("$extensions".into(), Value::Object(extensions)) };
    out
}

/// A value that somebody changed by hand and that the new design replaces.
struct Replaced {
    path: String,
    /// The mode of the file, or nothing for the base.
    input: Option<Input>,
}

struct Restyled {
    files: BTreeMap<String, Value>,
    /// `None` when the project does not say which design it had.
    replaced: Option<Vec<Replaced>>,
    /// Tokens of the project itself.
    kept: usize,
}

/// From the name of a preset, or from the code of the editor.
pub fn recipe(code: &str) -> Result<Recipe, String> {
    if code.starts_with(|c: char| c.is_ascii_digit()) {
        return Recipe::from_code(code);
    }
    let all = presets();
    let names: Vec<&str> = all.iter().map(|p| p.name).collect();
    let found = all.iter().find(|p| p.name == code).map(|p| p.recipe.clone());
    let hint = || format!("{} A code from the editor starts with a number, like 1-bffd400-r24", suggest(code, &names));
    found.ok_or_else(|| format!("there is no preset called `{code}`. {}", hint()))
}

/// How many values differ from what a recipe gives.
fn distance(project: &Project, places: &Places, laid: &Laid) -> usize {
    let mine: Vec<Entry> = places.base.iter().flat_map(|f| all(&project.files[f])).collect();
    laid.base.iter().filter(|e| find(&mine, &e.path).is_none_or(|m| plain(&m.token["$value"]) != plain(&e.token["$value"]))).count()
}

/// The design the project has now: the one it recorded, or a well-known one that is almost the same.
fn current(project: &Project, places: &Places) -> Option<Recipe> {
    let recorded = project.recipe();
    // Another version of Trueline can make other values from the same recipe.
    if project.lock["recipe"]["version"] == env!("CARGO_PKG_VERSION") && recorded.is_some() {
        return recorded;
    }
    let known = presets().into_iter().map(|p| p.recipe).chain([Recipe::default()]).chain(recorded);
    let all = known.map(|r| (distance(project, places, &places.arrange(&r.files())), r));
    all.min_by_key(|(d, _)| *d).filter(|(d, _)| *d < 20).map(|(_, r)| r)
}

fn apply(project: &Project, places: &Places, new: &Laid, old: Option<&Laid>) -> Restyled {
    // What any recipe can make. The rest belongs to the project.
    let many: Vec<Laid> = presets().iter().map(|p| places.arrange(&p.recipe.files())).collect();
    let known: Vec<&Laid> = many.iter().chain(old).chain([new]).collect();
    let mut files = project.files.clone();
    // From now on the ranges are for the main colours too.
    let ranges = files.get_mut(PRIMITIVE).and_then(|f| f.pointer_mut("/primitive/$description"));
    if let Some(about) = ranges && let Some(usual) = about.as_str().and_then(|a| a.strip_suffix(NOT_THESE)) {
        *about = json!(usual.trim_end());
    }
    let (mut replaced, mut stale, mut kept) = (Vec::new(), Vec::new(), BTreeSet::new());
    let modes = places.other.iter().chain(&places.modes).map(|(f, i)| (f, Some(i)));
    let mut seen = BTreeSet::new();
    for (name, input) in places.base.iter().map(|f| (f, None)).chain(modes) {
        let (now, before) = (new.file(name), old.map(|o| o.file(name)));
        let doc = files.get_mut(name).expect("the places come from these files");
        for mine in all(&project.files[name]) {
            let next = find(now, &mine.path);
            let was = before.and_then(|b| find(b, &mine.path));
            let value = |e: Option<&Entry>| e.map(|e| plain(&e.token["$value"]));
            if !known.iter().any(|k| find(&k.base, &mine.path).is_some()) {
                kept.insert(mine.path);
                continue;
            }
            if old.is_some() && value(Some(&mine)) != value(was) && value(Some(&mine)) != value(next) {
                replaced.push(Replaced { path: mine.path.clone(), input: input.cloned() });
            }
            let Some(next) = next else {
                stale.push((name.clone(), mine.path));
                continue;
            };
            seen.insert((input.is_some().then_some(name), mine.path.clone()));
            let theirs: Vec<&Value> = known.iter().filter_map(|k| find(k.file(name), &mine.path)).map(|e| &e.token).collect();
            put(doc, Entry { token: restyled(&mine.token, &next.token, was.map(|w| &w.token), &theirs), ..next.clone() });
        }
    }
    // What the project did not have yet.
    let modes = places.other.iter().chain(&places.modes).map(|(f, _)| f);
    for (name, list) in modes.map(|f| (Some(f), new.file(f))).chain([(None, new.base.as_slice())]) {
        for entry in list.iter().filter(|e| !seen.contains(&(name, e.path.clone()))) {
            let home = name.map_or(if entry.path.starts_with("primitive.") { PRIMITIVE } else { SEMANTIC }, |n| n);
            put(files.get_mut(home).expect("checked before"), entry.clone());
        }
    }
    // An old value stays when something of the project still refers to it.
    let refers = |files: &BTreeMap<String, Value>, path: &str| {
        let reference = format!("\"{{{path}}}\"");
        files.values().any(|f| f.to_string().contains(&reference))
    };
    for (name, path) in stale {
        let in_base = places.base.contains(&name);
        if !(in_base && refers(&files, &path)) {
            remove(files.get_mut(&name).expect("the name comes from these files"), &path);
        }
    }
    Restyled { files, replaced: old.is_some().then_some(replaced), kept: kept.len() }
}

/// `4px`, whatever the unit is.
fn px(tokens: &Tokens, path: &str) -> Option<f64> {
    let v = &tokens.tokens.get(path)?.value;
    let n = v["value"].as_f64()?;
    Some(if v["unit"] == "rem" { n * 16.0 } else { n })
}

fn from_to(from: &str, to: &str) -> String {
    if from == to { format!("{to}, as before") } else { format!("{from} to {to}") }
}

/// The large choices, before and after. `own` is the colour of the main button when the app chose that itself.
fn choices(old: &Tokens, new: &Tokens, (was, now): (Option<&Recipe>, &Recipe), own: Option<String>) -> Vec<(&'static str, String)> {
    let hex = |p: &Paint| p.hex();
    let accent = |r: &Recipe| r.accent.as_ref().map_or("none".into(), hex);
    let density = |r: &Recipe| show(&json!(r.density));
    let size = |t: &Tokens, path: &str| px(t, path).map_or("nothing".into(), |n| format!("{n}px"));
    let font = |t: &Tokens, path: &str| {
        let v = t.tokens.get(path).map(|t| &t.value)?;
        let family = Some(show(&v["fontFamily"])).filter(|f| !is_system(f)).unwrap_or("System font".into());
        Some((family, show(&v["fontWeight"]), size_of(v)))
    };
    let text = |t: &Tokens| font(t, "type.body.md").map_or("nothing".into(), |(f, _, s)| format!("{f} {s}"));
    let heading = |t: &Tokens| font(t, "type.title.md").map_or("nothing".into(), |(f, w, _)| format!("{f} {w}"));
    let both = |f: &dyn Fn(&Tokens) -> String| from_to(&f(old), &f(new));
    let brand = own.or_else(|| was.map(|w| hex(&w.brand)));
    let mut out = vec![("Brand colour", brand.map_or(hex(&now.brand), |from| from_to(&from, &hex(&now.brand))))];
    if was.and_then(|w| w.accent.as_ref()).or(now.accent.as_ref()).is_some() {
        out.push(("Second colour", was.map_or(accent(now), |w| from_to(&accent(w), &accent(now)))));
    }
    out.extend([
        ("Text", both(&text)),
        ("Headings", both(&heading)),
        ("Card corners", both(&|t| size(t, "radius.card"))),
        ("Button corners", both(&|t| size(t, "radius.control"))),
        ("Density", was.map_or(density(now), |w| from_to(&density(w), &density(now)))),
        ("Button height", both(&|t| size(t, "size.control.md"))),
    ]);
    out
}

/// The names of fonts in a token file, by the token that has them.
fn families(doc: &mut Value) -> impl Iterator<Item = &mut Value> {
    let tokens = doc.pointer_mut("/font/family").and_then(Value::as_object_mut).into_iter().flat_map(|f| f.values_mut());
    let values = tokens.filter_map(|token| token.get_mut("$value"));
    values.flat_map(|v| if v.is_array() { v.as_array_mut().into_iter().flatten().collect::<Vec<_>>() } else { vec![v] })
}

/// A variable font has a name of its own, such as `Inter Variable`. An app with that one does not load `Inter`, so it keeps its name.
fn keep_names(design: &mut BTreeMap<String, Value>, project: &BTreeMap<String, Value>) {
    let mut own = project.clone();
    let own: BTreeSet<String> = own.values_mut().flat_map(families).filter_map(|v| Some(v.as_str()?.strip_suffix(" Variable")?.to_string())).collect();
    for name in design.values_mut().flat_map(families) {
        if let Some(font) = name.as_str().filter(|n| own.contains(*n)) {
            *name = json!(format!("{font} Variable"));
        }
    }
}

fn size_of(typography: &Value) -> String {
    let v = &typography["fontSize"];
    let n = v["value"].as_f64().unwrap_or_default();
    format!("{}px", if v["unit"] == "rem" { n * 16.0 } else { n })
}

/// A name that stands for whatever font the system has.
fn is_system(font: &str) -> bool {
    ["inherit", "ui-", "system-ui", "-apple-system", "sans-serif", "serif", "monospace"].iter().any(|s| font.starts_with(s))
}

/// The fonts of a design with the weights its text styles use, without fonts that are part of the system.
fn fonts(tokens: &Tokens) -> BTreeMap<String, BTreeSet<u64>> {
    let mut out: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for t in tokens.tokens.values().filter(|t| t.kind == "typography") {
        let name = show(&t.value["fontFamily"]);
        if !is_system(&name) {
            out.entry(name).or_default().extend(dtcg::font_weight(&t.value["fontWeight"]).map(|w| w as u64));
        }
    }
    out
}

/// What to do to get the fonts on screen, for those that the app does not load yet.
pub fn say_fonts(app: Option<&App>, tokens: &Tokens) {
    let files = app.map(|a| styles::files(&a.root, &["tsx", "ts", "jsx", "js", "mdx", "css", "html"])).unwrap_or_default();
    let code: Vec<String> = files.iter().filter_map(|f| fs::read_to_string(f).ok()).collect();
    let (mut needed, mut packages, mut imports, mut unknown) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (name, weights) in fonts(tokens) {
        let Some((_, has)) = FONTS.iter().find(|(n, _)| *n == name) else {
            if !code.iter().any(|text| loads(text, &name)) {
                unknown.push(name.clone());
                needed.push(name);
            }
            continue;
        };
        let package = format!("@fontsource/{}", name.to_lowercase().replace(' ', "-"));
        // Loaded in another way, such as from Google Fonts. Nobody can tell which weights that has. The files of Fontsource are
        // looked up below, and its variable fonts have another name, such as `Inter Variable`.
        if code.iter().any(|text| loads(&text.replace("@fontsource", ""), &name)) {
            continue;
        }
        let nearest = |w: &u64| has.bytes().map(|b| u64::from(b - b'0') * 100).min_by_key(|h| h.abs_diff(*w));
        let files = weights.iter().filter_map(nearest).collect::<BTreeSet<u64>>().into_iter().map(|w| format!("{package}/{w}.css"));
        let missing: Vec<String> = files.filter(|file| !code.iter().any(|text| text.contains(file.as_str()))).collect();
        if !missing.is_empty() {
            imports.extend(missing);
            packages.push(package);
            needed.push(name);
        }
    }
    if needed.is_empty() {
        return;
    }
    println!("\nFonts");
    println!("  The design uses {}. Trueline does not load fonts, so the app has to.", needed.join(", "));
    for name in unknown {
        println!("  Trueline does not know where {name} comes from. Until the app loads it, people see another font.");
    }
    if imports.is_empty() {
        return;
    }
    let command = app.map_or_else(|| Some(format!("npm install {}", packages.join(" "))), |a| a.install(&packages));
    if let Some(command) = &command {
        println!("  {command}");
    }
    println!("  {} this at the top of the file that starts the app:", if command.is_some() { "Then put" } else { "Put" });
    imports.iter().for_each(|file| println!("    import \"{file}\";"));
}

/// Pairs that would be too hard to read, each with what would fix it.
fn failing(design: &[Mode], contracts: &[&Contract]) -> Vec<String> {
    let mut found: BTreeMap<(String, String), Vec<(&Input, Pair)>> = BTreeMap::new();
    for mode in design {
        for (pair, measured) in measure(mode, contracts.iter().copied()).into_iter().filter(|(_, p)| p.ratio < p.min) {
            found.entry(pair).or_default().push((&mode.input, measured));
        }
    }
    let every: Vec<&Input> = design.iter().map(|m| &m.input).collect();
    let one = |((text, on), list): ((String, String), Vec<(&Input, Pair)>)| {
        let mode = diff::name(&every, &list.iter().map(|(i, _)| *i).collect::<Vec<_>>());
        let worst = list.into_iter().map(|(_, p)| p).min_by(|a, b| a.ratio.total_cmp(&b.ratio))?;
        let mode = if mode.is_empty() { mode } else { format!(" in {mode}") };
        let mut options = Vec::new();
        print_options(&mut options, &worst.options).ok()?;
        let options = String::from_utf8_lossy(&options);
        Some(format!("  {text} on {on} is {:.2}:1{mode}, and needs {}:1\n{options}", worst.ratio, worst.min))
    };
    found.into_iter().filter_map(one).collect()
}

pub fn run(args: &RestyleArgs) -> Result<bool, String> {
    let recipe = recipe(&args.code)?;
    let mut project = Project::open(Path::new("."))?;
    if let Some(source) = project.settings.extends.first() {
        let then = shared::then(source);
        return Err(format!("this project takes its design from {source}, so restyle that one. Run `trueline restyle {}` there. After that, {then}", args.code));
    }
    let mut design = recipe.design();
    keep_names(&mut design.files, &project.files);
    let (done, before, places, old) = {
        let resolver = project.resolver()?;
        let before = modes(&resolver)?;
        let places = Places::new(&project, &resolver, &design.files)?;
        let old = current(&project, &places);
        let was = old.as_ref().map(|r| places.arrange(&r.files()));
        (apply(&project, &places, &places.arrange(&design.files), was.as_ref()), before, places, old)
    };
    let resolver = project::resolver(&done.files)?;
    let after = modes(&resolver)?;
    let contracts = contracts(&project.root)?;
    let (own, ours): (Vec<_>, Vec<_>) = contracts.iter().partition(|(name, _)| project.lock["components"][name.as_str()].is_null());
    let mistakes = diff::mistakes(&after);
    if !mistakes.is_empty() {
        let list = mistakes.join("\n  ").replace('`', "");
        return Err(format!("some contrast cannot be measured, so a design that is too hard to read would go unseen. Nothing was written\n  {list}\nCorrect these rules and try again"));
    }
    let wrong = failing(&after, &own.iter().map(|(_, c)| *c).collect::<Vec<_>>());
    if !wrong.is_empty() {
        return Err(format!(
            "with this design, {} would be too hard to read. Nothing was written\n{}\
Change these tokens or their rules in design/tokens, or choose another design, and try again",
            count(wrong.len(), "colour pair"),
            wrong.concat()
        ));
    }
    let is_new = |(name, doc): &(&String, &Value)| project.files.get(*name) != Some(*doc);
    let new: New = done.files.iter().filter(is_new).map(|(name, doc)| (format!("design/{name}"), dtcg::format(doc))).collect();
    project.set_recipe(&recipe);
    let update = Update::new(&project.root, project.settings, project.lock, new)?;
    if !args.dry_run {
        update.write()?;
    }
    let project = &update.project;

    let compared: Vec<Option<Mode>> = before.into_iter().map(Some).collect();
    let changed = diff::changed(&compared, &after).len();
    let tokens = &after[0].tokens;
    let was = &compared[0].as_ref().expect("made above").tokens;
    println!("{}\n", if args.dry_run { "A dry run. Nothing was written." } else { "The project has a new design." });
    let is_own = done.replaced.iter().flatten().any(|r| r.path == MAIN && r.input.is_none());
    let own = was.color(MAIN).filter(|_| is_own).map(|c| c.hex());
    for (name, value) in choices(was, tokens, (old.as_ref(), &recipe), own) {
        println!("  {name:<14} {value}");
    }
    println!("\n{} changed.", count(changed, "token"));
    if done.kept > 0 {
        println!("{} of this project itself stayed.", count(done.kept, "token"));
    }
    if places.other.is_none() {
        let missing = if places.dark_first { "light" } else { "dark" };
        println!("This project has one theme, so the {missing} values of the design are left out.");
    }
    // What it says about dark mode is only for an app that has one.
    let is_light = places.other.is_none() && !places.dark_first;
    let notes: Vec<&String> = design.notes.iter().filter(|n| !is_light || !n.starts_with("In dark mode")).collect();
    if !notes.is_empty() {
        println!("\nGood to know");
        notes.iter().for_each(|n| println!("  {n}"));
    }
    let hard = |c: &Contract| after.iter().any(|m| c.measure(m).iter().any(|p| !p.passes()));
    let hard: Vec<&str> = ours.iter().filter(|(_, c)| hard(c)).map(|(name, _)| name.as_str()).collect();
    if !hard.is_empty() {
        let text = format!("Some colours are too hard to read in {}. `trueline check` shows where. A newer version may fix it: `trueline add {}`",
            hard.join(", "), hard.join(" "));
        println!("\n{}", crate::commands(&text));
    }
    match &done.replaced {
        None => println!("\nThis project does not say which design it started with, so changes made by hand cannot be told \
apart. The new design replaces them."),
        Some(list) => {
            let every: Vec<&Input> = after.iter().map(|m| &m.input).collect();
            let line = |r: &Replaced| {
                let at = |modes: &[&Mode]| {
                    let mode = modes.iter().find(|m| r.input.as_ref().is_none_or(|i| *i == m.input))?;
                    Some(show(&mode.tokens.tokens.get(&r.path)?.value))
                };
                let theme = r.input.as_ref().map(|i| format!(" in {}", diff::name(&every, &[i])));
                let (from, to) = (at(&compared.iter().flatten().collect::<Vec<_>>()), at(&after.iter().collect::<Vec<_>>()));
                let text = |v: Option<String>| v.unwrap_or_else(|| "nothing".into());
                (from != to).then(|| format!("  {}{}: {} to {}", r.path, theme.unwrap_or_default(), text(from), text(to)))
            };
            let lines: Vec<String> = list.iter().filter_map(line).collect();
            if !lines.is_empty() {
                println!("\nThis project had values of its own here, and the new design replaces them:\n{}", lines.join("\n"));
            }
        }
    }
    say_fonts(App::open(&project.root).ok().as_ref(), tokens);
    if args.dry_run {
        return Ok(true);
    }

    println!("\nGenerated files");
    update.finish()?;
    println!("\n{}", crate::commands("`trueline diff` shows every change since the last commit."));
    Ok(true)
}
