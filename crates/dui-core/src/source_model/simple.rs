//! Style properties whose value is one scalar, described by data instead of by code.
//!
//! Most on-screen style concepts are one keyword, color, number or length with fixed
//! bounds. [`SIMPLE_STYLES`] states those facts once per property: what the value may be,
//! whether children inherit it, and whether it can move or size a box. Validation,
//! inheritance, layout classification and reader capabilities read this table, so a new
//! simple concept needs an enum variant, a schema name and one row here.
//!
//! The table is platform-neutral. How a platform spells the concept belongs to that
//! platform's input conversion (for CSS, `dui_css::simple`).

use super::{LengthUnit, StyleProperty, StyleValue};

/// The value space of one simple style property. `Unresolved` and the explicit keyword
/// `inherit` are accepted for every property and are not repeated here.
#[derive(Clone, Copy, Debug)]
pub enum SimpleValue {
    /// One keyword of a closed set.
    Keywords(&'static [&'static str]),
    /// A color, or one of the listed keywords.
    Color(&'static [&'static str]),
    /// A finite number within inclusive bounds, or one of the listed keywords.
    Number {
        min: f64,
        max: f64,
        integer: bool,
        keywords: &'static [&'static str],
    },
    /// A length or length expression, or one of the listed keywords.
    Length {
        negative: bool,
        percent: bool,
        keywords: &'static [&'static str],
    },
}

#[derive(Clone, Copy, Debug)]
pub struct SimpleStyle {
    pub property: StyleProperty,
    /// The serialized model name.
    pub name: &'static str,
    pub inherited: bool,
    /// Whether a value can change the size or position of any laid-out box.
    pub affects_geometry: bool,
    pub value: SimpleValue,
}

impl SimpleStyle {
    pub fn accepts(&self, value: &StyleValue) -> bool {
        if matches!(value, StyleValue::Unresolved { .. }) {
            return true;
        }
        let keywords = match self.value {
            SimpleValue::Keywords(keywords)
            | SimpleValue::Color(keywords)
            | SimpleValue::Number { keywords, .. }
            | SimpleValue::Length { keywords, .. } => keywords,
        };
        if let StyleValue::Keyword { value } = value {
            return value == "inherit" || keywords.contains(&value.as_str());
        }
        match self.value {
            SimpleValue::Keywords(_) => false,
            SimpleValue::Color(_) => matches!(value, StyleValue::Color { .. }),
            SimpleValue::Number {
                min, max, integer, ..
            } => {
                matches!(value, StyleValue::Number { value }
                    if value.is_finite()
                        && *value >= min
                        && *value <= max
                        && (!integer || value.fract() == 0.0))
            }
            SimpleValue::Length {
                negative, percent, ..
            } => {
                let bounded = |value: f64, unit: LengthUnit| {
                    value.is_finite()
                        && (negative || value >= 0.0)
                        && (percent || unit != LengthUnit::Percent)
                };
                if let StyleValue::Length { value, unit } = value {
                    bounded(*value, *unit)
                } else if let StyleValue::Clamp {
                    min,
                    preferred,
                    max,
                } = value
                {
                    [min, preferred, max]
                        .into_iter()
                        .all(|length| bounded(length.value, length.unit))
                } else if let StyleValue::LengthExpression { expression } = value {
                    percent || !expression.contains_percentage()
                } else {
                    false
                }
            }
        }
    }
}

macro_rules! simple_styles {
    ($($variant:ident, $name:literal, $inherited:literal, $geometry:literal, $value:expr;)*) => {
        /// Every simple style property, in model declaration order.
        pub const SIMPLE_STYLES: &[SimpleStyle] = &[$(SimpleStyle {
            property: StyleProperty::$variant,
            name: $name,
            inherited: $inherited,
            affects_geometry: $geometry,
            value: $value,
        }),*];

        impl StyleProperty {
            /// The table row of a simple style property. Rows follow the declaration
            /// order of [`StyleProperty`], which is its `Ord`.
            pub fn simple(self) -> Option<&'static SimpleStyle> {
                SIMPLE_STYLES
                    .binary_search_by_key(&self, |row| row.property)
                    .ok()
                    .and_then(|row| SIMPLE_STYLES.get(row))
            }
        }

        /// A pattern matching every simple style property, for the matches that name each
        /// [`StyleProperty`](crate::source_model::StyleProperty) explicitly. A new row
        /// joins those matches without another edit.
        #[macro_export]
        macro_rules! simple_style_properties {
            () => { $($crate::source_model::StyleProperty::$variant)|* };
        }
    };
}

/// CSS `<color>` properties whose used value may be the element's own color.
const CURRENT_COLOR: &[&str] = &["currentcolor"];

simple_styles! {
    // variant, model name, inherited, affects geometry, value space
    FillRule, "fillRule", true, false, SimpleValue::Keywords(&["nonzero", "evenodd"]);
    ClipFillRule, "clipFillRule", true, false, SimpleValue::Keywords(&["nonzero", "evenodd"]);
    GradientStopColor, "gradientStopColor", false, false, SimpleValue::Color(CURRENT_COLOR);
    GradientStopOpacity, "gradientStopOpacity", false, false, UNIT_INTERVAL;
    TextAnchor, "textAnchor", true, true, SimpleValue::Keywords(&["start", "middle", "end"]);
    PaintOrder, "paintOrder", true, false, SimpleValue::Keywords(&[
        "fill stroke markers", "fill markers stroke", "stroke fill markers",
        "stroke markers fill", "markers fill stroke", "markers stroke fill",
    ]);
    EdgeRendering, "edgeRendering", true, false,
        SimpleValue::Keywords(&["auto", "speed", "crisp", "precise"]);
    StrokeScaling, "strokeScaling", false, false, SimpleValue::Keywords(&["scaled", "fixed"]);
    TextFillColor, "textFillColor", true, false, SimpleValue::Color(CURRENT_COLOR);
    GlyphSmoothing, "glyphSmoothing", true, false,
        SimpleValue::Keywords(&["auto", "none", "grayscale", "subpixel"]);
    DominantBaseline, "dominantBaseline", true, true, SimpleValue::Keywords(&[
        "auto", "text-bottom", "alphabetic", "ideographic", "middle", "central",
        "mathematical", "hanging", "text-top",
    ]);
    AlignmentBaseline, "alignmentBaseline", false, true, SimpleValue::Keywords(&[
        "baseline", "text-bottom", "alphabetic", "ideographic", "middle", "central",
        "mathematical", "hanging", "text-top",
    ]);
    MaskChannel, "maskChannel", false, false, SimpleValue::Keywords(&["luminance", "alpha"]);
    VectorColorInterpolation, "vectorColorInterpolation", true, false,
        SimpleValue::Keywords(&["auto", "srgb", "linear-rgb"]);
    FilterColorSpace, "filterColorSpace", true, false,
        SimpleValue::Keywords(&["auto", "srgb", "linear-srgb"]);
    FilterFloodColor, "filterFloodColor", false, false, SimpleValue::Color(CURRENT_COLOR);
    FilterFloodOpacity, "filterFloodOpacity", false, false, UNIT_INTERVAL;
    FilterLightingColor, "filterLightingColor", false, false, SimpleValue::Color(CURRENT_COLOR);
    ShapeX, "shapeX", false, true, SIGNED_LENGTH;
    ShapeY, "shapeY", false, true, SIGNED_LENGTH;
    ShapeCenterX, "shapeCenterX", false, true, SIGNED_LENGTH;
    ShapeCenterY, "shapeCenterY", false, true, SIGNED_LENGTH;
    ShapeRadius, "shapeRadius", false, true,
        SimpleValue::Length { negative: false, percent: true, keywords: &[] };
    ShapeRadiusX, "shapeRadiusX", false, true,
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    ShapeRadiusY, "shapeRadiusY", false, true,
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    TransformReferenceBox, "transformReferenceBox", false, true, SimpleValue::Keywords(&[
        "contentBox", "borderBox", "fillBox", "strokeBox", "viewBox",
    ]);
    PathTrimStart, "pathTrimStart", false, false, UNIT_INTERVAL;
    PathTrimEnd, "pathTrimEnd", false, false, UNIT_INTERVAL;
    PathTrimOffset, "pathTrimOffset", false, false, SimpleValue::Number {
        min: f64::MIN, max: f64::MAX, integer: false, keywords: &[],
    };
}

const SIGNED_LENGTH: SimpleValue = SimpleValue::Length {
    negative: true,
    percent: true,
    keywords: &[],
};

const UNIT_INTERVAL: SimpleValue = SimpleValue::Number {
    min: 0.0,
    max: 1.0,
    integer: false,
    keywords: &[],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_match_their_serialized_names_and_lookup() {
        for row in SIMPLE_STYLES {
            assert_eq!(
                serde_json::to_value(row.property).unwrap(),
                serde_json::Value::String(row.name.into())
            );
            assert_eq!(row.property.simple().unwrap().name, row.name);
        }
        assert!(SIMPLE_STYLES.is_sorted_by_key(|row| row.property));
        assert!(StyleProperty::Display.simple().is_none());
    }

    #[test]
    fn values_stay_inside_their_declared_space() {
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.into(),
        };
        let accepts = |property: StyleProperty, value: &StyleValue| {
            super::super::accepts_style_value(property, value)
        };
        assert!(accepts(StyleProperty::FillRule, &keyword("evenodd")));
        assert!(accepts(StyleProperty::FillRule, &keyword("inherit")));
        assert!(!accepts(StyleProperty::FillRule, &keyword("odd")));
        assert!(!accepts(
            StyleProperty::GradientStopOpacity,
            &StyleValue::Number { value: 1.5 }
        ));
        assert!(accepts(
            StyleProperty::TextFillColor,
            &StyleValue::Color {
                value: "#11223300".into(),
                css: None
            }
        ));
        let length = SimpleStyle {
            property: StyleProperty::Width,
            name: "width",
            inherited: false,
            affects_geometry: true,
            value: SimpleValue::Length {
                negative: false,
                percent: false,
                keywords: &["none"],
            },
        };
        let px = |value, unit| StyleValue::Length { value, unit };
        assert!(length.accepts(&px(2.0, LengthUnit::Px)));
        assert!(!length.accepts(&px(-2.0, LengthUnit::Px)));
        assert!(!length.accepts(&px(2.0, LengthUnit::Percent)));
        assert!(length.accepts(&keyword("none")));
    }
}
