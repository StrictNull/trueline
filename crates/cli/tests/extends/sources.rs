//! Designs from git, npm and a folder.

use super::{DARK, LOCK, RESOLVER, SEMANTIC, SETTINGS, Work, copy, gray, rem};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::Command;

#[test]
fn a_design_from_a_tag_in_git() {
    let work = Work::shop("git");
    let first = work.commit("brand", "v1");
    let (one, two) = (work.address("brand", "v1"), work.address("brand", "v2"));
    let css = work.css("shop");
    let said = work.ok("shop", &["extend", &one]);
    assert!(said.contains(&format!("This project builds on {one} now.")), "{said}");
    assert_eq!(work.css("shop"), css);
    let lock = || work.json(&format!("shop/{LOCK}"))["shared"]["brand"].clone();
    assert_eq!((&lock()["source"], &lock()["commit"]), (&json!(one), &json!(first)));

    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.125));
    let second = work.commit("brand", "v2");
    // The settings still say v1, so nothing is asked and nothing changes.
    fs::rename(work.0.join("brand"), work.0.join("away")).unwrap();
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([two]));
    let said = work.fails("shop", &["sync", "--check"]);
    assert!(said.contains(&format!("design/shared/brand is a copy of {one}")), "{said}");
    assert!(work.fails("shop", &["check"]).contains("and this copy is of another one. Run `trueline sync`."));
    assert!(work.fails("shop", &["sync"]).contains(&format!("git cannot get {two}")));
    fs::rename(work.0.join("away"), work.0.join("brand")).unwrap();
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains(&format!("design/shared/brand is a copy of {one}, and is copied again from {two}")), "{said}");
    assert_eq!((&lock()["commit"], work.shows("shop", "--radius-control")), (&json!(second), vec!["0.125rem".to_string()]));
    work.ok("shop", &["sync", "--check"]);

    // Someone moves the tag. Nobody notices until the copy has to be made again, and then it is said.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.75));
    work.git("brand", &["tag", "-d", "v2"]);
    let third = work.commit("brand", "v2");
    assert_eq!(work.ok("shop", &["sync"]), "Everything is up to date.\n");
    fs::remove_file(work.0.join("shop/design/shared/brand/tokens/primitive.json")).unwrap();
    let said = work.ok("shop", &["sync"]);
    assert!(said.contains("primitive.json is missing, and is copied again from"), "{said}");
    assert!(said.contains(&format!("Someone moved that tag. It was the commit {second}, and it is {third} now.")), "{said}");

    // Only a tag stays what it is.
    work.git("brand", &["branch", "next"]);
    for name in ["next", "main", "v3"] {
        work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([work.address("brand", name)]));
        let said = work.fails("shop", &["sync"]);
        assert!(said.contains(&format!("there is no tag called `{name}`")) && said.contains("Push the tag there first, or check its name."), "{said}");
        assert!(said.contains("A branch does not work here"), "{said}");
    }
    // A tag with a message is a tag too.
    work.git("brand", &["tag", "-a", "v4", "-m", "Four"]);
    work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([work.address("brand", "v4")]));
    work.ok("shop", &["sync"]);
    assert_eq!(lock()["commit"], third);
}

/// Every message here has to be enough for the next step.
#[test]
fn the_daily_work_of_a_team() {
    let work = Work::shop("team");
    work.commit("brand", "v1");
    let said = work.ok("shop", &["extend", &work.address("brand", "v1")]);
    let next = "After a change there, give it a new tag, write that tag in design/trueline.json here, and run `trueline sync`.";
    assert!(said.ends_with(&format!("{next}\n")), "{said}");
    work.commit("shop", "start");
    let corner = |file: &str, name: &str| work.edit(file, |d| d["radius"][name] = json!({ "$type": "dimension", "$value": rem(0.125) }));

    // Two people each give the app a value of its own.
    work.git("shop", &["checkout", "-q", "-b", "cards"]);
    corner(&format!("shop/{SEMANTIC}"), "card");
    work.ok("shop", &["sync"]);
    work.ok("shop", &["add", "button"]);
    work.commit("shop", "cards");
    work.git("shop", &["checkout", "-q", "main"]);
    // The first one forgets that the resolver file has to name a file for dark.
    work.write(&format!("shop/{DARK}"), &json!({ "color": { "surface": { "page": { "$type": "color", "$value": gray(0.3) } } } }).to_string());
    let own = r#""modifiers": { "theme": { "contexts": { "dark": [{ "$ref": "tokens/modes/dark.json" }] } } }"#;
    for args in [&["sync"][..], &["sync", "--check"]] {
        let said = work.ok("shop", args);
        let why = format!("{DARK} does nothing, because {RESOLVER} does not name it. Add this there: `{own}`\n");
        assert!(said.starts_with(&why), "{said}");
    }
    work.edit(&format!("shop/{RESOLVER}"), |d| d["modifiers"] = serde_json::from_str::<Value>(&format!("{{ {own} }}")).unwrap()["modifiers"].clone());
    let said = work.ok("shop", &["sync"]);
    assert!(!said.contains("does nothing") && work.shows("shop", "--background").contains(&"oklch(0.3 0 0)".to_string()), "{said}");
    work.ok("shop", &["add", "badge"]);
    work.commit("shop", "dark");

    // Both changed the generated files and the lock file.
    let merge = Command::new("git").args(["merge", "-q", "cards"]).current_dir(work.0.join("shop")).output().unwrap();
    assert!(!merge.status.success() && work.read(&format!("shop/{LOCK}")).contains("<<<<<<< "));
    let help = "git left a conflict in design/lock.json. Keep either side, such as with `git checkout --theirs design/lock.json`, and run \
`trueline sync`. When a branch added components, run `trueline add` with their names too";
    for args in [&["sync"][..], &["sync", "--check"], &["check"], &["diff"]] {
        assert!(work.fails("shop", args).contains(help), "{args:?}");
    }
    work.git("shop", &["checkout", "--theirs", LOCK]);
    work.ok("shop", &["sync"]);
    work.ok("shop", &["add", "badge", "button"]);
    let added = work.json(&format!("shop/{LOCK}"))["components"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(added, ["badge", "button"]);
    assert_eq!(work.ok("shop", &["sync", "--check"]), "Everything is up to date.\n");
    assert!(work.files("shop").iter().all(|(file, text)| !text.contains("<<<<<<< ") || panic!("{file}")));
    assert!(work.shows("shop", "--background").contains(&"oklch(0.3 0 0)".to_string()));
    assert_eq!(work.shows("shop", "--radius-card"), ["0.125rem"]);
    work.ok("shop", &["check"]);
}

/// A script stands in for ssh. It runs what git asks for on this computer.
#[cfg(unix)]
#[test]
fn a_design_over_ssh() {
    let work = Work::shop("ssh");
    work.commit("brand", "v1");
    work.git("", &["clone", "-q", "--bare", "brand", "brand.git"]);
    let folder = work.0.canonicalize().unwrap().display().to_string();
    work.write("ssh.sh", &format!("echo \"$*\" >> '{folder}/asked'\nfor last; do :; done\ncd '{folder}' && exec sh -c \"$last\"\n"));
    for (app, address, asked) in [
        ("one", "git@localhost:brand.git#v1".to_string(), "git@localhost git-upload-pack 'brand.git'".to_string()),
        ("two", format!("ssh://git@localhost:2222{folder}/brand.git#v1"), format!("-p 2222 git@localhost git-upload-pack '{folder}/brand.git'")),
    ] {
        fs::create_dir(work.0.join(app)).unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_trueline"));
        run.args(["extend", &address, "--to", "css", "--folder", "styles"]).current_dir(work.0.join(app));
        let out = run.env("GIT_SSH_COMMAND", format!("sh '{folder}/ssh.sh'")).env("GIT_SSH_VARIANT", "ssh").output().unwrap();
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).to_string();
        assert!(said.contains(&format!("This project follows {address} now")), "{said}");
        assert!(work.read("asked").trim().ends_with(&asked), "{}", work.read("asked"));
        work.ok(app, &["sync", "--check"]);
    }
}

#[test]
fn a_design_from_an_npm_package() {
    let work = Work::shop("npm");
    // The app is in a folder of a larger repository, which has the packages.
    fs::create_dir_all(work.0.join("mono/apps")).unwrap();
    fs::rename(work.0.join("shop"), work.0.join("mono/apps/shop")).unwrap();
    let package = "mono/node_modules/@acme/design";
    let install = |version: &str| {
        let _ = fs::remove_dir_all(work.0.join(package));
        copy(&work.0.join("brand"), &work.0.join(package));
        work.write(&format!("{package}/package.json"), &json!({ "name": "@acme/design", "version": version }).to_string());
    };
    let shop = "mono/apps/shop";
    let said = work.fails(shop, &["extend", "@acme/design"]);
    assert!(said.contains("@acme/design is not installed here") && said.contains("Install it with the package manager"), "{said}");
    install("1.0.0");
    work.ok(shop, &["extend", "@acme/design"]);
    let lock = || work.json(&format!("{shop}/{LOCK}"))["shared"]["acme-design"].clone();
    assert_eq!((&lock()["source"], &lock()["version"]), (&json!("@acme/design"), &json!("1.0.0")));
    assert!(work.there(&format!("{shop}/design/shared/acme-design/tokens/semantic.json")));
    // A package can have more in it than a design, so a new version is not always another design.
    install("1.0.1");
    assert_eq!(work.ok(shop, &["sync", "--check"]), "Everything is up to date.\n");
    assert_eq!(work.ok(shop, &["sync"]), "Everything is up to date.\n");
    assert_eq!(lock()["version"], "1.0.1");
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["control"]["$value"] = rem(0.125));
    install("1.1.0");
    assert!(work.fails(shop, &["sync", "--check"]).contains("design/shared/acme-design is not the same as @acme/design"));
    work.ok(shop, &["sync"]);
    assert_eq!((&lock()["version"], work.shows(shop, "--radius-control")), (&json!("1.1.0"), vec!["0.125rem".to_string()]));
    fs::remove_dir_all(work.0.join("mono/node_modules")).unwrap();
    assert!(work.ok(shop, &["sync"]).contains("@acme/design is not installed here"));
    work.ok(shop, &["check"]);
}

#[test]
fn a_design_that_builds_on_another_one() {
    let work = Work::shop("chain");
    // `event` is a brand of its own on top of `brand`, and the shop follows only `event`.
    work.ok("shop", &["extend", "../brand"]);
    work.ok("shop", &["share", "../designs/event"]);
    let settings = work.json(&format!("designs/event/{SETTINGS}"));
    assert_eq!(settings, json!({ "name": "event", "extends": ["../../brand"], "targets": [] }));
    work.ok("designs/event", &["sync", "--check"]);
    work.edit(&format!("designs/event/{SEMANTIC}"), |d| d["radius"] = json!({ "control": { "$type": "dimension", "$value": rem(0.125) } }));
    work.ok("designs/event", &["check"]);
    work.app("other");
    work.ok("other", &["extend", "../designs/event", "--replace"]);
    let copied = work.names("other/design/shared");
    assert!(copied.contains(&"event/shared/brand/tokens/semantic.json".to_string()) && copied.iter().all(|f| f.starts_with("event/")), "{copied:?}");
    assert_eq!(work.shows("other", "--radius-control"), ["0.125rem"]);
    // A change at the start of the chain has to go through the design in between.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(0.25));
    assert_eq!(work.ok("other", &["sync"]), "Everything is up to date.\n");
    work.ok("designs/event", &["sync"]);
    work.ok("other", &["sync"]);
    assert_eq!(work.shows("other", "--radius-card"), ["0.25rem"]);
    work.ok("other", &["check"]);
    // Someone names another design in between, and forgets `sync` there.
    fs::rename(work.0.join("brand"), work.0.join("brand-2")).unwrap();
    work.edit(&format!("designs/event/{SETTINGS}"), |d| d["extends"] = json!(["../../brand-2"]));
    work.edit(&format!("designs/event/{LOCK}"), |d| {
        let copy = d["shared"]["brand"].clone();
        d["shared"] = json!({ "brand-2": copy });
    });
    fs::rename(work.0.join("designs/event/design/shared/brand"), work.0.join("designs/event/design/shared/brand-2")).unwrap();
    let help = "the copy of ../../brand-2 in design/shared/brand-2 is not the one that its settings name. Run `trueline sync` in that design first";
    assert!(work.fails("other", &["sync"]).contains(&format!("the shared design ../designs/event cannot be used, because {help}")));
    assert!(work.fails("designs/event", &["share", "../party"]).contains(help));
    work.ok("designs/event", &["sync"]);
    work.ok("other", &["sync"]);
}

#[test]
fn two_designs_at_once() {
    let work = Work::shop("two");
    let small = |name: &str, value: f64| {
        work.write(&format!("{name}/{SETTINGS}"), &json!({ "name": name, "targets": [] }).to_string());
        work.write(&format!("{name}/{RESOLVER}"), &json!({
            "version": "2025-10-01",
            "sets": { "season": { "sources": [{ "$ref": "season.json" }] } },
            "resolutionOrder": [{ "$ref": "#/sets/season" }]
        }).to_string());
        work.write(&format!("{name}/design/season.json"), &json!({
            "radius": { "$type": "dimension", "card": { "$value": rem(value) }, name: { "$value": rem(value) } }
        }).to_string());
    };
    small("summer", 1.5);
    small("winter", 0.0);
    work.ok("shop", &["extend", "../brand"]);
    let css = work.css("shop");
    let said = work.ok("shop", &["extend", "../summer"]);
    assert!(said.contains("radius.card: 0.875rem here, 1.5rem there"), "{said}");
    assert!(said.contains("1 token comes from ../summer. One of them is new here."), "{said}");
    assert_eq!(work.shows("shop", "--radius-card"), ["var(--radius-xl)"]);
    assert_eq!(work.css("shop").lines().filter(|l| !css.contains(*l)).collect::<Vec<_>>(), ["  --radius-summer: 1.5rem;"]);
    // Without a value of its own the app follows the last one that has it.
    work.write(&format!("shop/{SEMANTIC}"), "{}");
    let card = |extends: Value| {
        work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = extends.clone());
        (work.ok("shop", &["sync"]), work.shows("shop", "--radius-card").remove(0))
    };
    assert_eq!(card(json!(["../brand", "../summer", "../winter"])).1, "0rem");
    assert_eq!(card(json!(["../brand", "../winter", "../summer"])).1, "1.5rem");
    // A design that is gone from the settings goes from the project, except for what someone changed.
    work.edit("shop/design/shared/winter/season.json", |d| d["mine"] = json!({}));
    let (said, value) = card(json!(["../brand", "../summer"]));
    assert!(said.contains("design/shared/winter is removed, because no design in `extends` has that name"), "{said}");
    assert!(said.contains("design/shared/winter/season.json was edited by hand, so it stays. Remove it when you do not need it."), "{said}");
    assert_eq!((value.as_str(), work.names("shop/design/shared/winter")), ("1.5rem", vec!["season.json".to_string()]));
    let (_, value) = card(json!(["../brand"]));
    assert_eq!((value.as_str(), work.there("shop/design/shared/summer")), ("var(--radius-xl)", false));
    assert_eq!(work.json(&format!("shop/{LOCK}"))["shared"].as_object().unwrap().len(), 1);
    work.ok("shop", &["sync", "--check"]);
}
