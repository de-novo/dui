//! Buttons: a flat bezel around a picture and a title, with the marks that AppKit draws in it.
use super::bezels::*;
use super::*;

/// The bezels that AppKit draws like a push button.
const PUSHED: &str = "variant:push|flexible-push|accessory-bar|accessory-bar-action";
/// A button in the accent color: the default one, and the prominent one of SwiftUI.
const PROMINENT: &str = "variant:default|bordered-prominent";
/// The bezels that keep room inside the box of the title.
const ROOMY: [&str; 3] = ["borderless", "toolbar", "small-square"];
const ANY_ROOMY: &str = "variant:borderless|toolbar|small-square";
const WORDS: &str = "slot:label|content";

/// The question mark of a help button, from its box and the runs of ink down its middle.
fn help_mark(f: &Facts) -> Read<Vec<F>> {
    let kind = "button.help";
    let draw = |m: &F, size: &str| {
        let one = id(kind, size, &[]);
        let runs = f.probe(&one, "symbolRuns")?;
        let y = m.n("y")?;
        let run = |at: usize| {
            let own = runs.nth(at)?;
            Ok::<_, String>([own.n("start")? - y, own.n("end")? - y])
        };
        // The runs start with the top of the hook, which the box of the mark tells already.
        question(m, [run(1)?, run(2)?])
    };
    let part = Part {
        name: "help-mark",
        id: &|size| id(kind, size, &[]),
        probe: "symbol",
        at_end: false,
        style: obj! { color: f.color_of("helpMark", &id(kind, "regular", &[]), "symbol")? },
        when: vec![rule(
            ["disabled"],
            obj! { color: f.color_of("helpMarkDisabled", &id(kind, "regular", &["disabled"]), "symbol")? },
        )],
    };
    let conditions = &["variant:help"];
    marked(
        f,
        Mark {
            part,
            draw: &draw,
            origin: None,
            conditions,
        },
    )
}
fn question(m: &F, runs: [[f64; 2]; 2]) -> Read<F> {
    let own = place(m)?;
    let mark = marks::Mark {
        width: own.width,
        height: own.height,
        area: m.n("area")?,
        left: m.n("leftY")? - own.y,
        right: m.n("rightY")? - own.y,
        top: m.n("topX")? - own.x,
        bottom: m.n("bottomX")? - own.x,
    };
    let glyph = mark.draw("question", "", 0., runs)?;
    Ok(obj! { viewBox: glyph.view, d: glyph.path, source: "drawn", stroke: glyph.stroke })
}

/// The chevron of a push-disclosure button: down, and up once expanded.
fn disclosure(f: &Facts) -> Read<Vec<F>> {
    let kind = "button.push-disclosure";
    let color = f.color_of("disclosureArrow", &id(kind, "regular", &[]), "symbol")?;
    let disabled = f.color_of(
        "disclosureArrowDisabled",
        &id(kind, "regular", &["disabled"]),
        "symbol",
    )?;
    let way = |direction: &str, states: &[&str], expanded: &str| {
        let part = Part {
            name: &format!("disclosure-{direction}"),
            id: &|size| id(kind, size, states),
            probe: "symbol",
            at_end: false,
            style: obj! { color: &color },
            when: vec![rule(["disabled"], obj! { color: &disabled })],
        };
        let draw = |m: &F, _: &str| mark(m, "chevron", direction);
        let conditions = &["variant:push-disclosure", expanded];
        marked(
            f,
            Mark {
                part,
                draw: &draw,
                origin: None,
                conditions,
            },
        )
    };
    Ok([
        way("down", &[], "!expanded")?,
        way("up", &["expanded"], "expanded")?,
    ]
    .concat())
}

/// Where a picture and a title stand in these bezels: the picture has no such room beside it.
fn roomy(f: &Facts) -> Read<Vec<F>> {
    let inside = 2.;
    let mut rules = Vec::new();
    for name in ROOMY {
        let dimmed = &format!("button.{name}-dimmed-disabled");
        let (image, title) = (image(f, dimmed)?, title(f, dimmed)?);
        let kind = &format!("button.{name}");
        let own = Room::of(f, &id(kind, "regular", &[]))?.x;
        let start = image.x - own;
        let end = cell_width(f, dimmed)? - title.x - title.width + inside - own;
        let only: &[&str] = &["slot:icon", WORDS, &format!("variant:{name}")];
        let room = sized(|size| {
            let x = Room::of(f, &id(kind, size, &[]))?.x;
            Ok(obj! { paddingStart: x + start, paddingEnd: x + end })
        })?;
        rules.push(rule(only.to_vec(), room.regular.clone()));
        rules.extend(room.under(only));
    }
    Ok(rules)
}

/// Beside a title the picture stands closer there, and in a toolbar button lower.
fn closer(f: &Facts) -> Read<[F; 2]> {
    let dimmed = "button.toolbar-dimmed-disabled";
    let (image, title) = (image(f, dimmed)?, title(f, dimmed)?);
    let room = Room::of(f, "button.toolbar-regular")?;
    let top = room.below_middle(image, f.frame(dimmed)?.height);
    Ok([
        rule(
            [WORDS, ANY_ROOMY],
            obj! { marginEnd: title.x + 2. - image.x - image.width },
        ),
        rule([WORDS, "variant:toolbar"], obj! { top: top }),
    ])
}

/// How much of its picture a disabled button shows, whose color over the ground the host measured.
fn paled(f: &Facts) -> Read<[F; 2]> {
    let left = |variant: Option<&str>| {
        let id = match variant {
            Some(name) => format!("button.{name}-dimmed-disabled"),
            None => "button-dimmed-disabled".to_owned(),
        };
        let ground = match variant {
            Some(_) => "#ffffff".to_owned(),
            None => f.probe(&id, "shape")?.s("color")?.to_owned(),
        };
        let seen = f.probe(&id, "fill")?;
        let seen = seen.text().ok_or_else(|| format!("{id} has no fill"))?;
        Ok::<_, String>(rounded_to(1. - hex_at(seen, 1) / hex_at(&ground, 1), 10.))
    };
    Ok([
        rule(["disabled"], obj! { opacity: left(None)? }),
        rule(
            ["disabled", ANY_ROOMY],
            obj! { opacity: left(Some(ROOMY[0]))? },
        ),
    ])
}

/// A picture and the title after it. In a wide button the picture stays at the start and the
/// title is centered in the room that is left. AppKit leaves the same gap in every size.
fn pictured(f: &Facts) -> Read<[F; 3]> {
    let picture = |size: &str| id("button-picture", size, &[]);
    let own = image(f, &picture("regular"))?;
    let gap = round(title(f, &picture("regular"))?.x - own.x - own.width);
    // Beside a title AppKit places the picture by itself: in whole points across, where the button
    // is wider than what it holds, and down at the half points of the smallest size.
    let mut shifted = Vec::new();
    for size in SIZES {
        let one = &picture(size);
        let own = image(f, one)?;
        if own.y % 1. == 0. {
            continue;
        }
        let frame = f.frame(one)?;
        let top = Room::of(f, one)?.below_middle(own, frame.height);
        let left = round((frame.width - cell_width(f, one)?) / 2.);
        shifted.push(rule(
            arr![WORDS, only(size)],
            obj! { top: top, left: left, pixelSnapping: "none" },
        ));
    }
    // Side by side in the middle of a wider button, each of them goes to its own whole point.
    let hugging = "has:hugging";
    let close = "button-hugging";
    let (own, words) = (image(f, close)?, title(f, close)?);
    let start = (f.frame(close)?.width - own.width - gap - words.width.ceil()) / 2.;
    let nudged = |x: f64, before: f64| {
        rule(
            ["slot:icon", hugging],
            obj! { left: round(x - start - before), pixelSnapping: "none" },
        )
    };
    let title = |slot: &str| {
        let when = [
            rule(["slot:icon"], obj! { textWidthRounding: "device-pixel" }),
            rule(
                arr!["slot:icon", format!("!{hugging}")],
                obj! { grow: 1, justifyContent: "center" },
            ),
            nudged(words.x, own.width + gap),
        ];
        obj! { _: self::words(slot, slot), when: when }
    };
    let when = arr![
        rule([WORDS], obj! { marginEnd: gap }),
        Each(shifted),
        nudged(own.x, 0.),
        Each(closer(f)?),
        Each(paled(f)?),
    ];
    let icon = obj! { name: "icon", source: "measured", when: when, slot: "icon" };
    Ok([icon, title("content"), title("label")])
}

pub(super) fn button(f: &Facts) -> Read<F> {
    let own = bezel(f, "button")?;
    let regular = |states: &[&str]| id("button", "regular", states);
    let default = "button.default-regular";
    let corners = |scheme: &'static str| {
        sized(move |size| {
            Ok(
                obj! { borderRadius: number(f, &id("button.default", size, &[]), "corner", scheme)? },
            )
        })
    };
    let (active, inactive) = (corners("light")?, corners("light-inactive")?);
    let destructive = "alert-dialog-swiftui-destructive";
    let tint = |kind: &str| builders::appkit::build(f, kind);
    let fill = f.color("buttonFill", &regular(&[]), "fill")?;
    let disabled = f.color("buttonDisabled", &regular(&["disabled"]), "fill")?;
    let outlined = outlined_variants(f)?;
    let when = arr![
        rule([PUSHED], obj! { background: "$buttonFill" }),
        Each(own.entries.clone()),
        rule(
            ["disabled"],
            obj! { background: disabled, color: "$disabledControlText" }
        ),
        Each(bordered(f)?),
        rule(
            ["pressed"],
            obj! { background: f.color("buttonPressed", &regular(&["pressed"]), "fill")? }
        ),
        rule(
            [PROMINENT],
            obj! {
                background: f.color("defaultFill", default, "fill")?, color: "$accentInk",
                borderRadius: number(f, default, "corner", "light")?,
            },
        ),
        // Only an alert tints it: in a window AppKit draws it like any other button.
        rule(
            ["variant:destructive"],
            obj! {
                background: f.color("destructiveFill", destructive, "action")?,
                color: f.color_of("destructiveText", destructive, "actionInk")?,
            },
        ),
        Each(active.under(&[PROMINENT])),
        // An inactive window draws the default button with the push button's bezel and title.
        rule(
            [PROMINENT, "inactive"],
            obj! { borderRadius: number(f, default, "corner", "light-inactive")?, color: "$controlText" },
        ),
        Each(inactive.under(&[PROMINENT, "inactive"])),
        rule(
            [PROMINENT, "pressed"],
            obj! { background: f.color("defaultPressed", "button.default-regular-pressed", "fill")? },
        ),
        rule(
            [PROMINENT, "disabled"],
            obj! { background: "$buttonDisabled", color: "$disabledControlText" }
        ),
        Each(filled_variants(f)?),
        Each(
            outlined
                .iter()
                .flat_map(|one| one.root.clone())
                .collect::<Vec<_>>()
        ),
        Each(bare_variant(f)?),
        rule(
            ["variant:push|flexible-push|bordered-prominent", "size:mini"],
            obj! { height: f.frame("button.flexible-push-mini")?.height },
        ),
        Each(roomy(f)?),
        Each(swift_buttons(f)?),
        Each(glass_variant(f)?),
        Each(tint("button-tinted")?),
        Each(tint("button-capsule")?),
        Each(tint("button-hover-border")?),
    ];
    let unmeasured = |state: &str| {
        let what = format!("The {state} look of a destructive button of an alert");
        obj! { if: ["variant:destructive", state], what: what }
    };
    Ok(obj! {
        source: "button",
        plain: plain(&own.entries),
        open: [
            unmeasured("pressed"),
            unmeasured("disabled"),
            drawn("The help button's question mark"),
            drawn("The push-disclosure chevron"),
        ],
        root: obj! {
            name: "bezel",
            source: "measured",
            style: obj! {
                position: "relative", alignItems: "center", justifyContent: "center", color: "$controlText", background: fill,
                _: own.regular,
            },
            when: when,
            parts: arr![
                Each(outlined.into_iter().map(|one| one.part).collect::<Vec<_>>()),
                Each(pictured(f)?),
                Each(disclosure(f)?),
                Each(help_mark(f)?),
            ],
        },
    })
}

/// A push button that stays on: AppKit fills it like the default button while it is on.
pub(super) fn toggle_button(f: &Facts) -> Read<F> {
    let own = bezel(f, "toggle-button")?;
    let regular = |states: &[&str]| id("toggle-button", "regular", states);
    let when = arr![
        Each(own.entries.clone()),
        Each(bordered(f)?),
        Each(builders::appkit::build(f, "toggle-heights")?),
        rule(
            ["pressed"],
            obj! { background: f.color("buttonPressed", "toggle-button-checked-gray-pressed", "fill")? },
        ),
        rule(
            ["checked"],
            obj! {
                background: f.color("toggleOn", &regular(&["checked"]), "fill")?, color: like(f, "toggleOnInk", "$onAccent")?,
            },
        ),
        rule(["checked", "inactive"], obj! { color: "$controlText" }),
        // A checked button stays on the accent when disabled, paler.
        rule(
            ["checked", "disabled"],
            obj! {
                background: f.color("toggleOnDisabled", &regular(&["checked", "disabled"]), "fill")?,
                color: f.color("toggleOnTextDisabled", &regular(&["checked", "disabled"]), "wordColor")?,
            },
        ),
        // In SwiftUI its words are half as strong as on a chosen one.
        rule(
            ["variant:swiftui", "checked", "disabled"],
            obj! { color: f.color("toggleOnInkDisabled", "toggle-button.swiftui-swiftui-regular-checked-disabled", "ink")? },
        ),
    ];
    Ok(obj! {
        source: "button",
        plain: plain(&own.entries),
        root: obj! {
            name: "bezel",
            source: "measured",
            style: obj! {
                alignItems: "center", justifyContent: "center", color: "$controlText", background: "$buttonFill", _: own.regular,
            },
            when: when,
            parts: [words("content", "content"), words("label", "label")],
        },
    })
}
