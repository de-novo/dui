use super::*;

fn system(cell: serde_json::Value) -> Particles {
    let mut all = serde_json::json!({
        "rate": 10, "lifetime": 2, "width": 4, "height": 4, "color": [1, 0, 0, 1]
    });
    let (Some(all), Some(own)) = (all.as_object_mut(), cell.as_object()) else {
        unreachable!()
    };
    all.extend(own.clone());
    serde_json::from_value(serde_json::json!({
        "x": 50, "y": 50, "shape": "point", "seed": 7, "cells": [all]
    }))
    .unwrap()
}

#[test]
fn a_settled_frame_has_rate_times_lifetime_particles_and_never_changes() {
    // CAEmitterCell: `birthRate` a second for `lifetime` seconds are 20 at any time.
    let still = system(serde_json::json!({}));
    assert_eq!(still.settled().len(), 20);
    assert_eq!(still.settled(), still.settled());
    assert_eq!(system(serde_json::json!({"most": 5})).settled().len(), 5);
    let moving = system(serde_json::json!({"directionRange": 360, "speed": 10}));
    let mut other = moving.clone();
    other.seed = 8;
    assert_ne!(moving.settled(), other.settled());
}

#[test]
fn particles_move_fade_and_turn_with_their_age() {
    // Downwards at 10 px/s and 4 px/s² more: the oldest is 1.95 s old.
    let cell = serde_json::json!({
        "speed": 10, "direction": 90, "accelerationY": 4, "spin": 90,
        "scaleSpeed": -0.5, "colorSpeed": [0, 0, 0, -0.5]
    });
    let all = system(cell);
    let oldest = all.settled()[0];
    assert!((oldest.x - 50.0).abs() < 1e-9);
    assert!((oldest.y - (50.0 + 19.5 + 2.0 * 1.95 * 1.95)).abs() < 1e-9);
    assert!((oldest.angle - 175.5).abs() < 1e-9);
    assert!((oldest.width - 4.0 * 0.025).abs() < 1e-9);
    assert!((oldest.color[3] - 0.025).abs() < 1e-9);
}

#[test]
fn particles_begin_inside_or_on_the_shape() {
    let mut all = system(serde_json::json!({"rate": 100}));
    (all.width, all.height, all.shape) = (40.0, 20.0, ParticleOrigin::Ellipse);
    let far = |item: &Particle| {
        (((item.x - 50.0) / 20.0).powi(2) + ((item.y - 50.0) / 10.0).powi(2)).sqrt()
    };
    assert!(all.settled().iter().all(|item| far(item) <= 1.0 + 1e-9));
    all.outline = true;
    assert!(
        all.settled()
            .iter()
            .all(|item| (far(item) - 1.0).abs() < 1e-9)
    );
    all.shape = ParticleOrigin::Rectangle;
    assert!(all.settled().iter().all(|item| {
        let (x, y) = ((item.x - 50.0).abs(), (item.y - 50.0).abs());
        (x - 20.0).abs() < 1e-9 && y <= 10.0 || (y - 10.0).abs() < 1e-9 && x <= 20.0
    }));
}

#[test]
fn particles_in_a_cone_keep_their_speed_and_the_angle_to_their_way() {
    // An emitter of macOS 26.5 with `emissionRange`: the angle to the direction reaches it.
    let way = system(serde_json::json!({"rate": 400, "speed": 10, "cone": 30, "elevation": 90}));
    for item in way.settled() {
        let off = (item.x - 50.0).hypot(item.y - 50.0).atan2(item.z);
        assert!(off.to_degrees() <= 30.0 + 1e-9, "{off}");
    }
    let angles = |item: &Particle<'_>| (item.x - 50.0).hypot(item.y - 50.0).atan2(item.z);
    let frame = way.settled();
    let near = frame.iter().filter(|item| angles(item).to_degrees() < 15.0);
    let share = near.count() as f64 / frame.len() as f64;
    assert!((share - 0.5).abs() < 0.08, "{share}");
}

#[test]
fn a_particle_sets_others_free_on_its_way() {
    // The measured system of macOS 26.5: a parent moves at 40 a second, a child leaves it
    // after half a second and moves 30 a second a quarter turn to its right.
    let all = system(serde_json::json!({
        "rate": 0.5, "lifetime": 0.9, "speed": 40, "direction": 90, "scale": 2,
        "color": [0.5, 0.5, 0, 0.5], "colorSpeed": [5, 0, 0, 0], "spin": 90,
        "cells": [{"rate": 2, "lifetime": 10, "width": 4, "height": 4, "speed": 30,
            "direction": 90, "color": [0.5, 1, 1, 1]}]
    }));
    // The youngest parent is a second old: it is dead, and its child is half a second old.
    let frame = all.settled();
    let child = frame.last().expect("child");
    assert!((child.x - (50.0 - 15.0)).abs() < 1e-9 && (child.y - 70.0).abs() < 1e-9);
    assert_eq!((child.width, child.angle), (8.0, 45.0));
    // Half of the red that the parent would have without a limit, 3.
    assert_eq!(child.color, [1.0, 0.5, 0.0, 0.5]);
    assert!(frame.iter().all(|item| item.width == 8.0));
}

#[test]
fn particles_begin_at_the_corners_and_sides_of_a_box() {
    let mut all = system(serde_json::json!({"rate": 200}));
    (all.width, all.height, all.depth) = (40.0, 20.0, 10.0);
    all.shape = ParticleOrigin::Box;
    let ends = |item: &Particle<'_>| {
        let far = [item.x - 50.0, item.y - 50.0, item.z];
        let half = [20.0, 10.0, 5.0];
        assert!((0..3).all(|axis| far[axis].abs() <= half[axis] + 1e-9));
        (0..3)
            .filter(|axis| (far[*axis].abs() - half[*axis]).abs() < 1e-9)
            .count()
    };
    let least = |all: &Particles| all.settled().iter().map(ends).min();
    assert_eq!(least(&all), Some(0));
    all.on = Some(ParticlePlace::Sides);
    assert_eq!(least(&all), Some(1));
    (all.on, all.outline) = (None, true);
    assert_eq!(least(&all), Some(2));
    (all.on, all.outline) = (Some(ParticlePlace::Corners), false);
    assert_eq!(least(&all), Some(3));
    all.shape = ParticleOrigin::Ball;
    assert!(
        all.settled()
            .iter()
            .all(|item| (item.x, item.z) == (50.0, 0.0))
    );
}

#[test]
fn the_order_of_one_cell_does_not_mix_with_the_next() {
    let mut all = system(serde_json::json!({"rate": 2, "speed": 10, "accelerationZ": -5}));
    all.cells.push(all.cells[0].clone());
    let depths = |all: &Particles| all.settled().iter().map(|item| item.z).collect::<Vec<_>>();
    let oldest_first = depths(&all);
    assert!(oldest_first[..4].is_sorted() && oldest_first[3] > oldest_first[4]);
    all.order = ParticleOrder::FarthestFirst;
    assert_eq!(depths(&all), oldest_first);
    all.order = ParticleOrder::NewestFirst;
    assert!(depths(&all)[..4].is_sorted_by(|a, b| a >= b));
}

/// The middle and width of the only particle as the drawing places it, for a viewer 500 away
/// from the middle of a box of 400.
fn seen(mut all: Particles, own: [[f64; 4]; 4]) -> (f64, f64) {
    all.cells[0].rate = 0.5;
    (all.x, all.y) = (240.0, 200.0);
    // The perspective and the box's own matrix around its middle.
    let mut page = [[0.0; 4]; 4];
    for (row, line) in page.iter_mut().enumerate() {
        for (column, value) in line.iter_mut().enumerate() {
            let sees = |k: usize| match row {
                3 => own[3][k] - own[2][k] / 500.0,
                _ => own[row][k],
            };
            *value = sees(column);
            if column == 3 {
                *value -= 200.0 * (sees(0) + sees(1));
            }
        }
    }
    for column in 0..4 {
        let w = page[3][column];
        page[0][column] += 200.0 * w;
        page[1][column] += 200.0 * w;
    }
    let view = ParticleView {
        page,
        area: [-1000.0, -1000.0, 1000.0, 1000.0],
        density: 1.0,
    };
    let (corner, drawing) = all.drawn(&view).expect("drawing");
    let crate::source_model::DrawCommand::Transform { matrix } = drawing.commands[1] else {
        unreachable!("{:?}", drawing.commands);
    };
    (matrix[4] + corner[0], matrix[0] * all.cells[0].width)
}

#[test]
fn what_comes_nearer_grows_away_from_the_middle_of_the_view() {
    // An emitter at 240 of 400 pixels, 100 in front of its plane (macOS 26.5): 250, a quarter
    // larger.
    let mut all = system(serde_json::json!({"width": 8, "height": 8}));
    let flat = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    all.z = 100.0;
    let (x, width) = seen(all.clone(), flat);
    assert!(
        (x - 250.0).abs() < 1e-6 && (width - 10.0).abs() < 1e-6,
        "{x} {width}"
    );
    // Twice as large a layer moves a particle that faces the viewer, and does not enlarge it.
    (all.z, all.faces_viewer) = (0.0, true);
    let mut twice = flat;
    (twice[0][0], twice[1][1]) = (2.0, 2.0);
    let (x, width) = seen(all, twice);
    // The drawing is in the plane of the layer, which the page shows twice as large.
    assert!(
        (x - 240.0).abs() < 1e-6 && (width - 4.0).abs() < 1e-6,
        "{x} {width}"
    );
}
