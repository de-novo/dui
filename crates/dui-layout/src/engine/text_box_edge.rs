//! CSS Inline 3 §6.3. The block that owns a line supplies both its inherited
//! edge choice and its font, even when another block requests the trim.

use super::{ruby, style_values::keyword, text_rules::BoxTrim};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model::StyleProperty;

#[derive(Clone, Copy, Debug, Default)]
enum Over {
    #[default]
    Text,
    Cap,
    Ex,
    Ideographic,
    Unmeasured,
}

#[derive(Clone, Copy, Debug, Default)]
enum Under {
    #[default]
    Text,
    Alphabetic,
    Ideographic,
    Unmeasured,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TextBoxEdge(Over, Under);

impl TextBoxEdge {
    pub(super) fn of(style: &ComputedStyle) -> Self {
        let pair = match keyword(&style.values, StyleProperty::TextBoxEdge) {
            None | Some("auto") => return Self::default(),
            Some(pair) => pair,
        };
        let (over, under) = pair.split_once(' ').unwrap_or((pair, pair));
        Self(
            match over {
                "text" => Over::Text,
                "cap" => Over::Cap,
                "ex" => Over::Ex,
                "ideographic" => Over::Ideographic,
                _ => Over::Unmeasured,
            },
            match under {
                "text" => Under::Text,
                "alphabetic" => Under::Alphabetic,
                "ideographic" => Under::Ideographic,
                _ => Under::Unmeasured,
            },
        )
    }

    pub(super) fn measure(self, text: &TextStyle, measurer: &mut dyn TextMeasurer) -> BoxTrim {
        let natural = TextStyle {
            line_height: None,
            ..text.clone()
        };
        let metrics = measurer.first_available_font_metrics(&natural);
        let start = match self.0 {
            Over::Text => metrics.map(|(ascent, _)| ascent.round()),
            Over::Cap => measurer.font_metrics(&natural).cap_height,
            Over::Ex => measurer.font_metrics(&natural).x_height,
            Over::Ideographic => Some(natural.font.size - ruby::em_box_descent(&natural, measurer)),
            Over::Unmeasured => None,
        };
        let end = match self.1 {
            Under::Text => metrics.map(|(_, descent)| descent.round()),
            Under::Alphabetic => Some(0.0),
            Under::Ideographic => Some(ruby::em_box_descent(&natural, measurer)),
            Under::Unmeasured => None,
        };
        BoxTrim {
            start,
            end,
            ..BoxTrim::default()
        }
    }
}
