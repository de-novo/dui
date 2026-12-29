use super::*;
use crate::gtk::paint::{Paint, ROUNDING, composite, faded, shows};
use dui_native_map::foundation::number::js_text;
const SCHEMES: [&str; 2] = ["light", "dark"];
fn channels(hex: Js) -> Paint {
    let len = required(hex, Js::literal("length")).n();
    [1, 3, 5, 7].map(|start| {
        if f64::from(start) < len {
            parse_channel(hex, start) / 255.
        } else {
            1.
        }
    })
}
fn resolve(facts: Js, color: &str, scheme: &str) -> Result<Paint, String> {
    // Look up the topmost token first. Composite from the bottom to retain the
    // exact order of floating-point operations for translucent layers.
    let mut layers = Vec::new();
    for layer in color.split(" over ") {
        let mut parts = layer.split('/');
        let base = parts.next().unwrap_or_default();
        let hex = if let Some(token) = base.strip_prefix('$') {
            let value = facts.field("colors").at(Js::str(token));
            if !value.yes() {
                return Err(format!("no color {base}"));
            }
            value.at(Js::str(scheme))
        } else {
            Js::str(base)
        };
        let mut paint = channels(hex);
        if let Some(opacity) = parts.next() {
            paint[3] *= Js::str(opacity).n()
        }
        layers.push(paint);
    }
    Ok(layers
        .into_iter()
        .rev()
        .reduce(|under, top| composite(top, under))
        .expect("split yields at least one layer"))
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
        if !shows(resolve(facts, &shown, scheme)?, channels(seen)) {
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
        .filter(|(_, node)| unsafe { equal(node.field("name"), name) })
        .map(|(i, _)| Js::num(i as f64));
    let i = at.n() as isize;
    Ok(if i < 0 {
        indices.nth_back(i.unsigned_abs() - 1)
    } else {
        indices.nth(i as usize)
    }
    .unwrap_or(Js::UNDEFINED))
}
operation!(gtk_node, |facts, id, name, at| node(facts, id, name, at));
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
operation!(gtk_probe, |facts, id, key, scene| probe(
    facts,
    &id.text(),
    &key.text(),
    &scene.text()
));
operation!(gtk_paint, |facts, id, key, color, options| paint(
    facts,
    &id.text(),
    &key.text(),
    color,
    options
));
operation!(gtk_shows, |facts, color, seen, scheme| resolve(
    facts,
    &color.text(),
    &scheme.text()
)
.map(|p| if shows(p, channels(seen)) {
    Js(2)
} else {
    Js(3)
}));
operation!(gtk_dims, |facts, id, color, opacity| dims(
    facts, id, color, opacity
));
pub(super) fn dims(facts: Js, id: Js, color: Js, opacity: Js) -> Reply {
    let id = id.text();
    for scheme in SCHEMES {
        let seen = probe(facts, &id, "strength", scheme)?;
        let below = channels(probe(facts, &id, "fill", scheme)?)[3];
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
operation!(gtk_share, |facts, id, key, token| share(
    facts, id, key, token
));
pub(super) fn share(facts: Js, id: Js, key: Js, token: Js) -> Reply {
    let (id, key, token) = (id.text(), key.text(), format!("${}", token.text()));
    let seen = channels(probe(facts, &id, &key, "dark")?)[3];
    let full = resolve(facts, &token, "dark")?[3];
    let color = Js::str(&format!("{token}/{}", js_text(round(seen / full))));
    paint(facts, &id, &key, color, Js::UNDEFINED)
}
operation!(gtk_ink, |facts, id, node, color, at, inactive| ink(
    facts, id, node, color, at, inactive
));
pub(super) fn ink(facts: Js, id: Js, node: Js, color: Js, at: Js, inactive: Js) -> Reply {
    let index = node_index(facts, id, node, at)?;
    if index == Js::UNDEFINED {
        required(index, Js::num(1.));
    }
    let scenes = case(facts, id)?.field("scenes");
    for scheme in SCHEMES {
        let scene = if inactive.yes() {
            Js::str(&format!("{scheme}-inactive"))
        } else {
            Js::literal(scheme)
        };
        let colors = destructured_colors(
            scenes.at(scene),
            "this.case(...).scenes[(intermediate value)(intermediate value)(intermediate value)]",
        );
        let colors = if colors == Js::NULL || colors == Js::UNDEFINED {
            scenes.field("light").field("colors")
        } else {
            colors
        };
        let seen = required(colors, index);
        if !shows(resolve(facts, &color.text(), scheme)?, channels(seen)) {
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
operation!(gtk_radius, |facts, id, key, scale| radius(
    facts, id, key, scale
));
pub(super) fn radius(facts: Js, id: Js, key: Js, scale: Js) -> Reply {
    let value = probe(facts, &id.text(), &key.text(), "light")?.n();
    Ok(Js::num(crate::nearest(value * scale.n()) / scale.n()))
}
operation!(gtk_shown, |facts, id, places, options| shown(
    facts, id, places, options
));
fn shown(facts: Js, id: Js, places: Js, options: Js) -> Reply {
    for key in places.keys() {
        paint(facts, &id.text(), &key.text(), places.at(key), options)?;
    }
    Ok(Js::UNDEFINED)
}
operation!(gtk_box, |facts, id, spec, options| check_box(
    facts, id, spec, options
));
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
operation!(gtk_font, |facts, id, at| font(facts, id, at));
pub(super) fn font(facts: Js, id: Js, at: Js) -> Reply {
    let labels = case(facts, id)?.field("parts").field("labels");
    let font = required(required(labels, at), Js::literal("font"));
    let style = Js::object();
    style.write("fontSize", required(font, Js::literal("size")));
    style.write("fontWeight", font.field("weight"));
    Ok(style)
}

operation!(gtk_resolve, |facts, color, scheme| resolve(
    facts,
    &color.text(),
    &scheme.text()
)
.map(|paint| {
    let result = Js::array();
    for (i, channel) in paint.into_iter().enumerate() {
        result.set(Js::num(i as f64), Js::num(channel));
    }
    result
}));
operation!(gtk_faded, |facts, color, opacity, scheme| resolve(
    facts,
    &color.text(),
    &scheme.text()
)
.map(|paint| Js::str(&faded(paint, opacity.n()))));
