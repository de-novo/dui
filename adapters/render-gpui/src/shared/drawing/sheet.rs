//! A drawing composed pixel by pixel, for what SVG shapes cannot say: pictures, gradients in
//! linear light, paints of two paints, the backdrop, projected layers and the element's own
//! content. Runs of commands that SVG says exactly are still drawn by [`Markup`], and every
//! other command takes its shape's coverage from it; the colors and the compositing are done
//! here on premultiplied floating-point pixels.

use super::{
    filters, light,
    markup::{IDENTITY, Markup, TextBoxes, placed},
    operators,
    paths::{multiply, rectangle},
    projection,
    shade::Shade,
    words::Fonts,
};
use crate::{
    raster::{Pixel, Raster, over},
    shared::draw_text::Letters,
};
use dui_core::source_model as sm;
use gpui::{Bounds, point, px, size};
use resvg::tiny_skia::{Pixmap, Transform};
use sm::DrawCommand as C;

/// Where the pixels a drawing does not make itself come from.
pub(super) trait Pictures {
    /// The straight BGRA bytes of an archive file, its size in pixels and its own size.
    /// A vector file is drawn `scale` pixels per unit of its own size.
    fn asset(&self, asset: &str, scale: f64) -> Option<Bitmap>;

    /// A child of the element, or without one the element's own content, drawn `scale`
    /// pixels per unit of the drawing with its corner at the pixel position `at`.
    fn element(&self, element: Option<&str>, scale: f64, at: (f64, f64)) -> Option<Raster>;

    /// The layout size of a child of the element, in units of the drawing.
    fn element_size(&self, element: &str) -> Option<(f64, f64)>;
}

/// Straight BGRA bytes, the columns and rows they fill, and the picture's own size.
pub(super) struct Bitmap {
    pub(super) bytes: Vec<u8>,
    pub(super) size: (u32, u32),
    pub(super) natural: (f64, f64),
}

/// What the commands of one drawing are drawn with.
#[derive(Clone, Copy)]
pub(super) struct Tools<'c> {
    pub(super) fonts: &'c Fonts,
    pub(super) letters: Option<&'c Letters<'c>>,
    pub(super) boxes: &'c TextBoxes,
    pub(super) pictures: &'c dyn Pictures,
}

#[derive(Clone)]
struct State<'c> {
    matrix: [f64; 6],
    /// Each clip with the transform it was made under.
    clips: Vec<([f64; 6], &'c sm::DrawPath, sm::DrawFillRule)>,
}

/// An open layer and the state to go back to at its end.
struct Layer<'c> {
    raster: Raster,
    /// Pixels per unit of the drawing.
    density: f64,
    command: Option<&'c C>,
    outer: State<'c>,
    saved: usize,
}

pub(super) struct Sheet<'c> {
    pub(super) drawing: &'c sm::Drawing,
    pub(super) tools: Tools<'c>,
    layers: Vec<Layer<'c>>,
    state: State<'c>,
    saved: Vec<State<'c>>,
    /// Commands not drawn yet, all of which SVG says, with their index in the drawing, and
    /// the state they start from.
    run: Vec<(Option<usize>, C)>,
    start: State<'c>,
    /// The saves inside the run.
    depth: usize,
}

/// A raster of the units `x y width height` at `density` pixels each.
fn frame([x, y, width, height]: [f64; 4], density: f64) -> Option<Raster> {
    let bounds = Bounds::new(
        point(px(x as f32), px(y as f32)),
        size(px(width as f32), px(height as f32)),
    );
    Raster::new(bounds, density as f32)
}

/// `drawing` at `density` pixels per unit, or `None` when it is too large.
pub(super) fn draw(drawing: &sm::Drawing, density: f64, tools: Tools<'_>) -> Option<Raster> {
    let state = State {
        matrix: IDENTITY,
        clips: Vec::new(),
    };
    // Whole pixels, as the drawing's picture is placed on them.
    let whole = |length: f64| (length * density).round().max(1.0) / density;
    let raster = frame(
        [0.0, 0.0, whole(drawing.width), whole(drawing.height)],
        density,
    )?;
    let mut sheet = Sheet {
        drawing,
        tools,
        layers: vec![Layer {
            raster,
            density,
            command: None,
            outer: state.clone(),
            saved: 0,
        }],
        start: state.clone(),
        state,
        saved: Vec::new(),
        run: Vec::new(),
        depth: 0,
    };
    for (index, command) in drawing.commands.iter().enumerate() {
        sheet.command(index, command)?;
    }
    sheet.flush()?;
    while sheet.layers.len() > 1 {
        sheet.end_layer()?;
    }
    let mut out = sheet.layers.pop()?.raster;
    for pixel in &mut out.pixels {
        *pixel = light::premultiplied(*pixel, drawing.color_space, sm::DrawColorSpace::Srgb);
    }
    Some(out)
}

impl<'c> Sheet<'c> {
    fn command(&mut self, index: usize, command: &'c C) -> Option<()> {
        match command {
            C::Save
            | C::Restore
            | C::Transform { .. }
            | C::SetTransform { .. }
            | C::Clip { .. } => self.change_state(command),
            C::BeginLayer { projection, .. } => {
                self.flush()?;
                self.begin_layer(command, projection.as_ref())
            }
            C::EndLayer => {
                self.flush()?;
                self.end_layer()
            }
            C::Fill { .. } | C::Stroke { .. } | C::Text { .. } | C::TextBox { .. }
                if self.plain(command) =>
            {
                self.run.push((Some(index), command.clone()));
                Some(())
            }
            C::Image { .. } if self.plain(command) => {
                self.run.push((Some(index), command.clone()));
                Some(())
            }
            C::Fill { paint, .. }
            | C::Stroke { paint, .. }
            | C::Text { paint, .. }
            | C::TextBox { paint, .. } => {
                self.flush()?;
                self.painted(index, command, paint)
            }
            C::Clear {
                x,
                y,
                width,
                height,
            } => {
                self.flush()?;
                let rect = rectangle(*x, *y, *width, *height);
                let coverage = self.coverage(None, filled(rect, BLACK))?;
                self.composite(&coverage, 1.0, sm::DrawBlend::DestinationOut)
            }
            C::Image { .. } => {
                self.flush()?;
                self.image(command)
            }
            C::Content => {
                self.flush()?;
                self.element(None, self.state.matrix, 1.0, sm::DrawBlend::SourceOver)
            }
            // Named by `issues`.
            C::Unsupported { .. } => Some(()),
        }
    }

    fn change_state(&mut self, command: &'c C) -> Option<()> {
        match command {
            C::Save => {
                self.saved.push(self.state.clone());
                self.depth += 1;
            }
            C::Restore => {
                let floor = self.layers.last().map_or(0, |layer| layer.saved);
                if self.saved.len() <= floor {
                    return Some(());
                }
                if self.depth == 0 {
                    self.flush()?;
                }
                self.depth = self.depth.saturating_sub(1);
                self.state = self.saved.pop()?;
            }
            C::Transform { matrix } => self.state.matrix = multiply(self.state.matrix, *matrix),
            C::SetTransform { matrix } => self.state.matrix = *matrix,
            C::Clip { path, fill_rule } => {
                self.state.clips.push((self.state.matrix, path, *fill_rule));
            }
            C::Fill { .. }
            | C::Stroke { .. }
            | C::Clear { .. }
            | C::Text { .. }
            | C::TextBox { .. }
            | C::Image { .. }
            | C::Content
            | C::BeginLayer { .. }
            | C::EndLayer
            | C::Unsupported { .. } => {}
        }
        if self.run.is_empty() {
            self.start = self.state.clone();
            self.depth = 0;
        } else {
            self.run.push((None, command.clone()));
        }
        Some(())
    }

    /// Whether SVG says the command as it is, painted over what is there.
    fn plain(&self, command: &C) -> bool {
        let blend = match command {
            C::Fill { paint, .. }
            | C::Stroke { paint, .. }
            | C::Text { paint, .. }
            | C::TextBox { paint, .. } => paint.blend,
            C::Image { blend, .. } => *blend,
            C::Save
            | C::Restore
            | C::Transform { .. }
            | C::SetTransform { .. }
            | C::Clip { .. }
            | C::Clear { .. }
            | C::Content
            | C::BeginLayer { .. }
            | C::EndLayer
            | C::Unsupported { .. } => return false,
        };
        let space = self.drawing.color_space;
        blend == sm::DrawBlend::SourceOver && space.is_srgb() && self.said_by_svg(command)
    }

    fn said_by_svg(&self, command: &C) -> bool {
        let one = self.with(vec![command.clone()]);
        let (_, issues) = Markup::write(&one, (self.tools.fonts, None), None);
        issues.is_empty()
    }

    /// The drawing with other commands.
    fn with(&self, commands: Vec<C>) -> sm::Drawing {
        sm::Drawing {
            source: self.drawing.source,
            width: self.drawing.width,
            height: self.drawing.height,
            commands,
            color_space: sm::DrawColorSpace::Srgb,
            replaces_element: None,
        }
    }

    pub(super) fn density(&self) -> f64 {
        self.layers.last().map_or(1.0, |layer| layer.density)
    }

    pub(super) fn matrix(&self) -> [f64; 6] {
        self.state.matrix
    }

    /// Draws the run of SVG commands onto the open layer.
    fn flush(&mut self) -> Option<()> {
        let run = std::mem::take(&mut self.run);
        let start = std::mem::replace(&mut self.start, self.state.clone());
        self.depth = 0;
        if run.is_empty() {
            return Some(());
        }
        let drawn = self.rendered(&start, run)?;
        let layer = self.layers.last_mut()?;
        for (out, pixel) in layer.raster.pixels.iter_mut().zip(drawn.pixels) {
            over(out, pixel);
        }
        Some(())
    }

    /// Commands drawn by SVG from `state` onto an empty copy of the open layer.
    fn rendered(&self, state: &State<'_>, run: Vec<(Option<usize>, C)>) -> Option<Raster> {
        let mut commands = Vec::with_capacity(run.len() + 2 * state.clips.len() + 1);
        for (matrix, path, fill_rule) in &state.clips {
            commands.push(C::SetTransform { matrix: *matrix });
            commands.push(C::Clip {
                path: (*path).clone(),
                fill_rule: *fill_rule,
            });
        }
        commands.push(C::SetTransform {
            matrix: state.matrix,
        });
        let mut boxes = TextBoxes::new();
        for (index, command) in run {
            if let Some(layout) = index.and_then(|index| self.tools.boxes.get(&index)) {
                boxes.insert(commands.len(), layout.clone());
            }
            commands.push(command);
        }
        let layer = self.layers.last()?;
        let letters = self
            .tools
            .letters
            .filter(|letters| (letters.density - layer.density).abs() < 1e-9);
        let fonts = (self.tools.fonts, letters);
        let (svg, _) = Markup::write(&self.with(commands), fonts, Some(&boxes));
        let tree = usvg::Tree::from_str(&svg, &crate::svg_options(&svg)).ok()?;
        let raster = &layer.raster;
        let mut pixmap = Pixmap::new(raster.width as u32, raster.height as u32)?;
        let density = layer.density as f32;
        let place = Transform::from_row(
            density,
            0.0,
            0.0,
            density,
            -raster.left as f32,
            -raster.top as f32,
        );
        resvg::render(&tree, place, &mut pixmap.as_mut());
        let mut out = raster.empty_like();
        for (pixel, bytes) in out.pixels.iter_mut().zip(pixmap.data().as_chunks::<4>().0) {
            *pixel = bytes.map(|byte| f32::from(byte) / 255.0);
        }
        Some(out)
    }

    /// The shape of `command`, which paints one color, outside any clip.
    fn coverage(&self, index: Option<usize>, command: C) -> Option<Raster> {
        let state = State {
            matrix: self.state.matrix,
            clips: Vec::new(),
        };
        self.rendered(&state, vec![(index, command)])
    }

    /// Draws the shape of `command` in `paint`, with its shadow under it.
    fn painted(&mut self, index: usize, command: &C, paint: &sm::DrawPaint) -> Option<()> {
        let mut shape = self.coverage(Some(index), in_one_color(command, paint))?;
        let Some(shade) = self.shade(&paint.source) else {
            crate::raster::report("drawing", UNREAD);
            return Some(());
        };
        let opacity = paint.opacity as f32;
        let dither = paint.dither && !matches!(shade, Shade::Flat(_));
        self.colored(&mut shape, &shade, |color, share, at| {
            let pixel = color.map(|value| value * share * opacity);
            if dither { dithered(pixel, at) } else { pixel }
        });
        if let Some(shadow) = &paint.shadow {
            let filter = sm::DrawFilter::Shadow {
                color: shadow.color.clone(),
                std_deviation: shadow.blur.max(0.0),
                dx: shadow.offset_x,
                dy: shadow.offset_y,
                above: false,
                only: true,
                inverted: false,
            };
            let space = self.drawing.color_space;
            let cast = filters::applied(&shape, &[filter], self.density(), (space, space));
            self.composite(&cast, 1.0, paint.blend)?;
        }
        self.composite(&shape, 1.0, paint.blend)
    }

    /// Replaces the coverage in `shape` by what `color` makes of the shade and the coverage.
    fn colored(
        &self,
        shape: &mut Raster,
        shade: &Shade,
        color: impl Fn(Pixel, f32, (i32, i32)) -> Pixel,
    ) {
        let density = self.density();
        let (left, top, width) = (shape.left, shape.top, shape.width);
        for (index, pixel) in shape.pixels.iter_mut().enumerate() {
            let share = pixel[3];
            if share <= 0.0 {
                continue;
            }
            let at = (left + index as i32 % width, top + index as i32 / width);
            let center = (
                (f64::from(at.0) + 0.5) / density,
                (f64::from(at.1) + 0.5) / density,
            );
            *pixel = color(shade.at(center, at), share, at);
        }
    }

    /// Draws the picture of an image command.
    fn image(&mut self, command: &C) -> Option<()> {
        let C::Image {
            image,
            source_rect,
            interpolation,
            opacity,
            blend,
            ..
        } = command
        else {
            return Some(());
        };
        let Some(natural) = self.natural(image, *source_rect) else {
            crate::raster::report("drawing", UNREAD);
            return Some(());
        };
        let [x, y, width, height] = placed(command, natural)?;
        if width <= 0.0 || height <= 0.0 {
            return Some(());
        }
        let opacity = *opacity as f32;
        if let sm::DrawImageSource::Element { element } = image
            && source_rect.is_none()
        {
            let onto = [width / natural.0, 0.0, 0.0, height / natural.1, x, y];
            let matrix = multiply(self.state.matrix, onto);
            return self.element(Some(element), matrix, opacity, *blend);
        }
        let paint = sm::DrawImagePaint {
            image: image.clone(),
            x,
            y,
            width: Some(width),
            height: Some(height),
            pixels_per_unit: 1.0,
            source_rect: *source_rect,
            matrix: None,
            tile_x: sm::DrawTile::Pad,
            tile_y: sm::DrawTile::Pad,
            interpolation: *interpolation,
        };
        let Some(shade) = self.picture_shade(&paint, self.state.matrix) else {
            crate::raster::report("drawing", UNREAD);
            return Some(());
        };
        let mut shape = self.coverage(None, filled(rectangle(x, y, width, height), BLACK))?;
        self.colored(&mut shape, &shade, |color, share, _| {
            color.map(|value| value * share * opacity)
        });
        self.composite(&shape, 1.0, *blend)
    }

    /// Draws a child of the element, or its own content, under `matrix`: on the layer's own
    /// pixels when the matrix keeps it upright, or resampled from a picture of it.
    fn element(
        &mut self,
        element: Option<&str>,
        matrix: [f64; 6],
        opacity: f32,
        blend: sm::DrawBlend,
    ) -> Option<()> {
        let density = self.density();
        let [a, b, c, d, e, f] = matrix;
        let pictures = self.tools.pictures;
        if b == 0.0 && c == 0.0 && a > 0.0 && (a - d).abs() < 1e-9 {
            let at = (e * density, f * density);
            let Some(mut raster) = pictures.element(element, a * density, at) else {
                return Some(());
            };
            for pixel in &mut raster.pixels {
                let space = self.drawing.color_space;
                *pixel = light::premultiplied(*pixel, sm::DrawColorSpace::Srgb, space);
            }
            return self.composite(&raster, opacity, blend);
        }
        let scale = density * a.hypot(b).max(c.hypot(d));
        let Some(raster) = pictures.element(element, scale, (0.0, 0.0)) else {
            return Some(());
        };
        let Some(shade) = self.raster_shade(raster, scale, matrix) else {
            return Some(());
        };
        // The whole layer: the picture ends where its pixels do.
        let mut shape = self.layers.last()?.raster.empty_like();
        shape.pixels.fill([0.0, 0.0, 0.0, 1.0]);
        self.colored(&mut shape, &shade, |color, share, _| {
            color.map(|value| value * share * opacity)
        });
        self.composite(&shape, 1.0, blend)
    }

    /// Composites `source` onto the open layer, inside the clip.
    fn composite(&mut self, source: &Raster, opacity: f32, blend: sm::DrawBlend) -> Option<()> {
        let clip = if self.state.clips.is_empty() {
            None
        } else {
            let mut all = self.with(Vec::new());
            all.commands.clear();
            let whole = rectangle(0.0, 0.0, all.width, all.height);
            let state = State {
                matrix: IDENTITY,
                clips: self.state.clips.clone(),
            };
            Some(self.rendered(&state, vec![(None, filled(whole, BLACK))])?)
        };
        let raster = &mut self.layers.last_mut()?.raster;
        for (index, pixel) in raster.pixels.iter_mut().enumerate() {
            let share = clip.as_ref().map_or(1.0, |clip| clip.pixels[index][3]);
            if share <= 0.0 {
                continue;
            }
            let (column, row) = (
                raster.left + index as i32 % raster.width - source.left,
                raster.top + index as i32 / raster.width - source.top,
            );
            let inside = column >= 0 && row >= 0 && column < source.width && row < source.height;
            let from = if inside {
                source.pixels[(row * source.width + column) as usize]
            } else {
                [0.0; 4]
            };
            let from = from.map(|value| value * opacity);
            *pixel = operators::clipped(blend, *pixel, from, share);
        }
        Some(())
    }

    fn begin_layer(&mut self, command: &'c C, matrix: Option<&[f64; 9]>) -> Option<()> {
        let size = (self.drawing.width, self.drawing.height);
        let (area, density) = match matrix {
            Some(matrix) => projection::source_area(matrix, size, self.density())?,
            None => {
                let raster = &self.layers.last()?.raster;
                let density = self.density();
                let unit = |pixels: i32| f64::from(pixels) / density;
                let area = [
                    unit(raster.left),
                    unit(raster.top),
                    unit(raster.width),
                    unit(raster.height),
                ];
                (area, density)
            }
        };
        self.layers.push(Layer {
            raster: frame(area, density)?,
            density,
            command: Some(command),
            outer: self.state.clone(),
            saved: self.saved.len(),
        });
        // What the layer draws is clipped where the layer itself is composited.
        self.state.clips.clear();
        self.start = self.state.clone();
        Some(())
    }

    fn end_layer(&mut self) -> Option<()> {
        if self.layers.len() < 2 {
            return Some(());
        }
        let layer = self.layers.pop()?;
        self.saved.truncate(layer.saved);
        self.state = layer.outer;
        self.start = self.state.clone();
        let Some(C::BeginLayer {
            opacity,
            blend,
            filters,
            filter_color_space,
            projection,
        }) = layer.command
        else {
            return Some(());
        };
        let spaces = (*filter_color_space, self.drawing.color_space);
        let mut raster = layer.raster;
        if !filters.is_empty() {
            raster = filters::applied(&raster, filters, layer.density, spaces);
        }
        if let Some(matrix) = projection {
            let onto = self.layers.last()?;
            let empty = onto.raster.empty_like();
            raster =
                projection::projected((&raster, layer.density), matrix, (empty, onto.density))?;
        }
        self.composite(&raster, *opacity as f32, *blend)
    }

    /// What the open layers show so far, one over the other.
    pub(super) fn held(&self) -> Option<Raster> {
        let top = self.layers.last()?;
        let mut out = top.raster.empty_like();
        for layer in &self.layers {
            if layer.density != top.density {
                continue;
            }
            let from = &layer.raster;
            for (index, pixel) in out.pixels.iter_mut().enumerate() {
                let column = out.left + index as i32 % out.width - from.left;
                let row = out.top + index as i32 / out.width - from.top;
                if column >= 0 && row >= 0 && column < from.width && row < from.height {
                    over(pixel, from.pixels[(row * from.width + column) as usize]);
                }
            }
        }
        Some(out)
    }
}

const UNREAD: &str = "a picture inside the drawing has no pixels";
const BLACK: &str = "#000000ff";

fn plain_paint(color: &str) -> sm::DrawPaint {
    sm::DrawPaint {
        source: sm::DrawPaintSource::Color {
            color: color.to_owned(),
        },
        opacity: 1.0,
        blend: sm::DrawBlend::SourceOver,
        shadow: None,
        antialias: true,
        dither: false,
    }
}

fn filled(path: sm::DrawPath, color: &str) -> C {
    C::Fill {
        path,
        paint: plain_paint(color),
        fill_rule: sm::DrawFillRule::Nonzero,
    }
}

/// `command` in one opaque color, so that its alpha is its shape. Letters are drawn with
/// more or less ink for a light or dark color, so a color keeps its red, green and blue.
fn in_one_color(command: &C, of: &sm::DrawPaint) -> C {
    let color = match &of.source {
        sm::DrawPaintSource::Color { color } => {
            format!("{}ff", color.get(..7).unwrap_or("#000000"))
        }
        sm::DrawPaintSource::LinearGradient { .. }
        | sm::DrawPaintSource::RadialGradient { .. }
        | sm::DrawPaintSource::ConicGradient { .. }
        | sm::DrawPaintSource::Mesh(_)
        | sm::DrawPaintSource::MeshGradient(_)
        | sm::DrawPaintSource::Image(_)
        | sm::DrawPaintSource::Composite { .. }
        | sm::DrawPaintSource::Backdrop => BLACK.to_owned(),
    };
    let mut command = command.clone();
    if let C::Fill { paint, .. }
    | C::Stroke { paint, .. }
    | C::Text { paint, .. }
    | C::TextBox { paint, .. } = &mut command
    {
        *paint = sm::DrawPaint {
            antialias: of.antialias,
            ..plain_paint(&color)
        };
    }
    command
}

/// `pixel` on steps of 8 bits, up or down by its place in an 8 by 8 pattern (ordered
/// dithering with a Bayer matrix).
fn dithered(pixel: Pixel, (column, row): (i32, i32)) -> Pixel {
    let (x, y) = (column.rem_euclid(8) as u32, row.rem_euclid(8) as u32);
    let crossed = x ^ y;
    let order = (0..3).fold(0, |order, bit| {
        order << 2 | (crossed >> bit & 1) << 1 | (y >> bit & 1)
    });
    let threshold = (order as f32 + 0.5) / 64.0;
    let alpha = (pixel[3] * 255.0).round() / 255.0;
    let step = |value: f32| ((value * 255.0 + threshold).floor() / 255.0).min(alpha);
    [step(pixel[0]), step(pixel[1]), step(pixel[2]), alpha]
}
