//! Measures the pairs of colours a contract says must be readable.

use crate::validate::{Choice, fill};
use crate::{Contract, Contrast};
use serde::Serialize;
use trueline_tokens::Color;
use trueline_tokens::contrast::{self, Option_};
use trueline_tokens::dtcg::{Problem, Tokens};
use trueline_tokens::names::is_private;
use trueline_tokens::resolver::{Input, Resolver};

const PAGE: &str = "color.surface.page";
/// Everything a component can sit on. A transparent background has to work on each of them.
const SURFACES: [&str; 2] = [PAGE, "color.surface.raised"];

/// The tokens in one combination of modes.
#[derive(Debug)]
pub struct Mode {
    pub input: Input,
    /// Only what differs from the default, with the theme always first: `dark`, `light, more contrast`.
    pub name: String,
    pub tokens: Tokens,
}

/// Every combination of modes with colours of its own, the default first.
pub fn modes(resolver: &Resolver) -> Result<Vec<Mode>, Vec<Problem>> {
    let inputs = resolver.inputs();
    let default = inputs[0].clone();
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for input in inputs {
        let tokens = resolver.usable(&input)?;
        let colors: Vec<_> = tokens.tokens.iter().filter(|(p, t)| t.kind == "color" && !is_private(p)).map(|(p, t)| (p.clone(), t.value.clone())).collect();
        if seen.contains(&colors) {
            continue;
        }
        seen.push(colors);
        let mut name: Vec<String> = input.get("theme").cloned().into_iter().collect();
        name.extend(input.iter().filter(|(m, c)| *m != "theme" && default.get(*m) != Some(c)).map(|(m, c)| format!("{c} {m}")));
        let name = if name.is_empty() { "default".to_string() } else { name.join(", ") };
        out.push(Mode { input, name, tokens });
    }
    Ok(out)
}

/// Two colours that meet, for one combination of options and one state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pair {
    /// Position under `accessibility.contrast`.
    pub entry: usize,
    pub part: String,
    pub on: String,
    pub props: Choice,
    pub state: String,
    /// Token paths.
    pub foreground: String,
    pub background: String,
    pub min: f64,
}

/// A pair in one mode.
#[derive(Debug, Clone, Serialize)]
pub struct Measured {
    pub mode: String,
    #[serde(flatten)]
    pub pair: Pair,
    /// What the ratio was measured on when the background is transparent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<&'static str>,
    pub ratio: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Option_>,
}

impl Measured {
    pub fn passes(&self) -> bool {
        self.ratio >= self.pair.min
    }
}

impl Contrast {
    pub(crate) fn states(&self) -> impl Iterator<Item = &str> {
        let rest = self.states.is_none().then_some("rest");
        rest.into_iter().chain(self.states.iter().flatten().map(String::as_str))
    }
}

impl Contract {
    /// Every contrast entry in every mode, for every combination of options and states it names.
    pub fn contrast(&self, resolver: &Resolver) -> Result<Vec<Measured>, Vec<Problem>> {
        Ok(modes(resolver)?.iter().flat_map(|m| self.measure(m)).collect())
    }

    /// The same in one mode. Pairs that `validate` complains about are left out.
    pub fn measure(&self, mode: &Mode) -> Vec<Measured> {
        let one = |pair: Pair| {
            let (ratio, below, options) = ratio(&mode.tokens, &pair.foreground, &pair.background, pair.min)?;
            Some(Measured { mode: mode.name.clone(), pair, below, ratio, options })
        };
        self.pairs().into_iter().filter_map(one).collect()
    }

    /// Every text or edge with the background it has to be readable on.
    pub fn pairs(&self) -> Vec<Pair> {
        let mut out = Vec::new();
        for (i, entry) in self.accessibility.contrast.iter().enumerate() {
            for state in entry.states() {
                let paths = |name: &str, below: bool| -> Vec<String> {
                    match self.look_up(name, below) {
                        Ok(Some(found)) => found.iter().filter_map(|p| p.in_state(state)).map(str::to_string).collect(),
                        Ok(None) => vec![name.to_string()],
                        Err(_) => Vec::new(),
                    }
                };
                for background in paths(&entry.on, true) {
                    for foreground in paths(&entry.part, false) {
                        for props in self.choices(&[&foreground, &background]) {
                            let (foreground, background) = (fill(&foreground, &props), fill(&background, &props));
                            out.push(Pair {
                                entry: i, part: entry.part.clone(), on: entry.on.clone(), props, state: state.to_string(), foreground, background,
                                min: entry.min,
                            });
                        }
                    }
                }
            }
        }
        out
    }
}

/// The lowest contrast over everything that can shine through.
fn ratio(tokens: &Tokens, foreground: &str, background: &str, min: f64) -> Option<(f64, Option<&'static str>, Vec<Option_>)> {
    let (fg, bg) = (tokens.color(foreground)?, tokens.color(background)?);
    let page = tokens.color(PAGE).map_or(Color::WHITE, |c| c.over(&Color::WHITE));
    let surfaces = if bg.alpha < 1.0 { &SURFACES[..] } else { &SURFACES[..1] };
    let (worst, name, below) = surfaces
        .iter()
        .filter_map(|s| Some((*s, tokens.color(s)?.over(&page))))
        .chain(tokens.color(PAGE).is_none().then_some((PAGE, page)))
        .map(|(s, below)| (contrast::ratio_on(&fg, &bg, &below), s, below))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let options = if worst < min { contrast::options(&fg, &bg, &below, min) } else { Vec::new() };
    Some(((worst * 100.0).floor() / 100.0, (bg.alpha < 1.0).then_some(name), options))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};
    use trueline_tokens::dtcg;

    const BUTTON: &str = include_str!("../../../fixtures/adopted/design/contracts/button.yaml");

    fn file(name: &str) -> Result<Value, String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates").join(name);
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    /// The tokens a new project starts with.
    pub(crate) fn defaults(input: &Input) -> Tokens {
        let doc = file("tokens.resolver.json").unwrap();
        Resolver::new(&doc, file).ok().unwrap().resolve(input).unwrap()
    }

    #[test]
    fn measures_every_combination() {
        let doc = file("tokens.resolver.json").unwrap();
        let resolver = Resolver::new(&doc, file).ok().unwrap();
        let c = Contract::parse(BUTTON).unwrap();
        let all = c.contrast(&resolver).unwrap();
        let names: Vec<String> = modes(&resolver).unwrap().into_iter().map(|m| m.name).collect();
        // Density and motion do not change colours, so they are not measured twice.
        assert_eq!(names, ["light", "dark", "light, more contrast", "dark, more contrast"]);
        // Four variants in three states, and the ring once, in every mode.
        assert_eq!(all.len(), (4 * 3 + 1) * names.len());
        let ghost = all.iter().find(|m| m.pair.props.get("variant").is_some_and(|v| v == "ghost") && m.pair.state == "rest").unwrap();
        assert_eq!((ghost.pair.background.as_str(), ghost.below.is_some()), ("color.action.ghost.bg", true));
        let ring = all.iter().find(|m| m.pair.part == "focus-ring").unwrap();
        assert_eq!((ring.pair.foreground.as_str(), ring.below, ring.pair.min), ("color.focus.ring", None, 3.0));
    }

    #[test]
    fn transparent_backgrounds_are_measured_on_the_worst_surface() {
        let gray = |l: f64| json!({ "$value": { "colorSpace": "oklch", "components": [l, 0, 0] } });
        let doc = |raised: f64| json!({ "color": { "$type": "color",
            "surface": { "page": gray(1.0), "raised": gray(raised) },
            "clear": { "$value": { "colorSpace": "oklch", "components": [1, 0, 0], "alpha": 0 } },
            "text": gray(0.4),
        } });
        let measure = |raised| ratio(&dtcg::load(&doc(raised)), "color.text", "color.clear", 4.5).unwrap();
        let (good, below, options) = measure(1.0);
        assert!(good > 7.0 && below == Some(PAGE) && options.is_empty());
        let (bad, below, options) = measure(0.5);
        assert!(bad < 2.0 && below == Some("color.surface.raised") && !options.is_empty());
        // The page alone is enough for a solid background.
        assert_eq!(ratio(&dtcg::load(&doc(0.5)), "color.text", "color.surface.page", 4.5).unwrap().1, None);
    }

    #[test]
    fn a_failing_pair_names_its_option_and_state() {
        let mut tokens = file("tokens/semantic.json").unwrap();
        dtcg::merge(&mut tokens, &file("tokens/primitive.json").unwrap());
        tokens["color"]["action"]["danger"]["fg"]["$value"] = json!("{color.action.danger.bg-pressed}");
        let mode = Mode { input: Input::new(), name: "light".into(), tokens: dtcg::load(&tokens) };
        let c = Contract::parse(BUTTON).unwrap();
        let bad: Vec<_> = c.measure(&mode).into_iter().filter(|m| !m.passes()).collect();
        assert_eq!(bad.iter().map(|m| (m.pair.props["variant"].as_str(), m.pair.state.as_str())).collect::<Vec<_>>(),
            [("danger", "rest"), ("danger", "hover"), ("danger", "pressed")]);
        assert_eq!(bad[2].ratio, 1.0);
    }
}
