//! The blocks of a `@keyframes` rule with their own values (CSS Animations 1 §3).

use super::{WalkState, children, collect_declarations};
use crate::source::Stylesheet;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// Whether the rule is `@-webkit-keyframes`. Chrome reads that spelling and `@keyframes`, and
/// drops every other one (CSS Animations 1 §3 defines only the second).
pub(super) fn webkit_prefixed(rule: &str) -> Option<bool> {
    let end = |c: char| c.is_whitespace() || c == '{';
    let keyword = rule.split(end).next().unwrap_or_default();
    match keyword.to_ascii_lowercase().as_str() {
        "@keyframes" => Some(false),
        "@-webkit-keyframes" => Some(true),
        _ => None,
    }
}

/// The keyframe blocks in source order, or `None` when a block cannot be read completely.
pub(super) fn frames<S: Stylesheet + ?Sized>(
    file: &S,
    rule: &[Ast<'_>],
    state: &mut WalkState<'_>,
) -> Option<Vec<m::BuiltCssKeyframe>> {
    let list = rule
        .iter()
        .find(|part| part.kind() == "keyframe_block_list")?;
    children(*list)
        .into_iter()
        .filter(|part| part.kind() == "keyframe_block")
        .map(|block| frame(file, block, state))
        .collect()
}

fn frame<S: Stylesheet + ?Sized>(
    file: &S,
    block: Ast<'_>,
    state: &mut WalkState<'_>,
) -> Option<m::BuiltCssKeyframe> {
    if block.has_error() {
        return None;
    }
    let mut frame = m::BuiltCssKeyframe {
        offsets: Vec::new(),
        declarations: Vec::new(),
    };
    for part in children(block) {
        match part.kind() {
            "from" => frame.offsets.push(0.0),
            "to" => frame.offsets.push(1.0),
            "integer_value" | "percentage" => frame.offsets.push(percentage(file.text(part))?),
            "block" => {
                let (declarations, error) = collect_declarations(file, part, state);
                if error {
                    return None;
                }
                frame
                    .declarations
                    .extend(declarations.into_iter().map(|(_, declaration)| declaration));
            }
            _ => return None,
        }
    }
    (!frame.offsets.is_empty()).then_some(frame)
}

fn percentage(text: &str) -> Option<f64> {
    let percent = text.strip_suffix('%')?.parse::<f64>().ok()?;
    (0.0..=100.0).contains(&percent).then_some(percent / 100.0)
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
}
