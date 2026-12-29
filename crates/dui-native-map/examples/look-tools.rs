//! Measured look builders. Only the developer tools load this synchronous Wasm module.
#![cfg(any(test, target_arch = "wasm32"))]

#[path = "look/builders/mod.rs"]
mod builders;
#[path = "look/gtk/mod.rs"]
mod gtk;
#[cfg(target_arch = "wasm32")]
#[path = "look/host.rs"]
mod host;
#[path = "look/marks.rs"]
mod marks;
#[path = "look/paint.rs"]
mod paint;
#[path = "look/selection.rs"]
mod selection;
#[path = "look/tint.rs"]
mod tint;

/// ECMAScript chooses the larger integer at a tie, including negative zero.
/// Adding 0.5 before flooring loses the distinction just below a tie.
fn nearest(n: f64) -> f64 {
    let low = n.floor();
    if n - low < 0.5 { low } else { n.ceil() }
}
#[unsafe(export_name = "look_round")]
pub extern "C" fn round(n: f64) -> f64 {
    nearest(n * 100.) / 100.
}

type Color = [u8; 4];
fn channels(s: &str) -> Color {
    [1, 3, 5, 7].map(|i| {
        s.get(i..(i + 2).min(s.len()))
            .and_then(|v| u8::from_str_radix(v, 16).ok())
            .unwrap_or(255)
    })
}
fn over([r, g, b, a]: Color, base: Color) -> Color {
    let mix = |t: u8, u: u8| {
        ((u32::from(t) * u32::from(a) + u32::from(u) * (255 - u32::from(a)) + 127) / 255) as u8
    };
    [mix(r, base[0]), mix(g, base[1]), mix(b, base[2]), 255]
}
fn hex([r, g, b, _]: Color) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}
fn near(a: Color, b: Color) -> bool {
    a.into_iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ties_choose_the_larger_integer_and_keep_zero_sign() {
        for (tie, below, at) in [
            (-1.125, -1.13, -1.12),
            (-0.005, -0.01, -0.),
            (0.005, 0., 0.01),
            (1.125, 1.12, 1.13),
        ] as [(f64, f64, f64); 4]
        {
            assert_eq!(round(tie.next_down()), below);
            for n in [tie, tie.next_up()] {
                assert_eq!(round(n).to_bits(), at.to_bits());
            }
        }
        assert_eq!(round(-0.).to_bits(), (-0f64).to_bits());
        assert_eq!(round(-0.01), -0.01);
        assert!(round(f64::NAN).is_nan());
    }
    #[test]
    fn opacity_matters_for_comparison_but_the_ground_is_opaque() {
        assert_eq!(
            hex(over(channels("#ff000080"), channels("#0000ff00"))),
            "#80007f"
        );
        assert!(near(channels("#000002fd"), channels("#000000")));
        assert!(!near(channels("#000000fc"), channels("#000000")));
    }
}

#[path = "look/inactive.rs"]
mod inactive;
