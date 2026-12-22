//! Picks the one archived face that is proven to draw a character of a run.

use dui_core::source_model as sm;

fn unicode_range(raw: &str) -> Option<(u32, u32)> {
    let value = raw
        .trim()
        .strip_prefix("U+")
        .or_else(|| raw.trim().strip_prefix("u+"))?;
    let hex = |v: &str| {
        if !(1..=6).contains(&v.len()) || !v.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(v, 16).ok()
    };
    let (start, end) = if let Some((low, high)) = value.split_once('-') {
        (hex(low)?, hex(high)?)
    } else if value.ends_with('?') {
        if value.trim_end_matches('?').contains('?') {
            return None;
        }
        (
            hex(&value.replace('?', "0"))?,
            hex(&value.replace('?', "f"))?,
        )
    } else {
        let point = hex(value)?;
        (point, point)
    };
    (start <= end && end <= 0x10ffff).then_some((start, end))
}

fn weights(raw: &str) -> Option<(u16, u16)> {
    let mut parts = raw.split_ascii_whitespace();
    let weight = |v: &str| match v {
        "normal" => Some(400),
        "bold" => Some(700),
        _ => v.parse::<u16>().ok().filter(|n| (1..=1000).contains(n)),
    };
    let low = weight(parts.next()?)?;
    let high = match parts.next() {
        Some(v) => weight(v)?,
        None => low,
    };
    (low <= high && parts.next().is_none()).then_some((low, high))
}

/// One declared face of a family with its parsed selection ranges.
pub(super) struct Candidate<'a> {
    pub(super) index: usize,
    pub(super) face: &'a sm::FontFace,
    ranges: Option<Vec<(u32, u32)>>,
    weight: Option<(u16, u16)>,
}

pub(super) type Reason = &'static str;

#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub(super) index: usize,
    pub(super) variable: bool,
    pub(super) secondary: bool,
}

impl<'a> Candidate<'a> {
    pub(super) fn new(index: usize, face: &'a sm::FontFace) -> Self {
        Self {
            index,
            face,
            ranges: face
                .unicode_range
                .as_deref()
                .unwrap_or("U+0-10FFFF")
                .split(',')
                .map(unicode_range)
                .collect(),
            weight: weights(face.weight.as_deref().unwrap_or("normal")),
        }
    }
}

/// The candidate that draws `ch` and whether it covers a range of weights. `None` means the
/// proven faces of this family leave the character to a later family.
pub(super) fn unique_face<'c, 'a>(
    candidates: &'c [Candidate<'a>],
    weight: u16,
    ch: char,
) -> Result<Option<(&'c Candidate<'a>, bool)>, Reason> {
    let mut selected = None;
    let mut matching_style = false;
    let mut proven_style = false;
    for candidate in candidates {
        let face = candidate.face;
        let (low, high) = candidate.weight.ok_or("unsupported-weight")?;
        if !(low..=high).contains(&weight) || face.style.as_deref() == Some("italic") {
            continue;
        }
        matching_style = true;
        let applies = face
            .screen_evidence
            .as_ref()
            .is_some_and(|e| e.status == sm::FontFaceScreenApplicability::Applies);
        let supported = matches!(face.stretch.as_deref(), None | Some("normal" | "100%"))
            && matches!(face.style.as_deref(), None | Some("normal"));
        proven_style |= applies && supported;
        let ranges = candidate.ranges.as_ref().ok_or("invalid-unicode-range")?;
        if !ranges.iter().any(|&(a, b)| (a..=b).contains(&(ch as u32))) {
            continue;
        }
        if selected.is_some() {
            return Err("ambiguous-face");
        }
        if !applies {
            return Err("unverified-face");
        }
        if !supported {
            return Err("unsupported-style");
        }
        selected = Some((candidate, low != high));
    }
    if !matching_style {
        return Err("unsupported-style");
    }
    if selected.is_none() && !proven_style {
        return Err("unverified-face");
    }
    Ok(selected)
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
