//! Only primitive facts cross the recording boundary. In particular a
//! non-finite numeric path is ignored before arity and radius validation.
use super::super::{TEXT, VALUES};

fn bounded(n: f64) -> bool {
    n.abs() <= 65536.
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_number(n: f64) -> bool {
    bounded(n)
}

fn coordinates(op: &str) -> Option<usize> {
    Some(match op {
        "beginPath" | "closePath" => 0,
        "moveTo" | "lineTo" => 2,
        "rect" | "quadraticCurveTo" => 4,
        "arc" | "arcTo" => 5,
        "bezierCurveTo" => 6,
        "ellipse" => 7,
        _ => return None,
    })
}
const IGNORE: usize = 0;
const REJECT: usize = 1;
const BEGIN: usize = 2;
const SEGMENT: usize = 3;
const OMIT_FLAG: usize = 4;
fn path(
    op: &str,
    values: &[f64],
    argc: usize,
    numeric: u32,
    last_undefined: bool,
    last_boolean: bool,
) -> usize {
    let Some(count) = coordinates(op) else {
        return REJECT;
    };
    let nums = &values[..count];
    let mask = (1 << count) - 1;
    if argc < count || numeric & mask != mask {
        return REJECT;
    }
    if nums.iter().any(|n| !n.is_finite()) {
        return IGNORE;
    }
    let flag = matches!(op, "arc" | "ellipse") && argc == count + 1;
    if argc != count && !(flag && (last_undefined || last_boolean)) {
        return REJECT;
    }
    if !nums.iter().copied().all(bounded) {
        return REJECT;
    }
    if match op {
        "arc" => nums[2] < 0.,
        "ellipse" => nums[2] < 0. || nums[3] < 0.,
        "arcTo" => nums[4] < 0.,
        _ => false,
    } {
        return REJECT;
    }
    if op == "beginPath" {
        BEGIN
    } else if flag && last_undefined {
        OMIT_FLAG
    } else {
        SEGMENT
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_path(
    length: usize,
    argc: usize,
    numeric: u32,
    last_undefined: bool,
    last_boolean: bool,
) -> usize {
    TEXT.with_borrow(|text| {
        let Some(op) = text.get(..length).and_then(|s| std::str::from_utf8(s).ok()) else {
            return REJECT;
        };
        VALUES.with_borrow(|v| path(op, v, argc, numeric, last_undefined, last_boolean))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_block(
    transferred: bool,
    unsupported: bool,
    query: bool,
    read: bool,
    exported: bool,
    metrics: bool,
) -> usize {
    [transferred, unsupported, query, read, exported, metrics]
        .iter()
        .position(|&v| v)
        .map_or(0, |i| i + 1)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_text(units: usize, argc: usize, last_undefined: bool) -> bool {
    let count = if argc == 4 && last_undefined { 3 } else { argc };
    units <= 1024
        && (3..=4).contains(&count)
        && VALUES.with_borrow(|v| v[..count - 1].iter().copied().all(bounded))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_external(valid: bool, segments: usize, commands: usize) -> bool {
    valid && segments.saturating_add(commands) <= 4094
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_rectangle(argc: usize) -> bool {
    argc == 4 && VALUES.with_borrow(|v| v[..4].iter().copied().all(bounded))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonfinite_precedes_extra_arguments_but_not_missing_numbers() {
        let nums = [0., 0., -1., f64::NAN, 0., 0., 0.];
        assert_eq!(path("arc", &nums, 7, 31, false, false), IGNORE);
        assert_eq!(path("arc", &nums, 4, 15, false, false), REJECT);
        assert_eq!(path("arc", &nums, 5, 30, false, false), REJECT);
    }
    #[test]
    fn radii_and_optional_flags() {
        let mut v = [0.; 7];
        assert_eq!(path("ellipse", &v, 8, 127, true, false), OMIT_FLAG);
        assert_eq!(path("ellipse", &v, 8, 127, false, true), SEGMENT);
        assert_eq!(path("ellipse", &v, 8, 127, false, false), REJECT);
        v[3] = -1.;
        assert_eq!(path("ellipse", &v, 7, 127, false, false), REJECT);
        assert_eq!(path("arc", &v, 5, 31, false, false), SEGMENT);
        v[4] = -1.;
        assert_eq!(path("arcTo", &v, 5, 31, false, false), REJECT);
    }
    #[test]
    fn budgets_and_block_order() {
        assert_eq!(dui_canvas_block(false, true, true, true, true, true), 2);
        assert!(dui_canvas_external(true, 4094, 0));
        assert!(!dui_canvas_external(true, 4094, 1));
        assert!(bounded(-65536.));
        assert!(!bounded(65536.1));
        assert!(dui_canvas_text(1024, 4, true));
        assert!(!dui_canvas_text(1025, 3, false));
    }
}
