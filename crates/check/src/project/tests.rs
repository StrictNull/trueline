use super::folders::is_ignored;
use super::fonts::loads;
use std::fs;

#[test]
fn what_git_ignores() {
    let root = std::env::temp_dir().join(format!("trueline-ignored-{}", std::process::id()));
    let skill = ".claude/skills/trueline/SKILL.md";
    for (above, own, file, want) in [
        ("", "", skill, false),
        (".claude/\n", "", skill, true),
        ("/.claude\n", "", skill, false),
        ("", "/.claude\n", skill, true),
        ("apps/web/.claude\n", "", skill, true),
        ("*.md\n", "", "DESIGN.md", true),
        ("*.md\n", "!DESIGN.md\n", "DESIGN.md", false),
        (".claude/*\n!.claude/skills/\n", "", skill, false),
        // The folder is left out, so git never sees the line about the file.
        (".claude/\n!.claude/skills/trueline/SKILL.md\n", "", skill, true),
        ("", ".claude/\n!SKILL.md\n", skill, true),
        ("DESIGN.md/\n", "", "DESIGN.md", false),
    ] {
        let _ = fs::remove_dir_all(&root);
        let app = root.join("apps/web");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(&app).unwrap();
        fs::write(root.join(".gitignore"), above).unwrap();
        fs::write(app.join(".gitignore"), own).unwrap();
        assert_eq!(is_ignored(&app, file), want, "{above:?} {own:?} {file}");
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_font_is_loaded_by_its_own_name() {
    for text in [
        "import \"@fontsource/inter/400.css\";",
        "@import '@fontsource/inter';",
        "<link href=\"https://fonts.googleapis.com/css2?family=Inter:wght@400;700&display=swap\">",
        "@font-face { font-family: \"Inter\"; src: url(inter.woff2) }",
        "@font-face{src:url(a.woff2);font-family:inter}",
        "'@font-face': { fontFamily: 'Inter', src: 'url(a.woff2)' }",
        "\"@font-face\": [{ fontFamily: \"Lora\", src: [\"a.woff2\"] }, { fontFamily: \"Inter\", src: \"b.woff2\" }]",
        "'@font-face': { 'font-family': 'Inter', src: 'url(a.woff2)' }",
        "`@font-face { src: url(${file}); font-family: Inter; }`",
        "import localFont from \"next/font/local\"; export const inter = localFont({ src: \"./fonts/a.woff2\", variable: \"--font-sans\" })",
        "import local from 'next/font/local'; const Inter: NextFont = local({ src: './a.woff2' })",
        "import localFont from \"next/font/local\"; const sans = localFont({ src: \"a.woff2\", declarations: [{ prop: \"font-family\", value: \"Inter\" }] })",
        "https://fonts.googleapis.com/css2?family=Inter%3Awght%40400%3B700",
        "https://fonts.googleapis.com/css?family=Inter%7CLora",
        "import { Inter, Lora } from \"next/font/google\";",
        "<link rel=\"stylesheet\" href=\"https://use.typekit.net/abc1def.css\">",
    ] {
        assert!(loads(text, "Inter"), "{text}");
    }
    for text in [
        "import \"@fontsource/inter-tight/400.css\";",
        "import \"@fontsource-variable/inter\";",
        "https://fonts.googleapis.com/css2?family=Inter+Tight:wght@400",
        "https://fonts.googleapis.com/css2?family=Inter%20Tight",
        "\"@font-face\": [{ fontFamily: \"Lora\" }], body: { fontFamily: \"Inter\" }",
        "import localFont from \"next/font/local\"; const interSans = localFont({ src: \"./fonts/InterVariable.woff2\" })",
        "import localFont from \"next/font/local\"; const inter = pick(\"Lora\"); const lora = localFont({ src: \"./Lora.woff2\" })",
        "import { Inter_Tight } from \"next/font/google\";",
        "@font-face { font-family: \"Lora\" } .a { font-family: Inter } /* Interactive */",
        "p { font-family: Inter, sans-serif }",
    ] {
        assert!(!loads(text, "Inter"), "{text}");
    }
    assert!(loads("import \"@fontsource-variable/open-sans\";", "Open Sans Variable") && !loads("import \"@fontsource/open-sans\";", "Open Sans Variable"));
    assert!(loads("import { Open_Sans } from \"next/font/google\";", "Open Sans") && loads("?family=Open+Sans&family=Lora", "Open Sans"));
}
