//! The resolver format: which token files apply in which mode.

use crate::EXTENSION;
use crate::cascade::split;
use crate::dtcg::{self, Problem, Tokens};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Chosen mode per modifier, for example `theme` = `dark`.
pub type Input = BTreeMap<String, String>;

/// Loads the file behind a `$ref`.
type Read<'a> = Box<dyn Fn(&str) -> Result<Value, String> + 'a>;

/// Where a token is set: a set, or a modifier and one of its contexts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Set(String),
    Mode(String, String),
}

impl Layer {
    /// Whether it counts in a combination of modes.
    pub fn applies(&self, input: &Input) -> bool {
        match self {
            Self::Set(_) => true,
            Self::Mode(modifier, context) => input.get(modifier) == Some(context),
        }
    }
}

pub struct Resolver<'a> {
    doc: &'a Value,
    /// Loads a referenced file. The caller decides where files come from.
    read: Read<'a>,
}

impl<'a> Resolver<'a> {
    pub fn new(doc: &'a Value, read: impl Fn(&str) -> Result<Value, String> + 'a) -> Result<Self, Vec<Problem>> {
        let mut problems = Vec::new();
        // The report states both dates as the only valid one, so both are read.
        match doc["version"].as_str() {
            Some("2025-10-01" | "2025-11-01" | "2025.10") => {}
            _ => problems.push(Problem::new("version", "must be 2025-10-01")),
        }
        if !doc["resolutionOrder"].is_array() {
            problems.push(Problem::new("resolutionOrder", "is required and must be a list"));
        }
        let me = Self { doc, read: Box::new(read) };
        for (name, modifier) in me.modifiers() {
            let path = format!("modifiers.{name}");
            let contexts = modifier["contexts"].as_object();
            if contexts.is_none_or(Map::is_empty) {
                problems.push(Problem::new(&path, "needs at least one context"));
            }
            if let (Some(d), Some(c)) = (modifier["default"].as_str(), contexts)
                && !c.contains_key(d)
            {
                problems.push(Problem::new(&path, format!("default `{d}` is not one of its contexts")));
            }
        }
        if problems.is_empty() { Ok(me) } else { Err(problems) }
    }

    fn order(&self) -> impl Iterator<Item = (String, &'a Value, bool)> {
        self.doc["resolutionOrder"].as_array().into_iter().flatten().filter_map(|entry| {
            if let Some(r) = entry["$ref"].as_str() {
                let (group, name) = r.strip_prefix("#/")?.split_once('/')?;
                let is_modifier = group == "modifiers";
                return Some((name.to_string(), self.doc.get(group)?.get(name)?, is_modifier));
            }
            Some((entry["name"].as_str()?.to_string(), entry, entry["type"] == "modifier"))
        })
    }

    fn modifiers(&self) -> Vec<(String, &'a Value)> {
        self.order().filter(|(_, _, m)| *m).map(|(n, v, _)| (n, v)).collect()
    }

    /// Every modifier with its contexts, in the order they apply.
    pub fn contexts(&self) -> Vec<(String, Vec<String>)> {
        let names = |m: &Value| m["contexts"].as_object().map(|c| c.keys().cloned().collect()).unwrap_or_default();
        self.modifiers().into_iter().map(|(name, m)| (name, names(m))).collect()
    }

    /// What switches a mode on in an existing stylesheet: a selector, a media query, or
    /// `@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) }`. `None` when the usual ones do.
    pub fn selectors(&self, modifier: &str, context: &str) -> Option<Vec<&str>> {
        let one = |s: &'a str| if s.starts_with('@') { vec![s] } else { split(s, |c| c == ',') };
        match &self.modifiers().into_iter().find(|(n, _)| n == modifier)?.1["$extensions"][EXTENSION]["selectors"][context] {
            Value::Array(list) => Some(list.iter().filter_map(Value::as_str).flat_map(one).collect()),
            text => text.as_str().map(one),
        }
    }

    /// Every combination of modes. The first is the default.
    pub fn inputs(&self) -> Vec<Input> {
        let mut out = vec![Input::new()];
        for (name, modifier) in self.modifiers() {
            let Some(contexts) = modifier["contexts"].as_object() else { continue };
            let default = modifier["default"].as_str();
            let mut names: Vec<&String> = contexts.keys().collect();
            names.sort_by_key(|n| Some(n.as_str()) != default);
            out = names
                .iter()
                .flat_map(|ctx| {
                    out.iter().map(|i| {
                        let mut i = i.clone();
                        i.insert(name.clone(), (*ctx).clone());
                        i
                    })
                })
                .collect();
        }
        out
    }

    fn sources(&self, list: &Value, into: &mut Value, path: &str) -> Result<(), Problem> {
        self.stack(list, into, path, &mut Vec::new())
    }

    /// `open` holds the sets around this list, because a set that contains itself has no end.
    fn stack<'v>(&'v self, list: &'v Value, into: &mut Value, path: &str, open: &mut Vec<&'v str>) -> Result<(), Problem> {
        for source in list.as_array().into_iter().flatten() {
            match source["$ref"].as_str() {
                Some(r) if r.starts_with("#/sets/") => {
                    let set = &self.doc["sets"][&r["#/sets/".len()..]];
                    if set.is_null() {
                        return Err(Problem::new(path, format!("{r} does not exist")));
                    }
                    if open.contains(&r) {
                        return Err(Problem::new(path, format!("{r} contains itself")));
                    }
                    open.push(r);
                    self.stack(&set["sources"], into, path, open)?;
                    open.pop();
                }
                Some(r) if r.starts_with('#') => {
                    return Err(Problem::new(path, format!("{r} is not allowed here; only sets can be referenced")));
                }
                Some(file) => {
                    let doc = (self.read)(file).map_err(|e| Problem::new(path, format!("{file}: {e}")))?;
                    dtcg::overlay(into, doc);
                }
                None => dtcg::merge(into, source),
            }
        }
        Ok(())
    }

    /// The merged token document for one combination of modes.
    pub fn merged(&self, input: &Input) -> Result<Value, Problem> {
        let mut out = json!({});
        for (name, item, is_modifier) in self.order() {
            if !is_modifier {
                self.sources(&item["sources"], &mut out, &format!("sets.{name}"))?;
                continue;
            }
            let path = format!("modifiers.{name}");
            let Some(chosen) = input.get(&name).map(String::as_str).or(item["default"].as_str()) else {
                return Err(Problem::new(path, "has no default, so a mode must be chosen"));
            };
            let Some(context) = item["contexts"].get(chosen) else {
                return Err(Problem::new(path, format!("has no context `{chosen}`")));
            };
            self.sources(context, &mut out, &path)?;
        }
        Ok(out)
    }

    /// What each set and each mode says on its own, in the order they apply.
    pub fn layers(&self) -> Result<Vec<(Layer, Value)>, Problem> {
        let mut out = Vec::new();
        for (name, item, is_modifier) in self.order() {
            let mut add = |layer: Layer, list: &Value, path: String| {
                let mut doc = json!({});
                self.sources(list, &mut doc, &path)?;
                out.push((layer, doc));
                Ok(())
            };
            if !is_modifier {
                add(Layer::Set(name.clone()), &item["sources"], format!("sets.{name}"))?;
                continue;
            }
            for (context, list) in item["contexts"].as_object().into_iter().flatten() {
                add(Layer::Mode(name.clone(), context.clone()), list, format!("modifiers.{name}"))?;
            }
        }
        Ok(out)
    }

    pub fn resolve(&self, input: &Input) -> Result<Tokens, Problem> {
        Ok(dtcg::load(&self.merged(input)?))
    }

    /// The same, when every token can be used. What is wrong in one mode only is named with that mode.
    pub fn usable(&self, input: &Input) -> Result<Tokens, Vec<Problem>> {
        let tokens = self.resolve(input).map_err(|p| vec![p])?;
        if tokens.problems.is_empty() {
            return Ok(tokens);
        }
        let usual = &self.inputs()[0];
        let known = self.resolve(usual).map_or_else(|p| vec![p], |t| t.problems);
        let others = input.iter().filter(|(kind, name)| usual.get(*kind) != Some(*name));
        let mode: Vec<String> = others.map(|(kind, name)| if kind == "theme" { name.clone() } else { format!("{name} {kind}") }).collect();
        let named = |p: Problem| if known.contains(&p) { p } else { Problem::new(format!("{} ({})", p.path, mode.join(", ")), p.message) };
        Err(tokens.problems.into_iter().map(named).collect())
    }

    /// The tokens that a mode sets, also when the value is what it was without the mode.
    pub fn sets(&self, modifier: &str, context: &str) -> Result<BTreeSet<String>, Problem> {
        fn paths(v: &Value, path: &str, out: &mut BTreeSet<String>) {
            if v.get("$value").is_some() || v.get("$ref").is_some() && v.get("$extends").is_none() {
                out.insert(path.to_string());
                return;
            }
            for (key, child) in v.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('$') || *k == "$root") {
                paths(child, &if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, out);
            }
        }
        let mut doc = json!({});
        if let Some((_, item)) = self.modifiers().into_iter().find(|(n, _)| n == modifier) {
            self.sources(&item["contexts"][context], &mut doc, &format!("modifiers.{modifier}"))?;
        }
        let mut out = BTreeSet::new();
        paths(&doc, "", &mut out);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: i64) -> Value {
        json!({ "$type": "number", "$value": v })
    }

    fn doc() -> Value {
        json!({
            "version": "2025-10-01",
            "sets": { "base": { "sources": [{ "$ref": "base.json" }] } },
            "modifiers": {
                "theme": { "default": "light", "contexts": { "dark": [{ "$ref": "dark.json" }], "light": [] } },
                "density": { "default": "cosy", "contexts": { "cosy": [], "compact": [{ "gap": n(1) }] } }
            },
            "resolutionOrder": [
                { "$ref": "#/sets/base" }, { "$ref": "#/modifiers/theme" }, { "$ref": "#/modifiers/density" }
            ]
        })
    }

    fn read(f: &str) -> Result<Value, String> {
        match f {
            "base.json" => Ok(json!({ "gap": n(4), "ink": n(0), "text": { "$value": "{ink}" } })),
            "dark.json" => Ok(json!({ "ink": n(9) })),
            _ => Err("not found".into()),
        }
    }

    #[test]
    fn a_mistake_in_one_mode_is_named_with_it() {
        let mut d = doc();
        d["modifiers"]["density"]["contexts"]["compact"] = json!([{ "gap": { "$type": "number", "$value": "{gone}" } }]);
        let r = Resolver::new(&d, read).ok().unwrap();
        let paths = |theme: &str, density: &str| {
            let input = Input::from([("theme".into(), theme.into()), ("density".into(), density.into())]);
            r.usable(&input).map_or_else(|all| all.into_iter().map(|p| p.path).collect(), |_| Vec::new())
        };
        assert_eq!((paths("light", "cosy"), paths("dark", "cosy")), (vec![], vec![]));
        assert_eq!(paths("light", "compact"), ["gap (compact density)"]);
        assert_eq!(paths("dark", "compact"), ["gap (compact density, dark)"]);
        let mut two = d.clone();
        two["sets"]["base"]["sources"].as_array_mut().unwrap().push(json!({ "wrong": { "$type": "number", "$value": "x" } }));
        let r = Resolver::new(&two, read).ok().unwrap();
        let input = Input::from([("theme".into(), "light".into()), ("density".into(), "compact".into())]);
        let paths: Vec<String> = r.usable(&input).err().unwrap().into_iter().map(|p| p.path).collect();
        assert_eq!(paths, ["gap (compact density)", "wrong"]);
    }

    #[test]
    fn modes_override_and_references_follow() {
        let d = doc();
        let r = Resolver::new(&d, read).ok().unwrap();
        let inputs = r.inputs();
        assert_eq!(inputs.len(), 4);
        assert_eq!(inputs[0], Input::from([("theme".into(), "light".into()), ("density".into(), "cosy".into())]));
        let dark = r.resolve(&Input::from([("theme".into(), "dark".into())])).unwrap();
        assert_eq!(dark.tokens["text"].value, json!(9));
        assert_eq!(dark.tokens["gap"].value, json!(4));
        let compact = r.resolve(&Input::from([("density".into(), "compact".into())])).unwrap();
        assert_eq!(compact.tokens["gap"].value, json!(1));
        assert_eq!(compact.tokens["text"].value, json!(0));
    }

    #[test]
    fn a_mode_keeps_the_pairs_it_does_not_repeat() {
        let color = |hex: &str, own: Value| {
            let parts: Vec<f64> = (0..3).map(|i| f64::from(u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()) / 255.0).collect();
            json!({ "$type": "color", "$value": { "colorSpace": "srgb", "components": parts }, "$extensions": { "dev.strictnull.trueline": own } })
        };
        let d = json!({
            "version": "2025-10-01",
            "sets": { "base": { "sources": [{
                "page": color("ffffff", json!({})),
                "card": color("ffffff", json!({})),
                "ink": color("000000", json!({ "css": "--ink", "contrast": [{ "on": "{page}", "min": 4.5 }, { "on": "{card}", "min": 4.5 }] })),
            }] } },
            "modifiers": { "theme": { "default": "light", "contexts": { "light": [], "dark": [{
                "page": color("000000", json!({})),
                "ink": color("ffffff", json!({ "contrast": [{ "on": "{page}", "min": 7 }] })),
            }] } } },
            "resolutionOrder": [{ "$ref": "#/sets/base" }, { "$ref": "#/modifiers/theme" }]
        });
        let r = Resolver::new(&d, |_| Err("no files".into())).ok().unwrap();
        let dark = r.resolve(&Input::from([("theme".into(), "dark".into())])).unwrap();
        let (pairs, _) = dark.contrast("page");
        let found: Vec<_> = pairs.iter().map(|p| (p.background.as_str(), p.min, p.ratio)).collect();
        assert_eq!(found, [("page", 7.0, 21.0), ("card", 4.5, 1.0)], "white on a white card is caught");
        assert_eq!(dark.tokens["ink"].extensions["dev.strictnull.trueline"]["css"], "--ink");
    }

    #[test]
    fn a_later_file_keeps_the_unit_or_takes_it_away() {
        let caps = |n: f64, own: Value| json!({ "caps": { "$type": "number", "$value": n, "$extensions": { "dev.strictnull.trueline": own } } });
        for (own, want) in [(json!({}), json!("em")), (json!({ "unit": "ch" }), json!("ch")), (json!({ "unit": null }), Value::Null)] {
            let sources = json!([caps(0.08, json!({ "unit": "em" })), caps(0.1, own)]);
            let d = json!({ "version": "2025-10-01", "sets": { "base": { "sources": sources } }, "resolutionOrder": [{ "$ref": "#/sets/base" }] });
            let r = Resolver::new(&d, |_| Err("no files".into())).ok().unwrap();
            assert_eq!(r.resolve(&Input::new()).unwrap().tokens["caps"].extensions["dev.strictnull.trueline"]["unit"], want);
        }
    }

    #[test]
    fn a_layer_is_only_what_one_set_or_mode_says() {
        let mut d = doc();
        d["sets"]["base"]["sources"].as_array_mut().unwrap().push(json!({ "gap": n(5) }));
        let r = Resolver::new(&d, read).ok().unwrap();
        let layers = r.layers().ok().unwrap();
        let mode = |m: &str, c: &str| Layer::Mode(m.into(), c.into());
        let names: Vec<&Layer> = layers.iter().map(|(l, _)| l).collect();
        let want = [Layer::Set("base".into()), mode("theme", "dark"), mode("theme", "light"), mode("density", "cosy"), mode("density", "compact")];
        assert_eq!(names, want.iter().collect::<Vec<_>>());
        assert_eq!(layers[0].1["gap"], n(5), "the last file of a set wins");
        assert_eq!((&layers[1].1, &layers[2].1), (&json!({ "ink": n(9) }), &json!({})));
        let dark = Input::from([("theme".into(), "dark".into())]);
        assert_eq!(names.iter().filter(|l| l.applies(&dark)).count(), 2);
    }

    #[test]
    fn a_set_that_contains_itself_is_reported() {
        let mut d = doc();
        d["sets"]["more"] = json!({ "sources": [{ "$ref": "#/sets/base" }] });
        // Using a set twice is fine.
        d["modifiers"]["theme"]["contexts"]["dark"] = json!([{ "$ref": "#/sets/more" }, { "$ref": "#/sets/base" }]);
        let dark = Input::from([("theme".into(), "dark".into())]);
        assert!(Resolver::new(&d, read).ok().unwrap().resolve(&dark).is_ok());
        d["sets"]["base"]["sources"] = json!([{ "$ref": "#/sets/more" }]);
        assert!(Resolver::new(&d, read).ok().unwrap().resolve(&dark).err().unwrap().message.contains("contains itself"));
    }

    #[test]
    fn bad_documents_are_explained() {
        let mut d = doc();
        d["modifiers"]["theme"]["default"] = json!("blue");
        assert!(Resolver::new(&d, read).err().unwrap()[0].message.contains("not one of its contexts"));
        let d = json!({ "version": "1", "resolutionOrder": [] });
        assert!(Resolver::new(&d, read).is_err());
        let mut d = doc();
        d["sets"]["base"]["sources"] = json!([{ "$ref": "gone.json" }]);
        let r = Resolver::new(&d, read).ok().unwrap();
        assert!(r.resolve(&Input::new()).err().unwrap().message.contains("not found"));
    }
}
