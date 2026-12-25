//! Jetpack Compose and Compose Desktop: one Kotlin file with a theme and a mapping to Material 3.

use crate::material;
use crate::model::{
    Entry, Group, Language, Layer, Node, Shade, Text, Value, block_doc, choose, general_family, number, pascal, tree,
};
use trueline_export::{File, GENERATED};
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

const KOTLIN: Language = Language {
    reserved: &[
        "as", "break", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object", "package",
        "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while",
    ],
    backticks: true,
    // The JVM has its own `getClass`.
    never: &["class"],
    ascii: false,
};

const SUPPORT: &str = include_str!("support/trueline.kt");

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let root = tree(resolver, &KOTLIN)?;
    let mut types = String::new();
    let (mut locals, mut names, mut provided) = (String::new(), String::new(), String::new());
    for (name, g) in root.groups() {
        let kind = class(g, &mut types);
        locals += &format!("val Local{kind} = staticCompositionLocalOf {{ {kind}(TruelineSettings()) }}\n");
        names += &format!("    val {name}: {kind}\n        @Composable @ReadOnlyComposable get() = Local{kind}.current\n\n");
        provided += &format!("        Local{kind} provides remember(settings) {{ {kind}(settings) }},\n");
    }
    // The mapping reads the tokens of the current theme through `Trueline`.
    let line = |(role, code): (&str, String)| format!("    {role} = Trueline.{code},\n");
    let colors: String = material::roles(&material::COLORS, &root).map(line).collect();
    let texts: String = material::roles(&material::TEXT, &root).map(line).collect();
    let shapes: String = [
        ("extraSmall", "radius.sm"), ("small", "radius.control"), ("medium", "radius.card"), ("large", "radius.overlay"),
        ("extraLarge", "radius.overlay"),
    ]
    .iter()
    .filter_map(|(role, path)| Some(format!("    {role} = RoundedCornerShape(Trueline.{}),\n", root.code(path)?)))
    .collect();
    let text = SUPPORT
        .replace("GENERATED", GENERATED)
        .replace("// FONTS\n", &fonts(&root))
        .replace("// LOCALS\n", &locals)
        .replace("    // NAMES", names.trim_end_matches("\n\n"))
        .replace("        // PROVIDED\n", &provided)
        .replace("    // COLORS\n", &colors)
        .replace("    // TEXTS\n", &texts)
        .replace("    // SHAPES\n", &shapes)
        .replace("// TYPES\n", types.trim_start_matches('\n'));
    Ok(vec![File { path: "Trueline.kt".into(), text }])
}

/// The app brings its own font files, so each font token is an option with a system font as default.
fn fonts(root: &Group) -> String {
    let all = root.all();
    let list: Vec<(&str, &Entry)> =
        all.iter().filter_map(|e| Some((e.path.strip_prefix("font.family.")?, *e))).filter(|(n, _)| !n.contains('.')).collect();
    let sibling = |e: &Entry| e.alias.as_ref().and_then(|a| list.iter().find(|(_, o)| o.path == *a));
    let mut lines: Vec<(usize, String)> = Vec::new();
    for (name, e) in &list {
        let Value::Family(names) = &e.values[0] else { continue };
        let name = KOTLIN.name(name, "family");
        let default = sibling(e).map_or_else(|| system_font(names).to_string(), |(other, _)| KOTLIN.name(other, "family"));
        let wanted = names.join(", ");
        let steps = std::iter::successors(sibling(e), |(_, o)| sibling(o)).count();
        lines.push((steps, format!("    /** {wanted}. */\n    val {name}: FontFamily = {default},\n")));
    }
    // A default can only use what stands before it.
    lines.sort_by_key(|(steps, _)| *steps);
    lines.into_iter().map(|(_, l)| l).collect()
}

fn system_font(names: &[String]) -> &'static str {
    match general_family(names) {
        Some("mono") => "FontFamily.Monospace",
        Some("serif") => "FontFamily.Serif",
        _ => "FontFamily.Default",
    }
}

/// Writes the class for a group and those inside it. Returns its name.
fn class(g: &Group, types: &mut String) -> String {
    let kind = format!("Trueline{}Tokens", pascal(&g.path));
    let mut body = String::new();
    let mut inside = String::new();
    for (name, node) in &g.children {
        match node {
            Node::Token(e) => {
                let about = block_doc(e.description.as_ref(), "    ");
                body += &format!("{about}    val {name}: {} = {}\n", kotlin_type(&e.values[0]), expression(e));
            }
            Node::Group(child) if child.in_family(g) => {
                let fields: String = child.tokens().map(|(n, e)| format!("        {n} = {},\n", expression(e))).collect();
                let about = child.tokens().filter_map(|(n, e)| Some(format!("{n}: {}", e.description.as_ref()?.replace('\n', " "))));
                let about: Vec<String> = about.collect();
                let about = (!about.is_empty()).then(|| about.join("\n"));
                body += &format!("{}    val {name} = {}(\n{fields}    )\n", block_doc(about.as_ref(), "    "), family_name(g));
            }
            Node::Group(child) => body += &format!("    val {name} = {}(settings)\n", class(child, &mut inside)),
        }
    }
    *types += &format!("\n@Immutable\nclass {kind} internal constructor(settings: TruelineSettings) {{\n{body}}}\n");
    if let Some(first) = g.family() {
        let fields: String = first.tokens().map(|(n, _)| format!("    val {n}: Color,\n")).collect();
        *types += &format!("\n@Immutable\ndata class {}(\n{fields})\n", family_name(g));
    }
    *types += &inside;
    kind
}

fn family_name(g: &Group) -> String {
    format!("Trueline{}Colors", pascal(g.path.trim_start_matches("color.")))
}

fn kotlin_type(v: &Value) -> &'static str {
    match v {
        Value::Color(_) => "Color",
        Value::Length(_) => "Dp",
        Value::Number(_) => "Float",
        Value::Em(_) => "TextUnit",
        Value::Family(_) => "FontFamily",
        Value::Weight(_) => "FontWeight",
        Value::Milliseconds(_) => "Int",
        Value::Curve(_) => "Easing",
        Value::Text(_) => "TextStyle",
        Value::Shadow(_) => "TruelineShadow",
        Value::Transition { .. } => "TruelineTransition",
        Value::Dash(_) => "List<Dp>",
        Value::Border { .. } => "TruelineBorder",
        Value::Gradient(_) => "List<Pair<Float, Color>>",
    }
}

fn expression(e: &Entry) -> String {
    let own_font = e.path.strip_prefix("font.family.").filter(|n| !n.contains('.'));
    if let Some(name) = own_font {
        return format!("settings.fonts.{}", KOTLIN.name(name, "family"));
    }
    let by_mode: Vec<String> = e.values.iter().map(literal).collect();
    choose(&by_mode, &|axis, on, off| {
        format!("if (settings.{}) {on} else {off}", ["dark", "moreContrast", "compact", "reducedMotion"][axis])
    })
}

fn measure(v: f64, unit: &str) -> String {
    if v < 0.0 { format!("({}).{unit}", number(v)) } else { format!("{}.{unit}", number(v)) }
}

fn curve(c: &[f64; 4]) -> String {
    format!("CubicBezierEasing({})", c.map(|n| number(n) + "f").join(", "))
}

fn literal(v: &Value) -> String {
    let dashes = |list: &[f64]| format!("listOf({})", list.iter().map(|n| measure(*n, "dp")).collect::<Vec<_>>().join(", "));
    match v {
        Value::Color(c) => color(c),
        Value::Length(n) => measure(*n, "dp"),
        Value::Number(n) => number(*n) + "f",
        Value::Em(n) => measure(*n, "em"),
        Value::Family(names) => system_font(names).into(),
        Value::Weight(w) => format!("FontWeight({w})"),
        Value::Milliseconds(n) => number(n.round()),
        Value::Curve(c) => curve(c),
        Value::Text(t) => text_style(t),
        Value::Shadow(layers) => format!("TruelineShadow({})", layers.iter().map(layer).collect::<Vec<_>>().join(", ")),
        Value::Transition { duration, delay, curve: c } => {
            format!("TruelineTransition({}, {}, {})", number(duration.round()), number(delay.round()), curve(c))
        }
        Value::Dash(d) => dashes(d),
        Value::Border { width, dash, color: c } => format!("TruelineBorder({}, {}, {})", measure(*width, "dp"), color(c), dashes(dash)),
        Value::Gradient(stops) => {
            format!("listOf({})", stops.iter().map(|(at, c)| format!("{}f to {}", number(*at), color(c))).collect::<Vec<_>>().join(", "))
        }
    }
}

fn color(c: &Shade) -> String {
    match c.p3 {
        Some(p3) => format!("p3({}, {}f)", p3.map(|v| number(v) + "f").join(", "), number(c.alpha)),
        None => format!("Color(0x{:02X}{:02X}{:02X}{:02X})", (c.alpha * 255.0).round() as u8, c.rgb[0], c.rgb[1], c.rgb[2]),
    }
}

fn layer(l: &Layer) -> String {
    let d = |v| measure(v, "dp");
    let inset = if l.inset { ", inset = true" } else { "" };
    format!("TruelineShadowLayer({}, {}, {}, {}, {}{inset})", color(&l.color), d(l.x), d(l.y), d(l.blur), d(l.spread))
}

fn text_style(t: &Text) -> String {
    let own = t.family_token.as_ref().map(|n| format!("settings.fonts.{}", KOTLIN.name(n, "family")));
    let family = own.unwrap_or_else(|| system_font(&t.family).into());
    format!(
        "textStyle({family}, {}, FontWeight({}), {}, {})",
        measure(t.size, "sp"), t.weight, measure(t.size * t.line_height, "sp"), measure(t.tracking, "sp")
    )
}

#[cfg(test)]
mod tests {
    use crate::samples::{defaults, odd};

    #[test]
    fn default_tokens() {
        let kotlin = defaults("compose", "Trueline.kt");
        for want in [
            "    /** The page itself. */\n    val page: Color = if (settings.dark) Color(0xFF0A0A0A) else Color(0xFFFFFFFF)",
            "        bg = if (settings.dark) Color(0xFF2261DD) else Color(0xFF1A4FB7),",
            "    primary = Trueline.color.action.primary.bg,",
            "    small = RoundedCornerShape(Trueline.radius.control),",
            "    labelLarge = Trueline.type.label.md,",
            "    val body: FontFamily = sans,",
            "    val heading: FontFamily = body,",
            "textStyle(settings.fonts.body, 14.sp, FontWeight(500), 17.5.sp, 0.sp)",
            "val tight: TextUnit = (-0.02).em",
            "val fast: Int = if (settings.reducedMotion) 0 else 120",
        ] {
            assert!(kotlin.contains(want), "missing: {want}\n{kotlin}");
        }
        assert!(!kotlin.contains("primitive"));
    }

    #[test]
    fn odd_names_and_values() {
        let kotlin = odd("compose", "Trueline.kt");
        for want in [
            "val class_: Color = p3(0.101f, 0.7712f, 0f, 1f)",
            "val `in`: Color = p3(1f, 0f, 0f, 1f)",
            "val self: Color = Color(0x80FF0000)",
            "val `while`: Dp = if (settings.compact) 8.dp else 12.dp",
            "     * Ends * / a comment, costs $5 and has {braces.here}.\n     * Two lines.\n     * Three.",
            "val sunset: List<Pair<Float, Color>> = listOf(0f to p3(",
            "val line: TruelineBorder = TruelineBorder(1.5.dp, p3(1f, 0f, 0f, 1f), listOf(4.dp, 2.dp))",
        ] {
            assert!(kotlin.contains(want), "missing: {want}\n{kotlin}");
        }
    }
}
