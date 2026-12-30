//! Resolve theme attributes and paints sampled from the two measured schemes.
use super::*;
pub(super) fn schemes(mut read: impl FnMut(Js) -> Outcome) -> Outcome {
    Ok(object([
        ("light", read(text("light"))?),
        ("dark", read(text("dark"))?),
        ("source", text("measured")),
    ]))
}
fn hex(value: f64) -> Outcome {
    let digits = if value.is_nan() {
        "NaN".to_owned()
    } else {
        let whole = facts::whole(value) as i64;
        let sign = if whole < 0 { "-" } else { "" };
        format!("{sign}{:x}", whole.unsigned_abs())
    };
    Ok(text(&format!("{digits:0>2}")))
}
fn share(color: Js, opacity: f64) -> Outcome {
    let prefix = slice(color, 0., 7.);
    Ok(add(prefix, hex(opacity * 255.)?))
}
fn read(paint: Js) -> Result<(f64, f64), Js> {
    let channel = |s| -> Result<f64, Js> { Ok(hexadecimal(&string_value(s))) };
    let light = channel(slice(paint, 1., 3.))?;
    let tail = slice(paint, 7., f64::INFINITY);
    Ok((
        light,
        if truth(tail) {
            channel(tail)? / 255.
        } else {
            1.
        },
    ))
}
// Recover the upper gray layer from the measured composite and its ground.
fn above(seen: Js, ground: Js) -> Outcome {
    let (light, alpha) = read(seen)?;
    let (below, under) = read(ground)?;
    let opacity = (alpha - under) / (1. - under);
    let gray = hex((light * alpha - below * under * (1. - opacity)) / opacity)?;
    share(text(&format!("#{}", string_value(gray).repeat(3))), opacity)
}
pub(super) fn colors(measurements: Js) -> Outcome {
    let theme = measurements.field("theme");
    let cases = measurements.field("cases");
    let attr = |scheme, name| strict_get(strict_get(theme, scheme), text(name));
    let scene = |scheme, id| strict_get(strict_get(cases.field(id), text("scenes")), scheme);
    let paint =
        |scheme, id, name| strict_get(strict_get(scene(scheme, id), text("measured")), text(name));
    let tokens = fresh();
    for (token, key) in [
        ("textPrimary", "textColorPrimary"),
        ("textSecondary", "textColorSecondary"),
        ("textTertiary", "textColorTertiary"),
        ("hint", "textColorHint"),
        ("label", "textColorPrimaryDisableOnly"),
        ("disabled", "textColorPrimaryDisableOnlyDisabled"),
        ("accent", "colorAccent"),
        ("control", "colorControlNormal"),
        ("button", "colorButtonNormal"),
        ("buttonDisabled", "colorButtonNormalDisabled"),
        ("inverse", "textColorPrimaryInverse"),
        ("background", "colorBackground"),
        ("floating", "colorBackgroundFloating"),
        ("primary", "colorPrimary"),
        ("thumb", "colorSwitchThumbNormal"),
        ("thumbDisabled", "colorSwitchThumbNormalDisabled"),
        ("error", "colorError"),
        ("foreground", "colorForeground"),
        ("progressBase", "colorProgressBackgroundNormal"),
    ] {
        let color = schemes(|scheme| Ok(attr(scheme, key)))?;
        if token == "accent" {
            put(color, "author", text("accentColor"))
        }
        put(tokens, token, color)
    }
    for (token, key) in [
        ("controlDisabled", "colorControlNormal"),
        ("controlFaintest", "colorControlNormal"),
        ("accentFaint", "colorAccent"),
        ("inverseFaint", "textColorPrimary"),
        ("controlTrack", "colorProgressBackgroundNormal"),
    ] {
        put(
            tokens,
            token,
            schemes(|scheme| {
                let color = attr(scheme, key);
                let a = as_number(attr(scheme, "disabledAlpha"));
                share(color, if token == "controlFaintest" { a * a } else { a })
            })?,
        )
    }
    for (token, id, key) in [
        ("switchTrack", "switch-bare", "track"),
        ("divider", "divider", "fill"),
        ("highlight", "button.borderless-focused", "fill"),
        ("hovered", "button.borderless-hovered", "fill"),
        ("pressed", "button.borderless-pressed", "fill"),
        ("header", "date-picker", "header"),
        ("dial", "time-picker", "dial"),
        ("tooltip", "tooltip", "fill"),
        ("scrollThumb", "scrollbar", "thumb"),
        ("badgeEdge", "avatar-empty", "edge"),
        ("badgeCorner", "avatar-empty", "inner"),
        ("mediaPanel", "media-controls", "panel"),
    ] {
        put(tokens, token, schemes(|scheme| Ok(paint(scheme, id, key)))?)
    }
    put(
        tokens,
        "mediaEdge",
        schemes(|scheme| {
            above(
                paint(scheme, "media-controls", "edge"),
                paint(scheme, "media-controls", "panel"),
            )
        })?,
    );
    for (token, id, i) in [
        ("mediaText", "media-controls", 0),
        ("onHeader", "date-picker", 1),
        ("onHeaderFaint", "date-picker", 0),
        ("choice", "list-row.choice", 0),
        ("onTooltip", "tooltip", 0),
    ] {
        put(
            tokens,
            token,
            schemes(|scheme| Ok(at(strict_get(scene(scheme, id), text("colors")), i)))?,
        )
    }
    Ok(tokens)
}
