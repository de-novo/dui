//! Geometry and color arithmetic shared by the two GTK look generators.
pub(crate) mod cells;
pub(crate) mod glyphs;
pub(crate) mod paint;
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
