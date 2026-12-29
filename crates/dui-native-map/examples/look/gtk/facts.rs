use super::*;
use crate::gtk::paint::{self, Paint, ROUNDING, shows};
use dui_native_map::foundation::number::js_text;
const SCHEMES: [&str; 2] = ["light", "dark"];
fn channels(hex: Js) -> Result<Paint, String> {
    required(hex, Js::literal("length"))?;
    Ok(if hex.is_text() {
        paint::channels(&hex.text())
    } else {
        [1.; 4]
    })
}
fn resolve(facts: Js, color: &str, scheme: &str) -> Result<Paint, String> {
    paint::resolve(color, |base| {
        let Some(token) = base.strip_prefix('$') else {
            return Ok(paint::channels(base));
        };
        let value = facts.field("colors").field(token);
        if !value.yes() {
            return Err(format!("no color {base}"));
        }
        channels(value.field(scheme))
    })
}
fn faded(mut paint: Paint, opacity: f64) -> String {
    paint[3] *= opacity;
    let bytes = paint.map(|v| format!("{:02x}", crate::nearest(v * 255.) as u8));
    format!("#{}", bytes.concat())
}
#[test]
fn layer_opacity_follows_composition() {
    let both = paint::composite([1., 0., 0., 0.5], [0., 0., 1., 0.5]);
    assert_eq!(faded(both, 0.5), "#aa005560");
}
pub(super) fn paint(facts: Js, id: &str, key: &str, color: Js, options: Js) -> Reply {
    let opacity = options.field("opacity");
    let ground = options.field("ground");
    let inactive = options.field("inactive").yes();
    for scheme in SCHEMES {
        let scene = if inactive {
            format!("{scheme}-inactive")
        } else {
            scheme.to_owned()
        };
        let seen = probe(facts, id, key, &scene)?;
        let mut shown = color.text();
        if opacity != Js::UNDEFINED && opacity.n() != 1. {
            shown = faded(resolve(facts, &shown, scheme)?, opacity.n());
        }
        if ground.yes() {
            shown += &format!(" over {}", ground.text())
        }
        if !shows(resolve(facts, &shown, scheme)?, channels(seen)?) {
            return Err(format!(
                "{id} shows {} at {key} in {scheme}, not {}",
                seen.text(),
                color.text()
            ));
        }
    }
    Ok(color)
}
fn node_index(facts: Js, id: Js, name: Js, at: Js) -> Reply {
    let nodes = case(facts, id)?.field("parts").field("nodes");
    let mut indices = nodes
        .items()
        .enumerate()
        .filter(|(_, node)| node.field("name").same(name))
        .map(|(i, _)| Js::num(i as f64));
    let i = at.n() as isize;
    Ok(if i < 0 {
        indices.nth_back(i.unsigned_abs() - 1)
    } else {
        indices.nth(i as usize)
    }
    .unwrap_or(Js::UNDEFINED))
}
pub(super) fn node(facts: Js, id: Js, name: Js, at: Js) -> Reply {
    let index = node_index(facts, id, name, at)?;
    let frame = case(facts, id)?
        .field("parts")
        .field("nodes")
        .at(index)
        .field("frame");
    if !frame.yes() {
        return Err(format!("{} has no node {}", id.text(), name.text()));
    }
    Ok(frame)
}
pub(super) fn dims(facts: Js, id: Js, color: Js, opacity: Js) -> Reply {
    let id = id.text();
    for scheme in SCHEMES {
        let seen = probe(facts, &id, "strength", scheme)?;
        let below = channels(probe(facts, &id, "fill", scheme)?)?[3];
        let want = resolve(facts, &color.text(), scheme)?[3] * opacity.n();
        let shown = want + below * (1. - want);
        if (seen.n() - shown).abs() * 255. > ROUNDING {
            return Err(format!(
                "{id} shows its ink at {} in {scheme}, not {}",
                seen.text(),
                js_text(round(shown))
            ));
        }
    }
    Ok(opacity)
}
pub(super) fn share(facts: Js, id: Js, key: Js, token: Js) -> Reply {
    let (id, key, token) = (id.text(), key.text(), format!("${}", token.text()));
    let seen = channels(probe(facts, &id, &key, "dark")?)?[3];
    let full = resolve(facts, &token, "dark")?[3];
    let color = Js::str(&format!("{token}/{}", js_text(round(seen / full))));
    paint(facts, &id, &key, color, Js::UNDEFINED)
}
pub(super) fn ink(facts: Js, id: Js, node: Js, color: Js, at: Js, inactive: Js) -> Reply {
    let index = node_index(facts, id, node, at)?;
    if index == Js::UNDEFINED {
        required(index, Js::num(1.))?;
    }
    let scenes = case(facts, id)?.field("scenes");
    for scheme in SCHEMES {
        let scene = if inactive.yes() {
            Js::str(&format!("{scheme}-inactive"))
        } else {
            Js::literal(scheme)
        };
        let colors = required(scenes.at(scene), Js::literal("colors"))?;
        let colors = if colors.absent() {
            scenes.field("light").field("colors")
        } else {
            colors
        };
        let seen = required(colors, index)?;
        if !shows(resolve(facts, &color.text(), scheme)?, channels(seen)?) {
            return Err(format!(
                "{} draws {} in {} in {scheme}, not {}",
                id.text(),
                node.text(),
                seen.text(),
                color.text()
            ));
        }
    }
    Ok(color)
}
pub(super) fn radius(facts: Js, id: Js, key: Js, scale: Js) -> Reply {
    let value = probe(facts, &id.text(), &key.text(), "light")?.n();
    Ok(Js::num(crate::nearest(value * scale.n()) / scale.n()))
}
pub(super) fn check_box(facts: Js, id: Js, spec: Js, options: Js) -> Reply {
    let id = id.text();
    let at = spec.field("at");
    let at = if at == Js::UNDEFINED {
        "column".into()
    } else {
        at.text()
    };
    let check =
        |place: &str, color: Js| paint(facts, &id, &format!("{at}.{place}"), color, options);
    let edge = spec.field("edge");
    if edge.yes() {
        check("edge.0", edge)?;
    }
    let fill = spec.field("fill");
    if fill.yes() {
        check("fill.0", fill)?;
        let name = fill.text();
        let end = format!("{}End", name.get(1..).unwrap_or_default());
        if facts.field("colors").at(Js::str(&end)).yes() {
            check("fill.2", Js::str(&format!("{name}Low")))?;
        } else {
            check("fill.2", fill)?;
            check("fill.3", fill)?;
        }
    }
    let below = spec.field("below");
    if below.yes() {
        check("below", below)?;
    }
    Ok(Js::UNDEFINED)
}
pub(super) fn font(facts: Js, id: Js, at: Js) -> Reply {
    let labels = case(facts, id)?.field("parts").field("labels");
    let font = required(required(labels, at)?, Js::literal("font"))?;
    let style = Js::object();
    style.write("fontSize", required(font, Js::literal("size"))?);
    style.write("fontWeight", font.field("weight"));
    Ok(style)
}
