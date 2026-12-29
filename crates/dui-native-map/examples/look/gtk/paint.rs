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
/// A color as the pictures write it. Digits that it does not have are full, and wrong ones are none.
pub(crate) fn channels(hex: &str) -> Paint {
    [1, 3, 5, 7].map(|start| {
        if start < hex.len() {
            byte(hex, start) / 255.
        } else {
            1.
        }
    })
}
/// Two hexadecimal digits, or the one that stands before anything else.
pub(crate) fn byte(hex: &str, start: usize) -> f64 {
    let digits = hex.chars().skip(start).take(2);
    let digits = digits.map_while(|digit| digit.to_digit(16));
    digits
        .fold(None, |byte, digit| Some(byte.unwrap_or(0) * 16 + digit))
        .map_or(f64::NAN, f64::from)
}
/// A color as a table writes it, such as `$text/0.1 over $view`. `read` gives the paint of a token
/// or of a plain color.
pub(crate) fn resolve<E>(
    color: &str,
    mut read: impl FnMut(&str) -> Result<Paint, E>,
) -> Result<Paint, E> {
    // Look up the topmost token first. Composite from the bottom to retain the
    // exact order of floating-point operations for translucent layers.
    let mut layers = Vec::new();
    for layer in color.split(" over ") {
        let mut parts = layer.split('/');
        let mut paint = read(parts.next().unwrap_or_default())?;
        if let Some(opacity) = parts.next() {
            paint[3] *= opacity.parse().unwrap_or(f64::NAN);
        }
        layers.push(paint);
    }
    let below = layers.pop().unwrap_or([0.; 4]);
    Ok(layers
        .into_iter()
        .rev()
        .fold(below, |under, top| composite(top, under)))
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
    fn the_upper_layer_covers_the_lower_one() {
        let p = composite([1., 0., 0., 0.5], [0., 0., 1., 0.5]);
        assert!(shows(p, [2. / 3., 0., 1. / 3., 0.75]));
    }
    #[test]
    fn a_written_color_is_read_from_its_topmost_layer() {
        let mut asked = Vec::new();
        let found = resolve("$ink/0.5 over #0000ff80", |name| {
            asked.push(name.to_owned());
            Ok::<_, String>(channels(if name == "$ink" { "#ff0000" } else { name }))
        });
        let below = [0., 0., 1., 128. / 255.];
        assert_eq!(found, Ok(composite([1., 0., 0., 0.5], below)));
        assert_eq!(asked, ["$ink", "#0000ff80"]);
        assert_eq!(
            resolve("$gone", |name| Err(name.to_owned())),
            Err("$gone".to_owned())
        );
        assert_eq!([byte("#1x", 1), byte("#aB", 1)], [1., 171.]);
        assert!(byte("#", 1).is_nan() && channels("#zz0000")[0].is_nan());
    }
}
