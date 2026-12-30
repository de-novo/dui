//! The same byte and candidate rules run in the native tests and the
//! browserless worker. Only the caller holds image elements and URLs.
use super::{protocol::protocol, utf16};
use srcset::Selection;
use std::cell::{Cell, RefCell};

// The generator compiles the worker directly with rustc. Share the pure
// header source with dui-core without introducing a second decoder.
#[path = "../../../crates/dui-core/src/image_header.rs"]
pub mod common;
#[path = "image/headers.rs"]
mod headers;
#[path = "image/sizes.rs"]
mod sizes;
#[path = "image/srcset.rs"]
mod srcset;
#[path = "image/svg.rs"]
mod svg;

protocol! {
    MISSING = 0, UNKNOWN = 1, SELECTED = 2,
    REJECTED = 3, DIMENSIONS = 4,
}

thread_local! {
    static BYTES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RESULT: Cell<[f64; 3]> = const { Cell::new([0.; 3]) };
}

// For DIMENSIONS the fields are width, height and orientation. For
// SELECTED they are density and the half-open UTF-16 range of the URL
// in the original input. Unknown outcomes never reuse an old result.
fn result(status: u32, fields: [f64; 3]) -> u32 {
    RESULT.with(|r| r.set(fields));
    status
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_image_result() -> *const f64 {
    RESULT.with(|r| r.as_ptr().cast())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_image_bytes(length: usize) -> *mut u8 {
    BYTES.with_borrow_mut(|bytes| {
        if bytes
            .try_reserve_exact(length.saturating_sub(bytes.len()))
            .is_err()
        {
            return std::ptr::null_mut();
        }
        bytes.resize(length, 0);
        bytes.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_image_header(local: bool, density: f64) -> u32 {
    utf16::read(|units| {
        BYTES.with_borrow(|bytes| {
            let media = String::from_utf16_lossy(units);
            match headers::inspect(bytes, &media, local, density) {
                Err(()) => result(REJECTED, [0.; 3]),
                Ok(Some(s)) if density > 0. => {
                    result(DIMENSIONS, [s.width, s.height, f64::from(s.orientation)])
                }
                Ok(_) => result(UNKNOWN, [0.; 3]),
            }
        })
    })
}

/// Whether an image with `loading=lazy` loads now. HTML leaves the distance from the viewport to
/// the browser. A card shows the whole page, so a page at rest loads what is left, as after a
/// scroll to its end. An image without a box never comes into view.
/// https://html.spec.whatwg.org/multipage/urls-and-fetching.html#lazy-loading-attributes
#[unsafe(no_mangle)]
pub extern "C" fn dui_image_lazy_loads(in_view: bool, display_none: bool, at_rest: bool) -> bool {
    in_view || at_rest && !display_none
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_image_select(
    src_len: usize,
    srcset_len: usize,
    dpr: f64,
    width: f64,
    height: f64,
    connected: bool,
    top_view: bool,
    preceding_source: bool,
) -> u32 {
    utf16::read(|units| {
        if preceding_source {
            return result(UNKNOWN, [0.; 3]);
        }
        let Some((src, tail)) = units.split_at_checked(src_len) else {
            return result(UNKNOWN, [0.; 3]);
        };
        let Some((srcset, sizes)) = tail.split_at_checked(srcset_len) else {
            return result(UNKNOWN, [0.; 3]);
        };
        let src = String::from_utf16_lossy(src);
        let srcset = String::from_utf16_lossy(srcset);
        let size = || {
            if !top_view {
                return None;
            }
            sizes::resolve(&String::from_utf16_lossy(sizes), width, height, connected)
        };
        match srcset::select(&src, &srcset, dpr, size) {
            Selection::Missing => result(MISSING, [0.; 3]),
            Selection::Unknown => result(UNKNOWN, [0.; 3]),
            Selection::Selected { url, density } => {
                // The parser borrows the selected URL from src or srcset.
                // Keep original code units, including unmatched surrogates.
                let start = if std::ptr::eq(url, src.as_str()) {
                    0
                } else {
                    let at = url.as_ptr().addr() - srcset.as_ptr().addr();
                    src_len + srcset[..at].encode_utf16().count()
                };
                let end = start + url.encode_utf16().count();
                result(SELECTED, [density, start as f64, end as f64])
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fields() -> [f64; 3] {
        RESULT.with(Cell::get)
    }

    #[test]
    fn a_page_at_rest_loads_each_waiting_image_that_has_a_box() {
        assert!(dui_image_lazy_loads(true, false, false));
        assert!(!dui_image_lazy_loads(false, false, false));
        assert!(dui_image_lazy_loads(false, false, true));
        assert!(!dui_image_lazy_loads(false, true, true));
    }

    #[test]
    fn url_ranges_refer_to_original_utf16_and_do_not_reuse_results() {
        let src = "🐚.png";
        let set = "실패.png 0w, 🪸.png 2x";
        let src_len = src.encode_utf16().count();
        let set_len = set.encode_utf16().count();
        let input = format!("{src}{set}");
        let units = input.encode_utf16().collect::<Vec<_>>();
        utf16::write(&input);
        for (dpr, expected) in [(1., src), (2., "🪸.png")] {
            assert_eq!(
                dui_image_select(src_len, set_len, dpr, 390., 844., true, true, false),
                SELECTED
            );
            let [density, start, end] = fields();
            assert_eq!(density, dpr);
            assert_eq!(
                String::from_utf16_lossy(&units[start as usize..end as usize]),
                expected
            );
        }
        assert_eq!(
            dui_image_select(src_len, set_len, 1., 390., 844., true, true, true),
            UNKNOWN
        );
        assert_eq!(fields(), [0.; 3]);
        assert_eq!(
            dui_image_select(usize::MAX, 0, 1., 1., 1., true, true, false),
            UNKNOWN
        );
        utf16::write("");
        assert_eq!(
            dui_image_select(0, 0, 1., 1., 1., false, true, false),
            MISSING
        );
        assert_eq!(CODES.len(), 5);
    }

    #[test]
    fn only_a_width_candidate_requires_known_layout() {
        utf16::write("a 40w20px");
        assert_eq!(
            dui_image_select(0, 5, 1., 390., 844., true, true, false),
            SELECTED
        );
        assert_eq!(fields(), [2., 0., 1.]);
        assert_eq!(
            dui_image_select(0, 5, 1., 390., 844., true, false, false),
            UNKNOWN
        );
        utf16::write("a 2x20em");
        assert_eq!(
            dui_image_select(0, 4, 1., 390., 844., true, false, false),
            SELECTED
        );
        utf16::write("a 40w20em");
        assert_eq!(
            dui_image_select(0, 5, 1., 390., 844., true, true, false),
            UNKNOWN
        );
    }

    #[test]
    fn a_short_input_after_a_large_image_clears_the_previous_dimensions() {
        utf16::write("image/gif");
        assert!(!dui_image_bytes(70000).is_null());
        BYTES.with_borrow_mut(|bytes| bytes[..10].copy_from_slice(b"GIF89a\x17\0\x10\0"));
        assert_eq!(dui_image_header(true, 1.), DIMENSIONS);
        assert_eq!(fields(), [23., 16., 1.]);
        assert_eq!(dui_image_header(false, 2.), DIMENSIONS);
        assert_eq!(fields(), [11., 8., 1.]);
        assert_eq!(dui_image_header(false, 0.), UNKNOWN);
        assert!(!dui_image_bytes(0).is_null());
        assert_eq!(dui_image_header(true, 1.), REJECTED);
        assert_eq!(fields(), [0.; 3]);
        assert_eq!(dui_image_header(false, 1.), REJECTED);
    }
}
