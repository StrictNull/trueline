//! What a new app gets.

use super::App;
use std::fs;

#[test]
fn an_empty_app_gets_everything_and_has_no_problems() {
    let app = App::new("empty", "empty");
    let said = app.ok(&["init"]);
    assert!(!said.contains("baseline"), "{said}");
    for file in ["design/tokens/semantic.json", "design/lock.json", "design/contracts", "design/trueline.css", "DESIGN.md", ".claude/skills/trueline/SKILL.md"] {
        assert!(app.has(file), "{file} is missing");
    }
    assert!(!app.has("CLAUDE.md") && !app.has("design/baseline.json"));
    assert!(app.read("src/styles.css").starts_with("@import \"tailwindcss\";\n@import \"../design/trueline.css\";\n"));
    assert!(said.contains(" add button field input  "), "{said}");
    let found = app.ok(&["check"]);
    assert!(found.contains("0 blocking"));
    // Everything that people can see is checked, and the line says what nobody can turn on yet.
    assert!(found.contains("themes: light, dark (not turned on yet), contrast-more, contrast-more-dark (not turned on yet), enforced)"), "{found}");
    app.ok(&["sync", "--check"]);

    // The class helper needs two packages, and without them the type check of the app would fail.
    assert!(!app.has("src/lib/trueline.ts"));
    assert!(app.ok(&["sync"]).contains("up to date") && !app.has("src/lib/trueline.ts"));
    let said = app.ok(&["add", "badge"]);
    assert!(said.contains("npm install") && said.contains("clsx") && said.contains("tailwind-merge") && app.has("src/lib/trueline.ts"), "{said}");
    app.ok(&["sync", "--check"]);
    assert!(app.ok(&["check"]).contains("0 blocking"));

    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("trueline sync"), "{said}");
}

#[test]
fn a_formatter_and_trueline_leave_each_other_alone() {
    let app = App::new("empty", "format");
    app.ok(&["init"]);
    app.ok(&["add", "badge"]);
    // Single quotes, no semicolons and tabs.
    let format = |file: &str| {
        let text = app.read(file).replace('"', "'").replace(";\n", "\n").replace("  ", "\t");
        app.write(file, &text);
        text
    };
    let files = ["src/lib/trueline.ts", "src/components/ui/badge.tsx"];
    let now = files.map(format);
    assert!(app.ok(&["check"]).contains("0 blocking"));
    app.ok(&["sync", "--check"]);
    assert!(app.ok(&["sync"]).contains("up to date"));
    assert!(app.ok(&["add", "badge"]).contains("Already here: badge"));
    assert_eq!(files.map(|f| app.read(f)), now);
}

/// Git shows one changed line for one changed value, also where the formatter of the project writes tabs.
#[test]
fn one_new_value_is_one_changed_line() {
    let app = App::new("shop", "tabs");
    app.write("biome.json", "{}\n");
    app.write("src/raw.tsx", "export const Raw = () => <p className=\"p-[3px]\">Hi</p>;\n");
    app.ok(&["init"]);
    // Brings the class helper.
    app.ok(&["add", "badge"]);
    let files = ["design/lock.json", "design/baseline.json", "design/tokens/semantic.json", "design/tokens/modes/dark.json", "src/lib/trueline.ts", "design/trueline.css"];
    for file in files {
        app.write(file, &app.read(file).split('\n').map(|l| l.replace("  ", "\t")).collect::<Vec<_>>().join("\n"));
    }
    let before = files.map(|file| app.read(file));
    let changed = |i: usize| {
        let now = app.read(files[i]);
        assert!(!now.lines().any(|l| l.starts_with("  ")), "{} has spaces again:\n{now}", files[i]);
        assert_eq!(now.lines().count(), before[i].lines().count(), "{}", files[i]);
        now.lines().zip(before[i].lines()).filter(|(a, b)| a != b).map(|(a, _)| a.trim().to_string()).collect::<Vec<_>>()
    };
    let semantic = app.read("design/tokens/semantic.json");
    app.write("design/tokens/semantic.json", &semantic.replacen("\"value\": ", "\"value\": 1", 1));
    let said = app.ok(&["sync"]);
    assert!(said.contains("written.\nRun `npx @biomejs/biome format --write design/trueline.css` to give that file the layout of your code.\n"), "{said}");
    assert_eq!(app.ok(&["sync"]), "Everything is up to date.\n");
    let [lock, baseline, .., helper, sheet] = [0, 1, 2, 3, 4, 5].map(changed);
    assert!((1..=3).contains(&lock.len()), "{lock:?}");
    // The size, and the space between its letters, which comes from the size.
    assert!(sheet.len() == 2 && sheet.iter().all(|l| l.starts_with("--text-display-lg")), "{sheet:?}");
    assert_eq!((baseline.len(), helper.len()), (0, 0));
    app.write("src/raw.tsx", "export const Raw = () => <p>Hi</p>;\n");
    app.ok(&["check", "--write-baseline"]);
    let now = app.read(files[1]);
    assert!(!now.contains("3px") && !now.lines().any(|l| l.starts_with("  ")), "{now}");
}

/// The Finder leaves a file in every folder that somebody opens.
#[test]
fn a_design_folder_of_the_project_stays() {
    let app = App::new("shop", "own-folder");
    app.write("design/.DS_Store", "");
    app.write("design/logo.fig", "");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("there is a design folder here already"), "{said}");
    fs::remove_file(app.0.join("design/logo.fig")).unwrap();
    app.ok(&["init"]);
}

#[test]
fn a_dry_run_writes_nothing() {
    let app = App::new("shop", "dry");
    let before = app.read("src/styles.css");
    let said = app.ok(&["init", "--dry-run"]);
    assert!(said.contains("Nothing was written") && said.contains(" would move to design/tokens. Every value would be the same as before"), "{said}");
    assert!(!app.has("design") && !app.has("AGENTS.md") && !app.has("src/styles") && app.read("src/styles.css") == before);
}
