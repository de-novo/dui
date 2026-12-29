//! What computed styles say about a target and what lies over it. The values
//! of one element enter together, separated by U+0000.
use super::super::utf16;
use super::{CLIP_UNKNOWN, CLIPS_X, CLIPS_Y};

fn values<const N: usize, T>(read: impl FnOnce([&[u16]; N]) -> T) -> T {
    utf16::read(|units| {
        let mut parts = units.split(|unit| *unit == 0);
        read(std::array::from_fn(|_| parts.next().unwrap_or_default()))
    })
}

fn is(value: &[u16], keyword: &str) -> bool {
    value.iter().copied().eq(keyword.encode_utf16())
}

/// Whether `visibility`, `display` and `content-visibility` leave an element
/// out. A descendant can turn `visibility` on again, so only its own counts.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_unpainted(own: bool) -> bool {
    values(|[visibility, display, content]| {
        own && (is(visibility, "hidden") || is(visibility, "collapse"))
            || is(display, "none")
            || is(content, "hidden")
    })
}

/// The axes on which `clip-path`, `overflow-x`, `overflow-y` and `overflow`
/// of an ancestor cut off a target. No path is evaluated here.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_clips() -> u32 {
    values(|[path, x, y, both]| {
        if !path.is_empty() && !is(path, "none") {
            return CLIP_UNKNOWN;
        }
        let clips = |axis: &[u16]| {
            let value = if axis.is_empty() { both } else { axis };
            !value.is_empty() && !is(value, "visible")
        };
        (u32::from(clips(x)) * CLIPS_X) | (u32::from(clips(y)) * CLIPS_Y)
    })
}

/// Whether `position` and `pointer-events` let an element take the pointer
/// from one that it covers.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_covers() -> bool {
    values(|[position, pointer]| {
        !position.is_empty() && !is(position, "static") && !is(pointer, "none")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_visibility_of_the_target_itself_hides_it() {
        for (styles, own, ancestor) in [
            ("hidden\0block\0visible", true, false),
            ("collapse\0block\0", true, false),
            ("visible\0none\0visible", true, true),
            ("visible\0block\0hidden", true, true),
            ("visible\0block\0auto", false, false),
            ("\0\0", false, false),
        ] {
            utf16::write(styles);
            assert_eq!(
                (dui_target_unpainted(true), dui_target_unpainted(false)),
                (own, ancestor),
                "{styles:?}"
            );
        }
    }

    #[test]
    fn an_axis_without_a_value_follows_the_shorthand() {
        for (styles, clips) in [
            ("none\0hidden\0visible\0hidden", CLIPS_X),
            ("\0\0auto\0", CLIPS_Y),
            ("\0\0\0scroll", CLIPS_X | CLIPS_Y),
            ("none\0visible\0visible\0visible", 0),
            ("circle(1px)\0hidden\0\0", CLIP_UNKNOWN),
        ] {
            utf16::write(styles);
            assert_eq!(dui_target_clips(), clips, "{styles:?}");
        }
        for (styles, covers) in [
            ("absolute\0auto", true),
            ("fixed\0none", false),
            ("static\0auto", false),
            ("\0auto", false),
        ] {
            utf16::write(styles);
            assert_eq!(dui_target_covers(), covers, "{styles:?}");
        }
    }
}
