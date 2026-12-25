//! What `init` says when it is done: what moved, what stayed, and what to look at.

use super::advice::{old_comments, other_rules};
use super::draft::{Draft, Now, class, renamed};
use super::focus::{ring, winners};
use super::{InitArgs, few, stay};
use crate::adopt::{BREAKPOINT, joined};
use crate::app::styles;
use crate::app::taken::Places;
use crate::app::{Allow, App, relative, slashes};
use crate::count;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use trueline_recipe::Recipe;

/// Takes one line of the report.
pub(super) type Say<'s> = dyn FnMut(String) -> Result<(), String> + 's;

/// Everything that the report about the design is made from.
pub(super) struct Story<'a> {
    pub(super) args: &'a InitArgs,
    pub(super) now: &'a Now<'a>,
    pub(super) draft: &'a Draft,
    pub(super) recipe: &'a Recipe,
    /// Stylesheets that something else loads too, and what that is.
    pub(super) elsewhere: &'a BTreeMap<PathBuf, PathBuf>,
    /// Why a variable stays in the stylesheet, by name.
    pub(super) why: &'a BTreeMap<String, String>,
    /// Names of tokens that the code uses for something else already.
    pub(super) in_use: BTreeMap<String, Places>,
    /// Names that a config or its plugins decide.
    pub(super) of_config: &'a BTreeSet<String>,
    pub(super) is_installed: bool,
}

/// Which variables are tokens now, and which are not.
pub(super) fn say_design(story: Story, say: &mut Say) -> Result<(), String> {
    let Story { args, now, draft, recipe, elsewhere, why, in_use, of_config, is_installed } = story;
    let Now { app, entry, look, three, .. } = *now;
    let inside = |p: &Path| slashes(p.strip_prefix(&app.root).unwrap_or(p));
    if let Some(adopted) = &draft.adopted {
        let modes = look.mode_names();
        let modes = if modes.len() > 1 { format!(", in {}", joined(&modes)) } else { String::new() };
        let from_config = draft.config.as_ref().map_or(0, |c| c.moved);
        let variables = adopted.moved.iter().filter(|name| three.as_ref().is_none_or(|t| t.is_in_a_stylesheet(name))).count();
        let file = three.as_ref().map_or("", |t| &t.file);
        let parts = [(variables, "variable", "your stylesheet"), (from_config, "name", file)];
        let parts: Vec<String> = parts.iter().filter(|(n, ..)| *n > 0).map(|(n, one, from)| format!("{} from {from}", count(*n, one))).collect();
        if !parts.is_empty() {
            let [moved, is] = if args.dry_run { ["would move", "would be"] } else { ["moved", "is"] };
            say(format!("{} {moved} to design/tokens. Every value {is} the same as before{modes}.", parts.join(" and ")))?;
        } else if adopted.shared.is_empty() {
            let why = if adopted.left.is_empty() { "Your stylesheet has no variables of its own" } else { "No variable of your stylesheet could move" };
            say(format!("{why}, so the tokens have Tailwind's corners, fonts and letter spacing. Nothing looks different."))?;
        }
        for s in &adopted.shared {
            let (are, they, stay) = if s.moved == 1 { ("is a token", "It", "stays") } else { ("are tokens", "They", "stay") };
            let all = if s.left.is_empty() { count(s.moved, "variable") } else { format!("{} of the {} variables", s.moved, s.moved + s.left.len()) };
            let file = relative(&app.root, &s.path).trim_start_matches("./").to_string();
            say(match elsewhere.get(&s.path).map(|by| relative(&app.root, by).trim_start_matches("./").to_string()) {
                Some(by) => format!("{all} from {file} {are} now, with the same value{modes}. {they} also {stay} in that file, because {by} loads it without \
{main}. When it loads {main} instead, it follows the tokens too.", main = inside(entry)),
                None => format!("{all} from {file} {are} here too, with the same value{modes}. A change in that file no longer reaches this app, so make it in design/tokens as well."),
            })?;
            if !s.left.is_empty() {
                let come = if s.left.len() == 1 { "comes" } else { "come" };
                say(format!("  Only {} still {come} from there, because tokens cannot say exactly the same.", few(&s.left, 8)))?;
            }
        }
        for (why, names) in draft.config.iter().flat_map(|c| &c.left) {
            say(format!("{} in {file}: {}. {why}.", stay(names.len(), "name"), few(names, 8)))?;
        }
        if !adopted.left.is_empty() {
            say(format!("{} in your stylesheet: {}. Tokens cannot say exactly the same.", stay(adopted.left.len(), "variable"), few(&adopted.left, 8)))?;
            // Someone who tries it first may want to know more.
            for reason in adopted.left.iter().filter_map(|n| why.get(n)).filter(|_| args.dry_run) {
                say(format!("  {reason}"))?;
            }
        }
        let parts: Vec<String> = draft.settings.targets.iter().flat_map(|t| t.parts.keys()).map(|part| format!("`{part}`")).collect();
        if !parts.is_empty() {
            let (gives, stays, s) = if parts.len() == 1 { ("gives a part of a page colours or sizes of its", "Its rule stays", "") } else { ("give parts of a page colours or sizes of their", "Their rules stay", "s") };
            say(format!("{} in your stylesheet {gives} own. {stays} there, and new components follow the selector{s} listed in design/trueline.json.", few(&parts, 5)))?;
        }
        let mut purposes = adopted.purposes.clone();
        if args.recipe.is_none() && recipe.pill {
            purposes.insert(0, "buttons are fully round".into());
        }
        if !purposes.is_empty() {
            say(format!("New components follow what your code does. Correct it in design/tokens/semantic.json where it is wrong:\n  {}", purposes.join("\n  ")))?;
        }
        for (variable, class) in look.fonts_on_body() {
            say(format!("New titles do not get {variable} yet: `{class}` is on `<body>`, and the tokens are on `<html>`. Put it on `<html>`."))?;
        }
        let as_words = |of: &BTreeMap<String, Places>| -> Vec<String> {
            of.values().flatten().map(|(word, places)| format!("`{word}` ({})", few(places, 2))).collect::<BTreeSet<_>>().into_iter().collect()
        };
        let (sizes, in_use): (BTreeMap<_, _>, BTreeMap<_, _>) = in_use.into_iter().partition(|(name, _)| name.starts_with(BREAKPOINT));
        let words = as_words(&sizes);
        if !words.is_empty() {
            let names: Vec<&str> = sizes.keys().map(|n| &n[BREAKPOINT.len()..]).collect();
            let (s, them) = if names.len() == 1 { ("", "it") } else { ("s", "them") };
            say(format!("Your theme has no breakpoint{s} {}. With {them}, {} would look different, so there is no token for {them}.", joined(&names), few(&words, 3)))?;
        }
        if let Some((name, word)) = in_use.iter().find_map(|(name, words)| Some((name, words.keys().next()?))) {
            let words = as_words(&in_use);
            say(format!("Your code uses names that your theme does not set: {}. They do what they did before. The tokens with such a name have `ui-` in front of it, as in `{}`.",
                few(&words, 5), renamed(word, name)))?;
        }
        let classes: Vec<(String, &String)> = of_config.iter().filter_map(|name| Some((class(name)?, name))).collect();
        if let Some((one, name)) = classes.first() {
            let all: Vec<String> = classes.iter().map(|(class, _)| format!("`{class}`")).collect();
            say(format!("Some classes are for {file} and its plugins to decide: {}. The tokens with such a name have `ui-` in front of it, as in `{}`.",
                few(&all, 3), renamed(one, name)))?;
        }
        if !is_installed && !look.sets("--font-sans") {
            say("Tailwind is not installed here, and its default font depends on the version. The one of 4.3 was used. \
If the app has an older version, install the packages first and run init on a clean copy.".into())?;
        }
        if let Some(code) = args.recipe.as_ref().filter(|_| look.has_colors()) {
            say(format!("The app has colours of its own, so it kept them. `trueline restyle {code}` replaces them with that design."))?;
        }
    } else {
        let around = if recipe.brand == Recipe::default().brand || args.recipe.is_some() { "" } else { ", made around the colour of your buttons" };
        say(format!("The app had no theme of its own, so it starts with a complete one in design/tokens{around}. \
Every page gets its background, text colour and font."))?;
    }
    Ok(())
}

/// Rules, comments and settings of the app that a person has to look at.
pub(super) fn say_advice(now: &Now, draft: &Draft, is_dry: bool, say: &mut Say) -> Result<(), String> {
    let Now { app, entry, look, three, .. } = *now;
    let inside = |p: &Path| slashes(p.strip_prefix(&app.root).unwrap_or(p));
    if let Some((size, pixels)) = styles::rem(&look.sheets) {
        let way = if pixels < 16.0 { "smaller" } else { "larger" };
        // The heights of its own buttons are right on such a page.
        let heights = if draft.adopted.is_some() && look.has_heights() { "" } else { "`size.control` and " };
        say(format!("`html` has a font size of {size}, so 1rem is {pixels}px here. New components have their sizes in rem, and come out {way} than usual. \
Correct {heights}the text styles in design/tokens/semantic.json before you add any."))?;
    }
    let rules = other_rules(app, entry, draft.adopted.as_ref());
    if !rules.is_empty() {
        say(format!("Your own instructions also say something about colours or components: {}. See if they still fit.", few(&rules, 5)))?;
    }
    // With Tailwind 3 the variables are still in the stylesheet.
    let comments = draft.adopted.as_ref().filter(|a| three.is_none() && !(a.moved.is_empty() && a.shared.is_empty())).map(|a| old_comments(app, entry, &look.sheets, draft, a, is_dry)).unwrap_or_default();
    if !comments.is_empty() {
        say(format!("The theme is in design/tokens now, and some of your comments say that it is somewhere else: {}. See if they still fit.", few(&comments, 5)))?;
    }
    if let Some(place) = ring(app, look, draft, is_dry).filter(|_| three.is_none()) {
        say(format!("Your rule for the focus ({place}) draws a ring with `box-shadow`. New components have an `outline` for that, so they show both. \
To keep only yours, set `outline: 2px solid transparent` for `:focus-visible`, outside `@layer`."))?;
    }
    let winners = if three.is_none() { winners(app, look, draft, is_dry) } else { Vec::new() };
    if !winners.is_empty() {
        let (rules, they, them) = if winners.len() == 1 { ("A rule of yours stands", "it sets", "it") } else { ("Some rules of yours stand", "they set", "them") };
        say(format!("{rules} outside `@layer`, so new components cannot change what {they}: {}. Put {them} in `@layer base`, and look at your own pages after that.", few(&winners, 5)))?;
    }

    let before = look.sheets.iter().find(|s| s.path == entry).map_or("", |s| s.css.as_str());
    let after = draft.sheets.get(entry).map_or(before, String::as_str);
    match app.allows(entry, before, after, "design/trueline.css").filter(|_| three.is_none()) {
        Some(Allow::Without(name, list)) => {
            say(format!("Your settings for Biome leave out {}, and design/trueline.css has the same syntax of Tailwind. Leave that out too, with `{name}` in `{list}`.", inside(entry)))?;
        }
        Some(Allow::Syntax { in_both }) => {
            let (which, has) = if in_both { (format!("design/trueline.css and {}", inside(entry)), "have") } else { ("design/trueline.css".into(), "has") };
            say(format!("Biome stops at the syntax of Tailwind that {which} {has} now. Set `css.parser.tailwindDirectives` to `true` in its settings."))?;
        }
        None => {}
    }
    Ok(())
}

/// What to do now, one command on each line.
pub(super) fn next_steps(app: &App, new: &[String], is_three: bool) {
    println!("\nNext");
    let me = crate::me();
    let mut lines = Vec::new();
    lines.extend(app.install_trueline().map(|command| (command, "gives everyone who works here the same version. The guides need it too".into())));
    let written: Vec<&str> = new.iter().map(String::as_str).collect();
    lines.extend(app.format(&written).map(|format| {
        let place = format.folder.as_ref().map(|f| format!("in {f}, ")).unwrap_or_default();
        let how = if format.is_complete() { "" } else { "on the new files, " };
        let more = if format.names.is_none() { ". It formats the rest of your code too" } else { "" };
        let them = if format.is_file { "that file" } else { "the new files" };
        (format.command, format!("{place}{how}gives {them} the layout of your code{more}"))
    }));
    // The components need Tailwind 4.
    if !is_three {
        let (folder, _) = app.folders();
        let is_free = |name: &&str| crate::commands::add::component(&app.root, &folder, name).is_none();
        let some: Vec<&str> = ["button", "field", "input", "select", "table", "tabs", "combobox", "number-field", "empty-state"].into_iter().filter(is_free).take(3).collect();
        let what = if some.is_empty() { "--list".into() } else { some.join(" ") };
        lines.push((format!("{me} add {what}"), if some.is_empty() { "shows the components to copy".into() } else { format!("copies components. `{me} add --list` shows them all") }));
    }
    lines.extend([
        (format!("{me} check"), format!("finds what does not follow the design{}", if app.has_shadcn() { ", also in what `shadcn add` brings" } else { "" })),
        ("design/tokens/semantic.json".into(), format!("is where you change a colour or a size. Run `{me} sync` after it")),
    ]);
    // A long command only pushes its own words away.
    let width = lines.iter().map(|(what, _)| what.len()).filter(|n| *n <= 48).max().unwrap_or_default();
    for (what, why) in lines {
        println!("  {what:width$}  {why}");
    }
}
