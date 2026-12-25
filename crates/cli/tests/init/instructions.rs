//! The part of Trueline in the instructions of a project.

use super::App;
use std::fs;

#[test]
fn text_of_the_project_stays() {
    let app = App::new("empty", "text");
    app.write("AGENTS.md", "# House rules\n\nBe kind.\n");
    app.write("CLAUDE.md", "Use bun.\n");
    app.write("DESIGN.md", "Ours.\n");
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("DESIGN.md") && !app.has("design"), "{said}");
    fs::remove_file(app.0.join("DESIGN.md")).unwrap();
    app.ok(&["init"]);
    assert!(app.read("AGENTS.md").starts_with("# House rules\n\nBe kind.\n\n<!-- trueline:start -->\n"));
    assert!(app.read("CLAUDE.md").starts_with("Use bun.\n") && app.read("CLAUDE.md").contains("@AGENTS.md"));
}

/// A CLAUDE.md is the owner's file. Some keep one text in several repositories, and take out what fits only this one.
#[test]
fn a_line_that_the_owner_took_out_stays_out() {
    let app = App::new("empty", "own-claude");
    let own = "This file is the same in all our repositories.\n";
    app.write("CLAUDE.md", own);
    app.ok(&["init"]);
    assert_eq!(app.read("CLAUDE.md"), format!("{own}\n<!-- trueline:start -->\n@AGENTS.md\n<!-- trueline:end -->\n"));
    app.write("CLAUDE.md", own);
    assert_eq!((app.ok(&["sync", "--check"]), app.ok(&["sync"])), ("Everything is up to date.\n".into(), "Everything is up to date.\n".into()));
    app.ok(&["check"]);
    assert_eq!(app.read("CLAUDE.md"), own);
    // Nothing is written to it now, so its encoding is nobody's business.
    fs::write(app.0.join("CLAUDE.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    app.ok(&["sync"]);
    // `init` does write to it, and says no before it writes anything.
    let app = App::new("empty", "own-claude-odd");
    fs::write(app.0.join("CLAUDE.md"), b"Skriv p\xe5 norsk.\n").unwrap();
    let (code, said) = app.run(&["init"]);
    assert!(code == 2 && said.contains("CLAUDE.md is not UTF-8, and Trueline adds a section to it") && !app.has("design"), "{said}");
}

/// One file with two names serves several agents.
#[cfg(unix)]
#[test]
fn a_guide_that_is_a_link_gets_the_section_once() {
    for (file, link) in [("CLAUDE.md", "AGENTS.md"), ("AGENTS.md", "CLAUDE.md")] {
        let app = App::new("empty", &format!("link-{link}"));
        app.write(file, "Use bun.\n");
        std::os::unix::fs::symlink(file, app.0.join(link)).unwrap();
        app.ok(&["init"]);
        let text = app.read(file);
        assert!(text.starts_with("Use bun.\n") && text.contains("trueline check") && !text.contains("@AGENTS.md"), "{text}");
        assert_eq!((app.ok(&["sync"]), app.read(file)), ("Everything is up to date.\n".into(), text), "{link}");
        assert!(app.0.join(link).is_symlink());
    }
}

/// Many projects keep `.claude` out of git. Then a colleague and CI have no skill, and nobody did anything wrong.
#[test]
fn a_guide_that_git_ignores_stops_nobody() {
    let app = App::new("empty", "ignored");
    fs::create_dir(app.0.join(".git")).unwrap();
    app.write(".gitignore", ".claude/\n");
    let skill = ".claude/skills/trueline/SKILL.md";
    let said = app.ok(&["init"]);
    assert!(said.contains(&format!("\nGit ignores {skill}, so nobody else gets it. `git add --force` adds it anyway.\n")), "{said}");
    fs::remove_dir_all(app.0.join(".claude")).unwrap();
    let said = app.ok(&["check", "--warnings"]);
    assert!(said.contains("Git ignores this file, so a new copy of the project does not have it."), "{said}");
    assert_eq!(app.ok(&["sync", "--check"]), "Everything is up to date.\n");
    // Without its stylesheet the app has no design, whatever git does.
    app.write(".gitignore", ".claude/\ntrueline.css\n");
    fs::remove_file(app.0.join("design/trueline.css")).unwrap();
    assert_eq!((app.run(&["check"]).0, app.run(&["sync", "--check"]).0), (1, 1));
    app.ok(&["sync"]);
    assert!(app.has(skill) && app.has("design/trueline.css"));
    // One that git keeps was removed by somebody.
    fs::remove_file(app.0.join("DESIGN.md")).unwrap();
    assert_eq!((app.run(&["check"]).0, app.run(&["sync", "--check"]).0), (1, 1));
}

#[test]
fn sync_sees_edits_and_new_values() {
    let app = App::new("empty", "sync");
    app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    app.write("design/trueline.css", &format!("{css}.mine {{ color: red }}\n"));
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("design/trueline.css was edited by hand"), "{said}");
    app.ok(&["sync"]);
    assert_eq!(app.read("design/trueline.css"), css);

    let tokens = app.read("design/tokens/semantic.json").replace("\"The page itself.\"", "\"Paper.\"");
    app.write("design/tokens/semantic.json", &tokens);
    let (code, said) = app.run(&["sync", "--check"]);
    assert!(code == 1 && said.contains("DESIGN.md is out of date"), "{said}");
    app.ok(&["sync"]);
    assert!(app.read("DESIGN.md").contains("Paper."));
    app.ok(&["sync", "--check"]);
}
