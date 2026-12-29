//! Only the drawing element's addFilter call owns the filter. Its SDK tag
//! distinguishes constructors with identical argument labels.
use super::{Shadow, V, brightness, bytes, filters, hex, only, points, scalar};
use dui_core::source_model::{FilterOperation as Op, Length, LengthUnit, StyleValue};

fn operation(op: Op) -> Option<V> {
    serde_json::to_value(StyleValue::Filters {
        operations: vec![op],
    })
    .ok()
}

fn fraction(arg: &V) -> Option<f64> {
    only(arg, &["value"])?;
    scalar(arg).filter(|n| (0.0..=1.).contains(n))
}

fn threshold(args: &V) -> Option<V> {
    only(args, &["min", "max", "color"])?;
    let min = fraction(&args["min"])?;
    let max = args.get("max").map_or(Some(1.), fraction)?;
    if min > max {
        return None;
    }
    // The SDK declares max = 1 and color = Color.black.
    let ink = if let Some(arg) = args.get("color") {
        only(arg, &["value"])?;
        bytes(&arg["value"])?
    } else {
        [0, 0, 0, 255]
    };
    operation(Op::AlphaThreshold {
        min,
        max,
        color: hex(ink),
    })
}

fn empty_options(arg: &V) -> Option<()> {
    only(arg, &["value"])?;
    arg["value"].as_array()?.is_empty().then_some(())
}

fn adjustment(tag: &str, args: &V) -> Option<V> {
    only(args, &["amount"])?;
    // colorInvert alone has an SDK default for amount.
    let amount = if tag == "contextColorInvert" && args.get("amount").is_none() {
        1.
    } else {
        only(&args["amount"], &["value"])?;
        scalar(&args["amount"])?
    };
    operation(match tag {
        "contextBrightness" => return brightness(amount),
        "contextContrast" if amount >= 0. => Op::Contrast { amount },
        "contextSaturation" if amount >= 0. => Op::Saturate { amount },
        "contextGrayscale" if (0.0..=1.).contains(&amount) => Op::Grayscale { amount },
        "contextColorInvert" if (0.0..=1.).contains(&amount) => Op::Invert { amount },
        _ => return None,
    })
}

fn shadow(args: &V) -> Option<V> {
    only(args, &["color", "radius", "x", "y", "blendMode", "options"])?;
    if let Some(mode) = args.get("blendMode") {
        only(mode, &["value"])?;
        if mode["value"] != "normal" {
            return None;
        }
    }
    // A default linear-space color cannot be substituted for resolved ink.
    only(&args["color"], &["value"])?;
    for key in ["radius", "x", "y"] {
        if let Some(arg) = args.get(key) {
            only(arg, &["value", "unit"])?;
        }
    }
    let shadow = Shadow::read(args)?;
    (shadow.sigma * 2.).is_finite().then_some(())?;
    Some(filters(&[shadow.model()?]))
}

pub(super) fn read(call: &V, tag: &str) -> Option<V> {
    only(call, &["filter", "options"])?;
    only(&call["filter"], &["value"])?;
    if let Some(options) = call.get("options") {
        empty_options(options)?;
    }
    let args = &call["filter"]["value"];
    if let Some(options) = args.get("options") {
        empty_options(options)?;
    }
    match tag {
        "contextAlphaThreshold" => threshold(args),
        "contextHueRotation" => {
            only(args, &["angle"])?;
            only(&args["angle"], &["value"])?;
            let angle = &args["angle"]["value"];
            only(angle, &["degrees"])?;
            only(&angle["degrees"], &["value"])?;
            let degrees = scalar(&angle["degrees"])?;
            operation(Op::HueRotate { degrees })
        }
        "contextBlur" => {
            only(args, &["radius", "options"])?;
            only(&args["radius"], &["value", "unit"])?;
            let radius = points(&args["radius"]).filter(|n| *n >= 0.)?;
            operation(Op::Blur {
                radius: Length {
                    value: radius,
                    unit: LengthUnit::Dp,
                }
                .into(),
            })
        }
        "contextShadow" => shadow(args),
        _ => adjustment(tag, args),
    }
}
