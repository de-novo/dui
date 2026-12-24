//! The declarations of one rule block, longhands and rejected ones alike.

use super::diagnostics::parse_drop_diagnostic;
use super::namespace::apply_default_namespace;
use super::selector::{parse_selector, split_selector_list};
use super::shorthand::expand::expand_declaration;
use super::shorthand::targets::shorthand_targets;
use super::table::{Context, WalkState};
use super::unresolved::{raw_unresolved, unresolved_declaration};
use crate::css_text::css_wide_keyword;
use crate::legacy::LegacyValue;
use crate::source::{Stylesheet, children};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(super) type CollectedDeclaration = ((u32, u32), m::BuiltCssDeclaration);

/// CSS Overflow 3 §3.1. Reject a malformed literal as a whole before either
/// axis competes. Unknown syntax and substitutions remain cascade evidence.
pub(super) fn invalid_literal_overflow(property: &str, raw: &str) -> bool {
    let max_axes = match property {
        "overflow" => 2,
        "overflow-x" | "overflow-y" | "overflow-inline" | "overflow-block" => 1,
        _ => return false,
    };
    let Some(words) = crate::syntax::declaration_keywords(raw) else {
        return false;
    };
    let mut invalid = words.len() > max_axes;
    for word in &words {
        match word.as_str() {
            "visible" | "hidden" | "clip" | "scroll" | "auto" | "overlay" => {}
            "none" => invalid = true,
            keyword if css_wide_keyword(keyword).is_some() => invalid |= words.len() != 1,
            _ => return false,
        }
    }
    invalid
}

pub(super) fn collect_declarations<S: Stylesheet + ?Sized>(
    file: &S,
    block: Ast<'_>,
    parts: &[Ast<'_>],
    state: &mut WalkState<'_>,
) -> (Vec<CollectedDeclaration>, bool) {
    let mut declarations = Vec::new();
    let mut had_parse_error = false;
    let mut cursor = block.walk();
    for raw_child in block.children(&mut cursor) {
        if (raw_child.is_error() || raw_child.is_missing())
            && state.has_unrecoverable_error(raw_child.start_byte(), raw_child.end_byte())
        {
            had_parse_error = true;
        }
    }
    for &child in parts {
        if child.kind() != "declaration" {
            continue;
        }
        let parse_error = state.has_unrecoverable_error(child.start_byte(), child.end_byte());
        had_parse_error |= parse_error;
        if let Some(declaration) = built_declaration(file, child, parse_error, state) {
            let location = &declaration.from.location;
            declarations.push(((location.start, location.end), declaration));
        }
    }
    (declarations, had_parse_error)
}

/// One declaration with its longhands, or nothing when a browser drops it while parsing.
/// `parse_error` marks text the syntax tree could not read; it is kept unresolved.
fn built_declaration<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    parse_error: bool,
    state: &mut WalkState<'_>,
) -> Option<m::BuiltCssDeclaration> {
    let text = file.text(node);
    let (name, raw) = text.split_once(':')?;
    let important = children(node).iter().any(|part| part.kind() == "important")
        || raw.to_ascii_lowercase().contains("!important");
    let value = raw.trim_end_matches(';').trim();
    let value = value
        .strip_suffix("!important")
        .map(str::trim_end)
        .unwrap_or(value);
    let parsed_name = crate::supports::declaration_property_name(name.trim())?;
    let (name, legacy) = crate::legacy::standard_declaration(&parsed_name, value);
    let custom = name.starts_with("--");
    let (value, unsupported, invalid) = match &legacy {
        LegacyValue::Standard(value) => (value.as_ref(), None, false),
        LegacyValue::Unsupported(reason) => (value, Some(*reason), false),
        LegacyValue::Invalid => (value, None, !value.is_empty()),
    };
    // CSS Values 4: a declaration whose value does not match the property
    // grammar is invalid at parse time and dropped with the stylesheet parse; it never
    // participates in the cascade. Only a definite grammar mismatch drops here —
    // unresolved grammar data or matcher limits keep the declaration as-is.
    let dropped = !parse_error
        && (invalid
            || invalid_literal_overflow(name, raw.trim_end_matches(';'))
            || !custom
                && !value.is_empty()
                && unsupported.is_none()
                && crate::grammar::invalid_at_parse_time(name, value));
    if dropped {
        let diagnostic = parse_drop_diagnostic(file, node, name, value);
        state.out.drops.push(diagnostic);
        return None;
    }
    let from = m::StyleSource {
        syntax: m::StyleSyntax::Stylesheet,
        text: text.into(),
        location: file.loc(node),
    };
    if parse_error || (!custom && value.is_empty()) {
        let text = if value.is_empty() { text } else { value };
        return Some(unparseable_declaration(name, text, important, from));
    }
    let value = if value.is_empty() { "/**/" } else { value };
    Some(match unsupported {
        Some(reason) => unresolved_declaration(name, value, reason, important, from),
        None => expand_declaration(name, value, important, from),
    })
}

fn unparseable_declaration(
    name: &str,
    text: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
    let targets = shorthand_targets(name).map_or_else(|| vec![name], |props| props.to_vec());
    m::BuiltCssDeclaration {
        css_property: name.to_owned(),
        important,
        longhands: targets
            .into_iter()
            .map(|css_property| m::BuiltCssLonghand {
                css_property: css_property.to_owned(),
                value: raw_unresolved(text, "Unparseable CSS declaration"),
            })
            .collect(),
        omitted_longhand_resets: Vec::new(),
        from,
    }
}

pub(super) fn emit_block_declarations<S: Stylesheet + ?Sized>(
    file: &S,
    selector_group: &str,
    block: Ast<'_>,
    header_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let parts = children(block);
    emit_declarations(
        file,
        selector_group,
        (block, &parts),
        header_start,
        context,
        state,
    );
}

/// A rule of the declarations among `parts`, which are neighbors in `block`.
pub(super) fn emit_declarations<S: Stylesheet + ?Sized>(
    file: &S,
    selector_group: &str,
    (block, parts): (Ast<'_>, &[Ast<'_>]),
    header_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let (declarations, block_error) = collect_declarations(file, block, parts, state);
    if declarations.is_empty() {
        return;
    }
    state.order += 1;
    let source_order = state.order;
    let header_error = block.start_byte() > header_start
        && state.has_unrecoverable_error(header_start, block.start_byte());
    for selector_text in split_selector_list(selector_group) {
        let (mut ast, specificity, selector_limits) = parse_selector(selector_text);
        if header_error {
            ast.parse_error = true;
        }
        if let Some(namespace) = &state.default_namespace {
            apply_default_namespace(&mut ast, namespace);
        }
        for important in [false, true] {
            let selected: Vec<_> = declarations
                .iter()
                .filter(|(_, declaration)| declaration.important == important)
                .collect();
            if selected.is_empty() {
                continue;
            }
            state.serial += 1;
            let id = format!("r{:06}", state.serial);
            for ((start, end), _) in &selected {
                state
                    .out
                    .ids
                    .entry((file.path().to_owned(), *start, *end))
                    .or_default()
                    .push(id.clone());
            }
            let mut limits = context.limits.clone();
            limits.extend(selector_limits.iter().cloned());
            if header_error || block_error {
                limits.insert("css-parse-error".into());
            }
            if !ast.parse_error {
                if ast.combinators.contains(&m::CssCombinator::AdjacentSibling) {
                    limits.insert("adjacent-sibling-combinator".into());
                }
                if ast.combinators.contains(&m::CssCombinator::GeneralSibling) {
                    limits.insert("general-sibling-combinator".into());
                }
            }
            state.out.model.rules.push(m::BuiltCssRule {
                id,
                selector: selector_text.into(),
                selector_ast: ast.clone(),
                specificity,
                layer: context.layer.clone(),
                source_order,
                important,
                when: context.when.clone(),
                containers: context.containers.clone(),
                match_limits: limits.into_iter().collect(),
                declarations: selected
                    .into_iter()
                    .map(|(_, declaration)| declaration.clone())
                    .collect(),
            });
        }
    }
}
