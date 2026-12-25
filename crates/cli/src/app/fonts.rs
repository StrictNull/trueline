//! Where the fonts of an app come from, and in which weights.

use crate::look::paint::INHERIT;
use std::collections::BTreeMap;
use trueline_check::source::{AttrValue, Facts};

/// What a font has when it is variable, or when nobody can tell.
const ALL: (u16, u16) = (1, 1000);

/// Families by name, such as `open-sans`, with the weights that the browser gets for them: from and to.
#[derive(Debug, Default)]
pub struct Loaded(BTreeMap<String, Vec<(u16, u16)>>);

fn key(family: &str) -> String {
    family.trim().trim_matches(['"', '\'']).trim_end_matches(" Variable").to_lowercase().replace([' ', '_', '+'], "-")
}

/// `400`, `bold`, and `200..800` or `200 800` for a range.
fn weights(text: &str) -> (u16, u16) {
    let one = |word: &str| match word {
        "normal" => Some(400),
        "bold" => Some(700),
        n => n.parse().ok(),
    };
    let words: Vec<Option<u16>> = text.split([' ', '.']).filter(|w| !w.is_empty()).map(one).collect();
    match words.as_slice() {
        [Some(n)] => (*n, *n),
        [Some(from), Some(to)] => (*from, *to),
        _ => ALL,
    }
}

impl Loaded {
    pub fn read<'t>(texts: impl Iterator<Item = &'t str>) -> Self {
        let mut me = Self::default();
        for text in texts {
            me.packages(text);
            me.links(text);
            me.rules(text);
            me.next(text);
        }
        me
    }

    fn add(&mut self, family: &str, weights: (u16, u16)) {
        self.0.entry(key(family)).or_default().push(weights);
    }

    /// `@fontsource/lato/latin-700.css`, `@fontsource/lato` for the normal weight, and `@fontsource-variable/inter`.
    fn packages(&mut self, text: &str) {
        for (at, start) in text.match_indices("@fontsource") {
            let path = text[at + start.len()..].split(['"', '\'', ')', ';', ' ', '\n']).next().unwrap_or_default();
            let Some((kind, name)) = path.split_once('/') else { continue };
            let (name, file) = name.split_once('/').unwrap_or((name, ""));
            let weight = file.split(['-', '.']).find_map(|word| word.parse().ok()).unwrap_or(400);
            self.add(name, if kind.is_empty() && !file.starts_with("variable") { (weight, weight) } else { ALL });
        }
    }

    /// `fonts.googleapis.com/css2?family=Lato:ital,wght@0,400;1,700&family=Inter:wght@100..900`.
    fn links(&mut self, text: &str) {
        for (at, _) in text.match_indices("fonts.googleapis.com/css") {
            let url = text[at..].split(['"', '\'', ')', '`', '\n']).next().unwrap_or_default();
            for family in url.split("family=").skip(1).map(|f| f.split('&').next().unwrap_or_default()) {
                let (name, rest) = family.split_once(':').unwrap_or((family, ""));
                let (axes, values) = rest.split_once('@').unwrap_or_default();
                match axes.split(',').position(|axis| axis == "wght") {
                    Some(i) => values.split(';').for_each(|one| self.add(name, one.split(',').nth(i).map_or(ALL, weights))),
                    None => self.add(name, if rest.is_empty() || !axes.is_empty() { (400, 400) } else { ALL }),
                }
            }
        }
    }

    fn rules(&mut self, text: &str) {
        for rule in text.split("@font-face").skip(1).filter_map(|rest| rest.split('}').next()) {
            let get = |name: &str| rule.split(['{', ';']).find_map(|line| line.trim().strip_prefix(name)?.trim_start().strip_prefix(':')).map(str::trim);
            if let Some(family) = get("font-family") {
                self.add(family, get("font-weight").map_or((400, 400), weights));
            }
        }
    }

    /// `Lato({ weight: ["400", "700"] })` from `next/font/google`. Without a weight it is a variable font.
    fn next(&mut self, text: &str) {
        let Some((imports, calls)) = text.split_once("next/font/google") else { return };
        for (at, _) in calls.match_indices("({") {
            let name = calls[..at].rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
            if !name.starts_with(char::is_uppercase) || !imports.contains(name) {
                continue;
            }
            let call = calls[at..].split("})").next().unwrap_or_default();
            let Some((_, rest)) = call.split_once("weight:") else {
                self.add(name, ALL);
                continue;
            };
            let list = rest.trim_start().strip_prefix('[').map_or_else(|| rest.split([',', '\n']).next(), |list| list.split(']').next()).unwrap_or_default();
            list.split(',').map(|w| w.trim().trim_matches(['"', '\''])).filter(|w| !w.is_empty()).for_each(|w| self.add(name, weights(w)));
        }
    }

    /// The weight that people see for another one: the nearest, and of two that are as near the one that the browser takes.
    pub fn nearest(&self, family: &str, weight: u16) -> Option<u16> {
        let list = self.0.get(&key(family))?;
        let near = list.iter().map(|(from, to)| weight.clamp(*from, *to));
        near.min_by_key(|n| (n.abs_diff(weight), (*n > weight) != (weight > 500)))
    }
}

/// The call that sets a variable while the app runs, as in `const text = Open_Sans({ variable: "--font-text" })`: its code up to
/// there, and the names on both sides of the `=`.
fn next_call<'c>(code: &'c [(String, Facts)], variable: &str) -> Option<(&'c str, &'c str, &'c str)> {
    let last = |text: &'c str| text.trim_end().rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().filter(|name| !name.is_empty());
    code.iter().filter(|(text, _)| text.contains("next/font")).find_map(|(text, _)| {
        let at = ['"', '\''].iter().find_map(|q| text.find(&format!("{q}{variable}{q}")))?;
        let call = &text[..text[..at].rfind("({")?];
        let font = last(call)?;
        let own = call.strip_suffix(font)?.trim_end().strip_suffix('=').and_then(last).unwrap_or_default();
        Some((text.as_str(), own, font))
    })
}

/// The font behind such a variable. One from a file has no name that people know.
pub fn next_font(code: &[(String, Facts)], variable: &str) -> Option<String> {
    let (text, _, font) = next_call(code, variable)?;
    // `import { Inter as FontSans } from "next/font/google"`.
    let mut renamed = text.split(" as ").zip(text.split(" as ").skip(1));
    let is_it = |after: &str| after.strip_prefix(font).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
    let font = renamed.find(|(_, after)| is_it(after)).and_then(|(before, _)| before.split([' ', '{', ',', '\n']).next_back()).unwrap_or(font);
    if font.starts_with(char::is_uppercase) { Some(font.replace('_', " ")) } else { text.contains("next/font/local").then(|| INHERIT.into()) }
}

/// What gives `<body>` such a variable, as in `lora.variable`. The tokens are on `<html>`, and nothing sees a variable of what is in it.
pub fn on_body(code: &[(String, Facts)], variable: &str) -> Option<String> {
    let class = format!("{}.variable", next_call(code, variable)?.1);
    let has = |on: &str| code.iter().flat_map(|(_, facts)| &facts.elements).filter(|e| e.name == on).any(|e| {
        let Some(AttrValue::Code(own)) = e.attr("className").map(|a| &a.value) else { return false };
        own.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '.')).any(|name| name == class)
    });
    (has("body") && !has("html")).then_some(class)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use trueline_check::source;

    #[test]
    fn a_weight_that_nobody_loads_is_the_nearest_one() {
        let near = |text: &str, family: &str| {
            let loaded = Loaded::read([text].into_iter());
            [400, 500, 600, 800].map(|w| loaded.nearest(family, w).unwrap_or_default())
        };
        for (text, want) in [
            ("@import \"@fontsource/open-sans/latin-400.css\";\n@import '@fontsource/open-sans/latin-700-italic.css';", [400, 400, 700, 700]),
            ("import \"@fontsource/open-sans\";", [400; 4]),
            ("import \"@fontsource-variable/open-sans\";", [400, 500, 600, 800]),
            ("<link href=\"https://fonts.googleapis.com/css2?family=Lora&family=Open+Sans:ital,wght@0,400;1,700&display=swap\">", [400, 400, 700, 700]),
            ("@import url(https://fonts.googleapis.com/css2?family=Open+Sans:wght@300..600);", [400, 500, 600, 600]),
            ("@import url(https://fonts.googleapis.com/css?family=Open+Sans:400,700);", [400, 500, 600, 800]),
            ("@font-face { font-family: \"Open Sans\"; src: url(a.woff2); }\n@font-face { font-family: 'Open Sans'; font-weight: bold; src: url(b.woff2) }", [400, 400, 700, 700]),
            ("@font-face { font-family: Open Sans; font-weight: 100 600; }", [400, 500, 600, 600]),
            ("import { Lora, Open_Sans } from 'next/font/google';\nconst a = Open_Sans({ weight: ['400', '700'], subsets: ['latin'] });", [400, 400, 700, 700]),
            ("import { Open_Sans } from 'next/font/google';\nconst a = Open_Sans({ subsets: ['latin'] });", [400, 500, 600, 800]),
        ] {
            assert_eq!(near(text, "Open Sans"), want, "{text}");
        }
        assert_eq!(near("import '@fontsource/open-sans';", "Open Sans Variable"), [400; 4]);
        assert_eq!(near("import '@fontsource/lora/500.css';", "Open Sans"), [0; 4], "nobody knows about this one");
    }

    #[test]
    fn fonts_from_next() {
        let text = "import { Inter as FontSans, Open_Sans } from 'next/font/google';\nimport localFont from 'next/font/local';
const text = Open_Sans({ subsets: ['latin'], variable: '--font-text' });\nconst title = localFont({ src: './a.woff2', variable: \"--font-title\" });
const fontSans = FontSans({ variable: '--font-sans' });\n";
        let read = |page: &str| {
            let text = format!("{text}export default () => {page};");
            let facts = source::read(Path::new("app.tsx"), &text);
            [(text, facts)]
        };
        let code = read("<html><body className={cn('antialiased', text.variable)}/></html>");
        let fonts = ["--font-text", "--font-title", "--font-sans", "--font-other"].map(|v| next_font(&code, v));
        assert_eq!(fonts, [Some("Open Sans".into()), Some(INHERIT.into()), Some("Inter".into()), None]);
        assert_eq!(["--font-text", "--font-title", "--font-other"].map(|v| on_body(&code, v)), [Some("text.variable".into()), None, None]);
        assert_eq!(on_body(&read("<html className={`${text.variable} h-full`}><body className={text.variable}/></html>"), "--font-text"), None);
    }
}
