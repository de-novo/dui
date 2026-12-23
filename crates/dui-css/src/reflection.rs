//! `-webkit-box-reflect`: a mirror image of the box beside one side of its border box.
//!
//! The grammar is the one the reference engine parses: a direction (`above`,
//! `below`, `left`, `right`), an optional offset length or percentage (initially `0px`),
//! and an optional mask written like the `-webkit-mask-box-image` shorthand. The mask
//! needs the offset before it. `none` is the initial value only; as a declared value it
//! is invalid.

use crate::css_text::components;
use dui_core::source_model as m;

fn direction(word: &str) -> Option<m::ReflectionDirection> {
    Some(match word.to_ascii_lowercase().as_str() {
        "above" => m::ReflectionDirection::Above,
        "below" => m::ReflectionDirection::Below,
        "left" => m::ReflectionDirection::Left,
        "right" => m::ReflectionDirection::Right,
        _ => return None,
    })
}

fn offset(word: &str) -> Option<m::Length> {
    crate::value::numeric_length(word).filter(|length| length.value.is_finite())
}

/// Whether the words of a declared value have the reflection's shape: a direction,
/// then an offset whenever anything follows it. The keyword `none` is the initial value
/// but is not accepted as a declared value.
fn well_formed(words: &[&str]) -> bool {
    match words {
        [] => false,
        [direction_word] => direction(direction_word).is_some(),
        [direction_word, offset_word, ..] => {
            direction(direction_word).is_some() && offset(offset_word).is_some()
        }
    }
}

/// Whether a declared `-webkit-box-reflect` value is invalid at parse time, so an
/// earlier declaration wins (CSS Cascade 4 §4.2). Only the direction and offset are
/// checked here: a mask part that dui cannot read stays unresolved instead.
pub fn invalid(raw: &str) -> bool {
    !well_formed(&components(raw))
}

/// The model value of a `-webkit-box-reflect` declaration, or `None` when it is invalid
/// or its mask cannot be read.
pub fn parse(raw: &str) -> Option<m::StyleValue> {
    let words = components(raw);
    if !well_formed(&words) {
        return None;
    }
    let direction = direction(words[0])?;
    let (offset, rest) = match words.get(1) {
        Some(word) => (offset(word)?, &words[2..]),
        None => (
            m::Length {
                value: 0.0,
                unit: m::LengthUnit::Px,
            },
            &words[1..],
        ),
    };
    // A mask part without an image source is valid and means no mask.
    let mask = if rest.is_empty() {
        None
    } else {
        match crate::mask_border::shorthand_value(&rest.join(" "))? {
            value @ m::StyleValue::NineSlice { .. } => Some(Box::new(value)),
            _ => None,
        }
    };
    Some(m::StyleValue::Reflection {
        direction,
        offset,
        mask,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(value: f64) -> m::Length {
        m::Length {
            value,
            unit: m::LengthUnit::Px,
        }
    }

    #[test]
    fn reflections_take_a_direction_an_offset_and_a_mask() {
        assert_eq!(
            parse("below"),
            Some(m::StyleValue::Reflection {
                direction: m::ReflectionDirection::Below,
                offset: px(0.0),
                mask: None
            })
        );
        assert_eq!(
            parse("right 10%"),
            Some(m::StyleValue::Reflection {
                direction: m::ReflectionDirection::Right,
                offset: m::Length {
                    value: 10.0,
                    unit: m::LengthUnit::Percent
                },
                mask: None
            })
        );
        let Some(m::StyleValue::Reflection {
            direction,
            offset,
            mask: Some(mask),
        }) = parse("above 2px linear-gradient(transparent, #0004) 10")
        else {
            panic!("reflection with a mask");
        };
        assert_eq!(
            (direction, offset),
            (m::ReflectionDirection::Above, px(2.0))
        );
        assert!(matches!(*mask, m::StyleValue::NineSlice { fill: true, .. }));
        // A mask needs an offset before it, and `none` is not a declared value.
        for invalid_value in [
            "below linear-gradient(transparent, #000)",
            "below 10",
            "below none",
            "none",
        ] {
            assert_eq!(parse(invalid_value), None, "{invalid_value}");
            assert!(super::invalid(invalid_value), "{invalid_value}");
        }
        // A mask part without an image source after the offset means no mask.
        for no_mask in ["below 0px none", "below 0px 10", "below 2px stretch"] {
            assert!(
                matches!(
                    parse(no_mask),
                    Some(m::StyleValue::Reflection { mask: None, .. })
                ),
                "{no_mask}"
            );
            assert!(!super::invalid(no_mask), "{no_mask}");
        }
        assert_eq!(parse("sideways"), None);
        assert_eq!(parse("below 4px nonsense"), None);
        assert_eq!(parse(""), None);
    }
}
