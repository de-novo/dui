//! The bar of a window: its three buttons, the title, the places of the items, and the line under
//! it. AppKit answers where the texts and buttons stand; the pictures give the colors.
use super::bar_styles::*;
use super::*;

const SIDE: f64 = 14.;
fn height_of(f: &Facts, name: &str) -> Read<f64> {
    Ok(f.frame(name)?.height)
}
/// A window that says nothing about what the user can do with it can do all.
const BUTTONLESS: [&str; 2] = ["has:titled", "!has:closable|miniaturizable|resizable"];
/// The number that says what the user can do with the window, by its button.
const DOES: [&str; 3] = ["closable", "miniaturizable", "resizable"];
const COMPACT: [&str; 2] = [TOOLS, "has:compact"];

/// The close, minimize and zoom buttons, each a disc on a rim half a point wide. A window without
/// any of them shows none; else the ones it lacks are gray.
fn lights(f: &Facts) -> Read<F> {
    let at = |name: &str| {
        let frames = buttons_of(f, name, true)?;
        let [first, second, ..] = frames[..] else {
            return Err(format!("{name} has no buttons of the window"));
        };
        Ok([first, second])
    };
    let place = |[first, _]: [Rect; 2]| obj! { left: first.x, top: first.y };
    let low = at(PLAIN)?;
    f.draw("window-button", light_disc(SIDE))?;
    let closable = &bar("closable");
    let off = obj! {
        background: f.color("buttonOffRim", closable, "zoomRim")?, color: f.color("buttonOff", closable, "zoom")?,
    };
    let discs = window_lights(f, "window-button", SIDE, "Button", PLAIN)?;
    let discs = discs.into_iter().zip(DOES).map(|(disc, does)| {
        obj! { _: disc, when: [rule(arr!["has:titled", format!("!has:{does}")], off.clone())] }
    });
    Ok(obj! {
        name: "window-buttons",
        style: obj! { position: "absolute", _: place(low), gap: low[1].x - low[0].x - SIDE },
        when: [
            rule(BESIDE, place(at(&bar("icon"))?)),
            rule(COMPACT, place(at(&bar("compact"))?)),
            rule(BUTTONLESS, obj! { display: "none" }),
        ],
        parts: discs.collect::<Vec<_>>(),
    })
}

/// How much room AppKit keeps for a title beside items.
const TITLE_ROOM: f64 = 140.;

/// The title and what stands under it. Without items beside them AppKit writes both in one line.
fn title(f: &Facts) -> Read<F> {
    let (icon, texts) = (&bar("icon"), &bar("texts"));
    let (low, tall) = (labelled(f, PLAIN, "Notes")?, labelled(f, icon, "Notes")?);
    let under = labelled(f, texts, "3 notes")?;
    let start = |name: &str| Ok::<_, String>(labelled(f, &bar(name), "Notes")?.frame.x);
    // How far the title stands from an icon before it.
    let after = |name: &str| {
        let icon = icon_of(f, name)?;
        Ok::<_, String>(round(start(name)? - icon.x - icon.width))
    };
    let own_words = obj! { whiteSpace: "nowrap", _: low.font()?, fontWeight: low.weight()? };
    let centered = labelled(f, &bar("preference"), "Notes")?.frame;
    let dash = |name: &str, only: F| {
        let style = obj! { _: &own_words, whiteSpace: "pre" };
        obj! { name: name, only: only, source: "measured", style: style, text: " – " }
    };
    let both = ["slot:title", "slot:subtitle"];
    let beside = obj! {
        textWidthRounding: "device-pixel", height: height_of(f, icon)?, direction: "column", alignItems: "start",
        justifyContent: "center", minWidth: TITLE_ROOM, marginStart: tall.frame.x, color: f.color_of("barTitle", texts, "title")?,
    };
    let after_compact = round(after("compact-leading")? - rooms_of(f, "compact")?.icon);
    let when = [
        rule(BUTTONLESS, obj! { marginStart: start("titled")? }),
        rule(BESIDE, beside),
        rule(
            COMPACT,
            obj! { height: height_of(f, &bar("compact"))?, marginStart: start("compact")? },
        ),
        rule(
            [TOOLS, "has:preference"],
            obj! { justifyContent: "center", marginStart: 0, height: 2. * centered.y + centered.height },
        ),
        rule(
            ["slot:leading", IN_ONE_ROW],
            obj! { marginStart: after("leading")? },
        ),
        rule(
            ["slot:leading", "has:compact"],
            obj! { marginStart: after_compact },
        ),
        rule(arr![Each(BESIDE), UNTITLED], obj! { display: "none" }),
        rule(
            [TOOLS, "has:clear-titlebar"],
            obj! { color: f.color_of("clearTitle", &bar("clear"), "title")? },
        ),
    ];
    let subtitle = obj! {
        fontWeight: under.weight()?, _: under.font()?, color: f.color_of("barSubtitle", texts, "subtitle")?,
    };
    Ok(obj! {
        name: "titles",
        source: "measured",
        style: obj! {
            textWidthRounding: "none", grow: 1, height: height_of(f, PLAIN)?, alignItems: "center", marginStart: low.frame.x,
            color: f.color_of("lowTitle", PLAIN, "title")?,
        },
        when: when,
        parts: [
            obj! {
                name: "title", source: "measured", style: &own_words,
                when: [rule(arr![Each(BESIDE), "!slot:subtitle"], tall.font()?)], slot: "title",
            },
            dash("dash", arr![Each(both), format!("!{TOOLS}")]),
            dash("dash-over-items", arr![Each(both), TOOLS, IN_ROWS]),
            obj! { name: "subtitle", source: "measured", style: &own_words, when: [rule(BESIDE, subtitle)], slot: "subtitle" },
        ],
    })
}

fn gap_of(f: &Facts, name: &str) -> Read<F> {
    Ok(obj! { gap: rooms_of(f, name)?.gap })
}
/// Where the items of a compact bar begin: an icon keeps some room before itself.
fn compact_start(f: &Facts, name: &str) -> Read<F> {
    Ok(obj! { paddingStart: round(icon_of(f, name)?.x - rooms_of(f, "compact")?.icon) })
}

/// The items of one end of the bar.
const EDGE: i32 = 8;
fn items_style(style: F) -> F {
    obj! { gap: 8, paddingTop: 8, paddingBottom: 5, alignItems: "start", minWidth: 0, _: style }
}
fn items(f: &Facts, name: &str, only: Option<F>, style: F, when: Vec<F>) -> Read<F> {
    Ok(obj! {
        name: name,
        style: items_style(style),
        when: arr![Each(per_style(&[], |one| gap_of(f, one))?), Each(when)],
        slot: name,
        only: only,
    })
}
fn trailing(f: &Facts, only: F) -> Read<F> {
    let style = obj! { shrink: 1, justifyContent: "end", paddingX: EDGE };
    let start = obj! { paddingStart: icon_of(f, "unified-untitled")?.x };
    let when = vec![
        rule([UNTITLED], obj! { grow: 1, justifyContent: "start" }),
        rule([UNTITLED, "!slot:leading"], start),
        rule(
            [UNTITLED, "!slot:leading", "has:compact"],
            compact_start(f, "compact-untitled")?,
        ),
        rule(["slot:center"], obj! { grow: 1 }),
    ];
    items(f, "trailing", Some(only), style, when)
}

/// The item in the middle of the window, or right after the title where that takes the room.
fn middle(f: &Facts) -> Read<F> {
    let wide = &bar("swiftui-center-search-wide");
    let field = f.probe_in(wide, "field", "dark")?.n("width")?;
    let share = nearest(field / f.frame(wide)?.width * 100.);
    Ok(obj! {
        name: "middle",
        source: "measured",
        only: arr![Each(BESIDE), "slot:center"],
        repeat: "slot:center",
        style: obj! { shrink: 0, marginX: 8, paddingTop: 8 },
        when: [rule(["item:search-field"], obj! { width: format!("{}%", js_text(share)) })],
        parts: [obj! { name: "item", style: obj! { grow: 1, minWidth: 0 }, slot: "item" }],
    })
}

/// What stands beside the middle: items that lean on it, and those at the end of the bar. It is as
/// wide as the start, so that the middle stays in the middle.
fn end(f: &Facts) -> Read<F> {
    let toolbar = obj! {
        name: "end-toolbar", only: ["slot:toolbar"], style: obj! { grow: 1, shrink: 1, minWidth: 0 }, slot: "toolbar",
    };
    Ok(obj! {
        name: "end",
        only: arr![Each(BESIDE), "slot:center"],
        style: obj! { alignItems: "start", grow: 1, flexBasis: 0 },
        parts: [
            items(f, "following", Some(arr!["slot:following"]), obj! { shrink: 0 }, Vec::new())?,
            trailing(f, arr!["slot:trailing"])?,
            toolbar,
        ],
    })
}

/// The row with the buttons and the title, and with the items unless they have their own.
fn row(f: &Facts) -> Read<F> {
    let (tall, compact) = (height_of(f, &bar("icon"))?, height_of(f, &bar("compact"))?);
    let room = TITLE_ROOM + labelled(f, &bar("icon"), "Notes")?.frame.x;
    let lights = lights(f)?;
    let leading = items(
        f,
        "leading",
        Some(arr![Each(BESIDE)]),
        obj! { paddingStart: icon_of(f, "leading")?.x },
        vec![rule(["has:compact"], compact_start(f, "compact-leading")?)],
    )?;
    let preceding = Some(arr![Each(BESIDE), "slot:preceding"]);
    let preceding = items(
        f,
        "preceding",
        preceding,
        obj! { marginStart: EDGE },
        Vec::new(),
    )?;
    let start = obj! {
        name: "start",
        style: obj! { alignItems: "start", grow: 1, minWidth: 0 },
        when: [
            rule(BESIDE, obj! { minWidth: room }),
            rule(["slot:center"], obj! { flexBasis: 0 }),
            rule(["slot:preceding"], obj! { minWidth: "auto" }),
            rule(arr![Each(BESIDE), UNTITLED], obj! { grow: 0, minWidth: 0 }),
        ],
        parts: [leading, title(f)?, preceding],
    };
    let toolbar = obj! {
        name: "toolbar",
        only: arr![Each(BESIDE), "!slot:center"],
        style: obj! { shrink: 1, minWidth: 0 },
        when: [rule([UNTITLED], obj! { grow: 1 })],
        slot: "toolbar",
    };
    Ok(obj! {
        name: "bar",
        style: obj! { position: "relative", alignItems: "start", alignSelf: "stretch", minHeight: height_of(f, PLAIN)? },
        when: [rule(BESIDE, obj! { minHeight: tall }), rule(COMPACT, obj! { minHeight: compact })],
        parts: [
            lights,
            start,
            middle(f)?,
            end(f)?,
            trailing(f, arr![Each(BESIDE), "!slot:center"])?,
            toolbar,
            obj! { name: "accessory", style: obj! { alignSelf: "stretch" }, slot: "accessory" },
        ],
    })
}

/// The items in a row of their own: from the start of an `expanded` bar, in the middle of the bar
/// of a settings window.
fn own_row(f: &Facts) -> Read<F> {
    let plain = height_of(f, PLAIN)?;
    let place = |name: &str| {
        let icon = icon_of(f, name)?;
        let height = round(height_of(f, &bar(name))? - plain);
        Ok::<_, String>((icon.x, obj! { height: height, paddingTop: icon.y - plain }))
    };
    let [expanded, preference] = TWO_ROWS;
    let ((start, own), (_, settings)) = (place(expanded)?, place(preference)?);
    let gap = gap_of(f, expanded)?;
    let in_settings = ["has:preference"];
    let of_slot = |slot: &str| {
        let when = [rule(in_settings, gap_of(f, preference)?)];
        Ok::<_, String>(obj! { name: format!("{slot}-items"), style: &gap, when: when, slot: slot })
    };
    let slots = [
        "leading",
        "preceding",
        "center",
        "following",
        "trailing",
        "toolbar",
    ];
    let start = round(start - rooms_of(f, expanded)?.icon);
    let settings =
        obj! { _: gap_of(f, preference)?, _: settings, paddingStart: 0, justifyContent: "center" };
    Ok(obj! {
        name: "items",
        source: "measured",
        only: [TOOLS, IN_ROWS],
        style: obj! { alignSelf: "stretch", alignItems: "start", _: &gap, _: own, paddingStart: start },
        when: [rule(in_settings, settings)],
        parts: slots.into_iter().map(of_slot).collect::<Read<Vec<_>>>()?,
    })
}

/// The line between the bar and what is under it. A clear bar and one over the content have none.
fn line(f: &Facts) -> Read<F> {
    let color = f.color("barLine", &bar("line"), "lineColor")?;
    Ok(obj! {
        name: "line",
        source: "measured",
        only: ["!has:clear-titlebar|full-size-content"],
        style: obj! { position: "absolute", left: 0, right: 0, bottom: 0, height: 1, background: color },
    })
}

pub(super) fn navigation_bar(f: &Facts) -> Read<F> {
    let stretched = || obj! { direction: "column", alignSelf: "stretch" };
    // A row of buttons under the bar, for the places a search looks in.
    let scopes = obj! {
        name: "scopes", style: obj! { gap: 2, paddingX: 8, paddingTop: 8, paddingBottom: 8 }, slot: "scopes",
    };
    let head = obj! {
        name: "head",
        only: ["!has:frameless"],
        style: obj! { position: "relative", _: stretched() },
        parts: [
            row(f)?,
            own_row(f)?,
            obj! { name: "below", style: stretched(), slot: "below", stretch: true },
            scopes,
            line(f)?,
        ],
    };
    Ok(obj! {
        source: "bar",
        hands: HANDED,
        open: [
            note("The material of the bar, which shows the content behind it; only the window server draws it"),
            obj! { if: [TOOLS], what: "AppKit gives an item a whole number of points, so one with a text can stand half a point apart" },
            obj! { if: [TOOLS], what: "Items that find no room in the bar go into a menu at its end" },
        ],
        root: obj! {
            name: "window-bar",
            source: "measured",
            style: obj! { direction: "column", alignItems: "stretch", width: "fill" },
            parts: [head, obj! { name: "content", style: stretched(), slot: "content" }],
        },
    })
}

/// A window: its bar, once something stands in it, over its content.
pub(super) fn window() -> F {
    let in_bar = [
        "title",
        "subtitle",
        "leading",
        "preceding",
        "center",
        "following",
        "toolbar",
        "accessory",
        "below",
    ];
    let any = format!("slot:{}", in_bar.join("|"));
    let slots = F::object(in_bar.map(|slot| (slot, text(slot))));
    let shared = arr![
        Each(BAR_STYLES),
        "clear-titlebar",
        "full-size-content",
        "titled",
        Each(DOES),
    ];
    let bar = obj! { kind: PLAIN, slots: slots, inherit: ["inactive"], shared: shared };
    let over = obj! { position: "absolute", left: 0, right: 0, top: 0 };
    obj! {
        source: "window",
        open: [
            note("The shadow and the round corners of the window, which the window server draws"),
            obj! { if: [format!("!{any}")], what: "The title bar and its buttons" },
        ],
        root: obj! {
            name: "window",
            style: obj! { position: "relative", direction: "column", background: "$window", color: "$label" },
            parts: [
                obj! {
                    name: "bar",
                    only: [&any],
                    style: obj! { direction: "column", alignSelf: "stretch" },
                    when: [rule(["has:full-size-content"], over)],
                    parts: [obj! { name: "bar-parts", use: bar }],
                },
                obj! { name: "content", style: obj! { direction: "column" }, slot: "content" },
            ],
        },
    }
}

/// The items of a toolbar on their own, at the trailing end of its width.
pub(super) fn toolbar(f: &Facts) -> Read<F> {
    let tall = height_of(f, &bar("icon"))?;
    let style =
        items_style(obj! { width: "fill", justifyContent: "end", paddingX: 8, minHeight: tall });
    let own = |name: &str| {
        let more = match name {
            "preference" => obj! { padding: 0, justifyContent: "center" },
            "expanded" => obj! { padding: 0, justifyContent: "start" },
            _ => obj! {},
        };
        Ok(obj! { _: gap_of(f, name)?, minHeight: 0, _: more })
    };
    let start = icon_of(f, "unified-untitled")?.x;
    let content = obj! {
        name: "content",
        style: obj! { gap: 8, alignItems: "start" },
        when: per_style(&[], |name| gap_of(f, name))?,
        slot: "content",
    };
    Ok(obj! {
        source: "toolbar",
        hands: STYLE_NUMBERS,
        root: obj! {
            name: "items",
            source: "measured",
            style: style,
            when: arr![
                Each(per_style(&[], own)?),
                rule(["has:untitled", IN_ONE_ROW], obj! { justifyContent: "start", paddingStart: start }),
                rule(["has:untitled", "has:compact"], compact_start(f, "compact-untitled")?),
            ],
            parts: [content],
        },
    })
}
