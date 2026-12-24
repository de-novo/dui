//! What one card drew: the calls in their order, to draw them again.

use super::{Area, Path, glyphs};
use gpui::{
    Background, Bounds, BoxShadow, ContentMask, Corners, Hsla, LineLayout, PaintQuad, Pixels,
    Point, RenderImage, Transform, Window, point,
};
use std::{cell::RefCell, collections::BTreeSet, sync::Arc};

/// Where a card is drawn: its corner, and the device-independent pixels to a CSS pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) origin: Point<Pixels>,
    pub(crate) zoom: f32,
}

/// The way from the place a card was drawn at to another one.
pub(super) struct Shift {
    from: Point<Pixels>,
    to: Point<Pixels>,
    pub(super) scale: f32,
}

impl Shift {
    fn new(from: Place, to: Place) -> Self {
        Self {
            from: from.origin,
            to: to.origin,
            scale: to.zoom / from.zoom,
        }
    }

    fn at(&self, place: Point<Pixels>) -> Point<Pixels> {
        point(
            self.to.x + (place.x - self.from.x) * self.scale,
            self.to.y + (place.y - self.from.y) * self.scale,
        )
    }

    fn area(&self, area: Area) -> Area {
        Bounds {
            origin: self.at(area.origin),
            size: area.size.map(|side| side * self.scale),
        }
    }

    fn corners(&self, corners: Corners<Pixels>) -> Corners<Pixels> {
        corners.map(|radius| *radius * self.scale)
    }

    pub(super) fn transform(&self) -> Transform {
        let origin = self.at(Point::default());
        let (x, y) = (f32::from(origin.x), f32::from(origin.y));
        Transform::new(self.scale, 0.0, 0.0, self.scale, x, y)
    }
}

/// One paint call. The large ones are boxed, so that a line of text takes little room.
pub(super) enum Call {
    Quad(Box<PaintQuad>),
    Path(Box<(Path, Background)>),
    Image(Box<(Area, Area, Corners<Pixels>, Arc<RenderImage>)>),
    Shadow(Box<(Area, Corners<Pixels>, BoxShadow)>),
    Line(Arc<LineLayout>, Point<Pixels>, Hsla),
    /// The calls until its end show only in this part.
    Mask(Area),
    MaskEnd,
}

/// What a card drew at a place.
pub(crate) struct Recording {
    pub(crate) place: Place,
    /// The room of the card there.
    area: Area,
    calls: Vec<Call>,
    /// Whether the end of the window cut something off that the calls do not hold.
    pub(crate) cut: bool,
}

struct Recorder {
    calls: Vec<Call>,
    masks: Vec<Area>,
    cut: bool,
    /// What shows of the window, where the calls are kept but not to be seen.
    window: Option<Area>,
}

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

fn recording<R>(change: impl FnOnce(&mut Recorder) -> R) -> Option<R> {
    RECORDER.with(|recorder| recorder.borrow_mut().as_mut().map(change))
}

pub(super) fn keep(call: impl FnOnce() -> Call) {
    recording(|recorder| recorder.calls.push(call()));
}

/// Runs `paint`, and forgets what it recorded when it gives `None`.
pub(crate) fn or_nothing<R>(paint: impl FnOnce() -> Option<R>) -> Option<R> {
    let before = recording(|recorder| recorder.calls.len());
    let result = paint();
    if let (None, Some(before)) = (&result, before) {
        recording(|recorder| recorder.calls.truncate(before));
    }
    result
}

/// The part that shows in the recording, or `None` when nothing is recorded.
pub(super) fn recorded_mask() -> Option<Area> {
    recording(|recorder| recorder.masks.last().copied()).flatten()
}

/// Something draws only what is in `shown`.
pub(super) fn cut_by_window(shown: Area) {
    recording(|recorder| {
        let whole = recorder.masks.last().copied().unwrap_or(shown);
        recorder.cut |= whole.intersect(&shown) != whole;
    });
}

/// The part of the window that shows.
pub(super) fn shown(window: &Window) -> Area {
    recording(|recorder| recorder.window)
        .flatten()
        .unwrap_or_else(|| window.content_mask().bounds)
}

/// Whether the mask is recorded, which [`end_mask`] ends.
pub(super) fn begin_mask(bounds: Area) -> bool {
    recording(|recorder| {
        let outer = recorder.masks.last().copied().unwrap_or(bounds);
        recorder.masks.push(bounds.intersect(&outer));
        recorder.calls.push(Call::Mask(bounds));
    })
    .is_some()
}

pub(super) fn end_mask() {
    recording(|recorder| {
        recorder.masks.pop();
        if matches!(recorder.calls.last(), Some(Call::Mask(_))) {
            recorder.calls.pop();
        } else {
            recorder.calls.push(Call::MaskEnd);
        }
    });
}

impl Recording {
    /// Of a card at `place`, which draws nothing outside of `area`.
    pub(crate) fn new(place: Place, area: Area) -> Self {
        Self {
            place,
            area,
            calls: Vec::new(),
            cut: false,
        }
    }

    /// Runs `paint` and keeps what it draws after what is kept already. None of it is to be
    /// seen, but the window has the pictures of the glyphs ready then.
    pub(crate) fn go_on<R>(
        &mut self,
        window: &mut Window,
        paint: impl FnOnce(&mut Window) -> R,
    ) -> R {
        let shown = window.content_mask().bounds;
        let nothing = ContentMask {
            bounds: Bounds::default(),
        };
        self.keep(Some(shown), || {
            window.with_content_mask(Some(nothing), paint)
        })
    }

    fn keep<R>(&mut self, window: Option<Area>, paint: impl FnOnce() -> R) -> R {
        let recorder = Recorder {
            calls: std::mem::take(&mut self.calls),
            masks: vec![self.area],
            cut: self.cut,
            window,
        };
        let outer = RECORDER.replace(Some(recorder));
        let result = paint();
        if let Some(recorder) = RECORDER.replace(outer) {
            (self.calls, self.cut) = (recorder.calls, recorder.cut);
        }
        result
    }

    /// Gives back the room that no more calls need.
    pub(crate) fn finish(&mut self) {
        self.calls.shrink_to_fit();
    }

    /// Draws the calls again with the card at `place`. At the place they were recorded at,
    /// the picture is the same.
    pub(crate) fn paint(&self, place: Place, window: &mut Window) {
        let shift = (place != self.place).then(|| Shift::new(self.place, place));
        paint_calls(&mut self.calls.iter(), shift.as_ref(), window);
    }

    /// The bytes the calls take, about. A picture counts once, however often it is drawn.
    pub(crate) fn bytes(&self) -> usize {
        let mut pictures = BTreeSet::new();
        let counts = |call: &&Call| {
            if let Call::Image(image) = call {
                pictures.insert(Arc::as_ptr(&image.3))
            } else {
                true
            }
        };
        let own: usize = self.calls.iter().filter(counts).map(Call::bytes).sum();
        own + self.calls.capacity() * size_of::<Call>()
    }

    /// TEMPORARY
    pub(crate) fn counts(&self) -> String {
        let mut kinds = std::collections::BTreeMap::<&str, (usize, usize)>::new();
        for call in &self.calls {
            let (name, more) = match call {
                Call::Quad(_) => ("quad", 0),
                Call::Path(path) => ("path", path.0.bytes()),
                Call::Image(_) => ("image", 0),
                Call::Shadow(_) => ("shadow", 0),
                Call::Line(line, ..) => {
                    ("line", line.runs.iter().map(|run| run.glyphs.len()).sum())
                }
                Call::Mask(_) => ("mask", 0),
                Call::MaskEnd => ("end", 0),
            };
            let kind = kinds.entry(name).or_default();
            kind.0 += 1;
            kind.1 += if matches!(call, Call::Line(..)) {
                more
            } else {
                call.bytes()
            };
        }
        if std::env::var_os("DUMP").is_some() {
            let b = |a: &Area| {
                format!(
                    "{:.1},{:.1} {:.1}x{:.1}",
                    f32::from(a.origin.x - self.place.origin.x) / self.place.zoom,
                    f32::from(a.origin.y - self.place.origin.y) / self.place.zoom,
                    f32::from(a.size.width) / self.place.zoom,
                    f32::from(a.size.height) / self.place.zoom
                )
            };
            let mut depth = 0;
            for call in &self.calls {
                let text = match call {
                    Call::Quad(quad) => {
                        format!("quad {} r{:?}", b(&quad.bounds), quad.corner_radii.top_left)
                    }
                    Call::Path(path) => format!("path {} bytes", path.0.bytes()),
                    Call::Image(image) => format!("image {} {:?}", b(&image.0), image.3.size(0)),
                    Call::Shadow(shadow) => format!("shadow {}", b(&shadow.0)),
                    Call::Line(line, at, _) => format!("line {} at {:?}", line.len, at),
                    Call::Mask(area) => {
                        depth += 1;
                        format!("mask {}", b(area))
                    }
                    Call::MaskEnd => {
                        depth -= 1;
                        continue;
                    }
                };
                eprintln!("DUMP {}{text}", "  ".repeat(depth));
            }
        }
        format!(
            "{} calls, {} KB {kinds:?}",
            self.calls.len(),
            self.bytes() / 1024
        )
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.calls.len()
    }
}

impl Call {
    fn bytes(&self) -> usize {
        match self {
            Self::Quad(quad) => size_of_val(&**quad),
            Self::Path(path) => size_of_val(&**path) + path.0.bytes(),
            Self::Image(image) => {
                size_of_val(&**image) + image.3.as_bytes(0).map_or(0, <[u8]>::len)
            }
            Self::Shadow(shadow) => size_of_val(&**shadow),
            Self::Line(line, ..) => {
                let runs = line.runs.iter();
                runs.map(|run| size_of_val(run) + run.glyphs.iter().map(size_of_val).sum::<usize>())
                    .sum::<usize>()
                    + size_of::<LineLayout>()
            }
            Self::Mask(_) | Self::MaskEnd => 0,
        }
    }
}

/// Draws the calls up to the end of the mask they are in.
fn paint_calls(calls: &mut std::slice::Iter<'_, Call>, shift: Option<&Shift>, window: &mut Window) {
    while let Some(call) = calls.next() {
        match call {
            Call::MaskEnd => return,
            Call::Mask(bounds) => {
                let bounds = shift.map_or(*bounds, |shift| shift.area(*bounds));
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    if window.content_mask().bounds.is_empty() {
                        skip_mask(calls);
                    } else {
                        paint_calls(calls, shift, window);
                    }
                });
            }
            Call::Quad(quad) => window.paint_quad(shift.map_or_else(
                || (**quad).clone(),
                |shift| PaintQuad {
                    bounds: shift.area(quad.bounds),
                    corner_radii: shift.corners(quad.corner_radii),
                    border_widths: quad.border_widths.map(|width| *width * shift.scale),
                    ..(**quad).clone()
                },
            )),
            Call::Path(call) => {
                let (path, ink) = &**call;
                let shape = match shift {
                    Some(shift) => path.shifted(shift),
                    None => Some(path.shape.clone()),
                };
                if let Some(shape) = shape {
                    window.paint_path(shape, *ink);
                }
            }
            Call::Image(call) => {
                let (bounds, whole, corners, image) = &**call;
                let (bounds, whole, corners) = shift.map_or((*bounds, *whole, *corners), |shift| {
                    let corners = shift.corners(*corners);
                    (shift.area(*bounds), shift.area(*whole), corners)
                });
                // An image the atlas has no room for is left out of this frame.
                let _ = window.paint_image(bounds, whole, corners, image.clone(), 0, false);
            }
            Call::Shadow(call) => paint_shadow(call, shift, window),
            Call::Line(line, baseline, ink) => {
                let (baseline, scale) =
                    shift.map_or((*baseline, 1.0), |shift| (shift.at(*baseline), shift.scale));
                glyphs::paint(window, line, baseline, scale, *ink);
            }
        }
    }
}

/// Leaves out the calls up to the end of the mask they are in.
fn skip_mask(calls: &mut std::slice::Iter<'_, Call>) {
    let mut depth = 0;
    for call in calls {
        match call {
            Call::Mask(_) => depth += 1,
            Call::MaskEnd if depth == 0 => return,
            Call::MaskEnd => depth -= 1,
            Call::Quad(_) | Call::Path(_) | Call::Image(_) | Call::Shadow(_) | Call::Line(..) => {}
        }
    }
}

fn paint_shadow(
    (bounds, corners, shadow): &(Area, Corners<Pixels>, BoxShadow),
    shift: Option<&Shift>,
    window: &mut Window,
) {
    let (bounds, corners, shadow) = shift.map_or_else(
        || (*bounds, *corners, shadow.clone()),
        |shift| {
            let scaled = |length: Pixels| length * shift.scale;
            let shadow = BoxShadow {
                offset: shadow.offset.map(scaled),
                blur_radius: scaled(shadow.blur_radius),
                spread_radius: scaled(shadow.spread_radius),
                ..shadow.clone()
            };
            (shift.area(*bounds), shift.corners(*corners), shadow)
        },
    );
    let shadows = std::slice::from_ref(&shadow);
    if shadow.inset {
        window.paint_inset_shadows(bounds, corners, shadows);
    } else {
        window.paint_drop_shadows(bounds, corners, shadows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, size};

    fn area(x: f32, y: f32, side: f32) -> Area {
        Bounds::new(point(px(x), px(y)), size(px(side), px(side)))
    }

    #[test]
    fn a_shift_keeps_the_place_on_the_card() {
        let from = Place {
            origin: point(px(10.0), px(20.0)),
            zoom: 0.5,
        };
        let to = Place {
            origin: point(px(-4.0), px(7.0)),
            zoom: 1.0,
        };
        let shift = Shift::new(from, to);
        assert_eq!(shift.at(from.origin), to.origin);
        assert_eq!(shift.area(area(11.0, 22.0, 3.0)), area(-2.0, 11.0, 6.0));
        let mapped = shift
            .transform()
            .transform_point(gpui::Transform::identity().transform_point([11.0, 22.0].into()));
        assert_eq!((mapped.x, mapped.y), (-2.0, 11.0));
    }

    #[test]
    fn a_mask_without_calls_is_not_kept() {
        let place = Place {
            origin: Point::default(),
            zoom: 1.0,
        };
        let mut recording = Recording::new(place, area(0.0, 0.0, 100.0));
        recording.keep(None, || {
            assert!(begin_mask(area(50.0, 50.0, 100.0)));
            assert_eq!(recorded_mask(), Some(area(50.0, 50.0, 50.0)));
            assert!(begin_mask(area(0.0, 0.0, 60.0)));
            assert_eq!(recorded_mask(), Some(area(50.0, 50.0, 10.0)));
            end_mask();
            end_mask();
        });
        assert_eq!(recording.len(), 0);
        assert_eq!(recorded_mask(), None);
    }
}
