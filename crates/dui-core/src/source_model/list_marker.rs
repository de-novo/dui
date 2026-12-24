//! List item markers.

use super::source::Location;
use super::value::StyleValue;
use serde::{Deserialize, Serialize};

/// Where a list item's marker box participates in inline layout (CSS Lists 3 §3.5).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ListMarkerPosition {
    Inside,
    Outside,
    Unresolved { reason: String },
}

/// The contents of a list item's marker box (CSS Lists 3 §3.2). The text is the
/// counter-style representation including its prefix and suffix. An image reuses the
/// model's image style value, including whatever intrinsic-resource evidence expansion
/// proved; missing dimensions are absent, never zeroes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ListMarkerContent {
    None,
    Text {
        text: String,
        /// Predefined Counter Styles 3 style that generated this text. Absent for
        /// literal `content` strings, even when their text happens to be the same.
        /// Symbolic counter identity is layout evidence because the UA may render those
        /// styles with a UA-chosen image or font rather than the element's font.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter_style: Option<String>,
    },
    Image {
        image: Box<StyleValue>,
        /// The image is the `::marker` box's `content` rather than `list-style-image`.
        /// A content image is laid out like marker text; a `list-style-image` marker
        /// keeps the user agent's gap before the list item's content. Absent means false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        from_content: bool,
    },
    Unresolved {
        reason: String,
    },
}

/// The text style of a list marker. Values are the marker pseudo-element's computed
/// values after the user-agent `::marker` rules and applicable author `::marker` rules;
/// they are not raw declarations for a renderer to cascade again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ListMarkerFont {
    Resolved(Box<ListMarkerFontResolved>),
    Unresolved { reason: String },
}

/// The resolved computed font values of a list marker pseudo-element. Boxing the
/// values in `ListMarkerFont::Resolved` keeps the marker enum compact while the wire
/// representation remains the same flat object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListMarkerFontResolved {
    pub family: StyleValue,
    pub size: StyleValue,
    pub weight: StyleValue,
    pub style: StyleValue,
    pub letter_spacing: StyleValue,
    pub line_height: StyleValue,
    pub white_space: StyleValue,
    pub text_transform: StyleValue,
    pub variant_numeric: StyleValue,
}

/// A list item's generated marker box. This is element-level generated content, never
/// a DOM child: inserting it into `children` would change sibling paths, `:empty`, and
/// the source text inventory. All three facets are explicit so a renderer never falls
/// back to raw list-style CSS. Old models simply lack this optional field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListMarker {
    pub position: ListMarkerPosition,
    pub content: ListMarkerContent,
    pub font: ListMarkerFont,
    /// The marker text color when expansion proved it; absent means the marker uses the
    /// originating element's color. An unresolved color never becomes a guessed paint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<StyleValue>,
    pub location: Location,
}
