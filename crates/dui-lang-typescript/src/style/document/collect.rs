//! Collects the declarations and the variables of a sheet with their conditions.

use super::placement::{Placement, scope_for, style_placements, var_placements};
use super::{
    Collected, DeclFact, Frame, VarFact, color_property, css_ident, custom_name, split_important,
};
use crate::syntax::{File, children};
use dui_core::source_model as m;
use dui_core::source_model::StyleProperty as P;
use tree_sitter::Node as Ast;

pub(super) fn walk(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    match node.kind() {
        "stylesheet" | "block" => {
            for child in children(node) {
                walk(file, child, frame, out);
            }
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
            let nested = media_frame(query, frame);
            if let Some(block) = children(node)
                .into_iter()
                .find(|child| child.kind() == "block")
            {
                walk(file, block, &nested, out);
            }
        }
        "supports_statement" | "scope_statement" => walk_uncertain(file, node, frame, out),
        "rule_set" => {
            let kids = children(node);
            let Some(selectors) = kids.iter().find(|child| child.kind() == "selectors") else {
                return;
            };
            let Some(block) = kids.iter().find(|child| child.kind() == "block") else {
                return;
            };
            let mut nested = frame.clone();
            nested.selector = file.text(*selectors).trim().to_owned();
            walk(file, *block, &nested, out);
        }
        "at_rule" | "postcss_statement" => walk_at(file, node, frame, out),
        "declaration" => record_declaration(file, node, frame, out),
        "ERROR" => {}
        "import_statement"
        | "keyframes_statement"
        | "charset_statement"
        | "namespace_statement" => {}
        _ => walk_uncertain(file, node, frame, out),
    }
}

fn walk_uncertain(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    let mut nested = frame.clone();
    nested.uncertain = true;
    for child in children(node) {
        walk(file, child, &nested, out);
    }
}

fn walk_at(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    match at_keyword(file, node) {
        Some("@layer") => walk_layer(file, node, frame, out),
        Some(keyword) if keyword_extends(keyword) => {}
        _ => walk_uncertain(file, node, frame, out),
    }
}

fn walk_layer(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    let prelude = rule_prelude(file, node);
    let names: Vec<&str> = prelude
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    let valid = !names.is_empty() && names.iter().copied().all(css_ident);
    let Some(block) = block_child(node) else {
        // `@layer a, b;` establishes order and does not wrap declarations.
        if frame.layer == usize::MAX && valid {
            for name in names {
                register_layer(name, out);
            }
        }
        return;
    };
    // A block names one layer. `@layer a, b { ... }` applies nothing.
    if !valid || names.len() != 1 {
        return;
    }
    let mut nested = frame.clone();
    if frame.layer != usize::MAX {
        nested.uncertain = true;
    } else {
        nested.layer = register_layer(names[0], out);
    }
    walk(file, block, &nested, out);
}

fn register_layer(name: &str, out: &mut Collected) -> usize {
    out.layers
        .iter()
        .position(|existing| existing == name)
        .unwrap_or_else(|| {
            out.layers.push(name.to_owned());
            out.layers.len() - 1
        })
}

fn at_keyword<'a>(file: &'a File, node: Ast<'_>) -> Option<&'a str> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == "at_keyword")
        .map(|child| file.text(child))
}

fn keyword_extends(keyword: &str) -> bool {
    keyword.starts_with("@layer") && keyword.len() > "@layer".len()
}

fn block_child(node: Ast<'_>) -> Option<Ast<'_>> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == "block")
}

fn rule_prelude<'a>(file: &'a File, node: Ast<'_>) -> &'a str {
    let Some(keyword) = children(node)
        .into_iter()
        .find(|child| child.kind() == "at_keyword")
    else {
        return "";
    };
    let start = keyword.end_byte();
    let end = block_child(node)
        .map(|block| block.start_byte())
        .unwrap_or(node.end_byte());
    file.src
        .get(start..end)
        .unwrap_or("")
        .trim()
        .trim_end_matches(';')
        .trim()
}

fn media_frame(query: &str, parent: &Frame) -> Frame {
    let mut frame = parent.clone();
    let query = query.trim();
    if let Some(scheme) = exact_scheme(query) {
        if frame.scheme.is_some_and(|current| current != scheme) {
            frame.uncertain = true;
        } else {
            frame.scheme = Some(scheme);
        }
        return frame;
    }
    frame.uncertain = true;
    frame
}

fn exact_scheme(query: &str) -> Option<m::ColorScheme> {
    let query = query.trim();
    let inner = query.strip_prefix('(')?.strip_suffix(')')?.trim();
    let (name, value) = inner.split_once(':')?;
    if name.trim() != "prefers-color-scheme" {
        return None;
    }
    match value.trim() {
        "dark" => Some(m::ColorScheme::Dark),
        "light" => Some(m::ColorScheme::Light),
        _ => None,
    }
}

fn record_declaration(file: &File, node: Ast<'_>, frame: &Frame, out: &mut Collected) {
    let parts = children(node);
    let Some(name) = parts.first().map(|part| file.text(*part).trim()) else {
        return;
    };
    let Some((_, raw)) = file.text(node).split_once(':') else {
        return;
    };
    let (value, important) = split_important(raw);
    if value.is_empty() {
        return;
    }
    let important = important || parts.iter().any(|part| part.kind() == "important");
    if name.starts_with("--") {
        if custom_name(name) {
            record_var(name, &value, important, frame, out);
        }
        return;
    }
    let Some(property) = color_property(name) else {
        return;
    };
    for placement in style_placements(&frame.selector) {
        push_decl(
            file,
            node,
            frame,
            out,
            placement,
            (property, value.clone(), important),
        );
    }
}

fn record_var(name: &str, value: &str, important: bool, frame: &Frame, out: &mut Collected) {
    for placement in var_placements(&frame.selector) {
        let uncertain = placement.uncertain || frame.uncertain;
        let scope = if uncertain {
            placement.scope
        } else {
            frame.scheme.map(scope_for).unwrap_or(placement.scope)
        };
        out.order = out.order.saturating_add(1);
        out.vars.push(VarFact {
            name: name.to_owned(),
            value: value.to_owned(),
            important,
            layer: frame.layer,
            order: out.order,
            specificity: placement.specificity,
            uncertain,
            scope,
            element: placement.target,
        });
    }
}

fn push_decl(
    file: &File,
    node: Ast<'_>,
    frame: &Frame,
    out: &mut Collected,
    placement: Placement,
    (property, raw, important): (P, String, bool),
) {
    out.order = out.order.saturating_add(1);
    out.decls.push(DeclFact {
        target: placement.target,
        property,
        raw,
        important,
        layer: frame.layer,
        order: out.order,
        specificity: placement.specificity,
        uncertain: placement.uncertain || frame.uncertain,
        scheme: placement.scheme.or(frame.scheme),
        text: file
            .text(node)
            .trim()
            .trim_end_matches(';')
            .trim()
            .to_owned(),
        location: file.loc(node),
    });
}
