//! The split button and grouped bar buttons use the same capsule.
use super::*;
const NAV: &str = "navigation-bar";
pub(crate) fn shared(f: &impl Measurements) -> Read<F> {
    let nav = f.case(
        NAV,
        &[
            "parts/glass",
            "scenes/light/measured",
            "scenes/dark/measured",
        ],
    )?;
    let group = f.case("navigation-bar.group", &["parts/glass", "parts/pictures"])?;
    let first = |items: &F| {
        items
            .items()
            .first()
            .cloned()
            .ok_or_else(|| "Cannot read properties of undefined (reading 'x')".to_owned())
    };
    let height = value(&first(nav.at("parts").at("glass"))?, "height")?;
    let glass = group.at("parts").at("glass");
    if glass.items().len() < 3 {
        return Err("Cannot read properties of undefined (reading 'x')".into());
    }
    let pictures = group.at("parts").at("pictures").items();
    let [one, two, ..] = pictures else {
        return Err("Cannot read properties of undefined (reading 'x')".into());
    };
    let x = value(one, "x")?;
    let space = round(
        value(two, "x")? - (x + value(one, "width")?) - 2. * (x - value(&first(glass)?, "x")?),
    );
    let fill = f.color("barFill", NAV, "fill.0")?;
    let light = |scheme| -> Read<F> {
        Ok(text(&crate::marks::brightest(
            seen(&nav, scheme, "edge.0")?,
            seen(&nav, scheme, "fill.0")?,
        )))
    };
    f.add(
        "barLight",
        F::object([
            ("light", light("light")?),
            ("dark", light("dark")?),
            ("source", text("measured")),
        ]),
    )?;
    let shadow = |key, light, dark| {
        f.add(
            key,
            F::object([
                ("light", text(light)),
                ("dark", text(dark)),
                ("source", text("measured")),
            ]),
        )
    };
    shadow("glassShadow", "#00000014", "#0000000a")?;
    shadow("glassShadowInactive", "#00000000", "#00000000")?;
    f.inactive_token("glassShadow", "glassShadowInactive");
    let mut surface = F::object([
        ("height", number(height)),
        ("borderRadius", number(height / 2.)),
        ("background", text(&fill)),
    ]);
    surface = extend(surface, lighting("barLight"));
    surface.put("boxShadow", text("0px 8px 32px 0px $glassShadow"));
    Ok(F::object([("space", number(space)), ("surface", surface)]))
}
pub(crate) fn lighting(token: &str) -> F {
    F::object([
        (
            "surfaceLighting",
            text(
                "\"distant -1 -1 0 color #ffffff intensity 1, distant 1 1 0 color #ffffff intensity 1\"",
            ),
        ),
        (
            "surfaceRelief",
            text(&format!("\"convex 0 {}\"", crate::marks::BEVEL)),
        ),
        ("surfaceReflection", text(&format!("\"diffuse ${token}\""))),
    ])
}
