//! Owns the painted rectangle of a laid out box after its transforms.

use super::model_queries::element_style_value;
use dui_core::source_model::{self as sm};
use dui_layout::{BoxNode, LayoutFacts};

#[derive(Clone, Copy, Debug)]
pub(super) struct Affine {
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) c: f64,
    pub(super) d: f64,
    pub(super) e: f64,
    pub(super) f: f64,
}

impl Affine {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    fn translate(x: f64, y: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: x,
            f: y,
        }
    }

    fn multiply(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            e: self.a * rhs.e + self.c * rhs.f + self.e,
            f: self.b * rhs.e + self.d * rhs.f + self.f,
        }
    }

    fn point(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct VisualRect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) matrix: Option<Affine>,
}

fn transform_length_px(
    length: &sm::Length,
    reference: f64,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    zoom: f64,
) -> Option<f64> {
    let value = match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Dp => length.value,
        sm::LengthUnit::Rem | sm::LengthUnit::Em => length.value * root_font_size,
        sm::LengthUnit::Pt => length.value * 4.0 / 3.0,
        sm::LengthUnit::Percent => length.value * reference / 100.0,
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            length.value * viewport_width / 100.0
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            length.value * viewport_height / 100.0
        }
        sm::LengthUnit::Vmin => length.value * viewport_width.min(viewport_height) / 100.0,
        sm::LengthUnit::Vmax => length.value * viewport_width.max(viewport_height) / 100.0,
        sm::LengthUnit::Sp
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => return None,
    };
    (value.is_finite() && zoom.is_finite() && zoom > 0.0).then_some(
        value
            * if length.unit == sm::LengthUnit::Percent {
                1.0
            } else {
                zoom
            },
    )
}

fn origin_length(
    element: Option<&sm::Element>,
    property: sm::StyleProperty,
    reference: f64,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    zoom: f64,
) -> Option<f64> {
    match element_style_value(element, property) {
        None => Some(reference / 2.0),
        Some(sm::StyleValue::Length { value, unit }) => transform_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            reference,
            viewport_width,
            viewport_height,
            root_font_size,
            zoom,
        ),
        Some(_) => None,
    }
}

/// The paint transform layout computed for a box, when it keeps the box in its plane. A box
/// that takes no transform, such as a non-replaced inline box, has none.
fn layout_planar_matrix(node: &BoxNode) -> Option<Affine> {
    // Layout leaves a transform it cannot resolve out of the matrix and says so.
    let unresolved = node.unresolved.iter().any(|reason| {
        let property = reason.split(':').next().unwrap_or_default();
        property == "transform"
            || property.starts_with("transformOrigin")
            || property.starts_with("perspective")
            || property.starts_with("offset")
    });
    if unresolved {
        return None;
    }
    let Some(transform) = &node.transform else {
        return Some(Affine::identity());
    };
    let full = transform.local;
    // The points of the box have no depth of their own, so only what they map to counts. The
    // perspective of the parent does nothing to a box that stays in its plane.
    let planar = [0, 1, 3]
        .iter()
        .all(|&column| full[2][column].abs() <= 1e-9);
    let [a, b, c, d, e, f] =
        dui_layout::transform::affine(&dui_layout::transform::plane(&full)).filter(|_| planar)?;
    Some(Affine { a, b, c, d, e, f })
}

/// The transform of an element from its style alone, for the content of an `svg`, which the
/// layout gives no matrix.
fn element_transform_matrix(
    element: Option<&sm::Element>,
    width: f64,
    height: f64,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    zoom: f64,
) -> Option<Affine> {
    let mut matrix = Affine::identity();
    match element_style_value(element, sm::StyleProperty::Transform) {
        None => {}
        Some(sm::StyleValue::Transforms { operations }) => {
            let lengths = |length: &sm::Length, basis: f64| {
                transform_length_px(
                    length,
                    basis,
                    viewport_width,
                    viewport_height,
                    root_font_size,
                    zoom,
                )
            };
            let full =
                dui_layout::transform::operations_matrix(operations, width, height, &lengths)?;
            // Only a planar transform keeps the box in its plane without depth evidence.
            let planar = full[2] == [0.0, 0.0, 1.0, 0.0]
                && (0..4).all(|row| row == 2 || full[row][2] == 0.0);
            let [a, b, c, d, e, f] =
                dui_layout::transform::affine(&dui_layout::transform::plane(&full))
                    .filter(|_| planar)?;
            matrix = Affine { a, b, c, d, e, f };
        }
        Some(_) => return None,
    }
    let origin_x = origin_length(
        element,
        sm::StyleProperty::TransformOriginX,
        width,
        viewport_width,
        viewport_height,
        root_font_size,
        zoom,
    )?;
    let origin_y = origin_length(
        element,
        sm::StyleProperty::TransformOriginY,
        height,
        viewport_width,
        viewport_height,
        root_font_size,
        zoom,
    )?;
    Some(
        Affine::translate(origin_x, origin_y)
            .multiply(matrix)
            .multiply(Affine::translate(-origin_x, -origin_y)),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_visual_rects(
    node: &BoxNode,
    parent: Option<(&BoxNode, Option<Affine>)>,
    inside_svg: bool,
    elements: &std::collections::BTreeMap<String, &sm::Element>,
    facts: &LayoutFacts,
    animation_translations: &std::collections::BTreeMap<String, Option<(f64, f64)>>,
    viewport_width: f64,
    viewport_height: f64,
    root_font_size: f64,
    out: &mut std::collections::BTreeMap<String, Option<VisualRect>>,
) {
    let element = elements.get(&node.id).copied();
    let zoom = facts
        .get(&node.id)
        .and_then(|fact| fact.effective_zoom)
        .filter(|zoom| zoom.is_finite() && *zoom > 0.0)
        .unwrap_or(1.0);
    let (relative_x, relative_y, parent_world) = if let Some((parent, world)) = parent {
        (node.x - parent.x, node.y - parent.y, world)
    } else {
        (node.x, node.y, Some(Affine::identity()))
    };
    let base = parent_world.map(|world| world.multiply(Affine::translate(relative_x, relative_y)));
    let local = base.and_then(|_| {
        if let Some(translation) = animation_translations.get(&node.id) {
            // Absolute translations commute with transform-origin offsets.
            translation.map(|(x, y)| Affine::translate(x * zoom, y * zoom))
        } else if !inside_svg {
            layout_planar_matrix(node)
        } else {
            element_transform_matrix(
                element,
                node.width,
                node.height,
                viewport_width,
                viewport_height,
                root_font_size,
                zoom,
            )
        }
    });
    let world = base.zip(local).map(|(base, local)| base.multiply(local));
    let visual = world.and_then(|world| {
        let points = [
            world.point(0.0, 0.0),
            world.point(node.width, 0.0),
            world.point(0.0, node.height),
            world.point(node.width, node.height),
        ];
        let min_x = points
            .iter()
            .map(|point| point.0)
            .fold(f64::INFINITY, f64::min);
        let max_x = points
            .iter()
            .map(|point| point.0)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = points
            .iter()
            .map(|point| point.1)
            .fold(f64::INFINITY, f64::min);
        let max_y = points
            .iter()
            .map(|point| point.1)
            .fold(f64::NEG_INFINITY, f64::max);
        let rect = VisualRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
            matrix: Some(world),
        };
        [rect.x, rect.y, rect.width, rect.height]
            .iter()
            .all(|value| value.is_finite())
            .then_some(rect)
    });
    out.insert(node.id.clone(), visual);
    for child in &node.children {
        collect_visual_rects(
            child,
            Some((node, world)),
            inside_svg || node.tag.as_deref() == Some("svg"),
            elements,
            facts,
            animation_translations,
            viewport_width,
            viewport_height,
            root_font_size,
            out,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{VisualRect, collect_visual_rects, layout_planar_matrix, transform_length_px};
    use crate::browserless_expand::model_queries::collect_expanded_elements;
    use dui_core::source_model::{self as sm, SourceModel};
    use dui_layout::{BoxNode, LayoutInput, layout_model_with_inline_containment};
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn transform_lengths_scale_non_percentage_units_by_effective_zoom() {
        let px = sm::Length {
            value: 10.0,
            unit: sm::LengthUnit::Px,
        };
        assert_eq!(
            transform_length_px(&px, 40.0, 0.0, 0.0, 16.0, 2.0),
            Some(20.0)
        );
        let percent = sm::Length {
            value: 50.0,
            unit: sm::LengthUnit::Percent,
        };
        assert_eq!(
            transform_length_px(&percent, 40.0, 0.0, 0.0, 16.0, 2.0),
            Some(20.0)
        );
        let rem = sm::Length {
            value: 1.0,
            unit: sm::LengthUnit::Rem,
        };
        assert_eq!(
            transform_length_px(&rem, 40.0, 0.0, 0.0, 16.0, 2.0),
            Some(32.0)
        );
        assert_eq!(transform_length_px(&px, 40.0, 0.0, 0.0, 16.0, 0.0), None);
    }

    /// The visual rectangles of `children` in a block, by element id.
    fn visual_rects(children: Vec<Value>) -> (BoxNode, BTreeMap<String, Option<VisualRect>>) {
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0".repeat(64)}],
            "screens":[],
            "components":[{"id":"root","name":"root","location":rect_location(),
                "root":rect_element("root", "div", &[("display", keyword_json("block"))], children)}]
        }))
        .expect("valid test source model");
        let input = LayoutInput {
            component: "root".to_owned(),
            width: 800.0,
            height: 600.0,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        let (tree, facts) =
            layout_model_with_inline_containment(&model, &input, &mut measurer, &BTreeSet::new())
                .expect("layout");
        let mut elements = BTreeMap::new();
        collect_expanded_elements(&model.components[0].root, &mut elements);
        let mut visuals = BTreeMap::new();
        collect_visual_rects(
            &tree.root,
            None,
            false,
            &elements,
            &facts,
            &BTreeMap::new(),
            800.0,
            600.0,
            16.0,
            &mut visuals,
        );
        (tree.root, visuals)
    }

    fn rect_location() -> Value {
        json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
    }

    fn rect_element(id: &str, tag: &str, style: &[(&str, Value)], children: Vec<Value>) -> Value {
        let style: Vec<_> = style
            .iter()
            .map(|(property, value)| {
                json!({"property":property,"value":value,
                    "from":{"syntax":"inline","text":property,"location":rect_location()}})
            })
            .collect();
        json!({"kind":"element","id":id,"tag":tag,"props":{},"style":style,
            "children":children,"location":rect_location()})
    }

    fn keyword_json(value: &str) -> Value {
        json!({"kind":"keyword","value":value})
    }

    fn px_json(value: f64) -> Value {
        json!({"kind":"length","value":value,"unit":"px"})
    }

    fn rect_of(visuals: &BTreeMap<String, Option<VisualRect>>, id: &str) -> [f64; 4] {
        let rect = visuals[id].as_ref().unwrap_or_else(|| panic!("{id}"));
        [rect.x, rect.y, rect.width, rect.height].map(|value| (value * 1000.0).round() / 1000.0)
    }

    // Expected rectangles are `getBoundingClientRect()` in Chrome 151.
    #[test]
    fn a_transform_moves_the_visual_rectangle_of_transformable_boxes_only() {
        let translate = |x: f64, y: f64| {
            json!({"kind":"transforms","operations":[{"translate":{
                "x":{"value":x,"unit":"px"},"y":{"value":y,"unit":"px"}}}]})
        };
        let words = |id: &str| {
            json!({"kind":"text","id":id,"location":rect_location(),
                "parts":[{"kind":"literal","value":"inline"}]})
        };
        let span = |id: &str, extra: &[(&str, Value)]| {
            let mut style = vec![("display", keyword_json("inline"))];
            style.extend_from_slice(extra);
            rect_element(id, "span", &style, vec![words(&format!("{id}-text"))])
        };
        // CSS Transforms 1 §2: a non-replaced inline box takes no transform.
        let (_, still) = visual_rects(vec![span("plain", &[])]);
        let (_, moved) = visual_rects(vec![span("plain", &[("transform", translate(50.0, 7.0))])]);
        assert_eq!(rect_of(&moved, "plain"), rect_of(&still, "plain"));

        let sized = |extra: &[(&'static str, Value)]| {
            let mut style = vec![("width", px_json(100.0)), ("height", px_json(50.0))];
            style.extend_from_slice(extra);
            style
        };
        let absolute = sized(&[
            ("position", keyword_json("absolute")),
            ("left", px_json(0.0)),
            ("top", px_json(0.0)),
            ("transform", translate(50.0, 7.0)),
        ]);
        let (_, visuals) = visual_rects(vec![span("out", &absolute)]);
        assert_eq!(rect_of(&visuals, "out"), [50.0, 7.0, 100.0, 50.0]);

        let picture = |extra: &[(&'static str, Value)]| {
            let mut style = sized(&[("display", keyword_json("inline"))]);
            style.extend_from_slice(extra);
            visual_rects(vec![rect_element("picture", "img", &style, vec![])]).1
        };
        let [x, y, width, height] = rect_of(&picture(&[]), "picture");
        assert_eq!(
            rect_of(&picture(&[("transform", translate(50.0, 7.0))]), "picture"),
            [x + 50.0, y + 7.0, width, height]
        );
    }

    #[test]
    fn the_visual_rectangle_turns_about_the_reference_box() {
        let mut style = vec![
            ("display", keyword_json("block")),
            ("width", px_json(100.0)),
            ("height", px_json(50.0)),
            ("transformReferenceBox", keyword_json("contentBox")),
            (
                "transform",
                json!({"kind":"transforms","operations":[{"rotate":{"degrees":90.0}}]}),
            ),
        ];
        for (line, side, width) in [
            ("borderTopStyle", "borderTopWidth", 10.0),
            ("borderRightStyle", "borderRightWidth", 10.0),
            ("borderBottomStyle", "borderBottomWidth", 10.0),
            ("borderLeftStyle", "borderLeftWidth", 30.0),
        ] {
            style.push((line, keyword_json("solid")));
            style.push((side, px_json(width)));
        }
        let (_, visuals) = visual_rects(vec![rect_element("turned", "div", &style, vec![])]);
        assert_eq!(rect_of(&visuals, "turned"), [45.0, -45.0, 70.0, 140.0]);
    }

    #[test]
    fn a_transform_that_layout_cannot_resolve_leaves_the_visual_rectangle_unknown() {
        let (mut root, _) = visual_rects(vec![]);
        assert!(layout_planar_matrix(&root).is_some());
        root.unresolved.push("perspective: no value".to_owned());
        assert!(layout_planar_matrix(&root).is_none());
    }
}
