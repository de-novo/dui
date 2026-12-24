//! How a drawing and the content of its element share the element's box.

use dui_core::source_model as sm;
use serde_json::Value;

/// Where the element's own content is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::shared) enum Mode {
    /// Nowhere: the drawing stands in its place, and paints children only as pictures.
    Alone,
    /// Between the commands before and after `content`, by the page's own painter.
    Around,
    /// Inside a layer, clip or transform of the drawing, which holds a picture of it.
    Holds,
}

/// The mode of a node's drawing, when it has one.
pub(in crate::shared) fn mode(node: &Value) -> Option<Mode> {
    let commands = node.get("drawing")?.get("commands")?.as_array()?;
    let op = |command: &Value| command.get("op").and_then(Value::as_str) == Some("content");
    if !commands.iter().any(op) {
        return Some(Mode::Alone);
    }
    let Some(drawing) = super::read(node) else {
        return Some(Mode::Alone);
    };
    Some(if splits(&drawing) {
        Mode::Around
    } else {
        Mode::Holds
    })
}

/// Whether the content is painted once, with nothing of the drawing applied to it.
fn splits(drawing: &sm::Drawing) -> bool {
    use sm::DrawCommand as C;
    if !drawing.elements().is_empty() || !drawing.color_space.is_srgb() {
        return false;
    }
    let mut layers = 0;
    let mut moved = vec![false];
    let mut seen = false;
    for command in &drawing.commands {
        match command {
            C::Save => moved.push(moved.last().copied().unwrap_or(false)),
            C::Restore if moved.len() > 1 => {
                moved.pop();
            }
            C::Restore => {}
            C::Transform { .. } | C::SetTransform { .. } | C::Clip { .. } => {
                if let Some(moved) = moved.last_mut() {
                    *moved = true;
                }
            }
            C::Content => {
                if seen || layers > 0 || moved.last() == Some(&true) {
                    return false;
                }
                seen = true;
            }
            C::BeginLayer { blend, .. } => {
                if seen && layers == 0 && *blend != sm::DrawBlend::SourceOver {
                    return false;
                }
                layers += 1;
            }
            C::EndLayer => layers -= 1,
            C::Clear { .. } => {
                if seen && layers == 0 {
                    return false;
                }
            }
            C::Fill { paint, .. }
            | C::Stroke { paint, .. }
            | C::Text { paint, .. }
            | C::TextBox { paint, .. } => {
                if seen && (layers == 0 && reads(paint.blend) || holds_backdrop(&paint.source)) {
                    return false;
                }
            }
            C::Image { blend, .. } => {
                if seen && layers == 0 && reads(*blend) {
                    return false;
                }
            }
            C::Unsupported { .. } => {}
        }
    }
    true
}

/// Whether a blend depends on what is painted below it.
fn reads(blend: sm::DrawBlend) -> bool {
    blend != sm::DrawBlend::SourceOver
}

fn holds_backdrop(source: &sm::DrawPaintSource) -> bool {
    use sm::DrawPaintSource as P;
    match source {
        P::Backdrop => true,
        P::Composite {
            destination,
            source,
            ..
        } => holds_backdrop(destination) || holds_backdrop(source),
        P::Color { .. }
        | P::LinearGradient { .. }
        | P::RadialGradient { .. }
        | P::ConicGradient { .. }
        | P::Mesh(_)
        | P::MeshGradient(_)
        | P::Image(_) => false,
    }
}

/// The commands on one side of `content`, the others replaced by one that draws nothing, so
/// that each keeps its index.
pub(super) fn side(drawing: &sm::Drawing, over: bool) -> sm::Drawing {
    let split = drawing
        .commands
        .iter()
        .position(|command| matches!(command, sm::DrawCommand::Content))
        .unwrap_or(drawing.commands.len());
    let commands = drawing.commands.iter().enumerate().map(|(index, command)| {
        if index != split && (index > split) == over {
            command.clone()
        } else {
            sm::DrawCommand::Restore
        }
    });
    sm::Drawing {
        commands: commands.collect(),
        ..drawing.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(commands: Value) -> Option<Mode> {
        mode(&serde_json::json!({"drawing": {
            "source": "compose-draw-scope", "width": 10.0, "height": 10.0, "commands": commands
        }}))
    }

    #[test]
    fn content_is_painted_by_the_page_only_when_nothing_applies_to_it() {
        let content = serde_json::json!({"op": "content"});
        let save = serde_json::json!({"op": "save"});
        let restore = serde_json::json!({"op": "restore"});
        let turn = serde_json::json!({"op": "transform",
            "matrix": [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]});
        assert_eq!(of(serde_json::json!([save, restore])), Some(Mode::Alone));
        assert_eq!(
            of(serde_json::json!([save, turn, restore, content])),
            Some(Mode::Around)
        );
        assert_eq!(
            of(serde_json::json!([save, turn, content, restore])),
            Some(Mode::Holds)
        );
        let clear = serde_json::json!({"op": "clear", "x": 0.0, "y": 0.0,
            "width": 1.0, "height": 1.0});
        assert_eq!(of(serde_json::json!([content, clear])), Some(Mode::Holds));
        assert_eq!(mode(&serde_json::json!({})), None);
    }
}
