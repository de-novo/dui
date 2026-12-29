//! Places, layers and text sizing in logical pixels.
//! Flutter framework (BSD-3-Clause), <https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src>.
use super::{Change, Result, Scope, V, dp, fields, json, number, radii, text};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
struct Size {
    width: f64,
    height: f64,
}

fn size(v: &V, name: &str) -> Result<Size> {
    Ok(Size {
        width: number(&v["width"], &format!("the width of {name}"))?,
        height: number(&v["height"], &format!("the height of {name}"))?,
    })
}

fn position(s: &Scope, c: &mut Change, x: f64, y: f64, on: bool) {
    let mut extra = json!({"unit":"dp"});
    if on {
        extra["on"] = s.rule["on"].clone();
    }
    for (edge, n) in [("left", x), ("top", y)] {
        let path = format!("{}.{edge}", text(&s.rule["gives"]));
        c.gives.push(s.like(&path, json!(n), extra.clone()));
    }
}

pub(super) fn tooltip(s: &Scope, c: &mut Change) -> Result<()> {
    const MARGIN: f64 = 10.;
    let target = s.given("target");
    let x = number(&target["dx"], "target.dx")?;
    let y = number(&target["dy"], "target.dy")?;
    let own = size(s.given("tooltipSize"), "the tooltip")?;
    let room = size(s.given("overlaySize"), "the overlay")?;
    let gap = s.given("verticalOffset");
    let gap = if gap.is_null() {
        0.
    } else {
        number(gap, "verticalOffset")?
    };
    let below = y + gap + own.height <= room.height - MARGIN;
    let above = y - gap - own.height >= MARGIN;
    let use_below = if above == below {
        s.given("preferBelow") != false
    } else {
        below
    };
    let top = if use_below {
        (y + gap).min(room.height - MARGIN)
    } else {
        (y - gap - own.height).max(MARGIN)
    };
    let free = room.width - own.width;
    let left = if free <= 2. * MARGIN {
        free / 2.
    } else {
        (x - own.width / 2.).clamp(MARGIN, free - MARGIN)
    };
    position(s, c, left, top, false);
    Ok(())
}

pub(super) fn magnifier(s: &Scope, c: &mut Change) -> Result<()> {
    let edge = number(s.value(), "horizontalScreenEdgePadding")?;
    let read = |key: &str, what: &str, field: &str| {
        let name = &s.rule[key];
        number(
            &s.around(name, what)?[field],
            &format!("{}.{field}", text(name)),
        )
    };
    let free = read("finger", "where the finger is", "dx")? - 40.;
    let width = read("screen", "the width of the screen", "width")?;
    let at = if free < edge {
        edge
    } else {
        free.min(width - edge - 80.)
    };
    c.gives.push(s.give(json!(at), json!({"unit":"dp"})));
    Ok(())
}

pub(super) fn middle(s: &Scope, c: &mut Change) -> Result<()> {
    let name = "the room for the part";
    let room = size(s.around(&s.rule["room"], name)?, name)?;
    let own = size(
        s.around(&s.rule["own"], "the size of the part")?,
        "the part",
    )?;
    let v = s.value();
    let dir = text(&s.own()["direction"]);
    let logical = v.get("start").is_some();
    if logical && !matches!(dir, "ltr" | "rtl") {
        return Err("It depends on the text direction, and the facts do not include it".into());
    }
    let turn = if logical && dir == "rtl" { -1. } else { 1. };
    let place = |bias: f64, side: f64, child: f64| {
        ((side / 2.) * (1. + bias) - child / 2.)
            .max(0.)
            .min(side - child)
    };
    let x = number(
        v.get("x").filter(|v| !v.is_null()).unwrap_or(&v["start"]),
        "x",
    )?;
    let y = number(&v["y"], "y")?;
    position(
        s,
        c,
        place(turn * x, room.width, own.width),
        place(y, room.height, own.height),
        true,
    );
    Ok(())
}

fn padding(insets: &V, dx: f64, dy: f64) -> Result<V> {
    let mut wide = json!({});
    let sides = if insets.get("start").is_some() || insets.get("end").is_some() {
        ["start", "end"]
    } else {
        ["left", "right"]
    };
    for side in [sides[0], sides[1], "top", "bottom"] {
        let n = insets.get(side).map_or(Ok(0.), |v| number(v, side))?;
        let more = if sides.contains(&side) { dx } else { dy };
        wide[side] = dp((n + more).max(0.));
    }
    Ok(wide)
}

pub(super) fn density(s: &Scope, c: &mut Change) -> Result<()> {
    let r = &s.rule;
    let a = fields(s.value());
    let step = |k: &str| a.get(k).map_or(Ok(0.), |v| number(v, k).map(|n| n * 4.));
    let (dx, dy) = (step("horizontal")?, step("vertical")?);
    let p = s
        .find(&r["padding"])
        .filter(|&i| !s.facts[i]["value"].is_null())
        .ok_or_else(|| {
            format!(
                "It depends on the padding, and the facts do not include {}",
                text(&r["padding"])
            )
        })?;
    let (x, y) = if r["onlyWider"] == true {
        (dx.max(0.), 0.)
    } else {
        (dx, dy)
    };
    let pad = padding(&s.facts[p]["value"], x, y)?;
    c.drop_at(s, p);
    let mut limits = json!({});
    if let Some(i) = s.find(&r["limits"]) {
        limits = s.facts[i]["value"].clone();
        c.drop_at(s, i);
    }
    let obj = limits.as_object_mut().ok_or("Missing limits")?;
    for (side, min, d) in [("width", "minWidth", dx), ("height", "minHeight", dy)] {
        let given = obj.remove(side);
        let v = obj
            .get(min)
            .or(given.as_ref())
            .or_else(|| r["least"].get(min));
        let n = v.map_or(Ok(0.), |value| number(value, min))?;
        obj.insert(min.into(), dp((n + d).max(0.)));
    }
    for (k, v) in [("limits", limits), ("padding", pad)] {
        c.gives.push(s.like(text(&r["gives"][k]), v, V::Null));
    }
    Ok(())
}

fn fill(s: &Scope, c: &mut Change, on: &str) {
    for side in ["left", "top", "right", "bottom"] {
        c.gives.push(s.like(
            &format!("widgets.Positioned.{side}"),
            json!(0),
            json!({"unit":"dp","on":on}),
        ));
    }
}

pub(super) fn filter(s: &Scope, c: &mut Change) -> Result<()> {
    static BLENDS: LazyLock<serde_json::Result<V>> = LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../rules/input/flutter-blends.v1.json"
        ))
    });
    let mode = text(s.value());
    let blend = BLENDS
        .as_ref()
        .ok()
        .and_then(|all| all.get(mode))
        .ok_or_else(|| {
            format!("No blend mode of the model is {mode} between a layer and what lies under it")
        })?;
    let keys = &s.rule["filters"];
    let i = s.find(keys).ok_or_else(|| {
        format!(
            "It depends on the filter, and the facts do not include {}",
            text(&keys[0])
        )
    })?;
    if blend != "normal" {
        let mut f = s.facts[i].clone();
        f["on"] = json!("filter");
        c.gives.push(f);
        c.gives.push(s.model(
            "blendMode",
            json!({"kind":"keyword","value":blend}),
            &json!("filter"),
        ));
        fill(s, c, "filter");
        c.drop_at(s, i);
    }
    Ok(())
}

pub(super) fn border(s: &Scope, c: &mut Change) -> Result<()> {
    if s.value() == false
        && let Some(i) = s.find(&s.rule["shape"])
    {
        let mut shape = s.facts[i].clone();
        let v = &mut shape["value"];
        if fields(v)["side"].is_null() {
            return Ok(());
        }
        c.gives.push(s.give(v.clone(), json!({"on":"border"})));
        fill(s, c, "border");
        c.gives.push(s.model(
            "zIndex",
            json!({"kind":"number","value":-1}),
            &json!("border"),
        ));
        if let Some(obj) = v.as_object_mut() {
            obj.retain(|k, _| k.split('.').next() != Some("side"));
        }
        c.changes.insert(i, shape);
    }
    Ok(())
}

pub(super) fn cursor(s: &Scope, c: &mut Change) -> Result<()> {
    if s.around(&s.rule["moves"], "whether the finger moves the cursor")? == true {
        c.gives.push(s.give(s.value().clone(), V::Null));
    }
    Ok(())
}

pub(super) fn icon(s: &Scope, c: &mut Change) -> Result<()> {
    if s.value() != true && s.near("color").is_none() {
        let color = s.around(&s.rule["color"], "the color of the icons around it")?;
        c.gives.push(s.give(color.clone(), V::Null));
    }
    Ok(())
}

pub(super) fn cell(s: &Scope, c: &mut Change) -> Result<()> {
    let pair = |key: &str, what: &str| {
        let read = |name: &V| number(s.around(name, what)?, text(name));
        let names = &s.rule[key];
        Ok::<_, String>((read(&names[0])?, read(&names[1])?))
    };
    let (column, row) = pair("cell", "the place of the cell")?;
    let (right, bottom) = pair("last", "the number of the cells")?;
    let n = if s.value() == "horizontal" {
        column * (bottom + 1.) + row
    } else {
        row * (right + 1.) + column
    };
    c.gives
        .push(s.model("zIndex", json!({"kind":"number","value":n}), &s.rule["on"]));
    Ok(())
}

pub(super) fn corners(s: &Scope, c: &mut Change) -> Result<()> {
    if !s.value().is_null() {
        let name = &s.rule["ratio"];
        let scale = number(s.around(name, "the pixels of a point")?, text(name))?;
        let v = fields(s.value());
        let radii = radii(|k| number(&v[k], k).map(|n| n / scale))?;
        c.gives.push(s.give(radii, json!({"on":s.rule["on"]})));
    }
    Ok(())
}

pub(super) fn font(s: &Scope, c: &mut Change) -> Result<()> {
    let style = s.value();
    let fallback = fields(&style["fontFamilyFallback"]);
    let mut fact = s.own().clone();
    if let Some(others) = fallback.as_array().filter(|a| !a.is_empty()) {
        let installed = s.around(&s.rule["fonts"], "the fonts of the app and of the device")?;
        let choices = std::iter::once(&style["fontFamily"])
            .chain(others)
            .map(fields);
        let family = choices
            .into_iter()
            .find(|f| installed.as_array().is_some_and(|a| a.contains(f)));
        let obj = fact["value"].as_object_mut().ok_or("Missing style")?;
        obj.remove("fontFamilyFallback");
        obj.remove("fontFamily");
        if let Some(name) = family {
            obj.insert("fontFamily".into(), json!({"value":name}));
        }
    }
    c.gives.push(fact);
    Ok(())
}
