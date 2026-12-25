//! Reads Tailwind class names.

use std::borrow::Cow;
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq)]
pub struct Class<'a> {
    pub full: &'a str,
    /// Position inside the text it came from.
    pub start: usize,
    pub variants: Vec<&'a str>,
    /// Without variants, sign, `!` and opacity: `bg-red-500` for `hover:bg-red-500/20`.
    pub base: &'a str,
    pub modifier: Option<&'a str>,
}

/// Positions of `sep` that are not inside brackets.
fn split_outside(text: &str, sep: char) -> Vec<usize> {
    let mut depth = 0i32;
    text.char_indices()
        .filter(|(_, c)| {
            match c {
                '[' | '(' => depth += 1,
                ']' | ')' => depth -= 1,
                _ => {}
            }
            *c == sep && depth == 0
        })
        .map(|(i, _)| i)
        .collect()
}

pub fn parse(full: &str, start: usize) -> Class<'_> {
    let mut variants = Vec::new();
    let mut from = 0;
    for i in split_outside(full, ':') {
        variants.push(&full[from..i]);
        from = i + 1;
    }
    let body = full[from..].trim_start_matches('!').trim_end_matches('!');
    let body = body.strip_prefix('-').unwrap_or(body);
    let (base, modifier) = match split_outside(body, '/').last() {
        Some(&i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    Class { full, start, variants, base, modifier }
}

/// Every class in a text.
pub fn classes(text: &str) -> impl Iterator<Item = Class<'_>> {
    text.split_whitespace().map(move |word| parse(word, word.as_ptr() as usize - text.as_ptr() as usize))
}

impl<'a> Class<'a> {
    /// `w-[37px]` gives `("w", "37px")`. The Tailwind 4 form `bg-(--x)` gives `("bg", "var(--x)")`.
    pub fn arbitrary(&self) -> Option<(&'a str, Cow<'a, str>)> {
        if let Some(body) = self.base.strip_suffix(']') {
            let (prefix, value) = body.split_once("-[")?;
            return Some((prefix, Cow::Borrowed(value)));
        }
        let (prefix, name) = self.base.strip_suffix(')')?.split_once("-(")?;
        // `bg-(image:--hero)` is a picture and no colour.
        let (kind, name) = name.rsplit_once(':').unwrap_or(("", name));
        let start = if matches!(kind, "" | "color") { String::new() } else { format!("{kind}:") };
        name.starts_with("--").then(|| (prefix, Cow::Owned(format!("{start}var({name})"))))
    }

    /// Splits `border-t-red-500` into `("border-t", "red-500")` for any prefix that takes a colour.
    pub fn color_name(&self) -> Option<(&'a str, &'a str)> {
        COLOR_PREFIXES.iter().find_map(|p| {
            let name = self.base.strip_prefix(p)?.strip_prefix('-')?;
            (!name.is_empty() && !name.starts_with(['[', '('])).then(|| (&self.base[..p.len()], name))
        })
    }

    /// Opacity from `/50` or `/[0.5]`, 1 when absent.
    pub fn opacity(&self) -> Option<f64> {
        let Some(m) = self.modifier else { return Some(1.0) };
        match m.strip_prefix('[').and_then(|m| m.strip_suffix(']')) {
            Some(v) => match v.strip_suffix('%') {
                Some(p) => p.parse::<f64>().ok().map(|p| p / 100.0),
                None => v.parse().ok(),
            },
            None => m.parse::<f64>().ok().map(|p| p / 100.0),
        }
    }

    pub fn has_variant(&self, test: impl Fn(&str) -> bool) -> bool {
        self.variants.iter().any(|v| test(v))
    }

    /// Both apply at the same moments, and none of them outranks the other: `hover:p-4` and `hover:px-2`.
    pub fn same_moment(&self, other: &Self) -> bool {
        let sorted = |c: &Self| {
            let mut v: Vec<String> = c.variants.iter().map(|v| (*v).to_string()).collect();
            v.sort();
            v
        };
        let important = |c: &Self| c.full.ends_with('!') || c.full.rsplit(':').next().is_some_and(|b| b.starts_with('!'));
        sorted(self) == sorted(other) && important(self) == important(other)
    }
}

/// The order in which Tailwind 4 writes classes that set the same property. The last one wins, wherever they are in the code.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let digits = |s: &[u8], from: usize| from + s[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let (mut i, mut j) = (0, 0);
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (to_i, to_j) = (digits(a, i), digits(b, j));
            let number = |s: &[u8]| std::str::from_utf8(s).ok().and_then(|n| n.parse::<f64>().ok()).unwrap_or(f64::MAX);
            let (one, other) = (&a[i..to_i], &b[j..to_j]);
            match number(one).total_cmp(&number(other)).then_with(|| one.cmp(other)) {
                Ordering::Equal => (i, j) = (to_i, to_j),
                decided => return decided,
            }
        } else if x == y {
            (i, j) = (i + 1, j + 1);
        } else {
            return x.cmp(y);
        }
    }
    a.len().cmp(&b.len())
}

/// Longer names first, so `border-t` is tried before `border`.
pub const COLOR_PREFIXES: [&str; 29] = [
    "inset-shadow", "ring-offset", "drop-shadow", "text-shadow", "placeholder", "decoration", "inset-ring",
    "border-x", "border-y", "border-t", "border-b", "border-l", "border-r", "border-s", "border-e",
    "outline", "divide", "accent", "border", "stroke", "shadow", "caret", "fill", "text", "ring", "from", "via", "bg", "to",
];

/// Prefixes that take a length.
pub fn is_size_prefix(p: &str) -> bool {
    matches!(
        p,
        "p" | "px" | "py" | "pt" | "pb" | "pl" | "pr" | "ps" | "pe"
            | "m" | "mx" | "my" | "mt" | "mb" | "ml" | "mr" | "ms" | "me"
            | "gap" | "gap-x" | "gap-y" | "space-x" | "space-y"
            | "w" | "h" | "size" | "min-w" | "min-h" | "max-w" | "max-h" | "basis"
            | "inset" | "inset-x" | "inset-y" | "top" | "bottom" | "left" | "right" | "start" | "end"
            | "text" | "leading" | "tracking" | "indent" | "border" | "ring" | "outline" | "outline-offset"
            | "underline-offset" | "blur" | "backdrop-blur" | "translate-x" | "translate-y"
    ) || p == "rounded"
        || p.starts_with("rounded-")
        || p.starts_with("border-")
        || p.starts_with("scroll-m")
        || p.starts_with("scroll-p")
}

pub fn is_spacing_prefix(p: &str) -> bool {
    is_size_prefix(p)
        && !matches!(p, "text" | "leading" | "tracking" | "ring" | "outline" | "blur" | "backdrop-blur" | "outline-offset" | "underline-offset")
        && !p.starts_with("rounded")
        && !p.starts_with("border")
}

/// How thick a line is, or how far it is from something. A step here is a pixel.
pub fn is_line_prefix(p: &str) -> bool {
    matches!(p, "ring" | "outline" | "outline-offset" | "underline-offset") || p.starts_with("border") && !p.starts_with("border-spacing")
}

/// `-mt-4` is a class, `-p-4` is not.
pub fn can_be_negative(p: &str) -> bool {
    let sizes = ["p", "gap", "min-", "max-", "scroll-p"].iter().any(|s| p.starts_with(s)) || matches!(p, "w" | "h" | "size" | "basis");
    is_spacing_prefix(p) && !sizes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_awkward_ones() {
        let c = parse("dark:data-[state=open]:!-mt-[calc(1px/2)]", 0);
        assert_eq!(c.variants, ["dark", "data-[state=open]"]);
        assert_eq!(c.arbitrary(), Some(("mt", "calc(1px/2)".into())));
        let c = parse("hover:border-t-red-500/20", 0);
        assert_eq!((c.color_name(), c.opacity()), (Some(("border-t", "red-500")), Some(0.2)));
        assert_eq!(parse("text-(--shop-ink)", 0).arbitrary(), Some(("text", "var(--shop-ink)".into())));
        assert_eq!(parse("bg-black/[0.35]", 0).opacity(), Some(0.35));
        let same = |a: &str, b: &str| parse(a, 0).same_moment(&parse(b, 0));
        assert!(same("hover:md:p-4", "md:hover:p-2") && same("!p-4", "p-2!") && !same("p-4", "p-2!") && !same("md:p-4", "p-2"));
    }

    #[test]
    fn names_have_the_order_of_tailwind() {
        for (first, last) in [("w-4", "w-32"), ("w-40", "w-[8rem]"), ("text-[red]", "text-muted"), ("text-muted", "text-sun"), ("p-1", "p-1.5"), ("p-01", "p-1"), ("a", "ab")] {
            assert_eq!((by_name(first, last), by_name(last, first)), (Ordering::Less, Ordering::Greater), "{first} {last}");
        }
        assert_eq!(by_name("w-4", "w-4"), Ordering::Equal);
        assert_eq!(parse("text-[var(--x)]/50", 0).arbitrary(), Some(("text", "var(--x)".into())));
        assert_eq!(parse("https://x.no/a", 0).color_name(), None);
    }

    #[test]
    fn keeps_positions() {
        let t = "  a  bg-red-500 ";
        let c: Vec<_> = classes(t).collect();
        assert_eq!(&t[c[1].start..c[1].start + 10], "bg-red-500");
    }
}
