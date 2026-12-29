//! Gradients and layers of a fill, as the source model names them.
use super::*;

pub(crate) fn percent(value: f64) -> F {
    obj! { value: value, unit: "percent" }
}
pub(crate) fn dp(value: f64) -> F {
    obj! { value: value, unit: "dp" }
}
pub(crate) fn middle() -> F {
    let half = obj! { alignment: 0.5 };
    obj! { x: &half, y: &half }
}
pub(crate) fn stop(color: &str, start: F) -> F {
    obj! { color: color, start: start }
}
/// The fill that these layers make, the upper one first.
pub(crate) fn layers(paints: impl IntoIterator<Item = F>) -> F {
    let layers: Vec<_> = paints
        .into_iter()
        .map(|paint| obj! { paint: paint })
        .collect();
    obj! { kind: "fillLayers", layers: layers }
}
/// The hues around the middle, clockwise from the top.
pub(crate) fn wheel(around: &[String]) -> F {
    let turn = around.iter().chain(around.first()).enumerate();
    let stops: Vec<_> = turn
        .map(|(at, color)| {
            stop(
                color,
                percent(round(at as f64 * 100. / around.len() as f64)),
            )
        })
        .collect();
    obj! { kind: "conicGradient", fromAngle: 0, center: middle(), stops: stops }
}
