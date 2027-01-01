//! Where the content of a Flutter scroll view goes once the finger lets go. The host's
//! physics_test.dart runs `createBallisticSimulation` of each physics, and each row has the facts
//! that the adapter gives.
use super::record::{line, lines};
use dui_native_map::foundation::fact::FactValue as F;
use serde_json::Value as V;

/// How far a place may be off: the keyframes of a simulation keep its way to within 0.05
/// (motion/native/release.rs), and the host writes places to four decimals.
const NEAR: f64 = 0.06;

/// Each sampled case: its name, which begins with the physics, where the content is, its speed,
/// and what the physics is given.
const CASES: [(&str, f64, f64, &str); 15] = [
    ("ClampingScrollPhysics", 100., 2000., ""),
    ("ClampingScrollPhysics.slow", 100., 10., ""),
    ("ClampingScrollPhysics.past", -50., 0., ""),
    ("ClampingScrollPhysics.edge", 900., 3000., ""),
    (
        "RangeMaintainingScrollPhysics",
        100.,
        2000.,
        r#"{"parent":{"type":"ClampingScrollPhysics"}}"#,
    ),
    (
        "AlwaysScrollableScrollPhysics",
        100.,
        2000.,
        r#"{"parent":{"type":"BouncingScrollPhysics"}}"#,
    ),
    ("NeverScrollableScrollPhysics", 100., 2000., ""),
    ("BouncingScrollPhysics", 100., 2000., ""),
    ("BouncingScrollPhysics.short", 100., 800., ""),
    ("BouncingScrollPhysics.slow", 100., 10., ""),
    ("BouncingScrollPhysics.back", 100., -3000., ""),
    ("BouncingScrollPhysics.past", -60., 0., ""),
    (
        "BouncingScrollPhysics.fast",
        100.,
        2000.,
        r#"{"decelerationRate":"ScrollDecelerationRate.fast"}"#,
    ),
    ("PageScrollPhysics", 430., 500., ""),
    ("PageScrollPhysics.slow", 230., 0., ""),
];

/// The facts of a case: a list of 1000 points past its viewport of 400, on a screen of one pixel
/// to a point that shows a frame each 16 ms, as the host samples it.
fn fact(name: &str, from: f64, velocity: f64, given: &str) -> Result<F, String> {
    let call = name.split('.').next().unwrap_or(name);
    let given = if given.is_empty() {
        String::new()
    } else {
        format!(r#""arguments":{given},"#)
    };
    let text = format!(
        r#"{{"motion":"started","input":"widgets.Positioned.top","unit":"dp","call":"{call}","values":{{"from":{from}}},"velocity":{velocity},{given}"extents":[0,1000],"viewport":400,"pixelRatio":1,"refreshRate":62.5}}"#
    );
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

/// The rows of what the host sampled. `convert` gives the animations of a fact.
pub fn rows(taken: &V, mut convert: impl FnMut(&V) -> Result<F, String>) -> Result<Vec<F>, String> {
    let step = taken["stepMs"].as_f64().ok_or("missing stepMs")?;
    let mut rows = Vec::new();
    for (name, from, velocity, given) in CASES {
        let measured = &taken["cases"][name];
        let moves = measured["moves"]
            .as_bool()
            .ok_or_else(|| format!("the host did not sample {name}"))?;
        let places = if moves {
            let places = measured["places"].as_array();
            let places = places.into_iter().flatten().map(V::as_f64);
            let places: Option<Vec<_>> = places.collect();
            places
                .filter(|places| !places.is_empty())
                .ok_or_else(|| format!("{name}: no places"))?
        } else {
            vec![from]
        };
        let fact = fact(name, from, velocity, given)?;
        let result = convert(&fact.to_json())?;
        if let Some(F::List(open)) = result.field("unresolved")
            && let Some(first) = open.first()
        {
            let reason = first.field("reason").and_then(F::text);
            return Err(format!("{name}: {}", reason.unwrap_or("undefined")));
        }
        let animations = result.field("animations");
        let animations = animations.ok_or_else(|| format!("{name}: no animations"))?;
        let at = (places.iter().enumerate())
            .map(|(at, place)| {
                let place = F::object([("top", F::numeric(*place))]);
                F::List(vec![F::numeric(at as f64 * step), place])
            })
            .collect();
        rows.push(F::object([
            ("name", F::Text(name.to_owned())),
            ("platform", F::Text("Flutter".to_owned())),
            ("facts", F::List(vec![fact])),
            ("moves", F::Bool(moves)),
            ("animations", animations.clone()),
            ("tolerance", F::numeric(NEAR)),
            ("at", F::List(at)),
        ]));
    }
    Ok(rows)
}

/// The text of fixtures/native-motion/flutter-physics.json.
pub fn text(source: &str, rows: &[F]) -> String {
    let head = vec![("source".to_owned(), F::Text(source.to_owned()))];
    let rows: Vec<_> = rows.iter().map(line).collect();
    lines(head, "rows", ["[", "]"], &rows)
}
