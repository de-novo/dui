//! The buttons that have no configuration: `UIButton(type:)`. Each part is what the application
//! sets one by one: a title, a picture, a picture behind them and the shadow of the title. The
//! frames, the font and the colors of the title are UIKit's answers; how a disabled or a touched
//! button changes its pictures is read from the host's pictures.
use super::*;

const SIDES: [&str; 4] = ["top", "left", "bottom", "right"];

fn at(name: &str) -> String {
    format!("plain-button.{name}")
}
fn icon(f: &Facts, name: &str) -> Read<String> {
    let id = &at(name);
    f.seen(id, "icon", "light")?
        .text()
        .map(str::to_owned)
        .ok_or_else(|| format!("{id} has no icon in light"))
}
/// The pictures of a custom button that change with its state; an application can turn that off.
fn adjusts(state: &str) -> F {
    arr!["!variant:system", state, format!("!has:steady-{state}")]
}

/// Each part of a button of the system fades by itself when it is touched, so that the title still
/// lets the picture behind it through.
fn faded(f: &Facts) -> Read<F> {
    let share = opacity(
        &icon(f, "system.icon")?,
        &icon(f, "system.icon-pressed")?,
        &f.window()?[0],
    );
    Ok(rule(["variant:system", "pressed"], obj! { opacity: share }))
}

/// What the states make of a picture.
fn changes(f: &Facts) -> Read<[F; 3]> {
    let own = icon(f, "custom.icon")?;
    let ground = f.of(&at("custom.icon"))?.at("given").s("background")?;
    let disabled = opacity(&own, &icon(f, "custom.icon-disabled")?, ground);
    // How much of its brightness a touched picture keeps.
    let kept =
        nearest(10_000. * hex_at(&icon(f, "custom.icon-pressed")?, 1) / hex_at(&own, 1)) / 10_000.;
    let filter = obj! { kind: "filters", operations: [obj! { kind: "brightness", amount: kept }] };
    Ok([
        faded(f)?,
        rule(adjusts("disabled"), obj! { opacity: disabled }),
        rule(adjusts("pressed"), obj! { filter: filter }),
    ])
}

/// The room of the title on both sides, and that above and below it.
struct Line {
    room: F,
    font: F,
}
fn line_of(f: &Facts, name: &str) -> Read<Line> {
    let parts = f.parts(&at(name))?;
    let title = parts.at("titleFrame").rect()?;
    let below = round(f.frame(&at(name))?.height - title.y - title.height);
    Ok(Line {
        room: obj! { paddingTop: title.y, paddingBottom: below },
        font: obj! { fontSize: parts.at("font").n("pointSize")?, lineHeight: title.height },
    })
}

fn number(name: &str, by: f64, plus: Option<F>) -> F {
    obj! { times: name, by: by, plus: plus }
}
/// What the insets of the title take of its room, which moves all of the content by half of it.
fn taken(by: f64) -> F {
    obj! { _: number("title-left", by, Some(number("title-right", by, None))), least: 0 }
}
/// A part moves by half of what its insets at one side have more than those at the other.
fn moved(part: &str) -> F {
    let insets: Vec<_> = ["icon", "title"]
        .iter()
        .flat_map(|one| SIDES.map(|side| format!("{one}-{side}")))
        .collect();
    let left = number(
        &format!("{part}-left"),
        0.5,
        Some(number(&format!("{part}-right"), -0.5, Some(taken(0.5)))),
    );
    let top = number(
        &format!("{part}-top"),
        0.5,
        Some(number(&format!("{part}-bottom"), -0.5, None)),
    );
    rule(
        [format!("has:{}", insets.join("|"))],
        obj! { left: left, top: top },
    )
}
/// What the insets of a part take of the button at two sides, of all of it.
fn without_insets(side: &str, other: &str) -> F {
    obj! { percent: 100, plus: number(&format!("icon-{side}"), -1., Some(number(&format!("icon-{other}"), -1., None))) }
}

/// The shadow of a title is as thin as the color of its letters.
fn thinned(f: &Facts) -> Read<[F; 2]> {
    let color = facts::colors_of(f.parts(&at("system-disabled"))?.at("titleColor"))?;
    let share = |color: &str| obj! { opacity: nearest(hex_at(color, 7) / 2.55) / 100. };
    let disabled = ["variant:system", "disabled", "!styled:color"];
    Ok([
        rule(disabled, share(&color[0])),
        rule(arr![Each(disabled), "scheme:dark"], share(&color[1])),
    ])
}

/// The title, over its shadow.
fn title(f: &Facts) -> Read<F> {
    // UIKit takes the middle out of a title that is too long.
    let words = |name: &str, style: F| {
        let style = obj! {
            display: "block", shrink: 1, minWidth: 0, whiteSpace: "nowrap", overflow: "hidden",
            inlineTruncation: "ellipsis", truncationPosition: "middle", _: style,
        };
        obj! { name: name, slot: name, style: style }
    };
    let aside = |by: f64| obj! { position: "absolute", left: number("shadow-x", by, None), top: number("shadow-y", by, None) };
    let shadow = obj! {
        _: words("shadow", aside(1.)),
        only: ["slot:shadow"],
        when: arr![rule(["pressed", "has:shadow-reverses"], aside(-1.)), Each(thinned(f)?)],
    };
    Ok(obj! {
        name: "title",
        only: ["slot:label"],
        style: obj! { position: "relative", shrink: 1, minWidth: 0 },
        when: [moved("title"), faded(f)?],
        parts: [shadow, words("label", obj! { position: "relative" })],
    })
}

pub(super) fn plain_button(f: &Facts) -> Read<F> {
    let (custom, system) = (line_of(f, "custom")?, line_of(f, "system")?);
    for (token, name) in [
        ("bareTitle", "custom"),
        ("bareTitleDisabled", "system-disabled"),
    ] {
        f.add(
            token,
            obj! { _: f.parts(&at(name))?.at("titleColor"), source: "button" },
        )?;
    }
    let states = changes(f)?;
    let mut defaults = obj! {};
    for part in ["title", "icon"] {
        for side in SIDES {
            defaults.put(&format!("{part}-{side}"), F::numeric(0.));
        }
    }
    let defaults = obj! { _: defaults, "shadow-x": 0, "shadow-y": 0 };
    let behind = obj! {
        name: "background",
        only: ["slot:background"],
        source: "measured",
        slot: "background",
        style: obj! { width: "100%", height: "100%", alignItems: "stretch" },
        when: states.clone(),
    };
    // A picture without a title has the height of the button less the insets, and stands below the
    // upper one.
    let alone = obj! { alignSelf: "stretch", alignItems: "center", justifyContent: "center", top: number("icon-top", 1., None) };
    let picture = obj! {
        name: "icon",
        only: ["slot:icon"],
        source: "measured",
        slot: "icon",
        fits: true,
        style: obj! { position: "relative", shrink: 0, maxWidth: without_insets("left", "right"), maxHeight: without_insets("top", "bottom") },
        when: arr![moved("icon"), rule(["!slot:label"], alone), Each(states)],
    };
    let content = obj! {
        name: "content",
        style: obj! { position: "relative", width: "100%", height: "100%", alignItems: "center", justifyContent: "center", _: custom.room },
        when: [
            rule(["variant:system"], system.room),
            // A button with a picture or with one behind it is as tall as they are; around a title
            // alone UIKit leaves some room.
            rule(["slot:icon|background"], obj! { paddingTop: 0, paddingBottom: 0 }),
        ],
        parts: [
            buttons::glow(f)?,
            picture,
            title(f)?,
            obj! { name: "taken", only: ["has:title-left|title-right"], style: obj! { shrink: 0, width: obj! { percent: 0, plus: taken(1.) } } },
        ],
    };
    let root = obj! {
        name: "button",
        source: "button",
        // UIKit gives the words of such a button a whole number of points across.
        style: obj! {
            position: "relative", direction: "overlay", alignItems: "center", justifyContent: "center", textWidthRounding: "whole",
            _: custom.font, color: "$bareTitle",
        },
        when: [
            rule(["variant:system"], obj! { _: system.font, color: "$tint" }),
            rule(["variant:system", "disabled"], obj! { color: "$bareTitleDisabled" }),
        ],
        parts: [behind, content],
    };
    Ok(obj! {
        source: "plainButton",
        plain: ["custom"],
        defaults: defaults,
        open: [
            unmeasured("A button without a configuration that is selected or has the focus", &["selected or focused"]),
            obj! { if: ["has:icon-left|icon-right", "slot:label"], what: "The place of the picture where the button has no room for its insets: UIKit then moves it by the whole inset at its start; half of the difference is drawn" },
        ],
        root: root,
    })
}
