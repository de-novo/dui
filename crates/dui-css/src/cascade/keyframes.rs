//! Keyframes rules the cascade records beyond what the grammar reads directly.

use super::{WalkState, keyframes_name_text, strip_css_comments};
use crate::source::Stylesheet;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// A keyframes rule the grammar did not read: its name is known, its contents are not.
/// At-keywords are ASCII case-insensitive (CSS Syntax 3 §5.4.2), but the grammar reads only
/// the lower-case spelling. Recording the name keeps its animations unresolved rather than
/// treating them as animations without a keyframes rule.
pub(super) fn unread_keyframes<S: Stylesheet + ?Sized>(
    file: &S,
    node: Ast<'_>,
    keyword: &str,
    state: &mut WalkState<'_>,
) {
    let text = file.text(node);
    let prelude = text
        .get(keyword.len()..)
        .unwrap_or_default()
        .split('{')
        .next()
        .unwrap_or_default();
    let name = strip_css_comments(prelude).trim().to_owned();
    if name.is_empty() {
        return;
    }
    state.order += 1;
    state.out.model.keyframes.push(m::BuiltCssKeyframes {
        name: keyframes_name_text(&name),
        source_order: state.order,
        unconditional_start_translation: None,
        unconditional_end_translation: None,
        properties: Vec::new(),
        frames: Vec::new(),
        webkit_prefixed: keyword.eq_ignore_ascii_case("@-webkit-keyframes"),
        properties_unknown: true,
        location: file.loc(node),
    });
}

/// A finished animation holds a value from a block at 0% or 100%; from other blocks only
/// the easing and composition matter. Those blocks keep their offsets and only these
/// declarations, which keeps the model small.
pub(super) fn trim_intermediate_frame(mut frame: m::BuiltCssKeyframe) -> m::BuiltCssKeyframe {
    if !frame
        .offsets
        .iter()
        .any(|offset| *offset == 0.0 || *offset == 1.0)
    {
        frame.declarations.retain(|declaration| {
            matches!(
                declaration.css_property.to_ascii_lowercase().as_str(),
                "animation-timing-function"
                    | "-webkit-animation-timing-function"
                    | "animation-composition"
            )
        });
    }
    frame
}
