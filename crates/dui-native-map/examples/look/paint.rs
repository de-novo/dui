//! AppKit paints blurred layers using a standard deviation. The CSS blur
//! radius is twice that deviation. Retain the first candidate at a tie.
use super::nearest;
use dui_native_map::foundation::number::js_text;
fn phi(x: f64) -> f64 {
    // Abramowitz and Stegun 7.1.26
    let t = 1. / (1. + 0.3275911 * x.abs() / std::f64::consts::SQRT_2);
    let series = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let tail = series * (-x * x / 2.).exp() / 2.;
    if x < 0. { tail } else { 1. - tail }
}
pub(crate) fn shadow(profile: &[(f64, f64)], top: f64, bottom: f64) -> Option<[f64; 3]> {
    let mut best = f64::INFINITY;
    let mut result = None;
    for dy in 0..=32 {
        let down = f64::from(dy) / 2.;
        for blur in 2..=64 {
            let sigma = f64::from(blur) / 2.;
            let cover: Vec<_> = profile
                .iter()
                .map(|&(y, _)| phi((y - top - down) / sigma) - phi((y - bottom - down) / sigma))
                .collect();
            let weighted = profile
                .iter()
                .zip(&cover)
                .map(|((_, dark), value)| dark * value)
                .sum::<f64>();
            let alpha = weighted / cover.iter().map(|x| x * x).sum::<f64>();
            let error = profile
                .iter()
                .zip(cover)
                .map(|((_, dark), value)| (dark - alpha * value).powi(2))
                .sum::<f64>();
            if error < best {
                best = error;
                result = Some([down, f64::from(blur), nearest(alpha * 1000.) / 1000.]);
            }
        }
    }
    result
}
pub(crate) fn hex_byte(alpha: f64) -> String {
    let value = nearest(alpha * 255.);
    if !value.is_finite() {
        return js_text(value);
    }
    if value < 0. {
        return format!("-{:x}", -value as u64);
    }
    format!("{:02x}", value as u64)
}
pub(crate) fn disc(side: f64) -> String {
    let r = js_text(side / 2. - 0.5);
    let x = js_text(side / 2.);
    let y = js_text(side - 0.5);
    format!("M{x} 0.5A{r} {r} 0 1 1 {x} {y}A{r} {r} 0 1 1 {x} 0.5Z")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recover_the_profile_of_a_translated_slab() {
        let profile = [
            (44., 0.5),
            (52., 0.158655),
            (60., 0.02275),
            (4., 0.5),
            (-4., 0.158655),
        ]
        .map(|(y, dark)| (y, dark * 0.2));
        assert_eq!(shadow(&profile, 0., 40.), Some([4., 16., 0.2]));
        let [offset, blur, alpha] = shadow(&[], 0., 40.).expect("empty sum has zero error");
        assert_eq!([offset, blur], [0., 2.]);
        assert!(alpha.is_nan());
        assert_eq!(shadow(&[(15., 0.)], 0., 40.), Some([0., 2., 0.]));
    }
    #[test]
    fn window_lights_leave_half_a_point_and_use_unclamped_alpha() {
        assert_eq!(
            disc(12.),
            "M6 0.5A5.5 5.5 0 1 1 6 11.5A5.5 5.5 0 1 1 6 0.5Z"
        );
        assert_eq!(hex_byte(0.5), "80");
        assert_eq!(hex_byte(0.02), "05");
        assert_eq!(hex_byte(2.), "1fe");
    }
}
