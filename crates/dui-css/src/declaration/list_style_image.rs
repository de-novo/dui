//! `list-style-image`.

use crate::css_text::css_wide_keyword;
use dui_core::source_model::StyleValue as V;

pub(super) fn list_style_image_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return V::Keyword {
            value: "none".into(),
        };
    }
    if let Some(paint) = crate::fill::parse_image_paint(trimmed) {
        return V::Image {
            paint,
            intrinsic_width: None,
            intrinsic_height: None,
            intrinsic_ratio: None,
        };
    }
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported list-style-image value".into(),
        refinement: None,
    }
}
