//! What lies over a screen in the `compose` look: the rich tooltip, the scrim and the dialogs
//! around a picker. And what divides a page: the handle between two panes, and the row of items
//! around a large one.
use super::*;

const TIP: &str = "tooltip.rich-compose";
const RICH: &str = "variant:rich";

pub(super) fn tooltip(look: Look) -> Outcome {
    // Compose spaces the letters of the supporting text otherwise than `material3`.
    let Typed { kind, style, .. } = look.typed(TIP)?;
    let id = |form: &str| format!("{TIP}{form}");
    let height = |form: &str| number(look.own_or_whole(&id(form)), "height");
    let label = |form: &str, at: u32| look.label(&id(form), at).need("frame");
    let (alone, title) = (label("", 0), label("-title", 0));
    let (below, acted) = (label("-title", 1), label("-action", 0));
    let action = look.frame(&id("-action"), "action")?;
    let action_top = number(action, "y");
    let under = action_top - number(acted, "y") - number(acted, "height");
    // The button keeps its minimum interactive size, half of which lies outside its own frame.
    let extra = number(look.whole(&id("-action")), "height") - height("-action");
    let elevation = look
        .control("menu")
        .need("root")
        .need("style")
        .need("elevation");
    extended(look.entry, |_, root| {
        let parts = array();
        for one in each(root.need("parts"), "map") {
            append(parts, js!({ ..one, only: [format!("!{RICH}")] }))
        }
        put(root, "parts", parts);
        append(
            change(root, "when"),
            on!([RICH], {
                direction: "column",
                alignItems: "start",
                maxWidth: look.size(TIP, &["maxWidth"])?,
                padding: 0,
                paddingY: 0,
                paddingX: alone.need("x"),
                borderRadius: look.size(TIP, &["corner"])?,
                background: look.color(TIP, "container")?,
                color: look.color(TIP, "content")?,
                elevation: elevation,
            }),
        );
        let over = number(below, "y") - number(title, "y") - number(title, "height");
        let after = height("-title") - number(below, "y") - number(below, "height");
        let words = |slot: &str| {
            js!({
                name: format!("rich-{slot}"),
                only: [RICH],
                type: kind,
                slot: slot,
                style: { ..style, paddingY: alone.need("y") },
                when: [
                    on!(["slot:action"], { paddingTop: acted.need("y"), paddingBottom: under }),
                    on!(["slot:title"], { paddingTop: over, paddingBottom: after }),
                ],
            })
        };
        let shown = number(action, "height") - extra;
        spill(
            parts,
            js!([
                {
                    name: "title",
                    only: [RICH],
                    type: "titleSmall",
                    style: { paddingTop: title.need("y"), color: look.color(TIP, "title")? },
                    slot: "title",
                },
                words("text"),
                words("content"),
                {
                    name: "action",
                    only: [RICH],
                    style: {
                        minHeight: shown,
                        color: look.color(TIP, "action")?,
                        paddingBottom: height("-action") - action_top - shown,
                    },
                    slot: "action",
                },
            ]),
        );
        Ok(())
    })
}

pub(super) fn scrim(look: Look) -> Outcome {
    let color = look.color("scrim-compose", "container")?;
    Ok(js!({
        source: "measured",
        root: { name: "scrim", style: { width: "fill", height: "fill", background: color } },
    }))
}

const TIME: &str = "variant:time-picker|time-picker-vibrant";
const VIBRANT: &str = "variant:time-picker-vibrant";
const DATE: &str = "variant:date-picker";

/// The dialogs around a time or a date: the picker, and under it both buttons, on whose left a
/// time dialog has the button that changes the way to choose.
pub(super) fn dialog(look: Look) -> Outcome {
    let time = "dialog.time-picker-compose-picker";
    let vibrant = "dialog.time-picker-vibrant-compose-input";
    let date = "dialog.date-picker-compose";
    let (inside, close) = (look.frame(time, "block")?, look.frame(vibrant, "block")?);
    let title = look.saying(time, "Select Time")?;
    let is_button = |one: Js| equal(one.need("role"), text("Button"));
    let buttons = kept(look.parts(time, "described"), is_button);
    let button = |at: u32| strict_get(buttons, numeric(f64::from(at))).field("frame");
    let (first, dismiss, confirm) = (button(0), button(1), button(2));
    let end_of = |one: Js| number(one, "x") + number(one, "width");
    let label = look.saying(date, "OK")?.need("frame");
    // The label of a text button stands as far from its end as in the time dialog.
    let ok = look.saying(time, "OK")?.need("frame");
    let width = look.whole(date).need("width");
    let end = as_number(width)
        - number(label, "x")
        - number(label, "width")
        - (end_of(confirm) - number(ok, "x") - number(ok, "width"));
    let own = found(look.parts(vibrant, "described"), is_button).need("frame");
    let under =
        |one: Js, block: Js| number(one, "y") - number(block, "y") - number(block, "height");
    let apart = under(own, close) - under(first, inside);
    let Typed { kind, style, .. } = look.styled(title.need("style"))?;
    let below = number(look.whole(date), "height") - number(look.own(date), "height");
    let gap = number(confirm, "x") - number(dismiss, "x") - number(dismiss, "width");
    let picker = js!([
        {
            name: "picker-title",
            only: ["variant:time-picker"],
            type: kind,
            style: {
                ..style,
                color: "$onSurface",
                paddingBottom: under(inside, title.need("frame")),
            },
            slot: "title",
        },
        {
            name: "picker",
            style: { direction: "column" },
            when: [on!([TIME], { alignItems: "center" })],
            slot: "content",
        },
        {
            name: "buttons",
            style: { alignItems: "center", gap: gap },
            when: [
                // The buttons of a dialog without a title stand further from the picker.
                on!([VIBRANT], { paddingTop: apart }),
                on!([DATE], { paddingEnd: end, paddingBottom: below }),
            ],
            parts: [
                { name: "toggle", slot: "toggle" },
                { name: "space", style: { grow: 1 } },
                { name: "dismiss", slot: "dismiss" },
                { name: "confirm", slot: "confirm" },
            ],
        },
    ]);
    let ground = |id: &str| look.color(id, "container");
    let reset = js!({
        minWidth: 0,
        elevation: 0,
        overflow: "hidden",
        background: ground(time)?,
        color: "$onSurface",
    });
    let names = "time-picker|time-picker-vibrant|date-picker";
    let made = variants(look.entry, names, reset, picker)?;
    push(
        made.need("root"),
        "when",
        &[
            on!([TIME], { padding: inside.need("x") }),
            on!([VIBRANT], { padding: close.need("x"), background: ground(vibrant)? }),
            on!([DATE], { width: width, background: ground(date)? }),
        ],
    );
    Ok(made)
}

const HANDLE: &str = "pane-divider-compose";

pub(super) fn pane_divider(look: Look) -> Outcome {
    let of = |state: &str, corner: &str, color: &str| -> Outcome {
        let own = look.own(&format!("{HANDLE}{state}"));
        Ok(js!({
            width: own.need("width"),
            height: own.need("height"),
            borderRadius: look.size(HANDLE, &["corner", corner])?,
            background: look.color(HANDLE, color)?,
        }))
    };
    let rest = of("", "rest", "container")?;
    let pressed = rule(js!(["pressed"]), of("-pressed", "pressed", "pressed")?);
    Ok(js!({
        source: "measured",
        root: { name: "handle", style: rest, when: [pressed] },
    }))
}

const HERO: &str = "variant:centered-hero";
const HERO_CASE: &str = "carousel.centered-hero-compose-360";
/// Before it is scrolled, the first item has all the room the two small ones after it leave.
/// The pictures of both widths show the small ones 40 dp wide: Compose moves its items while
/// it draws, so their frames do not say it (carousel.centered-hero-compose-360-light@2x, row 176).
const SMALL: f64 = 40.;
const RESTING: &str = "is:resting=1";

pub(super) fn carousel(look: Look) -> Outcome {
    let row = look.frame(HERO_CASE, "item0")?;
    let room = number(look.whole(HERO_CASE), "width");
    let gap = (room - number(row, "width")) / 2. - SMALL;
    extended(look.entry, |_, root| {
        let when = change(root, "when");
        append(when, on!([HERO], { paddingX: 0, gap: gap }));
        let item = strict_get(root.need("parts"), numeric(0.));
        let small =
            |item: i32| on!([HERO, format!("is:item={item}")], { display: "flex", width: SMALL });
        put(
            item,
            "when",
            js!([
                on!([HERO], { display: "none" }),
                on!([HERO, "is:item=0"], { display: "flex", grow: 1, shrink: 1, minWidth: 0 }),
                small(1),
                small(2),
                // At rest the converter gives the items on show, each in a box of its length, and
                // Compose cuts them straight.
                on!([RESTING], {
                    display: "flex",
                    width: "auto",
                    grow: 0,
                    shrink: 0,
                    borderRadius: 0,
                    background: "#00000000",
                }),
            ]),
        );
        append(when, on!([RESTING], { paddingX: 0 }));
        Ok(())
    })
}
