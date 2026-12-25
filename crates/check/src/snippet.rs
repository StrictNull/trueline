//! Checks one pasted file. Used on the website, where there is no project to read.

use crate::finding::Finding;
use crate::rules::{Context, Files, check_file};
use crate::source;
use std::collections::BTreeSet;
use std::path::Path;
use trueline_tokens::css::{Theme, declarations};
use trueline_tokens::shadcn;

/// `css` is the stylesheet that defines the theme. `Err` when the source cannot be parsed.
pub fn check(file: &str, source: &str, css: &str) -> Result<Vec<Finding>, String> {
    let facts = source::read(Path::new(file), source);
    if facts.failed {
        return Err("This is not valid TypeScript or JSX.".into());
    }
    let theme = Theme::parse(css);
    let mut variables: BTreeSet<String> = declarations(css).into_iter().map(|d| d.name).collect();
    variables.extend(facts.variables.iter().cloned());
    let context = Context {
        modes: theme.modes(shadcn::is_theme_color),
        theme,
        unseen: BTreeSet::new(),
        variables,
        set_apart: facts.variables.clone(),
        looked_up: BTreeSet::new(),
        is_part: false,
        variable_prefixes: BTreeSet::new(),
        files: Files::default(),
        tailwind: 4,
        global_focus: false,
        names: None,
        #[cfg(feature = "fs")]
        names3: None,
        design: None,
    };
    Ok(check_file(file, source, &facts, &context).findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::By;

    #[test]
    fn finds_problems_in_pasted_code() {
        let css = ":root { --background: #fff; --foreground: #111; --primary: #1d4ed8; }";
        let found = check("card.tsx", "export const A = () => <p className=\"text-emerald-500 w-[37px]\">x</p>;", css).unwrap();
        assert_eq!(found.iter().map(|f| f.rule).collect::<Vec<_>>(), ["palette-class", "raw-size"]);
        assert!(check("card.tsx", "const = <", css).is_err());
        // The code can set a variable of the theme again, and then the class shows another colour.
        let by = |src: &str| {
            let found = check("card.tsx", src, &format!("{css} @theme {{ --color-ink: var(--foreground); }}")).unwrap();
            found.iter().map(|f| f.fix.as_ref().unwrap().by).collect::<Vec<_>>()
        };
        assert_eq!(by("export const A = () => <p className=\"text-[var(--foreground)]\">x</p>;"), [By::Trueline]);
        assert_eq!(by("export const A = () => <p style={{ \"--foreground\": tint }} className=\"text-[var(--foreground)]\">x</p>;"), []);
    }
}
