//! `<position>`: a fraction of the free space on each axis plus an offset.

use crate::css_text::words;
use crate::length_sum::length;
use dui_core::source_model as m;

pub(crate) fn center_position() -> m::FillPosition {
    m::FillPosition {
        x: m::FillAxisPosition {
            alignment: 0.5,
            offset: None,
        },
        y: m::FillAxisPosition {
            alignment: 0.5,
            offset: None,
        },
    }
}

pub fn parse_position(raw: &str) -> Option<m::FillPosition> {
    // CSS keywords and units are ASCII case-insensitive. Position components contain no
    // case-sensitive identifiers or strings, so normalize each component once.
    let ws = words(raw)
        .into_iter()
        .map(|word| word.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let keyword_axis = |word: &str, horizontal: bool| -> Option<m::FillAxisPosition> {
        let alignment = match (word, horizontal) {
            ("left", true) | ("top", false) => 0.0,
            ("right", true) | ("bottom", false) => 1.0,
            ("center", _) => 0.5,
            _ => return None,
        };
        Some(m::FillAxisPosition {
            alignment,
            offset: None,
        })
    };
    let axis = |word: &str, horizontal: bool| -> Option<m::FillAxisPosition> {
        keyword_axis(word, horizontal).or_else(|| percentage_and_length(word))
    };
    let center = || m::FillAxisPosition {
        alignment: 0.5,
        offset: None,
    };
    let horizontal_keyword = |word: &str| matches!(word, "left" | "right" | "center");
    let vertical_keyword = |word: &str| matches!(word, "top" | "bottom" | "center");
    match ws.as_slice() {
        [one] => {
            let one = one.as_str();
            // CSS Backgrounds 3 §2.6 keeps the historical one-keyword form: a vertical
            // keyword supplies the vertical axis and the omitted horizontal axis is center.
            if matches!(one, "top" | "bottom") {
                Some(m::FillPosition {
                    x: center(),
                    y: keyword_axis(one, false)?,
                })
            } else {
                Some(m::FillPosition {
                    x: axis(one, true)?,
                    y: center(),
                })
            }
        }
        [first, second] => {
            let first = first.as_str();
            let second = second.as_str();
            // The keyword-only production is unordered (`&&` in the CSS Values
            // `<position>` grammar), so `bottom right` and `right bottom` are the
            // same position. Ambiguous centers backtrack onto the opposite axes.
            let first_is_keyword = horizontal_keyword(first) || vertical_keyword(first);
            let second_is_keyword = horizontal_keyword(second) || vertical_keyword(second);
            if first_is_keyword && second_is_keyword {
                if horizontal_keyword(first) && vertical_keyword(second) {
                    return Some(m::FillPosition {
                        x: keyword_axis(first, true)?,
                        y: keyword_axis(second, false)?,
                    });
                }
                if vertical_keyword(first) && horizontal_keyword(second) {
                    return Some(m::FillPosition {
                        x: keyword_axis(second, true)?,
                        y: keyword_axis(first, false)?,
                    });
                }
                return None;
            }
            Some(m::FillPosition {
                x: axis(first, true)?,
                y: axis(second, false)?,
            })
        }
        // Edge-offset forms such as `right 10px bottom 20px` are normalized into
        // alignment+offset. Generic `<position>` accepts the two axis pairs in either order
        // and explicitly rejects the three-value background-position legacy form.
        [a, b, c, d] => {
            let edge_axis = |edge: &str, offset: &str, horizontal: bool| {
                let positive = if horizontal {
                    edge == "right"
                } else {
                    edge == "bottom"
                };
                if horizontal {
                    if !matches!(edge, "left" | "right") {
                        return None;
                    }
                } else if !matches!(edge, "top" | "bottom") {
                    return None;
                }
                let mut axis = percentage_and_length(offset)?;
                if positive {
                    // Measured from the far edge: the complement of the same position.
                    axis.alignment = 1.0 - axis.alignment;
                    axis.offset = (axis.offset).map(|offset| offset.map(|value| -value));
                }
                Some(axis)
            };
            let pair = |edge: &str, offset: &str| {
                edge_axis(edge, offset, true)
                    .map(|axis| (true, axis))
                    .or_else(|| edge_axis(edge, offset, false).map(|axis| (false, axis)))
            };
            let (first_horizontal, first) = pair(a, b)?;
            let (second_horizontal, second) = pair(c, d)?;
            if first_horizontal == second_horizontal {
                return None;
            }
            let (x, y) = if first_horizontal {
                (first, second)
            } else {
                (second, first)
            };
            Some(m::FillPosition { x, y })
        }
        _ => None,
    }
}

/// The percentage of a length is an alignment, the rest of it an offset.
fn percentage_and_length(raw: &str) -> Option<m::FillAxisPosition> {
    let length = length(raw)?;
    let (percent, rest): (Vec<_>, Vec<_>) =
        (length.terms().iter().cloned()).partition(|term| term.unit == m::LengthUnit::Percent);
    Some(m::FillAxisPosition {
        alignment: percent.iter().map(|term| term.value).sum::<f64>() / 100.0,
        offset: (!rest.is_empty()).then(|| m::LengthSum::of(rest)),
    })
}
