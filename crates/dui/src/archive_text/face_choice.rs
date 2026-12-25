//! Picks the archived face that draws a character of a run, by the rule of the viewer.

use dui_core::source_model as sm;
use dui_layout::font_matching::{FaceRanges, Wanted, matched};

/// One declared face of a family with its parsed selection ranges.
pub(super) struct Candidate<'a> {
    pub(super) index: usize,
    pub(super) face: &'a sm::FontFace,
    /// `None` when a browser would not take the rule.
    ranges: Option<FaceRanges>,
}

pub(super) type Reason = &'static str;

#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub(super) index: usize,
    /// The weight the text has in the face.
    pub(super) weight: u16,
    pub(super) secondary: bool,
}

impl<'a> Candidate<'a> {
    pub(super) fn new(index: usize, face: &'a sm::FontFace) -> Self {
        Self {
            index,
            face,
            ranges: FaceRanges::parse(
                face.weight.as_deref(),
                face.stretch.as_deref(),
                face.style.as_deref(),
                face.unicode_range.as_deref(),
            )
            .ok(),
        }
    }

    /// Where its rule stands among the rules of the page.
    pub(super) fn position(&self) -> u64 {
        (self.face.order).map_or(self.index as u64, u64::from)
    }

    fn applies(&self) -> bool {
        (self.face.screen_evidence.as_ref())
            .is_some_and(|e| e.status == sm::FontFaceScreenApplicability::Applies)
    }

    /// The weight a text that wants `wanted` gets from the face: a rule without `font-weight`
    /// leaves it to the font.
    pub(super) fn weight(&self, wanted: u16) -> u16 {
        let declared = (self.face.weight.as_deref()).filter(|w| !w.eq_ignore_ascii_case("auto"));
        match (declared, &self.ranges) {
            (Some(_), Some(ranges)) => {
                f64::from(wanted).clamp(ranges.weight.0, ranges.weight.1) as u16
            }
            (None, _) | (_, None) => wanted,
        }
    }
}

/// The candidates that may draw `ch`, the one to ask first at the start. None means that this
/// family leaves the character to a later one.
pub(super) fn matching_faces<'c, 'a>(
    candidates: &'c [Candidate<'a>],
    wanted: Wanted,
    ch: char,
) -> Result<Vec<&'c Candidate<'a>>, Reason> {
    let usable: Vec<(&Candidate, &FaceRanges)> = candidates
        .iter()
        .filter_map(|candidate| Some((candidate, candidate.ranges.as_ref()?)))
        .collect();
    let ranges: Vec<&FaceRanges> = usable.iter().map(|(_, ranges)| *ranges).collect();
    let matched: Vec<_> = matched(&ranges, wanted)
        .into_iter()
        .rev()
        .map(|at| usable[at])
        .collect();
    if usable.is_empty() {
        return Err("invalid-font-face");
    }
    // Whether a face takes part at all decides which of them match.
    if usable.iter().any(|(candidate, _)| !candidate.applies()) {
        return Err("unverified-face");
    }
    Ok(matched
        .into_iter()
        .filter(|(_, ranges)| ranges.covers(ch))
        .map(|(candidate, _)| candidate)
        .collect())
}

/// Generic families name whatever the system provides, never an archived face.
pub(super) fn is_generic_family(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "sans-serif"
            | "serif"
            | "monospace"
            | "system-ui"
            | "cursive"
            | "fantasy"
            | "math"
            | "emoji"
            | "fangsong"
            | "ui-sans-serif"
            | "ui-serif"
            | "ui-monospace"
            | "ui-rounded"
    )
}

pub(super) fn unquoted_family(name: &str) -> &str {
    if name.starts_with(['"', '\'']) {
        &name[1..name.len() - 1]
    } else {
        name
    }
}
