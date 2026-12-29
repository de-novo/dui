//! The buttons that open a menu, and the arrows that AppKit draws in a bezel.
use super::bezels::bezel;
use super::*;

/// Chevrons in the color of the arrows of AppKit: `marks` names each probe with the direction of
/// its chevron. A control whose arrows dim otherwise in an inactive window names its own `token`.
pub(super) fn arrows(
    f: &Facts,
    kind: &str,
    marks: &[(&str, &str)],
    token: &str,
    conditions: &[&str],
) -> Read<Vec<F>> {
    let (first, _) = marks.first().ok_or("no arrows")?;
    let color = f.color_of(token, &id(kind, "regular", &[]), first)?;
    let disabled = f.color_of(
        &format!("{token}Disabled"),
        &id(kind, "regular", &["disabled"]),
        first,
    )?;
    let arrow = |&(probe, direction): &(&str, &str)| {
        let part = Part {
            name: &format!("{kind}-{probe}"),
            id: &|size| id(kind, size, &[]),
            probe,
            at_end: true,
            style: obj! { color: &color },
            when: vec![rule(["disabled"], obj! { color: &disabled })],
        };
        let draw = |m: &F, _: &str| mark(m, "chevron", direction);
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
    let arrows: Read<Vec<_>> = marks.iter().map(arrow).collect();
    Ok(arrows?.concat())
}

/// A pop-up button: the push button's bezel, with room for the arrows after the title.
fn popup_of(f: &Facts, kind: &str, marks: &[(&str, &str)], bare: F) -> Read<F> {
    let own = bezel(f, kind)?;
    let ends = sized(|size| {
        let id = &id(kind, size, &[]);
        let title = title(f, id)?;
        let end = round(cell_width(f, id)? - title.x - title.width);
        Ok(obj! { paddingStart: title.x, paddingEnd: end })
    })?;
    let strip = |style: &F| without(style, &["paddingX"]);
    let with_arrow: &[&str] = if bare.items().is_empty() {
        &[]
    } else {
        &["!has:no-arrow"]
    };
    let open = (!with_arrow.is_empty()).then(|| with_arrow.to_vec());
    let stripped = |entry: &F| rule(entry.at("if"), strip(entry.at("style")));
    let when = arr![
        Each(own.entries.iter().map(stripped).collect::<Vec<_>>()),
        Each(ends.entries.clone()),
        Each(bare),
        rule(["pressed"], obj! { background: "$buttonPressed" }),
        rule(
            ["disabled"],
            obj! { background: "$buttonDisabled", color: "$disabledControlText" }
        ),
    ];
    Ok(obj! {
        source: "popup",
        plain: plain(own.entries.iter().chain(&ends.entries)),
        open: [when_drawn(open, "The arrow")],
        root: obj! {
            name: "bezel",
            source: "measured",
            style: obj! {
                position: "relative", alignItems: "center", color: "$controlText", background: "$buttonFill",
                _: strip(&own.regular), _: ends.regular,
            },
            when: when,
            parts: arr![
                words("content", "content"),
                words("label", "label"),
                Each(arrows(f, kind, marks, "arrow", with_arrow)?),
            ],
        },
    })
}
pub(super) fn popup(f: &Facts) -> Read<F> {
    let bare = builders::appkit::build(f, "button-arrowless")?;
    popup_of(
        f,
        "drop-down-list",
        &[("upArrow", "up"), ("downArrow", "down")],
        bare,
    )
}

/// The menus of SwiftUI without a bezel: the words with a little room, and an arrow after them
/// unless the style shows none.
const BARE_MENUS: &str = "variant:borderless|borderless-plain";
fn bare_menu(f: &Facts, name: &str) -> Read<Vec<F>> {
    let own = sized(|size| {
        let id = format!("menu-button.{name}-swiftui-{size}");
        Ok(obj! { height: f.frame(&id)?.height })
    })?;
    let shown = "menu-button.borderless-swiftui-regular";
    let words = f.probe(shown, "words")?;
    let start = words.n("x")? - words.n("bearing")?;
    let without_arrow = f.frame("menu-button.borderless-plain-swiftui-regular")?;
    let width = f.frame(shown)?.width - without_arrow.width;
    let end = if name == "borderless" {
        start + width
    } else {
        start
    };
    let variant: &str = &format!("variant:{name}");
    let style = obj! { _: &own.regular, borderRadius: 0, paddingStart: start, paddingEnd: end, background: "#00000000" };
    let mut rules = vec![rule([variant], style)];
    rules.extend(own.under(&[variant]));
    Ok(rules)
}

/// A pull-down button draws like a pop-up button with its menu's first item as title.
pub(super) fn pull_down(f: &Facts) -> Read<F> {
    let mut look = popup_of(f, "menu-button", &[("arrow", "down")], arr![])?;
    let mut root = look.at("root").clone();
    for name in ["borderless", "borderless-plain"] {
        extend(&mut root, "when", bare_menu(f, name)?);
    }
    let bezeled = |part: &F| {
        let mut part = part.clone();
        if part.has("glyph") {
            let only = arr![format!("!{BARE_MENUS}"), Each(part.at("only"))];
            part.put("only", only);
        }
        part
    };
    let parts = root.at("parts").items().iter().map(bezeled);
    let own = arrows(
        f,
        "menu-button.borderless-swiftui",
        &[("arrow", "down")],
        "menuArrow",
        &["variant:borderless"],
    )?;
    let parts = arr![Each(parts.collect::<Vec<_>>()), Each(own)];
    root.put("parts", parts);
    look.put("root", root);
    Ok(look)
}
