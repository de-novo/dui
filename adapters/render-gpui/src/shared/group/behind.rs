//! What a box shows of the pixels painted behind it: filtered (Filter Effects 2 §3) or under a
//! lens (`lensMagnification` with `lensFocusOffsetX` and `lensFocusOffsetY`).
//!
//! The lens is Flutter's `RawMagnifier`: a point of the box shows the point behind it that
//! lies `1 / magnification` as far from the center, moved by the focus offset
//! (`_MagnifierPainter`, `packages/flutter/lib/src/widgets/magnifier.dart`, BSD-3-Clause).

use super::{
    Drawer, Ramp, Raster, Rect, Values, clip_into, filter_passes::backdrop, glass::Glass,
    material::Material, ramp, sub_raster, vibrancy::Vibrancy,
};
use crate::{
    RenderEnv,
    color_filter::Step,
    effects,
    raster::Pixel,
    shared::{
        painter::SharedPainter,
        radii::elliptical_radii,
        style_values::{frame, keyword, length_px_value, number},
    },
};
use dui_layout::BoxNode;
use gpui::{Bounds, point, px};

/// A lens over what is behind the box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lens {
    pub(super) magnification: f32,
    /// From the center of the box to the point behind it that its center shows, in pixels.
    pub(super) focus: (f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Behind {
    /// The filters of a list in their order; a blur alone is a list of one.
    Filtered(Vec<Step>),
    Lens(Lens),
    /// Under a system material.
    Material(Material),
    /// Under glass.
    Glass(Glass),
    /// Blurred more in one place than in another.
    Ramp(Ramp),
    /// As a shade that the content of the box takes.
    Vibrancy(Vibrancy),
}

impl Lens {
    /// The lens of a box that is not a wheel, whose lens lies over its own rows.
    pub(super) fn of(values: &Values) -> Option<Self> {
        let scrolls = |axis| matches!(keyword(values, axis), Some("auto" | "scroll"));
        let wheel = ["overflow", "overflowX", "overflowY"]
            .into_iter()
            .any(scrolls)
            || values.contains_key("wheelCurvature");
        let magnification = number(values, "lensMagnification").unwrap_or(1.0) as f32;
        let offset = |name| length_px_value(values, name).unwrap_or(0.0);
        let focus = (offset("lensFocusOffsetX"), offset("lensFocusOffsetY"));
        let shows = magnification != 1.0 || focus != (0.0, 0.0);
        (!wheel && shows && magnification > 0.0 && magnification.is_finite()).then_some(Self {
            magnification,
            focus,
        })
    }

    /// The point behind the box that `at` shows, for lengths `scale` times the model's.
    fn source(self, at: (f32, f32), center: (f32, f32), scale: f32) -> (f32, f32) {
        let part = |at: f32, center: f32, focus: f32| {
            center + focus * scale + (at - center) / self.magnification
        };
        (
            part(at.0, center.0, self.focus.0),
            part(at.1, center.1, self.focus.1),
        )
    }

    /// The area behind the box that the lens shows.
    pub(super) fn area(self, border_box: Rect, scale: f32) -> Rect {
        let center = border_box.center();
        let center = (f32::from(center.x), f32::from(center.y));
        let corner = |x, y| {
            let (x, y) = self.source((f32::from(x), f32::from(y)), center, scale);
            point(px(x), px(y))
        };
        Bounds::from_corners(
            corner(border_box.left(), border_box.top()),
            corner(border_box.right(), border_box.bottom()),
        )
    }
}

impl Drawer<'_, '_> {
    /// Draws what the box shows of `out` into its own `layer`, before its content.
    pub(super) fn show_behind(
        &self,
        layer: &mut Raster,
        out: &Raster,
        node: &BoxNode,
        behind: &Behind,
    ) {
        let painter = self.painter;
        let values = painter.values(node);
        let place = (self.at(frame(node)), painter.css_pixel(&node.id));
        match behind {
            Behind::Filtered(filter) => backdrop(layer, out, place, &values, filter),
            Behind::Material(material) => {
                let steps = material.steps(painter.dark(&node.id));
                backdrop(layer, out, place, &values, &steps);
            }
            Behind::Glass(glass) => self.glass(layer, out, node, *glass),
            Behind::Lens(lens) => magnify(layer, out, place, &values, *lens),
            Behind::Ramp(blur) => {
                let (frame, unit) = place;
                ramp::backdrop(layer, out, ramp::Placed { frame, unit }, &values, blur);
            }
            // The content takes its shade once it is drawn.
            Behind::Vibrancy(_) => {}
        }
    }
}

impl Behind {
    /// What a box shows, by its own values and by the boxes around it.
    pub(super) fn at(
        painter: &SharedPainter<'_>,
        node: &BoxNode,
        values: &Values,
    ) -> Result<Option<Self>, ()> {
        let own = Self::of(values, painter.env)?;
        Ok(own.or_else(|| Vibrancy::of(painter, node).map(Self::Vibrancy)))
    }

    /// What the box's own values say, with lengths in pixels of the model. `Err` when a
    /// backdrop filter is set but cannot be read.
    fn of(values: &Values, env: &RenderEnv) -> Result<Option<Self>, ()> {
        let steps = effects::backdrop_steps(values, env).ok_or(())?;
        if !steps.is_empty() {
            return Ok(Some(Self::Filtered(steps)));
        }
        if let Some(material) = Material::of(values) {
            return Ok(Some(Self::Material(material)));
        }
        if let Some(glass) = Glass::of(values) {
            return Ok(Some(Self::Glass(glass)));
        }
        let ramp = Ramp::of(values)?.filter(|ramp| ramp.backdrop);
        Ok(ramp
            .map(Self::Ramp)
            .or_else(|| Lens::of(values).map(Self::Lens)))
    }

    /// The property it is reported under.
    pub(super) fn property(&self) -> &'static str {
        match self {
            Self::Filtered(_) => "backdropBlur",
            Self::Lens(_) => "lensMagnification",
            Self::Material(_) | Self::Glass(_) => "surfaceMaterial",
            Self::Ramp(_) => "blurRamp",
            Self::Vibrancy(_) => "contentVibrancy",
        }
    }

    /// The area behind the box that it reads, for lengths `scale` times the model's.
    pub(super) fn area(&self, border_box: Rect, scale: f32) -> Rect {
        match self {
            Self::Lens(lens) => lens.area(border_box, scale).dilate(px(1.0)),
            // A filter sees the box alone, mirrored at its edges.
            Self::Filtered(_) | Self::Material(_) | Self::Vibrancy(_) => border_box,
            Self::Glass(glass) => {
                let short = f32::from(border_box.size.width.min(border_box.size.height)) / scale;
                border_box.dilate(px(glass.sees(short) * scale))
            }
            // A sample on the edge of the box lies between a pixel inside and one outside.
            Self::Ramp(_) => border_box.dilate(px(1.0)),
        }
    }
}

/// The color of `out` at a point, mixed from the four pixels around it.
fn sampled(out: &Raster, (x, y): (f32, f32)) -> Pixel {
    let (column, row) = (
        x * out.scale - out.left as f32 - 0.5,
        y * out.scale - out.top as f32 - 0.5,
    );
    let (left, top) = (column.floor(), row.floor());
    let (across, down) = (column - left, row - top);
    let pixel = |dx: i32, dy: i32| {
        let at = |index: i32, length: i32| index.clamp(0, (length - 1).max(0));
        let (column, row) = (
            at(left as i32 + dx, out.width),
            at(top as i32 + dy, out.height),
        );
        out.pixels
            .get((row * out.width + column) as usize)
            .copied()
            .unwrap_or_default()
    };
    let parts = [
        (pixel(0, 0), (1.0 - across) * (1.0 - down)),
        (pixel(1, 0), across * (1.0 - down)),
        (pixel(0, 1), (1.0 - across) * down),
        (pixel(1, 1), across * down),
    ];
    let mut mixed = Pixel::default();
    for (pixel, share) in parts {
        for (sum, value) in mixed.iter_mut().zip(pixel) {
            *sum += value * share;
        }
    }
    mixed
}

/// Fills `layer` inside the rounded border box with what the lens shows of `out`.
fn magnify(
    layer: &mut Raster,
    out: &Raster,
    (border_box, scale): (Rect, f32),
    values: &Values,
    lens: Lens,
) {
    let Some(mut inside) = sub_raster(out, border_box) else {
        return;
    };
    let center = border_box.center();
    let center = (f32::from(center.x), f32::from(center.y));
    for row in 0..inside.height {
        for column in 0..inside.width {
            let at = lens.source(inside.centre(column, row), center, scale);
            inside.pixels[(row * inside.width + column) as usize] = sampled(out, at);
        }
    }
    clip_into(
        layer,
        &inside,
        border_box,
        elliptical_radii(values, border_box),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LengthValue, RValue};

    fn lens(entries: &[(&str, RValue)]) -> Option<Lens> {
        let values: Values = entries
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        Lens::of(&values)
    }

    /// Flutter `RawMagnifier(magnificationScale: 2, focalPointOffset: Offset(0, 40))`.
    #[test]
    fn a_lens_shows_half_as_much_around_its_focus() {
        let own = [
            ("lensMagnification", RValue::Number(2.0)),
            ("lensFocusOffsetY", RValue::Length(LengthValue::Px(40.0))),
        ];
        let lens = lens(&own).expect("a lens");
        let border_box = Bounds::from_corners(point(px(10.0), px(10.0)), point(px(90.0), px(50.0)));
        assert_eq!(lens.source((50.0, 30.0), (50.0, 30.0), 1.0), (50.0, 70.0));
        assert_eq!(lens.source((90.0, 30.0), (50.0, 30.0), 1.0), (70.0, 70.0));
        assert_eq!(
            lens.area(border_box, 1.0),
            Bounds::from_corners(point(px(30.0), px(60.0)), point(px(70.0), px(80.0)))
        );
    }

    /// Compose reads its blur between two pixels, also on the edge of the box.
    #[test]
    fn a_ramp_over_the_backdrop_reads_one_pixel_beside_the_box() {
        let ramp = RValue::Keyword("\"backdrop linear 0 0 0 1, 0 0, 1 6\"".into());
        let values = Values::from([("blurRamp".to_owned(), ramp)]);
        let behind = Behind::of(&values, &RenderEnv::default());
        let border_box = Bounds::from_corners(point(px(10.0), px(10.0)), point(px(90.0), px(50.0)));
        assert_eq!(
            behind.map(|behind| behind.map(|behind| behind.area(border_box, 1.0))),
            Ok(Some(border_box.dilate(px(1.0))))
        );
    }

    #[test]
    fn a_wheel_and_a_plain_box_have_no_lens_over_what_is_behind() {
        let two = ("lensMagnification", RValue::Number(2.0));
        assert!(lens(std::slice::from_ref(&two)).is_some());
        assert!(lens(&[two, ("overflowY", RValue::Keyword("scroll".into()))]).is_none());
        assert!(lens(&[("lensMagnification", RValue::Number(1.0))]).is_none());
    }
}
