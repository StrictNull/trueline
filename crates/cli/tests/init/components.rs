//! `trueline add`, `new` and `export`.

use super::App;
use serde_json::{Value, json};
use std::fs;
use std::process::Command;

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
