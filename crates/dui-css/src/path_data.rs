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
    let mut path = PathReader {
        numbers: SvgNumbers::new(data),
        segments: Vec::new(),
        x: 0.0,
        y: 0.0,
        start: (0.0, 0.0),
        last_control: None,
    };
    let mut command = None;
    loop {
        // The separator after a number is already read; none may follow a close command.
        path.numbers.skip_whitespace();
        if path.numbers.done() {
            break;
        }
        let letter = match path.numbers.peek() {
            Some(byte) if byte.is_ascii_alphabetic() => {
                path.numbers.eat(byte);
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
        path.last_control = path.read(letter)?;
        command = Some(letter);
    }
    let segments = path.segments;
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

/// The control point a smooth curve reflects, with whether it was cubic.
type Control = (f64, f64, bool);

struct PathReader<'a> {
    numbers: SvgNumbers<'a>,
    segments: Vec<m::PathSegment>,
    x: f64,
    y: f64,
    start: (f64, f64),
    last_control: Option<Control>,
}

impl PathReader<'_> {
    /// Reads the numbers of one command, and returns the control point it leaves.
    fn read(&mut self, letter: u8) -> Option<Option<Control>> {
        let base = if letter.is_ascii_lowercase() {
            (self.x, self.y)
        } else {
            (0.0, 0.0)
        };
        match letter.to_ascii_uppercase() {
            b'M' => {
                self.start = self.point(base)?;
                (self.x, self.y) = self.start;
                let (x, y) = self.start;
                self.segments.push(m::PathSegment::Move { x, y });
            }
            b'L' => {
                (self.x, self.y) = self.point(base)?;
                self.push_line();
            }
            b'H' => {
                self.x = base.0 + path_number(&mut self.numbers)?;
                self.push_line();
            }
            b'V' => {
                self.y = base.1 + path_number(&mut self.numbers)?;
                self.push_line();
            }
            upper @ (b'C' | b'S') => {
                let (x1, y1) = if upper == b'C' {
                    self.point(base)?
                } else {
                    self.reflected_control(true)
                };
                let (x2, y2) = self.point(base)?;
                let (x, y) = self.point(base)?;
                (self.x, self.y) = (x, y);
                self.segments.push(m::PathSegment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                });
                return Some(Some((x2, y2, true)));
            }
            upper @ (b'Q' | b'T') => {
                let (x1, y1) = if upper == b'Q' {
                    self.point(base)?
                } else {
                    self.reflected_control(false)
                };
                let (x, y) = self.point(base)?;
                (self.x, self.y) = (x, y);
                self.segments
                    .push(m::PathSegment::Quadratic { x1, y1, x, y });
                return Some(Some((x1, y1, false)));
            }
            b'A' => self.read_arc(base)?,
            b'Z' => {
                self.segments.push(m::PathSegment::Close);
                (self.x, self.y) = self.start;
            }
            _ => return None,
        }
        Some(None)
    }

    fn point(&mut self, base: (f64, f64)) -> Option<(f64, f64)> {
        let x = base.0 + path_number(&mut self.numbers)?;
        let y = base.1 + path_number(&mut self.numbers)?;
        Some((x, y))
    }

    fn push_line(&mut self) {
        let (x, y) = (self.x, self.y);
        self.segments.push(m::PathSegment::Line { x, y });
    }

    /// The first control point of a smooth curve. Only a curve of the same kind is reflected.
    fn reflected_control(&self, cubic: bool) -> (f64, f64) {
        match self.last_control {
            Some((x, y, was_cubic)) if was_cubic == cubic => (2.0 * self.x - x, 2.0 * self.y - y),
            Some(_) | None => (self.x, self.y),
        }
    }

    fn read_arc(&mut self, base: (f64, f64)) -> Option<()> {
        let rx = path_number(&mut self.numbers)?.abs();
        let ry = path_number(&mut self.numbers)?.abs();
        let rotation = path_number(&mut self.numbers)?;
        let large_arc = path_flag(&mut self.numbers)?;
        let sweep = path_flag(&mut self.numbers)?;
        let (x, y) = self.point(base)?;
        // SVG 2 §9.5.1: an arc to its own start point is omitted, and one with a
        // zero radius is a straight line.
        if (x, y) != (self.x, self.y) {
            self.segments.push(if rx == 0.0 || ry == 0.0 {
                m::PathSegment::Line { x, y }
            } else {
                m::PathSegment::Arc {
                    rx,
                    ry,
                    rotation,
                    large_arc,
                    sweep,
                    x,
                    y,
                }
            });
        }
        (self.x, self.y) = (x, y);
        Some(())
    }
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
