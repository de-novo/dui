//! Font faces and the evidence for the screens they apply to.

use super::source::{Location, Origin};
use serde::{Deserialize, Serialize};

/// Whether the sheet owning a font face was proven applicable to the screen medium.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontFaceScreenApplicability {
    Applies,
    DoesNotApply,
    Unknown,
}

/// Execution-derived screen applicability evidence for one font face. Extraction keeps the
/// font-face fact even when this evidence is absent or unknown; consumers must not install
/// or measure the face unless the status is `applies`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFaceScreenEvidence {
    pub status: FontFaceScreenApplicability,
    /// Settled owner media when execution recorded one, or the static owner media otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    /// Whether the owning HTML style/link element carries an event-handler content attribute.
    /// Static extraction records this machine-readable fact so expansion does not infer it from
    /// a human-facing reason string. Execution-derived evidence may omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_has_event_handler: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StaticFontMediaState {
    Yes,
    No,
    Environment,
}

impl StaticFontMediaState {
    pub(super) fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::Environment, _) | (_, Self::Environment) => Self::Environment,
            _ => Self::No,
        }
    }

    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Environment => Self::Environment,
        }
    }
}

fn media_list_parts(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    for (index, byte) in input.bytes().enumerate() {
        match byte {
            b'\\' if quote.is_some() => {}
            b'"' | b'\'' => {
                if quote == Some(byte) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(byte);
                }
            }
            b'(' if quote.is_none() => depth += 1,
            b')' if quote.is_none() => depth = depth.saturating_sub(1),
            b',' if quote.is_none() && depth == 0 => {
                out.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

fn static_font_media_query_state(query: &str) -> StaticFontMediaState {
    let mut query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return StaticFontMediaState::Environment;
    }
    let mut negate = false;
    if let Some(rest) = query.strip_prefix("not ") {
        negate = true;
        query = rest.trim().to_owned();
    }
    if let Some(rest) = query.strip_prefix("only ") {
        query = rest.trim().to_owned();
    }
    let (medium, features) = if query.starts_with('(') {
        ("all", query.as_str())
    } else {
        match query.split_once(char::is_whitespace) {
            Some((medium, rest)) => (medium, rest.trim()),
            None => (query.as_str(), ""),
        }
    };
    let state = if features.is_empty() {
        if medium == "screen" || medium == "all" {
            StaticFontMediaState::Yes
        } else {
            // Print, speech, and media types outside the screen medium do not apply to it.
            StaticFontMediaState::No
        }
    } else {
        StaticFontMediaState::Environment
    };
    if negate { state.not() } else { state }
}

fn static_font_media_state(media: Option<&str>) -> StaticFontMediaState {
    let Some(media) = media else {
        return StaticFontMediaState::Yes;
    };
    if media.trim().is_empty() {
        return StaticFontMediaState::Yes;
    }
    let mut state = StaticFontMediaState::No;
    for part in media_list_parts(media) {
        state = state.or(static_font_media_query_state(part));
        if state == StaticFontMediaState::Yes {
            break;
        }
    }
    state
}

/// Screen applicability provable from the static owner of a stylesheet, before any execution.
/// Event-handler content attributes can rewrite owner state only at runtime, so they make the
/// answer unknown. A feature-bearing media query is also unknown here; expansion may refine it
/// against the target viewport, while a handler-gated sheet must remain unknown statically.
pub fn static_font_sheet_screen_evidence(
    media: Option<&str>,
    owner_has_event_handler: bool,
) -> FontFaceScreenEvidence {
    let media = media.map(str::to_owned);
    if owner_has_event_handler {
        return FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::Unknown,
            media,
            owner_has_event_handler: Some(true),
            reason: Some(
                "the stylesheet owner has an event handler whose effect requires execution"
                    .to_owned(),
            ),
        };
    }
    match static_font_media_state(media.as_deref()) {
        StaticFontMediaState::Yes => FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::Applies,
            media,
            owner_has_event_handler: Some(false),
            reason: None,
        },
        StaticFontMediaState::No => FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::DoesNotApply,
            media,
            owner_has_event_handler: Some(false),
            reason: Some("the stylesheet media does not apply to the screen medium".to_owned()),
        },
        StaticFontMediaState::Environment => FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::Unknown,
            media,
            owner_has_event_handler: Some(false),
            reason: Some(
                "the stylesheet media query requires the target viewport or unsupported media features"
                    .to_owned(),
            ),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFace {
    pub id: String,
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unicode_range: Option<String>,
    /// The face's place among the document's faces in cascade order. Faces are listed by
    /// `id`; font matching prefers a later face (CSS Fonts 4 §5.2), so it needs this order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// The face's metrics and settings descriptors (CSS Fonts 4 §4.7–§4.11), as source text.
    #[serde(default, skip_serializing_if = "FontFaceSettings::is_empty")]
    pub settings: FontFaceSettings,
    /// Project-relative stylesheet path or remote stylesheet URL containing this face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet: Option<String>,
    /// Lowercase hex SHA-256 of the stylesheet bytes used for a remote face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet_sha256: Option<String>,
    /// Screen applicability established by executing the owning sheet's load outcome.
    /// Absence means no such proof exists; it is not permission to use the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_evidence: Option<FontFaceScreenEvidence>,
    pub sources: Vec<FontSource>,
    pub origin: Origin,
    pub location: Location,
}

/// The `@font-face` descriptors that change how a loaded face measures and draws. Each is the
/// declared source text; absence means the descriptor's initial value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFaceSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_adjust: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascent_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descent_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_gap_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_settings: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variation_settings: Option<String>,
}

impl FontFaceSettings {
    /// The settings of one `@font-face` block, read by descriptor name.
    pub fn from_descriptors(get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            size_adjust: get("size-adjust"),
            ascent_override: get("ascent-override"),
            descent_override: get("descent-override"),
            line_gap_override: get("line-gap-override"),
            feature_settings: get("font-feature-settings"),
            variation_settings: get("font-variation-settings"),
        }
    }

    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FontSource {
    /// A `local()` entry: a font installed on the viewing machine, named by its full or
    /// PostScript name. The archive holds no bytes for it.
    Local { name: String },
    /// A font file inside the measured project, copied into the archive under `asset`.
    Asset {
        /// Project-relative path with `/` separators.
        path: String,
        /// Content-addressed archive file `asset-<sha256>.<extension>`.
        asset: String,
        /// Lowercase hex SHA-256 of the font bytes.
        sha256: String,
        /// Font byte length. Extraction and archive writes bound this value.
        bytes: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        /// The `tech()` keywords of the entry, in source order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tech: Vec<String>,
        /// License fact read from the font bytes when present; omission means unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        license: Option<String>,
    },
    /// A font file inside the measured project whose bytes this archive does not ship, for
    /// example because the font's licence is not the project's. It keeps where the page takes
    /// the font from; a renderer names it as missing and never asks for the file.
    Unavailable {
        /// Project-relative path with `/` separators.
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        /// The `tech()` keywords of the entry, in source order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tech: Vec<String>,
        /// License fact read from the font bytes when present; omission means unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        license: Option<String>,
    },
    /// A remote font URL declared by the source. When the bounded build-stage intake could
    /// materialize public bytes, the content-addressed archive fields are present; otherwise
    /// this remains evidence only and archive rendering must not fetch it.
    External {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        /// The `tech()` keywords of the entry, in source order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tech: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asset: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sha256: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bytes: Option<u64>,
        /// Final public HTTPS URL after redirects when bytes were materialized.
        #[serde(
            rename = "retrievedUrl",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        retrieved_url: Option<String>,
        /// License fact read from the font bytes when present; omission means unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        license: Option<String>,
    },
}

impl FontSource {
    /// Record the `tech()` keywords of the `src` entry this source came from.
    pub fn set_tech(&mut self, keywords: Vec<String>) {
        match self {
            Self::Local { .. } => {}
            Self::Asset { tech, .. }
            | Self::Unavailable { tech, .. }
            | Self::External { tech, .. } => *tech = keywords,
        }
    }
}
