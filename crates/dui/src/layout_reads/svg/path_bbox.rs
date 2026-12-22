//! The object bounding box of path data.

use super::geometry::SvgRect;

fn cubic_at(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let mt = 1.0 - t;
    mt * mt * mt * p0 + 3.0 * mt * mt * t * p1 + 3.0 * mt * t * t * p2 + t * t * t * p3
}

fn quad_at(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    let mt = 1.0 - t;
    mt * mt * p0 + 2.0 * mt * t * p1 + t * t * p2
}

fn push_point(points: &mut Vec<(f64, f64)>, x: f64, y: f64) -> Result<(), String> {
    if !x.is_finite() || !y.is_finite() {
        return Err("SVG path coordinates are not finite".to_owned());
    }
    points.push((x, y));
    Ok(())
}

/// Object bounding box of a path for the full SVG 2 path command grammar (`M/m`, `L/l`,
/// `H/h`, `V/v`, `C/c`, `S/s`, `Q/q`, `T/t`, `A/a`, `Z/z`). Cubic, quadratic and
/// elliptical-arc extrema are solved exactly rather than approximated from control points or
/// tessellation (SVG 2 §15.5: control points alone are not the bbox).
pub(super) fn svg_path_object_bbox(data: &str) -> Result<Option<SvgRect>, String> {
    #[derive(Clone, Debug)]
    enum Token {
        Command(char),
        Number(f64),
        ArcFlag(bool),
    }
    let chars: Vec<char> = data.chars().collect();
    let scan_number = |start: usize| -> Result<(String, usize), String> {
        let mut index = start;
        if matches!(chars.get(index), Some('+' | '-')) {
            index += 1;
        }
        let mut digits = 0usize;
        while chars.get(index).is_some_and(|ch| ch.is_ascii_digit()) {
            index += 1;
            digits += 1;
        }
        if chars.get(index) == Some(&'.') {
            index += 1;
            while chars.get(index).is_some_and(|ch| ch.is_ascii_digit()) {
                index += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return Err("SVG path data contains an invalid number".to_owned());
        }
        if matches!(chars.get(index), Some('e' | 'E')) {
            let exponent = index;
            index += 1;
            if matches!(chars.get(index), Some('+' | '-')) {
                index += 1;
            }
            let exponent_digits = index;
            while chars.get(index).is_some_and(|ch| ch.is_ascii_digit()) {
                index += 1;
            }
            if index == exponent_digits {
                return Err("SVG path data contains an invalid number".to_owned());
            }
            debug_assert!(index > exponent);
        }
        Ok((chars[start..index].iter().collect(), index))
    };
    let mut tokens = Vec::new();
    let mut char_index = 0usize;
    let mut arc_parameter = None;
    while char_index < chars.len() {
        let ch = chars[char_index];
        if ch.is_whitespace() || ch == ',' {
            char_index += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            arc_parameter = matches!(ch, 'A' | 'a').then_some(0_u8);
            tokens.push(Token::Command(ch));
            char_index += 1;
            continue;
        }
        if ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.') {
            // Each seven-parameter arc has two single-character flags. Split
            // them before scanning a number: even its exponent belongs only
            // to the coordinate that follows the flags.
            if let Some(parameter) = &mut arc_parameter {
                let flag = matches!(*parameter, 3 | 4);
                *parameter = (*parameter + 1) % 7;
                if flag {
                    if !matches!(ch, '0' | '1') {
                        return Err("SVG elliptical arc flag is not 0 or 1".to_owned());
                    }
                    tokens.push(Token::ArcFlag(ch == '1'));
                    char_index += 1;
                    continue;
                }
            }
            let (text, next) = scan_number(char_index)?;
            let number = text
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| "SVG path data contains an invalid number".to_owned())?;
            tokens.push(Token::Number(number));
            char_index = next;
        } else {
            return Err("SVG path data contains an unsupported character".to_owned());
        }
    }
    // SVG 2 §9.3.9: path data must begin with a moveto. Anything else is an error whose
    // partial rendering is not modeled here.
    if !matches!(tokens.first(), None | Some(Token::Command('M' | 'm'))) {
        return Err("SVG path data does not begin with a moveto".to_owned());
    }
    fn number(tokens: &[Token], index: &mut usize) -> Result<f64, String> {
        if let Some(Token::Number(value)) = tokens.get(*index) {
            *index += 1;
            Ok(*value)
        } else {
            Err("SVG path data ended inside a command".to_owned())
        }
    }
    fn pair(
        tokens: &[Token],
        index: &mut usize,
        x: f64,
        y: f64,
        relative: bool,
    ) -> Result<(f64, f64), String> {
        let dx = number(tokens, index)?;
        let dy = number(tokens, index)?;
        let out = if relative { (x + dx, y + dy) } else { (dx, dy) };
        if !out.0.is_finite() || !out.1.is_finite() {
            return Err("SVG path coordinates are not finite".to_owned());
        }
        Ok(out)
    }
    fn cubic_parameters(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
        let a = 3.0 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3);
        let b = 6.0 * (p0 - 2.0 * p1 + p2);
        let c = 3.0 * (p1 - p0);
        let mut roots = Vec::new();
        if a.abs() < 1e-12 {
            if b.abs() > 1e-12 {
                roots.push(-c / b);
            }
        } else {
            let discriminant = b * b - 4.0 * a * c;
            if discriminant >= 0.0 {
                let root = discriminant.sqrt();
                roots.push((-b + root) / (2.0 * a));
                roots.push((-b - root) / (2.0 * a));
            }
        }
        roots.into_iter().filter(|t| *t > 0.0 && *t < 1.0).collect()
    }
    fn push_cubic(
        points: &mut Vec<(f64, f64)>,
        (x0, y0): (f64, f64),
        (x1, y1): (f64, f64),
        (x2, y2): (f64, f64),
        (x3, y3): (f64, f64),
    ) -> Result<(), String> {
        push_point(points, x0, y0)?;
        push_point(points, x3, y3)?;
        for t in cubic_parameters(x0, x1, x2, x3) {
            push_point(
                points,
                cubic_at(x0, x1, x2, x3, t),
                cubic_at(y0, y1, y2, y3, t),
            )?;
        }
        for t in cubic_parameters(y0, y1, y2, y3) {
            push_point(
                points,
                cubic_at(x0, x1, x2, x3, t),
                cubic_at(y0, y1, y2, y3, t),
            )?;
        }
        Ok(())
    }
    fn push_quadratic(
        points: &mut Vec<(f64, f64)>,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    ) -> Result<(), String> {
        push_point(points, x0, y0)?;
        push_point(points, x2, y2)?;
        for (p0, p1, p2) in [(x0, x1, x2), (y0, y1, y2)] {
            let denominator = p0 - 2.0 * p1 + p2;
            if denominator.abs() <= 1e-12 {
                continue;
            }
            let t = (p0 - p1) / denominator;
            if t > 0.0 && t < 1.0 {
                push_point(points, quad_at(x0, x1, x2, t), quad_at(y0, y1, y2, t))?;
            }
        }
        Ok(())
    }

    fn arc_flag(tokens: &[Token], index: &mut usize) -> Result<bool, String> {
        let Some(Token::ArcFlag(flag)) = tokens.get(*index) else {
            return Err("SVG path data ended inside an arc command".to_owned());
        };
        *index += 1;
        Ok(*flag)
    }

    fn arc_point(
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        cos_phi: f64,
        sin_phi: f64,
        theta: f64,
    ) -> (f64, f64) {
        (
            cx + rx * cos_phi * theta.cos() - ry * sin_phi * theta.sin(),
            cy + rx * sin_phi * theta.cos() + ry * cos_phi * theta.sin(),
        )
    }

    fn angle_on_arc(theta: f64, start: f64, delta: f64) -> bool {
        let turns = 2.0 * std::f64::consts::PI;
        if delta >= 0.0 {
            (theta - start).rem_euclid(turns) <= delta + 1e-12
        } else {
            (start - theta).rem_euclid(turns) <= -delta + 1e-12
        }
    }

    /// Endpoint parameterization and exact extrema of an elliptical arc (SVG 1.1 §F.6,
    /// SVG 2 §9.5.1). The center form makes the x/y extrema the rotated ellipse's axis
    /// angles; only extrema inside the signed sweep contribute to the object bbox.
    fn push_arc(
        points: &mut Vec<(f64, f64)>,
        (x0, y0): (f64, f64),
        (rx, ry): (f64, f64),
        rotation: f64,
        (large_arc, sweep): (bool, bool),
        (x1, y1): (f64, f64),
    ) -> Result<(), String> {
        if rx < 0.0 || ry < 0.0 {
            return Err("SVG elliptical arc has a negative radius".to_owned());
        }
        push_point(points, x0, y0)?;
        push_point(points, x1, y1)?;
        if (x0 - x1).abs() <= f64::EPSILON && (y0 - y1).abs() <= f64::EPSILON {
            return Ok(());
        }
        if rx == 0.0 || ry == 0.0 {
            return Ok(());
        }
        let phi = rotation.to_radians();
        let (sin_phi, cos_phi) = phi.sin_cos();
        let dx = (x0 - x1) / 2.0;
        let dy = (y0 - y1) / 2.0;
        let x1_prime = cos_phi * dx + sin_phi * dy;
        let y1_prime = -sin_phi * dx + cos_phi * dy;
        let mut rx = rx.abs();
        let mut ry = ry.abs();
        let lambda = x1_prime * x1_prime / (rx * rx) + y1_prime * y1_prime / (ry * ry);
        if lambda > 1.0 {
            let scale = lambda.sqrt();
            rx *= scale;
            ry *= scale;
        }
        let rx2 = rx * rx;
        let ry2 = ry * ry;
        let x1p2 = x1_prime * x1_prime;
        let y1p2 = y1_prime * y1_prime;
        let denominator = rx2 * y1p2 + ry2 * x1p2;
        if denominator <= 0.0 {
            return Ok(());
        }
        let numerator = rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2;
        let center_scale =
            if large_arc == sweep { -1.0 } else { 1.0 } * (numerator / denominator).max(0.0).sqrt();
        let cx_prime = center_scale * rx * y1_prime / ry;
        let cy_prime = -center_scale * ry * x1_prime / rx;
        let cx = cos_phi * cx_prime - sin_phi * cy_prime + (x0 + x1) / 2.0;
        let cy = sin_phi * cx_prime + cos_phi * cy_prime + (y0 + y1) / 2.0;
        let theta1 = ((y1_prime - cy_prime) / ry).atan2((x1_prime - cx_prime) / rx);
        let theta2 = ((-y1_prime - cy_prime) / ry).atan2((-x1_prime - cx_prime) / rx);
        let mut delta = theta2 - theta1;
        let turns = 2.0 * std::f64::consts::PI;
        if sweep && delta < 0.0 {
            delta += turns;
        } else if !sweep && delta > 0.0 {
            delta -= turns;
        }
        for theta in [
            (-ry * sin_phi).atan2(rx * cos_phi),
            (-ry * sin_phi).atan2(rx * cos_phi) + std::f64::consts::PI,
            (ry * cos_phi).atan2(rx * sin_phi),
            (ry * cos_phi).atan2(rx * sin_phi) + std::f64::consts::PI,
        ] {
            if angle_on_arc(theta, theta1, delta) {
                let (x, y) = arc_point(cx, cy, rx, ry, cos_phi, sin_phi, theta);
                push_point(points, x, y)?;
            }
        }
        Ok(())
    }

    let mut points = Vec::new();
    let mut last_moveto: Option<(f64, f64)> = None;
    let mut index = 0usize;
    let mut command: Option<char> = None;
    let mut x = 0.0;
    let mut y = 0.0;
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    let mut last_cubic_control: Option<(f64, f64)> = None;
    let mut last_quad_control: Option<(f64, f64)> = None;
    while index < tokens.len() {
        if let Some(Token::Command(next)) = tokens.get(index) {
            command = Some(*next);
            index += 1;
        }
        let Some(cmd) = command else {
            return Err("SVG path data has values outside a command".to_owned());
        };
        let relative = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        if upper == 'Z' {
            push_point(&mut points, x, y)?;
            x = start_x;
            y = start_y;
            push_point(&mut points, x, y)?;
            command = None;
            last_cubic_control = None;
            last_quad_control = None;
            continue;
        }
        match upper {
            'M' => {
                let (nx, ny) = pair(&tokens, &mut index, x, y, relative)?;
                x = nx;
                y = ny;
                start_x = x;
                start_y = y;
                last_moveto = Some((x, y));
                command = Some(if relative { 'l' } else { 'L' });
                last_cubic_control = None;
                last_quad_control = None;
            }
            'L' => {
                let (nx, ny) = pair(&tokens, &mut index, x, y, relative)?;
                push_point(&mut points, x, y)?;
                x = nx;
                y = ny;
                push_point(&mut points, x, y)?;
                command = Some(cmd);
                last_cubic_control = None;
                last_quad_control = None;
            }
            'H' => {
                let dx = number(&tokens, &mut index)?;
                push_point(&mut points, x, y)?;
                x = if relative { x + dx } else { dx };
                push_point(&mut points, x, y)?;
                command = Some(cmd);
                last_cubic_control = None;
                last_quad_control = None;
            }
            'V' => {
                let dy = number(&tokens, &mut index)?;
                push_point(&mut points, x, y)?;
                y = if relative { y + dy } else { dy };
                push_point(&mut points, x, y)?;
                command = Some(cmd);
                last_cubic_control = None;
                last_quad_control = None;
            }
            'C' | 'S' => {
                let first = if upper == 'S' {
                    last_cubic_control
                        .map(|(px, py)| (2.0 * x - px, 2.0 * y - py))
                        .unwrap_or((x, y))
                } else {
                    pair(&tokens, &mut index, x, y, relative)?
                };
                let second = pair(&tokens, &mut index, x, y, relative)?;
                let end = pair(&tokens, &mut index, x, y, relative)?;
                push_cubic(&mut points, (x, y), first, second, end)?;
                x = end.0;
                y = end.1;
                last_cubic_control = Some(second);
                last_quad_control = None;
                command = Some(cmd);
            }
            'Q' | 'T' => {
                let control = if upper == 'T' {
                    last_quad_control
                        .map(|(px, py)| (2.0 * x - px, 2.0 * y - py))
                        .unwrap_or((x, y))
                } else {
                    pair(&tokens, &mut index, x, y, relative)?
                };
                let end = pair(&tokens, &mut index, x, y, relative)?;
                push_quadratic(&mut points, x, y, control.0, control.1, end.0, end.1)?;
                x = end.0;
                y = end.1;
                last_quad_control = Some(control);
                last_cubic_control = None;
                command = Some(cmd);
            }
            'A' => {
                let rx = number(&tokens, &mut index)?;
                let ry = number(&tokens, &mut index)?;
                let rotation = number(&tokens, &mut index)?;
                let large_arc = arc_flag(&tokens, &mut index)?;
                let sweep = arc_flag(&tokens, &mut index)?;
                let end = pair(&tokens, &mut index, x, y, relative)?;
                push_arc(
                    &mut points,
                    (x, y),
                    (rx, ry),
                    rotation,
                    (large_arc, sweep),
                    end,
                )?;
                x = end.0;
                y = end.1;
                last_cubic_control = None;
                last_quad_control = None;
                command = Some(cmd);
            }
            _ => return Err(format!("SVG path command {upper} is unsupported")),
        }
    }
    if points.is_empty() {
        return Ok(last_moveto.map(|(mx, my)| SvgRect {
            x: mx,
            y: my,
            width: 0.0,
            height: 0.0,
        }));
    }
    let min_x = points
        .iter()
        .map(|point| point.0)
        .reduce(f64::min)
        .unwrap_or(0.0);
    let max_x = points
        .iter()
        .map(|point| point.0)
        .reduce(f64::max)
        .unwrap_or(0.0);
    let min_y = points
        .iter()
        .map(|point| point.1)
        .reduce(f64::min)
        .unwrap_or(0.0);
    let max_y = points
        .iter()
        .map(|point| point.1)
        .reduce(f64::max)
        .unwrap_or(0.0);
    let out = SvgRect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    };
    if !out.finite() {
        return Err("SVG path bounding box is not finite".to_owned());
    }
    Ok(Some(out))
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
