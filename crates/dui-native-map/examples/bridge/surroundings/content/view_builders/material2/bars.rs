//! Bars at the edges of a page, tabs and the drawer.
use super::*;

/// How opaque the ripple of a bar is on its ground: a pressed place less than one with the focus.
fn quiet() -> Outcome {
    Ok(spread(on_surface()?, js!({ pressed: 0.08 })))
}
/// The same on a bar in the accent color.
fn colored() -> Js {
    js!({ hovered: 0.08, pressed: 0.16, focused: 0.24 })
}
/// When a bar is in the accent color: always, or outside the dark alone. In the dark a
/// `primary-surface` bar is a plain one.
fn accents(states: &[&str]) -> [Js; 2] {
    [
        &["variant:primary"][..],
        &["variant:primary-surface", "!scheme:dark"],
    ]
    .map(|when| {
        let conditions = array();
        for one in when.iter().chain(states) {
            append(conditions, text(one))
        }
        conditions
    })
}
fn accented(style: Js, states: &[&str]) -> Js {
    list(&accents(states).map(|when| rule(when, style)))
}

/// Columns of one width, whatever they hold.
fn columns() -> Js {
    js!({
        display: "grid",
        gridAutoFlow: "column",
        gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] },
    })
}
fn items(style: Js) -> Js {
    js!({
        name: "item",
        repeat: "slot:content",
        slot: "item",
        style: (spread(js!({ grow: 1, shrink: 1, minWidth: 0 }), style)),
    })
}

/// Bars have no color of their own; what stands around them gives it.
pub(super) fn navigation_bar(from: Js, facts: Facts) -> Outcome {
    let id = "navigation-bar";
    let led = "navigation-bar-leading";
    let surface = "navigation-bar.surface-subtitle";
    let accent = "navigation-bar.primary-subtitle";
    let alone = need(facts.frame(id, 0)?, "x");
    let back = facts.view(led, "AppCompatImageButton", 0)?;
    let newer = from.need("newer").need(id);
    let base = extended(newer, |_, root| {
        let bar = facts.size(id)?;
        let style = js!({
            alignItems: "center",
            minHeight: (need(bar, "height")),
            width: "fill",
            color: (facts.ink(id, "$textPrimary", 0)?),
        });
        put(root, "style", style);
        facts.ink(accent, "$onPrimary", 0)?;
        let plain = on!(["variant:surface|primary-surface"], {
            background: (facts.paint(surface, "fill", "$surface")?),
            color: (facts.ink(surface, "$onSurface/0.87", 0)?),
        });
        let ground = js!({
            background: "$primary",
            color: "$onPrimary",
            elevation: (facts.elevation(accent)?),
        });
        put(root, "when", joined(&[js!([plain]), accented(ground, &[])]));
        let place = js!({ minWidth: (need(back, "width")), height: (need(back, "height")) });
        restyled(named(root, "leading")?, place);
        let titles = named(root, "titles")?;
        put(titles.need("style"), "paddingStart", alone);
        let centered = on!(["variant:centered"], { alignItems: "center" });
        put(titles, "when", js!([centered]));
        shared("menu-actions", "withOwnView", &[root])?;
        let subtitle = named(root, "subtitle")?;
        let below = facts.ink("navigation-bar-subtitle", "$textSecondary", 1)?;
        put(subtitle.need("style"), "color", below);
        let when = change(subtitle, "when");
        append(
            when,
            on!(["variant:surface|primary-surface"], {
                color: (facts.ink(surface, "$onSurface/0.6", 1)?),
            }),
        );
        let faint = js!({ color: (facts.ink(accent, "$onPrimary/0.6", 1)?) });
        extend_array(when, accented(faint, &[]));
        let actions = named(root, "actions")?;
        put(actions.need("style"), "color", text("$textSecondary"));
        let inked = accented(js!({ color: "$onPrimary" }), &[]);
        extend_array(change(actions, "when"), inked);
        Ok(())
    })?;
    let insets = js!({
        titles: "titles",
        property: "paddingStart",
        lead: (need(back, "width")),
        navigation: (need(facts.frame(led, 0)?, "x")),
    });
    shared("toolbar-insets", "withInsets", &[base, insets])
}

pub(super) fn tab_bar(facts: Facts) -> Outcome {
    let style = js!({
        height: (need(facts.size("tab-bar")?, "height")),
        width: "fill",
        background: "$bar",
        elevation: (facts.elevation("tab-bar")?),
    });
    let ground = js!({ background: (facts.paint("tab-bar.primary", "fill", "$primary")?) });
    Ok(js!({ root: {
        name: "bar",
        style: (spread(style, columns())),
        when: (accented(ground, &[])),
        parts: [(items(js!({ justifyContent: "center" })))],
    } }))
}

/// The layers of a place: in the accent color once it is chosen, and in the color that stands on
/// a bar in the accent color.
fn tinted() -> Outcome {
    let states = layers("$onSurface", quiet()?, js!({ borderRadius: 0 }))?;
    for when in accents(&[]) {
        recolored(states, when, "$onPrimary", colored())?;
    }
    for one in entries(states) {
        let color = string_value(one.need("style").need("background"));
        let color = color.replacen("onSurface", "primary", 1);
        let chosen = on!(["selected"], { background: color });
        put(one, "when", joined(&[js!([chosen]), one.need("when")]))
    }
    Ok(states)
}

/// Where a place of a bar has its picture and its name.
struct Place {
    height: Js,
    top: Js,
    gap: f64,
    line: Js,
    width: Js,
}
/// A place of a bar: its picture over its name, both in the accent color once it is chosen.
fn place(facts: Facts, id: &str, at: Place) -> Outcome {
    let plain = facts.ink(id, "$onSurface/0.6", 1)?;
    let chosen = facts.ink(id, "$primary", 0)?;
    let words = label("label", "bodySmall", spread(at.line, own_view()?))?;
    let weight = need(need(facts.label(id, 0)?, "font"), "weight");
    put(
        words,
        "when",
        js!([(on!(["selected"], { fontWeight: weight }))]),
    );
    let colored = format!("{id}.primary");
    let quiet = js!({ color: (facts.ink(&colored, "$onPrimary/0.6", 1)?) });
    let current = js!({ color: (facts.ink(&colored, "$onPrimary", 0)?) });
    let when = joined(&[
        js!([(on!(["selected"], { color: chosen }))]),
        accented(quiet, &[]),
        accented(current, &["selected"]),
        js!([(on!(["disabled"], { color: "$onSurface/0.38" }))]),
    ]);
    let parts = joined(&[
        tinted()?,
        js!([(icon(24, "icon")?), (icon(24, "content")?), words]),
    ]);
    Ok(js!({ root: {
        name: "item",
        style: {
            direction: "column",
            alignItems: "center",
            height: (at.height),
            width: (at.width),
            paddingTop: (at.top),
            gap: (at.gap),
            color: plain,
        },
        when: when,
        parts: parts,
    } }))
}

pub(super) fn tab_bar_item(facts: Facts) -> Outcome {
    let id = "tab-bar";
    let view = facts.view(id, "BottomNavigationItemView", 0)?;
    let picture = facts.view(id, "AppCompatImageView", 0)?;
    let words = facts.view(id, "MaterialTextView", 0)?;
    let at = Place {
        height: need(view, "height"),
        top: need(picture, "y"),
        gap: number(words, "y") - number(picture, "y") - number(picture, "height"),
        line: js!({ lineHeight: (need(words, "height")), fontExtentPadding: "none" }),
        width: NONE,
    };
    place(facts, id, at)
}

pub(super) fn rail(facts: Facts) -> Outcome {
    let id = "navigation-rail";
    let style = js!({
        direction: "column",
        alignItems: "center",
        width: (need(facts.size(id)?, "width")),
        height: "fill",
        background: "$bar",
        elevation: (facts.elevation(id)?),
        paddingY: (need(facts.view(id, "NavigationRailMenuView", 0)?, "y")),
    });
    let ground = js!({ background: (facts.paint("navigation-rail.primary", "fill", "$primary")?) });
    Ok(js!({ root: {
        name: "rail",
        style: style,
        when: (accented(ground, &[])),
        parts: [
            { name: "header", slot: "header" },
            {
                name: "items",
                style: { direction: "column", alignItems: "stretch", width: "fill" },
                slot: "content",
            },
        ],
    } }))
}

pub(super) fn rail_item(facts: Facts) -> Outcome {
    let id = "navigation-rail";
    let view = facts.view(id, "NavigationRailItemView", 0)?;
    let picture = facts.view(id, "AppCompatImageView", 0)?;
    let words = facts.view(id, "MaterialTextView", 0)?;
    let at = Place {
        top: numeric(number(picture, "y") - number(view, "y")),
        height: need(view, "height"),
        gap: number(words, "y") - number(picture, "y") - number(picture, "height"),
        line: fresh(),
        width: need(view, "width"),
    };
    place(facts, id, at)
}

const DRAWER: &str = "navigation-drawer.permanent";
/// The drawer of a page stands high over it; one that stays beside it has no shadow.
pub(super) fn drawer(facts: Facts) -> Outcome {
    let style = js!({
        direction: "column",
        width: 280,
        height: "fill",
        background: "$sheet",
        color: (facts.ink(DRAWER, "$onSurface", 1)?),
        paddingY: (need(facts.view(DRAWER, "NavigationMenuItemView", 0)?, "y")),
        elevation: (facts.elevation(DRAWER)?),
    });
    Ok(js!({ root: {
        name: "drawer",
        style: style,
        when: [(on!(["variant:permanent|standard"], { elevation: 0 }))],
        parts: [
            {
                name: "headline",
                type: "titleSmall",
                style: { paddingX: 16, paddingY: 12 },
                slot: "title",
            },
            { name: "items", style: { direction: "column" }, slot: "content" },
        ],
    } }))
}

/// The ground of the chosen place stands apart from the edges of its row.
pub(super) fn drawer_item(facts: Facts) -> Outcome {
    let row = facts.view(DRAWER, "NavigationMenuItemView", 0)?;
    let words = facts.label(DRAWER, 0)?;
    let chosen = at(facts.probe(DRAWER, "chosen")?, 1);
    let start = as_number(at(chosen, 0)) - number(row, "y");
    let length = at(chosen, 1);
    facts.paint(DRAWER, "chosen.1.2", "$primary/0.12 over $sheet")?;
    let side = at(at(facts.probe(DRAWER, "row")?, 1), 0);
    let ground = js!({ left: side, right: side, top: start, height: length, borderRadius: 4 });
    let absolute = || js!({ position: "absolute" });
    let states = layers("$onSurface", quiet()?, ground)?;
    for one in entries(states) {
        remove(one.need("style"), "inset")?;
        put(one, "style", spread(absolute(), one.need("style")))
    }
    let title = label("label", "titleSmall", js!({ grow: 1 }))?;
    let weight = need(need(words, "font"), "weight");
    put(
        title,
        "when",
        js!([(on!(["selected"], { fontWeight: weight }))]),
    );
    let style = js!({
        alignItems: "center",
        height: (need(row, "height")),
        width: "fill",
        paddingX: (need(facts.view(DRAWER, "AppCompatCheckedTextView", 0)?, "x")),
        gap: 14,
    });
    let when = js!([
        (on!(["selected"], { color: (facts.ink(DRAWER, "$primary", 0)?) })),
        (on!(["disabled"], { color: "$onSurface/0.38" })),
    ]);
    let ground = spread(
        spread(absolute(), ground),
        js!({ background: "$primary/0.12" }),
    );
    let parts = joined(&[
        js!([{ name: "ground", only: ["selected"], style: ground }]),
        states,
        js!([
            (icon(24, "icon")?),
            title,
            (label("content", "titleSmall", js!({ grow: 1 }))?),
            { name: "badge", type: "titleSmall", slot: "badge" },
        ]),
    ]);
    Ok(js!({ root: { name: "item", style: style, when: when, parts: parts } }))
}

/// A colored strip has the accent color as its ground.
pub(super) fn tab_strip() -> Outcome {
    let style = js!({ width: "fill", background: "$surface" });
    Ok(js!({ root: {
        name: "strip",
        style: (spread(style, columns())),
        when: (accented(js!({ background: "$primary" }), &[])),
        parts: [(items(js!({ direction: "column" })))],
    } }))
}

pub(super) fn tab(facts: Facts) -> Outcome {
    let (id, tall, primary) = ("tab-strip", "tab-strip-icons", "tab-strip.primary");
    let picture = facts.image(tall, "AppCompatImageView")?;
    let words = facts.frame(tall, 0)?;
    let states = tinted()?;
    let mark = at(facts.probe(id, "column")?, 1);
    let (start, length) = (at(mark, 0), at(mark, 1));
    let end = as_number(start) + as_number(length);
    if end != number(facts.size(id)?, "height") {
        return fail("the mark is not below");
    }
    let style = js!({
        direction: "column",
        alignItems: "center",
        justifyContent: "center",
        height: (need(facts.size(id)?, "height")),
        width: "fill",
        paddingX: 12,
        gap: (number(words, "y") - number(picture, "y") - number(picture, "height")),
        color: (facts.ink(id, "$onSurface/0.6", 1)?),
    });
    let plain = js!([
        (on!(["slot:icon", "slot:label"], { height: (need(facts.size(tall)?, "height")) })),
        (on!(["selected"], { color: (facts.ink(id, "$primary", 0)?) })),
    ]);
    let quiet = js!({ color: (facts.ink(primary, "$onPrimary/0.6", 1)?) });
    let current = js!({ color: (facts.ink(primary, "$onPrimary", 0)?) });
    let when = joined(&[
        plain,
        accented(quiet, &[]),
        accented(current, &["selected"]),
        js!([(on!(["disabled"], { color: "$onSurface/0.38" }))]),
    ]);
    let indicator = js!({
        name: "indicator",
        only: ["selected"],
        style: {
            position: "absolute",
            bottom: 0,
            left: 0,
            right: 0,
            height: length,
            background: "$primary",
        },
        when: (accented(js!({ background: "$onPrimary" }), &[])),
    });
    let parts = joined(&[
        states,
        js!([
            (icon(24, "icon")?),
            (label("label", "labelLarge", own_view()?)?),
            (label("content", "labelLarge", own_view()?)?),
            indicator,
        ]),
    ]);
    Ok(
        js!({ root: { name: "container", type: "labelLarge", style: style, when: when, parts: parts } }),
    )
}

/// The cut around a round button, whose middle stands on the edge of the bar.
fn cut() -> Outcome {
    shared("bar-cut", "cutFor", &[js!({ size: 56, room: 5, edge: 8 })])
}
pub(super) fn cut_glyph() -> Outcome {
    shared("bar-cut", "cutGlyph", &[cut()?])
}

/// The bar below a page: a button at its start and its actions at its end.
pub(super) fn toolbar(from: Js, facts: Facts) -> Outcome {
    let id = "toolbar.bottom";
    let button = facts.view(id, "AppCompatImageButton", 0)?;
    let accent = facts.paint("toolbar.bottom-primary", "fill", "$primary")?;
    let colored = "variant:bottom-primary";
    let surface = "variant:bottom-primary-surface";
    let centered = || js!({ alignItems: "center" });
    let style = js!({
        alignItems: "center",
        minHeight: (need(facts.size(id)?, "height")),
        width: "fill",
        color: "$textSecondary",
    });
    let cut = cut()?;
    // The bar stands 8dp over the page: how far its own shadow reaches and lies below it.
    let shadow = js!({ reach: 6, down: 2 });
    let bars = js!(["variant:bottom|bottom-primary|bottom-primary-surface"]);
    let ground = facts.paint(id, "fill", "$bar")?;
    let others = js!([[[colored], accent], [[surface, "!scheme:dark"], accent]]);
    let leading = js!({
        name: "leading",
        only: ["slot:leading"],
        style: {
            alignItems: "center",
            justifyContent: "center",
            minWidth: (need(button, "width")),
        },
        slot: "leading",
    });
    let parts = joined(&[
        js!([(shared("bar-cut", "barShadow", &[shadow, cut, bars])?)]),
        shared(
            "bar-cut",
            "barGround",
            &[ground, others, cut, text("barCut"), array()],
        )?,
        js!([
            leading,
            { name: "items", style: { alignItems: "center", grow: 1 }, slot: "content" },
            (shared("bar-cut", "beforeActions", &[js!(["!slot:content"])])?),
            { name: "actions", style: (centered()), slot: "actions" },
            { name: "action", slot: "action" },
            (shared("bar-cut", "buttonInCut", &[cut, array()])?),
        ]),
    ]);
    let when = js!([
        (on!([colored], { color: "$onPrimary" })),
        (on!([surface, "!scheme:dark"], { color: "$onPrimary" })),
    ]);
    Ok(spread(
        from.need("base").need("toolbar"),
        js!({ root: { name: "bar", style: style, parts: parts, when: when } }),
    ))
}
