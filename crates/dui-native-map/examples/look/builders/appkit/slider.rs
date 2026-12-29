use super::*;

const REGULAR: &str = "circular-slider-quarter-regular";
const DISABLED: &str = "circular-slider-quarter-regular-disabled";

fn disc(case: &F) -> Read<F> {
    let width = value(frame(case), "width")?;
    Ok(F::object([
        ("square", number(width)),
        ("borderRadius", number(width / 2.)),
    ]))
}
fn mark(case: &F, id: &str) -> Read<F> {
    let width = value(frame(case), "width")?;
    let m = probe(case, id, "mark")?;
    let x = round(value(m, "x")?);
    let w = round(value(m, "width")?);
    let h = round(value(m, "height")?);
    Ok(F::object([
        ("left", number(round((width - h) / 2.))),
        ("top", number(round(width - x - w))),
        ("width", number(h)),
        ("height", number(w)),
        ("borderRadius", number(h / 2.)),
    ]))
}
fn difference(regular: &F, own: &F, size: &str, entries: &mut Vec<F>) -> bool {
    let mut diff = F::object([]);
    for (key, v) in own.pairs() {
        if regular.at(key) != v {
            diff.put(key, v.clone())
        }
    }
    if diff.pairs().is_empty() {
        return false;
    }
    entries.push(condition(&[&format!("size:{size}")], diff));
    true
}
fn extend(mut base: F, style: &F) -> F {
    for (k, v) in style.pairs() {
        base.put(k, v.clone())
    }
    base
}
pub(super) fn circular(f: &impl Measurements) -> Read<F> {
    // Read all frames before examining the probe at a quarter turn.
    let read = |id: &str| f.case(id, &["geometry/frame", "scenes/light/measured/mark"]);
    let regular = read(REGULAR)?;
    let cases = SIZES
        .into_iter()
        .filter(|size| *size != "regular")
        .map(|size| {
            let id = format!("circular-slider-quarter-{size}");
            let case = read(&id)?;
            Ok((size, id, case))
        })
        .collect::<Read<Vec<_>>>()?;
    let base = disc(&regular)?;
    let symbol = mark(&regular, REGULAR)?;
    let mut discs = Vec::new();
    let mut marks = Vec::new();
    let mut plain = SIZES.to_vec();
    for (name, id, case) in cases {
        let size = crate::marks::size_name(name);
        let changed = difference(&base, &disc(&case)?, &size, &mut discs);
        let moved = difference(&symbol, &mark(&case, &id)?, &size, &mut marks);
        if changed || moved {
            plain.retain(|s| *s != name)
        }
    }
    let plain = plain
        .into_iter()
        .map(|s| text(&crate::marks::size_name(s)))
        .collect();
    let color = |key, id, probe| f.color_field(key, id, probe, "color").map(|s| text(&s));
    let disabled = |background| condition(&["disabled"], F::object([("background", background)]));
    let mut style = extend(F::object([("position", text("relative"))]), &base);
    style.put("background", color("turnSliderFill", REGULAR, "disc")?);
    discs.push(disabled(color("turnSliderFillDisabled", DISABLED, "disc")?));
    let ink = extend(
        F::object([
            ("position", text("absolute")),
            ("background", color("turnSliderMark", REGULAR, "mark")?),
        ]),
        &symbol,
    );
    marks.push(disabled(color("turnSliderMarkDisabled", DISABLED, "mark")?));
    let marker = F::object([
        ("name", text("mark")),
        ("source", text("measured")),
        ("style", ink),
        ("when", F::List(marks)),
    ]);
    let rotate = F::object([("times", text("value")), ("by", number(360.))]);
    let turning = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("square", text("100%")),
        ("transformOriginX", text("50%")),
        ("transformOriginY", text("50%")),
        ("transform", F::object([("rotate", rotate)])),
    ]);
    let turned = F::object([
        ("name", text("turned")),
        ("style", turning),
        ("parts", list([marker])),
    ]);
    let defaults = F::object([
        ("minimum", number(0.)),
        ("maximum", number(1.)),
        ("value", number(0.)),
    ]);
    Ok(F::object([
        ("source", text("slider")),
        ("defaults", defaults),
        ("plain", F::List(plain)),
        (
            "root",
            F::object([
                ("name", text("disc")),
                ("source", text("measured")),
                ("style", style),
                ("when", F::List(discs)),
                ("parts", list([turned])),
            ]),
        ),
    ]))
}
