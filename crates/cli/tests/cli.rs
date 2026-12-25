//! Runs the real program on a copy of `fixtures/shop`.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct App(PathBuf);

impl App {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("trueline-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/shop"), &dir);
        Self(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_trueline")).args(args).current_dir(&self.0).output().unwrap()
    }

    fn code(&self, args: &[&str]) -> i32 {
        self.run(args).status.code().unwrap()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.run(&["check", "--json"]).stdout).unwrap()
    }

    fn edit(&self, from: &str, to: &str) {
        let file = self.0.join("src/components/cart.tsx");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(from), "{from} is not in the fixture");
        fs::write(file, text.replace(from, to)).unwrap();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &target) } else { fs::copy(e.path(), target).map(|_| ()).unwrap() }
    }
}

#[test]
fn finds_problems_and_writes_nothing() {
    let app = App::new("read");
    assert_eq!(app.code(&["check"]), 1);
    let out = app.json();
    let mut rules: Vec<&str> = out["apps"][0]["findings"].as_array().unwrap().iter()
        .filter(|f| f["level"] == "block").map(|f| f["rule"].as_str().unwrap()).collect();
    rules.sort_unstable();
    assert_eq!(rules, ["contrast-text", "control-name", "palette-class", "raw-size"]);
    let contrast = out["apps"][0]["findings"].as_array().unwrap().iter().find(|f| f["rule"] == "contrast-text").unwrap();
    assert_eq!((&contrast["file"], &contrast["line"]), (&"src/styles.css".into(), &16.into()));
    assert_eq!(contrast["fix"]["by"], "person");
    assert!(contrast["fix"]["options"].as_array().unwrap().len() >= 2);
    assert!(!app.0.join("design").exists());
}

#[test]
fn only_blocks_on_modes_people_see() {
    let app = App::new("modes");
    let contrast = |a: &App| -> Vec<(String, String)> {
        a.json()["apps"][0]["findings"].as_array().unwrap().iter().filter(|f| f["rule"] == "contrast-text")
            .map(|f| (f["found"].as_str().unwrap().rsplit(' ').next().unwrap().to_string(), f["level"].as_str().unwrap().to_string()))
            .collect()
    };
    let light = |level: &str| ("(light)".to_string(), level.to_string());
    let dark = |level: &str| ("(dark)".to_string(), level.to_string());
    // Make dark mode fail as well.
    let css = app.0.join("src/styles.css");
    let text = fs::read_to_string(&css).unwrap();
    let at = text.rfind("--primary-foreground: oklch(0.145 0 0)").unwrap();
    fs::write(&css, format!("{}{}", &text[..at], text[at..].replacen("oklch(0.145 0 0)", "#fff", 1))).unwrap();
    assert_eq!(contrast(&app), [light("block"), dark("block")]);
    // Nothing turns dark mode on.
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    assert_eq!(contrast(&app), [light("block"), dark("warn")]);
    // Dark mode is always on.
    let layout = |class: &str| format!("export const Layout = () => <html lang=\"en\"><body className={class}>x</body></html>;");
    fs::write(app.0.join("src/layout.tsx"), layout("{cn('min-h-screen dark')}")).unwrap();
    assert_eq!(contrast(&app), [light("warn"), dark("block")]);
    // A class that only looks like it.
    fs::write(app.0.join("src/layout.tsx"), layout("\"dark:flex darker\"")).unwrap();
    assert_eq!(contrast(&app), [light("block"), dark("warn")]);
    // It follows the system.
    fs::write(&css, fs::read_to_string(&css).unwrap().replace("@custom-variant dark (&:is(.dark *));", "")).unwrap();
    assert_eq!(contrast(&app), [light("block"), dark("block")]);
    // A page that starts dark and gets its light colours from the system, whatever `dark:` means in it.
    let own = "@import \"tailwindcss\";\n@custom-variant dark (&:is(.dark *));\n:root { --background: #0a0a0a; --foreground: #fafafa; }\n\
@media (prefers-color-scheme: light) { :root { --background: #fff; --foreground: #ccc; } }\n";
    fs::write(&css, own).unwrap();
    assert_eq!(contrast(&app), [light("block")]);
}

/// Tailwind 4 has a variable for each of its colours, and a theme can point at those.
#[test]
fn a_colour_of_tailwind_is_measured() {
    let app = App::new("palette");
    let css = app.0.join("src/styles.css");
    let text = fs::read_to_string(&css).unwrap();
    let measured = |background: &str, color: &str, theme: &str| {
        let own = text.replace("hsl(24.6 95% 53.1%)", background).replace("hsl(60 9.1% 97.8%)", color);
        fs::write(&css, own.replace("@theme inline {", &format!("@theme {{ {theme} }}\n@theme inline {{"))).unwrap();
        let report = app.json()["apps"][0].take();
        let contrast = report["findings"].as_array().unwrap().iter().find(|f| f["rule"] == "contrast-text").map(|f| f["message"].as_str().unwrap().to_string());
        (contrast, report["themePairs"].as_u64().unwrap())
    };
    let written = measured("oklch(0.648 0.2 131.684)", "oklch(0.986 0.031 120.757)", "");
    assert_eq!(written.0.as_deref(), Some("Contrast is 2.95:1 and needs 4.5:1."));
    let named = |theme: &str| measured("var(--color-lime-600)", "var(--color-lime-50)", theme);
    assert_eq!(named(""), written);
    assert_eq!(named("--color-lime-600: #000;"), measured("#000", "var(--color-lime-50)", ""), "the app has its own");
    for gone in ["--color-*: initial;", "--color-lime-600: initial;"] {
        assert!(named(gone).1 < written.1, "{gone}");
    }
}

#[test]
fn migration_from_start_to_finish() {
    let app = App::new("migrate");
    assert_eq!(app.code(&["check", "--write-baseline"]), 0);
    let phase = |a: &App| a.json()["apps"][0]["phase"].as_str().unwrap().to_string();
    assert_eq!(phase(&app), "migrating");
    // Old violations no longer block, but accessibility ones are still shown.
    let text = String::from_utf8(app.run(&["check"]).stdout).unwrap();
    assert!(text.contains("0 blocking") && text.contains("4 known from before"), "{text}");
    assert!(text.contains("control-name") && text.contains("WCAG 4.1.2 A"), "{text}");
    // Something new blocks.
    app.edit("w-[37px]", "w-[37px] h-[41px]");
    assert_eq!(app.code(&["check"]), 1);
    // The baseline cannot be used to hide it.
    assert_eq!(app.code(&["check", "--write-baseline"]), 1);
    assert_eq!(app.code(&["check"]), 1);
    // Fixing things shrinks it, and a fixed violation cannot return.
    app.edit("w-[37px] h-[41px]", "w-9");
    assert_eq!(app.code(&["check", "--write-baseline"]), 0);
    app.edit("w-9", "w-[37px]");
    assert_eq!(app.code(&["check"]), 1);
    app.edit("w-[37px]", "w-9");
    // Fix the rest and the migration is over.
    app.edit("text-emerald-600", "text-foreground");
    app.edit("<button type=\"button\">", "<button type=\"button\" aria-label=\"Remove\">");
    let css = app.0.join("src/styles.css");
    fs::write(&css, fs::read_to_string(&css).unwrap().replace("hsl(60 9.1% 97.8%)", "oklch(0.205 0 0)")).unwrap();
    assert_eq!(app.code(&["check", "--write-baseline"]), 0);
    assert_eq!(phase(&app), "enforced");
}

#[test]
fn imported_tokens_are_valid_and_are_not_overwritten() {
    let app = App::new("import");
    assert_eq!(app.code(&["import", ".", "--out", "design"]), 0);
    let out = app.run(&["tokens", "design/tokens.resolver.json"]);
    let text = String::from_utf8(out.stdout).unwrap();
    // The theme has one real contrast failure, in light mode only.
    assert_eq!(out.status.code(), Some(1));
    assert!(text.contains("light: 5 tokens, 2 pairs measured, 1 failing"), "{text}");
    assert!(text.contains("dark: 5 tokens, 2 pairs measured, 0 failing"), "{text}");
    assert_eq!(app.code(&["import", ".", "--out", "design"]), 2);
}

#[test]
fn mistakes_give_exit_code_2() {
    let app = App::new("errors");
    assert_eq!(app.code(&["check", "nowhere"]), 2);
    assert_eq!(app.code(&["check", "--write-baseline", "--rule", "raw-size"]), 2);
    fs::create_dir(app.0.join("design")).unwrap();
    fs::write(app.0.join("design/baseline.json"), "{ broken").unwrap();
    assert_eq!(app.code(&["check"]), 2);
}

/// Biome wants the names of an import in this order. In another one, `trueline add` would turn the lint job of a project red.
#[test]
fn imported_names_are_in_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/react-tailwind");
    let order = |name: &str| name.trim_start_matches("type ").chars().map(|c| (c.to_ascii_lowercase(), c.is_lowercase())).collect::<Vec<_>>();
    for folder in ["components", "examples", "blocks"] {
        for file in fs::read_dir(root.join(folder)).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "tsx" || e == "ts")) {
            let text = format!("\n{}", fs::read_to_string(&file).unwrap());
            for import in text.split("\nimport ").skip(1).filter_map(|rest| rest.split_once(" from \"")).map(|(names, _)| names) {
                let Some((_, names)) = import.split_once('{') else { continue };
                let names: Vec<&str> = names.trim_end_matches('}').split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
                assert!(names.is_sorted_by_key(|n| order(n)), "{}: {names:?}", file.display());
            }
        }
    }
}
