//! A part of an app, or only what changed.

use super::{App, BUTTON, CONTRACT, CSS, DARK};
use serde_json::Value;
use std::fs;
use std::process::Command;

#[test]
fn changed_looks_at_new_and_edited_files_only() {
    let app = App::new("changed");
    let out = app.run(&["--changed"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not in a git repository"));
    let page = |class: &str| format!("export const A = () => <p className=\"{class}\">x</p>;\n");
    app.write("src/old.tsx", &page("w-[37px]"));
    app.git(&["init", "-q"]);
    // Everything is new before the first commit.
    assert_eq!(app.findings(&["--changed"]), ["raw-size! src/old.tsx:1 w-[37px]"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    assert_eq!(app.run(&["--changed"]).status.code(), Some(0));
    assert_eq!(app.run(&[]).status.code(), Some(1));
    app.write("src/new.tsx", &page("w-[38px]"));
    app.edit("src/orders.tsx", "p-gutter", "p-gutter w-[39px]");
    assert_eq!(app.findings(&["--changed"]), ["raw-size! src/new.tsx:1 w-[38px]", "raw-size! src/orders.tsx:5 w-[39px]"]);
    // A contract belongs to a component that did not change itself.
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "y"]);
    app.edit(CONTRACT, "disabled, loading]", "disabled, loading, invalid]");
    assert_eq!(app.findings(&["--changed"]), [format!("contract-states! {BUTTON}:1 invalid")]);
}

/// The baseline knows how many there were in a file, and no line numbers. Somebody who fixes what is new may not end up at an old line.
#[test]
fn the_line_that_changed_is_the_new_one() {
    let app = App::new("new-line");
    let page = |rows: &[&str]| {
        let rows: String = rows.iter().map(|class| format!("  <p className=\"{class}\">x</p>\n")).collect();
        app.write("src/a.tsx", &format!("export const A = () => <div>\n{rows}</div>;\n"));
    };
    let marks = |args: &[&str]| -> Vec<(u64, String, bool)> {
        let one = |f: &Value| (f["line"].as_u64().unwrap(), f["status"].as_str().unwrap().to_string(), f["message"].as_str().unwrap().ends_with("Another line can be the new one."));
        app.json(args)["findings"].as_array().unwrap().iter().map(one).collect()
    };
    let (new, old) = (|line: u64, is_unsure: bool| (line, "new".to_string(), is_unsure), |line: u64| (line, "existing".to_string(), false));
    page(&["w-[37px]"; 2]);
    app.run(&["--write-baseline"]);
    assert_eq!(marks(&[]), [old(2), old(3)]);
    // Without git nobody knows which of the three it is.
    page(&["w-[37px]"; 3]);
    assert_eq!(marks(&[]), [old(2), old(3), new(4, true)]);
    let said = String::from_utf8_lossy(&app.run(&[]).stdout).into_owned();
    assert!(said.contains("There are 3 of these in this file, and design/baseline.json knows 2. Another line can be the new one."), "{said}");

    page(&["w-[37px]"; 2]);
    app.git(&["init", "-q"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    page(&["w-[37px] p-4", "w-[37px]", "w-[37px]"]);
    for args in [&[][..], &["--changed"]] {
        assert_eq!(marks(args), [new(2, false), old(3), old(4)], "{args:?}");
    }
    // Two of the lines changed, and one of them had the class before.
    page(&["w-[37px] p-4", "w-[37px] p-6", "w-[37px]"]);
    assert_eq!(marks(&["--changed"]), [old(2), new(3, true), old(4)]);
    assert_eq!(app.run(&["--changed"]).status.code(), Some(1));
}

#[test]
fn tests_and_generated_files_are_left_out() {
    let app = App::new("left-out");
    let text = "export const A = () => <p className=\"bg-primry\">1</p>;\n";
    for file in [
        "src/test/setup.tsx", "e2e/a.tsx", "tests/a.tsx", "src/cart/__tests__/a.tsx", "src/a.test.tsx", "src/routes.gen.tsx", "src/api.generated.tsx",
        "src/__generated__/a.tsx", "client/tests/a.tsx", "src/features/cart/tests/a.tsx", "src/components/tests/button.tsx", "src/lib/e2e/a.tsx",
    ] {
        app.write(file, text);
    }
    assert_eq!(app.findings(&[]), Vec::<String>::new());
    // Pages for tests of another kind.
    for file in ["src/routes/tests/index.tsx", "app/tests/page.tsx", "src/pages/e2e/index.tsx"] {
        app.write(file, text);
        assert_eq!(app.findings(&[]), [format!("unknown-token! {file}:1 bg-primry")]);
        fs::remove_file(app.0.join(file)).unwrap();
    }
}

#[test]
fn a_part_of_an_app_can_be_checked() {
    let app = App::new("part");
    let page = |class: &str| format!("export const A = () => <p className=\"{class}\">x</p>;\n");
    for (file, class) in [("src/pages/a.tsx", "w-[37px]"), ("src/pages/b.tsx", "w-[38px]"), ("src/other/c.tsx", "w-[39px]")] {
        app.write(file, &page(class));
    }
    let found = |args: &[&str]| -> Vec<String> {
        let mut files: Vec<_> = app.findings(args).iter().map(|f| f.split(' ').nth(1).unwrap().split(':').next().unwrap().to_string()).collect();
        files.sort();
        files
    };
    let full = app.0.join("src/pages/b.tsx").display().to_string();
    assert_eq!(found(&["src/pages/a.tsx"]), ["src/pages/a.tsx"]);
    assert_eq!(found(&["src/pages"]), ["src/pages/a.tsx", "src/pages/b.tsx"]);
    assert_eq!(found(&["src/other", &full]), ["src/other/c.tsx", "src/pages/b.tsx"]);
    assert_eq!(found(&["src/pages/a.tsx", "."]).len(), 3, "the whole app was asked for as well");
    assert_eq!(app.run(&["src/orders.tsx"]).status.code(), Some(0));

    // From a folder above it, an app has one name, and is there once.
    let name = app.0.file_name().unwrap().to_str().unwrap();
    for paths in [vec![name.to_string(), format!("{name}/src/pages")], vec![format!("{name}/src/pages"), format!("{name}/src/other/c.tsx")]] {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg("check").args(&paths).current_dir(app.0.parent().unwrap()).output().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        assert!(said.lines().filter(|l| l.contains(" files, Tailwind")).map(|l| l.split(' ').next().unwrap()).eq([name]), "{said}");
    }

    let said = |args: &[&str]| {
        let out = app.run(args);
        (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    assert_eq!(said(&["src/pages/d.tsx"]), (Some(2), "trueline: there is no file or folder called src/pages/d.tsx\n".into()));
    assert!(said(&["src/pages", "--write-baseline"]).1.contains("a part of an app"));
}

/// Programs write `.js` and `.css` into such a folder, and people write pages in one of any name.
#[test]
fn a_folder_with_the_name_of_a_build_can_hold_code() {
    let app = App::new("folders");
    let is_read = |file: &str| {
        let is_css = file.ends_with(".css");
        app.write(file, if is_css { ".a { color: var(--gone); }\n" } else { "export const A = () => <p className=\"bg-primry\">1</p>;\n" });
        let (found, want) = (app.findings(&[]), format!("unknown-token! {file}:1 {}", if is_css { "--gone" } else { "bg-primry" }));
        assert!(found.is_empty() || found == [want], "{file}: {found:?}");
        fs::remove_file(app.0.join(file)).unwrap();
        !found.is_empty()
    };
    for file in [
        "src/routes/vendor/page.tsx", "src/routes/build/page.tsx", "src/out/a.jsx", "app/coverage/page.tsx", "src/ios/a.tsx", "src/ios/a.js", "src/design/site.css",
        "src/vendor/table.css", "src/target/card.tsx",
    ] {
        assert!(is_read(file), "{file} was not looked at");
    }
    for file in [
        "dist/a.tsx", "build/a.tsx", "out/a.css", "ios/a.js", "android/a.js", "coverage/a.js", "target/a.tsx", "public/a.css", "vendor/a.tsx", "storybook-static/a.js",
        "src/dist/a.js", "src/build/a.css", "src/widget/out/a.mjs", "src/node_modules/a/a.tsx", "src/.next/a.tsx", ".output/a.tsx",
    ] {
        assert!(!is_read(file), "{file} was looked at");
    }
}

/// "0 blocking" would say that all is well with the apps below.
#[test]
fn the_root_of_a_repository_is_no_app() {
    let app = App::new("root");
    let root = App(app.0.with_extension("repo"));
    let _ = fs::remove_dir_all(&root.0);
    root.write("package.json", r#"{ "private": true, "workspaces": ["apps/*"] }"#);
    fs::create_dir_all(root.0.join("apps")).unwrap();
    fs::rename(&app.0, root.0.join("apps/web")).unwrap();
    let said = |command: &str, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_trueline")).arg(command).args(args).current_dir(&root.0).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8([out.stdout, out.stderr].concat()).unwrap())
    };
    let there = "trueline: there is nothing to check in this folder itself. Trueline is set up in apps/web, so run `trueline check apps/web`\n";
    root.git(&["init", "-q"]);
    // A script of the repository does not make it an app.
    for script in ["", "scripts/release.ts"] {
        if !script.is_empty() {
            root.write(script, "export const version = 1;\n");
        }
        for args in [&[][..], &["--json"], &["--write-baseline"], &["."], &["--changed"], &["--fix"]] {
            assert_eq!(said("check", args), (2, there.to_string()), "{script} {args:?}");
        }
        assert_eq!(said("check", &["apps"]), (2, there.replace("this folder itself", "apps itself")), "{script}");
    }
    assert_eq!(said("check", &["scripts"]).0, 0);
    assert!(!root.0.join("design").exists());
    assert_eq!(said("check", &["apps/web"]).0, 0);
    assert!(said("check", &["--discover"]).1.contains("apps/web  ("));
    assert_eq!(said("sync", &[]), (2, "trueline: design/trueline.json does not exist here. Trueline is set up in apps/web, so run this there\n".into()));
    root.write("apps/shop/package.json", r#"{ "dependencies": { "react": "19.0.0", "tailwindcss": "4.1.0" } }"#);
    fs::remove_dir_all(root.0.join("apps/web")).unwrap();
    assert!(said("check", &[]).1.contains("in this folder itself. There are apps in apps/shop, so run `trueline check apps/shop`"));
    assert!(said("sync", &[]).1.contains("Run `trueline init` first, or go to the folder of the app"));
    // Tailwind can be in a package beside the app, or in the root.
    root.write("apps/shop/package.json", r#"{ "dependencies": { "react": "19.0.0", "@acme/ui": "workspace:*" } }"#);
    root.write("packages/ui/package.json", r#"{ "name": "@acme/ui", "dependencies": { "react": "19.0.0", "tailwindcss": "4.1.0" } }"#);
    root.write("apps/shop/src/a.tsx", "export const A = () => <img src=\"a.png\" />;\n");
    root.write("packages/api/package.json", r#"{ "name": "@acme/api", "dependencies": { "react": "19.0.0" } }"#);
    let both = "There are apps in apps/shop and packages/ui, so run `trueline check apps/shop packages/ui`";
    assert!(said("check", &[]).1.contains(both), "{}", said("check", &[]).1);
    let (code, all) = said("check", &["--discover"]);
    assert!(code == 1 && all.contains("apps/shop  (1 file") && all.contains("image-alt") && !all.contains("packages/api"), "{all}");
    fs::remove_dir_all(root.0.join("packages")).unwrap();
    assert!(said("check", &["--discover"]).1.contains("no React and Tailwind apps found"));
    root.write("package.json", r#"{ "private": true, "workspaces": ["apps/*"], "devDependencies": { "tailwindcss": "4.1.0" } }"#);
    assert!(said("check", &["--discover"]).1.contains("apps/shop  (1 file"));
    root.write("package.json", "{}");
    fs::remove_dir_all(root.0.join("scripts")).unwrap();
    fs::remove_dir_all(root.0.join("apps")).unwrap();
    assert!(said("check", &[]).1.starts_with("trueline: there is nothing to check in this folder. Trueline reads TSX, JSX, TS, JS and CSS files."));
    // One that is an app itself is checked, whatever lies below it.
    for folder in ["", "apps/shop/"] {
        root.write(&format!("{folder}package.json"), r#"{ "dependencies": { "react": "19.0.0", "tailwindcss": "4.1.0" } }"#);
    }
    root.write("src/a.ts", "export const a = 1;\n");
    assert_eq!(said("check", &[]).0, 0);
    // Without any file that counts there is nothing to say about an app in this folder.
    fs::remove_dir_all(root.0.join("src")).unwrap();
    fs::remove_dir_all(root.0.join("apps")).unwrap();
    let (code, text) = said("check", &[]);
    assert!(code == 2 && text.starts_with("trueline: there is nothing to check in this folder. Trueline reads"), "{text}");
}

/// "0 blocking" about a file that nobody looked at would be wrong.
#[test]
fn a_path_that_is_left_out_is_named() {
    let app = App::new("named");
    let bad = "export const A = () => <p className=\"bg-primry\">1</p>;\n";
    for file in ["src/a.test.tsx", "src/a.stories.tsx", "src/routes.gen.tsx", "src/tests/a.tsx", "public/a.css", "docs/README.md", "kits/a/package.json", "kits/a/a.tsx"] {
        app.write(file, if file.ends_with(".json") { "{}" } else { bad });
    }
    let why = "Trueline reads TSX, JSX, TS, JS and CSS files. It leaves out tests, stories, settings, generated files, what git ignores, folders \
such as public, and packages with a package.json of their own.";
    let about = |args: &[&str]| {
        let out = app.run(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        (app.json(args)["unchecked"].as_str().unwrap_or_default().to_string(), String::from_utf8(out.stdout).unwrap())
    };
    for path in ["src/a.test.tsx", "src/a.stories.tsx", "src/routes.gen.tsx", "src/tests", "public", "public/a.css", "docs", "docs/README.md", "kits", "package.json"] {
        let (json, text) = about(&[path]);
        assert_eq!(json, format!("Nothing in {path} was checked. {why}"));
        assert!(text.contains(&json), "{text}");
    }
    assert!(about(&["src/a.test.tsx", "src/orders.tsx", "public"]).0.starts_with("Nothing in src/a.test.tsx and public was checked. "));
    for args in [&[][..], &["src"], &["."], &["src/orders.tsx"], &["src/styles.css"], &[CSS], &["design"], &[CONTRACT]] {
        let (json, text) = about(args);
        assert!(json.is_empty() && !text.contains("was checked"), "{args:?}: {text}");
    }
}

/// Warnings do not stop anything, so an old file can be full of them. Only those on lines that changed say something about the change.
#[test]
fn changed_leaves_old_warnings_out() {
    let app = App::new("lines");
    let page = |rows: &[&str]| {
        let rows: String = rows.iter().map(|c| format!("    <p className=\"{c}\">x</p>\n")).collect();
        format!("export const A = () => (\n  <>\n{rows}  </>\n);\n")
    };
    // Git writes such a name in another way.
    let old = "src/old p\u{e5}ge.tsx";
    app.write(old, &page(&["ml-4", "w-[37px]"]));
    app.write("src/other.tsx", &page(&["ml-5", "w-[38px]"]));
    app.write("src/moved.tsx", &page(&["ml-6", "pl-6", "left-6", "pr-6"]));
    app.git(&["init", "-q"]);
    app.git(&["add", "-A"]);
    app.git(&["commit", "-qm", "x"]);
    app.write(old, &format!("// An order\n{}", page(&["ml-4", "p-4", "++ b/x mr-4", "w-[37px]"])));
    app.git(&["mv", "src/moved.tsx", "src/here.tsx"]);
    app.write("src/new.tsx", &page(&["ml-7"]));
    let direction = |file: &str, line: usize, class: &str| format!("physical-direction {file}:{line} {class}");
    let mine = [direction("src/new.tsx", 3, "ml-7"), direction(old, 6, "mr-4"), format!("raw-size! {old}:7 w-[37px]")];
    let sorted = |args: &[&str]| {
        let mut all = app.findings(args);
        all.sort();
        all
    };
    assert_eq!(sorted(&["--changed"]), mine);
    assert_eq!(sorted(&[]).len(), 10, "{:#?}", sorted(&[]));

    // A change in the design can break any file, and then it blocks there. It makes no old warning new.
    app.edit(DARK, "{", "{ ");
    let broken = [&mine[..2], &[mine[2].clone(), "raw-size! src/other.tsx:4 w-[38px]".into()]].concat();
    assert_eq!(sorted(&["--changed"]), broken);
    app.run(&["--write-baseline"]);
    assert_eq!(sorted(&["--changed"]), mine, "what was known in another file has nothing to do with this change");

    // The baseline knows nothing about warnings, so they do not say whether they are new.
    let all = app.json(&["--changed"])["findings"].take();
    let status: Vec<_> = all.as_array().unwrap().iter().map(|f| (f["level"].as_str().unwrap(), f["status"].as_str())).collect();
    assert_eq!(status.iter().filter(|s| **s == ("warn", None)).count(), 2, "{status:?}");
    assert!(status.contains(&("block", Some("existing"))), "{status:?}");
}
