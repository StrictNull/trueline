//! What the descriptions of the tokens say about this app.

use super::look::forwards;
use super::plan::{Plan, THINGS};
use super::text_styles::{LEVELS, UNDER};
use super::themes::resolve;
use super::{DARK, LABEL_STYLE, LARGE_STYLE, READING_STYLE, SECTION, SMALL_STYLE, joined};
use crate::app::styles;
use crate::design::project::{RESOLVER, resolver};
use crate::design::values::{length, length_on, normal, number, show};
use crate::look::purpose::{
    self, BODY, CARD, CONTROL, FIELD_EDGE, GUTTER, HEADING, HEIGHT, HOVER, MAIN, OVERLAY, PAGE, POPUP, ROOM, SHADOW, SIDE, TEXT, Title,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trueline_recipe::Recipe;
use trueline_tokens::Color;
use trueline_tokens::contrast::ratio_on;
use trueline_tokens::dtcg::Tokens;
use trueline_tokens::resolver::Input;

impl<'l> Plan<'l> {
    /// What new components take from the code, for the person who has to judge it.
    pub(super) fn words(&self, files: &BTreeMap<String, Value>, default: &Input) -> Result<Vec<String>, String> {
        let usual = Recipe::default().files();
        let usual = resolver(&usual)?;
        let (usual, now) = (resolve(&usual, &usual.inputs()[0])?, resolve(&resolver(files)?, default)?);
        let shows = |t: &Tokens, path: &str| t.color(path).map(|c| c.hex()).or_else(|| Some(t.tokens.get(path)?.value.to_string()));
        let (first, found) = (self.purposes(0), &self.look.purposes);
        // What the usual design of Trueline has too needs no words.
        let differs = first.iter().filter(|(path, _)| shows(&usual, path) != shows(&now, path) && !(*path == MAIN && found[0].rival.is_some()));
        let mut out: Vec<String> = differs.filter_map(|(path, _)| {
            let said = found[0].said.get(path)?;
            // The app does not follow this token, so one change is not enough.
            let twice = || self.written_out(path).and_then(|_| Some(format!("{}, and it is still written out there, so change it in both places)", said.strip_suffix(')')?)));
            Some(twice().unwrap_or_else(|| said.clone()))
        }).collect();
        if let Some([(main, n), (other, more)]) = &found[0].rival {
            out.push(format!("the main button is {main} (on {n} of yours), but {more} of yours are {other}"));
        }
        out.extend(self.twins.iter().map(|(name, other)| {
            let what = if self.tokens.get(name).is_some_and(|path| path == MAIN) { "main button" } else { "text" };
            format!("your {what} has {other}, so the token of {name} points at that one now")
        }));
        if let Some(theme) = &self.look.always {
            out.insert(0, format!("the app always shows its {theme} theme, so nobody sees the values of {}", self.look.modes[0].name));
        }
        // Trueline's own go the other way where the text would get too faint on a paler button.
        if let ([Some(page), Some(rest), Some(hover)], true) = ([PAGE, MAIN, HOVER].map(|path| now.color(path)), found[0].fades) {
            let [far, near] = [&hover, &rest].map(|c| (c.oklch()[0] - page.oklch()[0]).abs());
            let way = if hover.oklch()[0] < rest.oklch()[0] { "darker" } else { "lighter" };
            out.extend((far > near).then(|| format!("your main button gets paler under the pointer, and new ones {way}, so that their text stays readable")));
        }
        let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
        let px = |rem: f64| (rem * unit * 10.0).round() / 10.0;
        if let Some((name, rem)) = found[0].common {
            out.push(format!("most of your buttons are {}px, {}", px(rem), if name == "sm" { "the small size" } else { "the large size" }));
        }
        let [height, corner, dialog, menu, room] = self.shapes(&now).map(|shape| shape.map(|(_, words)| words));
        let new_corner = || format!("have a corner of {}px", px(length_on(&show(&now.tokens[POPUP].value), unit).map_or(0.0, |l| l.rem())));
        let fields: Vec<String> = [height, corner].into_iter().flatten().collect();
        if !fields.is_empty() {
            out.push(format!("fields are {}, but new ones are like buttons", joined(&fields)));
        }
        out.extend(match (dialog, menu) {
            (Some(dialog), Some(menu)) => Some(format!("dialogs are {dialog}, and menus {menu}, but new ones {}", new_corner().replacen("have", "share", 1))),
            (Some(dialog), None) => Some(format!("dialogs are {dialog}, but new ones {}", if found[0].menu.is_some() { "are like menus".into() } else { new_corner() })),
            (None, Some(menu)) => Some(format!("menus are {menu}, but new ones {}", if found[0].dialog.is_some() { "are like dialogs".into() } else { new_corner() })),
            (None, None) => None,
        });
        out.extend(room.map(|room| format!("dialogs have {room} of space inside, but new ones are like cards")));
        out.extend(found[0].capitals.as_ref().map(|em| {
            let wide = if matches!(em.as_str(), "" | "0em") { String::new() } else { format!(" with {em} between the letters") };
            format!("your buttons are in capitals{wide}, and new ones are not")
        }));
        let size = |t: &Tokens, style: &str| t.tokens.get(&format!("type.{style}")).map(|t| show(&t.value["fontSize"]));
        if let Some((style, rem)) = self.text().filter(|(style, _)| size(&now, style) != size(&usual, style)) {
            let why = found[0].text.filter(|own| *own < rem).map_or("as on the page".into(), |own| format!("the page has {}px, and that is hard to read", px(own)));
            out.push(format!("{} is {}px ({why})", if style == UNDER { "text in components" } else { "normal text" }, px(rem)));
        }
        out.extend(found[0].text_weight.map(|weight| format!("normal text has a weight of {weight} (as on the page)")));
        out.extend(self.words_of_titles(&usual, &now));
        let [page, part] = found[0].letters.each_ref().map(Option::as_deref);
        let shaped = if page == part { vec![("titles", page)] } else { vec![("titles of pages", page), ("titles of parts of a page", part)] };
        out.extend(shaped.into_iter().filter_map(|(what, class)| Some(format!("{what} have {}, which also sets the shape of the letters, and new ones do not", class?))));
        out.extend(self.other(0, &now, TEXT).map(|name| format!("titles are {name}, but new ones have the colour of the text")));
        // What people have to choose themselves, or leave as it is.
        let is_open = |path: &str| !self.tokens.values().any(|p| p == path) && !first.iter().any(|(p, _)| *p == path);
        // A browser skips a line with such a font, also when it has others.
        let is_lost = |font: &&String| self.token(font).is_none() && self.shown(&self.look.modes[0], font).is_none();
        let lost = |path: &str| found[0].tokens.get(path).filter(|_| is_open(path)).filter(is_lost);
        let text = lost(BODY);
        for (what, font) in [("text has Tailwind's own font", text), ("headings have the font of the text", lost(HEADING).filter(|font| Some(*font) != text))] {
            out.extend(font.map(|font| format!("{what}, because your line with {} needs a variable that no file here sets", purpose::first_font(font))));
        }
        if is_open(MAIN) {
            let main = now.color(MAIN).map(|c| c.hex()).unwrap_or_default();
            out.push(format!("no button stands out as the main one, so new ones are {main}"));
        }
        let open: Vec<String> = THINGS.iter().filter(|(path, _)| is_open(path) && !(*path == CONTROL && found[0].pill)).filter_map(|(path, what)| {
            Some(format!("{what} (now {})", show(&now.tokens.get(*path)?.value)))
        }).collect();
        if !open.is_empty() {
            out.push(format!("nothing clear was found for {}", joined(&open)));
        }
        if self.surface(PAGE, 0).is_none() {
            let page = now.color(PAGE).map(|c| c.hex()).filter(|hex| hex != "#ffffff").unwrap_or_else(|| "white".into());
            out.push(format!("the page is {page} (your code does not clearly say another colour)"));
        }
        for (i, mode) in self.look.modes.iter().enumerate().skip(1) {
            let own = self.purposes(i).into_iter().filter(|(path, _)| found[i].tokens.get(path) != found[0].tokens.get(path));
            let own: Vec<_> = own.filter_map(|(path, _)| found[i].said.get(path).cloned()).collect();
            if !own.is_empty() {
                let file = files[RESOLVER]["modifiers"]["theme"]["contexts"][&mode.name][0]["$ref"].as_str().unwrap_or(DARK);
                out.push(format!("in {} {} (design/{file})", mode.name, joined(&own)));
            }
        }
        Ok(out)
    }

    /// Tokens that say what new parts look like, while the app has parts that look different, and how to describe them then.
    pub(super) fn exceptions(&self, files: &BTreeMap<String, Value>, themes: &[(usize, Input)]) -> Result<Vec<(&'static str, String)>, String> {
        let r = resolver(files)?;
        let all = themes.iter().map(|(i, input)| Ok((*i, resolve(&r, input)?))).collect::<Result<Vec<_>, String>>()?;
        let found = &self.look.purposes[0];
        let [height, corner, dialog, menu, room] = self.shapes(&all[0].1).map(|shape| shape.map(|(words, _)| words));
        let mut out: Vec<(&str, String)> = Vec::new();
        let mut say = |path: &'static str, words: Option<String>| out.extend(words.map(|words| (path, words)));
        let common = found.common.map(|(name, rem)| {
            let class = self.renamed.get(&format!("size.control.{name}")).map_or_else(|| format!("control-{name}"), |own| own.replacen("--spacing-", "", 1));
            format!("Most buttons in this app are {}rem, as in `h-{class}`.", number(rem))
        });
        say(HEIGHT, match (height, common) {
            (Some(own), common) => Some(format!("Buttons. Fields in this app {own}.{}", common.map(|words| format!(" {words}")).unwrap_or_default())),
            (None, common) => common.map(|words| format!("Buttons, inputs and selects. {words}")),
        });
        say(CONTROL, corner.map(|own| format!("Buttons. Fields in this app {own}.")));
        say(POPUP, match (dialog, menu) {
            (Some(dialog), Some(menu)) => Some(format!("New dialogs and menus. Dialogs in this app {dialog}, and menus {menu}.")),
            (Some(dialog), None) => Some(format!("Menus and popovers. Dialogs in this app {dialog}.")),
            (None, Some(menu)) => Some(format!("Dialogs. Menus in this app {menu}.")),
            (None, None) => None,
        });
        let new = if found.mixed.contains(ROOM) { "new " } else { "" };
        say(ROOM, match room {
            Some(own) => Some(format!("Padding inside {new}cards. Dialogs in this app {own}.")),
            None => (!new.is_empty()).then(|| "Padding inside new cards and dialogs.".into()),
        });
        let layout = found.layout.map(|(phone, wide)| {
            let wide = match wide {
                Some(wide) if wide == phone => String::new(),
                Some(wide) => format!(", and {}rem on a wide screen", number(wide)),
                None => " on a phone, and not always the same on a wide screen".into(),
            };
            format!(" Pages inside the layout of this app get {}rem from it{wide}.", number(phone))
        });
        say(GUTTER, match (found.wide_edge, layout) {
            (Some(Some(wide)), layout) => Some(format!("Page edge on a phone. On a wide screen, pages in this app have {}rem.{}", number(wide), layout.unwrap_or_default())),
            // The layout is all that is known, and says it itself.
            (Some(None), Some(layout)) => Some(format!("Page edge on a phone.{layout}")),
            (Some(None), None) => Some("Page edge on a phone. On a wide screen, pages in this app do not all have the same.".into()),
            (None, Some(layout)) => Some(format!("Page edge.{layout}")),
            _ => found.mixed.contains(GUTTER).then(|| "Page edge of a new page.".into()),
        });
        say(SECTION, (!self.tokens.values().any(|own| own == SECTION)).then(|| "Between sections of a new page.".into()));
        let guesses = self.purposes(0);
        let shows = |name: &str| self.shown(&self.look.modes[0], name).map(|text| normal(&text));
        // The page can have the font of the theme, and then nothing was guessed. It is a second place all the same.
        let is_usual = |path: &str| path == BODY && found.tokens.get(BODY).and_then(|font| shows(font)).is_some_and(|font| shows("--font-sans") == Some(font));
        let in_both = |path: &str| {
            let on = found.in_both.get(path).filter(|_| guesses.iter().any(|(own, _)| *own == path) || is_usual(path))?;
            Some(format!("It is written out {on} too, so change it in both places."))
        };
        say(BODY, in_both(BODY).map(|words| format!("Font of the text. {words}")));
        say(HEADING, in_both(HEADING).map(|words| format!("Font of titles. {words}")));
        // A font can come from a variable that nothing here sets. No token has that, so the line of the app stays, and counts.
        for (path, name) in [("font.family.sans", "--font-sans"), ("font.family.serif", "--font-serif"), ("font.family.mono", "--font-mono")] {
            let stays = self.look.own.contains(name) && !self.tokens.contains_key(name) && self.look.three.is_none();
            let own = self.look.theme.raw(&self.look.modes[0], name).filter(|_| !found.fonts.contains_key(name));
            say(path, stays.then(|| match own.filter(|raw| forwards(raw).is_some()) {
                Some(raw) => format!("The stylesheet of the app sets `{name}` itself, to `{}`. The class has that font, so change it there.", raw.trim()),
                None => format!("The stylesheet of the app sets `{name}` itself, so change it there too."),
            }));
        }
        say(MAIN, found.rival.as_ref().zip(found.rival_class.as_ref()).map(|([(_, n), (_, more)], class)| {
            format!("The one main action on a screen. {more} buttons in this app have `{}`, and {n} have this one.", self.by_name(class))
        }));
        say(SHADOW, match &found.shadow {
            Some((class, _)) if class == "shadow-raised" => None,
            Some((class, all)) => {
                let what = if class.is_empty() { "no shadow".into() } else { format!("`{class}`") };
                Some(format!("New cards. {} in this app have {what}.", if *all { "Those" } else { "Most of those" }))
            }
            None => found.mixed.contains(SHADOW).then(|| "New cards.".into()),
        });
        say(LABEL_STYLE, found.capitals.as_ref().map(|em| {
            let wide = if matches!(em.as_str(), "" | "0em") { String::new() } else { format!(" with {em} between the letters") };
            format!("Buttons, fields and tabs. Buttons in this app are in capitals{wide}.")
        }));
        if let Some((_, rem)) = self.text().filter(|(style, _)| *style == UNDER) {
            let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
            say(SMALL_STYLE, Some("Normal text of this app, and supporting text.".into()));
            let px = |rem: f64| (rem * unit * 10.0).round() / 10.0;
            let like = found.text.filter(|own| *own < rem).map_or(format!("{}px, as in `{}`", px(rem), self.class_of(SMALL_STYLE)), |own| format!("{}px, and new parts have `{}`", px(own), self.class_of(SMALL_STYLE)));
            say(READING_STYLE, Some(format!("Long texts to read. Normal text in this app is {like}.")));
        } else if let Some(small) = found.small {
            let style = if small < 1.0 { SMALL_STYLE } else { LARGE_STYLE };
            let like = all[0].1.tokens.get(style).and_then(|t| length(&show(&t.value["fontSize"]))).is_some_and(|l| (l.rem() - small).abs() < 1e-6);
            let like = if like { format!(", as in `{}`", self.class_of(style)) } else { String::new() };
            say(READING_STYLE, Some(match small < 1.0 {
                true => format!("Long texts to read. Most text in this app is smaller, often {}rem{like}.", number(small)),
                false => format!("Normal reading text. Most text in this app is larger, often {}rem{like}.", number(small)),
            }));
        }
        let page = |path: &str| self.written_out(path).map(|on| format!("It is written out {} too, so change it in both places.", if on.contains(' ') { "in the code" } else { "on the page" }));
        let always = self.look.always.as_ref().map(|theme| format!("This app always shows its {theme} theme, so people see the values of that one."));
        let words = [page(PAGE), always].into_iter().flatten().collect::<Vec<_>>().join(" ");
        say(PAGE, (!words.is_empty()).then(|| format!("The page itself. {words}")));
        say(TEXT, page(TEXT).map(|words| format!("Normal text. {words}")));
        for (path, (name, class)) in &found.drawn {
            if name.is_some() && !all.iter().any(|(i, now)| self.other(*i, now, path).is_some()) {
                continue;
            }
            let class = self.by_name(class);
            out.push((path, match *path {
                OVERLAY => format!("Menus and popovers. Dialogs in this app have `{class}`{}.", if name.is_none() { ", which lets the page through" } else { "" }),
                SIDE => format!("For a new sidebar. The one in this app has `{class}`."),
                FIELD_EDGE => {
                    let page = all[0].1.color(PAGE).unwrap_or(Color::WHITE);
                    let own = name.as_ref().and_then(|name| self.look.color(&self.look.modes[0], name));
                    let is_pale = own.is_some_and(|own| ratio_on(&own, &page, &page) < 3.0);
                    let why = if is_pale { ", which is paler than the 3:1 that WCAG asks for" } else { "" };
                    format!("Edges of inputs, checkboxes and outline buttons. Fields in this app have `{class}`{why}.")
                }
                CARD => format!("Cards and panels. Many in this app have `{class}`, which lets the page through."),
                TEXT => format!("Normal text. Titles in this app have `{class}`.{}", page(TEXT).map(|words| format!(" {words}")).unwrap_or_default()),
                _ => format!("Selected text. This app has a colour of its own for it, in `{class}`."),
            }));
        }
        Ok(out)
    }

    /// The size of new titles where the app decides it and where it does not, and a font that only some of them have.
    fn words_of_titles(&self, usual: &Tokens, now: &Tokens) -> Vec<String> {
        let found = &self.look.purposes[0];
        let unit = styles::rem(&self.look.sheets).map_or(16.0, |(_, pixels)| pixels);
        let px = |rem: &f64| format!("{}px", (rem * unit * 10.0).round() / 10.0);
        let size = |t: &Tokens, style: &str| t.tokens.get(&format!("type.{style}")).and_then(|t| length(&show(&t.value["fontSize"]))).map_or(0.0, |l| l.rem());
        let place = |of: &str| match of {
            "dialogs" => "in dialogs".into(),
            "sections" => "above sections".into(),
            _ => format!("on {of}"),
        };
        let range = |[small, wide]: &[f64; 2]| if small < wide { format!("{} to {}", px(small), px(wide)) } else { px(wide) };
        let own: Vec<(&str, &Title)> = LEVELS[..3].iter().filter_map(|style| Some((*style, found.titles.get(style)?))).collect();
        let mut fonts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for title in own.iter().map(|(_, title)| *title).chain(&found.large) {
            if let Some((font, token)) = title.font.as_ref().and_then(|font| Some((font, self.font(font)?))) {
                let is_body = token == json!(format!("{{{BODY}}}"));
                fonts.entry(if is_body { "the font of the text".into() } else { purpose::first_font(font) }).or_default().push(place(title.of));
            }
        }
        let (same, moved): (Vec<_>, Vec<_>) = own.into_iter().partition(|(style, title)| size(now, style) == title.size[1]);
        let mut out = Vec::new();
        if same.iter().any(|(style, title)| title.size[1] != size(usual, style)) {
            let same: Vec<String> = same.iter().map(|(_, title)| format!("{} {}", range(&title.size), place(title.of))).collect();
            out.push(format!("titles are {} (as in your own)", joined(&same)));
        }
        let least = size(now, UNDER);
        let (small, moved): (Vec<_>, Vec<_>) = moved.into_iter().partition(|(style, title)| title.size[1] < least && size(now, style) == least);
        out.extend(moved.iter().map(|(style, title)| {
            format!("titles are {} {}, so that no part of a page has a larger one (yours are {})", px(&size(now, style)), place(title.of), range(&title.size))
        }));
        if !small.is_empty() {
            let (places, mut yours): (Vec<String>, Vec<String>) = small.iter().map(|(_, title)| (place(title.of), range(&title.size))).unzip();
            yours.dedup();
            out.push(format!("titles are {} {}, so that the text under them is not larger (yours are {})", px(&least), joined(&places), joined(&yours)));
        }
        out.extend(found.others.as_ref().filter(|title| title.capitals).map(|title| {
            let size = if title.size[1] > 0.0 { format!(" of {}", px(&title.size[1])) } else { String::new() };
            format!("titles {} are small capitals{size}, and new ones are not", place(title.of))
        }));
        let upper: Vec<String> = LEVELS[..3].iter().filter_map(|style| found.titles.get(style)).filter(|title| title.is_upper).map(|title| place(title.of)).collect();
        if !upper.is_empty() {
            out.push(format!("titles {} are in capitals, and new ones are not", joined(&upper)));
        }
        let open = found.unclear.iter().map(|(style, of, sizes)| (size(now, style), size(usual, style), of, sizes)).filter(|(new, _, _, sizes)| **sizes != [*new]);
        let (mut yours, mut news, mut is_usual) = (Vec::new(), Vec::new(), true);
        for (new, own, of, sizes) in open {
            // Two of the same size would have been clear.
            let sizes = match sizes.as_slice() {
                [one] => format!("the only one is {}", px(one)),
                [first, _, .., last] if sizes.len() > 2 => format!("yours are {} to {}", px(first), px(last)),
                all => format!("yours are {}", joined(&all.iter().map(px).collect::<Vec<_>>())),
            };
            yours.push(format!("{} ({sizes})", place(of)));
            news.push(px(&new));
            is_usual &= new == own;
        }
        if !yours.is_empty() {
            let whose = if is_usual { "Trueline's own " } else { "" };
            out.push(format!("no clear size was found for titles {}, so new ones have {whose}{}", joined(&yours), joined(&news)));
        }
        out.extend(fonts.into_iter().map(|(font, places)| format!("titles {} have {font}", joined(&places))));
        out
    }
}
