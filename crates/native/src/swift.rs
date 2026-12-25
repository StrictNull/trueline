//! SwiftUI: one Swift file for iOS, macOS, tvOS, watchOS and visionOS.

use crate::model::{
    Entry, Group, Language, Layer, Node, REDUCED, Shade, Text, Value, axes, choose, doc, general_family, named_families, number, pascal,
    quoted, tree,
};
use trueline_export::{File, GENERATED};
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

const SWIFT: Language = Language {
    reserved: &[
        "as", "associatedtype", "break", "case", "catch", "class", "continue", "default", "defer", "deinit", "do", "else", "enum",
        "extension", "fallthrough", "false", "fileprivate", "for", "func", "guard", "if", "import", "in", "init", "inout", "internal",
        "is", "let", "nil", "operator", "precedencegroup", "private", "protocol", "public", "repeat", "rethrows", "return", "static",
        "struct", "subscript", "super", "switch", "throw", "throws", "true", "try", "typealias", "var", "where", "while",
    ],
    backticks: true,
    never: &["self", "init"],
    ascii: false,
};

const SUPPORT: &str = include_str!("support/trueline.swift");

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let root = tree(resolver, &SWIFT)?;
    let wrong: Vec<Problem> = root
        .all()
        .into_iter()
        .filter(|e| matches!(e.values[0], Value::Color(_)) && (0..e.values.len()).any(|m| e.values[m] != e.values[m & 3]))
        .map(|e| Problem::new(&e.path, "changes with density or motion. SwiftUI colours can only follow the theme and contrast"))
        .collect();
    if !wrong.is_empty() {
        return Err(wrong);
    }

    let mut names = String::new();
    let mut types = String::new();
    let mut theme = String::new();
    for (name, g) in root.groups() {
        if g.all().iter().all(|e| matches!(e.values[0], Value::Color(_))) {
            names += &colors(name, g, "    ", &mut types);
            names += "\n";
            continue;
        }
        let kind = structure(g, &mut types);
        // Asking the system about motion is only allowed on the main actor.
        let (actor, mode) = if axes(&g.all()) & REDUCED != 0 { ("@MainActor ", ".system") } else { ("", "TruelineMode()") };
        names += &format!("    {actor}public static var {name}: {kind} {{ {kind}(mode: {mode}) }}\n\n");
        theme += &format!("    public var {name}: Trueline.{kind} {{ Trueline.{kind}(mode: mode) }}\n");
    }
    let text = SUPPORT
        .replace("GENERATED", GENERATED)
        .replace("    // NAMES", names.trim_matches('\n'))
        .replace("    // TYPES", types.trim_matches('\n'))
        .replace("    // THEME", theme.trim_end_matches('\n'));
    Ok(vec![File { path: "Trueline.swift".into(), text }])
}

/// Colours are found without a view, because each of them follows the mode by itself.
fn colors(name: &str, g: &Group, pad: &str, types: &mut String) -> String {
    let inner = format!("{pad}    ");
    let mut out = format!("{pad}public enum {name} {{\n");
    for (name, node) in &g.children {
        match node {
            Node::Token(e) => out += &format!("{}{inner}public static let {name} = {}\n", doc(e.description.as_ref(), &inner), expression(e)),
            Node::Group(child) if child.in_family(g) => {
                out += &format!("{}{inner}public static let {name} = {}\n", family_doc(child, &inner), family_value(g, child, &inner));
            }
            Node::Group(child) => out += &colors(name, child, &inner, types),
        }
    }
    family_type(g, types);
    out + pad + "}\n"
}

fn family_doc(g: &Group, pad: &str) -> String {
    g.tokens().filter_map(|(n, e)| Some(format!("{pad}/// - `{n}`: {}\n", e.description.as_ref()?.replace('\n', " ")))).collect()
}

fn family_name(g: &Group) -> String {
    pascal(g.path.trim_start_matches("color.")) + "Colors"
}

fn family_value(parent: &Group, g: &Group, pad: &str) -> String {
    let list: Vec<String> = g.tokens().map(|(n, e)| format!("{pad}    {}: {}", n.trim_matches('`'), expression(e))).collect();
    format!("{}(\n{}\n{pad})", family_name(parent), list.join(",\n"))
}

fn family_type(g: &Group, types: &mut String) {
    let Some(first) = g.family() else { return };
    let fields: String = first.tokens().map(|(n, _)| format!("        public let {n}: Color\n")).collect();
    *types += &format!("\n    public struct {}: Sendable {{\n{fields}    }}\n", family_name(g));
}

/// A type that knows the mode. Returns its name.
fn structure(g: &Group, types: &mut String) -> String {
    let kind = pascal(&g.path) + "Tokens";
    let mut body = String::new();
    for (name, node) in &g.children {
        match node {
            Node::Token(e) => {
                let about = doc(e.description.as_ref(), "        ");
                body += &format!("{about}        public var {name}: {} {{ {} }}\n", swift_type(&e.values[0]), expression(e));
            }
            Node::Group(child) if child.in_family(g) => {
                let value = family_value(g, child, "        ");
                body += &format!("{}        public var {name}: {} {{ {value} }}\n", family_doc(child, "        "), family_name(g));
            }
            Node::Group(child) => {
                let kind = structure(child, types);
                body += &format!("        public var {name}: {kind} {{ {kind}(mode: mode) }}\n");
            }
        }
    }
    family_type(g, types);
    *types += &format!("\n    public struct {kind}: Sendable {{\n        let mode: TruelineMode\n\n{body}    }}\n");
    kind
}

fn swift_type(v: &Value) -> &'static str {
    match v {
        Value::Color(_) => "Color",
        Value::Length(_) | Value::Em(_) => "CGFloat",
        Value::Number(_) => "Double",
        Value::Family(_) => "FontFamily",
        Value::Weight(_) => "Font.Weight",
        Value::Milliseconds(_) => "TimeInterval",
        Value::Curve(_) => "Curve",
        Value::Text(_) => "TextStyle",
        Value::Shadow(_) => "Shadow",
        Value::Transition { .. } => "Motion",
        Value::Dash(_) => "[CGFloat]",
        Value::Border { .. } => "Border",
        Value::Gradient(_) => "Gradient",
    }
}

fn expression(e: &Entry) -> String {
    let by_mode: Vec<String> = (0..e.values.len())
        .map(|mode| {
            let look = |i: usize| &e.values[mode & !3 | i];
            // Colours follow the mode by themselves, unless the other values around them change too.
            let same = (1..4).all(|i| literal(look(i), &|_, _| String::new()) == literal(look(0), &|_, _| String::new()));
            if !same {
                return literal(&e.values[mode], &|_, c| format!("shade({})", rgb(c)));
            }
            let all: Vec<Vec<Shade>> = (0..4).map(|i| shades(look(i))).collect();
            literal(look(0), &|at, _| shade([0, 1, 2, 3].map(|i| all[i][at])))
        })
        .collect();
    choose(&by_mode, &|axis, on, off| format!("mode.{} ? {on} : {off}", ["dark", "moreContrast", "compact", "reducedMotion"][axis]))
}

fn shades(v: &Value) -> Vec<Shade> {
    match v {
        Value::Color(c) | Value::Border { color: c, .. } => vec![*c],
        Value::Shadow(layers) => layers.iter().map(|l| l.color).collect(),
        Value::Gradient(stops) => stops.iter().map(|(_, c)| *c).collect(),
        _ => vec![],
    }
}

fn rgb(c: &Shade) -> String {
    let alpha = if c.alpha < 1.0 { format!(", {}", number(c.alpha)) } else { String::new() };
    match c.p3 {
        Some([r, g, b]) => format!("p3({}, {}, {}{alpha})", number(r), number(g), number(b)),
        None => format!("rgb(0x{:02X}{:02X}{:02X}{alpha})", c.rgb[0], c.rgb[1], c.rgb[2]),
    }
}

/// Light, dark, and both with more contrast. What does not change is left out.
fn shade([light, dark, more, dark_more]: [Shade; 4]) -> String {
    let mut out = format!("shade({}", rgb(&light));
    for (name, c, without) in [("dark", dark, light), ("more", more, light), ("darkMore", dark_more, dark)] {
        if c != without {
            out += &format!(", {name}: {}", rgb(&c));
        }
    }
    out + ")"
}

/// `color` writes a colour, given its place in the value.
fn literal(v: &Value, color: &dyn Fn(usize, &Shade) -> String) -> String {
    let lengths = |list: &[f64]| list.iter().map(|n| number(*n)).collect::<Vec<_>>().join(", ");
    match v {
        Value::Color(c) => color(0, c),
        Value::Length(n) | Value::Number(n) | Value::Em(n) => number(*n),
        Value::Family(names) => family(names),
        Value::Weight(w) => weight(*w).into(),
        Value::Milliseconds(n) => number(n / 1000.0),
        Value::Curve(c) => format!("Curve({})", lengths(c)),
        Value::Text(t) => text_style(t),
        Value::Shadow(layers) => {
            let list: Vec<String> = layers.iter().enumerate().map(|(i, l)| layer(l, &color(i, &l.color))).collect();
            format!("Shadow([\n            {}\n        ])", list.join(",\n            "))
        }
        Value::Transition { duration, delay, curve } => {
            format!("Motion(duration: {}, delay: {}, curve: Curve({}))", number(duration / 1000.0), number(delay / 1000.0), lengths(curve))
        }
        Value::Dash(d) => format!("[{}]", lengths(d)),
        Value::Border { width, dash, color: c } => format!("Border(width: {}, dash: [{}], color: {})", number(*width), lengths(dash), color(0, c)),
        Value::Gradient(stops) => {
            let stop = |(i, (at, c)): (usize, &(f64, Shade))| format!(".init(color: {}, location: {})", color(i, c), number(*at));
            format!("Gradient(stops: [{}])", stops.iter().enumerate().map(stop).collect::<Vec<_>>().join(", "))
        }
    }
}

fn layer(l: &Layer, color: &str) -> String {
    let inset = if l.inset { ", inset: true" } else { "" };
    format!("ShadowLayer(color: {color}, x: {}, y: {}, blur: {}, spread: {}{inset})", number(l.x), number(l.y), number(l.blur), number(l.spread))
}

fn family(names: &[String]) -> String {
    match general_family(&names[..1]) {
        Some("mono") => ".system(.monospaced)".into(),
        Some("serif") => ".system(.serif)".into(),
        Some(_) => ".system(.default)".into(),
        None => named_families(names).first().map_or(".system(.default)".into(), |n| format!(".named({})", quoted(n))),
    }
}

fn weight(w: u16) -> &'static str {
    match w {
        0..150 => ".ultraLight",
        150..250 => ".thin",
        250..350 => ".light",
        350..450 => ".regular",
        450..550 => ".medium",
        550..650 => ".semibold",
        650..750 => ".bold",
        750..850 => ".heavy",
        _ => ".black",
    }
}

fn text_style(t: &Text) -> String {
    // Apple's own sizes. The nearest one decides how the text grows with Dynamic Type.
    let sizes = [
        (34.0, ".largeTitle"), (28.0, ".title"), (22.0, ".title2"), (20.0, ".title3"), (17.0, ".body"), (16.0, ".callout"),
        (15.0, ".subheadline"), (13.0, ".footnote"), (12.0, ".caption"), (11.0, ".caption2"),
    ];
    let near = sizes.iter().min_by(|a, b| (a.0 - t.size).abs().total_cmp(&(b.0 - t.size).abs())).map_or(".body", |s| s.1);
    format!(
        "TextStyle(family: {}, size: {}, weight: {}, tracking: {}, lineHeight: {}, relativeTo: {near})",
        family(&t.family), number(t.size), weight(t.weight), number(t.tracking), number(t.line_height)
    )
}

#[cfg(test)]
mod tests {
    use crate::samples::{defaults, odd};

    #[test]
    fn default_tokens() {
        let swift = defaults("swiftui", "Trueline.swift");
        for want in [
            "            /// The page itself.\n            public static let page = shade(rgb(0xFFFFFF), dark: rgb(0x0A0A0A))",
            "public static let primary = ActionColors(\n                bg: shade(rgb(0x1A4FB7), dark: rgb(0x2261DD)),",
            "public static let control = shade(rgb(0x737373), dark: rgb(0xA1A1A1), more: rgb(0x0A0A0A), darkMore: rgb(0xFAFAFA))",
            "public var md: CGFloat { mode.compact ? 36 : 40 }",
            "    @MainActor public static var motion: MotionTokens { MotionTokens(mode: .system) }",
            "public var fast: TimeInterval { mode.reducedMotion ? 0 : 0.12 }",
            "TextStyle(family: .named(\"Inter\"), size: 14, weight: .medium, tracking: 0, lineHeight: 1.25, relativeTo: .",
            "public var mono: FontFamily { .system(.monospaced) }",
            "public static let `default` = shade(",
        ] {
            assert!(swift.contains(want), "missing: {want}\n{swift}");
        }
        assert!(!swift.contains("primitive") && !swift.contains("// NAMES"));
    }

    #[test]
    fn odd_names_and_values() {
        let swift = odd("swiftui", "Trueline.swift");
        for want in [
            "public static let `class` = shade(p3(0.101, 0.7712, 0))",
            "public static let `in` = shade(p3(1, 0, 0))",
            "/// Deprecated: Use color.text.in.\n            /// Not this one.\n            public static let self_ = shade(rgb(0xFF0000, 0.5))",
            "public static let color2024 = ",
            "public var `is`: Double { 0.5 }",
            "public var line: Border { Border(width: 1.5, dash: [4, 2], color: shade(p3(1, 0, 0))) }",
            "public var focus: CGFloat { mode.moreContrast ? 4 : 2 }",
            "public var raised: Shadow { mode.dark ? Shadow([",
            // Two of the three groups are alike, and the third gets a type of its own.
            "public static let new = ActionColors(",
            "public enum odd {",
        ] {
            assert!(swift.contains(want), "missing: {want}\n{swift}");
        }
    }
}
