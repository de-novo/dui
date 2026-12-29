//! What each kind of rule in rules/input/content does with the value of an
//! argument. An action adds to `found` and answers `false` for a value that it
//! does not understand.
use super::*;

/// Who reads the value. Each reader has a handle table of its own.
#[derive(Clone, Copy)]
enum Family {
    Values,
    Items,
    Navigation,
    Prepared,
    Collections,
    Dialogs,
    Rich,
    /// A module that still has a host file. The caller supplies the function.
    Host,
}
use Family::{Collections, Dialogs, Host, Items, Navigation, Prepared, Rich, Values};

/// A rule that has the names of several actions runs the first one here.
const ACTIONS: [(&str, Family); 129] = [
    ("accessories", Navigation),
    ("tabs", Navigation),
    ("stack", Navigation),
    ("column", Host),
    ("buttons", Navigation),
    ("table", Host),
    ("columns", Host),
    ("panes", Host),
    ("outline", Navigation),
    ("selects", Host),
    ("selectsTexts", Host),
    ("grid", Collections),
    ("windowTabs", Host),
    ("hosted", Host),
    ("browse", Items),
    ("sharedItems", Items),
    ("sharePreview", Host),
    ("card", Host),
    // Child widgets, or a text written as one.
    ("children", Values),
    // What code of the app makes of the content, which shows in its place.
    ("replaces", Values),
    // A text whose lines the widget may run together, with a sign where each of them ended.
    ("paragraph", Values),
    // Content over the screen or next to the widget, in a control of its own when `draws` says
    // so.
    ("overlay", Values),
    // Where the content of a slot stands in the room of the slot.
    ("standsIn", Values),
    // A view that fills the widget behind all that it shows.
    ("behind", Values),
    // A bar that takes room from what the widget shows, at the edge that another argument
    // names.
    ("barAt", Values),
    // Several children in one object, such as a list delegate.
    ("inline", Rich),
    // A class that shows every picture as an icon (`asIcon`) has a size of its own for it.
    ("image", Rich),
    // The first picture of a sequence, which shows while the sequence has not begun.
    ("firstPicture", Rich),
    ("symbol", Rich),
    ("glyph", Values),
    // The one child that shows, by its place.
    ("pick", Values),
    // A number of a style property. `none` is the one that sets nothing.
    ("number", Values),
    // A named value of a style property. Its names can mean something else while the argument
    // `while` is true.
    ("keyword", Values),
    // A named value that is several style properties, for a text of `oneLine`: while none of
    // these arguments asks for more lines.
    ("styles", Values),
    // A color of the widget itself, such as the one a color button holds.
    ("color", Values),
    // A number written as text, with as many decimals as another argument says, or `else`. It
    // is the value itself or the argument `of`, and it can give the control a `variant`.
    ("written", Rich),
    // A text in the markup of Pango, or a plain one while the argument `by` is not true.
    ("markup", Rich),
    // One of several icons, by where the value of the control lies in its range: the first for
    // the lowest value, the second for the highest, and the others evenly between them.
    ("icons", Values),
    // The pages of a container that shows one of them: their titles, and what the current
    // holds.
    ("pages", Values),
    // An argument the model has no place for, which changes nothing at these values.
    ("only", Values),
    // An argument that code reads. What the code made of it is in another argument, and
    // without that the value stays open.
    ("through", Values),
    // Something the control draws itself while the value is true, such as a busy ring.
    ("shows", Values),
    ("decorations", Host),
    ("masked", Host),
    ("sign", Host),
    ("lastShows", Host),
    ("ownSize", Collections),
    ("laidOut", Collections),
    ("laidIn", Collections),
    ("paging", Items),
    ("opensAt", Items),
    ("zoomsTo", Items),
    ("indicators", Host),
    ("scrollers", Host),
    ("attachedAt", Items),
    ("insetBeside", Items),
    ("offsets", Items),
    ("equalWidths", Items),
    ("startsAs", Host),
    ("swipedAside", Host),
    ("pulled", Host),
    ("ground", Host),
    ("pagePictures", Navigation),
    ("insets", Items),
    ("titleShadow", Items),
    ("shadowOffset", Items),
    ("across", Host),
    ("byState", Host),
    ("pictureWidth", Host),
    ("detents", Host),
    ("tabItems", Host),
    ("lying", Host),
    ("fieldLines", Host),
    ("spelling", Host),
    ("panels", Host),
    ("treeRows", Host),
    ("wheelBands", Host),
    ("gesture", Host),
    ("shownSection", Host),
    ("keyColumns", Host),
    ("keys", Host),
    ("shortcut", Host),
    ("activator", Host),
    ("signs", Host),
    ("pieces", Prepared),
    ("runs", Prepared),
    ("output", Prepared),
    ("steps", Prepared),
    ("place", Prepared),
    ("formatRows", Prepared),
    ("formatFacts", Prepared),
    ("formatWord", Prepared),
    ("evenTicks", Prepared),
    ("stepTicks", Prepared),
    ("pagedRows", Host),
    ("bounces", Items),
    ("turns", Items),
    ("aboutPages", Dialogs),
    ("license", Dialogs),
    ("installed", Host),
    ("appButtons", Host),
    ("cellMasks", Host),
    ("swatches", Items),
    ("widthOf", Items),
    ("shareOf", Items),
    ("numberCell", Items),
    ("pickedFont", Dialogs),
    ("styled", Host),
    ("piece", Host),
    ("resource", Host),
    // One name or a list of names, each of which is a state, the variant or a number of the
    // control, 1 for a part that is there. Content of its own class, such as another track,
    // goes by the name of the class. `beside` has other marks for a widget that has that
    // argument too.
    ("marks", Values),
    // A size that is larger than another one, such as a screen that is wider than high.
    ("exceeds", Values),
    // The marks of a slider, each with its value, its side and perhaps a text in markup. The
    // first on a side is the number `NAME-1` of the control, and its text the slot of that
    // name.
    ("ticks", Rich),
    // A named entry of the platform, with the text, the icon, the numbers, the variant or the
    // part of a date control it always has. Several arguments can take their names from one
    // list of the platform.
    ("stands", Values),
    // The entries of a list, each in a place of its own, or in that which a style has for it.
    // An entry without a place is not on screen, such as the second page of a stack.
    ("places", Values),
    // Content in a named place of the control.
    ("slot", Values),
    // A state of the control, by the value of the argument.
    ("state", Values),
    // A radio button is on when its own value is that of the group.
    ("equals", Values),
    ("range", Values),
    // A number of the control, such as the buffered part of a slider. A part that is there or
    // not, such as a close button, counts as one or none. With `among` it is the place of the
    // entry that carries the value. A `callback` counts when there is one. `times` names
    // another argument that it is multiplied by, with the usual value of that one; none is no
    // number then.
    ("amount", Values),
    // A date or a time. What it shows depends on the other ones.
    ("calendar", Rich),
    // The item of the control that is selected: by its place, by its value or by a list that
    // says it for each one.
    ("select", Rich),
    ("selectBy", Rich),
    // How many parts a place of the control has: those the application left out are empty.
    ("length", Values),
    // A map from values to the content of each segment.
    ("entries", Values),
    // A closed list shows the item that is chosen, by its value or its place.
    ("chosen", Values),
    ("rows", Host),
    ("mesh", Rich),
    ("particles", Rich),
];
fn enter(projection: &str, slots: &[Js]) -> Outcome {
    let all = list(&[text(projection)]);
    for &slot in slots {
        append(all, slot)
    }
    callback(port("project"), &entries(all).collect::<Vec<_>>())
}
/// These readers answer with `{value}` or `{failed, error}`.
fn replied(projection: &str, slots: &[Js]) -> Outcome {
    let reply = enter(projection, slots)?;
    if reply.yes("failed") {
        Err(reply)
    } else {
        Ok(reply.field("value"))
    }
}
fn act(name: Js, found: Js, value: Js, context: Js) -> Outcome {
    let known = string_value(name);
    let family = ACTIONS.iter().find(|(action, _)| *action == known);
    let kit = |key: &str| port("kits").field(key);
    match family.map_or(Host, |(_, family)| *family) {
        Values => values::apply([name, found, value, context, NONE]),
        Collections => collections::apply(&known, [found, value, context, NONE, NONE]),
        Items => {
            let (tint, ports) = (port("tintColor"), kit("items"));
            replied("item_action", &[name, found, value, context, tint, ports])
        }
        Navigation => {
            let (ports, shared) = (kit("navigation"), port("indicators"));
            let slots = [name, found, value, context, ports, shared, port("none")];
            enter("navigation", &slots)
        }
        Prepared => replied(
            "widget_content",
            &[name, found, value, context, port("widgets")],
        ),
        Dialogs => replied(
            "dialog_action",
            &[name, found, value, context, kit("dialogs")],
        ),
        Rich => replied("rich_content", &[name, found, value, context, kit("rich")]),
        Host => triple(get(port("hosted"), name), found, value, context),
    }
}
/// The live table. Actions of a host file keep their own function.
fn table(bind: Js) -> Outcome {
    let out = fresh();
    for (name, family) in ACTIONS {
        let name = text(name);
        let action = if matches!(family, Host) {
            get(port("hosted"), name)
        } else {
            single(bind, name)?
        };
        set(out, name, action)
    }
    Ok(out)
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    match op {
        "table" => table(a),
        "act" => act(a, b, c, d),
        // The pages of a sidebar go through the same reader as its tabs.
        "listed" => {
            let (ports, shared) = (port("kits").field("navigation"), port("indicators"));
            enter(
                "navigation",
                &[text("listed"), a, b, c, ports, shared, port("none")],
            )
        }
        _ => Ok(NONE),
    }
}
