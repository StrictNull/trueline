//! Puts the token files of a project on top of those of the designs it builds on.

use serde_json::{Map, Value, json};

/// The path of a file inside a folder, or nothing when it could lead out of it.
pub fn inside(path: &str) -> Option<&str> {
    let path = path.strip_prefix("./").unwrap_or(path);
    let is_plain = !path.contains(['\\', ':']) && !path.contains(char::is_control);
    (is_plain && path.split('/').all(|part| !matches!(part, "" | "." | ".."))).then_some(path)
}

/// Objects are merged and lists are joined. For anything else the one on top wins.
fn put_on(below: &mut Value, top: Value) {
    match (below, top) {
        (Value::Object(below), Value::Object(top)) => {
            for (key, value) in top {
                put_on(below.entry(key).or_insert(Value::Null), value);
            }
        }
        (Value::Array(below), Value::Array(top)) => below.extend(top),
        (below, top) => *below = top,
    }
}

/// A resolver document in which every set and modifier has a name.
struct Design {
    doc: Map<String, Value>,
    /// Name, and whether it is a modifier.
    order: Vec<(String, bool)>,
}

fn group(is_modifier: bool) -> &'static str {
    if is_modifier { "modifiers" } else { "sets" }
}

impl Design {
    fn read(doc: Value) -> Result<Self, String> {
        let Value::Object(mut doc) = doc else { return Err("must be a JSON object".into()) };
        let Some(Value::Array(list)) = doc.shift_remove("resolutionOrder") else {
            return Err("`resolutionOrder` is required and must be a list".into());
        };
        // Anything else here would replace everything below it.
        if let Some(group) = ["sets", "modifiers"].into_iter().find(|g| doc.get(*g).is_some_and(|v| !v.is_object())) {
            return Err(format!("`{group}` must be an object"));
        }
        let mut order = Vec::new();
        for mut entry in list {
            if let Some(r) = entry["$ref"].as_str() {
                let named = [false, true].into_iter().find_map(|m| Some((r.strip_prefix(&format!("#/{}/", group(m)))?.to_string(), m)));
                order.extend(named);
                continue;
            }
            // Written out in the order itself, where nothing else can add to it.
            let is_modifier = entry["type"] == "modifier";
            let Some(name) = entry["name"].as_str().map(str::to_string) else { continue };
            let place = &mut doc.entry(group(is_modifier)).or_insert(json!({}))[&name];
            if !place.is_null() {
                return Err(format!("there are two {} called `{name}`", group(is_modifier)));
            }
            if let Some(fields) = entry.as_object_mut() {
                fields.retain(|key, _| key != "name" && key != "type");
            }
            *place = entry;
            order.push((name, is_modifier));
        }
        let me = Self { doc, order };
        me.check_lists().map(|()| me)
    }

    /// Anything but a list would replace the files below it, and say nothing.
    fn check_lists(&self) -> Result<(), String> {
        let named = |group: &str| self.doc.get(group).and_then(Value::as_object).into_iter().flatten();
        let sets = named("sets").map(|(name, set)| (format!("sets.{name}.sources"), &set["sources"]));
        let contexts = named("modifiers").flat_map(|(name, m)| {
            m["contexts"].as_object().into_iter().flatten().map(move |(context, list)| (format!("modifiers.{name}.contexts.{context}"), list))
        });
        match sets.chain(contexts).find(|(_, list)| !list.is_array()) {
            Some((path, _)) => Err(format!("`{path}` must be a list")),
            None => Ok(()),
        }
    }

    /// Gives every set a name that is not in `taken`. A set only counts in its place in the order, so nobody needs its name.
    fn rename_sets(&mut self, taken: Option<&Value>) {
        let taken = |name: &str| taken.is_some_and(|sets| sets.get(name).is_some());
        let mut names = Map::new();
        for name in self.doc.get("sets").and_then(Value::as_object).into_iter().flatten().map(|(name, _)| name) {
            let mut all = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}-{n}")));
            let is_free = |n: &String| !taken(n) && !names.values().any(|used| used == n) && (n == name || self.doc["sets"].get(n).is_none());
            names.insert(name.clone(), json!(all.find(is_free)));
        }
        let new = |name: &str| names.get(name).and_then(Value::as_str).unwrap_or(name).to_string();
        self.doc.values_mut().for_each(|v| point_to(v, &new));
        self.order.iter_mut().filter(|(_, is_modifier)| !is_modifier).for_each(|(name, _)| *name = new(name));
        if let Some(sets) = self.doc.get_mut("sets").and_then(Value::as_object_mut) {
            *sets = std::mem::take(sets).into_iter().map(|(name, set)| (new(&name), set)).collect();
        }
    }

    fn put(&mut self, mut top: Self) {
        top.rename_sets(self.doc.get("sets"));
        for (key, value) in top.doc {
            put_on(self.doc.entry(key).or_insert(Value::Null), value);
        }
        for (i, entry) in top.order.iter().enumerate() {
            if self.order.contains(entry) {
                continue;
            }
            let place = |e: &(String, bool)| self.order.iter().position(|o| o == e);
            let at = if entry.1 {
                // High contrast can come from below and still win from an own dark theme, when the own order says so.
                top.order[i + 1..].iter().filter(|e| e.1).filter_map(place).min()
            } else {
                // After the shared sets, so that an own value always wins from them. Before the modes, so that it does not
                // take the place of a shared value for dark.
                self.order.iter().position(|(_, is_modifier)| *is_modifier)
            };
            self.order.insert(at.unwrap_or(self.order.len()), entry.clone());
        }
    }

    fn write(mut self) -> Value {
        let order = self.order.iter().map(|(name, is_modifier)| json!({ "$ref": format!("#/{}/{name}", group(*is_modifier)) }));
        self.doc.insert("resolutionOrder".into(), order.collect());
        Value::Object(self.doc)
    }
}

/// Changes the names of sets that a set or a mode refers to.
fn point_to(v: &mut Value, new: &dyn Fn(&str) -> String) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(r)) = m.get_mut("$ref")
                && let Some(name) = r.strip_prefix("#/sets/")
            {
                *r = format!("#/sets/{}", new(name));
            }
            m.values_mut().for_each(|v| point_to(v, new));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| point_to(v, new)),
        _ => {}
    }
}

/// Gives every file its path in the project that has the copy.
fn move_files(v: &mut Value, folder: &str) -> Result<(), String> {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(file)) = m.get_mut("$ref")
                && !file.starts_with('#')
            {
                *file = format!("{folder}/{}", inside(file).ok_or_else(|| format!("`{file}` leads out of the design folder"))?);
            }
            m.values_mut().try_for_each(|v| move_files(v, folder))
        }
        Value::Array(a) => a.iter_mut().try_for_each(|v| move_files(v, folder)),
        _ => Ok(()),
    }
}

/// One resolver document from several. `shared` has the folder of each copy in `design/` and its document, and a later
/// one wins. The project's own document wins from all.
pub fn compose(shared: Vec<(String, Value)>, own: Option<Value>) -> Result<Value, String> {
    let mut all = Vec::new();
    for (folder, mut doc) in shared {
        let fail = |e: String| format!("design/{folder}/{}: {e}", crate::RESOLVER);
        move_files(&mut doc, &folder).map_err(fail)?;
        all.push(Design::read(doc).map_err(fail)?);
    }
    if let Some(doc) = own {
        all.push(Design::read(doc).map_err(|e| format!("design/{}: {e}", crate::RESOLVER))?);
    }
    let whole = all.into_iter().reduce(|mut below, top| {
        below.put(top);
        below
    });
    whole.map(Design::write).ok_or_else(|| "there is no design to read".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver;
    use std::collections::BTreeMap;
    use trueline_tokens::resolver::Input;

    fn n(v: i64) -> Value {
        json!({ "$type": "number", "$value": v })
    }

    fn shared() -> Value {
        json!({
            "version": "2025-10-01",
            "sets": { "raw": { "sources": [{ "$ref": "raw.json" }] }, "semantic": { "sources": [{ "$ref": "./tokens/semantic.json" }] } },
            "modifiers": { "theme": {
                "contexts": { "light": [], "dark": [{ "$ref": "tokens/dark.json" }] }, "default": "light",
                "$extensions": { "dev.strictnull.trueline": { "selectors": { "light": ".day", "dark": ".night" } } }
            } },
            "resolutionOrder": [{ "$ref": "#/sets/raw" }, { "$ref": "#/sets/semantic" }, { "$ref": "#/modifiers/theme" }]
        })
    }

    fn own() -> Value {
        json!({
            "version": "2025-10-01",
            "sets": { "semantic": { "sources": [{ "$ref": "tokens/semantic.json" }] }, "campaign": { "sources": [{ "$ref": "campaign.json" }] } },
            "modifiers": {
                "season": { "contexts": { "summer": [], "winter": [{ "$ref": "winter.json" }] }, "default": "summer" },
                "theme": {
                    "contexts": { "dark": [{ "$ref": "tokens/dark.json" }], "dim": [{ "$ref": "dim.json" }] },
                    "$extensions": { "dev.strictnull.trueline": { "selectors": { "dark": "[data-dark]" } } }
                }
            },
            "resolutionOrder": [
                { "$ref": "#/modifiers/season" }, { "$ref": "#/sets/campaign" }, { "$ref": "#/sets/semantic" }, { "$ref": "#/modifiers/theme" }
            ]
        })
    }

    fn with_brand(doc: Value) -> Vec<(String, Value)> {
        vec![("shared/brand".into(), doc)]
    }

    #[test]
    fn shared_files_first_and_then_those_of_the_project() {
        let doc = compose(with_brand(shared()), Some(own())).unwrap();
        let files = |v: &Value| crate::sources(v);
        assert_eq!(files(&doc["sets"]["raw"]), ["shared/brand/raw.json"]);
        assert_eq!(files(&doc["sets"]["semantic"]), ["shared/brand/tokens/semantic.json"]);
        assert_eq!(files(&doc["sets"]["semantic-2"]), ["tokens/semantic.json"]);
        let theme = &doc["modifiers"]["theme"];
        assert_eq!(files(&theme["contexts"]["dark"]), ["shared/brand/tokens/dark.json", "tokens/dark.json"]);
        assert_eq!(theme["contexts"].as_object().unwrap().keys().collect::<Vec<_>>(), ["light", "dark", "dim"]);
        assert_eq!(theme["default"], "light");
        assert_eq!(theme["$extensions"]["dev.strictnull.trueline"]["selectors"], json!({ "light": ".day", "dark": "[data-dark]" }));
        let order: Vec<&str> = doc["resolutionOrder"].as_array().unwrap().iter().filter_map(|r| r["$ref"].as_str()).collect();
        assert_eq!(order, [
            "#/sets/raw", "#/sets/semantic", "#/sets/campaign", "#/sets/semantic-2", "#/modifiers/season", "#/modifiers/theme",
        ]);
        assert_eq!(compose(with_brand(shared()), None).unwrap()["sets"], json!({
            "raw": { "sources": [{ "$ref": "shared/brand/raw.json" }] },
            "semantic": { "sources": [{ "$ref": "shared/brand/tokens/semantic.json" }] }
        }));
    }

    #[test]
    fn an_own_order_can_put_a_mode_below_a_shared_one() {
        let doc = |order: &[&str]| {
            let names = order.iter().map(|name| (name.to_string(), json!({ "contexts": { "a": [], "b": [] } })));
            json!({
                "version": "2025-10-01", "modifiers": names.collect::<Map<_, _>>(),
                "resolutionOrder": order.iter().map(|name| json!({ "$ref": format!("#/modifiers/{name}") })).collect::<Vec<_>>()
            })
        };
        let order = |own: &[&str]| -> Vec<String> {
            let whole = compose(with_brand(doc(&["contrast", "motion"])), Some(doc(own))).unwrap();
            let all = whole["resolutionOrder"].as_array().unwrap().iter();
            all.map(|r| r["$ref"].as_str().unwrap().replace("#/modifiers/", "")).collect()
        };
        assert_eq!(order(&["theme"]), ["contrast", "motion", "theme"]);
        assert_eq!(order(&["theme", "contrast"]), ["theme", "contrast", "motion"]);
        assert_eq!(order(&["theme", "season", "motion", "event"]), ["contrast", "theme", "season", "motion", "event"]);
        assert_eq!(order(&["theme", "motion", "contrast"]), ["theme", "contrast", "motion"], "two shared ones stay in their own order");
        // It can name one that only the shared design describes.
        let mut own = doc(&["theme", "contrast"]);
        own["modifiers"].as_object_mut().unwrap().shift_remove("contrast");
        let whole = compose(with_brand(doc(&["contrast"])), Some(own)).unwrap();
        assert_eq!(whole["resolutionOrder"][0]["$ref"], "#/modifiers/theme");
        assert_eq!(whole["modifiers"]["contrast"]["contexts"], json!({ "a": [], "b": [] }));
    }

    #[test]
    fn an_own_value_does_not_touch_the_shared_one_for_dark() {
        let doc = compose(with_brand(shared()), Some(own())).unwrap();
        let file = |v: Value| v;
        let files: BTreeMap<String, Value> = [
            ("shared/brand/raw.json", file(json!({ "primitive": { "one": n(1) } }))),
            ("shared/brand/tokens/semantic.json", file(json!({ "page": n(10), "ink": n(20), "line": { "$value": "{primitive.one}" } }))),
            ("shared/brand/tokens/dark.json", file(json!({ "page": n(11), "ink": n(21) }))),
            ("tokens/semantic.json", file(json!({ "page": n(12), "primitive": { "one": n(2) } }))),
            ("tokens/dark.json", file(json!({ "ink": n(23) }))),
            ("campaign.json", file(json!({ "page": n(14) }))),
            ("winter.json", file(json!({}))),
            ("dim.json", file(json!({}))),
            (crate::RESOLVER, doc),
        ].map(|(name, v)| (name.to_string(), v)).into();
        let r = resolver(&files).unwrap();
        let get = |theme: &str| {
            let t = r.resolve(&Input::from([("theme".into(), theme.into())])).ok().unwrap();
            assert_eq!(t.problems, []);
            ["page", "ink", "line"].map(|name| t.tokens[name].value.as_i64().unwrap())
        };
        assert_eq!(get("light"), [12, 20, 2], "an own value wins, and a shared token follows an own raw value");
        assert_eq!(get("dark"), [11, 23, 2], "the shared value for dark stays until the project has its own");
    }

    #[test]
    fn a_later_design_wins_from_an_earlier_one() {
        let doc = |file: &str, default: &str| json!({
            "version": "2025-10-01",
            "sets": { "semantic": { "sources": [{ "$ref": file }] } },
            "modifiers": { "theme": { "contexts": { "light": [], "dark": [] }, "default": default } },
            "resolutionOrder": [{ "$ref": "#/sets/semantic" }, { "$ref": "#/modifiers/theme" }]
        });
        let both = compose(vec![("shared/a".into(), doc("a.json", "light")), ("shared/b".into(), doc("b.json", "dark"))], None).unwrap();
        assert_eq!(crate::sources(&both["sets"]), ["shared/a/a.json", "shared/b/b.json"]);
        assert_eq!(both["modifiers"]["theme"]["default"], "dark");
        assert_eq!(both["resolutionOrder"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn own_sets_count_after_all_shared_ones() {
        let doc = |sets: Value| {
            let order: Vec<Value> = sets.as_object().unwrap().keys().map(|name| json!({ "$ref": format!("#/sets/{name}") })).collect();
            json!({ "version": "2025-10-01", "sets": sets, "resolutionOrder": order })
        };
        let file = |name: &str| json!({ "sources": [{ "$ref": name }] });
        let brand = doc(json!({ "semantic": file("semantic.json"), "buttons": file("buttons.json"), "semantic-2": file("more.json") }));
        // A set that uses another set of the same design still gets that one.
        let mut own = doc(json!({ "semantic": file("semantic.json"), "all": { "sources": [{ "$ref": "#/sets/semantic" }] } }));
        own["modifiers"] = json!({ "size": { "contexts": { "small": [], "large": [{ "$ref": "#/sets/semantic" }] } } });
        let doc = compose(with_brand(brand), Some(own)).unwrap();
        let order: Vec<&str> = doc["resolutionOrder"].as_array().unwrap().iter().filter_map(|r| r["$ref"].as_str()).collect();
        assert_eq!(order, ["#/sets/semantic", "#/sets/buttons", "#/sets/semantic-2", "#/sets/semantic-3", "#/sets/all"]);
        assert_eq!(doc["sets"]["semantic-3"], file("semantic.json"));
        assert_eq!(doc["sets"]["all"]["sources"][0]["$ref"], "#/sets/semantic-3");
        assert_eq!(doc["modifiers"]["size"]["contexts"]["large"][0]["$ref"], "#/sets/semantic-3");
    }

    #[test]
    fn sets_written_out_in_the_order_get_a_name() {
        let own = json!({ "version": "2025-10-01", "resolutionOrder": [
            { "name": "semantic", "type": "set", "sources": [{ "ink": n(1) }] },
            { "name": "size", "type": "modifier", "contexts": { "small": [], "large": [{ "ink": n(2) }] }, "default": "small" }
        ] });
        let doc = compose(with_brand(shared()), Some(own.clone())).unwrap();
        assert_eq!(doc["sets"]["semantic-2"]["sources"], json!([{ "ink": n(1) }]));
        assert_eq!(doc["modifiers"]["size"]["contexts"]["large"], json!([{ "ink": n(2) }]));
        let mut twice = own;
        twice["sets"] = json!({ "semantic": { "sources": [] } });
        assert_eq!(compose(Vec::new(), Some(twice)).unwrap_err(), "design/tokens.resolver.json: there are two sets called `semantic`");
    }

    #[test]
    fn mistakes_are_explained() {
        let with = |change: fn(&mut Value)| {
            let mut doc = shared();
            change(&mut doc);
            compose(with_brand(doc), Some(own())).unwrap_err()
        };
        for (error, want) in [
            (with(|d| d["resolutionOrder"] = json!(null)), "design/shared/brand/tokens.resolver.json: `resolutionOrder` is required"),
            (with(|d| d["modifiers"]["theme"]["contexts"]["dark"] = json!({ "$ref": "dark.json" })), "`modifiers.theme.contexts.dark` must be a list"),
            (with(|d| d["sets"]["raw"] = json!({ "$ref": "raw.json" })), "`sets.raw.sources` must be a list"),
            (with(|d| *d = json!([])), "must be a JSON object"),
            (with(|d| d["sets"] = json!([])), "`sets` must be an object"),
            (with(|d| (d["modifiers"], d["resolutionOrder"]) = (json!([]), json!([{ "name": "theme", "type": "modifier" }]))), "`modifiers` must be an object"),
            (with(|d| d["sets"]["raw"]["sources"][0]["$ref"] = json!("../../secret.json")), "`../../secret.json` leads out of the design folder"),
        ] {
            assert!(error.contains(want), "{error}");
        }
    }

    #[test]
    fn paths_that_stay_inside() {
        assert_eq!((inside("a.json"), inside("./a/b.json")), (Some("a.json"), Some("a/b.json")));
        for path in ["", "/a", "../a", "a/../b", "a/..", "a//b", "a\\b", "C:/a", "././a", "a/", "a\0b", "a\nb"] {
            assert_eq!(inside(path), None, "{path}");
        }
    }
}
