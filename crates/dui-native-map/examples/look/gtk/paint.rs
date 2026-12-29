//! GTK compares light and opacity after compositing. Its snapshots have byte
//! precision and applying a layer opacity introduces a second rounding step.
pub(crate) type Paint = [f64; 4];
pub(crate) const ROUNDING: f64 = 2.;
pub(crate) fn composite(top: Paint, base: Paint) -> Paint {
    let a = top[3] + base[3] * (1. - top[3]);
    if a == 0. {
        return [0.; 4];
    }
    let mix = |i: usize| (top[i] * top[3] + base[i] * base[3] * (1. - top[3])) / a;
    [mix(0), mix(1), mix(2), a]
}
pub(crate) fn shows(want: Paint, seen: Paint) -> bool {
    let light = |[r, g, b, a]: Paint| [r * a, g * a, b * a, a];
    light(want)
        .into_iter()
        .zip(light(seen))
        .all(|(a, b)| (a - b).abs() * 255. <= ROUNDING)
}
pub(crate) fn faded(mut paint: Paint, opacity: f64) -> String {
    paint[3] *= opacity;
    let mut result = String::from("#");
    for v in paint {
        result += &format!("{:02x}", crate::nearest(v * 255.) as u8)
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transparent_paint_has_no_light() {
        let clear = [1., 0., 1., 0.];
        assert_eq!(composite(clear, clear), [0.; 4]);
        assert!(shows(clear, [0.; 4]));
        assert!(!shows(clear, [0., 0., 0., 3. / 255.]));
    }
    #[test]
    fn layer_opacity_follows_composition() {
        let p = composite([1., 0., 0., 0.5], [0., 0., 1., 0.5]);
        assert_eq!(faded(p, 0.5), "#aa005560");
        assert!(shows(p, [2. / 3., 0., 1. / 3., 0.75]));
    }
}
