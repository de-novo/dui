//! Owns walking one stylesheet and collecting its rules, selectors and layers into a sheet.

use super::{
    rules::{RegisteredVar, Rule},
    selector_subject::{Selector, Subject, subject},
    sheet::{Sheet, UnparseableStylesheet},
};
use crate::syntax::{File, children, first};
use dui_core::source_model as m;
use dui_css::evaluation::{
    color_scheme_condition, merge_width_condition, split_top_level, width_condition, width_query,
};
use dui_css::properties::affected;
use dui_css::syntax::{
    DottedLayer, LayerTree, is_layer_name, parse_dotted_layer_at, strip_css_comments,
    unrecoverable_errors,
};
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// The selector, layer and condition that apply to a node.
#[derive(Clone)]
struct Scope<'a> {
    selector: &'a str,
    layer: usize,
    layer_name: Option<String>,
    uncertain: bool,
    when: Option<m::Condition>,
}

impl Scope<'_> {
    fn unproven(self) -> Self {
        Self {
            uncertain: true,
            ..self
        }
    }

    fn with_condition(self, condition: m::Condition) -> Self {
        Self {
            when: Some(merge_width_condition(self.when.as_ref(), condition)),
            ..self
        }
    }

    fn in_layer(self, (layer, name): (usize, String)) -> Self {
        Self {
            layer,
            layer_name: Some(name),
            ..self
        }
    }
}

enum WorkItem<'a> {
    Node(Ast<'a>, Scope<'a>),
    /// A rule whose selector starts later than its node.
    TrailingRule(Ast<'a>, usize, Scope<'a>),
    RegisterLayers(Option<String>, Vec<String>),
    EnterLayer(Ast<'a>, String, Scope<'a>),
}

pub(super) struct StylesheetReader<'a, 's> {
    file: &'a File,
    /// Tie and group of this file among sheets whose order is unknown.
    order: (bool, u32),
    sheet: &'s mut Sheet<'a>,
    layers: &'s mut LayerTree,
    error_ranges: Vec<(usize, usize)>,
    pending: Vec<WorkItem<'a>>,
}

impl<'a, 's> StylesheetReader<'a, 's> {
    pub(super) fn new(
        file: &'a File,
        order: (bool, u32),
        sheet: &'s mut Sheet<'a>,
        layers: &'s mut LayerTree,
    ) -> Self {
        Self {
            file,
            order,
            sheet,
            layers,
            error_ranges: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub(super) fn read(mut self) {
        let root = self.file.tree.root_node();
        for error in unrecoverable_errors(&self.file.src, root) {
            self.error_ranges
                .push((error.start_byte(), error.end_byte()));
            self.record_unparseable(
                error,
                "built stylesheet contains syntax the parser could not read",
            );
        }
        self.pending.push(WorkItem::Node(
            root,
            Scope {
                selector: "",
                layer: usize::MAX,
                layer_name: None,
                uncertain: false,
                when: None,
            },
        ));
        while let Some(item) = self.pending.pop() {
            match item {
                WorkItem::RegisterLayers(parent, names) => {
                    for name in names {
                        self.layers.register(parent.as_deref(), &name);
                    }
                }
                WorkItem::EnterLayer(block, name, scope) => {
                    let layer = self.layers.register(scope.layer_name.as_deref(), &name);
                    self.read_node(block, None, scope.in_layer(layer));
                }
                WorkItem::TrailingRule(node, selector_start, scope) => {
                    self.read_node(node, Some(selector_start), scope);
                }
                WorkItem::Node(node, scope) => self.read_node(node, None, scope),
            }
        }
    }

    fn read_node(&mut self, node: Ast<'a>, selector_start: Option<usize>, scope: Scope<'a>) {
        let parts = children(node);
        match node.kind() {
            "stylesheet" | "block" => self.read_block(&parts, &scope),
            "import_statement" => self.read_import(node),
            "media_statement" => self.read_media(&parts, scope),
            "declaration" => self.read_declaration(node, &parts, &scope),
            "keyframes_statement" => {}
            "rule_set" => self.read_rule(node, &parts, selector_start, scope),
            "at_rule" => {
                let keyword = parts.first().map_or("", |part| self.file.text(*part));
                match keyword {
                    "@font-face" => {}
                    "@property" => self.read_registered_property(node),
                    _ if keyword.eq_ignore_ascii_case("@layer") => {
                        self.read_layer(node, &parts, scope);
                    }
                    _ => self.push_unproven(&parts, &scope),
                }
            }
            _ => self.push_unproven(&parts, &scope),
        }
    }

    /// Read `parts` without a proof that their rules apply.
    fn push_unproven(&mut self, parts: &[Ast<'a>], scope: &Scope<'a>) {
        self.pending.extend(
            parts
                .iter()
                .rev()
                .map(|part| WorkItem::Node(*part, scope.clone().unproven())),
        );
    }

    fn read_block(&mut self, parts: &[Ast<'a>], scope: &Scope<'a>) {
        let mut items = Vec::new();
        let mut index = 0;
        while index < parts.len() {
            match parse_dotted_layer_at(&self.file.src, parts, index) {
                Some(DottedLayer::Statement {
                    names,
                    next_index,
                    trailing_rule,
                    ..
                }) => {
                    items.push(WorkItem::RegisterLayers(scope.layer_name.clone(), names));
                    if let Some((rule, selector_start)) = trailing_rule {
                        items.push(WorkItem::TrailingRule(rule, selector_start, scope.clone()));
                    }
                    index = next_index;
                }
                Some(DottedLayer::Block {
                    name,
                    block,
                    next_index,
                    ..
                }) => {
                    items.push(WorkItem::EnterLayer(block, name, scope.clone()));
                    index = next_index;
                }
                None => {
                    items.push(WorkItem::Node(parts[index], scope.clone()));
                    index += 1;
                }
            }
        }
        self.pending.extend(items.into_iter().rev());
    }

    /// A source sheet's imports are module edges. In a built bundle a remote import is
    /// evidence and a local one is a missing part.
    fn read_import(&mut self, node: Ast<'a>) {
        if !self.sheet.complete_bundle {
            return;
        }
        if let Some((url, url_node)) =
            import_url(self.file, node).filter(|(url, _)| remote_import(url))
        {
            self.sheet.diagnostics.push(m::Diagnostic {
                code: "remote-stylesheet-import".into(),
                message: url.into(),
                location: Some(self.file.loc(url_node)),
            });
            return;
        }
        let location = self.file.loc(node);
        let reason = "built stylesheet contains an unbundled local @import";
        self.sheet
            .unparseable_stylesheets
            .push(UnparseableStylesheet {
                path: location.file.clone(),
                reason: reason.into(),
                location: location.clone(),
            });
        self.sheet.diagnostics.push(m::Diagnostic {
            code: "unbundled-stylesheet-import".into(),
            message: reason.into(),
            location: Some(location),
        });
    }

    fn read_media(&mut self, parts: &[Ast<'a>], scope: Scope<'a>) {
        let [query, body] = parts else {
            self.push_unproven(parts, &scope);
            return;
        };
        let query = self.file.text(*query);
        let scope = if let Some(condition) = color_scheme_condition(query) {
            scope.with_condition(condition)
        } else if let Some(width) = self.sheet.viewport_width {
            match width_query(query, width) {
                Some(true) => scope,
                Some(false) => return,
                None => scope.unproven(),
            }
        } else if let Some(condition) = width_condition(query) {
            scope.with_condition(condition)
        } else {
            scope.unproven()
        };
        self.pending.push(WorkItem::Node(*body, scope));
    }

    fn read_declaration(&mut self, node: Ast<'a>, parts: &[Ast<'a>], scope: &Scope<'a>) {
        let file = self.file;
        let Some((name, raw)) = file.text(node).split_once(':') else {
            return;
        };
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let value = raw.trim_end_matches(';').trim();
        let value = value
            .strip_suffix("!important")
            .map_or(value, str::trim_end);
        if matches!(name, "writing-mode" | "-webkit-writing-mode" | "all") {
            self.sheet.horizontal_block = false;
        }
        let is_custom = name.starts_with("--");
        let (order_tied, order_group) = self.order;
        let rule = Rule {
            selectors: scope.selector,
            layer: scope.layer,
            uncertain: scope.uncertain
                || self.has_error_in(node.start_byte(), node.end_byte())
                || (!is_custom && value.is_empty()),
            when: scope.when.clone(),
            name,
            important: parts.iter().any(|part| part.kind() == "important"),
            value,
            fill_context: FILL_FIELDS
                .iter()
                .any(|(property, _)| *property == name)
                .then(|| sibling_fill_context(file, node))
                .flatten(),
            theme_sensitive: false,
            source: m::StyleSource {
                syntax: m::StyleSyntax::Stylesheet,
                text: file.text(node).into(),
                location: file.loc(node),
            },
            cascade_order: usize::MAX,
            order_tied,
            order_group,
        };
        if is_custom {
            self.sheet.custom_rules.entry(name).or_default().push(rule);
        } else {
            for property in affected(name) {
                self.sheet
                    .rules
                    .entry(property)
                    .or_default()
                    .push(rule.clone());
            }
        }
    }

    /// The syntax and inherits descriptors make a registration valid. Keep the inheritance
    /// behavior even without initial-value: an unregistered custom property inherits, while a
    /// registered one often does not.
    fn read_registered_property(&mut self, node: Ast<'a>) {
        let text = self.file.text(node);
        let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) else {
            return;
        };
        let name = text["@property".len()..start].trim();
        if end <= start || !name.starts_with("--") {
            return;
        }
        let mut syntax = false;
        let mut inherits = None;
        let mut initial_value = None;
        for declaration in split_top_level(&text[start + 1..end], ';').unwrap_or_default() {
            let Some((descriptor, value)) = declaration.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match descriptor.trim() {
                "syntax" => syntax = !value.is_empty(),
                "inherits" => {
                    inherits = match value {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    };
                }
                "initial-value" if !value.is_empty() => initial_value = Some(value),
                _ => {}
            }
        }
        if let Some(inherits) = inherits.filter(|_| syntax) {
            self.sheet.registered_vars.insert(
                name,
                RegisteredVar {
                    initial_value,
                    inherits,
                },
            );
        }
    }

    fn read_rule(
        &mut self,
        node: Ast<'a>,
        parts: &[Ast<'a>],
        selector_start: Option<usize>,
        scope: Scope<'a>,
    ) {
        let file = self.file;
        let Some(body) = parts.iter().copied().find(|part| part.kind() == "block") else {
            return;
        };
        let start = selector_start.unwrap_or_else(|| node.start_byte());
        if body.start_byte() <= start {
            return;
        }
        let nested = !scope.selector.is_empty();
        let header_error = self.has_error_in(start, body.start_byte());
        let selector = if let [list, _] = parts
            && selector_start.is_none()
            && list.kind() == "selectors"
            && !list.has_error()
            && !nested
        {
            let text = file.text(*list);
            self.sheet
                .selectors
                .entry(text)
                .or_insert_with(|| parsed_selectors(file, *list));
            text
        } else {
            let text = file.src[start..body.start_byte()].trim();
            if text.is_empty() {
                return;
            }
            self.sheet
                .selectors
                .entry(text)
                .or_insert_with(|| selectors_from_text(text, !nested && !header_error));
            text
        };
        let uncertain =
            scope.uncertain || nested || header_error || self.has_direct_block_error(body);
        self.pending.push(WorkItem::Node(
            body,
            Scope {
                selector,
                uncertain,
                ..scope
            },
        ));
    }

    fn has_direct_block_error(&self, body: Ast<'_>) -> bool {
        body.children(&mut body.walk()).any(|child| {
            (child.is_error() || child.is_missing())
                && self.has_error_in(child.start_byte(), child.end_byte())
        })
    }

    fn read_layer(&mut self, node: Ast<'a>, parts: &[Ast<'a>], scope: Scope<'a>) {
        let body = parts.iter().copied().find(|part| part.kind() == "block");
        let end = body.map_or(node.end_byte(), |body| body.start_byte());
        let header = strip_css_comments(&self.file.src[parts[0].end_byte()..end]);
        let names = header.trim().trim_end_matches(';').trim();
        let parent = scope.layer_name.as_deref();
        let Some(body) = body else {
            for name in names.split(',').map(str::trim) {
                if is_layer_name(name) {
                    self.layers.register(parent, name);
                }
            }
            return;
        };
        let scope = if names.is_empty() {
            let layer = self.layers.register_anonymous(parent);
            scope.in_layer(layer)
        } else if is_layer_name(names) {
            let layer = self.layers.register(parent, names);
            scope.in_layer(layer)
        } else {
            self.record_unparseable(node, "built stylesheet contains an unsupported @layer rule");
            scope.unproven()
        };
        self.pending.push(WorkItem::Node(body, scope));
    }

    fn record_unparseable(&mut self, node: Ast<'_>, reason: &str) {
        let location = self.file.loc(node);
        self.sheet
            .unparseable_stylesheets
            .push(UnparseableStylesheet {
                path: location.file.clone(),
                reason: reason.into(),
                location: location.clone(),
            });
        self.sheet.diagnostics.push(m::Diagnostic {
            code: "unparseable-built-css".into(),
            message: format!("{reason}: {}", location.file),
            location: Some(location),
        });
    }

    fn has_error_in(&self, start: usize, end: usize) -> bool {
        self.error_ranges
            .iter()
            .any(|(error_start, error_end)| *error_start >= start && *error_end <= end)
    }
}

fn parsed_selectors<'a>(file: &'a File, list: Ast<'a>) -> Vec<Selector<'a>> {
    children(list)
        .into_iter()
        .map(|node| Selector {
            text: file.text(node),
            subject: subject(file, node),
        })
        .collect()
}

/// Selectors of a rule whose list has no syntax tree of its own. Only a pseudo-element subject
/// of a readable list is proven.
fn selectors_from_text(text: &str, readable: bool) -> Vec<Selector<'_>> {
    dui_css::split_selector_list(text)
        .into_iter()
        .map(|text| {
            let (ast, _, _) = dui_css::parse_selector(text);
            let is_pseudo_element =
                readable && !ast.parse_error && dui_css::selector_subject_is_pseudo_element(&ast);
            Selector {
                text,
                subject: if is_pseudo_element {
                    Subject::PseudoElement
                } else {
                    Subject::Unknown
                },
            }
        })
        .collect()
}

fn import_url<'a>(f: &'a File, node: Ast<'a>) -> Option<(&'a str, Ast<'a>)> {
    fn quoted<'a>(f: &'a File, node: Ast<'a>) -> Option<(&'a str, Ast<'a>)> {
        children(node)
            .into_iter()
            .find(|part| part.kind() == "string_content")
            .map(|content| (f.text(content), content))
    }

    let part = first(node)?;
    match part.kind() {
        "string_value" => quoted(f, part),
        "call_expression" => {
            let parts = children(part);
            if !parts.first().is_some_and(|name| {
                name.kind() == "function_name" && f.text(*name).eq_ignore_ascii_case("url")
            }) {
                return None;
            }
            let arguments = parts
                .iter()
                .copied()
                .find(|part| part.kind() == "arguments")?;
            for value in children(arguments) {
                match value.kind() {
                    "plain_value" => return Some((f.text(value), value)),
                    "string_value" => return quoted(f, value),
                    _ => {}
                }
            }
            None
        }
        _ => None,
    }
}

fn remote_import(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http:"))
        || url
            .get(..6)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https:"))
}

/// Longhands that together describe the fill layers of one rule, with their context field.
const FILL_FIELDS: [(&str, &str); 6] = [
    ("background-image", "image"),
    ("background-size", "size"),
    ("background-position", "position"),
    ("background-repeat", "repeat"),
    ("background-origin", "origin"),
    ("background-clip", "clip"),
];

/// The fill longhands declared next to `declaration`, when one of them is an image.
fn sibling_fill_context(file: &File, declaration: Ast<'_>) -> Option<String> {
    let mut fields: BTreeMap<&str, String> = BTreeMap::new();
    for node in children(declaration.parent()?) {
        if node.kind() != "declaration" {
            continue;
        }
        let name = first(node).map(|name| file.text(name));
        let Some((_, field)) = FILL_FIELDS
            .iter()
            .find(|(property, _)| Some(*property) == name)
        else {
            continue;
        };
        let Some((_, raw)) = file.text(node).split_once(':') else {
            continue;
        };
        let raw = raw.trim_end_matches(';').trim();
        let raw = raw.strip_suffix("!important").map_or(raw, str::trim_end);
        fields.insert(field, raw.replace(['\x1e', '\x1f'], " "));
    }
    fields.contains_key("image").then(|| {
        fields
            .iter()
            .map(|(name, value)| format!("{name}\x1f{value}"))
            .collect::<Vec<_>>()
            .join("\x1e")
    })
}
