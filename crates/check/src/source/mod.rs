//! Turns a TSX, JSX or TS file into plain facts. Next to config.rs, the only file that knows about the
//! parser, so replacing or upgrading it does not touch the rules.

mod packages;
#[cfg(test)]
mod tests;
mod walker;

pub(crate) use packages::{ICON_PACKAGES, is_of, is_own};
pub(crate) use walker::CLASS_FUNCTIONS;

use self::packages::{DRAWINGS, EMAILS, IMAGES, PDF, PDF_ON_PAGES, PICTURES};
use self::walker::Walker;
use crate::deep::is_too_deep;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Where a piece of text was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// `className`, or an argument to `cn`, `cva` and similar.
    Class,
    /// A value in `style={{ key: ... }}`.
    Style(String),
    /// Any other attribute.
    Attribute(String),
    /// A value in an object literal.
    Property(String),
    /// What code compares something with or looks for, as in `name === "a"`, `name.includes("a")` and `sizes["a"]`.
    Compared,
    Other,
}

#[derive(Debug, Clone)]
pub struct Text {
    pub text: String,
    pub start: usize,
    pub place: Place,
    /// The element whose attribute holds this text.
    pub element: Option<usize>,
    /// The text is glued to an expression, as in `bg-${color}-500`.
    pub open_start: bool,
    pub open_end: bool,
}

/// Text for people: between tags, or in an attribute. Arguments of a call such as `t("save")` are not.
#[derive(Debug)]
pub struct Wording {
    pub text: String,
    pub start: usize,
    /// The element around the text, or the one with the attribute.
    pub element: Option<usize>,
    pub attribute: Option<String>,
    /// Nothing else beside it can hold text.
    pub alone: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttrValue {
    /// No value, or `{true}`.
    True,
    Text(String),
    Number(f64),
    Code(String),
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    pub start: usize,
    pub value: AttrValue,
}

/// What a screen reader could announce from an element's children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Empty,
    /// Only icons, which have no text.
    Icon,
    /// A component sized like an icon, such as `<AcmeLogo className="size-5" />`. It may name itself.
    Graphic,
    Text,
    /// Depends on something that cannot be known from the source.
    Unknown,
}

#[derive(Debug)]
pub struct Element {
    pub name: String,
    pub start: usize,
    pub parent: Option<usize>,
    pub attrs: Vec<Attr>,
    pub spread: bool,
    /// Its `className` also has classes that do not stand there, as in `cn("p-4", className)`.
    pub gets_more: bool,
    pub content: Content,
    pub has_children: bool,
    /// Nothing beside this element can hold text.
    pub alone: bool,
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name.eq_ignore_ascii_case(name))
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match &self.attr(name)?.value {
            AttrValue::Text(t) => Some(t),
            _ => None,
        }
    }

    /// The attribute is present and not an empty string.
    pub fn has(&self, name: &str) -> bool {
        self.attr(name).is_some_and(|a| !matches!(&a.value, AttrValue::Text(t) if t.trim().is_empty()))
    }

    pub fn is_native(&self) -> bool {
        self.name.starts_with(|c: char| c.is_ascii_lowercase()) && !self.name.contains('.')
    }

    /// A part of a scene in WebGL, such as `meshStandardMaterial`. No stylesheet reaches it.
    pub fn is_in_scene(&self) -> bool {
        // The only names of SVG with a capital in them, next to filters such as `feFlood`.
        const SVG: [&str; 7] = ["animateMotion", "animateTransform", "clipPath", "foreignObject", "linearGradient", "radialGradient", "textPath"];
        let has_capital = self.name.contains(|c: char| c.is_ascii_uppercase());
        self.is_native() && has_capital && !self.name.starts_with("fe") && !SVG.contains(&self.name.as_str())
    }
}

#[derive(Debug)]
pub struct Comment {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// An option that a component takes, as far as the source tells.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub name: String,
    pub start: usize,
    /// A variant in `cva` or `tv`, which decides about classes. The others are types and parameters.
    pub variant: bool,
    /// `None` when the choices are not written out here.
    pub values: Option<Vec<String>>,
    pub default: Option<String>,
}

/// Where a name in the code comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Origin {
    /// A package, or a file of the app.
    pub from: String,
    /// What it is called there. `None` for everything at once, as in `import * as Form`.
    pub name: Option<String>,
}

/// What an `<img>` or an `<Image>` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// An image on the page, which needs `alt`.
    Img,
    /// An icon, or something on a canvas or in a document. None of them knows `alt`.
    Drawing,
    /// Only the package that it comes from knows.
    Unknown,
}

#[derive(Debug, Default)]
pub struct Facts {
    /// The file that this is about.
    pub path: PathBuf,
    pub texts: Vec<Text>,
    pub wording: Vec<Wording>,
    pub elements: Vec<Element>,
    pub props: Vec<Prop>,
    pub comments: Vec<Comment>,
    /// Custom properties set from code, such as `style={{ "--width": x }}`.
    pub variables: BTreeSet<String>,
    /// Classes that code looks for or takes away, as in `classList.remove("open")`.
    pub looked_up: BTreeSet<String>,
    pub imports: BTreeSet<String>,
    /// Every name that comes from another file or a package. Types are left out.
    pub origins: BTreeMap<String, Origin>,
    pub failed: bool,
}

impl Facts {
    /// Where an element comes from and what it is called there. After `import * as Form`, that is `Field` for `<Form.Field>`.
    pub fn origin<'a>(&'a self, element: &'a str) -> Option<(&'a str, Cow<'a, str>)> {
        let (start, part) = element.split_once('.').unwrap_or((element, ""));
        let origin = self.origins.get(start)?;
        let name = match &origin.name {
            Some(name) if part.is_empty() => name.into(),
            Some(name) => format!("{name}.{part}").into(),
            None => part.into(),
        };
        Some((&origin.from, name))
    }

    /// `None` for elements with another name.
    pub fn picture(&self, element: &str) -> Option<Picture> {
        let from = match element {
            "img" => return Some(Picture::Img),
            "Image" => self.origins.get(element).map(|o| o.from.as_str()),
            _ => return None,
        };
        let is_one = |all: &[&str]| from.is_some_and(|from| all.iter().any(|p| is_of(from, p)));
        // `@acme/icons` and `./AppIcons`, but not `./lexicon`.
        let is_for_icons = |from: &str| from.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.starts_with("icon") || w.contains("Icon"));
        Some(if is_one(&ICON_PACKAGES) || is_one(&DRAWINGS) || from.is_some_and(is_for_icons) {
            Picture::Drawing
        } else if from.is_none_or(is_own) || is_one(&IMAGES) {
            Picture::Img
        } else {
            Picture::Unknown
        })
    }

    /// An email, a picture or a document that is made of JSX. The stylesheet of the app does not reach it, so it needs
    /// literal values.
    pub fn is_without_stylesheet(&self) -> bool {
        let is_for_pages = |name: &Option<String>| name.as_deref().is_some_and(|n| PDF_ON_PAGES.contains(&n));
        self.is_drawing() || self.imports.iter().any(|from| EMAILS.iter().any(|p| is_of(from, p)))
            || self.origins.values().any(|o| o.from == PDF && !is_for_pages(&o.name))
    }

    /// This file makes a picture of its JSX, as `next/og` does. Nobody can read an `alt` in it.
    pub fn is_drawing(&self) -> bool {
        self.imports.iter().any(|from| PICTURES.iter().any(|p| is_of(from, p)))
    }

    pub fn ancestors(&self, mut index: usize) -> impl Iterator<Item = &Element> {
        std::iter::from_fn(move || {
            index = self.elements[index].parent?;
            Some(&self.elements[index])
        })
    }

    pub fn descendants(&self, index: usize) -> impl Iterator<Item = &Element> {
        self.inside(index).map(|i| &self.elements[i])
    }

    /// The places of the same elements in the list.
    pub fn inside(&self, index: usize) -> impl Iterator<Item = usize> {
        // Elements are stored in the order of the file, so everything inside comes right after it.
        (index + 1..self.elements.len()).take_while(move |i| self.elements[*i].parent >= Some(index))
    }
}

pub fn read(path: &Path, src: &str) -> Facts {
    if is_too_deep(src) {
        return Facts { path: path.into(), failed: true, ..Facts::default() };
    }
    let allocator = Allocator::default();
    let kind = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    // Plain .js files may contain JSX too.
    let kind = if kind.is_typescript() { kind } else { SourceType::tsx() };
    let parsed = Parser::new(&allocator, src, kind).parse();
    let program = &parsed.program;
    let mut walker = Walker {
        src,
        facts: Facts { path: path.into(), failed: parsed.fatal_error, ..Facts::default() },
        parent: None,
        place: Place::Other,
        element: None,
        open_start: false,
        open_end: false,
        alone: true,
        only_reads: false,
        takes_away: false,
    };
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else { continue };
        let from = walker.inside(import.source.span);
        walker.facts.imports.insert(from.to_string());
        for s in import.specifiers.iter().flatten().filter(|_| import.import_kind.is_value()) {
            let name = match s {
                ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type() => continue,
                ImportDeclarationSpecifier::ImportSpecifier(s) => Some(s.imported.name().to_string()),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
            };
            walker.facts.origins.insert(s.local().name.to_string(), Origin { from: from.to_string(), name });
        }
    }
    for comment in &program.comments {
        let inner = comment.content_span();
        walker.facts.comments.push(Comment {
            text: src[inner.start as usize..inner.end as usize].trim().to_string(),
            start: comment.span.start as usize,
            end: comment.span.end as usize,
        });
    }
    walker.visit_program(program);
    walker.facts
}
