//! Material defaults use the nearest widget setting before its theme.
//! Flutter framework (BSD-3-Clause), <https://github.com/flutter/flutter/tree/master/packages/flutter/lib/src/material>.
use super::{Change, Result, Scope, V, dp, fields, json, last, number, radii, text};

const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn color(v: &V, name: &str) -> Result<[u8; 4]> {
    serde_json::from_value(v.clone()).map_err(|_| format!("{name} is not a color"))
}

fn dark([r, g, b, _]: [u8; 4]) -> bool {
    let [r, g, b] = [r, g, b].map(|v| {
        let p = f64::from(v) / 255.;
        if p <= 0.03928 {
            p / 12.92
        } else {
            ((p + 0.055) / 1.055).powf(2.4)
        }
    });
    (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05).powi(2) <= 0.15
}

fn nearest<'a>(s: &'a Scope, key: &V) -> Option<&'a V> {
    s.ids
        .iter()
        .rev()
        .map(|&i| &s.facts[i])
        .find(|f| f["path"] == *key)?
        .get("value")
        .filter(|v| !v.is_null())
}

fn ink(s: &Scope, theme: &str) -> Result<[u8; 4]> {
    let r = &s.rule;
    let scheme = nearest(s, &r["scheme"]).map(fields).unwrap_or_default();
    let role = |k: &str, what: &str| {
        if !scheme[k].is_null() {
            return Ok(&scheme[k]);
        }
        s.around(&json!(format!("{}.{k}", text(&r["colors"]))), what)
    };
    if theme == "accent" {
        return color(
            role("secondary", "the secondary color of the theme")?,
            "secondary",
        );
    }
    if theme != "normal"
        && let Some(fill) = s.near("color").filter(|v| !v.is_null())
    {
        return Ok(if dark(color(fill, "color")?) {
            WHITE
        } else {
            BLACK
        });
    }
    let brightness = match nearest(s, &r["brightness"]) {
        Some(b) => b,
        None => role("brightness", "whether the theme is light or dark")?,
    };
    Ok(if last(brightness) == "dark" {
        WHITE
    } else if theme == "normal" {
        [0, 0, 0, 221]
    } else {
        BLACK
    })
}

pub(super) fn text_color(s: &Scope, c: &mut Change) -> Result<()> {
    let r = &s.rule;
    let theme = r["themes"]
        .as_array()
        .and_then(|ts| ts.iter().find_map(|key| nearest(s, key)))
        .map_or("normal", last);
    let room = r["rooms"]
        .get(theme)
        .ok_or_else(|| format!("{theme} is not a text theme of a button"))?;
    let path = |k: &str| text(&r["gives"][k]);
    if s.near("textColor").is_none() {
        c.gives
            .push(s.like(path("color"), json!(ink(s, theme)?), V::Null))
    }
    if s.near("padding").is_none() {
        let pad = dp(number(&room["padding"], "padding")?);
        c.gives
            .push(s.like(path("padding"), json!({"left":pad,"right":pad}), V::Null));
    }
    if s.near("shape").is_none() {
        let mut shape = radii(|_| number(&room["radius"], "radius"))?;
        shape["type"] = json!({"value":"RoundedRectangleBorder"});
        c.gives.push(s.like(path("shape"), shape, V::Null));
    }
    Ok(())
}

pub(super) fn room(s: &Scope, c: &mut Change) -> Result<()> {
    let unit = if let Some(pad) = s.near("buttonPadding") {
        let p = fields(pad);
        let side = |a: &str, b: &str| {
            p.get(a)
                .or_else(|| p.get(b))
                .map_or(Ok(0.), |v| number(v, "buttonPadding"))
        };
        (side("left", "start")? + side("right", "end")?) / 4.
    } else {
        4.
    };
    let r = &s.rule;
    let padded = last(s.value()) == "padded";
    let mut pad = json!({"left":dp(unit),"right":dp(unit)});
    if padded {
        pad["top"] = dp(unit * 2.);
        pad["bottom"] = dp(unit * 2.);
    }
    c.gives
        .push(s.like(text(&r["gives"]["padding"]), pad, V::Null));
    if !padded {
        c.gives.push(s.like(
            text(&r["gives"]["limits"]),
            json!({"minHeight":dp(number(&r["least"],"least")?)}),
            V::Null,
        ));
        c.gives.push(s.model(
            "alignItems",
            json!({"kind":"keyword","value":"center"}),
            &V::Null,
        ));
    }
    Ok(())
}

pub(super) fn menu(s: &Scope, c: &mut Change) -> Result<()> {
    if s.value() == true {
        let mut room = s.rule["room"].clone();
        for (side, n) in room.as_object_mut().ok_or("Missing menu room")? {
            *n = dp(number(n, side)?);
        }
        c.gives.push(s.give(room, json!({"on":s.rule["on"]})));
    }
    Ok(())
}

pub(super) fn shadow(s: &Scope, c: &mut Change) -> Result<()> {
    let key = s
        .value()
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| s.value().to_string());
    let rows = s.rule["shadows"][&key]
        .as_array()
        .ok_or_else(|| format!("kElevationToShadow has no shadows for the height {key}"))?;
    let shadows = rows
        .iter()
        .map(|a| {
            format!(
                "0px {}px {}px {}px #000000{}",
                a[0],
                a[1],
                a[2],
                text(&a[3])
            )
        })
        .collect::<Vec<_>>();
    let value = if shadows.is_empty() {
        "none".into()
    } else {
        shadows.join(", ")
    };
    c.gives.push(s.model(
        "boxShadow",
        json!({"kind":"keyword","value":value}),
        &s.rule["on"],
    ));
    Ok(())
}

pub(super) fn chip(s: &Scope, c: &mut Change) -> Result<()> {
    if s.near("checkmarkColor").is_none() {
        let picture = s.near("avatar").is_some();
        let mut rgba = if (last(s.value()) == "dark") == picture {
            BLACK
        } else {
            WHITE
        };
        if !picture {
            rgba[3] = 222;
        }
        c.gives.push(s.give(json!(rgba), json!({"on":"checkmark"})));
    }
    Ok(())
}

pub(super) fn line(s: &Scope, c: &mut Change) -> Result<()> {
    if s.value() == true
        && let Some(own) = s.near("indicatorColor")
    {
        let key = &s.rule["back"];
        let back = color(
            s.around(key, "the color of the Material under the tabs")?,
            text(key),
        )?;
        if color(own, "indicatorColor")? == back {
            c.take.extend(s.named("indicatorColor"));
            c.gives
                .push(s.give(json!(WHITE), json!({"on":"indicator"})));
        }
    }
    Ok(())
}

pub(super) fn surface(s: &Scope, c: &mut Change) -> Result<()> {
    let r = &s.rule;
    if s.value() != true || s.around(&r["newer"], "whether the app uses Material 3")? != false {
        return Ok(());
    }
    let height = s
        .near("elevation")
        .filter(|v| !v.is_null())
        .map_or(Ok(0.), |v| number(v, "elevation"))?;
    let role =
        |name: &str, what: &str| s.around(&json!(format!("{}.{name}", text(&r["colors"]))), what);
    if height <= 0. || last(role("brightness", "whether the theme is light or dark")?) != "dark" {
        return Ok(());
    }
    let surface = color(
        role("surface", "the surface color of the theme")?,
        "surface",
    )?;
    let mut own = s
        .near("color")
        .filter(|v| !v.is_null())
        .map_or(Ok(surface), |v| color(v, "color"))?;
    if own[..3] != surface[..3] {
        return Ok(());
    }
    let over = color(
        role("onSurface", "the color of text on the surface")?,
        "onSurface",
    )?;
    let share = (4.5 * (height + 1.).ln() + 2.) / 100.;
    for i in 0..3 {
        let a = f64::from(own[i]);
        own[i] = (a + (f64::from(over[i]) - a) * share).round() as u8;
    }
    c.take.extend(s.named("color"));
    c.gives.push(s.give(json!(own), V::Null));
    Ok(())
}

pub(super) fn bar(s: &Scope, c: &mut Change) -> Result<()> {
    if s.value() != true {
        return Ok(());
    }
    let mut height = None;
    for (i, f) in s.facts.iter().enumerate() {
        if f["path"] == s.rule["elevation"] && text(&f["state"]).is_empty() {
            height = f.get("value");
            c.drop_at(s, i);
        }
    }
    let h = s
        .near("scrolledUnderElevation")
        .filter(|v| !v.is_null())
        .or(height.filter(|v| !v.is_null()))
        .map_or(Ok(3.), |v| number(v, "elevation"))?;
    let gives = &s.rule["gives"];
    c.gives
        .push(s.like(text(&gives["elevation"]), json!(h), json!({"unit":"dp"})));
    if s.near("backgroundColor").is_none() {
        let color = s.around(&s.rule["color"], "the color of a bar over content")?;
        c.gives
            .push(s.like(text(&gives["color"]), color.clone(), V::Null));
    }
    Ok(())
}

pub(super) fn free(s: &Scope, c: &mut Change) -> Result<()> {
    if s.value() == false {
        for key in ["width", "height"] {
            c.gives.push(s.model(
                key,
                json!({"kind":"keyword","value":"max-content"}),
                &json!("child"),
            ));
        }
    }
    Ok(())
}
