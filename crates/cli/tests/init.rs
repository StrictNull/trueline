//! Puts Trueline into copies of small apps with the real program.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use trueline_tokens::cascade::{Cascade, differs};
use trueline_tokens::color::Color;
use trueline_tokens::contrast::ratio;
use trueline_tokens::css::{Theme, declarations};

struct App(PathBuf);

impl App {
    /// A copy of a fixture.
    fn new(fixture: &str, name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trueline-init-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(fixture), &dir);
        Self(dir)
    }

    /// The empty app with another stylesheet.
    fn styled(name: &str, css: &str) -> Self {
        let app = Self::new("empty", name);
        app.write("src/styles.css", &format!("@import \"tailwindcss\";\n{css}"));
        app
    }

    /// Exit code, and what is printed.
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

    fn json(&self, file: &str) -> Value {
        serde_json::from_str(&self.read(file)).unwrap()
    }

    fn write(&self, file: &str, text: &str) {
        fs::create_dir_all(self.0.join(file).parent().unwrap()).unwrap();
        fs::write(self.0.join(file), text).unwrap();
    }

    fn has(&self, file: &str) -> bool {
        self.0.join(file).exists()
    }

    /// Every variable of the old stylesheet that some element would get another value of.
    fn differences(&self, before: &str) -> Vec<String> {
        let (old, new) = (Cascade::read(&[before]), Cascade::read(&[&self.styles()]));
        let names: std::collections::BTreeSet<&String> = old.rules.keys().chain(old.theme.keys()).collect();
        names.into_iter().filter_map(|n| differs(&old, &new, n)).collect()
    }

    /// What the stylesheet of the app goes on setting itself.
    fn keep(&self) -> Vec<String> {
        let list = self.json("design/trueline.json")["targets"][0]["keep"].as_array().cloned().unwrap_or_default();
        list.iter().map(|k| k.as_str().unwrap().to_string()).collect()
    }

    /// The generated stylesheet and the app's own, in the order the browser reads them.
    fn styles(&self) -> String {
        format!("{}\n{}", self.read("design/trueline.css"), self.read("src/styles.css"))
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

/// What every variable of `css` gives in light and dark: a colour, or the text itself.
fn values(css: &str, names: &str) -> BTreeMap<(String, String), String> {
    let theme = Theme::parse(css);
    let mut out = BTreeMap::new();
    for mode in theme.modes(|_| true).iter().filter(|m| matches!(m.name.as_str(), "light" | "dark" | "default")) {
        for name in declarations(names).into_iter().map(|d| d.name) {
            let text = theme.raw(mode, &name).and_then(|v| theme.expand(mode, v)).unwrap_or_else(|| panic!("{name} is gone in {}", mode.name));
            out.insert((mode.name.clone(), name), trueline_tokens::Color::parse_css(&text).map_or(text, |c| c.hex()));
        }
    }
    out
}

#[test]
fn an_empty_app_gets_everything_and_has_no_problems() {
    let app = App::new("empty", "empty");
    let said = app.ok(&["init"]);
    assert!(!said.contains("baseline"), "{said}");
    for file in ["design/tokens/semantic.json", "design/lock.json", "design/contracts", "design/trueline.css", "DESIGN.md", ".claude/skills/trueline/SKILL.md"] {
        assert!(app.has(file), "{file} is missing");
    }
    assert!(!app.has("CLAUDE.md") && !app.has("design/baseline.json"));
    assert!(app.read("src/styles.css").starts_with("@import \"tailwindcss\";\n@import \"../design/trueline.css\";\n"));
    assert!(said.contains(" add button field input  "), "{said}");
    let found = app.ok(&["check"]);
    assert!(found.contains("0 blocking"));
    // Everything that people can see is checked, and the line says what nobody can turn on yet.
    assert!(found.contains("themes: light, dark (not turned on yet), contrast-more, contrast-more-dark (not turned on yet), enforced)"), "{found}");
    app.ok(&["sync", "--check"]);

    // The class helper needs two packages, and without them the type check of the app would fail.
    assert!(!app.has("src/lib/trueline.ts"));
    assert!(app.ok(&["sync"]).contains("up to date") && !app.has("src/lib/trueline.ts"));
    let said = app.ok(&["add", "badge"]);
    assert!(said.contains("npm install") && said.contains("clsx") && said.contains("tailwind-merge") && app.has("src/lib/trueline.ts"), "{said}");
    app.ok(&["sync", "--check"]);
    assert!(app.ok(&["check"]).contains("0 blocking"));

    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("trueline sync"), "{said}");
}

#[test]
fn a_formatter_and_trueline_leave_each_other_alone() {
    let app = App::new("empty", "format");
    app.ok(&["init"]);
    app.ok(&["add", "badge"]);
    // Single quotes, no semicolons and tabs.
    let format = |file: &str| {
        let text = app.read(file).replace('"', "'").replace(";\n", "\n").replace("  ", "\t");
        app.write(file, &text);
        text
    };
    let files = ["src/lib/trueline.ts", "src/components/ui/badge.tsx"];
    let now = files.map(format);
    assert!(app.ok(&["check"]).contains("0 blocking"));
    app.ok(&["sync", "--check"]);
    assert!(app.ok(&["sync"]).contains("up to date"));
    assert!(app.ok(&["add", "badge"]).contains("Already here: badge"));
    assert_eq!(files.map(|f| app.read(f)), now);
}

/// Git shows one changed line for one changed value, also where the formatter of the project writes tabs.
#[test]
fn one_new_value_is_one_changed_line() {
    let app = App::new("shop", "tabs");
    app.write("biome.json", "{}\n");
    app.write("src/raw.tsx", "export const Raw = () => <p className=\"p-[3px]\">Hi</p>;\n");
    app.ok(&["init"]);
    // Brings the class helper.
    app.ok(&["add", "badge"]);
    let files = ["design/lock.json", "design/baseline.json", "design/tokens/semantic.json", "design/tokens/modes/dark.json", "src/lib/trueline.ts", "design/trueline.css"];
    for file in files {
        app.write(file, &app.read(file).split('\n').map(|l| l.replace("  ", "\t")).collect::<Vec<_>>().join("\n"));
    }
    let before = files.map(|file| app.read(file));
    let changed = |i: usize| {
        let now = app.read(files[i]);
        assert!(!now.lines().any(|l| l.starts_with("  ")), "{} has spaces again:\n{now}", files[i]);
        assert_eq!(now.lines().count(), before[i].lines().count(), "{}", files[i]);
        now.lines().zip(before[i].lines()).filter(|(a, b)| a != b).map(|(a, _)| a.trim().to_string()).collect::<Vec<_>>()
    };
    let semantic = app.read("design/tokens/semantic.json");
    app.write("design/tokens/semantic.json", &semantic.replacen("\"value\": ", "\"value\": 1", 1));
    let said = app.ok(&["sync"]);
    assert!(said.contains("written.\nRun `npx @biomejs/biome format --write design/trueline.css` to give that file the layout of your code.\n"), "{said}");
    assert_eq!(app.ok(&["sync"]), "Everything is up to date.\n");
    let [lock, baseline, .., helper, sheet] = [0, 1, 2, 3, 4, 5].map(changed);
    assert!((1..=3).contains(&lock.len()), "{lock:?}");
    // The size, and the space between its letters, which comes from the size.
    assert!(sheet.len() == 2 && sheet.iter().all(|l| l.starts_with("--text-display-lg")), "{sheet:?}");
    assert_eq!((baseline.len(), helper.len()), (0, 0));
    app.write("src/raw.tsx", "export const Raw = () => <p>Hi</p>;\n");
    app.ok(&["check", "--write-baseline"]);
    let now = app.read(files[1]);
    assert!(!now.contains("3px") && !now.lines().any(|l| l.starts_with("  ")), "{now}");
}

/// The Finder leaves a file in every folder that somebody opens.
#[test]
fn a_design_folder_of_the_project_stays() {
    let app = App::new("shop", "own-folder");
    app.write("design/.DS_Store", "");
    app.write("design/logo.fig", "");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("there is a design folder here already"), "{said}");
    fs::remove_file(app.0.join("design/logo.fig")).unwrap();
    app.ok(&["init"]);
}

#[test]
fn a_dry_run_writes_nothing() {
    let app = App::new("shop", "dry");
    let before = app.read("src/styles.css");
    let said = app.ok(&["init", "--dry-run"]);
    assert!(said.contains("Nothing was written") && said.contains(" would move to design/tokens. Every value would be the same as before"), "{said}");
    assert!(!app.has("design") && !app.has("AGENTS.md") && !app.has("src/styles") && app.read("src/styles.css") == before);
}

#[test]
fn an_existing_theme_keeps_every_value() {
    let app = App::new("shop", "shop");
    let before = app.read("src/styles.css");
    let said = app.ok(&["init"]);
    assert!(said.contains("in light and dark"), "{said}");
    let after = app.styles();
    assert_eq!(values(&before, &before), values(&after, &before));
    assert!(!app.read("src/styles.css").contains("--primary"), "the old variables are gone from the app's stylesheet");

    // What it already did wrong is recorded, so the check passes today.
    assert!(app.has("design/baseline.json") && said.contains("design/baseline.json"), "{said}");
    app.ok(&["check"]);
    app.ok(&["sync", "--check"]);
}

#[test]
fn a_mode_only_changes_what_the_app_changes() {
    let app = App::styled("modes", ":root { --background: #fff; --foreground: #111; --primary: #0a5; --radius: 10px; }
@theme inline { --color-primary: var(--primary); --radius-md: calc(var(--radius) - 2px); }
[data-theme='dark'] { --background: #101010; --foreground: #eee; }\n");
    app.ok(&["init"]);
    let dark = app.json("design/tokens/modes/dark.json");
    assert!(dark.pointer("/color/surface/page").is_some());
    assert!(dark.pointer("/color/action/primary/bg").is_none(), "the app has one primary colour, also in the dark");
    let base = app.json("design/tokens/semantic.json");
    let radius = &base["radius"]["md"];
    assert_eq!((&radius["$value"], &radius["$extensions"]["dev.trueline"]["calc"]), (&json!("{radius.base}"), &json!("- 2px")));
    assert!(app.read("design/trueline.css").contains("--radius-md: calc(var(--radius) - 2px);"), "it follows the main one, as before");
    // 90% of the app's green over its white page, and not the blue of a new project.
    assert_eq!(base["color"]["action"]["primary"]["bg-hover"]["$value"]["hex"], "#19b366");
    assert!(app.read("design/trueline.css").contains("\n[data-theme=\"dark\"] {"), "the app keeps its own switch");
}

#[test]
fn an_app_that_is_always_dark_gets_dark_defaults() {
    let app = App::styled("night", ":root { --background: #0b0b0c; --foreground: #eee; --shop-ink: #abc; }\n");
    app.ok(&["init"]);
    assert!(app.json("design/tokens.resolver.json").pointer("/modifiers/theme").is_none());
    let theme = Theme::parse(&app.styles());
    let mode = &theme.modes(|_| true)[0];
    assert!(theme.utility_color(mode, "muted-foreground").unwrap().oklch()[0] > 0.6);
    assert_eq!(theme.utility_color(mode, "shop-ink").unwrap().hex(), "#aabbcc");
    assert_eq!(app.json("design/tokens/semantic.json")["custom"]["shop-ink"]["$type"], "color");
}

#[test]
fn an_app_can_have_variables_that_no_token_can_say() {
    let css = ":root { --header: calc(4rem + env(safe-area-inset-top)); --side: min(20rem, 100vw); }\n";
    let app = App::styled("only-calc", css);
    let said = app.ok(&["init"]);
    assert!(said.contains("\nNo variable of your stylesheet could move, so the tokens have Tailwind's corners, fonts and letter spacing."), "{said}");
    assert_eq!(values(&app.styles(), css), values(css, css));
}

#[test]
fn colour_themes_keep_their_own_switch() {
    let app = App::styled("blue", ":root { --background: #fff; --foreground: #111; }\n.theme-blue { --background: #00f; --foreground: #fff; }
.theme-green { --background: #0f0; --foreground: #000; }\n");
    assert!(app.ok(&["init"]).contains(", theme-blue and theme-green.\n"));
    assert!(app.read("design/trueline.css").contains("\n.theme-blue {"), "the app keeps its own switch");
    let app = App::styled("day", ":root { --background: #111; --foreground: #fff; }\n[data-theme=\"day\"] { --background: #fff; --foreground: #111; }\n");
    app.ok(&["init"]);
    let selectors = app.json("design/tokens.resolver.json")["modifiers"]["theme"]["$extensions"]["dev.trueline"]["selectors"].clone();
    assert_eq!(selectors["theme-day"], json!("[data-theme=\"day\"]"));
    let back: Vec<&Value> = selectors.as_object().unwrap().iter().filter(|(k, _)| *k != "theme-day").map(|(_, v)| v).collect();
    assert!(back.iter().all(|v| **v != selectors["theme-day"]), "{selectors}");
}

#[test]
fn a_font_that_nothing_loads_is_named() {
    let app = App::new("empty", "font-missing");
    app.ok(&["init"]);
    let fonts = |app: &App| {
        let apps: Value = serde_json::from_str(&app.ok(&["check", "--json"])).unwrap();
        let found = apps["apps"][0]["findings"].as_array().unwrap().iter().filter(|f| f["rule"] == "font-missing").cloned().collect::<Vec<_>>();
        found.iter().map(|f| (f["found"].as_str().unwrap().to_string(), f["file"].as_str().unwrap().to_string())).collect::<Vec<_>>()
    };
    assert_eq!(fonts(&app).iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Inter"]);
    app.write("index.html", "<link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?family=Roboto&family=Inter:wght@400\">");
    assert_eq!(fonts(&app), []);
    app.write("index.html", "");
    app.write("src/fonts.ts", "import \"@fontsource/inter/400.css\";\n");
    assert_eq!(fonts(&app), []);
}

#[test]
fn design_advice_warns_and_can_be_turned_off_with_a_reason() {
    let app = App::new("empty", "advice");
    app.ok(&["init"]);
    let found = |app: &App, key: &str| {
        let apps: Value = serde_json::from_str(&app.ok(&["check", "--json"])).unwrap();
        let rules = apps["apps"][0][key].as_array().unwrap().iter().filter(|f| ["font-count", "thin-text", "body-size"].contains(&f["rule"].as_str().unwrap()));
        rules.map(|f| (f["rule"].as_str().unwrap().to_string(), f["level"].as_str().unwrap().to_string())).collect::<Vec<_>>()
    };
    assert_eq!(found(&app, "findings"), []);
    let path = "design/tokens/semantic.json";
    let mut tokens: Value = serde_json::from_str(&app.read(path)).unwrap();
    let styles = &mut tokens["type"];
    styles["body"]["md"]["$value"]["fontSize"]["value"] = json!(0.875);
    styles["body"]["sm"]["$value"]["fontWeight"] = json!(300);
    // Large letters can be light. One typeface in two widths is one font.
    styles["display"]["lg"]["$value"]["fontWeight"] = json!(300);
    styles["display"]["lg"]["$value"]["fontFamily"] = json!("Archivo");
    styles["display"]["md"]["$value"]["fontFamily"] = json!("Archivo Semi Condensed");
    app.write(path, &tokens.to_string());
    app.ok(&["sync"]);
    let warns = |rules: &[&str]| rules.iter().map(|r| (r.to_string(), "warn".to_string())).collect::<Vec<_>>();
    assert_eq!(found(&app, "findings"), warns(&["body-size", "thin-text"]));
    tokens["type"]["title"]["lg"]["$value"]["fontFamily"] = json!("Bitter");
    app.write(path, &tokens.to_string());
    app.ok(&["sync"]);
    assert_eq!(found(&app, "findings"), warns(&["font-count", "body-size", "thin-text"]));
    let mut settings: Value = serde_json::from_str(&app.read("design/trueline.json")).unwrap();
    settings["allow"] = json!({ "font-count": "The brand book has three.", "body-size": "People scan these lists all day." });
    app.write("design/trueline.json", &settings.to_string());
    assert_eq!(found(&app, "findings"), warns(&["thin-text"]));
    assert_eq!(found(&app, "exceptions"), warns(&["font-count", "body-size"]));
}

#[test]
fn a_preset_by_its_name() {
    let app = App::new("empty", "preset");
    let said = app.ok(&["init", "--recipe", "gazette"]);
    assert!(said.contains("Newsreader") && said.contains("@fontsource/"), "{said}");
    assert!(app.json("design/lock.json")["recipe"]["code"].as_str().is_some_and(|c| c.starts_with("1-")));
    let (code, said) = App::new("empty", "preset-wrong").run(&["init", "--recipe", "gazete"]);
    assert!(code == 2 && said.contains("Did you mean `gazette`?"), "{said}");
}

#[test]
fn a_colour_for_text_is_not_a_background() {
    let css = "@theme { --color-muted: #595959; --color-accent: #b3261e; --color-secondary: #e4e4e7; }\n:root { --background: #fff; --foreground: #111; }
[data-theme='dark'] { --background: #101010; --foreground: #eee; --color-muted: #b0b0b0; --color-secondary: #27272a; }\n";
    let app = App::styled("ink", css);
    app.write("src/note.tsx", "export const Note = () => <p className=\"bg-secondary hover:text-accent text-muted\">Hi</p>;\n");
    let before = app.read("src/styles.css");
    app.ok(&["init"]);
    assert_eq!(values(&before, css), values(&app.styles(), css), "no class of the app looks different");
    let color = |file: &str, path: &str| app.json(file).pointer(&format!("/color/{path}/$value")).map(|v| v["hex"].clone());
    let (base, dark) = ("design/tokens/semantic.json", "design/tokens/modes/dark.json");
    assert_eq!((color(base, "text/muted"), color(dark, "text/muted")), (Some(json!("#595959")), Some(json!("#b0b0b0"))));
    assert_eq!(color(base, "action/secondary/bg"), Some(json!("#e4e4e7")), "this one is a background");
    assert_eq!(app.json(base)["custom"]["color-accent"]["$value"]["hex"], "#b3261e");
    let css = app.read("design/trueline.css");
    assert!(css.contains("--ui-muted: ") && css.contains("--ui-accent: "), "{css}");
    assert!(!app.has("design/baseline.json"), "nothing to report about the text");
    app.ok(&["add", "progress", "button"]);
    assert!(app.read("src/components/ui/progress.tsx").contains("bg-ui-muted"), "components follow the names of the project");
    app.ok(&["check"]);

    // One place where it is a background is enough.
    let app = App::styled("both", ":root { --background: #fff; --muted: #e4e4e7; }\n@theme inline { --color-muted: var(--muted); }\n");
    app.write("src/note.tsx", "export const Note = () => <p className=\"text-muted\"><i className=\"md:bg-muted/50\" /></p>;\n");
    app.ok(&["init"]);
    assert_eq!(app.json(base)["color"]["surface"]["sunken"]["$value"]["hex"], "#e4e4e7");
}

#[test]
fn new_components_look_like_the_ones_that_are_there() {
    let css = "@theme { --font-display: Lora, serif; --color-lime: #f1f5ee; --color-plum: #7b2f63; --color-fern: #133a26; --color-ink: #1e2620; --color-line: #cdd8c8; }
body { background: var(--color-lime); color: var(--color-ink); }
h1, h2 { font-family: var(--font-display); font-weight: 400; }
.btn { border-radius: 999px; }
.btn-primary { background: var(--color-plum); color: var(--color-lime); }
.btn-primary:hover { background: var(--color-fern); }\n";
    let app = App::styled("names", css);
    let line = "<li className=\"rounded-3xl border border-line p-6\">One</li>";
    app.write("src/page.tsx", &format!("export const Page = () => <ul><a className=\"btn btn-primary\">Book</a>{}</ul>;\n", line.repeat(5)));
    let before = app.read("src/styles.css");
    let said = app.ok(&["init"]);
    assert!(said.contains("the main button is --color-plum (as in .btn-primary)") && said.contains("corners of cards are --radius-3xl (used 5 times)"), "{said}");
    assert!(said.contains("buttons are fully round"), "{said}");
    assert_eq!(values(&before, css), values(&app.styles(), css), "no class of the app looks different");

    let tokens = app.json("design/tokens/semantic.json");
    let value = |path: &str| tokens.pointer(&format!("/{path}/$value")).cloned().unwrap_or_default();
    let button = ["bg", "bg-hover", "fg"].map(|slot| value(&format!("color/action/primary/{slot}")));
    assert_eq!(button, ["{custom.color-plum}", "{custom.color-fern}", "{custom.color-lime}"].map(|v| json!(v)), "one colour, one place to change it");
    assert_eq!((value("color/border/default"), value("font/family/heading")), (json!("{custom.color-line}"), json!("{custom.font-display}")));
    assert_eq!(value("color/marker"), "{color.action.primary.bg}", "a chosen tab has the colour of the button");
    assert_eq!((value("radius/control"), value("radius/card")), (json!({ "value": 1.375, "unit": "rem" }), json!({ "value": 1.5, "unit": "rem" })));
    assert_eq!(value("type/title/lg")["fontWeight"], "{font.weight.regular}");
    assert_eq!(value("color/text/link"), "{color.action.primary.bg}", "links have the same colour, and change along");
    app.ok(&["check"]);
}

#[test]
fn more_contrast_changes_new_components_and_no_class_of_the_app() {
    let app = App::styled("more-contrast", "@theme { --color-line: #cdd8c8; }\n:root { --muted-foreground: #5f6b62; }\n");
    app.write("src/page.tsx", &format!("export const Page = () => <ul>{}</ul>;\n", "<li className=\"border border-line\">One</li>".repeat(5)));
    assert!(app.ok(&["init"]).contains("lines are --color-line (used 5 times)"));
    let more = app.json("design/tokens/modes/more-contrast.json");
    assert_eq!(more["color"]["border"]["default"]["$value"], "{color.border.strong}", "`border-line` reads another token");
    assert_eq!(more.pointer("/color/text/muted"), None, "`text-muted-foreground` reads this one");
}

#[test]
fn a_guess_has_the_value_of_each_theme() {
    // Tailwind would read `--text-loud` as a size, so this token has no class.
    let app = App::styled("per-theme", ":root { --background: #101010; --text-loud: #fafafa; }
[data-theme='light'] { --background: #fff; --text-loud: #18181b; }\nbody { background: var(--background); color: var(--text-loud); }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("text is --text-loud (as in body)"), "{said}");
    let (base, light) = (app.json("design/tokens/semantic.json"), app.json("design/tokens/modes/light.json"));
    assert_eq!(base["color"]["text"]["default"]["$value"], "{custom.text-loud}");
    let color = |file: &Value| file["custom"]["text-loud"]["$value"]["hex"].clone();
    assert_eq!((color(&base), color(&light)), (json!("#fafafa"), json!("#18181b")));
    let css = app.read("design/trueline.css");
    assert!(css.contains("--text-loud: #fafafa;") && !css.contains("--color-text-loud"), "{css}");
}

#[test]
fn a_dark_theme_can_have_any_name() {
    let app = App::styled("dusk", ":root { --paper: #fff; --ink: #18181b; }\n.dusk { --paper: #101010; --ink: #fafafa; }
body { background: var(--paper); color: var(--ink); }\n");
    app.ok(&["init"]);
    let dark = app.json("design/tokens/modes/dark.json");
    assert_eq!(dark["custom"]["paper"]["$value"]["hex"], "#101010");
    assert!(dark["color"]["surface"]["sunken"].is_object(), "the rest of the tokens is dark there too");
    let css = app.read("design/trueline.css");
    assert!(css.contains(".dusk {") && !css.contains(".dark"), "{css}");
}

#[test]
fn text_styles_have_weights_that_the_app_loads() {
    let app = App::styled("weights", "@theme { --font-sans: Lato, sans-serif; }\n");
    app.write("index.html", "<link href=\"https://fonts.googleapis.com/css2?family=Lato:wght@400;700;900\" rel=\"stylesheet\">");
    app.write("src/page.tsx", "export const Page = () => <h1 className=\"font-semibold\">Hi</h1>;\n");
    app.ok(&["init"]);
    let tokens = app.json("design/tokens/semantic.json");
    let weight = |style: &str, size: &str| tokens["type"][style][size]["$value"]["fontWeight"].clone();
    assert_eq!([weight("title", "lg"), weight("label", "md")], [json!(700), json!(400)]);
    assert_eq!(weight("body", "md"), "{font.weight.regular}", "this one is there");
    assert_eq!(tokens["font"]["weight"]["medium"]["$value"], 500, "the classes of the app read it");
}

/// `accent-pressed` beside an `accent` of the app looks like a part of that, and `border-width-hairline` is no colour.
#[test]
fn a_family_of_names_stays_together() {
    let names = |app: &App| -> Vec<String> { declarations(&app.read("design/trueline.css")).into_iter().map(|d| d.name).collect() };
    let app = App::styled("family", ":root { --background: #fff; --foreground: #111; --accent: #4338ca; }\n@theme inline { --color-accent: var(--accent); }\n");
    app.write("src/page.tsx", "export const Page = () => <button className=\"bg-accent text-white\">Save</button>;\n");
    app.ok(&["init"]);
    let all = names(&app);
    for own in ["--ui-accent", "--ui-accent-foreground", "--ui-accent-pressed", "--accent"] {
        assert!(all.iter().any(|n| n == own), "{own} is missing: {all:?}");
    }
    assert!(!all.iter().any(|n| ["--accent-foreground", "--accent-pressed"].contains(&n.as_str())), "{all:?}");
    // Also when the app only writes with it.
    for (name, others) in [("accent", vec!["foreground", "pressed"]), ("secondary", vec!["foreground", "hover", "pressed", "border"])] {
        let app = App::styled(&format!("family-ink-{name}"), &format!(":root {{ --background: #fff; --foreground: #111; --{name}: #c2410c; }}\n@theme inline {{ --color-{name}: var(--{name}); }}\n"));
        app.write("src/page.tsx", &format!("export const Page = () => <p className=\"text-{name}\">Hi</p>;\n"));
        app.ok(&["init"]);
        let all = names(&app);
        for other in others {
            assert!(all.contains(&format!("--ui-{name}-{other}")) && !all.contains(&format!("--{name}-{other}")), "{name}-{other}: {all:?}");
        }
        app.ok(&["check"]);
    }
    let app = App::styled("family-quiet", ":root { --background: #fff; --foreground: #111; --muted: #666666; }\n@theme inline { --color-muted: var(--muted); }\n");
    app.write("src/page.tsx", "export const Page = () => <p className=\"text-muted\">Hi</p>;\n");
    app.ok(&["init"]);
    assert_eq!(["--muted", "--muted-foreground"].map(|name| shown(&app, &name.replacen("--", "--color-", 1))), ["#666666", "#666666"].map(String::from));
    // The lines of this app have another colour than the one with the usual name.
    let app = App::styled("family-lines", ":root { --border: #e5e5e5; --line: #b6d4b6; }\n@theme inline { --color-border: var(--border); --color-line: var(--line); }\n");
    let card = "<div className=\"rounded-lg border border-line bg-white p-4\"><p>Hi</p></div>";
    app.write("src/page.tsx", &format!("export const Page = () => <main>{}</main>;\n", card.repeat(6)));
    app.ok(&["init"]);
    let all = names(&app);
    assert!(["--border", "--line", "--ui-border-strong"].iter().all(|own| all.iter().any(|n| n == own)) && !all.contains(&"--border-strong".to_string()), "{all:?}");
}

#[test]
fn a_main_colour_can_be_called_accent() {
    // In shadcn that is the pale background of a menu item under the pointer.
    let css = ":root { --background: #fff; --foreground: #111; --accent: #4338ca; }\n@theme inline { --color-accent: var(--accent); }\n";
    let app = App::styled("accent", css);
    app.write("src/page.tsx", "export const Page = () => <button className=\"bg-accent text-white\">Save</button>;\n");
    app.ok(&["init"]);
    let action = app.json("design/tokens/semantic.json")["color"]["action"].clone();
    assert_eq!((&action["primary"]["bg"]["$value"], &action["primary"]["border"]["$value"]), (&json!("{custom.accent}"), &json!("{color.action.primary.bg}")));
    assert_ne!(action["ghost"]["bg-hover"]["$value"]["hex"], "#4338ca");
    let css = app.read("design/trueline.css");
    assert!(css.contains("--accent: #4338ca") && css.contains("--ui-accent: "), "{css}");

    // The theme and the code can each have a name for it.
    let app = App::styled("two-names", "@theme { --color-primary: #b91c1c; --color-brand: #b91c1c; --color-deep: #7f1d1d; }
.pill { background: var(--color-brand); color: #fff; }\n.pill:hover { background: var(--color-deep); }\n");
    app.write("src/page.tsx", "export const Page = () => <a className=\"pill\">Save</a>;\n");
    app.ok(&["init"]);
    let primary = app.json("design/tokens/semantic.json")["color"]["action"]["primary"].clone();
    assert_eq!((&primary["bg"]["$value"], &primary["bg-hover"]["$value"]), (&json!("{custom.color-brand}"), &json!("{custom.color-deep}")));
}

#[test]
fn new_components_bring_no_new_problems() {
    // The grey is too light on the muted surface, and only white can be read on the accent.
    let names = ["background", "foreground", "muted", "muted-foreground", "accent", "accent-foreground", "primary", "primary-foreground", "ring"];
    let values = ["#fff", "#18181b", "#f4f4f5", "#71717a", "#0f766e", "#fff", "#18181b", "#fafafa", "#a1a1aa"];
    let list = |form: fn(&str, &str) -> String| names.iter().zip(values).map(|(n, v)| form(n, v)).collect::<String>();
    let css = format!(":root {{ {} }}\n@theme inline {{ {} }}\n", list(|n, v| format!("--{n}: {v}; ")), list(|n, _| format!("--color-{n}: var(--{n}); ")));
    let known = |app: &App| app.json("design/baseline.json")["files"]["design/tokens"].clone();
    // Alone, and next to parts that the project had already.
    for (name, own) in [("all-components", &[][..]), ("all-beside", &["Button", "Input", "Sheet"])] {
        let app = App::styled(name, &css);
        app.write("src/button.tsx", "export const Go = () => <button className=\"h-9 rounded-md bg-primary px-4 text-primary-foreground\">Go</button>;\n");
        for part in own {
            let code = format!("export const {part} = () => <div className=\"p-4\">Hi</div>;\n");
            app.write(&format!("src/components/ui/{}.tsx", part.to_lowercase()), &code);
        }
        assert!(app.ok(&["init"]).contains("problem"));
        let before = known(&app);
        assert_eq!(before["contrast-text"], json!({ "color.text.muted on color.surface.sunken (default), 4.39:1": 1 }));
        let (code, said) = app.run(&["add", "--all"]);
        let line = "Beside your own button, input and sheet, in src/components/ui/trueline, because the new components need";
        assert_eq!((code == 0, said.contains(line)), (own.is_empty(), !own.is_empty()), "{said}");
        let (code, said) = app.run(&["check"]);
        assert!(code == 0 && !said.contains("trueline/"), "{said}");
        app.ok(&["check", "--write-baseline"]);
        assert_eq!(known(&app), before);
    }

    // White on this orange is hard to read, and the app had another colour called primary. The tokens say so, and a new button does not.
    let app = App::styled("own-primary", ":root { --primary: #18181b; --primary-foreground: #fafafa; --brand: #f97316; }
@theme inline { --color-primary: var(--primary); --color-primary-foreground: var(--primary-foreground); --color-brand: var(--brand); }\n");
    let buy = "<button className=\"bg-brand text-white\">Buy</button>";
    app.write("src/page.tsx", &format!("export const Page = () => <main>{}</main>;\n", buy.repeat(5)));
    app.ok(&["init"]);
    assert!(known(&app)["contrast-text"].to_string().contains("color.action.primary.fg on color.action.primary.bg (default)"));
    app.ok(&["add", "button"]);
    assert!(app.read("src/components/ui/button.tsx").contains("bg-ui-primary text-ui-primary-foreground"));
    app.write("src/other.tsx", "export const Other = () => <button className=\"bg-ui-primary text-ui-primary-foreground\">Buy</button>;\n");
    let (code, said) = app.run(&["check"]);
    assert_eq!(code, 0, "{said}");
    // On another background nobody has measured it.
    app.write("src/other.tsx", "export const Other = () => <button className=\"bg-ui-primary text-background\">Buy</button>;\n");
    assert!(app.run(&["check"]).1.contains("text-background on bg-ui-primary"));
}

#[test]
fn classes_for_the_dark_theme_give_it_tokens() {
    let card = "<div className=\"rounded-lg bg-white p-6 dark:bg-gray-900\"><p className=\"text-gray-500 dark:text-gray-400\">Open</p></div>";
    let page = format!("export const Page = () => <main className=\"min-h-screen bg-gray-50 text-gray-900 dark:bg-gray-950 dark:text-white\">
{}<button className=\"rounded-lg bg-teal-700 px-4 py-2 text-sm text-white dark:bg-teal-400 dark:text-gray-950\">Save</button></main>;\n", card.repeat(5));
    let by_class = "@custom-variant dark (&:where(.dark, .dark *));\n";
    for (name, variant, switch) in [("system", "", "@media (prefers-color-scheme: dark) {"), ("class", by_class, "\n.dark {")] {
        let app = App::styled(&format!("dark-{name}"), variant);
        app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.3.5\" }");
        app.write("node_modules/tailwindcss/theme.css", "@theme default { --font-sans: system-ui; --spacing: 0.25rem; --radius-lg: 0.5rem;
--text-sm: 0.875rem; --text-sm--line-height: 1.25rem; --color-teal-400: #00d5be; --color-teal-700: #00786f;
--color-gray-50: #f9fafb; --color-gray-400: #99a1af; --color-gray-500: #6a7282; --color-gray-900: #101828; --color-gray-950: #030712; }");
        app.write("src/page.tsx", &page);
        let said = app.ok(&["init"]);
        assert!(said.contains("the page is --color-gray-50 (as in what fills the screen, and it is still written out there, so change it in both places)"), "{said}");
        assert!(said.contains("buttons are 36px high"), "{said}");
        assert!(said.contains("in dark the main button is --color-teal-400, the page is --color-gray-950"), "{said}");
        let colors = |file: &str| {
            let tokens = app.json(&format!("design/tokens/{file}.json"));
            let hex = |path: &str| tokens.pointer(&format!("/color/{path}/$value/hex")).and_then(Value::as_str).unwrap_or_default().to_string();
            ["surface/page", "surface/raised", "text/muted", "action/primary/bg", "action/primary/fg"].map(hex)
        };
        assert_eq!(colors("semantic"), ["#f9fafb", "#ffffff", "#6a7282", "#00786f", "#ffffff"]);
        assert_eq!(colors("modes/dark"), ["#030712", "#101828", "#99a1af", "#00d5be", "#030712"]);
        assert!(app.read("design/trueline.css").contains(switch), "the tokens turn dark when the classes do: {name}");
        app.ok(&["add", "button", "card", "field", "input", "badge", "callout"]);
        let found = app.ok(&["check"]);
        assert!(found.contains("0 blocking") && !found.contains("contrast-text") && !app.read("design/baseline.json").contains("contrast"), "{found}");
    }
}

/// What Tailwind brings itself, in a few lines.
const TAILWIND: &str = "@theme default { --font-sans: ui-sans-serif, system-ui; --font-mono: ui-monospace, monospace; --spacing: 0.25rem;
--breakpoint-sm: 40rem; --breakpoint-md: 48rem; --breakpoint-lg: 64rem; --text-sm: 0.875rem; --text-sm--line-height: 1.25rem; --radius-md: 0.375rem; }";

#[test]
fn a_theme_without_the_usual_names_keeps_its_look() {
    let app = |name: &str, css: &str, class: &str| {
        let app = App::styled(name, css);
        app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.3.5\" }");
        app.write("node_modules/tailwindcss/theme.css", TAILWIND);
        app.write("src/page.tsx", &format!("export const Page = () => <main className=\"{class}\">Shop</main>;\n"));
        app
    };
    // The page has this font without a variable too, so the text styles can name it.
    let fonts = app("no-fonts", "@theme { --font-*: initial; --color-brand: #0f766e; }\n", "text-brand");
    fonts.ok(&["init"]);
    assert!(shown(&fonts, "--font-sans").starts_with("ui-sans-serif, system-ui"), "{}", shown(&fonts, "--font-sans"));

    // `md:` does nothing here. With a breakpoint of that name, this page would look different.
    let widths = "@theme { --breakpoint-*: initial; --breakpoint-tablet: 50rem; }\n";
    let has = |app: &App, name: &str| app.read("design/trueline.css").contains(&format!("--breakpoint-{name}:"));
    let wide = app("widths", widths, "tablet:p-4 md:p-8");
    let said = wide.ok(&["init"]);
    assert!(said.contains("Your theme has no breakpoint md. With it, `md:` (src/page.tsx:1)") && said.contains("would look different"), "{said}");
    assert_eq!(["sm", "md", "lg"].map(|n| has(&wide, n)), [true, false, true]);
    // The class `container` gets a width at every one of them.
    let boxed = app("widths-container", widths, "container p-4");
    let said = boxed.ok(&["init"]);
    assert_eq!(["sm", "md", "lg"].map(|n| has(&boxed, n)), [false; 3], "{said}");
    let free = app("widths-free", widths, "tablet:p-4");
    free.ok(&["init"]);
    assert_eq!(["sm", "md", "lg"].map(|n| has(&free, n)), [true; 3]);

    // Without `--spacing`, `p-4` does nothing. The components need it.
    let steps = "@theme { --spacing-*: initial; --spacing: initial; --spacing-gutter: 1.5rem; }\n";
    let (code, said) = app("steps", steps, "p-gutter mt-4 leading-6").run(&["init"]);
    assert_eq!(code, 2);
    assert!(said.contains("`leading-6` (src/page.tsx:1) and 1 more would start to work") && said.contains("no `--spacing`"), "{said}");
    let free = app("steps-free", steps, "p-gutter");
    free.ok(&["init"]);
    assert_eq!(shown(&free, "--spacing"), "0.25rem");
}

#[test]
fn names_that_only_classes_know_stay_in_the_stylesheet() {
    // The page sets the value of one of them itself. The other one points at its own name, and gets its value from `:root`.
    let css = "@theme reference { --color-brand: var(--brand, #0f766e); }\n@theme { --color-page: var(--color-page); }\n:root { --color-page: #fffdf8; }\n";
    let app = App::styled("reference", css);
    app.write("src/page.tsx", "export const Page = () => <main className=\"bg-page text-brand\" style={{ \"--brand\": \"#9a3412\" }}>Shop</main>;\n");
    app.ok(&["init"]);
    assert!(app.read("src/styles.css").contains("@theme reference {"), "{}", app.read("src/styles.css"));
    assert_eq!(shown(&app, "--color-page"), "#fffdf8", "{}", app.read("design/trueline.css"));
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
}

#[test]
fn a_theme_can_have_the_name_of_a_mode() {
    let css = "@theme inline { --color-background: var(--background); }\n:root { --background: #ffffff; }\n.more-contrast { --background: #ffff00; }\n.compact { --background: #fafafa; }\n";
    let app = App::styled("mode-names", css);
    app.write("src/page.tsx", "export const Page = () => <main className=\"bg-background\">Shop</main>;\n");
    app.ok(&["init"]);
    let modifiers = app.json("design/tokens.resolver.json")["modifiers"].clone();
    for (theme, setting, name) in [("more-contrast", "contrast", "more"), ("compact", "density", "compact")] {
        let (own, ours) = (&modifiers["theme"]["contexts"][theme][0]["$ref"], &modifiers[setting]["contexts"][name][0]["$ref"]);
        assert_eq!((own.as_str().unwrap(), ours.as_str().unwrap()), (format!("tokens/modes/theme-{theme}.json").as_str(), format!("tokens/modes/{theme}.json").as_str()));
        assert!(!app.read(&format!("design/tokens/modes/{theme}.json")).contains("color.surface.page"));
    }
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
}

#[test]
fn an_app_with_rules_of_its_own_keeps_its_look() {
    let page = "export const Page = () => <a className=\"btn\">Book a table</a>;\n";
    let app = App::styled("ruled", "body { background: #fffdf8; }\n.btn { background: #9a3412; color: #fff; border-radius: 4px; }\n");
    app.write("src/page.tsx", page);
    let said = app.ok(&["init"]);
    assert!(said.contains("Nothing looks different") && said.contains("the main button is #9a3412 (as in .btn)"), "{said}");
    assert!(!app.read("src/styles.css").contains("bg-background"), "the page keeps its colours");
    // A reset is no look, and a page with a colour is one. So is a stylesheet of a component, and a colour in the code itself.
    let reset = "*, *::before { box-sizing: border-box; margin: 0; }\n";
    let styled = |style: &str| page.replace("className=\"btn\"", &format!("style={{{{ {style} }}}}"));
    for (name, page, file, is_new) in [
        ("reset", page.to_string(), "", true), ("paged", format!("const A = () => <body className=\"bg-[#101418]\"/>;\n{page}"), "", false),
        ("module", page.to_string(), "src/page.module.css", false), ("module-sass", page.to_string(), "src/page.module.scss", false),
        ("inline", styled("color: \"#9a3412\""), "", false), ("inline-size", styled("width: 40"), "", true),
    ] {
        let app = App::styled(&format!("look-{name}"), reset);
        app.write("src/page.tsx", &page);
        if !file.is_empty() {
            app.write(file, ".title { color: #9a3412; }\n");
        }
        let said = app.ok(&["init"]);
        assert_eq!(app.read("src/styles.css").contains("bg-background text-foreground"), is_new, "{name}");
        assert_eq!(said.contains("Every page gets its background, text colour and font."), is_new, "{name}: {said}");
    }
}

/// Tailwind leaves a name of `@theme inline` out when no class has it. Code that puts one together needs it on the page.
#[test]
fn a_name_that_is_always_on_the_page_stays_there() {
    let app = App::styled("always", "@theme inline static { --color-chart-1: var(--chart-1); --color-chart-2: var(--chart-2); }
:root { --chart-1: #0f766e; --chart-2: #9a3412; }\n");
    app.write("src/chart.tsx", "export const Bar = ({ i }: { i: number }) => <rect fill={`var(--color-chart-${i})`} />;\n");
    app.ok(&["init"]);
    let (all, mode) = (Theme::parse(&app.styles()), Theme::parse("a { --a: 1 }").modes(|_| true)[0].clone());
    for (name, value) in [("--color-chart-1", "#0f766e"), ("--color-chart-2", "#9a3412")] {
        assert_eq!(all.raw(&mode, &name.replace("color-", "")), Some(value), "{}", app.styles());
        let entry = app.styles();
        let block = entry.split("@theme").find(|block| block.contains(&format!("{name}:"))).unwrap_or_default();
        assert!(block.split('{').next().unwrap().contains("static"), "{name} is only there for classes: {entry}");
    }
}

#[test]
fn a_strong_accent_is_not_behind_quiet_buttons() {
    // In shadcn this is the pale background of a menu item under the pointer, with dark text on it.
    let app = App::styled("loud", ":root { --background: #fff; --foreground: #171717; --primary: #1e3a8a; --accent: #7c3aed; }
@theme inline { --color-primary: var(--primary); --color-accent: var(--accent); }\n");
    app.write("src/page.tsx", "export const Page = () => <p className=\"bg-accent text-white\">New</p>;\n");
    app.ok(&["init"]);
    assert_ne!(app.json("design/tokens/semantic.json")["color"]["action"]["ghost"]["bg-hover"]["$value"], "{custom.accent}");
    assert!(app.read("design/trueline.css").contains("--accent: #7c3aed"), "the class of the app stays as it is");
    app.ok(&["add", "button", "menu"]);
    assert!(app.ok(&["check"]).contains("0 blocking"));
}

#[test]
fn a_corner_that_no_token_can_hold_stops_nothing() {
    let control = |name: &str, corner: &str| {
        let app = App::styled(name, &format!("body {{ background: #fff; }}\n.btn {{ background: #9a3412; color: #fff; {corner} }}\n"));
        app.write("src/page.tsx", "export const Page = () => <a className=\"btn\">Book a table</a>;\n");
        app.ok(&["init"]);
        app.json("design/tokens/semantic.json")["radius"]["control"]["$value"].clone()
    };
    assert_eq!(control("corner-0", "border-radius: 0;"), json!({ "value": 0, "unit": "px" }));
    let usual = control("corner", "");
    for (name, corner) in [("corner-em", "0.5em"), ("corner-percent", "50%"), ("corner-screen", "1vw"), ("corner-four", "8px 8px 0 0")] {
        assert_eq!(control(name, &format!("border-radius: {corner};")), usual, "{corner}");
    }
}

#[test]
fn a_font_that_only_next_knows_is_the_font_of_the_page() {
    let app = App::styled("inter", "body { background: #fffdf8; }\n");
    app.write("src/layout.tsx", "import { Inter } from \"next/font/google\";\nconst inter = Inter({ subsets: [\"latin\"] });
export default function Layout({ children }) { return <html><body className={inter.className}>{children}</body></html>; }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("text has the font of the page (from Next.js)"), "{said}");
    let family = app.json("design/tokens/semantic.json")["font"]["family"].clone();
    assert_eq!((&family["body"]["$value"], &family["heading"]["$value"]), (&json!(["inherit"]), &json!("{font.family.body}")));
    assert!(app.read("design/trueline.css").contains("--font-body: inherit;"));
    app.ok(&["add", "button"]);
    let found = app.ok(&["check"]);
    assert!(!found.contains("inherit"), "that is no font to load: {found}");
    for format in ["expo", "swiftui", "compose", "flutter", "javafx", "swing"] {
        let code = app.ok(&["export", format]);
        assert!(!["\"inherit\"", "'inherit'"].iter().any(|font| code.contains(font)), "{format} has no page to take a font from");
    }
}

/// `next/font` puts a font in a variable while the app runs, so nothing on the disk has its value.
#[test]
fn titles_can_have_a_font_that_only_next_knows() {
    let layout = "import { Inter, Lora } from \"next/font/google\";\nconst inter = Inter({ variable: \"--font-inter\" });
const lora = Lora({ variable: \"--font-lora\" });
export default function Layout({ children }) { return <html className={`${inter.variable} ${lora.variable}`}><body>{children}</body></html>; }\n";
    let local = layout.replace("{ Inter, Lora } from \"next/font/google\"", "localFont from \"next/font/local\"").replace("Inter({", "localFont({").replace("Lora({", "localFont({");
    let page = "export const Page = () => <main><h1 className=\"font-display text-3xl\">Sail</h1><h1 className=\"font-display text-3xl\">Row</h1></main>;\n";
    let own = "@theme inline { --font-sans: var(--font-inter); --font-display: var(--font-lora); }\n";
    let rules = "body { font-family: var(--font-inter), sans-serif; }\nh1, h2 { font-family: var(--font-lora), serif; }\n";
    let start = |name: &str, css: &str, layout: &str, page: &str| {
        let app = App::styled(name, css);
        app.write("src/layout.tsx", layout);
        app.write("src/page.tsx", page);
        let said = app.ok(&["init"]);
        let tokens = app.json("design/tokens/semantic.json");
        let family = ["body", "heading"].map(|name| tokens["font"]["family"][name]["$value"].clone());
        let own = tokens["custom"].as_object().into_iter().flatten().map(|(name, t)| format!("{name} {}", t["$value"][0].as_str().unwrap_or_default())).collect::<Vec<_>>();
        app.ok(&["check"]);
        (said, family, own, app.keep(), app.read("design/trueline.css"))
    };
    // The app has a variable for it, which stays, and what is new points at that one.
    let (said, family, tokens, keep, css) = start("next-own", own, layout, page);
    assert!(said.contains("headings have --font-display (as in h1)"), "{said}");
    assert_eq!((family, tokens), (["{font.family.sans}", "{custom.font-display}"].map(|v| json!(v)), vec!["font-display Lora".to_string()]));
    assert_eq!(keep, ["--font-display", "--font-sans"]);
    assert!(css.contains("--font-heading: var(--font-display);") && !css.contains("--font-display:"), "{css}");
    // Only a rule has it. Tailwind may not make a class of a name that the app has none for.
    let (_, family, tokens, keep, css) = start("next-rule", rules, layout, &page.replace("font-display ", ""));
    assert_eq!((family, tokens), (["{custom.font-inter}", "{custom.font-lora}"].map(|v| json!(v)), vec!["font-inter Inter".to_string(), "font-lora Lora".to_string()]));
    assert_eq!(keep, ["--font-inter", "--font-lora"]);
    assert!(css.contains("--font-body: var(--font-inter);") && css.contains("--font-heading: var(--font-lora);") && !css.contains("--font-lora:"), "{css}");
    // A font from a file has no name that people know, and its variable shows it all the same.
    let (said, family, tokens, _, css) = start("next-local", rules, &local, &page.replace("font-display ", ""));
    assert!(said.contains("headings have --font-lora (as in h1)") && css.contains("--font-heading: var(--font-lora);"), "{said}\n{css}");
    assert_eq!((family, tokens), (["{custom.font-inter}", "{custom.font-lora}"].map(|v| json!(v)), vec!["font-inter inherit".to_string(), "font-lora inherit".to_string()]));
    // The app can use the names that Trueline has for these fonts, and then there is nothing to point at.
    let same = own.replace("--font-display", "--font-heading");
    let title = page.replace("font-display", "font-heading");
    let (said, family, tokens, keep, css) = start("next-same", &same, layout, &title);
    assert!(!said.contains("headings have") && tokens.is_empty() && !css.contains("--font-heading:"), "{said}\n{css}");
    assert_eq!((family, keep), ([json!("{font.family.sans}"), json!(["Lora"])], vec!["--font-heading".to_string(), "--font-sans".into()]));
    let (_, family, ..) = start("next-same-body", &same.replace("--font-sans", "--font-body"), layout, &title);
    assert_eq!(family, [json!(["Inter"]), json!(["Lora"])]);
    let direct = "body { font-family: var(--font-body); }\nh1 { font-family: var(--font-heading); }\n";
    let (_, family, ..) = start("next-same-rule", direct, &layout.replace("--font-inter", "--font-body").replace("--font-lora", "--font-heading"), &page.replace("font-display ", ""));
    assert_eq!(family, [json!(["Inter"]), json!(["Lora"])]);
    // The page has the font of the titles.
    let (_, family, ..) = start("next-same-page", &format!("{same}body {{ font-family: var(--font-heading); }}\n"), layout, &title);
    assert_eq!(family, [json!("{font.family.heading}"), json!(["Lora"])]);
    let (_, family, ..) = start("next-same-file", &same, &local, &title);
    assert_eq!(family, [json!("{font.family.sans}"), json!(["inherit"])]);
    // Without a font the browser skips the line, and people see the font of the text.
    let none = "export const a = 1;\n";
    let (said, family, tokens, ..) = start("next-none", rules, none, &page.replace("font-display ", ""));
    let words = "  text has Tailwind's own font, because your line with --font-inter needs a variable that no file here sets\n  headings have the font of the text, \
because your line with --font-lora needs a variable that no file here sets\n";
    assert!(said.contains(words), "{said}");
    assert_eq!((family, tokens.len()), (["{font.family.sans}", "{font.family.body}"].map(|v| json!(v)), 0));
    let (said, ..) = start("next-one", &rules.replace("--font-lora", "--font-inter"), none, &page.replace("font-display ", ""));
    assert!(!said.contains("headings have"), "titles have the font of the text there too: {said}");
}

/// The tokens are on `<html>`, and a browser gives no variable of `<body>` to them.
#[test]
fn a_font_on_the_body_is_too_low_for_the_tokens() {
    let start = |name: &str, html: &str, body: &str, css: &str| {
        let app = App::styled(name, css);
        app.write("src/layout.tsx", &format!("import {{ Inter, Lora }} from \"next/font/google\";\nconst inter = Inter({{ variable: \"--font-inter\" }});
const lora = Lora({{ variable: \"--font-lora\" }});\nexport default function Layout({{ children }}) {{ return <html {html}><body {body}>{{children}}</body></html>; }}\n"));
        let class = if css.contains("--font-heading") { "font-heading" } else { "font-display" };
        app.write("src/page.tsx", &format!("export const Page = () => <main><h1 className=\"{class} text-3xl\">Sail</h1><h1 className=\"{class} text-3xl\">Row</h1></main>;\n"));
        app.ok(&["init"]).lines().find(|l| l.starts_with("New titles do not get")).unwrap_or_default().to_string()
    };
    let (both, own) = ("className={`${inter.variable} ${lora.variable}`}", "@theme inline { --font-sans: var(--font-inter); --font-display: var(--font-lora); }\n");
    assert_eq!(start("low", "", both, own), "New titles do not get --font-lora yet: `lora.variable` is on `<body>`, and the tokens are on `<html>`. Put it on `<html>`.");
    assert_eq!(start("high", both, "", own), "");
    let same = own.replace("--font-display", "--font-heading");
    assert_eq!(start("low-same", "", both, &same), start("low", "", both, own));
    assert_eq!(start("low-text", "", both, &own.replace("var(--font-lora)", "var(--font-inter)")), "", "titles have the font of the text, and get that from the page");
}

#[test]
fn new_titles_have_the_size_of_the_ones_that_are_there() {
    let title = |element: &str, class: &str| format!("<{element} className=\"{class}\">Order</{element}>").repeat(3);
    // The size, line height and weight of each style, and what `init` says about titles.
    let of = |name: &str, code: String| {
        let app = App::styled(name, ":root { --line: #ddd; }\n");
        app.write("src/page.tsx", &format!("export const Page = () => <main>{code}</main>;\n"));
        let said = app.ok(&["init"]);
        app.ok(&["check"]);
        let tokens = app.json("design/tokens/semantic.json");
        let style = |path: &str| {
            let t = &tokens.pointer(&format!("/type/{path}")).unwrap();
            let small = t["$extensions"]["dev.trueline"]["fluid"]["min"]["value"].as_f64().map(|rem| format!("{rem}-")).unwrap_or_default();
            let weight = t["$value"]["fontWeight"].to_string().replace(['"', '{', '}'], "").replace("font.weight.", "");
            format!("{small}{} {} {weight}", t["$value"]["fontSize"]["value"], t["$value"]["lineHeight"])
        };
        let words = said.split("where it is wrong:\n  ").nth(1).unwrap_or_else(|| panic!("{said}")).split("\n  no button").next().unwrap().to_string();
        let words = if words.contains("title") { words } else { String::new() };
        (["title/lg", "title/md", "heading/md", "heading/sm"].map(style), words, tokens["type"].clone())
    };
    let own = |sizes: [&str; 4]| sizes.map(str::to_string);
    let usual = ["1.875 1.2 semibold", "1.5 1.25 semibold", "1.125 1.35 semibold", "1 1.4 semibold"];

    let (sizes, words, _) = of("titles", [title("h1", "text-xl font-bold"), title("h2", "text-lg"), title("CardTitle", "text-sm font-medium")].concat());
    assert_eq!(sizes, own(["1.25 1.35 bold", "1.125 1.35 regular", "0.875 1.4 medium", "0.875 1.4 medium"]), "nothing below a card is larger");
    assert_eq!(words, "titles are 20px on pages, 18px above sections and 14px on cards (as in your own)");

    // Sizes that grow with the screen do that here too, between the same two.
    let (sizes, words, style) = of("titles-fluid", title("h1", "text-3xl font-black md:text-5xl"));
    assert_eq!((sizes[0].as_str(), words.as_str()), ("1.875-3 1.1 900", "titles are 30px to 48px on pages (as in your own)"));
    assert_eq!(style["title"]["lg"]["$description"], "Page title. Shrinks on small screens.");

    // One style is for dialogs and sections, so it says which it has.
    let (sizes, words, style) = of("titles-shared", [title("DialogTitle", "text-lg font-medium"), title("h2", "text-2xl font-bold")].concat());
    assert_eq!((sizes[1].as_str(), words.as_str()), ("1.125 1.35 medium", "titles are 18px in dialogs (as in your own)"));
    assert_eq!(style["title"]["md"]["$description"], "Dialog title. Titles of sections in this app are 1.5rem with weight 700.");

    // A part of a page has no larger title than the page. The size that the app uses most decides.
    let (page, part) = (title("h1", "text-base"), title("h2", "text-xl"));
    let (sizes, words, _) = of("titles-order", [part.repeat(2), page.clone()].concat());
    assert_eq!(sizes[..2], own(["1.25 1.35 regular", "1.25 1.35 regular", "", ""])[..2]);
    assert!(words.ends_with("\n  titles are 20px on pages, so that no part of a page has a larger one (yours are 16px)"), "{words}");
    let (sizes, words, _) = of("titles-order", [part, page.repeat(2)].concat());
    assert_eq!(sizes[..2], own(["1 1.4 regular", "1 1.4 regular", "", ""])[..2]);
    assert!(words.ends_with("\n  titles are 16px above sections, so that no part of a page has a larger one (yours are 20px)"), "{words}");

    // The text in new components has a size of its own, and no title is smaller than that.
    let (sizes, words, _) = of("titles-small", [title("h1", "text-lg"), title("h2", "text-[13px]"), title("CardTitle", "text-xs")].concat());
    assert_eq!(sizes, own(["1.125 1.35 regular", "0.875 1.4 regular", "0.875 1.4 regular", "0.875 1.4 regular"]));
    let small = "titles are 14px above sections and on cards, so that the text under them is not larger (yours are 13px and 12px)";
    assert_eq!(words, format!("titles are 18px on pages (as in your own)\n  {small}"));

    // When each has another size, or none, nothing is made up.
    let (sizes, words, _) = of("titles-many", ["text-xl", "text-2xl", "text-3xl", "text-4xl"].map(|size| title("h1", size)).concat());
    assert_eq!((sizes, words.as_str()), (own(usual), "no clear size was found for titles on pages (yours are 20px to 36px), so new ones have Trueline's own 30px"));
    // One large title is the top of a landing page.
    let (sizes, words, _) = of("titles-one", "<h1 className=\"text-5xl\">Order</h1>".into());
    assert_eq!((sizes, words.as_str()), (own(usual), "no clear size was found for titles on pages (the only one is 48px), so new ones have Trueline's own 30px"));
    let (sizes, words, _) = of("titles-none", "<h1>Order</h1>".into());
    assert_eq!((sizes, words.as_str()), (own(usual), ""));
}

/// The page can be too dark for the colour of an error. A field shows that colour too, as text and as an icon.
#[test]
fn a_new_component_is_not_to_blame_for_a_faint_design() {
    let app = App::styled("faint", "body { background: #0069a8; color: #ffffff; }\n");
    assert!(app.ok(&["init"]).contains("problems in the app. They are recorded in design/baseline.json"));
    app.ok(&["add", "field"]);
    let said = app.ok(&["check"]);
    assert!(said.contains("contrast-text  color.status.danger.fg on color.surface.page") && !said.contains("The contract of field"), "{said}");
}

/// New parts share tokens where the parts of an app can differ, and then the guide may not say that they are the same.
#[test]
fn the_guide_says_what_the_app_draws_its_own_way() {
    let theme = "@theme { --color-moss: #0f766e; --color-line: #d6e4d6; --color-ink: #1c2a1c; --color-sun: #fde68a; }
body { background: #fdfdf8; color: var(--color-ink); }\n";
    let button = "<button className=\"h-10 rounded-md bg-moss px-4 text-white\">Save</button>";
    // The page has two of everything. What comes back is what `init` says, the lines about these tokens and the parts in the guide.
    let start = |name: &str, css: &str, code: &str| {
        let app = App::styled(&format!("drawn-{name}"), &format!("{theme}{css}"));
        app.write("src/page.tsx", &format!("export default function Home() {{ return <main>{code}{code}{button}{button}</main>; }}\n"));
        app.write("src/start.tsx", "import Home from \"./page\";\nrender(<Home/>);\n");
        let said = app.ok(&["init"]);
        app.ok(&["check"]);
        let guide = app.read("DESIGN.md");
        let about = |class: &str| guide.lines().find_map(|l| l.strip_prefix(&format!("- `{class}`"))).unwrap_or_default().trim_start().to_string();
        let lines = ["h-control-md", "rounded-control", "bg-popover", "bg-sidebar", "bg-selection", "rounded-overlay", "text-foreground", "p-inset-card", "p-gutter", "shadow-raised",
            "text-label-md", "text-body-sm", "text-body-md", "bg-background", "bg-card", "text-title-lg", "text-title-md", "border-input", "p-section",
            "text-display-lg", "text-display-md", "font-body", "font-heading"].map(about);
        let part = |name: &str| guide.split(&format!("\"{name}\": {{ ")).nth(1).unwrap().split(" }").next().unwrap().to_string();
        (said, lines, part("field"), part("dialog"))
    };
    let (said, usual, field, dialog) = start("same", "", "<input className=\"h-10 rounded-md border\" />");
    assert!(!said.contains("fields are"), "{said}");
    assert_eq!(usual[..3], ["(2.5rem): Buttons, inputs and selects.", "(0.375rem): Buttons and fields.", "(#fdfdf8): Dialogs, menus and popovers."].map(String::from));
    assert!(field.contains("rounded") && field.contains("height") && dialog.contains("backgroundColor"), "{field} {dialog}");

    let (said, lines, field, _) = start("fields", "", "<input className=\"h-12 rounded-xl border\" />");
    assert!(said.contains("fields are 48px high and 12px round at the corners, but new ones are like buttons"), "{said}");
    assert_eq!(lines[..2], ["(2.5rem): Buttons. Fields in this app are 3rem high.", "(0.375rem): Buttons. Fields in this app have `rounded-xl`."].map(String::from));
    assert!(!field.contains("rounded") && !field.contains("height"), "{field}");

    // New dialogs have the text of the page, so they cannot have this colour. They can have the next one.
    let (_, lines, _, dialog) = start("dark-dialogs", "", "<dialog className=\"bg-ink p-6 text-white\" />");
    assert_eq!(lines[2], "(#fdfdf8): Menus and popovers. Dialogs in this app have `bg-ink`.");
    assert!(!dialog.contains("backgroundColor"), "{dialog}");
    let (said, lines, _, dialog) = start("dialogs", "", "<dialog className=\"bg-line p-6\" />");
    assert!(said.contains("dialogs are --color-line (used 2 times)") && dialog.contains("backgroundColor"), "{said} {dialog}");
    assert_eq!(lines[2], "(#d6e4d6): Dialogs, menus and popovers.");

    // Menus have the same corner, and one of 24px is not for them.
    let (said, lines, _, dialog) = start("round-dialogs", "", "<dialog className=\"rounded-3xl p-6\" />");
    assert!(said.contains("\n  dialogs are 24px round at the corners, but new ones have a corner of 8px\n"), "{said}");
    assert_eq!((lines[5].as_str(), usual[5].as_str()), ("(0.5rem): Menus and popovers. Dialogs in this app have `rounded-3xl`.", "(0.5rem): Dialogs and menus."));
    assert!(!dialog.contains("rounded"), "{dialog}");
    let (said, lines, _, dialog) = start("usual-dialogs", "", "<dialog className=\"rounded-lg p-6\" />");
    assert!(said.contains("\n  corners of dialogs are --radius-lg (as in your own)\n") && !said.contains("new ones are like"), "{said}");
    assert!(lines == usual && dialog.contains("rounded"), "{dialog}");

    let (said, lines, ..) = start("titles", "", "<h2 className=\"text-lg text-moss\">Late</h2>");
    assert!(said.contains("\n  titles are --color-moss, but new ones have the colour of the text\n"), "{said}");
    assert_eq!(lines[6], "(#1c2a1c): Normal text. Titles in this app have `text-moss`.");
    let (said, lines, ..) = start("dark-titles", "", "<h2 className=\"text-lg text-gray-900\">Late</h2>");
    assert!(!said.contains("titles are --") && lines[..14] == usual[..14], "nobody sees the difference: {said}");

    let (_, lines, ..) = start("sidebar", "", "<aside className=\"h-screen bg-line\" />");
    assert_eq!(lines[3], "(#fafaf9): For a new sidebar. The one in this app has `bg-line`.");
    assert_eq!(start("aside", "", "<aside className=\"bg-line\" />").1, usual, "a box beside a text");

    let (_, lines, ..) = start("selection", "::selection { background: var(--color-sun); }\n", "");
    assert_eq!(lines[4], "(#fde68a): Selected text.");
    let (_, lines, ..) = start("mixed", "::selection { background: color-mix(in oklch, var(--color-sun) 40%, transparent); }\n", "");
    assert_eq!(lines[4], format!("{} This app has a colour of its own for it, in `::selection`.", usual[4]));

    // The page has its colour from a rule, and a new value of the token does not change that rule.
    let twice = "It is written out on the page too, so change it in both places.";
    assert_eq!(usual[13], format!("(#fdfdf8): The page itself. {twice}"));
    let (said, lines, ..) = start("written-out", "body { color: #223322; }\n", "");
    assert!(said.contains("\n  text is #223322 (as in body, and it is still written out there, so change it in both places)\n"), "{said}");
    assert_eq!(lines[6], format!("(#223322): Normal text. {twice}"));
    let (said, lines, ..) = start("named", "@theme { --color-paper: #fafaf0; }\nhtml body { background: red; }\nbody { background: var(--color-paper); }\n", "");
    assert!(said.contains("\n  the page is --color-paper (as in body)\n") && lines[13] == "(#fafaf0): The page itself.", "{said} {}", lines[13]);

    // Menus, the space inside dialogs, and the edge of a page.
    let (said, lines, ..) = start("round-menus", "", "<Menu.Popup className=\"absolute rounded-sm border p-1\" />");
    assert!(said.contains("\n  corners of menus are --radius-sm (as in your own)\n") && !said.contains("new ones are like"), "{said}");
    assert_eq!(lines[5], "(0.25rem): Dialogs and menus.");
    let (said, lines, _, dialog) = start("both-round", "", "<Menu.Popup className=\"absolute rounded-sm border p-1\" /><dialog className=\"rounded-3xl p-10\" />");
    assert!(said.contains("\n  dialogs are 24px round at the corners, and menus 4px round at the corners, but new ones share a corner of 8px\n"), "{said}");
    assert!(said.contains("\n  dialogs have 40px of space inside, but new ones are like cards\n"), "{said}");
    assert_eq!(lines[5], "(0.5rem): New dialogs and menus. Dialogs in this app have `rounded-3xl`, and menus have `rounded-sm`.");
    assert_eq!(lines[7], "(1.5rem): Padding inside cards. Dialogs in this app have 2.5rem.");
    assert!(dialog.contains("rounded") && !dialog.contains("padding"), "the corner is for new ones: {dialog}");
    // Text can also be larger than usual, without a word of the page about it.
    let texts = |n: usize| format!("{}<p>Hi</p>", "<p className=\"text-lg\">Hi</p>".repeat(n));
    assert_eq!(start("larger-text", "", &texts(8)).1[12], "(1rem, 400): Normal reading text. Most text in this app is larger, often 1.125rem, as in `text-body-lg`.");
    assert_eq!(start("few-larger-texts", "", &texts(4)).1[12], usual[12]);
    let (said, lines, ..) = start("edge", "", "<div className=\"mx-auto max-w-5xl px-5 sm:px-8\"><p>Hi</p></div>");
    assert!(said.contains("\n  the edge of a page is 20px (yours is 32px on a wide screen)\n"), "{said}");
    assert_eq!(lines[8], "(1.25rem): Page edge on a phone. On a wide screen, pages in this app have 2rem.");
    let (said, lines, ..) = start("two-edges", "", "<div className=\"mx-auto max-w-5xl px-4\" /><div className=\"mx-auto max-w-5xl px-8\" />");
    assert_eq!(lines[8], "(1.5rem): Page edge of a new page.");
    assert!(said.contains("the edge of a page (now 1.5rem)"), "{said}");

    // The shadow of a card, capitals on buttons, and the size of the text.
    let card = |shadow: &str| format!("<div className=\"rounded-xl border bg-white p-6{shadow}\"><p>Hi</p></div>");
    assert_eq!(start("flat-cards", "", &card("")).1[9], ": New cards. Those in this app have no shadow.");
    assert_eq!(start("high-cards", "", &card(" shadow-lg")).1[9], ": New cards. Those in this app have `shadow-lg`.");
    assert_eq!(start("most-cards", "", &(card(" shadow-lg").repeat(4) + &card(""))).1[9], ": New cards. Most of those in this app have `shadow-lg`.");
    // Something with the name of a card that has no shadow says nothing about those that have one, and a dark one nothing about light ones.
    let panel = ".panel-dark { background: #1c2a1c; color: white; }\n";
    let panels = format!("<div className=\"panel-dark rounded-xl p-6\"><p>Hi</p></div>{}", card(" shadow-lg").replace("bg-white", "bg-line").repeat(4));
    let (said, lines, ..) = start("dark-panels", panel, &panels);
    assert!(said.contains("\n  cards are --color-line (used 8 times)\n"), "{said}");
    assert_eq!(lines[9], ": New cards. Those in this app have `shadow-lg`.");
    // The page shows through these, so no colour is theirs.
    let (said, lines, ..) = start("glass", "@utility glass { background: rgb(255 255 255 / 0.56); }\n", &card("").replace("bg-white", "glass").repeat(2));
    assert!(said.contains("nothing clear was found for the colour of cards"), "{said}");
    assert_eq!(lines[14], "(#fdfdf8): Cards and panels. Many in this app have `glass`, which lets the page through.");
    let lines = start("glass-dialogs", "", "<dialog className=\"bg-white/92 p-6\" />").1;
    assert_eq!(lines[2], "(#fdfdf8): Menus and popovers. Dialogs in this app have `bg-white/92`, which lets the page through.");
    let (said, lines, ..) = start("capitals", "button { text-transform: uppercase; letter-spacing: 0.1em; }\n", "");
    assert!(said.contains("\n  your buttons are in capitals with 0.1em between the letters, and new ones are not\n"), "{said}");
    assert!(lines[10].ends_with(": Buttons, fields and tabs. Buttons in this app are in capitals with 0.1em between the letters."), "{}", lines[10]);
    // A paler button would make the text on it too faint, so new ones go the other way.
    let hover = |class: &str| button.replace("text-white", &format!("text-white {class}")).repeat(2);
    assert!(start("paler", "", &hover("hover:bg-moss/80")).0.contains("\n  your main button gets paler under the pointer, and new ones darker, so that their text stays readable\n"));
    assert!(!start("darker", "", &hover("hover:bg-ink")).0.contains("under the pointer"));
    let (said, lines, ..) = start("capital-titles", ".display { text-transform: uppercase; font-weight: 900; }\n", "<h1 className=\"display text-5xl\">Order</h1>");
    assert!(said.contains("\n  titles on pages are in capitals, and new ones are not\n"), "{said}");
    assert_eq!(lines[15], "(3rem, 900): Page title. Those in this app are in capitals.");
    // Dialogs decide about this style, and it still says that it shrinks.
    let both = "<h2 className=\"text-2xl font-semibold sm:text-3xl\">Late</h2>".repeat(4) + "<Dialog><DialogTitle className=\"text-3xl font-semibold\">Go</DialogTitle></Dialog>";
    assert_eq!(start("two-kinds", "", &both).1[16], "(1.875rem, 600): Section title. Shrinks on small screens. Titles of dialogs in this app are 1.875rem with weight 600.");
    let (said, lines, ..) = start("small-text", "body { font-size: 13px; }\n", "");
    assert!(said.contains("\n  text in components is 13px (as on the page)\n"), "{said}");
    assert_eq!(lines[11..13], ["(0.8125rem, 400): Normal text of this app, and supporting text.", "(1rem, 400): Long texts to read. Normal text in this app is 13px, as in `text-body-sm`."].map(String::from));
    let (said, lines, ..) = start("large-text", "body { font-size: 18px; }\n", "");
    assert!(said.contains("\n  normal text is 18px (as on the page)\n") && lines[12] == "(1.125rem, 400): Normal reading text.", "{said} {}", lines[12]);
    let (said, lines, ..) = start("tiny-text", "body { font-size: 10px; }\n", "");
    assert!(said.contains("\n  text in components is 12px (the page has 10px, and that is hard to read)\n"), "{said}");
    assert_eq!(lines[12], "(1rem, 400): Long texts to read. Normal text in this app is 10px, and new parts have `text-body-sm`.");

    // The edge of a field, by the class that the theme has for it.
    let edges = ": Edges of inputs, checkboxes and outline buttons.";
    assert!(usual[17].ends_with(edges) && usual[18].ends_with(": Between sections of a new page."), "{usual:?}");
    for (name, class) in [("pale-fields", "border-line"), ("pale-fields-bracket", "border-[var(--color-line)]")] {
        let lines = start(name, "", &format!("<input className=\"h-10 rounded-md border {class}\" />")).1;
        assert!(lines[17].ends_with(&format!("{edges} Fields in this app have `border-line`, which is paler than the 3:1 that WCAG asks for.")), "{}", lines[17]);
    }
    assert!(start("strong-fields", "", "<input className=\"h-10 rounded-md border border-moss\" />").1[17].ends_with(edges));
    // Pages can agree about their edge on a phone only.
    let (said, lines, ..) = start("edges-apart", "", "<div className=\"mx-auto max-w-5xl px-5 sm:px-8\" /><div className=\"mx-auto max-w-5xl px-5 sm:px-12\" />");
    assert!(said.contains("\n  the edge of a page is 20px (as in your own on a phone)\n"), "{said}");
    assert_eq!(lines[8], "(1.25rem): Page edge on a phone. On a wide screen, pages in this app do not all have the same.");
    // A font without a variable stays in the stylesheet too.
    let fonts = "body { font-family: \"Nunito\", sans-serif; }\n.font-heading { font-family: \"Lora\", serif; }\n";
    let lines = start("two-fonts", fonts, "<h1 className=\"font-heading text-3xl\">Order</h1>").1;
    assert_eq!(lines[21..], [
        "(Nunito): Font of the text. It is written out on the page too, so change it in both places.",
        "(Lora): Font of titles. It is written out in `.font-heading` too, so change it in both places.",
    ].map(String::from));
    let lines = start("theme-font", "@theme { --font-sans: \"Nunito\", sans-serif; }\nbody { font-family: \"Nunito\", sans-serif; }\n", "").1;
    assert_eq!(lines[21], "(Nunito): Font of the text. It is written out on the page too, so change it in both places.", "the font of the theme is there twice too");
    assert_eq!(start("named-font", "@theme { --font-sans: \"Nunito\", sans-serif; }\nbody { font-family: var(--font-sans); }\n", "").1[21], usual[21]);
    // Text of the page that is not as thin as a browser makes it.
    let (said, lines, ..) = start("medium-text", "body { font-weight: 500; }\n", "");
    assert!(said.contains("\n  normal text has a weight of 500 (as on the page)\n"), "{said}");
    assert!(lines[11].starts_with("(0.875rem, 500): ") && lines[12].starts_with("(1rem, 500): ") && usual[12].starts_with("(1rem, 400): "), "{:?}", &lines[11..13]);
    // No text style sets the shape of the letters, so the class of the app for it goes on new titles too.
    let poster = "@utility poster { font-variation-settings: \"SOFT\" 100; }\n.wide { font-stretch: 125%; }\n";
    let titles = |class: &str| format!("<h1 className=\"{class} text-4xl\">Order</h1><h2 className=\"{class} text-2xl\">Lines</h2><h3 className=\"text-lg\">Total</h3>");
    let (said, lines, ..) = start("letters", poster, &titles("poster"));
    assert!(said.contains("\n  titles have .poster, which also sets the shape of the letters, and new ones do not\n"), "{said}");
    assert!(lines[15..17].iter().all(|line| line.ends_with("Titles in this app also have `.poster`, for the shape of their letters.")), "{:?}", &lines[15..17]);
    assert!(start("letters-rule", poster, &titles("wide")).1[15].contains("`.wide`"));
    // Only the titles of pages have it here.
    let pages = "<><main><h1 className=\"poster text-4xl\">Order</h1><section><h2 className=\"text-2xl\">Lines</h2></section></main><main><h1 className=\"poster text-4xl\">Team</h1></main></>";
    let (said, lines, ..) = start("letters-page", poster, pages);
    assert!(said.contains("\n  titles of pages have .poster, which also sets the shape of the letters, and new ones do not\n"), "{said}");
    assert_eq!([15, 16].map(|i| lines[i].contains("`.poster`")), [true, false], "{:?}", &lines[15..17]);
    // Titles that are thinner than the text of the page.
    let (_, lines, ..) = start("thin-titles", "body { font-weight: 500; }\nh1, h2, h3 { font-weight: 400; }\n", "<h1 className=\"text-4xl\">Order</h1><h2 className=\"text-xl\">Lines</h2><h2 className=\"text-xl\">Total</h2>");
    assert!([15, 16, 19, 20].iter().all(|i| lines[*i].contains("rem, 400): ")) && lines[12].contains("rem, 500): "), "{lines:?}");
    assert!(!start("letters-one", poster, "<h1 className=\"poster text-4xl\">Order</h1><h1 className=\"text-4xl\">Team</h1>").1[15].contains("poster"), "one of two");
    // The style for the top of a landing page, and titles without a usual size.
    let lines = start("large-titles", "", "<h1 className=\"text-4xl font-black sm:text-6xl\">Order</h1>").1;
    assert!(lines[19].ends_with(" Those in this app are 3.75rem.") && !lines[20].contains("Those in this app"), "{:?}", &lines[19..21]);
    let lines = start("many-titles", "", &["text-xl", "text-2xl", "text-3xl", "text-4xl"].map(|size| format!("<h1 className=\"{size}\">Order</h1>")).concat()).1;
    assert!(lines[15].ends_with(": Page title. Titles of pages in this app are 1.25rem to 2.25rem, with no usual size."), "{}", lines[15]);
    // The guide asks for sentence case, and says where the capitals come from.
    let app = App::styled("drawn-voice", &format!("{theme}button {{ text-transform: uppercase; }}\n"));
    app.write("src/app.tsx", &format!("export function App() {{ return <main>{button}{button}</main>; }}\n"));
    app.ok(&["init"]);
    let guide = app.read("DESIGN.md");
    let case = guide.lines().find_map(|l| l.strip_prefix("- **Case:** ")).unwrap_or_default();
    assert_eq!(case, "Write every text in sentence case. Buttons in this app get their capitals from a class.");
}

/// A template has a name for the main button and one for the text. The pages can have names of their own for the same colours. One
/// change of the token reaches both, and in the browser each name keeps its own value, because something else can change only one.
#[test]
fn two_names_for_one_colour_change_together() {
    let theme = "@theme { --color-primary: #0f766e; --color-moss: #0f766e; --color-foreground: #1c2a1c; --color-ink: #1c2a1c; }\nbody { background: #fdfdf8; color: var(--color-ink); }\n";
    let page = "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n";
    for (name, css, code) in [
        ("same", "", "export const Late = () => <p style={{ color: \"var(--color-moss)\" }}>Late</p>;\n"),
        ("script", "", "export const paint = (color) => document.documentElement.style.setProperty(\"--color-moss\", color);\n"),
        ("part", ".garden { --color-moss: #14532d; }\n", "export const Garden = () => <section className=\"garden\"><p>Hi</p></section>;\n"),
    ] {
        let app = App::styled(&format!("twins-{name}"), &format!("{theme}{css}"));
        app.write("src/page.tsx", &format!("{page}{code}"));
        let said = app.ok(&["init"]);
        for words in ["your main button has --color-moss, so the token of --color-primary points at that one now", "your text has --color-ink, so the token of --color-foreground points at that one now"] {
            assert!(said.contains(&format!("\n  {words}\n")), "{name}: {said}");
        }
        assert!(app.keep().is_empty(), "no variable stays behind: {said}");
        app.ok(&["sync", "--check"]);
        let lines = || {
            let css = app.read("design/trueline.css");
            ["--color-primary", "--color-moss", "--color-foreground", "--color-ink"].map(|name| css.lines().filter_map(|l| Some(l.trim().strip_prefix(name)?.strip_prefix(": ")?.trim_end_matches(';').to_string())).collect::<Vec<_>>().join(" "))
        };
        assert_eq!(lines(), ["#0f766e", "#0f766e", "#1c2a1c", "#1c2a1c"], "{name}");
        let mut tokens = app.json("design/tokens/semantic.json");
        tokens["custom"]["color-moss"]["$value"] = json!({ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" });
        app.write("design/tokens/semantic.json", &tokens.to_string());
        app.ok(&["sync"]);
        assert_eq!(lines()[..2], ["#000000", "#000000"], "{name}");
    }
}

/// The main button has the name of the text here, and the text has the one of the main button.
#[test]
fn two_names_can_each_stand_for_the_other_one() {
    let theme = ":root { --background: #ffffff; --foreground: #111111; --primary: #111111; --muted-foreground: #666666; }
.dark { --background: #111111; --foreground: #ffffff; --primary: #ffffff; --muted-foreground: #999999; }
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); --color-primary: var(--primary); --color-muted-foreground: var(--muted-foreground); }\n";
    let app = App::styled("both-ways", theme);
    app.write("src/page.tsx", "export const Page = () => <main className=\"min-h-screen bg-background text-primary\"><button className=\"bg-foreground text-background\">Save</button><button className=\"bg-foreground text-background\">Send</button></main>;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("your main button has --foreground, so the token of --primary points at that one now") && !said.contains("your text has --primary"), "{said}");
    assert_eq!(app.differences(theme), [""; 0]);
    // The same with other names between the two.
    let long: String = (2..12).map(|n| format!(" --color-s{n}: var(--color-s{});", n - 1)).collect();
    let app = App::styled("a-long-way", &format!("@theme {{ --color-primary: #0f766e; --color-s1: var(--color-primary);{long} --color-moss: var(--color-s11); }}\n"));
    app.write("src/page.tsx", "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains("points at that one now"), "{said}");
}

/// Links in new components change along with the main button, when they have its colour and the app has no name of its own for them.
#[test]
fn links_in_the_colour_of_the_main_button_follow_it() {
    let page = "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n";
    for (name, more, want) in [("same", "", json!("{color.action.primary.bg}")), ("own", " --color-link: #1d4ed8;", Value::Null)] {
        let app = App::styled(&format!("links-{name}"), &format!("@theme {{ --color-moss: #0f766e;{more} }}\n"));
        app.write("src/page.tsx", page);
        app.ok(&["init"]);
        let link = app.json("design/tokens/semantic.json")["color"]["text"]["link"]["$value"].clone();
        assert!(if want.is_null() { link["hex"] == "#1d4ed8" } else { link == want }, "{name}: {link}");
        app.ok(&["check"]);
    }
}

/// In a template of shadcn the words on a red button had the red of the button, because that name was for red text on a page.
#[test]
fn words_on_a_red_button_can_be_seen() {
    let app = App::styled("one-red", ":root { --background: #ffffff; --foreground: #0a0a0a; --destructive: #c81e1e; --destructive-foreground: #c81e1e; }\n\
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); --color-destructive: var(--destructive); --color-destructive-foreground: var(--destructive-foreground); }\n");
    app.write("src/page.tsx", "export const Page = () => <main><p className=\"text-destructive-foreground\">Too late</p><button className=\"bg-destructive text-white\">Delete</button></main>;\n");
    let before = app.read("src/styles.css");
    app.ok(&["init"]);
    assert_eq!(app.differences(&before), [""; 0]);
    app.ok(&["add", "button"]);
    let (button, guide) = (app.read("src/components/ui/button.tsx"), app.read("DESIGN.md"));
    assert!(button.contains("bg-destructive") && button.contains("text-ui-destructive-foreground"), "{button}");
    assert!(guide.contains("\"destructive\": \"#c81e1e\"") && guide.contains("\"ui-destructive-foreground\": \"#ffffff\""), "{guide}");
    // Nothing that cannot be read is written down as known.
    assert!(!app.has("design/baseline.json"));
    app.ok(&["check"]);
}

/// A rule for every button, outside a layer, wins from the classes of a new one.
#[test]
fn rules_that_win_from_new_components_are_named() {
    let said = |name: &str, css: &str| {
        let app = App::styled(&format!("wins-{name}"), &format!("@theme {{ --color-moss: #0f766e; }}\n{css}\n"));
        app.write("src/page.tsx", "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button></main>;\n");
        let said = app.ok(&["init"]);
        said.lines().find(|l| l.contains("outside `@layer`, so")).unwrap_or_default().trim().to_string()
    };
    let end = "Put it in `@layer base`, and look at your own pages after that.";
    assert_eq!(said("focus", "*:focus { outline: none; }"),
        format!("A rule of yours stands outside `@layer`, so new components cannot change what it sets: `*:focus` sets the ring around what has the focus (src/styles.css:3). {end}"));
    assert_eq!(said("reset", "button, input { border: none; background: none; font: inherit; }\na { color: inherit; }"),
        "Some rules of yours stand outside `@layer`, so new components cannot change what they set: `button` sets the edge and the background (src/styles.css:3), `a` sets the colour of the text (src/styles.css:4). Put them in `@layer base`, and look at your own pages after that.");
    for (name, css) in [
        ("layer", "@layer base { button { background: none; } }"), ("class", ".btn { background: none; }\n.box a { color: inherit; }"),
        ("box", "*, *::before { box-sizing: border-box; margin: 0; }"), ("paper", "@media print { a { color: black; } }"), ("clear", ":focus-visible { outline: 2px solid transparent; }"),
    ] {
        assert_eq!(said(name, css), "", "{css}");
    }
}

/// An accent only changes the button. It can lie over a light page and over a dark one, and links have to be readable on both.
#[test]
fn links_do_not_follow_an_accent_that_nobody_can_read() {
    let css = ":root { --background: #ffffff; --foreground: #0a0a0a; --primary: #1d4ed8; --primary-foreground: #ffffff; }\n\
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); --color-primary: var(--primary); --color-primary-foreground: var(--primary-foreground); }\n";
    let page = "const root = document.documentElement;\nexport const dark = () => root.classList.toggle(\"dark\");\nexport const accent = (name: string) => { root.dataset.accent = name; };\n\
export const Page = () => <main><button className=\"bg-primary text-primary-foreground\">Save</button><button className=\"bg-primary text-primary-foreground\">Send</button></main>;\n";
    let main = json!("{color.action.primary.bg}");
    let night = ".dark { --background: #0a0a0a; --foreground: #fafafa; }\n";
    for (name, accent, night, follows) in [("violet", "#5b21b6", night, false), ("yellow", "#facc15", "", false), ("green", "#166534", "", true)] {
        let app = App::styled(&format!("accent-{name}"), &format!("{css}{night}[data-accent=\"{name}\"] {{ --primary: {accent}; }}\n"));
        app.write("src/page.tsx", page);
        app.ok(&["init"]);
        let link = |file: &str| app.json(file)["color"]["text"]["link"]["$value"].clone();
        let all = [link("design/tokens/semantic.json"), link(&format!("design/tokens/modes/accent-{name}.json"))];
        assert_eq!(all.contains(&main), follows, "{name}: {all:?}");
    }
}

/// Tailwind's hex for a colour is only what a common screen can show of it.
#[test]
fn a_wide_colour_is_not_the_hex_beside_it() {
    let page = "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><button className=\"bg-moss text-white\">Send</button></main>;\n";
    for (name, primary, moss, is_one) in [
        ("wide", "oklch(0.723 0.219 149.579)", "#00c950", false), ("wide-both", "oklch(0.723 0.219 149.579)", "oklch(72.3% 0.219 149.579)", true),
        ("narrow", "rgb(15 118 110)", "#0f766e", true),
    ] {
        let app = App::styled(&format!("hex-{name}"), &format!("@theme {{ --color-primary: {primary}; --color-moss: {moss}; }}\n"));
        app.write("src/page.tsx", page);
        let said = app.ok(&["init"]);
        assert_eq!(said.contains("points at that one now"), is_one, "{name}: {said}");
    }
}

/// `@utility text-*` takes every class that starts like that, so no other name would help.
#[test]
fn a_utility_of_the_app_for_every_name() {
    for utility in ["@utility text-* { color: --value(--color-*); }", "@utility text-shadow-* { text-shadow: 0 1px 2px --value(--color-*); }", "@utility rounded-* { border-radius: --value(integer); }"] {
        let app = App::styled("open-utility", &format!("@theme {{ --color-moss: #0f766e; }}\n{utility}\n"));
        app.write("src/page.tsx", "export const Page = () => <main className=\"text-moss rounded-3 text-shadow-moss\"><button className=\"bg-moss text-white\">Save</button></main>;\n");
        let said = app.ok(&["init"]);
        assert!(app.styles().contains(utility.split_once('{').unwrap().0), "{said}");
        app.ok(&["sync", "--check"]);
    }
}

/// Tokens have no word for `!important`, and a style on the page would win from the variable without it.
#[test]
fn a_variable_that_always_wins_stays_in_the_stylesheet() {
    let css = "@theme { --color-moss: #0f766e; --color-fern: #4d7c0f; }\n:root { --color-moss: #0f766e !important; }\n";
    let app = App::styled("forced", css);
    app.write("src/page.tsx", "export const Page = () => <main><button className=\"bg-moss text-white\">Save</button><i className=\"bg-fern\" /></main>;\n");
    let said = app.ok(&["init"]);
    let own = app.read("src/styles.css");
    assert!(own.contains("--color-moss: #0f766e !important") && !own.contains("--color-fern"), "{said}\n{own}");
    assert_eq!(app.differences(css), [""; 0]);
}

/// In the dark theme of shadcn the lightest grey for a chosen row is the colour of a card, and nobody would see the row there.
#[test]
fn a_chosen_row_shows_on_a_card() {
    let app = App::new("empty", "chosen");
    let css = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/looks/shadcn/src/index.css")).unwrap();
    app.write("src/styles.css", &css.replace("@import \"tw-animate-css\";\n", ""));
    app.ok(&["init"]);
    let theme = Theme::parse(&app.styles());
    for mode in theme.modes(|_| true) {
        let [row, page, card, menu] = ["selected", "background", "card", "popover"].map(|name| theme.utility_color(&mode, name).unwrap_or_else(|| panic!("{name} in {}", mode.name)));
        assert!([page, card, menu].iter().all(|on| (row.oklch()[0] - on.oklch()[0]).abs() > 0.02), "{}: {} on {} and {}", mode.name, row.hex(), page.hex(), card.hex());
    }
}

/// Trueline says how the parts of an app differ from a token, and what the app says about it stays beside that.
#[test]
fn a_comment_stays_beside_the_words_of_trueline() {
    let css = "@theme {\n  --color-brand: #0f766e;\n  /* The edge of a page, agreed with the printers. */\n  --spacing-gutter: 1rem;\n  --radius-overlay: 8px; /* Ours too. */\n}\n";
    let app = App::styled("kept-comment", css);
    app.write("src/page.tsx", "const Card = () => <dialog className=\"rounded-3xl p-6\"><p>Hi</p></dialog>;
export const Page = () => <div className=\"mx-auto max-w-5xl px-4 md:px-10\"><Card /><Card /><div role=\"menu\" className=\"absolute rounded-none border\" /></div>;\n");
    app.ok(&["init"]);
    let guide = app.read("DESIGN.md");
    for words in ["On a wide screen, pages in this app have 2.5rem. The edge of a page, agreed with the printers.", ". Ours too."] {
        assert!(guide.contains(words), "{words} is not in {guide}");
    }
}

/// A variable and the name that `@theme` has for it can both have a comment, and only the token is left.
#[test]
fn two_comments_about_one_colour_both_stay() {
    let css = ":root {\n  --ink: #1f2937; /* Not black: easier on the eyes. */\n  --moss: #0f766e; /* The brand. */\n}\n@theme inline {\n  --color-ink: var(--ink); /* Text. */\n  --color-moss: var(--moss); /* The brand. */\n}\n";
    let app = App::styled("two-comments", css);
    app.ok(&["init"]);
    let all = ["tokens/semantic.json", "tokens/primitive.json"].map(|file| app.read(&format!("design/{file}"))).concat() + &app.styles();
    for words in ["Not black: easier on the eyes.", "Text."] {
        assert!(all.contains(words), "{words} is lost");
    }
    assert!(!all.contains("The brand. The brand."), "one that says the same twice comes once");
}

/// When the quiet text of an app is weak, only a black sidebar would make it readable on a white page.
#[test]
fn a_surface_stays_on_the_side_of_the_page() {
    let theme = |quiet: &str, dark: &str| format!(":root {{ --background: #ffffff; --foreground: #111111; --muted-foreground: {quiet}; }}
.dark {{ --background: #111111; --foreground: #eeeeee; --muted-foreground: {dark}; }}
@theme inline {{ --color-background: var(--background); --color-foreground: var(--foreground); --color-muted-foreground: var(--muted-foreground); }}\n");
    for (name, quiet, dark) in [("weak", "#9ca3af", "#6b7280"), ("enough", "#6b7280", "#a1a1aa")] {
        let app = App::styled(&format!("side-{name}"), &theme(quiet, dark));
        app.ok(&["init"]);
        let theme = Theme::parse(&app.read("design/trueline.css"));
        for mode in theme.modes(|_| true) {
            let lightness = |name: &str| theme.color(&mode, &format!("var({name})")).unwrap().oklch()[0];
            let [page, side, card, text] = ["--background", "--sidebar", "--card", "--sidebar-foreground"].map(lightness);
            assert!((page - side).abs() < 0.2 && (page - card).abs() < 0.2 && (page - text).abs() > 0.3, "{name} {}: {page} {side} {card} {text}", mode.name);
        }
        app.ok(&["check"]);
    }
}

/// A title is no smaller than the text under it.
#[test]
fn titles_grow_with_the_text_of_the_page() {
    let sizes = |name: &str, css: &str| {
        let app = App::styled(name, css);
        app.ok(&["init"]);
        let tokens = app.json("design/tokens/semantic.json");
        ["body.md", "body.lg", "heading.sm", "heading.md", "title.md", "title.lg"].map(|style| {
            let (group, name) = style.split_once('.').unwrap();
            tokens["type"][group][name]["$value"]["fontSize"]["value"].as_f64().unwrap()
        })
    };
    assert_eq!(sizes("text-usual", "body { color: #111; }\n"), [1.0, 1.125, 1.0, 1.125, 1.5, 1.875]);
    assert_eq!(sizes("text-17", "body { font-size: 17px; }\n"), [1.0625, 1.1875, 1.0625, 1.1875, 1.5, 1.875]);
    assert_eq!(sizes("text-18", "body { font-size: 18px; }\n"), [1.125, 1.25, 1.125, 1.25, 1.5, 1.875]);
    assert_eq!(sizes("text-20", "body { font-size: 20px; }\n"), [1.25, 1.4375, 1.25, 1.4375, 1.5625, 1.875]);
    assert_eq!(sizes("text-24", "body { font-size: 24px; }\n"), [1.5, 1.6875, 1.5, 1.6875, 1.875, 2.25]);
}

/// The code does not say which one is for the main action, so a person hears about both.
#[test]
fn two_strong_buttons_are_named_with_their_numbers() {
    let button = "import { cva } from \"class-variance-authority\";
const buttonVariants = cva(\"h-10 rounded-md\", { variants: { variant: { default: \"bg-moss text-white\", plum: \"bg-plum text-white\" } }, defaultVariants: { variant: \"default\" } });
export function Button({ variant, ...props }) { return <button className={buttonVariants({ variant })} {...props} />; }\n";
    let start = |name: &str, plum: usize| {
        let app = App::styled(name, "@theme { --color-moss: #0f766e; --color-plum: #6b2140; }\n");
        app.write("src/button.tsx", button);
        let page = "<Button>Save</Button>".repeat(2) + &"<Button variant=\"plum\">Order</Button>".repeat(plum);
        app.write("src/page.tsx", &format!("import {{ Button }} from \"./button\";\nexport default function Home() {{ return <main>{page}</main>; }}\n"));
        app.write("src/start.tsx", "import Home from \"./page\";\nrender(<Home/>);\n");
        (app.ok(&["init"]), app.json("design/tokens/semantic.json")["color"]["action"]["primary"]["bg"]["$value"].clone())
    };
    let (said, main) = start("two-buttons", 3);
    assert!(said.contains("the main button is --color-moss (on 2 of yours), but 3 of yours are --color-plum"), "{said}");
    let (usual, same) = start("two-buttons-usual", 1);
    assert!(usual.contains("the main button is --color-moss (used 2 times)") && !usual.contains("of yours are"), "{usual}");
    assert_eq!(main, same);
}

#[test]
fn titles_on_landing_pages_can_have_a_font_of_their_own() {
    let own = "<h1 className=\"font-display text-6xl font-normal tracking-tight\">Plants</h1>";
    let start = |name: &str, large: &str| {
        let app = App::styled(name, "@theme { --font-display: Lora, serif; }\n");
        let page = "<h1 className=\"text-2xl font-semibold\">Orders</h1>".repeat(5);
        app.write("src/page.tsx", &format!("export default function Home() {{ return <main>{page}{large}</main>; }}\n"));
        app.write("src/start.tsx", "import Home from \"./page\";\nrender(<Home/>);\n");
        let said = app.ok(&["init"]);
        app.ok(&["check"]);
        (said, app.json("design/tokens/semantic.json")["type"].clone())
    };
    let (said, style) = start("landing", &own.repeat(2));
    assert!(said.contains("  titles are 24px on pages (as in your own)\n  titles on landing pages have --font-display\n"), "{said}");
    for size in ["lg", "md"] {
        let look = &style["display"][size]["$value"];
        assert_eq!((&look["fontFamily"], &look["fontWeight"]), (&json!("{custom.font-display}"), &json!("{font.weight.regular}")));
        let em = look["letterSpacing"]["value"].as_f64().unwrap() / look["fontSize"]["value"].as_f64().unwrap();
        assert!((em + 0.025).abs() < 1e-4, "`tracking-tight` in a size of its own: {em}");
    }
    assert_eq!(style["title"]["lg"]["$value"]["fontFamily"], "{font.family.heading}");
    // Two that differ say nothing.
    let (said, style) = start("landings", &format!("{own}<h1 className=\"text-6xl font-black\">Tools</h1>"));
    assert!(!said.contains("landing pages"), "{said}");
    assert_eq!(style["display"]["lg"]["$value"]["fontFamily"], "{font.family.heading}");
}

/// The app chooses the colour under the pointer, and nobody could tell that a button is pressed when that has nearly the same one.
/// A press goes on in the same direction, as far as the text can be read there.
#[test]
fn a_pressed_button_is_another_colour_than_the_one_under_the_pointer() {
    let theme = "@theme { --color-paper: #ffffff; --color-moss: #0f766e; --color-moss-pale: #3f918b; --color-moss-deep: #0d6a63; --color-cloud: #f4f4f2; --color-fog: #dcdcda; --color-ink: #1c1c1c;
--color-lake: #1447e6; --color-lake-deep: #193cb8; --color-secondary: #dbeafe; --color-secondary-hover: #bfdbfe; --color-secondary-foreground: #1d4ed8; }
body { background: var(--color-paper); color: var(--color-ink); }\n";
    let apart = |a: Color, b: Color| {
        let [a, b] = [a, b].map(|c| c.oklch()).map(|[l, c, h]| [l, c * h.to_radians().cos(), c * h.to_radians().sin()]);
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
    };
    for (name, class, goes_on) in [
        ("near", "bg-moss text-white hover:bg-moss-deep", true), ("far", "bg-moss text-white hover:bg-moss-pale", false), ("pale", "bg-cloud text-ink hover:bg-fog", true),
        ("text", "bg-moss text-white hover:bg-moss-pale hover:text-ink", true), ("deep", "bg-lake text-white hover:bg-lake-deep", true),
        ("little-room", "bg-secondary text-secondary-foreground hover:bg-secondary-hover", false), ("hardly-any", "bg-secondary text-secondary-foreground hover:bg-secondary-hover", false),
    ] {
        let (least, theme) = match name {
            "hardly-any" => (0.015, theme.replace("#dbeafe", "#f7fee7").replace("#bfdbfe", "#ecfcca").replace("#1d4ed8", "#497d00")),
            _ => (0.02, theme.to_string()),
        };
        let app = App::styled(&format!("pressed-{name}"), &theme);
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"rounded-md px-4 {class}\">Save</button>").repeat(3)));
        app.ok(&["init"]);
        let first = if class.contains("secondary") { "--color-secondary" } else { "--color-primary" };
        let color = |end: &str| Color::parse_css(&shown(&app, &format!("{first}{end}"))).unwrap();
        let [usual, hover, pressed] = ["", "-hover", "-pressed"].map(color);
        let all = format!("{name}: {} {} {}", usual.hex(), hover.hex(), pressed.hex());
        assert!(apart(hover, pressed) >= least && apart(usual, pressed) >= least, "{all}");
        let [usual, now, then] = [usual, hover, pressed].map(|c| c.oklch()[0]);
        assert_eq!((then - now) * (now - usual) > 0.0, goes_on, "{all}");
        let text = color("-hover-foreground");
        assert!(ratio(&text, &pressed) >= ratio(&text, &hover).min(4.5), "{all}");
        app.ok(&["check"]);
    }
}

/// On a white button there is little room between a colour that shows and one on which its text cannot be read. The text goes along.
#[test]
fn a_pale_button_shows_that_it_is_pressed_and_can_be_read() {
    let names = ["page", "ink", "secondary", "secondary-foreground"].map(|name| format!("--color-{name}: var(--{name}); ")).concat();
    let theme = |bg: &str, text: &str, more: &str| format!(":root {{ --page: #ffffff; --ink: #111111; --secondary: {bg}; --secondary-foreground: {text}; {more}}}
.dark {{ --page: #111111; --ink: #f5f5f5; --secondary: #1f2937; --secondary-foreground: #f9fafb; }}\n@theme inline {{ {names}}}\nbody {{ background: var(--page); color: var(--ink); }}\n");
    let apart = |a: Color, b: Color| (a.oklch()[0] - b.oklch()[0]).abs();
    let start = |name: &str, css: &str, class: &str| {
        let app = App::styled(&format!("pale-{name}"), css);
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"bg-secondary px-4 text-secondary-foreground {class}\">Save</button>").repeat(3)));
        app.ok(&["init"]);
        app.ok(&["check"]);
        let tokens = app.json("design/tokens/semantic.json")["color"]["action"]["secondary"].clone();
        let [usual, hover, pressed, text, own] = ["", "-hover", "-pressed", "-hover-foreground", "-foreground"].map(|end| Color::parse_css(&shown(&app, &format!("--color-secondary{end}"))).unwrap());
        let all = format!("{name}: {} {} {} with {}", usual.hex(), hover.hex(), pressed.hex(), text.hex());
        assert!(apart(usual, hover) >= 0.01 && apart(hover, pressed) >= 0.01, "{all}");
        ((app, tokens), [ratio(&text, &hover).min(ratio(&text, &pressed)), ratio(&own, &usual), ratio(&own, &pressed)], text == own, all)
    };
    for (name, bg, text, stays) in [
        ("blue", "#ffffff", "#3b82f6", false), ("orange", "#ffffff", "#ea580c", false), ("faint", "#ffffff", "#9ca3af", false), ("gray", "#ffffff", "#6b7280", false),
        ("little", "#ffffff", "#737373", false), ("limit", "#ffffff", "#767676", false), ("tinted", "#f3f4f6", "#6b7280", false), ("strong", "#ffffff", "#111827", true),
    ] {
        let ((app, tokens), [reads, ..], is_same, all) = start(name, &theme(bg, text, ""), "");
        assert!(reads >= 4.5 && is_same == stays, "{all}: {reads}");
        // The dark theme has another button, and its text says nothing about this one.
        let dark = &app.json("design/tokens/modes/dark.json")["color"]["action"]["secondary"]["fg-hover"]["$value"];
        assert_eq!((dark == "{color.action.secondary.fg}", tokens["fg-hover"]["$value"] == "{color.action.secondary.fg}"), (!stays, stays), "{all}");
        assert_eq!(tokens["fg-hover"]["$description"].as_str().unwrap().contains("Made from the text of the button"), !stays, "{all}");
    }
    // The app chose the colour under the pointer itself, and the text on it.
    let own = theme("#f3f4f6", "#6b7280", "--secondary-hover: #ffffff; ") + "@theme inline { --color-secondary-hover: var(--secondary-hover); }\n";
    let (_, [_, usual, pressed], is_same, all) = start("own", &own, "hover:bg-secondary-hover");
    assert!(is_same && pressed >= usual.min(4.5), "{all}: {pressed}");
}

#[test]
fn a_colour_says_what_it_was_made_from() {
    let start = |name: &str, hover: &str| {
        let app = App::styled(name, "@theme { --color-moss: #0f766e; --color-pine: #134e4a; }\n");
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"bg-moss px-4 text-white {hover}\">Save</button>").repeat(2)));
        app.ok(&["init"]);
        let (ranges, tokens) = (app.json("design/tokens/primitive.json"), app.json("design/tokens/semantic.json"));
        (["bg-hover", "bg-pressed"].map(|slot| tokens["color"]["action"]["primary"][slot]["$description"].clone()), ranges["primitive"]["$description"].as_str().unwrap().to_string())
    };
    let pressed = "While it is pressed. Made from the colour of the button, so change both together.";
    let (made, ranges) = start("made", "");
    assert_eq!(made, ["Under the pointer. Made from the colour of the button, so change both together.", pressed]);
    assert!(ranges.ends_with("Its own colours are in semantic.json, and a change here does not reach them."), "{ranges}");
    let (own, _) = start("own-hover", "hover:bg-pine");
    assert_eq!(own, ["Under the pointer.", pressed], "the app chose this one itself");
    // In a new app every colour comes from the ranges.
    let app = App::new("empty", "ranges");
    app.ok(&["init"]);
    assert!(!app.read("design/tokens/primitive.json").contains("does not reach them"));
}

#[test]
fn what_the_app_says_about_a_theme_goes_along() {
    let dark = "/* At night the page is nearly black, so that the photos stand out. */\n.dark {\n  --moss: #5eead4;\n}\n";
    let app = App::styled("about", &format!("/* Colours of the garden.\n   Ask before you change one. */\n:root {{\n  --moss: #0f766e; /* The brand. */\n}}\n\n{dark}"));
    app.ok(&["init"]);
    let about = |file: &str| app.json(&format!("design/tokens/{file}.json"))["$description"].clone();
    assert_eq!([about("semantic"), about("modes/dark")], ["Colours of the garden. Ask before you change one.", "At night the page is nearly black, so that the photos stand out."]);
    assert_eq!(app.json("design/tokens/semantic.json")["custom"]["moss"]["$description"], "The brand.");
    assert!(!app.read("src/styles.css").contains("/*"), "{}", app.read("src/styles.css"));
    // With a rule left in the block, the words stay above it.
    let app = App::styled("about-more", &format!(":root {{ --moss: #0f766e; }}\n{}", dark.replace("}\n", "  color: red;\n}\n")));
    app.ok(&["init"]);
    assert!(app.read("src/styles.css").contains("stand out. */\n.dark {\n  color: red;\n}"), "{}", app.read("src/styles.css"));
    assert!(app.json("design/tokens/modes/dark.json")["$description"].is_null());
}

/// The line under a chosen tab has the colour of the main button, as long as that can be seen on the page.
#[test]
fn a_mark_is_like_the_main_button_where_it_shows() {
    for (name, main, text, is_like) in [("strong", "#7b2f63", "white", true), ("pale", "#fde68a", "black", false)] {
        let app = App::styled(&format!("mark-{name}"), &format!("@theme {{ --color-own: {main}; }}\n"));
        app.write("src/page.tsx", &format!("export const Page = () => <p>{}</p>;\n", format!("<button className=\"h-10 rounded-md bg-own px-4 text-{text}\">Save</button>").repeat(3)));
        app.ok(&["init"]);
        let marker = &app.json("design/tokens/semantic.json")["color"]["marker"]["$value"];
        assert_eq!(marker == "{color.action.primary.bg}", is_like, "{name}: {marker}");
        assert!(app.ok(&["check"]).contains("0 blocking"));
    }
}

/// Some apps have a light theme from the start, and a page that is always dark.
#[test]
fn a_theme_that_nobody_sees_is_said() {
    let css = ":root { --background: #ffffff; --foreground: #111111; }\n.dark { --background: #0c0c0c; --foreground: #eeeeee; }
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); }\n";
    let words = "the app always shows its dark theme, so nobody sees the values of light";
    let page = |app: &App| app.json("design/tokens/semantic.json")["color"]["surface"]["page"]["$description"].as_str().unwrap().to_string();
    let app = App::styled("always-dark", css);
    let html = app.read("index.html");
    app.write("index.html", &html.replacen("<html", "<html class=\"dark\"", 1));
    let said = app.ok(&["init"]);
    assert!(said.contains(&format!("\n  {words}\n")), "{said}");
    assert_eq!(page(&app), "The page itself. This app always shows its dark theme, so people see the values of that one.");
    // With a switch, people see both, and without any of it only the light one.
    let app = App::styled("both-themes", css);
    app.write("index.html", &html.replacen("<html", "<html class=\"dark\"", 1));
    app.write("src/switch.tsx", "export const Switch = () => <button onClick={() => document.documentElement.classList.toggle(\"dark\")}>Theme</button>;\n");
    assert!(!app.ok(&["init"]).contains(words) && page(&app) == "The page itself.");
    let app = App::styled("only-light", css);
    assert!(!app.ok(&["init"]).contains("always shows") && page(&app) == "The page itself.");
}

/// Most buttons of an app can have a size that is not the usual one. What to add next is what the app does not have yet.
#[test]
fn the_size_that_most_buttons_have_is_said() {
    let of = |name: &str, code: &str| {
        let app = App::styled(&format!("sizes-{name}"), "@theme { --color-moss: #0f766e; }\n");
        app.write("src/components/ui/button.tsx", "import { cva } from \"class-variance-authority\";
const button = cva(\"rounded-md bg-moss px-4 text-white\", { variants: { size: { default: \"h-9\", sm: \"h-8\", lg: \"h-10\", icon: \"h-9 w-9\" } }, defaultVariants: { size: \"default\" } });
export function Button({ size, ...props }) { return <button className={button({ size })} {...props} />; }\n");
        app.write("src/page.tsx", &format!("import {{ Button }} from \"./components/ui/button\";\nexport default function Page() {{ return <main>{code}</main>; }}\n"));
        app.write("src/start.tsx", "import Page from \"./page\";\nrender(<Page/>);\n");
        let said = app.ok(&["init"]);
        let height = app.json("design/tokens/semantic.json")["size"]["control"]["md"]["$description"].as_str().unwrap().to_string();
        (said, height)
    };
    let small = "<Button size=\"sm\">Save</Button>";
    let (said, height) = of("small", &(small.repeat(9) + "<Button>Go</Button>"));
    assert!(said.contains("\n  most of your buttons are 32px, the small size\n"), "{said}");
    assert_eq!(height, "Buttons, inputs and selects. Most buttons in this app are 2rem, as in `h-control-sm`.");
    assert!(said.contains(" add field input select  "), "it has a button already: {said}");
    let (said, height) = of("usual", &(small.to_string() + &"<Button>Go</Button>".repeat(9)));
    assert!(!said.contains("most of your buttons") && height == "Buttons, inputs and selects.", "{said} {height}");
    // Those with an icon are as high as the usual ones, so the small ones are not most of them.
    let (said, height) = of("icons", &(small.repeat(6) + &"<Button>Go</Button>".repeat(2) + &"<Button size=\"icon\">+</Button>".repeat(5)));
    assert!(!said.contains("most of your buttons") && height == "Buttons, inputs and selects.", "{said} {height}");
}

#[test]
fn what_could_not_be_told_is_said() {
    let app = App::styled("outlined", ".btn { border: 1px solid #ccc; border-radius: 6px; }\n");
    app.write("src/page.tsx", "export const Page = () => <p><button className=\"btn\">Save</button><button className=\"btn\">Send</button></p>;\n");
    let said = app.ok(&["init"]);
    let main = "no button stands out as the main one, so new ones are #";
    assert!(said.contains(main) && said.contains("the page is white (your code does not clearly say another colour)"), "{said}");
    let open = said.split("nothing clear was found for ").nth(1).unwrap_or_else(|| panic!("{said}"));
    assert!(open.contains("supporting text (now #") && open.contains("corners of cards (now ") && !open.contains("corners of buttons"), "with what new components get: {said}");
    let app = App::styled("dark-first", ":root { --ink: #fff; }\n.light { --ink: #111; }\n.btn { color: var(--ink); }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("the page is #") && !said.contains("the page is white"), "the first theme is a dark one: {said}");
    let app = App::styled("named", ":root { --background: #fff; --primary: #0f766e; }\n.btn { border: 1px solid #ccc; }\n");
    app.write("src/page.tsx", "export const Page = () => <button className=\"btn\">Save</button>;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains(main) && !said.contains("the page is white"), "the names of the app say it: {said}");
}

#[test]
fn components_can_be_in_another_package_of_the_repository() {
    let app = App::new("empty", "source");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("apps")).unwrap();
    fs::rename(&app.0, root.join("apps/web")).unwrap();
    let app = App(root.join("apps/web"));
    app.write("../../packages/ui/src/button.tsx", "export const Button = () => <button className=\"h-11 rounded-lg bg-teal-700 px-4 text-white\">Save</button>;\n");
    app.write("src/page.tsx", "import { Button } from \"@acme/ui\";\nexport const Page = () => <main className=\"min-h-screen bg-stone-50\"><Button /></main>;\n");
    let css = "@import \"tailwindcss\";\n@theme { --font-sans: Lato, sans-serif; }\n";
    app.write("src/styles.css", css);
    assert!(app.ok(&["init", "--dry-run"]).contains("no button stands out"), "Tailwind does not read that folder either");
    app.write("src/styles.css", &format!("{css}@source \"../../../packages/ui/src\";\n"));
    let said = app.ok(&["init", "--dry-run"]);
    assert!(said.contains("the main button is --color-teal-700") && said.contains("buttons are 44px high"), "{said}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_app_without_a_theme_starts_from_the_colour_of_its_buttons() {
    let app = App::new("empty", "indigo");
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.3.5\" }");
    app.write("node_modules/tailwindcss/theme.css", "@theme default { --font-sans: system-ui; --color-indigo-600: #4f46e5; --color-red-600: #dc2626; }");
    app.write("src/page.tsx", "export const Page = () => <p><button className=\"bg-red-600\"/><button className=\"bg-red-600\"/><button className=\"bg-indigo-600 text-white\"/></p>;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("made around the colour of your buttons"), "{said}");
    assert!(app.json("design/lock.json")["recipe"]["code"].as_str().unwrap().contains("4f46e5"), "red says that something goes wrong, not whose app it is");
}

#[test]
fn what_is_added_is_readable_on_the_colours_of_the_app() {
    // A page that is not white, a red without a colour for its text, and a fill that would fade towards its text.
    let app = App::styled("readable", ":root { --background: #f4f4f5; --foreground: #111; --primary: #0077aa; --primary-foreground: #fdfcf9; --destructive: #e7000b; --ring: #fb923c; }
[data-theme='dark'] { --background: #101010; --foreground: #eee; --destructive: #ff6467; --ring: #fb923c; }\n");
    let said = app.ok(&["init"]);
    let baseline = if app.has("design/baseline.json") { app.read("design/baseline.json") } else { String::new() };
    assert!(!baseline.contains("contrast-text"), "{said}\n{baseline}");
    let color = |file: &str, path: &str| app.json(file).pointer(&format!("/color/{path}/$value")).cloned().unwrap_or_default();
    let (light, dark) = ("design/tokens/semantic.json", "design/tokens/modes/dark.json");
    assert_eq!((color(light, "action/danger/fg"), color(dark, "action/danger/fg")), (json!("{primitive.neutral.0}"), json!("{primitive.neutral.950}")));
    assert_eq!(color(light, "action/primary/bg")["hex"], "#0077aa", "a colour of the app is never moved");

    // A pale main colour does not show on the page, and 90% of this green is just too pale for its label. On a grey page no
    // red can be seen and have white text on it, so the text turns black.
    for (name, page, text, primary) in [
        ("pale", "#fff", "#111", "#fde68a; --primary-foreground: #111"), ("green", "#fff", "#111", "#0f766e; --primary-foreground: #fff"),
        ("grey", "#242424", "#fff", "#5eead4; --primary-foreground: #111"),
    ] {
        let app = App::styled(name, &format!(":root {{ --background: {page}; --foreground: {text}; --primary: {primary}; }}\n"));
        let said = app.ok(&["init"]);
        assert!(!app.has("design/baseline.json"), "{said}");
        app.ok(&["add", "button", "checkbox"]);
        assert!(app.ok(&["check"]).contains("0 blocking"), "{name}");
    }
}

#[test]
fn a_class_that_did_nothing_does_not_wake_up() {
    let theme = ":root { --background: #fff; --foreground: #111; --destructive: #e7000b; }\n@theme inline { --color-destructive: var(--destructive); }\n";
    let app = App::styled("woken", theme);
    app.write("src/button.tsx", "export const Bad = () => <button className=\"bg-destructive text-destructive-foreground shadow-sm\">Delete</button>;\n");
    app.write("content/about.mdx", "<p className=\"rounded-card\" style={{ color: \"var(--success, #15803d)\" }}>We are open.</p>\n");
    let code = app.read("src/button.tsx");
    let said = app.ok(&["init"]);
    assert!(said.contains("`text-destructive-foreground` (src/button.tsx:1)") && said.contains("`rounded-card` (content/about.mdx:1)"), "{said}");
    assert!(said.contains("have `ui-` in front of it, as in `text-ui-destructive-foreground`"), "{said}");
    assert_eq!(app.read("src/button.tsx"), code);
    let css = app.read("design/trueline.css");
    for name in ["--ui-destructive-foreground: ", "--radius-ui-card: ", "--ui-success: ", "--color-ui-success: "] {
        assert!(css.contains(name), "{name} is missing\n{css}");
    }
    for name in [" --destructive-foreground:", " --color-destructive-foreground:", " --radius-card:", " --success:"] {
        assert!(!css.contains(name), "{name} would change how the app looks");
    }
    app.ok(&["add", "button", "card"]);
    let ours = app.read("src/components/ui/button.tsx") + &app.read("src/components/ui/card.tsx");
    assert!(ours.contains("text-ui-destructive-foreground") && ours.contains("rounded-ui-card") && !ours.contains(" rounded-card"), "{ours}");
    assert!(app.ok(&["check"]).contains("0 blocking"), "the class that does nothing is known");

    // A colour that no class can reach has none as a token either, or `text-notice` would start to work.
    let app = App::styled("root", ":root { --background: #fff; --notice: #595959; --other: #333; }\n");
    app.write("src/page.tsx", "export const Page = () => <p className=\"text-notice\" style={{ color: \"var(--notice)\" }}>Hi</p>;\n");
    app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    assert!(css.contains("\n  --notice: #595959;") && !css.contains("--color-notice") && css.contains("--color-other: var(--other);"), "{css}");
    let custom = &app.json("design/tokens/semantic.json")["custom"];
    assert_eq!((&custom["notice"]["$extensions"]["dev.trueline"]["tailwind"], &custom["other"]["$value"]["hex"]), (&json!("none"), &json!("#333333")));

    // A rule of the app with the name of a text style of ours, and a colour with the name of another one.
    let theme = format!("{theme}@theme {{ --color-caption-md: #777; }}\n@layer components {{ .text-title-lg {{ font-size: 20px; }} }}\n");
    let app = App::styled("clash", &theme);
    app.write("src/page.tsx", "export const Page = () => <h1 className=\"text-title-lg\">Orders</h1>;\n");
    app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    assert!(css.contains("@utility text-ui-title-lg {") && !css.contains("@utility text-title-lg {"), "{css}");
    assert!(css.contains("@utility text-ui-caption-md {") && css.contains("--color-caption-md: "), "{css}");
}

#[test]
fn a_part_of_tailwind_that_is_switched_off_stays_off() {
    let css = "@theme {\n  --color-*: initial;\n  --color-paper: #faf7f2;\n  --color-ink: #1f1b16;\n}\nbody { background: var(--color-paper); }\n";
    let app = App::styled("clear", css);
    app.write("src/page.tsx", "export const Page = () => <p className=\"bg-paper text-ink border-red-500\">Hi</p>;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains("--color-*"), "{said}");
    assert_eq!(app.json("design/trueline.json")["targets"][0]["clear"], json!(["--color-*"]));
    let ours = app.read("design/trueline.css");
    assert!(ours.find("  --color-*: initial;").unwrap() < ours.find("  --color-paper: #faf7f2;").unwrap(), "behind the colours it would switch them off");
    assert!(!app.read("src/styles.css").contains("--color-*"));
    app.ok(&["sync", "--check"]);
}

#[test]
fn an_app_with_only_tailwind_keeps_its_look() {
    let app = App::new("empty", "plain");
    let page = "export const Page = () => <main className=\"mx-auto flex max-w-4xl flex-col gap-4 p-6 font-sans text-gray-900\">\n\
<h1 className=\"text-2xl font-bold tracking-tight\">Orders</h1><button className=\"rounded-md bg-indigo-600 px-4 py-2 text-white\">New</button></main>;\n";
    app.write("src/page.tsx", page);
    let said = app.ok(&["init"]);
    assert!(said.contains("Nothing looks different"), "{said}");
    assert!(!app.read("src/styles.css").contains("@layer base"), "the page keeps its colours");
    let theme = Theme::parse(&app.read("design/trueline.css"));
    let mode = theme.modes(|_| true)[0].clone();
    assert_eq!(theme.raw(&mode, "--radius-md"), Some("0.375rem"));
    // A design that someone asks for is a complete one.
    let app = App::new("empty", "plain-recipe");
    app.write("src/page.tsx", page);
    app.ok(&["init", "--recipe", "gazette"]);
    assert!(app.read("src/styles.css").contains("bg-background text-foreground"));
}

#[test]
fn the_class_helper_of_the_app() {
    let helper = "import { clsx, type ClassValue } from 'clsx'\nimport { twMerge } from 'tailwind-merge'\n\nexport function cn(...inputs: ClassValue[]) {\n  return twMerge(clsx(inputs))\n}\n";
    let app = |name: &str, css: &str| {
        let app = App::styled(name, css);
        let mut package = app.json("package.json");
        package["dependencies"]["clsx"] = json!("^2.1.1");
        package["dependencies"]["tailwind-merge"] = json!("^3.4.0");
        app.write("package.json", &package.to_string());
        app.write("src/lib/utils.ts", helper);
        app.write("src/page.tsx", "export const Page = () => <h1 className={cn(\"text-hero text-ink\")}>Hi</h1>;\n");
        app
    };
    let plain = app("helper", ":root { --background: #fff; }\n");
    plain.ok(&["init"]);
    assert_eq!(plain.read("src/lib/utils.ts"), "export { cn } from './trueline'\n");
    // The new helper knows that `text-hero` is a size. The old one takes it for a colour and drops it, so the text would grow.
    let own = app("helper-own", "@theme { --text-hero: 4rem; --color-ink: #111; }\n");
    let said = own.ok(&["init"]);
    assert!(own.read("src/lib/utils.ts") == helper && said.contains("keeps its own `cn`") && said.contains("`text-hero` (src/page.tsx:1)"), "{said}");
    assert!(own.has("src/lib/trueline.ts"));
}

#[test]
fn a_dark_part_keeps_what_the_app_says_there() {
    let app = App::styled("repeat", ":root { --background: #fff; --foreground: #111; --primary: #c2410c; }
.dark { --background: #111; --foreground: #eee; --primary: #c2410c; }\n.guest { --primary: #133a26; }\n");
    app.ok(&["init"]);
    let sheet = app.read("design/trueline.css");
    let rules = |start: &str| sheet.split(start).skip(1).filter_map(|s| s.split('}').next()).collect::<String>();
    let dark = rules("\n.dark {") + &rules("\n:where(.dark) {");
    assert!(dark.contains("--primary: #c2410c"), "a dark part inside .guest would have the colour of the guest otherwise: {dark}");
    assert!(dark.contains("--sidebar-primary: var(--primary)"), "what follows a colour has that of the page around it otherwise: {dark}");
    assert_eq!(app.json("design/tokens/modes/dark.json")["color"]["action"]["primary"]["bg"]["$value"]["hex"], "#c2410c");
}

#[test]
fn the_installed_tailwind_decides_the_default_font() {
    let app = App::styled("font", ":root { --background: #fff; }\n");
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.1.18\" }");
    app.write("node_modules/tailwindcss/theme.css", "@theme default { --font-sans: ui-sans-serif, system-ui; --radius-md: 0.375rem; }");
    let said = app.ok(&["init"]);
    assert!(!said.contains("not installed"), "{said}");
    assert!(app.read("design/trueline.css").contains("  --font-sans: ui-sans-serif, system-ui;\n"));
}

#[test]
fn the_font_people_see_is_in_the_tokens() {
    let css = |body: &str| format!("@theme inline {{ --font-sans: var(--font-geist-sans); }}\n:root {{ --background: #fff; }}\nbody {{ {body} }}\n");
    let layout = "import { Geist } from \"next/font/google\";\nconst sans = Geist({ variable: \"--font-geist-sans\" });\n";
    let fonts = |name: &str, body: &str, layout: &str| {
        let app = App::styled(name, &css(body));
        app.write("src/layout.tsx", layout);
        let said = app.ok(&["init"]);
        let is_skipped = said.contains("text has Tailwind's own font, because your line with Rubik needs a variable that no file here sets");
        assert_eq!(is_skipped, name == "no-font", "{said}");
        assert!(app.read("src/styles.css").contains("--font-sans: var(--font-geist-sans)"), "the app loads this font itself");
        app.ok(&["check"]);
        let family = app.json("design/tokens/semantic.json")["font"]["family"].clone();
        ["sans", "body", "heading"].map(|n| match &family[n]["$value"] {
            serde_json::Value::Array(list) => list[0].as_str().unwrap().to_string(),
            one => one.as_str().unwrap().to_string(),
        })
    };
    assert_eq!(fonts("next", "font-family: 'Nunito', sans-serif;", layout), ["Geist", "Nunito", "{font.family.body}"]);
    // Nothing sets the variable, so the browser ignores both lines and shows what Tailwind has.
    let broken = "font-family: 'Rubik', var(--font-geist-sans), sans-serif;";
    assert_eq!(fonts("no-font", broken, "export const a = 1;\n"), ["-apple-system", "{font.family.sans}", "{font.family.body}"]);
}

#[test]
fn a_line_that_replaces_a_token_is_found() {
    let app = App::styled("override", ":root { --background: #fff; --primary: #1d4ed8; }\n");
    app.ok(&["init"]);
    app.ok(&["check"]);
    app.write("src/styles.css", &format!("{}\n:root {{ --primary: #b91c1c; }}\n.guest {{ --primary: #0f766e; }}\n", app.read("src/styles.css")));
    let (code, said) = app.run(&["check"]);
    assert!(code == 1 && said.contains("token-override") && said.contains("1 blocking"), "{said}");
}

#[test]
fn colours_in_three_numbers_stay_numbers() {
    let css = "@import \"tailwindcss\";
:root { --background: 0 0% 100%; --foreground: 240 10% 3.9%; --primary: 24.6 95% 53.1%; --ring: var(--primary); --glow: 24, 95%, 53%; }
.dark { --background: 240 10% 3.9%; --foreground: 0 0% 98%; --primary: 24 95% 60% / 0.9; }
@theme inline { --color-background: hsl(var(--background)); --color-primary: hsl(var(--primary)); --color-ring: hsl(var(--ring)); }
.card { color: hsl(var(--primary) / 0.5); box-shadow: 0 0 9px hsla(var(--glow), 0.4); }\n";
    let app = App::new("empty", "triple");
    app.write("src/styles.css", css);
    app.ok(&["init"]);
    assert_eq!(app.differences(css), [""; 0]);
    let ours = app.read("design/trueline.css");
    for line in ["  --primary: 24.6 95% 53.1%;", "  --primary: 24 95% 60% / 0.9;", "  --color-primary: hsl(var(--primary));", "  --ring: var(--primary);"] {
        assert!(ours.contains(line), "missing: {line}\n{ours}");
    }
    assert!(!ours.contains("hsl(hsl("), "{ours}");
    assert!(app.keep().is_empty() && app.read("src/styles.css").contains("--glow: 24, 95%, 53%;"), "commas are another form");
    assert!(app.ok(&["check"]).contains("0 blocking"));

    // Without `hsl()` such a colour is broken. That is for the app to repair, not for init.
    let css = "@import \"tailwindcss\";\n:root { --primary: 24.6 95% 53.1%; }\n@theme inline { --color-primary: var(--primary); }\n";
    let app = App::new("empty", "triple-broken");
    app.write("src/styles.css", css);
    app.ok(&["init"]);
    assert_eq!((app.differences(css), app.keep()), (vec![], vec!["--color-primary".to_string()]));
}

#[test]
fn what_would_change_stays_where_it_is() {
    // Fonts that only a class reads, a size that is no class, a sum, two switches for dark, and one more on a part.
    let css = "@import \"tailwindcss\";
@custom-variant dark (&:is(.dark *));
@theme { --color-muted: #5b5672; --font-sans: \"Sora\", sans-serif; }
@theme inline { --font-display: var(--font-face); --radius-lg: var(--radius); --radius-sm: calc(var(--radius) - 4px); --shadow-frost: 0 1px 2px #0001; }
:root { --font-face: \"Archivo\", serif; --background: #fff; --foreground: #111; --radius: 0.625rem; --radius-full: 99px; --text-quiet: #666; --sum: calc(1px + 2 * 3px); }
.dark, [data-theme=\"dark\"] { --background: #111; --foreground: #eee; --text-quiet: #999; }
@media (min-width: 60rem) { :root { --radius: 1rem; } }
.checkout { --background: #fafafa; }\n";
    let app = App::new("empty", "keep");
    app.write("src/styles.css", css);
    app.write("src/page.tsx", "export const Page = () => <main className=\"dark:p-4 light\"><p className=\"rounded-full bg-muted\">Hi</p></main>;\n");
    let said = app.ok(&["init"]);
    assert_eq!(app.differences(css), [""; 0], "{said}");
    let (own, ours) = (app.read("src/styles.css"), app.read("design/trueline.css"));
    for line in ["--shadow-frost: 0 1px 2px #0001;", "--sum: calc(1px + 2 * 3px);", "--radius: 1rem;", "@custom-variant dark (&:is(.dark *));"] {
        assert!(own.contains(line), "missing: {line}\n{own}");
    }
    for line in ["  --radius-lg: var(--radius);", "  --radius-sm: calc(var(--radius) - 4px);", "  --text-quiet: #999999;", "\n.dark, [data-theme=\"dark\"] {", "\n.checkout {", "@custom-variant ui-dark ("] {
        assert!(ours.contains(line), "missing: {line}\n{ours}");
    }
    assert!(!ours.contains("\n.light {"), "the code has a part with that class, and it does nothing there");
    assert!(app.keep().contains(&"@custom-variant dark".to_string()), "{:?}", app.keep());
    app.ok(&["sync", "--check"]);
    // Our own component asks for the theme of the tokens, and not for what the app calls dark.
    app.ok(&["add", "theme-switch"]);
    let code = app.read("src/components/ui/theme-switch.tsx");
    assert!(code.contains("ui-dark:hidden") && !code.contains(" dark:"), "{code}");
}

/// `--text-quiet` in the theme of Tailwind would be a size, and `--color-text-quiet` is a colour.
#[test]
fn a_colour_with_the_name_of_a_size_keeps_its_class() {
    let css = |theme: &str| format!("@import \"tailwindcss\";\n:root {{ --text-quiet: #666; }}\n.dark {{ --text-quiet: #999; }}\n{theme}");
    let start = |name: &str, theme: &str| {
        let app = App::new("empty", name);
        app.write("src/styles.css", &css(theme));
        app.write("src/page.tsx", "export const Page = () => <p className=\"text-text-quiet\">Hi</p>;\n");
        let said = app.ok(&["init"]);
        assert_eq!(app.differences(&css(theme)), [""; 0], "{said}");
        app
    };
    let app = start("size-name", "@theme inline { --color-text-quiet: var(--text-quiet); }\n");
    let ours = app.read("design/trueline.css");
    assert!(ours.contains("  --color-text-quiet: var(--text-quiet);") && !app.read("src/styles.css").contains("@theme"), "{ours}");
    assert!(app.keep().is_empty() && app.read("AGENTS.md").contains("`bg-text-quiet`"), "{:?}", app.keep());
    app.ok(&["check"]);
    // Without that line there is no such class, and there was none before.
    let app = start("size-name-only", "");
    assert!(!app.read("design/trueline.css").contains("--color-text-quiet") && app.read("DESIGN.md").contains("- `var(--text-quiet)` (#666666"));
    assert!(app.read("design/baseline.json").contains("text-text-quiet"), "and it is known that the code asks for it");
}

#[test]
fn the_theme_switch_sets_the_attribute_of_the_app() {
    for (name, on, attribute) in [
        ("class", ".dark", None), ("attribute", "[data-theme=\"dark\"]", Some("data-theme")), ("mode", "html[data-mode=dark]", Some("data-mode")),
    ] {
        let colors = format!(":root {{ --page: #fff; }}\n{on} {{ --page: #111; }}\nbody {{ background: var(--page); }}\n");
        let app = App::styled(&format!("switch-{name}"), &format!("@theme inline {{ --color-page: var(--page); }}\n{colors}"));
        app.ok(&["init"]);
        app.ok(&["add", "theme-switch"]);
        let code = app.read("src/components/ui/theme-switch.tsx");
        assert_eq!(code.matches("classList").count(), if attribute.is_some() { 0 } else { 5 }, "{on}: {code}");
        let sets = |attribute: &str| [format!("e.setAttribute(\"{attribute}\",d?\"dark\":\"light\")"), format!(".setAttribute(\"{attribute}\", theme);")];
        assert!(attribute.into_iter().flat_map(sets).all(|line| code.contains(&line)), "{on}: {code}");
        assert!(app.ok(&["add", "theme-switch"]).contains("Already here: theme-switch"));
        app.ok(&["check"]);
    }
}

/// Another name would forget what everyone chose.
#[test]
fn the_theme_switch_remembers_the_theme_as_the_app_does() {
    let css = ":root { --page: #fff; }\n.dark { --page: #111; }\n@theme inline { --color-page: var(--page); }\n";
    let start = |name: &str, file: &str, code: &str| {
        let app = App::styled(&format!("key-{name}"), css);
        app.write(file, code);
        app.ok(&["init"]);
        let said = app.ok(&["add", "theme-switch"]);
        let code = app.read("src/components/ui/theme-switch.tsx");
        assert!(app.ok(&["add", "theme-switch"]).contains("Already here: theme-switch"), "{name}");
        let own = |mark: &str| code.split_once(mark).unwrap().1.split('"').next().unwrap().to_string();
        let [key, script] = [own("const KEY = \""), own("localStorage.getItem(\"")];
        assert_eq!(key, script, "{name}");
        (key, said.lines().any(|l| l == format!("theme-switch keeps the choice of a visitor as `{}`, as your own code does.", own("const KEY = \""))))
    };
    for (name, file, code, want) in [
        ("constant", "src/lib/theme.ts", "export const THEME_STORAGE_KEY = 'garden:theme';\n", "garden:theme"),
        ("short", "src/theme.ts", "const KEY = \"garden-theme\";\nexport const read = () => localStorage.getItem(KEY);\n", "garden-theme"),
        ("script", "index.html", "<script>const t = localStorage.getItem('garden_theme');</script>\n", "garden_theme"),
        ("provider", "src/app.tsx", "export const App = () => <ThemeProvider storageKey=\"garden-ui-theme\"><main /></ThemeProvider>;\n", "garden-ui-theme"),
        ("inline", "src/root.tsx", "const script = `(()=>{localStorage.getItem(\"garden.theme\")})()`;\nexport const Root = () => <script>{script}</script>;\n", "garden.theme"),
        ("typed", "src/theme.ts", "const STORAGE_KEY: string = \"gardenTheme\";\nconst saved = localStorage.getItem(STORAGE_KEY);\nexport const isDark = saved === \"dark\";\n", "gardenTheme"),
        ("lines", "src/theme.ts", "// localStorage.setItem(\"old-theme\", mode);\nexport const keep = (mode: string) =>\n  window.localStorage.setItem(\n    \"new-theme\",\n    mode,\n  );\n", "new-theme"),
        ("bracket", "src/theme.ts", "export const mode = localStorage[\"garden-theme-mode\"];\n", "garden-theme-mode"),
        ("beside", "src/theme.ts", "const KEY = \"garden-theme\";\nlocalStorage.setItem(KEY, mode);\nlocalStorage.setItem(\"open\", \"1\");\nlocalStorage.setItem(\"cart\", JSON.stringify([]));\n", "garden-theme"),
    ] {
        assert_eq!(start(name, file, code), (want.to_string(), true), "{name}");
    }
    for (name, file, code) in [
        ("none", "src/app.tsx", "export const App = () => <main />;\n"), ("same", "src/theme.ts", "localStorage.setItem(\"theme\", \"dark\");\n"),
        ("other", "src/cart.ts", "localStorage.getItem(\"garden-cart\");\nexport const title = \"garden-theme\";\n"), ("query", "src/api.ts", "export const QUERY_KEY = \"garden-theme\";\n"), ("test", "src/theme.test.ts", "localStorage.getItem(\"test-theme\");\n"),
        // The switch would write `dark` over these, and the code of the app could not read that.
        ("banner", "src/banner.tsx", "localStorage.setItem(\"theme-banner-closed\", \"1\");\n"), ("columns", "src/table.tsx", "export const T = () => <Table storageKey=\"table-theme-columns\" />;\n"),
        ("json", "src/theme.ts", "const raw = localStorage.getItem(\"garden-theme\");\nexport const theme = raw ? JSON.parse(raw) : {};\n"),
        ("json-set", "src/theme.ts", "const KEY = \"garden-theme\";\nlocalStorage.setItem(KEY, JSON.stringify({ mode }));\n"),
        ("hook", "src/theme.ts", "export const useGarden = () => useLocalStorage<Mode>(\"garden-theme\", \"dark\");\nexport const KEY = \"garden-theme\";\n"),
        ("answer", "src/theme.ts", "export const isDark = localStorage.getItem(\"garden-theme\") === \"true\";\n"), ("dark", "src/theme.ts", "localStorage.setItem(\"dark-theme\", value);\n"),
    ] {
        assert_eq!(start(name, file, code), ("theme".to_string(), false), "{name}");
    }
    // Under the usual name as well, so the switch takes another one.
    for (name, code) in [
        ("hook", "export const useMode = () => useLocalStorage(\"theme\", \"dark\");\n"),
        ("store", "export const useMode = create(persist((set) => ({ mode: \"dark\", set }), {\n  name: \"theme\",\n}));\n"),
    ] {
        let app = App::styled(&format!("key-taken-{name}"), css);
        app.write("src/theme.ts", code);
        app.ok(&["init"]);
        let said = app.ok(&["add", "theme-switch"]);
        assert!(said.contains("\ntheme-switch keeps the choice of a visitor as `ui-theme`, because your code has something else under `theme`.\n"), "{name}: {said}");
        assert!(app.read("src/components/ui/theme-switch.tsx").contains("localStorage.getItem(\"ui-theme\")"), "{name}");
        assert!(app.ok(&["add", "theme-switch"]).contains("Already here: theme-switch"), "{name}");
        app.ok(&["sync", "--check"]);
    }
}

/// An app with one theme gets a dark one with what `sync` says, word for word.
#[test]
fn a_first_dark_theme_is_a_file_and_two_lines() {
    let app = App::styled("first-dark", ":root { --page: #fff; --ink: #111; }\nbody { background: var(--page); color: var(--ink); }\n");
    app.ok(&["init"]);
    let said = app.ok(&["add", "theme-switch"]);
    assert!(said.contains("The colours of a dark one go in design/tokens/modes/dark.json, and `trueline sync` says how to turn it on."), "{said}");
    app.write("design/tokens/modes/dark.json", "{ \"color\": { \"$type\": \"color\", \"surface\": { \"page\": { \"$value\": \"{primitive.neutral.950}\" } } } }");
    app.write("design/tokens/old/extra.json", "{}");
    let said = app.ok(&["sync"]);
    assert_eq!(said, app.ok(&["sync", "--check"]));
    let why = "does nothing, because design/tokens.resolver.json does not name it.";
    assert!(said.contains(&format!("design/tokens/old/extra.json {why} Name it in a set under `sets` there, and that set in `resolutionOrder`, or delete it.\n")), "{said}");
    let line = said.lines().find(|l| l.starts_with(&format!("design/tokens/modes/dark.json {why} Add `"))).unwrap_or_else(|| panic!("{said}"));
    let parts: Vec<&str> = line.split('`').collect();
    let (theme, order): (Value, Value) = (serde_json::from_str(&format!("{{ {} }}", parts[1])).unwrap(), serde_json::from_str(parts[5]).unwrap());
    let mut doc = app.json("design/tokens.resolver.json");
    doc["modifiers"]["theme"] = theme["theme"].clone();
    doc["resolutionOrder"].as_array_mut().unwrap().insert(2, order);
    app.write("design/tokens.resolver.json", &doc.to_string());
    let said = app.ok(&["sync"]);
    assert!(!said.contains("dark.json does nothing"), "{said}");
    assert!(app.styles().contains("\n.dark {") && app.ok(&["check"]).contains("dark"), "{}", app.styles());
    app.ok(&["sync", "--check"]);
}

/// The value that `var()` or a class gets, as the browser works it out from the generated stylesheet.
fn shown(app: &App, name: &str) -> String {
    let theme = Theme::parse(&app.read("design/trueline.css"));
    theme.expand(&theme.modes(|_| true)[0], theme.utilities.get(name).unwrap_or_else(|| panic!("{name} is not there"))).unwrap()
}

#[test]
fn names_from_a_config_stay_what_they_are() {
    let config = |theme: &str| format!("import {{ fontFamily }} from 'tailwindcss/defaultTheme';\nexport default {{ content: [], theme: {{ extend: {{ {theme} }} }}, plugins: [] }};\n");
    let app = App::styled("config", "@config \"../tailwind.config.js\";\n@theme { --radius-xl: 20px; }\n");
    app.write("tailwind.config.js", &config("colors: { brand: { DEFAULT: '#0f766e', dark: '#115e59' }, border: '#cbd5e1' }, borderRadius: { DEFAULT: '10px', lg: '16px', xl: '30px' },
fontFamily: { sans: ['Mulish', ...fontFamily.sans] }, letterSpacing: { tight: '-0.01em' }, screens: { md: '700px' }"));
    app.write("src/a.tsx", "export const A = () => <button className=\"rounded bg-brand px-4 py-2 text-sm text-white hover:bg-brand-dark\">Go</button>;");
    let said = app.ok(&["init"]);
    assert!(said.contains("9 variables from tailwind.config.js are tokens here too, with the same value."), "{said}");
    assert!(said.contains("the main button is --color-brand") && said.contains("corners of buttons are 10px (") && !said.contains("no variables of its own") && !said.contains("does not set"), "{said}");
    for (name, want) in [
        ("--color-brand", "#0f766e"), ("--color-border", "#cbd5e1"), ("--radius-lg", "16px"), ("--tracking-tight", "-0.01em"), ("--breakpoint-md", "700px"),
        ("--radius-xl", "20px"),
    ] {
        assert_eq!(shown(&app, name), want, "{name}: a config wins from Tailwind, and `@theme` wins from the config");
    }
    assert!(shown(&app, "--font-sans").starts_with("Mulish, -apple-system, "), "the fonts of Tailwind 4: {}", shown(&app, "--font-sans"));
    app.ok(&["check"]);

    // What only running it tells would be lost without a word.
    let stops = |css: &str, file: &str, text: &str| {
        let app = App::styled("config-code", css);
        app.write(file, text);
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && !app.has("design") && said.contains("Nothing was written"), "{said}");
        said
    };
    let css = "@config \"../tailwind.config.js\";";
    for (theme, part) in [("colors: { ...brand }", "colors"), ("fontFamily: { sans: ['Mulish', ...others] }", "fontFamily.sans")] {
        let want = format!("tailwind.config.js gives names to Tailwind, and only running it tells what is in `{part}`");
        assert!(stops(css, "tailwind.config.js", &config(theme)).contains(&want));
    }
    assert!(stops(css, "tailwind.config.js", "export default make();").contains("tailwind.config.js gives names to Tailwind, and only running it tells which."));
    // Settings that are mixed in can have the whole theme.
    for mixed in ["import base from './base.js';\nexport default { ...base };\n", "const base = { theme: { extend: {} } };\nexport default { content: [], ...base };\n"] {
        assert!(stops(css, "tailwind.config.js", mixed).contains("only running it tells what is in `...base`"));
    }
    let app = App::styled("config-mixed", css);
    app.write("tailwind.config.js", "const base = { content: [] };\nexport default { ...base, theme: { extend: { colors: { brand: '#0f766e' } } } };\n");
    app.ok(&["init"]);
    assert_eq!(shown(&app, "--color-brand"), "#0f766e");
    assert!(stops(css, "other.js", "").contains("files that are not here: ../tailwind.config.js"));
    let app = App::styled("config-other", css);
    app.write("tailwind.config.js", &config("typography: (theme) => ({ DEFAULT: { css: { color: theme('colors.brand') } } })"));
    app.ok(&["init"]);
}

#[test]
fn a_plugin_can_have_a_theme_or_any_name() {
    let app = App::styled("plugin-theme", "@plugin \"../brand.js\";\n@plugin \"./hover.js\";\n");
    app.write("brand.js", "import plugin from 'tailwindcss/plugin';\nexport default plugin(() => {}, { theme: { extend: { borderRadius: { lg: '16px' }, colors: { brand: '#0f766e' } } } });");
    app.write("src/hover.js", "module.exports = function ({ addVariant }) { addVariant('hocus', ['&:hover', '&:focus']); };");
    let said = app.ok(&["init"]);
    assert_eq!((shown(&app, "--radius-lg"), shown(&app, "--color-brand")), ("16px".into(), "#0f766e".into()), "{said}");

    // A package can give a name to anything. There `--border` is a width, and a colour in its place would take every line away.
    let app = App::styled("plugin-package", "@plugin \"acme-kit\" { themes: light; }\n/* @plugin \"gone\"; */\n");
    app.write("node_modules/acme-kit/package.json", "{ \"name\": \"acme-kit\" }");
    app.write("node_modules/acme-kit/themes/light.js", "module.exports = { '--color-primary': '#570df8', '--border': '1px' };");
    app.write("src/app.tsx", "export const App = () => <main className=\"hero\"><button className=\"btn btn-primary\">Go</button></main>;");
    let said = app.ok(&["init"]);
    assert!(said.contains("Nothing looks different."), "its components are the look of the app: {said}");
    let css = app.read("design/trueline.css");
    assert!(css.contains("--ui-border:") && css.contains("--ui-primary:") && !css.contains("  --border:") && !css.contains("--color-primary:"), "{css}");
}

#[test]
fn an_import_is_found_the_way_bundlers_find_it() {
    let names = [
        "\"@/styles/theme.css\"", "\"~/styles/theme.css\"", "\"/src/styles/theme.css\"", "\"styles/theme.css\"", "'./styles/theme'", "\"#theme.css\"",
    ];
    for (i, name) in names.iter().enumerate() {
        let app = App::styled(&format!("import-{i}"), &format!("@import {name};\nbody {{ background: var(--color-night); }}\n"));
        app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], \"~/*\": [\"./src/*\"] } } }");
        app.write("package.json", "{ \"name\": \"shop\", \"imports\": { \"#theme.css\": \"./src/styles/theme.css\" }, \"dependencies\": { \"react\": \"19\", \"tailwindcss\": \"4\" } }");
        app.write("src/styles/theme.css", "@theme { --color-night: #0f1115; --radius-md: 10px; }\n");
        let said = app.ok(&["init"]);
        assert!(said.contains("2 variables from your stylesheet moved") && said.contains("the page is --color-night"), "{name}: {said}");
        assert_eq!(shown(&app, "--radius-md"), "10px", "{name}");
    }
    let app = App::styled("import-gone", "@import \"@acme/ui/styles.css\";\n@import url(\"https://fonts.example.com/a.css\");\n");
    let (code, said) = app.run(&["init"]);
    assert_eq!((code, app.has("design")), (2, false));
    assert!(said.contains("your stylesheets name files that are not here: @acme/ui/styles.css. Install the packages and try again"), "{said}");
}

/// A page in `public` can load such a file by itself, so nothing is taken out of it.
#[test]
fn a_stylesheet_in_the_public_folder_stays_as_it_is() {
    let app = App::new("empty", "import-public");
    app.write("src/styles.css", "@import url(/site.css);\n@import \"tailwindcss\";\nbody { background: var(--night); }\n");
    app.write("public/site.css", ":root { --night: #0f1115; }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("1 variable from public/site.css is a token here too, with the same value"), "{said}");
    assert_eq!(app.read("public/site.css"), ":root { --night: #0f1115; }\n");
    app.ok(&["check"]);
}

/// Tailwind 4 puts a name in quotes in its place, also behind rules.
#[test]
fn an_import_behind_a_rule_belongs_to_the_stylesheet() {
    let rule = ".intro { color: red; }\n";
    for (i, (line, count)) in [
        ("@import \"./theme.css\";", 2), ("@import './theme.css' layer(theme)", 2), ("/* @import \"./theme.css\"; */", 0), ("@media print { @import \"./theme.css\"; }", 0),
    ].into_iter().enumerate() {
        let app = App::styled(&format!("late-{i}"), &format!("{rule}{line}"));
        app.write("src/theme.css", "@theme { --color-night: #0f1115; --radius-md: 10px; }\n");
        let said = app.ok(&["init"]);
        assert_eq!(said.contains("2 variables from your stylesheet moved"), count == 2, "{line}: {said}");
        assert_eq!(app.read("src/theme.css").contains("--color-night"), count == 0, "{line}");
        // The design comes with the other imports, and what stood behind them stays there.
        assert_eq!(app.read("src/styles.css"), format!("@import \"tailwindcss\";\n@import \"../design/trueline.css\";\n{rule}{line}"), "{line}");
        app.ok(&["check"]);
    }
}

/// Tailwind 4 leaves a `url()` to others. Some bundlers load it behind other rules, and nothing makes a `@theme` in it work.
#[test]
fn an_import_with_an_address_can_do_nothing() {
    let (theme, page) = ("@theme { --color-night: #0f1115; }\n", ":root { --night: #0f1115; }\n");
    for (i, (css, file, line)) in [
        ("@import url(./theme.css);\n@import \"tailwindcss\";\n", page, 0), ("@import url(./theme.css);\n@import \"tailwindcss\";\n", theme, 1),
        ("@import \"tailwindcss\";\n@import url( './theme.css' );\n", page, 2), ("@import \"tailwindcss\";\n.intro { color: red; }\n@import url(./theme.css);", page, 3),
        ("@import \"tailwindcss\";\n@import url(./theme.css);\n", "@font-face { font-family: Shop; src: url(shop.woff2); }\n", 0),
        ("@import \"tailwindcss\";\n@import url(https://x.com/a.css);\n", page, 0),
    ].into_iter().enumerate() {
        let app = App::new("empty", &format!("address-{i}"));
        app.write("src/styles.css", css);
        app.write("src/theme.css", file);
        let (code, said) = app.run(&["init"]);
        assert_eq!((code, app.has("design")), if line > 0 { (2, false) } else { (0, true) }, "{css}: {said}");
        let want = format!("src/styles.css line {line} loads `./theme.css` with `url()`. Tailwind does not read such a file, and only some bundlers load it there. \
Write `@import \"./theme.css\";` if the app needs it");
        assert!(line == 0 || said.contains(&want), "{said}");
    }
}

/// Folders called `design`, `build` or `vendor` are a part of the code when they are in `src`.
#[test]
fn the_main_stylesheet_can_be_in_any_folder_of_the_code() {
    for folder in ["src/design", "src/routes/vendor", "app/public"] {
        let app = App::new("empty", &folder.replace('/', "-"));
        app.write(&format!("{folder}/site.css"), "@import \"tailwindcss\";\n@theme { --color-night: #0f1115; }\n");
        fs::remove_file(app.0.join("src/styles.css")).unwrap();
        assert!(app.ok(&["init"]).contains("1 variable from your stylesheet moved"));
        assert!(app.read(&format!("{folder}/site.css")).contains(&format!("@import \"{}design/trueline.css\";", "../".repeat(folder.matches('/').count() + 1))));
        app.ok(&["check"]);
    }
    let app = App::new("empty", "built");
    fs::create_dir_all(app.0.join("dist")).unwrap();
    fs::rename(app.0.join("src/styles.css"), app.0.join("dist/styles.css")).unwrap();
    assert!(app.run(&["init"]).1.contains("no stylesheet imports Tailwind"));
}

/// `check` sees a project of its own in it, and so does `init`.
#[test]
fn a_package_in_the_folder_has_its_own_design() {
    let app = App::styled("nested", "@import \"../admin/theme.css\";\n");
    app.write("admin/package.json", "{ \"name\": \"admin\" }");
    app.write("admin/src/index.css", "@import \"tailwindcss\";\n@theme { --color-admin: #0f766e; }\n");
    // Its own pages need this too, so nothing is taken out of it.
    let theme = "@theme { --color-night: #0f1115; }\n";
    app.write("admin/theme.css", theme);
    let said = app.ok(&["init"]);
    assert!(said.contains("1 variable from admin/theme.css is a token here too"), "{said}");
    assert!(app.read("admin/theme.css") == theme && app.read("admin/src/index.css").contains("--color-admin") && !app.styles().contains("--color-admin"));

    let app = App::new("empty", "only-nested");
    fs::remove_file(app.0.join("src/styles.css")).unwrap();
    app.write("apps/web/package.json", "{ \"name\": \"web\" }");
    app.write("apps/web/src/index.css", "@import \"tailwindcss\";\n");
    let (code, said) = app.run(&["init"]);
    let want = "no stylesheet of this folder loads Tailwind, but the package in apps/web has one that does. Run init there";
    assert!(code == 2 && said.contains(want) && !app.has("design"), "{said}");
    app.write("apps/shop/package.json", "{ \"name\": \"shop\" }");
    app.write("apps/shop/app.css", "@import \"tailwindcss\";\n");
    assert!(app.run(&["init"]).1.contains("the packages in apps/shop and apps/web have one that does. Run init in the folder of each"));
}

/// The layout that shadcn makes for a repository with several apps: one package has the components and the theme.
#[test]
fn an_app_can_take_the_stylesheet_of_a_package_beside_it() {
    let app = App::new("empty", "beside");
    fs::remove_file(app.0.join("src/styles.css")).unwrap();
    let web = |file: &str| format!("apps/web/{file}");
    app.write(&web("package.json"), "{ \"name\": \"web\", \"dependencies\": { \"react\": \"19.2.0\", \"@acme/ui\": \"*\" } }");
    app.write("packages/ui/package.json", "{ \"name\": \"@acme/ui\", \"exports\": { \"./globals.css\": \"./src/globals.css\" }, \"dependencies\": { \"react\": \"19.2.0\", \"tailwindcss\": \"4.3.0\" } }");
    app.write("packages/ui/src/globals.css", "@import \"tailwindcss\";\n@theme { --color-moss: #0f766e; }\n");
    #[cfg(unix)]
    {
        fs::create_dir_all(app.0.join("node_modules/@acme")).unwrap();
        std::os::unix::fs::symlink("../../packages/ui", app.0.join("node_modules/@acme/ui")).unwrap();
    }
    let said = || {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("init").current_dir(app.0.join("apps/web")).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let want = "no stylesheet of this folder loads Tailwind, but the one that this app uses is in ../../packages/ui. Run init there";
    let none = "this app does not use Tailwind. Install Tailwind 4 first";
    app.write(&web("src/main.tsx"), "import \"./app.css\";\n");
    app.write(&web("src/app.css"), ".a { color: red }\n");
    assert!(said().1.contains(none), "{}", said().1);
    // By components.json, by the code, and by a stylesheet of its own.
    app.write(&web("components.json"), "{ \"tailwind\": { \"css\": \"../../packages/ui/src/globals.css\" } }");
    assert!(said().0 == 2 && said().1.contains(want), "{}", said().1);
    app.write(&web("components.json"), "{}");
    if cfg!(unix) {
        app.write(&web("src/main.tsx"), "import \"@acme/ui/globals.css\";\n");
        assert!(said().1.contains(want), "{}", said().1);
        app.write(&web("src/main.tsx"), "import \"./app.css\";\n");
        app.write(&web("src/app.css"), "@import \"@acme/ui/globals.css\";\n");
        assert!(said().1.contains(want), "{}", said().1);
    }
    assert!(!app.has("apps/web/design"));

    // `check` works in the app itself, and knows the names of that theme.
    let check = || app.run(&["check", "apps/web"]).1;
    app.write(&web("src/page.tsx"), "export const Page = () => <p className=\"text-moss bg-mos\">Moss</p>;\n");
    app.write(&web("components.json"), "{ \"tailwind\": { \"css\": \"../../packages/ui/src/globals.css\" } }");
    app.write(&web("src/app.css"), ".a { color: red }\n");
    let finds = |said: &str| said.contains("bg-mos\n") && said.contains("The nearest name is `bg-moss`") && said.contains("1 blocking") && !said.contains("looked up");
    assert!(finds(&check()), "{}", check());
    if cfg!(unix) {
        app.write(&web("components.json"), "{}");
        assert!(check().contains("no stylesheet brings in Tailwind"), "{}", check());
        app.write(&web("src/app.css"), "@import \"@acme/ui/globals.css\";\n@theme { --color-mos: #ecfdf5; }\n");
        assert!(check().contains("0 blocking"), "its own stylesheet can add names: {}", check());
        app.write(&web("src/main.tsx"), "import \"@acme/ui/globals.css\";\n");
        app.write(&web("src/app.css"), ".a { color: red }\n");
        assert!(finds(&check()), "{}", check());
    }
}

/// A token file that several apps share stays as it is, and its lines are in no layer. The tokens win from it all the same.
#[cfg(unix)]
#[test]
fn tokens_win_from_a_file_that_several_apps_share() {
    let app = App::new("empty", "shared-file");
    app.write("packages/tokens/package.json", "{ \"name\": \"@acme/tokens\" }");
    let (night, day) = ("--brand: #2f6f9f; --page: #0e0f11;", "--brand: #2f6f9f; --page: #f4f4f5;");
    let shared = format!(":root {{ {day} --text-base: 13px; --radius-md: 6px; --measure: 65ch; }}\n[data-theme=\"dark\"] {{ {night} }}\n");
    app.write("packages/tokens/tokens.css", &shared);
    fs::create_dir_all(app.0.join("node_modules/@acme")).unwrap();
    std::os::unix::fs::symlink("../../packages/tokens", app.0.join("node_modules/@acme/tokens")).unwrap();
    app.write("apps/web/package.json", "{ \"name\": \"web\", \"dependencies\": { \"react\": \"19.2.0\", \"tailwindcss\": \"4.3.0\", \"@acme/tokens\": \"*\" } }");
    app.write("apps/web/src/styles.css", "@import \"tailwindcss\";\n@import \"@acme/tokens/tokens.css\";\nbody { background: var(--page); }\n");
    app.write("apps/web/src/page.tsx", "export const Page = () => <p className=\"text-base rounded-md\">Moss</p>;\n");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(app.0.join("apps/web")).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    let (code, said) = run(&["init"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("4 of the 5 variables from ../../packages/tokens/tokens.css are tokens here too, with the same value"), "{said}");
    assert!(said.contains("\n  Only --measure still comes from there, because tokens cannot say exactly the same.\n") && !said.contains("stays in your stylesheet"), "{said}");
    let block = |css: &str, start: &str| css.split(&format!("\n{start} {{\n")).nth(1).unwrap_or_else(|| panic!("no {start} in {css}")).split('}').next().unwrap().to_string();
    let css = app.read("apps/web/design/trueline.css");
    for start in ["@theme static", ":root"] {
        assert!(block(&css, start).contains("--text-base: 13px;") && block(&css, start).contains("--radius-md: 6px;"), "{start}: {css}");
    }
    assert!(!block(&css, ":root").contains("--text-label-md:"), "only what the other file sets: {css}");
    assert!(block(&css, "[data-theme=\"dark\"]").contains("--brand: #2f6f9f;"), "{css}");

    // A new value reaches the page, and the line in the other file does nothing here.
    let file = "apps/web/design/tokens/semantic.json";
    let mut doc = app.json(file);
    doc["custom"]["text-base"]["$value"] = json!({ "value": 20, "unit": "px" });
    app.write(file, &doc.to_string());
    assert_eq!(run(&["sync"]).0, 0);
    let (code, said) = run(&["check", "--warnings"]);
    assert!(code == 0 && said.contains("--text-base") && said.contains("does nothing in this app"), "{said}");
    assert_eq!(app.read("packages/tokens/tokens.css"), shared);
}

/// A package can set a variable with the name of a token, and the app a class of its own for it. New components have the usual class.
#[test]
fn a_variable_from_a_package_has_the_usual_class_too() {
    for (name, page) in [("class", "bg-leaf"), ("dead-class", "bg-leaf hover:bg-primary border-border")] {
        let app = App::new("empty", &format!("from-package-{name}"));
        app.write("node_modules/@garden/tokens/package.json", "{ \"name\": \"@garden/tokens\", \"version\": \"1.0.0\" }");
        let theme = |primary: &str, border: &str| format!("{{ --primary: {primary}; --border: {border}; }}");
        app.write("node_modules/@garden/tokens/tokens.css", &format!(":root {}\n[data-theme=\"dark\"] {}\n", theme("#0f766e", "#d6e4d6"), theme("#5eead4", "#2c3a2c")));
        let css = "@import \"tailwindcss\";\n@import \"@garden/tokens/tokens.css\";\n@theme inline { --color-leaf: var(--primary); --color-edge: var(--border); }\n";
        app.write("src/styles.css", css);
        app.write("src/page.tsx", &format!("export const Page = () => <a href=\"/\" className=\"{page} border border-edge\">Go</a>;\n"));
        app.ok(&["init"]);
        assert_eq!(app.differences(css), [""; 0], "{name}");
        app.ok(&["add", "button", "table"]);
        assert!(app.ok(&["check"]).contains("0 blocking"), "{name}: {}", app.read("design/trueline.css"));
        let ours = app.read("design/trueline.css");
        let usual = ["  --color-primary: var(--primary);", "  --color-border: var(--border);"].map(|line| ours.contains(line));
        assert_eq!((usual, ours.contains("\n  --primary: ")), ([name == "class"; 2], false), "{name}: {ours}");
    }
}

/// Storybook, a CSS module or a page of its own can load the theme file without the main stylesheet. Its variables stay there for them,
/// and in the app itself the tokens win.
#[test]
fn a_theme_file_that_something_else_loads_too() {
    let theme = "@custom-variant dark (&:is(.dark *));
:root { --background: #ffffff; --foreground: #171717; --radius-md: 6px; }
.dark { --background: #101010; --foreground: #f5f5f5; }
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); }\n";
    let main = |import: &str| format!("import {{ App }} from \"./app\";\nimport \"./styles.css\";\n{import}");
    let widget = ("src/widget.css", "@import \"./theme.css\";\n");
    for (name, others, by) in [
        ("module", vec![("src/box.module.css", "@reference \"./theme.css\";\n.box { @apply bg-background; }\n")], "src/box.module.css"),
        ("storybook", vec![(".storybook/preview.css", "@import \"tailwindcss\";\n@import \"../src/theme.css\";\n")], ".storybook/preview.css"),
        ("embed", vec![("embed.html", "<link rel=\"stylesheet\" href=\"/src/theme.css\">\n")], "embed.html"),
        ("frame", vec![("src/frame.ts", "import css from \"./theme.css?inline\";\n")], "src/frame.ts"),
        ("widget", vec![widget, ("src/widget.tsx", "import \"./widget.css\";\n")], "src/widget.css"),
        // Both are on one page here, and that has the tokens.
        ("same-page", vec![widget, ("src/main.tsx", &main("import \"./widget.css\";\n"))], ""),
        ("main-one", vec![("src/box.module.css", "@reference \"./styles.css\";\n.box { @apply bg-background; }\n")], ""),
    ] {
        let app = App::styled(&format!("else-{name}"), "@import \"./theme.css\";\n");
        app.write("src/theme.css", theme);
        others.iter().for_each(|(file, text)| app.write(file, text));
        let said = app.ok(&["init"]);
        let moved = "variables from your stylesheet moved to design/tokens";
        if by.is_empty() {
            assert!(said.contains(moved) && !app.read("src/theme.css").contains("--background: #"), "{name}: {said}");
            continue;
        }
        let stays = format!("5 variables from src/theme.css are tokens now, with the same value, in light and dark. They also stay in that file, because {by} \
loads it without src/styles.css. When it loads src/styles.css instead, it follows the tokens too.\n");
        assert!(said.contains(&stays) && !said.contains(moved), "{name}: {said}");
        assert_eq!(app.read("src/theme.css"), theme, "{name}");
        assert_eq!(app.run(&["check"]).0, 0, "{name}");
        // A new value reaches the page, and the old line is still for the other one.
        let file = "design/tokens/semantic.json";
        let mut doc = app.json(file);
        doc["radius"]["md"]["$value"] = json!({ "value": 9, "unit": "px" });
        app.write(file, &doc.to_string());
        app.ok(&["sync"]);
        let (code, said) = app.run(&["check", "--warnings"]);
        let idle = format!("so this line does nothing on a page with the tokens. {by} loads this file without src/styles.css, so leave the line there");
        assert!(code == 0 && said.contains("src/theme.css") && said.contains(&idle) && !said.contains("Take it out"), "{name}: {said}");
    }
}

/// Bundlers count `../` from the file itself, and not from the link to it.
#[cfg(unix)]
#[test]
fn the_main_stylesheet_can_be_a_link() {
    use std::os::unix::fs::symlink;
    let app = App::new("empty", "link");
    fs::create_dir_all(app.0.join("theme/site")).unwrap();
    fs::rename(app.0.join("src/styles.css"), app.0.join("theme/site/main.css")).unwrap();
    symlink("../theme/site/main.css", app.0.join("src/styles.css")).unwrap();
    app.ok(&["init"]);
    assert!(app.read("theme/site/main.css").contains("@import \"../../design/trueline.css\";"));
    assert!(app.0.join("src/styles.css").is_symlink());
    app.ok(&["sync", "--check"]);
    app.ok(&["check"]);

    let app = App::new("empty", "link-out");
    let (outside, link) = (app.0.with_extension("shared.css"), app.0.join("src/styles.css"));
    fs::rename(&link, &outside).unwrap();
    symlink(&outside, &link).unwrap();
    let before = fs::read_to_string(&outside).unwrap();
    let (code, said) = app.run(&["init"]);
    assert_eq!((code, app.has("design"), fs::read_to_string(&outside).unwrap()), (2, false, before));
    fs::remove_file(&outside).unwrap();
    let want = format!("src/styles.css is a link to ../{}, which is outside this app, and init has to write in that file. Run init in the folder that has it, or put the file itself here", outside.file_name().unwrap().display());
    assert!(said.contains(&want), "{said}");
}

#[test]
fn a_variable_from_a_stylesheet_that_only_the_code_imports() {
    // Tailwind has `--radius` for the class `rounded`, and not on the page.
    let app = App::styled("second-sheet", "@theme inline { --radius-lg: var(--radius); }\n");
    app.write("src/tokens.css", ":root { --radius: 14px; }\n");
    let said = app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    assert!(css.contains("--ui-radius:") && !css.contains("  --radius:"), "{said}\n{css}");
}

#[test]
fn says_what_an_app_needs() {
    let app = App::new("empty", "old");
    let package = app.read("package.json").replace("\"tailwindcss\": \"^4", "\"tailwindcss\": \"^3");
    app.write("package.json", &package);
    app.write("src/styles.css", "@tailwind base;\n");
    let (_, said) = app.run(&["init"]);
    assert!(said.contains("Tailwind 3") && said.contains("no tailwind.config.js"), "{said}");
    app.write("design/notes.md", "mine");
    assert!(app.run(&["init"]).1.contains("design folder"));

    // Trueline writes a stylesheet that a browser can read.
    let app = App::new("empty", "sass");
    fs::remove_file(app.0.join("src/styles.css")).unwrap();
    for (file, text) in [("src/site.scss", "@use 'tailwindcss';\n"), ("src/site.sass", "@import \"tailwindcss\"\n"), ("src/site.less", "@import \"tailwindcss\";\n"), ("src/site.pcss", "@import \"tailwindcss\";\n")] {
        app.write(file, text);
        let (code, said) = app.run(&["init"]);
        let want = format!("{file} loads Tailwind, and Trueline works with a .css file. Move the lines that load Tailwind and the variables to a .css file, let the app import that one, and try again");
        assert!(code == 2 && said.contains(&want) && !app.has("design"), "{said}");
        app.write(file, &format!("// {text}"));
        assert!(app.run(&["init"]).1.contains("no stylesheet imports Tailwind"), "{file} loads nothing");
        fs::remove_file(app.0.join(file)).unwrap();
    }

    // Two stylesheets with Tailwind belong to one app or to two.
    let app = App::new("empty", "two-sheets");
    app.write("admin/index.css", "@import \"tailwindcss\";\n");
    let said = app.run(&["init"]).1;
    assert!(said.contains("admin/index.css and src/styles.css import Tailwind") && said.contains("Load Tailwind in one of them only, and let that one import the others"), "{said}");
}

#[test]
fn a_file_of_somebody_else_stays() {
    let app = App::new("empty", "theirs");
    let (file, text) = ("src/lib/trueline.ts", "export const mine = 1;\n");
    let refused = |args: &[&str]| {
        app.write(file, text);
        let (code, said) = app.run(args);
        assert!(code == 2 && said.contains(&format!("{file} exists already, and Trueline writes a file with that name. Rename yours and try again")), "{said}");
        assert_eq!(app.read(file), text);
        fs::remove_file(app.0.join(file)).unwrap();
    };
    // The class helper comes later here, because the app has none of the two packages that it needs.
    refused(&["init"]);
    assert!(!app.has("design"));
    app.ok(&["init"]);
    refused(&["add", "badge"]);
    assert!(!app.has("src/components/ui/badge.tsx"));
    // With the packages, `sync` would write it.
    let mut package = app.json("package.json");
    for name in ["clsx", "tailwind-merge"] {
        package["dependencies"][name] = json!("^3.0.0");
    }
    app.write("package.json", &package.to_string());
    refused(&["sync"]);
    app.ok(&["add", "badge"]);
    app.ok(&["sync", "--check"]);
}

/// A lock file can get lost when two branches come together, and files from `export` can become files that `sync` writes.
#[test]
fn a_file_of_trueline_is_known_without_the_lock_file() {
    let app = App::new("empty", "own-files");
    app.ok(&["init"]);
    let formats = ["swiftui", "css", "json"];
    let mut settings = app.json("design/trueline.json");
    for format in formats {
        app.ok(&["export", format, "--out", &format!("out/{format}")]);
        settings["targets"].as_array_mut().unwrap().push(json!({ "adapter": format, "folder": format!("out/{format}") }));
    }
    app.write("design/trueline.json", &settings.to_string());
    app.ok(&["sync"]);
    let forget = || fs::remove_file(app.0.join("design/lock.json")).unwrap();
    forget();
    app.ok(&["sync"]);
    app.ok(&["sync", "--check"]);
    forget();
    app.write("out/json/tokens.json", "{ \"mine\": 1 }\n");
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("out/json/tokens.json exists already") && app.read("out/json/tokens.json") == "{ \"mine\": 1 }\n", "{said}");
}

/// All files are written, or none, and a file is never half full.
#[cfg(unix)]
#[test]
fn a_command_that_cannot_write_leaves_the_app_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    let app = App::new("empty", "disk");
    let all = |folder: &str| {
        let out = Command::new("find").args([folder, "-not", "-name", ".DS_Store"]).current_dir(&app.0).output().unwrap();
        let mut names: Vec<String> = String::from_utf8(out.stdout).unwrap().lines().map(str::to_string).collect();
        names.sort();
        names
    };
    let own = "One line of the team.\n".repeat(4000);
    app.write("AGENTS.md", &own);
    let (css, before) = (app.read("src/styles.css"), all("."));

    // The stylesheet comes last, and may not change.
    let set = |mode: u32| fs::set_permissions(app.0.join("src/styles.css"), fs::Permissions::from_mode(mode)).unwrap();
    set(0o444);
    let (code, said) = app.run(&["init"]);
    let want = "trueline: src/styles.css cannot be written, because you have no permission for it. Change that and try again. Nothing was written";
    assert!(code == 2 && said.contains(want), "{said}");
    assert_eq!((app.read("AGENTS.md"), app.read("src/styles.css"), all(".")), (own.clone(), css.clone(), before));
    set(0o000);
    let (_, said) = app.run(&["init"]);
    assert!(said.contains("src/styles.css cannot be opened. Give yourself the right to read it and try again"), "{said}");
    set(0o644);

    // Stopped while it writes, here because the file gets too large.
    let program = env!("CARGO_BIN_EXE_trueline");
    let out = Command::new("sh").args(["-c", &format!("ulimit -c 0; ulimit -f 40; '{program}' init")]).current_dir(&app.0).output().unwrap();
    assert!(!out.status.success());
    assert_eq!((app.read("AGENTS.md"), app.read("src/styles.css")), (own.clone(), css));

    let _ = fs::remove_dir_all(app.0.join("design"));
    app.ok(&["init"]);
    assert!(app.read("AGENTS.md").starts_with(&own) && app.read("AGENTS.md").len() > own.len());
}

/// Git on Windows gives every line `\r\n`. A file with lines of both kinds has changes from top to bottom for the next person.
#[test]
fn a_file_from_windows_keeps_its_line_ends() {
    fn files(folder: &Path) -> Vec<PathBuf> {
        let all = fs::read_dir(folder).unwrap().flatten().map(|e| e.path());
        all.flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] }).collect()
    }
    for fixture in ["shop", "tailwind3"] {
        // The same work with each kind of line end, in every file that is there at the start, and later in those of Trueline.
        let [unix, windows] = ["\n", "\r\n"].map(|end| {
            let app = App::new(fixture, "ends");
            app.write("AGENTS.md", "# Rules\n\nWrite well.\n");
            app.write("src/raw.tsx", "export const Raw = () => (\n  <p className=\"p-[1rem]\">Hi</p>\n);\n");
            let ends = |path: &Path| {
                let text = fs::read_to_string(path).unwrap();
                (text.matches("\r\n").count(), text.matches('\n').count())
            };
            let turn = || {
                for path in files(&app.0) {
                    let text = fs::read_to_string(&path).unwrap();
                    fs::write(&path, text.replace("\r\n", "\n").replace('\n', end)).unwrap();
                }
            };
            let work = |args: &[&str]| {
                let before = files(&app.0);
                app.ok(args);
                for path in files(&app.0) {
                    let (windows, all) = ends(&path);
                    let want = if end == "\r\n" && before.contains(&path) { all } else { 0 };
                    assert_eq!(windows, want, "{args:?}: {windows} of {all} lines in {}", path.display());
                }
            };
            turn();
            work(&["init"]);
            turn();
            assert_eq!(app.ok(&["sync"]), "Everything is up to date.\n");
            app.write("design/tokens/semantic.json", &app.read("design/tokens/semantic.json").replacen("\"value\": ", "\"value\": 1", 1));
            for args in [&["sync"][..], &["check", "--fix"], &["restyle", "poster"]] {
                work(args);
            }
            if fixture == "shop" {
                work(&["add", "dialog"]);
            }
            assert_eq!(app.ok(&["sync"]), "Everything is up to date.\n");
            assert!(app.read("src/raw.tsx").contains("\"p-4\""));
            files(&app.0).into_iter().map(|path| (path.clone(), fs::read_to_string(path).unwrap().replace("\r\n", "\n"))).collect::<BTreeMap<_, _>>()
        });
        assert_eq!(unix.keys().collect::<Vec<_>>(), windows.keys().collect::<Vec<_>>());
        for (path, text) in &unix {
            let first = text.lines().zip(windows[path].lines()).find(|(one, other)| one != other);
            assert!(text == &windows[path], "{fixture}, {}: {first:?}", path.display());
        }
    }
}

/// Paths with stars, as every repository with several packages has.
#[test]
fn a_path_with_a_star_starts_no_comment() {
    let css = "@source \"../../packages/*/src\";\n@theme inline {\n  --color-brand: var(--brand);\n  --font-sans: \"Inter\", sans-serif;\n}\n\
:root {\n  --brand: #0f766e;\n}\n/* The end. */\n@source not \"../*/old\";\n.box {\n  color: red;\n}\n";
    let app = App::styled("stars", css);
    app.write("src/Box.tsx", "export const Box = () => <p className=\"bg-brand font-sans text-white\">Hi</p>;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("from your stylesheet moved to design/tokens"), "{said}");
    let theme = Theme::read(&[&app.styles()]);
    assert!(theme.modes(|_| true).iter().all(|m| theme.raw(m, "--brand").and_then(|v| theme.expand(m, v)).as_deref() == Some("#0f766e")));
    let checked = app.ok(&["check"]);
    assert!(!checked.contains("bg-brand"), "{checked}");
}

#[test]
fn text_that_is_no_utf_8_is_not_lost() {
    let app = App::new("shop", "latin");
    let refused = |command: &[&str], file: &str, text: &[u8], want: &str| {
        fs::write(app.0.join(file), text).unwrap();
        let (code, said) = app.run(command);
        assert!(code == 2 && said.contains(want), "{command:?}: {said}");
        assert_eq!(fs::read(app.0.join(file)).unwrap(), text, "{command:?}");
        fs::remove_file(app.0.join(file)).unwrap();
    };
    let rules = ("# Regler\n\nSkriv p\u{e5} norsk.\n".chars().map(|c| c as u8).collect::<Vec<u8>>(), "AGENTS.md is not UTF-8, and Trueline adds a section to it. Save it as UTF-8");
    refused(&["init"], "DESIGN.md", b"# V\xe5r design\n", "DESIGN.md exists already, and Trueline writes a file with that name");
    refused(&["init"], "AGENTS.md", &rules.0, rules.1);
    assert!(!app.has("design"));
    app.ok(&["init"]);
    let before = app.read("design/tokens/semantic.json") + &app.read("design/lock.json");
    for command in [&["sync"][..], &["restyle", "poster"], &["restyle", "poster", "--dry-run"]] {
        refused(command, "AGENTS.md", &rules.0, rules.1);
        assert_eq!(app.read("design/tokens/semantic.json") + &app.read("design/lock.json"), before, "{command:?}");
    }
}

/// Without one of the two markers nobody knows which part of the file is ours, and what stands between them is not.
#[test]
fn half_of_the_markers_stops_everything() {
    let app = App::new("shop", "markers");
    app.write("AGENTS.md", "# Rules\n\nWrite well.\n");
    app.ok(&["init"]);
    let whole = app.read("AGENTS.md") + "\nShip on Fridays.\n";
    let (start, end) = ("<!-- trueline:start -->", "<!-- trueline:end -->");
    for (text, want) in [
        (whole.replace(end, ""), "AGENTS.md has no `<!-- trueline:end -->` behind the part that Trueline wrote. Put that line back and try again"),
        (whole.replace(start, ""), "AGENTS.md has no `<!-- trueline:start -->` in front of the part"),
        (format!("{whole}\n{whole}"), "AGENTS.md has more than one `<!-- trueline:start -->` or"),
    ] {
        app.write("AGENTS.md", &text);
        for command in [&["sync"][..], &["sync", "--check"], &["restyle", "poster"]] {
            let (code, said) = app.run(command);
            assert!(code == 2 && said.contains(want), "{command:?}: {said}");
            assert_eq!(app.read("AGENTS.md"), text, "{command:?}");
        }
    }
    app.write("AGENTS.md", &whole);
    app.ok(&["sync"]);
    assert_eq!(app.read("AGENTS.md"), whole);
}

/// Some editors on Windows put a mark in front of every file, and Tailwind and npm read past it.
#[test]
fn a_mark_in_front_of_a_file_changes_nothing() {
    let set_up = |mark: &str| {
        // Both in a folder with the same name, because `init` says it.
        let app = App::new("shop", "mark");
        app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], } } }\n");
        app.write("AGENTS.md", "# Rules\n\nWrite well.\n");
        let marked = ["package.json", "tsconfig.json", "AGENTS.md", "src/styles.css", "src/theme.ts"];
        marked.iter().for_each(|file| app.write(file, &format!("{mark}{}", app.read(file))));
        let said = app.ok(&["init"]);
        let semantic = app.read("design/tokens/semantic.json");
        app.write("design/tokens/semantic.json", &format!("{mark}{semantic}"));
        assert!(app.ok(&["sync", "--check"]).contains("Everything is up to date"));
        let files = ["src/styles.css", "design/trueline.css", "design/baseline.json", "AGENTS.md"].map(|file| app.read(file).replace(mark, ""));
        (said, files, app.run(&["check"]))
    };
    assert_eq!(set_up("\u{feff}"), set_up(""));
}

/// Usually the last one counts, and npm takes such a file too.
#[test]
fn a_package_file_can_say_something_twice() {
    let app = App::new("shop", "twice");
    let package = app.read("package.json").replacen('{', "{ \"private\": true, \"private\": true,", 1);
    app.write("package.json", &package);
    app.ok(&["init"]);
    app.ok(&["add", "badge"]);
    app.ok(&["check"]);
    // In a file of Trueline one of the two would be lost.
    let baseline = "{ \"version\": 1, \"findings\": {}, \"findings\": {} }";
    app.write("design/baseline.json", baseline);
    let (code, said) = app.run(&["check"]);
    assert!(code == 2 && said.contains("design/baseline.json has `findings` twice in one group"), "{said}");
}

#[test]
fn the_look_of_tests_is_not_that_of_the_app() {
    let button = |color: &str, corner: &str| format!("<button className=\"{corner} bg-{color}-600 px-4 py-2 text-white\">Save</button>");
    for folder in ["tests", "e2e", "src/tests", "src/cart/tests", "src/__tests__"] {
        let app = App::new("empty", &format!("look-{}", folder.replace('/', "-")));
        app.write("src/app.tsx", &format!("export const App = () => <main className=\"min-h-screen bg-white text-black\">{}</main>;\n", button("indigo", "rounded-md")));
        app.write(&format!("{folder}/cart.tsx"), &format!("export const Cart = () => <>{}</>;\n", button("fuchsia", "rounded-full").repeat(3)));
        let said = app.ok(&["init"]);
        assert!(said.contains("the main button is --color-indigo-600") && !said.contains("fuchsia"), "{folder}: {said}");
    }
}

#[test]
fn own_instructions_that_say_something_else_are_named() {
    let app = App::new("shop", "instructions");
    let readme = "# Shop\n\nBuilt with shadcn, and with additional pages.\n\n    npx shadcn@latest add button\n\nWe added shadcn in 2023. Start in src/styles.css.\n";
    app.write("README.md", readme);
    let said = app.ok(&["init"]);
    assert!(said.contains("Your own instructions also say something about colours or components: README.md:5. See if"), "{said}");
}

#[test]
fn lines_that_say_where_the_theme_is_are_named() {
    let readme = "# Garden\n\nColours are in `src/styles.css`.\n`--moss` is in styles.css.\nStart in src/styles.css.\nThe file src/print.css has a colour too.\n\nThe shop repeats the palette\nin `src/styles.css`.\n";
    let code = "// Keep in step with --moss in styles.css.\nexport const a = 1;\n/**\n * The colours in src/styles.css, for charts.\n */\nexport const b = 2;
// The spinner turns in styles.css.\n// The page has `.garden-theme` in styles.css for this.\nexport const c = 'the colours in src/styles.css';\n// The theme is in src/styles.css.\nexport const d = 4; // the colours come from styles.css\n";
    let start = |app: App| {
        app.write("README.md", readme);
        app.write("CONTRIBUTING.md", "# How to help\n\nNew colours go into src/styles.css.\nRun the tests first.\n");
        app.write("src/chart.ts", code);
        let said = app.ok(&["init"]);
        let line = |start: &str| said.lines().find(|l| l.starts_with(start)).unwrap_or_default().to_string();
        [line("Your own instructions"), line(COMMENTS)]
    };
    let [instructions, comments] = start(App::styled("speaks", ":root { --moss: #0f766e; }\n.spin { animation: spin 1s }\n"));
    assert!(instructions.contains(": README.md:3, README.md:4, README.md:9, CONTRIBUTING.md:3. See if they still fit."), "{instructions}");
    assert_eq!(comments, format!("{COMMENTS}src/chart.ts:1, src/chart.ts:4, src/chart.ts:10, src/chart.ts:11. See if they still fit."));
    // Nothing moved out of this one, and with Tailwind 3 the variables are still in the stylesheet.
    let [_, comments] = start(App::styled("speaks-new", ".spin { animation: spin 1s }\n"));
    assert_eq!(comments, "");
    let app = App::new("tailwind3", "speaks-3");
    let sheet = "src/index.css";
    assert!(app.has(sheet));
    app.write("src/chart.ts", "// The colours in src/index.css, for charts.\nexport const a = 1;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("moved to design/tokens") && !said.contains(COMMENTS), "{said}");
}

const COMMENTS: &str = "The theme is in design/tokens now, and some of your comments say that it is somewhere else: ";

/// The stylesheets that `init` changes can say it as well, and a comment beside a variable comes along to its token.
#[test]
fn comments_in_the_stylesheets_that_no_longer_fit_are_named() {
    let app = App::new("empty", "comments");
    let package = "node_modules/@garden/tokens";
    app.write(&format!("{package}/package.json"), "{ \"name\": \"@garden/tokens\", \"version\": \"1.0.0\" }");
    app.write(&format!("{package}/tokens.css"), ":root {\n  --moss: #0f766e;\n}\n");
    let head = "/*\n * The tokens are in @garden/tokens, and the @theme below gives them names.\n */\n@import \"tailwindcss\";\n";
    let rest = "\n/* Links are quiet. */\na { color: inherit; }\n";
    let said = |css: &str| {
        app.write("src/styles.css", css);
        let said = app.ok(&["init", "--dry-run"]);
        said.lines().find_map(|l| Some(l.strip_prefix(COMMENTS)?.split(". See").next()?.to_string())).unwrap_or_default()
    };
    let theme = "\n@theme {\n  --color-moss: #0f766e;\n}\n";
    assert_eq!(said(&format!("{head}{theme}{rest}")), "src/styles.css:1", "that block is gone");
    // What stays in it is still below.
    assert_eq!(said(&format!("{head}{theme}@theme {{ --animate-sway: sway 1s; }}\n@keyframes sway {{ to {{ rotate: 1deg }} }}\n{rest}")), "");
    assert_eq!(said(&format!("@import \"tailwindcss\";\n{theme}{rest}")), "");
    // The colours of a block go, and what stands above it stays with the rest.
    let block = |words: &str| format!("@import \"tailwindcss\";\n\n/* {words} */\n@theme {{\n  --color-moss: #0f766e;\n  --animate-sway: sway 1s;\n}}\n@keyframes sway {{ to {{ rotate: 1deg }} }}\n");
    assert_eq!(["The palette of our mobile app.", "What moves in the garden."].map(|words| said(&block(words))), ["src/styles.css:3", ""]);
}

/// The line of the app stays, because no token has a font that nothing here sets. A new value of the token would not reach the page.
#[test]
fn a_font_that_stays_in_the_stylesheet_is_named() {
    let app = App::styled("font-outside", "@theme inline { --font-mono: var(--font-garden-mono); --font-serif: \"Lora\", serif; }\n");
    app.ok(&["init"]);
    let fonts = &app.json("design/tokens/semantic.json")["font"]["family"];
    assert_eq!(fonts["mono"]["$description"], "The stylesheet of the app sets `--font-mono` itself, to `var(--font-garden-mono)`. The class has that font, so change it there.");
    assert!(fonts["serif"]["$description"].is_null() && app.read("DESIGN.md").contains("- `font-mono` (ui-monospace): The stylesheet of the app sets"), "{fonts}");
    let css = app.read("design/trueline.css");
    assert!(css.contains("font-family: var(--text-code-md--font-family, ui-monospace, ") && css.contains("font-family: var(--text-body-md--font-family);"), "{css}");
}

/// A package can be called `ui`, and that is also a part of `build` and of the path of an import.
#[cfg(unix)]
#[test]
fn a_package_is_only_named_where_a_comment_says_that_the_theme_is_there() {
    for (at, name, link) in [("word", "ui", "../packages/ui"), ("scope", "@garden/ui", "../../packages/ui")] {
        let app = App::new("empty", &format!("package-{at}"));
        app.write("packages/ui/package.json", &format!("{{ \"name\": \"{name}\" }}"));
        app.write("packages/ui/tokens.css", ":root {\n  --moss: #0f766e;\n}\n");
        let package = app.0.join("node_modules").join(name);
        fs::create_dir_all(package.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(link, package).unwrap();
        app.write("src/styles.css", &format!("@import \"tailwindcss\";\n@import \"{name}/tokens.css\";\n/* Names for the build of this page. */\n@theme inline {{\n  --color-moss: var(--moss);\n}}\n"));
        let lines = [
            format!("import {{ Button }} from \"{name}/button\"; // in the colour of the page"), "// Run the build again after a new colour.".into(), format!("// The colours come from {name}."),
            format!("// The buttons of {name} are here."), format!("export const moss = \"#0f766e\"; // a token of `{name}`"), format!("export const a = \"the theme of {name}\";"), format!("// The colour of {name}/button.")];
        app.write("src/chart.ts", &format!("{}\n", lines.join("\n")));
        let said = app.ok(&["init"]);
        assert!(said.contains(&format!("{COMMENTS}src/chart.ts:3, src/chart.ts:5. See")), "{name}: {said}");
    }
}

/// A shadow for the focus stays beside the outline of a new component.
#[test]
fn a_ring_from_the_app_is_named_when_a_new_component_would_have_two() {
    let theme = "@theme {\n  --color-moss: #0f766e;\n}\n";
    let said = |name: &str, css: &str| {
        let said = App::styled(name, &format!("{theme}{css}")).ok(&["init"]);
        said.lines().find_map(|l| Some(l.split_once("Your rule for the focus (")?.1.split_once(')')?.0.to_string()))
    };
    let shadow = "box-shadow: 0 0 0 2px var(--color-moss);";
    for (name, css) in [
        ("layer", format!("@layer base {{\n  :focus-visible {{ outline: none; {shadow} }}\n}}\n")), ("alone", format!(":focus-visible {{ {shadow} }}\n")),
        ("tags", format!("a:focus-visible, button:focus-visible {{ {shadow} }}\n")), ("where", format!(":where(a, button):focus-visible {{ {shadow} }}\n")),
        ("weak", format!("@layer base {{ * {{ outline: none; }} }}\n:focus {{ {shadow} }}\n")), ("other", format!(".search {{ outline: none; }}\n:focus-visible {{ {shadow} }}\n")),
        ("enabled", format!("button:focus-visible:not(:disabled) {{ {shadow} }}\n")), ("enabled-first", format!("button:not(:disabled, [aria-disabled=\"true\"]):focus-visible {{ {shadow} }}\n")),
        ("nested", format!("button {{\n  color: inherit;\n  &:focus-visible {{ {shadow} }}\n}}\n")), ("nested-all", format!("* {{ &:focus-visible {{ {shadow} }} }}\n")),
        ("page", format!("body :focus-visible {{ {shadow} }}\n")), ("apply", "button:focus-visible { @apply ring-2 ring-moss; }\n".into()),
        ("apply-inside", "@layer base {\n  button { @apply focus-visible:ring-[3px] focus-visible:ring-moss/50; }\n}\n".into()),
        ("paper", format!(":focus-visible {{ {shadow} }}\n@media print {{ * {{ outline: none; }} }}\n")), ("list", format!(":is(button:not(:disabled), a[href]):focus-visible {{ {shadow} }}\n")),
    ] {
        let place = said(&format!("ring-{name}"), &css);
        assert!(place.as_ref().is_some_and(|place| place.starts_with("src/styles.css:")), "{name}: {place:?}");
    }
    // Outside a layer these take the outline away from every component. A rule with both is what the app wants.
    for (name, css) in [
        ("only", format!(":focus-visible {{ outline: none; {shadow} }}\n")), ("before", format!(":focus {{ outline: none; }}\n:focus-visible {{ {shadow} }}\n")),
        ("all", format!("* {{ outline: none; }}\n:focus-visible {{ {shadow} }}\n")), ("style", format!(":focus-visible {{ outline-style: none; {shadow} }}\n")),
        ("clear", format!(":focus-visible {{ outline: 2px solid transparent; {shadow} }}\n")), ("both", format!("@layer base {{ :focus-visible {{ outline: 2px solid var(--color-moss); {shadow} }} }}\n")),
        ("outline", "@layer base {\n  :focus-visible { outline: 2px solid var(--color-moss); }\n}\n".into()),
        ("field", format!("@layer base {{\n  .search:focus-visible {{ {shadow} }}\n}}\n")), ("shadow", format!("button {{ {shadow} }}\n")),
        ("print", format!("@media print {{ :focus-visible {{ {shadow} }} }}\n")), ("apply-none", "button:focus-visible { @apply outline-none ring-2 ring-moss; }\n".into()),
        ("apply-both", "@layer base { button { @apply focus-visible:outline-2 focus-visible:ring-2; } }\n".into()), ("apply-shadow", "button { @apply ring-1 ring-moss; }\n".into()),
        ("nested-none", format!("button {{ &:focus-visible {{ outline: none; {shadow} }} }}\n")), ("part", format!("nav button:focus-visible {{ {shadow} }}\n")),
    ] {
        assert_eq!(said(&format!("ring-{name}"), &css), None, "{name}");
    }
}

/// A run that writes nothing names the lines of the files as they are.
#[test]
fn a_dry_run_names_the_lines_that_are_there() {
    let css = "@theme inline {\n  --color-background: var(--background);\n  --color-brand: var(--brand);\n}\n:root {\n  /* New colours go here and in @theme inline above. */\n  --background: #ffffff;
  --brand: #0f766e; /* also in @theme above */\n}\n/* The names in @theme become classes. */\nmain { margin: 0; }\n:focus-visible { box-shadow: 0 0 0 3px red; }\n";
    let app = App::styled("dry-lines", css);
    let sheet = || app.read("src/styles.css");
    let named = |said: &str| said.lines().filter_map(|l| l.strip_prefix(COMMENTS).or_else(|| l.strip_prefix("Your rule for the focus (")).map(str::to_string)).collect::<Vec<_>>();
    let line = |text: &str, words: &str| format!("src/styles.css:{}", text.lines().position(|l| l.contains(words)).unwrap() + 1);
    // Two of the comments go to the tokens, which say themselves that the words are old.
    for (args, is_dry) in [(&["init", "--dry-run"][..], true), (&["init"], false)] {
        let (before, said) = (sheet(), named(&app.ok(args)));
        let text = if is_dry { before } else { sheet() };
        assert!(said[0].starts_with(&format!("{}. See", line(&text, "The names in"))), "{said:?}");
        assert!(said[1].starts_with(&format!("{})", line(&text, ":focus-visible"))), "{said:?}");
    }
    let tokens = app.read("design/tokens/semantic.json");
    for words in ["New colours go here and in @theme inline above.", "also in @theme above."] {
        assert!(tokens.contains(&format!("{words} Written before the theme moved to design/tokens.\"")), "{words}\n{tokens}");
    }
    // The guide has these words too, and it is made from the tokens as they are.
    assert!(app.read("DESIGN.md").contains("also in @theme above. Written before the theme moved to design/tokens."));
    app.ok(&["sync", "--check"]);
}

#[test]
fn a_design_gives_way_to_the_colours_of_the_app() {
    let app = App::new("shop", "recipe");
    let said = app.ok(&["init", "--recipe", "poster"]);
    assert!(said.contains("so it kept them. `trueline restyle poster` replaces them with that design"), "{said}");
    // The code in the lock says what is there, so it has the brand of the app and no second colour.
    let code = app.json("design/lock.json")["recipe"]["code"].as_str().unwrap().to_string();
    let recipe = trueline_recipe::Recipe::from_code(&code).unwrap();
    assert_eq!((recipe.brand.hex(), recipe.accent.is_none()), ("#f97316".to_string(), true), "{code}");
    // An app without a main colour gets that of the design.
    for (name, css, has_colors) in [("only-a-size", ":root { --header-height: 4rem; }\n", false), ("only-a-page", ":root { --background: #fafafa; --foreground: #111; }\n", true)] {
        let app = App::styled(name, css);
        let said = app.ok(&["init", "--recipe", "poster"]);
        assert_eq!(said.contains("The app has colours of its own, so it kept them"), has_colors, "{said}");
        assert_eq!(values(&app.styles(), "--primary: x;").into_values().next().as_deref(), Some("#ffd400"), "{name}");
    }
    // A main colour that cannot be read stays too, and white text goes with most of those. One for two themes can be read.
    for (name, main, on) in [
        ("mixed", "color-mix(in oklab, #1d4ed8 80%, black)", "#ffffff"), ("dark-of-two", "light-dark(#1d4ed8, #60a5fa)", "#ffffff"),
        ("light-of-two", "light-dark(#facc15, #fde047)", "#000000"),
    ] {
        let app = App::styled(name, &format!(":root {{ --primary: {main}; }}\n"));
        assert!(app.ok(&["init", "--recipe", "poster"]).contains("so it kept them"), "{name}");
        let text = values(&app.styles(), "--primary-foreground: x;").into_values().next().unwrap();
        assert_eq!(Color::parse_css(&text).unwrap().oklch()[0] > 0.5, on == "#ffffff", "{name}: {text}");
    }
    // Buttons in a colour of Tailwind are a look as well.
    let app = App::styled("only-buttons", ":root { --header-height: 4rem; }\n");
    let button = "<button className=\"bg-indigo-600 text-white px-4 py-2 rounded-md\">Save</button>";
    app.write("src/page.tsx", &format!("export const Page = () => <main>{button}{button}</main>;\n"));
    assert!(app.ok(&["init", "--recipe", "poster"]).contains("so it kept them"));
    // Later it is for another command, and says so.
    let (code, said) = app.run(&["init", "--recipe", "gazette"]);
    assert!(code == 2 && said.contains("this app uses Trueline already. Run `trueline restyle gazette` to give it this design"), "{said}");
}

#[test]
fn new_code_goes_where_the_code_of_the_app_is() {
    let app = |name: &str, code: &str, config: &str| {
        let app = App::new("empty", name);
        let css = app.read("src/styles.css");
        fs::remove_dir_all(app.0.join("src")).unwrap();
        app.write(&format!("{code}/styles.css"), &css);
        app.write(&format!("{code}/root.tsx"), "export const Root = () => <main className=\"p-4\">Hi</main>;\n");
        app.write("tsconfig.json", config);
        app.ok(&["init"]);
        app.ok(&["add", "badge"]);
        app
    };
    let paths = |from: &str, to: &str| format!("{{ \"compilerOptions\": {{ \"paths\": {{ \"{from}\": [\"{to}\"] }} }} }}");
    // Remix and React Router have `app`, Laravel has `resources/js`, and Next.js can have everything at the root.
    for (name, code, config, want) in [
        ("remix", "app", paths("~/*", "./app/*"), "app/"), ("laravel", "resources/js", paths("@/*", "./resources/js/*"), "resources/js/"),
        ("app-router", "app", paths("@/*", "./*"), ""), ("no-alias", "app", "{}".to_string(), ""),
    ] {
        let app = app(name, code, &config);
        assert!(app.has(&format!("{want}components/ui/badge.tsx")) && app.has(&format!("{want}lib/trueline.ts")), "{name}: {}", app.read("design/trueline.json"));
    }
}

/// A workspace can keep the components of shadcn in a package. Trueline writes in its own app only.
#[test]
fn folders_in_another_package_give_way_to_those_of_the_app() {
    let app = App::new("empty", "workspace");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("apps")).unwrap();
    fs::rename(&app.0, root.join("apps/web")).unwrap();
    let app = App(root.join("apps/web"));
    app.write("../../packages/ui/src/components/button.tsx", "export const Button = () => <button>Save</button>;\n");
    app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], \"@workspace/ui/*\": [\"../../packages/ui/src/*\"] } } }");
    app.write("components.json", "{ \"aliases\": { \"components\": \"@/parts\", \"ui\": \"@workspace/ui/components\", \"utils\": \"@workspace/ui/lib/utils\", \"lib\": \"@/lib\" } }");
    app.ok(&["init"]);
    assert_eq!(app.json("design/trueline.json")["targets"][0]["components"], "src/parts/ui");
    app.ok(&["add", "badge"]);
    assert!(app.has("src/parts/ui/badge.tsx") && !app.has("../../packages/ui/src/components/badge.tsx"));
    app.ok(&["sync", "--check"]);
    app.ok(&["check"]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn check_and_sync_agree_about_an_older_class_helper() {
    let app = App::new("empty", "merge-2");
    let mut package = app.json("package.json");
    for (name, version) in [("clsx", "^2.1.1"), ("tailwind-merge", "^2.6.0")] {
        package["dependencies"][name] = json!(version);
    }
    app.write("package.json", &package.to_string());
    assert!(!app.ok(&["init"]).contains("in the app. "), "the older helper is no problem of the app");
    assert_eq!(app.ok(&["sync", "--check"]), "Everything is up to date.\n");
    let said = app.run(&["check", "--json"]).1;
    assert!(app.has("src/lib/trueline.ts") && !said.contains("generated-stale"), "{said}");
}

#[test]
fn a_new_component_gets_the_class_helper_that_it_needs() {
    let app = App::new("empty", "older-helper");
    app.ok(&["init"]);
    app.ok(&["add", "badge"]);
    let (file, usual) = ("src/lib/trueline.ts", app.read("src/lib/trueline.ts"));
    for (own, want) in [(false, usual.clone()), (true, "export const mine = 1;\n".to_string())] {
        app.write(file, "export const mine = 1;\n");
        let mut lock = app.json("design/lock.json");
        if !own {
            lock["generated"][file] = json!(trueline_export::fingerprint("export const mine = 1;\n"));
        }
        app.write("design/lock.json", &lock.to_string());
        app.ok(&["add", "badge", "--overwrite"]);
        assert_eq!(app.read(file), want, "written by hand: {own}");
    }
    assert!(usual.contains("export function cn(") && usual.contains("export const popupHome"));
}

#[test]
fn settings_of_a_font_are_no_fonts() {
    let css = "@theme {\n  --font-display: \"Fraunces\", serif;\n  --font-display--font-variation-settings: \"opsz\" 144;\n}\n\
:root { --font-features: \"rlig\" 1, \"calt\" 1; }\nbody { font-feature-settings: var(--font-features); }\n";
    let app = App::styled("font-settings", css);
    app.ok(&["init"]);
    let own = app.read("src/styles.css");
    assert!(own.contains("--font-features: \"rlig\" 1, \"calt\" 1;") && own.contains("--font-display--font-variation-settings: \"opsz\" 144;"), "{own}");
    assert_eq!(app.differences(css), [""; 0]);
}

#[test]
fn says_that_a_rem_is_not_16_pixels() {
    for (name, css, want) in [
        ("rem-small", "@layer base { html { font-size: 62.5%; } }", Some("a font size of 62.5%, so 1rem is 10px here. New components have their sizes in rem, and come out smaller")),
        ("rem-large", ":root, :host { font-size: 18px; }", Some("a font size of 18px, so 1rem is 18px here. New components have their sizes in rem, and come out larger")),
        ("rem-same", "html { font-size: 100%; }\nbody { font-size: 10px; }\n@media print { html { font-size: 10px; } }", None),
    ] {
        let said = App::styled(name, &format!("@theme {{ --color-brand: #0f766e; }}\n{css}\n")).ok(&["init"]);
        assert!(want.map_or(!said.contains("1rem"), |want| said.contains(want)), "{name}: {said}");
    }
    let app = App::styled("rem-heights", "@theme { --color-brand: #0f766e; }\nhtml { font-size: 62.5%; }\n.btn { height: 4.4rem; background: var(--color-brand); }\n");
    app.write("src/a.tsx", "export const A = () => <button className=\"btn\">Go</button>;");
    let said = app.ok(&["init"]);
    assert!(said.contains("buttons are 44px high") && said.contains("than usual. Correct the text styles in"), "heights of its own are right there: {said}");
}

#[test]
fn an_old_tailwind_4_is_refused_before_it_is_installed_too() {
    let app = App::styled("old-tailwind", "");
    let asks = |version: &str| {
        let mut package: Value = serde_json::from_str(&app.read("package.json")).unwrap();
        package["dependencies"]["tailwindcss"] = json!(version);
        app.write("package.json", &package.to_string());
        app.run(&["init", "--dry-run"])
    };
    let (code, said) = asks("4.0.6");
    assert!(code == 2 && said.contains("this app has Tailwind 4.0, and Trueline needs 4.1 or later"), "{said}");
    // That one can also be a later version.
    assert_eq!(asks("^4.0.6").0, 0);
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.0.17\" }");
    assert_eq!(asks("^4.0.6").0, 2);
}

#[test]
fn a_stylesheet_that_cannot_be_read_stops_with_the_reason() {
    let theme = "@theme { --color-brand: #0f766e; }\n";
    let refused = |name: &str, css: &[u8], want: &str| {
        let app = App::new("empty", name);
        fs::write(app.0.join("src/styles.css"), css).unwrap();
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && said.contains(want), "{name}: {said}");
        assert!(!app.has("design") && fs::read(app.0.join("src/styles.css")).unwrap() == css, "{name}: something was written");
    };
    for (name, rest, line) in [
        ("open", format!("{theme}\n.card {{\n  color: red;\n"), 4),
        ("closed", format!("{theme}.card {{ color: red; }} }}\n"), 3),
        ("inside", "@theme {\n  --color-brand: #0f766e;\n  .card { color: var(--color-brand;\n}\n".to_string(), 4),
        ("comment", format!("{theme}/* never ends\n.card {{ color: red; }}\n"), 3),
    ] {
        refused(name, format!("@import \"tailwindcss\";\n{rest}").as_bytes(), &format!("src/styles.css line {line} opens or closes something without its other half"));
    }
    refused("latin", b"@import \"tailwindcss\";\n/* Gr\xf8nn */\n@theme { --color-brand: #0f766e; }\n", "src/styles.css is not saved as UTF-8");
    refused("prefix", b"@import \"tailwindcss\" prefix(tw);\n@theme { --color-brand: #0f766e; }\n", "puts `tw:` in front of its classes");
    let parts = b"@import \"tailwindcss/theme.css\";\n@import \"tailwindcss/utilities.css\" layer(utilities) prefix(tw);\n";
    refused("prefix-parts", parts, "puts `tw:` in front of its classes");

    // A config can say it too.
    let app = App::styled("prefix-config", "@config \"../tailwind.config.js\";\n");
    app.write("preset.js", "module.exports = { prefix: \"tw\" };\n");
    let config = |before: &str, setting: &str| {
        let theme = "theme: { extend: { colors: { brand: \"#0f766e\" } } }";
        app.write("tailwind.config.js", &format!("{before}module.exports = {{ {setting}, {theme} }};\n"));
    };
    for (before, setting, what) in [
        ("", "prefix: \"tw\"", "`tw:`"), ("", "prefix: \"tw-\"", "`tw:`"), ("", "presets: [require(\"./preset.js\")]", "`tw:`"),
        ("const p = \"tw\";\n", "prefix: p", "`tw:`"), ("", "...require(\"./preset.js\")", "`tw:`"),
        ("", "prefix: process.env.PREFIX || \"tw\"", "a prefix that only running its config tells"),
    ] {
        config(before, setting);
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && said.contains(&format!("this app puts {what} in front of its classes")) && !app.has("design"), "{setting}: {said}");
    }
    config("const none = \"\";\n", "presets: [require(\"./preset.js\")], prefix: none");
    app.ok(&["init"]);

    // One that it imports is read too.
    let app = App::styled("imported", "@import \"./theme.css\";\n");
    app.write("src/theme.css", "@theme {\n  --color-brand: #0f766e;\n");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("src/theme.css line 1 opens or closes"), "{said}");
    fs::write(app.0.join("src/theme.css"), b"/* Gr\xf8nn */\n@theme { --color-brand: #0f766e; }\n").unwrap();
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("src/theme.css is not saved as UTF-8"), "{said}");
    // Brackets in quotes, comments and addresses are only text.
    let css = "/* { */\n.a::before { content: \"}\"; }\n.b { background: url(data:image/svg+xml;utf8,{); }\n.c\\{d { color: red; }\n";
    App::styled("text-only", css).ok(&["init"]);
}

#[test]
fn the_guides_fit_a_repository_with_several_apps() {
    let app = App::new("empty", "monorepo");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("apps")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join("CLAUDE.md"), "Use bun.\n").unwrap();
    fs::write(root.join("bun.lock"), "").unwrap();
    fs::write(root.join("package.json"), r#"{ "scripts": { "format": "biome format --write ." } }"#).unwrap();
    fs::rename(&app.0, root.join("apps/web")).unwrap();
    let app = App(root.join("apps/web"));
    let said = app.ok(&["init"]);
    assert!(said.contains("bun add --dev trueline") && said.contains("bun run format") && said.contains("in ../.., gives"), "{said}");
    assert_eq!(app.json("design/trueline.json")["command"], "bunx trueline");
    assert!(app.read("CLAUDE.md").contains("@AGENTS.md") && fs::read_to_string(root.join("CLAUDE.md")).unwrap() == "Use bun.\n");
    for guide in ["AGENTS.md", ".claude/skills/trueline/SKILL.md"] {
        assert!(app.read(guide).contains("`bunx trueline check") && !app.read(guide).contains("npx trueline"), "{guide}");
    }
    assert_eq!(app.ok(&["sync", "--check"]), "Everything is up to date.\n");
    fs::remove_dir_all(&root).unwrap();
}

/// An app can give a part of a page colours of its own, such as the one a customer chose. The names of Trueline that point at such
/// a colour follow it there, as the classes of the app do. A line of the app itself keeps the colour of the page, as before.
#[test]
fn a_part_of_a_page_with_colours_of_its_own() {
    let app = App::styled("part", "@theme inline { --color-ink: var(--shop-ink); --color-line: var(--shop-line); --color-paper: var(--shop-paper); }
:root { --shop-ink: #171717; --shop-line: #dddddd; --shop-paper: #ffffff; --side: var(--shop-ink); }
.dark { --shop-ink: #f5f5f5; --shop-line: #333333; --shop-paper: #101010; }
@layer base { .festival { --shop-ink: #2255ff; --shop-line: #ff0000; } }
.festival::before { --shop-ink: red; }
.dark .festival { --shop-ink: #88aaff; }
.quiet { --other: red; }
@media print { :root { --shop-ink: black; } }
body { color: var(--shop-ink); background: var(--shop-paper); }\n");
    app.write("src/page.tsx", "export const Page = () => <main className=\"border border-line\"><p className=\"border border-line\">Shop</p></main>;\n");
    app.write("components.json", "{}");
    let said = app.ok(&["init"]);
    let part = "`.festival` in your stylesheet gives a part of a page colours or sizes of its own. Its rule stays there, and new components follow the selector \
listed in design/trueline.json.\n";
    assert!(said.contains(part) && said.contains("finds what does not follow the design, also in what `shadcn add` brings\n"), "{said}");
    let parts = app.json("design/trueline.json")["targets"][0]["parts"].clone();
    assert_eq!(parts.as_object().unwrap().keys().collect::<Vec<_>>(), [".festival"]);
    let names: Vec<&str> = parts[".festival"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(["--border", "--foreground"].iter().all(|n| names.contains(n)) && !names.contains(&"--side") && !names.contains(&"--background"), "{names:?}");
    let css = app.read("design/trueline.css");
    let again = css.split("\n:where(.festival) {\n").nth(1).unwrap().split('}').next().unwrap();
    // The class `border-line` has `var(--shop-line)`, and `--color-line` is only on the page.
    assert!(again.contains("  --border: var(--shop-line);\n") && again.contains("  --foreground: var(--shop-ink);\n"), "{again}");
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
    app.write("design/trueline.json", &app.read("design/trueline.json").replace("\".festival\"", "\".festival { }\""));
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("`parts` of the target react-tailwind has `.festival { }`, and it takes a selector"), "{said}");
}

/// `.dark, .inverse` is the dark theme and a part that is always dark. `.hero .panel, .footer .panel` is two parts.
#[test]
fn a_block_for_a_list_of_classes() {
    let light = "--background: #ffffff; --foreground: #171717; --border: #dddddd;";
    let night = "--background: #101010; --foreground: #f5f5f5; --border: #333333;";
    let start = |name: &str, dark: &str, more: &str| {
        let app = App::styled(name, &format!("@custom-variant dark (&:is(.dark *));\n:root {{ {light} }}\n{dark} {{ {night} }}\n{more}
@theme inline {{ --color-background: var(--background); --color-foreground: var(--foreground); --color-border: var(--border); }}\n"));
        app.write("src/page.tsx", "export const Page = () => <main className=\"border border-border bg-background text-foreground\">Shop</main>;\n");
        let before = app.read("src/styles.css");
        app.ok(&["init"]);
        assert_eq!(app.differences(&before), Vec::<String>::new(), "{name}");
        let (parts, theme) = (app.json("design/trueline.json")["targets"][0]["parts"].clone(), app.json("design/tokens.resolver.json")["modifiers"]["theme"].clone());
        let modes: Vec<String> = theme["contexts"].as_object().unwrap().keys().cloned().collect();
        let parts: Vec<String> = parts.as_object().into_iter().flatten().map(|(selector, _)| selector.clone()).collect();
        (app, modes, parts)
    };
    for (name, list) in [("list", ".dark, .inverse"), ("list-turned", ".inverse, .dark")] {
        let (app, modes, parts) = start(name, list, "");
        assert_eq!((modes, parts), (vec!["light".to_string(), "dark".into(), "inverse".into()], vec![]), "{name}");
        // A name that only Trueline has follows it there too, on a light page.
        let css = app.read("design/trueline.css");
        let inverse = css.split("\n.inverse").nth(1).and_then(|block| block.split('}').next()).unwrap_or_default();
        assert!(inverse.contains("--background: #101010;") && inverse.contains("--muted-foreground:"), "{css}");
    }
    let (_, modes, parts) = start("list-part", ".dark, .site .footer", "");
    assert_eq!((modes, parts), (vec!["light".to_string(), "dark".into()], vec![".site .footer".to_string()]));

    let (app, modes, parts) = start("list-parts", ".dark", ".hero .panel, .footer .panel { --background: #1e3a8a; --foreground: #ffffff; }");
    assert_eq!((modes, parts), (vec!["light".to_string(), "dark".into()], vec![".hero .panel, .footer .panel".to_string()]));
    let css = app.read("design/trueline.css");
    assert!(css.contains("\n:where(.hero .panel, .footer .panel) {\n"), "{css}");
    let on_dark = css.lines().find(|line| line.contains(".footer .panel:where(")).unwrap_or_default();
    assert!(on_dark.is_empty() || on_dark.contains(".hero .panel:where("), "what is asked of the page counts for both: {css}");
}

/// A package with components names the folders of the apps, because their code has classes from its stylesheet.
#[test]
fn what_another_app_calls_its_colours_is_no_use_of_a_name() {
    let app = App::new("empty", "neighbors");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    for folder in ["apps", "packages"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    copy(&app.0, &root.join("apps/shop"));
    fs::rename(&app.0, root.join("packages/ui")).unwrap();
    let (shop, ui) = (App(root.join("apps/shop")), App(root.join("packages/ui")));
    shop.write("package.json", r#"{ "name": "shop", "dependencies": { "react": "^19.0.0", "@acme/ui": "workspace:*" } }"#);
    shop.write("src/shop.css", ":root { --accent: #0f766e; }\n");
    shop.write("src/page.tsx", "import \"./shop.css\";\nexport const Page = () => <main className=\"bg-muted\">Shop</main>;\n");
    ui.write("package.json", r#"{ "name": "@acme/ui", "dependencies": { "react": "^19.0.0", "@acme/icons": "workspace:*" } }"#);
    ui.write("src/styles.css", "@import \"tailwindcss\";\n@theme { --color-brand: #0f766e; }\n@source \"../../../{apps,packages}/**/*.{ts,tsx}\";\n");
    shop.ok(&["init"]);
    let said = ui.ok(&["init", "--dry-run"]);
    // `bg-muted` in the code of the shop would come to life. The names of its own design would not.
    assert!(said.contains("`bg-muted`") && !said.contains("--accent") && !said.contains(" more"), "{said}");
    // The line for Tailwind is easily wrong. The shop also says itself which stylesheet it uses.
    let css = ui.read("src/styles.css");
    ui.write("src/styles.css", css.split("@source").next().unwrap());
    assert!(!ui.ok(&["init", "--dry-run"]).contains("`bg-muted`"), "nothing leads to the shop");
    fs::create_dir_all(root.join(".git")).unwrap();
    assert!(!ui.ok(&["init", "--dry-run"]).contains("`bg-muted`"), "the shop has another stylesheet");
    shop.write("src/main.ts", "import \"../../../packages/ui/src/styles.css\";\n");
    let said = ui.ok(&["init", "--dry-run"]);
    assert!(said.contains("`bg-muted` (../../apps/shop/src/page.tsx:2)") && !said.contains("--accent"), "{said}");
    fs::remove_dir_all(root.join(".git")).unwrap();
    ui.write("src/styles.css", &css);
    // The stylesheet of a package that this one uses can be in its pages.
    for folder in ["packages/icons", "packages/other"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    fs::write(root.join("packages/icons/package.json"), r#"{ "name": "@acme/icons" }"#).unwrap();
    fs::write(root.join("packages/icons/icons.css"), ".icon { color: var(--primary, red); }\n").unwrap();
    fs::write(root.join("packages/other/package.json"), r#"{ "name": "@acme/other" }"#).unwrap();
    fs::write(root.join("packages/other/other.css"), ".other { color: var(--secondary, red); }\n").unwrap();
    let said = ui.ok(&["init", "--dry-run"]);
    assert!(said.contains("--primary") && said.contains("icons.css:1") && !said.contains("other.css"), "{said}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn text_of_the_project_stays() {
    let app = App::new("empty", "text");
    app.write("AGENTS.md", "# House rules\n\nBe kind.\n");
    app.write("CLAUDE.md", "Use bun.\n");
    app.write("DESIGN.md", "Ours.\n");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("DESIGN.md") && !app.has("design"), "{said}");
    fs::remove_file(app.0.join("DESIGN.md")).unwrap();
    app.ok(&["init"]);
    assert!(app.read("AGENTS.md").starts_with("# House rules\n\nBe kind.\n\n<!-- trueline:start -->\n"));
    assert!(app.read("CLAUDE.md").starts_with("Use bun.\n") && app.read("CLAUDE.md").contains("@AGENTS.md"));
}

/// A CLAUDE.md is the owner's file. Some keep one text in several repositories, and take out what fits only this one.
#[test]
fn a_line_that_the_owner_took_out_stays_out() {
    let app = App::new("empty", "own-claude");
    let own = "This file is the same in all our repositories.\n";
    app.write("CLAUDE.md", own);
    app.ok(&["init"]);
    assert_eq!(app.read("CLAUDE.md"), format!("{own}\n<!-- trueline:start -->\n@AGENTS.md\n<!-- trueline:end -->\n"));
    app.write("CLAUDE.md", own);
    assert_eq!((app.ok(&["sync", "--check"]), app.ok(&["sync"])), ("Everything is up to date.\n".into(), "Everything is up to date.\n".into()));
    app.ok(&["check"]);
    assert_eq!(app.read("CLAUDE.md"), own);
    // Nothing is written to it now, so its encoding is nobody's business.
    fs::write(app.0.join("CLAUDE.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    app.ok(&["sync"]);
    // `init` does write to it, and says no before it writes anything.
    let app = App::new("empty", "own-claude-odd");
    fs::write(app.0.join("CLAUDE.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("CLAUDE.md is not UTF-8, and Trueline adds a section to it") && !app.has("design"), "{said}");
}

/// One file with two names serves several agents.
#[cfg(unix)]
#[test]
fn a_guide_that_is_a_link_gets_the_section_once() {
    for (file, link) in [("CLAUDE.md", "AGENTS.md"), ("AGENTS.md", "CLAUDE.md")] {
        let app = App::new("empty", &format!("link-{link}"));
        app.write(file, "Use bun.\n");
        std::os::unix::fs::symlink(file, app.0.join(link)).unwrap();
        app.ok(&["init"]);
        let text = app.read(file);
        assert!(text.starts_with("Use bun.\n") && text.contains("trueline check") && !text.contains("@AGENTS.md"), "{text}");
        assert_eq!((app.ok(&["sync"]), app.read(file)), ("Everything is up to date.\n".into(), text), "{link}");
        assert!(app.0.join(link).is_symlink());
    }
}

/// Many projects keep `.claude` out of git. Then a colleague and CI have no skill, and nobody did anything wrong.
#[test]
fn a_guide_that_git_ignores_stops_nobody() {
    let app = App::new("empty", "ignored");
    fs::create_dir(app.0.join(".git")).unwrap();
    app.write(".gitignore", ".claude/\n");
    let skill = ".claude/skills/trueline/SKILL.md";
    let said = app.ok(&["init"]);
    assert!(said.contains(&format!("\nGit ignores {skill}, so nobody else gets it. `git add --force` adds it anyway.\n")), "{said}");
    fs::remove_dir_all(app.0.join(".claude")).unwrap();
    let said = app.ok(&["check", "--warnings"]);
    assert!(said.contains("Git ignores this file, so a new copy of the project does not have it."), "{said}");
    assert_eq!(app.ok(&["sync", "--check"]), "Everything is up to date.\n");
    // Without its stylesheet the app has no design, whatever git does.
    app.write(".gitignore", ".claude/\ntrueline.css\n");
    fs::remove_file(app.0.join("design/trueline.css")).unwrap();
    assert_eq!((app.run(&["check"]).0, app.run(&["sync", "--check"]).0), (1, 1));
    app.ok(&["sync"]);
    assert!(app.has(skill) && app.has("design/trueline.css"));
    // One that git keeps was removed by somebody.
    fs::remove_file(app.0.join("DESIGN.md")).unwrap();
    assert_eq!((app.run(&["check"]).0, app.run(&["sync", "--check"]).0), (1, 1));
}

#[test]
fn sync_sees_edits_and_new_values() {
    let app = App::new("empty", "sync");
    app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    app.write("design/trueline.css", &format!("{css}.mine {{ color: red }}\n"));
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("design/trueline.css was edited by hand"), "{said}");
    app.ok(&["sync"]);
    assert_eq!(app.read("design/trueline.css"), css);

    let tokens = app.read("design/tokens/semantic.json").replace("\"The page itself.\"", "\"Paper.\"");
    app.write("design/tokens/semantic.json", &tokens);
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("DESIGN.md is out of date"), "{said}");
    app.ok(&["sync"]);
    assert!(app.read("DESIGN.md").contains("Paper."));
    app.ok(&["sync", "--check"]);
}

#[test]
fn components_fit_the_project_and_keep_changes() {
    let app = App::new("empty", "add");
    app.write("tsconfig.json", "{ // ours\n \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } }, }");
    app.ok(&["init"]);
    let said = app.ok(&["add", "alert-dialog"]);
    assert!(said.contains("button") && said.contains("npm install @base-ui/react"), "{said}");
    let dialog = app.read("src/components/ui/alert-dialog.tsx");
    assert!(dialog.contains("from \"@/lib/trueline\"") && dialog.contains("from \"@/components/ui/button\"") && !dialog.contains("@trueline/"));
    assert!(app.has("design/contracts/button.yaml") && app.has("design/examples/alert-dialog.tsx"));
    assert_eq!(app.json("design/lock.json")["components"]["button"]["files"].as_object().unwrap().len(), 3);

    app.write("src/components/ui/button.tsx", "// mine\n");
    let (code, said) = app.run(&["add", "button"]);
    assert!(code == 1 && said.contains("has its own version") && !said.contains("npm install"), "{said}");
    app.ok(&["add", "alert-dialog"]);
    assert_eq!(app.read("src/components/ui/button.tsx"), "// mine\n");
    // Saved in another encoding it is theirs just as much.
    let (file, latin) = (app.0.join("src/components/ui/badge.tsx"), b"// Gr\xf8nn\nexport const Badge = 1;\n");
    fs::write(&file, latin).unwrap();
    let (code, said) = app.run(&["add", "badge"]);
    assert!(code == 1 && said.contains("badge (src/components/ui/badge.tsx)"), "{said}");
    assert_eq!(fs::read(&file).unwrap(), latin);
    app.ok(&["add", "button", "--overwrite"]);
    assert!(app.read("src/components/ui/button.tsx").contains("export function Button"));
    assert!(app.run(&["add", "buton"]).1.contains("Did you mean `button`?"));
}

/// Most projects have a button of their own, without the options that a dialog of Trueline needs.
#[test]
fn a_component_brings_its_parts_beside_those_of_the_project() {
    let mine = "export const Button = (props: { kind: string }) => <button className=\"px-4\">{props.kind}</button>;\n";
    let paths = "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }";
    let accent = "@theme { --color-accent: #4338ca; }\n";
    for (name, file, css, config, from, helper) in [
        ("beside-file", "button.tsx", "", paths, "@/components/ui/trueline/button", "@/lib/trueline"),
        ("beside-folder", "button/index.tsx", "", paths, "@/components/ui/trueline/button", "@/lib/trueline"),
        ("beside-capital", "Button.tsx", "", paths, "@/components/ui/trueline/button", "@/lib/trueline"),
        ("beside-names", "button.jsx", accent, "{}", "./trueline/button", "../../../lib/trueline"),
    ] {
        let app = App::styled(name, css);
        app.write("tsconfig.json", config);
        app.write(&format!("src/components/ui/{file}"), mine);
        app.ok(&["init"]);
        let said = app.ok(&["add", "alert-dialog"]);
        for line in [
            "Added: alert-dialog\n",
            "Beside your own button: src/components/ui/trueline/button.tsx, because alert-dialog needs options that yours may not have. ",
            "The example of alert-dialog is left out, because it shows Trueline's button, and this project has its own.\n",
        ] {
            assert!(said.contains(line), "{name}: {said}");
        }
        assert!(app.read("src/components/ui/alert-dialog.tsx").contains(&format!("from \"{from}\"")), "{name}");
        let button = app.read("src/components/ui/trueline/button.tsx");
        assert!(button.starts_with("// Only for the components from Trueline") && button.contains(&format!("from \"{helper}\"")), "{name}: {button}");
        assert!(button.contains(if css.is_empty() { "hover:bg-accent " } else { "hover:bg-ui-accent " }), "{name}: {button}");
        // A contract or an example with this name would be about the project's own button.
        assert_eq!(app.read(&format!("src/components/ui/{file}")), mine);
        let not_there = ["contracts/button.yaml", "examples/button.tsx", "examples/alert-dialog.tsx"];
        assert!(not_there.iter().all(|f| !app.has(&format!("design/{f}"))), "{name}");
        let known = app.json("design/lock.json")["components"].clone();
        assert_eq!(known.as_object().unwrap().keys().collect::<Vec<_>>(), ["alert-dialog", "trueline/button"], "{name}");
        let checked = app.ok(&["check", "--json"]);
        assert!(checked.contains("contract-missing") && !checked.contains("trueline/button"), "{name}: {checked}");
        let again = app.ok(&["add", "alert-dialog"]);
        assert!(again.contains("Already here: alert-dialog\n") && !again.contains("Beside") && !again.contains("left out"), "{name}: {again}");
        // Nothing comes along with one that is not added.
        let (code, refused) = app.run(&["add", "button"]);
        assert!(code == 1 && refused.contains(&format!("button (src/components/ui/{file})")) && !refused.contains("Added"), "{name}: {refused}");
    }
}

#[test]
fn a_part_beside_the_projects_own_is_kept_up_to_date() {
    let app = App::new("empty", "beside-later");
    let (own, beside) = ("src/components/ui/button.tsx", "src/components/ui/trueline/button.tsx");
    app.write(own, "export const Button = () => <button className=\"px-4\">Go</button>;\n");
    app.ok(&["init"]);
    app.ok(&["add", "dialog"]);
    let ours = app.read(beside);
    // As an older version of Trueline wrote it, and nobody changed it.
    let older = ours.replace("LoaderCircle", "Loader");
    app.write(beside, &older);
    let mut lock = app.json("design/lock.json");
    lock["components"]["trueline/button"]["files"][beside] = json!(trueline_export::fingerprint(&older));
    app.write("design/lock.json", &lock.to_string());
    let said = app.ok(&["add", "dialog"]);
    assert!(said.contains("Updated: trueline/button\n") && app.read(beside) == ours, "{said}");
    // What somebody changed stays.
    app.write(beside, "// mine\n");
    app.ok(&["add", "sheet"]);
    assert_eq!(app.read(beside), "// mine\n");
    // Whoever gives up their own gets a dialog that uses the only one.
    let said = app.ok(&["add", "button", "dialog", "--overwrite"]);
    assert!(app.read(own).contains("export function Button") && app.read("src/components/ui/dialog.tsx").contains("from \"./button\""), "{said}");
    assert!(app.has("design/contracts/button.yaml") && app.has("design/examples/dialog.tsx"));
}

/// `Button.tsx` and `button.tsx` are one file on some computers and two on others, so there is only one of them.
#[test]
fn a_component_that_is_replaced_keeps_its_capitals() {
    let app = App::new("empty", "capitals");
    app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }");
    app.write("src/components/ui/Button.tsx", "export const Button = () => <button className=\"px-4\">Go</button>;\n");
    app.ok(&["init"]);
    assert!(app.ok(&["add", "button", "--overwrite"]).contains("Updated: button\n"));
    assert!(app.ok(&["add", "button"]).contains("Already here: button\n"));
    let said = app.ok(&["add", "alert-dialog"]);
    assert!(!said.contains("Beside") && app.has("design/examples/alert-dialog.tsx"), "{said}");
    assert!(app.read("src/components/ui/alert-dialog.tsx").contains("from \"@/components/ui/Button\""));
    let mut files: Vec<_> = fs::read_dir(app.0.join("src/components/ui")).unwrap().map(|f| f.unwrap().file_name()).collect();
    files.sort();
    assert_eq!(files, ["Button.tsx", "alert-dialog.tsx"]);
    assert_eq!(app.run(&["check"]).0, 0);
}

/// Agents run several commands at once, and all of them write the same lock file.
#[cfg(unix)]
#[test]
fn commands_at_the_same_time_wait_for_each_other() {
    let app = App::new("empty", "at-once");
    app.ok(&["init"]);
    let names = ["badge", "card", "checkbox", "input", "switch", "tabs"];
    let start = |name| Command::new(env!("CARGO_BIN_EXE_trueline")).args(["add", name]).current_dir(&app.0).output().unwrap();
    let ended: Vec<bool> = std::thread::scope(|s| {
        let all = names.map(|name| s.spawn(move || start(name).status.success()));
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let known = app.json("design/lock.json")["components"].clone();
    assert!(ended.iter().all(|ok| *ok) && names.iter().all(|name| known[name].is_object()), "{ended:?} {known}");
}

/// Such a button has the options, so nothing has to come beside it.
#[test]
fn a_button_from_trueline_stays_the_only_one() {
    let app = App::new("empty", "one-button");
    app.ok(&["init"]);
    app.ok(&["add", "button"]);
    let file = "src/components/ui/button.tsx";
    let ours = app.read(file);
    let mut lock = app.json("design/lock.json");
    // Changed here, and as it was with a lock file that does not know it, such as after a merge.
    let changed = ours.replace("LoaderCircle", "Loader");
    for (name, text, known) in [("sheet", &changed, true), ("dialog", &ours, false)] {
        app.write(file, text);
        if !known {
            lock["components"] = json!({});
            app.write("design/lock.json", &lock.to_string());
        }
        let said = app.ok(&["add", name]);
        assert!(!said.contains("Beside") && !app.has("src/components/ui/trueline"), "{name}: {said}");
        assert!(app.read(&format!("src/components/ui/{name}.tsx")).contains("from \"./button\"") && app.read(file) == *text, "{name}");
    }
}

/// A plain input does not know which label is about it.
#[test]
fn a_field_says_how_the_projects_own_control_gets_its_label() {
    for (name, own, control) in [
        ("no-control", "", ""),
        ("own-input", "Input", "<Input type=\"email\" />"),
        ("own-textarea", "Textarea", "<Textarea />"),
    ] {
        let app = App::new("empty", name);
        let tag = own.to_lowercase();
        if !own.is_empty() {
            app.write(&format!("src/components/ui/{tag}.tsx"), &format!("export const {own} = (props: object) => <{tag} {{...props}} />;\n"));
        }
        app.ok(&["init"]);
        let said = app.ok(&["add", "field"]);
        let how = format!("  <FieldControl render={{{control}}} />\n");
        let line = format!("Your own {tag} gets the label, the description and the error of a field like this:\n{how}");
        assert_eq!((said.contains("FieldControl"), said.contains(&line)), (!own.is_empty(), !own.is_empty()), "{said}");
        // It shows an input and no textarea.
        assert_eq!(app.has("design/examples/field.tsx"), own != "Input", "{said}");
        assert!(app.read("src/components/ui/field.tsx").contains("export function FieldControl"));
    }
}

/// The example of a field shows four other components. Somebody who wants a choice between three things did not ask for those.
#[test]
fn what_comes_along_brings_no_more() {
    let app = App::new("empty", "along");
    app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }");
    app.ok(&["init"]);
    let names = |folder: &str| {
        let all = fs::read_dir(app.0.join(folder)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap());
        let mut all: Vec<_> = all.filter(|n| !n.starts_with('.')).collect();
        all.sort();
        all
    };
    let said = app.ok(&["add", "radio-group"]);
    assert!(said.contains("Added: radio-group, field\n") && said.contains("`trueline add field` brings"), "{said}");
    assert_eq!(names("src/components/ui"), ["field.tsx", "radio-group.tsx"]);
    assert_eq!(names("design/contracts"), ["field.yaml", "radio-group.yaml"]);
    assert_eq!(names("design/examples"), ["radio-group.tsx"]);
    assert_eq!(app.json("design/lock.json")["components"]["field"]["files"].as_object().unwrap().len(), 2);
    // Its own example is there when all that it shows is there.
    assert!(!app.ok(&["add", "alert-dialog"]).contains("without an example"));
    assert_eq!(names("design/examples"), ["alert-dialog.tsx", "button.tsx", "radio-group.tsx"]);

    // Whoever asks for it gets everything.
    let said = app.ok(&["add", "field"]);
    assert!(said.contains("Added: checkbox, input, switch\n") && said.contains("Updated: field\n") && !said.contains("without an example"), "{said}");
    assert!(app.has("design/examples/field.tsx") && app.ok(&["add", "field"]).contains("Already here: field"));
    assert_eq!(app.run(&["check"]).0, 0);
}

#[test]
fn a_new_component_starts_with_a_contract_and_a_brief() {
    let app = App::new("empty", "new");
    app.ok(&["init"]);
    assert!(!app.has("src/lib/trueline.ts"), "the app has no packages for it yet");
    let brief = app.ok(&["new", "pricing-card"]);
    assert!(brief.contains("A draft of the contract is in `design/contracts/pricing-card.yaml`. `src/lib/trueline.ts` is new too, with the `cn`"), "{brief}");
    assert!(brief.contains("Import `cn` from `../../lib/trueline`. It needs packages that are not here yet: `npm install clsx tailwind-merge`."), "{brief}");
    let helper = app.read("src/lib/trueline.ts");
    assert!(helper.contains("export function cn(") && app.json("design/lock.json")["generated"]["src/lib/trueline.ts"].is_string());
    assert_eq!(app.run(&["sync", "--check"]).0, 0);
    for part in ["design/contracts/pricing-card.yaml", "**card**", "`color.action.primary.bg` `bg-primary`: The one main action on a screen."] {
        assert!(brief.contains(part), "{part} is not in the brief");
    }
    // A contract that still has the words of the draft tells nobody when to use the component.
    let (code, found) = app.run(&["check"]);
    assert!(code == 1 && found.contains("contract-invalid") && found.contains("This is still the draft. Say what the component is for"), "{found}");
    let one: Value = serde_json::from_str(&app.ok(&["contracts", "pricing-card", "--json"])).unwrap();
    assert_eq!(one["name"], "pricing-card");
    // One that can be added can be read first.
    let other = app.ok(&["contracts", "button"]);
    assert!(other.contains("`trueline add button` adds it") && !app.has("design/contracts/button.yaml"), "{other}");
    assert!(app.run(&["contracts", "buttn"]).1.contains("Did you mean `button`?"));
    app.write("design/contracts/pricing-card.yaml", &app.read("design/contracts/pricing-card.yaml").replace("What it is for", "A price"));
    app.write("src/lib/trueline.ts", "export const cn = (...all: string[]) => all.join(\" \");\n");
    let summary = app.read("design/contracts/pricing-card.yaml");
    app.write("design/contracts/pricing-card.yaml", &summary.replace(summary.lines().find(|l| l.starts_with("summary:")).unwrap(), "summary: A price and what it buys. For one number, use a badge."));
    assert!(!app.run(&["check"]).1.contains("This is still the draft"));
    let brief = app.ok(&["new", "pricing-card"]);
    assert!(app.read("design/contracts/pricing-card.yaml").contains("A price"), "a contract is never written over");
    assert!(!brief.contains("is new too") && app.read("src/lib/trueline.ts").contains("all.join"), "and neither is a file with that name");
    app.write("src/lib/trueline.ts", &helper);
    // One that is there already gets a contract that describes it.
    app.write("src/components/ui/badge.tsx", "export const Badge = () => <span className=\"bg-muted\">New</span>;\n");
    let brief = app.ok(&["new", "badge"]);
    assert!(brief.contains("\n1. Read `src/components/ui/badge.tsx`.") && !brief.contains("ready-made") && !brief.contains("Write `src"), "{brief}");
    // Also when the file is named after the component.
    app.write("src/components/ui/PriceTag.tsx", "export const PriceTag = () => <span className=\"bg-muted\">9</span>;\n");
    assert!(app.run(&["new", "PriceTag"]).1.contains("Use small letters, digits and dashes, such as `price-tag`"));
    // A story and a test only show it.
    for other in ["PriceTag.stories.tsx", "PriceTag.a11y.test.tsx"] {
        app.write(&format!("src/components/ui/{other}"), "export const Story = () => <PriceTag />;\n");
    }
    assert!(app.ok(&["new", "price-tag"]).contains("\n1. Read `src/components/ui/PriceTag.tsx`."));
    // Whoever follows the advice to add one finds no draft in the way. A contract that somebody completed stays.
    let own = |name: &str| app.read(&format!("design/contracts/{name}.yaml")).contains("What it is for, in one sentence");
    for (name, change, want) in [("pagination", "", (0, false)), ("tabs", "Shows one of several parts.", (1, true))] {
        assert!(app.ok(&["new", name]).contains(&format!("There is a ready-made {name}. `trueline add {name}` copies it into the project.")));
        let file = format!("design/contracts/{name}.yaml");
        app.write(&file, &app.read(&file).replacen("  avoid:", &format!("      - {change}\n  avoid:"), usize::from(!change.is_empty())));
        assert_eq!((app.run(&["add", name]).0, own(name)), want, "{name}");
    }
}

#[test]
fn every_format_can_be_exported() {
    let app = App::new("empty", "export");
    app.ok(&["init"]);
    let list = app.ok(&["export", "--list"]);
    for format in list.lines().filter_map(|l| l.split_whitespace().next()) {
        // The second time it writes over its own files.
        for _ in 0..2 {
            app.ok(&["export", format, "--out", &format!("out/{format}")]);
        }
        assert!(fs::read_dir(app.0.join("out").join(format)).unwrap().count() > 0, "{format} wrote nothing");
    }
    assert!(app.run(&["export", "tailwindd"]).1.contains("Did you mean `tailwind`?"));
}

/// The folder of another app can have a file with that name already.
#[test]
fn an_export_leaves_files_of_somebody_else() {
    let app = App::new("empty", "export-theirs");
    app.ok(&["init"]);
    for (format, file, text) in [("tailwind", "out/trueline.ts", "export const mine = 1;\n"), ("json", "out/tokens.json", "{ \"mine\": 1 }\n")] {
        app.write(file, text);
        let (code, said) = app.run(&["export", format, "--out", "./out"]);
        let want = format!("{file} exists already, and Trueline writes a file with that name. Rename yours and try again. Nothing was written");
        assert!(code == 2 && said.contains(&want), "{said}");
        // Also not the other file of this format.
        assert_eq!((app.read(file).as_str(), app.has("out/trueline.css")), (text, false));
        // There is nothing in this one.
        app.write(file, "\n");
        app.ok(&["export", format, "--out", "out"]);
        assert!(app.read(file).len() > text.len());
        fs::remove_dir_all(app.0.join("out")).unwrap();
    }
}
