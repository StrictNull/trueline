//! What the code of an app is made of: its files, components and buttons, who uses them, and what chooses a list of classes.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::path::Path;
use trueline_check::source::{AttrValue, Element, Facts, Prop};

pub const BUTTON: [&str; 3] = ["btn", "button", "cta"];
/// Words that choose a kind of button for good. Another condition, such as `isActive`, can change at any time.
pub const KIND: [&str; 9] = ["variant", "kind", "intent", "tone", "color", "appearance", "size", "primary", "default"];
/// Words that choose nothing. What is in `const baseClasses = "…"` is there always.
const ALWAYS: [&str; 18] = [
    "export", "const", "let", "base", "common", "shared", "root", "btn", "button", "class", "classes", "name", "cls", "look", "style", "styles", "case", "return",
];

/// Folders in which a framework finds the files itself, by their place.
const ROUTES: [&str; 3] = ["app", "pages", "routes"];

/// The file, and where in it a button or its component starts.
pub type Home = (usize, usize);

/// The words of a name or a piece of code. `primaryButton` and `.btn-primary` both have two.
pub fn words(text: &str) -> Vec<String> {
    let (mut spaced, mut small) = (String::new(), false);
    for c in text.chars() {
        if small && c.is_uppercase() {
            spaced.push(' ');
        }
        small = c.is_lowercase();
        spaced.extend(c.to_lowercase());
    }
    spaced.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn has(text: &str, wanted: &[&str]) -> bool {
    words(text).iter().any(|w| wanted.contains(&w.as_str()))
}

/// Names in a piece of code.
fn names(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$')).filter(|w| !w.is_empty())
}

/// The names that code uses. `Pick<ComponentProps<typeof Button>, "size">` only says what something is like.
fn used(code: &str) -> impl Iterator<Item = &str> {
    let mut before = "";
    names(code).filter(move |name| std::mem::replace(&mut before, name) != "typeof")
}

/// Where the bracket opens that the end of a piece of code is in.
fn opening(code: &str) -> Option<usize> {
    let mut depth = 0;
    let mut back = code.char_indices().rev().take(6000);
    back.find(|(_, c)| {
        depth += i32::from(matches!(c, ')' | ']' | '}')) - i32::from(matches!(c, '(' | '[' | '{'));
        depth < 0
    }).map(|(i, _)| i)
}

/// The lists that one belongs to, in `const kinds = { primary: "…" }` or `switch (kind) { case "primary": return "…" }`: where they
/// begin, and their name.
pub fn map(before: &str) -> Option<(usize, String)> {
    let mut at = opening(before)?;
    while before[at..].starts_with('[') {
        at = opening(&before[..at])?;
    }
    let from = before.floor_char_boundary(at.saturating_sub(80));
    before[at..].starts_with('{').then(|| (at, names(&before[from..at]).last().unwrap_or_default().to_string()))
}

/// What is in front of the first of two lists, for the second one: `a ? "…" : "…"`. Without the question mark the colon is behind
/// a key.
pub fn instead(before: &str) -> Option<&str> {
    let text = before.trim_end().strip_suffix(':')?.trim_end();
    let quote = text.chars().next_back().filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let start = text[..text.len() - 1].rfind(quote)?;
    Some(&text[..start]).filter(|first| first.trim_end().ends_with('?'))
}

/// The words that choose a list of classes, in `variant === "primary" && "…"`, in `primary: "…"` and in `{ "…": isPrimary }`, and
/// whether that is a condition. Classes for when something is not so have no words: that is how it usually looks.
pub fn choice(before: &str, after: &str) -> (Vec<String>, bool) {
    // `["…", "…"].join(" ")` is one list, and what is in front of it chooses all of it. `styles["…"]` is none.
    let in_list = opening(before).filter(|at| before[*at..].starts_with('[') && !before[..*at].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | ')' | ']')));
    let (mut words_of_all, all_can_change) = in_list.map(|at| choice(&before[..at], "")).unwrap_or_default();
    if instead(before).is_some() {
        return (words_of_all, all_can_change);
    }
    let from = before.char_indices().rev().take(80).last().map_or(0, |(i, _)| i);
    let near = &before[from..];
    let near = &near[near.rfind(['(', '{', '[', ',', ';', '>', '}']).map_or(0, |i| i + 1)..];
    // `const Card = tw.section` is a component and no choice.
    if near.split_once('=').and_then(|(name, _)| names(name).last()).is_some_and(|name| name.starts_with(char::is_uppercase)) {
        return (words_of_all, all_can_change);
    }
    // The classes can also be the key, with the condition behind it.
    let key = after.strip_prefix(['"', '\'', '`']).and_then(|rest| rest.trim_start().strip_prefix(':')).filter(|_| near.trim().is_empty());
    let code = match (key, near.find('?')) {
        (Some(rest), _) => rest.split([',', '}', '\n']).next().unwrap_or(rest),
        // In `a ? styles.b : c ? "…"` only the last one counts.
        (None, Some(at)) => near[at..].rfind(':').map_or(near, |colon| &near[at + colon + 1..]),
        (None, None) => near,
    };
    // A kind has a name in quotes. `size === option` is about what someone chose on the page.
    let is_picked = code.split("===").nth(1).is_some_and(|other| !other.trim_start().starts_with(['"', '\'', '`']));
    let words = code.split("&&").filter(|part| !part.contains('!')).flat_map(words);
    let words: Vec<String> = words.filter(|w| !ALWAYS.contains(&w.as_str()) && !(is_picked && KIND.contains(&w.as_str()))).collect();
    let is_opposite = code.contains('!') && words.is_empty();
    words_of_all.extend(words);
    (words_of_all, all_can_change || !is_opposite && (key.is_some() || code.contains(['?', '&'])))
}

/// The name of a list on its own, by what is in front of it: `const surface = "…"` or `const surface = cn("…")`.
pub fn constant(before: &str) -> Option<&str> {
    let code = before.trim_end();
    let code = code.strip_suffix('(').map_or(code, |call| call.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_'));
    let code = code.trim_end().strip_suffix('=')?;
    // A name and its type are short, and a large file has very many places that ask for this.
    let near = (code.len().saturating_sub(126)..code.len()).find(|at| code.is_char_boundary(*at))?;
    let (_, line) = code[near..].rsplit_once("const ")?;
    names(line).next().filter(|_| !line.contains([';', '=', '{']))
}

/// Everything a file declares at the top: where it starts, and its name. What it exports as the default can be without one.
fn declared(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    for line in text.lines().filter(|line| line.starts_with(|c: char| c.is_alphabetic())) {
        let mut names = names(line);
        let name = names.any(|w| matches!(w, "const" | "let" | "function" | "class")).then(|| names.next()).flatten().filter(|name| *name != "extends");
        if let Some(name) = name.or(line.starts_with("export default ").then_some("")) {
            out.push((line.as_ptr() as usize - text.as_ptr() as usize, name));
        }
    }
    out
}

pub fn is_clickable(element: &str) -> bool {
    has(element, &BUTTON) || matches!(element, "a" | "Link" | "NavLink")
}

/// A file of the code.
pub struct File<'c> {
    pub text: &'c str,
    pub facts: &'c Facts,
    declared: Vec<(usize, &'c str)>,
    imported: BTreeSet<&'c str>,
    /// Which declarations name a component of this file, as in `const Button = memo(ButtonBase)`.
    named_by: HashMap<&'c str, BTreeSet<&'c str>>,
    /// What is between the brackets of `items.map(…)`.
    loops: Vec<Range<usize>>,
}

/// From behind an opening bracket to the one that closes it.
fn inside(code: &str, from: usize) -> Range<usize> {
    let mut depth = 0;
    let end = code[from..].find(|c| {
        depth += i32::from(matches!(c, '(' | '[' | '{')) - i32::from(matches!(c, ')' | ']' | '}'));
        depth < 0
    });
    from..end.map_or(code.len(), |end| from + end)
}

impl<'c> File<'c> {
    fn new((text, facts): &'c (String, Facts)) -> Self {
        let imports = text.split("import ").skip(1).filter_map(|rest| rest.split_once("from")).filter(|(list, _)| list.len() < 2000);
        let loops = [".map(", ".flatMap("].iter().flat_map(|call| text.match_indices(call)).map(|(at, call)| inside(text, at + call.len())).collect();
        let imported = imports.flat_map(|(list, _)| names(list)).collect();
        let mut file = Self { text, facts, declared: declared(text), imported, named_by: HashMap::new(), loops };
        let own: HashSet<&str> = file.declared.iter().map(|(_, name)| *name).filter(|name| name.starts_with(char::is_uppercase)).collect();
        for (start, by) in file.declared.clone() {
            // The list of what a file exports names all of it.
            let code = file.body(start).split("\nexport {").next().unwrap_or_default();
            names(code).filter(|name| *name != by && own.contains(name)).for_each(|name| _ = file.named_by.entry(name).or_default().insert(by));
        }
        file
    }

    pub fn is_repeated(&self, at: usize) -> bool {
        self.loops.iter().any(|l| l.contains(&at))
    }

    /// What is declared at the top around a place: where it starts, and its name.
    pub fn around(&self, at: usize) -> (usize, &'c str) {
        self.declared.iter().rfind(|(start, _)| *start <= at).copied().unwrap_or((0, ""))
    }

    /// From a declaration to the next one.
    fn body(&self, start: usize) -> &'c str {
        let end = self.declared.iter().find(|(s, _)| *s > start).map_or(self.text.len(), |(s, _)| *s);
        &self.text[start..end]
    }

    /// What other files can take from this one: `export const sizes`, or `export { sizes }` and `export default sizes` later.
    fn exported(&self) -> impl Iterator<Item = (usize, &'c str)> {
        let after = |start: &'static str| self.text.split(start).skip(1);
        let mut later: BTreeSet<&str> = after("export {").filter_map(|rest| rest.split('}').next()).flat_map(names).collect();
        later.extend(after("export default ").filter_map(|rest| names(rest).next()));
        self.declared.iter().copied().filter(move |(start, name)| self.text[*start..].starts_with("export") || later.contains(name))
    }

    /// A component that is a button, such as `Button`, or one with nothing around its link and nothing beside it.
    pub fn is_button(&self, (start, name): (usize, &str)) -> bool {
        let end = start + self.body(start).len();
        let is_alone = |e: &Element| {
            let before = self.text[..e.start].trim_end();
            before.ends_with("=>") || !before.ends_with(['>', '}'])
        };
        let mut roots = self.facts.elements.iter().filter(|e| e.parent.is_none() && (start..end).contains(&e.start)).peekable();
        name.starts_with(char::is_uppercase) && (has(name, &BUTTON) || roots.peek().is_some() && roots.all(|e| is_clickable(&e.name) && is_alone(e)))
    }

    /// Where the button starts that an element is: its component when there is nothing around it, or the element.
    pub fn button(&self, e: &Element) -> Option<usize> {
        let around = self.around(e.start);
        if e.parent.is_none() && self.is_button(around) { Some(around.0) } else { is_clickable(&e.name).then_some(e.start) }
    }

    /// Where the component starts that has nothing around this element.
    pub fn root(&self, e: &Element) -> Option<usize> {
        let (start, name) = self.around(e.start);
        (e.parent.is_none() && name.starts_with(char::is_uppercase)).then_some(start)
    }

    /// The code of an element with its attributes and all that is in it, up to the next element or the end of its component.
    pub fn whole(&self, index: usize) -> &'c str {
        let elements = &self.facts.elements;
        let from = elements[index].start;
        let around = self.around(from).0;
        let end = around + self.body(around).len();
        let inside = self.facts.descendants(index).count();
        &self.text[from..elements.get(index + inside + 1).map_or(end, |e| e.start.min(end)).max(from)]
    }

    /// The same, or the start of it when that is long.
    pub fn code(&self, index: usize) -> &'c str {
        let code = self.whole(index);
        &code[..code.len().min(code.ceil_char_boundary(600))]
    }

    /// The default of something that a component takes, as in `function Pick({ size = "sm" })`. The outer one is empty for a name that
    /// it does not take apart like that.
    fn parameter(&self, component: usize, name: &str) -> Option<Option<&'c str>> {
        let is_taken = |p: &&Prop| {
            let after = self.text[p.start..].trim_start_matches(['"', '\'']).strip_prefix(name).map(str::trim_start);
            after.is_some_and(|rest| rest.starts_with([',', '}', '='])) && self.around(p.start).0 == component
        };
        self.facts.props.iter().filter(|p| !p.variant && p.name == name).find(is_taken).map(|p| p.default.as_deref())
    }

    /// The name of what it exports as the default, or an empty text for something without one. Nobody else can use it by that name.
    fn default(&self) -> Option<&'c str> {
        let name = |rest: &'c str| names(rest).find(|name| !["async", "function", "class"].contains(name)).unwrap_or_default();
        self.text.split("export default ").nth(1).map(name).or_else(|| self.text.contains("as default").then_some(""))
    }

    fn folders(&self) -> Vec<&'c str> {
        let path: &'c Path = &self.facts.path;
        path.parent().into_iter().flat_map(Path::iter).filter_map(|part| part.to_str()).filter(|part| *part != ".").collect()
    }

    /// Where other files find it: `["src", "ui", "badge"]` for `src/ui/badge.tsx`, and also for `src/ui/badge/index.tsx`.
    fn address(&self) -> Vec<&'c str> {
        let own = self.facts.path.file_stem().and_then(|name| name.to_str()).filter(|name| *name != "index");
        self.folders().into_iter().chain(own).collect()
    }

    /// The paths between quotes, as addresses. `"./badge"` says all of it, and `"@/ui/badge"` only some names in it.
    fn asks(&self) -> impl Iterator<Item = (Vec<&'c str>, bool)> {
        let here = self.folders();
        let paths = self.text.split(['"', '\'', '`']).filter(|text| text.contains('/') && text.len() < 200 && !text.contains(char::is_whitespace));
        paths.map(move |path| {
            let path = [".tsx", ".jsx", ".ts", ".js"].iter().find_map(|end| path.strip_suffix(end)).unwrap_or(path);
            let is_near = path.starts_with('.');
            let mut out = if is_near { here.clone() } else { Vec::new() };
            for part in path.split('/').skip(usize::from(!is_near)).filter(|part| !matches!(*part, "" | "." | "index")) {
                if part == ".." { _ = out.pop() } else { out.push(part) }
            }
            (out, is_near)
        })
    }

    /// The names below a folder that a framework reads: `["orders", "page"]` for `app/orders/page.tsx`.
    fn route(&self) -> Option<Vec<&'c str>> {
        let path: &'c Path = &self.facts.path;
        let mut below = path.parent()?.iter().filter_map(|part| part.to_str()).skip_while(|part| !ROUTES.contains(part));
        below.next()?;
        Some(below.chain(path.file_stem()?.to_str()).collect())
    }

    /// Where the components start that an address leads to: what `app/orders/page.tsx` exports as the default, or `component: Orders`
    /// in `createFileRoute`. One that has other pages in it is a layout.
    fn routes(&self) -> Vec<usize> {
        let named: Vec<&str> = if ["createFileRoute(", "createLazyFileRoute("].iter().any(|call| self.text.contains(call)) {
            // `component: () => <div/>` is in `export const Route`.
            self.text.split("component:").skip(1).filter_map(|rest| names(rest).next()).chain(["Route"]).collect()
        } else {
            let has = |folder: &str| self.facts.path.iter().any(|part| part == folder);
            let is_page = |below: &Vec<&str>| {
                below.last() == Some(&"page") || (has("pages") || has("routes")) && !below.iter().any(|part| *part == "components" || part.starts_with('_'))
            };
            self.route().filter(is_page).and_then(|_| self.default()).into_iter().collect()
        };
        let is_one = |(start, name): &&(usize, &str)| !name.is_empty() && named.contains(name) && !self.body(*start).contains("<Outlet");
        self.declared.iter().filter(is_one).map(|(start, _)| *start).collect()
    }

    /// It says which component belongs to which address, as in `<Route path="/" element={<Home />} />`.
    fn is_router(&self) -> bool {
        self.facts.elements.iter().any(|e| e.name == "Route") || ["createBrowserRouter(", "createHashRouter(", "useRoutes("].iter().any(|call| self.text.contains(call))
    }
}

/// These take more than one file.
const GLOBS: [&str; 2] = ["import.meta.glob", "import(`"];

/// Which files nothing uses, such as the components of a template that no page has yet. A framework takes what some folders export as
/// the default, and a file that exports nothing runs by itself.
fn unused(files: &[File]) -> Vec<bool> {
    let is_start = |f: &File| f.address().last().is_some_and(|name| name.eq_ignore_ascii_case("app"));
    let is_free = |f: &File| if f.default().is_some() { f.route().is_some() || is_start(f) } else { f.exported().next().is_none() };
    let free: Vec<bool> = files.iter().map(is_free).collect();
    // Another file can give the default any name, but it has to say where that is.
    let given: Vec<Vec<&str>> = files.iter().map(|f| f.exported().map(|(_, name)| name).filter(|name| f.default() != Some(name)).collect()).collect();
    let mut wanted: HashMap<&str, BTreeSet<usize>> = given.iter().flatten().map(|name| (*name, BTreeSet::new())).collect();
    // By the last name of their address, because few of them have the same.
    let mut asked: HashMap<&str, Vec<(usize, Vec<&str>)>> = HashMap::new();
    for (i, file) in files.iter().enumerate().filter(|(_, f)| f.default().is_some()) {
        let address = file.address();
        asked.entry(address.last().copied().unwrap_or_default()).or_default().push((i, address));
    }
    let mut by_place: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); files.len()];
    for (i, file) in files.iter().enumerate() {
        names(file.text).for_each(|name| _ = wanted.get_mut(name).map(|by| by.insert(i)));
        let has_glob = GLOBS.iter().any(|call| file.text.contains(call));
        for (path, is_whole) in file.asks() {
            let leads = |path: &[&str], address: &[&str]| {
                let mut rest = address.iter();
                if is_whole { address.starts_with(path) } else { path.iter().all(|part| rest.any(|other| other == part)) }
            };
            let folder = path.iter().position(|part| part.contains(['*', '$'])).filter(|_| has_glob);
            let found: Vec<usize> = match folder {
                Some(n) => asked.values().flatten().filter(|(_, address)| leads(&path[..n], address)).map(|(other, _)| *other).collect(),
                None => {
                    let same = path.last().and_then(|last| asked.get(last)).into_iter().flatten();
                    same.filter(|(_, address)| leads(&path, address) && (!is_whole || address.len() == path.len())).map(|(other, _)| *other).collect()
                }
            };
            found.into_iter().for_each(|other| _ = by_place[other].insert(i));
        }
    }
    // What only an unused file has is not used either.
    let mut out = vec![false; files.len()];
    loop {
        let is_used = |i: usize| free[i] || given[i].iter().map(|name| &wanted[name]).chain([&by_place[i]]).flatten().any(|by| *by != i && !out[*by]);
        let next: Vec<bool> = (0..files.len()).map(|i| !is_used(i)).collect();
        if next == out {
            break;
        }
        out = next;
    }
    // When nobody sees anything of the app, it starts in a way that is not known here.
    let shows = |(file, _): &(&File, &bool)| !file.facts.elements.is_empty();
    if files.iter().zip(&out).filter(shows).all(|(_, unused)| *unused) { vec![false; files.len()] } else { out }
}

/// What code and attributes choose, by name: `variant` and `["outline"]` for `variant="outline"`, `large` for the word itself.
pub type Chosen<'c> = Vec<(&'c str, Vec<String>)>;

/// Stands for a choice that nobody can read in the code, such as `variant={isOpen ? "quiet" : "main"}`.
pub const OPEN: &str = "?";

/// One place where a component is used.
pub struct Use<'c> {
    /// The file and the element.
    pub at: (usize, usize),
    pub uses: usize,
    pub is_repeated: bool,
    pub chosen: Chosen<'c>,
}

/// `variant: "outline"` in `buttonVariants({ variant: "outline" })`.
fn given(code: &str) -> Chosen<'_> {
    let pair = |(at, _): (usize, &str)| {
        let value = crate::app::styles::in_quotes(&code[at + 1..])?;
        let name = names(&code[..at]).last().filter(|name| code[..at].trim_end().ends_with(name))?;
        Some((name, words(value)))
    };
    code.match_indices(':').filter_map(pair).collect()
}

/// The code of an app.
pub struct Code<'c> {
    pub files: Vec<File<'c>>,
    pub unused: Vec<bool>,
    /// How often each element is in the code. A file that nothing uses only counts when no other one has it.
    elements: HashMap<&'c str, usize>,
    /// The same for components with a name that several files have, such as `Section`, by where each is declared.
    apart: HashMap<Home, usize>,
    /// Components that an address leads to.
    routes: HashSet<Home>,
    /// Where the names are declared that one file can take from another.
    exported: HashMap<&'c str, Vec<Home>>,
}

impl<'c> Code<'c> {
    pub fn new(code: &'c [(String, Facts)]) -> Self {
        let files: Vec<File> = code.iter().map(File::new).collect();
        let unused = unused(&files);
        let count = |is_unused: bool| {
            let mut elements: HashMap<&str, usize> = HashMap::new();
            let mine = files.iter().zip(&unused).filter(|(_, u)| **u == is_unused);
            mine.flat_map(|(f, _)| &f.facts.elements).for_each(|e| *elements.entry(e.name.as_str()).or_default() += 1);
            elements
        };
        let mut elements = count(true);
        elements.extend(count(false));
        let mut exported: HashMap<&str, Vec<Home>> = HashMap::new();
        for (i, file) in files.iter().enumerate() {
            file.exported().for_each(|(start, name)| exported.entry(name).or_default().push((i, start)));
        }
        let mut declared: HashMap<&str, usize> = HashMap::new();
        files.iter().flat_map(|f| &f.declared).filter(|(_, name)| name.starts_with(char::is_uppercase)).for_each(|(_, name)| *declared.entry(name).or_default() += 1);
        let routes = files.iter().enumerate().flat_map(|(i, file)| file.routes().into_iter().map(move |start| (i, start))).collect();
        let mut out = Self { files, unused, elements, apart: HashMap::new(), routes, exported };
        let mut apart: HashMap<Home, [usize; 2]> = HashMap::new();
        for (i, file) in out.files.iter().enumerate() {
            for home in file.facts.elements.iter().filter(|e| declared.get(e.name.as_str()).is_some_and(|n| *n > 1)).filter_map(|e| out.component(i, e)) {
                apart.entry(home).or_default()[usize::from(out.unused[i])] += 1;
            }
        }
        out.apart = apart.into_iter().map(|(home, [used, unused])| (home, if used > 0 { used } else { unused })).collect();
        out
    }

    /// The component of the app that an element is.
    pub fn component(&self, file: usize, e: &Element) -> Option<Home> {
        self.declared(file, &e.name).filter(|_| e.name.starts_with(char::is_uppercase))
    }

    pub fn is_button(&self, (file, start): Home) -> bool {
        self.files[file].is_button(self.files[file].around(start))
    }

    pub fn is_route(&self, home: Home) -> bool {
        self.routes.contains(&home)
    }

    /// What an element chooses of its component, as far as that has such a choice, and how often. `variant={variant}` and `{...props}`
    /// pass on what the component around it gets, so that is asked where that one is used.
    fn choices(&self, e: &'c Element, of: Home, around: Home, outer: &[(usize, usize, &'c Element)]) -> Vec<(Chosen<'c>, usize)> {
        let props = &self.files[of.0].facts.props;
        let decides = |name: &str| KIND.contains(&name) || props.iter().any(|p| p.name == name && (p.variant || p.default.is_some() || p.values.is_some()));
        let open = || vec![OPEN.to_string()];
        let parameter = |name: &str| self.files[around.0].parameter(around.1, name);
        let choose = |outer: Option<&'c Element>| -> Chosen<'c> {
            let own = e.attrs.iter().filter_map(|a| {
                let words = match &a.value {
                    AttrValue::True => words(&a.name),
                    _ if !decides(&a.name) => return None,
                    AttrValue::Text(value) => words(value),
                    AttrValue::Number(_) => return None,
                    AttrValue::Code(code) => match (parameter(code.trim()), outer.and_then(|outer| outer.attr(code.trim()))) {
                        (None, _) => open(),
                        (_, Some(given)) => match &given.value {
                            AttrValue::Text(value) => words(value),
                            AttrValue::True => words(code),
                            _ => open(),
                        },
                        // Without a word about it anywhere, the component decides.
                        (Some(default), None) => words(default?),
                    },
                };
                Some((a.name.as_str(), words))
            });
            let passed = outer.filter(|_| e.spread).into_iter().flat_map(|outer| &outer.attrs).filter_map(|a| match &a.value {
                _ if e.attr(&a.name).is_some() || parameter(&a.name).is_some() => None,
                AttrValue::True => Some((a.name.as_str(), words(&a.name))),
                AttrValue::Text(value) if decides(&a.name) => Some((a.name.as_str(), words(value))),
                AttrValue::Code(_) if decides(&a.name) => Some((a.name.as_str(), open())),
                _ => None,
            });
            own.chain(passed).collect()
        };
        let is_passed = e.spread || e.attrs.iter().any(|a| matches!(a.value, AttrValue::Code(_)) && decides(&a.name));
        if !is_passed || outer.is_empty() {
            return vec![(choose(None), self.uses(around.0, self.files[around.0].around(around.1).1))];
        }
        let mut out: Vec<(Chosen, usize)> = Vec::new();
        for (.., outer) in outer {
            let chosen = choose(Some(outer));
            match out.iter_mut().find(|(other, _)| *other == chosen) {
                Some((_, n)) => *n += 1,
                None => out.push((chosen, 1)),
            }
        }
        out
    }

    /// Where each component is used, with what every use of it chooses.
    pub fn instances(&self) -> HashMap<Home, Vec<Use<'c>>> {
        let mut elements: HashMap<Home, Vec<(usize, usize, &Element)>> = HashMap::new();
        for (i, file) in self.files.iter().enumerate() {
            for (index, e) in file.facts.elements.iter().enumerate() {
                if let Some(of) = self.component(i, e).filter(|of| *of != (i, file.around(e.start).0)) {
                    elements.entry(of).or_default().push((i, index, e));
                }
            }
        }
        for uses in elements.values_mut().filter(|uses| uses.iter().any(|(file, ..)| !self.unused[*file])) {
            uses.retain(|(file, ..)| !self.unused[*file]);
        }
        let all = |of: Home, list: &[(usize, usize, &'c Element)]| -> Vec<Use<'c>> {
            list.iter().flat_map(|(i, index, e)| {
                let around = (*i, self.files[*i].around(e.start).0);
                let is_repeated = self.files[*i].is_repeated(e.start);
                let choices = self.choices(e, of, around, elements.get(&around).map_or(&[][..], Vec::as_slice));
                choices.into_iter().map(move |(chosen, uses)| Use { at: (*i, *index), uses, is_repeated, chosen })
            }).collect()
        };
        elements.iter().map(|(of, list)| (*of, all(*of, list))).collect()
    }

    /// The pages that show a component, by their file, with how often. `SettingsPage` is one itself, and so is what an address leads
    /// to and what nothing else has in it.
    pub fn pages(&self, home: Home, instances: &HashMap<Home, Vec<Use>>) -> BTreeMap<usize, usize> {
        let (mut out, mut seen, mut next) = (BTreeMap::new(), HashSet::from([home]), vec![home]);
        while let Some((file, start)) = next.pop() {
            let is_page = words(self.files[file].around(start).1).last().is_some_and(|word| word == "page");
            let uses = instances.get(&(file, start)).filter(|uses| !is_page && !uses.is_empty());
            for (i, e) in uses.into_iter().flatten().map(|one| one.at) {
                let around = (i, self.files[i].around(self.files[i].facts.elements[e].start).0);
                if self.files[i].is_router() {
                    *out.entry(file).or_default() += 1;
                } else if !instances.contains_key(&around) {
                    *out.entry(i).or_default() += 1;
                } else if seen.insert(around) {
                    next.push(around);
                }
            }
            if uses.is_none() {
                *out.entry(file).or_default() += 1;
            }
        }
        out
    }

    /// An address decides what is in this element, as in `<main><Outlet /></main>`, or in `<Shell><Outlet /></Shell>` for one in `Shell`.
    pub fn holds_pages(&self, file: usize, index: usize, instances: &HashMap<Home, Vec<Use>>) -> bool {
        let holds = |file: usize, index: usize| ["<Outlet", "<Routes"].iter().any(|page| self.files[file].whole(index).contains(page));
        let (start, name) = self.files[file].around(self.files[file].facts.elements[index].start);
        // Next.js gives the pages to what has the name of a layout, and nothing in the code uses that.
        let is_given = || instances.get(&(file, start)).map_or_else(|| has(name, &["layout"]), |uses| uses.iter().any(|one| holds(one.at.0, one.at.1)));
        holds(file, index) || self.files[file].whole(index).contains("children}") && is_given()
    }

    /// How often something that a file declares is used. `buttonVariants` is no element, but `Button` beside it is. A component that
    /// is no element anywhere is only in another one when that names it.
    pub fn uses(&self, file: usize, name: &str) -> usize {
        // `const a = …` is no link.
        let is_component = name.starts_with(char::is_uppercase);
        let (own, at, file) = (words(name), file, &self.files[file]);
        let count = |name: &str| {
            let mine = file.declared.iter().find(|(_, other)| *other == name).and_then(|(start, _)| self.apart.get(&(at, *start)));
            mine.or_else(|| self.elements.get(name)).copied().filter(|_| name.starts_with(char::is_uppercase))
        };
        let is_near = |other: &str| match is_component {
            true => file.named_by.get(name).is_some_and(|by| by.contains(other)),
            false => words(other).iter().any(|word| own.contains(word)),
        };
        let family = || file.declared.iter().map(|(_, other)| *other).filter(|other| is_near(other));
        count(name).or_else(|| family().filter_map(count).max()).unwrap_or(1)
    }

    /// The elements with a list that the component around them declares, as in `const surface = "…"`.
    pub fn local(&self, (file, start): Home, name: &str) -> Vec<(usize, usize)> {
        let (elements, end) = (&self.files[file].facts.elements, start + self.files[file].body(start).len());
        let mine = elements.partition_point(|e| e.start < start)..elements.partition_point(|e| e.start < end);
        let has = |e: &Element| matches!(e.attr("className").map(|a| &a.value), Some(AttrValue::Code(code)) if names(code).any(|n| n == name));
        mine.filter(|index| has(&elements[*index])).map(|index| (file, index)).collect()
    }

    /// The elements that have a list from somewhere else, as in `<Card className={surface}>`, by where that is declared.
    pub fn named_on(&self) -> HashMap<Home, Vec<(usize, usize)>> {
        let mut out: HashMap<Home, Vec<(usize, usize)>> = HashMap::new();
        for (i, file) in self.files.iter().enumerate() {
            for (index, e) in file.facts.elements.iter().enumerate() {
                if let Some(AttrValue::Code(own)) = e.attr("className").map(|a| &a.value) {
                    let places: BTreeSet<Home> = names(own).filter_map(|name| self.declared(i, name)).collect();
                    places.into_iter().for_each(|place| out.entry(place).or_default().push((i, index)));
                }
            }
        }
        out
    }

    /// Where a name in a file is declared: there, or in the one other file that can give it.
    fn declared(&self, file: usize, name: &str) -> Option<Home> {
        let File { declared, imported, .. } = &self.files[file];
        let own = declared.iter().find(|(_, n)| *n == name).map(|(start, _)| (file, *start));
        own.or_else(|| match self.exported.get(name)?.as_slice() {
            [one] if imported.contains(name) => Some(*one),
            _ => None,
        })
    }

    /// Lists that elements of one kind have from somewhere else, as in `<input className={control}>`.
    pub fn lists_on(&self, is_one: impl Fn(&Element) -> bool) -> BTreeSet<Home> {
        let mut out = BTreeSet::new();
        for (i, file) in self.files.iter().enumerate() {
            for e in file.facts.elements.iter().filter(|e| is_one(e)) {
                if let Some(AttrValue::Code(own)) = e.attr("className").map(|a| &a.value) {
                    out.extend(names(own).filter_map(|name| self.declared(i, name)));
                }
            }
        }
        out
    }

    /// The buttons and components that name something in their classes, by what they name. So `const sizes = { sm: "h-9" }` belongs
    /// to the button with `sizes[size]` in it, wherever it is declared.
    pub fn owners(&self) -> HashMap<Home, Vec<Owner<'c>>> {
        let mut out: HashMap<Home, Vec<Owner>> = HashMap::new();
        for (i, file) in self.files.iter().enumerate() {
            let mut found: BTreeMap<usize, (bool, Vec<&str>)> = BTreeMap::new();
            for e in &file.facts.elements {
                let button = file.button(e);
                let Some(start) = button.or_else(|| file.root(e)) else { continue };
                // A component can also put its classes together before it comes to the element.
                let before = if start < e.start { &file.text[start..e.start] } else { "" };
                let (is_button, code) = found.entry(start).or_insert_with(|| (false, vec![before]));
                *is_button |= button.is_some();
                if let Some(AttrValue::Code(own)) = e.attr("className").map(|a| &a.value) {
                    code.push(own);
                }
            }
            // `styled("button", `${base} bg-plum`)` makes a component without an element.
            for (start, name) in &file.declared {
                let has_none = || !file.facts.elements.iter().any(|e| file.around(e.start).0 == *start);
                if name.starts_with(char::is_uppercase) && has(name, &BUTTON) && has_none() {
                    found.insert(*start, (true, vec![file.body(*start)]));
                }
            }
            for (start, (is_button, code)) in found {
                let owner = Owner { home: (i, start), uses: self.uses(i, file.around(start).1), is_button, chosen: code[1..].iter().flat_map(|code| given(code)).collect() };
                let mut seen = BTreeSet::from([owner.home]);
                let mut next: Vec<(usize, &str)> = code.into_iter().flat_map(used).map(|name| (i, name)).collect();
                while let Some((at, name)) = next.pop() {
                    let Some(place) = self.declared(at, name).filter(|p| seen.insert(*p)) else { continue };
                    out.entry(place).or_default().push(owner.clone());
                    next.extend(used(self.files[place.0].body(place.1)).map(|n| (place.0, n)));
                }
            }
        }
        out
    }
}

/// A button or a component that has a list from somewhere else.
#[derive(Clone)]
pub struct Owner<'c> {
    pub home: Home,
    pub uses: usize,
    pub is_button: bool,
    pub chosen: Chosen<'c>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_with_one_name_in_several_files_count_apart() {
        let row = |n: usize| format!("const Row = () => <p/>;\nexport default () => <>{}</>;", "<Row/>".repeat(n));
        let code: Vec<(String, Facts)> = [row(2), row(5), "export default () => <Card/>;".into()].map(|text| {
            let facts = trueline_check::source::read(std::path::Path::new("a.tsx"), &text);
            (text, facts)
        }).into();
        let code = Code::new(&code);
        assert_eq!((code.uses(0, "Row"), code.uses(1, "Row"), code.uses(2, "Card")), (2, 5, 1));
    }

    /// `typeof Button` only borrows the properties of a button, and says nothing about its colour.
    #[test]
    fn a_type_uses_no_component() {
        let of = |props: &str| {
            let button = "export const buttonVariants = cva(\"h-9 bg-moss\");\nexport const Button = ({ size }) => <button className={buttonVariants({ size })}/>;";
            let cancel = format!("import {{ Button, buttonVariants }} from \"./button\";\nconst Cancel = ({{ size }}: {props}) => <Close className=\"border\" size={{size}}/>;\nexport default () => <><Cancel/><Cancel/></>;");
            let code: Vec<(String, Facts)> = [button.to_string(), cancel].map(|text| {
                let facts = trueline_check::source::read(Path::new("a.tsx"), &text);
                (text, facts)
            }).into();
            let code = Code::new(&code);
            let start = code.files[0].declared.iter().find(|(_, name)| *name == "buttonVariants").unwrap().0;
            code.owners()[&(0, start)].len()
        };
        assert_eq!((of("Props"), of("Pick<ComponentProps<typeof Button>, \"size\">"), of("Props<typeof buttonVariants>")), (1, 1, 1));
        assert_eq!(of("Props<Button>"), 2, "a name without that word counts");
    }

    #[test]
    fn what_a_file_declares() {
        let names = |text: &str| declared(text).into_iter().map(|(_, name)| name.to_string()).collect::<Vec<_>>();
        assert_eq!(names("import a from \"a\";\nconst One = 1;\nexport class Two extends Base {\n  const = 3;\n}\nexport default async function Four() {}\n"), ["One", "Two", "Four"]);
        for text in ["export default class extends Base {}", "export default function () {}", "export default () => 1;"] {
            assert_eq!(names(text), [""], "{text}");
        }
        assert_eq!(constant("import x;\nconst card: string = cn(\""), None, "only what follows directly");
        for (before, want) in [("const card = ", Some("card")), ("const card: string = cn(", Some("card")), ("const a = 1; b = ", None), ("let card = ", None), ("=", None), ("", None)] {
            assert_eq!(constant(before), want, "{before}");
        }
        assert_eq!(constant(&format!("{}const card = ", "é".repeat(300))), Some("card"));
    }

    #[test]
    fn a_file_with_a_default_is_used_when_another_one_asks_for_it() {
        let unused = |files: &[(&str, &str)]| {
            let code: Vec<(String, Facts)> = files.iter().map(|(name, text)| (text.to_string(), trueline_check::source::read(Path::new(name), text))).collect();
            let unused = Code::new(&code).unused;
            files.iter().zip(unused).filter(|(_, unused)| *unused).map(|((name, _), _)| name.to_string()).collect::<Vec<_>>()
        };
        let one = "export default function Shell() { return <main/>; }";
        let start = |path: &str| format!("import Frame from \"{path}\";\nrender(<Frame/>);");
        for (file, path) in [
            ("src/v2/shell.tsx", "./v2/shell"), ("src/v2/shell/index.tsx", "@/v2/shell"), ("src/v2/shell.tsx", "~/v2/shell.tsx"), ("../ui/src/v2/shell.tsx", "@acme/ui/v2/shell"),
        ] {
            assert_eq!(unused(&[("src/main.tsx", &start(path)), (file, one), ("src/v1/shell.tsx", one)]), ["src/v1/shell.tsx"], "{path}");
        }
        assert_eq!(unused(&[("src/main.tsx", "const Page = lazy(() => import('./v1/shell')); render(<Page/>);"), ("src/v1/shell.tsx", one)]), Vec::<String>::new());
        for views in ["import.meta.glob('./views/**/*.tsx')", "import.meta.glob(['/src/views/*.tsx'])", "(name) => import(`./views/${name}.tsx`)"] {
            let files = [("src/main.tsx", &*format!("const views = {views};\nrender(<App/>);")), ("src/views/shell.tsx", one), ("src/other/shell.tsx", one)];
            assert_eq!(unused(&files), ["src/other/shell.tsx"], "{views}");
        }
        assert_eq!(unused(&[("src/start.ts", "start('src/**/*.tsx');"), ("src/shell.tsx", one)]), Vec::<String>::new(), "nobody knows how this one starts");
        // A framework finds these itself, and what only an unused file asks for is not used either.
        assert_eq!(unused(&[("app/shell.tsx", one), ("src/pages/shell.tsx", one), ("App.tsx", one), ("src/old.tsx", &format!("import A from './a';\n{one}")), ("src/a.tsx", one)]), ["src/old.tsx", "src/a.tsx"]);
    }

    #[test]
    fn a_list_of_classes_with_a_name() {
        for (before, name) in [
            ("const surface = ", Some("surface")), ("export const surface =\n  ", Some("surface")), ("  const surface = cn(", Some("surface")), ("const surface: string = ", Some("surface")),
            ("const kinds = { primary: ", None), ("return cn(", None), ("const a = b;\ncn(", None), ("className=", None),
        ] {
            assert_eq!(constant(before), name, "{before}");
        }
    }

    #[test]
    fn what_chooses_a_list_of_classes() {
        for (before, after, words, is_condition) in [
            ("cn(\"flex\", variant === \"primary\" && ", "\")", "variant primary", true), ("{ sm: \"h-8\", \"icon-sm\": ", "\" }", "icon sm", false),
            ("cn(isOpen ? ", "\" : \"b\")", "is open", true), ("cn(isOpen ? \"a\" : ", "\")", "", false), ("cn(isOpen ? css.a : ", "\")", "", false),
            ("cn(a ? \"x\" : isOpen ? ", "\" : \"b\")", "is open", true), ("const base = ", "\";", "", false), ("const lookOfButton = ", "\";", "of", false),
            ("cx(\"flex\", { ", "\": isOpen, \"b\": true })", "is open", true), ("cx({ \"a\": x, ", "\": kind === \"primary\" })", "kind primary", true),
            // Not open is how it usually looks.
            ("cn(!isOpen && ", "\")", "", false), ("cn(size === \"lg\" && !isOpen && ", "\")", "size lg", true), ("cx({ ", "\": kind !== \"quiet\" })", "", false),
            ("cn((isOpen || isNew) && ", "\")", "is open is new", true), ("cn(items.has(id) && ", "\")", "id", true),
            ("cn(size === option ? ", "\" : \"b\")", "option", true),
        ] {
            assert_eq!(choice(before, after), (words.split_whitespace().map(str::to_string).collect(), is_condition), "{before}…{after}");
        }
    }
}
