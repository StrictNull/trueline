//! Swing: property files for FlatLaf. All tokens are there under `Trueline.`, and FlatLaf's own keys use them.

use crate::model::{COMPACT, DARK, Entry, MORE, Shade, Text, Value, ascii, entries, fill, general_family, named_families, number, stand_in};
use trueline_export::{File, GENERATED};
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

const KEYS: &str = include_str!("support/trueline.properties");

const ABOUT: &str = "\
# Put these files in a package among your resources, and register it before the look and feel starts:
#
#   FlatLaf.registerCustomDefaultsSource(\"trueline\");
#   FlatLaf.registerCustomDefaultsSource(\"trueline.compact\");       // when compact
#   FlatLaf.registerCustomDefaultsSource(\"trueline.more_contrast\"); // when the person wants more contrast
#   FlatLightLaf.setup();
#
# In code: UIManager.getColor(\"Trueline.color.status.success.fg\"), UIScale.scale(UIManager.getInt(\"Trueline.space.stack.md\")).
# Style classes, set with putClientProperty(\"FlatLaf.styleClass\", …): primary, danger and ghost for a button,
# card for a panel, muted for a label, and type-title-md and the other text styles for any component.
# Register each weight of the font at start with GraphicsEnvironment.registerFont.
";

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let entries = entries(resolver)?;
    let lines = |mode: usize| {
        let mut all: Vec<(String, String)> = entries.iter().flat_map(|e| token(e, mode)).collect();
        all.push((String::new(), String::new()));
        all.extend(fill(KEYS, &|what| find(&entries, what, mode)).lines().map(|l| (String::new(), l.to_string())));
        all.push((String::new(), String::new()));
        all.extend(entries.iter().filter_map(|e| text_style(e, mode)).map(|l| (String::new(), l)));
        all
    };
    let (light, dark) = (lines(0), lines(DARK));
    let write = |path: &str, about: &str, lines: Vec<String>| File {
        path: format!("trueline/{path}.properties"),
        text: format!("# {GENERATED}\n{about}\n{}\n", lines.join("\n").trim()),
    };
    // With its description, in the files a person reads.
    let full = |(about, line): &(String, String)| format!("{about}{line}");
    // Every mode has the same lines, so they can be compared one by one.
    let changes = |from: &[(String, String)], to: &[(String, String)]| -> Vec<String> {
        from.iter().zip(to).filter(|(a, b)| a.1 != b.1).map(|(_, b)| b.1.clone()).collect()
    };
    let same = light.iter().zip(&dark).filter(|(a, b)| a.1 == b.1).map(|(a, _)| full(a)).collect();
    let only = |mine: &[(String, String)], other: &[(String, String)]| -> Vec<String> {
        mine.iter().zip(other).filter(|(a, b)| a.1 != b.1).map(|(a, _)| full(a)).collect()
    };
    let mut out = vec![
        write("FlatLaf", ABOUT, same),
        write("FlatLightLaf", "", only(&light, &dark)),
        write("FlatDarkLaf", "", only(&dark, &light)),
    ];
    for (folder, mode) in [("more_contrast", MORE), ("compact", COMPACT)] {
        for (name, from, to) in [("FlatLightLaf", &light, mode), ("FlatDarkLaf", &dark, mode | DARK)] {
            let changed = changes(from, &lines(to));
            if !changed.is_empty() {
                out.push(write(&format!("{folder}/{name}"), "", changed));
            }
        }
    }
    Ok(out)
}

fn key(path: &str) -> String {
    let clean: String = ascii(path).chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '.') { c } else { '-' }).collect();
    format!("Trueline.{clean}")
}

/// The lines for a token, each with the comment above it.
fn token(e: &Entry, mode: usize) -> Vec<(String, String)> {
    let about: String = e.description.iter().flat_map(|d| d.lines()).map(|l| format!("# {l}\n")).collect();
    let whole = |v: f64| format!("{{integer}}{}", v.round());
    let points = |c: &[f64; 4]| format!("\"{}\"", c.map(number).join(", "));
    let line = |suffix: &str, value: String| (about.clone(), format!("{}{suffix} = {value}", key(&e.path)));
    match &e.values[mode] {
        // FlatLaf takes a key that ends like this for a border.
        Value::Color(c) if e.path.ends_with(".border") => vec![line("", format!("{{color}}{}", hex(c)))],
        Value::Color(c) => vec![line("", hex(c))],
        Value::Length(n) => vec![line("", whole(*n))],
        Value::Number(n) | Value::Em(n) => vec![line("", format!("{{float}}{}", number(*n)))],
        Value::Milliseconds(n) => vec![line("", whole(*n))],
        Value::Curve(c) => vec![line("", points(c))],
        Value::Transition { duration, curve, .. } => vec![line(".duration", whole(*duration)), line(".curve", points(curve))],
        Value::Text(t) => vec![line("", format!("{{font}}{}", font(t)))],
        // FlatLaf draws its own shadow under popups, and Swing has no weights or gradients to name.
        _ => vec![],
    }
}

/// Swing draws in sRGB.
fn hex(c: &Shade) -> String {
    let alpha = if c.alpha < 1.0 { format!("{:02x}", (c.alpha * 255.0).round() as u8) } else { String::new() };
    format!("#{:02x}{:02x}{:02x}{alpha}", c.rgb[0], c.rgb[1], c.rgb[2])
}

/// Values in the keys: `{radius.control}`, `{radius.control*2}`, `{size.control.md*0.5+-10}` and `{type.label.md:font}`.
fn find(entries: &[Entry], what: &str, mode: usize) -> Option<String> {
    let path = what.trim_end_matches(":font");
    let (path, plus) = path.split_once('+').map_or((path, 0.0), |(p, n)| (p, n.parse().unwrap_or(0.0)));
    let (path, times) = path.split_once('*').map_or((path, 1.0), |(p, n)| (p, n.parse().unwrap_or(1.0)));
    let Some(entry) = entries.iter().find(|e| e.path == path) else { return find(entries, &stand_in(path)?, mode) };
    match &entry.values[mode] {
        Value::Color(_) => Some(format!("${}", key(path))),
        Value::Length(n) => Some((n * times + plus).round().max(0.0).to_string()),
        Value::Text(t) => Some(font(t)),
        _ => None,
    }
}

/// `14 "Inter Medium", "Inter"`. FlatLaf takes the first font that exists.
fn font(t: &Text) -> String {
    let own = match t.weight {
        450..550 => " Medium",
        550..650 => " SemiBold",
        _ => "",
    };
    let names = named_families(&t.family);
    let mut list: Vec<String> = names.iter().take(1).filter(|_| !own.is_empty()).map(|n| format!("{n}{own}")).collect();
    list.extend(names.iter().map(|n| (*n).clone()));
    // Java's own names for the general fonts.
    match general_family(&t.family) {
        Some("mono") => list.push("Monospaced".into()),
        Some("serif") => list.push("Serif".into()),
        _ => {}
    }
    let quoted: Vec<String> = list.iter().map(|n| format!("\"{}\"", escape(&n.replace('"', "")))).collect();
    let bold = if t.weight >= 650 || (names.is_empty() && t.weight >= 550) { "bold " } else { "" };
    format!("{bold}{} {}", t.size.round(), quoted.join(", ")).trim().to_string()
}

/// Property files are read as Latin-1.
fn escape(text: &str) -> String {
    text.encode_utf16().map(|u| if u < 128 { char::from(u as u8).to_string() } else { format!("\\u{u:04x}") }).collect()
}

fn text_style(e: &Entry, mode: usize) -> Option<String> {
    let Value::Text(t) = &e.values[mode] else { return None };
    Some(format!("[style].{} = font: {}", e.path.replace('.', "-"), font(t)))
}

#[cfg(test)]
mod tests {
    use crate::samples::{defaults, few, odd};

    #[test]
    fn shared_keys_point_at_tokens_that_follow_the_theme() {
        let both = defaults("swing", "trueline/FlatLaf.properties");
        for want in [
            "\n@accentColor = $Trueline.color.action.primary.bg\n",
            "\nComponent.arc = 16\n",
            "\nButton.default.background = $Trueline.color.action.primary.bg\n",
            "\n@selectionBackground = $Trueline.color.surface.selected\n",
            "\n# Between fields.\nTrueline.space.stack.md = {integer}16\n",
            "\n[style].type-label-md = font: 14 \"Inter Medium\", \"Inter\"\n",
        ] {
            assert!(both.contains(want), "missing: {want}\n{both}");
        }
        assert!(!both.contains("Trueline.color.text.muted = "), "it differs between light and dark");
        assert!(defaults("swing", "trueline/FlatLightLaf.properties").contains("Trueline.color.text.muted = #545454\n"));
        assert!(defaults("swing", "trueline/FlatDarkLaf.properties").contains("Trueline.color.text.muted = #d4d4d4\n"));
    }

    #[test]
    fn other_modes_only_have_what_changes() {
        let compact = defaults("swing", "trueline/compact/FlatLightLaf.properties");
        assert!(compact.contains("Table.rowHeight = 36\n") && !compact.contains("#1") && !compact.contains("Component.arc"), "{compact}");
        let more = defaults("swing", "trueline/more_contrast/FlatDarkLaf.properties");
        assert!(more.contains("Trueline.color.border.control = #fafafa\n") && !more.contains("action.primary"), "{more}");
    }

    #[test]
    fn odd_names_and_values() {
        let both = odd("swing", "trueline/FlatLaf.properties");
        assert!(both.contains("Trueline.color.text.blu00e5 = #0000ff\n") && both.contains("Trueline.color.text.self = #ff000080\n"), "{both}");
        assert!(both.contains("Trueline.custom.loud = {font}bold 20 \"Bob's Font\", \"Serif\"\n"), "{both}");
        // A second line of a description is a comment too.
        assert!(odd("swing", "trueline/FlatLightLaf.properties").contains("\n# Two lines.\n# Three.\n"));
    }

    #[test]
    fn a_button_keeps_its_style_when_the_theme_has_few_tokens() {
        let both = few("swing", "trueline/FlatLaf.properties");
        assert!(both.contains("borderColor: $Trueline.color.action.primary.bg; hoverBackground: $Trueline.color.action.primary.bg; hoverForeground: $Trueline.color.action.primary.fg;"), "{both}");
        assert!(!both.contains("Button.danger"), "{both}");
    }
}
