//! Raw pixels used by both the host and the comparison model.
use serde_json::{Value, json};
const BLUE: [u8; 4] = [0, 96, 224, 255];
const YELLOW: [u8; 4] = [248, 208, 64, 255];
fn mark(x: usize, y: usize) -> [u8; 4] {
    if (20..60).contains(&x) && (20..60).contains(&y) {
        [0; 4]
    } else if y < 40 {
        YELLOW
    } else {
        [248, 208, 64, 128]
    }
}
fn stripes(x: usize, y: usize) -> [u8; 4] {
    if ((x + y.saturating_sub(90)) / 7).is_multiple_of(2) {
        YELLOW
    } else {
        BLUE
    }
}
fn picture(name: &str, side: usize, pixel: fn(usize, usize) -> [u8; 4]) -> Value {
    let mut bytes = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            bytes.extend(pixel(x, y))
        }
    }
    json!([name, side, bytes])
}
pub(super) fn pictures() -> [Value; 4] {
    [
        picture("mark", 80, mark),
        picture("blue", 60, |_, _| BLUE),
        picture("red", 60, |_, _| [216, 48, 40, 255]),
        picture("stripes", 180, stripes),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hole_and_half_alpha_start_on_the_measured_edges() {
        assert_eq!(mark(19, 20), YELLOW);
        assert_eq!(mark(20, 20), [0; 4]);
        assert_eq!(mark(59, 59), [0; 4]);
        assert_eq!(mark(60, 40), [248, 208, 64, 128]);
        assert_eq!(mark(79, 39), YELLOW);
    }
    #[test]
    fn stripes_slant_only_in_the_lower_half() {
        assert_eq!(stripes(6, 89), YELLOW);
        assert_eq!(stripes(6, 90), YELLOW);
        assert_eq!(stripes(6, 91), BLUE);
        assert_eq!(stripes(0, 104), YELLOW);
    }
}
