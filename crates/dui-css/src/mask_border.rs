//! Mask borders (CSS Masking 1 §6) as one nine-slice value, read from the
//! `-webkit-mask-box-image` longhands.
//!
//! The reference engine parses only the prefixed family; it does not parse `mask-border`.
//! Its initial values differ from the `mask-border-*` initials of the specification: the
//! slice is `0 fill` and the width `auto`, so a source on its own masks the whole border
//! box. The shorthand always keeps the middle slice: a slice it sets gets `fill`. These are
//! the computed values the reference engine reports.

use crate::border_image::{
    parse_outset, parse_repeat, parse_slice, parse_source, parse_width, split_shorthand,
};
use dui_core::source_model as m;

/// The longhands in shorthand order, with the reference engine's initial values.
pub const LONGHANDS: [(&str, &str); 5] = [
    ("-webkit-mask-box-image-source", "none"),
    ("-webkit-mask-box-image-slice", "0 fill"),
    ("-webkit-mask-box-image-width", "auto"),
    ("-webkit-mask-box-image-outset", "0"),
    ("-webkit-mask-box-image-repeat", "stretch"),
];

pub fn longhand(css_property: &str) -> bool {
    LONGHANDS.iter().any(|(name, _)| *name == css_property)
}

/// The initial text of one longhand.
pub fn initial(css_property: &str) -> Option<&'static str> {
    LONGHANDS
        .iter()
        .find(|(name, _)| *name == css_property)
        .map(|(_, initial)| *initial)
}

/// The nine-slice value of the five longhand texts, or `None` when one is invalid.
pub fn compose(texts: [&str; 5]) -> Option<m::StyleValue> {
    let [source, slice, width, outset, repeat] = texts;
    let (slice, fill) = parse_slice(slice)?;
    let width = parse_width(width)?;
    let outset = parse_outset(outset)?;
    let repeat = parse_repeat(repeat)?;
    Some(match parse_source(source)? {
        None => m::StyleValue::Keyword {
            value: "none".into(),
        },
        Some(source) => m::StyleValue::NineSlice {
            source,
            slice: Box::new(slice),
            fill,
            width: Box::new(width),
            outset: Box::new(outset),
            repeat,
        },
    })
}

/// Writes one non-source longhand text into a nine-slice value.
pub fn set_part(value: &mut m::StyleValue, css_property: &str, raw: &str) -> Option<()> {
    let m::StyleValue::NineSlice {
        slice,
        fill,
        width,
        outset,
        repeat,
        ..
    } = value
    else {
        return None;
    };
    match css_property {
        "-webkit-mask-box-image-slice" => (**slice, *fill) = parse_slice(raw)?,
        "-webkit-mask-box-image-width" => **width = parse_width(raw)?,
        "-webkit-mask-box-image-outset" => **outset = parse_outset(raw)?,
        "-webkit-mask-box-image-repeat" => *repeat = parse_repeat(raw)?,
        _ => return None,
    }
    Some(())
}

/// The longhand texts of a `-webkit-mask-box-image` shorthand, omitted parts initial and
/// the slice with `fill`.
pub fn shorthand_texts(raw: &str) -> Option<[String; 5]> {
    let parts = split_shorthand(raw)?;
    Some(std::array::from_fn(|index| match &parts[index] {
        Some(text) if index == 1 && !text.to_ascii_lowercase().contains("fill") => {
            format!("{text} fill")
        }
        Some(text) => text.clone(),
        None => LONGHANDS[index].1.to_owned(),
    }))
}

/// The value of a `-webkit-mask-box-image` shorthand on its own.
pub fn shorthand_value(raw: &str) -> Option<m::StyleValue> {
    let texts = shorthand_texts(raw)?;
    compose(std::array::from_fn(|index| texts[index].as_str()))
}

/// Whether a declaration feeds the composed `maskBorder` value.
pub fn input_property(css_property: &str) -> bool {
    css_property == "-webkit-mask-box-image" || longhand(css_property)
}

/// The `-webkit-mask-box-image` declarations of one inline style. The shorthand and its
/// longhands compose into one value, as the background and mask layers do.
#[derive(Default)]
pub struct Input {
    /// Whether the declarations come in source order. A style object has no order
    /// between the shorthand and a longhand.
    ordered: bool,
    texts: [Option<String>; 5],
    shorthand: bool,
    longhand: bool,
    importance: Option<bool>,
    mixed_importance: bool,
    invalid_shorthand: Option<String>,
}

/// Why inline longhands without the shorthand are not composed: the parts they leave
/// out come from the stylesheet, per longhand, and that merge is not modeled.
pub const PARTIAL_LONGHANDS: &str = "inline -webkit-mask-box-image longhands combine with the stylesheet's other parts, which is not composed";

impl Input {
    /// An input whose declarations are pushed in source order.
    pub fn ordered() -> Self {
        Self {
            ordered: true,
            ..Self::default()
        }
    }

    /// Records one declaration; `false` when it is not a mask border input.
    pub fn push(&mut self, css_property: &str, raw: &str, important: bool) -> bool {
        if !input_property(css_property) {
            return false;
        }
        if self.importance.is_some_and(|seen| seen != important) {
            self.mixed_importance = true;
        }
        self.importance = Some(important);
        let raw = raw.trim();
        if css_property == "-webkit-mask-box-image" {
            self.shorthand = true;
            match shorthand_texts(raw) {
                Some(texts) => {
                    self.texts = texts.map(Some);
                    self.invalid_shorthand = None;
                }
                None => self.invalid_shorthand = Some(raw.to_owned()),
            }
            return true;
        }
        if let Some(index) = LONGHANDS.iter().position(|(name, _)| *name == css_property) {
            self.longhand = true;
            self.texts[index] = Some(raw.to_owned());
        }
        true
    }

    pub fn present(&self) -> bool {
        self.shorthand || self.longhand
    }

    /// Whether every input declaration is `!important`.
    pub fn important(&self) -> bool {
        self.importance == Some(true) && !self.mixed_importance
    }

    /// The composed `maskBorder` value, or an unresolved value with the reason it is not.
    pub fn value(&self) -> m::StyleValue {
        let unresolved = |text: String, reason: &str| m::StyleValue::Unresolved {
            text,
            reason: reason.into(),
            refinement: None,
        };
        let joined = || {
            LONGHANDS
                .iter()
                .zip(&self.texts)
                .filter_map(|((name, _), text)| Some(format!("{name}: {}", text.as_ref()?)))
                .collect::<Vec<_>>()
                .join("; ")
        };
        if let Some(raw) = &self.invalid_shorthand {
            return unresolved(
                format!("-webkit-mask-box-image: {raw}"),
                "Unsupported -webkit-mask-box-image value",
            );
        }
        if self.mixed_importance {
            return unresolved(
                joined(),
                "inline -webkit-mask-box-image declarations differ in importance",
            );
        }
        if !self.ordered && self.shorthand && self.longhand {
            return unresolved(
                joined(),
                "a style object gives no order between -webkit-mask-box-image and its longhands",
            );
        }
        let [
            Some(source),
            Some(slice),
            Some(width),
            Some(outset),
            Some(repeat),
        ] = &self.texts
        else {
            return unresolved(joined(), PARTIAL_LONGHANDS);
        };
        compose([source, slice, width, outset, repeat].map(String::as_str))
            .unwrap_or_else(|| unresolved(joined(), "Unsupported -webkit-mask-box-image value"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use m::{NineSliceAmount as A, NineSliceKeyword as K, NineSliceRepeat as R};

    #[test]
    fn the_shorthand_keeps_the_middle_and_the_reference_initials() {
        let Some(m::StyleValue::NineSlice {
            slice,
            fill,
            width,
            outset,
            repeat,
            ..
        }) = shorthand_value("url(frame.svg) 10 / 4px round")
        else {
            panic!("nine slice");
        };
        assert!(fill);
        assert_eq!(slice.top, A::Number(10.0));
        assert_eq!(
            width.left,
            A::Length(m::Length {
                value: 4.0,
                unit: m::LengthUnit::Px
            })
        );
        assert_eq!(outset.top, A::Number(0.0));
        assert_eq!((repeat.x, repeat.y), (R::Round, R::Round));
        let Some(m::StyleValue::NineSlice {
            slice, fill, width, ..
        }) = shorthand_value("url(frame.svg)")
        else {
            panic!("nine slice");
        };
        assert!(fill);
        assert_eq!(slice.right, A::Number(0.0));
        assert_eq!(width.bottom, A::Keyword(K::Auto));
        assert_eq!(
            shorthand_value("none"),
            Some(m::StyleValue::Keyword {
                value: "none".into()
            })
        );
        // `alpha` and `luminance` are `mask-border-mode` words, which the prefixed
        // shorthand does not take.
        assert_eq!(shorthand_value("url(frame.svg) alpha"), None);
    }

    #[test]
    fn longhands_replace_their_part() {
        let mut value = shorthand_value("url(frame.svg)").expect("value");
        set_part(&mut value, "-webkit-mask-box-image-slice", "10").expect("slice");
        let m::StyleValue::NineSlice { fill, slice, .. } = &value else {
            panic!("nine slice");
        };
        assert!(!fill);
        assert_eq!(slice.top, A::Number(10.0));
        assert_eq!(set_part(&mut value, "border-image-slice", "10"), None);
    }
    #[test]
    fn inline_declarations_compose_into_one_mask_border() {
        let mut input = Input::ordered();
        assert!(input.push("-webkit-mask-box-image", "url(a.png) 10 / 4px", false));
        assert!(input.push("-webkit-mask-box-image-repeat", "round", false));
        assert!(!input.push("mask", "none", false));
        let m::StyleValue::NineSlice {
            slice,
            fill,
            width,
            repeat,
            ..
        } = input.value()
        else {
            panic!("nine slice: {:?}", input.value());
        };
        assert!(fill);
        assert_eq!(slice.top, A::Number(10.0));
        assert_eq!(
            width.top,
            A::Length(m::Length {
                value: 4.0,
                unit: m::LengthUnit::Px
            })
        );
        assert_eq!(repeat.x, R::Round);
        // A style object has no order between the shorthand and a longhand.
        let mut unordered = Input::default();
        unordered.push("-webkit-mask-box-image", "url(a.png)", false);
        unordered.push("-webkit-mask-box-image-slice", "10", false);
        assert!(matches!(
            unordered.value(),
            m::StyleValue::Unresolved { .. }
        ));
        // Longhands alone leave their other parts to the stylesheet.
        let mut partial = Input::default();
        partial.push("-webkit-mask-box-image-slice", "10", false);
        assert!(matches!(
            partial.value(),
            m::StyleValue::Unresolved { reason, .. } if reason == PARTIAL_LONGHANDS
        ));
    }
}
