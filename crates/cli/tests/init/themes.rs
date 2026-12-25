//! The themes of an app keep every value.

use super::{App, shown, values};
use serde_json::{Value, json};
use trueline_tokens::css::{Theme, declarations};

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
    assert_eq!((&radius["$value"], &radius["$extensions"]["dev.strictnull.trueline"]["calc"]), (&json!("{radius.base}"), &json!("- 2px")));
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
    let selectors = app.json("design/tokens.resolver.json")["modifiers"]["theme"]["$extensions"]["dev.strictnull.trueline"]["selectors"].clone();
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
