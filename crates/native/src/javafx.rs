//! JavaFX: a stylesheet on top of Modena, and a Java class for what CSS cannot give.

use crate::model::{
    COMPACT, DARK, Entry, Layer, MORE, REDUCED, Shade, Text, Value, ascii, block_doc, cascade, entries, fill, named_families, number, stand_in,
};
use trueline_export::{File, GENERATED};
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

const RULES: &str = include_str!("support/trueline.css");
const CLASS: &str = include_str!("support/trueline.java");

/// A rule: its selector, and its lines.
type Rule = (String, Vec<String>);

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let entries = entries(resolver)?;
    Ok(vec![
        File { path: "trueline/trueline.css".into(), text: stylesheet(&entries) },
        File {
            path: "trueline/Trueline.java".into(),
            text: CLASS.replace("GENERATED", GENERATED).replace("    // NUMBERS\n", &numbers(&entries)),
        },
    ])
}

fn stylesheet(entries: &[Entry]) -> String {
    let modes: Vec<Vec<Rule>> = (0..=DARK | MORE | COMPACT)
        .map(|mode| {
            let mut rules = vec![(".root".to_string(), colors(entries, mode))];
            rules.extend(parse(&fill(RULES, &|path| find(entries, path, mode))));
            rules.extend(entries.iter().filter_map(|e| text_style(e, mode)));
            rules
        })
        .collect();
    let mut out = format!(
        "/* {GENERATED}\n   Add the style classes dark, more-contrast and compact to the root of a scene to change its mode. */\n"
    );
    for (mode, rules) in modes.iter().enumerate() {
        let classes = [(DARK, ".dark"), (MORE, ".more-contrast"), (COMPACT, ".compact")];
        let on: String = classes.iter().filter(|(bit, _)| mode & bit != 0).map(|(_, c)| *c).collect();
        for (i, (selector, lines)) in rules.iter().enumerate() {
            let changed: Vec<&str> =
                lines.iter().enumerate().filter(|(n, _)| cascade(mode, &|m| &modes[m][i].1[*n])).map(|(_, l)| l.as_str()).collect();
            if changed.is_empty() {
                continue;
            }
            let selector = if mode == 0 { selector.clone() } else { in_mode(selector, &on) };
            out += &format!("\n{selector} {{\n{}}}\n", changed.iter().map(|l| format!("  {l}\n")).collect::<String>());
        }
    }
    out
}

fn in_mode(selector: &str, on: &str) -> String {
    let one = |s: &str| if s == ".root" { format!(".root{on}") } else { format!(".root{on} {s}") };
    selector.split(", ").map(one).collect::<Vec<_>>().join(", ")
}

fn parse(css: &str) -> Vec<Rule> {
    css.split_terminator("}\n")
        .filter_map(|rule| {
            let (selector, body) = rule.split_once(" {\n")?;
            Some((selector.trim().to_string(), body.lines().map(|l| l.trim().to_string()).collect()))
        })
        .collect()
}

fn variable(path: &str) -> String {
    let clean: String = ascii(path).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    format!("-trueline-{clean}")
}

fn colors(entries: &[Entry], mode: usize) -> Vec<String> {
    let mut out = Vec::new();
    for e in entries {
        let Value::Color(c) = &e.values[mode] else { continue };
        out.push(format!("{}: {};", variable(&e.path), hex(c)));
    }
    // Modena fills areas under a line with see-through versions of the chart colours.
    for n in 1..=8 {
        let chart = entries.iter().find(|e| e.path == format!("color.chart.{n}"));
        if let Some(Value::Color(c)) = chart.map(|e| &e.values[mode]) {
            for (percent, alpha) in [(20, 0.2), (70, 0.7)] {
                out.push(format!("CHART_COLOR_{n}_TRANS_{percent}: {};", hex(&Shade { alpha, ..*c })));
            }
        }
    }
    out
}

/// JavaFX draws in sRGB.
fn hex(c: &Shade) -> String {
    let alpha = if c.alpha < 1.0 { format!("{:02x}", (c.alpha * 255.0).round() as u8) } else { String::new() };
    format!("#{:02x}{:02x}{:02x}{alpha}", c.rgb[0], c.rgb[1], c.rgb[2])
}

/// Values in the rules: `{radius.card}`, `{radius.card+-1}`, `{border.width.focus*2}` and `{type.label.md:font}`.
fn find(entries: &[Entry], what: &str, mode: usize) -> Option<String> {
    let (path, part) = what.split_once(':').unwrap_or((what, ""));
    let (path, plus) = path.split_once('+').map_or((path, 0.0), |(p, n)| (p, n.parse().unwrap_or(0.0)));
    let (path, times) = path.split_once('*').map_or((path, 1.0), |(p, n)| (p, n.parse().unwrap_or(1.0)));
    let Some(entry) = entries.iter().find(|e| e.path == path) else { return find(entries, &stand_in(path)?, mode) };
    match (&entry.values[mode], part) {
        (Value::Color(_), _) => Some(variable(path)),
        (Value::Length(n) | Value::Number(n), _) => Some(number((n * times + plus).max(0.0))),
        (Value::Text(t), "size") => Some(number(t.size)),
        (Value::Text(t), "font") => Some(font(t)),
        (Value::Shadow(layers), _) => shadow(layers),
        _ => None,
    }
}

/// JavaFX takes one name, and uses the system font when it does not know it. A family only has a normal
/// and a bold weight there. The others are families of their own, such as `Inter SemiBold`.
fn font(t: &Text) -> String {
    let Some(name) = named_families(&t.family).first().map(|n| n.replace('"', "")) else {
        return format!("-fx-font-family: \"System\"; -fx-font-weight: {}", if t.weight >= 600 { "bold" } else { "normal" });
    };
    let (own, weight) = match t.weight {
        0..150 => (" Thin", "normal"),
        150..250 => (" ExtraLight", "normal"),
        250..350 => (" Light", "normal"),
        450..550 => (" Medium", "normal"),
        550..650 => (" SemiBold", "normal"),
        650..750 => ("", "bold"),
        750..850 => (" ExtraBold", "normal"),
        850.. => (" Black", "normal"),
        _ => ("", "normal"),
    };
    format!("-fx-font-family: \"{name}{own}\"; -fx-font-weight: {weight}")
}

/// JavaFX draws one shadow per node, so the largest layer stands for all of them.
fn shadow(layers: &[Layer]) -> Option<String> {
    let l = layers.iter().max_by(|a, b| a.blur.total_cmp(&b.blur))?;
    let kind = if l.inset { "innershadow" } else { "dropshadow" };
    // A CSS blur is two standard deviations wide, and a JavaFX radius three.
    let radius = (l.blur * 1.5).min(127.0);
    Some(format!("{kind}(gaussian, {}, {}, 0, {}, {})", hex(&l.color), number(radius), number(l.x), number(l.y)))
}

/// A style class for each text style, such as `type-title-md`. JavaFX has no letter spacing.
fn text_style(e: &Entry, mode: usize) -> Option<Rule> {
    let Value::Text(t) = &e.values[mode] else { return None };
    // Fonts bring about 1.2 times their size themselves.
    let space = (t.size * (t.line_height - 1.2)).max(0.0);
    let lines = [
        format!("{};", font(t)),
        format!("-fx-font-size: {}px;", number(t.size)),
        format!("-fx-line-spacing: {}px;", number(space)),
    ];
    Some((format!(".{}", variable(&e.path).trim_start_matches("-trueline-")), lines.to_vec()))
}

fn numbers(entries: &[Entry]) -> String {
    let mut out = constants(entries, 0, "    ");
    for (name, about, mode) in [
        ("Dark", "What differs in dark mode.", DARK),
        ("MoreContrast", "What differs with more contrast.", MORE),
        ("Compact", "What differs when compact.", COMPACT),
        ("Reduced", "What differs with reduced motion.", REDUCED),
    ] {
        let changed: Vec<Entry> = entries.iter().filter(|e| e.values[mode] != e.values[0]).cloned().collect();
        let list = constants(&changed, mode, "        ");
        if !list.is_empty() {
            out += &format!("\n    /** {about} */\n    public static final class {name} {{\n{list}\n        private {name}() {{}}\n    }}\n");
        }
    }
    out
}

fn constants(entries: &[Entry], mode: usize, pad: &str) -> String {
    let mut out = String::new();
    for e in entries {
        let name: String = ascii(&e.path).chars().map(|c| if c.is_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
        let name = if name.starts_with(|c: char| c.is_ascii_digit()) { format!("_{name}") } else { name };
        let mut line = |kind: &str, name: &str, value: String| {
            out += &format!("{}{pad}public static final {kind} {name} = {value};\n", block_doc(e.description.as_ref(), pad));
        };
        match &e.values[mode] {
            Value::Length(n) | Value::Number(n) => line("double", &name, number(*n)),
            Value::Milliseconds(n) => line("Duration", &name, format!("Duration.millis({})", number(*n))),
            Value::Curve(c) => line("Interpolator", &name, curve(c)),
            Value::Transition { duration, curve: c, .. } => {
                line("Duration", &format!("{name}_DURATION"), format!("Duration.millis({})", number(*duration)));
                line("Interpolator", &format!("{name}_CURVE"), curve(c));
            }
            _ => {}
        }
    }
    out
}

/// JavaFX refuses curves that go past the end, so those stop at it.
fn curve(c: &[f64; 4]) -> String {
    format!("Interpolator.SPLINE({})", c.map(|n| number(n.clamp(0.0, 1.0))).join(", "))
}

#[cfg(test)]
mod tests {
    use crate::samples::{defaults, few, odd};

    #[test]
    fn colours_follow_the_classes_on_the_root() {
        let css = defaults("javafx", "trueline/trueline.css");
        for want in [
            ".root {\n  -trueline-color-action-danger-bg: #bc322d;",
            "\n.root.dark {\n  -trueline-color-action-ghost-bg-hover: #262626;",
            "\n.root.dark.more-contrast {",
            "CHART_COLOR_1_TRANS_20: #1a4fb733;",
            ".button:default, .button.primary {\n  -fx-background-color: -trueline-color-action-primary-border, -trueline-color-action-primary-bg;",
            "\n.root.compact .button, .root.compact .toggle-button {\n  -fx-min-height: 36px;",
            ".type-title-md {\n  -fx-font-family: \"Inter SemiBold\"; -fx-font-weight: normal;\n  -fx-font-size: 24px;",
            "dropshadow(gaussian, #00000014, 4.5, 0, 0, 1)",
        ] {
            assert!(css.contains(want), "missing: {want}\n{css}");
        }
        assert!(!css.contains("primitive") && !css.contains("{color"));
        assert_eq!(css.matches('{').count(), css.matches('}').count());
    }

    #[test]
    fn java_gets_the_numbers() {
        let java = defaults("javafx", "trueline/Trueline.java");
        for want in [
            "    /** Between fields. */\n    public static final double SPACE_STACK_MD = 16;",
            "Duration MOTION_DURATION_FAST = Duration.millis(120);",
            "    public static final class Compact {\n",
            "        public static final double SPACE_STACK_MD = 12;",
            "Duration MOTION_TRANSITION_CONTROL_DURATION = Duration.millis(0);",
        ] {
            assert!(java.contains(want), "missing: {want}\n{java}");
        }
    }

    #[test]
    fn odd_names_and_values() {
        let css = odd("javafx", "trueline/trueline.css");
        assert!(css.contains("-trueline-color-text-class: #00c800;") && css.contains("-trueline-color-text-blu00e5: #0000ff;"), "{css}");
        let java = odd("javafx", "trueline/Trueline.java");
        // JavaFX throws on a curve that goes past the end.
        assert!(java.contains("CUSTOM_BOUNCE = Interpolator.SPLINE(0.3, 0, 0.7, 1);") && java.contains("double GAP_WHILE = 12;"), "{java}");
        // Java reads `\u002a` as a star before it knows what a comment is, and stops at `\users`.
        assert!(java.contains("/** In C:\\ users. Ends \\ u002a\\ u002f here. */") && !java.contains("\\u"), "{java}");
    }

    #[test]
    fn a_button_keeps_its_fill_when_the_theme_has_no_border_for_it() {
        let css = few("javafx", "trueline/trueline.css");
        let want = ".button.primary {\n  -fx-background-color: -trueline-color-action-primary-bg, -trueline-color-action-primary-bg;";
        assert!(css.contains(want), "{css}");
    }
}
