//! Keyframe conversion and the lifetime of a script animation. Only
//! primitive snapshots enter these routines. A getter can run another
//! animation before the host passes the next snapshot to this module.
use super::{moments, protocol::protocol, utf16};
use std::cell::RefCell;

#[path = "effects/css.rs"]
mod css;
#[path = "effects/frames.rs"]
mod frames;
#[path = "effects/playback.rs"]
pub mod playback;

protocol! {
    RUNNING = 0, FINISHED = 1, IDLE = 2,
    ELAPSED = 0, FINISH = 1, CANCEL = 2,
    IGNORE = 0, COMPLETE = 1, RETAIN = 2, DISCARD = 3, NO_END = 4, UNSUPPORTED = 5,
}

pub const PLAY_STATES: &[&str] = &["running", "finished", "idle"];
pub const DIRECTIONS: &[&str] = &["normal", "reverse", "alternate", "alternate-reverse"];
pub const MODEL_DIRECTIONS: &[&str] = &["normal", "reverse", "alternate", "alternateReverse"];
pub const COMPOSITES: &[&str] = &["auto", "replace", "add", "accumulate"];
pub const FILLS: &[&str] = &["auto", "none", "forwards", "backwards", "both"];
/// The numbers that an opacity track has for these words, by position.
pub const TRACK_FILLS: &[&str] = &["none", "backwards", "forwards", "both"];
pub const TRACK_COMPOSITES: &[&str] = &["replace", "auto", "add", "accumulate"];
pub const TRACK_EASINGS: &[&str] = &["linear"];
pub const LIMIT: u32 = 512;

fn same(units: &[u16], key: &str) -> bool {
    units.iter().copied().eq(key.encode_utf16())
}

fn write(out: &mut Vec<u16>, s: &str) {
    out.extend(s.encode_utf16());
}

fn index(value: f64) -> Option<usize> {
    (value >= 0. && value <= u32::MAX as f64 && value.fract() == 0.).then_some(value as usize)
}

thread_local! {
    static NUMBERS: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

/// The host fills this array without running application code. A rule may
/// replace it, so callers obtain a fresh address before reading results.
#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_inputs(length: usize) -> *mut f64 {
    NUMBERS.with_borrow_mut(|values| {
        if values
            .try_reserve(length.saturating_sub(values.len()))
            .is_err()
        {
            return std::ptr::null_mut();
        }
        values.resize(length, 0.);
        values.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_values() -> *const f64 {
    NUMBERS.with_borrow(|values| values.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_text() -> *const u16 {
    OUTPUT.with_borrow(|text| text.as_ptr())
}

fn output(convert: impl FnOnce(&[u16], &mut Vec<u16>) -> bool) -> i32 {
    OUTPUT.with_borrow_mut(|out| {
        out.clear();
        if utf16::read(|units| convert(units, out)) {
            i32::try_from(out.len()).unwrap_or(-1)
        } else {
            -1
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_property() -> i32 {
    output(frames::property)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_rule() -> i32 {
    NUMBERS.with_borrow(|values| output(|units, out| css::compile(units, values, out).is_some()))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_plan() -> i32 {
    NUMBERS.with_borrow_mut(|values| {
        let Some(plan) = frames::indexed(values) else {
            return -1;
        };
        *values = plan;
        i32::try_from(values.len()).unwrap_or(-1)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_spread() {
    NUMBERS.with_borrow_mut(|values| frames::spread(values));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_offset(previous: f64, offset: f64) -> bool {
    (previous..=1.).contains(&offset)
}

/// Explicit offsets apply once. Easing and composition lists repeat.
#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_slot(position: u32, length: u32, repeat: bool) -> i32 {
    if length == 0 || (!repeat && position >= length) {
        return -1;
    }
    i32::try_from(position % length).unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_composite(choice: i32, frame: bool) -> bool {
    (i32::from(!frame)..COMPOSITES.len() as i32).contains(&choice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_easing_and_composition_repeat_and_directions_match_the_model() {
        for repeat in [false, true] {
            assert_eq!(dui_effect_slot(0, 0, repeat), -1);
            assert_eq!(dui_effect_slot(1, 2, repeat), 1);
        }
        assert_eq!(dui_effect_slot(4, 2, false), -1);
        assert_eq!(dui_effect_slot(4, 2, true), 0);
        assert_eq!(DIRECTIONS.len(), MODEL_DIRECTIONS.len());
        let names: Vec<_> = DIRECTIONS
            .iter()
            .copied()
            .zip(MODEL_DIRECTIONS.iter().copied())
            .collect();
        assert_eq!(
            names,
            [
                ("normal", "normal"),
                ("reverse", "reverse"),
                ("alternate", "alternate"),
                ("alternate-reverse", "alternateReverse"),
            ]
        );
    }

    #[test]
    fn a_track_numbers_every_word_of_an_effect() {
        let sorted = |names: &[&'static str]| {
            let mut names = names.to_vec();
            names.sort_unstable();
            names
        };
        assert_eq!(sorted(TRACK_COMPOSITES), sorted(COMPOSITES));
        // The host resolves an automatic fill before it writes the track.
        assert_eq!(sorted(TRACK_FILLS), sorted(&FILLS[1..]));
        assert_eq!((FILLS[0], TRACK_EASINGS), ("auto", &["linear"][..]));
    }

    #[test]
    fn reject_bad_offsets_and_distinguish_effect_from_frame_composition() {
        for (left, right) in [(0.5, 0.2), (0., -1.), (0., 2.), (0., f64::NAN)] {
            assert!(!dui_effect_offset(left, right));
        }
        assert!(dui_effect_offset(0.5, 0.5));
        assert!(dui_effect_composite(0, true));
        assert!(!dui_effect_composite(0, false));
        assert!(!dui_effect_composite(-1, true));
        assert!(!dui_effect_composite(4, false));
    }

    #[test]
    fn a_new_plan_replaces_the_previous_conversion() {
        assert!(!dui_effect_inputs(2).is_null());
        NUMBERS.with_borrow_mut(|v| v.copy_from_slice(&[2., 1.]));
        assert_eq!(dui_effect_plan(), 9);
        assert!(!dui_effect_inputs(0).is_null());
        assert_eq!(dui_effect_plan(), 0);
        utf16::write("cssOffset");
        assert_eq!(dui_effect_property(), 6);
        utf16::write("offset");
        assert_eq!(dui_effect_property(), -1);
        OUTPUT.with_borrow(|out| assert!(out.is_empty()));
    }
}
