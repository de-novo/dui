//! What shows of a page when a group that hides it cannot be drawn: the words that a card says.

use super::{
    isolation::Pending,
    plan::{head, line_area, own, step_area},
};
use crate::{
    effects,
    paint_order::Step,
    shared::{
        painter::{SharedPainter, hidden},
        style_values::{Rect, frame},
    },
};
use dui_layout::BoxNode;

/// What a missing cover is reported under, beside its effect.
pub(crate) const PROPERTY: &str = "cover";
/// Text or an image is under it.
pub(crate) const READABLE: &str = "A blur or mask is not drawn: covered content is readable";
const DECORATIVE: &str = "A blur or mask is not drawn";

/// What to say when the group of `node` is not drawn as `property` asks, if that hides
/// something. A blur of what is behind a box hides nothing where neither text nor an image is.
pub(super) fn missing(
    painter: &SharedPainter<'_>,
    (node, property): (&BoxNode, &str),
    steps: &[Step<'_>],
) -> Option<&'static str> {
    let mut leaves = Vec::new();
    flatten(steps, &mut leaves);
    let covers = match property {
        "maskLayers" | "maskBorder" | "blurRamp" => true,
        "filter" => {
            let steps = effects::steps(own(painter, node)?, painter.env)?;
            steps.iter().any(|step| {
                use crate::color_filter::Step::{Blur, BlurInside};
                matches!(step, Blur(_) | BlurInside(_))
            })
        }
        _ => false,
    };
    if covers {
        let readable = leaves.iter().any(|step| content(painter, step, None));
        return Some(if readable { READABLE } else { DECORATIVE });
    }
    if property != "backdropBlur" {
        return None;
    }
    let pending = Pending::of(painter, node);
    let readable = pending.backdrop.iter().any(|(element, _)| {
        let area = Some(frame(element));
        let mut behind = (leaves.iter()).take_while(|step| head(step).0.node.id != element.id);
        behind.any(|step| content(painter, step, area))
    });
    readable.then_some(READABLE)
}

/// All steps that show, a group before its own.
fn flatten<'s, 'a>(steps: &'s [Step<'a>], out: &mut Vec<&'s Step<'a>>) {
    for step in steps.iter().filter(|step| head(step).0.opacity > 0.0) {
        out.push(step);
        if let Step::Group(_, _, steps) = step {
            flatten(steps, out);
        }
    }
}

/// Whether the step paints text or an image, inside `area` if there is one.
fn content(painter: &SharedPainter<'_>, step: &Step<'_>, area: Option<Rect>) -> bool {
    let within = |rect: Rect| area.is_none_or(|area| area.intersects(&rect));
    let node = head(step).0.node;
    if own(painter, node).is_some_and(hidden) {
        return false;
    }
    match step {
        Step::Content(..) if painter.is_image(node) => within(frame(node)),
        Step::Content(..) => (node.text_lines.iter()).any(|line| within(line_area(node, line))),
        Step::Raised(..) => within(step_area(painter, step)),
        Step::Decoration(..) => {
            let pictured = own(painter, node).is_some_and(|values| {
                let layers = effects::layers(values, "fillLayers");
                layers.iter().any(|layer| layer["paint"]["kind"] == "image")
            });
            pictured && within(frame(node))
        }
        Step::TableLines(..) | Step::Outline(..) | Step::Foreground(..) | Step::Group(..) => false,
    }
}
