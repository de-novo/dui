//! Paint that only native toolkits have.
//!
//! - `contentRedaction` (SwiftUI `redacted(reason:)`): text becomes bars and pictures become
//!   boxes. The sizes and the opacity are measured on macOS 26 with `ImageRenderer`.
//! - `concentricCornerMinimum` (SwiftUI `ConcentricRectangle`): each corner is parallel to
//!   the corner of the box around it. Measured there as well: the radius of the outer corner
//!   less the larger of the two distances to its edges.
//! - Particles, in the settled frame the model defines.
//! - `textLetterpress`: macOS draws such text plainly. The look on iOS is not published.

use super::{
    borders::fill_polygons,
    context::SharedPaintContext,
    radii::elliptical_radii,
    style_values::{Rect, Values, frame, keyword, length_px_value, with_opacity},
};
use crate::{LengthValue, RValue, hsla};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Pixels, Point, Window, point, px, size};
use serde_json::Value;

const LETTERPRESS: &str =
    "Apple does not publish how iOS presses text into its background; it is drawn plainly";

/// Whether these properties are drawn, and why not. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    Some(match property {
        // Layout applies these two.
        "subtreeFit" | "spacePriority" => Ok(()),
        "contentRedaction" | "concentricCornerMinimum" => Ok(()),
        "textLetterpress" if keyword(values, property) == Some("letterpress") => Err(LETTERPRESS),
        "textLetterpress" => Ok(()),
        _ => return None,
    })
}

/// The share of the text color that redacted content keeps.
const REDACTED: f32 = 0.16;

pub(super) fn redacted(values: &Values) -> bool {
    matches!(
        keyword(values, "contentRedaction"),
        Some("placeholder" | "privacy")
    )
}

/// The bar for a line of text: from the baseline up to the height of the capitals.
pub(super) fn paint_bar(
    (left, baseline): (f32, f32),
    width: f32,
    capitals: f32,
    ink: gpui::Hsla,
    window: &mut Window,
) {
    let bar = Bounds {
        origin: point(px(left), px(baseline - capitals)),
        size: size(px(width), px(capitals)),
    };
    let radius = px((capitals / 5.0).min(width / 2.0));
    crate::transform::fill_rect(
        window,
        bar,
        Corners::all(radius),
        with_opacity(ink, REDACTED),
    );
}

/// The box for a picture.
pub(super) fn paint_box(area: Rect, values: &Values, opacity: f32, window: &mut Window) {
    let ink = with_opacity(
        hsla(super::style_values::color_value(values, "color").unwrap_or(0x000000ff)),
        opacity,
    );
    crate::transform::fill_rect(
        window,
        area,
        Corners::default(),
        with_opacity(ink, REDACTED),
    );
}

const CORNERS: [(&str, bool, bool); 4] = [
    ("borderTopLeftRadius", false, false),
    ("borderTopRightRadius", true, false),
    ("borderBottomRightRadius", true, true),
    ("borderBottomLeftRadius", false, true),
];

/// Gives every concentric box the radii that its place in the box around it asks for. A
/// corner with a radius of its own keeps it.
pub(super) fn follow_containers(root: &BoxNode, context: &mut SharedPaintContext) {
    if context
        .styles
        .values()
        .any(|values| values.contains_key("concentricCornerMinimum"))
    {
        follow(root, None, context);
    }
}

fn follow(node: &BoxNode, outer: Option<(Rect, [f32; 4])>, context: &mut SharedPaintContext) {
    let rect = frame(node);
    let mut around = outer;
    if node.kind != "text"
        && let Some(values) = context.styles.get_mut(&node.id)
    {
        if let (Some(least), Some((container, radii))) =
            (length_px_value(values, "concentricCornerMinimum"), outer)
        {
            for ((name, right, bottom), radius) in CORNERS.into_iter().zip(radii) {
                let across = if right {
                    container.right() - rect.right()
                } else {
                    rect.left() - container.left()
                };
                let down = if bottom {
                    container.bottom() - rect.bottom()
                } else {
                    rect.top() - container.top()
                };
                let radius = (radius - f32::from(across.max(down)).max(0.0)).max(least);
                values
                    .entry(name.to_owned())
                    .or_insert(RValue::Length(LengthValue::Px(radius)));
            }
        }
        let own = elliptical_radii(values, rect);
        let own = [
            own.top_left,
            own.top_right,
            own.bottom_right,
            own.bottom_left,
        ]
        .map(|corner| corner.horizontal);
        if own.iter().any(|radius| *radius > 0.0) {
            around = Some((rect, own));
        }
    }
    for child in &node.children {
        follow(child, around, context);
    }
}

fn particles(node: &Value) -> Option<sm::Particles> {
    use serde::Deserialize;
    sm::Particles::deserialize(node.get("particles")?).ok()
}

/// The particles of an element, over its background and under its content.
pub(super) fn paint_particles(
    node: &BoxNode,
    entry: &Value,
    scale: f32,
    opacity: f32,
    window: &mut Window,
) {
    let Some(particles) = particles(entry) else {
        return;
    };
    let origin = frame(node).origin;
    for particle in particles.settled() {
        let part = |value: f64| (value * 255.0).round() as u32;
        let [red, green, blue, alpha] = particle.color.map(part);
        let ink = with_opacity(hsla(red << 24 | green << 16 | blue << 8 | alpha), opacity);
        let middle = point(
            origin.x + px(particle.x as f32 * scale),
            origin.y + px(particle.y as f32 * scale),
        );
        let (width, height) = (
            particle.width as f32 * scale,
            particle.height as f32 * scale,
        );
        let shape = turned_shape(middle, (width, height), particle.angle, particle.round);
        fill_polygons(&[shape], ink, window);
    }
}

/// A turned rectangle or ellipse as a polygon.
fn turned_shape(
    middle: Point<Pixels>,
    (width, height): (f32, f32),
    degrees: f64,
    round: bool,
) -> Vec<Point<Pixels>> {
    let (sin, cos) = (degrees.to_radians() as f32).sin_cos();
    let at = |x: f32, y: f32| {
        let (x, y) = (x * width / 2.0, y * height / 2.0);
        point(
            middle.x + px(x * cos - y * sin),
            middle.y + px(x * sin + y * cos),
        )
    };
    if !round {
        return vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
    }
    let steps = 32;
    (0..steps)
        .map(|step| {
            let turn = std::f32::consts::TAU * step as f32 / steps as f32;
            at(turn.cos(), turn.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderEnv;
    use serde_json::json;

    #[test]
    fn a_concentric_corner_is_parallel_to_the_corner_around_it() {
        // SwiftUI on macOS 26, a 200 pt container with a radius of 40 pt. Measured radii of
        // the inner corners: 30, 10 and the minimum of 12 pt.
        let radius = |left: f64, top: f64, least: f64| {
            let length = |value: f64| json!({"kind": "length", "value": value, "unit": "px"});
            let model = json!({"components": [{"id": "c", "root": {
                "kind": "element", "id": "outer", "tag": "div",
                "style": [{"property": "borderRadius", "value": length(40.0)}],
                "children": [{"kind": "element", "id": "inner", "tag": "div", "style": [
                    {"property": "concentricCornerMinimum", "value": length(least)}
                ]}]
            }}]});
            let mut context =
                crate::shared::node_styles::shared_paint_context(&model, &RenderEnv::default())
                    .expect("context");
            let tree: BoxNode = serde_json::from_value(json!({
                "id": "outer", "kind": "element", "x": 0, "y": 0, "width": 200, "height": 200,
                "children": [{"id": "inner", "kind": "element", "x": left, "y": top,
                    "width": 180.0 - left, "height": 180.0 - top, "children": []}]
            }))
            .expect("box");
            follow_containers(&tree, &mut context);
            length_px_value(&context.styles["inner"], "borderTopLeftRadius")
        };
        assert_eq!(radius(10.0, 10.0, 4.0), Some(30.0));
        assert_eq!(radius(10.0, 30.0, 4.0), Some(10.0));
        assert_eq!(radius(30.0, 10.0, 4.0), Some(10.0));
        assert_eq!(radius(50.0, 50.0, 12.0), Some(12.0));
        assert_eq!(radius(0.0, 20.0, 4.0), Some(20.0));
    }

    #[test]
    fn a_quarter_turn_swaps_the_sides_of_a_particle() {
        let turned = turned_shape(point(px(10.0), px(10.0)), (8.0, 2.0), 90.0, false);
        let xs = turned.iter().map(|at| f32::from(at.x));
        let ys = turned.iter().map(|at| f32::from(at.y));
        assert!((xs.fold(0.0, f32::max) - 11.0).abs() < 1e-4);
        assert!((ys.fold(0.0, f32::max) - 14.0).abs() < 1e-4);
    }

    #[test]
    fn letterpress_is_reported() {
        let values = Values::from([(
            "textLetterpress".to_owned(),
            RValue::Keyword("letterpress".into()),
        )]);
        assert_eq!(support(&values, "textLetterpress"), Some(Err(LETTERPRESS)));
        assert_eq!(support(&Values::new(), "textLetterpress"), Some(Ok(())));
    }
}
