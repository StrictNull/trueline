//! What a project keeps of its own design when it starts to build on a shared one.
//!
//! It starts from the shared design alone, takes back the values that are different then, and compares again until
//! nothing is. So the last comparison is the proof, and only what is needed for it stays.

use crate::commands::diff::name;
use crate::design::entries::{Entry, all, below, is_token, put};
use crate::design::project::{Project, RESOLVER, explain, resolver, sources};
use crate::design::screen::Screen;
use crate::design::shared::own_name;
use crate::design::values::{literal, same, show};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use trueline_export::tailwind::triggers;
use trueline_project::compose::{compose, inside};
use trueline_tokens::EXTENSION;
use trueline_tokens::dtcg::{CARRIED, Token, Tokens, reference};
use trueline_tokens::names::{css_variable, is_private, theme_variable};
use trueline_tokens::resolver::{Input, Layer, Resolver};

/// Token files by their path in `design/`, with the resolver file.
pub type Files = BTreeMap<String, Value>;
/// Reads the whole design of the project, given the files that are its own.
pub type Read<'r> = &'r dyn Fn(&Files) -> Result<Files, String>;
/// Own values, by where they are set and by path. The project's own sets all count after those of the shared designs, so
/// for a value in every mode the place is always `every()`.
pub type Kept = BTreeMap<(Layer, String), Stays>;

/// Where people put their own values.
const SEMANTIC: &str = "tokens/semantic.json";
/// What `dark:` in a class follows when nothing else is said.
const SYSTEM: &str = "@media (prefers-color-scheme: dark)";

fn every() -> Layer {
    Layer::Set("semantic".into())
}

/// The raw value of a token that needs two values in one mode.
fn aside(path: &str) -> String {
    format!("primitive.own.{path}")
}

/// `primitive.brand` for `primitive.brand.600`: the range of colours that a step belongs to.
pub fn range(path: &str) -> Option<&str> {
    let (range, step) = path.rsplit_once('.')?;
    (is_private(path) && step.bytes().all(|b| b.is_ascii_digit())).then_some(range)
}

fn to_aside(path: &str) -> Value {
    json!(format!("{{{}}}", aside(path)))
}

/// A token that stays in the project.
#[derive(Clone)]
pub struct Stays {
    /// As the project has it.
    plain: Entry,
    /// With its type, its name in CSS and so on, which it can also have from a file below it.
    whole: Entry,
    needs_whole: bool,
}

/// A design, and what each of its sets and modes says on its own.
pub struct Design<'a> {
    pub resolver: Resolver<'a>,
    layers: Vec<(Layer, BTreeMap<String, Entry>)>,
}

impl<'a> Design<'a> {
    pub fn new(files: &'a Files) -> Result<Self, String> {
        let resolver = resolver(files)?;
        let layers = resolver.layers().map_err(|p| explain(vec![p]))?;
        let by_path = |doc: Value| all(&doc).into_iter().map(|e| (e.path.clone(), e)).collect();
        Ok(Self { layers: layers.into_iter().map(|(layer, doc)| (layer, by_path(doc))).collect(), resolver })
    }

    pub fn has(&self, path: &str) -> bool {
        self.layers.iter().any(|(_, tokens)| tokens.contains_key(path))
    }

    /// Whether it has this mode.
    pub fn knows(&self, layer: &Layer) -> bool {
        matches!(layer, Layer::Set(_)) || self.layers.iter().any(|(l, _)| l == layer)
    }

    /// The modes of another design, as far as this one has them. In the others it looks as it always does.
    pub fn known(&self, input: &Input) -> Input {
        let mut out = self.resolver.inputs().swap_remove(0);
        for (modifier, contexts) in self.resolver.contexts() {
            if let Some(context) = input.get(&modifier).filter(|c| contexts.contains(c)) {
                out.insert(modifier, context.clone());
            }
        }
        out
    }

    pub fn tokens(&self, input: &Input) -> Result<Tokens, String> {
        self.resolver.resolve(input).map_err(|p| explain(vec![p]))
    }

    /// The layer that decides about a token in a combination of modes, and what it says.
    fn winner(&self, input: &Input, path: &str) -> Option<(&Layer, &Entry)> {
        self.layers.iter().rev().filter(|(layer, _)| layer.applies(input)).find_map(|(layer, tokens)| Some((layer, tokens.get(path)?)))
    }

    /// Of a token and what it reads: those that Tailwind gives a value once, on the page, though it is another one in this
    /// mode. A dark part of a light page has the light one there.
    fn once(&self, input: &Input, (now, usual): (&Tokens, &Tokens), path: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::from([path.to_string()]);
        self.reads(input, path, &mut out);
        let is_set = |path: &str| self.layers.iter().any(|(l, tokens)| matches!(l, Layer::Mode(..)) && l.applies(input) && tokens.contains_key(path));
        let is_once = |(a, b): (&Token, &Token)| !a.extensions[EXTENSION]["tailwind"].is_null() && a.value != b.value;
        out.retain(|p| !is_set(p) && now.tokens.get(p).zip(usual.tokens.get(p)).is_some_and(is_once));
        out
    }

    /// Everything that a token reads, however far away.
    fn reads(&self, input: &Input, path: &str, out: &mut BTreeSet<String>) {
        let Some((_, entry)) = self.winner(input, path) else { return };
        let mut next = Vec::new();
        references(&written(&entry.token), &mut next);
        for path in next {
            if out.insert(path.clone()) {
                self.reads(input, &path, out);
            }
        }
    }
}

/// The usual modes, apart from the one that a layer is for.
pub fn usual_with(design: &Design, layer: &Layer) -> Input {
    let mut input = design.resolver.inputs().swap_remove(0);
    if let Layer::Mode(modifier, context) = layer
        && design.knows(layer)
    {
        input.insert(modifier.clone(), context.clone());
    }
    input
}

/// What else decides how a token ends up in CSS, such as its unit. Its name there is compared on its own, and a rule about
/// contrast changes nothing.
pub fn details(token: &Token) -> BTreeMap<&String, &Value> {
    let all = token.extensions[EXTENSION].as_object().into_iter().flatten();
    all.filter(|(field, value)| !matches!(field.as_str(), "css" | "contrast") && !value.is_null()).collect()
}

/// Extensions that are no object mean nothing, and nothing can be set in them.
fn clear_odd(extensions: Option<&mut Value>) {
    if let Some(v) = extensions.filter(|v| !v.is_object()) {
        *v = json!({});
    }
}

/// Whether a token is the same for everything that uses it.
fn is_same(path: &str, a: &Token, b: &Token) -> bool {
    a.kind == b.kind
        && same(&a.value, &b.value)
        && details(a) == details(b)
        && (is_private(path) || css_variable(path, &a.extensions) == css_variable(path, &b.extensions))
}

/// Every token that a value reads.
fn references(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(_) => out.extend(reference(v).map(str::to_string)),
        Value::Array(list) => list.iter().for_each(|v| references(v, out)),
        Value::Object(m) => match m.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/")) {
            Some(pointer) => {
                let parts = pointer.split('/').take_while(|p| *p != "$value").map(|p| p.replace("~1", "/").replace("~0", "~"));
                out.push(parts.collect::<Vec<_>>().join("."));
            }
            None => m.values().for_each(|v| references(v, out)),
        },
        _ => {}
    }
}

/// The value of a token as it is written.
fn written(token: &Value) -> Value {
    token.get("$value").cloned().unwrap_or_else(|| json!({ "$ref": token["$ref"] }))
}

/// The sources of a set or a mode in a resolver file.
pub fn list_of<'v>(doc: &'v Value, layer: &Layer) -> &'v Value {
    match layer {
        Layer::Set(name) => &doc["sets"][name]["sources"],
        Layer::Mode(name, context) => &doc["modifiers"][name]["contexts"][context],
    }
}

/// A token file with only some of its tokens. Nothing when no group in it says something that the shared design does not.
fn only(doc: &Value, path: &str, keep: &dyn Fn(&str) -> bool, shared: &Value) -> Option<Value> {
    if is_token(doc) {
        return keep(path).then(|| doc.clone());
    }
    let (mut out, mut says) = (Map::new(), false);
    for (key, v) in doc.as_object()? {
        if key.starts_with('$') && key != "$root" {
            says |= matches!(key.as_str(), "$extensions" | "$extends") && shared[key] != *v;
            out.insert(key.clone(), v.clone());
        } else if let Some(v) = only(v, &below(path, key), keep, &shared[key]) {
            says = true;
            out.insert(key.clone(), v);
        }
    }
    says.then_some(Value::Object(out))
}

/// The extensions of a modifier without its selectors.
fn without_selectors(modifier: &Value) -> Map<String, Value> {
    let mut out = modifier["$extensions"].as_object().cloned().unwrap_or_default();
    if let Some(own) = out.get_mut(EXTENSION).and_then(Value::as_object_mut) {
        own.shift_remove("selectors");
        if own.is_empty() {
            out.shift_remove(EXTENSION);
        }
    }
    out
}

/// What switches a mode on has to stay the same: modifier, context, selector. Only where the shared design differs.
fn selectors(old: &Resolver, shared: &Resolver, is_react: bool, replace: bool) -> Result<BTreeMap<String, Map<String, Value>>, String> {
    let mut out: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    let theirs = shared.contexts();
    for (modifier, contexts) in old.contexts().into_iter().filter(|(m, _)| theirs.iter().any(|(name, _)| name == m)) {
        for context in contexts {
            let (then, now) = (triggers(old, &modifier, &context), triggers(shared, &modifier, &context));
            match &then[..] {
                _ if then == now => {}
                [one] => _ = out.entry(modifier.clone()).or_default().insert(context, json!(one)),
                _ if replace => {}
                all => {
                    return Err(format!(
                        "this project switches on {context} {modifier} with {}, and the shared design with {}. One selector cannot do both, so \
remove the one in the resolver file of the shared design and try again",
                        all.join(" and "), now.join(" and ")
                    ));
                }
            }
        }
    }
    // Without a dark theme, `dark:` in a class follows the setting of the computer. A shared one may not change that.
    let has_dark = |all: &[(String, Vec<String>)]| all.iter().find(|(_, c)| c.iter().any(|c| c == "dark")).map(|(m, _)| m.clone());
    let is_new = is_react && !replace && has_dark(&old.contexts()).is_none();
    if let Some(modifier) = has_dark(&theirs).filter(|m| is_new && triggers(shared, m, "dark") != [SYSTEM]) {
        out.entry(modifier).or_default().insert("dark".into(), json!(SYSTEM));
    }
    Ok(out)
}

/// Names that have a value in the app without a token, such as Tailwind's `--radius-2xl`, and that the shared design has a
/// token for. As tokens of the project they can keep that value.
pub fn pins(old: &Files, theirs: &Files, screen: &Screen) -> Result<Vec<Entry>, String> {
    let (old, shared) = (Design::new(old)?, Design::new(theirs)?);
    let usual = |design: &Design| Ok::<_, String>(design.tokens(&design.resolver.inputs()[0])?.tokens);
    let tokens = usual(&shared)?;
    let used: BTreeSet<String> = usual(&old)?.iter().map(|(path, token)| css_variable(path, &token.extensions)).collect();
    let pin = |(path, token): (&String, &Token)| {
        let name = Some(css_variable(path, &token.extensions)).filter(|name| !used.contains(name))?;
        let text = [&theme_variable(&name, &token.kind), &name].into_iter().find_map(|n| screen.constant(n))?;
        let value = literal(&name, &text)?.fits(&token.kind, token.extensions[EXTENSION]["unit"].as_str())?;
        let mut pin = json!({ "$type": token.kind, "$value": value.value });
        let css = Some(name).filter(|n| *n != css_variable(path, &Value::Null));
        for (field, value) in [("css", css.as_deref()), ("unit", value.unit)] {
            if let Some(value) = value {
                pin["$extensions"][EXTENSION][field] = json!(value);
            }
        }
        Some(Entry { path: path.clone(), kind: token.kind.clone(), token: pin })
    };
    Ok(tokens.iter().filter(|(path, _)| !is_private(path) && !old.has(path)).filter_map(pin).collect())
}

/// The design of a project with more tokens in it.
pub fn with(files: &Files, more: &[Entry]) -> Result<Files, String> {
    let mut doc = compose(Vec::new(), files.get(RESOLVER).cloned())?;
    let mut tokens = json!({});
    more.iter().for_each(|entry| put(&mut tokens, entry.clone()));
    let last = doc["resolutionOrder"].as_array().into_iter().flatten().filter_map(|r| r["$ref"].as_str()?.strip_prefix("#/sets/")).next_back();
    if let Some(name) = last.map(str::to_string)
        && let Some(sources) = doc["sets"][name]["sources"].as_array_mut()
    {
        sources.push(tokens);
    }
    let mut out = files.clone();
    out.insert(RESOLVER.into(), doc);
    Ok(out)
}

/// What the project has, what the shared design has, and how the two go together.
pub struct Plan<'a> {
    pub old: Design<'a>,
    pub shared: Design<'a>,
    /// The resolver file of the shared design.
    theirs: &'a Value,
    /// The tokens of the shared design in its usual modes, with what the groups say.
    groups: Value,
    /// The own resolver file, in which every set and modifier has a name.
    mine: Value,
    /// The own token files.
    files: Files,
    /// Every modifier of the new design. A later one wins.
    order: Vec<String>,
    selectors: BTreeMap<String, Map<String, Value>>,
    design: PathBuf,
}

impl<'a> Plan<'a> {
    /// `old` is the whole design of the project, and `mine` its own resolver file.
    pub fn new(project: &Project, (old, theirs): (&'a Files, &'a Files), mine: Option<Value>, read: Read, replace: bool) -> Result<Self, String> {
        let (old, shared) = (Design::new(old)?, Design::new(theirs)?);
        crate::commands::diff::modes(&old.resolver)?;
        let mine = match mine {
            Some(doc) => compose(Vec::new(), Some(doc))?,
            None => json!({ "version": "2025-10-01" }),
        };
        let files: Files = project.files.iter().filter(|(f, _)| *f != RESOLVER && !f.starts_with("shared/")).map(|(f, v)| (f.clone(), v.clone())).collect();
        let mut own = files.clone();
        own.insert(RESOLVER.into(), mine.clone());
        let whole = if mine["resolutionOrder"].is_array() { read(&own)? } else { theirs.clone() };
        let order = whole[RESOLVER]["resolutionOrder"].as_array().into_iter().flatten();
        let order = order.filter_map(|r| Some(r["$ref"].as_str()?.strip_prefix("#/modifiers/")?.to_string()));
        let (usual, theirs_usual) = (old.resolver.inputs().swap_remove(0), shared.resolver.inputs().swap_remove(0));
        if let Some((modifier, is)) = theirs_usual.iter().find(|(m, c)| !replace && usual.get(*m).is_some_and(|mine| mine != *c)) {
            let mine = &usual[modifier];
            return Err(format!(
                "the usual {modifier} is {mine} here and {is} in the shared design, so their values cannot be compared one by one. Nothing was \
written. With --replace this project takes the values of the shared design, and {mine} stays its usual {modifier}"
            ));
        }
        Ok(Self {
            selectors: selectors(&old.resolver, &shared.resolver, project.settings.react().is_some(), replace)?,
            groups: shared.resolver.merged(&theirs_usual).map_err(|p| explain(vec![p]))?,
            order: order.collect(),
            theirs: &theirs[RESOLVER],
            design: project.root.join("design"),
            old, shared, mine, files,
        })
    }

    /// What wins from what. Every mode wins from the sets.
    pub fn rank(&self, layer: &Layer) -> usize {
        match layer {
            Layer::Set(_) => 0,
            Layer::Mode(name, _) => 1 + self.order.iter().position(|o| o == name).unwrap_or_default(),
        }
    }

    /// Where an own value has to go to count in this combination of modes, and what the project says there today.
    fn place(&self, new: &Design, input: &Input, path: &str) -> Option<(Layer, &Entry)> {
        let (mine, entry) = self.old.winner(&self.old.known(input), path)?;
        let mine = match mine {
            // The shared design can have a mode that the project does not know, such as a third theme.
            Layer::Mode(name, _) => Layer::Mode(name.clone(), input.get(name)?.clone()),
            Layer::Set(_) => every(),
        };
        let theirs = new.winner(input, path).map(|(layer, _)| layer).filter(|l| self.rank(l) > self.rank(&mine));
        Some((theirs.cloned().unwrap_or(mine), entry))
    }

    /// The tokens that make this one different: itself when it is written in another way, or else what it reads.
    fn causes(&self, new: &Design, input: &Input, then: &Tokens, differs: &dyn Fn(&str) -> bool, path: &str, out: &mut BTreeSet<String>) {
        let mut next = Vec::new();
        let says = |path: &str| new.winner(input, path).map(|(_, e)| written(&e.token));
        let now = says(path).and_then(|v| if v == to_aside(path) { says(&aside(path)) } else { Some(v) });
        if let Some(token) = then.tokens.get(path).filter(|t| now.as_ref() == Some(&t.source)) {
            references(&token.source, &mut next);
            next.retain(|r| differs(r));
        }
        if next.is_empty() {
            out.insert(path.into());
        }
        next.iter().for_each(|r| self.causes(new, input, then, differs, r, out));
    }

    /// The own values that keep everything as it is.
    pub fn different(&self, read: Read) -> Result<Kept, String> {
        // The shared design says nothing about a mode that it does not have, so that one stays whole.
        let mut kept = self.own(|layer, path| !self.shared.knows(layer) && !is_private(path))?;
        loop {
            let files = read(&self.write(&kept))?;
            let new = Design::new(&files)?;
            let (mut is_same_now, mut more, mut stuck) = (true, Kept::new(), BTreeMap::new());
            let inputs = new.resolver.inputs();
            let usual = (self.old.tokens(&self.old.known(&inputs[0]))?, new.tokens(&inputs[0])?);
            for input in &inputs {
                let known = self.old.known(input);
                let (then, now) = (self.old.tokens(&known)?, new.tokens(input)?);
                let moves = |path: &str| self.old.once(&known, (&then, &usual.0), path) != new.once(input, (&now, &usual.1), path);
                let differs = |path: &str| then.tokens.get(path).is_some_and(|a| now.tokens.get(path).is_none_or(|b| !is_same(path, a, b) || moves(path)));
                let mut causes = BTreeSet::new();
                for path in then.tokens.keys().filter(|p| !is_private(p) && differs(p)) {
                    is_same_now = false;
                    self.causes(&new, input, &then, &differs, path, &mut causes);
                }
                for path in &causes {
                    // It can still come right when something that it reads does.
                    let mut reads = BTreeSet::new();
                    new.reads(input, path, &mut reads);
                    if reads.iter().any(|r| r != path && causes.contains(r)) {
                        continue;
                    }
                    let Some((layer, entry)) = self.place(&new, input, path) else { continue };
                    let key = (layer, path.clone());
                    let token = &then.tokens[path];
                    let stays = Stays::new(entry, token).without(now.tokens.get(path));
                    match kept.get(&key) {
                        None => _ = more.entry(key).or_insert(stays),
                        // The file below it says less now than it did.
                        Some(old) if !old.needs_whole && old.plain == stays.plain => _ = more.insert(key, Stays { needs_whole: true, ..stays }),
                        Some(old) if old.plain.token["$value"] != to_aside(path) => more.extend(self.two_values(key, entry, token)),
                        Some(_) => _ = stuck.entry(path.clone()).or_insert(input),
                    }
                }
            }
            if is_same_now {
                return Ok(kept);
            }
            if more.is_empty() {
                return Err(self.stuck(&inputs, stuck)?);
            }
            // A range stays whole. With some steps of each design, a token that follows the shared one later has a colour of neither.
            let ranges: BTreeSet<&str> = more.keys().filter_map(|(_, path)| range(path)).collect();
            let steps = self.own(|_, path| range(path).is_some_and(|r| ranges.contains(r)))?;
            let steps: Kept = steps.into_iter().filter(|(place, _)| !kept.contains_key(place) && !more.contains_key(place)).collect();
            kept.extend(more.into_iter().chain(steps));
        }
    }

    /// The shared design has one border for more contrast, and the project has one in light and one in dark. A mode holds one
    /// value, so there it refers to a raw value that light and dark both set.
    fn two_values(&self, place: (Layer, String), entry: &Entry, token: &Token) -> Kept {
        let path = &place.1;
        let raw = |(layer, tokens): &(Layer, BTreeMap<String, Entry>)| {
            let theirs = tokens.get(path).filter(|e| e.token["$value"] != to_aside(path))?;
            let value = ["$value", "$ref"].into_iter().filter_map(|key| Some((key.to_string(), theirs.token.get(key)?.clone())));
            let entry = Entry { path: aside(path), kind: token.kind.clone(), token: Value::Object(value.collect()) };
            let layer = if matches!(layer, Layer::Set(_)) { every() } else { layer.clone() };
            Some(((layer, aside(path)), Stays { plain: entry.clone(), whole: entry, needs_whole: false }))
        };
        let mut out: Kept = self.old.layers.iter().filter_map(raw).collect();
        let mut entry = entry.clone();
        entry.token.as_object_mut().map(|t| t.shift_remove("$ref"));
        entry.token["$value"] = to_aside(path);
        let stays = Stays::new(&entry, token);
        out.insert(place, stays);
        out
    }

    /// The last values that differ, each with a mode in which it does. That is when the modes come in another order there.
    fn stuck(&self, inputs: &[Input], values: BTreeMap<String, &Input>) -> Result<String, String> {
        let show = |design: &Design, input: &Input, path: &str| -> Result<String, String> {
            Ok(design.tokens(&design.known(input))?.tokens.get(path).map_or("nothing".into(), |t| show(&t.value)))
        };
        let modes: Vec<&Input> = inputs.iter().collect();
        let explain = |(path, input): (String, &Input)| {
            let (mode, now, there) = (name(&modes, &[input]), show(&self.old, input, &path)?, show(&self.shared, input, &path)?);
            Ok(format!("{path} in {mode}: {now} now, {there} there"))
        };
        let list = crate::lines(&values.into_iter().map(explain).collect::<Result<Vec<_>, String>>()?);
        Ok(format!(
            "this project cannot keep these values, because another mode wins in the shared design. Nothing was written\n{list}Give the modes the \
same order in `resolutionOrder` in design/{RESOLVER} here and there. Or use --replace to take the values of the shared design"
        ))
    }

    /// Values as the project has them.
    fn own(&self, wanted: impl Fn(&Layer, &str) -> bool) -> Result<Kept, String> {
        let usual = self.old.tokens(&self.old.resolver.inputs()[0])?;
        let all = self.old.layers.iter().flat_map(|(layer, tokens)| tokens.values().map(move |e| (layer, e)));
        let stays = |(layer, e): (&Layer, &Entry)| {
            let place = if matches!(layer, Layer::Set(_)) { every() } else { layer.clone() };
            Some(((place, e.path.clone()), Stays::new(e, usual.tokens.get(&e.path)?)))
        };
        Ok(all.filter(|(layer, e)| wanted(layer, &e.path)).filter_map(stays).collect())
    }

    /// The own values that the shared design has nothing for.
    pub fn lacking(&self, read: Read) -> Result<Kept, String> {
        let own = self.own(|layer, path| !self.shared.has(path) || !self.shared.knows(layer))?;
        let some = |wanted: &dyn Fn(&str) -> bool| -> Kept {
            own.iter().filter(|((_, path), _)| wanted(path)).map(|(place, stays)| (place.clone(), stays.clone())).collect()
        };
        let mut kept = some(&|path| !is_private(path));
        // A raw value only stays when something reads it.
        loop {
            let files = read(&self.write(&kept))?;
            let new = Design::new(&files)?;
            let mut read = Vec::new();
            kept.values().for_each(|s| references(&written(&s.plain.token), &mut read));
            let more = some(&|path| read.iter().any(|r| r == path) && !new.has(path));
            if more.is_empty() {
                return Ok(kept);
            }
            kept.extend(more);
        }
    }

    /// A name for a file that the project does not have. For a mode that is the one that the shared design uses.
    fn new_file(&self, layer: &Layer, others: &BTreeMap<String, Layer>) -> String {
        let theirs = sources(list_of(self.theirs, layer)).first().filter(|_| *layer != every()).map(|file| own_name(file).to_string());
        let usual = match layer {
            Layer::Set(_) => [SEMANTIC.to_string(), "tokens/own.json".to_string()],
            Layer::Mode(name, context) => [format!("tokens/modes/{context}.json"), format!("tokens/modes/{name}-{context}.json")],
        };
        let all: Vec<String> = theirs.into_iter().chain(usual).collect();
        let is_free = |f: &String| others.get(f).map_or_else(|| !self.design.join(f).exists(), |l| l == layer);
        all.iter().find(|f| is_free(f)).or(all.last()).cloned().unwrap_or_default()
    }

    /// The own files with values for every mode. A later one wins.
    fn set_files(&self) -> Vec<String> {
        let order = self.mine["resolutionOrder"].as_array().into_iter().flatten().filter_map(|r| r["$ref"].as_str()?.strip_prefix("#/sets/"));
        order.flat_map(|name| sources(&self.mine["sets"][name])).collect()
    }

    /// The files of the project itself, when only these values stay.
    pub fn write(&self, kept: &Kept) -> Files {
        let (mut stay, mut fresh) = (BTreeMap::<String, Vec<&Entry>>::new(), BTreeMap::<String, Layer>::new());
        for ((layer, path), token) in kept {
            let files = sources(list_of(&self.mine, layer));
            let has = |file: &&String| self.files.get(*file).is_some_and(|doc| all(doc).iter().any(|e| e.path == *path));
            // The project can have sets with other names too.
            let sets = if *layer == every() { self.set_files() } else { Vec::new() };
            let file = sets.iter().chain(&files).rev().find(has).or(files.last()).cloned().unwrap_or_else(|| {
                let file = self.new_file(layer, &fresh);
                fresh.insert(file.clone(), layer.clone());
                file
            });
            stay.entry(file).or_default().push(token.entry());
        }
        let mut out = Files::new();
        for (file, doc) in &self.files {
            let paths: BTreeSet<&str> = stay.get(file).into_iter().flatten().map(|e| e.path.as_str()).collect();
            let left = only(doc, "", &|p| paths.contains(p), &self.groups);
            // This is where people put values, so it is always there.
            if inside(file) == Some(SEMANTIC) || left.is_some() {
                out.insert(file.clone(), left.unwrap_or(json!({})));
            }
        }
        for (file, entries) in stay {
            let doc = out.entry(file).or_insert(json!({}));
            let known = all(doc);
            for entry in entries.into_iter().filter(|e| !known.iter().any(|k| k.path == e.path && k.token == e.token)) {
                put(doc, entry.clone());
            }
        }
        let doc = self.resolver_file(&mut out, &fresh);
        out.insert(RESOLVER.into(), doc);
        out
    }

    /// The sources of a set or a mode: the own files that are left, and new ones.
    fn left(&self, layer: &Layer, files: &Files, fresh: &BTreeMap<String, Layer>) -> Vec<Value> {
        let mine = sources(list_of(&self.mine, layer)).into_iter().filter(|f| files.contains_key(f));
        mine.chain(fresh.iter().filter(|(_, l)| *l == layer).map(|(f, _)| f.clone())).map(|f| json!({ "$ref": f })).collect()
    }

    /// An own modifier, with only what the shared design does not say. Nothing when that is all of it.
    fn modifier(&self, name: &str, files: &Files, fresh: &BTreeMap<String, Layer>) -> Option<Value> {
        let (mine, theirs) = (&self.mine["modifiers"][name], &self.theirs["modifiers"][name]);
        let mut contexts: Vec<&String> = mine["contexts"].as_object().into_iter().flatten().map(|(c, _)| c).collect();
        for layer in fresh.values() {
            if let Layer::Mode(modifier, context) = layer
                && modifier == name
                && !contexts.contains(&context)
            {
                contexts.push(context);
            }
        }
        let contexts: Map<String, Value> = contexts
            .into_iter()
            .map(|c| (c.clone(), self.left(&Layer::Mode(name.into(), c.clone()), files, fresh)))
            .filter(|(c, sources)| !sources.is_empty() || theirs["contexts"].get(c).is_none())
            .map(|(c, sources)| (c, sources.into()))
            .collect();
        let mut extensions = without_selectors(mine);
        if theirs.is_null() {
            extensions = mine["$extensions"].as_object().cloned().unwrap_or_default();
        } else if extensions == without_selectors(theirs) {
            extensions.clear();
        }
        let mut extensions = Value::Object(extensions);
        if let Some(selectors) = self.selectors.get(name) {
            clear_odd(extensions.get_mut(EXTENSION));
            extensions[EXTENSION]["selectors"] = Value::Object(selectors.clone());
        }
        let default = Some(&mine["default"]).filter(|d| !d.is_null() && **d != theirs["default"]);
        let has_extensions = extensions.as_object().is_some_and(|e| !e.is_empty());
        if !theirs.is_null() && contexts.is_empty() && default.is_none() && !has_extensions {
            return None;
        }
        let mut out = mine.as_object().cloned().unwrap_or_default();
        out.insert("contexts".into(), Value::Object(contexts));
        for (key, value) in [("default", default), ("$extensions", has_extensions.then_some(&extensions))] {
            match value {
                Some(value) => _ = out.insert(key.into(), value.clone()),
                None => _ = out.shift_remove(key),
            }
        }
        Some(Value::Object(out))
    }

    /// The own resolver file. It names the files that are left, and says nothing that the shared design says too.
    fn resolver_file(&self, files: &mut Files, fresh: &BTreeMap<String, Layer>) -> Value {
        let named = |group: &str| {
            let mine = self.mine["resolutionOrder"].as_array().into_iter().flatten().filter_map(|r| r["$ref"].as_str());
            let mut out: Vec<String> = mine.filter_map(|r| Some(r.strip_prefix(&format!("#/{group}/"))?.to_string())).collect();
            let more = fresh.values().filter_map(|l| match (l, group) {
                (Layer::Set(name), "sets") | (Layer::Mode(name, _), "modifiers") => Some(name.clone()),
                _ => None,
            });
            for name in more.chain(self.selectors.keys().filter(|_| group == "modifiers").cloned()) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
            out
        };
        let (mut sets, mut modifiers) = (Map::new(), Map::new());
        for name in named("sets") {
            let sources = self.left(&Layer::Set(name.clone()), files, fresh);
            if !sources.is_empty() {
                let mut set = self.mine["sets"][&name].clone();
                set["sources"] = sources.into();
                sets.insert(name, set);
            }
        }
        if !files.keys().any(|f| inside(f) == Some(SEMANTIC)) {
            files.insert(SEMANTIC.into(), json!({}));
            let set = sets.entry("semantic").or_insert(json!({ "sources": [] }));
            if let Some(sources) = set["sources"].as_array_mut() {
                sources.push(json!({ "$ref": SEMANTIC }));
            }
        }
        for name in named("modifiers") {
            if let Some(modifier) = self.modifier(&name, files, fresh) {
                modifiers.insert(name, modifier);
            }
        }
        let mut order: Vec<Value> = sets.keys().map(|name| json!({ "$ref": format!("#/sets/{name}") })).collect();
        let mut is_open = false;
        for name in &self.order {
            let is_shared = !self.theirs["modifiers"][name].is_null();
            // The one after an own mode is named too, or the own mode would count last and win from high contrast.
            if modifiers.contains_key(name) || is_open && is_shared {
                order.push(json!({ "$ref": format!("#/modifiers/{name}") }));
            }
            is_open = !is_shared && (is_open || modifiers.contains_key(name));
        }
        let mut doc = self.mine.clone();
        doc["sets"] = sets.into();
        doc["modifiers"] = modifiers.into();
        doc["resolutionOrder"] = order.into();
        if let Some(doc) = doc.as_object_mut().filter(|d| d["modifiers"].as_object().is_some_and(Map::is_empty)) {
            doc.shift_remove("modifiers");
        }
        doc
    }
}

impl Stays {
    /// `token` has everything that the project says about it, also in the files below.
    fn new(entry: &Entry, token: &Token) -> Self {
        let mut plain = entry.clone();
        if plain.kind.is_empty() {
            plain.kind.clone_from(&token.kind);
        }
        let mut whole = plain.clone();
        clear_odd(whole.token.get_mut("$extensions"));
        clear_odd(whole.token.get_mut("$extensions").and_then(|e| e.get_mut(EXTENSION)));
        if reference(&whole.token["$value"]).is_none() {
            whole.token["$type"] = json!(token.kind);
        }
        for (field, value) in details(token) {
            whole.token["$extensions"][EXTENSION][field] = value.clone();
        }
        if !is_private(&entry.path) {
            whole.token["$extensions"][EXTENSION]["css"] = json!(css_variable(&entry.path, &token.extensions));
        }
        Self { plain, whole, needs_whole: false }
    }

    /// Takes away what the new design says about the token and the project does not. A file above another one does that with `null`.
    fn without(mut self, now: Option<&Token>) -> Self {
        for field in now.map(details).unwrap_or_default().into_keys().filter(|f| CARRIED.contains(&f.as_str())) {
            let own = &mut self.whole.token["$extensions"][EXTENSION];
            if own.get(field).is_none() {
                own[field] = Value::Null;
            }
        }
        self
    }

    fn entry(&self) -> &Entry {
        if self.needs_whole { &self.whole } else { &self.plain }
    }
}
