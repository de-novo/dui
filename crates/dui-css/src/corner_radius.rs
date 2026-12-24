//! Corners with two radii (CSS Backgrounds 3 §4.1): the first is horizontal, the second
//! vertical. The model names the vertical one apart, and only where it differs.

use dui_core::source_model::{StyleProperty as P, StyleValue as V};

/// The CSS longhand of a corner, its horizontal radius and its vertical one.
pub const CORNERS: [(&str, P, P); 4] = [
    (
        "border-top-left-radius",
        P::BorderTopLeftRadius,
        P::BorderTopLeftRadiusY,
    ),
    (
        "border-top-right-radius",
        P::BorderTopRightRadius,
        P::BorderTopRightRadiusY,
    ),
    (
        "border-bottom-right-radius",
        P::BorderBottomRightRadius,
        P::BorderBottomRightRadiusY,
    ),
    (
        "border-bottom-left-radius",
        P::BorderBottomLeftRadius,
        P::BorderBottomLeftRadiusY,
    ),
];

/// The vertical radius that `css_property` can write, by the name of its corner.
pub fn vertical(css_property: &str) -> Option<P> {
    (CORNERS.iter())
        .find(|(corner, ..)| *corner == css_property)
        .map(|(_, _, vertical)| *vertical)
}

/// The two radii of a corner whose winning value states two. A value with one radius is a
/// plain length, which needs no splitting.
pub fn split(css_property: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let (_, horizontal, vertical) =
        (CORNERS.iter()).find(|(corner, ..)| *corner == css_property)?;
    let words = crate::css_text::css_words(raw.trim());
    let [x, y] = words.as_slice() else {
        return None;
    };
    let radius = |word: &str| {
        let value = crate::value::length(word)?;
        let negative = matches!(value, V::Length { value, .. } if value < 0.0);
        (!negative).then_some(value)
    };
    Some(vec![(*horizontal, radius(x)?), (*vertical, radius(y)?)])
}

/// The properties an inline declaration of a corner writes.
pub fn inline_properties(css_property: &str) -> Option<[P; 2]> {
    (CORNERS.iter())
        .find(|(corner, ..)| *corner == css_property)
        .map(|(_, horizontal, vertical)| [*horizontal, *vertical])
}

/// What an inline declaration of a corner gives one of its properties, where that is not the
/// declared value itself. One radius counts for both directions, so it also takes back a
/// vertical radius that a style sheet gave.
pub fn inline_value(css_property: &str, property: P, declared: &V) -> Option<V> {
    let vertical = property == vertical(css_property)?;
    match declared {
        V::Unresolved { text, .. } => {
            let radii = split(css_property, text)?;
            radii.into_iter().nth(usize::from(vertical)).map(|(_, v)| v)
        }
        V::Length { .. } | V::Clamp { .. } if vertical => Some(V::Keyword {
            value: "auto".into(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::LengthUnit;

    fn length(value: f64, unit: LengthUnit) -> V {
        V::Length { value, unit }
    }

    #[test]
    fn a_corner_with_two_radii_keeps_both() {
        assert_eq!(
            split("border-top-left-radius", "30px 25%"),
            Some(vec![
                (P::BorderTopLeftRadius, length(30.0, LengthUnit::Px)),
                (P::BorderTopLeftRadiusY, length(25.0, LengthUnit::Percent)),
            ])
        );
        for raw in [
            "30px",
            "30px -1px",
            "1px 2px 3px",
            "inherit",
            "var(--r) 1px",
        ] {
            assert_eq!(split("border-top-left-radius", raw), None, "{raw}");
        }
        assert_eq!(split("border-radius", "1px 2px"), None);
    }

    #[test]
    fn an_inline_corner_writes_both_radii() {
        let css = "border-top-left-radius";
        let radii = |declared: &V| {
            inline_properties(css)
                .expect("a corner")
                .map(|property| inline_value(css, property, declared))
        };
        let two = V::Unresolved {
            text: "30px 10px".into(),
            reason: String::new(),
            refinement: None,
        };
        assert_eq!(
            radii(&two),
            [30.0, 10.0].map(|value| Some(length(value, LengthUnit::Px)))
        );
        let auto = V::Keyword {
            value: "auto".into(),
        };
        assert_eq!(radii(&length(5.0, LengthUnit::Px)), [None, Some(auto)]);
        let inherit = V::Keyword {
            value: "inherit".into(),
        };
        assert_eq!(radii(&inherit), [None, None]);
        assert_eq!(inline_properties("border-radius"), None);
    }

    #[test]
    fn the_shorthand_gives_each_corner_both_radii() {
        let written = |value: &str| {
            let parts = crate::simple_shorthand::expand("border-radius", value)?;
            let texts = parts.into_iter().map(|(_, text)| text.unwrap_or_default());
            Some(texts.collect::<Vec<_>>())
        };
        let corners = |texts: [&str; 4]| Some(texts.map(str::to_owned).to_vec());
        assert_eq!(
            written("30px 0 / 10px 20px"),
            corners(["30px 10px", "0 20px", "30px 10px", "0 20px"])
        );
        assert_eq!(
            written("1px 2px 3px/4px"),
            corners(["1px 4px", "2px 4px", "3px 4px", "2px 4px"])
        );
        assert_eq!(written("5px / 5px"), corners(["5px"; 4]));
        assert_eq!(written("1px 2px"), corners(["1px", "2px", "1px", "2px"]));
        for invalid in ["1px 2px 3px 4px 5px", "/ 2px", "1px /", "1px / 2px / 3px"] {
            assert_eq!(written(invalid), None, "{invalid}");
        }
    }
}
