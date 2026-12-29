//! The shadows, the light and the inks of AppKit, from what the pictures show.
use super::*;
use crate::paint::{disc, hex_byte};
use builders::appkit::glass;

pub(super) fn hairline(color: &str) -> String {
    format!("inset 0px 0px 0px 0.5px {color}")
}
/// A button of a window: a disc that leaves half a point of the rim under it.
pub(super) fn light_disc(side: f64) -> F {
    let size = js_text(side);
    obj! { viewBox: format!("0 0 {size} {size}"), d: disc(side), source: "drawn" }
}
/// The close, minimize and zoom buttons of a window, each a disc on its rim.
pub(super) fn window_lights(
    f: &Facts,
    glyph: &str,
    side: f64,
    token: &str,
    from: &str,
) -> Read<Vec<F>> {
    let light = |name: &str| {
        let style = obj! {
            square: side, borderRadius: side / 2.,
            background: f.color(&format!("{name}{token}Rim"), from, &format!("{name}Rim"))?,
            color: f.color(&format!("{name}{token}"), from, name)?,
        };
        Ok(obj! { name: name, source: "measured", style: style, glyph: glyph })
    };
    ["close", "minimize", "zoom"]
        .into_iter()
        .map(light)
        .collect()
}

/// The layers of shadow that AppKit names in each scheme.
pub(super) fn shadows_of(f: &Facts, id: &str) -> Read<[Vec<F>; 2]> {
    let scenes = f.of(id)?.at("scenes");
    Ok(SCHEMES.map(|scheme| scenes.at(scheme).at("shadows").items().to_vec()))
}
/// A shadow of one or two layers, whose colors are tokens. A scheme without a layer hides it.
pub(super) fn layer_shadows(token: &str, f: &Facts, id: &str, seen: &[Vec<F>; 2]) -> Read<String> {
    let shown = if seen[0].is_empty() {
        &seen[1]
    } else {
        &seen[0]
    };
    if !(1..=2).contains(&shown.len()) {
        return Err(format!("{id} casts {} shadows", shown.len()));
    }
    let mut parts = Vec::new();
    for (i, (layer, place)) in shown.iter().zip(["Far", "Near"]).enumerate() {
        let color = |scheme: &Vec<F>| match scheme.get(i) {
            Some(one) => Ok(format!("{}{}", one.s("color")?, hex_byte(one.n("alpha")?))),
            None => Ok::<_, String>("#00000000".to_owned()),
        };
        let key = format!("{token}{place}");
        f.add_pair(&key, &[color(&seen[0])?, color(&seen[1])?], "measured")?;
        let [x, y, blur] = [layer.n("x")?, layer.n("y")?, 2. * layer.n("blur")?].map(js_text);
        parts.push(format!("{x}px {y}px {blur}px ${key}"));
    }
    Ok(parts.join(", "))
}
/// The shadow that a picture shows over and under a box between these heights.
pub(super) fn cast_shadow(f: &Facts, id: &str, top: f64, bottom: f64) -> Read<F> {
    glass::cast(f, id, "shadow", top, bottom)
}
/// The light along the edge of glass.
pub(super) fn glass_edge(f: &Facts, token: &str, id: &str, fill: &str, edge: &str) -> Read<F> {
    glass::lighting(f, token, id, fill, edge)
}

/// The color of the words on a bezel: a system color where it gives what the pictures show.
pub(super) fn word_color(f: &Facts, token: &str, id: &str, suffix: &str) -> Read<String> {
    let word = "wordColor";
    let gives = |key: &str| {
        let inks = facts::colors_of(f.colors.at(&format!("{key}Color")))?;
        for (ink, scheme) in inks.iter().zip(SCHEMES) {
            let scene = format!("{scheme}{suffix}");
            let color = |name: &str| {
                let seen = f.probe_in(id, name, &scene)?;
                let color = seen.text().map(channels);
                color.ok_or_else(|| format!("{id} has no color of {name} in {scene}"))
            };
            let shown = over(channels(ink), color("fill")?);
            let far = |(a, b): (&u8, &u8)| a.abs_diff(*b) > 2;
            if shown[..3].iter().zip(&color(word)?[..3]).any(far) {
                return Ok(false);
            }
        }
        Ok::<_, String>(true)
    };
    for key in [
        "controlText",
        "disabledControlText",
        "secondaryLabel",
        "tertiaryLabel",
    ] {
        if gives(key)? {
            return Ok(format!("${key}"));
        }
    }
    f.color(token, id, word)
}
