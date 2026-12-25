//! What a selector or a media query asks of the page.

use std::collections::BTreeMap;

/// Something that a rule asks of an element or of the visitor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    /// The element is the whole page.
    Root,
    Body,
    /// A class or an attribute of the element itself, such as `.dark`.
    Own(String),
    /// The same on an element around it.
    Around(String),
    /// A media query. `dark` is the setting of the system.
    Asks(String),
}

/// One way to meet a selector: what has to be true, and what may not be.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Case {
    pub facts: BTreeMap<Fact, bool>,
    /// Ids, classes and names of elements. More of them win.
    pub(super) weight: [usize; 3],
}

impl Case {
    pub(super) fn of(fact: Fact, wanted: bool, weight: [usize; 3]) -> Self {
        Self { facts: [(fact, wanted)].into(), weight }
    }

    /// Both at once. `None` when they contradict each other.
    pub(super) fn and(&self, other: &Self) -> Option<Self> {
        let mut out = self.clone();
        for (fact, wanted) in &other.facts {
            if out.facts.entry(fact.clone()).or_insert(*wanted) != wanted {
                return None;
            }
        }
        (0..3).for_each(|i| out.weight[i] += other.weight[i]);
        Some(out)
    }

    pub fn holds(&self, world: World) -> bool {
        self.facts.iter().all(|(fact, wanted)| world(fact) == *wanted)
    }

    /// As a selector, or a media query with the selector behind it. `None` when it asks for something else, such as a
    /// wide screen.
    pub fn css(&self) -> Option<String> {
        let quoted = |what: &str| match what.split_once('=').filter(|_| what.starts_with('[')) {
            Some((name, value)) => format!("{name}=\"{}\"]", value.trim_end_matches(']')),
            None => what.to_string(),
        };
        let (mut media, mut around, mut element) = ("", String::new(), String::new());
        for (fact, wanted) in &self.facts {
            match (fact, wanted) {
                (Fact::Root, true) => element = format!(":root{element}"),
                (Fact::Body, true) => element = format!("body{element}"),
                (Fact::Root | Fact::Body, false) => {}
                (Fact::Own(what), true) => element += &quoted(what),
                (Fact::Own(what), false) => element += &format!(":not({})", quoted(what)),
                (Fact::Around(what), true) => around += &format!("{} ", quoted(what)),
                (Fact::Asks(what), dark) if what == "dark" => media = if *dark { "dark" } else { "light" },
                (Fact::Around(_) | Fact::Asks(_), _) => return None,
            }
        }
        let selector = if element.is_empty() { format!("{around}*") } else { around + &element };
        Some(match media {
            "" => selector,
            _ if selector == ":root" => format!("@media (prefers-color-scheme: {media})"),
            _ => format!("@media (prefers-color-scheme: {media}) {{ {selector} }}"),
        })
    }
}

/// Whether something is true in one place on one page.
pub type World<'w> = &'w dyn Fn(&Fact) -> bool;

/// Every combination of one from each side.
pub(super) fn both(a: &[Case], b: &[Case]) -> Vec<Case> {
    a.iter().flat_map(|a| b.iter().filter_map(|b| a.and(b))).collect()
}

/// Parts of a text between signs that are not inside brackets or quotes.
pub fn split(text: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quote, mut escaped) = (Vec::new(), 0, 0i32, None, false);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            _ if escaped => escaped = false,
            (_, '\\') => escaped = true,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, c) if depth == 0 && at(c) => {
                out.push(&text[from..i]);
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// How much a selector weighs: ids, classes, elements.
pub fn weight(text: &str) -> [usize; 3] {
    selector(text).iter().map(|c| c.weight).max().unwrap_or_default()
}

/// `.dark, [data-theme=dark] body`
pub(super) fn selectors(list: &str) -> Vec<Case> {
    split(list, |c| c == ',').into_iter().flat_map(selector).collect()
}

fn selector(text: &str) -> Vec<Case> {
    // The last part is the element, and the ones before it are around it.
    let parts = split(text, |c| c.is_whitespace() || matches!(c, '>' | '+' | '~'));
    let Some((element, around)) = parts.split_last() else { return Vec::new() };
    let mut cases = element_cases(element);
    for part in around {
        let outer: Vec<Case> = element_cases(part).into_iter().map(|c| {
            let facts = c.facts.into_iter().filter_map(|(fact, wanted)| match fact {
                Fact::Root | Fact::Body => None,
                Fact::Own(what) | Fact::Around(what) => Some((Fact::Around(what), wanted)),
                asks => Some((asks, wanted)),
            });
            Case { facts: facts.collect(), weight: c.weight }
        }).collect();
        cases = both(&cases, &outer);
    }
    if around.is_empty() {
        return cases;
    }
    // The body is always right inside the page. Of anything else this can be true or not, as with the width of a screen.
    let is_near = split(text, |c| matches!(c, '>' | '+' | '~')).len() > 1 && !cases.iter().all(|c| c.facts.get(&Fact::Body) == Some(&true));
    if is_near {
        cases = both(&cases, &[Case::of(Fact::Asks(text.split_whitespace().collect()), true, [0; 3])]);
    }
    both(&cases, &[Case::of(Fact::Root, false, [0; 3])])
}

/// `html.dark:not(.print)`, without spaces.
fn element_cases(text: &str) -> Vec<Case> {
    let mut cases = vec![Case::default()];
    let mut rest = text;
    while !rest.is_empty() {
        let start = rest.len() - rest.trim_start_matches(['.', '#', ':', '*']).len();
        let (mut end, mut depth, mut escaped) = (rest.len(), 0i32, false);
        for (i, c) in rest.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '.' | '#' | ':' | '[' if depth == 0 && i >= start.max(1) => {
                    end = i;
                    break;
                }
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ => {}
            }
        }
        cases = both(&cases, &one_selector(&rest[..end]));
        rest = &rest[end..];
    }
    cases
}

fn one_selector(text: &str) -> Vec<Case> {
    let (name, inside) = text.split_once('(').map_or((text, None), |(name, rest)| (name, rest.strip_suffix(')')));
    let most = |cases: &[Case]| cases.iter().map(|c| c.weight).max().unwrap_or_default();
    match (name, inside) {
        ("*" | "&", _) => vec![Case::default()],
        (":root" | ":host", None) => vec![Case::of(Fact::Root, true, [0, 1, 0])],
        ("html", _) => vec![Case::of(Fact::Root, true, [0, 0, 1])],
        ("body", _) => vec![Case::of(Fact::Body, true, [0, 0, 1])],
        (":is" | ":where", Some(list)) => {
            let mut cases = selectors(list);
            let weight = if name == ":is" { most(&cases) } else { [0; 3] };
            cases.iter_mut().for_each(|c| c.weight = weight);
            cases
        }
        (":not", Some(list)) => {
            let not = selectors(list);
            let start = Case { weight: most(&not), ..Case::default() };
            // Of each one, something has to be different.
            let other = |c: &Case| c.facts.iter().map(|(fact, wanted)| Case::of(fact.clone(), !wanted, [0; 3])).collect::<Vec<_>>();
            // Where that is so already nothing is added, or ten brands would give thousands of cases that say no more.
            let is_met = |case: &Case, c: &Case| c.facts.iter().any(|(fact, wanted)| case.facts.get(fact) == Some(&!wanted));
            let add = |case: Case, c: &Case| if is_met(&case, c) { vec![case] } else { both(&[case], &other(c)) };
            not.iter().fold(vec![start], |cases, c| cases.into_iter().flat_map(|case| add(case, c)).collect())
        }
        _ => {
            let weight = match text.as_bytes() {
                [b'#', ..] => [1, 0, 0],
                [b':', b':', ..] => [0, 0, 1],
                [b'.' | b'[' | b':', ..] => [0, 1, 0],
                _ => [0, 0, 1],
            };
            vec![Case::of(Fact::Own(text.replace(['"', '\'', ' '], "")), true, weight)]
        }
    }
}

/// `(prefers-color-scheme: dark) and (min-width: 40rem)`
pub(super) fn media(text: &str) -> Vec<Case> {
    let query = |text: &str| {
        let mut case = Some(Case::default());
        for part in text.to_ascii_lowercase().split(" and ") {
            let part: String = part.split_whitespace().collect();
            let (what, wanted) = match part.as_str() {
                "all" | "onlyall" => continue,
                "(prefers-color-scheme:dark)" => ("dark", true),
                "(prefers-color-scheme:light)" => ("dark", false),
                "screen" | "onlyscreen" => ("print", false),
                other => (other, true),
            };
            case = case.and_then(|c| c.and(&Case::of(Fact::Asks(what.into()), wanted, [0; 3])));
        }
        case
    };
    split(text, |c| c == ',').into_iter().filter_map(query).collect()
}
