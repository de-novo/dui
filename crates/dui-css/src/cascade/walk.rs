//! Walks a stylesheet's syntax tree: at-rules, nested rules and style rules.

use super::block::emit_block_declarations;
use super::container::condition::container_condition;
use super::keyframes;
use super::media::media_condition;
use super::namespace::namespace_statement;
use super::registration::property_registration;
use super::table::{Context, WalkState};
use crate::source::{Stylesheet, children};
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
                    i = next_index;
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
                    i = next_index;
                }
            }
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

pub(super) fn walk<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    match node.kind() {
        "stylesheet" => {
            let kids = children(node);
            walk_children(file, &kids, context, state, true);
        }
        "block" => {
            let kids = children(node);
            if let Some(parent_selector) = &context.parent_selector {
                emit_block_declarations(
                    file,
                    parent_selector,
                    node,
                    node.start_byte(),
                    context,
                    state,
                );
            }
            walk_children(file, &kids, context, state, false);
        }
        "media_statement" => {
            let text = file.text(node);
            let query = text
                .trim_start()
                .trim_start_matches("@media")
                .split('{')
                .next()
                .unwrap_or("")
                .trim();
            let mut nested = context.clone();
            nested.when.push(media_condition(query));
            if let Some(block) = children(node)
                .into_iter()
                .find(|child| child.kind() == "block")
            {
                walk(file, block, &nested, state);
            }
        }
        "supports_statement" => {
            let parts = children(node);
            let state_fact = parts
                .iter()
                .find(|child| child.kind() != "block")
                .map(|query| crate::supports::evaluate_supports(file.text(*query)))
                .unwrap_or(crate::supports::SupportFact::Unknown);
            // A proven-false query contributes no rules. A proven-true query imposes no
            // extra uncertainty. Unknown support facts remain explicit blockers.
            if state_fact == crate::supports::SupportFact::No {
                return;
            }
            let mut nested = context.clone();
            if state_fact == crate::supports::SupportFact::Unknown {
                nested.limits.insert("@supports".into());
            }
            for child in parts {
                if child.kind() == "block" {
                    walk(file, child, &nested, state);
                }
            }
        }
        "scope_statement" | "container_statement" => {
            let mut nested = context.clone();
            if node.kind() == "container_statement" {
                let text = file.text(node);
                let prelude = text
                    .trim_start()
                    .trim_start_matches("@container")
                    .split('{')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
                    .trim();
                if prelude.is_empty() {
                    // A container query without a condition queries size unconditionally;
                    // that grammar is invalid, so keep the explicit uncertainty.
                    nested.limits.insert("@container".into());
                } else {
                    nested.containers.push(container_condition(prelude));
                }
            } else {
                nested.limits.insert("@scope".into());
            }
            let kids = children(node);
            walk_children(file, &kids, &nested, state, false);
        }
        "rule_set" => rule_set(file, node, context, state),
        "at_rule" | "postcss_statement" => {
            let text = file.text(node);
            let keyword = text
                .split(|c: char| c.is_ascii_whitespace() || c == '{' || c == ';')
                .next()
                .unwrap_or("");
            if keyword.eq_ignore_ascii_case("@property") {
                if let Some(registration) = property_registration(file, node) {
                    state.out.model.registered_properties.push(registration);
                }
            } else if keyword.eq_ignore_ascii_case("@layer") {
                let parts = children(node);
                let block = parts.iter().copied().find(|child| child.kind() == "block");
                let before_body = block
                    .map(|b| &file.src()[node.start_byte()..b.start_byte()])
                    .unwrap_or(text);
                let stripped = strip_css_comments(before_body);
                let header = stripped
                    .trim_start()
                    .get(keyword.len()..)
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
                    .trim();
                let mut nested = context.clone();
                if let Some(block) = block {
                    if header.is_empty() {
                        let (_, full) = state.layers.register_anonymous(context.layer.as_deref());
                        nested.layer = Some(full);
                    } else if is_layer_name(header) {
                        let (_, full) = state.layers.register(context.layer.as_deref(), header);
                        nested.layer = Some(full);
                    } else {
                        nested.limits.insert("@layer".into());
                    }
                    walk(file, block, &nested, state);
                } else {
                    for name in header.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                        if is_layer_name(name) {
                            state.layers.register(context.layer.as_deref(), name);
                        }
                    }
                }
            } else if keyword.eq_ignore_ascii_case("@namespace") {
                namespace_statement(text, context, state);
            } else if matches!(
                keyword.to_ascii_lowercase().as_str(),
                "@keyframes" | "@-webkit-keyframes"
            ) {
                // At-keywords are ASCII case-insensitive (CSS Syntax 3 §5.4.2), but the
                // grammar reads only the lower-case spelling. The rule still defines the
                // name, so record it with unknown contents instead of dropping it.
                keyframes::unread(file, node, context, state);
            } else if matches!(
                keyword.to_ascii_lowercase().as_str(),
                "@font-face" | "@property" | "@charset" | "@import"
            ) {
                // Resource or registration blocks do not participate in element style rules.
            } else if keyword.eq_ignore_ascii_case("@container") {
                // tree-sitter-css has no dedicated container node, so the rule arrives here.
                let mut nested = context.clone();
                let stripped = strip_css_comments(text);
                let prelude = stripped
                    .trim_start()
                    .get(keyword.len()..)
                    .unwrap_or("")
                    .split('{')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(';')
                    .trim();
                if prelude.is_empty() {
                    // The condition is mandatory, so an empty one is invalid syntax whose
                    // matching stays explicitly unproven rather than silently applying.
                    nested.limits.insert("@container".into());
                } else {
                    nested.containers.push(container_condition(prelude));
                }
                let kids = children(node);
                walk_children(file, &kids, &nested, state, false);
            } else {
                let mut nested = context.clone();
                if !keyword.is_empty() {
                    nested.limits.insert(keyword.into());
                }
                let kids = children(node);
                walk_children(file, &kids, &nested, state, false);
            }
        }
        "keyframes_statement" => keyframes::statement(file, node, context, state),
        "namespace_statement" => namespace_statement(file.text(node), context, state),
        "import_statement" | "charset_statement" | "declaration" | "comment" => {}
        _ => {
            let mut nested = context.clone();
            nested.limits.insert(format!("css-syntax:{}", node.kind()));
            if node.is_error() {
                let raw = file.text(node);
                let selector_text = raw.split('{').next().unwrap_or(raw).trim();
                let selector_text = if selector_text.is_empty() {
                    raw.trim()
                } else {
                    selector_text
                };
                if !selector_text.is_empty() {
                    emit_block_declarations(
                        file,
                        selector_text,
                        node,
                        node.start_byte(),
                        &nested,
                        state,
                    );
                }
            }
            let kids = children(node);
            walk_children(file, &kids, &nested, state, false);
        }
    }
}

fn rule_set<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    rule_set_with_start(file, node, node.start_byte(), context, state);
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
    emit_block_declarations(file, selector_group, block, selector_start, context, state);
    // Nested style rules and nested at-rules are valid modern CSS (CSS Nesting 1) but outside
    // the v1 evaluator contract. Keep walking so their existence is represented with an explicit
    // limit instead of absence.
    let block_kids = children(block);
    let mut nested_context = context.clone();
    nested_context.limits.insert("css-nesting".into());
    nested_context.parent_selector = Some(selector_group.to_owned());
    let mut i = 0usize;
    while i < block_kids.len() {
        if let Some(dotted) = parse_dotted_layer_at(file.src(), &block_kids, i) {
            match dotted {
                DottedLayer::Statement {
                    names,
                    next_index,
                    trailing_rule,
                    ..
                } => {
                    for name in names {
                        state
                            .layers
                            .register(nested_context.layer.as_deref(), &name);
                    }
                    if let Some((rule_node, trailing_start)) = trailing_rule {
                        rule_set_with_start(
                            file,
                            rule_node,
                            trailing_start,
                            &nested_context,
                            state,
                        );
                    }
                    i = next_index;
                }
                DottedLayer::Block {
                    name,
                    block: inner_block,
                    next_index,
                    ..
                } => {
                    let (_, full) = state
                        .layers
                        .register(nested_context.layer.as_deref(), &name);
                    let mut layer_nested = nested_context.clone();
                    layer_nested.layer = Some(full);
                    walk(file, inner_block, &layer_nested, state);
                    i = next_index;
                }
            }
            continue;
        }
        let child = block_kids[i];
        if matches!(
            child.kind(),
            "rule_set"
                | "media_statement"
                | "supports_statement"
                | "scope_statement"
                | "container_statement"
                | "at_rule"
        ) {
            walk(file, child, &nested_context, state);
        }
        i += 1;
    }
}
