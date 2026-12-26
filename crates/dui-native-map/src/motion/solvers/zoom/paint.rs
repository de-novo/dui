//! UIKit shade and material above the previous screen, and the ground
//! behind the two contents. Each overlay is cleared at the final offset.
use super::tracks::{part, px, style, track};
use super::*;
use crate::foundation::color::{color, hex};

type Channels = [u8; 4];
fn channels(v: &F, key: &str) -> Read<Channels> {
    let bytes = v
        .text()
        .and_then(|_| color(v))
        .and_then(|s| u32::from_str_radix(&s[1..], 16).ok());
    bytes
        .map(u32::to_be_bytes)
        .ok_or_else(|| gap("A motion value is not known", key))
}
fn paint(bytes: Channels) -> F {
    let mut s = hex(bytes);
    if bytes[3] == 255 {
        s.truncate(7)
    }
    obj([("kind", text("color")), ("value", text(&s))])
}
fn faded(mut bytes: Channels, share: f64) -> F {
    bytes[3] = (f64::from(bytes[3]) * share).round() as u8;
    paint(bytes)
}
fn material(v: &F) -> Read<&F> {
    let effect = v.at("effect");
    let why = "The effect is not known";
    if effect.string("type") != Some("UIBlurEffect") {
        return Err(gap(why, effect.string("type").unwrap_or_default()));
    }
    let name = effect
        .string("style")
        .unwrap_or("undefined")
        .rsplit('.')
        .next()
        .unwrap_or_default();
    let rules = v.at("rule").at("effects");
    if rules.at("unmeasured").items().contains(&text(name)) {
        return Err(gap("dimmingMaterial", name));
    }
    let look = rules
        .at("styles")
        .field(name)
        .ok_or_else(|| gap(why, name))?;
    if !look.has("light") {
        return Ok(look);
    }
    let scheme = v
        .string("colorScheme")
        .ok_or("The effect depends on the environment: colorScheme")?;
    look.field(scheme).ok_or_else(|| gap(why, name))
}
pub(super) fn overlays(v: &F, scene: &Scene, rows: &[&Moment]) -> Read<Vec<F>> {
    let share = |m: &Moment| if scene.enter { m.share } else { 1. - m.share }.clamp(0., 1.);
    let shade = channels(v.at("shade"), "shade")?;
    let tint = track(
        "background",
        rows,
        |m| faded(shade, share(m)),
        Some(paint([0; 4])),
    );
    let mut effects = vec![part("zoom-shade", "before", style(true), vec![tint])];
    if v.has("effect") {
        let look = material(v)?;
        let blur = get(look, "blur")?;
        let saturation = get(look, "saturate")?;
        let color = channels(look.at("color"), "background")?;
        let behind = |amount: f64| {
            let blur = obj([("kind", text("blur")), ("radius", px(blur * amount))]);
            let saturate = obj([
                ("kind", text("saturate")),
                ("amount", number(mix(1., saturation, amount))),
            ]);
            obj([
                ("kind", text("filters")),
                ("operations", F::List(vec![blur, saturate])),
            ])
        };
        let filters = track("backdropBlur", rows, |m| behind(share(m)), Some(behind(0.)));
        let layer = track(
            "background",
            rows,
            |m| faded(color, share(m)),
            Some(faded(color, 0.)),
        );
        effects.push(part(
            "zoom-effect",
            "before",
            style(true),
            vec![filters, layer],
        ))
    }
    Ok(effects)
}
pub(super) fn background(v: &F, scene: &Scene, rows: &[&Moment]) -> Read<F> {
    let clear = text("#00000000");
    let source = channels(
        v.at("source")
            .field("background")
            .filter(|x| **x != F::Null)
            .unwrap_or(&clear),
        "background",
    )?;
    let screen = channels(v.field("background").unwrap_or(&clear), "background")?;
    let (a, b) = if scene.enter {
        (source, screen)
    } else {
        (screen, source)
    };
    Ok(track(
        "background",
        rows,
        |m| {
            paint(std::array::from_fn(|i| {
                mix(f64::from(a[i]), f64::from(b[i]), m.share.min(1.)).round() as u8
            }))
        },
        Some(paint([0; 4])),
    ))
}
