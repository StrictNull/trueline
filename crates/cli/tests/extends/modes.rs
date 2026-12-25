//! Modes and names that both designs have.

use super::{DARK, MORE, RESOLVER, SEMANTIC, SETTINGS, Work, copy, gray, rem};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use trueline_tokens::cascade::{Cascade, differs};

#[test]
fn replace_takes_the_shared_values() {
    let work = Work::shop("replace");
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["color"]["surface"]["page"]["$value"] = gray(0.97);
        d["radius"]["control"]["$value"] = rem(0.125);
        d["color"]["action"]["primary"]["bg"]["$extensions"]["dev.strictnull.trueline"]["css"] = json!("--brand");
    });
    work.edit(&format!("brand/{DARK}"), |d| d["color"]["surface"]["page"]["$value"] = gray(0.11));
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["radius"]["card"]["$value"] = rem(2.0);
        d["custom"]["promo"] = json!({ "$type": "color", "$value": "{primitive.mine.500}" });
    });
    work.edit("shop/design/tokens/primitive.json", |d| {
        d["primitive"]["mine"] = json!({ "$type": "color", "500": { "$value": gray(0.5) }, "900": { "$value": gray(0.2) } });
    });
    work.edit(&format!("shop/{DARK}"), |d| d["custom"]["promo"] = json!({ "$type": "color", "$value": gray(0.8) }));
    work.ok("shop", &["sync"]);
    work.commit("shop", "one");
    let said = work.ok("shop", &["extend", "../brand", "--replace"]);
    for text in [
        "5 tokens get another value: 3 in light, 2 in every mode, 2 in dark. Once the files are written, `trueline diff HEAD` lists them.",
        "2 tokens of this project stay, because they are not in ../brand: custom.promo, primitive.mine.500\n",
        "1 other name in CSS, so change it in the code too:\n", "`--primary` is `--brand` now",
    ] {
        assert!(said.contains(text), "{text} is not in {said}");
    }
    assert_eq!((work.shows("shop", "--radius-card"), work.shows("shop", "--radius-control")), (vec!["var(--radius-xl)".into()], vec!["0.125rem".into()]));
    assert!(work.shows("shop", "--background").contains(&"oklch(0.11 0 0)".to_string()));
    assert_eq!(work.json(&format!("shop/{SEMANTIC}")), json!({ "custom": { "promo": { "$type": "color", "$value": "{primitive.mine.500}" } } }));
    let raw = work.json("shop/design/tokens/primitive.json");
    assert_eq!(raw["primitive"]["mine"], json!({ "$type": "color", "500": { "$value": gray(0.5) } }), "only what something uses");
    assert!(raw["primitive"].get("blue").is_none(), "{raw}");
    assert_eq!(work.json(&format!("shop/{DARK}")), json!({ "custom": { "promo": { "$type": "color", "$value": gray(0.8) } } }));
    let said = work.run("shop", &["diff", "HEAD"]).1;
    assert!(said.contains("radius.card") && said.contains("color.surface.page") && !said.contains("custom.promo"), "{said}");
    work.ok("shop", &["sync", "--check"]);
}

#[test]
fn a_java_project_follows_a_shared_design() {
    let work = Work::shop("java");
    work.write("desk/pom.xml", "<project/>");
    work.write("desk/src/main/java/App.java", "class App {}");
    let folder = "src/main/java";
    let said = work.fails("desk", &["extend", "../brand"]);
    assert!(said.contains("run `trueline init` first") && said.contains("`trueline extend ../brand --to javafx --folder"), "{said}");
    assert!(work.fails("desk", &["extend", "../brand", "--to", "javafy", "--folder", folder]).contains("Did you mean `javafx`?"));
    assert!(work.fails("desk", &["extend", "../brand", "--to", "react-tailwind", "--folder", folder]).contains("starts with `trueline init`"));
    assert!(work.fails("desk", &["extend", "../brand", "--to", "javafx", "--folder", "../out"]).contains("has to be a path inside the project"));
    let to = ["extend", "../brand", "--to", "javafx", "--folder", folder];
    let before = work.files("desk");
    let dry = work.ok("desk", &[&to[..], &["--dry-run"]].concat());
    assert!(dry.contains("Nothing was written") && dry.contains(&format!("{folder}/")), "{dry}");
    assert_eq!(work.files("desk"), before);
    work.ok("desk", &to);
    let made = work.names(&format!("desk/{folder}"));
    assert_eq!(made, ["App.java", "trueline/Trueline.java", "trueline/trueline.css"]);
    assert!(!work.there("desk/AGENTS.md") && !work.there("desk/DESIGN.md"), "the guide is for apps with classes");
    let said = work.ok("desk", &["check"]);
    assert!(said.contains("0 blocking") && !said.contains("Tailwind"), "{said}");
    work.ok("desk", &["sync", "--check"]);
    assert!(work.fails("desk", &to).contains("this folder has a design already"));

    let old = work.files(&format!("desk/{folder}"));
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["color"]["surface"]["page"]["$value"] = gray(0.97));
    work.ok("desk", &["sync"]);
    assert_ne!(work.files(&format!("desk/{folder}")), old);
    // Its own value goes where every project has its own values.
    work.write(&format!("desk/{SEMANTIC}"), &json!({ "color": { "surface": { "page": { "$type": "color", "$value": gray(1.0) } } } }).to_string());
    work.ok("desk", &["sync"]);
    assert_eq!(work.files(&format!("desk/{folder}")), old);
    let said = work.fails("desk", &["add", "button"]);
    assert!(said.contains("which components need"), "{said}");
    assert!(work.fails("desk", &["new", "gauge"]).contains("which components need"));
    // A file of the project is never replaced.
    work.write(&format!("board/{folder}/{}", made[1]), "mine");
    assert!(work.fails("board", &to).contains("exists already, and Trueline writes a file with that name"));
}

#[test]
fn high_contrast_wins_from_an_own_dark_theme() {
    let work = Work::shop("order");
    // The shared design has no dark theme. The app keeps its own, below high contrast as it was.
    let resolver = format!("brand/{RESOLVER}");
    work.edit(&resolver, |d| {
        d["modifiers"].as_object_mut().unwrap().shift_remove("theme");
        d["resolutionOrder"].as_array_mut().unwrap().retain(|r| r["$ref"] != "#/modifiers/theme");
    });
    let shown = || Cascade::read(&[&work.css("shop")]);
    let before = shown();
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains(" values for dark stay as they are, because ../brand does not have dark."), "{said}");
    assert!(said.contains("Every value is the same as before, in all 16 combinations of modes."), "{said}");
    let resolver = work.json(&format!("shop/{RESOLVER}"));
    let order: Vec<&str> = resolver["resolutionOrder"].as_array().unwrap().iter().filter_map(|r| r["$ref"].as_str()).collect();
    assert_eq!(order, ["#/sets/semantic", "#/modifiers/theme", "#/modifiers/contrast"]);
    assert_eq!(resolver["modifiers"].as_object().unwrap().keys().collect::<Vec<_>>(), ["theme"]);
    // With high contrast and a dark theme at once, too.
    let now = shown();
    assert_eq!(before.rules.keys().filter_map(|name| differs(&before, &now, name)).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn a_mode_with_one_value_there_can_have_two_here() {
    let work = Work::shop("two-values");
    // The app has a light and a dark page. The shared design has one page for more contrast, and one for small screens.
    let page = |v: Value| json!({ "$type": "color", "$value": v });
    let compact = format!("brand/{RESOLVER}");
    work.edit(&format!("brand/{MORE}"), |d| d["color"]["surface"]["page"] = page(gray(0.5)));
    work.edit(&compact, |d| d["modifiers"]["density"]["contexts"]["compact"].as_array_mut().unwrap().push(json!({ "$ref": "tokens/small.json" })));
    work.write("brand/design/tokens/small.json", &json!({ "color": { "surface": { "page": page(gray(0.4)) } } }).to_string());
    let shown = || Cascade::read(&[&work.css("shop")]);
    let before = shown();
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("    color.surface.page in more contrast: #ffffff here, #636363 there\n"), "{said}");
    assert!(said.contains("Every value is the same as before, in all 16 combinations of modes.") && !said.contains("primitive.own"), "{said}");
    let now = shown();
    assert_eq!(before.rules.keys().filter_map(|name| differs(&before, &now, name)).collect::<Vec<_>>(), [""; 0]);
    // One place in the app for each of the two.
    let value = |file: &str, group: &str| work.json(&format!("shop/{file}")).pointer(&format!("/{group}/color/surface/page/$value")).cloned();
    assert_eq!(value(SEMANTIC, "primitive/own").unwrap(), "{primitive.neutral.0}");
    assert_eq!(value(DARK, "primitive/own").unwrap(), "{primitive.neutral.950}");
    assert_eq!(work.json(&format!("shop/{MORE}"))["color"]["surface"]["page"]["$value"], "{primitive.own.color.surface.page}");
    work.ok("shop", &["sync", "--check"]);
    work.ok("shop", &["check"]);
}

/// Tailwind gives a name in `@theme` its value once, on the page. A light part of a dark page keeps the dark one.
#[test]
fn a_part_of_a_page_with_another_theme_stays_the_same() {
    let work = Work::shop("parts");
    let color = |v: Value, place: &str| json!({ "$type": "color", "$value": v, "$extensions": { "dev.strictnull.trueline": { "tailwind": place } } });
    let text = |file: &str, v: Value| work.edit(file, |d| d["color"]["text"]["default"] = json!({ "$type": "color", "$value": v }));
    let no_text = |file: &str| work.edit(file, |d| _ = d["color"]["text"].as_object_mut().unwrap().shift_remove("default"));
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["custom"] = json!({ "ink": color(gray(0.2), "none"), "color-ink": color(json!("{custom.ink}"), "inline") }));
    work.edit(&format!("shop/{DARK}"), |d| d["custom"] = json!({ "ink": color(gray(0.9), "none") }));
    text(&format!("shop/{SEMANTIC}"), json!("{custom.ink}"));
    no_text(&format!("shop/{DARK}"));
    work.ok("shop", &["sync"]);
    // There the text reads the one that would stand in `@theme` here.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["custom"] = json!({ "color-ink": { "$type": "color", "$value": gray(0.3) } }));
    text(&format!("brand/{SEMANTIC}"), json!("{custom.color-ink}"));
    no_text(&format!("brand/{DARK}"));
    // And here the dark file says once more what a name reads, so that it counts in a dark part too.
    let quiet = |v: Value| color(v, "none");
    for (file, raw, repeats) in [(format!("shop/{SEMANTIC}"), 0.4, true), (format!("shop/{DARK}"), 0.6, true), (format!("brand/{SEMANTIC}"), 0.4, true), (format!("brand/{DARK}"), 0.6, false)] {
        work.edit(&file, |d| {
            d["custom"]["hush"] = json!({ "$type": "color", "$value": gray(raw) });
            if repeats {
                d["custom"]["quiet"] = quiet(json!("{custom.hush}"));
            }
        });
    }
    work.ok("shop", &["sync"]);
    let shown = || Cascade::read(&[&work.css("shop")]);
    let before = shown();
    work.ok("shop", &["extend", "../brand"]);
    let now = shown();
    assert_eq!(before.rules.keys().filter_map(|name| differs(&before, &now, name)).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn an_app_without_a_dark_theme_does_not_get_one() {
    let work = Work::shop("light");
    work.edit(&format!("shop/{RESOLVER}"), |d| {
        d["modifiers"].as_object_mut().unwrap().shift_remove("theme");
        d["resolutionOrder"].as_array_mut().unwrap().retain(|r| r["$ref"] != "#/modifiers/theme");
    });
    fs::remove_file(work.0.join("shop").join(DARK)).unwrap();
    work.ok("shop", &["sync"]);
    copy(&work.0.join("shop"), &work.0.join("taker"));
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("../brand also has dark, which this project did not have.") && said.contains("in design/tokens/modes/dark.json keep the look"), "{said}");
    // `dark:` in a class still follows the setting of the computer.
    let selectors = work.json(&format!("shop/{RESOLVER}"))["modifiers"]["theme"]["$extensions"]["dev.strictnull.trueline"]["selectors"].clone();
    assert_eq!(selectors, json!({ "dark": "@media (prefers-color-scheme: dark)" }));
    assert!(!work.css("shop").contains("@custom-variant dark"));
    let page = work.shows("shop", "--background");
    assert!(page.iter().all(|v| *v == page[0]), "{page:?}");
    // The advice to follow the shared design there.
    work.write(&format!("shop/{DARK}"), "{}");
    work.ok("shop", &["sync"]);
    let page = work.shows("shop", "--background");
    assert!(page.iter().any(|v| *v != page[0]), "{page:?}");
    // With --replace it gets one, and it is on where the shared design says, and not for everyone with a dark computer.
    work.commit("taker", "one");
    let said = work.ok("taker", &["extend", "../brand", "--replace"]);
    assert!(said.contains("../brand also has dark, which this project did not have. `.dark` switches it on, and `dark:` in the code follows that now."), "{said}");
    assert!(said.contains("No value changes.") && !work.css("taker").contains("prefers-color-scheme"), "{said}");
    let report: Value = serde_json::from_str(&work.run("taker", &["diff", "HEAD", "--json"]).1).unwrap();
    assert_eq!((&report["new_modes"], &report["changed"]), (&json!(["light theme", "dark theme"]), &json!([])));
}

#[test]
fn what_switches_a_mode_on_stays_the_same() {
    let work = Work::shop("selector");
    work.edit(&format!("shop/{RESOLVER}"), |d| {
        d["modifiers"]["theme"]["$extensions"]["dev.strictnull.trueline"]["selectors"] = json!({ "dark": "[data-look=\"night\"]" });
    });
    work.ok("shop", &["sync"]);
    let css = work.css("shop");
    work.ok("shop", &["extend", "../brand"]);
    assert_eq!(work.css("shop"), css);
    let theme = work.json(&format!("shop/{RESOLVER}"))["modifiers"]["theme"].clone();
    assert_eq!(theme, json!({ "contexts": {}, "$extensions": { "dev.strictnull.trueline": { "selectors": { "dark": "[data-look=\"night\"]" } } } }));
}

#[test]
fn a_shared_name_that_tailwind_has_too_does_not_change_the_app() {
    let work = Work::shop("tailwind");
    work.write("shop/node_modules/tailwindcss/theme.css", "@theme default { --radius-2xl: 1rem; --text-xs: 0.75rem; --text-xs--line-height: calc(1 / 0.75); }");
    work.write("shop/src/card.tsx", "export const Card = () => <p className=\"rounded-2xl rounded-badge max-w-prose\">Hello</p>;\n");
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["2xl"] = json!({ "$value": rem(1.25) });
        d["radius"]["badge"] = json!({ "$value": rem(1.25) });
        d["text"] = json!({ "xs": { "$type": "typography", "$value": {
            "fontFamily": "{font.family.sans}", "fontSize": rem(0.7), "fontWeight": 400, "lineHeight": 1.5, "letterSpacing": rem(0.0)
        } } });
    });
    let said = work.fails("shop", &["extend", "../brand"]);
    assert!(said.contains("names in the stylesheet of this app would get the value of ../brand") && said.contains("--text-xs is 0.75rem"), "{said}");
    // What it says to do works.
    assert!(said.contains("To keep them, add their names to `keep`, under `targets` in design/trueline.json"), "{said}");
    let kept = Work::new("tailwind-kept");
    copy(&work.0, &kept.0);
    let names: Vec<&str> = said.lines().filter_map(|l| l.trim().strip_prefix("--")).map(|l| l.split(' ').next().unwrap()).collect();
    assert_eq!(names, ["text-xs", "text-xs--font-family", "text-xs--font-weight", "text-xs--letter-spacing", "text-xs--line-height"]);
    kept.edit(&format!("shop/{SETTINGS}"), |d| d["targets"][0]["keep"] = names.iter().map(|n| format!("--{n}")).collect());
    kept.ok("shop", &["extend", "../brand"]);
    assert_eq!(kept.shows("shop", "--text-xs"), [""; 0]);
    let said = kept.ok("shop", &["check"]);
    assert!(!said.contains("token-override") && !kept.css("shop").contains("text-xs"), "{said}");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d.as_object_mut().unwrap().shift_remove("text"));
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("1 token is new in this project, to keep what the app has from Tailwind") && said.contains("radius.2xl: 1rem here, 1.25rem there"), "{said}");
    assert!(said.contains("These did nothing in the code until now, and ../brand gives them a meaning. Look at them:\n    rounded-badge in src/card.tsx"), "{said}");
    assert_eq!((work.shows("shop", "--radius-2xl"), work.shows("shop", "--radius-badge")), (vec!["1rem".into()], vec!["1.25rem".into()]));
}

/// There a class can have the value of Tailwind itself, while the variable with that name does not exist.
#[test]
fn classes_of_tailwind_3_keep_their_values() {
    let work = Work::new("three");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tailwind3"), &work.0.join("old"));
    work.ok("old", &["init"]);
    work.ok("old", &["share", "../brand"]);
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["3xl"] = json!({ "$value": rem(1.0) });
        d["radius"]["badge"] = json!({ "$value": rem(0.25) });
    });
    work.write("old/src/card.tsx", "export const Card = () => <p className=\"rounded-3xl rounded-badge\" />;\n");
    let said = work.ok("old", &["extend", "../brand"]);
    assert!(said.contains("1 token is new in this project, to keep what the app has from Tailwind or its own stylesheet:\n    radius.3xl: 1.5rem here, 1rem there"), "{said}");
    assert!(said.contains("and ../brand gives them a meaning. Look at them:\n    rounded-badge in src/card.tsx\n"), "{said}");
    assert!(!said.contains("Only the tokens were compared"), "{said}");
    assert!(work.read("old/src/index.css").contains("--radius-3xl: 1.5rem;"));
    let preset = work.read("old/trueline.preset.cjs");
    assert!(preset.contains("badge: \"var(--radius-badge)\"") && !preset.contains("3xl"), "Tailwind has that value itself: {preset}");
    work.ok("old", &["sync", "--check"]);
}

#[test]
fn something_odd_in_a_token_stops_nothing() {
    let work = Work::shop("odd");
    let page = json!({ "$type": "color", "$value": gray(0.7), "$extensions": { "dev.strictnull.trueline": [] } });
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["color"]["surface"]["page"] = page.clone());
    work.ok("shop", &["sync"]);
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("1 value of this project stays, because ../brand has something else:\n    color.surface.page: "), "{said}");
    assert_eq!(work.json(&format!("shop/{SEMANTIC}"))["color"]["surface"], json!({ "page": page }));
}
