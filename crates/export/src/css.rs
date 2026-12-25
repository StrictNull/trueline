//! Plain CSS for any framework: the variables, the modes and a class per text style.

use crate::tailwind::Tailwind;
use crate::{File, GENERATED};
use trueline_tokens::dtcg::Problem;
use trueline_tokens::resolver::Resolver;

pub fn files(resolver: &Resolver) -> Result<Vec<File>, Vec<Problem>> {
    let t = Tailwind::new(resolver)?;
    Ok(vec![File { path: "trueline.css".into(), text: variables(&t) + &text_styles(&t) }])
}

/// Every variable, and the ones that change in each mode.
pub(crate) fn variables(t: &Tailwind) -> String {
    format!("/* {GENERATED} */\n\n{}", rules(t))
}

pub(crate) fn rules(t: &Tailwind) -> String {
    let mut out = ":root {\n".to_string();
    // A font that starts with `var(--font-sans)` is set by the app, and a variable cannot refer to itself.
    let is_ours = |name: &String, value: &str| !t.own.keep.contains(name) && !value.contains(&format!("var({name})"));
    for (name, v) in t.base.iter().filter(|(name, v)| is_ours(name, &v.value)) {
        out += &format!("  {name}: {};\n", v.value);
    }
    out + "}\n" + &t.modes()
}

/// `.text-body-md` and the others. One variable cannot hold a complete text style.
fn text_styles(t: &Tailwind) -> String {
    let mut out = String::new();
    for style in t.base.keys().filter_map(|n| n.strip_prefix("--")?.strip_suffix("--font-family")) {
        out += &format!(
            "\n.{style} {{\n  font-family: var(--{style}--font-family);\n  font-size: var(--{style});\n  \
line-height: var(--{style}--line-height);\n  letter-spacing: var(--{style}--letter-spacing);\n  \
font-weight: var(--{style}--font-weight);\n}}\n"
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;

    fn defaults() -> Tailwind {
        let doc = defaults::file("tokens.resolver.json");
        let r = Resolver::new(&doc, |f| Ok(defaults::file(f))).ok().unwrap();
        Tailwind::new(&r).unwrap_or_else(|p| panic!("{p:#?}"))
    }

    #[test]
    fn every_tailwind_variable_is_here_with_the_same_value() {
        let t = defaults();
        let (ours, tailwind) = (variables(&t), t.stylesheet());
        for (name, v) in t.base.iter().chain(t.blocks.iter().flat_map(|b| &b.changes)) {
            let line = format!(" {name}: {};\n", v.value);
            assert!(ours.contains(&line) && tailwind.contains(&line), "{line}");
        }
        assert!(!ours.contains("@theme") && !ours.contains("@utility") && !ours.contains("primitive"));
    }

    #[test]
    fn modes_have_their_own_blocks() {
        let css = variables(&defaults());
        for want in [
            "\n.dark {\n",
            "@media (prefers-contrast: more) {\n  :root, .light, .dark {\n    --",
            "\n[data-contrast=\"more\"], .light:where([data-contrast=\"more\"] *), .dark:where([data-contrast=\"more\"] *) {\n",
            "\n[data-density=\"compact\"] {\n",
            "@media (prefers-reduced-motion: reduce) {\n  :root {\n    --",
        ] {
            assert!(css.contains(want), "missing: {want}\n{css}");
        }
        assert_eq!(css.matches('{').count(), css.matches('}').count());
    }

    #[test]
    fn a_text_style_is_one_class() {
        let want = "\n.text-body-md {\n  font-family: var(--text-body-md--font-family);\n  font-size: var(--text-body-md);\n  \
line-height: var(--text-body-md--line-height);\n  letter-spacing: var(--text-body-md--letter-spacing);\n  \
font-weight: var(--text-body-md--font-weight);\n}\n";
        assert!(text_styles(&defaults()).contains(want));
    }
}
