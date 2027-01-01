//! The natural size and ratio of images, canvases and SVG elements.

use super::lengths::positive_pair;
use crate::{
    engine::{
        controls::{HtmlNonNegativeInteger, html_non_negative_integer},
        image_crop, image_resolution,
        model_text::{literal_expr, number_prop},
        style_values::keyword,
    },
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

/// The natural width and height of an image as `imageOrientation` shows it (CSS Images 3
/// §image-orientation). The model has the size after the Exif orientation, which is what
/// `from-image` shows. The other values start from the stored pixels.
pub(super) fn image_natural_sides(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
) -> (Option<f64>, Option<f64>) {
    let sides = oriented_natural_sides(element, style);
    // CSS Images 5 §object-view-box: the view box is the natural size.
    if let (Some(width), Some(height)) = sides
        && let Some(Ok(area)) = image_crop::view_box(style, env, (width, height))
    {
        return (Some(area.width), Some(area.height));
    }
    sides
}

pub(in crate::engine) fn oriented_natural_sides(
    element: &sm::Element,
    style: &ComputedStyle,
) -> (Option<f64>, Option<f64>) {
    let resolution = image_resolution::of(style);
    let sides = (
        number_prop(element, "intrinsicWidth").map(|width| width / resolution),
        number_prop(element, "intrinsicHeight").map(|height| height / resolution),
    );
    let orientation =
        keyword(&style.values, sm::StyleProperty::ImageOrientation).unwrap_or("from-image");
    if orientation == "from-image" {
        return sides;
    }
    // Exif orientations 5 to 8 are quarter turns.
    let stored_turned =
        number_prop(element, "intrinsicOrientation").is_some_and(|orientation| orientation >= 5.0);
    let shown_turned = matches!(
        orientation,
        "rotate-90" | "rotate-270" | "flip-rotate-90" | "flip-rotate-270"
    );
    if stored_turned != shown_turned {
        (sides.1, sides.0)
    } else {
        sides
    }
}

/// The size of an image with an `auto` side, once its file has one. HTML gives the `width` and
/// `height` attributes as `aspect-ratio: auto width / height`, where `auto` stands for the ratio
/// of the file (CSS Sizing 4 §aspect-ratio). An attribute still sets a side without a style.
/// `None` when no style asks for `auto`.
fn size_with_the_ratio_of_the_file(
    element: &sm::Element,
    style: &ComputedStyle,
    (width, height): (f64, f64),
) -> Option<(f64, f64)> {
    use sm::StyleProperty as P;
    let auto = |side| keyword(&style.values, side) == Some("auto");
    if !auto(P::Width) && !auto(P::Height) {
        return None;
    }
    let attribute = |side, name| {
        let open =
            !style.values.contains_key(&side) && !style.unresolved_values.contains_key(&side);
        number_prop(element, name).filter(|value| open && *value > 0.0)
    };
    let scale = attribute(P::Width, "width")
        .map(|given| given / width)
        .or_else(|| attribute(P::Height, "height").map(|given| given / height))
        .unwrap_or(1.0);
    Some((width * scale, height * scale))
}

pub(in crate::engine) fn replaced_intrinsic(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<(f64, f64)> {
    match element.tag.as_str() {
        "input" | "select" | "textarea" => Some((0.0, 0.0)),
        "video" => Some((0.0, 0.0)),
        "canvas" => {
            let dimension = |name: &str, fallback: f64| match element.props.get(name) {
                None => Some(fallback),
                Some(expr) => {
                    let raw = literal_expr(expr)?;
                    match html_non_negative_integer(&raw) {
                        HtmlNonNegativeInteger::Value(value)
                            if value <= MAX_PROVEN_CANVAS_DIMENSION =>
                        {
                            Some(value)
                        }
                        HtmlNonNegativeInteger::Value(_) | HtmlNonNegativeInteger::TooLarge => None,
                        HtmlNonNegativeInteger::Invalid => Some(fallback),
                    }
                }
            };
            Some((dimension("width", 300.0)?, dimension("height", 150.0)?))
        }
        "img" => {
            let (natural_width, natural_height) = image_natural_sides(element, style, env);
            if let Some(natural) = positive_pair(natural_width, natural_height)
                && let Some(size) = size_with_the_ratio_of_the_file(element, style, natural)
            {
                return Some(size);
            }
            let width = number_prop(element, "width").or(natural_width);
            let height = number_prop(element, "height").or(natural_height);
            match (width, height) {
                (Some(width), Some(height)) if width > 0.0 && height > 0.0 => Some((width, height)),
                _ => None,
            }
        }
        "svg" => svg_default_object_size(element),
        _ => None,
    }
}

/// HTML reflects canvas dimensions as `unsigned long`; reflection uses the inclusive
/// range 0..=2^31-1. Larger attribute integers are syntactically valid, but finite
/// canvas implementations do not prove that they use the mathematical value as the
/// bitmap dimension, so layout keeps that natural dimension unknown.
const MAX_PROVEN_CANVAS_DIMENSION: f64 = 2_147_483_647.0;

/// The viewBox width and height of an outer `<svg>`. `Ok(None)` means no viewBox attribute.
/// A non-literal value, a token that is not a finite number, a wrong count or a non-positive
/// size is unproven (`Err`), never read as "no viewBox" (which would claim the 300×150
/// default object size).
fn svg_view_box_size(element: &sm::Element) -> Result<Option<(f64, f64)>, ()> {
    let Some(expr) = element.props.get("viewBox") else {
        return Ok(None);
    };
    let view_box = literal_expr(expr).ok_or(())?;
    let parts = view_box
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().ok().filter(|value| value.is_finite()))
        .collect::<Option<Vec<f64>>>()
        .ok_or(())?;
    match parts.as_slice() {
        &[_, _, width, height] if width > 0.0 && height > 0.0 => Ok(Some((width, height))),
        _ => Err(()),
    }
}

/// Whether an outer `<svg>` has a view box and says no width or height itself.
pub(in crate::engine) fn has_only_a_ratio(element: &sm::Element) -> bool {
    element.tag == "svg"
        && ["width", "height"]
            .iter()
            .all(|side| !element.props.contains_key(*side))
        && matches!(svg_view_box_size(element), Ok(Some(_)))
}

/// Fallback intrinsic object size of an outer `<svg>` when CSS layout asks for its natural
/// dimensions. SVG 2 §8.12 feeds the used width/height sizing values and the viewBox ratio
/// into the CSS Images 3 §4.3.1 default sizing algorithm; with no constraint the default
/// object size is 300×150 and a ratio-only SVG uses the contain constraint.
pub(super) fn svg_default_object_size(element: &sm::Element) -> Option<(f64, f64)> {
    if element.tag != "svg" {
        return None;
    }
    let view_box = svg_view_box_size(element).ok()?;
    let width = number_prop(element, "width");
    let height = number_prop(element, "height");
    let ratio = positive_pair(width, height)
        .map(|(width, height)| width / height)
        .or(view_box.map(|(width, height)| width / height));
    Some(match (width, height, ratio) {
        (Some(width), Some(height), _) if width > 0.0 && height > 0.0 => (width, height),
        (Some(width), None, Some(ratio)) if width > 0.0 => (width, width / ratio),
        (None, Some(height), Some(ratio)) if height > 0.0 => (height * ratio, height),
        (Some(width), None, _) if width > 0.0 => (width, 150.0),
        (None, Some(height), _) if height > 0.0 => (300.0, height),
        // A ratio-only outer SVG has a percentage intrinsic width in CSS layout. In an
        // unconstrained/max-content negotiation that width falls back to the 300px default
        // object width, and the ratio determines the height.
        (None, None, Some(ratio)) => (300.0, 300.0 / ratio),
        _ => (300.0, 150.0),
    })
}

#[cfg(test)]
mod tests {
    use super::replaced_intrinsic;
    use crate::{
        engine::tests::{element, text},
        style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment},
    };
    use dui_core::source_model as sm;

    fn test_env() -> LayoutEnvironment {
        LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        }
    }

    #[test]
    fn button_content_is_not_treated_as_intrinsically_replaced() {
        let button = element("button", "button", vec![text("text", "Open")]);
        assert_eq!(
            replaced_intrinsic(&button, &ComputedStyle::default(), test_env()),
            None
        );
    }

    #[test]
    fn canvas_dimensions_use_html_non_negative_integer_parsing() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn canvas(width: &str) -> sm::Element {
            let mut canvas = element("canvas", "canvas", Vec::new());
            canvas.props.insert("width".to_owned(), literal(width));
            canvas.props.insert("height".to_owned(), literal("20"));
            canvas
        }

        let natural = |canvas: &sm::Element| {
            replaced_intrinsic(canvas, &ComputedStyle::default(), test_env())
        };
        assert_eq!(natural(&canvas("42junk")), Some((42.0, 20.0)));
        assert_eq!(natural(&canvas(" +42")), Some((42.0, 20.0)));
        assert_eq!(natural(&canvas("0.5")), Some((0.0, 20.0)));
        assert_eq!(natural(&canvas("-0")), Some((0.0, 20.0)));
        assert_eq!(natural(&canvas("-1")), Some((300.0, 20.0)));
        assert_eq!(natural(&canvas("invalid")), Some((300.0, 20.0)));
        assert_eq!(
            natural(&canvas("2147483647")),
            Some((2_147_483_647.0, 20.0))
        );
        assert_eq!(natural(&canvas("2147483648")), None);
        assert_eq!(natural(&canvas("9007199254740992")), None);
        assert_eq!(
            natural(&canvas("00000000000000000000000000000042")),
            Some((42.0, 20.0))
        );

        let mut unknown = canvas("20");
        unknown
            .props
            .insert("width".to_owned(), sm::Expr::ViewportWidth);
        assert_eq!(
            replaced_intrinsic(&unknown, &ComputedStyle::default(), test_env()),
            None
        );
    }
}
