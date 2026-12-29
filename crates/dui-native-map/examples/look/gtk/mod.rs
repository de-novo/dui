//! The looks of GTK 4: `adwaita`, with libadwaita, and `gtk`, GTK's own theme.
pub(crate) mod cells;
pub(crate) mod glyphs;
pub(crate) mod look;
pub(crate) mod paint;
pub(crate) mod shadow;
pub(crate) mod table;
mod values;
pub(crate) mod window;

use dui_native_map::foundation::fact::FactValue as F;
fn obj<const N: usize>(fields: [(&str, F); N]) -> F {
    F::object(fields)
}
fn n(v: f64) -> F {
    F::numeric(v)
}
fn t(s: &str) -> F {
    F::Text(s.into())
}
fn words(names: &[&str]) -> F {
    F::List(names.iter().map(|s| t(s)).collect())
}
fn when(states: &[&str], style: F) -> F {
    obj([("if", words(states)), ("style", style)])
}

// The last pixel lies a quarter point above the edge. Ignore single-byte noise.
pub(crate) fn endpoint(low: f64, last: f64) -> f64 {
    let delta = last - low;
    if delta.abs() <= 1. {
        low
    } else {
        crate::nearest(low + delta / 0.75).clamp(0., 255.)
    }
}
// The size slider runs from 6 to 72 points. Round to the nearest whole
// point before expressing a measured mark as a fraction of the range.
pub(crate) fn font_marks(xs: &[f64]) -> (f64, f64, Vec<f64>) {
    const LEAST: f64 = 6.;
    const SPAN: f64 = 72. - LEAST;
    let share = |v: f64| crate::nearest(v * 1e5) / 1e5;
    let marks = xs
        .iter()
        .map(|x| {
            let size = crate::nearest(LEAST + (x - xs[0]) / (xs[xs.len() - 1] - xs[0]) * SPAN);
            share((size - LEAST) / SPAN)
        })
        .collect();
    (share(1. / SPAN), share(-LEAST / SPAN), marks)
}
#[test]
fn font_marks_round_before_normalization() {
    let (by, plus, marks) = font_marks(&[12., 18.2, 111.]);
    assert_eq!((by, plus), (0.01515, -0.09091));
    assert_eq!(marks, [0., 0.06061, 1.]);
    assert!(font_marks(&[]).2.is_empty());
    assert!(font_marks(&[2.]).2[0].is_nan());
}

// The second cell follows a margin, one full cell and a gap of the same size.
pub(crate) fn grid_gap(x: f64, y: f64, width: f64, next: f64, height: f64) -> Result<f64, String> {
    if next != height {
        return Err("a grid has room between its lines".into());
    }
    Ok(x - y - width)
}
#[test]
fn check_grid_spacing_before_deriving_the_gap() {
    assert_eq!(grid_gap(24., 2., 20., 18., 18.), Ok(2.));
    assert_eq!(
        grid_gap(24., 2., 20., 19., 18.),
        Err("a grid has room between its lines".into())
    );
}

// Measure both displacements on whole points before subtracting the width
// reserved by the expander from the displacement of its child.
pub(crate) fn tree_offsets(first: f64, second: f64) -> (f64, f64) {
    let width = crate::nearest(first);
    (width, crate::nearest(second) - width)
}
#[test]
fn tree_displacements_round_independently() {
    assert_eq!(tree_offsets(13.5, 27.25), (14., 13.));
    assert_eq!(tree_offsets(-0.5, 0.5), (0., 1.));
}
pub(crate) fn check_titles(first: f64, second: f64, edge: f64) -> Result<(), String> {
    if second - edge != first {
        return Err("the titles of a column view are not alike".into());
    }
    Ok(())
}
#[test]
fn compare_header_padding_before_paint() {
    assert_eq!(check_titles(4., 16., 12.), Ok(()));
    assert_eq!(
        check_titles(4., 16.5, 12.),
        Err("the titles of a column view are not alike".into())
    );
}

pub(crate) fn check_steps(left: f64, right: f64, width: f64) -> Result<(), String> {
    if right - left != width {
        return Err("the buttons of a spin button do not touch".into());
    }
    Ok(())
}
#[test]
fn spin_buttons_share_an_edge() {
    assert_eq!(check_steps(7., 19., 12.), Ok(()));
    assert_eq!(
        check_steps(7., 19.5, 12.),
        Err("the buttons of a spin button do not touch".into())
    );
}

// The measured ink area belongs to a circular radio dot. The diameter
// rounds to the nearest whole point, including ties.
pub(crate) fn radio_diameter(area: f64) -> f64 {
    crate::nearest(2. * (area / std::f64::consts::PI).sqrt())
}

// Keep the center of a slider thumb within the measured endpoint margins.
pub(crate) fn slider_offset(inset: f64, half_width: f64) -> (f64, f64) {
    (-2. * inset, inset - half_width)
}
#[test]
fn align_marks_and_thumb_centers() {
    assert_eq!(slider_offset(2., 0.), (-4., 2.));
    assert_eq!(slider_offset(2., 10.), (-4., -8.));
    assert_eq!(slider_offset(1.25, 4.5), (-2.5, -3.25));
}
#[test]
fn round_radio_ink_to_a_whole_diameter() {
    assert_eq!(radio_diameter(0.), 0.);
    assert_eq!(radio_diameter(std::f64::consts::PI * 3.75 * 3.75), 8.);
    assert!(radio_diameter(-1.).is_nan());
}
#[cfg(test)]
mod recorded;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gradient_extrapolates_only_visible_steps() {
        assert_eq!(endpoint(16., 15.), 16.);
        assert_eq!(endpoint(16., 19.), 20.);
        assert_eq!(endpoint(16., 14.), 13.);
        assert_eq!(endpoint(5., 0.), 0.);
        assert_eq!(endpoint(250., 255.), 255.);
    }
    #[test]
    fn original_marks_match_the_recorded_paths() {
        let table: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../rules/controls/adwaita.v1.json"
        ))
        .expect("recorded look");
        let recorded = &table["glyphs"];
        for (name, path) in glyphs::gestures() {
            assert_eq!(recorded[format!("gesture-{name}")]["d"], path, "{name}");
        }
        assert_eq!(recorded["apps"]["d"], glyphs::apps());
        for &(name, size, path, stroke) in glyphs::MARKS {
            assert_eq!(recorded[name]["d"], path);
            assert_eq!(recorded[name]["viewBox"], format!("0 0 {size} {size}"));
            assert_eq!(
                recorded[name]["stroke"].as_f64().unwrap_or_default(),
                stroke
            );
        }
    }
}
