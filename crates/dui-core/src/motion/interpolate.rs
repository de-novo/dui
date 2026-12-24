//! The value between two values of one style property.

mod color;
mod filter;
mod length;
mod matrix;
mod nine_slice;
mod paint;
mod ripple;
mod shadow;
mod shape;
mod transform;

use crate::motion::layout_sizes::is_from_layout;
use crate::source_model::animation::{
    AnimationComposition, AnimationTrack, ColorBlend, ImageBlend,
};
use crate::source_model::{
    FillColorSpace, FillInterpolation, FractionTrack, GridTrack, LengthSum, MinMaxTrack,
    SimpleValue, StyleProperty as P, StyleValue as V,
};
pub use length::mix;

/// The result of blending two values.
#[derive(Clone, Debug, PartialEq)]
pub enum Blend<T> {
    Value(T),
    /// The specification has nothing between the two values: they swap.
    Discrete,
    /// There is a value between them that this model or module cannot give.
    Unsupported(&'static str),
}

impl<T> Blend<T> {
    fn map<U>(self, make: impl FnOnce(T) -> U) -> Blend<U> {
        match self {
            Blend::Value(value) => Blend::Value(make(value)),
            Blend::Discrete => Blend::Discrete,
            Blend::Unsupported(reason) => Blend::Unsupported(reason),
        }
    }
}

const SPACE: &str = "a color space the blend cannot use";

/// What a track says about the values between its keyframes.
#[derive(Clone, Copy, Default)]
pub struct Rules {
    pub color: Option<ColorBlend>,
    pub images: Option<ImageBlend>,
    pub layout_sizes: bool,
    /// There is nothing between two keyframes: the value changes halfway.
    pub discrete: bool,
}

impl From<&AnimationTrack> for Rules {
    fn from(track: &AnimationTrack) -> Self {
        Self {
            color: track.interpolation,
            images: track.images,
            layout_sizes: track.layout_sizes,
            discrete: track.discrete,
        }
    }
}

/// The value `p` of the way from `from` to `to`; `p` may leave [0, 1]. Values that swap do so
/// at the half, except where one of them hides the node.
pub fn interpolate(property: P, from: &V, to: &V, p: f64, how: Rules) -> Blend<V> {
    match between(property, from, to, p, how) {
        Blend::Value(value) => Blend::Value(limited(property, value)),
        Blend::Discrete => Blend::Value(swapped(property, from, to, p).clone()),
        Blend::Unsupported(reason) => Blend::Unsupported(reason),
    }
}

/// Whether the property has values between `from` and `to`. CSS counts `visibility` when one
/// of the two is `visible` (CSS 2 §11.2, Web Animations 1 §5.2.4).
pub fn is_continuous(property: P, from: &V, to: &V, rules: Rules) -> bool {
    property == P::Visibility && hides(property, from) != hides(property, to)
        || !matches!(between(property, from, to, 0.5, rules), Blend::Discrete)
}

fn hides(property: P, value: &V) -> bool {
    let V::Keyword { value } = value else {
        return false;
    };
    match property {
        P::Visibility => value != "visible",
        P::Display => value == "none",
        P::ContentVisibility => value == "hidden",
        _ => false,
    }
}

/// CSS Display 4 §2.9 and CSS 2 §11.2: `none` and `hidden` yield to the other value for the
/// whole way.
fn swapped<'a>(property: P, from: &'a V, to: &'a V, p: f64) -> &'a V {
    match (hides(property, from), hides(property, to)) {
        (true, false) if p > 0.0 => to,
        (false, true) if p < 1.0 => from,
        (true, true) | (false, false) if p < 0.5 => from,
        (true, false) => from,
        (false, true) | (true, true) | (false, false) => to,
    }
}

/// A color as `#rrggbb` and the text of its computed value.
type Written<'a> = (&'a String, &'a Option<String>);

fn between_colors(a: Written, b: Written, p: f64, how: Option<ColorBlend>) -> Option<String> {
    let how = how.or_else(|| modern(a.1, b.1));
    let (from, to) = color::read(a.0, a.1).zip(color::read(b.0, b.1))?;
    color::blend(from, to, p, how).map(color::print)
}

fn between(property: P, from: &V, to: &V, p: f64, rules: Rules) -> Blend<V> {
    if rules.discrete {
        return Blend::Discrete;
    }
    if rules.layout_sizes && from != to && (is_from_layout(from) || is_from_layout(to)) {
        return Blend::Unsupported("a size that layout gives blends with a length");
    }
    let how = rules.color;
    match (from, to) {
        (V::Number { value: a }, V::Number { value: b }) => {
            if property == P::AspectRatio && *a > 0.0 && *b > 0.0 {
                // CSS Sizing 4 §5.1.1: ratios blend by their logarithm.
                return number(mix(a.ln(), b.ln(), p).exp());
            }
            number(mix(*a, *b, p))
        }
        (
            V::Color { value: a, css },
            V::Color {
                value: b,
                css: other,
            },
        ) => between_colors((a, css), (b, other), p, how)
            .map_or(Blend::Unsupported(SPACE), |value| {
                Blend::Value(V::Color { value, css: None })
            }),
        (
            V::ScrollbarColor {
                thumb,
                thumb_css,
                track,
                track_css,
            },
            V::ScrollbarColor {
                thumb: to_thumb,
                thumb_css: to_thumb_css,
                track: to_track,
                track_css: to_track_css,
            },
        ) => between_colors((thumb, thumb_css), (to_thumb, to_thumb_css), p, how)
            .zip(between_colors(
                (track, track_css),
                (to_track, to_track_css),
                p,
                how,
            ))
            .map_or(Blend::Unsupported(SPACE), |(thumb, track)| {
                Blend::Value(V::ScrollbarColor {
                    thumb,
                    thumb_css: None,
                    track,
                    track_css: None,
                })
            }),
        (V::Transforms { operations: a }, V::Transforms { operations: b }) => {
            transform::blend(a, b, p).map(|operations| V::Transforms { operations })
        }
        (V::Filters { operations: a }, V::Filters { operations: b }) => {
            filter::blend(a, b, p, how).map(|operations| V::Filters { operations })
        }
        // A blur behind a box may be written as its radius alone.
        (V::Length { value, unit }, V::Filters { operations: b }) => {
            filter::blend(&[filter::blur(*value, *unit)], b, p, how)
                .map(|operations| V::Filters { operations })
        }
        (V::Filters { operations: a }, V::Length { value, unit }) => {
            filter::blend(a, &[filter::blur(*value, *unit)], p, how)
                .map(|operations| V::Filters { operations })
        }
        (V::FillLayers { layers: a }, V::FillLayers { layers: b }) => {
            paint::blend(a, b, p, rules).map(|layers| V::FillLayers { layers })
        }
        (V::TextShadows { layers: a }, V::TextShadows { layers: b }) => {
            shadow::blend_text(a, b, p, how).map(|layers| V::TextShadows { layers })
        }
        (V::Keyword { value: a }, V::Keyword { value: b }) if property == P::BoxShadow => {
            shadow::blend_box(a, b, p, how).map(|value| V::Keyword { value })
        }
        (V::ClipShape { clips: a }, V::ClipShape { clips: b }) => {
            shape::blend(a, b, p).map(|clips| V::ClipShape { clips })
        }
        (V::Position { x, y }, V::Position { x: to_x, y: to_y }) => Blend::Value(V::Position {
            x: paint::axis(x, to_x, p),
            y: paint::axis(y, to_y, p),
        }),
        (V::Unresolved { .. }, _) | (_, V::Unresolved { .. }) => {
            Blend::Unsupported("one of the values is not resolved")
        }
        (V::NineSlice { .. }, V::NineSlice { .. }) => nine_slice::blend(from, to, p),
        _ => structured(from, to, p),
    }
}

/// Values made of lengths and plain numbers.
fn structured(from: &V, to: &V, p: f64) -> Blend<V> {
    match (from, to) {
        (
            V::BorderSpacing {
                horizontal,
                vertical,
            },
            V::BorderSpacing {
                horizontal: to_horizontal,
                vertical: to_vertical,
            },
        ) => Blend::Value(V::BorderSpacing {
            horizontal: length::blend_nodes(horizontal, to_horizontal, p),
            vertical: length::blend_nodes(vertical, to_vertical, p),
        }),
        (V::DashPattern { dashes: a }, V::DashPattern { dashes: b }) => dashes(a, b, p),
        (V::FontVariationAxes { axes: a }, V::FontVariationAxes { axes: b }) => {
            // CSS Fonts 4 §7.2: only settings of the same axes blend.
            let same = a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.tag == b.tag);
            if !same {
                return Blend::Discrete;
            }
            let mut axes = a.clone();
            for (axis, end) in axes.iter_mut().zip(b) {
                axis.value = mix(axis.value, end.value, p);
            }
            Blend::Value(V::FontVariationAxes { axes })
        }
        (V::Tracks { tracks: a }, V::Tracks { tracks: b }) => {
            if a.len() != b.len() {
                return Blend::Discrete;
            }
            let tracks: Option<Vec<_>> = a.iter().zip(b).map(|(a, b)| track(a, b, p)).collect();
            tracks.map_or(Blend::Discrete, |tracks| Blend::Value(V::Tracks { tracks }))
        }
        _ => length::blend_values(from, to, p).map_or(Blend::Discrete, Blend::Value),
    }
}

fn number(value: f64) -> Blend<V> {
    Blend::Value(V::Number { value })
}

/// CSS Color 4 §12: a color written in a newer color space blends in Oklab.
fn modern(a: &Option<String>, b: &Option<String>) -> Option<ColorBlend> {
    (a.is_some() || b.is_some()).then_some(ColorBlend {
        space: FillInterpolation {
            space: FillColorSpace::Oklab,
            hue: None,
        },
        separate_alpha: false,
        gamma: None,
    })
}

/// SVG 2 §13.5.6: lists of different length repeat until they fit each other.
fn dashes(a: &[LengthSum], b: &[LengthSum], p: f64) -> Blend<V> {
    if a.is_empty() || b.is_empty() {
        return Blend::Discrete;
    }
    let common = (a.len().max(b.len())..=a.len() * b.len())
        .find(|count| count % a.len() == 0 && count % b.len() == 0)
        .unwrap_or(a.len());
    let pairs = a.iter().cycle().zip(b.iter().cycle()).take(common);
    let dashes = pairs.map(|(a, b)| length::sum_from_zero(a, b, p)).collect();
    Blend::Value(V::DashPattern { dashes })
}

/// CSS Grid 2 §7.2.5: tracks blend one by one; keywords have nothing between them.
fn track(a: &GridTrack, b: &GridTrack, p: f64) -> Option<GridTrack> {
    if a == b {
        return Some(a.clone());
    }
    match (a, b) {
        (GridTrack::Length(a), GridTrack::Length(b)) => {
            Some(GridTrack::Length(length::sum_from_zero(a, b, p)))
        }
        (GridTrack::Fraction(a), GridTrack::Fraction(b)) => {
            Some(GridTrack::Fraction(FractionTrack {
                fr: mix(a.fr, b.fr, p).max(0.0),
            }))
        }
        (GridTrack::MinMax(a), GridTrack::MinMax(b)) => Some(GridTrack::MinMax(MinMaxTrack {
            min: Box::new(track(&a.min, &b.min, p)?),
            max: Box::new(track(&a.max, &b.max, p)?),
        })),
        _ => None,
    }
}

/// Whether a length of this property may be below zero.
fn allows_negative_length(property: P) -> bool {
    if let Some(row) = property.simple() {
        return matches!(row.value, SimpleValue::Length { negative: true, .. });
    }
    matches!(
        property,
        P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
            | P::LetterSpacing
            | P::WordSpacing
            | P::TextIndent
            | P::TextUnderlineOffset
            | P::TransformOriginX
            | P::TransformOriginY
            | P::OutlineOffset
            | P::StrokeDashOffset
            | P::ShadowX
            | P::ShadowY
            | P::ShadowSpread
            | P::VerticalAlign
    )
}

/// A curve may carry a value past what the property takes; it stops there.
fn limited(property: P, value: V) -> V {
    match value {
        V::Number { value } => V::Number {
            value: limited_number(property, value),
        },
        V::Length { value, unit } if value < 0.0 && !allows_negative_length(property) => {
            V::Length { value: 0.0, unit }
        }
        value => value,
    }
}

fn limited_number(property: P, value: f64) -> f64 {
    let (low, high, whole) = match property.simple().map(|row| row.value) {
        Some(SimpleValue::Number {
            min, max, integer, ..
        }) => (min, max, integer),
        Some(SimpleValue::Level(_)) => (f64::MIN, f64::MAX, true),
        _ => match property {
            P::Opacity | P::FillOpacity | P::StrokeOpacity => (0.0, 1.0, false),
            P::FontWeight => (1.0, 1000.0, false),
            P::ZIndex | P::Order => (f64::MIN, f64::MAX, true),
            P::ColumnCount
            | P::GridColumnStart
            | P::GridRowStart
            | P::GridColumnSpan
            | P::GridRowSpan
            | P::MaxLines => (1.0, f64::MAX, true),
            _ => (0.0, f64::MAX, false),
        },
    };
    // CSS Values 4 §3.4: a whole number rounds to the nearest, a half towards the larger one.
    let value = if whole { (value + 0.5).floor() } else { value };
    value.clamp(low, high)
}

/// The part that both clips leave. The clips of a list cut one after the other.
fn intersect(under: &V, over: &V) -> Blend<V> {
    let (own, more) = match (under, over) {
        (V::ClipShape { clips: own }, V::ClipShape { clips: more }) => (own, more),
        (V::Keyword { value }, clip) | (clip, V::Keyword { value }) if value == "none" => {
            return Blend::Value(clip.clone());
        }
        _ => return Blend::Unsupported("only clips cut each other"),
    };
    Blend::Value(V::ClipShape {
        clips: own.iter().chain(more).cloned().collect(),
    })
}

/// `over` combined with the value under it (Web Animations 1 §5.4).
pub fn compose(property: P, under: &V, over: &V, how: AnimationComposition) -> Blend<V> {
    let accumulate = match how {
        AnimationComposition::Replace => return Blend::Value(over.clone()),
        AnimationComposition::Intersect => return intersect(under, over),
        AnimationComposition::Add => false,
        AnimationComposition::Accumulate => true,
    };
    let joined = match (under, over) {
        (V::Number { value: a }, V::Number { value: b }) => Some(V::Number { value: a + b }),
        (V::Color { value: a, .. }, V::Color { value: b, .. }) => {
            color::parse(a).zip(color::parse(b)).map(|(a, b)| V::Color {
                value: color::print(std::array::from_fn(|i| a[i] + b[i])),
                css: None,
            })
        }
        (V::Transforms { operations: a }, V::Transforms { operations: b }) => Some(V::Transforms {
            operations: if accumulate {
                transform::accumulate(a, b)
            } else {
                transform::add(a, b)
            },
        }),
        (V::Filters { operations: a }, V::Filters { operations: b }) if !accumulate => {
            Some(V::Filters {
                operations: a.iter().chain(b).cloned().collect(),
            })
        }
        (V::Keyword { value: a }, V::Keyword { value: b }) if property == P::BoxShadow => {
            shadow::add_box(a, b).map(|value| V::Keyword { value })
        }
        (V::TextShadows { layers: a }, V::TextShadows { layers: b }) => Some(V::TextShadows {
            layers: a.iter().chain(b).cloned().collect(),
        }),
        // A keyword or a shape has no sum: the value on top wins.
        (V::Keyword { .. }, _)
        | (_, V::Keyword { .. })
        | (V::ClipShape { .. }, V::ClipShape { .. }) => Some(over.clone()),
        _ => length::add_values(under, over),
    };
    joined.map_or(
        Blend::Unsupported("values of this kind have no known sum"),
        |value| Blend::Value(limited(property, value)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::LengthUnit;

    fn keyword(value: &str) -> V {
        V::Keyword {
            value: value.into(),
        }
    }

    fn value_at(property: P, from: &V, to: &V, p: f64) -> V {
        let Blend::Value(value) = interpolate(property, from, to, p, Rules::default()) else {
            panic!("a value");
        };
        value
    }

    /// The computed values of Chrome 161 on the way from `#f00 #fff` to `#00f #0f00`.
    #[test]
    fn scroll_indicator_colors_blend() {
        let bar = |thumb: &str, track: &str| V::ScrollbarColor {
            thumb: thumb.into(),
            thumb_css: None,
            track: track.into(),
            track_css: None,
        };
        let (from, to) = (bar("#ff0000", "#ffffff"), bar("#0000ff", "#00ff0000"));
        let at = |p| value_at(P::ScrollbarColor, &from, &to, p);
        assert_eq!(at(0.25), bar("#bf0040", "#ffffffbf"));
        assert_eq!(at(0.5), bar("#800080", "#ffffff80"));
    }

    #[test]
    fn hidden_values_yield_for_the_whole_way() {
        let (visible, hidden) = (keyword("visible"), keyword("hidden"));
        for (p, expected) in [(0.0, &visible), (0.9, &visible), (1.0, &hidden)] {
            assert_eq!(&value_at(P::Visibility, &visible, &hidden, p), expected);
        }
        for (p, expected) in [(0.0, &hidden), (0.1, &visible), (1.0, &visible)] {
            assert_eq!(&value_at(P::Visibility, &hidden, &visible, p), expected);
        }
        let (block, none) = (keyword("block"), keyword("none"));
        assert_eq!(value_at(P::Display, &block, &none, 0.9), block);
        assert_eq!(value_at(P::Display, &block, &none, 1.0), none);
        let (left, right) = (keyword("start"), keyword("end"));
        assert_eq!(value_at(P::TextAlign, &left, &right, 0.49), left);
        assert_eq!(value_at(P::TextAlign, &left, &right, 0.5), right);
        assert!(!is_continuous(
            P::TextAlign,
            &left,
            &right,
            Rules::default()
        ));
    }

    #[test]
    fn a_blur_behind_a_box_blends_with_a_list_of_filters() {
        use crate::source_model::{FilterOperation as F, LengthSum};
        let list = |radius, amount| V::Filters {
            operations: vec![
                F::Blur {
                    radius: LengthSum::px(radius),
                },
                F::Saturate { amount },
            ],
        };
        let radius = V::Length {
            value: 10.0,
            unit: LengthUnit::Px,
        };
        let half = |from: &V, to: &V| value_at(P::BackdropBlur, from, to, 0.5);
        assert_eq!(half(&radius, &list(30.0, 1.8)), list(20.0, 1.4));
        assert_eq!(half(&list(30.0, 1.8), &radius), list(20.0, 1.4));
    }

    #[test]
    fn values_stop_at_what_the_property_takes() {
        let number = |value| V::Number { value };
        assert_eq!(
            value_at(P::Opacity, &number(0.0), &number(1.0), 1.3),
            number(1.0)
        );
        assert_eq!(
            value_at(P::ZIndex, &number(0.0), &number(5.0), 0.5),
            number(3.0)
        );
        let ratio = value_at(P::AspectRatio, &number(1.0), &number(4.0), 0.5);
        let V::Number { value } = ratio else {
            panic!("a number");
        };
        assert!((value - 2.0).abs() < 1e-12);
        let px = |value| V::Length {
            value,
            unit: LengthUnit::Px,
        };
        assert_eq!(value_at(P::Width, &px(10.0), &px(0.0), 1.5), px(0.0));
        assert_eq!(value_at(P::Left, &px(10.0), &px(0.0), 1.5), px(-5.0));
        assert_eq!(
            value_at(P::Width, &keyword("auto"), &px(4.0), 0.4),
            keyword("auto")
        );
    }

    #[test]
    fn composition_adds_to_the_value_below() {
        let px = |value| V::Length {
            value,
            unit: LengthUnit::Px,
        };
        let sum = |how| compose(P::Left, &px(10.0), &px(5.0), how);
        assert_eq!(sum(AnimationComposition::Replace), Blend::Value(px(5.0)));
        assert_eq!(sum(AnimationComposition::Add), Blend::Value(px(15.0)));
        assert_eq!(
            sum(AnimationComposition::Accumulate),
            Blend::Value(px(15.0))
        );
    }

    #[test]
    fn an_unresolved_end_is_reported() {
        let unknown = V::Unresolved {
            text: "var(--x)".into(),
            reason: "unknown".into(),
            refinement: None,
        };
        let result = interpolate(
            P::Opacity,
            &unknown,
            &V::Number { value: 1.0 },
            0.5,
            Rules::default(),
        );
        assert!(matches!(result, Blend::Unsupported(_)));
    }

    #[test]
    fn a_script_level_is_whole_and_may_be_negative() {
        let level = |value: f64| V::Number { value };
        for (p, expected) in [(0.25, 1.0), (0.5, 0.0), (1.0, -2.0)] {
            let between = value_at(P::MathDepth, &level(2.0), &level(-2.0), p);
            assert_eq!(between, level(expected));
        }
    }
}
