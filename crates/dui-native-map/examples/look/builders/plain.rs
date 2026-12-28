use super::*;

pub(super) fn line(source: &str, color: &str, last: &str) -> F {
    let parts = list([label("content", F::object([])), label(last, F::object([]))]);
    F::object([
        ("source", text(source)),
        (
            "root",
            F::object([
                ("name", text("text")),
                ("style", F::object([("color", text(color))])),
                ("parts", parts),
            ]),
        ),
    ])
}

// The amount of background visible through the divider is the ratio of the
// difference in the two pictures to that in their two known grounds.
fn film(grounds: [&str; 2], seen: [&str; 2]) -> String {
    let [a, b] = grounds.map(channels);
    let [first, second] = seen.map(channels);
    let total = |[r, g, b, _]: [u8; 4]| f64::from(r) + f64::from(g) + f64::from(b);
    let share = (total(second) - total(first)) / (total(b) - total(a));
    let byte = |x: f64| nearest(x) as u8;
    let [r, g, b] =
        [0, 1, 2].map(|i| byte((f64::from(first[i]) - share * f64::from(a[i])) / (1. - share)));
    let alpha = byte(255. * (1. - share));
    format!("#{r:02x}{g:02x}{b:02x}{alpha:02x}")
}
pub(super) fn divider(f: &impl Measurements) -> Read<F> {
    let height = frame(&f.case("divider", &["geometry/frame"])?)
        .at("height")
        .clone();
    let width = frame(&f.case("divider.vertical", &["geometry/frame"])?)
        .at("width")
        .clone();
    let cases = [
        f.case(
            "divider.on-black",
            &[
                "given/background",
                "scenes/light/measured/line",
                "scenes/dark/measured/line",
            ],
        )?,
        f.case(
            "divider.on-white",
            &[
                "given/background",
                "scenes/light/measured/line",
                "scenes/dark/measured/line",
            ],
        )?,
    ];
    let [Some(black), Some(white)] = cases
        .each_ref()
        .map(|one| one.at("given").string("background"))
    else {
        return Err("missing divider background".to_owned());
    };
    let grounds = [black, white];
    let color = |scheme: &str| -> Read<F> {
        let [Some(a), Some(b)] = cases.each_ref().map(|one| {
            let v = one.at("scenes").at(scheme).at("measured").at("line");
            v.string("color").or_else(|| v.text())
        }) else {
            return Err(format!("missing divider line in {scheme}"));
        };
        Ok(text(&film(grounds, [a, b])))
    };
    f.add(
        "dividerLine",
        F::object([
            ("light", color("light")?),
            ("dark", color("dark")?),
            ("source", text("measured")),
        ]),
    )?;
    let style = F::object([
        ("alignItems", text("stretch")),
        ("height", height),
        ("width", text("fill")),
    ]);
    let when = list([condition(
        &["variant:vertical"],
        F::object([("width", width), ("height", text("fill"))]),
    )]);
    let parts = list([F::object([
        ("name", text("ink")),
        (
            "style",
            F::object([("grow", number(1.)), ("background", text("$dividerLine"))]),
        ),
    ])]);
    Ok(F::object([
        ("source", text("divider")),
        (
            "root",
            F::object([
                ("name", text("line")),
                ("source", text("measured")),
                ("style", style),
                ("when", when),
                ("parts", parts),
            ]),
        ),
    ]))
}
