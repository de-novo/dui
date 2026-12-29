//! Layer order and token insertion are observable in the generated table.
use super::*;
use crate::paint::{disc, hex_byte, shadow};
const SCHEMES: [&str; 2] = ["light", "dark"];
operation!(appkit_hex_byte, |alpha| Ok(Js::str(&hex_byte(alpha.n()))));
operation!(appkit_hairline, |color| Ok(Js::str(&format!(
    "inset 0px 0px 0px 0.5px {}",
    color.text()
))));
operation!(appkit_rings, |a, b| Ok(Js::str(&format!(
    "inset 0px 0px 0px 0.5px {}, inset 0px 0px 0px 1px {}",
    a.text(),
    b.text()
))));
operation!(appkit_disc, |side| {
    let shape = Js::object();
    shape.write(
        "viewBox",
        Js::str(&format!("0 0 {} {}", side.text(), side.text())),
    );
    shape.write("d", Js::str(&disc(side.n())));
    shape.write("source", Js::literal("drawn"));
    Ok(shape)
});
fn color(f: Js, token: Js, id: Js, key: Js) -> Reply {
    apple::color(
        f,
        token,
        id,
        key,
        Js::UNDEFINED,
        Js::UNDEFINED,
        Js::UNDEFINED,
    )
}
fn lights(f: Js, spec: Js) -> Reply {
    let out = Js::array();
    let side = spec.field("side");
    let token = spec.field("token").text();
    let from = spec.field("from");
    for name in ["close", "minimize", "zoom"] {
        let item = Js::object();
        item.write("name", Js::literal(name));
        item.write("source", Js::literal("measured"));
        let style = Js::object();
        style.write("square", side);
        style.write("borderRadius", Js::num(side.n() / 2.));
        style.write(
            "background",
            color(
                f,
                Js::str(&format!("{name}{token}Rim")),
                from,
                Js::str(&format!("{name}Rim")),
            )?,
        );
        style.write(
            "color",
            color(
                f,
                Js::str(&format!("{name}{token}")),
                from,
                Js::literal(name),
            )?,
        );
        item.write("style", style);
        item.write("glyph", spec.field("glyph"));
        out.set(out.field("length"), item);
    }
    Ok(out)
}
operation!(appkit_lights, |f, spec| lights(f, spec));

fn shadows(f: Js, id: Js) -> Reply {
    let scenes = case(f, id)?.field("scenes");
    Ok(array_of(SCHEMES.map(
        |scheme| match scenes.field(scheme).field("shadows") {
            Js::UNDEFINED | Js::NULL => Js::array(),
            v => v,
        },
    )))
}
operation!(appkit_shadows, |f, id| shadows(f, id));
fn layers(f: Js, token: Js, id: Js, seen: Js) -> Reply {
    let seen = if unsafe { equal(seen, Js::UNDEFINED) } {
        shadows(f, id)?
    } else {
        seen
    };
    let [light, dark] = [0., 1.].map(|i| seen.at(Js::num(i)));
    let shown = if light.field("length").yes() {
        light
    } else {
        dark
    };
    let count = shown.items().len();
    if !(1..=2).contains(&count) {
        return Err(format!("{} casts {count} shadows", id.text()));
    }
    let mut parts = Vec::new();
    for (i, layer) in shown.items().enumerate() {
        let key = format!("{}{}", token.text(), ["Far", "Near"][i]);
        let entry = pair([light, dark].map(|array| {
            let one = array.at(Js::num(i as f64));
            if one.yes() {
                Js::str(&format!(
                    "{}{}",
                    one.field("color").text(),
                    hex_byte(one.field("alpha").n())
                ))
            } else {
                Js::literal("#00000000")
            }
        }));
        entry.write("source", Js::literal("measured"));
        apple::add(f, Js::str(&key), entry)?;
        parts.push(format!(
            "{}px {}px {}px ${key}",
            layer.field("x").text(),
            layer.field("y").text(),
            js_text(2. * layer.field("blur").n())
        ));
    }
    Ok(Js::str(&parts.join(", ")))
}
operation!(appkit_layers, |f, token, id, seen| layers(
    f, token, id, seen
));
fn cast(f: Js, id: Js, rect: Js, prefix: Js) -> Reply {
    let case = case(f, id)?;
    let (top, bottom) = if unsafe { equal(rect, Js::UNDEFINED) } {
        (
            0.,
            case.field("geometry").field("frame").field("height").n(),
        )
    } else {
        (rect.field("top").n(), rect.field("bottom").n())
    };
    let prefix = if unsafe { equal(prefix, Js::UNDEFINED) } {
        "shadow".to_owned()
    } else {
        prefix.text()
    };
    let points = case.field("points");
    let measured = case.field("scenes").field("light").field("measured");
    let profile = points
        .keys()
        .filter(|k| k.text().starts_with(&prefix))
        .map(|k| {
            (
                points.at(k).field("y").n(),
                1. - parse_channel(measured.at(k), 1) / 255.,
            )
        })
        .collect::<Vec<_>>();
    Ok(Js::str(&match shadow(&profile, top, bottom) {
        Some([down, blur, alpha]) => {
            format!("0px {down}px {blur}px 0px #000000{}", hex_byte(alpha))
        }
        None => "0px undefinedpx undefinedpx 0px #000000NaN".to_owned(),
    }))
}
operation!(appkit_cast, |f, id, rect, prefix| cast(f, id, rect, prefix));

fn glass(f: Js, token: Js, id: Js, fill: Js, edge: Js) -> Reply {
    let read = |key: Js, suffix: &str| -> Reply {
        let colors = Js::object();
        for scheme in SCHEMES {
            let seen = apple::probe(f, id, key, Js::str(&format!("{scheme}{suffix}")))?;
            colors.write(
                scheme,
                match seen.field("color") {
                    Js::UNDEFINED | Js::NULL => seen,
                    c => c,
                },
            );
        }
        Ok(colors)
    };
    let name = format!("{}Light", token.text());
    let seen = read(edge, "-inactive")?;
    let under = read(fill, "-inactive")?;
    if SCHEMES.into_iter().any(|s| {
        rgb(seen.field(s))
            .into_iter()
            .zip(rgb(under.field(s)))
            .any(|(a, b)| (a - b).abs() > 2.)
    }) {
        let inactive = Js::str(&format!("{name}Inactive"));
        add_light(f, inactive, seen, under)?;
        f.field("inactive").set(Js::str(&name), inactive);
    }
    add_light(f, Js::str(&name), read(edge, "")?, read(fill, "")?)
}
operation!(appkit_glass, |f, token, id, fill, edge| glass(
    f, token, id, fill, edge
));
fn word(f: Js, token: Js, id: Js, suffix: Js) -> Reply {
    let suffix = if unsafe { equal(suffix, Js::UNDEFINED) } {
        String::new()
    } else {
        suffix.text()
    };
    let word = Js::literal("wordColor");
    'candidate: for key in [
        "controlText",
        "disabledControlText",
        "secondaryLabel",
        "tertiaryLabel",
    ] {
        let colors = f.field("colors").at(Js::str(&format!("{key}Color")));
        for scheme in SCHEMES {
            let scene = Js::str(&format!("{scheme}{suffix}"));
            let ink = channels(&required_field(colors, scheme).text());
            let fill = apple::probe(f, id, Js::literal("fill"), scene)?;
            let shown = apple::probe(f, id, word, scene)?;
            if over(ink, channels(&fill.text()))[..3]
                .iter()
                .zip(rgb(shown))
                .any(|(&a, b)| (f64::from(a) - b).abs() > 2.)
            {
                continue 'candidate;
            }
        }
        return Ok(Js::str(&format!("${key}")));
    }
    color(f, token, id, word)
}
operation!(appkit_word, |f, token, id, suffix| word(
    f, token, id, suffix
));
fn through(f: Js, token: Js, window: Js, proofs: Js) -> Reply {
    let own = f.field("tokens").at(token);
    for (scheme, gray) in [("light", "#000000"), ("dark", "#ffffff")] {
        let red = |c: Js| f64::from(channels(&c.text())[0]);
        let base = red(window.field(scheme));
        let share = (red(own.field(scheme)) - base) / (red(Js::literal(gray)) - base);
        let color = format!("{gray}{}", hex_byte(share));
        let mut observations = vec![(own.field(scheme), window.field(scheme))];
        for proof in proofs.items() {
            let [id, key, under, suffix] = [0., 1., 2., 3.].map(|i| proof.at(Js::num(i)));
            let scene = if unsafe { equal(suffix, Js::UNDEFINED) } {
                Js::literal(scheme)
            } else {
                Js::str(&format!("{scheme}{}", suffix.text()))
            };
            observations.push((
                apple::probe(f, id, key, scene)?,
                apple::probe(f, id, under, scene)?,
            ));
        }
        for (seen, under) in observations {
            if !near(
                over(channels(&color), channels(&under.text())),
                channels(&seen.text()),
            ) {
                return Err(format!(
                    "{} is not {color} over {}, which shows {}",
                    token.text(),
                    under.text(),
                    seen.text()
                ));
            }
        }
        own.write(scheme, Js::str(&color));
    }
    Ok(Js::UNDEFINED)
}
operation!(appkit_through, |f, token, window, proofs| through(
    f, token, window, proofs
));

#[path = "button_host.rs"]
mod button;
