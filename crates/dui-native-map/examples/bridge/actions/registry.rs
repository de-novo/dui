//! What each kind of rule in rules/input/content does with the value of an
//! argument. An action adds to `found` and answers `false` for a value that it
//! does not understand.
use super::*;

/// Who reads the value.
#[derive(Clone, Copy)]
enum Family {
    Values,
    Items,
    Navigation,
    Prepared,
    Collections,
    Dialogs,
    Rich,
    Drawing,
    Flutter,
    Pages,
    Password,
    Shortcuts,
    Tables,
    /// Text with attributes, whose readers need no picture or date.
    Texts,
    Tree,
    Widgets,
    Windows,
}
use Family::{
    Collections, Dialogs, Drawing, Flutter, Items, Navigation, Pages, Password, Prepared, Rich,
    Shortcuts, Tables, Texts, Tree, Values, Widgets, Windows,
};

/// A rule that has the names of several actions runs the first one here.
const ACTIONS: [(&str, Family); 129] = [
    ("accessories", Navigation),
    ("tabs", Navigation),
    ("stack", Navigation),
    ("column", Tree),
    ("buttons", Navigation),
    ("table", Tables),
    ("columns", Tables),
    ("panes", Tree),
    ("outline", Navigation),
    ("selects", Tree),
    ("selectsTexts", Tree),
    ("grid", Collections),
    ("windowTabs", Windows),
    ("hosted", Windows),
    ("browse", Items),
    ("sharedItems", Items),
    ("sharePreview", Windows),
    ("card", Windows),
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
    ("decorations", Windows),
    ("masked", Password),
    ("sign", Password),
    ("lastShows", Password),
    ("ownSize", Collections),
    ("laidOut", Collections),
    ("laidIn", Collections),
    ("paging", Items),
    ("opensAt", Items),
    ("zoomsTo", Items),
    ("indicators", Windows),
    ("scrollers", Windows),
    ("attachedAt", Items),
    ("insetBeside", Items),
    ("offsets", Items),
    ("equalWidths", Items),
    ("startsAs", Widgets),
    ("swipedAside", Windows),
    ("pulled", Windows),
    ("ground", Tree),
    ("pagePictures", Navigation),
    ("insets", Items),
    ("titleShadow", Items),
    ("shadowOffset", Items),
    ("across", Drawing),
    ("byState", Drawing),
    ("pictureWidth", Drawing),
    ("detents", Windows),
    ("tabItems", Flutter),
    ("lying", Flutter),
    ("fieldLines", Flutter),
    ("spelling", Flutter),
    ("panels", Flutter),
    ("treeRows", Flutter),
    ("wheelBands", Flutter),
    ("gesture", Shortcuts),
    ("shownSection", Shortcuts),
    ("keyColumns", Shortcuts),
    ("keys", Shortcuts),
    ("shortcut", Shortcuts),
    ("activator", Shortcuts),
    ("signs", Shortcuts),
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
    ("pagedRows", Pages),
    ("bounces", Items),
    ("turns", Items),
    ("aboutPages", Dialogs),
    ("license", Dialogs),
    ("installed", Shortcuts),
    ("appButtons", Shortcuts),
    ("cellMasks", Widgets),
    ("swatches", Items),
    ("widthOf", Items),
    ("shareOf", Items),
    ("numberCell", Items),
    ("pickedFont", Dialogs),
    ("styled", Texts),
    ("piece", Texts),
    ("resource", Texts),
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
    ("rows", Tables),
    ("mesh", Rich),
    ("particles", Rich),
];
/// The action that a rule names.
pub(in super::super) fn action_of(rule: Js) -> Option<&'static str> {
    ACTIONS
        .iter()
        .map(|(name, _)| *name)
        .find(|name| own(rule, text(name)))
}
pub(in super::super) fn act(known: &str, found: Js, value: Js, context: Js) -> Outcome {
    let family = ACTIONS.iter().find(|(action, _)| *action == known);
    let Some((_, family)) = family else {
        return Err(unreadable(&format!("{known} is not an action")));
    };
    let name = text(known);
    let slots = |ports: Js| [name, found, value, context, ports];
    match family {
        Values => values::apply(slots(NONE)),
        Collections => collections::apply(known, [found, value, context, NONE, NONE]),
        Items => {
            let tint = builtins::bound("tree.tint", &[]);
            let slots = [name, found, value, context, tint];
            replied("item_action", &slots)
        }
        Navigation => navigation([name, found, value, context]),
        Prepared => written(known, found, value, context),
        Dialogs => replied("dialog_action", &slots(NONE)),
        Rich | Texts => rich::apply(known, found, value, context),
        Windows => replied("window_action", &slots(NONE)),
        Pages => replied("window_content", &slots(NONE)),
        Shortcuts => replied("shortcut_action", &[name, found, value, NONE, context]),
        Drawing => readers::run("partImage", [name, found, value, context, NONE]),
        Flutter => flutter::apply("content", [name, found, value, context, NONE]),
        Tables => tables::apply(known, [found, value, context, NONE, NONE]),
        Password => widgets::apply("password", [name, found, value, context, NONE]),
        Widgets => {
            let op = if known == "cellMasks" {
                "mask"
            } else {
                "starts"
            };
            widgets::apply(op, [found, value, context, NONE, NONE])
        }
        Tree => {
            let op = match known {
                "selects" | "selectsTexts" => "selection",
                _ => known,
            };
            live_tree::apply(op, found, value, context)
        }
    }
}
fn navigation([name, a, b, c]: [Js; 4]) -> Outcome {
    let ports = builtins::lasting("navigation", || {
        Ok(object([
            ("plan", builtins::bound("plans.control", &[])),
            ("holds", builtins::bound("widgets.holds", &[])),
            ("overlay", builtins::bound("tree.overlay", &[])),
            ("topItem", builtins::bound("tree.top", &[])),
            ("tabItemNumbers", builtins::bound("tree.tabNumbers", &[])),
        ]))
    })?;
    let marks = builtins::lasting("indicators", || projected("navigation_indicators", &[]))?;
    projected(
        "navigation",
        &[name, a, b, c, ports, marks, builtins::nil()],
    )
}
/// The live table.
fn table(bind: Js) -> Outcome {
    let out = fresh();
    for (name, _) in ACTIONS {
        let name = text(name);
        set(out, name, single(bind, name)?)
    }
    Ok(out)
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    match op {
        "table" => table(a),
        "act" => act(&string_value(a), b, c, d),
        // The pages of a sidebar go through the same reader as its tabs.
        "listed" => navigation([text("listed"), a, b, c]),
        _ => Err(unknown(op)),
    }
}
