//! Changes in the shared design, and its copy in the project.

use super::{DARK, RESOLVER, SEMANTIC, SETTINGS, Work, gray, rem};
use serde_json::json;
use std::fs;
use std::io::Write;

#[test]
fn a_change_in_the_shared_design_arrives_with_sync() {
    let work = Work::shop("arrives");
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(2.0));
    work.ok("shop", &["sync"]);
    work.ok("shop", &["extend", "../brand"]);
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["radius"]["card"]["$value"] = rem(3.0);
        d["radius"]["control"]["$value"] = rem(0.125);
        d["color"]["surface"]["page"]["$value"] = gray(0.97);
    });
    work.edit(&format!("brand/{DARK}"), |d| d["color"]["surface"]["page"]["$value"] = gray(0.11));
    let said = work.fails("shop", &["sync", "--check"]);
    assert!(said.contains("design/shared/brand is not the same as ../brand") && said.contains("Run `trueline sync`"), "{said}");
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("design/shared/brand is out of date, and is copied again from ../brand") && said.contains("/trueline.css is out of date"), "{said}");
    assert_eq!((work.shows("shop", "--radius-card"), work.shows("shop", "--radius-control")), (vec!["2rem".into()], vec!["0.125rem".into()]));
    // The page is what the brand says in both themes. An own value for light leaves dark alone.
    let page = || work.shows("shop", "--background");
    let shared = page();
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["color"]["surface"]["page"] = json!({ "$type": "color", "$value": gray(0.95) }));
    work.ok("shop", &["sync"]);
    let own = page();
    assert!(own.contains(&"oklch(0.95 0 0)".to_string()) && !own.contains(&shared[0]), "{own:?}");
    assert!(own.contains(&"oklch(0.11 0 0)".to_string()), "{own:?}");
    work.ok("shop", &["sync", "--check"]);

    // A file that the shared design does not have any more goes from the copy too.
    work.edit(&format!("brand/{RESOLVER}"), |d| d["modifiers"]["motion"]["contexts"]["reduced"] = json!([]));
    fs::remove_file(work.0.join("brand/design/tokens/modes/reduced-motion.json")).unwrap();
    work.ok("shop", &["sync"]);
    assert!(!work.there("shop/design/shared/brand/tokens/modes/reduced-motion.json"));
    work.ok("shop", &["check"]);
}

#[test]
fn tokens_that_the_shared_design_drops() {
    let work = Work::shop("drops");
    work.edit(&format!("brand/{SEMANTIC}"), |d| {
        d["primitive"]["promo"] = json!({ "$type": "color", "$value": gray(0.5) });
        d["custom"] = json!({ "promo": { "$value": "{primitive.promo}" }, "sale": { "$value": "{primitive.promo}" } });
    });
    work.ok("shop", &["extend", "../brand"]);
    let drop = |name: &str| work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d["custom"].as_object_mut().unwrap().shift_remove(name));
    drop("sale");
    let said = work.ok("shop", &["sync"]);
    assert!(said.ends_with("\n1 token is gone: custom.sale. `trueline diff HEAD` shows what changed, and `trueline check` finds code that still uses it.\n"), "{said}");
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    // A value of the project refers to one that went.
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["custom"] = json!({ "own": { "$value": "{primitive.promo}" } }));
    work.ok("shop", &["sync"]);
    drop("promo");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d["primitive"].as_object_mut().unwrap().shift_remove("promo"));
    // Nothing changes until that is repaired, so the project goes on with the design that it has.
    let said = work.fails("shop", &["sync"]);
    let help = "custom.own: points to primitive.promo, which does not exist\nThe shared design does not have it, or not any more. Change \
this value in design/tokens, and run `trueline sync` again";
    assert!(said.contains(help), "{said}");
    work.ok("shop", &["check"]);
    work.edit(&format!("shop/{SEMANTIC}"), |d| d["custom"]["own"] = json!({ "$type": "color", "$value": gray(0.5) }));
    work.ok("shop", &["sync"]);
    // Without the design itself nothing of it is left, also no empty folder.
    work.edit(&format!("shop/{SETTINGS}"), |d| _ = d.as_object_mut().unwrap().shift_remove("extends"));
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("design/shared/brand is removed") && said.contains(" tokens are gone: ") && said.contains(" more. `trueline diff HEAD`"), "{said}");
    assert!(!work.there("shop/design/shared"));
}

#[test]
fn a_computer_without_the_source_uses_the_copy() {
    let work = Work::shop("absent");
    work.ok("shop", &["extend", "../brand"]);
    fs::rename(work.0.join("brand"), work.0.join("elsewhere")).unwrap();
    let before = work.files("shop");
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("../brand is not on this computer, so its copy in design/shared/brand was used."), "{said}");
    let said = work.ok("shop", &["sync", "--check"]);
    assert!(said.contains("only its copy in design/shared/brand was checked") && said.contains("Everything is up to date."), "{said}");
    work.ok("shop", &["check"]);
    assert_eq!(work.files("shop"), before);

    fs::remove_dir_all(work.0.join("shop/design/shared")).unwrap();
    let said = work.fails("shop", &["sync"]);
    assert!(said.contains("../brand is not on this computer, and design/shared/brand is missing. Take the copy back from git"), "{said}");
    assert!(work.fails("shop", &["sync", "--check"]).contains("design/shared/brand is missing"));
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("generated-stale") && said.contains("This copy from the shared design ../brand is missing"), "{said}");
    let said = work.fails("shop", &["diff"]);
    assert!(said.contains("the copy of ../brand in design/shared/brand is missing. `trueline sync` makes it again"), "{said}");
}

/// One thing to do, and nothing that is only wrong because of it. The names of the components are known all the same.
#[test]
fn a_design_that_cannot_be_read_is_one_finding() {
    let work = Work::shop("one-finding");
    work.ok("shop", &["add", "field", "input"]);
    work.write("shop/src/name.tsx", "import { Field, FieldLabel } from \"./components/ui/field\";\nimport { Input } from \"./components/ui/input\";\n\n\
export const Name = () => (\n  <Field>\n    <FieldLabel>Name</FieldLabel>\n    <Input />\n  </Field>\n);\n");
    let tokens = work.read("shop/design/tokens/semantic.json");
    work.write("shop/design/tokens/semantic.json", &tokens.replacen(": {", ": {{", 1));
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("1 blocking: token-invalid 1\n"), "{said}");
    work.write("shop/design/tokens/semantic.json", &tokens);

    work.ok("shop", &["extend", "../brand"]);
    work.ok("shop", &["check"]);
    // As after a clone of a project that does not keep its copies in git.
    fs::rename(work.0.join("shop/design/shared"), work.0.join("elsewhere")).unwrap();
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("1 blocking: generated-stale 1\n"), "{said}");
    assert!(said.contains("Theme contrast was not measured, because the copy of the shared design is missing. See generated-stale."), "{said}");
}

#[test]
fn a_copy_that_was_edited_is_found_and_put_back() {
    let work = Work::shop("edited");
    work.ok("shop", &["extend", "../brand"]);
    let copy = "shop/design/shared/brand/tokens/semantic.json";
    let (right, after) = (work.read(copy), work.files("shop"));
    work.edit(copy, |d| d["radius"]["card"]["$value"] = rem(9.0));
    let said = work.fails("shop", &["sync", "--check"]);
    assert!(said.contains("design/shared/brand/tokens/semantic.json was edited by hand"), "{said}");
    assert!(said.contains("Make the change in the shared design, or give this app its own value"), "{said}");
    let said = work.fails("shop", &["check"]);
    assert!(said.contains("generated-edited") && said.contains("is a copy from the shared design ../brand"), "{said}");
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("was edited by hand, and is copied again from ../brand"), "{said}");
    assert_eq!(work.read(copy), right);
    assert_eq!(work.files("shop"), after);
    // Without the source nobody can put it back.
    fs::rename(work.0.join("brand"), work.0.join("elsewhere")).unwrap();
    work.edit(copy, |d| d["radius"]["card"]["$value"] = rem(9.0));
    assert!(work.fails("shop", &["sync"]).contains("tokens/semantic.json was edited by hand. Take the copy back from git"));
}
