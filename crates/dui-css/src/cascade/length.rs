//! Lengths taken out of parsed values.

use dui_core::source_model as m;

pub(super) trait IntoLength {
    fn into_length(self) -> Option<m::Length>;
}

impl IntoLength for Option<m::StyleValue> {
    fn into_length(self) -> Option<m::Length> {
        match self? {
            m::StyleValue::Length { value, unit } => Some(m::Length { value, unit }),
            m::StyleValue::Clamp { .. }
            | m::StyleValue::LengthExpression { .. }
            | m::StyleValue::Color { .. }
            | m::StyleValue::Number { .. }
            | m::StyleValue::Keyword { .. }
            | m::StyleValue::Tracks { .. }
            | m::StyleValue::GridAreas { .. }
            | m::StyleValue::GridLine { .. }
            | m::StyleValue::Transforms { .. }
            | m::StyleValue::FillLayers { .. }
            | m::StyleValue::Filters { .. }
            | m::StyleValue::Image { .. }
            | m::StyleValue::ClipShape { .. }
            | m::StyleValue::ScrollbarColor { .. }
            | m::StyleValue::FontFeatures { .. }
            | m::StyleValue::FontVariationAxes { .. }
            | m::StyleValue::DashPattern { .. }
            | m::StyleValue::NineSlice { .. }
            | m::StyleValue::ImageSlice { .. }
            | m::StyleValue::Reflection { .. }
            | m::StyleValue::TextShadows { .. }
            | m::StyleValue::BorderSpacing { .. }
            | m::StyleValue::Position { .. }
            | m::StyleValue::Token { .. }
            | m::StyleValue::Unresolved { .. } => None,
        }
    }
}
