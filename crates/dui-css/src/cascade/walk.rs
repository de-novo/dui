//! Walks a stylesheet's syntax tree: at-rules, nested rules and style rules.

use super::block::{emit_block_declarations, emit_declarations};
use super::container::condition::container_condition;
use super::keyframes;
use super::media::media_condition;
use super::namespace::namespace_statement;
use super::nesting::nested_selector;
use super::registration::property_registration;
use super::table::{Context, WalkState};
use crate::source::{Stylesheet, children};
use crate::supports::{SupportFact, evaluate_supports};
use crate::syntax::{DottedLayer, is_layer_name, parse_dotted_layer_at, strip_css_comments};
use tree_sitter::Node as Ast;

fn walk_children<S: Stylesheet + ?Sized>(
    file: &S,
    kids: &[Ast<'_>],
    context: &Context,
    state: &mut WalkState<'_>,
    stylesheet_root: bool,
) {
    let mut i = 0usize;
    while i < kids.len() {
        if stylesheet_root {
            state.begin_sheet_for_byte(kids[i].start_byte());
        }
        if let Some(dotted) = parse_dotted_layer_at(file.src(), kids, i) {
            if stylesheet_root {
                state.namespace_closed = true;
            }
            i = walk_dotted_layer(file, dotted, context, state);
            continue;
        }
        if stylesheet_root && !namespace_position_is_preserved(file, kids[i]) {
            state.namespace_closed = true;
        }
        walk(file, kids[i], context, state);
        i += 1;
    }
}

/// Whether a top-level node may precede `@namespace` without making it misplaced.
/// CSS Namespaces 3 §3.1 allows only `@charset` and `@import` before it; comments are
/// ignored by CSS syntax. Other at-rules and style rules close the namespace position.
fn namespace_position_is_preserved<S: Stylesheet + ?Sized>(file: &S, node: Ast<'_>) -> bool {
    if matches!(
        node.kind(),
        "charset_statement" | "import_statement" | "namespace_statement" | "comment"
    ) {
        return true;
    }
    if !matches!(node.kind(), "at_rule" | "postcss_statement") {
        return false;
    }
    let keyword = file
        .text(node)
        .trim_start()
        .split(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
        .next()
        .unwrap_or("");
    matches!(
        keyword.to_ascii_lowercase().as_str(),
        "@charset" | "@import" | "@namespace"
    )
}

/// Walk the dotted `@layer` rule reassembled by the parser and return the index after it.
fn walk_dotted_layer<S: Stylesheet + ?Sized>(
    file: &S,
    dotted: DottedLayer<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) -> usize {
    match dotted {
        DottedLayer::Statement {
            names,
            next_index,
            trailing_rule,
            ..
        } => {
            for name in names {
                state.layers.register(context.layer.as_deref(), &name);
            }
            if let Some((rule_node, selector_start)) = trailing_rule {
                rule_set_with_start(file, rule_node, selector_start, context, state);
            }
            next_index
        }
        DottedLayer::Block {
            name,
            block,
            next_index,
            ..
        } => {
            let (_, full) = state.layers.register(context.layer.as_deref(), &name);
            let mut nested = context.clone();
            nested.layer = Some(full);
            walk(file, block, &nested, state);
            next_index
        }
    }
}

pub(super) fn walk<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    match node.kind() {
        "stylesheet" => walk_children(file, &children(node), context, state, true),
        "block" => {
            // Declarations in a condition inside a style rule belong to that rule.
            if let Some(selector) = &context.parent_selector {
                style_block(file, selector, node, node.start_byte(), context, state);
            } else {
                walk_children(file, &children(node), context, state, false);
            }
        }
        "media_statement" => media_rule(file, node, context, state),
        "supports_statement" => supports_rule(file, node, context, state),
        "scope_statement" => {
            let mut nested = context.clone();
            nested.limits.insert("@scope".into());
            walk_children(file, &children(node), &nested, state, false);
        }
        "container_statement" => {
            let text = file.text(node);
            let prelude = text.trim_start().trim_start_matches("@container");
            container_rule(file, node, prelude, context, state);
        }
        "rule_set" => rule_set_with_start(file, node, node.start_byte(), context, state),
        "at_rule" | "postcss_statement" => at_rule(file, node, context, state),
        "keyframes_statement" => keyframes::statement(file, node, context, state),
        "namespace_statement" => namespace_statement(file.text(node), context, state),
        "import_statement" | "charset_statement" | "declaration" | "comment" => {}
        _ => unknown_syntax(file, node, context, state),
    }
}

fn media_rule<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let text = file.text(node);
    let query = text.trim_start().trim_start_matches("@media");
    let query = query.split('{').next().unwrap_or("").trim();
    let mut nested = context.clone();
    nested.when.push(media_condition(query));
    if let Some(block) = children(node)
        .into_iter()
        .find(|child| child.kind() == "block")
    {
        walk(file, block, &nested, state);
    }
}

fn supports_rule<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let parts = children(node);
    let support = parts
        .iter()
        .find(|child| child.kind() != "block")
        .map(|query| evaluate_supports(file.text(*query)))
        .unwrap_or(SupportFact::Unknown);
    // A proven-false query contributes no rules. A proven-true query imposes no
    // extra uncertainty. Unknown support facts remain explicit blockers.
    if support == SupportFact::No {
        return;
    }
    let mut nested = context.clone();
    if support == SupportFact::Unknown {
        nested.limits.insert("@supports".into());
    }
    for child in parts {
        if child.kind() == "block" {
            walk(file, child, &nested, state);
        }
    }
}

/// `prelude` is the rule's text after `@container`, its block included.
fn container_rule<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    prelude: &str,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let prelude = prelude.split('{').next().unwrap_or("");
    let prelude = prelude.trim().trim_end_matches(';').trim();
    let mut nested = context.clone();
    if prelude.is_empty() {
        // The condition is mandatory, so an empty one is invalid syntax whose
        // matching stays explicitly unproven rather than silently applying.
        nested.limits.insert("@container".into());
    } else {
        nested.containers.push(container_condition(prelude));
    }
    walk_children(file, &children(node), &nested, state, false);
}

/// An at-rule the syntax tree has no node kind for, told by its keyword.
fn at_rule<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let text = file.text(node);
    let keyword = text
        .split(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
        .next()
        .unwrap_or("");
    match keyword.to_ascii_lowercase().as_str() {
        "@property" => {
            if let Some(registration) = property_registration(file, node) {
                state.out.model.registered_properties.push(registration);
            }
        }
        "@layer" => layer_rule(file, node, keyword, context, state),
        "@namespace" => namespace_statement(text, context, state),
        // At-keywords are ASCII case-insensitive (CSS Syntax 3 §5.4.2), but the
        // grammar reads only the lower-case spelling. The rule still defines the
        // name, so record it with unknown contents instead of dropping it.
        "@keyframes" | "@-webkit-keyframes" => keyframes::unread(file, node, context, state),
        // Resource blocks do not participate in element style rules.
        "@font-face" | "@charset" | "@import" => {}
        "@container" => {
            let stripped = strip_css_comments(text);
            let prelude = stripped.trim_start().get(keyword.len()..).unwrap_or("");
            container_rule(file, node, prelude, context, state);
        }
        _ => {
            let mut nested = context.clone();
            if !keyword.is_empty() {
                nested.limits.insert(keyword.into());
            }
            walk_children(file, &children(node), &nested, state, false);
        }
    }
}

fn layer_rule<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    keyword: &str,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let block = children(node)
        .into_iter()
        .find(|child| child.kind() == "block");
    let end = block.map_or(node.end_byte(), |block| block.start_byte());
    let stripped = strip_css_comments(&file.src()[node.start_byte()..end]);
    let header = stripped.trim_start().get(keyword.len()..).unwrap_or("");
    let header = header.trim().trim_end_matches(';').trim();
    let parent = context.layer.as_deref();
    let Some(block) = block else {
        for name in header.split(',').map(str::trim) {
            if is_layer_name(name) {
                state.layers.register(parent, name);
            }
        }
        return;
    };
    let mut nested = context.clone();
    if header.is_empty() {
        let (_, full) = state.layers.register_anonymous(parent);
        nested.layer = Some(full);
    } else if is_layer_name(header) {
        let (_, full) = state.layers.register(parent, header);
        nested.layer = Some(full);
    } else {
        nested.limits.insert("@layer".into());
    }
    walk(file, block, &nested, state);
}

fn unknown_syntax<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let mut nested = context.clone();
    nested.limits.insert(format!("css-syntax:{}", node.kind()));
    if node.is_error() {
        let raw = file.text(node);
        let header = raw.split('{').next().unwrap_or(raw).trim();
        let selector_text = if header.is_empty() {
            raw.trim()
        } else {
            header
        };
        if !selector_text.is_empty() {
            emit_block_declarations(file, selector_text, node, node.start_byte(), &nested, state);
        }
    }
    walk_children(file, &children(node), &nested, state, false);
}

fn rule_set_with_start<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    selector_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let kids = children(node);
    let Some(block) = kids.iter().copied().find(|child| child.kind() == "block") else {
        return;
    };
    if block.start_byte() <= selector_start {
        return;
    }
    let header = strip_css_comments(&file.src()[selector_start..block.start_byte()]);
    let selector_group = header.trim();
    if selector_group.is_empty() {
        return;
    }
    let selector = match &context.parent_selector {
        Some(parent) => nested_selector(parent, selector_group),
        None => Some(selector_group.to_owned()),
    };
    if let Some(selector) = selector {
        let nested = Context {
            parent_selector: Some(selector.clone()),
            ..context.clone()
        };
        style_block(file, &selector, block, selector_start, &nested, state);
    }
}

/// The declarations and nested rules of a style rule, or of a condition inside one, in the
/// order they are written: declarations after a nested rule come after it in the cascade.
fn style_block<S: Stylesheet + ?Sized>(
    file: &S,
    selector: &str,
    block: Ast<'_>,
    header_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let kids = children(block);
    let mut first = 0usize;
    let mut i = 0usize;
    while i < kids.len() {
        let dotted = parse_dotted_layer_at(file.src(), &kids, i);
        if dotted.is_none() && !is_nested_rule(kids[i]) {
            i += 1;
            continue;
        }
        let before = (block, &kids[first..i]);
        emit_declarations(file, selector, before, header_start, context, state);
        i = if let Some(dotted) = dotted {
            walk_dotted_layer(file, dotted, context, state)
        } else {
            walk(file, kids[i], context, state);
            i + 1
        };
        first = i;
    }
    let rest = (block, &kids[first..]);
    emit_declarations(file, selector, rest, header_start, context, state);
}

fn is_nested_rule(node: Ast<'_>) -> bool {
    matches!(
        node.kind(),
        "rule_set"
            | "media_statement"
            | "supports_statement"
            | "scope_statement"
            | "container_statement"
            | "at_rule"
    )
}
