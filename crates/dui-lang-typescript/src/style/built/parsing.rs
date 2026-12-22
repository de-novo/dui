//! Owns reading stylesheets into a sheet.

use super::{
    rules::{RegisteredVar, Rule},
    selector_subject::{Selector, Subject, ident, required_subject_class, subject},
    selector_text::required_context_class,
    sheet::{Sheet, ThemeClasses, UnparseableStylesheet},
    theme_dependence::references_dependent_var,
    theme_selectors::{selector_theme_scope, theme_rule_selector},
};
use crate::syntax::{File, children, first};
use dui_core::source_model as m;
use dui_css::evaluation::color_scheme_condition;
use dui_css::evaluation::merge_width_condition;
use dui_css::evaluation::split_top_level;
use dui_css::evaluation::width_condition;
use dui_css::evaluation::width_query;
use dui_css::properties::affected;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

// A sheet's parsed rules never change. Preserve the original first-match
// lookup for repeated IDs, and exclude an ID if any occurrence targets a
// pseudo-element. A missing ID must remain distinct from an excluded one.
fn index_cascade_rules(rules: &[m::BuiltCssRule]) -> BTreeMap<String, Option<usize>> {
    let mut index = BTreeMap::new();
    for (position, rule) in rules.iter().enumerate() {
        if dui_css::rule_targets_pseudo_element(rule) {
            index.insert(rule.id.clone(), None);
        } else {
            index.entry(rule.id.clone()).or_insert(Some(position));
        }
    }
    index
}

pub(crate) fn has_structural_error(f: &File) -> bool {
    dui_css::syntax::has_structural_error(&f.src, f.tree.root_node())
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

fn sibling_fill_context(f: &File, declaration: Ast<'_>) -> Option<String> {
    let block = declaration.parent()?;
    let mut fields: BTreeMap<&str, String> = BTreeMap::new();
    for node in children(block) {
        if node.kind() != "declaration" {
            continue;
        }
        let parts = children(node);
        let Some(name) = parts.first().map(|n| f.text(*n)) else {
            continue;
        };
        let key = match name {
            "background-image" => "image",
            "background-size" => "size",
            "background-position" => "position",
            "background-repeat" => "repeat",
            "background-origin" => "origin",
            "background-clip" => "clip",
            _ => continue,
        };
        let Some((_, raw)) = f.text(node).split_once(':') else {
            continue;
        };
        let raw = raw.trim_end_matches(';').trim();
        let raw = raw
            .strip_suffix("!important")
            .map(str::trim_end)
            .unwrap_or(raw);
        fields.insert(key, raw.replace(['\x1e', '\x1f'], " "));
    }
    if !fields.contains_key("image") {
        return None;
    }
    let mut out = String::new();
    for (name, value) in fields {
        if !out.is_empty() {
            out.push('\x1e');
        }
        out.push_str(name);
        out.push('\x1f');
        out.push_str(&value);
    }
    Some(out)
}

impl<'a> Sheet<'a> {
    pub(super) fn parse(
        files: &[&'a File],
        order: &[(bool, u32)],
        width: Option<u32>,
        root_attribute: Option<(&str, &str)>,
        require_bundle: bool,
        theme_classes: ThemeClasses,
    ) -> Result<Self, String> {
        if files.is_empty() || files.len() != order.len() {
            return Err("built CSS input is empty or missing file order evidence".into());
        }
        let cascade_inputs: Vec<_> = files
            .iter()
            .zip(order.iter())
            .map(
                |(file, (order_tied, order_group))| super::super::cascade::IndependentStylesheet {
                    file: *file,
                    order_tied: *order_tied,
                    order_group: *order_group,
                },
            )
            .collect();
        let cascade = super::super::cascade::parse_independent_files(&cascade_inputs);
        // Parse-time drops are correct per CSS Syntax but never silent: carry each one
        // as a model diagnostic so the expansion output records the evidence.
        let parse_drops = cascade.drops.clone();
        let mut sheet = Self {
            cascade_rules: index_cascade_rules(&cascade.model.rules),
            cascade,
            complete_bundle: require_bundle,
            diagnostics: parse_drops,
            unparseable_stylesheets: vec![],
            display_classes: if require_bundle {
                files
                    .iter()
                    .flat_map(|file| crate::compiled_display::class_rules(file))
                    .collect()
            } else {
                vec![]
            },
            evaluate_width: width.is_some(),
            viewport_width: width,
            document_vars: BTreeMap::new(),
            root_key: root_attribute.map(|(k, _)| k.to_owned()),
            root_value: root_attribute.map(|(_, v)| v.to_owned()),
            horizontal_block: true,
            rules: BTreeMap::new(),
            class_rules: BTreeMap::new(),
            context_class_rules: BTreeMap::new(),
            context_rules: BTreeMap::new(),
            general_rules: BTreeMap::new(),
            custom_rules: BTreeMap::new(),
            custom_class_rules: BTreeMap::new(),
            custom_general_rules: BTreeMap::new(),
            registered_vars: BTreeMap::new(),
            vars: BTreeMap::new(),
            selectors: BTreeMap::from([(
                "",
                vec![Selector {
                    text: "",
                    subject: Subject::Unknown,
                }],
            )]),
            theme_classes,
            dark_vars: BTreeMap::new(),
            light_vars: BTreeMap::new(),
            dark_document_vars: BTreeMap::new(),
            light_document_vars: BTreeMap::new(),
        };
        let mut variable_ranks = BTreeMap::new();
        let mut scoped_variables = std::collections::BTreeSet::new();
        let mut ambiguous_variables = std::collections::BTreeSet::new();
        enum WorkItem<'tree, 'src> {
            Node(
                Ast<'tree>,
                &'src str,
                usize,
                Option<String>,
                bool,
                Option<m::Condition>,
            ),
            RuleWithStart(
                Ast<'tree>,
                usize,
                &'src str,
                usize,
                Option<String>,
                bool,
                Option<m::Condition>,
            ),
            RegisterLayers(Option<String>, Vec<String>),
            EnterLayer(
                Ast<'tree>,
                &'src str,
                Option<String>,
                String,
                bool,
                Option<m::Condition>,
            ),
        }
        let mut layer_tree = dui_css::syntax::LayerTree::default();
        for (file_index, f) in files.iter().copied().enumerate() {
            let root = f.tree.root_node();
            let unrecoverable = dui_css::syntax::unrecoverable_errors(&f.src, root);
            for err_node in &unrecoverable {
                let loc = f.loc(*err_node);
                let reason = "built stylesheet contains syntax the parser could not read";
                sheet.unparseable_stylesheets.push(UnparseableStylesheet {
                    path: loc.file.clone(),
                    reason: reason.into(),
                    location: loc.clone(),
                });
                sheet.diagnostics.push(m::Diagnostic {
                    code: "unparseable-built-css".into(),
                    message: format!("{reason}: {}", loc.file),
                    location: Some(loc),
                });
            }
            let error_ranges: Vec<(usize, usize)> = unrecoverable
                .iter()
                .map(|node| (node.start_byte(), node.end_byte()))
                .collect();
            let (order_tied, order_group) = order[file_index];
            let mut stack: Vec<WorkItem<'_, 'a>> =
                vec![WorkItem::Node(root, "", usize::MAX, None, false, None)];
            let has_error_in = |start: usize, end: usize| -> bool {
                error_ranges
                    .iter()
                    .any(|(err_start, err_end)| *err_start >= start && *err_end <= end)
            };
            while let Some(item) = stack.pop() {
                let (node, selector_start_override, selector, layer, layer_name, uncertain, when) =
                    match item {
                        WorkItem::RegisterLayers(parent_layer, names) => {
                            for name in names {
                                layer_tree.register(parent_layer.as_deref(), &name);
                            }
                            continue;
                        }
                        WorkItem::EnterLayer(
                            block,
                            selector,
                            parent_layer,
                            name,
                            uncertain,
                            when,
                        ) => {
                            let (id, full) = layer_tree.register(parent_layer.as_deref(), &name);
                            (block, None, selector, id, Some(full), uncertain, when)
                        }
                        WorkItem::RuleWithStart(
                            node,
                            start,
                            selector,
                            layer,
                            layer_name,
                            uncertain,
                            when,
                        ) => (
                            node,
                            Some(start),
                            selector,
                            layer,
                            layer_name,
                            uncertain,
                            when,
                        ),
                        WorkItem::Node(node, selector, layer, layer_name, uncertain, when) => {
                            (node, None, selector, layer, layer_name, uncertain, when)
                        }
                    };
                let parts = children(node);
                match node.kind() {
                    "stylesheet" | "block" => {
                        let mut next_items = Vec::new();
                        let mut i = 0usize;
                        while i < parts.len() {
                            if let Some(dotted) =
                                dui_css::syntax::parse_dotted_layer_at(&f.src, &parts, i)
                            {
                                match dotted {
                                    dui_css::syntax::DottedLayer::Statement {
                                        names,
                                        next_index,
                                        trailing_rule,
                                        ..
                                    } => {
                                        next_items.push(WorkItem::RegisterLayers(
                                            layer_name.clone(),
                                            names,
                                        ));
                                        if let Some((rule_node, sel_start)) = trailing_rule {
                                            next_items.push(WorkItem::RuleWithStart(
                                                rule_node,
                                                sel_start,
                                                selector,
                                                layer,
                                                layer_name.clone(),
                                                uncertain,
                                                when.clone(),
                                            ));
                                        }
                                        i = next_index;
                                    }
                                    dui_css::syntax::DottedLayer::Block {
                                        name,
                                        block,
                                        next_index,
                                        ..
                                    } => {
                                        next_items.push(WorkItem::EnterLayer(
                                            block,
                                            selector,
                                            layer_name.clone(),
                                            name,
                                            uncertain,
                                            when.clone(),
                                        ));
                                        i = next_index;
                                    }
                                }
                                continue;
                            }
                            next_items.push(WorkItem::Node(
                                parts[i],
                                selector,
                                layer,
                                layer_name.clone(),
                                uncertain,
                                when.clone(),
                            ));
                            i += 1;
                        }
                        stack.extend(next_items.into_iter().rev());
                    }
                    "import_statement" => {
                        if require_bundle {
                            match import_url(f, node) {
                                Some((url, url_node)) if remote_import(url) => {
                                    sheet.diagnostics.push(m::Diagnostic {
                                        code: "remote-stylesheet-import".into(),
                                        message: url.into(),
                                        location: Some(f.loc(url_node)),
                                    });
                                }
                                _ => {
                                    let loc = f.loc(node);
                                    let reason =
                                        "built stylesheet contains an unbundled local @import";
                                    sheet.unparseable_stylesheets.push(UnparseableStylesheet {
                                        path: loc.file.clone(),
                                        reason: reason.into(),
                                        location: loc.clone(),
                                    });
                                    sheet.diagnostics.push(m::Diagnostic {
                                        code: "unbundled-stylesheet-import".into(),
                                        message: reason.into(),
                                        location: Some(loc),
                                    });
                                }
                            }
                        }
                    }
                    "media_statement" => {
                        if let [query, body] = parts.as_slice() {
                            if let Some(condition) = color_scheme_condition(f.text(*query)) {
                                let condition = merge_width_condition(when.as_ref(), condition);
                                stack.push(WorkItem::Node(
                                    *body,
                                    selector,
                                    layer,
                                    layer_name,
                                    uncertain,
                                    Some(condition),
                                ));
                                continue;
                            }
                            let matches = width.and_then(|w| width_query(f.text(*query), w));
                            if width.is_some() {
                                if matches != Some(false) {
                                    stack.push(WorkItem::Node(
                                        *body,
                                        selector,
                                        layer,
                                        layer_name,
                                        uncertain || matches.is_none(),
                                        when.clone(),
                                    ));
                                }
                            } else if let Some(condition) = width_condition(f.text(*query)) {
                                let condition = merge_width_condition(when.as_ref(), condition);
                                stack.push(WorkItem::Node(
                                    *body,
                                    selector,
                                    layer,
                                    layer_name,
                                    uncertain,
                                    Some(condition),
                                ));
                            } else {
                                stack.push(WorkItem::Node(
                                    *body,
                                    selector,
                                    layer,
                                    layer_name,
                                    true,
                                    when.clone(),
                                ));
                            }
                        } else {
                            stack.extend(parts.into_iter().rev().map(|p| {
                                WorkItem::Node(
                                    p,
                                    selector,
                                    layer,
                                    layer_name.clone(),
                                    true,
                                    when.clone(),
                                )
                            }));
                        }
                    }
                    "declaration" => {
                        let Some((prop_raw, raw)) = f.text(node).split_once(':') else {
                            continue;
                        };
                        let prop = prop_raw.trim();
                        if prop.is_empty() {
                            continue;
                        }
                        let decl_uncertain =
                            uncertain || has_error_in(node.start_byte(), node.end_byte());
                        let important = parts.iter().any(|p| p.kind() == "important");
                        let value = raw.trim_end_matches(';').trim();
                        let value = value
                            .strip_suffix("!important")
                            .map(str::trim_end)
                            .unwrap_or(value);
                        let decl_uncertain =
                            decl_uncertain || (!prop.starts_with("--") && value.is_empty());
                        if matches!(prop, "writing-mode" | "-webkit-writing-mode" | "all") {
                            sheet.horizontal_block = false;
                        }
                        if prop.starts_with("--") {
                            sheet.custom_rules.entry(prop).or_default().push(Rule {
                                selectors: selector,
                                layer,
                                uncertain: decl_uncertain,
                                when: when.clone(),
                                important,
                                name: prop,
                                value,
                                fill_context: None,
                                theme_sensitive: false,
                                source: m::StyleSource {
                                    syntax: m::StyleSyntax::Stylesheet,
                                    text: f.text(node).into(),
                                    location: f.loc(node),
                                },
                                cascade_order: usize::MAX,
                                order_tied,
                                order_group,
                            });
                            let root = selector.split(',').map(str::trim).any(|s| s == ":root")
                                && selector
                                    .split(',')
                                    .map(str::trim)
                                    .all(|s| matches!(s, ":root" | ":host"));
                            let root_value = root_attribute.and_then(|(key, value)| {
                                let (name, raw) = selector
                                    .strip_prefix(":root[")?
                                    .strip_suffix(']')?
                                    .split_once('=')?;
                                let raw = raw
                                    .strip_prefix('"')
                                    .and_then(|v| v.strip_suffix('"'))
                                    .or_else(|| {
                                        raw.strip_prefix('\'').and_then(|v| v.strip_suffix('\''))
                                    })
                                    .unwrap_or(raw);
                                (name == key && ident(raw)).then_some(raw == value)
                            });
                            if let Some((key, selected)) = root_attribute
                                && let Some((attr, raw)) = selector
                                    .strip_prefix('[')
                                    .and_then(|s| s.strip_suffix(']'))
                                    .and_then(|s| s.split_once('='))
                                && attr == key
                                && ident(raw.trim_matches(['"', '\'']))
                                && raw.trim_matches(['"', '\'']) != selected
                            {
                                scoped_variables.insert(prop);
                                continue;
                            }
                            if root_value == Some(false) {
                                continue;
                            }
                            if root_attribute.is_some()
                                && (root || root_value == Some(true))
                                && !important
                                && !decl_uncertain
                            {
                                let rank = (layer, root_value == Some(true));
                                if variable_ranks
                                    .get(prop)
                                    .is_none_or(|previous| rank >= *previous)
                                {
                                    variable_ranks.insert(prop, rank);
                                    sheet.vars.insert(prop, Some(value));
                                }
                            } else if root_attribute.is_some() {
                                ambiguous_variables.insert(prop);
                            } else if root && !decl_uncertain && !important {
                                sheet.vars.insert(prop, Some(value));
                            } else if selector
                                .split(',')
                                .map(str::trim)
                                .any(|s| s.starts_with(":root["))
                            {
                                ambiguous_variables.insert(prop);
                            } else {
                                sheet.vars.entry(prop).or_insert(None);
                            }
                        } else {
                            for property in affected(prop) {
                                sheet.rules.entry(property).or_default().push(Rule {
                                    selectors: selector,
                                    layer,
                                    uncertain: decl_uncertain,
                                    important,
                                    when: when.clone(),
                                    name: prop,
                                    value,
                                    fill_context: if matches!(
                                        prop,
                                        "background-image"
                                            | "background-size"
                                            | "background-position"
                                            | "background-repeat"
                                            | "background-origin"
                                            | "background-clip"
                                    ) {
                                        sibling_fill_context(f, node)
                                    } else {
                                        None
                                    },
                                    theme_sensitive: false,
                                    source: m::StyleSource {
                                        syntax: m::StyleSyntax::Stylesheet,
                                        text: f.text(node).into(),
                                        location: f.loc(node),
                                    },
                                    cascade_order: usize::MAX,
                                    order_tied,
                                    order_group,
                                });
                            }
                        }
                    }
                    "keyframes_statement" => {}
                    "at_rule" if parts.first().is_some_and(|p| f.text(*p) == "@font-face") => {}
                    "at_rule" if parts.first().is_some_and(|p| f.text(*p) == "@property") => {
                        // The syntax and inherits descriptors make a registration valid. Keep the
                        // inheritance behavior even without initial-value: an unregistered
                        // custom property inherits, while a registered one often does not.
                        let text = f.text(node);
                        if let Some(body_start) = text.find('{')
                            && let Some(body_end) = text.rfind('}')
                            && body_end > body_start
                        {
                            let name = text["@property".len()..body_start].trim();
                            if name.starts_with("--") {
                                let mut syntax = false;
                                let mut inherits = None;
                                let mut initial_value = None;
                                for declaration in
                                    split_top_level(&text[body_start + 1..body_end], ';')
                                        .unwrap_or_default()
                                {
                                    let Some((property, value)) = declaration.split_once(':')
                                    else {
                                        continue;
                                    };
                                    match property.trim() {
                                        "syntax" => syntax = !value.trim().is_empty(),
                                        "inherits" => {
                                            inherits = match value.trim() {
                                                "true" => Some(true),
                                                "false" => Some(false),
                                                _ => None,
                                            };
                                        }
                                        "initial-value" => {
                                            let value = value.trim();
                                            if !value.is_empty() {
                                                initial_value = Some(value);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                if syntax && let Some(inherits) = inherits {
                                    sheet.registered_vars.insert(
                                        name,
                                        RegisteredVar {
                                            initial_value,
                                            inherits,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    "rule_set" => {
                        let Some(body) = parts.iter().copied().find(|p| p.kind() == "block") else {
                            continue;
                        };
                        let sel_start =
                            selector_start_override.unwrap_or_else(|| node.start_byte());
                        if body.start_byte() <= sel_start {
                            continue;
                        }
                        let nested = !selector.is_empty();
                        let header_error = has_error_in(sel_start, body.start_byte());
                        let direct_block_error = {
                            let mut cursor = body.walk();
                            body.children(&mut cursor).any(|raw_child| {
                                (raw_child.is_error() || raw_child.is_missing())
                                    && has_error_in(raw_child.start_byte(), raw_child.end_byte())
                            })
                        };
                        let rule_uncertain =
                            uncertain || nested || header_error || direct_block_error;
                        if selector_start_override.is_none()
                            && let [selectors, _] = parts.as_slice()
                            && selectors.kind() == "selectors"
                            && !selectors.has_error()
                            && !nested
                        {
                            let sel_text = f.text(*selectors);
                            sheet.selectors.entry(sel_text).or_insert_with(|| {
                                children(*selectors)
                                    .into_iter()
                                    .map(|node| Selector {
                                        text: f.text(node),
                                        subject: subject(f, node),
                                    })
                                    .collect()
                            });
                            stack.push(WorkItem::Node(
                                body,
                                sel_text,
                                layer,
                                layer_name,
                                rule_uncertain,
                                when.clone(),
                            ));
                        } else {
                            let sel_text = f.src[sel_start..body.start_byte()].trim();
                            if sel_text.is_empty() {
                                continue;
                            }
                            sheet.selectors.entry(sel_text).or_insert_with(|| {
                                dui_css::split_selector_list(sel_text)
                                    .into_iter()
                                    .map(|part| {
                                        let (ast, _, _) = dui_css::parse_selector(part);
                                        let subj = if !nested
                                            && !header_error
                                            && !ast.parse_error
                                            && dui_css::selector_subject_is_pseudo_element(&ast)
                                        {
                                            Subject::PseudoElement
                                        } else {
                                            Subject::Unknown
                                        };
                                        Selector {
                                            text: part,
                                            subject: subj,
                                        }
                                    })
                                    .collect()
                            });
                            stack.push(WorkItem::Node(
                                body,
                                sel_text,
                                layer,
                                layer_name,
                                rule_uncertain,
                                when.clone(),
                            ));
                        }
                    }
                    "at_rule"
                        if parts
                            .first()
                            .is_some_and(|p| f.text(*p).eq_ignore_ascii_case("@layer")) =>
                    {
                        let body = parts.iter().copied().find(|p| p.kind() == "block");
                        let end = body.map_or(node.end_byte(), |p| p.start_byte());
                        let stripped =
                            dui_css::syntax::strip_css_comments(&f.src[parts[0].end_byte()..end]);
                        let names = stripped.trim().trim_end_matches(';').trim();
                        if let Some(body) = body {
                            if names.is_empty() {
                                let (id, full) =
                                    layer_tree.register_anonymous(layer_name.as_deref());
                                stack.push(WorkItem::Node(
                                    body,
                                    selector,
                                    id,
                                    Some(full),
                                    uncertain,
                                    when.clone(),
                                ));
                            } else if dui_css::syntax::is_layer_name(names) {
                                let (id, full) = layer_tree.register(layer_name.as_deref(), names);
                                stack.push(WorkItem::Node(
                                    body,
                                    selector,
                                    id,
                                    Some(full),
                                    uncertain,
                                    when.clone(),
                                ));
                            } else {
                                let loc = f.loc(node);
                                let reason = "built stylesheet contains an unsupported @layer rule";
                                sheet.unparseable_stylesheets.push(UnparseableStylesheet {
                                    path: loc.file.clone(),
                                    reason: reason.into(),
                                    location: loc.clone(),
                                });
                                sheet.diagnostics.push(m::Diagnostic {
                                    code: "unparseable-built-css".into(),
                                    message: format!("{reason}: {}", loc.file),
                                    location: Some(loc),
                                });
                                stack.push(WorkItem::Node(
                                    body,
                                    selector,
                                    layer,
                                    layer_name,
                                    true,
                                    when.clone(),
                                ));
                            }
                        } else {
                            for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                                if dui_css::syntax::is_layer_name(name) {
                                    layer_tree.register(layer_name.as_deref(), name);
                                }
                            }
                        }
                    }
                    _ => {
                        let unknown = uncertain || !matches!(node.kind(), "stylesheet" | "block");
                        stack.extend(parts.into_iter().rev().map(|p| {
                            WorkItem::Node(
                                p,
                                selector,
                                layer,
                                layer_name.clone(),
                                unknown,
                                when.clone(),
                            )
                        }));
                    }
                }
            }
        }
        let layer_ranks = layer_tree.post_order_ranks();
        for rules in sheet
            .rules
            .values_mut()
            .chain(sheet.custom_rules.values_mut())
        {
            let mut tied_first = BTreeMap::new();
            for (index, rule) in rules.iter().enumerate() {
                if rule.order_tied {
                    tied_first.entry(rule.order_group).or_insert(index);
                }
            }
            for (index, rule) in rules.iter_mut().enumerate() {
                if rule.layer != usize::MAX
                    && let Some(&rank) = layer_ranks.get(rule.layer)
                {
                    rule.layer = rank;
                }
                rule.cascade_order = if rule.order_tied {
                    tied_first.get(&rule.order_group).copied().unwrap_or(index)
                } else {
                    index
                };
            }
        }
        for (property, rules) in &sheet.rules {
            for (index, rule) in rules.iter().enumerate() {
                let selectors = &sheet.selectors[rule.selectors];
                let mut subject_keyed = BTreeSet::new();
                let mut context_keyed = BTreeSet::new();
                let mut subject_only = true;
                let mut context_only = true;
                for selector in selectors {
                    // Document-root and theme exceptions can deliberately bypass a missing
                    // subject class in apply_property. Keep those rules in the always-scanned
                    // set rather than letting an index hide them.
                    let exception = selector.text.starts_with("html[")
                        || selector.text.starts_with(":root[")
                        || selector_theme_scope(selector.text).is_some();
                    if exception {
                        subject_only = false;
                        context_only = false;
                    } else if let Some(class) = required_subject_class(&selector.subject) {
                        subject_keyed.insert(class.to_owned());
                        context_only = false;
                    } else if let Some(class) = required_context_class(selector.text) {
                        context_keyed.insert(class);
                        subject_only = false;
                    } else {
                        subject_only = false;
                        context_only = false;
                    }
                }
                if context_only && !context_keyed.is_empty() {
                    sheet
                        .context_rules
                        .entry(*property)
                        .or_default()
                        .push(index);
                    for class in context_keyed {
                        sheet
                            .context_class_rules
                            .entry(*property)
                            .or_default()
                            .entry(class)
                            .or_default()
                            .push(index);
                    }
                } else if subject_only && !subject_keyed.is_empty() {
                    for class in subject_keyed {
                        sheet
                            .class_rules
                            .entry(*property)
                            .or_default()
                            .entry(class)
                            .or_default()
                            .push(index);
                    }
                } else {
                    sheet
                        .general_rules
                        .entry(*property)
                        .or_default()
                        .push(index);
                }
            }
        }
        for (name, rules) in &sheet.custom_rules {
            for (index, rule) in rules.iter().enumerate() {
                let selectors = &sheet.selectors[rule.selectors];
                let mut keyed = std::collections::BTreeSet::new();
                let mut general = false;
                for selector in selectors {
                    if let Some(class) = required_subject_class(&selector.subject) {
                        keyed.insert(class.to_owned());
                    } else {
                        general = true;
                    }
                }
                if general {
                    sheet
                        .custom_general_rules
                        .entry(*name)
                        .or_default()
                        .push(index);
                } else {
                    for class in keyed {
                        sheet
                            .custom_class_rules
                            .entry(*name)
                            .or_default()
                            .entry(class)
                            .or_default()
                            .push(index);
                    }
                }
            }
        }
        for name in ambiguous_variables {
            sheet.vars.insert(name, None);
        }
        let document_vars = sheet.document_custom_vars(None);
        let dark_document_vars = sheet.document_custom_vars(Some(m::ColorScheme::Dark));
        let light_document_vars = sheet.document_custom_vars(Some(m::ColorScheme::Light));
        let names: BTreeSet<_> = document_vars
            .keys()
            .chain(dark_document_vars.keys())
            .chain(light_document_vars.keys())
            .copied()
            .collect();
        sheet.dark_vars = names
            .iter()
            .filter(|name| {
                document_vars.get(**name).copied().unwrap_or(None)
                    != dark_document_vars.get(**name).copied().unwrap_or(None)
            })
            .map(|name| {
                (
                    *name,
                    dark_document_vars.get(*name).copied().unwrap_or(None),
                )
            })
            .collect();
        sheet.light_vars = names
            .iter()
            .filter(|name| {
                document_vars.get(**name).copied().unwrap_or(None)
                    != light_document_vars.get(**name).copied().unwrap_or(None)
            })
            .map(|name| {
                (
                    *name,
                    light_document_vars.get(*name).copied().unwrap_or(None),
                )
            })
            .collect();
        sheet.vars = document_vars.clone();
        sheet.document_vars = document_vars.clone();
        let theme_evidence = sheet.custom_rules.values().flatten().any(|rule| {
            rule.when
                .as_ref()
                .is_some_and(|when| when.color_scheme.is_some())
                || (sheet.theme_classes.dark && theme_rule_selector(rule.selectors, "dark"))
                || (sheet.theme_classes.light && theme_rule_selector(rule.selectors, "light"))
        });
        sheet.dark_document_vars = if theme_evidence {
            dark_document_vars
        } else {
            BTreeMap::new()
        };
        sheet.light_document_vars = if theme_evidence {
            light_document_vars
        } else {
            BTreeMap::new()
        };
        let mut dependent: BTreeSet<String> = sheet
            .dark_vars
            .keys()
            .chain(sheet.light_vars.keys())
            .map(|name| (*name).to_owned())
            .collect();
        loop {
            let mut added = Vec::new();
            for (name, value) in sheet
                .vars
                .iter()
                .chain(sheet.dark_vars.iter())
                .chain(sheet.light_vars.iter())
            {
                if dependent.contains(*name) {
                    continue;
                }
                if value.is_some_and(|value| references_dependent_var(value, &dependent)) {
                    added.push((*name).to_owned());
                }
            }
            for (name, rules) in &sheet.custom_rules {
                if dependent.contains(*name) {
                    continue;
                }
                if rules
                    .iter()
                    .any(|rule| references_dependent_var(rule.value, &dependent))
                {
                    added.push((*name).to_owned());
                }
            }
            if added.is_empty() {
                break;
            }
            dependent.extend(added);
        }
        for rules in sheet.rules.values_mut() {
            for rule in rules {
                rule.theme_sensitive = references_dependent_var(rule.value, &dependent);
            }
        }
        Ok(sheet)
    }
}

#[cfg(test)]
mod tests {
    use crate::style::built::{
        Sheet, ThemeClasses,
        test_support::{apply_built, resolved_color},
    };

    #[test]
    fn cascade_index_preserves_first_match_and_excludes_pseudo_ids_in_either_order() {
        let mut parser = tree_sitter::Parser::new();
        let file = crate::syntax::parse_file(
            "bundle.css",
            ".card { width: 12px } .card::before { width: 32px }".to_owned(),
            &mut parser,
        )
        .expect("parse");
        let sheet = Sheet::new(&file, None, None, ThemeClasses::default()).expect("sheet");
        let rules = &sheet.cascade.model.rules;
        let [element, pseudo] = rules.as_slice() else {
            panic!("expected an element rule and a pseudo-element rule");
        };
        assert_eq!(sheet.cascade_rules.get(&element.id), Some(&Some(0)));
        assert_eq!(sheet.cascade_rules.get(&pseudo.id), Some(&None));
        assert!(!sheet.cascade_rules.contains_key("missing"));

        let mut repeated = pseudo.clone();
        repeated.id.clone_from(&element.id);
        for pair in [
            [element.clone(), repeated.clone()],
            [repeated, element.clone()],
        ] {
            assert_eq!(super::index_cascade_rules(&pair)[&element.id], None);
        }
        let duplicates = [element.clone(), element.clone()];
        assert_eq!(
            super::index_cascade_rules(&duplicates)[&element.id],
            Some(0)
        );
    }

    fn parse_built(
        css: &str,
    ) -> (
        bool,
        Vec<super::UnparseableStylesheet>,
        Vec<super::m::Diagnostic>,
    ) {
        let mut parser = tree_sitter::Parser::new();
        let file =
            crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser).expect("parse");
        let structural = super::has_structural_error(&file);
        let sheet = Sheet::new(&file, None, None, ThemeClasses::default())
            .expect("built CSS parsing must never abort");
        (
            structural,
            sheet.unparseable_stylesheets().to_vec(),
            sheet.diagnostics().to_vec(),
        )
    }

    fn assert_recovers(cases: &[&str]) {
        for css in cases {
            let (structural, unreadable, _) = parse_built(css);
            assert!(
                !structural && unreadable.is_empty(),
                "expected clean recovery for: {css} (structural={structural}, unreadable={unreadable:?})"
            );
        }
    }

    fn assert_parse_error(cases: &[&str]) {
        for css in cases {
            let (structural, unreadable, diags) = parse_built(css);
            assert!(
                structural
                    && !unreadable.is_empty()
                    && diags.iter().any(|d| d.code == "unparseable-built-css"),
                "expected non-fatal unparseable marker for: {css} (structural={structural}, unreadable={unreadable:?}, diags={diags:?})"
            );
        }
    }

    #[test]
    fn recovers_named_container_queries() {
        assert_recovers(&[
            "@container status (width>=88px){.note{display:block}}.card{color:#123456}",
            "@container sidebar (min-width: 400px){.note{display:block}}",
            "@container --panel-box (width>=88px) and (height>=40px){.note{display:block}}",
            "@container _card_1 not (width>=88px){.note{display:block}}",
            "@container content (width>=88px){.note{display:block}}",
            "@container content (min-width: 1px){.note{display:block}}",
        ]);
        assert_parse_error(&[
            "@container none (width>=88px){.note{display:block}}",
            "@container NONE (width>=88px){.note{display:block}}",
            "@container and (width>=88px){.note{display:block}}",
            "@container or (width>=88px){.note{display:block}}",
            "@container 123 (width>=88px){.note{display:block}}",
            "@container status(width>=88px){.note{display:block}}",
            "@container status (width>=88px{.note{display:block}}",
            "@foo status (width>=88px){.note{display:block}}",
            "@media status (width>=88px){.note{display:block}}",
        ]);
    }

    #[test]
    fn recovers_unquoted_url_declarations() {
        assert_recovers(&[
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}.card{color:#112233}",
            "@font-face{src:url(../media/font-abc123.woff2) format('woff2')}",
            "@font-face{src:local(\"Sans\"),url(../media/a.woff2)format(\"woff2\"),url(../../media/b.woff)format(\"woff\")}",
            ".icon{background-image:url(../media/icon-a.svg)}.card{padding:8px}",
            ".icon{background-image:url(../media/icon-a.svg);color:#112233}",
            ".icon{background-image:url(./icon-b.svg)}",
            ".icon{background-image:url(../icon-c.svg) !important}",
            ".icon{background-image:url( ../icon-d.svg )}",
            // CSS Syntax Level 3: `;` is an ordinary code point inside an unquoted url-token,
            // so a browser reads this declaration as valid.
            ".icon{background-image:url(../media/icon-a.svg;)}",
            // Token-level valid; only the value or descriptor grammar is wrong, which the
            // syntax pass does not judge (the quoted forms behave the same).
            "@font-face{src:url(\"../media/font.woff2\")bogus(\"woff2\")}",
            "@font-face{src:url(../media/font.woff2)bogus(\"woff2\")}",
            ".a{background-image:url(\"../media/icon.svg\") color:red}",
            ".a{background-image:url(../media/icon.svg) color:red}",
        ]);
        assert_parse_error(&[
            ".icon{background-image:url(../media/icon-a.svg}",
            ".icon{background-image:url(../media/icon-a.svg;color:red}",
            "@font-face{src:url(../media/font.woff2)format(\"woff2\"}",
            "@font-face{src:url(../media/font.woff2)format(\"woff2\";font-weight:400}",
            ".icon{background-image:url(../media/icon-a.svg))}",
            ".icon{background-image:url(../media/icon-a.svg);)}",
            ".icon{background-image:url (../media/icon-a.svg)}",
            ".a{color:red)format(\"woff2\")}",
            ".a{color:red;)}",
            ".a{color:foo(../media/icon.svg)}",
            ".a{background-image:url(\"../media/icon.svg\"}",
            ".a{background-image:url(\"../media/icon.svg\") )}",
        ]);
    }

    #[test]
    fn recovers_empty_var_fallbacks() {
        assert_recovers(&[
            ".x{transform:var(--tw-rotate-x, ) var(--tw-rotate-y, )}",
            ".x{color:var(--missing, )}",
        ]);
    }

    #[test]
    fn recovers_non_ascii_codepoints_inside_escaped_class_names() {
        assert_recovers(&[".after\\:content-\\[\\'−\\'\\]:after{content:var(--tw-content)}"]);
    }

    #[test]
    fn recovers_attribute_case_sensitivity_flags() {
        assert_recovers(&[
            ".prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}ol[type=a s]{list-style-type:lower-alpha}",
            "ol[type=\"a\" i]{color:#112233}",
            "ol[type=\"a\"i]{color:#112233}",
            "ol[type=A S]{color:#445566}",
            "ol[class*=item I]{color:#778899}",
        ]);
        assert_parse_error(&[
            "ol[type=A bogus]{color:red}",
            "ol[type=A s s]{color:red}",
            "ol[type s]{color:red}",
            "ol[type=A s{color:red}",
        ]);
    }

    #[test]
    fn recovers_escaped_space_in_not_attribute_selector() {
        assert_recovers(&[
            ".box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.card{color:#123456}",
            ":not([class*=\\ h-]){height:10px}",
            ".a:not([class*=\\ h-]) .b{height:10px}",
            ".a:not([class*=\\ h-]),.b{height:10px}",
            ".a:not([data-tag=\\ lead]){height:10px}",
            ".a:not([class*=\\20 h-]){height:10px}",
        ]);
        assert_parse_error(&[
            ".a]){color:red}",
            ".a:hover]){color:red}",
            ".a:not(.b)]){color:red}",
            ".a:not([class*=\\ h-){height:10px}",
            ".a:not([class*=\\ h-]{height:10px}",
            ".a:not([class*=\\ h-])]){height:10px}",
            ".a:not([class*=\\ h-;]){height:10px}",
        ]);
    }

    #[test]
    fn skips_remote_imports_and_records_diagnostics() {
        for (css, url, start, column) in [
            (
                "@import \"https://cdn.example.com/font.css\";.card{color:#123456}",
                "https://cdn.example.com/font.css",
                9,
                10,
            ),
            (
                "@import url(http://cdn.example.com/font.css);.card{color:#123456}",
                "http://cdn.example.com/font.css",
                12,
                13,
            ),
        ] {
            let mut parser = tree_sitter::Parser::new();
            let file = crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser)
                .expect("parse");
            let sheet = Sheet::new(&file, None, None, ThemeClasses::default())
                .expect("remote import must not reject the bundle");
            assert_eq!(sheet.diagnostics().len(), 1);
            let diagnostic = &sheet.diagnostics()[0];
            assert_eq!(diagnostic.code, "remote-stylesheet-import");
            assert_eq!(diagnostic.message, url);
            let location = diagnostic.location.as_ref().expect("import location");
            assert_eq!(location.file, "bundle.css");
            assert_eq!(location.line, 1);
            assert_eq!(location.column, column);
            assert_eq!(location.start, start);
        }
    }

    #[test]
    fn recovers_escaped_attribute_in_functional_pseudo_classes() {
        assert_recovers(&[
            ":where([class^=ui-],[class*=\\ ui-]),:where([class^=ui-],[class*=\\ ui-]):before,:where([class^=ui-],[class*=\\ ui-]):after{box-sizing:border-box}",
            ":is([class^=ui-],[class*=\\ ui-]){color:#123456}",
            ":has([class*=\\ ui-]){color:#123456}",
        ]);
    }

    #[test]
    fn recovers_grid_named_line_lists_and_bracketed_declaration_values() {
        assert_recovers(&[
            ".grid{grid-template-columns:[main-start sidebar-end] 1fr [main-end]}",
            ".track::-webkit-slider-runnable-track{border:1px solid [object Object];cursor:pointer}",
        ]);
        let el = apply_built(
            ".x{border:1px solid [object Object];color:#123456}",
            "export function A() { return <div className=\"x\" />; }",
            "div",
            Some("x"),
        );
        assert_eq!(
            resolved_color(&el),
            Some(dui_core::source_model::StyleValue::Color {
                value: "#123456".into(),
                css: None,
            })
        );
    }

    #[test]
    fn css_nesting_does_not_leak_nested_selector_as_top_level() {
        let el = apply_built(
            ".parent{.child{color:#ff0000}}",
            "export function A() { return <span className=\"child\" />; }",
            "span",
            Some("child"),
        );
        assert!(
            !matches!(
                resolved_color(&el),
                Some(dui_core::source_model::StyleValue::Color { .. })
            ),
            "nested rule must not resolve as a top-level .child match: {:?}",
            el.style
        );
    }

    #[test]
    fn scope_starting_style_and_modern_color_functions_never_abort() {
        assert_recovers(&[
            "@scope(:root:not([data-theme=light])) to ([data-theme=light]){.x{color:#112233}}",
            "@starting-style{.x{opacity:0}}",
            "@supports (color:oklch(from red l c h)){.x{color:oklch(from red l c h)}}",
            ".x{color:color-mix(in oklch,#fff 50%,#000);background:light-dark(#fff,#000)}",
        ]);
    }

    #[test]
    fn records_broken_rules_declarations_and_unbundled_imports_without_aborting() {
        assert_parse_error(&[
            ".card{color:#123456",
            ".card{color:}",
            "@container status (width>=88px){.note{color:}}",
            ".card{color:#123456;broken}",
        ]);
        for css in [
            "@import \"./missing.css\";@container status (width>=88px){.note{display:block}}",
            "@import url('../missing.css');.card{color:#123456}",
        ] {
            let (_, unreadable, diags) = parse_built(css);
            assert!(
                !unreadable.is_empty()
                    && diags
                        .iter()
                        .any(|d| d.code == "unbundled-stylesheet-import"),
                "expected non-fatal unbundled import marker for: {css}"
            );
        }
    }
}
