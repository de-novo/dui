//! Android window display constraints, system bar colors and cutout modes.
use super::*;
fn screen() -> Outcome {
    let size = around("display", "the size of the display")?;
    Ok(object([
        ("width", number(size.field("width"), text("width"))?),
        ("height", number(size.field("height"), text("height"))?),
    ]))
}
fn dimensions() -> Outcome {
    let out = array();
    for row in entries(context("read")) {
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
fn window(kind: &str, input: Js) -> Outcome {
    let params = spread(object([("gives", rule("gives"))]), input);
    let rows = pair(port("display"), text(kind), params)?;
    pair(port("placed"), rows, context("like"))
}
fn background() -> Outcome {
    let color = entries(context("facts"))
        .rfind(|v| equal(v.field("path"), rule("color")))
        .unwrap_or(NONE)
        .field("value");
    let translucent = single(context("given"), rule("translucent"))?;
    let draws = if yes(translucent) {
        NONE
    } else {
        {
            let v = given("windowDrawsSystemBarBackgrounds")?;
            if absent(v) {
                near("windowDrawsSystemBarBackgrounds")?
            } else {
                v
            }
        }
    };
    let contrast =
        !yes(translucent) && !no(draws) && yes(single(context("given"), rule("contrast"))?);
    let alpha = if absent(color) {
        numeric(0.)
    } else {
        get(color, numeric(3.))
    };
    let light = if contrast && equal(alpha, numeric(0.)) {
        single(context("given"), rule("light"))?
    } else {
        NONE
    };
    write(
        "barBackground",
        object([
            ("rule", context("rule")),
            ("translucent", translucent),
            ("draws", draws),
            ("contrast", boolean(contrast)),
            ("alpha", alpha),
            ("light", light),
        ]),
    )
}
pub(super) fn apply(k: &str) -> Outcome {
    Ok(match k {
        "barBackground" => background()?,
        "barDivider" => write(k, rule("gives"))?,
        "leastWidth" => window(k, object([("display", screen()?), ("read", dimensions()?)]))?,
        "floating" => window(k, object([("floating", given("windowIsFloating")?)]))?,
        "behindWindow" => {
            let wallpaper = yes(given("windowShowWallpaper")?);
            let translucent = if wallpaper {
                NONE
            } else {
                given("windowIsTranslucent")?
            };
            write(
                k,
                object([
                    ("gives", rule("gives")),
                    ("wallpaper", boolean(wallpaper)),
                    ("translucent", translucent),
                ]),
            )?
        }
        "windowInDisplay" => {
            let size = screen()?;
            if entries(context("read"))
                .any(|v| string_value(v.field("path")).ends_with("screenOrientation"))
            {
                return window(
                    k,
                    object([
                        ("display", size),
                        ("orientation", js_string(given("screenOrientation")?)),
                    ]),
                );
            }
            let (least, most) = (given("minAspectRatio")?, given("maxAspectRatio")?);
            window(
                k,
                object([
                    ("display", size),
                    ("least", ratio(least)?),
                    ("most", ratio(most)?),
                ]),
            )?
        }
        "freeWindow" => {
            let enabled = yes(around(
                "mode",
                "whether the app runs in a window that the user may move",
            )?);
            let input = object([("enabled", boolean(enabled))]);
            if enabled {
                put(input, "display", screen()?);
                put(input, "read", dimensions()?)
            }
            window(k, input)?
        }
        "launcherCells" => window(
            k,
            object([
                (
                    "cell",
                    around("cell", "the size of one cell of the launcher")?,
                ),
                ("targetCellWidth", given("targetCellWidth")?),
                ("targetCellHeight", given("targetCellHeight")?),
            ]),
        )?,
        "cutout" => {
            let mode = given("windowLayoutInDisplayCutoutMode")?;
            if equal(mode, text("always")) {
                return window(k, object([("mode", mode)]));
            }
            let cut = around("cutout", "the cutout of the display")?;
            let size = screen()?;
            let bars = if equal(mode, text("default")) {
                around("bars", "the system bars")?
            } else {
                NONE
            };
            window(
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
            let enabled = yes(given("windowOptOutEdgeToEdgeEnforcement")?);
            let bars = if enabled {
                around("bars", "the system bars")?
            } else {
                NONE
            };
            window(k, object([("enabled", boolean(enabled)), ("bars", bars)]))?
        }
        "splitBar" => {
            if !equal(given("uiOptions")?, text("splitActionBarWhenNarrow")) {
                return Ok(fresh());
            }
            write(
                k,
                object([
                    ("gives", rule("gives")),
                    (
                        "narrow",
                        around("isNarrow", "whether the screen is narrow")?,
                    ),
                ]),
            )?
        }
        "rightToLeft" => write(
            k,
            object([
                ("gives", rule("gives")),
                ("supported", boolean(yes(given("supportsRtl")?))),
            ]),
        )?,
        _ => NONE,
    })
}
