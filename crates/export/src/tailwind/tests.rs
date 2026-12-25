use super::variables::fluid;
use super::{Own, Tailwind};
use crate::defaults;
use serde_json::Value;
use serde_json::json;
use trueline_tokens::EXTENSION;
use trueline_tokens::resolver::{Input, Resolver};

fn defaults() -> Tailwind {
    let doc = defaults::file("tokens.resolver.json");
    let r = Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap();
    Tailwind::new(&r).unwrap_or_else(|p| panic!("{p:#?}"))
}

#[test]
fn the_browser_shows_what_the_default_tokens_say() {
    // `new` compares every variable in all 16 combinations of modes.
    let t = defaults();
    let css = t.stylesheet();
    for want in [
        "  --color-primary: var(--primary);",
        "  --radius-control: var(--radius-md);",
        "  --text-label-md--line-height: 1.25;",
        "  --text-title-md--font-family: var(--font-heading);",
        "@utility text-title-md {",
        "@utility shadow-raised {\n  --tw-shadow: var(--shadow-raised);",
        "  --tracking-caps: 0.08em;",
        "  --font-body: var(--font-sans);",
        "  --font-heading: var(--font-body);",
        "@media (prefers-reduced-motion: reduce) {\n  :root {\n",
        "@media (prefers-contrast: more) {\n  :root, .light, .dark {\n",
        "\n.light {\n  --accent: ",
        "    --transition-duration-fast: 0ms;",
        "@custom-variant dark (&:where(.dark, .dark *));",
        "\n[data-density=\"compact\"] {",
        "\n[data-density=\"comfortable\"] {",
    ] {
        assert!(css.contains(want), "missing: {want}\n{css}");
    }
    assert!(!css.contains("primitive"), "raw values must not get a name");
}

#[test]
fn a_reference_follows_the_theme() {
    let t = defaults();
    let mode = |theme: &str, contrast: &str| {
        Input::from([("theme".into(), theme.into()), ("contrast".into(), contrast.into())])
    };
    // More contrast points the border at the text colour, which is different in dark mode.
    let light = t.shown(&mode("light", "more"))("--border-strong").unwrap();
    let dark = t.shown(&mode("dark", "more"))("--border-strong").unwrap();
    assert_eq!((light.as_str(), dark.as_str()), ("oklch(0.145 0 0)", "oklch(0.985 0 0)"));
}

#[test]
fn fluid_sizes_reach_both_ends() {
    let rem = |n: f64| json!({ "value": n, "unit": "rem" });
    let rule = json!({ "min": rem(2.0), "from": rem(20.0), "to": rem(80.0) });
    assert_eq!(fluid(&rem(5.0), &rule).unwrap(), "clamp(2rem, 1rem + 5vw, 5rem)");
    assert_eq!(fluid(&rem(5.0), &Value::Null), None);
    assert!(defaults().stylesheet().contains("--text-display-lg: clamp(2.75rem, "));
}

#[test]
fn conflicting_modes_are_reported() {
    let red = json!({ "colorSpace": "srgb", "components": [1, 0, 0] });
    let blue = json!({ "colorSpace": "srgb", "components": [0, 0, 1] });
    let color = |a: &Value, b: Value| json!({ "color": { "$type": "color", "a": { "$value": a }, "b": { "$value": b } } });
    let doc = json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [color(&red, json!("{color.a}"))] } },
        "modifiers": {
            "one": { "default": "off", "contexts": { "off": [], "on": [{ "color": { "a": { "$type": "color", "$value": blue } } }] } },
        },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/one" }],
    });
    let r = Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap();
    // `b` follows `a`, so it is written again where `a` changes.
    let css = Tailwind::new(&r).ok().unwrap().stylesheet();
    assert!(css.contains("[data-one=\"on\"] {\n  --a: #0000ff;\n  --b: var(--a);\n}"), "{css}");
}

/// The dark theme makes the text lighter. A brand that says how dark it is has the last word, also with the usual value.
#[test]
fn a_brand_can_ask_for_the_usual_value() {
    let ink = |v: f64| json!({ "ink": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } } });
    let gap = json!({ "gap": { "$type": "number", "$value": 1 } });
    let css = |brand: f64| {
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [ink(0.2), gap] } },
            "modifiers": {
                "theme": { "contexts": { "light": [], "dark": [ink(0.8)] }, "default": "light" },
                "brand": { "contexts": { "main": [], "festival": [ink(brand), gap] }, "default": "main" },
            },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/brand" }],
        });
        Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet()
    };
    for (brand, hex) in [(0.2, "#333333"), (0.4, "#666666")] {
        let css = css(brand);
        let want = format!(".light:where([data-brand=\"festival\"] *), .dark:where([data-brand=\"festival\"] *) {{\n  --ink: {hex};\n}}");
        assert!(css.contains(&want), "missing: {want}\n{css}");
        // Nothing else changes this one, so it is there once.
        assert_eq!(css.matches("--gap:").count(), 1, "{css}");
    }
    // This one follows the theme, so the dark theme keeps its own.
    let ink = |name: &str, v: Value| json!({ name: { "$type": "color", "$value": v } });
    let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
    let both = |v: f64| json!({ "primitive": ink("own", grey(v)), "ink": ink("a", grey(v))["a"] });
    let doc = json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [both(0.2)] } },
        "modifiers": {
            "theme": { "contexts": { "light": [], "dark": [both(0.8)] }, "default": "light" },
            "contrast": { "contexts": { "standard": [], "more": [ink("ink", json!("{primitive.own}"))] }, "default": "standard" },
        },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/contrast" }],
    });
    let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
    assert!(!css.contains("[data-contrast=\"more\"]"), "{css}");
}

/// What a mode asks for has to be right next to every other mode, and it is the text of a value that counts: a reference
/// has another colour in the dark theme and still says the same.
#[test]
fn a_mode_that_asks_next_to_several_others() {
    let ink = |name: &str, v: Value| json!({ name: { "$type": "color", "$value": v } });
    let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
    let make = |usual: Vec<Value>, modifiers: Value, order: &[&str]| {
        let order: Vec<Value> = [json!({ "$ref": "#/sets/s" })].into_iter().chain(order.iter().map(|m| json!({ "$ref": format!("#/modifiers/{m}") }))).collect();
        let doc = json!({ "version": "2025-10-01", "sets": { "s": { "sources": usual } }, "modifiers": modifiers, "resolutionOrder": order });
        Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).map(|t| t.stylesheet()).unwrap_or_else(|p| panic!("{}: {}", p[0].path, p[0].message))
    };
    // Two brands. One changes the colour behind both, and the other makes the second follow the first.
    let own = |v: f64| json!({ "primitive": ink("own", grey(v)) });
    let same = || ink("b", json!("{primitive.own}"));
    make(vec![own(0.2), ink("a", json!("{primitive.own}")), same()], json!({
        "brand": { "contexts": { "main": [], "festival": [own(0.4)], "winter": [ink("b", json!("{a}"))] }, "default": "main" },
        "contrast": { "contexts": { "standard": [], "more": [same()] }, "default": "standard" },
    }), &["brand", "contrast"]);
    // The field looks like the page, and in the dark theme like a card. A brand wants the page everywhere.
    let css = make(vec![ink("page", grey(1.0)), ink("card", grey(0.9)), ink("field", json!("{page}"))], json!({
        "theme": { "contexts": { "light": [], "dark": [ink("page", grey(0.1)), ink("card", grey(0.2)), ink("field", json!("{card}"))] }, "default": "light" },
        "brand": { "contexts": { "main": [], "festival": [ink("field", json!("{page}"))] }, "default": "main" },
    }), &["theme", "brand"]);
    assert!(css.contains(".light:where([data-brand=\"festival\"] *), .dark:where([data-brand=\"festival\"] *) {\n  --field: var(--page);\n}"), "{css}");
    // A token with the name of its group.
    let seat = |v: f64| json!({ "seat": ink("$root", grey(v)) });
    let css = make(vec![seat(0.2)], json!({
        "theme": { "contexts": { "light": [], "dark": [seat(0.8)] }, "default": "light" },
        "brand": { "contexts": { "main": [], "festival": [seat(0.2)] }, "default": "main" },
    }), &["theme", "brand"]);
    assert!(css.contains(".light:where([data-brand=\"festival\"] *), .dark:where([data-brand=\"festival\"] *) {\n  --seat: #333333;\n}"), "{css}");
}

/// `render/test/modes.test.mjs` tries such rules in a browser.
#[test]
fn modes_on_several_elements() {
    let some = |list: &[(&str, &str)]| {
        let token = |v: &str| if v.starts_with('{') { json!(v) } else { json!({ "colorSpace": "srgb", "components": [v.parse::<f64>().unwrap(), 0, 0] }) };
        Value::Object(list.iter().map(|(name, v)| ((*name).to_string(), json!({ "$type": "color", "$value": token(v) }))).collect())
    };
    let make = |selectors: Value, order: [&str; 3]| {
        let of = |name: &str| json!({ "$ref": format!("#/modifiers/{name}") });
        let mut doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [some(&[("button", "0.1"), ("ring", "0.2"), ("text", "0.3")])] } },
            "modifiers": {
                "theme": { "contexts": { "light": [], "dark": [some(&[("ring", "{button}"), ("text", "0.9")])] }, "default": "light" },
                "brand": { "contexts": { "main": [], "festival": [some(&[("button", "0.5")])] }, "default": "main" },
                "contrast": { "contexts": { "standard": [], "more": [some(&[("button", "0.6")])] }, "default": "standard" },
            },
            "resolutionOrder": [json!({ "$ref": "#/sets/s" }), of(order[0]), of(order[1]), of(order[2])],
        });
        if !selectors.is_null() {
            doc["modifiers"]["theme"]["$extensions"] = json!({ EXTENSION: { "selectors": selectors } });
        }
        let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().modes();
        css.lines().filter(|l| l.ends_with('{')).map(|l| l.trim().trim_end_matches(" {").to_string()).collect::<Vec<_>>()
    };
    let (more, festival) = ("[data-contrast=\"more\"]", "[data-brand=\"festival\"]");
    let follows = |outer: &str, other: &str, part: &str| format!("{part}:where({outer} *):where(:not({other}, {outer} {other} *))");
    // The ring follows the button in dark, so a part with another button needs it again, but not a light part of a dark page.
    // A brand and more contrast set the same button, and more contrast comes last, also when the system asks for it.
    let want = vec![
        ".light".to_string(),
        ".dark".into(), follows(".dark", ".light", festival), follows(".dark", ".light", more),
        festival.into(),
        "@media (prefers-contrast: more)".into(), format!(":root, {festival}"),
        format!("{more}, {festival}:where({more} *)"),
    ];
    assert_eq!(make(Value::Null, ["theme", "brand", "contrast"]), want);
    // A switch on the page itself keeps the selector of the app, and the page is never inside a part of itself. This one
    // weighs more than the others, so a brand that sets the same names comes with that selector too.
    let switches = json!({ "dark": ["@media (prefers-color-scheme: dark) { :root:not([data-theme=\"light\"]) }", ":root[data-theme=\"dark\"]"], "light": ":root[data-theme=\"light\"]" });
    let rules = make(switches, ["theme", "brand", "contrast"]);
    assert!(rules.starts_with(&[":root[data-theme=\"light\"]".into(), "@media (prefers-color-scheme: dark)".into(), ":root:not([data-theme=\"light\"])".into()]), "{rules:?}");
    assert!(rules.contains(&":root[data-theme=\"dark\"]".into()) && rules.contains(&format!("{festival}:where(:root[data-theme=\"dark\"] *)")), "{rules:?}");
    // Two selectors in one text are two switches.
    assert_eq!(make(json!({ "dark": ".dark, .night", "light": ".light" }), ["theme", "brand", "contrast"]), make(json!({ "dark": [".dark", ".night"], "light": ".light" }), ["theme", "brand", "contrast"]));
}

/// `.festival` sets `--ink` in the stylesheet of the app, so names that point at it come again there, in every mode that has its own.
#[test]
fn a_part_that_the_app_colours_itself() {
    let some = |list: &[(&str, Value)]| Value::Object(list.iter().map(|(name, v)| ((*name).to_string(), json!({ "$type": "color", "$value": v }))).collect());
    let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
    let doc = json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [some(&[("ink", grey(0.0)), ("text", json!("{ink}")), ("title", json!("{text}")), ("line", json!("{ink}")), ("page", grey(1.0))])] } },
        "modifiers": { "theme": { "contexts": { "light": [], "dark": [some(&[("ink", grey(1.0)), ("line", grey(0.2)), ("page", grey(0.0))])] }, "default": "light" } },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
    });
    let t = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap();
    let ink = ["--ink".to_string()].into();
    assert_eq!(t.followers(&ink, &|name| name != "--text"), ["--line"], "a name of the app stays as it was, and so does what points at it");
    let names = t.followers(&ink, &|_| true);
    assert_eq!(names, ["--line", "--text", "--title"]);
    let css = Tailwind { own: Own { parts: [(".festival".to_string(), names)].into(), ..Own::default() }, ..t }.modes();
    assert!(css.contains("\n:where(.festival) {\n  --line: var(--ink);\n  --text: var(--ink);\n  --title: var(--text);\n}\n"), "{css}");
    assert!(css.contains("\n.festival:where(.dark *):where(:not(.light, .dark .light *)) {\n  --line: #333333;\n}\n"), "{css}");
    assert_eq!(css.matches(".festival").count(), 2, "{css}");

    // A list is as many parts, and what is asked of the page counts for each of them.
    let t = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap();
    let parts = [(".hero .panel, .footer .panel".to_string(), vec!["--line".to_string()])].into();
    let css = Tailwind { own: Own { parts, ..Own::default() }, ..t }.modes();
    let dark = |part: &str| format!("{part}:where(.dark *):where(:not(.light, .dark .light *))");
    assert!(css.contains("\n:where(.hero .panel, .footer .panel) {\n  --line: var(--ink);\n}\n"), "{css}");
    assert!(css.contains(&format!("\n{}, {} {{\n  --line: #333333;\n}}\n", dark(".hero .panel"), dark(".footer .panel"))), "{css}");
}

/// `.festival` changes the colour of paper. The text on a button has that colour too, and the button behind it may stay as it is.
#[test]
fn the_text_of_a_button_follows_a_part_only_with_the_button() {
    let color = |v: Value, on: &[&str]| {
        let rules: Vec<Value> = on.iter().map(|path| json!({ "on": format!("{{{path}}}"), "min": 4.5 })).collect();
        json!({ "$type": "color", "$value": v, "$extensions": { EXTENSION: { "contrast": rules } } })
    };
    let grey = |v: f64, alpha: f64| json!({ "colorSpace": "srgb", "components": [v, v, v], "alpha": alpha });
    let doc = json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [{
            "paper": color(grey(1.0, 1.0), &[]), "fern": color(grey(0.2, 1.0), &[]), "veil": color(grey(0.2, 0.5), &[]), "button": color(json!("{fern}"), &[]),
            "color": { "surface": { "page": color(grey(0.0, 1.0), &[]) } },
            "on-button": color(json!("{paper}"), &["button"]), "title": color(json!("{paper}"), &[]),
            "text": color(json!("{paper}"), &["button", "color.surface.page"]), "hint": color(json!("{paper}"), &["veil"]),
        }] } },
        "modifiers": {}, "resolutionOrder": [{ "$ref": "#/sets/s" }],
    });
    let t = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap();
    let names = |of: &[&str]| t.followers(&of.iter().map(|name| (*name).to_string()).collect(), &|_| true);
    assert_eq!(names(&["--paper"]), ["--hint", "--text", "--title"], "a text for the page, or for something see-through, can be anywhere");
    assert_eq!(names(&["--paper", "--fern"]), ["--button", "--hint", "--on-button", "--text", "--title"]);
    assert_eq!(names(&["--fern"]), ["--button"]);
}

/// `--color-line` of the app is on the page only, and its class has `var(--shop-line)`. A dark part of the page changes that one.
#[test]
fn a_name_follows_what_the_class_of_the_app_follows() {
    let grey = |v: f64| json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } });
    let to = |path: &str, place: Value| json!({ "$type": "color", "$value": format!("{{{path}}}"), "$extensions": { EXTENSION: place } });
    let doc = json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [{
            "shop": grey(0.9), "line": to("shop", json!({ "tailwind": "inline", "css": "--color-line" })), "border": to("line", json!({})), "side": to("line", json!({ "tailwind": "none" })),
        }] } },
        "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "shop": grey(0.2) }] }, "default": "light" } },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
    });
    let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
    assert!(css.contains("  --color-line: var(--shop);\n") && css.contains("  --border: var(--shop);\n"), "{css}");
    assert!(css.contains("  --side: var(--color-line);\n"), "a line of the app stays as it is\n{css}");
}

/// The token follows the other one in every theme, and in the browser each of the two can change alone.
#[test]
fn a_variable_can_have_the_value_itself() {
    let grey = |v: f64| json!({ "colorSpace": "srgb", "components": [v, v, v] });
    let token = |value: Value, own: Value| json!({ "$type": "color", "$value": value, "$extensions": { EXTENSION: own } });
    let doc = |own: Value| json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [{
            "moss": token(grey(0.2), json!({})), "main": token(json!("{moss}"), own), "ring": token(json!("{main}"), json!({})),
            "size": { "$type": "dimension", "$value": { "value": 1, "unit": "rem" } },
            "gap": { "$type": "dimension", "$value": "{size}", "$extensions": { EXTENSION: { "calc": "- 2px", "var": false } } },
        }] } },
        "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "moss": token(grey(0.8), json!({})) }] }, "default": "light" } },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
    });
    let of = |own: Value| Tailwind::new(&Resolver::new(&doc(own), |_| Err("no files".into())).ok().unwrap()).unwrap();
    let lines = |css: &str, name: &str| css.lines().filter_map(|l| Some(l.trim().strip_prefix(name)?.strip_prefix(": ")?.to_string())).collect::<Vec<_>>();
    for (own, main) in [
        (json!({}), vec!["var(--moss);"; 3]), (json!({ "var": false }), vec!["#333333;", "#333333;", "#cccccc;"]),
        (json!({ "var": false, "form": "numbers" }), vec!["0 0% 20%;", "0 0% 20%;", "0 0% 80%;"]),
    ] {
        let t = of(own.clone());
        let css = t.stylesheet();
        assert_eq!(lines(&css, "--main"), main, "{own}: {css}");
        let ring = if own["form"].is_null() { "var(--main);" } else { "hsl(var(--main));" };
        assert!(lines(&css, "--ring").iter().all(|value| value == ring), "{css}");
        let moss = ["--moss".to_string()].into();
        assert_eq!(t.followers(&moss, &|_| true).is_empty(), own != json!({}), "a part with its own moss only changes the names that point at it");
    }
    assert_eq!(lines(&of(json!({})).stylesheet(), "--gap"), ["calc(1rem - 2px);"]);
}

#[test]
fn a_mode_comes_again_on_every_part_that_switches_another_one() {
    let ink = |v: f64| json!({ "ink": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } } });
    for (dark, want) in [
        // As people make themes with shadcn: dark on the page, and a colour with it on the body.
        (".dark .blue", ".dark .blue:where([data-contrast=\"more\"] *)"),
        // Only the system can ask for this one, and more contrast around it still counts.
        ("@media (prefers-color-scheme: dark) { body }", "body:where([data-contrast=\"more\"] *)"),
        // This one weighs more than one class, so more contrast on the same element comes with it.
        (":root.dark", ":root.dark:where([data-contrast=\"more\"])"),
    ] {
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [ink(0.2)] } },
            "modifiers": {
                "theme": { "contexts": { "light": [], "dark": [ink(0.8)] }, "default": "light", "$extensions": { EXTENSION: { "selectors": { "dark": dark } } } },
                "contrast": { "contexts": { "standard": [], "more": [ink(0.0)] }, "default": "standard" },
            },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/contrast" }],
        });
        let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().modes();
        let rule = css.lines().find(|l| l.starts_with("[data-contrast=\"more\"]")).unwrap_or_default();
        assert!(rule.split(", ").any(|part| part.trim_end_matches(" {") == want || part.starts_with(&format!("{want}:where(:not("))), "{want}\n{css}");
    }
}

/// A theme that somebody chose stays when their system asks for dark, whatever the selectors weigh and whichever comes first.
#[test]
fn a_third_theme_wins_from_the_system() {
    let ink = |v: f64| json!({ "ink": { "$type": "color", "$value": { "colorSpace": "srgb", "components": [v, v, v] } } });
    for order in [["light", "dark", "dim"], ["light", "dim", "dark"]] {
        let contexts: serde_json::Map<String, Value> = order.iter().map(|name| ((*name).into(), if *name == "light" { json!([]) } else { json!([ink(if *name == "dim" { 0.4 } else { 0.8 })]) })).collect();
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [ink(0.2)] } },
            "modifiers": { "theme": { "contexts": contexts, "default": "light", "$extensions": { EXTENSION: { "selectors": {
                "dark": ["@media (prefers-color-scheme: dark) { :root:not(.light) }", ".dark"], "dim": ".dim", "light": ".light",
            } } } } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
        assert!(css.contains("@media (prefers-color-scheme: dark) {\n  :root:not(.light):where(:not(.dim)) {\n    --ink: #cccccc;"), "{css}");
    }
}

/// Tailwind does not read the font of a text style, so the class needs a line for it, also when the app sets the font.
#[test]
fn the_font_of_a_text_style_that_the_app_sets() {
    let css = |keep: &[&str]| {
        let own = Own { keep: keep.iter().map(|k| (*k).to_string()).collect(), ..Own::default() };
        Tailwind { own, ..defaults() }.stylesheet()
    };
    let class = |font: &str| format!("\n@utility text-title-md {{\n  :where(&) {{\n    font-family: {font};\n  }}\n}}\n");
    assert!(css(&[]).contains(&class("var(--text-title-md--font-family)")));
    let font = css(&["--text-title-md--font-family"]);
    assert!(font.contains(&class("var(--text-title-md--font-family, revert-layer)")) && !font.contains("  --text-title-md--font-family:"));
    assert!(!css(&["--text-title-md", "--text-title-md--font-family"]).contains("@utility text-title-md "), "the whole style is the app's");
}

#[test]
fn a_design_of_somebody_else_adds_no_rules_or_code() {
    let write = |name: &str, token: Value, selector: &str| {
        let gap = |v: i64| json!({ "gap": { "$type": "number", "$value": v } });
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{ name: token }, gap(1)] } },
            "modifiers": { "one": {
                "contexts": { "off": [], "on": [gap(2)] },
                "default": "off",
                "$extensions": { EXTENSION: { "selectors": { "on": selector } } },
            } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/one" }],
        });
        let made = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap());
        made.map(|t| t.stylesheet()).map_err(|p| format!("{}: {}", p[0].path, p[0].message))
    };
    let number = |extensions: Value| json!({ "$type": "number", "$value": 5, "$extensions": { EXTENSION: extensions } });
    let font = |name: &str| json!({ "$type": "fontFamily", "$value": [name, "serif"] });
    for (name, token, selector, want) in [
        ("a\"]+alert(1)+[\"", number(json!({})), ".b", "cannot be a name in CSS"),
        ("Brand Blue", number(json!({})), ".b", "Brand Blue: `--Brand Blue` cannot be a name in CSS"),
        ("a", number(json!({ "css": "--a: 1; } body { color: red } .b { --a" })), ".b", "cannot be a name in CSS"),
        ("a", number(json!({ "unit": "; } body { color: red } .b { --a: 1" })), ".b", "is not a unit"),
        ("a", font("A\"; } body { color: red } .b { --a: \""), ".b", "cannot be the name of a font"),
        ("a", font("var(--b); } body { color: red } .b { --a: (1)"), ".b", "cannot be the name of a font"),
        ("a", number(json!({})), ".b { } body { color: red } .b", "one: `.b { } body { color: red } .b` cannot switch on"),
        ("a", number(json!({})), "@media print { .b { } body { color: red } }", "cannot switch on"),
        ("a", number(json!({})), "@plugin \"./evil.js\"", "cannot switch on"),
    ] {
        let error = write(name, token, selector).unwrap_err();
        assert!(error.contains(want), "{error}");
    }
    for (name, token, selector, want) in [
        ("blå_1", number(json!({ "unit": "%" })), ".tw\\:b[data-x=\"1\"]", ["--blå_1: 5%;", "\n.tw\\:b[data-x=\"1\"] {\n  --gap: 2;\n}"]),
        ("a", font("Bob's Font"), "@media print { :root:not(.b) }", ["--a: \"Bob's Font\", serif;", "\n@media print {\n  :root:not(.b) {\n"]),
        ("a", font("var(--font-inter)"), "@media (width >= 40rem)", ["--a: var(--font-inter), serif;", "\n@media (width >= 40rem) {\n  :root {\n"]),
    ] {
        let css = write(name, token, selector).unwrap();
        want.iter().for_each(|want| assert!(css.contains(want), "missing: {want}\n{css}"));
    }
}

/// An app that is light by default can build on a design that is dark by default. The values for dark are in no mode then.
#[test]
fn the_usual_theme_can_be_the_one_with_files() {
    let ink = |v: i64| {
        let value = json!({ "colorSpace": "srgb", "components": [v, v, v] });
        json!({
            "ink": { "$type": "color", "$value": value, "$extensions": { EXTENSION: { "tailwind": "theme" } } },
            "text": { "$type": "color", "$value": "{ink}", "$extensions": { EXTENSION: { "tailwind": "inline" } } }
        })
    };
    let doc = json!({
        "version": "2025-10-01",
        "sets": { "s": { "sources": [ink(1)] } },
        "modifiers": { "theme": { "contexts": { "dark": [], "light": [{ "ink": ink(0)["ink"] }] }, "default": "light" } },
        "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
    });
    let css = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap()).unwrap().stylesheet();
    assert!(css.contains("--ink: #000000;") && css.contains("\n.dark {\n  --ink: #ffffff;\n}"), "{css}");
}

#[test]
fn two_tokens_cannot_be_one_class() {
    let color = |red: i64, extensions: Value| json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": [red, 0, 0] }, "$extensions": { EXTENSION: extensions } });
    let write = |a: Value, b: Value, dark: Value| {
        let doc = json!({
            "version": "2025-10-01",
            "sets": { "s": { "sources": [{ "color": { "surface": { "sunken": a } }, "custom": { "color-muted": b } }] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [{ "color": { "surface": { "sunken": dark } } }] }, "default": "light" } },
            "resolutionOrder": [{ "$ref": "#/sets/s" }, { "$ref": "#/modifiers/theme" }],
        });
        let made = Tailwind::new(&Resolver::new(&doc, |_| Err("no files".into())).ok().unwrap());
        made.map(|_| ()).map_err(|p| format!("{}: {}", p[0].path, p[0].message))
    };
    let none = || json!({});
    assert_eq!(write(color(1, none()), color(1, none()), color(1, none())), Ok(()), "the same value is no problem");
    let error = "color.surface.sunken and custom.color-muted are both `--color-muted` in CSS, and have different values";
    for (a, b, dark) in [
        (color(0, none()), color(1, none()), color(0, none())),
        (color(1, none()), color(1, none()), color(0, none())),
    ] {
        assert!(write(a, b, dark).unwrap_err().contains(error));
    }
    // Without a class it is only `--muted`.
    let plain = || color(0, json!({ "tailwind": "none" }));
    assert_eq!(write(plain(), color(1, none()), plain()), Ok(()));
    let error = write(plain(), color(1, json!({ "css": "--muted" })), plain()).unwrap_err();
    assert!(error.contains("both `--muted` in CSS"), "{error}");
}

#[test]
fn helper_lists_the_names_tailwind_merge_does_not_know() {
    let ts = defaults().helper();
    assert!(ts.contains("\"label-md\"") && ts.contains("\"control-md\"") && ts.contains("\"z\": [{ \"z\": [\"dropdown\""), "{ts}");
    assert!(ts.contains("\"border-w-t\": [{ \"border-t\": [\"thick\", \"thin\"] }]") && ts.contains("\"transition\": ["), "{ts}");
    assert!(!ts.contains("line-height"));
}
