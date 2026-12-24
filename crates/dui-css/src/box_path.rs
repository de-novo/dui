//! CSS Shapes 2 [`shape()`](https://drafts.csswg.org/css-shapes-2/#shape-function) as a
//! `boxPath` clip shape: `shape( <fill-rule>? from <x> <y>, <command># )` with absolute
//! commands whose coordinates are lengths or percentages of the reference box.
//!
//! Read: `move to`, `line to`, `hline to`, `vline to`, `curve to … with … [/ …]`, `arc to …
//! of <r> [<r>] [cw | ccw] [large | small] [rotate <angle>]` and `close`. Relative `by`
//! commands, keyword positions and `smooth` stay unread (the value is then not a shape the
//! model holds), because their end points add lengths of different units.

use dui_core::source_model::{self as m, BoxPathSegment as S, LengthSum};

use crate::length_sum::length;

/// The point a command ends at, kept to start the next one.
type Point = (LengthSum, LengthSum);

/// Parse the inside of `shape( … )`.
pub(crate) fn box_path(inner: &str) -> Option<m::ClipShape> {
    let parts = crate::evaluation::split_top_level(inner, ',')?;
    let (first, commands) = parts.split_first()?;
    let mut words = crate::value::css_components(first)?;
    let fill_rule = match words.first().map(|word| word.to_ascii_lowercase()) {
        Some(word) if word == "nonzero" || word == "evenodd" => {
            words.remove(0);
            Some(if word == "evenodd" {
                m::ClipShapeFillRule::Evenodd
            } else {
                m::ClipShapeFillRule::Nonzero
            })
        }
        _ => None,
    };
    let ["from", x, y] = words.as_slice() else {
        return None;
    };
    let mut at: Point = (length(x)?, length(y)?);
    let mut start = at.clone();
    let mut segments = vec![S::Move {
        x: at.0.clone(),
        y: at.1.clone(),
    }];
    if commands.is_empty() {
        return None;
    }
    for command in commands {
        let words = crate::value::css_components(command)?;
        let segment = self::command(&words, &at)?;
        match &segment {
            S::Move { x, y } => {
                at = (x.clone(), y.clone());
                start = at.clone();
            }
            S::Close => at = start.clone(),
            S::Line { x, y }
            | S::Cubic { x, y, .. }
            | S::Quadratic { x, y, .. }
            | S::Arc { x, y, .. } => at = (x.clone(), y.clone()),
        }
        segments.push(segment);
    }
    Some(m::ClipShape::BoxPath(m::ClipShapeBoxPath {
        box_path: m::BoxPathShape {
            segments,
            fill_rule,
        },
    }))
}

fn command(words: &[&str], at: &Point) -> Option<S> {
    let lower: Vec<String> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
    let lower: Vec<&str> = lower.iter().map(String::as_str).collect();
    Some(match lower.as_slice() {
        ["close"] => S::Close,
        ["move", "to", x, y] => S::Move {
            x: length(x)?,
            y: length(y)?,
        },
        ["line", "to", x, y] => S::Line {
            x: length(x)?,
            y: length(y)?,
        },
        ["hline", "to", x] => S::Line {
            x: length(x)?,
            y: at.1.clone(),
        },
        ["vline", "to", y] => S::Line {
            x: at.0.clone(),
            y: length(y)?,
        },
        ["curve", "to", x, y, "with", x1, y1] => S::Quadratic {
            x1: length(x1)?,
            y1: length(y1)?,
            x: length(x)?,
            y: length(y)?,
        },
        ["curve", "to", x, y, "with", x1, y1, "/", x2, y2] => S::Cubic {
            x1: length(x1)?,
            y1: length(y1)?,
            x2: length(x2)?,
            y2: length(y2)?,
            x: length(x)?,
            y: length(y)?,
        },
        ["arc", "to", x, y, rest @ ..] => arc(length(x)?, length(y)?, rest)?,
        _ => return None,
    })
}

/// `of <r> [<r>]` with the sweep, size and rotation words in any order. One radius of a
/// percentage is not read: the draft resolves it against a diagonal-like basis that the
/// model's per-axis percentages cannot hold.
fn arc(x: LengthSum, y: LengthSum, words: &[&str]) -> Option<S> {
    let (mut radii, mut sweep, mut large, mut rotation) = (None, None, None, None);
    let mut at = 0;
    while at < words.len() {
        match words[at] {
            "of" => {
                let rx = length(words.get(at + 1)?)?;
                let ry = words.get(at + 2).and_then(|word| length(word));
                at += if ry.is_some() { 3 } else { 2 };
                if ry.is_none() && crate::length_sum::has_percentage(&rx) {
                    return None;
                }
                let ry = ry.unwrap_or_else(|| rx.clone());
                if radii.replace((rx, ry)).is_some() {
                    return None;
                }
                continue;
            }
            "cw" | "ccw" if sweep.is_none() => sweep = Some(words[at] == "cw"),
            "large" | "small" if large.is_none() => large = Some(words[at] == "large"),
            "rotate" if rotation.is_none() => {
                rotation = Some(crate::value::angle_or_zero(words.get(at + 1)?)?);
                at += 1;
            }
            _ => return None,
        }
        at += 1;
    }
    let (rx, ry) = radii?;
    Some(S::Arc {
        rx,
        ry,
        rotation: rotation.unwrap_or(0.0),
        large_arc: large.unwrap_or(false),
        sweep: sweep.unwrap_or(false),
        x,
        y,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(value: f64) -> LengthSum {
        LengthSum::Length(m::Length {
            value,
            unit: m::LengthUnit::Px,
        })
    }

    fn pct(value: f64) -> LengthSum {
        LengthSum::Length(m::Length {
            value,
            unit: m::LengthUnit::Percent,
        })
    }

    fn segments(inner: &str) -> Option<(Vec<S>, Option<m::ClipShapeFillRule>)> {
        match box_path(inner)? {
            m::ClipShape::BoxPath(path) => Some((path.box_path.segments, path.box_path.fill_rule)),
            _ => None,
        }
    }

    #[test]
    fn absolute_commands_keep_their_lengths_and_percentages() {
        let (path, rule) = segments(
            "evenodd from 50% 0px, line to 100% 50%, hline to 0%, vline to 10px, \
             curve to 20px 30px with 0px 30px, arc to 50% 0px of 10px 20% cw large rotate 90deg, close",
        )
        .expect("shape");
        assert_eq!(rule, Some(m::ClipShapeFillRule::Evenodd));
        assert_eq!(
            path[0],
            S::Move {
                x: pct(50.0),
                y: px(0.0)
            }
        );
        assert_eq!(
            path[2],
            S::Line {
                x: pct(0.0),
                y: pct(50.0)
            }
        );
        assert_eq!(
            path[3],
            S::Line {
                x: pct(0.0),
                y: px(10.0)
            }
        );
        assert_eq!(
            path[4],
            S::Quadratic {
                x1: px(0.0),
                y1: px(30.0),
                x: px(20.0),
                y: px(30.0)
            }
        );
        assert_eq!(
            path[5],
            S::Arc {
                rx: px(10.0),
                ry: pct(20.0),
                rotation: 90.0,
                large_arc: true,
                sweep: true,
                x: pct(50.0),
                y: px(0.0)
            }
        );
        assert_eq!(path[6], S::Close);
    }

    #[test]
    fn relative_and_keyword_commands_are_not_read() {
        assert_eq!(segments("from 0 0, line by 10px 10px"), None);
        assert_eq!(segments("from left top, line to 10px 10px"), None);
        assert_eq!(segments("from 0 0, arc to 10px 0 of 50%"), None);
        assert_eq!(segments("from 0 0"), None);
    }
}
