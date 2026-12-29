//! Synchronous FontFaceSet binding. The host transfers one immutable
//! snapshot of the request and live face descriptors per operation.
#[path = "font/binary.rs"]
pub mod binary;
#[path = "font/loading.rs"]
pub mod loading;
#[path = "font/sources.rs"]
mod sources;
use super::utf16;
use std::cell::RefCell;

#[path = "../../../crates/dui-core/src/font_matching.rs"]
pub mod common;
#[path = "font/family.rs"]
mod family;
use family::family_key;
#[path = "font/matching.rs"]
mod matching;
use common::unicode;

/// Ordered host descriptor inputs and their initial values from CSS Font Loading §2.
pub const INITIAL: [(&str, &str); 12] = [
    ("style", "normal"),
    ("weight", "normal"),
    ("width", "normal"),
    ("unicodeRange", "U+0-10FFFF"),
    ("variant", "normal"),
    ("featureSettings", "normal"),
    ("variationSettings", "normal"),
    ("display", "auto"),
    ("ascentOverride", "normal"),
    ("descentOverride", "normal"),
    ("lineGapOverride", "normal"),
    ("sizeAdjust", "100%"),
];

/// The CSS engine parses these descriptor grammars in the document realm.
pub const GRAMMARS: [(&str, &str); 11] = [
    (
        "style",
        "auto | normal | italic | left | right | oblique [ <angle [-90deg,90deg]>{1,2} ]?",
    ),
    ("weight", "<font-weight-absolute>{1,2} | auto"),
    ("width", "auto | <'font-width'>{1,2}"),
    ("variant", "normal | small-caps"),
    ("featureSettings", "normal | <feature-tag-value>#"),
    ("variationSettings", "normal | [ <string> <number> ]#"),
    ("display", "auto | block | swap | fallback | optional"),
    ("ascentOverride", "[ normal | <percentage [0,∞]> ]{1,2}"),
    ("descentOverride", "[ normal | <percentage [0,∞]> ]{1,2}"),
    ("lineGapOverride", "[ normal | <percentage [0,∞]> ]{1,2}"),
    ("sizeAdjust", "<percentage [0,∞]>"),
];

thread_local! {
    static DESCRIPTION: RefCell<String> = const { RefCell::new(String::new()) };
    static FIELDS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// Return the length of the serialized ASCII range list, or zero for a
/// syntax error. Keep source spelling in evidence and CSSOM text in getters.
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_urange(cssom: bool) -> usize {
    let parsed = utf16::read(|units| unicode::parse(&String::from_utf16_lossy(units)));
    DESCRIPTION.with_borrow_mut(|out| {
        out.clear();
        if let Some(p) = parsed {
            *out = if cssom { p.css_text() } else { p.serialized };
        }
        out.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_text() -> *const u8 {
    DESCRIPTION.with_borrow(|v| v.as_ptr())
}

/// One length per UTF-16 field in the live set's order.
/// The result reuses this storage after the host has supplied every value.
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_fields(count: usize) -> *mut u32 {
    FIELDS.with_borrow_mut(|v| {
        v.clear();
        if v.try_reserve(count).is_err() {
            return std::ptr::null_mut();
        }
        v.resize(count, 0);
        v.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_indexes() -> *const u32 {
    FIELDS.with_borrow(|v| v.as_ptr())
}

struct Input<'a> {
    lengths: &'a [u32],
    units: &'a [u16],
}

impl<'a> Input<'a> {
    fn word(&mut self) -> Option<u32> {
        let (&word, rest) = self.lengths.split_first()?;
        self.lengths = rest;
        Some(word)
    }

    fn take(&mut self) -> Option<&'a [u16]> {
        let n = self.word()? as usize;
        let (field, rest) = self.units.split_at_checked(n)?;
        self.units = rest;
        Some(field)
    }

    fn string(&mut self) -> Option<String> {
        Some(String::from_utf16_lossy(self.take()?))
    }
}

fn read_face(
    data: &mut Input<'_>,
    requested: &std::collections::BTreeSet<&str>,
) -> Option<matching::Face> {
    let key = family_key(&data.string()?);
    let width = data.string()?;
    let style = data.string()?;
    let weight = data.string()?;
    let range = data.string()?;
    let constructor_error = data.string()?;
    // Only a failed constructor invalidates the descriptor set. A binary
    // decode may also reject with SyntaxError and still match check/load.
    // Keep the slot so later indexes refer to the original objects.
    let ranges = if constructor_error == "SyntaxError" || !requested.contains(key.as_str()) {
        None
    } else {
        Some(
            common::FaceRanges::parse(Some(&weight), Some(&width), Some(&style), Some(&range))
                .ok()?,
        )
    };
    Some(matching::Face { key, ranges })
}

fn select(mut data: Input<'_>, family_count: usize) -> Option<Option<Vec<usize>>> {
    let text = data.take()?;
    let style = common::requested_style(&data.string()?)?;
    let width = common::stretch_value(&data.string()?)?;
    let weight = common::requested_weight(&data.string()?)?;
    if family_count > data.lengths.len() {
        return None;
    }
    let families = (0..family_count)
        .map(|_| Some(family_key(&data.string()?)))
        .collect::<Option<Vec<_>>>()?;
    let requested = families.iter().map(String::as_str).collect();
    let mut faces = Vec::new();
    while !data.lengths.is_empty() {
        faces.push(read_face(&mut data, &requested)?);
    }
    if !data.units.is_empty() {
        return None;
    }
    Some(matching::select(
        &faces, &families, width, weight, style, text,
    ))
}

/// -2 means incomplete input, -1 means no such family and 0 means no
/// member of a matching family covers the text.
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_match(family_count: usize) -> i32 {
    FIELDS.with_borrow_mut(|fields| {
        let chosen = utf16::read(|units| {
            select(
                Input {
                    lengths: fields,
                    units,
                },
                family_count,
            )
        });
        fields.clear();
        let Some(group) = chosen else { return -2 };
        let Some(indexes) = group else { return -1 };
        let Ok(count) = i32::try_from(indexes.len()) else {
            return -2;
        };
        fields.extend(indexes.into_iter().map(|i| i as u32));
        count
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(request: &[&str], faces: &[[&str; 6]]) -> (i32, Vec<u32>) {
        let mut text = String::new();
        let mut shape = Vec::new();
        let mut push = |word: &str, shape: &mut Vec<u32>| {
            text.push_str(word);
            shape.push(word.encode_utf16().count() as u32);
        };
        for word in request {
            push(word, &mut shape);
        }
        for face in faces {
            for word in face {
                push(word, &mut shape);
            }
        }
        utf16::write(&text);
        assert!(!dui_font_fields(shape.len()).is_null());
        FIELDS.with_borrow_mut(|v| v.copy_from_slice(&shape));
        let count = dui_font_match(request.len() - 4);
        (count, FIELDS.with_borrow(Clone::clone))
    }

    #[test]
    fn generated_defaults_are_valid_and_unique() {
        let fields = INITIAL
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(fields.len(), INITIAL.len());
        let ranges = common::FaceRanges::parse(
            Some(fields["weight"]),
            Some(fields["width"]),
            Some(fields["style"]),
            Some(fields["unicodeRange"]),
        )
        .expect("initial ranges");
        assert_eq!(
            ranges,
            common::FaceRanges::parse(None, None, None, None).expect("default ranges")
        );
    }

    #[test]
    fn invalid_faces_do_not_shift_the_handles_of_live_matches() {
        let faces = [
            [
                "A",
                "normal",
                "normal",
                "normal",
                "U+0-10FFFF",
                "SyntaxError",
            ],
            ["A", "normal", "normal", "400", "U+1f600", ""],
            ["A", "normal", "normal", "normal", "U+41", ""],
            ["B", "normal", "normal", "normal", "U+42", ""],
            ["Other", "normal", "unresolved", "normal", "U+0-10FFFF", ""],
        ];
        assert_eq!(
            query(&["A😀B", "normal", "normal", "normal", "B", "A"], &faces),
            (3, vec![3, 1, 2])
        );
        assert_eq!(
            query(&["A", "normal", "normal", "normal", "A"], &faces),
            (1, vec![2])
        );
        assert_eq!(
            query(&["Z", "normal", "normal", "normal", "A"], &faces),
            (0, vec![])
        );
        assert_eq!(
            query(&["Z", "normal", "normal", "normal", "Z"], &faces),
            (-1, vec![])
        );
    }

    #[test]
    fn truncated_or_overlong_frames_cannot_reuse_old_selections() {
        for shape in [vec![], vec![0, 0], vec![1, 0, 0, 0], vec![0, 0, 0, 0, 1]] {
            utf16::write("");
            FIELDS.with_borrow_mut(|f| *f = shape);
            assert_eq!(dui_font_match(1), -2);
            assert!(FIELDS.with_borrow(Vec::is_empty));
        }
        utf16::write("trailing");
        FIELDS.with_borrow_mut(|f| *f = vec![0, 0, 0, 0]);
        assert_eq!(dui_font_match(0), -2);
    }

    #[test]
    fn getters_are_canonical_and_invalid_setters_do_not_reuse_output() {
        utf16::write("u+4?, U+0041");
        assert_eq!(dui_font_urange(false), 12);
        assert_eq!(DESCRIPTION.with_borrow(Clone::clone), "u+4?, U+0041");
        assert_eq!(dui_font_urange(true), 13);
        assert_eq!(DESCRIPTION.with_borrow(Clone::clone), "U+40-4F, U+41");
        utf16::write("U+0,");
        assert_eq!(dui_font_urange(false), 0);
        assert!(DESCRIPTION.with_borrow(String::is_empty));
        assert_eq!(dui_font_urange(true), 0);
    }
}
