//! The value a property has when nothing animates it.

use crate::source_model::{
    Length, LengthUnit, SimpleInitial, StyleDeclaration, StyleProperty as P, StyleValue as V,
};

/// The declared, inherited or initial value of `property` on a node. `styles` holds the
/// declarations of the node itself last, after those of its ancestors.
pub fn value(property: P, styles: &[&[StyleDeclaration]]) -> Option<V> {
    let (own, ancestors) = styles.split_last()?;
    if let Some(value) = declared(own, property) {
        return Some(value);
    }
    if inherits(property)
        && let Some(value) = (ancestors.iter().rev()).find_map(|style| declared(style, property))
    {
        return Some(value);
    }
    if follows_text_color(property) {
        return value_of_text(styles);
    }
    initial(property)
}

fn value_of_text(styles: &[&[StyleDeclaration]]) -> Option<V> {
    (styles.iter().rev()).find_map(|style| declared(style, P::Color))
}

/// The last declaration that always applies; a longhand may be written by its shorthand.
fn declared(style: &[StyleDeclaration], property: P) -> Option<V> {
    let last = |property| {
        (style.iter().rev())
            .find(|entry| entry.property == property && entry.when.is_none())
            .map(|entry| entry.value.clone())
            .filter(|value| !matches!(value, V::Keyword { value } if value == "inherit"))
    };
    last(property)
        .or_else(|| declared(style, horizontal_radius(property)?))
        .or_else(|| last(shorthand(property)?))
}

/// The horizontal radius that a corner without a vertical one has in both directions.
fn horizontal_radius(property: P) -> Option<P> {
    Some(match property {
        P::BorderTopLeftRadiusY => P::BorderTopLeftRadius,
        P::BorderTopRightRadiusY => P::BorderTopRightRadius,
        P::BorderBottomRightRadiusY => P::BorderBottomRightRadius,
        P::BorderBottomLeftRadiusY => P::BorderBottomLeftRadius,
        _ => return None,
    })
}

/// The property that writes several others at once.
fn shorthand(property: P) -> Option<P> {
    Some(match property {
        P::BorderTopLeftRadius
        | P::BorderTopRightRadius
        | P::BorderBottomRightRadius
        | P::BorderBottomLeftRadius
        | P::BorderTopLeftRadiusY
        | P::BorderTopRightRadiusY
        | P::BorderBottomRightRadiusY
        | P::BorderBottomLeftRadiusY => P::BorderRadius,
        P::BorderTopWidth | P::BorderRightWidth | P::BorderBottomWidth | P::BorderLeftWidth => {
            P::BorderWidth
        }
        P::BorderTopColor | P::BorderRightColor | P::BorderBottomColor | P::BorderLeftColor => {
            P::BorderColor
        }
        P::BorderTopStyle | P::BorderRightStyle | P::BorderBottomStyle | P::BorderLeftStyle => {
            P::BorderStyle
        }
        P::RowGap | P::ColumnGap => P::Gap,
        _ => return None,
    })
}

/// Whether writing `written` also writes `property`.
pub fn is_part_of(property: P, written: P) -> bool {
    property == written || shorthand(property) == Some(written)
}

/// The property that says the same as an older one and wins where both are present.
pub fn successor(property: P) -> Option<P> {
    Some(match property {
        P::ShadowX | P::ShadowY | P::ShadowBlur | P::ShadowSpread | P::ShadowColor => P::BoxShadow,
        P::TileWidth | P::TileHeight => P::FillLayers,
        _ => return None,
    })
}

/// Colors that are the text color until they are set.
fn follows_text_color(property: P) -> bool {
    matches!(
        property,
        P::BorderColor
            | P::BorderTopColor
            | P::BorderRightColor
            | P::BorderBottomColor
            | P::BorderLeftColor
            | P::OutlineColor
            | P::TextDecorationColor
    )
}

fn inherits(property: P) -> bool {
    if let Some(row) = property.simple() {
        return row.inherited;
    }
    matches!(
        property,
        P::Color
            | P::FontFamily
            | P::FontSize
            | P::FontStyle
            | P::FontWeight
            | P::LetterSpacing
            | P::WordSpacing
            | P::TextShadow
            | P::LineHeight
            | P::TextAlign
            | P::Visibility
            | P::TabSize
            | P::TextIndent
            | P::BorderSpacing
            | P::TextUnderlineOffset
            | P::FillPaint
            | P::FillOpacity
            | P::StrokePaint
            | P::StrokeWidth
            | P::StrokeMiterlimit
            | P::StrokeDashArray
            | P::StrokeDashOffset
            | P::StrokeOpacity
            | P::ScrollbarColor
    )
}

fn px(value: f64) -> V {
    let unit = LengthUnit::Px;
    V::Length { value, unit }
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.into(),
    }
}

fn initial(property: P) -> Option<V> {
    let Some(row) = property.simple() else {
        return empty_list(property).or_else(|| initial_value(property));
    };
    Some(match row.initial {
        SimpleInitial::Keyword(value) => keyword(value),
        SimpleInitial::Color(value) => V::Color {
            value: value.into(),
            css: None,
        },
        SimpleInitial::Number(value) => V::Number { value },
        SimpleInitial::Px(value) => px(value),
        SimpleInitial::Percent(value) => V::Length {
            value,
            unit: LengthUnit::Percent,
        },
    })
}

/// The properties that hold a list, which starts empty.
fn empty_list(property: P) -> Option<V> {
    Some(match property {
        P::Transform => V::Transforms {
            operations: Vec::new(),
        },
        P::Filter => V::Filters {
            operations: Vec::new(),
        },
        P::FillLayers | P::MaskLayers => V::FillLayers { layers: Vec::new() },
        P::TextShadow => V::TextShadows { layers: Vec::new() },
        P::FontFeatures => V::FontFeatures {
            settings: Vec::new(),
        },
        _ => return None,
    })
}

/// The other properties without a row of the registry.
fn initial_value(property: P) -> Option<V> {
    Some(match property {
        P::Background => V::Color {
            value: "#00000000".into(),
            css: None,
        },
        P::Opacity | P::FillOpacity | P::StrokeOpacity | P::Shrink | P::Zoom => {
            V::Number { value: 1.0 }
        }
        P::Grow | P::Order => V::Number { value: 0.0 },
        P::FontWeight => V::Number { value: 400.0 },
        P::StrokeMiterlimit => V::Number { value: 4.0 },
        P::StrokeWidth => px(1.0),
        P::BoxShadow
        | P::MaxWidth
        | P::MaxHeight
        | P::StrokeDashArray
        | P::OffsetPath
        | P::Float
        | P::Clear
        | P::ClipShape
        | P::BorderImage
        | P::BorderStyle
        | P::BorderTopStyle
        | P::BorderRightStyle
        | P::BorderBottomStyle
        | P::BorderLeftStyle
        | P::OutlineStyle
        | P::TextDecorationLine => keyword("none"),
        // `medium`. Nothing shows of it while the style is `none`.
        P::BorderWidth
        | P::BorderTopWidth
        | P::BorderRightWidth
        | P::BorderBottomWidth
        | P::BorderLeftWidth
        | P::OutlineWidth => px(3.0),
        P::Width
        | P::Height
        | P::MinWidth
        | P::MinHeight
        | P::Top
        | P::Right
        | P::Bottom
        | P::Left
        | P::ZIndex
        | P::FlexBasis
        | P::AspectRatio
        | P::TextUnderlineOffset => keyword("auto"),
        P::LineHeight => keyword("normal"),
        P::Visibility | P::OverflowX | P::OverflowY => keyword("visible"),
        P::Position => keyword("static"),
        P::TransformOriginX | P::TransformOriginY => V::Length {
            value: 50.0,
            unit: LengthUnit::Percent,
        },
        P::PaddingTop
        | P::PaddingBottom
        | P::PaddingStart
        | P::PaddingEnd
        | P::MarginTop
        | P::MarginBottom
        | P::MarginStart
        | P::MarginEnd
        | P::Gap
        | P::RowGap
        | P::ColumnGap
        | P::BorderRadius
        | P::BorderTopLeftRadius
        | P::BorderTopRightRadius
        | P::BorderBottomRightRadius
        | P::BorderBottomLeftRadius
        | P::BackdropBlur
        | P::LetterSpacing
        | P::WordSpacing
        | P::TextIndent
        | P::OutlineOffset
        | P::StrokeDashOffset => px(0.0),
        _ => return None,
    })
}

/// A list of transform operations that changes nothing, in the form the model accepts.
pub fn no_transform() -> crate::source_model::TransformOperation {
    let zero = Length {
        value: 0.0,
        unit: LengthUnit::Px,
    };
    crate::source_model::TransformOperation::Translate(crate::source_model::TranslateOperation {
        translate: crate::source_model::TranslateAxes {
            x: zero.clone(),
            y: zero,
            z: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::{SIMPLE_STYLES, accepts_style_value};

    #[test]
    fn every_initial_value_is_one_the_property_takes() {
        let own = [
            P::Transform,
            P::FillLayers,
            P::Opacity,
            P::Width,
            P::BorderTopWidth,
            P::Gap,
        ];
        for property in (SIMPLE_STYLES.iter()).map(|row| row.property).chain(own) {
            let value = initial(property).expect("an initial value");
            assert!(
                accepts_style_value(property, &value),
                "{property:?}: {value:?}"
            );
        }
    }
}
