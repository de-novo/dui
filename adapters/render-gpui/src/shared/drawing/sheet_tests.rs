//! What only the pixels of a sheet can show: pictures, paints of two paints, linear light,
//! hard edges, filters SVG has no words for, projections and the element's own content.

use super::{
    markup::NO_BOXES,
    sheet::{Bitmap, Pictures, Tools, draw},
};
use crate::raster::{Pixel, Place, Raster};
use dui_core::source_model as sm;
use serde_json::{Value, json};

/// An archive file of a red and a blue pixel, and an element that is green all over.
struct Fakes;

impl Pictures for Fakes {
    fn asset(&self, asset: &str, _: f64) -> Option<Bitmap> {
        (asset == "two").then(|| Bitmap {
            bytes: vec![0, 0, 255, 255, 255, 0, 0, 255],
            size: (2, 1),
            natural: (2.0, 1.0),
        })
    }

    fn element(&self, _: Option<&str>, scale: f64, (x, y): (f64, f64)) -> Option<Raster> {
        let side = |length: f64| (length * scale).round() as i32;
        let (width, height) = (side(4.0), side(2.0));
        Some(Raster {
            left: x.round() as i32,
            top: y.round() as i32,
            width,
            height,
            scale: scale as f32,
            place: Place::default(),
            pixels: vec![[0.0, 1.0, 0.0, 1.0]; (width * height) as usize],
        })
    }

    fn element_size(&self, _: &str) -> Option<(f64, f64)> {
        Some((4.0, 2.0))
    }
}

/// A drawing of 20 by 10 units at one pixel each.
fn drawn(commands: Value, color_space: &str) -> Raster {
    let drawing: sm::Drawing = serde_json::from_value(json!({
        "source": "compose-draw-scope", "width": 20.0, "height": 10.0,
        "commands": commands, "colorSpace": color_space
    }))
    .expect("drawing");
    raster(&drawing)
}

fn raster(drawing: &sm::Drawing) -> Raster {
    let tools = Tools {
        fonts: &|font: &sm::DrawFont| (font.families.join(", "), None),
        letters: None,
        boxes: &NO_BOXES,
        pictures: &Fakes,
    };
    draw(drawing, 1.0, tools).expect("raster")
}

/// The straight color at `x`, `y` in 8 bits: red, green, blue, alpha.
fn at(raster: &Raster, x: i32, y: i32) -> [u8; 4] {
    let pixel: Pixel = raster.pixels[(y * raster.width + x) as usize];
    super::light::unpremultiplied(pixel).map(|value| (value * 255.0).round() as u8)
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Value {
    json!({"segments": [
        {"kind": "move", "x": x, "y": y}, {"kind": "line", "x": x + width, "y": y},
        {"kind": "line", "x": x + width, "y": y + height},
        {"kind": "line", "x": x, "y": y + height}, {"kind": "close"}]})
}

fn fill(path: Value, source: Value, more: Value) -> Value {
    let mut paint = json!({"source": source, "opacity": 1.0, "blend": "source-over"});
    if let (Some(paint), Some(more)) = (paint.as_object_mut(), more.as_object()) {
        paint.extend(more.clone());
    }
    json!({"op": "fill", "path": path, "paint": paint, "fillRule": "nonzero"})
}

fn color(value: &str) -> Value {
    json!({"kind": "color", "color": value})
}

fn image(more: Value) -> Value {
    let mut out = json!({"op": "image", "image": {"kind": "asset", "asset": "two"},
        "x": 0.0, "y": 0.0, "opacity": 1.0, "blend": "source-over", "interpolation": "none"});
    if let (Some(out), Some(more)) = (out.as_object_mut(), more.as_object()) {
        out.extend(more.clone());
    }
    out
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const NOTHING: [u8; 4] = [0; 4];

#[test]
fn a_picture_without_a_size_has_its_own_and_hangs_on_its_anchor() {
    let raster = drawn(
        json!([image(
            json!({"x": 10.0, "y": 5.0, "anchor": [0.5, 0.0], "pixelsPerUnit": 0.5})
        )]),
        "srgb",
    );
    // Two pixels of two units each, centered on x = 10.
    assert_eq!(
        [8, 9, 10, 11].map(|x| at(&raster, x, 5)),
        [RED, RED, BLUE, BLUE]
    );
    assert_eq!([7, 12].map(|x| at(&raster, x, 5)), [NOTHING, NOTHING]);
    assert_eq!(at(&raster, 9, 7), NOTHING);
    let part = image(json!({"sourceRect": [1.0, 0.0, 1.0, 1.0], "width": 3.0, "height": 3.0}));
    assert_eq!(at(&drawn(json!([part]), "srgb"), 0, 0), BLUE);
}

/// The pictures of Core Image recipes as archive files, beside those AppKit drew itself.
struct Recipes;

impl Recipes {
    fn file(name: &str) -> image::RgbaImage {
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/native-core-image"
        );
        image::open(format!("{folder}/{name}"))
            .expect("fixture")
            .into_rgba8()
    }
}

impl Pictures for Recipes {
    fn asset(&self, asset: &str, _: f64) -> Option<Bitmap> {
        let mut file = Self::file(asset);
        for pixel in file.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let (width, height) = file.dimensions();
        Some(Bitmap {
            bytes: file.into_raw(),
            size: (width, height),
            natural: (f64::from(width), f64::from(height)),
        })
    }

    fn element(&self, _: Option<&str>, _: f64, _: (f64, f64)) -> Option<Raster> {
        None
    }

    fn element_size(&self, _: &str) -> Option<(f64, f64)> {
        None
    }
}

fn recipe_tools() -> Tools<'static> {
    Tools {
        fonts: &|font: &sm::DrawFont| (font.families.join(", "), None),
        letters: None,
        boxes: &NO_BOXES,
        pictures: &Recipes,
    }
}

/// The largest difference between two pictures of one size in a channel, with the alpha in it.
fn furthest(own: &image::RgbaImage, ours: &Raster) -> f32 {
    assert_eq!((ours.width as u32, ours.height as u32), own.dimensions());
    own.pixels()
        .zip(&ours.pixels)
        .flat_map(|(own, ours)| {
            let alpha = f32::from(own[3]) / 255.0;
            (0..4).map(move |part| {
                let own = f32::from(own[part]) * if part == 3 { 1.0 } else { alpha };
                (own - ours[part] * 255.0).abs()
            })
        })
        .fold(0.0, f32::max)
}

#[test]
fn a_core_image_recipe_is_enlarged_like_appkit_does() {
    let text = include_str!("../../../../../fixtures/native-core-image/drawings.json");
    let recorded: Value = serde_json::from_str(text).expect("fixture");
    for (name, case) in recorded["cases"].as_object().expect("cases") {
        let drawing: sm::Drawing = serde_json::from_value(case.clone()).expect("drawing");
        let ours = draw(&drawing, 2.0, recipe_tools()).expect("raster");
        let own = Recipes::file(&format!("app-{name}.png"));
        let largest = furthest(&own, &ours);
        assert!(largest <= 3.0, "{name}: {largest} of 255");
    }
}

#[test]
fn a_picture_shrinks_like_core_graphics_draws_it() {
    for (width, height) in [
        (33.0, 24.0),
        (22.0, 16.0),
        (13.0, 9.0),
        (5.0, 4.0),
        (20.0, 64.0),
        (30.5, 20.25),
    ] {
        let drawing: sm::Drawing = serde_json::from_value(json!({
            "source": "core-graphics",
            "width": f64::ceil(width),
            "height": f64::ceil(height),
            "commands": [{
                "op": "image",
                "image": {"kind": "asset", "asset": "dots.png"},
                "x": 0.0, "y": 0.0, "width": width, "height": height,
                "interpolation": "stepped", "opacity": 1.0, "blend": "source-over"
            }]
        }))
        .expect("drawing");
        let ours = draw(&drawing, 1.0, recipe_tools()).expect("raster");
        let own = Recipes::file(&format!("shrunk-{width:?}x{height:?}.png"));
        let largest = furthest(&own, &ours);
        assert!(largest <= 3.0, "{width}x{height}: {largest} of 255");
    }
}

#[test]
fn an_image_paint_goes_on_as_its_tiles_say() {
    let row = |tile: &str| {
        let source = json!({"kind": "image", "image": {"kind": "asset", "asset": "two"},
            "x": 4.0, "y": 0.0, "tileX": tile, "tileY": "repeat", "interpolation": "none"});
        let raster = drawn(
            json!([fill(rect(0.0, 0.0, 20.0, 10.0), source, json!({}))]),
            "srgb",
        );
        [2, 3, 4, 5, 6, 7].map(|x| at(&raster, x, 6))
    };
    assert_eq!(row("repeat"), [RED, BLUE, RED, BLUE, RED, BLUE]);
    assert_eq!(row("reflect"), [BLUE, RED, RED, BLUE, BLUE, RED]);
    assert_eq!(row("pad"), [RED, RED, RED, BLUE, BLUE, BLUE]);
    assert_eq!(
        row("decal"),
        [NOTHING, NOTHING, RED, BLUE, NOTHING, NOTHING]
    );
}

#[test]
fn two_paints_are_mixed_before_they_are_painted() {
    let source = json!({"kind": "composite", "destination": color("#ff0000ff"),
        "source": color("#00000080"), "blend": "destination-in"});
    let raster = drawn(
        json!([
            fill(rect(0.0, 0.0, 20.0, 10.0), color("#0000ffff"), json!({})),
            fill(rect(0.0, 0.0, 10.0, 10.0), source, json!({}))
        ]),
        "srgb",
    );
    // The mask reaches only the red, not the blue below.
    assert_eq!(at(&raster, 5, 5), [128, 0, 127, 255]);
    assert_eq!(at(&raster, 15, 5), BLUE);
}

#[test]
fn half_white_over_black_is_188_in_linear_light() {
    let commands = json!([
        fill(rect(0.0, 0.0, 20.0, 10.0), color("#000000ff"), json!({})),
        fill(rect(0.0, 0.0, 10.0, 10.0), color("#ffffff80"), json!({}))
    ]);
    // As Chrome draws it on a canvas of the color space `srgb-linear`.
    assert_eq!(at(&drawn(commands.clone(), "srgb-linear"), 5, 5)[0], 188);
    assert_eq!(at(&drawn(commands, "srgb"), 5, 5)[0], 128);
}

#[test]
fn a_hard_edge_paints_the_pixels_whose_centers_are_inside() {
    let commands = |smooth: bool| {
        json!([fill(
            rect(2.4, 2.0, 5.2, 4.0),
            color("#ff0000ff"),
            json!({"antialias": smooth})
        )])
    };
    let hard = drawn(commands(false), "srgb");
    assert_eq!([1, 2, 7, 8].map(|x| at(&hard, x, 3)[3]), [0, 255, 255, 0]);
    let smooth = drawn(commands(true), "srgb");
    assert!((1..255).contains(&at(&smooth, 2, 3)[3]));
}

#[test]
fn the_backdrop_is_what_the_open_layers_show() {
    let raster = drawn(
        json!([
            fill(rect(0.0, 0.0, 10.0, 10.0), color("#ff0000ff"), json!({})),
            {"op": "beginLayer", "opacity": 1.0, "blend": "source-over",
             "filters": [{"kind": "offset", "dx": 10.0, "dy": 0.0}]},
            fill(rect(0.0, 0.0, 5.0, 10.0), json!({"kind": "backdrop"}), json!({})),
            {"op": "endLayer"}
        ]),
        "srgb",
    );
    assert_eq!([5, 12, 17].map(|x| at(&raster, x, 5)), [RED, RED, NOTHING]);
}

#[test]
fn filters_without_words_in_svg_work_on_the_pixels() {
    let layer = |filter: Value| {
        drawn(
            json!([
                {"op": "beginLayer", "opacity": 1.0, "blend": "source-over", "filters": [filter]},
                fill(rect(5.0, 2.0, 5.0, 5.0), color("#ff000080"), json!({})),
                fill(rect(10.0, 2.0, 5.0, 5.0), color("#ff0000ff"), json!({})),
                {"op": "endLayer"}
            ]),
            "srgb",
        )
    };
    let raster = layer(json!({"kind": "alphaThreshold", "min": 0.4, "max": 0.6,
        "color": "#0000ffff"}));
    assert_eq!(
        [2, 7, 12].map(|x| at(&raster, x, 4)),
        [NOTHING, BLUE, NOTHING]
    );
    // A sharp shadow of what is empty, two units down, falls around the shape and in it.
    let raster = layer(
        json!({"kind": "shadow", "color": "#0000ffff", "stdDeviation": 0.0,
        "dx": 0.0, "dy": 2.0, "above": true, "inverted": true}),
    );
    assert_eq!(
        [1, 3, 5, 8].map(|y| at(&raster, 12, y)),
        [BLUE, BLUE, RED, NOTHING]
    );
}

#[test]
fn a_blur_reads_past_the_edges_what_its_tiles_say() {
    let edges = |past: &str| {
        let filter = json!({"kind": "blur", "stdDeviationX": 1.0, "stdDeviationY": 1.0,
            "past": past});
        let raster = drawn(
            json!([
                {"op": "beginLayer", "opacity": 1.0, "blend": "source-over", "filters": [filter]},
                fill(rect(0.0, 0.0, 10.0, 10.0), color("#ff0000ff"), json!({})),
                {"op": "endLayer"}
            ]),
            "srgb",
        );
        [0, 19].map(|x| i32::from(at(&raster, x, 4)[3]))
    };
    // The drawing is 20 wide and filled up to 10: half of the pixels past the left edge
    // are the fill's own, half of those past the right edge are the fill again.
    assert_eq!(edges("pad"), [255, 0]);
    assert_eq!(edges("reflect"), [255, 0]);
    assert_eq!(edges("repeat")[0], edges("decal")[0]);
    assert!(edges("decal")[0] < 200 && edges("decal")[1] == 0);
    assert_eq!(edges("repeat")[1] + edges("repeat")[0], 255);
}

#[test]
fn a_layer_is_seen_through_its_projection() {
    // The row at y comes from y / (1 - y / 20) and is narrower by 1 + y' / 20.
    let raster = drawn(
        json!([
            {"op": "beginLayer", "opacity": 1.0, "blend": "source-over",
             "projection": [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.05, 1.0]},
            fill(rect(0.0, 0.0, 20.0, 10.0), color("#ff0000ff"), json!({})),
            {"op": "endLayer"}
        ]),
        "srgb",
    );
    assert_eq!([0, 5].map(|y| at(&raster, 1, y)), [RED, RED]);
    // The lower edge at y' = 10 comes to 10 / 1.5, where the layer is 20 / 1.5 wide.
    assert_eq!(at(&raster, 1, 7), NOTHING);
    assert_eq!([12, 17].map(|x| at(&raster, x, 5)), [RED, NOTHING]);
}

#[test]
fn content_and_children_are_pictures_among_the_commands() {
    let raster = drawn(
        json!([
            {"op": "beginLayer", "opacity": 0.5, "blend": "source-over"},
            {"op": "content"},
            {"op": "endLayer"},
            {"op": "image", "image": {"kind": "element", "element": "a"}, "x": 10.0, "y": 4.0,
             "width": 8.0, "height": 4.0, "opacity": 1.0, "blend": "source-over"}
        ]),
        "srgb",
    );
    assert_eq!(at(&raster, 1, 1), [0, 255, 0, 128]);
    assert_eq!(
        [10, 17, 18].map(|x| at(&raster, x, 7)),
        [GREEN, GREEN, NOTHING]
    );
}

/// Core Animation on macOS 26.5: particles 100 in front of a plane that is seen from 500 are
/// a quarter larger, and the light of additive ones adds up.
#[test]
fn near_particles_are_larger_and_additive_ones_add_their_light() {
    let cell = |color: [f64; 4]| json!({"rate": 1, "lifetime": 1, "width": 8, "height": 8, "color": color});
    let particles: sm::Particles = serde_json::from_value(json!({
        "x": 10, "y": 10, "z": 100, "shape": "point", "additive": true,
        "cells": [cell([1.0, 0.0, 0.0, 1.0]), cell([0.0, 0.0, 1.0, 1.0])]
    }))
    .expect("particles");
    let view = sm::ParticleView {
        // The viewer stands over the middle of the particles.
        page: [
            [1.0, 0.0, -0.02, 0.0],
            [0.0, 1.0, -0.02, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, -0.002, 1.0],
        ],
        area: [0.0, 0.0, 20.0, 20.0],
        density: 1.0,
    };
    let (corner, drawing) = particles.drawn(&view).expect("in view");
    assert_eq!(corner, [5.0, 5.0]);
    assert_eq!((drawing.width, drawing.height), (10.0, 10.0));
    assert_eq!(at(&raster(&drawing), 5, 5), [255, 0, 255, 255]);
}
