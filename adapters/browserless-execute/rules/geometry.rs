//! Decide which DOM answer a document can prove. A path schedules work,
//! never supplies a coordinate. The host retains elements and their getters.
use super::{protocol::protocol, utf16};
#[path = "geometry/replay.rs"]
pub mod replay;
#[path = "geometry/writes.rs"]
mod writes;

protocol! {
    UNKNOWN = 0, EMPTY = 1, LAYOUT = 2, VISUAL = 3, SIZE = 4, INLINE = 5,
    SAME = 0, ABSENT = 1, PREVIOUS = 2, FIRST = 3, COMPANION = 4,
    SKIP = 0, SAVE = 1, TRUNCATED = 2,
    PROPERTIES = 128, VALUE = 2048, WRITES = 32,
    RECTANGLES = 256, PATH = 512,
    OFFSET = 1, CLIENT = 2, SCROLL = 4, TALL = 8,
    RETRY = 1, READ = 2, CONFIRM = 4,
    DIRECT = 0, NO_TEXT = 1, PROBE_TEXT = 2, CURRENT = 3, CHECK = 4,
    READ_TEXT = 1, CLEAR_STORED = 2, KEEP_OPEN = 4, RECORD_TEXT = 8, HASH_TEXT = 16,
    CHECK_FRESH = 32,
    LOOKUP_SIZE = 1, READ_CLIENT = 2, ROOT_SCROLL = 4, ROOT_CLIENT = 8,
}

pub const NUMBERS: &[&str] = &[
    "clientWidth",
    "clientHeight",
    "clientLeft",
    "clientTop",
    "offsetWidth",
    "offsetHeight",
    "offsetLeft",
    "offsetTop",
    "scrollWidth",
    "scrollHeight",
];
const OUT_OF_FLOW: &[&str] = &["absolute", "fixed"];

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_kind(property: usize) -> u32 {
    match NUMBERS.get(property).copied() {
        Some("offsetWidth" | "offsetHeight") => OFFSET,
        Some("clientWidth") => CLIENT,
        Some("clientHeight") => CLIENT | TALL,
        Some("scrollWidth") => SCROLL,
        Some("scrollHeight") => SCROLL | TALL,
        _ => 0,
    }
}

/// A disconnected node in an unmeasured frame or a detached, ordinary
/// range has no fragments. A live unknown is never an empty rectangle.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_fragments(connected: bool, own: bool, shadow: bool) -> u32 {
    if !connected && own && !shadow {
        EMPTY
    } else {
        UNKNOWN
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_list(hidden: bool, inline: bool) -> u32 {
    if hidden {
        EMPTY
    } else if inline {
        INLINE
    } else {
        LAYOUT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_rect(
    measured: bool,
    visual: bool,
    unresolved: bool,
    offset: bool,
    bounds: bool,
    w: f64,
    h: f64,
) -> u32 {
    if measured {
        return if !offset || visual && unresolved {
            UNKNOWN
        } else if visual {
            VISUAL
        } else {
            LAYOUT
        };
    }
    if bounds && !visual && [w, h].into_iter().all(|d| d.is_finite() && d >= 0.) {
        SIZE
    } else {
        UNKNOWN
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_origin(position: f64, viewport: f64, ancestors: f64) -> f64 {
    position - viewport - ancestors
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_value(
    kind: u32,
    root: bool,
    standards: bool,
    disconnected: bool,
    value: f64,
    width: f64,
    height: f64,
) -> f64 {
    if root && standards && kind & CLIENT != 0 {
        return if kind & TALL != 0 { height } else { width };
    }
    if disconnected && !(root && kind & SCROLL != 0) {
        return 0.;
    }
    if value.is_finite() { value } else { f64::NAN }
}

fn component(value: &str) -> f64 {
    let value =
        value.trim_matches(|ch: char| (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}');
    if value.is_empty() {
        return 0.;
    }
    // CSS and SVG can supply the matrix as a raw string, before a
    // browser has normalized it. Match the existing numeric conversion.
    for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if let Some(digits) = value.strip_prefix(prefix) {
            return if digits.is_empty() {
                f64::NAN
            } else {
                digits.chars().fold(0., |n, digit| {
                    n * f64::from(radix) + digit.to_digit(radix).map(f64::from).unwrap_or(f64::NAN)
                })
            };
        }
    }
    if value.contains("inf") {
        return f64::NAN;
    }
    value.parse().unwrap_or(f64::NAN)
}

fn visual_rect(text: &[u16]) -> bool {
    let raw = String::from_utf16_lossy(text).to_ascii_lowercase();
    if ["scale(", "rotate(", "skew(", "matrix3d(", "perspective("]
        .iter()
        .any(|name| raw.contains(name))
    {
        return true;
    }
    let Some((_, tail)) = raw.split_once("matrix(") else {
        return false;
    };
    let Some((values, _)) = tail.split_once(')') else {
        return false;
    };
    let mut values = values.split(',');
    let mut visual = false;
    for expected in [1., 0., 0., 1.] {
        let Some(value) = values.next() else {
            return false;
        };
        visual |= (component(value) - expected).abs() > 1e-9;
    }
    visual
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_visual() -> bool {
    utf16::read(visual_rect)
}

#[cfg(test)]
#[path = "geometry/tests.rs"]
mod tests;
