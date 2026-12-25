//! Files that somebody else wrote, cannot be read, or have an odd form.

use super::App;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use trueline_tokens::css::Theme;

#[test]
fn says_what_an_app_needs() {
    let app = App::new("empty", "old");
    let package = app.read("package.json").replace("\"tailwindcss\": \"^4", "\"tailwindcss\": \"^3");
    app.write("package.json", &package);
    app.write("src/styles.css", "@tailwind base;\n");
    let (_, said) = app.run(&["init"]);
    assert!(said.contains("Tailwind 3") && said.contains("no tailwind.config.js"), "{said}");
    app.write("design/notes.md", "mine");
    assert!(app.run(&["init"]).1.contains("design folder"));

    // Trueline writes a stylesheet that a browser can read.
    let app = App::new("empty", "sass");
    fs::remove_file(app.0.join("src/styles.css")).unwrap();
    for (file, text) in [("src/site.scss", "@use 'tailwindcss';\n"), ("src/site.sass", "@import \"tailwindcss\"\n"), ("src/site.less", "@import \"tailwindcss\";\n"), ("src/site.pcss", "@import \"tailwindcss\";\n")] {
        app.write(file, text);
        let (code, said) = app.run(&["init"]);
        let want = format!("{file} loads Tailwind, and Trueline works with a .css file. Move the lines that load Tailwind and the variables to a .css file, let the app import that one, and try again");
        assert!(code == 2 && said.contains(&want) && !app.has("design"), "{said}");
        app.write(file, &format!("// {text}"));
        assert!(app.run(&["init"]).1.contains("no stylesheet imports Tailwind"), "{file} loads nothing");
        fs::remove_file(app.0.join(file)).unwrap();
    }

    // Two stylesheets with Tailwind belong to one app or to two.
    let app = App::new("empty", "two-sheets");
    app.write("admin/index.css", "@import \"tailwindcss\";\n");
    let said = app.run(&["init"]).1;
    assert!(said.contains("admin/index.css and src/styles.css import Tailwind") && said.contains("Load Tailwind in one of them only, and let that one import the others"), "{said}");
}

#[test]
fn a_file_of_somebody_else_stays() {
    let app = App::new("empty", "theirs");
    let (file, text) = ("src/lib/trueline.ts", "export const mine = 1;\n");
    let refused = |args: &[&str]| {
        app.write(file, text);
        let (code, said) = app.run(args);
        assert!(code == 2 && said.contains(&format!("{file} exists already, and Trueline writes a file with that name. Rename yours and try again")), "{said}");
        assert_eq!(app.read(file), text);
        fs::remove_file(app.0.join(file)).unwrap();
    };
    // The class helper comes later here, because the app has none of the two packages that it needs.
    refused(&["init"]);
    assert!(!app.has("design"));
    app.ok(&["init"]);
    refused(&["add", "badge"]);
    assert!(!app.has("src/components/ui/badge.tsx"));
    // With the packages, `sync` would write it.
    let mut package = app.json("package.json");
    for name in ["clsx", "tailwind-merge"] {
        package["dependencies"][name] = json!("^3.0.0");
    }
    app.write("package.json", &package.to_string());
    refused(&["sync"]);
    app.ok(&["add", "badge"]);
    app.ok(&["sync", "--check"]);
}

/// A lock file can get lost when two branches come together, and files from `export` can become files that `sync` writes.
#[test]
fn a_file_of_trueline_is_known_without_the_lock_file() {
    let app = App::new("empty", "own-files");
    app.ok(&["init"]);
    let formats = ["swiftui", "css", "json"];
    let mut settings = app.json("design/trueline.json");
    for format in formats {
        app.ok(&["export", format, "--out", &format!("out/{format}")]);
        settings["targets"].as_array_mut().unwrap().push(json!({ "adapter": format, "folder": format!("out/{format}") }));
    }
    app.write("design/trueline.json", &settings.to_string());
    app.ok(&["sync"]);
    let forget = || fs::remove_file(app.0.join("design/lock.json")).unwrap();
    forget();
    app.ok(&["sync"]);
    app.ok(&["sync", "--check"]);
    forget();
    app.write("out/json/tokens.json", "{ \"mine\": 1 }\n");
    let (code, said) = app.run(&["sync"]);
    assert!(code == 2 && said.contains("out/json/tokens.json exists already") && app.read("out/json/tokens.json") == "{ \"mine\": 1 }\n", "{said}");
}

/// All files are written, or none, and a file is never half full.
#[cfg(unix)]
#[test]
fn a_command_that_cannot_write_leaves_the_app_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    let app = App::new("empty", "disk");
    let all = |folder: &str| {
        let out = Command::new("find").args([folder, "-not", "-name", ".DS_Store"]).current_dir(&app.0).output().unwrap();
        let mut names: Vec<String> = String::from_utf8(out.stdout).unwrap().lines().map(str::to_string).collect();
        names.sort();
        names
    };
    let own = "One line of the team.\n".repeat(4000);
    app.write("AGENTS.md", &own);
    let (css, before) = (app.read("src/styles.css"), all("."));

    // The stylesheet comes last, and may not change.
    let set = |mode: u32| fs::set_permissions(app.0.join("src/styles.css"), fs::Permissions::from_mode(mode)).unwrap();
    set(0o444);
    let (code, said) = app.run(&["init"]);
    let want = "trueline: src/styles.css cannot be written, because you have no permission for it. Change that and try again. Nothing was written";
    assert!(code == 2 && said.contains(want), "{said}");
    assert_eq!((app.read("AGENTS.md"), app.read("src/styles.css"), all(".")), (own.clone(), css.clone(), before));
    set(0o000);
    let (_, said) = app.run(&["init"]);
    assert!(said.contains("src/styles.css cannot be opened. Give yourself the right to read it and try again"), "{said}");
    set(0o644);

    // Stopped while it writes, here because the file gets too large.
    let program = env!("CARGO_BIN_EXE_trueline");
    let out = Command::new("sh").args(["-c", &format!("ulimit -c 0; ulimit -f 40; '{program}' init")]).current_dir(&app.0).output().unwrap();
    assert!(!out.status.success());
    assert_eq!((app.read("AGENTS.md"), app.read("src/styles.css")), (own.clone(), css));

    let _ = fs::remove_dir_all(app.0.join("design"));
    app.ok(&["init"]);
    assert!(app.read("AGENTS.md").starts_with(&own) && app.read("AGENTS.md").len() > own.len());
}

/// Git on Windows gives every line `\r\n`. A file with lines of both kinds has changes from top to bottom for the next person.
#[test]
fn a_file_from_windows_keeps_its_line_ends() {
    fn files(folder: &Path) -> Vec<PathBuf> {
        let all = fs::read_dir(folder).unwrap().flatten().map(|e| e.path());
        all.flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] }).collect()
    }
    for fixture in ["shop", "tailwind3"] {
        // The same work with each kind of line end, in every file that is there at the start, and later in those of Trueline.
        let [unix, windows] = ["\n", "\r\n"].map(|end| {
            let app = App::new(fixture, "ends");
            app.write("AGENTS.md", "# Rules\n\nWrite well.\n");
            app.write("src/raw.tsx", "export const Raw = () => (\n  <p className=\"p-[1rem]\">Hi</p>\n);\n");
            let ends = |path: &Path| {
                let text = fs::read_to_string(path).unwrap();
                (text.matches("\r\n").count(), text.matches('\n').count())
            };
            let turn = || {
                for path in files(&app.0) {
                    let text = fs::read_to_string(&path).unwrap();
                    fs::write(&path, text.replace("\r\n", "\n").replace('\n', end)).unwrap();
                }
            };
            let work = |args: &[&str]| {
                let before = files(&app.0);
                app.ok(args);
                for path in files(&app.0) {
                    let (windows, all) = ends(&path);
                    let want = if end == "\r\n" && before.contains(&path) { all } else { 0 };
                    assert_eq!(windows, want, "{args:?}: {windows} of {all} lines in {}", path.display());
                }
            };
            turn();
            work(&["init"]);
            turn();
            assert_eq!(app.ok(&["sync"]), "Everything is up to date.\n");
            app.write("design/tokens/semantic.json", &app.read("design/tokens/semantic.json").replacen("\"value\": ", "\"value\": 1", 1));
            for args in [&["sync"][..], &["check", "--fix"], &["restyle", "poster"]] {
                work(args);
            }
            if fixture == "shop" {
                work(&["add", "dialog"]);
            }
            assert_eq!(app.ok(&["sync"]), "Everything is up to date.\n");
            assert!(app.read("src/raw.tsx").contains("\"p-4\""));
            files(&app.0).into_iter().map(|path| (path.clone(), fs::read_to_string(path).unwrap().replace("\r\n", "\n"))).collect::<BTreeMap<_, _>>()
        });
        assert_eq!(unix.keys().collect::<Vec<_>>(), windows.keys().collect::<Vec<_>>());
        for (path, text) in &unix {
            let first = text.lines().zip(windows[path].lines()).find(|(one, other)| one != other);
            assert!(text == &windows[path], "{fixture}, {}: {first:?}", path.display());
        }
    }
}

/// Paths with stars, as every repository with several packages has.
#[test]
fn a_path_with_a_star_starts_no_comment() {
    let css = "@source \"../../packages/*/src\";\n@theme inline {\n  --color-brand: var(--brand);\n  --font-sans: \"Inter\", sans-serif;\n}\n\
:root {\n  --brand: #0f766e;\n}\n/* The end. */\n@source not \"../*/old\";\n.box {\n  color: red;\n}\n";
    let app = App::styled("stars", css);
    app.write("src/Box.tsx", "export const Box = () => <p className=\"bg-brand font-sans text-white\">Hi</p>;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("from your stylesheet moved to design/tokens"), "{said}");
    let theme = Theme::read(&[&app.styles()]);
    assert!(theme.modes(|_| true).iter().all(|m| theme.raw(m, "--brand").and_then(|v| theme.expand(m, v)).as_deref() == Some("#0f766e")));
    let checked = app.ok(&["check"]);
    assert!(!checked.contains("bg-brand"), "{checked}");
}

#[test]
fn text_that_is_no_utf_8_is_not_lost() {
    let app = App::new("shop", "latin");
    let refused = |command: &[&str], file: &str, text: &[u8], want: &str| {
        fs::write(app.0.join(file), text).unwrap();
        let (code, said) = app.run(command);
        assert!(code == 2 && said.contains(want), "{command:?}: {said}");
        assert_eq!(fs::read(app.0.join(file)).unwrap(), text, "{command:?}");
        fs::remove_file(app.0.join(file)).unwrap();
    };
    let rules = ("# Regler\n\nSkriv p\u{e5} norsk.\n".chars().map(|c| c as u8).collect::<Vec<u8>>(), "AGENTS.md is not UTF-8, and Trueline adds a section to it. Save it as UTF-8");
    refused(&["init"], "DESIGN.md", b"# V\xe5r design\n", "DESIGN.md exists already, and Trueline writes a file with that name");
    refused(&["init"], "AGENTS.md", &rules.0, rules.1);
    assert!(!app.has("design"));
    app.ok(&["init"]);
    let before = app.read("design/tokens/semantic.json") + &app.read("design/lock.json");
    for command in [&["sync"][..], &["restyle", "poster"], &["restyle", "poster", "--dry-run"]] {
        refused(command, "AGENTS.md", &rules.0, rules.1);
        assert_eq!(app.read("design/tokens/semantic.json") + &app.read("design/lock.json"), before, "{command:?}");
    }
}

/// Without one of the two markers nobody knows which part of the file is ours, and what stands between them is not.
#[test]
fn half_of_the_markers_stops_everything() {
    let app = App::new("shop", "markers");
    app.write("AGENTS.md", "# Rules\n\nWrite well.\n");
    app.ok(&["init"]);
    let whole = app.read("AGENTS.md") + "\nShip on Fridays.\n";
    let (start, end) = ("<!-- trueline:start -->", "<!-- trueline:end -->");
    for (text, want) in [
        (whole.replace(end, ""), "AGENTS.md has no `<!-- trueline:end -->` behind the part that Trueline wrote. Put that line back and try again"),
        (whole.replace(start, ""), "AGENTS.md has no `<!-- trueline:start -->` in front of the part"),
        (format!("{whole}\n{whole}"), "AGENTS.md has more than one `<!-- trueline:start -->` or"),
    ] {
        app.write("AGENTS.md", &text);
        for command in [&["sync"][..], &["sync", "--check"], &["restyle", "poster"]] {
            let (code, said) = app.run(command);
            assert!(code == 2 && said.contains(want), "{command:?}: {said}");
            assert_eq!(app.read("AGENTS.md"), text, "{command:?}");
        }
    }
    app.write("AGENTS.md", &whole);
    app.ok(&["sync"]);
    assert_eq!(app.read("AGENTS.md"), whole);
}

/// Some editors on Windows put a mark in front of every file, and Tailwind and npm read past it.
#[test]
fn a_mark_in_front_of_a_file_changes_nothing() {
    let set_up = |mark: &str| {
        // Both in a folder with the same name, because `init` says it.
        let app = App::new("shop", "mark");
        app.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"], } } }\n");
        app.write("AGENTS.md", "# Rules\n\nWrite well.\n");
        let marked = ["package.json", "tsconfig.json", "AGENTS.md", "src/styles.css", "src/theme.ts"];
        marked.iter().for_each(|file| app.write(file, &format!("{mark}{}", app.read(file))));
        let said = app.ok(&["init"]);
        let semantic = app.read("design/tokens/semantic.json");
        app.write("design/tokens/semantic.json", &format!("{mark}{semantic}"));
        assert!(app.ok(&["sync", "--check"]).contains("Everything is up to date"));
        let files = ["src/styles.css", "design/trueline.css", "design/baseline.json", "AGENTS.md"].map(|file| app.read(file).replace(mark, ""));
        (said, files, app.run(&["check"]))
    };
    assert_eq!(set_up("\u{feff}"), set_up(""));
}

/// Usually the last one counts, and npm takes such a file too.
#[test]
fn a_package_file_can_say_something_twice() {
    let app = App::new("shop", "twice");
    let package = app.read("package.json").replacen('{', "{ \"private\": true, \"private\": true,", 1);
    app.write("package.json", &package);
    app.ok(&["init"]);
    app.ok(&["add", "badge"]);
    app.ok(&["check"]);
    // In a file of Trueline one of the two would be lost.
    let baseline = "{ \"version\": 1, \"findings\": {}, \"findings\": {} }";
    app.write("design/baseline.json", baseline);
    let (code, said) = app.run(&["check"]);
    assert!(code == 2 && said.contains("design/baseline.json has `findings` twice in one group"), "{said}");
}

#[test]
fn a_stylesheet_that_cannot_be_read_stops_with_the_reason() {
    let theme = "@theme { --color-brand: #0f766e; }\n";
    let refused = |name: &str, css: &[u8], want: &str| {
        let app = App::new("empty", name);
        fs::write(app.0.join("src/styles.css"), css).unwrap();
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && said.contains(want), "{name}: {said}");
        assert!(!app.has("design") && fs::read(app.0.join("src/styles.css")).unwrap() == css, "{name}: something was written");
    };
    for (name, rest, line) in [
        ("open", format!("{theme}\n.card {{\n  color: red;\n"), 4),
        ("closed", format!("{theme}.card {{ color: red; }} }}\n"), 3),
        ("inside", "@theme {\n  --color-brand: #0f766e;\n  .card { color: var(--color-brand;\n}\n".to_string(), 4),
        ("comment", format!("{theme}/* never ends\n.card {{ color: red; }}\n"), 3),
    ] {
        refused(name, format!("@import \"tailwindcss\";\n{rest}").as_bytes(), &format!("src/styles.css line {line} opens or closes something without its other half"));
    }
    refused("latin", b"@import \"tailwindcss\";\n/* Gr\xf8nn */\n@theme { --color-brand: #0f766e; }\n", "src/styles.css is not saved as UTF-8");
    refused("prefix", b"@import \"tailwindcss\" prefix(tw);\n@theme { --color-brand: #0f766e; }\n", "puts `tw:` in front of its classes");
    let parts = b"@import \"tailwindcss/theme.css\";\n@import \"tailwindcss/utilities.css\" layer(utilities) prefix(tw);\n";
    refused("prefix-parts", parts, "puts `tw:` in front of its classes");

    // A config can say it too.
    let app = App::styled("prefix-config", "@config \"../tailwind.config.js\";\n");
    app.write("preset.js", "module.exports = { prefix: \"tw\" };\n");
    let config = |before: &str, setting: &str| {
        let theme = "theme: { extend: { colors: { brand: \"#0f766e\" } } }";
        app.write("tailwind.config.js", &format!("{before}module.exports = {{ {setting}, {theme} }};\n"));
    };
    for (before, setting, what) in [
        ("", "prefix: \"tw\"", "`tw:`"), ("", "prefix: \"tw-\"", "`tw:`"), ("", "presets: [require(\"./preset.js\")]", "`tw:`"),
        ("const p = \"tw\";\n", "prefix: p", "`tw:`"), ("", "...require(\"./preset.js\")", "`tw:`"),
        ("", "prefix: process.env.PREFIX || \"tw\"", "a prefix that only running its config tells"),
    ] {
        config(before, setting);
        let (code, said) = app.run(&["init"]);
        assert!(code == 2 && said.contains(&format!("this app puts {what} in front of its classes")) && !app.has("design"), "{setting}: {said}");
    }
    config("const none = \"\";\n", "presets: [require(\"./preset.js\")], prefix: none");
    app.ok(&["init"]);

    // One that it imports is read too.
    let app = App::styled("imported", "@import \"./theme.css\";\n");
    app.write("src/theme.css", "@theme {\n  --color-brand: #0f766e;\n");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("src/theme.css line 1 opens or closes"), "{said}");
    fs::write(app.0.join("src/theme.css"), b"/* Gr\xf8nn */\n@theme { --color-brand: #0f766e; }\n").unwrap();
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("src/theme.css is not saved as UTF-8"), "{said}");
    // Brackets in quotes, comments and addresses are only text.
    let css = "/* { */\n.a::before { content: \"}\"; }\n.b { background: url(data:image/svg+xml;utf8,{); }\n.c\\{d { color: red; }\n";
    App::styled("text-only", css).ok(&["init"]);
}
