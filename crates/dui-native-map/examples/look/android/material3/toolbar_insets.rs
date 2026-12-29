//! The room that a toolbar keeps free at its two ends (`contentInsetStart` and the like of
//! https://developer.android.com/reference/android/widget/Toolbar). A title starts there, or behind
//! the button and the margin of a title when that is further. A menu may stand in the room at the end.
use super::*;

/// The margin around a title (`titleMargin` of `Widget.Toolbar`).
pub(super) const MARGIN: f64 = 4.;

/// What a bar has at its start: the room before the titles, how far a button reaches in the look
/// and in the toolbar, and the room that the style of the toolbar keeps when it has a button.
pub(in super::super) struct Start {
    pub(in super::super) lead: f64,
    pub(in super::super) button: f64,
    pub(in super::super) navigation: Js,
}
/// A look that is made from another one has its own places.
fn is_inset(one: Js) -> bool {
    each(one.need("if"), "some").any(|condition| string_value(condition).contains("inset-"))
}

/// Lets the numbers `inset-start`, `inset-navigation`, `inset-end` and `inset-actions` move what a
/// bar holds.
pub(in super::super) fn with_insets(control: Js, start: Start) -> Outcome {
    let root = control.need("root");
    let pad = fallback(root.need("style").need("paddingX"), || numeric(0.));
    let pad = as_number(pad);
    let from = |number: &str, start: f64, least: f64| js!({ paddingStart: { times: number, plus: -start, least: least } });
    let Start {
        lead,
        button,
        navigation,
    } = start;
    let behind = button + MARGIN - lead;
    let defaults = js!({ ..control.need("defaults"), ["inset-navigation"]: navigation });
    put(control, "defaults", defaults);
    let words = named(root, "titles")?;
    let before = kept(words.need("when"), |one| {
        !is_inset(one) && !when_has(one, "slot:leading")
    });
    let when = js!([
        rule(
            js!(["has:inset-start"]),
            from("inset-start", pad, MARGIN - pad)
        ),
        rule(
            js!(["slot:leading"]),
            from("inset-navigation", lead, behind)
        ),
        rule(
            js!([
                "slot:leading",
                "has:inset-start",
                "less:inset-navigation=inset-start"
            ]),
            from("inset-start", lead, behind),
        ),
        ..before,
    ]);
    put(words, "when", when);
    let room = |number: &str, plus: f64| js!({ minWidth: { times: number, plus: plus, least: 0 }, justifyContent: "end" });
    let actions = named(root, "actions")?;
    let when = js!([
        ..kept(listed(actions.need("when")), |one| !is_inset(one)),
        rule(js!(["has:inset-end"]), room("inset-end", -pad)),
        rule(
            js!([
                "slot:actions",
                "has:inset-actions",
                "!has:inset-end or less:inset-end=inset-actions",
            ]),
            room("inset-actions", 0.),
        ),
    ]);
    put(actions, "when", when);
    Ok(control)
}
