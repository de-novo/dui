use super::*;
const BARS: &str = "variant:continuous|linear";
const REACHED: &str = "reaches:level=1";

fn levels(f: &impl Measurements, cell: bool) -> Read<Vec<F>> {
    let mut out = Vec::new();
    for (name, key) in [("warning", "gaugeWarning"), ("critical", "gaugeCritical")] {
        let fill = f.color(key, &format!("{LEVEL}-{name}"), "filled")?;
        let style = F::object([("background", F::Text(fill))]);
        let (high, low) = if cell {
            (
                format!("!reaches:{name}=1.001"),
                format!("reaches:{name}=1"),
            )
        } else {
            (format!("!less:value={name}"), format!("!less:{name}=value"))
        };
        out.push(condition(&["less:warning=critical", &high], style.clone()));
        out.push(condition(&["less:critical=warning", &low], style));
    }
    Ok(out)
}
fn edge(f: &impl Measurements) -> Read<F> {
    let red = |key| -> Read<f64> {
        let m = sample(f, LEVEL, key)?;
        Ok(f64::from(
            channels(m.text().ok_or("missing level color")?)[0],
        ))
    };
    let alpha = crate::paint::hex_byte(1. - red("restEdge")? / red("rest")?);
    Ok(text(&format!("inset 0px 0px 0px 0.5px #000000{alpha}")))
}
fn part(name: &str, variant: &str, style: F) -> F {
    F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(&[variant])),
        ("style", style),
    ])
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let shape = sample(f, "gauge.continuous-none", "shape")?;
    let h = value(&shape, "height")?;
    let missing = value(&shape, "width")? * h - value(&shape, "area")?;
    let radius = number(round((missing / (4. - std::f64::consts::PI)).sqrt()));
    let base = F::object([
        ("position", text("absolute")),
        ("top", number(0.)),
        ("left", number(0.)),
        ("height", number(h)),
        ("borderRadius", radius.clone()),
    ]);
    let shadow = edge(f)?;
    let rest = F::Text(f.color("gaugeRest", LEVEL, "rest")?);
    let fill = F::Text(f.color("gaugeFine", LEVEL, "filled")?);
    let normal = levels(f, false)?;
    let track = part(
        "track",
        BARS,
        overlay(
            base.clone(),
            &F::object([("right", number(0.)), ("background", rest.clone())]),
        ),
    );
    let width = F::object([("times", text("value")), ("percent", number(100.))]);
    let mut filled = part(
        "filled",
        BARS,
        overlay(
            base.clone(),
            &F::object([("width", width), ("background", fill.clone())]),
        ),
    );
    filled.put("when", F::List(normal.clone()));
    let edge = part(
        "edge",
        BARS,
        overlay(
            base,
            &F::object([("right", number(0.)), ("boxShadow", shadow.clone())]),
        ),
    );
    let style = F::object([
        ("height", number(h)),
        ("borderRadius", radius),
        ("boxShadow", shadow),
        ("grow", number(1.)),
        ("flexBasis", number(0.)),
        ("background", rest),
    ]);
    let mut cell = part("cell", "variant:discrete", style);
    cell.put("repeat", text("units"));
    let mut when = vec![condition(&[REACHED], F::object([("background", fill)]))];
    for (flag, entries) in [("!has:tiered", normal), ("has:tiered", levels(f, true)?)] {
        for mut entry in entries {
            let mut flags = vec![text(REACHED), text(flag)];
            flags.extend_from_slice(entry.at("if").items());
            entry.put("if", F::List(flags));
            when.push(entry);
        }
    }
    cell.put("when", F::List(when));
    let style = F::object([
        ("position", text("relative")),
        ("grow", number(1.)),
        ("height", number(h)),
    ]);
    Ok(F::object([
        ("name", text("bar")),
        ("style", style),
        ("parts", list([track, filled, edge, cell])),
    ]))
}
