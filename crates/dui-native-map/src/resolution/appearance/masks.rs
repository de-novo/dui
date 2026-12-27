//! Admit only a single, opaque shape or a whole-view axial gradient.
use super::*;
const SIDES: [&str; 4] = ["x", "y", "width", "height"];
fn opaque(ink: &F) -> bool {
    crate::foundation::color::rgba_bytes(ink.items(), F::number).is_some_and(|rgba| rgba[3] == 255)
}
fn only(a: &F, names: &[&str]) -> bool {
    a.pairs().iter().all(|(k, _)| names.contains(&k.as_str()))
}
fn rectangle(a: &F) -> Result<&F, F> {
    a.field("frame")
        .filter(|f| SIDES.iter().all(|k| f.at(k).number().is_some()))
        .ok_or_else(|| fail("The mask needs its own frame"))
}
fn origin(f: &F) -> bool {
    f.at("x").number() == Some(0.) && f.at("y").number() == Some(0.)
}
fn gradient(v: &F, a: &F) -> Plan {
    let bad = || fail("The mask is no straight gradient over the whole view");
    if !only(
        a,
        &[
            "colors",
            "locations",
            "startPoint",
            "endPoint",
            "frame",
            "type",
        ],
    ) || a.has("type") && a.string("type") != Some("axial")
    {
        return Err(bad());
    }
    let frame = rectangle(a)?;
    let size = around(v, "size", "the size of the view")?;
    let mut whole = point(0., 0.);
    merge(&mut whole, size);
    if !SIDES.iter().all(|k| whole.at(k).number().is_some()) {
        return Err(fail("The mask needs the size of the view"));
    }
    if !origin(frame)
        || frame.at("width") != whole.at("width")
        || frame.at("height") != whole.at("height")
    {
        return Err(bad());
    }
    let mut args = F::object([]);
    args.assign("colors", a.field("colors"));
    args.put("stops", a.at("locations").clone());
    args.put(
        "begin",
        a.field("startPoint")
            .cloned()
            .unwrap_or_else(|| point(0.5, 0.)),
    );
    args.put(
        "end",
        a.field("endPoint")
            .cloned()
            .unwrap_or_else(|| point(0.5, 1.)),
    );
    let mask = crate::drawing::unit_mask(&args)
        .ok_or_else(|| fail("The gradient of the mask has no form in the model"))?;
    Ok(model("maskLayers", mask))
}
fn box_mask(a: &F) -> Plan {
    if !only(a, &["frame", "backgroundColor", "cornerRadius"]) || !opaque(a.at("backgroundColor")) {
        return Err(fail("The mask paints more than a box in an opaque color"));
    }
    let f = rectangle(a)?;
    let mut rect = F::object(SIDES.map(|k| (k, dp(measure(f, k)))));
    if let Some(r) = a.field("cornerRadius").filter(|r| truthy(r)) {
        let radius = F::object([("value", r.clone()), ("unit", text("dp"))]);
        let corner = F::object([("x", radius.clone()), ("y", radius)]);
        rect.put(
            "round",
            F::object(
                ["topLeft", "topRight", "bottomRight", "bottomLeft"].map(|k| (k, corner.clone())),
            ),
        )
    }
    let clip = F::object([("shape", F::object([("xywh", rect)]))]);
    Ok(model(
        "clipShape",
        F::object([("kind", text("clipShape")), ("clips", F::List(vec![clip]))]),
    ))
}
pub(super) fn resolve(v: &F) -> Plan {
    if flag(v, "reset") {
        return Ok(F::object([("empty", F::Bool(true))]));
    }
    if v.string("platform") == Some("macOS") && v.string("yAxis") != Some("down") {
        return Err(fail("The y axis of the masked layer has to run down"));
    }
    let kind = v
        .at("rule")
        .at("types")
        .string(v.string("type").unwrap_or(""));
    if !matches!(kind, Some("box" | "shape" | "gradient")) {
        return Err(fail(
            "The mask is a view whose picture the model has no mask for",
        ));
    }
    let Some(a) = v.field("members") else {
        return Ok(F::object([("read", F::Bool(true))]));
    };
    match kind {
        Some("gradient") => gradient(v, a),
        Some("box") => box_mask(a),
        _ => {
            if !only(a, &["path", "frame", "fillColor", "fillRule"])
                || a.has("fillColor") && !opaque(a.at("fillColor"))
                || a.has("frame") && !origin(a.at("frame"))
            {
                return Err(fail(
                    "The mask paints more than the filled outline of its layer",
                ));
            }
            Ok(F::object([
                ("shape", F::Bool(true)),
                ("evenOdd", F::Bool(a.string("fillRule") == Some("evenOdd"))),
            ]))
        }
    }
}

pub(super) fn stroke(v: &F) -> Plan {
    let a = v.at("value");
    let style = a.at("style").at("value");
    let fields = if style.is_object() {
        given(style, "args").unwrap_or(style)
    } else {
        a
    };
    let width = given(fields, "lineWidth")
        .cloned()
        .unwrap_or_else(|| dp(1.));
    let n = measure(&width, "value");
    if width.string("unit") != Some("dp") || n.is_nan() || n <= 0. {
        return Err(fail("The width of the stroke is not known"));
    }
    let dash = fields.at("dash").at("value");
    let join = fields.at("lineJoin").field("value");
    let plain = dash.items().is_empty()
        && dash.text().is_none_or(str::is_empty)
        && !truthy(dash.at("length"))
        && join.is_none_or(|s| s.text().map(last) == Some("miter"))
        && a.at("antialiased").field("value") != Some(&F::Bool(false));
    let inside = v.string("action") == Some("strokeInside");
    if inside && plain {
        return Ok(F::object([("width", width)]));
    }
    let fill = answer(v, "fill", "near", "fill", "")?.at("value");
    if !inside {
        if truthy(fill.at("style")) {
            return Err(fail("The fill style of a stroked outline is not modeled"));
        }
        return Ok(F::object([
            ("paint", F::Bool(true)),
            ("take", F::Bool(truthy(fill))),
        ]));
    }
    if truthy(fill) {
        return Err(fail(
            "The stroke lies inside the filled shape, so it needs a node of its own",
        ));
    }
    let s = around(v, "size", "the size of the shape's box")?;
    let (Some(w), Some(h)) = (s.at("width").number(), s.at("height").number()) else {
        return Err(fail("The box of the shape has no width and height"));
    };
    let rect = F::object([
        ("x", dp(0.)),
        ("y", dp(0.)),
        ("width", dp(w)),
        ("height", dp(h)),
    ]);
    Ok(F::object([("amount", dp(n / 2.)), ("rect", wrapped(rect))]))
}
