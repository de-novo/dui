//! NSImageView places its bevels in whole points around the picture.
use super::*;

fn layer(name: &str, variant: &str, style: F) -> F {
    F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(&[&format!("variant:{variant}")])),
        ("style", style),
    ])
}
fn rectangle([top, right, bottom, left]: [f64; 4], color: &str) -> F {
    F::object([
        ("position", text("absolute")),
        ("top", number(top)),
        ("right", number(right)),
        ("bottom", number(bottom)),
        ("left", number(left)),
        ("background", text(color)),
    ])
}
fn area(name: &str, variant: &str, edges: [f64; 4], color: &str) -> F {
    layer(name, variant, rectangle(edges, color))
}
fn line(name: &str, variant: &str, side: &str, short: f64, color: &str) -> F {
    let (from, to, thick) = if matches!(side, "top" | "bottom") {
        ("left", "right", "height")
    } else {
        ("top", "bottom", "width")
    };
    layer(
        name,
        variant,
        F::object([
            ("position", text("absolute")),
            (side, number(0.)),
            (from, number(0.)),
            (to, number(short)),
            (thick, number(1.)),
            ("background", text(color)),
        ]),
    )
}

fn bevels(f: &impl Measurements) -> Read<Vec<F>> {
    let color = |token, name: &str, probe| f.color(token, &format!("image-view.{name}"), probe);
    let dark = color("imageFrameLine", "photo", "top0")?;
    let shade = color("imageFrameShade", "photo", "bottom1")?;
    let light = color("imageFrameLight", "groove", "top1")?;
    let plate = color("imageFramePlate", "groove", "fill")?;
    let paper = color("imagePaper", "photo", "fill")?;
    let mut layers = vec![
        area("paper", "photo", [0.; 4], &paper),
        area("shadow", "photo", [2., 0., 0., 2.], &shade),
        area("shadow-inner", "photo", [1.; 4], &shade),
        area("paper-inner", "photo", [1., 2., 2., 1.], &paper),
        line("top", "photo", "top", 1., &dark),
        line("left", "photo", "left", 1., &dark),
        area("light", "groove|button", [0.; 4], &light),
        line("top-shade", "groove", "top", 0., &shade),
        line("left-shade", "groove", "left", 0., &shade),
        line("bottom", "button", "bottom", 0., &dark),
        line("right", "button", "right", 0., &dark),
        area("inner-shade", "groove", [2., 1., 1., 2.], &shade),
        area("inner-shade-raised", "button", [1.; 4], &shade),
        area("inner-light", "button", [1., 2., 2., 1.], &light),
        area("plate", "groove|button", [2.; 4], &plate),
    ];
    for (name, inset, radius, token, probe) in [
        ("rim", 0.5, 5.5, "imageBezelRim", "rim"),
        ("ring", 1., 5., "imageBezelRing", "top1"),
        ("bed", 3., 3., "imageBezel", "fill"),
    ] {
        let mut style = rectangle([inset; 4], &color(token, "gray-bezel", probe)?);
        style.put("borderRadius", number(radius));
        if name == "bed" {
            for (key, light) in [
                ("imageBezelLine", "#0000000b"),
                ("imageBezelShade", "#0000001f"),
            ] {
                f.add(
                    key,
                    F::object([
                        ("light", text(light)),
                        ("dark", text("#00000026")),
                        ("source", text("measured")),
                    ]),
                )?;
            }
            style.put("boxShadow",text("inset 0px 0px 0px 0.5px $imageBezelLine, inset 0px 0.75px 2.5px 0px $imageBezelShade"));
        }
        layers.push(layer(name, "gray-bezel", style));
    }
    Ok(layers)
}

fn room(f: &impl Measurements, name: &str) -> Read<F> {
    let id = format!("image-view.{name}-large");
    let case = f.case(&id, &["scenes/light/measured/picture", "geometry/frame"])?;
    let picture = probe(&case, &id, "picture")?;
    let point = |key| value(picture, key).map(|n| nearest(round(n)));
    let left = point("x")?;
    let top = point("y")?;
    let right = value(frame(&case), "width")? - left - point("width")?;
    let bottom = value(frame(&case), "height")? - top - point("height")?;
    Ok(condition(
        &[&format!("variant:{name}")],
        F::object([
            ("left", number(left)),
            ("top", number(top)),
            ("right", number(right)),
            ("bottom", number(bottom)),
        ]),
    ))
}
pub(super) fn view(f: &impl Measurements) -> Read<F> {
    let mut parts = bevels(f)?;
    let when = ["photo", "gray-bezel", "groove", "button"]
        .into_iter()
        .map(|name| room(f, name))
        .collect::<Read<Vec<_>>>()?;
    let style = F::object([
        ("position", text("absolute")),
        ("inset", number(0.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("overflowX", text("hidden")),
        ("overflowY", text("hidden")),
    ]);
    parts.push(F::object([
        ("name", text("picture")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("slot", text("icon")),
    ]));
    let open = list([F::object([
        ("if", words(&["variant:photo"])),
        (
            "what",
            text("AppKit moves a picture that is smaller than the frame to whole points"),
        ),
    ])]);
    Ok(F::object([
        ("source", text("image")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("image-view")),
                ("style", F::object([("position", text("relative"))])),
                ("parts", F::List(parts)),
            ]),
        ),
    ]))
}
