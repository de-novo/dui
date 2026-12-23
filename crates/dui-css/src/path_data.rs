//! SVG path data and the shape a quoted path draws.

use crate::svg_number::SvgNumbers;
use dui_core::source_model as m;

/// The shape of a quoted path.
pub(crate) fn path_shape(
    inner: &str,
    fill_rule: Option<m::ClipShapeFillRule>,
) -> Option<m::ClipShape> {
    let inner = inner.trim();
    let quote = inner.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let data = inner.strip_prefix(quote)?.strip_suffix(quote)?;
    Some(m::ClipShape::Path(m::ClipShapePath {
        path: m::ClipShapePathShape {
            segments: path_data(&crate::syntax::unescape_css(data))?,
            fill_rule,
        },
    }))
}

/// SVG 2 path data (SVG 2 §9.3.9) as absolute segments. Invalid and empty data is `None`:
/// CSS Shapes 1 §3.1 makes the whole function invalid then.
pub fn path_data(data: &str) -> Option<Vec<m::PathSegment>> {
    let mut reader = SvgNumbers::new(data);
    let mut segments = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    let (mut start_x, mut start_y) = (0.0, 0.0);
    // The control point a smooth curve reflects, with whether it was cubic.
    let mut last_control: Option<(f64, f64, bool)> = None;
    let mut command = None;
    loop {
        // The separator after a number is already read; none may follow a close command.
        reader.skip_whitespace();
        if reader.done() {
            break;
        }
        let letter = match reader.peek() {
            Some(byte) if byte.is_ascii_alphabetic() => {
                reader.eat(byte);
                byte
            }
            // A number repeats the previous command; after a move it is a line.
            Some(_) => match command {
                Some(b'M') => b'L',
                Some(b'm') => b'l',
                Some(b'Z' | b'z') | None => return None,
                Some(previous) => previous,
            },
            None => break,
        };
        if command.is_none() && !matches!(letter, b'M' | b'm') {
            return None;
        }
        let relative = letter.is_ascii_lowercase();
        let (base_x, base_y) = if relative { (x, y) } else { (0.0, 0.0) };
        let mut control = None;
        match letter.to_ascii_uppercase() {
            b'M' => {
                let (nx, ny) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Move { x: nx, y: ny });
                (x, y, start_x, start_y) = (nx, ny, nx, ny);
            }
            b'L' => {
                (x, y) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Line { x, y });
            }
            b'H' => {
                x = base_x + path_number(&mut reader)?;
                segments.push(m::PathSegment::Line { x, y });
            }
            b'V' => {
                y = base_y + path_number(&mut reader)?;
                segments.push(m::PathSegment::Line { x, y });
            }
            b'C' | b'S' => {
                let (x1, y1) = if letter.eq_ignore_ascii_case(&b'C') {
                    (
                        base_x + path_number(&mut reader)?,
                        base_y + path_number(&mut reader)?,
                    )
                } else {
                    match last_control {
                        Some((cx, cy, true)) => (2.0 * x - cx, 2.0 * y - cy),
                        Some((_, _, false)) | None => (x, y),
                    }
                };
                let (x2, y2) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                (x, y) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                });
                control = Some((x2, y2, true));
            }
            b'Q' | b'T' => {
                let (x1, y1) = if letter.eq_ignore_ascii_case(&b'Q') {
                    (
                        base_x + path_number(&mut reader)?,
                        base_y + path_number(&mut reader)?,
                    )
                } else {
                    match last_control {
                        Some((cx, cy, false)) => (2.0 * x - cx, 2.0 * y - cy),
                        Some((_, _, true)) | None => (x, y),
                    }
                };
                (x, y) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                segments.push(m::PathSegment::Quadratic { x1, y1, x, y });
                control = Some((x1, y1, false));
            }
            b'A' => {
                let rx = path_number(&mut reader)?.abs();
                let ry = path_number(&mut reader)?.abs();
                let rotation = path_number(&mut reader)?;
                let large_arc = path_flag(&mut reader)?;
                let sweep = path_flag(&mut reader)?;
                let (nx, ny) = (
                    base_x + path_number(&mut reader)?,
                    base_y + path_number(&mut reader)?,
                );
                // SVG 2 §9.5.1: an arc to its own start point is omitted, and one with a
                // zero radius is a straight line.
                if (nx, ny) != (x, y) {
                    segments.push(if rx == 0.0 || ry == 0.0 {
                        m::PathSegment::Line { x: nx, y: ny }
                    } else {
                        m::PathSegment::Arc {
                            rx,
                            ry,
                            rotation,
                            large_arc,
                            sweep,
                            x: nx,
                            y: ny,
                        }
                    });
                }
                (x, y) = (nx, ny);
            }
            b'Z' => {
                segments.push(m::PathSegment::Close);
                (x, y) = (start_x, start_y);
            }
            _ => return None,
        }
        last_control = control;
        command = Some(letter);
    }
    if segments.is_empty() {
        return None;
    }
    segments
        .iter()
        .all(|segment| {
            m::path_segment_numbers(segment)
                .iter()
                .all(|(_, value)| value.is_finite())
        })
        .then_some(segments)
}

/// One path number and the separator after it: whitespace with at most one comma.
fn path_number(reader: &mut SvgNumbers<'_>) -> Option<f64> {
    reader.skip_whitespace();
    let number = reader.number()?;
    reader.separator();
    Some(number)
}

/// One arc flag, which needs no separator after it.
fn path_flag(reader: &mut SvgNumbers<'_>) -> Option<bool> {
    reader.skip_whitespace();
    let flag = if reader.eat(b'0') {
        false
    } else if reader.eat(b'1') {
        true
    } else {
        return None;
    };
    reader.separator();
    Some(flag)
}
