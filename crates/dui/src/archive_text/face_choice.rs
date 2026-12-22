//! Picks the one archived face that is proven to draw a character of a run.

use dui_core::source_model as sm;

pub(super) fn unicode_range(raw: &str) -> Option<(u32, u32)> {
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

pub(super) fn weights(raw: &str) -> Option<(u16, u16)> {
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

pub(super) struct Candidate<'a> {
    pub(super) index: usize,
    pub(super) face: &'a sm::FontFace,
    pub(super) ranges: Option<Vec<(u32, u32)>>,
    pub(super) weight: Option<(u16, u16)>,
}

pub(super) type Reason = &'static str;

#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub(super) index: usize,
    pub(super) variable: bool,
    pub(super) secondary: bool,
}
