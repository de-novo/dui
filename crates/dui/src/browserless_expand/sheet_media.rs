//! Owns whether the media list of a font-bearing stylesheet applies to the executed screen.

use dui_core::source_model::{self as sm};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FontMediaState {
    No,
    Unknown,
    Yes,
}

impl FontMediaState {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Unknown,
        }
    }
    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
        }
    }
}

fn media_list_parts(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    for (index, byte) in input.bytes().enumerate() {
        if let Some(mark) = quote {
            if byte == mark {
                quote = None;
            }
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

/// Evaluate the settled `media` attribute for the screen medium. This is deliberately
/// tri-state: unsupported query logic stays unknown instead of guessing either branch.
fn media_screen_state(
    media: Option<&str>,
    viewport_width: f64,
    viewport_height: Option<f64>,
    preference: Option<sm::ColorScheme>,
) -> FontMediaState {
    let Some(media) = media else {
        return FontMediaState::Yes;
    };
    if media.trim().is_empty() {
        return FontMediaState::Yes;
    }
    let mut state = FontMediaState::No;
    for part in media_list_parts(media) {
        let mut query = part.trim().to_ascii_lowercase();
        if query.is_empty() {
            state = state.or(FontMediaState::Unknown);
            continue;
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
        let mut item = if medium == "print"
            || (medium != "screen" && medium != "all" && !medium.starts_with('('))
        {
            // A sheet for another medium never applies to the screen medium.
            FontMediaState::No
        } else {
            let features = features
                .strip_prefix("and")
                .map(str::trim)
                .unwrap_or(features);
            if features.is_empty() {
                FontMediaState::Yes
            } else {
                let viewport = dui_expand::Viewport {
                    width: viewport_width,
                    height: viewport_height,
                    initial_font_size: 16.0,
                    color_scheme: None,
                    media: dui_expand::MediaEnvironment {
                        screen_size: viewport_height.map(|h| (viewport_width as u32, h as u32)),
                        prefers_color_scheme: preference,
                        ..Default::default()
                    },
                };
                match dui_expand::media_query_match(
                    &dui_css::cascade::media_condition(features),
                    Some(viewport),
                    None,
                ) {
                    dui_expand::MediaQueryMatch::DoesNotMatch => FontMediaState::No,
                    dui_expand::MediaQueryMatch::Unknown => FontMediaState::Unknown,
                    dui_expand::MediaQueryMatch::Matches => FontMediaState::Yes,
                }
            }
        };
        if negate {
            item = item.not();
        }
        state = state.or(item);
        if state == FontMediaState::Yes {
            break;
        }
    }
    state
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FontSheetApplicability {
    Applies,
    DoesNotApply,
    Unknown,
}

pub(super) fn preferred_color_scheme(execution: &Value) -> Option<sm::ColorScheme> {
    match execution["preferredColorScheme"].as_str() {
        Some("dark") => Some(sm::ColorScheme::Dark),
        Some("light") => Some(sm::ColorScheme::Light),
        _ => None,
    }
}

pub(super) fn font_sheet_applicability(
    sheet: &Value,
    viewport_width: f64,
    viewport_height: Option<f64>,
    preference: Option<sm::ColorScheme>,
) -> FontSheetApplicability {
    if sheet.get("disabled").and_then(Value::as_bool) == Some(true)
        || sheet.get("status").and_then(Value::as_str) == Some("failed")
    {
        return FontSheetApplicability::DoesNotApply;
    }
    if sheet.get("status").and_then(Value::as_str) != Some("readable") {
        return FontSheetApplicability::Unknown;
    }
    match media_screen_state(
        sheet.get("media").and_then(Value::as_str),
        viewport_width,
        viewport_height,
        preference,
    ) {
        FontMediaState::Yes => FontSheetApplicability::Applies,
        FontMediaState::No => FontSheetApplicability::DoesNotApply,
        FontMediaState::Unknown => FontSheetApplicability::Unknown,
    }
}
