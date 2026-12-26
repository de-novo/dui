//! Image caps, orientation and the alignment rectangle in image points.
use super::*;

const SIZE: &str = "the size of the image in points";
fn size(v: &F, slot: &str, axis: &str) -> Result<f64, F> {
    let s = answer(v, slot, "around", "size", SIZE)?.at("value");
    if measure(s, "width") > 0. && measure(s, "height") > 0. {
        Ok(measure(s, axis))
    } else {
        Err(fail("The size of the image is no size"))
    }
}
// The SDK reads every alias in a group before taking the first one.
fn part<'a>(v: &'a F, keys: &[&str]) -> Result<Option<&'a F>, F> {
    let mut first = None;
    let calls = v.at("value");
    for k in keys {
        let value = if let Some(arg) = given(calls, k) {
            Some(given(arg, "value").unwrap_or(arg))
        } else {
            answer(v, k, "given", k, "")?.field("value")
        };
        first = first.or(value)
    }
    Ok(first)
}
fn cap(value: Option<&F>, what: &str) -> Result<f64, F> {
    value
        .map_or(Some(0.), F::number)
        .filter(|n| *n >= 0.)
        .ok_or_else(|| fail(&format!("The {what} is no length")))
}
fn old_caps(v: &F, left: Option<&F>, top: Option<&F>) -> Result<[f64; 4], F> {
    let l = cap(left.filter(|x| **x != F::Null), "cap")?;
    let t = cap(top.filter(|x| **x != F::Null), "cap")?;
    let w = size(v, "oldWidth", "width")?;
    let h = size(v, "oldHeight", "height")?;
    let r = if l == 0. { 0. } else { w - l - 1. };
    let b = if t == 0. { 0. } else { h - t - 1. };
    if r < 0. {
        return Err(fail("The right cap is no length"));
    }
    if b < 0. {
        return Err(fail("The bottom cap is no length"));
    }
    Ok([t, r, b, l])
}
fn insets(v: &F) -> Result<[f64; 4], F> {
    let a = part(v, &["withCapInsets", "capInsets"])?
        .filter(|a| **a != F::Null)
        .unwrap_or_else(|| {
            if flag(v, "hasTop") {
                v.at("value")
            } else {
                &F::Null
            }
        });
    let top = cap(a.field("top"), "top cap")?;
    let bottom = cap(a.field("bottom"), "bottom cap")?;
    let left = cap(given(a, "left").or_else(|| given(a, "leading")), "left cap")?;
    let right = cap(
        given(a, "right").or_else(|| given(a, "trailing")),
        "right cap",
    )?;
    Ok([top, right, bottom, left])
}
fn unscaled(v: &F) -> Result<bool, F> {
    let Some(s) = given(v.at("rule"), "scaling") else {
        return Ok(false);
    };
    let near = answer(v, "scale", "near", "near", "")?;
    let mode = match given(near, "value").or_else(|| given(s, "default")) {
        Some(value) => value,
        None => around(v, "around", "how the view scales its image")?,
    };
    if mode == s.at("fills") {
        Ok(false)
    } else if s.at("unscaled").items().contains(mode) {
        Ok(true)
    } else {
        Err(fail(
            "The caps of an image that keeps its ratio lie in the box of the image, which the model cuts at the box of the element",
        ))
    }
}
pub(super) fn caps(v: &F) -> Plan {
    let rule = v.at("rule");
    let left = part(v, &["withLeftCapWidth", "leftCapWidth"])?;
    let top = part(v, &["topCapHeight"])?;
    let (caps, tile) = if left.is_some() || top.is_some() {
        (old_caps(v, left, top)?, false)
    } else {
        let caps = insets(v)?;
        let mode = part(v, &["resizingMode"])?
            .filter(|m| **m != F::Null)
            .unwrap_or_else(|| rule.at("mode"));
        let tile = match mode.text() {
            Some("tile" | "UIImageResizingModeTile") => true,
            Some("stretch" | "UIImageResizingModeStretch") => false,
            _ => return Err(fail("The resizing mode is not a known one")),
        };
        (caps, tile)
    };
    let plain = !tile && caps == [0.; 4];
    if plain && truthy(rule.at("plain")) {
        let mut result = gives(F::object([("resizingMode", wrapped(text("stretch")))]));
        result.put("plain", F::Bool(true));
        return Ok(result);
    }
    if plain || unscaled(v)? {
        return Ok(model(
            "imageSlice",
            F::object([("kind", text("keyword")), ("value", text("none"))]),
        ));
    }
    let mut slice = F::object([]);
    for (i, k) in ["top", "right", "bottom", "left"].into_iter().enumerate() {
        let share = if caps[i] == 0. {
            num(0.)
        } else {
            length(
                caps[i] / size(v, k, if i % 2 == 0 { "height" } else { "width" })? * 100.,
                "percent",
            )
        };
        slice.put(k, share)
    }
    let mut value = F::object([("kind", text("imageSlice")), ("slice", slice)]);
    if !tile {
        value.put(
            "repeat",
            F::object([("x", text("stretch")), ("y", text("stretch"))]),
        )
    }
    let mut result = model("imageSlice", value);
    if tile {
        result.put("tiles", F::Bool(true))
    }
    Ok(result)
}
pub(super) fn flip(v: &F) -> Plan {
    let name = js(Some(around(
        v,
        "gives",
        "the orientation of the image that it flips",
    )?));
    let base = name.strip_suffix("Mirrored").unwrap_or(&name);
    if !matches!(base, "up" | "down" | "left" | "right") {
        return Err(fail("The orientation of the image is not a known one"));
    }
    Ok(gives(if base == name {
        text(&format!("{base}Mirrored"))
    } else {
        text(base)
    }))
}
pub(super) fn alignment(v: &F) -> Plan {
    let a = v.at("value");
    let size = around(v, "size", SIZE)?;
    let bad = || fail("The alignment rectangle is no rectangle");
    let x = a.at("x").number().ok_or_else(bad)?;
    let y = a.at("y").number().ok_or_else(bad)?;
    let top = measure(size, "height") - y - measure(a, "height");
    let right = measure(size, "width") - x - measure(a, "width");
    if !top.is_finite() || !right.is_finite() {
        return Err(bad());
    }
    Ok(gives(F::object([
        ("top", dp(top)),
        ("left", dp(x)),
        ("bottom", dp(y)),
        ("right", dp(right)),
    ])))
}
