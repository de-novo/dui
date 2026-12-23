//! `object-position`.

use crate::css_text::css_wide_keyword;
use dui_core::source_model::StyleValue as V;

pub(super) fn object_position_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    crate::position::parse_position(raw).map_or_else(
        || V::Unresolved {
            text: raw.into(),
            reason: "Unsupported object-position value".into(),
            refinement: None,
        },
        |position| V::Position {
            x: position.x,
            y: position.y,
        },
    )
}
