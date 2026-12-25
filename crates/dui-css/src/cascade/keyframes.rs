//! `@keyframes` rules (CSS Animations 1 §3): the properties they write, their blocks with
//! their own values, and the narrow proof of a plain translation.

use super::block::collect_declarations;
use super::pending_substitution::{
    keyframe_pending_substitution_targets_known, listed_longhands,
    shorthand_without_local_longhand_expansion,
};
use super::table::{Context, WalkState};
use super::text::keyframes_name_text;
use crate::source::Stylesheet;
use crate::source::children;
use crate::syntax::strip_css_comments;
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

/// Whether the rule is `@-webkit-keyframes`. Chrome reads that spelling and `@keyframes`, and
/// drops every other one (CSS Animations 1 §3 defines only the second).
fn webkit_prefixed(rule: &str) -> Option<bool> {
    let end = |c: char| c.is_whitespace() || c == '{';
    let keyword = rule.split(end).next().unwrap_or_default();
    match keyword.to_ascii_lowercase().as_str() {
        "@keyframes" => Some(false),
        "@-webkit-keyframes" => Some(true),
        _ => None,
    }
}

/// One block as the grammar gives it.
struct Block<'a> {
    /// What stands before the declarations.
    selector: &'a str,
    /// The offsets, or `None` when one of them cannot be read.
    offsets: Option<Vec<f64>>,
    declarations: Vec<m::BuiltCssDeclaration>,
    /// No part of the block is lost.
    complete: bool,
    /// Every property the block writes is known, whatever its offsets are.
    properties_known: bool,
}

impl Block<'_> {
    fn is_end(&self) -> bool {
        matches!(self.selector, "to" | "100%")
    }

    fn frame(&self) -> Option<m::BuiltCssKeyframe> {
        let offsets = self.offsets.clone().filter(|offsets| !offsets.is_empty());
        Some(m::BuiltCssKeyframe {
            offsets: offsets.filter(|_| self.complete)?,
            declarations: self.declarations.clone(),
        })
    }
}

fn block<'a, S: Stylesheet + ?Sized>(
    file: &'a S,
    node: Ast<'_>,
    state: &mut WalkState<'_>,
) -> Block<'a> {
    let text = file.text(node);
    let mut found = Block {
        selector: text.split_once('{').map_or("", |(s, _)| s.trim()),
        offsets: Some(Vec::new()),
        declarations: Vec::new(),
        complete: !node.has_error(),
        properties_known: true,
    };
    let mut cursor = node.walk();
    for part in node.children(&mut cursor) {
        match part.kind() {
            "block" => {
                let (declarations, error) =
                    collect_declarations(file, part, &children(part), state);
                found.complete &= !error;
                found.properties_known &= !error;
                (found.declarations).extend(declarations.into_iter().map(|(_, d)| d));
            }
            // `integer_value` also covers percentages in the tree-sitter-css grammar.
            "from" | "to" | "integer_value" | "percentage" => {
                let read = offset(file, part);
                found.offsets = found.offsets.zip(read).map(|(mut all, one)| {
                    all.push(one);
                    all
                });
            }
            // A separator groups offsets with the same declaration block.
            "," => {
                let read = |side: Option<Ast<'_>>| side.is_some_and(|s| offset(file, s).is_some());
                let known = read(part.prev_sibling()) && read(part.next_sibling());
                found.properties_known &= known && !node.has_error();
            }
            _ => {
                found.complete = false;
                found.properties_known = false;
            }
        }
    }
    found.properties_known &= found.declarations.iter().all(targets_known);
    found
}

fn offset<S: Stylesheet + ?Sized>(file: &S, part: Ast<'_>) -> Option<f64> {
    match part.kind() {
        "from" => (!part.is_missing()).then_some(0.0),
        "to" => (!part.is_missing()).then_some(1.0),
        "integer_value" | "percentage" => {
            let percent = file.text(part).strip_suffix('%')?.parse::<f64>().ok()?;
            (0.0..=100.0).contains(&percent).then_some(percent / 100.0)
        }
        _ => None,
    }
}

/// Whether the longhands the declaration writes are known. A custom declaration always writes
/// its own name. `var()` changes only the value, never the set of properties (CSS Variables 1
/// §3.2, CSS Animations 1 §4), so the set is unknown only when expansion cannot list the
/// targets of a pending substitution.
fn targets_known(declaration: &m::BuiltCssDeclaration) -> bool {
    let name = &declaration.css_property;
    if name.starts_with("--") || listed_longhands(name).is_some() {
        true
    } else if declaration.from.text.to_ascii_lowercase().contains("var(") {
        keyframe_pending_substitution_targets_known(declaration)
    } else {
        !shorthand_without_local_longhand_expansion(name)
    }
}

/// The one translation the blocks give to `transform`, in one of `units` and without depth,
/// which would need the perspective of an ancestor.
fn translation(blocks: &[&Block<'_>], units: &[m::LengthUnit]) -> Option<m::TranslateAxes> {
    let [block] = blocks else {
        return None;
    };
    let transforms = |d: &&m::BuiltCssDeclaration| d.css_property == "transform";
    let mut declarations = block.declarations.iter().filter(transforms);
    let declaration = declarations.next().filter(|d| !d.important)?;
    if declarations.next().is_some() {
        return None;
    }
    let [longhand] = declaration.longhands.as_slice() else {
        return None;
    };
    let m::StyleValue::Transforms { operations } = &longhand.value else {
        return None;
    };
    let [m::TransformOperation::Translate(operation)] = operations.as_slice() else {
        return None;
    };
    let axes = &operation.translate;
    let plain = [&axes.x, &axes.y]
        .iter()
        .all(|axis| units.contains(&axis.unit) && axis.value.is_finite());
    (plain && axes.z.is_none()).then(|| axes.clone())
}

/// The start and end of a rule that does nothing but move its element on a straight line.
/// Selector lists, repeated ends and other spellings are rejected rather than ordered.
fn plain_translation(
    blocks: &[Block<'_>],
    properties: &BTreeSet<String>,
) -> (Option<m::TranslateAxes>, Option<m::TranslateAxes>) {
    let (ends, starts): (Vec<_>, Vec<_>) = blocks.iter().partition(|block| block.is_end());
    let plain = starts
        .iter()
        .all(|block| matches!(block.selector, "from" | "0%"))
        && (properties.iter()).all(|name| matches!(name.as_str(), "opacity" | "transform"));
    let end = translation(&ends, &[m::LengthUnit::Px]).filter(|_| plain);
    let start = translation(&starts, &[m::LengthUnit::Px, m::LengthUnit::Rem]);
    (start.filter(|_| end.is_some()), end)
}

pub(super) fn statement<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let parts = children(node);
    let text = file.text(node);
    let name = parts.iter().find(|part| part.kind() == "keyframes_name");
    let (Some(name), Some(webkit_prefixed)) = (name, webkit_prefixed(text)) else {
        return;
    };
    let list = (parts.iter()).find(|part| part.kind() == "keyframe_block_list");
    let blocks: Vec<Block<'_>> = (list.into_iter())
        .flat_map(|list| children(*list))
        .filter(|part| part.kind() == "keyframe_block")
        .map(|part| block(file, part, state))
        .collect();
    let properties: BTreeSet<String> = (blocks.iter().flat_map(|block| &block.declarations))
        .flat_map(|declaration| {
            (declaration.longhands.iter()).chain(&declaration.omitted_longhand_resets)
        })
        .flat_map(|longhand| {
            let name = longhand.css_property.as_str();
            let listed = listed_longhands(name).unwrap_or_default();
            listed.into_iter().chain([name]).map(str::to_owned)
        })
        .collect();
    let properties_unknown = list.is_none()
        || state.has_unrecoverable_error(node.start_byte(), node.end_byte())
        || !blocks.iter().all(|block| block.properties_known);
    let readable = context.containers.is_empty()
        && context.limits.is_empty()
        && context.parent_selector.is_none()
        && !node.has_error();
    let always = context.when.is_empty() && context.layer.is_none();
    let (start, end) = if readable && always && !properties_unknown {
        plain_translation(&blocks, &properties)
    } else {
        (None, None)
    };
    let frames: Option<Vec<_>> = blocks.iter().map(Block::frame).collect();
    state.order += 1;
    state.out.model.keyframes.push(m::BuiltCssKeyframes {
        name: keyframes_name_text(file.text(*name)),
        source_order: state.order,
        unconditional_start_translation: start.filter(|_| text.starts_with("@keyframes ")),
        unconditional_end_translation: end.filter(|_| text.starts_with("@keyframes ")),
        properties: properties.into_iter().collect(),
        frames: frames.filter(|_| readable).unwrap_or_default(),
        webkit_prefixed,
        layer: context.layer.clone(),
        when: context.when.clone(),
        properties_unknown,
        location: file.loc(node),
    });
}

/// A keyframes rule the grammar did not read: its name is known, its contents are not.
/// At-keywords are ASCII case-insensitive (CSS Syntax 3 §5.4.2), but the grammar reads only
/// the lower-case spelling. Recording the name keeps its animations unresolved rather than
/// treating them as animations without a keyframes rule.
pub(super) fn unread<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    context: &Context,
    state: &mut WalkState<'_>,
) {
    let text = file.text(node);
    let Some(webkit_prefixed) = webkit_prefixed(text) else {
        return;
    };
    let end = |c: char| c.is_whitespace() || c == '{';
    let prelude = text.split('{').next().unwrap_or_default();
    let prelude = strip_css_comments(prelude.split_once(end).map_or("", |(_, name)| name));
    let name = prelude.trim();
    if name.is_empty() {
        return;
    }
    state.order += 1;
    state.out.model.keyframes.push(m::BuiltCssKeyframes {
        name: keyframes_name_text(name),
        source_order: state.order,
        unconditional_start_translation: None,
        unconditional_end_translation: None,
        properties: Vec::new(),
        frames: Vec::new(),
        webkit_prefixed,
        layer: context.layer.clone(),
        when: context.when.clone(),
        properties_unknown: true,
        location: file.loc(node),
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn frames_keep_offsets_and_values_of_every_block() {
        let css = "@keyframes a{from,20.5%{opacity:0}50%{width:calc(var(--w)*2);\
                   animation-timing-function:ease-in}to{opacity:1!important}}\
                   @media print{@layer x{@keyframes b{to{opacity:0}}}}@keyframes c{101%{opacity:0}}\
                   @-webkit-keyframes a{to{opacity:0}}@-moz-keyframes a{to{opacity:0}}\
                   @container (width>1px){@keyframes d{to{opacity:0}}}";
        let file = crate::StylesheetFile::parse("a.css", css.into()).expect("parse");
        let table = crate::parse_file(&file).model;
        let frames = &table.keyframes[0].frames;
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0].offsets, [0.0, 0.205]);
        assert_eq!(frames[1].declarations.len(), 2);
        assert_eq!(
            frames[1].declarations[0].from.text,
            "width:calc(var(--w)*2);"
        );
        assert!(frames[2].declarations[0].important);
        let conditional = &table.keyframes[1];
        assert_eq!(conditional.frames.len(), 1);
        assert_eq!(conditional.layer.as_deref(), Some("x"));
        assert_eq!(conditional.when.len(), 1);
        assert!(table.keyframes[2].frames.is_empty(), "no such offset");
        let prefixed: Vec<bool> = table.keyframes.iter().map(|k| k.webkit_prefixed).collect();
        assert_eq!(prefixed, [false, false, false, true, false]);
        assert!(table.keyframes[4].frames.is_empty(), "a container decides");
    }

    #[test]
    fn an_invalid_declaration_is_reported_once() {
        let css = "@keyframes a{to{opacity:red}}";
        let file = crate::StylesheetFile::parse("a.css", css.into()).expect("parse");
        assert_eq!(crate::parse_file(&file).drops.len(), 1);
    }
}
