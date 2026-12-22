//! The declarations of one rule block, longhands and rejected ones alike.

use super::diagnostics::parse_drop_diagnostic;
use super::ident::css_wide_keyword;
use super::namespace::apply_default_namespace;
use super::selector::{parse_selector, split_selector_list};
use super::shorthand::expand::expand_declaration;
use super::shorthand::targets::shorthand_targets;
use super::table::{Context, WalkState};
use super::unresolved::{raw_unresolved, unresolved_declaration};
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
    for child in children(block) {
        if child.kind() != "declaration" {
            continue;
        }
        let decl_error = state.has_unrecoverable_error(child.start_byte(), child.end_byte());
        if decl_error {
            had_parse_error = true;
        }
        let text = file.text(child);
        let Some((name, raw)) = text.split_once(':') else {
            continue;
        };
        let important = children(child)
            .iter()
            .any(|part| part.kind() == "important")
            || raw.to_ascii_lowercase().contains("!important");
        let value = raw.trim_end_matches(';').trim();
        let value = value
            .strip_suffix("!important")
            .map(str::trim_end)
            .unwrap_or(value);
        let raw_name = name.trim();
        let Some(parsed_name) = crate::supports::declaration_property_name(raw_name) else {
            continue;
        };
        let (name, legacy) = crate::legacy::standard_declaration(&parsed_name, value);
        let name = name.to_owned();
        let (value, unsupported) = match &legacy {
            LegacyValue::Standard(value) => (value.as_ref(), None),
            LegacyValue::Unsupported(reason) => (value, Some(*reason)),
            LegacyValue::Invalid if decl_error || value.is_empty() => (value, None),
            LegacyValue::Invalid => {
                state
                    .out
                    .drops
                    .push(parse_drop_diagnostic(file, child, &name, value));
                continue;
            }
        };
        if !decl_error && invalid_literal_overflow(&name, raw.trim_end_matches(';')) {
            state
                .out
                .drops
                .push(parse_drop_diagnostic(file, child, &name, value));
            continue;
        }
        // CSS Values 4: a declaration whose value does not match the property
        // grammar is invalid at parse time and dropped with the stylesheet parse; it never
        // participates in the cascade. Only a definite grammar mismatch drops here —
        // unresolved grammar data or matcher limits keep the declaration as-is.
        if !decl_error
            && !name.starts_with("--")
            && !value.is_empty()
            && unsupported.is_none()
            && crate::grammar::invalid_at_parse_time(&name, value)
        {
            state
                .out
                .drops
                .push(parse_drop_diagnostic(file, child, &name, value));
            continue;
        }
        let from = m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: text.into(),
            location: file.loc(child),
        };
        let expanded = if decl_error || (!name.starts_with("--") && value.is_empty()) {
            let fallback_text = if value.is_empty() { text } else { value };
            let targets: Vec<String> = shorthand_targets(&name)
                .map(|props| props.iter().map(|p| (*p).to_owned()).collect())
                .unwrap_or_else(|| vec![name.clone()]);
            m::BuiltCssDeclaration {
                css_property: name,
                important,
                longhands: targets
                    .into_iter()
                    .map(|css_property| m::BuiltCssLonghand {
                        css_property,
                        value: raw_unresolved(fallback_text, "Unparseable CSS declaration"),
                    })
                    .collect(),
                omitted_longhand_resets: Vec::new(),
                from: from.clone(),
            }
        } else {
            let value = if name.starts_with("--") && value.is_empty() {
                "/**/"
            } else {
                value
            };
            match unsupported {
                Some(reason) => {
                    unresolved_declaration(&name, value, reason, important, from.clone())
                }
                None => expand_declaration(&name, value, important, from.clone()),
            }
        };
        declarations.push(((from.location.start, from.location.end), expanded));
    }
    (declarations, had_parse_error)
}

pub(super) fn emit_block_declarations<S: Stylesheet + ?Sized>(
    file: &S,
    selector_group: &str,
    block: Ast<'_>,
    header_start: usize,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let (declarations, block_error) = collect_declarations(file, block, state);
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
