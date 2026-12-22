//! The object bounding box of path data.

use super::{
    geometry::SvgRect,
    path_extrema::{EndpointArc, PathExtrema},
    path_tokens::PathTokens,
};

/// Object bounding box of a path for the full SVG 2 path command grammar (`M/m`, `L/l`,
/// `H/h`, `V/v`, `C/c`, `S/s`, `Q/q`, `T/t`, `A/a`, `Z/z`). Cubic, quadratic and
/// elliptical-arc extrema are solved exactly rather than approximated from control points or
/// tessellation (SVG 2 §15.5: control points alone are not the bbox).
pub(super) fn svg_path_object_bbox(data: &str) -> Result<Option<SvgRect>, String> {
    let mut tokens = PathTokens::read(data)?;
    let mut pen = Pen::default();
    let mut command = None;
    while !tokens.at_end() {
        command = tokens.command().or(command);
        let Some(current) = command else {
            return Err("SVG path data has values outside a command".to_owned());
        };
        command = pen.draw(current, &mut tokens)?;
    }
    let bare_moveto = |(x, y)| SvgRect {
        x,
        y,
        width: 0.0,
        height: 0.0,
    };
    Ok(pen
        .drawn
        .bounds()?
        .or_else(|| pen.last_moveto.map(bare_moveto)))
}

/// The drawing position while the commands of a path are followed.
#[derive(Default)]
struct Pen {
    drawn: PathExtrema,
    at: (f64, f64),
    /// Where the subpath began, to which `Z` returns.
    start: (f64, f64),
    last_moveto: Option<(f64, f64)>,
    /// The last control point of the previous command, if it drew a cubic curve.
    cubic_control: Option<(f64, f64)>,
    /// The control point of the previous command, if it drew a quadratic curve.
    quadratic_control: Option<(f64, f64)>,
}

impl Pen {
    /// Follows one command; returns the one that further values belong to.
    fn draw(&mut self, command: char, tokens: &mut PathTokens) -> Result<Option<char>, String> {
        let relative = command.is_ascii_lowercase();
        let origin = relative.then_some(self.at);
        let mut next = Some(command);
        let (mut cubic, mut quadratic) = (None, None);
        match command.to_ascii_uppercase() {
            'Z' => {
                self.line_to(self.start)?;
                next = None;
            }
            'M' => {
                self.at = tokens.point(origin)?;
                self.start = self.at;
                self.last_moveto = Some(self.at);
                next = Some(if relative { 'l' } else { 'L' });
            }
            'L' => {
                let end = tokens.point(origin)?;
                self.line_to(end)?;
            }
            'H' => {
                let dx = tokens.number()?;
                self.line_to((origin.map_or(dx, |(x, _)| x + dx), self.at.1))?;
            }
            'V' => {
                let dy = tokens.number()?;
                self.line_to((self.at.0, origin.map_or(dy, |(_, y)| y + dy)))?;
            }
            curve @ ('C' | 'S') => {
                let first = match curve {
                    'S' => self.mirrored(self.cubic_control),
                    _ => tokens.point(origin)?,
                };
                let second = tokens.point(origin)?;
                let end = tokens.point(origin)?;
                self.drawn.cubic([self.at, first, second, end])?;
                self.at = end;
                cubic = Some(second);
            }
            curve @ ('Q' | 'T') => {
                let control = match curve {
                    'T' => self.mirrored(self.quadratic_control),
                    _ => tokens.point(origin)?,
                };
                let end = tokens.point(origin)?;
                self.drawn.quadratic([self.at, control, end])?;
                self.at = end;
                quadratic = Some(control);
            }
            'A' => {
                let arc = EndpointArc {
                    from: self.at,
                    radii: (tokens.number()?, tokens.number()?),
                    rotation: tokens.number()?,
                    large_arc: tokens.arc_flag()?,
                    sweep: tokens.arc_flag()?,
                    to: tokens.point(origin)?,
                };
                self.drawn.arc(arc)?;
                self.at = arc.to;
            }
            upper => return Err(format!("SVG path command {upper} is unsupported")),
        }
        self.cubic_control = cubic;
        self.quadratic_control = quadratic;
        Ok(next)
    }

    fn line_to(&mut self, end: (f64, f64)) -> Result<(), String> {
        self.drawn.line(self.at, end)?;
        self.at = end;
        Ok(())
    }

    /// The control point of a smooth curve: the last one mirrored at the current point.
    fn mirrored(&self, control: Option<(f64, f64)>) -> (f64, f64) {
        let (x, y) = self.at;
        control.map_or((x, y), |(px, py)| (2.0 * x - px, 2.0 * y - py))
    }
}

#[cfg(test)]
mod tests {
    use super::svg_path_object_bbox;
    use crate::layout_reads::svg::geometry::SvgRect;

    #[test]
    fn svg_path_bare_moveto_subpaths_match_chrome() {
        assert_eq!(
            svg_path_object_bbox("M10 10 M50 60 L70 80").expect("leading bare M"),
            Some(SvgRect {
                x: 50.0,
                y: 60.0,
                width: 20.0,
                height: 20.0,
            })
        );
        assert_eq!(
            svg_path_object_bbox("M10 10 L20 20 M90 90").expect("trailing bare M"),
            Some(SvgRect {
                x: 10.0,
                y: 10.0,
                width: 10.0,
                height: 10.0,
            })
        );
        assert_eq!(
            svg_path_object_bbox("M10 10 M90 90").expect("only bare M"),
            Some(SvgRect {
                x: 90.0,
                y: 90.0,
                width: 0.0,
                height: 0.0,
            })
        );
    }
}
