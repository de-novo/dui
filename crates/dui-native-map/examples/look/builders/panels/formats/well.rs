//! Recover the inner veil from paired samples at 24 positions around the ring.
use super::*;
const TURNS: i32 = 24;
fn veil(data: &F, scheme: &str) -> Read<F> {
    let samples = data.at("scenes").at(scheme).at("measured");
    let read = |name: &str| -> Read<Vec<f64>> {
        let mut out = Vec::new();
        for i in 0..TURNS {
            let key = format!("{name}.{i}");
            let hex = samples
                .string(&key)
                .ok_or_else(|| format!("{ID} has no {key} in {scheme}"))?;
            let [r, g, b, _] = channels(hex);
            out.extend([r, g, b].map(f64::from));
        }
        Ok(out)
    };
    let under = read("hue")?;
    let over = read("pale")?;
    let count = under.len() as f64;
    let x = under.iter().sum::<f64>() / count;
    let y = over.iter().sum::<f64>() / count;
    let cov = under
        .iter()
        .zip(&over)
        .map(|(a, b)| (a - x) * (b - y))
        .sum::<f64>()
        / count;
    let var = under.iter().map(|v| (v - x).powi(2)).sum::<f64>() / count;
    let slope = cov / var;
    let color = ((y - slope * x) / (1. - slope)).clamp(0., 255.);
    let byte = |v: f64| {
        if v.is_nan() {
            "NaN".to_owned()
        } else {
            let v = nearest(v) as i64;
            if v < 0 {
                format!("-{:x}", -v)
            } else {
                format!("{v:02x}")
            }
        }
    };
    Ok(text(&format!(
        "#{}{}",
        byte(color).repeat(3),
        byte((1. - slope) * 255.)
    )))
}
fn circle(side: f64, background: F) -> F {
    let offset = round((40.33 - side) / 2.);
    F::object([
        ("position", text("absolute")),
        ("left", number(offset)),
        ("top", number(offset)),
        ("width", number(side)),
        ("height", number(side)),
        ("borderRadius", number(round(side / 2.))),
        ("background", background),
    ])
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let data = f.case(ID, &["scenes/light/measured", "scenes/dark/measured"])?;
    let mut stops = Vec::new();
    for i in 0..=TURNS {
        let token = format!("formatHue{}", i % TURNS);
        let name = format!("hue.{}", i % TURNS);
        let mut entry = F::object([]);
        for scheme in ["light", "dark"] {
            if let Some(value) = data.at("scenes").at(scheme).at("measured").field(&name) {
                entry.put(scheme, value.clone());
            }
        }
        entry.put("source", text("measured"));
        f.add(&token, entry)?;
        let start = F::object([
            (
                "value",
                number(round(f64::from(i * 100) / f64::from(TURNS))),
            ),
            ("unit", text("percent")),
        ]);
        stops.push(F::object([
            ("color", text(&format!("${token}"))),
            ("start", start),
        ]));
    }
    let axis = F::object([("alignment", number(0.5))]);
    let center = F::object([("x", axis.clone()), ("y", axis)]);
    let paint = F::object([
        ("kind", text("conicGradient")),
        ("fromAngle", number(0.)),
        ("center", center),
        ("stops", F::List(stops)),
    ]);
    let layers = F::object([
        ("kind", text("fillLayers")),
        ("layers", list([F::object([("paint", paint)])])),
    ]);
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
        ("borderRadius", number(20.17)),
        ("fillLayers", layers),
    ]);
    let hues = F::object([("name", text("hues")), ("style", style)]);
    f.add(
        "formatPale",
        F::object([
            ("light", veil(&data, "light")?),
            ("dark", veil(&data, "dark")?),
            ("source", text("measured")),
        ]),
    )?;
    let pale = F::object([
        ("name", text("pale")),
        ("style", circle(31.69, text("$formatPale"))),
    ]);
    let fill = F::object([
        ("author", text("accentColor")),
        ("else", text("$formatInk")),
    ]);
    let color = F::object([("name", text("color")), ("style", circle(25.93, fill))]);
    let style = F::object([
        ("position", text("relative")),
        ("width", number(40.33)),
        ("height", number(40.33)),
        ("shrink", number(0.)),
    ]);
    Ok(F::object([
        ("name", text("well")),
        ("style", style),
        ("parts", list([hues, pale, color])),
    ]))
}
