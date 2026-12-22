//! `-webkit-box-reflect`: a mirror image of the box beside one side of its border box.
//!
//! The grammar is the one the reference engine parses: `none`, or a direction (`above`,
//! `below`, `left`, `right`), an optional offset length or percentage (initially `0px`),
//! and an optional mask written like the `-webkit-mask-box-image` shorthand.

use crate::fill::components;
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

/// The model value of a `-webkit-box-reflect` declaration, or `None` when it is invalid.
pub fn parse(raw: &str) -> Option<m::StyleValue> {
    let words = components(raw);
    match words.as_slice() {
        [none] if none.eq_ignore_ascii_case("none") => {
            return Some(m::StyleValue::Keyword {
                value: "none".into(),
            });
        }
        [] => return None,
        _ => {}
    }
    let direction = direction(words[0])?;
    let (offset, rest) = match words.get(1).and_then(|word| offset(word)) {
        Some(length) => (length, &words[2..]),
        None => (
            m::Length {
                value: 0.0,
                unit: m::LengthUnit::Px,
            },
            &words[1..],
        ),
    };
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
        // A mask without an offset.
        assert!(matches!(
            parse("below linear-gradient(transparent, #000)"),
            Some(m::StyleValue::Reflection { mask: Some(_), .. })
        ));
        assert_eq!(
            parse("none"),
            Some(m::StyleValue::Keyword {
                value: "none".into()
            })
        );
        assert_eq!(parse("sideways"), None);
        assert_eq!(parse("below 4px nonsense"), None);
        assert_eq!(parse(""), None);
    }
}
