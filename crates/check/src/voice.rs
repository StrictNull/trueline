//! Rules for the words people read. They come from `design/voice.yaml`, or from a shared design.

use crate::finding::{By, Fix, Level};
use crate::rules::Draft;
use crate::source::{Element, Facts, Wording};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::Path;
use trueline_project::{Source, voices};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Case {
    Sentence,
    Title,
    Any,
}

/// A word or phrase, and what to write instead.
type Phrases = BTreeMap<String, Option<String>>;

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Voice {
    case: Case,
    names: Vec<String>,
    avoid: Phrases,
    /// Only wrong as the whole text of a button or link.
    buttons: Phrases,
    level: Level,
    /// What this file is called in messages.
    #[serde(skip)]
    file: String,
}

impl Default for Voice {
    fn default() -> Self {
        Self { case: Case::Any, names: Vec::new(), avoid: Phrases::new(), buttons: Phrases::new(), level: Level::Warn, file: String::new() }
    }
}

/// Names that keep their capitals in every product.
const NAMES: [&str; 40] = [
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "January", "February", "March", "April",
    "May", "June", "July", "August", "September", "October", "November", "December", "Google", "Microsoft", "Apple",
    "Amazon", "Facebook", "Instagram", "Slack", "Stripe", "Discord", "Notion", "Figma", "Android", "Windows", "Chrome",
    "Safari", "Firefox", "Excel", "English", "Wi-Fi", "App Store", "Play Store",
];
/// The word after one of these is mostly the name of a product, as in "Google Calendar" and "Apple Pay".
const MAKERS: [&str; 5] = ["Google", "Microsoft", "Apple", "Amazon", "Facebook"];

/// Words that are often small in a title too, so they say nothing about the style.
const SMALL: [&str; 27] = [
    "a", "an", "and", "as", "at", "but", "by", "for", "from", "in", "into", "is", "it", "of", "off", "on", "or", "out", "per",
    "the", "to", "up", "via", "vs", "with", "without", "your",
];

struct Word<'t> {
    text: &'t str,
    start: usize,
    /// The first word of a sentence, or after a colon, a dash or an opening quote.
    fresh: bool,
}

fn words(text: &str) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let mut fresh = true;
    let mut from = 0;
    for token in text.split_whitespace() {
        let start = from + text[from..].find(token).expect("token comes from this text");
        from = start + token.len();
        if matches!(token, "&" | "&amp;" | "+") {
            fresh = false;
            continue;
        }
        let word = token.trim_matches(|c: char| !c.is_alphanumeric());
        if word.is_empty() {
            fresh = true;
            continue;
        }
        let lead = token.find(word).unwrap_or(0);
        fresh |= lead > 0;
        if token.contains(['@', '_', '=', '{']) || token.contains("://") || token.contains("www.") {
            fresh = true;
            continue;
        }
        let mut at = start + lead;
        for part in word.split('-') {
            if !part.is_empty() {
                out.push(Word { text: part, start: at, fresh });
                fresh = false;
            }
            at += part.len() + 1;
        }
        fresh = token[lead + word.len()..].contains(['.', '!', '?', ':', ';', '|', '"', ')']);
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || !a.is_ascii() && a.to_lowercase() == b.to_lowercase()
}

/// The places of a phrase in a text, as ranges of words.
fn uses(words: &[Word<'_>], phrase: &str) -> Vec<Range<usize>> {
    let phrase = self::words(phrase);
    if phrase.is_empty() {
        return Vec::new();
    }
    let hit = |w: &[Word<'_>]| w.iter().zip(&phrase).enumerate().all(|(i, (w, p))| same(w.text, p.text) && (i == 0 || !w.fresh));
    words.windows(phrase.len()).enumerate().filter(|(_, w)| hit(w)).map(|(i, _)| i..i + phrase.len()).collect()
}

fn is_button(e: &Element) -> bool {
    e.name == "button" || e.name.ends_with("Button") || e.text("role") == Some("button")
}

fn is_link(e: &Element) -> bool {
    e.name == "a" || e.name.ends_with("Link")
}

/// Buttons, headings, labels and menu items.
fn is_short_label(e: &Element) -> bool {
    matches!(e.name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "label" | "legend")
        || ["Title", "Heading", "Label", "MenuItem"].iter().any(|n| e.name.ends_with(n))
        || is_button(e)
}

/// Attributes that end up on the screen or in a screen reader.
fn is_shown(attribute: &str) -> bool {
    let name = attribute.to_lowercase();
    let known = ["label", "title", "placeholder", "description"].iter().any(|n| name.ends_with(n));
    name == "alt" || known && !name.starts_with("data-")
}

fn is_code(e: &Element) -> bool {
    matches!(e.name.as_str(), "code" | "Code" | "pre" | "kbd" | "Kbd" | "samp" | "script" | "style") || e.name.contains("CodeBlock")
}

impl Voice {
    /// `None` when neither the project nor a design it builds on has such a file.
    pub fn load(root: &Path, extends: &[Source]) -> Result<Option<Self>, String> {
        let there = voices(extends).map(|(path, source)| (root.join("design").join(path), source)).find(|(path, _)| path.is_file());
        let Some((path, source)) = there else { return Ok(None) };
        // The file to change, which is not the copy.
        let file = source.map_or_else(|| "design/voice.yaml".to_string(), |source| format!("design/voice.yaml of {source}"));
        let text = fs::read_to_string(path).map_err(|e| format!("{file}: {e}"))?;
        Self::parse(&text, file).map(Some)
    }

    fn parse(yaml: &str, file: String) -> Result<Self, String> {
        let options = serde_saphyr::options! { strict_booleans: true };
        let read: Option<Self> =
            serde_saphyr::from_str_with_options(yaml, options).map_err(|e| format!("{file}: {}", e.without_snippet()))?;
        Ok(Self { file, ..read.unwrap_or_default() })
    }

    pub(crate) fn check(&self, facts: &Facts) -> Vec<Draft> {
        let mut out = Vec::new();
        for w in &facts.wording {
            let parent = w.element.map(|i| &facts.elements[i]);
            let around = || parent.into_iter().chain(w.element.into_iter().flat_map(|i| facts.ancestors(i)));
            // The whole text of a button or link, and text that has a case to follow.
            let (whole, label);
            match w.attribute.as_deref() {
                // `<input type="submit" value="Submit">`
                Some("value") if parent.is_some_and(|e| matches!(e.text("type"), Some("submit" | "button"))) => (whole, label) = (true, true),
                Some(name) if is_shown(name) => {
                    let name = name.to_lowercase();
                    label = name.ends_with("label") || name.ends_with("title");
                    whole = label && parent.is_some_and(is_button);
                }
                Some(_) => continue,
                None => {
                    if around().any(is_code) {
                        continue;
                    }
                    let mut alone = w.alone;
                    // `<Button><span>Save</span></Button>`
                    let holder = around().find(|e| {
                        let inline = matches!(e.name.as_str(), "span" | "strong" | "b" | "em");
                        alone &= !inline || e.alone;
                        !inline
                    });
                    whole = alone && holder.is_some_and(|e| is_button(e) || is_link(e));
                    label = holder.is_some_and(is_short_label);
                }
            }
            let words = words(&w.text);
            for (phrase, better) in &self.avoid {
                uses(&words, phrase).into_iter().for_each(|at| out.push(self.word(w, &words[at], better.as_deref())));
            }
            for (phrase, better) in self.buttons.iter().filter(|_| whole) {
                let all = uses(&words, phrase).into_iter().find(|at| at.len() == words.len());
                out.extend(all.map(|at| self.word(w, &words[at], better.as_deref())));
            }
            if label {
                out.extend(self.case(w, &words));
            }
        }
        out
    }

    fn draft(&self, rule: &'static str, start: usize, found: String, message: String, fix: Option<Fix>) -> Draft {
        Draft { rule, level: self.level, start, found, message, wcag: None, fix, ratio: None }
    }

    fn word(&self, w: &Wording, words: &[Word<'_>], better: Option<&str>) -> Draft {
        let (first, last) = (&words[0], &words[words.len() - 1]);
        let found = one_line(&w.text[first.start..last.start + last.text.len()]);
        let message = format!("Avoid \"{found}\" here. {}", better.unwrap_or("Say it in another way."));
        self.draft("voice-word", w.start + first.start, found, message, Fix::by(By::Agent))
    }

    /// Only clear cases: the other style has to show in two words, and nothing may speak against it.
    fn case(&self, w: &Wording, words: &[Word<'_>]) -> Option<Draft> {
        // German writes every noun with a capital, and other languages have habits of their own.
        if self.case == Case::Any || w.text.chars().any(|c| !c.is_ascii() && c.is_alphanumeric()) {
            return None;
        }
        let mut named = vec![false; words.len()];
        for name in NAMES.into_iter().chain(self.names.iter().map(String::as_str)) {
            let after = usize::from(MAKERS.contains(&name));
            uses(words, name).into_iter().for_each(|at| named[at.start..(at.end + after).min(words.len())].fill(true));
        }
        let is_plain = |w: &Word<'_>| w.text.len() > 1 && w.text[1..].bytes().all(|b| b.is_ascii_lowercase());
        let says = |(w, named): &(&Word<'_>, &bool)| !w.fresh && !**named && !SMALL.contains(&w.text);
        let is_small = |w: &&Word<'_>| w.text.starts_with(|c: char| c.is_ascii_lowercase());
        let (small, large): (Vec<_>, Vec<_>) = words.iter().zip(&named).filter(says).map(|(w, _)| w).partition(is_small);
        let (wrong, against, message) = match self.case {
            Case::Sentence => (large, small, "Use sentence case: a capital for the first word and for names."),
            _ => (small, large, "Use title case: a capital for every word except short ones such as \"of\" and \"the\"."),
        };
        let wrong: Vec<_> = wrong.into_iter().filter(|w| is_plain(w)).collect();
        let sentence = self.case == Case::Title && w.text.contains(['.', '!', '?', ',']);
        if wrong.len() < 2 || against.iter().any(|w| is_plain(w)) || sentence {
            return None;
        }
        let mut better = w.text.clone();
        for word in wrong {
            let first = &word.text[..1];
            let turned = if self.case == Case::Title { first.to_uppercase() } else { first.to_lowercase() };
            better.replace_range(word.start..=word.start, &turned);
        }
        let message = format!("{message} If a word here is a name, add it to `names` in {}.", self.file);
        let fix = Fix::replace(By::Agent, one_line(&better));
        Some(self.draft("voice-case", w.start + words[0].start, one_line(&w.text), message, fix))
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project;
    use crate::source::read;

    const DEFAULT: &str = include_str!("../../../templates/voice.yaml");

    /// `rule: text found`, or the better text when there is one.
    fn found(yaml: &str, jsx: &str) -> Vec<String> {
        let facts = read(Path::new("a.tsx"), &format!("const A = () => {jsx};"));
        assert!(!facts.failed, "did not parse: {jsx}");
        let better = |d: &Draft| d.fix.as_ref().and_then(|f| f.replace.clone()).unwrap_or_else(|| d.found.clone());
        Voice::parse(yaml, String::new()).unwrap().check(&facts).iter().map(|d| format!("{}: {}", d.rule, better(d))).collect()
    }

    #[test]
    fn a_project_with_its_own_voice() {
        let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/voice");
        let report = project::check(&app, None).unwrap();
        let voice = |f: &&crate::finding::Finding| f.rule.starts_with("voice-");
        let all: Vec<_> = report.findings.iter().filter(voice).map(|f| (f.line, f.column, f.rule, f.found.as_str())).collect();
        assert_eq!(all, [
            (6, 53, "voice-word", "successfully"),
            (7, 11, "voice-case", "Your Order History"),
            (12, 21, "voice-case", "Preferred Delivery Date"),
            (12, 59, "voice-word", "Oops"),
            (14, 9, "voice-word", "Something went wrong"),
            (15, 59, "voice-word", "Click here"),
            (20, 36, "voice-word", "Submit"),
            (21, 29, "voice-word", "submit"),
        ]);
        assert!(report.findings.iter().filter(voice).all(|f| f.level == Level::Block));
        assert_eq!(report.excepted.iter().map(|f| f.found.as_str()).collect::<Vec<_>>(), ["Send Tax Return"]);
        assert_eq!(report.findings.iter().find(voice).unwrap().message, "Avoid \"successfully\" here. Say it in another way.");
    }

    #[test]
    fn default_words() {
        for (jsx, want) in [
            ("<Button>OK</Button>", "OK"),
            ("<Button aria-label='Submit' />", "Submit"),
            ("<input type='submit' value='Submit' />", "Submit"),
            ("<p>See <Link to='/a'>here</Link>.</p>", "here"),
            ("<p>Uh-oh! Try again.</p>", "Uh-oh"),
            ("<p>An unexpected error occurred.</p>", "error occurred"),
            ("<Field error='x' placeholder='Enter a valid code' />", "Enter a valid"),
            ("<p>{ok ? `Saved` : failed && 'Invalid date'}</p>", "Invalid"),
            ("<i onClick={() => toast({ title: 'Oops', id: 'invalid' })} />", "Oops"),
        ] {
            assert_eq!(found(DEFAULT, jsx), [format!("voice-word: {want}")], "{jsx}");
        }
        for jsx in [
            "<p>Orders show up here. That is OK.</p>",
            "<Button>Submit tax return</Button>",
            "<Button>Submit<Count /></Button>",
            "<Button onClick={() => toast({ title: 'Submit' })}>Send order</Button>",
            "<Row id='invalid' data-label='Oops' className='oops' to='/submit' />",
            "<p>{status === 'Invalid' && <Icon />}</p>",
            "<p>{format('Oops')} me@oops.com</p>",
            "<pre>Invalid</pre>",
        ] {
            assert!(found(DEFAULT, jsx).is_empty(), "{jsx}: {:?}", found(DEFAULT, jsx));
        }
    }

    #[test]
    fn capitals() {
        for (text, want) in [
            ("Create New Order…", "Create new order…"),
            ("Terms and Conditions of Sale", "Terms and conditions of sale"),
            ("Step 4: SSO Email Domain", "Step 4: SSO email domain"),
            ("Add Google Calendar Sign-In", "Add Google Calendar sign-in"),
            ("Turn On Wi-Fi At Home", "Turn on Wi-Fi at home"),
        ] {
            assert_eq!(found("case: sentence", &format!("<DialogTitle>{text}</DialogTitle>")), [format!("voice-case: {want}")]);
        }
        for text in [
            "Settings", "Privacy Policy", "Create new order", "Export as CSV or PDF", "Can I pay later?", "Closed Monday and Tuesday",
            "Status: Paid. Next: Delivery", "View on App Store", "Pay with Apple Pay", "Lagre Endringer På Ny", "Allgemeine Bedingungen und Datenschutz", "Connect your Acme Store account",
        ] {
            assert!(found("case: sentence", &format!("<h2>{text}</h2>")).is_empty(), "{text}");
        }
        assert!(found("case: sentence", "<p>Create New Order</p>").is_empty(), "running text is not checked");
        assert!(found("", "<h2>Create New Order</h2>").is_empty());
        assert_eq!(found("case: title", "<h2>Create new order for the team</h2>"), ["voice-case: Create New Order for the Team"]);
        assert!(found("case: title", "<h2>Create New Order</h2>").is_empty());
        assert!(found("case: title", "<label>I want to hear about new events.</label>").is_empty());
    }

    #[test]
    fn mistakes_in_the_file() {
        for (yaml, want) in [("cases: any", "cases"), ("case: upper", "upper"), ("avoid: [Oops]", "line 1"), ("names: [", "line 1")] {
            let error = Voice::parse(yaml, "design/voice.yaml".into()).unwrap_err();
            assert!(error.starts_with("design/voice.yaml: ") && error.contains(want), "{error}");
        }
        assert!(Voice::parse("# Nothing yet", String::new()).is_ok());
    }
}
