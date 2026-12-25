//! Values and contrast, in every theme that people see.

use super::{App, CSS, DARK, SEMANTIC, copy, fixture};
use serde_json::{Value, json};
use std::fs;

#[test]
fn raw_values_and_invented_names() {
    let app = App::new("names");
    app.edit("src/orders.tsx", "gap-stack-md p-gutter", "gap-stack-mdd p-gutter bg-primry text-brand-600 rounded-(--primitive-x) bg-(--primitive-brand-600)");
    let line = app.line("src/orders.tsx", "bg-primry");
    let at = |rule: &str, found: &str| format!("{rule}! src/orders.tsx:{line} {found}");
    assert_eq!(app.findings(&[]), [
        at("unknown-token", "gap-stack-mdd"), at("unknown-token", "bg-primry"), at("private-token", "text-brand-600"),
        at("unknown-token", "--primitive-x"), at("private-token", "--primitive-brand-600"),
    ]);
    let findings = app.json(&[])["findings"].take();
    assert_eq!(findings[0]["fix"]["replace"], "gap-stack-md");
    assert_eq!(findings[1]["fix"]["replace"], "bg-primary");
}

#[test]
fn contrast_comes_from_the_tokens() {
    let app = App::new("contrast");
    // Only wrong in dark mode, and set in the file for dark mode.
    app.edit(DARK, "\"$value\": \"{primitive.neutral.300}\"", "\"$value\": \"{primitive.neutral.600}\"");
    app.sync();
    let line = app.line(DARK, "\"muted\"");
    let got = app.findings(&[]);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with(&format!("contrast-text! {DARK}:{line} color.text.muted on color.surface.")) && got[0].contains("(dark"), "{got:?}");
    assert_eq!(app.json(&[])["findings"][0]["fix"]["by"], "person");
    // Nobody sees dark mode, so it only warns.
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    let got = app.findings(&[]);
    assert!(got.len() == 1 && got[0].starts_with("contrast-text design/"), "{got:?}");
    assert_eq!(app.run(&[]).status.code(), Some(0));
}

/// A theme that nobody sees only warns. What shows it is not the same where a page starts light and where it starts dark.
#[test]
fn what_turns_the_other_theme_on() {
    let light = ":root { --page: #ffffff; --ink: #333333; }\n.dark { --page: #000000; }\n";
    let dark = ":root { --page: #000000; --ink: #cccccc; }\n.light { --page: #ffffff; }\n";
    for (name, theme, more, code, is_seen) in [
        ("light", light, "", "", false),
        ("light-system", light, "@media (prefers-color-scheme: dark) { :root { --page: #000000; } }", "", true),
        ("light-other", light, "@media (prefers-color-scheme: light) { :root { --shade: #0001; } }", "", false),
        ("light-switch", light, "", "document.documentElement.classList.toggle('dark')", true),
        ("light-badge", light, "", "document.body.classList.add('is-locked', tone === \"light\")", false),
        // The wrapper that shadcn adds, and a page that gets its class or its attribute from the code.
        ("light-package", light, "", "import { ThemeProvider as NextThemesProvider } from \"next-themes\";\nexport const show = (props: object) => <NextThemesProvider {...props} />;", true),
        ("light-class", light, "", "return <html className={tone === \"dark\" ? \"dark\" : \"\"} />", true),
        ("light-named", light, "", "return <body className={`wide ${theme}`} />", true),
        ("light-data", light, "", "return <html data-theme={tone} />", true),
        ("light-lang", light, "", "return <html lang={tone} className={tone ? \"wide\" : \"\"} />", false),
        ("dark", dark, "", "", false),
        ("dark-system", dark, "@media (prefers-color-scheme: light) { :root { --page: #ffffff; } }", "", true),
        ("dark-switch", dark, "", "document.documentElement.classList.toggle(\"light\")", true),
        ("dark-data", dark, "", "document.documentElement.dataset.mode = `light`", true),
        ("dark-other", dark, "", "document.body.classList.toggle('highlight')", false),
    ] {
        let app = App(std::env::temp_dir().join(format!("trueline-check-shows-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&app.0);
        app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
        let own = "@import \"tailwindcss\";\n@custom-variant dark (&:is(.dark *));\n@theme inline { --color-page: var(--page); --color-ink: var(--ink); }\n";
        app.write("src/index.css", &format!("{own}{theme}{more}\n"));
        app.write("src/page.tsx", "export const Page = () => <main className=\"bg-page text-ink\">Shop</main>;\n");
        let whole = if code.starts_with("import") { code.to_string() } else { format!("export const show = (tone: string) => {{ {code} }};\n") };
        app.write("src/show.tsx", &whole);
        let got = app.findings(&[]);
        assert!(got.len() == 1 && got[0].starts_with(if is_seen { "contrast-text! src/page.tsx" } else { "contrast-text src/page.tsx" }), "{name}: {got:?}");
    }
}

/// A brand is a setting on top of light and dark. It can be on any part of a page, and nobody sees its dark look in an app
/// that turns on no dark mode.
#[test]
fn a_brand_counts_where_people_see_it() {
    let app = App::new("brand");
    let brand = |step: &str| {
        app.brand(json!({ "text": { "muted": { "$value": format!("{{primitive.neutral.{step}}}") } } }));
        app.findings(&[])
    };
    for is_seen in [true, false] {
        if !is_seen {
            fs::remove_file(app.0.join("src/theme.ts")).unwrap();
        }
        // Too dark on a dark page, and too light on a light one.
        let got = brand("600");
        let blocks = if is_seen { "!" } else { "" };
        assert!(got.len() == 1 && got[0].starts_with(&format!("contrast-text{blocks} ")) && got[0].ends_with(" (dark, festival brand)"), "{got:#?}");
        let got = brand("400");
        assert!(got.len() == 1 && got[0].starts_with("contrast-text! ") && got[0].ends_with(" (light, festival brand)"), "{got:#?}");
    }
    // A brand can point at a colour in the other way that token files have for it.
    app.brand(json!({ "text": { "muted": { "$ref": "#/primitive/neutral/400" } } }));
    let got = app.findings(&[]);
    assert!(got.len() == 1 && got[0].ends_with(" (light, festival brand)"), "{got:#?}");
    // One that a class turns on is a setting too. Nobody sees its light look on a page that is always dark.
    app.edit("design/tokens.resolver.json", "\"brand\": {", "\"brand\": { \"$extensions\": { \"dev.strictnull.trueline\": { \"selectors\": { \"festival\": \".festival\" } } },");
    app.sync();
    app.write("src/note.tsx", "export const Note = () => <p className=\"bg-accent text-muted-foreground\">A note</p>;\n");
    app.edit("index.html", "<html lang=\"en\">", "<html lang=\"en\" class=\"dark\">");
    let got = app.findings(&["--rule", "contrast-text"]);
    assert!(app.read(CSS).contains(".festival {") && got.len() == 2 && got.iter().all(|f| f.starts_with("contrast-text ")), "{got:#?}");
}

/// An app without Trueline that starts dark. Its light look with a brand or with more contrast counts like any other.
#[test]
fn a_brand_in_an_app_that_starts_dark() {
    let (dark, light) = ("--background: #000000; --foreground: #eeeeee; --muted: #222222; --primary: #dddddd;", "--background: #ffffff; --foreground: #333333; --muted: #f5f5f5; --primary: #333333;");
    let names = ["background", "foreground", "muted", "primary"].map(|n| format!("--color-{n}: var(--{n});")).concat();
    for (i, start) in [format!(":root {{ {light} }}\n.dark {{ {dark} }}"), format!(":root, .dark {{ {dark} }}\n.light {{ {light} }}"), format!(":root {{ {dark} }}\n.light {{ {light} }}")].iter().enumerate() {
        for (block, mode) in [("[data-brand=\"festival\"]", "brand-festival"), ("[data-contrast=\"more\"]", "contrast-more")] {
            let app = App(std::env::temp_dir().join(format!("trueline-check-start-{i}-{mode}-{}", std::process::id())));
            let _ = fs::remove_dir_all(&app.0);
            app.write("package.json", "{ \"name\": \"shop\", \"dependencies\": { \"react\": \"^19.0.0\", \"tailwindcss\": \"^4.1.0\" } }");
            app.write("src/toggle.ts", "export const toggle = () => document.documentElement.classList.toggle(\"light\");\n");
            app.write("src/card.tsx", "export const Card = () => <p className=\"bg-muted text-primary\">Hello</p>;\n");
            let found = |name: &str| {
                let own = format!("@import \"tailwindcss\";\n@custom-variant dark (&:is(.dark *));\n{start}\n{block} {{ --{name}: #bbbbbb; }}\n@theme inline {{ {names} }}\n");
                app.write("src/index.css", &own);
                let report = app.json(&["--rule", "contrast-text"]);
                let all = report["findings"].as_array().unwrap().iter().map(|f| format!("{} {} {}", f["level"], f["found"], f["message"])).collect::<Vec<_>>();
                assert_eq!(all.len(), 1, "{own}{all:#?}");
                all[0].clone()
            };
            // A pair that the names of the theme say, and one that only a class says.
            assert!(found("foreground").starts_with(&format!("\"block\" \"--foreground on --background ({mode})\"")), "{i} {mode}");
            let got = found("primary");
            assert!(got.starts_with("\"block\" \"text-primary on bg-muted\"") && got.contains(&format!("in {mode} mode")), "{i} {mode}: {got}");
        }
    }
}

/// On a page that is always dark nobody sees a brand in light. The finding about the tokens and the one about the classes say
/// the same.
#[test]
fn a_page_that_is_always_dark() {
    let app = App::new("always-dark");
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    app.edit("index.html", "<html lang=\"en\">", "<html lang=\"en\" class=\"dark\">");
    app.brand(json!({ "text": { "muted": { "$value": "{primitive.neutral.400}" } } }));
    let found = |inner: &str| -> Vec<(String, String)> {
        app.write("src/note.tsx", &format!("export const Note = () => {inner};\n"));
        let all = app.json(&["--rule", "contrast-text"])["findings"].take();
        all.as_array().unwrap().iter().map(|f| (f["level"].as_str().unwrap().into(), f["message"].as_str().unwrap().into())).collect()
    };
    let note = "<p className=\"bg-accent text-muted-foreground\">A note</p>";
    let got = found(note);
    let hint = "Nothing in this app turns on light mode, so this is only a warning.";
    assert!(got.len() == 2 && got.iter().all(|(level, said)| level == "warn" && said.ends_with(hint)), "{got:#?}");
    // A part of it can still be light.
    let got = found(&format!("<section className=\"light bg-background text-foreground\">{note}</section>"));
    assert!(got.len() == 2 && got.iter().all(|(level, said)| level == "block" && !said.contains("only a warning")), "{got:#?}");
}

/// A pair of classes is one finding, whatever the number of modes that it fails in.
#[test]
fn a_pair_of_classes_is_named_where_people_see_it() {
    let app = App::new("seen-first");
    fs::remove_file(app.0.join("src/theme.ts")).unwrap();
    // Too faint on a dark page, which nobody sees, and with the brand on a light one.
    app.brand(json!({ "action": { "primary": { "bg": { "$value": "{primitive.brand.500}" } } } }));
    app.write("src/note.tsx", "export const Note = () => <p className=\"bg-muted text-primary\">A note</p>;\n");
    let all = app.json(&["--rule", "contrast-text"])["findings"].take();
    let all: Vec<&Value> = all.as_array().unwrap().iter().filter(|f| f["file"] == "src/note.tsx").collect();
    assert!(all.len() == 1 && all[0]["level"] == "block" && all[0]["message"].as_str().unwrap().contains("in brand-festival mode"), "{all:#?}");
}

/// Whether people have to see the edge of a field is for a person to say, whatever is next to the edge.
#[test]
fn the_edge_of_a_field_only_warns() {
    let app = App::new("edge");
    for field in ["neutral.0", "neutral.300"] {
        app.set(&[("surface/field", field), ("border/control", "neutral.400")]);
        let all = app.json(&["--rule", "contrast-ui"])["findings"].take();
        let edges: Vec<&Value> = all.as_array().unwrap().iter().filter(|f| f["found"].as_str().unwrap().starts_with("color.border.control on ")).collect();
        let is_question = |f: &&Value| f["level"] == "warn" && f["message"].as_str().unwrap().contains("Only required when the border is all that shows where the field is.");
        assert!(!edges.is_empty() && edges.iter().all(is_question), "{field}: {all:#?}");
        // On its own surface it is the worst when that is darker than the page.
        assert_eq!(edges.iter().any(|f| f["found"].as_str().unwrap().contains("color.surface.field")), field == "neutral.300", "{field}: {edges:#?}");
    }
}

#[test]
fn two_themes_are_never_on_at_once() {
    let app = App::new("party");
    let party = json!({ "color": { "$type": "color", "text": { "muted": { "$value": "{primitive.neutral.500}" } } } });
    app.write("design/tokens/modes/party.json", &party.to_string());
    app.edit("design/tokens.resolver.json", "\"dark\": [", "\"party\": [{ \"$ref\": \"tokens/modes/party.json\" }],\n        \"dark\": [");
    app.sync();
    let modes = app.json(&[])["modes"].take();
    let modes: Vec<&str> = modes.as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(modes.contains(&"theme-party") && !modes.iter().any(|m| m.contains("party") && m.contains("dark")), "{modes:?}");
}

#[test]
fn a_colour_that_fails_twice_is_named_where_it_is_worst() {
    let app = App::new("worst");
    let usual = "\"$value\": \"{primitive.neutral.600}\",\n        \"$description\": \"Supporting text.\"";
    app.edit("design/tokens/semantic.json", usual, &usual.replace("600", "500"));
    app.sync();
    let found = || {
        let findings = app.json(&[])["findings"].take();
        let text = |f: &Value, key: &str| f[key].as_str().unwrap().to_string();
        let all = findings.as_array().unwrap().iter().map(|f| (text(f, "found"), text(f, "message")));
        all.filter(|(found, _)| found.contains("(light")).collect::<Vec<_>>()
    };
    let pair = "color.text.muted on color.surface.sunken";
    assert_eq!(found(), [(format!("{pair} (light)"), "Contrast is 4.30:1 and needs 4.5:1.".to_string())]);
    // It fails without the brand too, and there it is less bad. Whoever repairs this one has repaired both.
    app.brand(json!({ "surface": { "sunken": { "$value": "{primitive.neutral.200}" } } }));
    let got = found();
    assert!(got.len() == 1 && got[0].0 == format!("{pair} (light, festival brand)") && got[0].1.starts_with("Contrast is 3."), "{got:#?}");
}

#[test]
fn a_faint_colour_is_known_until_it_gets_worse() {
    let app = App::new("known-colours");
    let usual = "\"$value\": \"{primitive.neutral.600}\",\n        \"$description\": \"Supporting text.\"";
    app.edit("design/tokens/semantic.json", usual, &usual.replace("600", "500"));
    let surface = |name: &str, step: u32| {
        let text = app.read("design/tokens/semantic.json");
        let start = text.find(&format!("\"{name}\": {{\n        \"$value\": \"{{primitive.neutral.")).unwrap();
        let step = format!("\"$value\": \"{{primitive.neutral.{step}}}\"");
        let line = text[start..].lines().nth(1).unwrap().trim_end_matches(',').trim();
        app.write("design/tokens/semantic.json", &format!("{}{}", &text[..start], text[start..].replacen(line, &step, 1)));
        app.sync();
    };
    // What it says about supporting text in light, and whether that stops anybody.
    let said = || {
        let report = app.json(&[]);
        let all = report["findings"].as_array().unwrap().iter().filter(|f| f["found"].as_str().unwrap().starts_with("color.text.muted on color.surface."));
        let one = |f: &Value| format!("{} {}", f["status"].as_str().unwrap(), f["found"].as_str().unwrap().trim_start_matches("color.text.muted on color.surface."));
        (all.filter(|f| f["found"].as_str().unwrap().contains("(light")).map(one).collect::<Vec<_>>(), app.run(&[]).status.code())
    };
    let known = |name: &str, code: i32| (vec![format!("existing {name}")], Some(code));
    app.brand(json!({ "surface": { "sunken": { "$value": "{primitive.neutral.200}" } } }));
    assert_eq!(said(), (vec!["new sunken (light, festival brand)".to_string()], Some(1)));
    app.run(&["--write-baseline"]);
    assert_eq!(said(), known("sunken (light, festival brand)", 0));
    let file = app.read("design/baseline.json");
    assert!(file.contains("\"color.text.muted on color.surface.sunken (light), 3."), "{file}");
    // Without the brand it was there before too.
    app.brand(json!({}));
    assert_eq!(said(), known("sunken (light)", 0));
    // A brand can make the same pair unreadable.
    app.brand(json!({ "text": { "muted": { "$value": "{primitive.neutral.200}" } } }));
    let worse = app.json(&[])["findings"].as_array().unwrap().iter().find(|f| f["status"] == "new").unwrap()["message"].clone();
    assert!(worse.as_str().unwrap().starts_with("Contrast is 1.1") && worse.as_str().unwrap().contains(" It was 3."), "{worse}");
    assert_eq!(said().1, Some(1));
    let out = String::from_utf8(app.run(&["--write-baseline"]).stdout).unwrap();
    assert!(!out.contains("fixed since"), "{out}");
    assert_eq!(said().1, Some(1), "a baseline cannot make room for it");
    // On another background it is new, although the worst one was there before.
    app.brand(json!({}));
    surface("sunken", 200);
    app.run(&["--write-baseline"]);
    surface("raised", 100);
    assert_eq!(said(), (vec!["existing sunken (light)".to_string(), "new raised (light)".into()], Some(1)));
    // Whoever repairs the worst one gets no blame for the next one, when that was there too.
    fs::remove_file(app.0.join("design/baseline.json")).unwrap();
    app.run(&["--write-baseline"]);
    assert_eq!(said(), known("sunken (light)", 0));
    surface("sunken", 50);
    assert_eq!(said(), known("raised (light)", 0));
}

#[test]
fn colours_for_paper_say_nothing_about_the_screen() {
    let app = App(std::env::temp_dir().join(format!("trueline-check-paper-{}", std::process::id())));
    let _ = fs::remove_dir_all(&app.0);
    copy(&fixture("looks/import-print"), &app.0);
    app.write("package.json", "{ \"dependencies\": { \"react\": \"19.0.0\", \"tailwindcss\": \"4.1.0\" } }");
    app.write("src/App.tsx", "export default () => <p className=\"bg-background text-primary\">Page</p>;\n");
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    // On paper this is black on white. On a dark screen it is dark grey on black.
    app.edit("src/theme.css", "--primary: #60a5fa", "--primary: #334155");
    assert_eq!(app.findings(&[]), ["contrast-text src/App.tsx:1 text-primary on bg-background"]);
}

/// Nobody would know that the text is not measured any more.
#[test]
fn a_mistake_in_a_rule_about_contrast_is_a_finding() {
    let app = App::new("contrast-rule");
    let pairs = app.json(&[])["themePairs"].as_u64().unwrap();
    let at = app.line(SEMANTIC, "\"muted\": {");
    let text = app.read(SEMANTIC);
    let (before, after) = text.split_at(text.find("\"muted\": {").unwrap());
    app.write(SEMANTIC, &format!("{before}{}", after.replacen("{ \"on\": \"{color.surface.page}\"", "{ \"on\": \"{color.surface.pagee}\"", 1)));
    // The files of the modes set this colour too, and keep its rules. It is still one mistake.
    assert_eq!(app.findings(&["--rule", "token-invalid"]), [format!("token-invalid! {SEMANTIC}:{at} color.text.muted")]);
    let report = app.json(&[]);
    let message = report["findings"][0]["message"].as_str().unwrap();
    assert_eq!(message, "The contrast of this token cannot be measured: it has to be readable on color.surface.pagee, which does not exist.");
    // The others are measured.
    assert!((pairs - 40..pairs).contains(&report["themePairs"].as_u64().unwrap()), "{pairs}, and now {}", report["themePairs"]);
}
