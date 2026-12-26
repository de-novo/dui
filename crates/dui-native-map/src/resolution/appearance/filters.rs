//! AppKit blend names mix encoded colors. Filter objects mix linear
//! light, so only modes that choose one input can share that mapping.
use super::*;
fn inputs(v: &F) -> Result<(&str, &F), F> {
    let args = v.at("arguments");
    if v.string("type") == Some("CoreImage.CIFilter")
        && let Some(name) = args.string("name")
    {
        return Ok((name, args));
    }
    Err(fail("The value is no Core Image filter with a name"))
}
fn keyword(name: &str) -> F {
    F::object([("kind", text("keyword")), ("value", text(name))])
}
fn blend(v: &F) -> Plan {
    let mode = if let Some(name) = v.text() {
        match name.strip_suffix("BlendMode") {
            Some(
                mode @ ("multiply" | "screen" | "overlay" | "darken" | "lighten" | "difference"
                | "exclusion" | "hue" | "saturation" | "color" | "luminosity"),
            ) => mode,
            Some("colorDodge") => "color-dodge",
            Some("colorBurn") => "color-burn",
            Some("hardLight") => "hard-light",
            Some("softLight") => "soft-light",
            _ => return Err(fail(&format!("{name} is no blend mode of a layer"))),
        }
    } else {
        match inputs(v)?.0 {
            "CIDarkenBlendMode" => "darken",
            "CILightenBlendMode" => "lighten",
            "CISourceAtopCompositing" => "source-atop",
            name => {
                return Err(fail(&format!(
                    "{name} mixes linear light, which the blend modes of the model do not"
                )));
            }
        }
    };
    Ok(model("blendMode", keyword(mode)))
}
fn points(value: F) -> F {
    F::object([("value", value), ("unit", text("dp"))])
}
fn blur(value: &F) -> Plan {
    let (name, args) = inputs(value)?;
    if name != "CIGaussianBlur" {
        return Err(fail(&format!(
            "{name} changes linear light, which the filters of the model do not"
        )));
    }
    let radius = args
        .field("inputRadius")
        .cloned()
        .unwrap_or_else(|| num(10.));
    let n = number(&radius);
    if n.is_nan()
        || n < 0.
        || args
            .pairs()
            .iter()
            .any(|(k, _)| !matches!(k.as_str(), "name" | "inputRadius"))
    {
        return Err(fail("The blur has inputs that are not known"));
    }
    Ok(F::object([
        ("kind", text("blur")),
        ("radius", points(radius)),
    ]))
}
fn filters(v: &F) -> Plan {
    let F::List(list) = v else {
        return Err(fail("The filters are no list"));
    };
    let value = if list.is_empty() {
        keyword("none")
    } else {
        let ops = list.iter().map(blur).collect::<Result<Vec<_>, _>>()?;
        F::object([("kind", text("filters")), ("operations", F::List(ops))])
    };
    Ok(model("filter", value))
}
fn repeated(name: &str) -> F {
    F::object([("x", text(name)), ("y", text(name))])
}
fn image(v: &F) -> Plan {
    let path = v
        .string("path")
        .ok_or_else(|| fail("The mask is no image of the project"))?;
    let reference = F::object([("kind", text("project")), ("path", text(path))]);
    let source = F::object([("kind", text("image")), ("reference", reference)]);
    if v.has("resizingMode") && v.string("resizingMode") != Some("stretch") {
        return Err(fail(
            "A mask that repeats from a corner has no form in the model",
        ));
    }
    let caps = ["top", "right", "bottom", "left"].map(|k| {
        (
            k,
            given(v.at("capInsets"), k)
                .cloned()
                .unwrap_or_else(|| num(0.)),
        )
    });
    if caps.iter().all(|(_, x)| x.number() == Some(0.)) {
        let size = F::object([
            ("kind", text("explicit")),
            ("width", length(100., "percent")),
            ("height", length(100., "percent")),
        ]);
        let layer = F::object([
            ("paint", source),
            ("size", size),
            ("repeat", repeated("noRepeat")),
        ]);
        return Ok(model(
            "maskLayers",
            F::object([
                ("kind", text("fillLayers")),
                ("layers", F::List(vec![layer])),
            ]),
        ));
    }
    let scale = v.field("scale").map_or(1., number);
    let slice = F::object(caps.each_ref().map(|(k, x)| (*k, num(number(x) * scale))));
    let outset = F::object(caps.each_ref().map(|(k, _)| (*k, num(0.))));
    let width = F::object(caps.map(|(k, x)| (k, points(x))));
    Ok(model(
        "maskBorder",
        F::object([
            ("kind", text("nineSlice")),
            ("source", source),
            ("slice", slice),
            ("fill", F::Bool(true)),
            ("width", width),
            ("outset", outset),
            ("repeat", repeated("stretch")),
        ]),
    ))
}
pub(super) fn resolve(v: &F) -> Plan {
    if v.field("value") == Some(&F::Null) {
        return Ok(F::object([]));
    }
    match v.string("action") {
        Some("layerBlend") => blend(v.at("value")),
        Some("layerFilters") => filters(v.at("value")),
        _ => image(v.at("value")),
    }
}
