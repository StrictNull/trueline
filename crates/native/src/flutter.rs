//! Flutter: one Dart file with theme extensions and a function that builds `ThemeData`.

use crate::material;
use crate::model::{
    AXES, Entry, Group, Language, Node, REDUCED, Shade, Text, Value, axes, choose, doc, fill, number, pascal, stand_in, tree,
};
use trueline_export::{File, GENERATED};
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

const DART: Language = Language {
    reserved: &[
        "assert", "await", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum", "extends", "false",
        "final", "finally", "for", "if", "in", "is", "new", "null", "rethrow", "return", "super", "switch", "this", "throw", "true",
        "try", "var", "void", "while", "with", "yield",
    ],
    backticks: false,
    never: &["copyWith", "hashCode", "lerp", "noSuchMethod", "runtimeType", "toString"],
    ascii: true,
};

const SUPPORT: &str = include_str!("support/trueline.dart");

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let root = tree(resolver, &DART)?;
    let mut wrong = Vec::new();
    let (mut types, mut values) = (String::new(), String::new());
    let (mut names, mut chosen, mut extensions) = (String::new(), String::new(), String::new());
    for (name, g) in root.groups() {
        if g.children.iter().any(|(n, _)| n == "type") {
            wrong.push(Problem::new(format!("{}.type", g.path), "uses a name that Flutter's ThemeExtension needs. Rename it"));
        }
        let kind = class(g, true, &mut types);
        let axes = axes(&g.all());
        // One constant for each mode that changes something in this group.
        let constant = |mode: usize| format!("trueline{}{}", pascal(&g.path), mode_name(axes, mode));
        let modes = AXES.len();
        for mode in (0..1 << modes).filter(|m| m & !axes == 0) {
            values += &format!("\nconst {} = {};\n", constant(mode), instance(g, None, mode, ""));
        }
        let by_mode: Vec<String> = (0..1 << modes).map(|m| constant(m & axes & !REDUCED)).collect();
        let test = |axis: usize, on: &str, off: &str| format!("{} ? {on} : {off}", ["dark", "moreContrast", "compact"][axis]);
        chosen += &format!("  final {name} = {};\n", choose(&by_mode, &test));
        extensions += &format!("      {name},\n");
        let found = format!("Theme.of(_context).extension<{kind}>() ?? {}", constant(0));
        names += &match axes & REDUCED {
            0 => format!("  {kind} get {name} => {found};\n"),
            _ => format!("  {kind} get {name} => _reducedMotion ? {} : {found};\n", constant(REDUCED)),
        };
    }
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let line = |(role, code): (&str, String)| {
        let role = if role == "inverseOnSurface" { "onInverseSurface" } else { role };
        format!("      {role}: {code},\n")
    };
    // Flutter dropped these two in favour of `surface` and `surfaceContainerHighest`.
    let old = ["background", "onBackground", "surfaceVariant"];
    let colors: String = material::roles(&material::COLORS, &root).filter(|(r, _)| !old.contains(r)).map(line).collect();
    let texts: String = material::roles(&material::TEXT, &root).map(line).collect();
    let text = SUPPORT
        .replace("GENERATED", GENERATED)
        .replace("  // NAMES\n", &names)
        .replace("  // CHOSEN\n", &chosen)
        .replace("      // EXTENSIONS\n", &extensions)
        .replace("      // COLORS\n", &colors)
        .replace("      // TEXTS\n", &texts);
    let text = fill(&text, &|path| root.code(path).or_else(|| root.code(&stand_in(path)?)));
    let text = text.replace("// VALUES\n", values.trim_start()).replace("// TYPES\n", types.trim_start());
    Ok(vec![File { path: "trueline.dart".into(), text }])
}

/// `DarkMoreContrast`, from the modes that matter for a group.
fn mode_name(axes: usize, mode: usize) -> String {
    [("Light", "Dark"), ("", "MoreContrast"), ("Comfortable", "Compact"), ("Full", "Reduced")]
        .iter()
        .enumerate()
        .filter(|(i, _)| axes & (1 << i) != 0)
        .map(|(i, (off, on))| if mode & (1 << i) == 0 { *off } else { *on })
        .collect()
}

fn type_name(g: &Group, parent: Option<&Group>) -> String {
    match parent.filter(|p| g.in_family(p)) {
        Some(p) => format!("Trueline{}Colors", pascal(p.path.trim_start_matches("color."))),
        None => format!("Trueline{}Tokens", pascal(&g.path)),
    }
}

/// Writes the class for a group and those inside it. Returns its name.
fn class(g: &Group, extension: bool, types: &mut String) -> String {
    let name = type_name(g, None);
    let mut inside = String::new();
    let fields: Vec<(String, String, String)> = g
        .children
        .iter()
        .map(|(n, node)| match node {
            Node::Token(e) => (n.clone(), dart_type(&e.values[0]).to_string(), doc(e.description.as_ref(), "  ")),
            Node::Group(child) if child.in_family(g) => {
                let about = child.tokens().filter_map(|(n, e)| Some(format!("  /// - `{n}`: {}\n", e.description.as_ref()?.replace('\n', " "))));
                (n.clone(), type_name(child, Some(g)), about.collect())
            }
            Node::Group(child) => (n.clone(), class(child, false, &mut inside), String::new()),
        })
        .collect();
    *types += &declaration(&name, &fields, extension);
    if let Some(shared) = g.family() {
        let fields: Vec<_> = shared.tokens().map(|(n, _)| (n.to_string(), "Color".to_string(), String::new())).collect();
        *types += &declaration(&type_name(shared, Some(g)), &fields, false);
    }
    *types += &inside;
    name
}

fn declaration(name: &str, fields: &[(String, String, String)], extension: bool) -> String {
    let each = |write: &dyn Fn(&str, &str) -> String| fields.iter().map(|(n, t, _)| write(n, t)).collect::<String>();
    let base = if extension { format!(" extends ThemeExtension<{name}>") } else { String::new() };
    let (over, lerp, body) = if extension {
        ("  @override\n", format!("{name} lerp(covariant {name}? other, double t)"), "other == null ? this : ")
    } else {
        ("", format!("{name} lerp({name} other, double t)"), "")
    };
    format!(
        "\n@immutable\nclass {name}{base} {{\n  const {name}({{\n{}  }});\n\n{}\n\
         {over}  {name} copyWith({{\n{}  }}) =>\n      {name}(\n{}      );\n\n\
         {over}  {lerp} =>\n      {body}{name}(\n{}      );\n}}\n",
        each(&|n, _| format!("    required this.{n},\n")),
        fields.iter().map(|(n, t, about)| format!("{about}  final {t} {n};\n")).collect::<String>(),
        each(&|n, t| format!("    {t}? {n},\n")),
        each(&|n, _| format!("        {n}: {n} ?? this.{n},\n")),
        each(&|n, t| format!("        {n}: {},\n", between(t, n))),
    )
}

/// The value on the way from one theme to another.
fn between(kind: &str, n: &str) -> String {
    match kind {
        "double" => format!("{n} + (other.{n} - {n}) * t"),
        "Color" | "TextStyle" | "FontWeight" | "LinearGradient" => format!("{kind}.lerp({n}, other.{n}, t)!"),
        "BorderSide" => format!("BorderSide.lerp({n}, other.{n}, t)"),
        "List<BoxShadow>" => format!("BoxShadow.lerpList({n}, other.{n}, t)!"),
        "Duration" => format!("lerpDuration({n}, other.{n}, t)"),
        k if k.starts_with("Trueline") && k != "TruelineTransition" => format!("{n}.lerp(other.{n}, t)"),
        _ => format!("t < 0.5 ? {n} : other.{n}"),
    }
}

fn instance(g: &Group, parent: Option<&Group>, mode: usize, pad: &str) -> String {
    let inner = format!("{pad}  ");
    let fields: String = g
        .children
        .iter()
        .map(|(n, node)| {
            let value = match node {
                Node::Token(e) => literal(e, mode),
                Node::Group(child) => instance(child, Some(g), mode, &inner),
            };
            format!("{inner}{n}: {value},\n")
        })
        .collect();
    format!("{}(\n{fields}{pad})", type_name(g, parent))
}

fn dart_type(v: &Value) -> &'static str {
    match v {
        Value::Color(_) => "Color",
        Value::Length(_) | Value::Number(_) | Value::Em(_) => "double",
        Value::Family(_) => "List<String>",
        Value::Weight(_) => "FontWeight",
        Value::Milliseconds(_) => "Duration",
        Value::Curve(_) => "Curve",
        Value::Text(_) => "TextStyle",
        Value::Shadow(_) => "List<BoxShadow>",
        Value::Transition { .. } => "TruelineTransition",
        Value::Dash(_) => "List<double>",
        Value::Border { .. } => "BorderSide",
        Value::Gradient(_) => "LinearGradient",
    }
}

fn literal(e: &Entry, mode: usize) -> String {
    let list = |items: Vec<String>| format!("[{}]", items.join(", "));
    let curve = |c: &[f64; 4]| format!("Cubic({})", c.map(number).join(", "));
    let time = |n: f64| format!("Duration(milliseconds: {})", number(n.round()));
    match &e.values[mode] {
        Value::Color(c) => color(c),
        Value::Length(n) | Value::Number(n) | Value::Em(n) => number(*n),
        Value::Family(names) => list(families(names)),
        Value::Weight(w) => weight(*w),
        Value::Milliseconds(n) => time(*n),
        Value::Curve(c) => curve(c),
        Value::Text(t) => text_style(t),
        Value::Shadow(layers) => {
            // Flutter cannot draw an inset shadow.
            let layers = layers.iter().filter(|l| !l.inset).map(|l| {
                format!(
                    "BoxShadow(color: {}, offset: Offset({}, {}), blurRadius: {}, spreadRadius: {})",
                    color(&l.color), number(l.x), number(l.y), number(l.blur), number(l.spread)
                )
            });
            list(layers.collect())
        }
        Value::Transition { duration, delay, curve: c } => {
            format!("TruelineTransition(duration: {}, delay: {}, curve: {})", time(*duration), time(*delay), curve(c))
        }
        Value::Dash(d) => list(d.iter().map(|n| number(*n)).collect()),
        Value::Border { width, color: c, .. } => format!("BorderSide(width: {}, color: {})", number(*width), color(c)),
        Value::Gradient(stops) => format!(
            "LinearGradient(colors: {}, stops: {})",
            list(stops.iter().map(|(_, c)| color(c)).collect()),
            list(stops.iter().map(|(at, _)| number(*at)).collect())
        ),
    }
}

/// Always sRGB: `Color` only knows Display P3 from Flutter 3.27, and only draws it on iOS.
fn color(c: &Shade) -> String {
    format!("Color(0x{:02X}{:02X}{:02X}{:02X})", (c.alpha * 255.0).round() as u8, c.rgb[0], c.rgb[1], c.rgb[2])
}

fn weight(w: u16) -> String {
    format!("FontWeight.w{}", (f64::from(w) / 100.0).round().clamp(1.0, 9.0) * 100.0)
}

/// Font names as Dart strings. Of the general names, Android knows two and iOS none.
fn families(names: &[String]) -> Vec<String> {
    let browser_only = |n: &&String| {
        !n.starts_with("ui-") && !matches!(n.as_str(), "system-ui" | "sans-serif" | "-apple-system" | "BlinkMacSystemFont" | "inherit")
    };
    names
        .iter()
        .filter(browser_only)
        .map(|n| format!("'{}'", n.replace('\\', "\\\\").replace('\'', "\\'").replace('$', "\\$")))
        .collect()
}

fn text_style(t: &Text) -> String {
    let names = families(&t.family);
    let family = names.first().map(|n| format!("fontFamily: {n}, ")).unwrap_or_default();
    let others = if names.len() > 1 { format!("fontFamilyFallback: [{}], ", names[1..].join(", ")) } else { String::new() };
    format!(
        "TextStyle({family}{others}fontSize: {}, fontWeight: {}, height: {}, letterSpacing: {}, leadingDistribution: TextLeadingDistribution.even)",
        number(t.size), weight(t.weight), number(t.line_height), number(t.tracking)
    )
}

#[cfg(test)]
mod tests {
    use crate::samples::{defaults, odd};

    #[test]
    fn default_tokens() {
        let dart = defaults("flutter", "trueline.dart");
        for want in [
            "class TruelineColorTokens extends ThemeExtension<TruelineColorTokens> {",
            "  /// The page itself.\n  final Color page;",
            "  final TruelineActionColors danger;",
            "        page: Color.lerp(page, other.page, t)!,",
            "const truelineColorDarkMoreContrast = TruelineColorTokens(",
            "  final color = moreContrast ? dark ? truelineColorDarkMoreContrast : truelineColorLightMoreContrast : dark ? truelineColorDark : truelineColorLight;",
            "  TruelineMotionTokens get motion => _reducedMotion ? truelineMotionReduced : ",
            "      primary: color.action.primary.bg,",
            "    filledButtonTheme: FilledButtonThemeData(style: _button(color.action.primary.bg, ",
            "    default_: Color(0xFFE5E5E5),",
            "  chart: TruelineColorChartTokens(\n    chart1: Color(0xFF1A4FB7),",
        ] {
            assert!(dart.contains(want), "missing: {want}\n{dart}");
        }
        assert!(!dart.contains("primitive") && !dart.contains("{color."));
    }

    #[test]
    fn odd_names_and_values() {
        let dart = odd("flutter", "trueline.dart");
        for want in [
            // Outside sRGB, so the nearest colour.
            "    class_: Color(0xFF00C800),",
            "    in_: Color(0xFFFF0000),",
            "    blu00e5: Color(0xFF0000FF),",
            "  hashCode_: -2,",
            "TextStyle(fontFamily: 'Bob\\'s Font', fontFamilyFallback: ['serif'], fontSize: 20, fontWeight: FontWeight.w900,",
            "LinearGradient(colors: [Color(0xFF00C800), Color(0xFFFF0000)], stops: [0, 1])",
            "const truelineGapCompact = TruelineGapTokens(\n  while_: 8,",
        ] {
            assert!(dart.contains(want), "missing: {want}\n{dart}");
        }
        assert!(!dart.contains("buttonTheme: FilledButton"), "a theme part without its tokens is left out");
    }
}
