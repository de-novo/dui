//! The navigation bar and the toolbar of iOS 26: a title and buttons on capsules of glass. The
//! places are UIKit's answers for the capsules, pictures and labels; the colors come from the
//! host's pictures.
use super::*;

const NAV: &str = "navigation-bar";
const LARGE: &str = "navigation-bar.large";
/// The number that tells a button it stands in a navigation bar.
const IN_BAR: &str = "has:navigation";
/// The bar with a prominent button, and which of its capsules that is.
const DONE: (&str, u8) = ("navigation-bar.prominent", 2);
/// The image of an application behind a button, on the glass (ios-panels-host/Bars.swift): how far
/// its ends stand from those of the capsule.
const BACK_GROUND: (i32, i32) = (9, 13);
const BUTTON_GROUND: i32 = 13;

fn example(name: &str) -> String {
    if name.is_empty() {
        NAV.to_owned()
    } else {
        format!("{NAV}.{name}")
    }
}
fn glasses(f: &Facts, name: &str) -> Read<Vec<Rect>> {
    f.parts(&example(name))?
        .at("glass")
        .items()
        .iter()
        .map(F::rect)
        .collect()
}
fn glass_at(f: &Facts, name: &str, at: usize) -> Read<Rect> {
    glasses(f, name)?
        .get(at)
        .copied()
        .ok_or_else(|| format!("{name} has no glass {at}"))
}
/// The label with these words and, when a bar has two, with this font size.
fn words(f: &Facts, name: &str, content: &str, size: Option<f64>) -> Read<Label> {
    let sized =
        |one: &F| size.is_none_or(|size| one.at("font").at("pointSize").number() == Some(size));
    let labels = f.parts(&example(name))?.at("labels").items();
    let found = labels
        .iter()
        .find(|one| one.string("text") == Some(content) && sized(one));
    Label::of(found.ok_or_else(|| format!("{name} has no label {content}"))?)
}

/// The light along the edge of a capsule of glass.
fn light(f: &Facts, token: &str, id: &str, at: u8) -> Read<F> {
    let (edge, fill) = (
        pair(f, id, &format!("edge.{at}"))?,
        pair(f, id, &format!("fill.{at}"))?,
    );
    glass_edge(f, &format!("{token}Light"), &edge, &fill)
}
/// The measured fill of a capsule of glass.
fn fill(f: &Facts, token: &str, id: &str, at: u8) -> Read<F> {
    Ok(obj! { background: f.color(&format!("{token}Fill"), id, &format!("fill.{at}"))? })
}
fn glass(f: &Facts) -> Read<F> {
    Ok(obj! { _: fill(f, "bar", NAV, 0)?, _: light(f, "bar", NAV, 0)? })
}

/// The room between two capsules, and before the first one.
struct Room {
    side: f64,
    between: f64,
    height: f64,
}
fn room(f: &Facts) -> Read<Room> {
    let first = glass_at(f, "", 0)?;
    let (second, third) = (glass_at(f, "group", 1)?, glass_at(f, "group", 2)?);
    Ok(Room {
        side: first.x,
        between: round(third.x - second.right()),
        height: first.height,
    })
}

/// The arrow in a disc after a title that opens a menu.
fn title_menu(f: &Facts) -> Read<F> {
    let id = &example("menu");
    let disc = f.parts(id)?.at("pictures").nth(0)?.rect()?;
    let arrow = f.probe(id, "arrow")?;
    let title = words(f, "menu", "Title", None)?.frame;
    let style = obj! {
        position: "relative", width: disc.width, height: disc.height, marginStart: round(disc.x - title.right()),
        borderRadius: disc.height / 2., background: f.color_of("barMenu", id, "menu")?,
    };
    let mark = placed(
        f,
        "bar-menu-arrow",
        &arrow,
        mark(&arrow, "chevron", "down")?,
        disc,
    )?;
    let mark = with_style(
        mark,
        obj! { color: f.color_of("barMenuArrow", id, "arrow")? },
    );
    Ok(obj! { name: "menu", only: ["has:menu"], style: style, parts: [mark] })
}

/// The words of a button of a navigation bar, which an inactive window dims more than its
/// picture. A toolbar leaves both as they are.
fn word_color(f: &Facts) -> Read<String> {
    f.color_over("barWord", NAV, "words.0", &pair(f, NAV, "fill.0")?)
}
fn button_color(f: &Facts) -> Read<String> {
    f.color_over("barButton", NAV, "words.1", &pair(f, NAV, "fill.1")?)
}

fn behind(place: F) -> F {
    obj! { name: "background", style: obj! { position: "absolute", top: 0, bottom: 0, _: place }, slot: "background" }
}
/// What stands on glass takes color from it, unless the application gave it one of its own
/// (`navigation-bar-color`, `navigation-bar-image`: a bar button on a blue and on a red bar).
/// In a window that is not the active one the glass is flat, and what stands on it has the dimmed
/// color of the look.
fn on_glass(only: Option<&str>) -> F {
    let style = obj! { contentVibrancy: "glass-label", surfaceMaterialSystem: "ios" };
    rule(arr!["!styled:color", "!disabled", "!inactive", only], style)
}

/// The button that goes back: an arrow on glass and, when it names the page, the name.
pub(super) fn back_button(f: &Facts) -> Read<F> {
    let Room { height, .. } = room(f)?;
    let text = words(f, "back-text", "Home", None)?;
    let (alone, wide) = (glass_at(f, "back", 0)?, glass_at(f, "back-text", 0)?);
    let (arrow, beside) = (
        f.probe(&example("back"), "words.0")?,
        f.place(&example("back-text"), "words.0")?,
    );
    let shown = placed(
        f,
        "bar-back",
        &arrow,
        mark(&arrow, "sideChevron", "left")?,
        alone,
    )?;
    let own = shown.at("style");
    let sizes = obj! { width: own.at("width"), height: own.at("height"), marginTop: own.at("top") };
    let style = obj! {
        position: "relative", height: height, minWidth: height, borderRadius: height / 2., alignItems: "start", shrink: 0,
        paddingStart: own.at("left"), _: glass(f)?, _: text.font()?, color: button_color(f)?,
    };
    let sides = obj! { paddingStart: round(beside.x - wide.x), paddingEnd: round(wide.right() - text.frame.right()) };
    let name = obj! {
        whiteSpace: "nowrap", lineHeight: text.frame.height, marginTop: text.frame.y,
        marginStart: round(text.frame.x - beside.x - arrow.n("width")?), color: word_color(f)?,
    };
    let root = obj! {
        name: "capsule",
        source: "measured",
        style: style,
        when: [
            rule(["slot:label"], sides),
            // iOS puts the picture of the application in the middle, and one beside a name nearer to
            // it than its own arrow (ios-panels-host/Bars.swift).
            rule(["slot:icon", "!slot:label"], obj! { paddingStart: 0, justifyContent: "center" }),
        ],
        parts: [
            behind(obj! { left: BACK_GROUND.0, right: BACK_GROUND.1, alignItems: "center" }),
            obj! { _: shown, only: ["!slot:icon"], style: sizes, when: [on_glass(None)] },
            obj! { name: "icon", style: obj! { alignSelf: "center" }, slot: "icon" },
            obj! { name: "label", style: name, when: [on_glass(None)], slot: "label" },
        ],
    };
    Ok(obj! { source: "navigation", open: [note(GLASS)], root: root })
}

/// The title and the subtitle under it. They stand in the middle of the bar, or after the
/// buttons at its start.
fn titles(f: &Facts, name: &str, only: &str, style: F, after: Option<f64>) -> Read<F> {
    let title = words(f, "", "Title", None)?;
    let (small, subtitle) = (
        words(f, "subtitle", "Title", None)?,
        words(f, "subtitle", "Subtitle", None)?,
    );
    let line = |one: &Label| obj! { whiteSpace: "nowrap", lineHeight: one.frame.height };
    let typed = |one: &Label| Ok::<_, String>(obj! { _: line(one), _: one.typed(f, "barTitle")? });
    let first = obj! { name: "title", style: typed(&title)?, when: [rule(["slot:subtitle"], typed(&small)?)], slot: "title" };
    let under = obj! {
        _: line(&subtitle), fontSize: subtitle.size()?, color: subtitle.ink(f, "barSubtitle")?,
        marginTop: round(subtitle.frame.y - small.frame.bottom()),
    };
    let beside = after.filter(|after| *after != 0.);
    Ok(obj! {
        name: name,
        only: ["!variant:large", "!variant:inline-large", "slot:title|subtitle", only],
        style: obj! { direction: "column", marginTop: title.frame.y, _: style },
        when: arr![
            rule(["slot:subtitle"], obj! { marginTop: small.frame.y }),
            beside.map(|after| rule(["slot:leading"], obj! { marginStart: after })),
        ],
        parts: [
            obj! { name: "title-line", style: obj! { alignItems: "center" }, parts: [first, title_menu(f)?] },
            obj! { name: "subtitle", style: under, slot: "subtitle" },
        ],
    })
}

/// A large title in the row of the buttons, at its start. It is darker than the color its label
/// names.
fn large_in_row(f: &Facts) -> Read<F> {
    let title = words(f, "inline-large", "Title", Some(34.))?;
    let first = obj! {
        whiteSpace: "nowrap", lineHeight: title.frame.height, _: title.font()?,
        color: f.color_of("barTitleInRow", &example("inline-large"), "ink.Title")?,
    };
    let second = words(f, "large.subtitle", "Subtitle", None)?.typed(f, "barSubtitle")?;
    Ok(obj! {
        name: "titles-large",
        only: ["variant:inline-large", "slot:title|subtitle"],
        style: obj! { direction: "column", marginTop: title.frame.y },
        parts: [obj! { name: "title", style: first, slot: "title" }, line("subtitle", second)],
    })
}

/// The title of a page that is not scrolled, on a line of its own under the buttons.
fn large_title(f: &Facts) -> Read<F> {
    let alone = words(f, "large", "Title", Some(34.))?;
    let title = words(f, "large.subtitle", "Title", Some(34.))?;
    let subtitle = words(f, "large.subtitle", "Subtitle", None)?;
    let bar = f.frame(NAV)?.height;
    let bottom = |id: &str, one: &Label| {
        Ok::<_, String>(round(f.frame(id)?.height - one.frame.y - one.frame.height))
    };
    let style = obj! {
        direction: "column", paddingX: alone.frame.x, paddingTop: round(alone.frame.y - bar), paddingBottom: bottom(LARGE, &alone)?,
    };
    let both = obj! { paddingTop: round(title.frame.y - bar), paddingBottom: bottom(&example("large.subtitle"), &subtitle)? };
    let first = obj! { lineHeight: alone.frame.height, _: alone.typed(f, "barTitle")? };
    let second = obj! {
        lineHeight: subtitle.frame.height, _: subtitle.typed(f, "barSubtitle")?,
        marginTop: round(subtitle.frame.y - title.frame.y - title.frame.height),
    };
    Ok(obj! {
        name: "large",
        only: ["variant:large", "slot:title|subtitle"],
        style: style,
        when: [rule(["slot:subtitle"], both)],
        parts: [line("title", first), line("subtitle", second)],
    })
}

/// The button with three dots, where the bar puts what has no room of its own.
fn overflow(f: &Facts, name: &str, only: &[&str]) -> Read<F> {
    let frame = glass_at(f, "overflow", 0)?;
    let dots = f.place(&example("overflow"), "words.0")?;
    let size = dots.height;
    let step = (dots.width - size) / 2.;
    let dot = |at: i32| {
        let start = if at > 0 { round(step - size) } else { 0. };
        let style = obj! { width: size, height: size, borderRadius: size / 2., marginStart: start, background: "$barButton" };
        obj! { name: format!("dot-{at}"), style: style }
    };
    let style = obj! { _: size_of(frame), borderRadius: frame.height / 2., alignItems: "center", justifyContent: "center", _: glass(f)? };
    Ok(obj! { name: name, only: only.to_vec(), style: style, parts: [0, 1, 2].map(dot) })
}

pub(super) fn navigation_bar(f: &Facts) -> Read<F> {
    let Room {
        side,
        between,
        height,
    } = room(f)?;
    let prompt = words(f, "prompt", "Prompt", None)?;
    let lead = glass_at(f, "leading", 0)?;
    let after = round(words(f, "leading", "Title", None)?.frame.x - lead.right());
    let center = obj! { position: "absolute", left: 0, right: 0, top: 0 };
    let color = button_color(f)?;
    let gap = obj! { gap: between, height: height };
    let prompted = obj! {
        justifyContent: "center", paddingTop: prompt.frame.y, height: glass_at(f, "prompt", 0)?.y, whiteSpace: "nowrap",
        _: prompt.typed(f, "barTitle")?, lineHeight: prompt.frame.height,
    };
    let row = obj! { position: "relative", width: "fill", color: color, height: f.frame(NAV)?.height, alignItems: "start", paddingX: side };
    let own = obj! { _: center, justifyContent: "center", height: height };
    let large = obj! { _: center, justifyContent: "center", alignItems: "center", height: height };
    let parts = arr![
        titles(
            f,
            "titles",
            "!has:titleFirst",
            obj! { _: center, alignItems: "center" },
            None
        )?,
        obj! { name: "center", only: ["has:titleFirst"], style: own, slot: "center" },
        obj! { name: "center-large", only: ["variant:large"], style: large, slot: "center" },
        obj! { name: "leading", style: &gap, slot: "leading" },
        titles(
            f,
            "titles-first",
            "has:titleFirst",
            obj! { alignItems: "start" },
            Some(after)
        )?,
        large_in_row(f)?,
        obj! { name: "space", style: obj! { grow: 1 } },
        obj! {
            name: "trailing",
            style: &gap,
            parts: [
                obj! { name: "items", style: &gap, slot: "trailing" },
                overflow(f, "overflow", &["has:overflow"])?,
                overflow(f, "more", &["!has:overflow", "slot:center", "!has:titleFirst", "!variant:large"])?,
            ],
        },
    ];
    let root = obj! {
        name: "bar",
        source: "measured",
        style: obj! { width: "fill", direction: "column" },
        parts: [
            obj! { name: "prompt", style: prompted, slot: "prompt" },
            obj! { name: "row", only: ["slot:title|subtitle|leading|trailing|center|prompt"], style: row, parts: parts },
            large_title(f)?,
            obj! { name: "content", style: obj! { direction: "column", grow: 1 }, slot: "content" },
        ],
    };
    Ok(obj! {
        source: "navigation",
        plain: ["inline"],
        hands: ["number:navigation=1"],
        open: [
            note(GLASS),
            unmeasured("Where the title goes when the buttons leave it no room in the middle", &[]),
            unmeasured("Where a large title in the row of the buttons stands beside buttons at its start, and the place of its subtitle", &["variant:inline-large", "slot:leading|subtitle"]),
            obj! { if: ["slot:subtitle", "!variant:large"], what: "The font of the subtitle, which UIKit draws narrower than the system font of its size" },
            obj! { if: ["slot:center", "!has:titleFirst", "!variant:large"], what: "The items for the middle of the bar are behind its button with three dots, as in the navigator style" },
        ],
        root: root,
    })
}

/// The bar at the bottom of a page. UIKit gives no frames for its glass: the pictures and texts
/// in it say where it starts.
pub(super) fn toolbar(f: &Facts) -> Read<F> {
    let Room {
        between, height, ..
    } = room(f)?;
    let picture = f.parts(NAV)?.at("pictures").nth(0)?.rect()?;
    let first = f.parts("toolbar")?.at("pictures").nth(0)?.rect()?;
    let style = obj! {
        width: "fill", height: height, color: f.color("toolbarButton", "toolbar", "icon.0")?, alignItems: "center",
        justifyContent: "center", paddingX: round(first.x - (picture.x - glass_at(f, "", 1)?.x)), gap: between,
    };
    let content = obj! { name: "content", style: obj! { gap: between, grow: 1, justifyContent: "center" }, slot: "content" };
    Ok(
        obj! { source: "navigation", root: obj! { name: "bar", source: "measured", style: style, parts: [content] } },
    )
}

/// A badge at the corner of a button, as wide as its text needs.
fn badge(f: &Facts) -> Read<F> {
    let id = &example("badge");
    let number = words(f, "badge", "3", None)?;
    let capsule = glass_at(f, "badge", 1)?;
    let dot = f.place(&example("dot"), "dot.0")?;
    let pad = round(number.frame.x - f.place(id, "badge")?.x);
    let style = obj! {
        position: "absolute", top: dot.y, right: round(capsule.right() - number.frame.right() - pad), height: dot.height,
        minWidth: dot.width, paddingX: pad, borderRadius: dot.height / 2., alignItems: "center", justifyContent: "center",
        _: number.typed(f, "barBadgeText")?, color: "#ffffff", lineHeight: number.frame.height,
        background: f.color_of("barBadge", id, "badge")?,
    };
    Ok(obj! { name: "badge", only: ["slot:badge"], style: style, slot: "badge" })
}

pub(super) fn toolbar_button(f: &Facts) -> Read<F> {
    let Room { height, .. } = room(f)?;
    let text = words(f, "", "Left", None)?;
    let (frame, wide, group) = (
        glass_at(f, "", 0)?,
        glass_at(f, "prominent", 0)?,
        glass_at(f, "center", 0)?,
    );
    let picture = f.parts(DONE.0)?.at("pictures").nth(0)?.rect()?;
    let style = obj! {
        position: "relative", height: height, minWidth: height, paddingX: round(picture.x - wide.x), borderRadius: height / 2.,
        alignItems: "center", justifyContent: "center", shrink: 0, _: fill(f, "bar", NAV, 0)?, _: text.font()?,
    };
    let disabled = &example("disabled");
    let color = |color: String| obj! { color: color };
    let prominent = obj! {
        _: fill(f, "barProminent", DONE.0, DONE.1)?, color: f.color("barProminentText", "toolbar.mixed", "icon.2")?,
        fontWeight: words(f, "prominent", "Done", None)?.weight()?,
    };
    let when = [
        rule(
            ["slot:label"],
            obj! { paddingX: round(text.frame.x - frame.x) },
        ),
        rule(["slot:label", IN_BAR], color(word_color(f)?)),
        rule(
            ["disabled"],
            color(f.color_over(
                "barDisabled",
                disabled,
                "words.0",
                &pair(f, disabled, "fill.0")?,
            )?),
        ),
        // The words of a button that is disabled are fainter than its picture.
        rule(
            ["disabled", "slot:label", IN_BAR],
            color(f.color_of("barWordDisabled", disabled, "ink.Off")?),
        ),
        rule(["variant:prominent"], prominent),
        // In an active window what stands on a prominent button is as on one of a toolbar; an
        // inactive window dims it here only.
        rule(
            ["variant:prominent", IN_BAR],
            color(f.color("barProminentWord", DONE.0, "icon.1")?),
        ),
        rule(["variant:shared|bare"], obj! { background: "#00000000" }),
        rule(
            ["variant:bare"],
            color(f.color("barBare", &example("bare"), "icon.0")?),
        ),
        rule(
            ["variant:shared", "slot:label"],
            obj! { paddingX: round(words(f, "center", "Center", None)?.frame.x - group.x) },
        ),
        rule(["slot:background"], obj! { paddingX: BUTTON_GROUND }),
    ];
    let lit = || on_glass(Some("!variant:prominent|bare"));
    let middle =
        obj! { position: "absolute", inset: 0, alignItems: "center", justifyContent: "center" };
    let parts = [
        // The image keeps its size, and the words stand in its middle.
        obj! { name: "background", slot: "background" },
        obj! { name: "icon", when: [lit()], slot: "icon" },
        obj! { name: "label", style: obj! { whiteSpace: "nowrap", lineHeight: text.frame.height }, when: [lit(), rule(["slot:background"], middle)], slot: "label" },
        obj! { name: "content", slot: "content" },
        // Apart from the capsule, so that it does not shine on the badge.
        obj! {
            name: "light",
            only: ["!variant:shared|bare"],
            style: obj! { inset: 0, borderRadius: height / 2., _: light(f, "bar", NAV, 0)? },
            when: [rule(["variant:prominent"], light(f, "barProminent", DONE.0, DONE.1)?)],
        },
        badge(f)?,
    ];
    Ok(obj! {
        source: "navigation",
        open: [
            note(GLASS),
            obj! { if: ["slot:badge"], what: "UIKit moves a badge by up to a point with the width of its text" },
            obj! { if: ["slot:content"], what: "A view of the application on the glass, which gives it its own size" },
            obj! { if: ["slot:background"], what: "The image behind words that are wider than it, and behind a picture" },
        ],
        root: obj! { name: "capsule", source: "measured", style: style, when: when, parts: parts },
    })
}
