//! Building on a design that is there already.

use super::{DARK, LOCK, MORE, RESOLVER, SEMANTIC, SETTINGS, Work, gray, rem};
use serde_json::{Value, json};
use std::io::Write;

#[test]
fn an_app_with_the_same_design_has_nothing_of_its_own_left() {
    let work = Work::new("same");
    work.app("shop");
    let before = work.files("shop");
    let said = work.ok("shop", &["share", "../brand"]);
    assert_eq!(work.files("shop"), before, "the app that shares its design does not change");
    assert!(said.contains("Put ../brand in git") && said.contains("`trueline extend ../brand` in every project"), "{said}");
    assert!(said.contains("`trueline extend https://git.acme.com/brand.git#v1.0.0`"), "{said}");
    assert_eq!(work.json(&format!("brand/{SETTINGS}")), json!({ "name": "brand", "targets": [] }));
    assert!(work.fails("shop", &["share", "../brand"]).contains("../brand has a design already"));
    assert!(work.ok("brand", &["check"]).contains("0 blocking"));

    let checked = work.ok("shop", &["check"]);
    let dry = work.ok("shop", &["extend", "../brand", "--dry-run"]);
    assert_eq!(work.files("shop"), before);
    let said = work.ok("shop", &["extend", "../brand"]);
    for text in ["come from ../brand.\n", "Every value is the same as before, in all 16 combinations of modes.", "The words come from ../brand too"] {
        assert!(said.contains(text) && dry.contains(text), "{text} is not in {said}");
    }
    let after = work.files("shop");
    let own: Vec<&str> = after.keys().filter(|f| !before.contains_key(*f)).map(String::as_str).collect();
    let copied: Vec<String> = work.names("brand").iter().filter_map(|f| f.strip_prefix("design/")).filter(|f| !f.ends_with("trueline.json") && *f != "lock.json")
        .map(|f| format!("design/shared/brand/{f}")).collect();
    assert_eq!(own, copied);
    let gone: Vec<&str> = before.keys().filter(|f| !after.contains_key(*f)).map(String::as_str).collect();
    assert_eq!(gone, [
        "design/tokens/modes/compact.json", DARK, MORE, "design/tokens/modes/reduced-motion.json", "design/tokens/primitive.json", "design/voice.yaml",
    ]);
    let changed: Vec<&str> = before.iter().filter(|(f, text)| after.get(*f).is_some_and(|t| t != *text)).map(|(f, _)| f.as_str()).collect();
    assert_eq!(changed, [LOCK, RESOLVER, SEMANTIC, SETTINGS]);
    assert_eq!(work.json(&format!("shop/{SEMANTIC}")), json!({}));
    assert_eq!(work.json(&format!("shop/{RESOLVER}")), json!({
        "version": "2025-10-01",
        "sets": { "semantic": { "sources": [{ "$ref": "tokens/semantic.json" }] } },
        "resolutionOrder": [{ "$ref": "#/sets/semantic" }]
    }));
    assert_eq!(work.json(&format!("shop/{SETTINGS}"))["extends"], json!(["../brand"]));
    let lock = work.json(&format!("shop/{LOCK}"));
    assert_eq!(lock["shared"]["brand"]["source"], "../brand");
    assert!(lock["shared"]["brand"]["files"]["voice.yaml"].is_string() && lock.get("recipe").is_none(), "{lock}");

    assert_eq!(work.ok("shop", &["check"]), checked);
    assert_eq!(work.ok("shop", &["sync", "--check"]), "Everything is up to date.\n");
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    assert_eq!(work.files("shop"), after);
}

#[test]
fn what_differs_stays_in_the_app_per_mode() {
    let work = Work::shop("differs");
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["radius"]["control"]["$value"] = json!("{radius.xl}");
        d["color"]["surface"]["page"]["$value"] = gray(0.99);
        d["custom"]["promo"] = json!({ "$type": "color", "$value": gray(0.4) });
        d["voice"]["$extensions"]["dev.strictnull.trueline"]["tone"] = json!("Loud.");
    });
    work.edit(&format!("shop/{DARK}"), |d| {
        d["color"]["border"]["strong"] = json!({ "$type": "color", "$value": gray(0.61) });
        d["custom"]["promo"] = json!({ "$type": "color", "$value": gray(0.8) });
    });
    work.ok("shop", &["sync"]);
    work.commit("shop", "one");
    let css = work.css("shop");
    // The shared design goes its own way in the meantime.
    work.edit(&format!("brand/{MORE}"), |d| d["color"]["text"]["muted"] = json!({ "$type": "color", "$value": gray(0.1) }));
    work.edit("brand/design/tokens/modes/compact.json", |d| d["radius"]["card"] = json!({ "$type": "dimension", "$value": rem(0.25) }));
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["type"]["display"]["lg"]["$extensions"]["dev.strictnull.trueline"]["fluid"]["min"] = rem(2.0);
        d["opacity"]["disabled"]["$extensions"]["dev.strictnull.trueline"]["unit"] = json!("%");
    });

    let said = work.ok("shop", &["extend", "../brand"]);
    assert_eq!(work.css("shop"), css);
    assert_eq!(work.ok("shop", &["diff", "HEAD"]).lines().count(), 1);
    for text in [
        "radius.control: 0.875rem here, 0.5rem there\n    type.display.lg: Inter 4.5rem/1.05 700 spaced -0.09rem in both, with another `fluid`\n",
        "color.border.strong in dark: #838383 here,", "color.text.muted in more contrast:", "and 1 more\n", "opacity.disabled: 0.5 in both, with another `unit`\n",
        "1 token of this project stays, because it is not in ../brand: custom.promo\n",
    ] {
        assert!(said.contains(text), "{text} is not in {said}");
    }
    let own = work.json(&format!("shop/{SEMANTIC}"));
    assert_eq!(own["radius"]["control"]["$value"], "{radius.xl}", "written as it was");
    assert_eq!(own["opacity"]["disabled"]["$extensions"]["dev.strictnull.trueline"], json!({ "unit": null, "css": "--opacity-disabled" }));
    assert_eq!(own["radius"].as_object().unwrap().keys().filter(|k| !k.starts_with('$')).collect::<Vec<_>>(), ["control"]);
    assert_eq!(own["voice"]["$extensions"]["dev.strictnull.trueline"]["tone"], "Loud.");
    assert!(own.get("icon").is_none(), "{own}");
    let dark = work.json(&format!("shop/{DARK}"));
    assert_eq!(dark["color"]["border"], json!({ "strong": { "$type": "color", "$value": gray(0.61) } }));
    assert_eq!(dark["custom"]["promo"]["$value"], gray(0.8));
    assert!(!work.there("shop/design/tokens/primitive.json") && !work.there("shop/design/tokens/modes/reduced-motion.json"));
    let resolver = work.json(&format!("shop/{RESOLVER}"));
    assert_eq!(resolver["modifiers"].as_object().unwrap().keys().collect::<Vec<_>>(), ["theme", "contrast", "density"]);
    assert_eq!(resolver["modifiers"]["theme"], json!({ "contexts": { "dark": [{ "$ref": "tokens/modes/dark.json" }] } }));
    work.ok("shop", &["sync", "--check"]);
}

/// With some steps of each design, a button that follows the shared one gets a colour of the app under the pointer.
#[test]
fn a_range_of_colours_stays_whole() {
    let work = Work::shop("range");
    let (raw, css) = ("shop/design/tokens/primitive.json", "shop/design/trueline.css");
    let shared = work.read(css);
    work.edit(raw, |d| d["primitive"]["brand"]["700"]["$value"] = gray(0.5));
    let before = work.json(raw)["primitive"]["brand"].clone();
    let said = work.ok("shop", &["extend", "../brand"]);
    assert!(said.contains("  1 range of colours stays whole: primitive.brand. A token that follows the shared design has its colours from it. Take it out of \
design/tokens too, and it has those of ../brand.\n"), "{said}");
    let after = work.json(raw);
    let steps = |v: &Value| v.as_object().unwrap().iter().filter(|(k, _)| !k.starts_with('$')).map(|(k, v)| (k.clone(), v["$value"].clone())).collect::<Vec<_>>();
    assert_eq!(steps(&after["primitive"]["brand"]), steps(&before));
    assert_eq!(after["primitive"].as_object().unwrap().keys().filter(|k| !k.starts_with('$')).collect::<Vec<_>>(), ["brand"], "and no other range");
    // Without it everything has the colours of the shared design.
    work.write(raw, "{}");
    assert_ne!(work.read(css), shared);
    work.ok("shop", &["sync"]);
    assert_eq!(work.read(css), shared);
}

#[test]
fn nothing_goes_without_a_word() {
    let work = Work::shop("notes");
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["color"]["surface"]["page"]["$description"] = json!("Paper, as in our shops");
        d["radius"]["$description"] = json!("Round, like the logo");
        d["radius"]["card"]["$deprecated"] = json!("Use radius.control");
        d["color"]["action"]["primary"]["bg"]["$extensions"]["com.figma"] = json!({ "id": 7 });
        d["primitive"]["campaign"] = json!({ "500": { "$type": "color", "$value": gray(0.5) }, "600": { "$type": "color", "$value": gray(0.4) } });
        // This one has another value here, so it stays with its words.
        d["radius"]["control"] = json!({ "$type": "dimension", "$value": rem(0.125), "$description": "Sharp" });
    });
    work.ok("shop", &["sync"]);
    let some = "  3 notes beside tokens went, such as a `$description`: color.action.primary.bg, color.surface.page, radius.card. Put them in";
    let every = "  5 notes beside tokens went, such as a `$description`: color.action.primary.bg, color.surface.page, radius, radius.card and 1 more. Put";
    let raw = "  2 raw values went, because no token uses them: primitive.campaign.500, primitive.campaign.600. Put them in ../brand if they should stay.\n";
    for (args, notes) in [(&["extend", "../brand", "--replace", "--dry-run"][..], every), (&["extend", "../brand"], some)] {
        let said = work.ok("shop", args);
        assert!(said.contains(notes) && said.contains(raw), "{said}");
    }
    let radius = &work.json(&format!("shop/{SEMANTIC}"))["radius"];
    assert_eq!((&radius["$description"], &radius["control"]["$description"]), (&json!("Round, like the logo"), &json!("Sharp")));
}

#[test]
fn one_of_everything() {
    let work = Work::shop("single");
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["radius"]["card"] = json!({ "$type": "dimension", "$value": rem(2.0), "$description": "Round, like the logo" });
        d["primitive"]["campaign"] = json!({ "500": { "$type": "color", "$value": gray(0.5) } });
    });
    work.ok("shop", &["sync"]);
    let said = work.ok("shop", &["extend", "../brand", "--replace", "--dry-run"]);
    for text in [
        "  1 token gets another value: 1 in every mode. Once the files are written, `trueline diff HEAD` lists it.\n",
        "  1 note beside a token went, such as a `$description`: radius.card. Put it in ../brand if it should stay.\n",
        "  1 raw value went, because no token uses it: primitive.campaign.500. Put it in ../brand if it should stay.\n",
    ] {
        assert!(said.contains(text), "{text} is not in {said}");
    }
}
