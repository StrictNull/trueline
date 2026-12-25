use super::here::{DARK, with_names};
use super::library::{Own, file, names, package, uses, with_needs};
use super::theme_switch::{KEYS, OTHER_KEY, SETS, attribute, idle_switch, key_in};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trueline_tokens::resolver::Resolver;

#[test]
fn classes_get_the_names_of_the_project() {
    let names = [
        ("--color-muted", "--color-ui-muted"), ("--muted", "--ui-muted"), ("--radius-card", "--radius-ui-card"), ("--text-label-md", "--text-ui-label-md"),
        ("--spacing-gutter", "--spacing-ui-gutter"), ("--shadow-raised", "--shadow-ui-raised"), ("--transition-control", "--transition-ui-control"),
    ];
    let names = names.map(|(a, b)| (a.to_string(), b.to_string())).into();
    let both = |text: &str, want: &str| assert_eq!(with_names(text, &names), want);
    both(r#"cn("bg-muted text-muted-foreground hover:bg-muted/50 dark:border-s-muted!", muted) // bg-muted."#,
        r#"cn("bg-ui-muted text-muted-foreground hover:bg-ui-muted/50 dark:border-s-ui-muted!", muted) // bg-ui-muted."#);
    both("rounded-t-card text-label-md -mt-gutter shadow-raised transition-control", "rounded-t-ui-card text-ui-label-md -mt-ui-gutter shadow-ui-raised transition-ui-control");
    both("h-[var(--text-label-md--line-height)] bg-(--muted) --muted-foreground", "h-[var(--text-ui-label-md--line-height)] bg-(--ui-muted) --muted-foreground");
    let dark = BTreeMap::from([(DARK.to_string(), "ui-dark:".to_string())]);
    assert_eq!(with_names(r#"{ dark: Moon } "hidden dark:block md:dark:hover:p-2""#, &dark), r#"{ dark: Moon } "hidden ui-dark:block md:ui-dark:hover:p-2""#);
}

#[test]
fn the_theme_switch_sets_what_the_project_reads() {
    let of = |doc: &Value| {
        let project = Resolver::new(doc, |_| Err(String::new())).unwrap();
        (attribute(&project), idle_switch(&project))
    };
    let with = |default: &str, selectors: Value| {
        let theme = json!({ "contexts": { "light": [], "dark": [] }, "default": default, "$extensions": { "dev.strictnull.trueline": { "selectors": selectors } } });
        of(&json!({ "version": "2025.10", "modifiers": { "theme": theme }, "resolutionOrder": [{ "$ref": "#/modifiers/theme" }] }))
    };
    let system = "@media (prefers-color-scheme: dark) { :root:not([data-theme=\"light\"]) }";
    for (default, selectors, want) in [
        ("light", json!({}), None),
        ("light", json!({ "dark": ":root.dark" }), None),
        ("light", json!({ "dark": [".dark", "[data-theme=\"dark\"]"] }), None),
        ("light", json!({ "dark": ":root[data-theme=\"dark\"]" }), Some("data-theme")),
        ("light", json!({ "dark": [system, "[data-theme=\"dark\"]"] }), Some("data-theme")),
        ("dark", json!({ "dark": "[data-mode='dark']", "light": "[data-mode='light']" }), Some("data-mode")),
    ] {
        assert_eq!(with(default, selectors.clone()), (want.map(str::to_string), None), "{selectors}");
    }
    for (default, selectors, want) in [
        ("light", json!({ "dark": ".theme-dark" }), "the class `dark` on the page, and this project turns dark with `.theme-dark`. Change the class"),
        ("light", json!({ "dark": [system, "[data-theme=\"night\"]"] }), "this project turns dark with `[data-theme=\"night\"]`. Change the class"),
        ("light", json!({ "dark": "@media (prefers-color-scheme: dark)" }), "only dark when the system is. Write `.dark` for it"),
        ("dark", json!({ "light": ".day" }), "the class `light` on the page, and this project turns light with `.day`. Change the class"),
    ] {
        let (attribute, why) = with(default, selectors);
        assert!(attribute.is_none() && why.is_some_and(|why| why.contains(want)), "{want}");
    }
    assert!(of(&json!({ "version": "2025.10", "sets": {}, "resolutionOrder": [] })).1.is_some_and(|why| why.contains("has one theme")));
    let code = file("components", "theme-switch.tsx").unwrap();
    assert!(SETS.iter().map(|(class, _)| *class).chain(KEYS).all(|text| code.contains(text)), "the theme switch says this in another way now");
}

#[test]
fn the_name_under_which_a_project_remembers_the_theme() {
    let key = |files: &[&str]| key_in(files.iter().map(|text| (false, text.to_string()))).map(|key| (key.name, key.why.unwrap_or_default()));
    let own = |name: &str| Some((name.to_string(), "as your own code does"));
    // What an element gives to its provider wins from what that has without it.
    let provider = "export function ThemeProvider({ children, storageKey = 'garden-ui-theme', ...props }) {\n  const [theme] = useState(() => localStorage.getItem(storageKey) || 'system');\n  return children;\n}";
    let given = |attributes: &str| format!("export const Root = () => <ThemeProvider defaultTheme=\"dark\" {attributes}><main /></ThemeProvider>;");
    for attributes in ["storageKey=\"shop-theme\"", "storageKey=\"shop-theme\" enableSystem", "storageKey={'shop-theme'}", "storageKey={NAME}"] {
        let root = format!("const NAME = 'shop-theme';\n{}", given(attributes));
        assert_eq!((key(&[provider, &root]), key(&[&root])), (own("shop-theme"), own("shop-theme")), "{attributes}");
    }
    assert_eq!(key(&[provider, &given("")]), own("garden-ui-theme"));
    // Whatever the constant is called, and wherever it is.
    let read = |name: &str| format!("import {{ names }} from './names';\nexport const read = () => localStorage.getItem({name});");
    for (names, name) in [
        ("export const themeKey = 'shop-theme';", "themeKey"), ("export const themeName: string = \"shop-theme\";", "themeName"),
        ("export const KEYS = { cart: 'shop-cart', theme: 'shop-theme' };", "KEYS.theme"), ("export const NAMES = {\n  theme: 'shop-theme',\n} as const;", "NAMES.theme"), ("export enum Names {\n  Theme = 'shop-theme',\n}", "Names.Theme"),
    ] {
        assert_eq!((key(&[&format!("{names}\n{}", read(name))]), key(&[&read(name), names])), (own("shop-theme"), own("shop-theme")), "{names}");
    }
    assert_eq!(key(&["export const read = (name: string) => localStorage.getItem(name);", "const name = 'color-scheme';\nuseQuery(name);"]), None, "another file has that name for something else");
    // A code editor has a theme of its own.
    let editor = "export const look = localStorage.getItem('editor-theme') ?? 'monokai';";
    assert_eq!((key(&[editor]), key(&[editor, "localStorage.setItem('shop-theme', mode);"])), (None, own("shop-theme")));
    // Two parts of a file can read something into the same name, and only what follows the first one is about the theme.
    let (theme, todos) = ("localStorage.getItem('theme')", "localStorage.getItem('todos')");
    for code in [
        format!("useEffect(() => {{ const saved = {theme}; setDark(saved === 'dark'); }}, []);\nuseEffect(() => {{ const saved = {todos}; if (saved) setTodos(JSON.parse(saved)); }}, []);"),
        format!("(function(){{var t={theme};if(t==='dark')a()}})();(function(){{var t={todos};if(t==='1')b()}})()"), format!("var t={theme},e=t==='dark';t={todos},t==='1'&&b()"),
        format!("export const read = () => {{ const raw = {theme}; return raw; }};\nexport const parse = (raw: string) => JSON.parse(raw);"),
    ] {
        assert_eq!(key(&[&code]), own("theme"), "{code}");
    }
    for code in [
        format!("let saved: string | null = null;\ntry {{ saved = {theme}; }} catch {{}}\nexport const isDark = saved === 'true';"), format!("const saved = {theme}\nif (!saved) {{ start() }}\nexport const all = JSON.parse(saved)"),
        format!("var a=1,t={theme};if(t==='1')b()"),
    ] {
        assert_eq!(key(&[&code]), Some((OTHER_KEY.into(), "because your code has something else under `theme`")), "{code}");
    }
}

#[test]
fn what_a_component_needs() {
    assert!(names().contains(&"button"));
    assert_eq!(package("@base-ui/react/use-render"), "@base-ui/react");
    assert_eq!(package("lucide-react"), "lucide-react");
    assert!(uses("examples", "dialog").any(|n| n == "field") && uses("components", "dialog").all(|n| n != "field"));
    let none = Own::new();
    assert_eq!(with_needs(&["radio-group"], &none), ["radio-group", "field"]);
    assert_eq!(with_needs(&["alert-dialog"], &none), ["alert-dialog", "button"]);
    assert_eq!(with_needs(&names(), &none), names());
    // What the project has itself comes beside, with the parts of that. An example that would show it brings nothing.
    let own = Own::from([("button", String::new()), ("dialog", String::new())]);
    assert_eq!(with_needs(&["sidebar"], &own), ["sidebar", "avatar", "trueline/button", "sheet", "tooltip", "trueline/dialog"]);
    assert_eq!(with_needs(&["sheet"], &own), ["sheet", "trueline/button", "trueline/dialog"]);
    assert!(uses("examples", "sheet").any(|n| n == "field"));
    for name in names() {
        let text = file("components", &format!("{name}.tsx")).unwrap();
        assert!(["components", "examples"].iter().all(|k| uses(k, name).all(|n| names().contains(&n))), "{name} imports a component that is not there");
        assert!(!text.contains("from '"), "{name} uses single quotes, which `add` does not read");
        let example = file("examples", &format!("{name}.tsx")).unwrap_or_default();
        assert!(![text, example].iter().any(|text| text.contains("font-heading")), "{name} sets the font of a title, and its text style does that");
    }
}
