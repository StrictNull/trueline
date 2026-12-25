//! Goes through the code once, and writes down what the rules need.

use super::packages::{ICON_PACKAGES, TITLES, is_of};
use super::{Attr, AttrValue, Content, Element, Facts, Picture, Place, Prop, Text, Wording};
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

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

pub(super) struct Walker<'s> {
    pub(super) src: &'s str,
    pub(super) facts: Facts,
    pub(super) parent: Option<usize>,
    pub(super) place: Place,
    pub(super) element: Option<usize>,
    pub(super) open_start: bool,
    pub(super) open_end: bool,
    pub(super) alone: bool,
    /// In a call that reads a variable, or that takes classes away.
    pub(super) only_reads: bool,
    pub(super) takes_away: bool,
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
    pub(super) fn inside(&self, span: Span) -> &'s str {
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
