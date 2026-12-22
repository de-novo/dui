//! Media attributes and queries decided from the stylesheet link alone, for font evidence.

use crate::media_query::{MediaQueryMatch, media_query_match};
use crate::options::Viewport;
use dui_core::source_model as sm;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StaticMediaState {
    No,
    Unknown,
    Yes,
}

impl StaticMediaState {
    pub(crate) fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Unknown,
        }
    }
    pub(crate) fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
        }
    }
}

fn static_media_list_parts(input: &str) -> Vec<&str> {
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

/// Evaluate stylesheet-owner media against the target screen. Unsupported query logic stays
/// unknown; absence of a viewport likewise cannot prove a feature-bearing query.
fn static_media_screen_state(media: Option<&str>, viewport: Option<Viewport>) -> StaticMediaState {
    let Some(media) = media else {
        return StaticMediaState::Yes;
    };
    if media.trim().is_empty() {
        return StaticMediaState::Yes;
    }
    let mut state = StaticMediaState::No;
    for part in static_media_list_parts(media) {
        let mut query = part.trim().to_ascii_lowercase();
        if query.is_empty() {
            state = state.or(StaticMediaState::Unknown);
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
            StaticMediaState::No
        } else {
            let features = features
                .strip_prefix("and")
                .map(str::trim)
                .unwrap_or(features);
            if features.is_empty() {
                StaticMediaState::Yes
            } else {
                match viewport {
                    Some(viewport) => match media_query_match(
                        &dui_css::cascade::media_condition(features),
                        Some(viewport),
                        None,
                    ) {
                        MediaQueryMatch::DoesNotMatch => StaticMediaState::No,
                        MediaQueryMatch::Unknown => StaticMediaState::Unknown,
                        MediaQueryMatch::Matches => StaticMediaState::Yes,
                    },
                    None => StaticMediaState::Unknown,
                }
            }
        };
        if negate {
            item = item.not();
        }
        state = state.or(item);
        if state == StaticMediaState::Yes {
            break;
        }
    }
    state
}

/// Refine media-query-only static evidence against the expansion viewport. Handler-gated owners
/// stay unknown until execution; execution-derived evidence (which omits the owner-handler fact)
/// is already settled and is not rewritten here.
pub(crate) fn refine_static_font_screen_evidence(
    document: &mut sm::DocumentStyle,
    viewport: Option<Viewport>,
) {
    for face in &mut document.font_faces {
        let Some(evidence) = face.screen_evidence.as_mut() else {
            continue;
        };
        if evidence.status != sm::FontFaceScreenApplicability::Unknown
            || evidence.owner_has_event_handler != Some(false)
        {
            continue;
        }
        match static_media_screen_state(evidence.media.as_deref(), viewport) {
            StaticMediaState::Yes => {
                evidence.status = sm::FontFaceScreenApplicability::Applies;
                evidence.reason = None;
            }
            StaticMediaState::No => {
                evidence.status = sm::FontFaceScreenApplicability::DoesNotApply;
                evidence.reason =
                    Some("the stylesheet media does not apply to the target screen".to_owned());
            }
            StaticMediaState::Unknown => {}
        }
    }
}
