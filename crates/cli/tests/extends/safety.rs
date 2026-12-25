//! What stops the command, and what a shared design cannot do.

use super::{LOCK, RESOLVER, SEMANTIC, SETTINGS, Work, copy, gray, rem};
use serde_json::json;
use std::fs;
use std::io::Write;
use std::process::Command;

#[test]
fn reasons_not_to_start() {
    let work = Work::shop("refuse");
    let says = |args: &[&str], text: &str| {
        let said = work.fails("shop", args);
        assert!(said.contains(text), "{text} is not in {said}");
    };
    says(&["extend", "../gone"], "../gone is not on this computer. In the project whose design it should have, `trueline share ../gone` makes one");
    says(&["extend", "../shop"], "it is this project itself, or builds on it");
    says(&["extend", "brand"], "brand is not installed here");
    says(&["extend", "../brand", "--to", "javafx", "--folder", "x"], "this folder has a design already");
    says(&["extend", "../brand", "--to", "javafx"], "--folder");
    // Tokens that another project can use too.
    let resolver = work.read(&format!("shop/{RESOLVER}"));
    copy(&work.0.join("shop/design/tokens"), &work.0.join("all"));
    work.write(&format!("shop/{RESOLVER}"), &resolver.replace("tokens/semantic.json", "../../all/semantic.json"));
    work.ok("shop", &["sync"]);
    says(&["extend", "../brand"], "names ../../all/semantic.json. That is not in the design folder, so another project can use it too");
    says(&["share", "../more"], "`../../all/semantic.json` leads out of the design folder");
    work.write(&format!("shop/{RESOLVER}"), &resolver);
    work.ok("shop", &["sync"]);
    // Another usual mode, so no value can be compared with its own.
    let default = |theme: &str| work.edit(&format!("brand/{RESOLVER}"), |d| d["modifiers"]["theme"]["default"] = json!(theme));
    default("dark");
    says(&["extend", "../brand"], "the usual theme is light here and dark in the shared design");
    let before = work.files("shop");
    work.ok("shop", &["extend", "../brand", "--replace"]);
    assert_eq!(work.shows("shop", "--background")[0], "oklch(1 0 0)", "light stays the usual theme");
    before.iter().for_each(|(path, text)| work.write(&format!("shop/{path}"), text));
    fs::remove_dir_all(work.0.join("shop/design/shared")).unwrap();
    default("light");
    // Dark comes last there, so it wins from more contrast.
    let turn = || work.edit(&format!("brand/{RESOLVER}"), |d| d["resolutionOrder"].as_array_mut().unwrap()[2..].reverse());
    turn();
    let wins = "another mode wins in the shared design. Nothing was written\n    color.border.control in dark with more contrast: #fafafa now, #a1a1a1 there\n";
    says(&["extend", "../brand"], wins);
    says(&["extend", "../brand"], "Give the modes the same order in `resolutionOrder` in design/tokens.resolver.json here and there.");
    turn();
    // Two names in the tokens and one in the stylesheet.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["box"] = json!({ "$value": rem(3.0), "$extensions": { "dev.strictnull.trueline": { "css": "--radius-card" } } }));
    says(&["extend", "../brand"], "radius.card of this project and radius.box of the shared design are both `--radius-card`\n");
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["box"] = json!({ "$value": "{radius.nowhere}" }));
    says(&["extend", "../brand"], "the shared design ../brand cannot be used, because the tokens have a problem");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d["radius"].as_object_mut().unwrap().shift_remove("box"));
    // One class for two colours.
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["custom"] = json!({ "color-primary": { "$type": "color", "$value": gray(0.4) } }));
    says(&["extend", "../brand"], "color.action.primary.bg of this project and custom.color-primary of the shared design are both `--color-primary`\n");
    work.edit(&format!("brand/{SEMANTIC}"), |d| _ = d.as_object_mut().unwrap().shift_remove("custom"));
    // One name that means something else here. The app has a value for both tokens, and one of them is its own.
    let own = work.read(&format!("shop/{SEMANTIC}"));
    work.edit(&format!("shop/{SEMANTIC}"), |d| {
        d["color"]["action"]["ghost"]["bg-hover"]["$extensions"] = json!({ "dev.strictnull.trueline": { "css": "--quiet" } });
        d["custom"]["accent"] = json!({ "$type": "color", "$value": gray(0.4), "$extensions": { "dev.strictnull.trueline": { "css": "--accent" } } });
    });
    work.ok("shop", &["sync"]);
    let clash = "Nothing was written\n    custom.accent of this project and color.action.ghost.bg-hover of the shared design are both `--accent`\n\
To take the shared one, remove the token of this project from design/tokens. To keep both, give one another name in CSS";
    says(&["extend", "../brand", "--replace"], clash);
    work.edit(&format!("shop/{SEMANTIC}"), |d| _ = d["custom"].as_object_mut().unwrap().shift_remove("accent"));
    work.ok("shop", &["extend", "../brand", "--replace", "--dry-run"]);
    work.write(&format!("shop/{SEMANTIC}"), &own);
    work.ok("shop", &["sync"]);

    work.ok("shop", &["extend", "../brand"]);
    says(&["extend", "../brand"], "this project builds on ../brand already. `trueline sync` gets what changed there");
    says(&["extend", "../brand", "--replace"], "already. To take its values, remove your own from design/tokens and run `trueline sync`");
    says(&["extend", "../other/brand"], "write ../other/brand in design/trueline.json instead, and run `trueline sync`");
    says(&["restyle", "poster"], "../brand");
    // Around in a circle.
    let said = work.fails("brand", &["extend", "../shop"]);
    assert!(said.contains("it is this project itself, or builds on it"), "{said}");
}

/// What stops a command stops it before it writes anything, so the design in the project never changes by half.
#[test]
fn a_command_that_stops_has_changed_nothing() {
    let work = Work::shop("stops");
    work.app("other");
    work.edit("other/package.json", |d| {
        for name in ["clsx", "tailwind-merge"] {
            d["dependencies"][name] = json!("^3.0.0");
        }
    });
    work.write("other/src/lib/trueline.ts", "export const mine = 1;\n");
    let want = "src/lib/trueline.ts exists already, and Trueline writes a file with that name. Rename yours and try again";
    for args in [&["extend", "../brand"][..], &["restyle", "poster"], &["restyle", "poster", "--dry-run"], &["add", "badge"]] {
        let said = work.fails("other", args);
        assert!(said.contains(&format!("{want}. Nothing was written")), "{args:?}: {said}");
    }
    // This one can have copied a shared design before.
    assert!(work.fails("other", &["sync"]).contains(want));
    fs::remove_file(work.0.join("other/src/lib/trueline.ts")).unwrap();
    // Nobody can add a section to this one and keep its words.
    let agents = work.read("other/AGENTS.md");
    fs::write(work.0.join("other/AGENTS.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    for args in [&["extend", "../brand"][..], &["extend", "../brand", "--dry-run"], &["restyle", "poster"]] {
        let said = work.fails("other", args);
        assert!(said.contains("AGENTS.md is not UTF-8, and Trueline adds a section to it"), "{args:?}: {said}");
    }
    work.write("other/AGENTS.md", &agents);
    work.ok("other", &["extend", "../brand"]);
    // The copy of a shared design is not renewed either when something else is in the way.
    let good = work.read(&format!("brand/{SEMANTIC}"));
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(3.0));
    let agents = work.read("other/AGENTS.md");
    fs::write(work.0.join("other/AGENTS.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    assert!(work.fails("other", &["sync"]).contains("AGENTS.md is not UTF-8"));
    work.write("other/AGENTS.md", &agents);
    work.write(&format!("brand/{SEMANTIC}"), &good);
    // A mistake in the shared design does not get into the copy.
    work.write(&format!("brand/{SEMANTIC}"), &good.replacen('{', "{ \"opacity\": {},", 1));
    let said = work.fails("other", &["sync"]);
    assert!(said.contains("the shared design ../brand cannot be used, because design/tokens/semantic.json has `opacity` twice in one group"), "{said}");
    work.ok("other", &["check"]);
}

/// All files of a command are written, or none of them.
#[cfg(unix)]
#[test]
fn a_file_that_may_not_change_stops_a_command_as_a_whole() {
    use std::os::unix::fs::PermissionsExt;
    let work = Work::shop("closed");
    let stops = |file: &str, args: &[&str]| {
        let set = |mode: u32| fs::set_permissions(work.0.join("shop").join(file), fs::Permissions::from_mode(mode)).unwrap();
        set(0o444);
        let said = work.fails("shop", args);
        set(0o644);
        let want = "cannot be written, because you have no permission for it. Change that and try again. Nothing was written";
        assert_eq!(said, format!("trueline: {file} {want}\n"), "{args:?}");
    };
    // The lock file is the last one that they write.
    for args in [&["add", "dialog"][..], &["restyle", "poster"], &["extend", "../brand", "--replace"]] {
        stops(LOCK, args);
    }
    let button = "src/components/ui/button.tsx";
    work.ok("shop", &["add", "button"]);
    work.write(&format!("shop/{button}"), "// Ours.\n");
    stops(button, &["add", "badge", "button", "--overwrite"]);
    // A shared design is not copied when the files that are made from it cannot change.
    work.ok("shop", &["extend", "../brand"]);
    work.edit(&format!("brand/{SEMANTIC}"), |d| d["radius"]["card"]["$value"] = rem(3.0));
    for file in ["design/shared/brand/tokens/semantic.json", "design/trueline.css", LOCK] {
        stops(file, &["sync"]);
    }
    work.ok("shop", &["export", "tailwind", "--out", "out"]);
    work.ok("shop", &["sync"]);
    stops("out/trueline.ts", &["export", "tailwind", "--out", "out"]);
}

#[test]
fn a_shared_design_cannot_reach_outside_its_folder() {
    let work = Work::shop("harm");
    work.write("secret.json", &json!({ "color": { "stolen": { "$type": "number", "$value": 1 } } }).to_string());
    let resolver = work.read(&format!("brand/{RESOLVER}"));
    for path in ["../../secret.json", "/etc/hosts", "tokens/../../../secret.json", "C:\\secret.json"] {
        work.edit(&format!("brand/{RESOLVER}"), |d| d["sets"]["semantic"]["sources"][0]["$ref"] = json!(path));
        let said = work.fails("shop", &["extend", "../brand"]);
        assert!(said.contains("leads out of the design folder"), "{path}: {said}");
        let tag = format!("bad-{}", path.len());
        work.commit("brand", &tag);
        assert!(work.fails("shop", &["extend", &work.address("brand", &tag)]).contains("leads out of the design folder"), "{path}");
    }
    work.write(&format!("brand/{RESOLVER}"), &resolver);
    // Names in the lock file do not reach outside a copy either.
    work.ok("shop", &["extend", "../brand"]);
    work.edit(&format!("shop/{LOCK}"), |d| {
        d["shared"]["brand"]["files"]["../../../../secret.json"] = json!("x");
        d["shared"]["../../.."] = json!({ "source": "../old", "files": { "secret.json": "x" } });
    });
    work.ok("shop", &["sync"]);
    assert!(work.there("secret.json"));
    assert_eq!(work.json(&format!("shop/{LOCK}"))["shared"].as_object().unwrap().keys().collect::<Vec<_>>(), ["brand"]);
}

#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    use std::os::unix::fs::symlink;
    let work = Work::shop("links");
    work.write("secret.json", "{}");
    let file = work.0.join("brand/design/tokens/semantic.json");
    fs::remove_file(&file).unwrap();
    symlink("../../../secret.json", &file).unwrap();
    assert!(work.fails("shop", &["extend", "../brand"]).contains("is a link, and a shared design cannot have links in it"));
    work.commit("brand", "v1");
    let said = work.fails("shop", &["extend", &work.address("brand", "v1")]);
    assert!(said.contains("design/tokens/semantic.json is a link, and a shared design cannot have links in it"), "{said}");
    // A folder that is a link would also lead somewhere else.
    fs::remove_file(&file).unwrap();
    fs::rename(work.0.join("brand/design/tokens"), work.0.join("tokens")).unwrap();
    symlink("../../tokens", work.0.join("brand/design/tokens")).unwrap();
    assert!(work.fails("shop", &["extend", "../brand"]).contains("is a link"));
    // The project's own files can be links to those of another project.
    let work = Work::shop("links-own");
    fs::rename(work.0.join("shop").join(SEMANTIC), work.0.join("all.json")).unwrap();
    symlink("../../../all.json", work.0.join("shop").join(SEMANTIC)).unwrap();
    assert!(work.fails("shop", &["extend", "../brand"]).contains("design/tokens/semantic.json is a link, and Trueline does not write through links"));
    // Nothing is written through a link in the project.
    let work = Work::shop("links-out");
    fs::create_dir_all(work.0.join("outside")).unwrap();
    symlink("../../outside", work.0.join("shop/design/shared")).unwrap();
    let said = work.run("shop", &["extend", "../brand"]).1;
    assert!(said.contains("is a link, and Trueline does not write through links there"), "{said}");
    assert_eq!(work.names("outside"), Vec::<String>::new());
}

/// A repository of somebody else can have a link with the name of a file that Trueline writes.
#[cfg(unix)]
#[test]
fn nothing_is_written_outside_the_repository() {
    use std::os::unix::fs::symlink;
    let work = Work::new("outside");
    work.app("repo/shop");
    let link = |to: &str, name: &str| {
        let _ = fs::remove_file(work.0.join("repo/shop").join(name));
        symlink(to, work.0.join("repo/shop").join(name)).unwrap();
    };
    work.git("repo", &["init", "-q"]);
    for (to, name) in [("../../profile", "DESIGN.md"), ("../../../profile", "design/trueline.css"), ("../../../lock.json", LOCK), ("../../gone", "AGENTS.md")] {
        work.write("profile", "mine\n");
        work.write("lock.json", "{}");
        let kept = work.read(&format!("repo/shop/{name}"));
        link(to, name);
        let said = work.fails("repo/shop", &["sync"]);
        assert!(said.contains(&format!("{name} is a link that leads out of this repository, so nothing is written there. Remove the link")), "{said}");
        assert_eq!((work.read("profile"), work.read("lock.json")), ("mine\n".to_string(), "{}".to_string()));
        assert!(!work.there("gone"));
        fs::remove_file(work.0.join("repo/shop").join(name)).unwrap();
        work.write(&format!("repo/shop/{name}"), &kept);
    }
    // One guide for every agent, and one for every app.
    work.write("repo/GUIDE.md", "# Ours\n");
    link("../GUIDE.md", "AGENTS.md");
    work.ok("repo/shop", &["sync"]);
    assert!(work.read("repo/GUIDE.md").starts_with("# Ours\n"));
    assert!(work.read("repo/GUIDE.md").contains("trueline check"));
}

#[test]
fn addresses_that_could_do_harm() {
    let work = Work::shop("addresses");
    let marker = work.0.join("ran");
    let run = format!("ext::sh -c touch% {}", marker.display());
    for (source, why) in [
        (run.as_str(), "has a space in it"),
        ("ext::sh#v1", "is no address that Trueline reads"),
        ("http://acme.com/brand.git#v1", "is no address that Trueline reads"),
        ("ssh://-oProxyCommand=x/brand.git#v1", "does not name a server"),
        ("git@-oProxyCommand=x:brand.git#v1", "does not name a server"),
        ("https://acme.com/brand.git", "needs a tag"),
        ("https://acme.com/brand.git#--upload-pack=x", "does not end with the name of a tag"),
        ("https://acme.com/brand.git#v1:refs/heads/main", "does not end with the name of a tag"),
        ("https://me:hunter2@acme.com/brand.git#v1", "has a password in it"),
        ("/etc", "only works on one computer"),
        ("../..", "ends without a name for its copy"),
    ] {
        let said = work.fails("shop", &["extend", "--", source]);
        assert!(said.contains(why) && !said.contains("hunter2"), "{source}: {said}");
        // The same address in settings that came with a repository.
        work.edit(&format!("shop/{SETTINGS}"), |d| d["extends"] = json!([source]));
        for command in [&["sync"][..], &["sync", "--check"], &["check"], &["diff"]] {
            let said = work.fails("shop", command);
            assert!(said.contains(why) && !said.contains("hunter2"), "{source}: {said}");
        }
        work.edit(&format!("shop/{SETTINGS}"), |d| _ = d.as_object_mut().unwrap().shift_remove("extends"));
    }
    assert!(!marker.exists());
    // Options of git in the settings of a person or a repository are no way around it.
    let out = Command::new(env!("CARGO_BIN_EXE_trueline"))
        .args(["extend", &work.address("brand", "v1")])
        .current_dir(work.0.join("shop"))
        .envs([("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "url.ext::sh -c touch%20ran;.insteadOf"), ("GIT_CONFIG_VALUE_0", "file://")])
        .output().unwrap();
    assert!(!out.status.success() && !marker.exists() && !work.there("shop/ran"));
}
