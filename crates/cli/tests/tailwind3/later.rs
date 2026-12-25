//! The other commands after `init`.

use super::{App, CONFIG, CSS, PRESET, SEMANTIC, themed};
use serde_json::{Value, json};
use std::fs;
use trueline_tokens::css::declarations;

#[test]
fn sync_writes_its_own_part_of_the_stylesheet_only() {
    let app = App::new("sync");
    app.ok(&["init"]);
    let (css, preset) = (app.read(CSS), app.read(PRESET));
    let more = css.replace("@layer base {\n  * {", "/* Ours. */\n@layer base {\n  * {") + ".mine { color: hsl(var(--primary)) }\n";
    app.write(CSS, &more);
    app.ok(&["sync", "--check"]);

    // A new value goes to the stylesheet, a new name to the preset too.
    let mut tokens: Value = serde_json::from_str(&app.read(SEMANTIC)).unwrap();
    tokens["color"]["action"]["primary"]["bg"]["$value"] = json!({ "colorSpace": "hsl", "components": [262, 83, 58] });
    tokens["custom"]["radius-sheet"] = json!({ "$type": "dimension", "$value": { "value": 20, "unit": "px" } });
    app.write(SEMANTIC, &tokens.to_string());
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("src/index.css is out of date") && said.contains("trueline.preset.cjs is out of date"), "{said}");
    app.ok(&["sync"]);
    let want = more.replace("--primary: 24.6 95% 53.1%", "--primary: 262 83% 58%").replace("    --radius-sm:", "    --radius-sheet: 20px;\n    --radius-sm:");
    assert_eq!(app.read(CSS), want);
    assert_eq!(app.class("borderRadius", "sheet").as_deref(), Some("var(--radius-sheet)"));

    app.edit(CSS, "    --radius-sheet: 20px;", "    --radius-sheet: 30px;");
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("src/index.css was edited by hand"), "{said}");
    assert!(app.findings().contains(&"generated-edited src/index.css".to_string()), "{:?}", app.findings());
    app.ok(&["sync"]);
    assert_eq!(app.read(CSS), want);
    assert_ne!(app.read(PRESET), preset);

    let torn = want.replace("/* trueline:end */", "");
    app.write(CSS, &torn);
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("src/index.css has no `/* trueline:end */` behind the part that Trueline wrote"), "{said}");
    assert!(app.run(&["check"]).1.contains("This file has no `/* trueline:end */` behind the part that Trueline wrote. Put that line back, and run `trueline sync`."));
    assert_eq!(app.read(CSS), torn);
}

#[test]
fn a_stylesheet_that_moved_is_not_made_again() {
    let app = App::new("moved");
    app.ok(&["init"]);
    let css = app.read(CSS);
    fs::rename(app.0.join(CSS), app.0.join("src/app.css")).unwrap();
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("src/index.css is not there any more") && said.contains("Nothing was written"), "{said}");
    assert!(!app.0.join(CSS).exists());
    app.edit("design/trueline.json", CSS, "src/app.css");
    app.ok(&["sync"]);
    assert!(app.read("src/app.css") == css && !app.0.join(CSS).exists());
    app.ok(&["check"]);
}

#[test]
fn the_page_keeps_its_font_when_the_config_has_none_for_it() {
    // For a theme without `sans` and `mono`, the base rules of Tailwind write these lists out themselves. They would take
    // a token of that name instead, so the tokens have another one. New components look like the page all the same.
    let sans = "ui-sans-serif, system-ui, sans-serif, \"Apple Color Emoji\", \"Segoe UI Emoji\", \"Segoe UI Symbol\", \"Noto Color Emoji\"";
    let mono = "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, \"Liberation Mono\", \"Courier New\", monospace";
    let config = themed("    fontFamily: { brand: [\"Lora\", \"serif\"] },\n");
    for (i, classes) in ["font-brand", "font-brand font-sans font-mono"].into_iter().enumerate() {
        let app = App::with(&format!("page-font-{i}"), CONFIG, &config, classes);
        app.write(CSS, "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n");
        app.ok(&["init"]);
        let css = app.read(CSS);
        for line in [format!("--font-ui-sans: {sans};"), format!("--font-ui-mono: {mono};"), "--font-body: var(--font-ui-sans);".into()] {
            assert!(css.contains(&line), "{line} is not in {css}");
        }
        assert_eq!([app.class("fontFamily", "sans"), app.class("fontFamily", "mono")], [None, None]);
        assert_eq!(app.class("fontFamily", "ui-sans").as_deref(), Some("var(--font-ui-sans)"));
        app.ok(&["sync", "--check"]);
    }
}

#[test]
fn a_font_with_those_of_tailwind_behind_it_follows_its_token() {
    let app = App::new("font");
    app.ok(&["init"]);
    app.edit(SEMANTIC, "\"Inter\"", "\"Georgia\"");
    app.ok(&["sync"]);
    assert!(app.read(CSS).contains("    --font-sans: Georgia, ui-sans-serif, system-ui, "), "{}", app.read(CSS));

    // Code sets this variable on the page, so the class reads it there until the token says something else.
    let app = App::new("font-of-the-page");
    app.edit(CONFIG, "\"Inter\"", "\"var(--font-sans)\"");
    app.ok(&["init"]);
    let class = || app.class("fontFamily", "sans").unwrap();
    assert!(class().starts_with("var(--font-sans), ui-sans-serif, ") && !app.read(CSS).contains("--font-sans:"), "{}", class());
    app.edit(SEMANTIC, "\"var(--font-sans)\"", "\"Georgia\"");
    app.ok(&["sync"]);
    assert!(class() == "var(--font-sans)" && app.read(CSS).contains("    --font-sans: Georgia, ui-sans-serif, "), "{}", class());

    // Only the app knows what is behind this one, so its class stays in the config.
    let app = App::new("font-made");
    app.edit(CONFIG, "...fontFamily.sans", "...fallback");
    app.ok(&["init"]);
    assert!(app.read(CONFIG).contains("fontFamily: { sans: [\"Inter\", ...fallback] },"));
}

#[test]
fn restyle_changes_the_values_and_keeps_the_names() {
    let app = App::new("restyle");
    app.ok(&["init"]);
    let config = app.read(CONFIG);
    app.ok(&["restyle", "gazette"]);
    let css = app.read(CSS);
    let primary: Vec<String> = declarations(&css).into_iter().filter(|d| d.name == "--primary").map(|d| d.value).collect();
    let is_number = |v: &String| v.starts_with(|c: char| c.is_ascii_digit()) && !v.starts_with("24.6 ");
    assert!(!primary.is_empty() && primary.iter().all(is_number), "{primary:?}");
    assert_eq!(app.class("colors", "primary.DEFAULT").as_deref(), Some("hsl(var(--primary))"));
    assert_eq!(app.class("colors", "brand.500").as_deref(), Some("hsl(var(--color-brand-500) / <alpha-value>)"));
    assert_eq!(app.read(CONFIG), config);
    app.ok(&["sync", "--check"]);
}

#[test]
fn check_knows_the_names_in_the_config_and_the_preset() {
    let app = App::new("check");
    app.ok(&["init"]);
    assert_eq!(app.findings(), ["font-missing Inter", "text-size text-sm"]);
    app.write(
        "src/total.tsx",
        "export const Total = () => <p className=\"max-w-text bg-[hsl(var(--primary))] border-[var(--foreground)] ring-[hsl(var(--nope))] w-[41px]\">1</p>;\n",
    );
    let new = ["token-syntax bg-[hsl(var(--primary))]", "token-syntax border-[var(--foreground)]", "unknown-token --nope", "raw-size w-[41px]"];
    let found = app.findings();
    assert!(new.iter().all(|want| found.iter().any(|f| f == want)) && found.len() == 6, "{found:?}");
    // The first one looks the same. The other shows nothing today.
    app.run(&["check", "--fix"]);
    assert!(app.read("src/total.tsx").contains("max-w-text bg-primary border-[var(--foreground)]"), "{}", app.read("src/total.tsx"));

    // Tailwind says nothing about these. The first three work, and the others make no CSS.
    app.write("src/total.tsx", "export const Total = () => <p className=\"bg-primary/90 shadow-sm p-4 bg-primry shadow-xs p-13 aria-invalid:p-4 border-(--border)\">1</p>;\n");
    let found = app.findings();
    let dead: Vec<_> = found.iter().filter_map(|f| f.strip_prefix("unknown-token ")).collect();
    assert_eq!(dead, ["bg-primry", "shadow-xs", "p-13", "aria-invalid:p-4", "border-(--border)"]);

    // With a plugin that can have names of its own, only what came with Tailwind 4 is certain.
    let unchecked = || serde_json::from_str::<Value>(&app.run(&["check", "--json"]).1).unwrap()["apps"][0]["unchecked"].clone();
    assert_eq!(unchecked(), Value::Null);
    app.edit(CONFIG, "plugins: [", "plugins: [require(\"daisyui\"), ");
    assert_eq!(unchecked(), "Not every class name was looked up, because `daisyui` in tailwind.config can add names.");
    let found = app.findings();
    assert_eq!(found.iter().filter_map(|f| f.strip_prefix("unknown-token ")).collect::<Vec<_>>(), ["border-(--border)"]);
}

#[test]
fn what_needs_tailwind_4_says_so() {
    let app = App::new("add");
    app.ok(&["init"]);
    let files = app.files();
    for args in [&["add", "button"][..], &["add", "--list"], &["new", "price-tag"], &["check", "--render"]] {
        let (code, said) = app.run(args);
        assert_eq!((code, said.trim()), (2, "trueline: this app uses Tailwind 3, and the components need Tailwind 4. Tokens and checks work here"), "{args:?}");
    }
    assert!(app.files() == files);
    for file in ["AGENTS.md", "DESIGN.md", ".claude/skills/trueline/SKILL.md"] {
        let text = app.read(file);
        assert!(!["trueline add", "trueline new", "--render", "pointer-coarse:"].iter().any(|w| text.contains(w)), "{file}");
    }
    assert!(app.read("AGENTS.md").contains("a colour is `hsl(var(--primary))`"));
}

#[test]
fn the_class_helper_follows_the_version_of_tailwind_merge() {
    let app = App::new("merge");
    assert!(app.read("package.json").contains("\"tailwind-merge\": \"^2.6.0\""));
    app.ok(&["init"]);
    let helper = app.read("src/lib/trueline.ts");
    assert!(helper.contains("extendTailwindMerge<string, string>({") && helper.contains("borderRadius: ["), "{helper}");
    // Someone updates the package. The types of the old helper do not fit it.
    app.edit("package.json", "^2.6.0", "^3.4.0");
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("src/lib/trueline.ts is out of date"), "{said}");
    // The check says the same as `sync --check`, before and after.
    let stale = "generated-stale src/lib/trueline.ts".to_string();
    assert!(app.findings().contains(&stale));
    app.ok(&["sync"]);
    let helper = app.read("src/lib/trueline.ts");
    assert!(helper.contains("extendTailwindMerge({") && helper.contains("radius: [") && !helper.contains("borderRadius"), "{helper}");
    assert!(!app.findings().contains(&stale));
    // Only the package that is installed says the version here.
    app.edit("package.json", "\"^3.4.0\"", "\"catalog:\"");
    app.write("node_modules/tailwind-merge/package.json", "{ \"version\": \"3.4.0\" }");
    app.ok(&["sync", "--check"]);
    assert!(!app.findings().contains(&stale));

    let old = App::new("merge-1");
    old.edit("package.json", "^2.6.0", "^1.14.0");
    let said = old.ok(&["init"]);
    assert!(said.contains("This app has tailwind-merge 1") && said.contains("npm install tailwind-merge@2"), "{said}");
    assert!(!old.has("src/lib/trueline.ts") && old.read("src/lib/utils.ts").contains("twMerge"));
    old.ok(&["sync", "--check"]);
}
