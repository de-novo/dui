//! Split panes and adaptive tabs share the measured sidebar glass. Keep
//! the actual shadow profile separate from the rim's active and inactive ink.
use super::*;
use values::{
    marks::{ink, sample},
    overlay,
};
mod sidebar;
mod splits;
const SIDE: &str = "split-view-sidebar";
const PAGE: &str = "page-sidebar";

pub(super) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "split-view" => splits::view(f),
        "tab-sidebar" => sidebar::view(f),
        "tab-sidebar-item" => sidebar::item(f),
        "sidebar-shadow" => shadow(f),
        "font-sheet" => font_sheet(f),
        "beside-sidebar" => {
            let glass = sheet(f, shadow(f)?)?;
            Ok(number(glass.inset + width(f)?))
        }
        "page-corner" => corner(f, "page", "box", 2., "light"),
        "find-corner" => corner(f, "find-bar", "track", 4., "light"),
        "replace-corner" => corner(f, "find-bar-replace", "replaceTrack", 4., "light"),
        _ => Err(format!("unknown sidebar measurement {kind}")),
    }
}
fn width(f: &impl Measurements) -> Read<f64> {
    Ok(value(&sample(f, PAGE, "glass")?, "width")? + 2.)
}
fn corner(f: &impl Measurements, id: &str, key: &str, count: f64, scheme: &str) -> Read<F> {
    let case = f.case(id, &[&format!("scenes/{scheme}/measured/{key}")])?;
    let m = case
        .at("scenes")
        .at(scheme)
        .at("measured")
        .field(key)
        .ok_or_else(|| format!("{id} has no {key} in {scheme}"))?;
    let missing = metric(m, "width")? * metric(m, "height")? - metric(m, "area")?;
    Ok(number(round(
        (missing / (count * (1. - std::f64::consts::FRAC_PI_4))).sqrt(),
    )))
}

fn cast(f: &impl Measurements, id: &str, prefix: &str, top: f64, bottom: f64) -> Read<F> {
    let case = f.case(id, &["points", "scenes/light/measured"])?;
    let mut profile = Vec::new();
    for (key, point) in case.at("points").pairs() {
        if key.starts_with(prefix) {
            let hex = probe(&case, id, key)?
                .text()
                .ok_or_else(|| format!("missing {key} color in {id}"))?;
            profile.push((value(point, "y")?, 1. - f64::from(channels(hex)[0]) / 255.));
        }
    }
    Ok(match crate::paint::shadow(&profile, top, bottom) {
        Some([down, blur, alpha]) => text(&format!(
            "0px {down}px {blur}px 0px #000000{}",
            crate::paint::hex_byte(alpha)
        )),
        None => text("0px undefinedpx undefinedpx 0px #000000NaN"),
    })
}
fn shadow(f: &impl Measurements) -> Read<F> {
    let glass = sample(f, SIDE, "glass")?;
    let top = value(&glass, "y")?;
    cast(
        f,
        SIDE,
        "shadow",
        top - 1.,
        top + value(&glass, "height")? + 1.,
    )
}

fn lighting(f: &impl Measurements, token: &str, id: &str, fill: &str, edge: &str) -> Read<F> {
    let name = format!("{token}Light");
    for suffix in ["-inactive", ""] {
        let mut changed = false;
        let mut entry = F::object([]);
        for scheme in ["light", "dark"] {
            let scene = format!("{scheme}{suffix}");
            let path = format!("scenes/{scene}/measured");
            let case = f.case(id, &[&format!("{path}/{edge}"), &format!("{path}/{fill}")])?;
            let read = |key: &str| -> Read<[f64; 3]> {
                let probe = case.at("scenes").at(&scene).at("measured").at(key);
                let hex = probe
                    .at("color")
                    .text()
                    .or_else(|| probe.text())
                    .ok_or_else(|| format!("{id} has no {key} in {scene}"))?;
                let [r, g, b, _] = channels(hex);
                Ok([r, g, b].map(f64::from))
            };
            let (seen, under) = (read(edge)?, read(fill)?);
            changed |= seen.into_iter().zip(under).any(|(a, b)| (a - b).abs() > 2.);
            entry.put(scheme, F::Text(crate::marks::brightest(seen, under)));
        }
        entry.put("source", text("measured"));
        if suffix.is_empty() {
            f.add(&name, entry)?;
        } else if changed {
            let twin = format!("{name}Inactive");
            f.add(&twin, entry)?;
            f.inactive_token(&name, &twin);
        }
    }
    Ok(panels::pad::lighting(&name))
}
struct Sheet {
    inset: f64,
    style: F,
    when: F,
}
fn sheet(f: &impl Measurements, shadow: F) -> Read<Sheet> {
    let inset = value(&sample(f, SIDE, "glass")?, "x")? - 1.;
    let base = F::object([
        ("background", ink(f, "sidebarGlassFill", SIDE, "glass")?),
        ("borderRadius", corner(f, SIDE, "box", 2., "dark-inactive")?),
        ("boxShadow", shadow),
    ]);
    let style = overlay(base, &lighting(f, "sidebarGlass", SIDE, "glass", "rim")?);
    let when = list([condition(
        &["inactive"],
        F::object([("boxShadow", text("none"))]),
    )]);
    Ok(Sheet { inset, style, when })
}
fn font_sheet(f: &impl Measurements) -> Read<F> {
    let id = "font-picker";
    let height = value(frame(&f.case(id, &["geometry/frame"])?), "height")?;
    let glass = sheet(f, cast(f, id, "sheet", 38., height - 8.)?)?;
    Ok(F::object([
        ("inset", number(glass.inset)),
        ("style", glass.style),
        ("when", glass.when),
    ]))
}
