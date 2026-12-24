//! Filter passes of an effect group: the filter of the group's own raster (Filter Effects 1
//! §5), and the backdrop a backdrop filter reads (Filter Effects 2 §3).

use super::{Drawer, Grain, Ramp, clip_into, over_into, ramp, sub_raster, work};
use crate::{
    color_filter::Step,
    effects,
    raster::Raster,
    shared::{
        radii::elliptical_radii,
        style_values::{Rect, Values, color_value},
    },
};
use dui_layout::BoxNode;
use gpui::px;

impl Drawer<'_, '_> {
    /// `layer` with the group's filter applied. The filtered raster covers what the filter
    /// spreads the layer to, inside `needed`. `border_box` is the box on it.
    pub(super) fn filtered(
        &self,
        out: &Raster,
        layer: Raster,
        node: &BoxNode,
        (raw, values): (&Values, &Values),
        (border_box, needed): (Rect, Rect),
    ) -> Option<Raster> {
        let painter = self.painter;
        let env = painter.env;
        let filter = effects::steps(raw, env)?;
        let ramp = Ramp::of(raw).ok()?.filter(|ramp| !ramp.backdrop);
        if filter.is_empty() && ramp.is_none() {
            return Some(layer);
        }
        let unit = painter.css_pixel(&node.id);
        let wide = effects::filter_reach(layer.bounds(), border_box, raw, env, painter.scale);
        let wide = match &ramp {
            Some(ramp) => wide.dilate(px(2.0 * ramp.deviation() * unit)),
            None => wide,
        };
        let mut filtered = work(out, wide.intersect(&needed))?;
        over_into(&mut filtered, &layer, 1.0);
        // Filter lengths are model pixels; the raster has `scale` per layout pixel.
        let scale = painter.scale * filtered.scale;
        let current = color_value(values, "color").unwrap_or(0x000000ff);
        crate::effect_group::apply(&mut filtered, &filter, scale, current, border_box);
        let on = ramp::Placed {
            frame: border_box,
            unit,
        };
        if let Some(ramp) = &ramp {
            ramp::blur(&mut filtered, ramp, on, true);
        }
        let grain = Grain::of(raw);
        if ramp.is_some() || grain.shows(&filter) {
            grain.lay(&mut filtered, on, ramp.as_ref());
        }
        Some(filtered)
    }
}

/// The place of `index` in a row of `length` that goes on outside as its mirror image, again
/// and again.
fn mirrored(index: i32, length: i32) -> i32 {
    let index = index.rem_euclid(2 * length);
    index.min(2 * length - 1 - index)
}

/// The `steps` with no blur wider than `widest`. A row and its mirror image repeat after twice
/// its length, so a deviation of that much already gives their mean color everywhere: a wider
/// one changes nothing but the pixels it needs.
fn even(steps: &[Step], widest: f32) -> Vec<Step> {
    let mut steps = steps.to_vec();
    for step in &mut steps {
        if let Step::Blur(deviation) = step {
            *deviation = deviation.min(widest);
        }
    }
    steps
}

/// Fills `layer` with the backdrop in `out` behind `border_box`, filtered by the
/// `steps` in their order and clipped to the rounded border box (Filter Effects 2 §3). Only the backdrop
/// inside the border box is read; its edges are mirrored outward for the blur, so no
/// paint from beside the box bleeds in.
pub(super) fn backdrop(
    layer: &mut Raster,
    out: &Raster,
    (border_box, unit): (Rect, f32),
    values: &Values,
    steps: &[Step],
) {
    let Some(mut inside) = sub_raster(out, border_box) else {
        return;
    };
    over_into(&mut inside, out, 1.0);
    let scale = unit * out.scale;
    let steps = &even(steps, 2.0 * inside.width.max(inside.height) as f32 / scale);
    let reach = crate::effect_group::extent(steps)
        .into_iter()
        .fold(0.0, f32::max);
    let pad = (reach * scale).ceil().max(0.0) as i32;
    let (width, height) = (inside.width, inside.height);
    let mut padded = Raster {
        left: inside.left - pad,
        top: inside.top - pad,
        width: width + 2 * pad,
        height: height + 2 * pad,
        scale: inside.scale,
        place: inside.place,
        pixels: Vec::new(),
    };
    padded.pixels = (0..padded.height)
        .flat_map(|row| {
            let from_row = mirrored(row - pad, height);
            let inside = &inside;
            (0..padded.width).map(move |column| {
                let from_column = mirrored(column - pad, width);
                inside.pixels[(from_row * width + from_column) as usize]
            })
        })
        .collect();
    let current = color_value(values, "color").unwrap_or(0x000000ff);
    crate::effect_group::apply(&mut padded, steps, scale, current, border_box);
    let on = ramp::Placed {
        frame: border_box,
        unit,
    };
    Grain::of(values).lay(&mut padded, on, None);
    clip_into(
        layer,
        &padded,
        border_box,
        elliptical_radii(values, border_box),
    );
}

#[cfg(test)]
mod tests {
    use super::{Step, even, mirrored};

    #[test]
    fn a_blur_past_an_even_color_is_no_wider() {
        let steps = even(&[Step::Blur(900.0), Step::Blur(4.0)], 160.0);
        assert!(matches!(steps[..], [Step::Blur(a), Step::Blur(b)] if (a, b) == (160.0, 4.0)));
    }

    #[test]
    fn a_blur_wider_than_the_box_mirrors_it_again_and_again() {
        let row: Vec<i32> = (-7..8).map(|index| mirrored(index, 3)).collect();
        assert_eq!(row, [0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1]);
    }
}
