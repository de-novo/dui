//! Font sizes that come from the user agent's default size: the size keywords, and the
//! smaller default of the fixed-pitch family. Expansion and layout both compute font sizes,
//! so both read these rules.

/// The absolute-size keywords in table order (CSS Fonts 4 §2.5).
pub const KEYWORDS: [&str; 8] = [
    "xx-small",
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
];
/// Row of `medium` in [`KEYWORDS`].
pub const MEDIUM: usize = 3;

/// The reference engine's sizes for a 16px default font, measured in Chrome 159 with
/// `getComputedStyle`. The proportional and fixed-pitch defaults have their own rows.
pub const PROPORTIONAL_SIZES: [f64; 8] = [9.0, 10.0, 13.0, 16.0, 18.0, 24.0, 32.0, 48.0];
/// The same keywords when the only family is the generic `monospace`, whose default size
/// is 13px (HTML §15.3.4 leaves the fixed-pitch default to the user agent).
pub const MONOSPACE_SIZES: [f64; 8] = [9.0, 10.0, 12.0, 13.0, 16.0, 20.0, 26.0, 39.0];
/// `larger` and `smaller` multiply or divide the parent's size by this factor.
pub const RELATIVE_FACTOR: f64 = 1.2;

/// The row of an absolute-size keyword, in any letter case.
pub fn keyword_row(keyword: &str) -> Option<usize> {
    KEYWORDS
        .iter()
        .position(|known| known.eq_ignore_ascii_case(keyword))
}

/// The size of a keyword's row under a 16px default font.
pub fn keyword_size(row: usize, monospace: bool) -> Option<f64> {
    let table = if monospace {
        &MONOSPACE_SIZES
    } else {
        &PROPORTIONAL_SIZES
    };
    table.get(row).copied()
}

/// Whether a family list is exactly the generic `monospace`. Only then does the reference
/// engine use its fixed-pitch default size; `monospace, monospace` and named fixed-pitch
/// families keep the proportional default (measured in Chrome 159).
pub fn only_monospace(families: &str) -> bool {
    families.trim().eq_ignore_ascii_case("monospace")
}

/// Rescale a size that derives from the default font size when the family changes
/// between fixed-pitch and proportional. Chrome keeps sizes from absolute lengths and
/// re-reads keyword sizes from the other table.
pub fn rescale(px: f64, parent_monospace: bool, monospace: bool) -> f64 {
    let fixed = MONOSPACE_SIZES[MEDIUM];
    let proportional = PROPORTIONAL_SIZES[MEDIUM];
    match (parent_monospace, monospace) {
        (false, true) => px * fixed / proportional,
        (true, false) => px * proportional / fixed,
        (true, true) | (false, false) => px,
    }
}
