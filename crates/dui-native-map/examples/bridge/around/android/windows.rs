//! Android window display constraints, system bar colors and cutout modes.
use super::*;
fn screen(c: Context) -> Outcome {
    let size = c.around("display", "the size of the display")?;
    Ok(object([
        ("width", number(size.field("width"), text("width"))?),
        ("height", number(size.field("height"), text("height"))?),
    ]))
}
fn dimensions(c: Context) -> Outcome {
    let out = array();
    for row in entries(c.field("read")) {
        let v = row.field("value");
        append(
            out,
            object([
                ("path", row.field("path")),
                ("unit", row.field("unit")),
                (
                    "value",
                    if row.is("unit", "percent") {
                        measure(v)?
                    } else {
                        v
                    },
                ),
            ]),
        )
    }
    Ok(out)
}
fn ratio(v: Js) -> Outcome {
    Ok(if v == NONE { NONE } else { measure(v)? })
}
fn window(c: Context, kind: &str, input: Js) -> Outcome {
    let params = spread(object([("gives", c.rule("gives"))]), input);
    let rows = operation("readers.display", &[text(kind), params])?;
    operation("readers.placed", &[rows, c.field("like")])
}
fn background(c: Context) -> Outcome {
    let color = entries(c.field("facts"))
        .rfind(|v| equal(v.field("path"), c.rule("color")))
        .unwrap_or(NONE)
        .field("value");
    let translucent = single(c.field("given"), c.rule("translucent"))?;
    let draws = if yes(translucent) {
        NONE
    } else {
        {
            let v = c.given("windowDrawsSystemBarBackgrounds")?;
            if absent(v) {
                c.near("windowDrawsSystemBarBackgrounds")?
            } else {
                v
            }
        }
    };
    let contrast =
        !yes(translucent) && !no(draws) && yes(single(c.field("given"), c.rule("contrast"))?);
    let alpha = if absent(color) {
        numeric(0.)
    } else {
        get(color, numeric(3.))
    };
    let light = if contrast && equal(alpha, numeric(0.)) {
        single(c.field("given"), c.rule("light"))?
    } else {
        NONE
    };
    write(
        c,
        "barBackground",
        object([
            ("rule", c.field("rule")),
            ("translucent", translucent),
            ("draws", draws),
            ("contrast", boolean(contrast)),
            ("alpha", alpha),
            ("light", light),
        ]),
    )
}
pub(super) fn apply(c: Context, k: &str) -> Outcome {
    Ok(match k {
        "barBackground" => background(c)?,
        "barDivider" => write(c, k, c.rule("gives"))?,
        "leastWidth" => window(
            c,
            k,
            object([("display", screen(c)?), ("read", dimensions(c)?)]),
        )?,
        "floating" => window(c, k, object([("floating", c.given("windowIsFloating")?)]))?,
        "behindWindow" => {
            let wallpaper = yes(c.given("windowShowWallpaper")?);
            let translucent = if wallpaper {
                NONE
            } else {
                c.given("windowIsTranslucent")?
            };
            write(
                c,
                k,
                object([
                    ("gives", c.rule("gives")),
                    ("wallpaper", boolean(wallpaper)),
                    ("translucent", translucent),
                ]),
            )?
        }
        "windowInDisplay" => {
            let size = screen(c)?;
            if entries(c.field("read"))
                .any(|v| string_value(v.field("path")).ends_with("screenOrientation"))
            {
                return window(
                    c,
                    k,
                    object([
                        ("display", size),
                        ("orientation", js_string(c.given("screenOrientation")?)),
                    ]),
                );
            }
            let (least, most) = (c.given("minAspectRatio")?, c.given("maxAspectRatio")?);
            window(
                c,
                k,
                object([
                    ("display", size),
                    ("least", ratio(least)?),
                    ("most", ratio(most)?),
                ]),
            )?
        }
        "freeWindow" => {
            let enabled = yes(c.around(
                "mode",
                "whether the app runs in a window that the user may move",
            )?);
            let input = object([("enabled", boolean(enabled))]);
            if enabled {
                put(input, "display", screen(c)?);
                put(input, "read", dimensions(c)?)
            }
            window(c, k, input)?
        }
        "launcherCells" => window(
            c,
            k,
            object([
                (
                    "cell",
                    c.around("cell", "the size of one cell of the launcher")?,
                ),
                ("targetCellWidth", c.given("targetCellWidth")?),
                ("targetCellHeight", c.given("targetCellHeight")?),
            ]),
        )?,
        "cutout" => {
            let mode = c.given("windowLayoutInDisplayCutoutMode")?;
            if equal(mode, text("always")) {
                return window(c, k, object([("mode", mode)]));
            }
            let cut = c.around("cutout", "the cutout of the display")?;
            let size = screen(c)?;
            let bars = if equal(mode, text("default")) {
                c.around("bars", "the system bars")?
            } else {
                NONE
            };
            window(
                c,
                k,
                object([
                    ("mode", mode),
                    ("cut", cut),
                    ("display", size),
                    ("bars", bars),
                ]),
            )?
        }
        "betweenBars" => {
            let enabled = yes(c.given("windowOptOutEdgeToEdgeEnforcement")?);
            let bars = if enabled {
                c.around("bars", "the system bars")?
            } else {
                NONE
            };
            window(
                c,
                k,
                object([("enabled", boolean(enabled)), ("bars", bars)]),
            )?
        }
        "splitBar" => {
            if !equal(c.given("uiOptions")?, text("splitActionBarWhenNarrow")) {
                return Ok(fresh());
            }
            write(
                c,
                k,
                object([
                    ("gives", c.rule("gives")),
                    (
                        "narrow",
                        c.around("isNarrow", "whether the screen is narrow")?,
                    ),
                ]),
            )?
        }
        "rightToLeft" => write(
            c,
            k,
            object([
                ("gives", c.rule("gives")),
                ("supported", boolean(yes(c.given("supportsRtl")?))),
            ]),
        )?,
        _ => NONE,
    })
}
