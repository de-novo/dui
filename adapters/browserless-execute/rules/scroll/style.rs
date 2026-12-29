//! Resolve only one independent scroll container in horizontal, left-to-right
//! flow. More complex contexts need layout evidence that is absent here.
use super::{protocol, utf16};

protocol! {
    POSITION=1, WRITING=2, DIRECTION=3, BEHAVIOR=4, SNAP=5, TRANSFORM=6,
    CLIP=7, INSET=8, CHILD=9, FLEX=10,
    UNSUPPORTED=0, VISIBLE=1, SCROLLABLE=2,
    REVISION=3, PATH=4, LEFT=5, TOP=6, VALID=7,
}

/// Access order is observable when a page installs its own getters.
pub const CONTEXT: &[(&str, u32)] = &[
    ("position", POSITION),
    ("writingMode", WRITING),
    ("direction", DIRECTION),
    ("dir", DIRECTION),
    ("scrollBehavior", BEHAVIOR),
    ("scrollSnapType", SNAP),
    ("transform", TRANSFORM),
];
pub const ANCESTOR: &[&str] = &["overflow", "overflowX", "overflowY"];

pub const MARGINS: &[&str] = &[
    "scrollMarginTop",
    "scrollMarginLeft",
    "scrollMarginBottom",
    "scrollMarginRight",
];
pub const PADDING: &[&str] = &[
    "scrollPaddingTop",
    "scrollPaddingLeft",
    "scrollPaddingBottom",
    "scrollPaddingRight",
];

fn is(value: &[u16], token: &str) -> bool {
    value.iter().copied().eq(token.encode_utf16())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_reject(property: u32) -> bool {
    utf16::read(|value| {
        if value.is_empty() {
            return false;
        }
        match property {
            POSITION => is(value, "fixed") || is(value, "sticky"),
            WRITING => !is(value, "horizontal-tb"),
            DIRECTION => is(value, "rtl"),
            BEHAVIOR => is(value, "smooth"),
            SNAP | TRANSFORM => !is(value, "none"),
            CLIP => !is(value, "visible"),
            INSET => !is(value, "auto") && !is(value, "0px"),
            CHILD => !is(value, "static") && !is(value, "relative"),
            FLEX => value.len() >= 7 && is(&value[value.len() - 7..], "reverse"),
            _ => true,
        }
    })
}

fn overflow(value: &[u16]) -> u32 {
    if value.is_empty() || is(value, "visible") {
        VISIBLE
    } else if is(value, "hidden") || is(value, "auto") || is(value, "scroll") {
        SCROLLABLE
    } else {
        UNSUPPORTED
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_overflow(axis: u32) -> u32 {
    utf16::read(|units| {
        if axis == 2 {
            return overflow(units);
        }
        let mut fields = units.split(|&ch| {
            char::from_u32(ch.into())
                .is_some_and(|ch| (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}')
        });
        let first = fields.next().unwrap_or_default();
        if axis == 0 {
            overflow(first)
        } else {
            overflow(fields.find(|part| !part.is_empty()).unwrap_or(first))
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_axes(x: u32, y: u32) -> bool {
    matches!(
        (x, y),
        (SCROLLABLE, VISIBLE | SCROLLABLE) | (VISIBLE, SCROLLABLE)
    )
}

/// The root and body use the viewport path. A detached node or another
/// document has no local bounds in this visit, even at the same XPath.
#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_local_target(
    measured: bool,
    root: bool,
    body: bool,
    connected: bool,
    owner: bool,
) -> bool {
    measured && !root && !body && connected && owner
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_remember(left: f64, top: f64) -> bool {
    left.is_finite() && top.is_finite() && (left != 0. || top != 0.)
}

/// Read one more fact only while it can still affect the answer. In
/// particular, a stale style must not cause a fresh application getter.
#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_proof(field: u32, expected: f64, observed: f64) -> u32 {
    if observed != expected {
        return UNSUPPORTED;
    }
    match field {
        REVISION => PATH,
        PATH => LEFT,
        LEFT => TOP,
        TOP => VALID,
        _ => UNSUPPORTED,
    }
}

#[cfg(test)]
mod evidence {
    use super::*;

    #[test]
    fn local_scroll_requires_a_measured_connected_non_root_in_this_document() {
        assert!(dui_scroll_local_target(true, false, false, true, true));
        for [known, root, body, connected, here] in [
            [false, false, false, true, true],
            [true, true, false, true, true],
            [true, false, true, true, true],
            [true, false, false, false, true],
            [true, false, false, true, false],
        ] {
            assert!(!dui_scroll_local_target(known, root, body, connected, here));
        }
    }

    #[test]
    fn a_changed_style_path_or_offset_invalidates_the_saved_measurement() {
        assert!(dui_scroll_remember(0., 12.));
        assert!(!dui_scroll_remember(0., -0.));
        assert!(!dui_scroll_remember(f64::NAN, 12.));
        for (field, next) in [(REVISION, PATH), (PATH, LEFT), (LEFT, TOP), (TOP, VALID)] {
            assert_eq!(dui_scroll_proof(field, 12., 12.), next);
            assert_eq!(dui_scroll_proof(field, 12., 13.), UNSUPPORTED);
            assert_eq!(dui_scroll_proof(field, 12., f64::NAN), UNSUPPORTED);
        }
        assert_eq!(dui_scroll_proof(VALID, 0., 0.), UNSUPPORTED);
    }
}
