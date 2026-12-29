//! Flutter 3.50.4, material/input_decorator.dart:2357-2365 and
//! material/input_border.dart:153-170,235-272,331-360,552-587.
//! Only the state borders use their own side unchanged. A generic border
//! can be restyled by InputDecorator, so it is not a substitute for one.
use super::{F, Pick, argument, dimension};
use crate::foundation::color::rgba_bytes;
use serde_json::{Value, json};

pub(super) fn typed(name: &str, arg: &F) -> bool {
    matches!(
        name,
        "enabledBorder" | "disabledBorder" | "errorBorder" | "focusedBorder" | "focusedErrorBorder"
    ) && arg.at("value").string("type").is_some()
}

fn bare(arg: &F) -> Option<&F> {
    if !arg.has("value") {
        return Some(arg);
    }
    (argument(arg) && !arg.has("problem") && !arg.has("unit")).then(|| arg.at("value"))
}

fn args<'a>(call: &'a F, kind: &str, names: &[&str]) -> Option<&'a F> {
    let item = bare(call)?;
    let args = item.at("arguments");
    (item.string("type") == Some(kind)
        && args.is_object()
        && item
            .pairs()
            .iter()
            .all(|(k, _)| matches!(k.as_str(), "type" | "arguments"))
        && args
            .pairs()
            .iter()
            .all(|(k, _)| names.contains(&k.as_str())))
    .then_some(args)
}

fn flatten(value: &F, has_label: bool) -> Option<Value> {
    let class = value.string("type")?;
    let outline = match class {
        "material.OutlineInputBorder" => true,
        "material.UnderlineInputBorder" => false,
        _ => return None,
    };
    let border = args(value, class, &["borderSide", "borderRadius", "gapPadding"])?;
    // Gap padding is not itself a gap. Without a floating label there
    // is no notch. Its actual extent otherwise needs label measurements.
    if outline && has_label {
        return None;
    }
    if let Some(gap) = border.field("gapPadding") {
        if !outline {
            return None;
        }
        dimension(gap)?;
    }
    let side = args(
        border.at("borderSide"),
        "painting.BorderSide",
        &["color", "width", "strokeAlign", "style"],
    )?;
    let width = dimension(side.at("width"))?;
    let color = rgba_bytes(bare(side.at("color"))?.items(), F::number)?;
    // painting/borders.dart:69-74 defaults to an inside solid stroke.
    if let Some(style) = side.field("style")
        && !matches!(
            bare(style)?.text()?,
            "solid" | "BorderStyle.solid" | "painting.BorderStyle.solid"
        )
    {
        return None;
    }
    if let Some(align) = side.field("strokeAlign")
        && bare(align)?.number() != Some(-1.)
    {
        return None;
    }
    let mut out = json!({
        "type":{"value":class.strip_prefix("material.")?},
        "borderSide.width":{"value":width,"unit":"dp"},
        "borderSide.color":{"value":color}
    });
    if outline {
        out["borderSide.style"] = json!({"value":"solid"});
        out["borderSide.strokeAlign"] = json!({"value":-1});
    }
    let radius = border.at("borderRadius");
    let corners = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
    let common = args(radius, "painting.BorderRadius.circular", &["radius"]);
    let per_corner = args(radius, "painting.BorderRadius.only", &corners);
    for corner in corners {
        let amount = if let Some(common) = common {
            dimension(common.at("radius"))?
        } else if let Some(item) = per_corner?.field(corner) {
            dimension(args(item, "dart:ui.Radius.circular", &["radius"])?.at("radius"))?
        } else {
            // BorderRadius.only leaves all other corners at Radius.zero.
            0.
        };
        for axis in ["x", "y"] {
            out[format!("{corner}.{axis}")] = json!({"value":amount,"unit":"dp"});
        }
    }
    Some(out)
}

pub(super) fn resolved(mut pick: Pick, facts: &[F], node: &F) -> Pick {
    let arg = pick.argument(facts);
    if !arg.has("unit")
        && !arg.has("problem")
        && let Some(value) = flatten(arg.at("value"), node.at("hasLabel") == &F::Bool(true))
    {
        pick.replacement = Some(json!({"value":value}));
        pick
    } else {
        pick.invalid(
            "Input border needs a resolved solid side, circular corners and no label notch",
        )
    }
}
