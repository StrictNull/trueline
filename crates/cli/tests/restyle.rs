//! Gives small apps another design with the real program.

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct App(PathBuf);

impl App {
    /// A copy of a fixture that uses Trueline.
    fn new(fixture: &str, name: &str) -> Self {
        let app = Self(std::env::temp_dir().join(format!("trueline-restyle-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(fixture), &app.0);
        app
    }

    fn ready(name: &str) -> Self {
        let app = Self::new("empty", name);
        app.ok(&["init"]);
        app
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&self.0).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, text) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
    }

    /// Changes one place in a JSON file.
    fn set(&self, file: &str, pointer: &str, value: Value) {
        let mut doc: Value = serde_json::from_str(&self.read(file)).unwrap();
        let (group, key) = pointer.rsplit_once('/').unwrap();
        doc.pointer_mut(group).unwrap_or_else(|| panic!("{group}"))[key] = value;
        fs::write(self.0.join(file), doc.to_string()).unwrap();
    }

    fn token(&self, file: &str, pointer: &str) -> Option<Value> {
        serde_json::from_str::<Value>(&self.read(file)).unwrap().pointer(pointer).cloned()
    }

    fn tokens(&self) -> [String; 5] {
        ["primitive", "semantic", "modes/dark", "modes/compact", "modes/more-contrast"].map(|f| self.read(&format!("design/tokens/{f}.json")))
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten().filter(|e| e.file_name() != "node_modules") {
        let target = to.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &target) } else { fs::copy(e.path(), target).map(|_| ()).unwrap() }
    }
}

fn gray(lightness: f64) -> Value {
    json!({ "colorSpace": "oklch", "components": [lightness, 0, 0] })
}

const SEMANTIC: &str = "design/tokens/semantic.json";
const DARK: &str = "design/tokens/modes/dark.json";
/// Tinted, round, spacious and high contrast, with a second colour.
const ROUND: &str = "1-bff0066-a00bcd4-stinted-r24-p1-dspacious-tb18-ftNunito-chigh";

#[test]
fn a_new_design_leaves_no_trace_of_the_old_one() {
    let app = App::ready("trace");
    let start = app.tokens();
    for design in ["poster", ROUND, "1-b111111-mink-r0-ft-lw3-ehard-vnone", "console"] {
        let said = app.ok(&["restyle", design]);
        assert!(!said.contains("values of its own") && !said.contains("stayed"), "{design}: {said}");
        app.ok(&["sync", "--check"]);
        app.ok(&["check"]);
    }
    app.ok(&["restyle", "1"]);
    assert_eq!(app.tokens(), start);
}

#[test]
fn the_summary_says_what_changes_and_which_fonts_are_needed() {
    let app = App::ready("summary");
    let before = app.tokens();
    let said = app.ok(&["restyle", "poster", "--dry-run"]);
    for part in [
        "Nothing was written", "to #ffd400", "none to #ff5c8a", "Inter 16px to Space Grotesk 16px", "14px to 4px",
        "comfortable, as before", "@fontsource/space-mono", "import \"@fontsource/bricolage-grotesque/800.css\";", "tokens changed",
    ] {
        assert!(said.contains(part), "{part} is not in {said}");
    }
    assert_eq!(app.tokens(), before);
    assert!(app.ok(&["restyle", "1-ftComic_Neue", "--dry-run"]).contains("does not know where Comic Neue comes from"));
    assert!(app.run(&["restyle", "postr"]).1.contains("Did you mean `poster`?"));
    assert!(app.run(&["restyle", "1-r999"]).1.contains("from 0 to 24"));
}

#[test]
fn fonts_that_the_app_loads_need_no_advice() {
    let app = App::ready("fonts");
    let entry = app.read("src/main.tsx");
    let write = |lines: &str| fs::write(app.0.join("src/main.tsx"), format!("{lines}\n{entry}")).unwrap();
    let all = app.ok(&["restyle", "poster", "--dry-run"]);
    let imports: Vec<&str> = all.lines().map(str::trim).filter(|l| l.starts_with("import \"")).collect();
    assert!(imports.len() > 3 && all.contains("Then put this at the top"), "{all}");
    // Only the one that is not there yet.
    write(&imports[1..].join("\n"));
    let said = app.ok(&["restyle", "poster", "--dry-run"]);
    assert_eq!(said.lines().map(str::trim).filter(|l| l.starts_with("import \"")).collect::<Vec<_>>(), imports[..1]);
    write(&imports.join("\n"));
    assert!(!app.ok(&["restyle", "poster", "--dry-run"]).contains("Fonts"));
    // From somewhere else, such as Google Fonts, nobody can tell which weights there are.
    write("import { Inter } from \"next/font/google\";");
    assert!(!app.ok(&["restyle", "ledger", "--dry-run"]).contains("Fonts"));
    // This one is called `Inter Variable`, so a text in Inter does not get it.
    write("import \"@fontsource-variable/inter\";");
    assert!(app.ok(&["restyle", "ledger", "--dry-run"]).contains("The design uses Inter. Trueline does not load fonts"));
    write("");
    assert!(app.ok(&["restyle", "ledger", "--dry-run"]).contains("The design uses Inter. Trueline does not load fonts"));
    // One that Trueline does not know can be there too.
    write("import \"@fontsource/comic-neue/400.css\";");
    let said = app.ok(&["restyle", "1-ftComic_Neue", "--dry-run"]);
    assert!(!said.contains("Comic Neue comes from"), "{said}");
}

/// A font package with one file for every weight has another name, and only that one is loaded.
#[test]
fn a_variable_font_keeps_its_name() {
    let app = App::new("empty", "variable-font");
    fs::write(app.0.join("src/styles.css"), "@import \"tailwindcss\";\n@theme { --font-sans: \"Inter Variable\", sans-serif; }\n").unwrap();
    fs::write(app.0.join("src/main.tsx"), format!("import \"@fontsource-variable/inter\";\n{}", app.read("src/main.tsx"))).unwrap();
    app.ok(&["init"]);
    let said = app.ok(&["restyle", "ledger"]);
    assert!(!said.contains("does not load fonts"), "{said}");
    let css = app.read("design/trueline.css");
    assert!(css.contains("Inter Variable") && !css.contains("Inter,") && !css.contains("\"Inter\""), "{css}");
    app.ok(&["sync", "--check"]);
}

#[test]
fn what_the_project_added_stays() {
    let app = App::ready("added");
    app.set(SEMANTIC, "/color/promo", json!({ "$value": "{primitive.brand.700}", "$description": "Sale." }));
    app.set(SEMANTIC, "/color/surface/page/$description", json!("Paper."));
    let pairs = "/color/text/muted/$extensions/dev.strictnull.trueline/contrast";
    let mut rules = app.token(SEMANTIC, pairs).unwrap();
    rules.as_array_mut().unwrap().push(json!({ "on": "{color.surface.selected}", "min": 3 }));
    app.set(SEMANTIC, pairs, rules);
    let dim = json!({ "color": { "$type": "color", "surface": { "page": { "$value": gray(0.98) } } } });
    fs::write(app.0.join("design/tokens/modes/dim.json"), dim.to_string()).unwrap();
    app.set("design/tokens.resolver.json", "/modifiers/theme/contexts/dim", json!([{ "$ref": "tokens/modes/dim.json" }]));
    app.ok(&["sync"]);
    let dim = app.read("design/tokens/modes/dim.json");

    let said = app.ok(&["restyle", ROUND]);
    assert!(said.contains("1 token of this project itself stayed") && !said.contains("values of its own"), "{said}");
    assert_eq!(app.token(SEMANTIC, "/color/promo/$description"), Some(json!("Sale.")));
    assert_eq!(app.token(SEMANTIC, "/color/surface/page/$description"), Some(json!("Paper.")));
    let rules = app.token(SEMANTIC, pairs).unwrap();
    let min = |on: &str| rules.as_array().unwrap().iter().find(|r| r["on"] == format!("{{{on}}}")).unwrap()["min"].clone();
    assert_eq!((min("color.surface.selected"), min("color.surface.page")), (json!(3), json!(7)), "its own rule, and the new minimum");
    assert_eq!(app.read("design/tokens/modes/dim.json"), dim);
    assert!(app.read("design/trueline.css").contains("[data-theme=\"dim\"]"));
}

#[test]
fn values_changed_by_hand_are_named() {
    let app = App::ready("hand");
    app.set(SEMANTIC, "/radius/xl/$value", json!({ "value": 33, "unit": "px" }));
    app.set(DARK, "/color/surface/page/$value", gray(0.2));
    let said = app.ok(&["restyle", "poster"]);
    assert!(said.contains("radius.xl: 33px to 0.25rem") && said.contains("color.surface.page in dark: #161616 to "), "{said}");
    // It remembers the last design, also when it is not a well-known one.
    app.ok(&["restyle", ROUND]);
    app.set(SEMANTIC, "/space/gutter/$value", json!({ "value": 5, "unit": "px" }));
    let said = app.ok(&["restyle", "1"]);
    assert_eq!(said.lines().skip_while(|l| !l.contains("values of its own")).skip(1).take_while(|l| !l.is_empty()).count(), 1, "{said}");
    assert!(said.contains("space.gutter: 5px to 1.5rem"), "{said}");
}

#[test]
fn a_pair_that_would_fail_stops_everything() {
    let app = App::ready("fails");
    let rule = json!({ "dev.strictnull.trueline": { "contrast": [{ "on": "{color.action.primary.bg}", "min": 4.5 }] } });
    app.set(SEMANTIC, "/color/promo", json!({ "$value": gray(1.0), "$extensions": rule }));
    app.ok(&["sync"]);
    let before = app.tokens();
    let (code, said) = app.run(&["restyle", "poster"]);
    assert_eq!(code, 2, "{said}");
    for part in ["Nothing was written", "color.promo on color.action.primary.bg is 1.", "option:"] {
        assert!(said.contains(part), "{said}");
    }
    assert_eq!(app.tokens(), before);
    app.ok(&["restyle", "1-r4"]);
    // With a mistake in the rule nobody would know.
    let rule = json!({ "dev.strictnull.trueline": { "contrast": [{ "on": "{color.action.primary.bg}", "min": "4.5" }] } });
    app.set(SEMANTIC, "/color/promo", json!({ "$value": gray(1.0), "$extensions": rule }));
    app.ok(&["sync"]);
    let before = app.tokens();
    let (code, said) = app.run(&["restyle", "poster"]);
    assert!(code == 2 && said.contains("some contrast cannot be measured") && said.contains("Nothing was written\n  color.promo: the rule"), "{said}");
    assert_eq!(app.tokens(), before);
}

#[test]
fn an_app_that_kept_its_own_look_can_change_it() {
    let app = App::new("shop", "shop");
    app.ok(&["init"]);
    let said = app.ok(&["restyle", "poster"]);
    assert!(said.contains("color.action.primary.bg: #f97316 to #ffd400"), "its own values are named: {said}");
    assert!(said.lines().any(|l| l.split_whitespace().collect::<Vec<_>>() == ["Brand", "colour", "#f97316", "to", "#ffd400"]), "not from the colour that Trueline had: {said}");
    assert!(!said.contains("#ffffff to #ffffff"), "{said}");
    assert!(app.read("design/trueline.css").contains("--primary: #ffd400"), "{}", app.read("design/trueline.css"));
    app.ok(&["sync", "--check"]);
    app.ok(&["tokens", "design/tokens.resolver.json"]);
}

#[test]
fn what_was_said_about_the_old_look_goes_away() {
    let app = App::new("empty", "said");
    let css = "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; --color-pine: #134e4a; }\n";
    fs::write(app.0.join("src/styles.css"), css).unwrap();
    let parts = "<h1 className=\"text-3xl md:text-5xl\">Plants</h1><button className=\"bg-moss text-white hover:bg-pine\">Save</button>".repeat(2);
    fs::write(app.0.join("src/page.tsx"), format!("export default function Page() {{ return <main>{parts}</main>; }}\n")).unwrap();
    app.ok(&["init"]);
    let about = |file: &str, token: &str| app.token(&format!("design/tokens/{file}.json"), &format!("/{token}/$description")).unwrap().as_str().unwrap().to_string();
    let all = || [("primitive", "primitive"), ("semantic", "type/title/lg"), ("semantic", "color/action/primary/bg-hover")].map(|(file, token)| about(file, token));
    let [ranges, title, hover] = all();
    assert!(ranges.ends_with("does not reach them."), "{ranges}");
    assert_eq!([title, hover], ["Page title. Shrinks on small screens.", "Under the pointer."]);
    app.set("design/tokens/semantic.json", "/type/title/md/$description", json!("Above a list of plants."));
    app.ok(&["restyle", "poster"]);
    let [ranges, title, hover] = all();
    assert_eq!(ranges, "Raw values. Only semantic tokens may use these; they never reach the generated CSS.");
    assert_eq!([title, hover], ["Page title.", "Under the pointer. Made from the colour of the button, so change both together."]);
    assert_eq!(app.token("design/tokens/semantic.json", "/type/title/lg/$extensions/dev.strictnull.trueline/fluid"), None);
    assert_eq!(about("semantic", "type/title/md"), "Above a list of plants.", "what people wrote stays");
}

/// shadcn makes its corners from one size, with a sum for each.
#[test]
fn a_sum_goes_away_with_the_old_size() {
    let app = App::new("empty", "sum");
    let css = "@import \"tailwindcss\";\n:root { --radius: 0.625rem; }\n@theme inline {\n  --radius-sm: calc(var(--radius) - 4px);\n  --radius-lg: var(--radius);\n\
  --radius-xl: calc(var(--radius) + 4px);\n}\n";
    fs::write(app.0.join("src/styles.css"), css).unwrap();
    app.ok(&["init"]);
    assert!(app.read("design/trueline.css").contains("--radius-xl: calc(var(--radius) + 4px);"));
    let said = app.ok(&["restyle", "1-r12"]);
    let css = app.read("design/trueline.css");
    assert!(said.contains("Card corners   14px to 12px"), "{said}");
    assert!(css.contains("--radius-xl: 0.75rem;") && !css.contains("--radius-sm: calc"), "{css}");
}

#[test]
fn an_app_that_starts_dark_stays_dark() {
    let app = App::new("empty", "night");
    let css = "@import \"tailwindcss\";\n:root { --background: #0b0b0c; --foreground: #eee; }\n\
[data-theme='day'] { --background: #fff; --foreground: #111; }\n";
    fs::write(app.0.join("src/styles.css"), css).unwrap();
    app.ok(&["init"]);
    app.ok(&["restyle", "gazette"]);
    let lightness = |file: &str| {
        let step = app.token(file, "/color/surface/page/$value").unwrap();
        let step = step.as_str().unwrap().trim_matches(['{', '}']).replace('.', "/");
        app.token("design/tokens/primitive.json", &format!("/{step}/$value/components/0")).unwrap().as_f64().unwrap()
    };
    assert!(lightness(SEMANTIC) < 0.3 && lightness("design/tokens/modes/theme-day.json") > 0.9);
}
