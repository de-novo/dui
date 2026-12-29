//! Limit overlays cover only the half that cannot advance. Each half of the
//! divider has its own measured mixed color at either bound.
use super::*;
const REGULAR: &str = "stepper-regular";
const UPPER: &str = "!less:value=maximum";
const LOWER: &str = "!less:minimum=value";

fn bezel(f: &impl Measurements, size: &str) -> Read<F> {
    let id = format!("stepper-{size}");
    let case = f.case(
        &id,
        &[
            "geometry/frame",
            "scenes/light/measured/shape",
            "scenes/dark/measured/shape",
        ],
    )?;
    let radius = |scheme: &str| -> Read<f64> {
        let m = case
            .at("scenes")
            .at(scheme)
            .at("measured")
            .field("shape")
            .ok_or_else(|| format!("{id} has no shape in {scheme}"))?;
        let area = metric(m, "width")? * metric(m, "height")? - metric(m, "area")?;
        Ok((area.max(0.) / (4. - std::f64::consts::PI)).sqrt())
    };
    Ok(F::object([
        ("width", number(value(frame(&case), "width")?)),
        ("height", number(value(frame(&case), "height")?)),
        (
            "borderRadius",
            number(round(radius("light")?.min(radius("dark")?))),
        ),
    ]))
}
fn divider(f: &impl Measurements, row: Option<usize>) -> Read<Sized> {
    sized(|size| {
        let m = sample(f, &format!("stepper-{size}"), "middle")?;
        let h = value(&m, "height")?;
        let y = value(&m, "y")?;
        let (top, height) = match row {
            None => (y, h),
            Some(i) => (y + i as f64 * h / 2., h / 2.),
        };
        Ok(F::object([
            ("left", m.at("x").clone()),
            ("top", number(top)),
            ("width", m.at("width").clone()),
            ("height", number(height)),
        ]))
    })
}
fn limit(f: &impl Measurements, upper: bool, parts: &mut Vec<F>) -> Read<()> {
    let (name, bound, edge, corner, state) = if upper {
        ("upper", UPPER, "top", "Top", "Maximum")
    } else {
        ("lower", LOWER, "bottom", "Bottom", "Minimum")
    };
    let only = words(&["has:bounded", bound, "!disabled"]);
    let half = sized(|size| {
        let base = bezel(f, size)?;
        let radius = base.at("borderRadius");
        Ok(F::object([
            ("width", base.at("width").clone()),
            ("height", number(value(&base, "height")? / 2.)),
            (&format!("border{corner}LeftRadius"), radius.clone()),
            (&format!("border{corner}RightRadius"), radius.clone()),
        ]))
    })?;
    let absolute = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        (edge, number(0.)),
        ("background", text("$buttonDisabled")),
    ]);
    parts.push(F::object([
        ("name", text(&format!("limit-{name}"))),
        ("source", text("measured")),
        ("only", only.clone()),
        ("style", overlay(absolute, &half.regular)),
        ("when", F::List(half.entries)),
    ]));
    for (index, row) in ["Upper", "Lower"].into_iter().enumerate() {
        let place = divider(f, Some(index))?;
        let color = f.color(
            &format!("stepper{state}{row}"),
            &format!("stepper-{}-regular", state.to_ascii_lowercase()),
            &format!("middle{row}"),
        )?;
        let absolute = F::object([
            ("position", text("absolute")),
            ("background", F::Text(color)),
        ]);
        parts.push(F::object([
            (
                "name",
                text(&format!("limit-line-{}", row.to_ascii_lowercase())),
            ),
            ("source", text("measured")),
            ("only", only.clone()),
            ("style", overlay(absolute, &place.regular)),
            ("when", F::List(place.entries)),
        ]));
    }
    Ok(())
}
fn arrows(f: &impl Measurements, parts: &mut Vec<F>) -> Read<()> {
    let color = ink(f, "stepperArrow", REGULAR, "upArrow")?;
    let disabled = F::object([(
        "color",
        ink(
            f,
            "stepperArrowDisabled",
            "stepper-regular-disabled",
            "upArrow",
        )?,
    )]);
    for (direction, bound) in [("up", UPPER), ("down", LOWER)] {
        let key = format!("{direction}Arrow");
        let name = format!("stepper-{key}");
        for size in SIZES {
            let id = format!("stepper-{size}");
            let case = f.case(
                &id,
                &["geometry/frame", &format!("scenes/light/measured/{key}")],
            )?;
            if probe(&case, &id, &key).is_err() {
                continue;
            }
            let mark = sample(f, &id, &key)?;
            let glyph = format!("{name}-{}", crate::marks::size_name(size));
            let mut drawing = shape(&mark, "chevron", direction)?;
            let width = value(&mark, "width")?;
            let end = value(frame(&case), "width")? - value(&mark, "x")? - width;
            let [right, w, _, after] = crate::marks::whole(end, width);
            let [top, h, before, _] =
                crate::marks::whole(value(&mark, "y")?, value(&mark, "height")?);
            let view = [-after, -before, w, h].map(|v| js_text(round(v))).join(" ");
            drawing.put("viewBox", text(&view));
            f.unique_glyph(&glyph, drawing)?;
            let only = if size == "regular" {
                "!size:mini|small|large|extra-large".to_owned()
            } else {
                format!("size:{}", crate::marks::size_name(size))
            };
            let style = F::object([
                ("position", text("absolute")),
                ("right", number(right)),
                ("top", number(top)),
                ("width", number(w)),
                ("height", number(h)),
                ("color", color.clone()),
            ]);
            let when = list([
                condition(&["disabled"], disabled.clone()),
                condition(&["has:bounded", bound], disabled.clone()),
            ]);
            parts.push(F::object([
                ("name", text(&name)),
                ("source", text("measured")),
                ("only", words(&[&only])),
                ("glyph", text(&glyph)),
                ("style", style),
                ("when", when),
            ]));
        }
    }
    Ok(())
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let mut outer = sized(|size| bezel(f, size))?;
    let mut line = divider(f, None)?;
    let plain = plain(&[&outer, &line]);
    let absolute = F::object([
        ("position", text("absolute")),
        ("background", ink(f, "stepperDivider", REGULAR, "middle")?),
    ]);
    line.entries.push(condition(
        &["disabled"],
        F::object([(
            "background",
            ink(
                f,
                "stepperDividerDisabled",
                "stepper-regular-disabled",
                "middle",
            )?,
        )]),
    ));
    let mut parts = vec![F::object([
        ("name", text("divider")),
        ("source", text("measured")),
        ("style", overlay(absolute, &line.regular)),
        ("when", F::List(line.entries)),
    ])];
    limit(f, true, &mut parts)?;
    limit(f, false, &mut parts)?;
    let case = f.case(REGULAR, &["numbers"])?;
    let defaults =
        F::object(["minimum", "maximum", "value"].map(|k| (k, case.at("numbers").at(k).clone())));
    arrows(f, &mut parts)?;
    let style = overlay(
        F::object([
            ("position", text("relative")),
            ("background", text("$buttonFill")),
        ]),
        &outer.regular,
    );
    outer.entries.push(condition(
        &["disabled"],
        F::object([("background", text("$buttonDisabled"))]),
    ));
    let root = F::object([
        ("name", text("bezel")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(outer.entries)),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("stepper")),
        ("defaults", defaults),
        ("plain", plain),
        ("open", list([F::object([("what", note("The arrow"))])])),
        ("root", root),
    ]))
}
