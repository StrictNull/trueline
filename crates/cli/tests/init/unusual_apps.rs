//! Apps without a theme, with a part of one, or with one that nobody sees.

use super::App;
use serde_json::json;
use std::fs;
use trueline_tokens::css::Theme;

/// Some apps have a light theme from the start, and a page that is always dark.
#[test]
fn a_theme_that_nobody_sees_is_said() {
    let css = ":root { --background: #ffffff; --foreground: #111111; }\n.dark { --background: #0c0c0c; --foreground: #eeeeee; }
@theme inline { --color-background: var(--background); --color-foreground: var(--foreground); }\n";
    let words = "the app always shows its dark theme, so nobody sees the values of light";
    let page = |app: &App| app.json("design/tokens/semantic.json")["color"]["surface"]["page"]["$description"].as_str().unwrap().to_string();
    let app = App::styled("always-dark", css);
    let html = app.read("index.html");
    app.write("index.html", &html.replacen("<html", "<html class=\"dark\"", 1));
    let said = app.ok(&["init"]);
    assert!(said.contains(&format!("\n  {words}\n")), "{said}");
    assert_eq!(page(&app), "The page itself. This app always shows its dark theme, so people see the values of that one.");
    // With a switch, people see both, and without any of it only the light one.
    let app = App::styled("both-themes", css);
    app.write("index.html", &html.replacen("<html", "<html class=\"dark\"", 1));
    app.write("src/switch.tsx", "export const Switch = () => <button onClick={() => document.documentElement.classList.toggle(\"dark\")}>Theme</button>;\n");
    assert!(!app.ok(&["init"]).contains(words) && page(&app) == "The page itself.");
    let app = App::styled("only-light", css);
    assert!(!app.ok(&["init"]).contains("always shows") && page(&app) == "The page itself.");
}

/// Most buttons of an app can have a size that is not the usual one. What to add next is what the app does not have yet.
#[test]
fn the_size_that_most_buttons_have_is_said() {
    let of = |name: &str, code: &str| {
        let app = App::styled(&format!("sizes-{name}"), "@theme { --color-moss: #0f766e; }\n");
        app.write("src/components/ui/button.tsx", "import { cva } from \"class-variance-authority\";
const button = cva(\"rounded-md bg-moss px-4 text-white\", { variants: { size: { default: \"h-9\", sm: \"h-8\", lg: \"h-10\", icon: \"h-9 w-9\" } }, defaultVariants: { size: \"default\" } });
export function Button({ size, ...props }) { return <button className={button({ size })} {...props} />; }\n");
        app.write("src/page.tsx", &format!("import {{ Button }} from \"./components/ui/button\";\nexport default function Page() {{ return <main>{code}</main>; }}\n"));
        app.write("src/start.tsx", "import Page from \"./page\";\nrender(<Page/>);\n");
        let said = app.ok(&["init"]);
        let height = app.json("design/tokens/semantic.json")["size"]["control"]["md"]["$description"].as_str().unwrap().to_string();
        (said, height)
    };
    let small = "<Button size=\"sm\">Save</Button>";
    let (said, height) = of("small", &(small.repeat(9) + "<Button>Go</Button>"));
    assert!(said.contains("\n  most of your buttons are 32px, the small size\n"), "{said}");
    assert_eq!(height, "Buttons, inputs and selects. Most buttons in this app are 2rem, as in `h-control-sm`.");
    assert!(said.contains(" add field input select  "), "it has a button already: {said}");
    let (said, height) = of("usual", &(small.to_string() + &"<Button>Go</Button>".repeat(9)));
    assert!(!said.contains("most of your buttons") && height == "Buttons, inputs and selects.", "{said} {height}");
    // Those with an icon are as high as the usual ones, so the small ones are not most of them.
    let (said, height) = of("icons", &(small.repeat(6) + &"<Button>Go</Button>".repeat(2) + &"<Button size=\"icon\">+</Button>".repeat(5)));
    assert!(!said.contains("most of your buttons") && height == "Buttons, inputs and selects.", "{said} {height}");
}

#[test]
fn what_could_not_be_told_is_said() {
    let app = App::styled("outlined", ".btn { border: 1px solid #ccc; border-radius: 6px; }\n");
    app.write("src/page.tsx", "export const Page = () => <p><button className=\"btn\">Save</button><button className=\"btn\">Send</button></p>;\n");
    let said = app.ok(&["init"]);
    let main = "no button stands out as the main one, so new ones are #";
    assert!(said.contains(main) && said.contains("the page is white (your code does not clearly say another colour)"), "{said}");
    let open = said.split("nothing clear was found for ").nth(1).unwrap_or_else(|| panic!("{said}"));
    assert!(open.contains("supporting text (now #") && open.contains("corners of cards (now ") && !open.contains("corners of buttons"), "with what new components get: {said}");
    let app = App::styled("dark-first", ":root { --ink: #fff; }\n.light { --ink: #111; }\n.btn { color: var(--ink); }\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("the page is #") && !said.contains("the page is white"), "the first theme is a dark one: {said}");
    let app = App::styled("named", ":root { --background: #fff; --primary: #0f766e; }\n.btn { border: 1px solid #ccc; }\n");
    app.write("src/page.tsx", "export const Page = () => <button className=\"btn\">Save</button>;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains(main) && !said.contains("the page is white"), "the names of the app say it: {said}");
}

#[test]
fn components_can_be_in_another_package_of_the_repository() {
    let app = App::new("empty", "source");
    let root = app.0.with_extension("repo");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("apps")).unwrap();
    fs::rename(&app.0, root.join("apps/web")).unwrap();
    let app = App(root.join("apps/web"));
    app.write("../../packages/ui/src/button.tsx", "export const Button = () => <button className=\"h-11 rounded-lg bg-teal-700 px-4 text-white\">Save</button>;\n");
    app.write("src/page.tsx", "import { Button } from \"@acme/ui\";\nexport const Page = () => <main className=\"min-h-screen bg-stone-50\"><Button /></main>;\n");
    let css = "@import \"tailwindcss\";\n@theme { --font-sans: Lato, sans-serif; }\n";
    app.write("src/styles.css", css);
    assert!(app.ok(&["init", "--dry-run"]).contains("no button stands out"), "Tailwind does not read that folder either");
    app.write("src/styles.css", &format!("{css}@source \"../../../packages/ui/src\";\n"));
    let said = app.ok(&["init", "--dry-run"]);
    assert!(said.contains("the main button is --color-teal-700") && said.contains("buttons are 44px high"), "{said}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_app_without_a_theme_starts_from_the_colour_of_its_buttons() {
    let app = App::new("empty", "indigo");
    app.write("node_modules/tailwindcss/package.json", "{ \"version\": \"4.3.5\" }");
    app.write("node_modules/tailwindcss/theme.css", "@theme default { --font-sans: system-ui; --color-indigo-600: #4f46e5; --color-red-600: #dc2626; }");
    app.write("src/page.tsx", "export const Page = () => <p><button className=\"bg-red-600\"/><button className=\"bg-red-600\"/><button className=\"bg-indigo-600 text-white\"/></p>;\n");
    let said = app.ok(&["init"]);
    assert!(said.contains("made around the colour of your buttons"), "{said}");
    assert!(app.json("design/lock.json")["recipe"]["code"].as_str().unwrap().contains("4f46e5"), "red says that something goes wrong, not whose app it is");
}

#[test]
fn what_is_added_is_readable_on_the_colours_of_the_app() {
    // A page that is not white, a red without a colour for its text, and a fill that would fade towards its text.
    let app = App::styled("readable", ":root { --background: #f4f4f5; --foreground: #111; --primary: #0077aa; --primary-foreground: #fdfcf9; --destructive: #e7000b; --ring: #fb923c; }
[data-theme='dark'] { --background: #101010; --foreground: #eee; --destructive: #ff6467; --ring: #fb923c; }\n");
    let said = app.ok(&["init"]);
    let baseline = if app.has("design/baseline.json") { app.read("design/baseline.json") } else { String::new() };
    assert!(!baseline.contains("contrast-text"), "{said}\n{baseline}");
    let color = |file: &str, path: &str| app.json(file).pointer(&format!("/color/{path}/$value")).cloned().unwrap_or_default();
    let (light, dark) = ("design/tokens/semantic.json", "design/tokens/modes/dark.json");
    assert_eq!((color(light, "action/danger/fg"), color(dark, "action/danger/fg")), (json!("{primitive.neutral.0}"), json!("{primitive.neutral.950}")));
    assert_eq!(color(light, "action/primary/bg")["hex"], "#0077aa", "a colour of the app is never moved");

    // A pale main colour does not show on the page, and 90% of this green is just too pale for its label. On a grey page no
    // red can be seen and have white text on it, so the text turns black.
    for (name, page, text, primary) in [
        ("pale", "#fff", "#111", "#fde68a; --primary-foreground: #111"), ("green", "#fff", "#111", "#0f766e; --primary-foreground: #fff"),
        ("grey", "#242424", "#fff", "#5eead4; --primary-foreground: #111"),
    ] {
        let app = App::styled(name, &format!(":root {{ --background: {page}; --foreground: {text}; --primary: {primary}; }}\n"));
        let said = app.ok(&["init"]);
        assert!(!app.has("design/baseline.json"), "{said}");
        app.ok(&["add", "button", "checkbox"]);
        assert!(app.ok(&["check"]).contains("0 blocking"), "{name}");
    }
}

#[test]
fn a_class_that_did_nothing_does_not_wake_up() {
    let theme = ":root { --background: #fff; --foreground: #111; --destructive: #e7000b; }\n@theme inline { --color-destructive: var(--destructive); }\n";
    let app = App::styled("woken", theme);
    app.write("src/button.tsx", "export const Bad = () => <button className=\"bg-destructive text-destructive-foreground shadow-sm\">Delete</button>;\n");
    app.write("content/about.mdx", "<p className=\"rounded-card\" style={{ color: \"var(--success, #15803d)\" }}>We are open.</p>\n");
    let code = app.read("src/button.tsx");
    let said = app.ok(&["init"]);
    assert!(said.contains("`text-destructive-foreground` (src/button.tsx:1)") && said.contains("`rounded-card` (content/about.mdx:1)"), "{said}");
    assert!(said.contains("have `ui-` in front of it, as in `text-ui-destructive-foreground`"), "{said}");
    assert_eq!(app.read("src/button.tsx"), code);
    let css = app.read("design/trueline.css");
    for name in ["--ui-destructive-foreground: ", "--radius-ui-card: ", "--ui-success: ", "--color-ui-success: "] {
        assert!(css.contains(name), "{name} is missing\n{css}");
    }
    for name in [" --destructive-foreground:", " --color-destructive-foreground:", " --radius-card:", " --success:"] {
        assert!(!css.contains(name), "{name} would change how the app looks");
    }
    app.ok(&["add", "button", "card"]);
    let ours = app.read("src/components/ui/button.tsx") + &app.read("src/components/ui/card.tsx");
    assert!(ours.contains("text-ui-destructive-foreground") && ours.contains("rounded-ui-card") && !ours.contains(" rounded-card"), "{ours}");
    assert!(app.ok(&["check"]).contains("0 blocking"), "the class that does nothing is known");

    // A colour that no class can reach has none as a token either, or `text-notice` would start to work.
    let app = App::styled("root", ":root { --background: #fff; --notice: #595959; --other: #333; }\n");
    app.write("src/page.tsx", "export const Page = () => <p className=\"text-notice\" style={{ color: \"var(--notice)\" }}>Hi</p>;\n");
    app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    assert!(css.contains("\n  --notice: #595959;") && !css.contains("--color-notice") && css.contains("--color-other: var(--other);"), "{css}");
    let custom = &app.json("design/tokens/semantic.json")["custom"];
    assert_eq!((&custom["notice"]["$extensions"]["dev.strictnull.trueline"]["tailwind"], &custom["other"]["$value"]["hex"]), (&json!("none"), &json!("#333333")));

    // A rule of the app with the name of a text style of ours, and a colour with the name of another one.
    let theme = format!("{theme}@theme {{ --color-caption-md: #777; }}\n@layer components {{ .text-title-lg {{ font-size: 20px; }} }}\n");
    let app = App::styled("clash", &theme);
    app.write("src/page.tsx", "export const Page = () => <h1 className=\"text-title-lg\">Orders</h1>;\n");
    app.ok(&["init"]);
    let css = app.read("design/trueline.css");
    assert!(css.contains("@utility text-ui-title-lg {") && !css.contains("@utility text-title-lg {"), "{css}");
    assert!(css.contains("@utility text-ui-caption-md {") && css.contains("--color-caption-md: "), "{css}");
}

#[test]
fn a_part_of_tailwind_that_is_switched_off_stays_off() {
    let css = "@theme {\n  --color-*: initial;\n  --color-paper: #faf7f2;\n  --color-ink: #1f1b16;\n}\nbody { background: var(--color-paper); }\n";
    let app = App::styled("clear", css);
    app.write("src/page.tsx", "export const Page = () => <p className=\"bg-paper text-ink border-red-500\">Hi</p>;\n");
    let said = app.ok(&["init"]);
    assert!(!said.contains("--color-*"), "{said}");
    assert_eq!(app.json("design/trueline.json")["targets"][0]["clear"], json!(["--color-*"]));
    let ours = app.read("design/trueline.css");
    assert!(ours.find("  --color-*: initial;").unwrap() < ours.find("  --color-paper: #faf7f2;").unwrap(), "behind the colours it would switch them off");
    assert!(!app.read("src/styles.css").contains("--color-*"));
    app.ok(&["sync", "--check"]);
}

#[test]
fn an_app_with_only_tailwind_keeps_its_look() {
    let app = App::new("empty", "plain");
    let page = "export const Page = () => <main className=\"mx-auto flex max-w-4xl flex-col gap-4 p-6 font-sans text-gray-900\">\n\
<h1 className=\"text-2xl font-bold tracking-tight\">Orders</h1><button className=\"rounded-md bg-indigo-600 px-4 py-2 text-white\">New</button></main>;\n";
    app.write("src/page.tsx", page);
    let said = app.ok(&["init"]);
    assert!(said.contains("Nothing looks different"), "{said}");
    assert!(!app.read("src/styles.css").contains("@layer base"), "the page keeps its colours");
    let theme = Theme::parse(&app.read("design/trueline.css"));
    let mode = theme.modes(|_| true)[0].clone();
    assert_eq!(theme.raw(&mode, "--radius-md"), Some("0.375rem"));
    // A design that someone asks for is a complete one.
    let app = App::new("empty", "plain-recipe");
    app.write("src/page.tsx", page);
    app.ok(&["init", "--recipe", "gazette"]);
    assert!(app.read("src/styles.css").contains("bg-background text-foreground"));
}

#[test]
fn the_class_helper_of_the_app() {
    let helper = "import { clsx, type ClassValue } from 'clsx'\nimport { twMerge } from 'tailwind-merge'\n\nexport function cn(...inputs: ClassValue[]) {\n  return twMerge(clsx(inputs))\n}\n";
    let app = |name: &str, css: &str| {
        let app = App::styled(name, css);
        let mut package = app.json("package.json");
        package["dependencies"]["clsx"] = json!("^2.1.1");
        package["dependencies"]["tailwind-merge"] = json!("^3.4.0");
        app.write("package.json", &package.to_string());
        app.write("src/lib/utils.ts", helper);
        app.write("src/page.tsx", "export const Page = () => <h1 className={cn(\"text-hero text-ink\")}>Hi</h1>;\n");
        app
    };
    let plain = app("helper", ":root { --background: #fff; }\n");
    plain.ok(&["init"]);
    assert_eq!(plain.read("src/lib/utils.ts"), "export { cn } from './trueline'\n");
    // The new helper knows that `text-hero` is a size. The old one takes it for a colour and drops it, so the text would grow.
    let own = app("helper-own", "@theme { --text-hero: 4rem; --color-ink: #111; }\n");
    let said = own.ok(&["init"]);
    assert!(own.read("src/lib/utils.ts") == helper && said.contains("keeps its own `cn`") && said.contains("`text-hero` (src/page.tsx:1)"), "{said}");
    assert!(own.has("src/lib/trueline.ts"));
}
