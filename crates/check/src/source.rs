//! Turns a TSX, JSX or TS file into plain facts. Next to config.rs, the only file that knows about the
//! parser, so replacing or upgrading it does not touch the rules.

use crate::deep::is_too_deep;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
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

pub(crate) const ICON_PACKAGES: [&str; 12] = [
    "lucide-react", "@radix-ui/react-icons", "react-icons", "@tabler/icons-react", "@heroicons/react",
    "@phosphor-icons/react", "phosphor-react", "@hugeicons", "react-feather", "@iconify/react", "iconoir-react",
    "@remixicon/react",
];

/// Packages whose icons turn a prop into a `<title>`, which is what a screen reader says.
const TITLES: [(&str, &str); 3] = [("react-icons", "title"), ("@tabler/icons-react", "title"), ("@phosphor-icons/react", "alt")];

/// Packages whose `Image` is an `<img>`.
const IMAGES: [&str; 12] = [
    "next/image", "next/legacy/image", "next/future/image", "@unpic/react", "@imagekit/next", "@imagekit/react", "@chakra-ui/react",
    "@mantine/core", "@heroui/react", "@nextui-org/react", "antd", "react-bootstrap",
];

const PDF: &str = "@react-pdf/renderer";

/// Packages that put their `Image` on a canvas or in a document.
const DRAWINGS: [&str; 4] = [PDF, "react-konva", "@react-three/drei", "@pixi/react"];

/// Packages that make an email.
const EMAILS: [&str; 3] = ["@react-email", "react-email", "jsx-email"];

/// Packages that make a picture.
const PICTURES: [&str; 3] = ["next/og", "@vercel/og", "satori"];

/// What `PDF` has for a page that shows or sends a document. Everything else in it is a part of one.
const PDF_ON_PAGES: [&str; 8] =
    ["BlobProvider", "PDFDownloadLink", "PDFViewer", "pdf", "renderToBuffer", "renderToFile", "renderToStream", "usePDF"];

/// Whether an import is of this package, or of a part of it such as `@headlessui/react/field`.
pub(crate) fn is_of(from: &str, package: &str) -> bool {
    from.strip_prefix(package).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A file of the app: `./image`, `@/components/image`, `~/image`, `#image` or `src/image`.
pub(crate) fn is_own(from: &str) -> bool {
    from.starts_with(['.', '/', '~', '#']) || ["@/", "src/", "app/", "components/", "lib/", "ui/"].iter().any(|start| from.starts_with(start))
}

pub(crate) const CLASS_FUNCTIONS: [&str; 9] =
    ["cn", "clsx", "cva", "tv", "twMerge", "twJoin", "cx", "classNames", "classnames"];

/// Methods that look for what they get first. No class comes from that, also when the text looks like one.
const SEARCHES: [&str; 13] = [
    "contains", "endsWith", "has", "includes", "indexOf", "lastIndexOf", "match", "matchAll", "replace", "replaceAll", "search", "split",
    "startsWith",
];

/// Wrappers that only pass their children through.
const TRANSPARENT: [&str; 9] = [
    "Tooltip", "TooltipTrigger", "TooltipProvider", "Slot", "Suspense", "AnimatePresence", "Fragment",
    "React.Fragment", "Link",
];

struct Walker<'s> {
    src: &'s str,
    facts: Facts,
    parent: Option<usize>,
    place: Place,
    element: Option<usize>,
    open_start: bool,
    open_end: bool,
    alone: bool,
    /// In a call that reads a variable, or that takes classes away.
    only_reads: bool,
    takes_away: bool,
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

/// Whether this works on the classes that an element has, as in `box.classList.remove`, `box.className.split(" ").includes` and
/// `[...box.classList].some`.
fn is_about_classes(e: &Expression<'_>) -> bool {
    let is_list = |name: &str| matches!(name, "classList" | "className");
    let of_member = |m: &MemberExpression<'_>| {
        matches!(m, MemberExpression::StaticMemberExpression(own) if is_list(own.property.name.as_str())) || is_about_classes(m.object())
    };
    // A plain name in there is what a component got, as in `cn("p-4", className).split(" ")`.
    let is_of_element = |e: &Expression<'_>| !matches!(e.get_inner_expression(), Expression::Identifier(_)) && is_about_classes(e);
    let takes = |all: &[Argument<'_>]| all.iter().filter_map(Argument::as_expression).any(is_of_element);
    match e.get_inner_expression() {
        Expression::Identifier(name) => is_list(&name.name),
        Expression::CallExpression(call) => is_about_classes(&call.callee) || takes(&call.arguments),
        Expression::NewExpression(new) => takes(&new.arguments),
        Expression::ArrayExpression(list) => list.elements.iter().any(|one| matches!(one, ArrayExpressionElement::SpreadElement(all) if is_of_element(&all.argument))),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => is_about_classes(&call.callee),
            other => other.as_member_expression().is_some_and(of_member),
        },
        other => other.as_member_expression().is_some_and(of_member),
    }
}

fn combine(a: Content, b: Content) -> Content {
    use Content::*;
    match (a, b) {
        (Text, _) | (_, Text) => Text,
        (Unknown, _) | (_, Unknown) => Unknown,
        (Graphic, _) | (_, Graphic) => Graphic,
        (Icon, _) | (_, Icon) => Icon,
        _ => Empty,
    }
}

impl<'s> Walker<'s> {
    fn slice(&self, span: Span) -> &'s str {
        &self.src[span.start as usize..span.end as usize]
    }

    /// Text of a string literal without its quotes.
    fn inside(&self, span: Span) -> &'s str {
        let s = self.slice(span);
        if s.len() >= 2 { &s[1..s.len() - 1] } else { "" }
    }

    fn push(&mut self, text: &str, start: usize, open_start: bool, open_end: bool) {
        if text.starts_with("--") && !text.contains(char::is_whitespace) && !self.only_reads {
            self.facts.variables.insert(text.to_string());
        }
        if self.takes_away {
            self.facts.looked_up.extend(text.split_whitespace().map(str::to_string));
        }
        self.facts.texts.push(Text {
            text: text.to_string(),
            start,
            place: self.place.clone(),
            element: self.element,
            open_start,
            open_end,
        });
    }

    fn wording(&mut self, span: Span, attribute: Option<&str>, alone: bool) {
        self.facts.wording.push(Wording {
            text: self.slice(span).to_string(),
            start: span.start as usize,
            element: self.parent,
            attribute: attribute.map(str::to_string),
            alone,
        });
    }

    /// The texts that an expression can put on the screen.
    fn shown(&mut self, e: &Expression<'_>, attribute: Option<&str>, alone: bool) {
        match e.get_inner_expression() {
            Expression::StringLiteral(s) => self.wording(Span::new(s.span.start + 1, s.span.end - 1), attribute, alone),
            Expression::TemplateLiteral(t) => {
                t.quasis.iter().for_each(|q| self.wording(q.span, attribute, alone && t.expressions.is_empty()));
            }
            Expression::ConditionalExpression(c) => {
                self.shown(&c.consequent, attribute, alone);
                self.shown(&c.alternate, attribute, alone);
            }
            Expression::LogicalExpression(l) => self.shown(&l.right, attribute, alone),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                self.shown(&b.left, attribute, false);
                self.shown(&b.right, attribute, false);
            }
            _ => {}
        }
    }

    /// `toast.error("…")` and `toast({ title: "…" })`.
    fn message(&mut self, call: &CallExpression<'_>) {
        let parent = self.parent.take();
        for a in call.arguments.iter().filter_map(Argument::as_expression) {
            self.shown(a, Some("description"), true);
            for (key, p) in self.fields(a) {
                self.shown(&p.value, Some(key), true);
            }
        }
        self.parent = parent;
    }

    fn with_place(&mut self, place: Place, run: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(&mut self.place, place);
        run(self);
        self.place = old;
    }

    fn key(&self, key: &PropertyKey<'_>) -> Option<&'s str> {
        match key {
            PropertyKey::StaticIdentifier(i) => Some(self.slice(i.span)),
            PropertyKey::StaticStringLiteral(s) => Some(self.inside(s.span)),
            PropertyKey::StaticNumericLiteral(n) => Some(self.slice(n.span)),
            _ => None,
        }
    }

    fn literal(&self, e: &Expression<'_>) -> Option<String> {
        match e.get_inner_expression() {
            Expression::StringLiteral(s) => Some(self.inside(s.span).to_string()),
            e @ (Expression::BooleanLiteral(_) | Expression::NumericLiteral(_)) => Some(self.slice(e.span()).to_string()),
            _ => None,
        }
    }

    fn fields<'e, 'a>(&self, e: &'e Expression<'a>) -> Vec<(&'s str, &'e ObjectProperty<'a>)> {
        let Expression::ObjectExpression(o) = e.get_inner_expression() else { return Vec::new() };
        o.properties.iter().filter_map(|p| p.as_property()).filter_map(|p| Some((self.key(&p.key)?, p))).collect()
    }

    /// The options of `cva(…, { variants, defaultVariants })` or `tv({ … })`.
    fn variants(&mut self, config: &Expression<'_>) {
        let config = self.fields(config);
        let part = |name: &str| config.iter().find(|(k, _)| *k == name).map(|(_, p)| &p.value);
        let defaults = part("defaultVariants").map(|d| self.fields(d)).unwrap_or_default();
        for (name, p) in part("variants").map(|v| self.fields(v)).unwrap_or_default() {
            let spread = matches!(p.value.get_inner_expression(), Expression::ObjectExpression(o) if o.properties.iter().any(|p| p.is_spread()));
            self.facts.props.push(Prop {
                name: name.to_string(),
                start: p.span.start as usize,
                variant: true,
                values: (!spread).then(|| self.fields(&p.value).iter().map(|(k, _)| (*k).to_string()).collect()),
                default: defaults.iter().find(|(k, _)| *k == name).and_then(|(_, p)| self.literal(&p.value)),
            });
        }
    }

    /// The classes in the same object. Names of variants and their values are not classes.
    fn recipe<'a>(&mut self, config: &Expression<'a>) {
        for (key, p) in self.fields(config) {
            match key {
                "variants" => {
                    for (_, variant) in self.fields(&p.value) {
                        self.fields(&variant.value).iter().for_each(|(_, v)| self.visit_expression(&v.value));
                    }
                }
                "compoundVariants" => {
                    let Expression::ArrayExpression(list) = p.value.get_inner_expression() else { continue };
                    for entry in list.elements.iter().filter_map(ArrayExpressionElement::as_expression) {
                        self.with_place(Place::Other, |w| w.visit_expression(entry));
                    }
                }
                "defaultVariants" => {}
                _ => self.visit_expression(&p.value),
            }
        }
    }

    /// Only the names in a type matter, so the texts in it are not collected.
    fn members(&mut self, t: &TSType<'_>) {
        match t {
            TSType::TSTypeLiteral(l) => l.members.iter().for_each(|m| self.member(m)),
            TSType::TSIntersectionType(i) => i.types.iter().for_each(|t| self.members(t)),
            TSType::TSParenthesizedType(p) => self.members(&p.type_annotation),
            TSType::TSTypeReference(r) => r.type_arguments.iter().flat_map(|a| &a.params).for_each(|t| self.members(t)),
            _ => {}
        }
    }

    fn member(&mut self, m: &TSSignature<'_>) {
        let TSSignature::TSPropertySignature(p) = m else { return };
        let Some(name) = self.key(&p.key) else { return };
        let text = |t: &TSType<'_>| match t {
            TSType::TSLiteralType(l) => match &l.literal {
                TSLiteral::StringLiteral(s) => Some(self.inside(s.span).to_string()),
                _ => None,
            },
            _ => None,
        };
        let values = p.type_annotation.as_ref().and_then(|a| match &a.type_annotation {
            TSType::TSUnionType(u) => u.types.iter().map(text).collect(),
            other => text(other).map(|t| vec![t]),
        });
        self.facts.props.push(Prop { name: name.to_string(), start: p.span.start as usize, variant: false, values, default: None });
    }

    fn is_icon(&self, name: &str) -> bool {
        let last = name.rsplit('.').next().unwrap_or(name);
        self.facts.origins.get(name).is_some_and(|o| ICON_PACKAGES.iter().any(|p| is_of(&o.from, p)))
            || last.ends_with("Icon")
            || last == "icon"
            || name.starts_with("Icons.")
            || name.starts_with("Icon") && name[4..].starts_with(|c: char| c.is_ascii_uppercase())
            || matches!(name, "Spinner" | "LoadingSpinner")
    }

    fn children(&self, children: &[JSXChild<'_>]) -> Content {
        children.iter().fold(Content::Empty, |all, child| {
            let one = match child {
                JSXChild::Text(t) if self.slice(t.span).trim().is_empty() => Content::Empty,
                JSXChild::Text(_) => Content::Text,
                JSXChild::Element(e) => self.element_content(e),
                JSXChild::Fragment(f) => self.children(&f.children),
                JSXChild::ExpressionContainer(c) => match c.expression.as_expression() {
                    Some(e) => self.expression_content(e),
                    None => Content::Empty,
                },
                JSXChild::Spread(_) => Content::Unknown,
            };
            combine(all, one)
        })
    }

    fn expression_content(&self, e: &Expression<'_>) -> Content {
        use Content::*;
        match e.get_inner_expression() {
            Expression::StringLiteral(s) if self.inside(s.span).trim().is_empty() => Empty,
            Expression::StringLiteral(_) | Expression::NumericLiteral(_) | Expression::TemplateLiteral(_) => Text,
            Expression::BooleanLiteral(_) | Expression::NullLiteral(_) => Empty,
            Expression::JSXElement(e) => self.element_content(e),
            Expression::JSXFragment(f) => self.children(&f.children),
            Expression::ConditionalExpression(c) => {
                match (self.expression_content(&c.consequent), self.expression_content(&c.alternate)) {
                    (a, b) if a == b => a,
                    (Icon | Empty, Icon | Empty) => Icon,
                    (Graphic | Icon | Empty, Graphic | Icon | Empty) => Graphic,
                    _ => Unknown,
                }
            }
            Expression::LogicalExpression(l) => match self.expression_content(&l.right) {
                Text => Unknown,
                other => other,
            },
            _ => Unknown,
        }
    }

    fn element_content(&self, e: &JSXElement<'_>) -> Content {
        use Content::*;
        let name = self.slice(e.opening_element.name.span());
        let mut spread = false;
        let (mut label, mut alt, mut raw_html, mut sized) = (false, None, false, false);
        let origin = self.facts.origins.get(name);
        let title = TITLES.iter().find(|(package, _)| origin.is_some_and(|o| is_of(&o.from, package))).map(|(_, prop)| *prop);
        for item in &e.opening_element.attributes {
            match item {
                JSXAttributeItem::SpreadAttribute(_) => spread = true,
                JSXAttributeItem::Attribute(a) => match self.slice(a.name.span()) {
                    "aria-hidden" => return Icon,
                    "aria-label" => label = true,
                    prop if Some(prop) == title => label |= !matches!(self.attr_value(a), AttrValue::Text(t) if t.trim().is_empty()),
                    "dangerouslySetInnerHTML" => raw_html = true,
                    "alt" => alt = Some(self.attr_value(a)),
                    "className" => {
                        let AttrValue::Text(class) = self.attr_value(a) else { continue };
                        let has = |p: &str| class.split_whitespace().any(|c| c.starts_with(p));
                        sized = has("size-") || has("w-") && has("h-");
                    }
                    _ => {}
                },
            }
        }
        if label {
            return Text;
        }
        if let Some(picture) = self.facts.picture(name) {
            return match alt {
                Some(AttrValue::Text(t)) if t.trim().is_empty() => Icon,
                Some(_) => Text,
                // It can take its text from somewhere else.
                None if picture == Picture::Unknown => Unknown,
                None => Icon,
            };
        }
        if name == "svg" || self.is_icon(name) {
            let titled = e.children.iter().any(|c| {
                matches!(c, JSXChild::Element(t) if self.slice(t.opening_element.name.span()) == "title")
            });
            return if titled { Text } else { Icon };
        }
        if raw_html {
            return Unknown;
        }
        let inner = self.children(&e.children);
        let native = name.starts_with(|c: char| c.is_ascii_lowercase()) && !name.contains('.');
        if native {
            return if spread && inner != Text { Unknown } else { inner };
        }
        if TRANSPARENT.contains(&name) || name.starts_with("motion.") {
            return inner;
        }
        match inner {
            Text => Text,
            _ if sized && e.children.is_empty() => Graphic,
            _ => Unknown,
        }
    }

    fn attr_value(&self, a: &JSXAttribute<'_>) -> AttrValue {
        match &a.value {
            None => AttrValue::True,
            Some(JSXAttributeValue::StringLiteral(s)) => AttrValue::Text(self.inside(s.span).to_string()),
            Some(JSXAttributeValue::ExpressionContainer(c)) => match c.expression.as_expression() {
                Some(Expression::StringLiteral(s)) => AttrValue::Text(self.inside(s.span).to_string()),
                Some(Expression::NumericLiteral(n)) => AttrValue::Number(n.value),
                Some(Expression::BooleanLiteral(b)) if b.value => AttrValue::True,
                Some(e) => AttrValue::Code(self.slice(e.span()).to_string()),
                None => AttrValue::Code(String::new()),
            },
            Some(other) => AttrValue::Code(self.slice(other.span()).to_string()),
        }
    }
}

impl<'a> Visit<'a> for Walker<'_> {
    fn visit_import_declaration(&mut self, _: &ImportDeclaration<'a>) {}

    fn visit_ts_type(&mut self, t: &TSType<'a>) {
        self.members(t);
    }

    fn visit_ts_interface_body(&mut self, body: &TSInterfaceBody<'a>) {
        body.body.iter().for_each(|m| self.member(m));
    }

    /// `function Button({ size = "md", ...props })`
    fn visit_formal_parameter(&mut self, p: &FormalParameter<'a>) {
        if let BindingPattern::ObjectPattern(o) = &p.pattern {
            for p in &o.properties {
                let Some(name) = self.key(&p.key) else { continue };
                let default = match &p.value {
                    BindingPattern::AssignmentPattern(a) => self.literal(&a.right),
                    _ => None,
                };
                self.facts.props.push(Prop { name: name.to_string(), start: p.span.start as usize, variant: false, values: None, default });
            }
        }
        walk::walk_formal_parameter(self, p);
    }

    fn visit_jsx_element(&mut self, e: &JSXElement<'a>) {
        let opening = &e.opening_element;
        let index = self.facts.elements.len();
        let mut attrs = Vec::new();
        let mut spread = false;
        for item in &opening.attributes {
            match item {
                JSXAttributeItem::Attribute(a) => attrs.push(Attr {
                    name: self.slice(a.name.span()).to_string(),
                    start: a.span.start as usize,
                    value: self.attr_value(a),
                }),
                JSXAttributeItem::SpreadAttribute(_) => spread = true,
            }
        }
        self.facts.elements.push(Element {
            name: self.slice(opening.name.span()).to_string(),
            start: opening.span.start as usize,
            parent: self.parent,
            attrs,
            spread,
            gets_more: false,
            content: self.children(&e.children),
            has_children: !e.children.is_empty(),
            alone: self.alone,
        });
        let (old_parent, old_element) = (self.parent, self.element);
        self.parent = Some(index);
        for item in &opening.attributes {
            match item {
                JSXAttributeItem::Attribute(a) => {
                    let name = self.slice(a.name.span());
                    let place = if name == "class" || name == "className" || name.ends_with("ClassName") {
                        Place::Class
                    } else if name == "style" {
                        Place::Style(String::new())
                    } else {
                        Place::Attribute(name.to_string())
                    };
                    // Classes meant for another part of a component say nothing about this element.
                    self.element = (!name.ends_with("ClassName")).then_some(index);
                    if let Some(v) = &a.value {
                        match v {
                            JSXAttributeValue::StringLiteral(s) => self.wording(Span::new(s.span.start + 1, s.span.end - 1), Some(name), true),
                            JSXAttributeValue::ExpressionContainer(c) => {
                                if let Some(e) = c.expression.as_expression() {
                                    self.shown(e, Some(name), true);
                                }
                            }
                            _ => {}
                        }
                        self.with_place(place, |w| w.visit_jsx_attribute_value(v));
                    }
                }
                JSXAttributeItem::SpreadAttribute(s) => {
                    self.with_place(Place::Other, |w| w.visit_expression(&s.argument));
                }
            }
        }
        self.element = None;
        self.with_place(Place::Other, |w| w.visit_jsx_children(&e.children));
        (self.parent, self.element) = (old_parent, old_element);
    }

    fn visit_jsx_children(&mut self, children: &oxc_allocator::Vec<'a, JSXChild<'a>>) {
        let old = self.alone;
        let silent = |c: &JSXChild<'_>| !matches!(self.children(std::slice::from_ref(c)), Content::Text | Content::Unknown);
        let loud: Vec<usize> = children.iter().enumerate().filter(|(_, c)| !silent(c)).map(|(i, _)| i).collect();
        for (i, child) in children.iter().enumerate() {
            self.alone = loud.iter().all(|l| *l == i);
            match child {
                JSXChild::Text(t) if !self.slice(t.span).trim().is_empty() => self.wording(t.span, None, self.alone),
                JSXChild::ExpressionContainer(c) => {
                    if let Some(e) = c.expression.as_expression() {
                        self.shown(e, None, self.alone);
                    }
                }
                _ => {}
            }
            self.visit_jsx_child(child);
        }
        self.alone = old;
    }

    fn visit_object_property(&mut self, p: &ObjectProperty<'a>) {
        let key = self.key(&p.key).unwrap_or_default().to_string();
        // clsx({ "bg-red-500": active }): the key is the class.
        self.visit_property_key(&p.key);
        if key.starts_with("--") {
            self.facts.variables.insert(key.clone());
        }
        let place = match &self.place {
            _ if matches!(key.as_str(), "class" | "className") => Place::Class,
            Place::Class => Place::Class,
            Place::Style(_) => Place::Style(key),
            _ => Place::Property(key),
        };
        self.with_place(place, |w| w.visit_expression(&p.value));
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = self.slice(call.callee.span());
        if matches!(callee.split('.').next(), Some("toast" | "alert" | "confirm")) {
            self.message(call);
        }
        let method = callee.rsplit('.').next().unwrap_or_default();
        let around = (self.only_reads, self.takes_away);
        (self.only_reads, self.takes_away) = (method == "getPropertyValue", method != "add" && is_about_classes(&call.callee));
        if matches!(callee, "cva" | "tv") {
            self.with_place(Place::Class, |w| {
                for a in call.arguments.iter().filter_map(Argument::as_expression) {
                    if matches!(a.get_inner_expression(), Expression::ObjectExpression(_)) {
                        w.variants(a);
                        w.recipe(a);
                    } else {
                        w.visit_expression(a);
                    }
                }
            });
        } else if CLASS_FUNCTIONS.contains(&callee) {
            self.with_place(Place::Class, |w| w.visit_arguments(&call.arguments));
        } else if let Expression::StaticMemberExpression(m) = &call.callee
            && SEARCHES.contains(&m.property.name.as_str())
        {
            // `["a", "b"].includes(name)` asks the same the other way around.
            let is_list = matches!(m.object.get_inner_expression(), Expression::ArrayExpression(_));
            let (around, rest) = (self.place.clone(), if self.place == Place::Class { Place::Other } else { self.place.clone() });
            self.with_place(if is_list { Place::Compared } else { around }, |w| w.visit_expression(&m.object));
            for (i, a) in call.arguments.iter().enumerate() {
                self.with_place(if i == 0 { Place::Compared } else { rest.clone() }, |w| w.visit_argument(a));
            }
        } else if self.place == Place::Class {
            // `buttonVariants({ size: "icon-only" })` takes options, not classes.
            self.visit_expression(&call.callee);
            self.with_place(Place::Other, |w| w.visit_arguments(&call.arguments));
        } else {
            walk::walk_call_expression(self, call);
        }
        (self.only_reads, self.takes_away) = around;
    }

    fn visit_conditional_expression(&mut self, c: &ConditionalExpression<'a>) {
        self.with_place(Place::Other, |w| w.visit_expression(&c.test));
        self.visit_expression(&c.consequent);
        self.visit_expression(&c.alternate);
    }

    /// `active && "p-4"`: what comes first only decides.
    fn visit_logical_expression(&mut self, l: &LogicalExpression<'a>) {
        let only_decides = self.place == Place::Class && l.operator == LogicalOperator::And;
        let place = if only_decides { Place::Other } else { self.place.clone() };
        self.with_place(place, |w| w.visit_expression(&l.left));
        self.visit_expression(&l.right);
    }

    fn visit_identifier_reference(&mut self, name: &IdentifierReference<'a>) {
        if let Some(i) = self.element.filter(|_| self.place == Place::Class && name.name != "undefined") {
            self.facts.elements[i].gets_more = true;
        }
    }

    fn visit_binary_expression(&mut self, b: &BinaryExpression<'a>) {
        if b.operator == BinaryOperator::Addition {
            let (s, e) = (self.open_start, self.open_end);
            self.open_end = true;
            self.visit_expression(&b.left);
            (self.open_start, self.open_end) = (true, e);
            self.visit_expression(&b.right);
            (self.open_start, self.open_end) = (s, e);
        } else {
            self.with_place(Place::Compared, |w| walk::walk_binary_expression(w, b));
        }
    }

    /// `sizes["p-4"]` looks something up.
    fn visit_computed_member_expression(&mut self, m: &ComputedMemberExpression<'a>) {
        self.visit_expression(&m.object);
        self.with_place(Place::Compared, |w| w.visit_expression(&m.expression));
    }

    fn visit_switch_case(&mut self, c: &SwitchCase<'a>) {
        if let Some(test) = &c.test {
            self.with_place(Place::Compared, |w| w.visit_expression(test));
        }
        self.visit_statements(&c.consequent);
    }

    fn visit_string_literal(&mut self, s: &StringLiteral<'a>) {
        let text = self.inside(s.span);
        self.push(text, s.span.start as usize + 1, self.open_start, self.open_end);
    }

    fn visit_template_literal(&mut self, t: &TemplateLiteral<'a>) {
        let last = t.quasis.len().saturating_sub(1);
        for (i, q) in t.quasis.iter().enumerate() {
            // The parser gives `\n` for the line ends of Windows, and then every place behind one is off.
            self.push(self.slice(q.span), q.span.start as usize, i > 0, i < last);
        }
        for e in &t.expressions {
            self.visit_expression(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(src: &str) -> Facts {
        let f = read(Path::new("a.tsx"), src);
        assert!(!f.failed, "did not parse: {src}");
        f
    }

    fn content(src: &str) -> Content {
        let icons = "import { Trash, Loader2 } from 'lucide-react'; import { FaTrash } from 'react-icons/fa'; import { Heart } from '@phosphor-icons/react';";
        facts(&format!("{icons} export const A = () => {src}")).elements[0].content
    }

    /// The parser leaves out the `\r` in a text over several lines, and every place has to be the one in the file.
    #[test]
    fn a_text_with_the_line_ends_of_windows() {
        for end in ["\n", "\r\n"] {
            let src = ["const A = () => <a className={`", "  flex", "  after:content-['→'] ${more} p-[1rem]", "`}>x</a>;"].join(end);
            let texts: Vec<(String, usize)> = facts(&src).texts.into_iter().map(|t| (t.text, t.start)).collect();
            assert_eq!(texts.len(), 2);
            assert!(texts.iter().all(|(text, start)| src[*start..].starts_with(text.as_str())) && texts[1].0.starts_with(" p-[1rem]"), "{texts:?}");
        }
    }

    #[test]
    fn a_variable_that_is_only_read_is_not_set() {
        let of = |code: &str| facts(&format!("export const paint = () => {code};")).variables;
        assert!(of("getComputedStyle(page).getPropertyValue('--moss')").is_empty());
        assert_eq!(of("page.style.setProperty('--moss', color)").len(), 1);
        assert_eq!(of("page.style.setProperty('--moss', getComputedStyle(page).getPropertyValue('--fern'))").into_iter().collect::<Vec<_>>(), ["--moss"]);
        assert_eq!(of("getComputedStyle(set({ '--fern': color })).getPropertyValue('--moss')").into_iter().collect::<Vec<_>>(), ["--fern"]);
    }

    #[test]
    fn button_content() {
        for (src, want) in [
            ("<button><Trash /></button>", Content::Icon),
            ("<button> <svg/> </button>", Content::Icon),
            ("<button><Trash /> Delete</button>", Content::Text),
            ("<button><Trash /><span className='sr-only'>Delete</span></button>", Content::Text),
            ("<button>{label}</button>", Content::Unknown),
            ("<button>{busy ? <Loader2 /> : <Trash />}</button>", Content::Icon),
            ("<button>{busy ? <Loader2 /> : 'Save'}</button>", Content::Unknown),
            ("<button>{busy && <Loader2 />}</button>", Content::Icon),
            ("<button><Avatar user={u} /></button>", Content::Unknown),
            ("<button><AcmeLogo className='size-5' /></button>", Content::Graphic),
            ("<button><AcmeLogo className='size-5' />{label}</button>", Content::Unknown),
            ("<button><Tile className='size-5'>{label}</Tile></button>", Content::Unknown),
            ("<button><img src='a' alt='Home' /></button>", Content::Text),
            ("<button><img src='a' alt='' /></button>", Content::Icon),
            ("<button></button>", Content::Empty),
            ("<button><item.icon /></button>", Content::Icon),
            // A `<title>` is a name, also when a package makes it. A hidden icon has none.
            ("<button><svg><title>Delete</title></svg></button>", Content::Text),
            ("<button><Trash><title>Delete</title></Trash></button>", Content::Text),
            ("<button><Trash aria-hidden><title>Delete</title></Trash></button>", Content::Icon),
            ("<button><FaTrash title='Delete' /></button>", Content::Text),
            ("<button><FaTrash title={t('delete')} /></button>", Content::Text),
            ("<button><FaTrash title='' /></button>", Content::Icon),
            ("<button><Heart alt='Save' /></button>", Content::Text),
            ("<button><Trash title='Delete' /></button>", Content::Icon),
        ] {
            assert_eq!(content(src), want, "{src}");
        }
    }

    #[test]
    fn class_text_is_found_wherever_it_lives() {
        let src = r#"const s = { paid: "bg-emerald-100" };
const v = cva("base", { variants: { size: { sm: "h-8" } } });
const A = () => <div className={cn("a", on ? "b" : `c-${x} d`, { "e": yes })} style={{ color: "red" }} iconClassName="f" />"#;
        let f = facts(src);
        let get = |t: &str| f.texts.iter().find(|x| x.text == t).unwrap_or_else(|| panic!("missing {t}"));
        assert_eq!(get("bg-emerald-100").place, Place::Property("paid".into()));
        assert_eq!(get("h-8").place, Place::Class);
        for t in ["a", "b", "e"] {
            assert_eq!((get(t).place.clone(), get(t).element), (Place::Class, Some(0)), "{t}");
        }
        assert!(get("c-").open_end && get(" d").open_start);
        assert_eq!(get("red").place, Place::Style("color".into()));
        assert_eq!(get("f").element, None);
        assert!(f.texts.iter().all(|t| src[t.start..].starts_with(&t.text)));
    }

    /// What code looks for is no class, also when it stands between them.
    #[test]
    fn texts_that_are_only_compared() {
        let f = facts(r#"
const A = ({ c }) => <p className={cn(c === "a1" ? "b1" : "", sizes["a2"], c.includes("a3") && "b2", c.replace("a4", "o1"), ["a5"].includes(c) && { "b3": c != "a6" })} />;
const to = (c) => { switch (c) { case "a7": return "o2"; } return "a8" in c ? "o3" + c.indexOf("a9") : c.at("o4"); };"#);
        let with = |start: &str| f.texts.iter().filter(|t| t.text.starts_with(start)).map(|t| t.place.clone()).collect::<Vec<_>>();
        assert_eq!(with("a"), vec![Place::Compared; 9]);
        assert_eq!(with("b"), vec![Place::Class; 3]);
        assert_eq!(with("o"), vec![Place::Other; 4]);
    }

    #[test]
    fn where_a_name_comes_from() {
        let f = facts(r#"
import Photo, { Image as Picture, type Shape } from "acme";
import * as Form from "acme/form";
import type { Kind } from "kinds";
import "acme/styles.css";
const A = () => <Form.Field />;"#);
        let of = |name: &str| f.origin(name).map(|(from, name)| format!("{from} {name}"));
        assert_eq!(of("Photo").as_deref(), Some("acme default"));
        assert_eq!(of("Picture").as_deref(), Some("acme Image"));
        assert_eq!(of("Form.Field").as_deref(), Some("acme/form Field"));
        assert_eq!(of("Picture.Root").as_deref(), Some("acme Image.Root"));
        assert_eq!([of("Shape"), of("Kind"), of("Other")], [None, None, None], "a type is no element");
    }

    #[test]
    fn options_of_a_component() {
        let f = facts(r#"
const look = cva("base", {
  variants: { size: { sm: "h-8", "icon-only": ["h-9", big && "w-9"] }, wide: { true: "w-full" } },
  compoundVariants: [{ size: "sm", class: "p-1" }],
  defaultVariants: { size: "sm", wide: false },
});
interface A { side?: "top" | "end"; label: string }
export type B = Omit<Base, "className"> & { busy?: boolean };
export function C({ side = "top", busy, ...props }: A & B) { return <p className={look({ size: "icon-only" })} {...props} />; }"#);
        let prop = |name: &str, variant| f.props.iter().filter(|p| p.name == name && p.variant == variant).collect::<Vec<_>>();
        let list = |v: &[&str]| Some(v.iter().map(|v| (*v).to_string()).collect::<Vec<_>>());
        assert_eq!((prop("size", true)[0].values.clone(), prop("size", true)[0].default.as_deref()), (list(&["sm", "icon-only"]), Some("sm")));
        assert_eq!((prop("wide", true)[0].values.clone(), prop("wide", true)[0].default.as_deref()), (list(&["true"]), Some("false")));
        assert_eq!(prop("side", false)[0].values, list(&["top", "end"]));
        assert_eq!(prop("side", false)[1].default.as_deref(), Some("top"));
        assert!(!prop("busy", false).is_empty() && prop("className", false).is_empty());
        let classes: Vec<&str> = f.texts.iter().filter(|t| t.place == Place::Class).map(|t| t.text.as_str()).collect();
        assert_eq!(classes, ["base", "h-8", "h-9", "w-9", "w-full", "p-1"]);
    }

    #[test]
    fn family_tree() {
        let f = facts("const A = () => <a><b><c/></b><d/></a>");
        assert_eq!(f.descendants(0).count(), 3);
        assert_eq!(f.descendants(1).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["c"]);
        assert_eq!(f.ancestors(2).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    }
}
