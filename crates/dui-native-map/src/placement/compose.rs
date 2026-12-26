//! Compose works in dp. Absolute positions and the result of app code
//! already have a direction. Only a horizontal bias can need mirroring.
use super::*;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Inside,
    Outside,
    Align,
    Page,
    Popup,
    Layout,
    Tab,
    Carousel,
    Blur,
}
fn padding(v: &F, outside: bool) -> Result<F> {
    let width = val(v, "width");
    let height = val(v, "height");
    let bounds = v.at("rulers");
    if !matches!(bounds, F::List(_) | F::Record(_)) {
        return Err("It depends on the rulers, and the facts do not include their places".into());
    }
    let limit = |key: &str, usual: f64, most: f64| -> Result<f64> {
        Ok(bounds
            .field(key)
            .map(|x| number(x, key))
            .transpose()?
            .unwrap_or(usual)
            .max(0.)
            .min(most))
    };
    let mut rect = [
        limit("left", 0., width)?,
        limit("top", 0., height)?,
        limit("right", width, width)?,
        limit("bottom", height, height)?,
    ];
    if outside {
        let [l, t, r, b] = rect;
        rect = if l > 0. {
            [0., 0., l, height]
        } else if t > 0. {
            [0., 0., width, t]
        } else if r < width {
            [r, 0., width, height]
        } else if b < height {
            [0., b, width, height]
        } else {
            [0.; 4]
        };
    }
    Ok(obj([
        ("left", dp(rect[0])),
        ("top", dp(rect[1])),
        ("right", dp(width - rect[2])),
        ("bottom", dp(height - rect[3])),
    ]))
}
fn align(v: &F) -> Result<F> {
    let path = v.string("path").unwrap_or_default();
    let value = v.at("input");
    let result = value.at("result");
    let mut at = [0.; 2];
    for (i, (axis, side, key)) in [
        ("x", "width", "horizontalBias"),
        ("y", "height", "verticalBias"),
    ]
    .into_iter()
    .enumerate()
    {
        if (i == 0 && path.contains(".Vertical.")) || (i == 1 && path.contains(".Horizontal.")) {
            continue;
        }
        if let Some(given) = if result.number().is_some() {
            Some(result)
        } else {
            result.field(axis)
        } {
            at[i] = number(given, axis)?;
            continue;
        }
        let bias = value
            .field("bias")
            .filter(|x| **x != F::Null)
            .or_else(|| value.field(key))
            .ok_or_else(|| {
                format!(
                    "{path} is code of the app, and the facts do not include the place it returns"
                )
            })?;
        let Some(pair) = v.field(side) else {
            return Ok(obj([("measure", text(side))]));
        };
        let relative = i == 0 && !path.contains("Absolute") && !yes(value, "absolute");
        let dir = v.string("direction");
        if relative && !matches!(dir, Some("rtl" | "ltr")) {
            return Err("It depends on the text direction, and the facts do not include it".into());
        }
        let sign = if relative && dir == Some("rtl") {
            -1.
        } else {
            1.
        };
        at[i] = ((val(pair, "room") - val(pair, "own")) / 2.) * (1. + sign * number(bias, "bias")?);
    }
    Ok(point(at[0], at[1]))
}
fn carousel(v: &F) -> Result<F> {
    let across = v.string("orientation") == Some("Horizontal");
    let w = val(v, "width");
    let h = val(v, "height");
    let (mut a, mut b) = (val(v, "start"), val(v, "end"));
    if b <= a {
        a = 0.;
        b = if across { w } else { h };
    }
    let mut outline = obj([(
        "rect",
        obj([
            ("left", n(if across { a } else { 0. })),
            ("top", n(if across { 0. } else { a })),
            ("right", n(if across { b } else { w })),
            ("bottom", n(if across { h } else { b })),
        ]),
    )]);
    let shape = v.at("shape");
    if shape != &F::Null && shape.text() != Some("RectangleShape") {
        let mut radii = vec![];
        for name in ["topStart", "topEnd", "bottomEnd", "bottomStart"] {
            let r = shape.at("corners").at(name);
            if shape.string("shape") != Some("RoundedCornerShape") || r.string("unit") != Some("dp")
            {
                return Err(
                    "The clip of the item takes only a rounded rectangle with corners in dp".into(),
                );
            }
            radii.push(obj([
                ("x", r.at("value").clone()),
                ("y", r.at("value").clone()),
            ]));
        }
        outline.put("radii", F::List(radii));
        outline = obj([("roundRect", outline)]);
    }
    let by = val(v, "moved");
    Ok(obj([
        ("outline", outline),
        ("offset", if across { point(by, 0.) } else { point(0., by) }),
    ]))
}
pub(super) fn read(kind: Kind, v: &F) -> Result<F> {
    match kind {
        Kind::Inside => padding(v, false),
        Kind::Outside => padding(v, true),
        Kind::Align => align(v),
        Kind::Carousel => carousel(v),
        Kind::Page => {
            let page = v.at("page");
            let size = page
                .field("value")
                .filter(|x| matches!(x, F::Record(_) | F::List(_)))
                .unwrap_or(page);
            if !v.has("page") || size.text() == Some("Fill") || size.string("value") == Some("Fill")
            {
                return Ok(F::Null);
            }
            Ok(n(number(
                size.field("pageSize")
                    .filter(|x| **x != F::Null)
                    .unwrap_or(size),
                "pageSize",
            )?))
        }
        Kind::Popup => {
            let keep = |axis: &str, k: &str| {
                let p = val(v, axis);
                if !v.has("screen") {
                    p
                } else {
                    p.min(val(v.at("screen"), k) - val(v.at("popup"), k))
                        .max(0.)
                }
            };
            Ok(point(keep("x", "width"), keep("y", "height")))
        }
        Kind::Layout => {
            let r = v.at("result");
            let path = v.string("path").unwrap_or_default();
            if ["width", "height", "x", "y"]
                .iter()
                .any(|k| r.at(k).number().is_none())
            {
                return Err(format!(
                    "{path} is code of the app, and the facts do not include the size and the place that it returns"
                ));
            }
            Ok(obj([
                (
                    "size",
                    obj([
                        ("width", dp(val(r, "width"))),
                        ("height", dp(val(r, "height"))),
                    ]),
                ),
                ("offset", point(val(r, "x"), val(r, "y"))),
            ]))
        }
        Kind::Tab => {
            let tab = v.at("tab");
            let left = number(tab.at("left"), "left")?;
            let width = number(tab.at("width"), "width")?;
            let own = if yes(v, "matchContent") {
                number(tab.at("contentWidth"), "contentWidth")?
            } else {
                width
            };
            Ok(obj([
                ("width", n(own)),
                ("offset", point(left + (width - own) / 2., 0.)),
            ]))
        }
        Kind::Blur => Ok(n(val(v, "radius") * 0.57735)),
    }
}
