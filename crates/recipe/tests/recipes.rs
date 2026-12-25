//! Every recipe must give tokens that pass their own contrast rules in every mode.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;
use trueline_contracts::Contract;
use trueline_export::defaults;
use trueline_export::tailwind::Tailwind;
use trueline_recipe::vision::Views;
use trueline_recipe::{Recipe, presets};
use trueline_tokens::contrast::ratio_on;
use trueline_tokens::EXTENSION;
use trueline_tokens::dtcg::{self, Tokens, reference};
use trueline_tokens::resolver::Resolver;

const DIFFICULT: [&str; 24] = [
    "#ffd400", "#ffff00", "#bfff00", "#39ff14", "#00ffff", "#00e5ff", "#ffffff", "#fdfdfd", "#fff8e7", "#000000", "#050505", "#0a0f3c",
    "#808080", "#757575", "#ff00aa", "#ff0000", "#dc2626", "#16a34a", "#f59e0b", "#0000ff", "#1d4ed8", "#7c3aed", "#f97316", "#ffc9de",
];

/// Text or mark, background, and the lowest contrast: everything the contracts of the components ask.
static COMPONENTS: LazyLock<BTreeMap<(String, String), f64>> = LazyLock::new(|| {
    let mut out = BTreeMap::new();
    for file in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")).unwrap().flatten().map(|e| e.path()) {
        if file.extension().is_some_and(|e| e == "yaml") {
            let contract = Contract::parse(&fs::read_to_string(&file).unwrap()).unwrap_or_else(|p| panic!("{}: {p:?}", file.display()));
            for p in contract.pairs() {
                let min: &mut f64 = out.entry((p.foreground, p.background)).or_default();
                *min = min.max(p.min);
            }
        }
    }
    out
});

/// The same numbers every time, spread out evenly enough.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn pick<'v>(&mut self, list: &[&'v str]) -> &'v str {
        list[(self.roll() * list.len() as f64) as usize]
    }

    fn color(&mut self) -> String {
        if self.roll() < 0.4 { self.pick(&DIFFICULT).to_string() } else { format!("#{:06x}", (self.roll() * 16_777_216.0) as u32) }
    }

    fn recipe(&mut self) -> Recipe {
        let mut r = json!({
            "brand": self.color(),
            "neutral": { "strength": self.roll() },
            "main-action": self.pick(&["brand", "brand", "ink"]),
            "surfaces": self.pick(&["flat", "layered", "tinted"]),
            "radius": self.roll() * 24.0,
            "pill": self.roll() < 0.3,
            "density": self.pick(&["compact", "comfortable", "spacious"]),
            "type": { "base": 14.0 + self.roll() * 6.0, "ratio": 1.05 + self.roll() * 0.45, "weight": 400 + (self.roll() * 5.0) as u16 * 100 },
            "border": { "width": 1.0 + self.roll() * 3.0, "lines": self.pick(&["faint", "normal", "strong", "ink"]) },
            "shadow": self.pick(&["none", "soft", "crisp", "hard"]),
            "motion": self.pick(&["none", "calm", "quick", "springy"]),
            "contrast": self.pick(&["standard", "high"]),
        });
        if self.roll() < 0.5 {
            r["accent"] = json!(self.color());
        }
        if self.roll() < 0.5 {
            r["neutral"]["hue"] = json!(self.roll() * 360.0);
        }
        Recipe::from_json(r).unwrap()
    }
}

fn resolve(files: &BTreeMap<String, Value>, check_css: bool) -> Vec<(String, Tokens)> {
    let resolver = Resolver::new(&files["tokens.resolver.json"], |f| files.get(f).cloned().ok_or_else(|| "missing".into())).ok().unwrap();
    if check_css && let Err(p) = Tailwind::new(&resolver) {
        panic!("{p:#?}");
    }
    // Density and motion do not change colours.
    let same = |i: &BTreeMap<String, String>| i["density"] == "comfortable" && i["motion"] == "full";
    let inputs = resolver.inputs().into_iter().filter(same);
    inputs.map(|i| (format!("{} {}", i["theme"], i["contrast"]), resolver.resolve(&i).unwrap())).collect()
}

/// Everything that must hold for a recipe. Returns how far apart the closest status fills and charts are.
fn examine(recipe: &Recipe, check_css: bool) -> [f64; 2] {
    let code = recipe.code();
    assert_eq!(Recipe::from_code(&code).as_ref(), Ok(recipe), "{code}");
    let need = recipe.contrast.text();
    let mut closest = [f64::MAX; 2];
    for (mode, tokens) in resolve(&recipe.files(), check_css) {
        assert!(tokens.problems.is_empty(), "{code} {mode}: {:?}", tokens.problems);
        let (pairs, problems) = tokens.contrast("color.surface.page");
        assert!(problems.is_empty() && pairs.len() > 40, "{code} {mode}: {} pairs, {problems:?}", pairs.len());
        for p in &pairs {
            assert!(p.passes(), "{code} {mode}: {} on {} is {}, needs {}", p.foreground, p.background, p.ratio, p.min);
            assert!(p.min == 3.0 || p.min == need, "{code}: {} asks for {}", p.foreground, p.min);
        }
        // Smaller text is hard to read, whatever the size that a design starts from.
        for (path, t) in tokens.tokens.iter().filter(|(_, t)| t.kind == "typography") {
            let size = &t.value["fontSize"];
            let pixels = size["value"].as_f64().unwrap() * if size["unit"] == "rem" { 16.0 } else { 1.0 };
            assert!(pixels >= 12.0, "{code}: {path} is {pixels} px");
        }
        // A note about a colour that is hard to see says where its darker step goes.
        if mode == "light standard" {
            let [edge, marker] = ["color.action.primary.border", "color.marker"].map(|n| tokens.color(n).unwrap().hex());
            let note = recipe.notes().into_iter().find(|n| n.contains(" is hard to see on the page, "));
            assert!(note.as_ref().is_none_or(|n| n.contains("buttons get a darker edge, and marks get that colour too") == (edge == marker)), "{code}: {note:?}");
        }
        let surfaces = ["color.surface.page", "color.surface.raised"].map(|s| tokens.color(s).unwrap());
        for ((mark, on), min) in COMPONENTS.iter() {
            let (fg, bg) = (tokens.color(mark).unwrap(), tokens.color(on).unwrap());
            let least = surfaces.iter().map(|s| ratio_on(&fg, &bg, s)).fold(f64::MAX, f64::min);
            assert!(least >= *min, "{code} {mode}: a component puts {mark} on {on}. That is {least:.2} and needs {min}");
        }
        let views = |names: &[&str]| names.iter().map(|n| Views::new(&tokens.color(n).unwrap())).collect::<Vec<_>>();
        let status = views(&["color.status.danger.solid", "color.status.warning.solid", "color.status.success.solid", "color.status.info.solid"]);
        let charts = views(&["color.chart.1", "color.chart.2", "color.chart.3", "color.chart.4", "color.chart.5", "color.chart.6", "color.chart.7", "color.chart.8"]);
        for (slot, group) in closest.iter_mut().zip([status, charts]) {
            for (i, a) in group.iter().enumerate() {
                *slot = group[i + 1..].iter().map(|b| a.apart(b)).fold(*slot, f64::min);
            }
        }
    }
    closest
}

#[test]
fn templates_are_the_default_recipe() {
    let files = Recipe::default().files();
    for (name, text) in defaults::files() {
        assert!(
            dtcg::format(&files[name]) == text,
            "templates/{name} is not what the default recipe gives. Run: cargo run -p trueline-recipe --example templates -- templates"
        );
    }
}

/// An app that starts dark gets these words in its guide, and a token without any is not on the list there.
#[test]
fn the_dark_file_says_the_same_about_its_tokens() {
    fn compare(path: &str, dark: &Value, usual: &Value, out: &mut Vec<String>) {
        if dark.get("$value").is_some() && dark["$description"] != usual["$description"] {
            out.push(format!("{path}: {} is not {}", dark["$description"], usual["$description"]));
        }
        for (name, below) in dark.as_object().into_iter().flatten().filter(|(name, _)| !name.starts_with('$')) {
            compare(&format!("{path}.{name}"), below, &usual[name], out);
        }
    }
    let mut out = Vec::new();
    compare("dark", &defaults::file("tokens/modes/dark.json"), &defaults::file("tokens/semantic.json"), &mut out);
    assert!(out.is_empty(), "{out:#?}");
}

/// So a colour that is not readable shows before the first component that needs it, and `add` brings no new problems.
#[test]
fn the_token_file_knows_what_components_need() {
    let file = defaults::file("tokens/semantic.json");
    let asks = |mark: &str, on: &str| {
        let rules = &mark.split('.').fold(&file, |node, name| &node[name])["$extensions"][EXTENSION]["contrast"];
        let same = rules.as_array().into_iter().flatten().find(|r| reference(&r["on"]) == Some(on));
        same.and_then(|r| r["min"].as_f64()).unwrap_or_default()
    };
    let missing: Vec<_> = COMPONENTS.iter().filter(|((mark, on), min)| asks(mark, on) < **min).collect();
    assert!(missing.is_empty(), "add these to `contrast` in templates/tokens/semantic.json: {missing:#?}");
}

#[test]
fn starting_points_and_difficult_brands_pass() {
    for p in presets() {
        examine(&p.recipe, true);
    }
    for brand in DIFFICULT {
        for contrast in ["standard", "high"] {
            examine(&Recipe::from_json(json!({ "brand": brand, "contrast": contrast })).unwrap(), false);
        }
    }
}

/// Takes half a minute: `cargo test -p trueline-recipe --release -- --ignored`
#[test]
#[ignore = "slow in a debug build"]
fn many_recipes_pass() {
    let mut dice = Dice(0x7_2EE1_19E5);
    let mut all: Vec<([f64; 2], String)> = Vec::new();
    for _ in 0..600 {
        let recipe = dice.recipe();
        all.push((examine(&recipe, true), recipe.code()));
    }
    // 1 is easy to tell apart, also for people with a colour vision deficiency. High contrast leaves less room.
    for (i, (what, usual, worst)) in [("status fills", 0.85, 0.65), ("charts", 0.85, 0.7)].into_iter().enumerate() {
        all.sort_by(|a, b| a.0[i].total_cmp(&b.0[i]));
        let (tenth, first) = (&all[60], &all[0]);
        assert!(tenth.0[i] > usual && first.0[i] > worst, "{what}: {:.2} and {:.2} for {}", tenth.0[i], first.0[i], first.1);
    }
}
