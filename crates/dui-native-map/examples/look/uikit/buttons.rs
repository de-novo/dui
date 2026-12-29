//! Buttons: UIButton.Configuration in its styles and sizes. The sizes, insets, font and corner
//! come from the configuration; the fill, the light along the edge of glass and the title's color
//! come from the host's pictures.
use super::*;

/// The medium size first: a narrower condition that follows it wins.
const SIZES: [&str; 4] = ["medium", "mini", "small", "large"];
/// The configuration styles, the plain one first: a button that names no style is plain.
const STYLES: [&str; 8] = [
    "plain",
    "gray",
    "tinted",
    "filled",
    "bordered",
    "bordered-prominent",
    "glass",
    "prominent-glass",
];
const STATES: [&str; 3] = ["", "disabled", "pressed"];
/// How far apart the host reads the light under a touched button.
const GLOW_STEP: f64 = 5.;

fn id(style: &str, size: &str, state: &str) -> String {
    let state = if state.is_empty() {
        String::new()
    } else {
        format!("-{state}")
    };
    format!("button.{style}-{size}{state}")
}
fn conditions(style: &str, state: &str) -> Vec<String> {
    let variant = (style != "plain").then(|| format!("variant:{style}"));
    variant
        .into_iter()
        .chain((!state.is_empty()).then(|| state.to_owned()))
        .collect()
}

/// The box of one size.
pub(super) fn box_of(f: &Facts, size: &str) -> Read<F> {
    let id = &id("filled", size, "");
    let parts = f.parts(id)?;
    let inset = parts.at("contentInsets");
    Ok(obj! {
        minHeight: f.frame(id)?.height,
        paddingTop: inset.n("top")?,
        paddingBottom: inset.n("bottom")?,
        paddingStart: inset.n("leading")?,
        paddingEnd: inset.n("trailing")?,
        fontSize: parts.at("font").n("pointSize")?,
        borderRadius: parts.n("cornerRadius")?,
    })
}
/// A capsule's corner is half its height.
fn capsule(f: &Facts, size: &str) -> Read<Option<f64>> {
    let id = &id("glass", size, "");
    let round = f.parts(id)?.string("cornerStyle") == Some("capsule");
    Ok(if round {
        Some(f.frame(id)?.height / 2.)
    } else {
        None
    })
}

/// Whether the host saw the title in the pictures of an inactive window: a title that
/// differs from its fill by less than the mark limit is not seen.
fn title_inactive(f: &Facts, at: &str) -> Read<bool> {
    let shown = |scene| Ok::<_, String>(*f.seen(at, "title", scene)? != F::Null);
    Ok(shown("light-inactive")? && shown("dark-inactive")?)
}

/// The colors of one style in one state.
fn paint(f: &Facts, style: &str, state: &str) -> Read<F> {
    let at = &id(style, "medium", state);
    let name = format!("{}{}", camel(style), capital(state));
    let fill = pair(f, at, "fill")?;
    // A probe that shows the window in both schemes: nothing is drawn there.
    let background = if fill == *f.window()? {
        None
    } else {
        Some(f.color(&format!("{name}Fill"), at, "fill")?)
    };
    let how = Shade {
        under: Some(&fill),
        steady: !title_inactive(f, at)?,
        ..Shade::COLOR
    };
    let mut out =
        obj! { background: background, color: f.shade(&format!("{name}Title"), at, "title", how)? };
    let edge = pair(f, at, "edge")?;
    if style.ends_with("glass") {
        spread(
            &mut out,
            &glass_edge(f, &format!("{name}Light"), &edge, &fill)?,
        );
    } else if edge != fill {
        let color = f.color(&format!("{name}Edge"), at, "edge")?;
        spread(
            &mut out,
            &obj! { borderWidth: 1, borderStyle: "solid", borderColor: color },
        );
    }
    Ok(out)
}

/// The light a touch leaves under the title of a button that asks for it. It is white in both
/// schemes, so how strong it is at each distance from its middle is read over the dark window.
pub(super) fn glow(f: &Facts) -> Read<F> {
    let window = hex_at(&f.window()?[1], 1);
    let seen = |distance: f64| {
        let name = format!("glow.{}", js_text(distance));
        let color = f.seen("button.touch-pressed", &name, "dark")?;
        color
            .text()
            .map(|color| hex_at(color, 1))
            .ok_or_else(|| format!("button.touch-pressed has no {name} in dark"))
    };
    let mut stops = Vec::new();
    // It ends where the window is seen again.
    let mut radius = 0.;
    loop {
        let light = seen(radius)?;
        let color = format!(
            "#ffffff{}",
            marks::byte(255. * (light - window) / (255. - window))
        );
        stops.push(obj! { color: color, start: obj! { value: radius, unit: "dp" } });
        if light == window {
            break;
        }
        radius += GLOW_STEP;
    }
    let middle = obj! { alignment: 0.5 };
    let length = obj! { value: radius, unit: "dp" };
    let paint = obj! {
        kind: "radialGradient", shape: "circle", extent: "farthestSide", radius: obj! { x: &length, y: &length },
        center: obj! { x: &middle, y: &middle }, stops: stops,
    };
    let half = obj! { percent: 50 };
    let style = obj! {
        position: "absolute", left: &half, top: &half, width: 2. * radius, height: 2. * radius, marginStart: -radius, marginTop: -radius,
        fillLayers: obj! { kind: "fillLayers", layers: [obj! { paint: paint }] },
    };
    Ok(obj! { name: "glow", only: ["has:glow", "pressed"], style: style })
}

/// The second line, under the title.
fn subtitle(f: &Facts) -> Read<F> {
    let labels = f.parts("button.filled.subtitle-medium")?.at("labels");
    let (title, second) = (Label::of(labels.nth(0)?)?, Label::of(labels.nth(1)?)?);
    let above = round(second.frame.y - title.frame.y - title.frame.height);
    Ok(line(
        "subtitle",
        obj! { fontSize: second.size()?, lineHeight: second.frame.height, marginTop: above },
    ))
}

/// The arrows of a button that opens a list, at the end of its title: the button is wider by
/// their room, which starts where the title ends.
fn indicator(f: &Facts) -> Read<F> {
    let at = "button.filled.indicator-medium";
    let plain = f.frame(&id("filled", "medium", ""))?;
    let own = box_of(f, "medium")?;
    let (top, bottom) = (own.n("paddingTop")?, own.n("paddingBottom")?);
    let place = Rect {
        x: plain.width - own.n("paddingEnd")?,
        y: top,
        ..Rect::ZERO
    };
    let arrow = |name: &str| {
        let m = f.probe(at, name)?;
        placed(
            f,
            &format!("button-{name}"),
            &m,
            mark(&m, "chevron", name)?,
            place,
        )
    };
    let style = obj! { position: "relative", width: round(f.frame(at)?.width - plain.width), height: plain.height - top - bottom };
    Ok(
        obj! { name: "indicator", only: ["has:indicator"], style: style, parts: [arrow("up")?, arrow("down")?] },
    )
}

/// A button. Its title starts at the configuration's content insets; the bezel is as tall as
/// the insets and the title's line.
pub(super) fn button(f: &Facts) -> Read<F> {
    let medium = box_of(f, "medium")?;
    let mut when = Vec::new();
    for size in &SIZES[1..] {
        let own = box_of(f, size)?;
        let differs = own
            .pairs()
            .iter()
            .filter(|(key, value)| value != medium.at(key));
        let changed: Vec<_> = differs.cloned().collect();
        if !changed.is_empty() {
            when.push(rule([format!("size:{size}")], F::Record(changed)));
        }
    }
    for style in STYLES {
        for state in STATES {
            let colors = paint(f, style, state)?;
            let conditions = conditions(style, state);
            if !conditions.is_empty() {
                when.push(rule(conditions, colors));
            }
        }
        if !style.ends_with("glass") {
            continue;
        }
        for size in SIZES {
            if let Some(radius) = capsule(f, size)? {
                let sized = (size != "medium").then(|| format!("size:{size}"));
                when.push(rule(
                    arr![format!("variant:{style}"), sized],
                    obj! { borderRadius: radius },
                ));
            }
        }
    }
    when.extend(styled_buttons::rows(f)?);
    let plain = paint(f, "plain", "")?;
    let mut unseen = Vec::new();
    for style in STYLES {
        for state in STATES {
            if !title_inactive(f, &id(style, "medium", state))? {
                let what = "The title's color in an inactive window, too close to the fill for the host's marks; the active color is drawn";
                unseen.push(
                    obj! { if: arr![Each(conditions(style, state)), "inactive"], what: what },
                );
            }
        }
    }
    let texts = obj! {
        name: "texts",
        style: obj! { position: "relative", direction: "column" },
        parts: [line("content", obj! {}), line("label", obj! {}), subtitle(f)?],
    };
    let root = obj! {
        name: "bezel",
        source: "measured",
        style: obj! { position: "relative", alignItems: "center", justifyContent: "center", gap: 0, _: medium, _: plain },
        when: when,
        parts: [
            glow(f)?,
            obj! { name: "icon", style: obj! { position: "relative" }, slot: "icon" },
            texts,
            indicator(f)?,
            // The rows of a menu show when the button is touched.
            obj! { name: "menu", style: obj! { display: "none" }, slot: "menu" },
        ],
    };
    Ok(obj! {
        source: "button",
        plain: ["medium", "plain"],
        open: arr![
            obj! { if: ["variant:glass|prominent-glass"], what: GLASS },
            obj! { if: ["variant:prominent-glass"], what: "The title blends with the glass under it; its color over the measured fill is drawn" },
            unmeasured("The second line and the arrows in the other sizes", &["slot:subtitle", "!size:medium"]),
            styled_buttons::open(),
            Each(unseen),
        ],
        root: root,
    })
}
