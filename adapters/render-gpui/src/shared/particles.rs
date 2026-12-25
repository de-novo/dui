//! Particles, in the settled frame the model defines, over the background of their element and
//! under its content. Boxes of one color in the plane are filled as they are; pictures, light
//! that adds up and depth go through a drawing.

use super::{
    borders::fill_polygons,
    drawing,
    painter::{SharedPainter, hidden},
    style_values::{frame, with_opacity},
};
use crate::{hsla, paint_order::Painted};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{App, Bounds, Pixels, Point, Window, point, px, size};
use serde::Deserialize;

const FLAT: [[f64; 4]; 4] = dui_layout::transform::IDENTITY;

impl SharedPainter<'_> {
    pub(super) fn paint_particles(&self, of: &Painted<'_>, window: &mut Window, cx: &App) {
        let node = of.node;
        let entry = self.context.nodes.get(&node.id);
        let Some(particles) = entry.and_then(|entry| entry.get("particles")) else {
            return;
        };
        let Ok(particles) = sm::Particles::deserialize(particles) else {
            return;
        };
        if of.opacity <= 0.0 || hidden(self.values(node).as_ref()) {
            return;
        }
        if particles.needs_drawing() {
            self.draw_particles(&particles, node, of.opacity, (window, cx));
        } else {
            fill_particles(&particles, node, (self.scale, of.opacity), window);
        }
    }

    fn draw_particles(
        &self,
        particles: &sm::Particles,
        node: &BoxNode,
        opacity: f32,
        (window, cx): (&mut Window, &App),
    ) {
        let origin = frame(node).origin;
        let mask = crate::transform::local_mask(window);
        let unit = |length: Pixels| f64::from(f32::from(length) / self.scale);
        let view = sm::ParticleView {
            page: node.particle_view.as_deref().copied().unwrap_or(FLAT),
            area: [
                unit(mask.left() - origin.x),
                unit(mask.top() - origin.y),
                unit(mask.right() - origin.x),
                unit(mask.bottom() - origin.y),
            ],
            density: f64::from(window.scale_factor() * self.scale),
        };
        let Some(([left, top], picture)) = particles.drawn(&view) else {
            return;
        };
        let length = |value: f64| px(value as f32 * self.scale);
        let draw = Bounds {
            origin: origin + point(length(left), length(top)),
            size: size(length(picture.width), length(picture.height)),
        };
        let key = format!("{}*particles*{left}*{top}", node.id);
        let image = drawing::placed(self, (node, &key), &picture, (draw, opacity), (window, cx));
        if let Some(image) = image {
            super::image_paint::rounded_image(
                window,
                (draw, Default::default()),
                draw,
                &crate::color_filter::image(image),
            );
        }
    }
}

fn fill_particles(
    particles: &sm::Particles,
    node: &BoxNode,
    (scale, opacity): (f32, f32),
    window: &mut Window,
) {
    let origin = frame(node).origin;
    for particle in particles.settled() {
        let part = |value: f64| (value * 255.0).round() as u32;
        let [red, green, blue, alpha] = particle.color.map(part);
        let ink = with_opacity(hsla(red << 24 | green << 16 | blue << 8 | alpha), opacity);
        let middle = point(
            origin.x + px(particle.x as f32 * scale),
            origin.y + px(particle.y as f32 * scale),
        );
        let (width, height) = (
            particle.width as f32 * scale,
            particle.height as f32 * scale,
        );
        let shape = turned_shape(middle, (width, height), particle.angle, particle.round);
        fill_polygons(&[shape], ink, window);
    }
}

/// A turned rectangle or ellipse as a polygon.
fn turned_shape(
    middle: Point<Pixels>,
    (width, height): (f32, f32),
    degrees: f64,
    round: bool,
) -> Vec<Point<Pixels>> {
    let (sin, cos) = (degrees.to_radians() as f32).sin_cos();
    let at = |x: f32, y: f32| {
        let (x, y) = (x * width / 2.0, y * height / 2.0);
        point(
            middle.x + px(x * cos - y * sin),
            middle.y + px(x * sin + y * cos),
        )
    };
    if !round {
        return vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
    }
    let steps = 32;
    (0..steps)
        .map(|step| {
            let turn = std::f32::consts::TAU * step as f32 / steps as f32;
            at(turn.cos(), turn.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_turn_swaps_the_sides_of_a_particle() {
        let turned = turned_shape(point(px(10.0), px(10.0)), (8.0, 2.0), 90.0, false);
        let xs = turned.iter().map(|at| f32::from(at.x));
        let ys = turned.iter().map(|at| f32::from(at.y));
        assert!((xs.fold(0.0, f32::max) - 11.0).abs() < 1e-4);
        assert!((ys.fold(0.0, f32::max) - 14.0).abs() < 1e-4);
    }
}
