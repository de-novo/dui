//! Tree progress cells clip a second copy of their text to the moving fill.
use super::{F, n, obj, t, when, words};
const CELL: &str = "variant:cell";
const BLOCK: f64 = 20.;
const SPOKES: u32 = 12;
fn room(axis: &str, after: bool) -> F {
    let mut grow = obj([("times", t(axis))]);
    if after {
        grow.put("by", n(-1.));
        grow.put("plus", n(1.))
    }
    let side = if after { "after" } else { "before" };
    obj([
        ("name", t(&format!("{side}-{axis}"))),
        ("style", obj([("grow", grow)])),
    ])
}
fn text() -> F {
    let words = obj([
        ("name", t("words")),
        ("type", t("body")),
        ("style", obj([("whiteSpace", t("nowrap"))])),
        ("slot", t("text")),
        ("copies", F::Bool(true)),
    ]);
    let line = obj([
        ("name", t("line")),
        (
            "parts",
            F::List(vec![room("textX", false), words, room("textX", true)]),
        ),
    ]);
    F::List(vec![room("textY", false), line, room("textY", true)])
}
fn cover<const N: usize>(fields: [(&str, F); N]) -> F {
    let mut base = obj([
        ("position", t("absolute")),
        ("top", n(0.)),
        ("bottom", n(0.)),
        ("left", n(0.)),
    ]);
    for (key, value) in fields {
        base.put(key, value)
    }
    base
}
fn percent(times: &str, value: f64) -> F {
    obj([("times", t(times)), ("percent", n(value))])
}
fn bouncing(place: F) -> F {
    let mut left = percent("bounce", 100. - BLOCK);
    left.put("floor", F::Bool(true));
    let width = obj([("percent", n(BLOCK)), ("floor", F::Bool(true))]);
    let style = cover([
        ("left", left),
        ("width", width),
        ("overflow", t("hidden")),
        ("background", t("$accent")),
    ]);
    // The repeated text stays fixed relative to the full cell while the block moves.
    let white = cover([
        ("left", percent("bounce", 100. * (BLOCK - 100.) / BLOCK)),
        ("direction", t("column")),
        ("width", t(&format!("{}%", 10000. / BLOCK))),
        ("color", t("$onAccent")),
    ]);
    let part = obj([("name", t("white")), ("style", white), ("parts", place)]);
    obj([
        ("name", t("block")),
        ("style", style),
        ("parts", F::List(vec![part])),
        ("only", words(&[CELL, "has:bounce"])),
    ])
}
pub(crate) fn bar() -> F {
    let place = text();
    let reverse = when(
        &["has:inverted"],
        obj([("left", t("auto")), ("right", n(0.))]),
    );
    let white = obj([
        ("name", t("white")),
        (
            "style",
            cover([
                ("direction", t("column")),
                ("width", percent("whole", 100.)),
                ("color", t("$onAccent")),
            ]),
        ),
        ("when", F::List(vec![reverse.clone()])),
        ("parts", place.clone()),
    ]);
    let track = cover([("right", n(0.)), ("background", t("$text/0.1"))]);
    let done = cover([
        ("width", percent("value", 100.)),
        ("overflow", t("hidden")),
        ("background", t("$accent")),
    ]);
    F::List(vec![
        obj([
            ("name", t("cell")),
            ("only", words(&[CELL])),
            ("style", track),
        ]),
        obj([
            ("name", t("place")),
            ("only", words(&[CELL])),
            ("style", obj([("direction", t("column")), ("grow", n(1.))])),
            ("parts", place.clone()),
        ]),
        obj([
            ("name", t("done")),
            (
                "only",
                words(&[CELL, "has:value|complete", "!has:pulsing", "!indeterminate"]),
            ),
            ("style", done),
            (
                "when",
                F::List(vec![
                    reverse,
                    when(&["has:complete"], obj([("width", t("100%"))])),
                ]),
            ),
            ("parts", F::List(vec![white])),
        ]),
        bouncing(place),
    ])
}
fn rotated(size: (&str, F), angle: F) -> F {
    obj([
        size,
        ("transformOriginX", t("50%")),
        ("transformOriginY", t("50%")),
        ("transform", obj([("rotate", angle)])),
    ])
}
pub(crate) fn wheel(mut sample: impl FnMut(u32, &str) -> Result<(), String>) -> Result<F, String> {
    let mut parts = Vec::new();
    for at in 1..SPOKES {
        let opacity = crate::round(f64::from(SPOKES - at) / f64::from(SPOKES));
        let color = format!("$spoke/{opacity}");
        // Only the three axis-aligned spokes lie on whole pixels.
        if at % 3 == 0 {
            sample(at / 3 - 1, &color)?
        }
        let style = rotated(
            ("inset", n(0.)),
            n(90. - 360. * f64::from(at) / f64::from(SPOKES)),
        );
        let stroke = obj([
            ("position", t("absolute")),
            ("left", n(7.)),
            ("top", n(0.)),
            ("width", n(2.)),
            ("height", n(5.)),
            ("background", t(&color)),
        ]);
        parts.push(obj([
            ("name", t(&format!("spoke-{at}"))),
            ("style", style),
            (
                "parts",
                F::List(vec![obj([("name", t("stroke")), ("style", stroke)])]),
            ),
        ]));
    }
    let mut style = obj([("position", t("relative"))]);
    for (key, value) in rotated(
        ("square", n(16.)),
        obj([("times", t("turn")), ("by", n(360.))]),
    )
    .pairs()
    {
        style.put(key, value.clone())
    }
    Ok(obj([
        ("name", t("wheel")),
        ("only", words(&[CELL, "!has:off"])),
        ("style", style),
        ("parts", F::List(parts)),
    ]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_cells_and_probe_order() {
        let table: F = serde_json::from_str(include_str!(
            "../../../../../rules/controls/adwaita.v1.json"
        ))
        .expect("recorded theme");
        let parts = |kind: &str| table.at("controls").at(kind).at("root").at("parts").items();
        assert_eq!(bar().items(), &parts("progress-bar")[2..]);
        let mut samples = Vec::new();
        let wheel = wheel(|i, c| {
            samples.push((i, c.to_owned()));
            Ok(())
        })
        .expect("all samples");
        assert_eq!(
            samples,
            [
                (0, "$spoke/0.75".into()),
                (1, "$spoke/0.5".into()),
                (2, "$spoke/0.25".into())
            ]
        );
        assert!(parts("progress-ring").contains(&wheel));
    }
    #[test]
    fn stop_at_first_bad_spoke() {
        let result = wheel(|i, _| match i {
            0 => Ok(()),
            1 => Err("missing middle".into()),
            _ => panic!("read past first failure"),
        });
        assert_eq!(result, Err("missing middle".into()));
    }
}
