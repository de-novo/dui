//! The Canvas 2D frame the browserless runtime records (`data-dui-canvas-frame`) as the
//! model's `drawing`.
//!
//! The frame is a list of the context's calls; this module runs the context's state
//! machine of the HTML Standard over it (<https://html.spec.whatwg.org/multipage/canvas.html>):
//! fill and stroke styles, `globalAlpha`, line styles, dashes, text styles, the transform,
//! `save()`/`restore()` and the current path. Path points are transformed when they are
//! added, so a path built under another transform than the one it is painted with is
//! carried into the painting transform; an arc under two transforms is reported instead.
//! Every call or value the model cannot express becomes an `unsupported` command with
//! its name.

use super::canvas_compositing::Compositing;
use dui_core::source_model as sm;
use serde_json::Value;
use std::f64::consts::PI;

const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The drawing of a recorded frame, or why the frame is not one.
pub(super) fn drawing(frame: &Value) -> Result<sm::Drawing, String> {
    let size = |name: &str| {
        frame
            .get(name)
            .and_then(Value::as_f64)
            .filter(|side| *side >= 1.0)
            .ok_or_else(|| format!("the frame has no {name}"))
    };
    let (width, height) = (size("width")?, size("height")?);
    let calls = frame
        .get("commands")
        .and_then(Value::as_array)
        .ok_or("the frame has no commands")?;
    let mut context = Context::default();
    for call in calls {
        context.call(call)?;
    }
    Ok(sm::Drawing {
        source: sm::DrawingSource::Canvas2d,
        width,
        height,
        commands: context.commands,
        color_space: sm::DrawColorSpace::Srgb,
        replaces_element: None,
    })
}

#[derive(Clone)]
struct Style {
    fill: Result<sm::DrawPaintSource, String>,
    stroke: Result<sm::DrawPaintSource, String>,
    alpha: f64,
    line: sm::DrawStroke,
    font: Result<sm::DrawFont, String>,
    align: sm::DrawTextAlign,
    baseline: sm::DrawTextBaseline,
    right_to_left: bool,
    matrix: [f64; 6],
    /// A text style the model has no field for, by name, while it is not the initial one.
    text_unsupported: Option<String>,
    compositing: Compositing,
}

impl Default for Style {
    fn default() -> Self {
        let black = || {
            Ok(sm::DrawPaintSource::Color {
                color: "#000000ff".to_owned(),
            })
        };
        Style {
            fill: black(),
            stroke: black(),
            alpha: 1.0,
            line: sm::DrawStroke {
                width: 1.0,
                cap: sm::DrawLineCap::Butt,
                join: sm::DrawLineJoin::Miter,
                miter_limit: 10.0,
                dash: Vec::new(),
                dash_offset: 0.0,
            },
            font: font("10px sans-serif"),
            align: sm::DrawTextAlign::Start,
            baseline: sm::DrawTextBaseline::Alphabetic,
            right_to_left: false,
            matrix: IDENTITY,
            text_unsupported: None,
            compositing: Compositing::default(),
        }
    }
}

#[derive(Default)]
struct Context {
    commands: Vec<sm::DrawCommand>,
    style: Style,
    saved: Vec<Style>,
    path: Path,
    /// A `Path2D` between `path2D` and its `fillPath`, `strokePath` or `clipPath`.
    path2d: Option<Path>,
}

impl Context {
    fn call(&mut self, call: &Value) -> Result<(), String> {
        let items = call.as_array().ok_or("a frame command is not a list")?;
        let op = items
            .first()
            .and_then(Value::as_str)
            .ok_or("a frame command has no name")?;
        let args = &items[1..];
        let numbers: Vec<f64> = args.iter().filter_map(Value::as_f64).collect();
        if let Some(path) = self.path2d.take() {
            if let Some(paint @ ("fill" | "stroke" | "clip")) = op.strip_suffix("Path") {
                return self.paint_path(paint, &path, fill_rule(args));
            }
            // A Path2D is in the space of the transform it is painted with.
            let path = self.path2d.insert(path);
            return path.add(op, &numbers, None);
        }
        match op {
            "set" => self.set(args),
            "setTransform" => self.set_transform(&numbers),
            "setLineDash" => {
                // The HTML Standard: an odd list is repeated once.
                let mut dash = numbers.clone();
                if dash.len() % 2 == 1 {
                    dash.extend_from_slice(&numbers);
                }
                self.style.line.dash = dash;
                Ok(())
            }
            "gradient" => self.gradient(args),
            "save" => {
                self.saved.push(self.style.clone());
                self.commands.push(sm::DrawCommand::Save);
                Ok(())
            }
            "restore" => {
                if let Some(style) = self.saved.pop() {
                    self.style = style;
                    self.commands.push(sm::DrawCommand::Restore);
                }
                Ok(())
            }
            "beginPath" => {
                self.path = Path::default();
                Ok(())
            }
            "path2D" => {
                self.path2d = Some(Path::default());
                Ok(())
            }
            "fill" | "stroke" | "clip" => {
                let path = std::mem::take(&mut self.path);
                let result = self.paint_path(op, &path, fill_rule(args));
                self.path = path;
                result
            }
            "fillRect" | "strokeRect" | "clearRect" => self.rectangle(op, &numbers),
            "fillText" | "strokeText" => self.text(op, args, &numbers),
            "drawImage" => self.image(args, &numbers),
            _ => {
                let matrix = self.style.matrix;
                self.path.add(op, &numbers, Some(matrix))
            }
        }
    }

    fn set_transform(&mut self, numbers: &[f64]) -> Result<(), String> {
        let matrix: [f64; 6] = numbers
            .try_into()
            .map_err(|_| "setTransform needs six numbers".to_owned())?;
        self.style.matrix = matrix;
        self.commands.push(sm::DrawCommand::SetTransform { matrix });
        Ok(())
    }

    fn set(&mut self, args: &[Value]) -> Result<(), String> {
        let name = args
            .first()
            .and_then(Value::as_str)
            .ok_or("set has no name")?;
        let value = args.get(1).ok_or("set has no value")?;
        let text = value.as_str().unwrap_or_default();
        let number = value.as_f64();
        let style = &mut self.style;
        match (name, number) {
            ("fillStyle", _) => style.fill = color(text),
            ("strokeStyle", _) => style.stroke = color(text),
            ("globalAlpha", Some(alpha)) => style.alpha = alpha,
            ("lineWidth", Some(width)) => style.line.width = width,
            ("miterLimit", Some(limit)) => style.line.miter_limit = limit,
            ("lineDashOffset", Some(offset)) => style.line.dash_offset = offset,
            ("lineCap", _) => style.line.cap = line_cap(text)?,
            ("lineJoin", _) => style.line.join = line_join(text)?,
            ("font", _) => style.font = font(text),
            ("textAlign", _) => style.align = text_align(text)?,
            ("textBaseline", _) => style.baseline = text_baseline(text)?,
            // `inherit` takes the canvas element's direction, which is `ltr` unless the
            // page sets it; the frame does not record it.
            ("direction", _) => style.right_to_left = text == "rtl",
            ("letterSpacing" | "wordSpacing", _) => {
                style.text_unsupported = (text != "0px").then(|| name.to_owned());
            }
            // Smoothing changes how bitmaps are scaled, and kerning `auto` is `normal` for
            // canvas text.
            ("imageSmoothingEnabled" | "imageSmoothingQuality" | "fontKerning", _) => {}
            (other, _) if style.compositing.set(other, value) => {}
            (other, _) => self
                .commands
                .push(unsupported(other, "this canvas state is not modeled")),
        }
        Ok(())
    }

    fn gradient(&mut self, args: &[Value]) -> Result<(), String> {
        let [key, kind, coordinates, stops] = args else {
            return Err("a gradient needs a style, kind, coordinates and stops".into());
        };
        let numbers: Vec<f64> = coordinates
            .as_array()
            .map(|items| items.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        let stops = stops
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|stop| {
                        let offset = stop.get(0).and_then(Value::as_f64).unwrap_or_default();
                        let text = stop.get(1).and_then(Value::as_str).unwrap_or_default();
                        Ok(sm::DrawStop {
                            offset,
                            color: color_text(text)?,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()
            })
            .unwrap_or_else(|| Ok(Vec::new()));
        let source = stops.and_then(|stops| gradient(kind.as_str(), &numbers, stops));
        match key.as_str() {
            Some("fillStyle") => self.style.fill = source,
            Some("strokeStyle") => self.style.stroke = source,
            Some(_) | None => return Err("a gradient is for fillStyle or strokeStyle".into()),
        }
        Ok(())
    }

    fn paint(&mut self, stroke: bool) -> Option<sm::DrawPaint> {
        let (name, source) = if stroke {
            ("strokeStyle", &self.style.stroke)
        } else {
            ("fillStyle", &self.style.fill)
        };
        let (blend, shadow) = match self.style.compositing.paint() {
            Ok(look) => look,
            Err((name, reason)) => {
                self.commands.push(unsupported(name, &reason));
                return None;
            }
        };
        match source {
            Ok(source) => Some(sm::DrawPaint {
                source: source.clone(),
                opacity: self.style.alpha,
                blend,
                shadow,
                antialias: true,
                dither: false,
            }),
            Err(reason) => {
                let reason = reason.clone();
                self.commands.push(unsupported(name, &reason));
                None
            }
        }
    }

    fn paint_path(&mut self, op: &str, path: &Path, rule: sm::DrawFillRule) -> Result<(), String> {
        let Some(path) = path.in_space(self.style.matrix) else {
            self.commands.push(unsupported(
                op,
                "an arc of the path was added under another transform",
            ));
            return Ok(());
        };
        let command = match op {
            "fill" => self.paint(false).map(|paint| sm::DrawCommand::Fill {
                path,
                paint,
                fill_rule: rule,
            }),
            "stroke" => self.paint(true).map(|paint| sm::DrawCommand::Stroke {
                path,
                paint,
                stroke: self.style.line.clone(),
            }),
            "clip" => Some(sm::DrawCommand::Clip {
                path,
                fill_rule: rule,
            }),
            other => return Err(format!("{other} is not a path operation")),
        };
        self.commands.extend(command);
        Ok(())
    }

    fn rectangle(&mut self, op: &str, numbers: &[f64]) -> Result<(), String> {
        let [x, y, width, height] = *numbers else {
            return Err(format!("{op} needs four numbers"));
        };
        if op == "clearRect" {
            self.commands.push(sm::DrawCommand::Clear {
                x,
                y,
                width,
                height,
            });
            return Ok(());
        }
        let mut path = Path::default();
        path.add("rect", numbers, None)?;
        let paint = if op == "fillRect" { "fill" } else { "stroke" };
        self.paint_path(paint, &path, sm::DrawFillRule::Nonzero)
    }

    fn text(&mut self, op: &str, args: &[Value], numbers: &[f64]) -> Result<(), String> {
        let text = args
            .first()
            .and_then(Value::as_str)
            .ok_or("text has no string")?;
        let (x, y, max_width) = match *numbers {
            [x, y] => (x, y, None),
            [x, y, max_width] => (x, y, Some(max_width)),
            _ => return Err(format!("{op} needs a position")),
        };
        if let Some(name) = self.style.text_unsupported.clone() {
            self.commands
                .push(unsupported(&name, "canvas text spacing is not modeled"));
            return Ok(());
        }
        let font = match &self.style.font {
            Ok(font) => font.clone(),
            Err(reason) => {
                let reason = reason.clone();
                self.commands.push(unsupported("font", &reason));
                return Ok(());
            }
        };
        let stroke = op == "strokeText";
        let Some(paint) = self.paint(stroke) else {
            return Ok(());
        };
        self.commands.push(sm::DrawCommand::Text {
            text: text.to_owned(),
            x,
            y,
            font,
            align: self.style.align,
            baseline: self.style.baseline,
            right_to_left: self.style.right_to_left,
            paint,
            stroke: stroke.then(|| self.style.line.clone()),
            max_width,
            exact_positions: false,
        });
        Ok(())
    }

    /// `drawImage` of another recorded canvas. With a source rectangle the whole source is
    /// scaled so that the rectangle lands on the destination, clipped to the destination.
    fn image(&mut self, args: &[Value], numbers: &[f64]) -> Result<(), String> {
        let source = drawing(args.first().ok_or("drawImage has no source")?)?;
        let (sw, sh) = (source.width, source.height);
        let (crop, [dx, dy, dw, dh]) = match *numbers {
            [dx, dy] => (None, [dx, dy, sw, sh]),
            [dx, dy, dw, dh] => (None, [dx, dy, dw, dh]),
            [sx, sy, cw, ch, dx, dy, dw, dh] => (Some([sx, sy, cw, ch]), [dx, dy, dw, dh]),
            _ => return Err("drawImage needs 2, 4 or 8 numbers".into()),
        };
        let (x, y, width, height) = match crop {
            None => (dx, dy, dw, dh),
            Some([sx, sy, cw, ch]) => {
                let (scale_x, scale_y) = (dw / cw, dh / ch);
                (
                    dx - sx * scale_x,
                    dy - sy * scale_y,
                    sw * scale_x,
                    sh * scale_y,
                )
            }
        };
        let blend = match self.style.compositing.paint() {
            Ok((blend, None)) => blend,
            Ok((_, Some(_))) => {
                self.commands.push(unsupported(
                    "shadowColor",
                    "the shadow of an image is not modeled",
                ));
                return Ok(());
            }
            Err((name, reason)) => {
                self.commands.push(unsupported(name, &reason));
                return Ok(());
            }
        };
        let image = sm::DrawCommand::Image {
            image: sm::DrawImageSource::Drawing {
                drawing: Box::new(source),
                pixels_per_unit: None,
            },
            x,
            y,
            width: Some(width),
            height: Some(height),
            anchor: [0.0, 0.0],
            pixels_per_unit: 1.0,
            source_rect: None,
            interpolation: sm::DrawInterpolation::Low,
            opacity: self.style.alpha,
            blend,
        };
        if crop.is_none() {
            self.commands.push(image);
            return Ok(());
        }
        let mut clip = Path::default();
        clip.add("rect", &[dx, dy, dw, dh], None)?;
        self.commands.push(sm::DrawCommand::Save);
        self.commands.push(sm::DrawCommand::Clip {
            path: clip.in_space(self.style.matrix).unwrap_or_default(),
            fill_rule: sm::DrawFillRule::Nonzero,
        });
        self.commands.push(image);
        self.commands.push(sm::DrawCommand::Restore);
        Ok(())
    }
}

/// A path as it is built: each segment with the transform it was added under, or `None`
/// for the transform it is painted with.
#[derive(Clone, Default)]
struct Path {
    segments: Vec<(sm::DrawSegment, Option<[f64; 6]>)>,
    /// The last point and the first point of the subpath, in the space they were added in.
    current: Option<(f64, f64)>,
    start: Option<(f64, f64)>,
}

impl Path {
    fn add(&mut self, op: &str, n: &[f64], matrix: Option<[f64; 6]>) -> Result<(), String> {
        use sm::DrawSegment as S;
        match (op, n) {
            ("moveTo", &[x, y]) => {
                self.push(matrix, S::Move { x, y }, (x, y));
                self.start = Some((x, y));
            }
            ("lineTo", &[x, y]) => self.push(matrix, S::Line { x, y }, (x, y)),
            ("quadraticCurveTo", &[x1, y1, x, y]) => {
                self.push(matrix, S::Quad { x1, y1, x, y }, (x, y))
            }
            ("bezierCurveTo", &[x1, y1, x2, y2, x, y]) => {
                self.push(
                    matrix,
                    S::Cubic {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    },
                    (x, y),
                );
            }
            ("rect", &[x, y, w, h]) => {
                for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
                    let segment = if (px, py) == (x, y) {
                        S::Move { x: px, y: py }
                    } else {
                        S::Line { x: px, y: py }
                    };
                    self.push(matrix, segment, (px, py));
                }
                self.push(matrix, S::Close, (x, y));
                self.push(matrix, S::Move { x, y }, (x, y));
                self.start = Some((x, y));
            }
            ("arc", &[cx, cy, r, start, end, ..]) => {
                let ccw = n.len() > 5;
                self.arc([cx, cy, r, r, 0.0, start, end], ccw, matrix);
            }
            ("ellipse", &[cx, cy, rx, ry, rotation, start, end, ..]) => {
                let ccw = n.len() > 7;
                self.arc([cx, cy, rx, ry, rotation, start, end], ccw, matrix);
            }
            ("arcTo", &[x1, y1, x2, y2, r]) => self.arc_to([x1, y1, x2, y2, r], matrix),
            ("closePath", &[]) => {
                let start = self.start.or(self.current).unwrap_or_default();
                self.push(matrix, S::Close, start);
            }
            _ => {
                return Err(format!(
                    "{op} is not a path segment with {} numbers",
                    n.len()
                ));
            }
        }
        Ok(())
    }

    fn push(&mut self, matrix: Option<[f64; 6]>, segment: sm::DrawSegment, end: (f64, f64)) {
        self.segments.push((segment, matrix));
        self.current = Some(end);
    }

    fn arc(
        &mut self,
        [cx, cy, rx, ry, rotation, start, end]: [f64; 7],
        ccw: bool,
        matrix: Option<[f64; 6]>,
    ) {
        let segment = sm::DrawSegment::Arc {
            cx,
            cy,
            rx,
            ry,
            rotation,
            start,
            end,
            counterclockwise: ccw,
        };
        let at = |angle: f64| {
            let (sin, cos) = angle.sin_cos();
            let (rs, rc) = rotation.sin_cos();
            (
                cx + rx * cos * rc - ry * sin * rs,
                cy + rx * cos * rs + ry * sin * rc,
            )
        };
        if self.current.is_none() {
            self.start = Some(at(start));
        }
        self.segments.push((segment, matrix));
        self.current = Some(at(end));
    }

    /// The HTML Standard's `arcTo()`: a line to the first tangent point and an arc of
    /// `radius` that touches both lines, or a line to the corner when there is no arc.
    fn arc_to(&mut self, [x1, y1, x2, y2, radius]: [f64; 5], matrix: Option<[f64; 6]>) {
        let Some((x0, y0)) = self.current else {
            self.segments
                .push((sm::DrawSegment::Move { x: x1, y: y1 }, matrix));
            self.current = Some((x1, y1));
            self.start = Some((x1, y1));
            return;
        };
        let (ax, ay) = (x0 - x1, y0 - y1);
        let (bx, by) = (x2 - x1, y2 - y1);
        let (la, lb) = (ax.hypot(ay), bx.hypot(by));
        let cross = ax * by - ay * bx;
        if radius == 0.0 || la == 0.0 || lb == 0.0 || cross.abs() < 1e-9 * la * lb {
            self.segments
                .push((sm::DrawSegment::Line { x: x1, y: y1 }, matrix));
            self.current = Some((x1, y1));
            return;
        }
        let (ua, ub) = ((ax / la, ay / la), (bx / lb, by / lb));
        let half = (ua.0 * ub.0 + ua.1 * ub.1).clamp(-1.0, 1.0).acos() / 2.0;
        let along = radius / half.tan();
        let (bisect_x, bisect_y) = (ua.0 + ub.0, ua.1 + ub.1);
        let bisect = bisect_x.hypot(bisect_y);
        let to_center = radius / half.sin();
        let (cx, cy) = (
            x1 + bisect_x / bisect * to_center,
            y1 + bisect_y / bisect * to_center,
        );
        let (t1, t2) = (
            (x1 + ua.0 * along, y1 + ua.1 * along),
            (x1 + ub.0 * along, y1 + ub.1 * along),
        );
        let start = (t1.1 - cy).atan2(t1.0 - cx);
        let end = (t2.1 - cy).atan2(t2.0 - cx);
        let sweep = (end - start + PI).rem_euclid(2.0 * PI) - PI;
        self.arc(
            [cx, cy, radius, radius, 0.0, start, end],
            sweep < 0.0,
            matrix,
        );
    }

    /// The path in the space of `matrix`, or `None` when an arc was added under another
    /// transform (an arc's image under a skew is no arc of the model).
    fn in_space(&self, matrix: [f64; 6]) -> Option<sm::DrawPath> {
        let inverse = invert(matrix);
        let segments = self
            .segments
            .iter()
            .map(|(segment, added)| match added {
                None => Some(segment.clone()),
                Some(added) if *added == matrix => Some(segment.clone()),
                Some(added) => {
                    let map = multiply(inverse?, *added);
                    mapped(segment, map)
                }
            })
            .collect::<Option<Vec<_>>>()?;
        Some(sm::DrawPath { segments })
    }
}

fn mapped(segment: &sm::DrawSegment, m: [f64; 6]) -> Option<sm::DrawSegment> {
    use sm::DrawSegment as S;
    let p = |x: f64, y: f64| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
    Some(match *segment {
        S::Move { x, y } => {
            let (x, y) = p(x, y);
            S::Move { x, y }
        }
        S::Line { x, y } => {
            let (x, y) = p(x, y);
            S::Line { x, y }
        }
        S::Quad { x1, y1, x, y } => {
            let ((x1, y1), (x, y)) = (p(x1, y1), p(x, y));
            S::Quad { x1, y1, x, y }
        }
        S::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => {
            let ((x1, y1), (x2, y2), (x, y)) = (p(x1, y1), p(x2, y2), p(x, y));
            S::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            }
        }
        S::Close => S::Close,
        S::Arc { .. } => return None,
    })
}

fn multiply(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn invert(m: [f64; 6]) -> Option<[f64; 6]> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    Some([
        m[3] / det,
        -m[1] / det,
        -m[2] / det,
        m[0] / det,
        (m[2] * m[5] - m[3] * m[4]) / det,
        (m[1] * m[4] - m[0] * m[5]) / det,
    ])
}

fn unsupported(name: &str, reason: &str) -> sm::DrawCommand {
    sm::DrawCommand::Unsupported {
        name: name.to_owned(),
        reason: reason.to_owned(),
    }
}

/// The fill rule a `fill` or `clip` names, `nonzero` when it names none.
fn fill_rule(args: &[Value]) -> sm::DrawFillRule {
    match args.first().and_then(Value::as_str) {
        Some("evenodd") => sm::DrawFillRule::Evenodd,
        Some(_) | None => sm::DrawFillRule::Nonzero,
    }
}

/// A CSS color as `#rrggbbaa`.
pub(super) fn color_text(text: &str) -> Result<String, String> {
    match dui_css::value::color(text) {
        Some(sm::StyleValue::Color { value, .. }) if value.len() == 7 => Ok(format!("{value}ff")),
        Some(sm::StyleValue::Color { value, .. }) if value.len() == 9 => Ok(value),
        Some(_) | None => Err(format!("the color {text:?} is not read")),
    }
}

fn color(text: &str) -> Result<sm::DrawPaintSource, String> {
    color_text(text).map(|color| sm::DrawPaintSource::Color { color })
}

fn gradient(
    kind: Option<&str>,
    n: &[f64],
    stops: Vec<sm::DrawStop>,
) -> Result<sm::DrawPaintSource, String> {
    use sm::DrawPaintSource as P;
    Ok(match (kind, n) {
        (Some("linear"), &[x0, y0, x1, y1]) => P::LinearGradient {
            x0,
            y0,
            x1,
            y1,
            stops,
            // Canvas 2D gradients keep their end colors past their ends.
            spread: sm::DrawSpread::Pad,
            color_space: sm::DrawColorSpace::Srgb,
        },
        (Some("radial"), &[x0, y0, r0, x1, y1, r1]) => P::RadialGradient {
            x0,
            y0,
            r0,
            x1,
            y1,
            r1,
            stops,
            spread: sm::DrawSpread::Pad,
            color_space: sm::DrawColorSpace::Srgb,
        },
        (Some("conic"), &[angle, x, y]) => P::ConicGradient {
            angle,
            x,
            y,
            stops,
            color_space: sm::DrawColorSpace::Srgb,
        },
        _ => return Err("the gradient's kind and coordinates do not match".into()),
    })
}

/// The CSS `font` shorthand of a canvas, in px.
fn font(text: &str) -> Result<sm::DrawFont, String> {
    let unread = || format!("the canvas font {text:?} is not read");
    let shorthand = dui_css::evaluation::parse_font_shorthand(text).ok_or_else(unread)?;
    let size = match shorthand.size.strip_suffix("px") {
        Some(px) => px.parse::<f64>().map_err(|_| unread())?,
        None => return Err(unread()),
    };
    let families = dui_css::value::font_family_parts(shorthand.family).ok_or_else(unread)?;
    // CSS Fonts 4 §2.2: `bolder` and `lighter` are relative to the canvas default of 400.
    let weight = match shorthand.weight {
        None | Some("normal") => 400.0,
        Some("bold" | "bolder") => 700.0,
        Some("lighter") => 100.0,
        Some(number) => number.parse().map_err(|_| unread())?,
    };
    let before_size = text.split(shorthand.size).next().unwrap_or_default();
    let italic = before_size
        .split_ascii_whitespace()
        .any(|word| matches!(word, "italic" | "oblique"));
    Ok(sm::DrawFont {
        families,
        size,
        weight,
        italic,
    })
}

fn line_cap(text: &str) -> Result<sm::DrawLineCap, String> {
    Ok(match text {
        "butt" => sm::DrawLineCap::Butt,
        "round" => sm::DrawLineCap::Round,
        "square" => sm::DrawLineCap::Square,
        other => return Err(format!("lineCap {other:?}")),
    })
}

fn line_join(text: &str) -> Result<sm::DrawLineJoin, String> {
    Ok(match text {
        "miter" => sm::DrawLineJoin::Miter,
        "round" => sm::DrawLineJoin::Round,
        "bevel" => sm::DrawLineJoin::Bevel,
        other => return Err(format!("lineJoin {other:?}")),
    })
}

fn text_align(text: &str) -> Result<sm::DrawTextAlign, String> {
    Ok(match text {
        "start" => sm::DrawTextAlign::Start,
        "end" => sm::DrawTextAlign::End,
        "left" => sm::DrawTextAlign::Left,
        "right" => sm::DrawTextAlign::Right,
        "center" => sm::DrawTextAlign::Center,
        other => return Err(format!("textAlign {other:?}")),
    })
}

fn text_baseline(text: &str) -> Result<sm::DrawTextBaseline, String> {
    Ok(match text {
        "alphabetic" => sm::DrawTextBaseline::Alphabetic,
        "top" => sm::DrawTextBaseline::Top,
        "hanging" => sm::DrawTextBaseline::Hanging,
        "middle" => sm::DrawTextBaseline::Middle,
        "ideographic" => sm::DrawTextBaseline::Ideographic,
        "bottom" => sm::DrawTextBaseline::Bottom,
        other => return Err(format!("textBaseline {other:?}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_frame_becomes_drawing_commands() {
        let frame = json!({"version": 1, "width": 40, "height": 20, "commands": [
            ["set", "fillStyle", "rgba(255, 0, 0, 0.5)"],
            ["set", "font", "bold 16px Arial, sans-serif"],
            ["setTransform", 2, 0, 0, 2, 0, 0],
            ["beginPath"], ["rect", 1, 2, 3, 4], ["fill", "evenodd"],
            ["fillText", "Hi", 5, 6],
            ["set", "globalAlpha", 0.5], ["setLineDash", 1, 2, 3],
            ["strokeRect", 0, 0, 10, 10]
        ]});
        let drawing = drawing(&frame).expect("drawing");
        let json = serde_json::to_value(&drawing).expect("json");
        assert_eq!(json["source"], "canvas-2d");
        assert_eq!(json["commands"][0]["op"], "setTransform");
        let fill = &json["commands"][1];
        assert_eq!(fill["fillRule"], "evenodd");
        assert_eq!(fill["paint"]["source"]["color"], "#ff000080");
        assert_eq!(fill["path"]["segments"].as_array().map(Vec::len), Some(6));
        let text = &json["commands"][2];
        assert_eq!(text["font"]["families"], json!(["Arial", "sans-serif"]));
        assert_eq!(text["font"]["weight"], 700.0);
        let stroke = &json["commands"][3];
        assert_eq!(stroke["paint"]["opacity"], 0.5);
        assert_eq!(
            stroke["stroke"]["dash"],
            json!([1.0, 2.0, 3.0, 1.0, 2.0, 3.0])
        );
    }

    #[test]
    fn a_closed_path_object_is_painted_with_its_fill_rule() {
        let frame = json!({"version": 1, "width": 40, "height": 20, "commands": [
            ["path2D"], ["moveTo", 1, 1], ["lineTo", 9, 1], ["closePath"],
            ["rect", 2, 2, 3, 3], ["fillPath", "evenodd"]
        ]});
        let json = serde_json::to_value(drawing(&frame).expect("drawing")).expect("json");
        let fill = &json["commands"][0];
        assert_eq!(fill["op"], "fill");
        assert_eq!(fill["fillRule"], "evenodd");
        assert_eq!(fill["path"]["segments"][2]["kind"], "close");
    }

    #[test]
    fn a_path_keeps_the_transform_of_each_point() {
        // The HTML Standard: points are transformed when they are added.
        let frame = json!({"version": 1, "width": 10, "height": 10, "commands": [
            ["beginPath"], ["moveTo", 1, 1], ["setTransform", 2, 0, 0, 2, 0, 0],
            ["lineTo", 1, 1], ["stroke"]
        ]});
        let json = serde_json::to_value(drawing(&frame).expect("drawing")).expect("json");
        assert_eq!(
            json["commands"][1]["path"]["segments"],
            json!([{"kind": "move", "x": 0.5, "y": 0.5}, {"kind": "line", "x": 1.0, "y": 1.0}])
        );
    }

    #[test]
    fn arc_to_touches_both_lines() {
        let mut path = Path::default();
        path.add("moveTo", &[0.0, 0.0], None).expect("move");
        path.add("arcTo", &[10.0, 0.0, 10.0, 10.0, 5.0], None)
            .expect("arcTo");
        let Some((
            sm::DrawSegment::Arc {
                cx,
                cy,
                start,
                end,
                counterclockwise,
                ..
            },
            _,
        )) = path.segments.last().cloned()
        else {
            panic!("an arc");
        };
        assert!((cx - 5.0).abs() < 1e-9 && (cy - 5.0).abs() < 1e-9);
        assert!((start + PI / 2.0).abs() < 1e-9 && end.abs() < 1e-9);
        assert!(!counterclockwise);
    }

    #[test]
    fn what_the_model_cannot_express_is_named() {
        let frame = json!({"version": 1, "width": 10, "height": 10, "commands": [
            ["set", "letterSpacing", "2px"], ["fillText", "a", 0, 0],
            ["set", "fillStyle", "nonsense"], ["fillRect", 0, 0, 1, 1]
        ]});
        let json = serde_json::to_value(drawing(&frame).expect("drawing")).expect("json");
        assert_eq!(json["commands"][0]["name"], "letterSpacing");
        assert_eq!(json["commands"][1]["name"], "fillStyle");
    }
}
