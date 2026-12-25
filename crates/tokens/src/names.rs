//! Token path to CSS variable. shadcn's names are kept, and new tokens follow the same style.

use crate::{EXTENSION, shadcn};
use serde_json::Value;

/// Raw values that only other tokens may use.
pub fn is_private(path: &str) -> bool {
    path.split('.').next() == Some("primitive")
}

/// `color.action.primary.bg-hover` is `--primary-hover`. An imported token keeps the name it had.
pub fn css_variable(path: &str, extensions: &Value) -> String {
    if let Some(name) = extensions[EXTENSION]["css"].as_str() {
        return name.to_string();
    }
    // The token of a group itself.
    let path = path.strip_suffix(".$root").unwrap_or(path);
    if let Some(name) = shadcn::variable_for(path) {
        return name.to_string();
    }
    let parts: Vec<&str> = path.split('.').collect();
    let name = match parts.as_slice() {
        ["color", "surface", x @ ("inverse" | "scrim" | "field" | "selected")] => (*x).to_string(),
        ["color", "text", "on-inverse"] => "inverse-foreground".into(),
        ["color", "text", "on-selected"] => "selected-foreground".into(),
        ["color", "text", "disabled"] => "disabled-foreground".into(),
        ["color", "text", x @ ("link" | "link-visited")] => (*x).to_string(),
        ["color", "text", x] => format!("foreground-{x}"),
        ["color", "action", "ghost", "bg-pressed"] => "accent-pressed".into(),
        ["color", "action", name, slot] => {
            let name = if *name == "danger" { "destructive" } else { name };
            match *slot {
                "bg" => name.to_string(),
                "fg" => format!("{name}-foreground"),
                "fg-hover" => format!("{name}-hover-foreground"),
                slot => format!("{name}-{}", slot.trim_start_matches("bg-")),
            }
        }
        ["color", "status", name, slot] => match *slot {
            "solid" => (*name).to_string(),
            "on-solid" => format!("{name}-foreground"),
            "bg" => format!("{name}-subtle"),
            "fg" => format!("{name}-subtle-foreground"),
            slot => format!("{name}-{slot}"),
        },
        ["color", "focus", x] => (*x).to_string(),
        ["color", "selection", "bg"] => "selection".into(),
        ["color", "selection", "fg"] => "selection-foreground".into(),
        ["color", rest @ ..] => rest.join("-"),
        ["font", "family", x] => format!("font-{x}"),
        ["type", rest @ ..] => format!("text-{}", rest.join("-")),
        ["space", rest @ ..] => format!("spacing-{}", rest.join("-")),
        ["size", "container", x] => format!("container-{x}"),
        ["size", rest @ ..] => format!("spacing-{}", rest.join("-")),
        ["border", "width", "focus"] => "outline-width-focus".into(),
        ["motion", "duration", x] => format!("transition-duration-{x}"),
        ["motion", "easing", x] => format!("ease-{x}"),
        ["motion", "transition", x] => format!("transition-{x}"),
        ["layer", x] => format!("z-index-{x}"),
        ["custom", rest @ ..] => rest.join("-"),
        all => all.join("-"),
    };
    format!("--{name}")
}

/// The name that a token gets in a project that uses the usual one for something else: `--ui-success`, `--radius-ui-card`.
pub fn other_name(variable: &str) -> String {
    let start = namespace(variable).map_or(if variable.starts_with("--transition-") { "--transition-" } else { "--" }, |(space, _)| space);
    format!("{start}ui-{}", &variable[start.len()..])
}

/// Start of a variable name that Tailwind 4 turns into classes, and the classes it gives.
pub const NAMESPACES: [(&str, &str); 17] = [
    ("--color-", "bg-, text-, border-"),
    ("--font-weight-", "font-"),
    ("--font-", "font-"),
    ("--text-", "text-"),
    ("--tracking-", "tracking-"),
    ("--spacing-", "p-, m-, gap-, h-, w-, size-"),
    ("--container-", "max-w-"),
    ("--radius-", "rounded-"),
    ("--border-width-", "border-"),
    ("--outline-width-", "outline-"),
    ("--shadow-", "shadow-"),
    ("--opacity-", "opacity-"),
    ("--blur-", "blur-"),
    ("--transition-duration-", "duration-"),
    ("--ease-", "ease-"),
    ("--z-index-", "z-"),
    ("--breakpoint-", ""),
];

/// The part of a Tailwind namespace after its prefix: `--radius-card` gives `("--radius-", "card")`.
pub fn namespace(variable: &str) -> Option<(&'static str, &str)> {
    NAMESPACES.iter().find_map(|(n, _)| Some((*n, variable.strip_prefix(n)?)))
}

/// The variable behind the class: colours get `--color-primary` next to `--primary`.
pub fn theme_variable(variable: &str, kind: &str) -> String {
    if kind == "color" && !variable.starts_with("--color-") {
        // shadcn's theme for Tailwind 3 has another name here than the class.
        let name = if variable == "--sidebar-background" { "sidebar" } else { variable.trim_start_matches('-') };
        return format!("--color-{name}");
    }
    variable.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names() {
        for (path, want) in [
            ("color.action.primary.bg", "--primary"),
            ("color.action.primary.bg-hover", "--primary-hover"),
            ("color.action.danger.bg-pressed", "--destructive-pressed"),
            ("color.action.ghost.bg-hover", "--accent"),
            ("color.action.ghost.bg-pressed", "--accent-pressed"),
            ("color.action.ghost.bg", "--ghost"),
            ("color.action.ghost.fg", "--ghost-foreground"),
            ("color.action.ghost.fg-hover", "--accent-foreground"),
            ("color.action.danger.fg-hover", "--destructive-hover-foreground"),
            ("color.status.success.solid", "--success"),
            ("color.status.success.fg", "--success-subtle-foreground"),
            ("color.border.control", "--input"),
            ("color.text.muted", "--muted-foreground"),
            ("type.label.md", "--text-label-md"),
            ("size.control.md", "--spacing-control-md"),
            ("size.container.form", "--container-form"),
            ("space.base", "--spacing"),
            ("space.gutter", "--spacing-gutter"),
            ("radius.control", "--radius-control"),
            ("border.width.thin", "--border-width-thin"),
            ("motion.duration.fast", "--transition-duration-fast"),
            ("custom.shop-ink", "--shop-ink"),
            ("color.brand.$root", "--brand"),
        ] {
            assert_eq!(css_variable(path, &Value::Null), want, "{path}");
        }
        assert_eq!(css_variable("custom.x", &json!({ EXTENSION: { "css": "--X" } })), "--X");
        assert_eq!(theme_variable("--primary", "color"), "--color-primary");
        assert_eq!(theme_variable("--color-brand", "color"), "--color-brand");
        assert_eq!(theme_variable("--sidebar-background", "color"), "--color-sidebar");
        assert_eq!(namespace("--font-weight-bold"), Some(("--font-weight-", "bold")));
        assert!(is_private("primitive.brand.500") && !is_private("color.primitive"));
        let others = ["--success", "--radius-card", "--text-title-md", "--font-weight-bold", "--transition-control", "--transition-duration-fast"].map(other_name);
        assert_eq!(others, ["--ui-success", "--radius-ui-card", "--text-ui-title-md", "--font-weight-ui-bold", "--transition-ui-control", "--transition-duration-ui-fast"]);
    }
}
