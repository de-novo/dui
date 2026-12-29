//! Numeric updates for bodies whose references, callbacks and contact
//! graph belong to the SDK host. Read the result before the next call.
use std::cell::Cell;
thread_local! {static STATE:Cell<[f64;4]>=const{Cell::new([0.;4])};}
fn state(x: f64, y: f64, z: f64, w: f64) -> *const f64 {
    STATE.with(|result| {
        result.set([x, y, z, w]);
        result.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn body_drag(
    x: f64,
    y: f64,
    spin: f64,
    resistance: f64,
    angular: f64,
    turns: bool,
    step: f64,
) -> *const f64 {
    let factor = 1. / (1. + step * resistance);
    state(
        x * factor,
        y * factor,
        if turns {
            spin / (1. + step * angular)
        } else {
            0.
        },
        0.,
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn body_push(
    x: f64,
    y: f64,
    h: f64,
    v: f64,
    seconds: f64,
    mass: f64,
    inertia: f64,
) -> *const f64 {
    state(
        100. * x * seconds / mass,
        100. * y * seconds / mass,
        100. * (h * y - v * x) * seconds / inertia,
        0.,
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn body_mass(
    anchored: bool,
    turns: bool,
    density: f64,
    area: f64,
    spread: f64,
) -> *const f64 {
    let mass = if anchored {
        f64::INFINITY
    } else {
        density * area / 10000.
    };
    state(
        mass,
        if anchored || !turns {
            f64::INFINITY
        } else {
            mass * spread
        },
        0.,
        0.,
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn body_line(x: f64, y: f64, a: f64, b: f64, c: f64, d: f64) -> *const f64 {
    let (u, v) = (c - a, d - b);
    let denom = u * u + v * v;
    let share = (((x - a) * u + (y - b) * v) / if denom == 0. { 1. } else { denom }).clamp(0., 1.);
    state(a + share * u, b + share * v, 0., 0.)
}
#[unsafe(no_mangle)]
pub extern "C" fn joint_spring(
    ease: f64,
    length: f64,
    rest: f64,
    frequency: f64,
    damping: f64,
    seconds: f64,
) -> *const f64 {
    let turning = 2. * std::f64::consts::PI * frequency;
    let stiffness = turning * turning / ease;
    let soft = if frequency != 0. {
        1. / (seconds * ((2. * damping * turning) / ease + seconds * stiffness))
    } else {
        0.
    };
    state(soft, (length - rest) * seconds * stiffness * soft, 0., 0.)
}
#[unsafe(no_mangle)]
pub extern "C" fn joint_pull(
    x: f64,
    y: f64,
    lever: f64,
    vx: f64,
    vy: f64,
    spin: f64,
    ox: f64,
    oy: f64,
    other: bool,
    back: f64,
    soft: f64,
    pulled: f64,
    ease: f64,
) -> f64 {
    let apart = if other { x * ox + y * oy } else { 0. } - (x * vx + y * vy + spin * lever);
    -(apart + back + soft * pulled) / (ease + soft)
}
#[unsafe(no_mangle)]
pub extern "C" fn impact_push(
    side: f64,
    impulse: f64,
    x: f64,
    y: f64,
    u: f64,
    v: f64,
    mass: f64,
    inertia: f64,
) -> *const f64 {
    let by = side * impulse;
    state(
        by * x / mass,
        by * y / mass,
        by * (u * y - v * x) / inertia,
        0.,
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn impact_speed(x: f64, y: f64, u: f64, v: f64, vx: f64, vy: f64, spin: f64) -> f64 {
    (vx - spin * v) * x + (vy + spin * u) * y
}
#[unsafe(no_mangle)]
pub extern "C" fn impact_ease(
    total: f64,
    x: f64,
    y: f64,
    u: f64,
    v: f64,
    mass: f64,
    inertia: f64,
) -> f64 {
    total + 1. / mass + (u * y - v * x).powi(2) / inertia
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pair_uses_the_lever_on_both_sides() {
        impact_push(-1., 4., 0., 1., 3., 2., 2., 6.);
        assert_eq!(STATE.get(), [-0., -2., -2., 0.]);
        assert_eq!(impact_ease(0., 0., 1., 3., 2., 2., 6.), 2.);
        assert_eq!(impact_speed(0., 1., 3., 2., 0., 2., 1.), 5.);
    }
    #[test]
    fn closest_point_includes_a_degenerate_edge() {
        body_line(2., 3., 1., 1., 1., 1.);
        assert_eq!(STATE.get(), [1., 1., 0., 0.]);
        body_line(3., 4., 0., 1., 2., 1.);
        assert_eq!(STATE.get(), [2., 1., 0., 0.]);
    }
    #[test]
    fn anchor_and_rigid_joint() {
        body_mass(true, true, 1., 100., 1.);
        assert!(STATE.get()[1].is_infinite());
        joint_spring(1., 4., 6., 0., 0., 1. / 120.);
        assert_eq!(STATE.get()[0], 0.);
        assert_eq!(
            joint_pull(1., 0., 0., 4., 0., 0., 1., 0., true, 0., 0., 0., 2.),
            1.5
        );
    }
}
