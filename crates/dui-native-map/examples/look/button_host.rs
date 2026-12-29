//! The inactive variants follow the same states as their active colors.
use super::*;
const SYSTEM: &[(&str, &str)] = &[
    ("label", "labelColor"),
    ("controlText", "controlTextColor"),
    ("disabledControlText", "disabledControlTextColor"),
    ("headerText", "headerTextColor"),
    ("onAccent", "alternateSelectedControlTextColor"),
    ("accentInk", "alternateSelectedControlTextColor"),
    ("window", "windowBackgroundColor"),
    ("textBackground", "textBackgroundColor"),
    ("selectedText", "selectedTextBackgroundColor"),
    (
        "unemphasizedSelectedText",
        "unemphasizedSelectedTextBackgroundColor",
    ),
    ("selectedContent", "selectedContentBackgroundColor"),
    (
        "unemphasizedSelectedContent",
        "unemphasizedSelectedContentBackgroundColor",
    ),
    ("separator", "separatorColor"),
    ("link", "linkColor"),
    ("secondaryLabel", "secondaryLabelColor"),
    ("tertiaryLabel", "tertiaryLabelColor"),
    ("quaternaryLabel", "quaternaryLabelColor"),
    ("text", "textColor"),
    ("placeholderText", "placeholderTextColor"),
];
operation!(appkit_palette, |f| {
    let colors = Js::object();
    for &(key, name) in SYSTEM {
        let value = f.field("colors").field(name);
        let entry = pair([
            required_field(value, "light"),
            required_field(value, "dark"),
        ]);
        entry.write("source", Js::literal("colors"));
        colors.write(key, entry);
    }
    Ok(colors)
});
operation!(appkit_twins, |f| {
    let twins = f.field("inactive").copy();
    twins.write(
        "selectedContent",
        Js::literal("unemphasizedSelectedContent"),
    );
    Ok(twins)
});
fn finish_palette(f: Js, colors: Js) -> Reply {
    let proofs = array_of(
        ["alert-dialog", "alert-dialog-stacked"]
            .map(|id| array_of([id, "action", "fill", "-inactive"].map(Js::literal))),
    );
    for token in ["buttonFill", "defaultFillInactive"] {
        through(f, Js::literal(token), colors.field("window"), proofs)?;
    }
    let tokens = f.field("tokens");
    for key in tokens.keys() {
        colors.set(key, tokens.at(key));
    }
    Ok(colors)
}
operation!(appkit_finish_palette, |f, colors| finish_palette(f, colors));

fn like(f: Js, token: Js, usual: &str) -> Reply {
    let key = usual.trim_start_matches('$');
    let own = f.field("tokens").at(Js::str(key));
    let entry = if own == Js::UNDEFINED || own == Js::NULL {
        let entry = SYSTEM
            .iter()
            .find(|(name, _)| *name == key)
            .map(|&(_, name)| f.field("colors").field(name))
            .filter(|value| value.yes())
            .map_or_else(Js::object, Js::copy);
        entry.write("source", Js::literal("colors"));
        entry
    } else {
        own
    };
    apple::add(f, token, entry)?;
    Ok(Js::str(&format!("${}", token.text())))
}
operation!(appkit_like, |f, token, usual| like(f, token, &usual.text()));

fn rule(flags: &[&str], style: Js) -> Js {
    let out = Js::object();
    let names = Js::array();
    for name in flags {
        names.set(names.field("length"), Js::str(name));
    }
    out.write("if", names);
    out.write("style", style);
    out
}
fn paint(fill: Js, ink: Js) -> Js {
    let style = Js::object();
    style.write("background", fill);
    style.write("color", ink);
    style
}
fn bordered(f: Js) -> Reply {
    let out = Js::array();
    for (suffix, fill, ink) in [
        ("", "$buttonFill", "$controlText"),
        ("Disabled", "$buttonDisabled", "$disabledControlText"),
    ] {
        let mut flags = vec!["!variant:accessory-bar|accessory-bar-plain"];
        if !suffix.is_empty() {
            flags.push("disabled");
        }
        let style = paint(
            like(f, Js::str(&format!("borderedFill{suffix}")), fill)?,
            like(f, Js::str(&format!("borderedInk{suffix}")), ink)?,
        );
        out.set(out.field("length"), rule(&flags, style));
        flags.push("inactive");
        out.set(
            out.field("length"),
            rule(&flags, paint(Js::literal(fill), Js::literal(ink))),
        );
    }
    Ok(out)
}
operation!(appkit_bordered, |f| bordered(f));
fn swift(f: Js) -> Reply {
    let id = Js::literal("button.bordered-prominent-swiftui-regular-disabled");
    let style = paint(
        color(
            f,
            Js::literal("prominentFillDisabled"),
            id,
            Js::literal("fill"),
        )?,
        color(
            f,
            Js::literal("prominentInkDisabled"),
            id,
            Js::literal("ink"),
        )?,
    );
    let out = array_of([rule(&["variant:bordered-prominent", "disabled"], style)]);
    let clear = Js::literal("#00000000");
    for (name, token, usual) in [
        ("accessory-bar-plain", "accessoryBar", None),
        ("undecorated", "undecorated", Some("$controlText")),
        ("link", "link", Some("$link")),
    ] {
        let id = format!("button.{name}-swiftui");
        let flag = format!("variant:{name}");
        let style = if let Some(ink) = usual {
            let style = Js::object();
            style.write(
                "height",
                case(f, Js::str(&id))?
                    .field("geometry")
                    .field("frame")
                    .field("height"),
            );
            for key in ["paddingX", "paddingTop", "paddingBottom", "borderRadius"] {
                style.write(key, Js::num(0.));
            }
            style.write("background", clear);
            style.write("color", Js::literal(ink));
            style
        } else {
            paint(
                clear,
                color(
                    f,
                    Js::literal("accessoryBarInk"),
                    Js::str(&id),
                    Js::literal("ink"),
                )?,
            )
        };
        out.set(out.field("length"), rule(&[&flag], style));
        let disabled = color(
            f,
            Js::str(&format!("{token}InkDisabled")),
            Js::str(&format!("{id}-disabled")),
            Js::literal("ink"),
        )?;
        out.set(
            out.field("length"),
            rule(&[&flag, "disabled"], paint(clear, disabled)),
        );
    }
    Ok(out)
}
operation!(appkit_swift_buttons, |f| swift(f));
fn glass_paint(f: Js, name: &str, id: &str, no_shadow: bool) -> Reply {
    let style = Js::object();
    if no_shadow {
        style.write("boxShadow", Js::literal("none"));
    }
    let id = Js::str(id);
    for (field, suffix, key) in [("background", "Fill", "fill"), ("color", "Ink", "ink")] {
        style.write(
            field,
            color(f, Js::str(&format!("{name}{suffix}")), id, Js::literal(key))?,
        );
    }
    let edge = glass(
        f,
        Js::str(name),
        id,
        Js::literal("fill"),
        Js::literal("rim"),
    )?;
    for key in edge.keys() {
        style.set(key, edge.at(key));
    }
    Ok(style)
}
operation!(appkit_prominent_glass, |f| glass_paint(
    f,
    "glassProminent",
    "button.prominent-glass-swiftui-regular",
    false
)
.map(|s| rule(&["variant:prominent-glass"], s)));
operation!(appkit_pale_glass, |f| color(
    f,
    Js::literal("glassPaleInkDisabled"),
    Js::literal("button.glass-swiftui-regular-disabled"),
    Js::literal("ink")
)
.map(|ink| {
    let style = Js::object();
    style.write("color", ink);
    array_of([
        rule(&["variant:glass", "has:pale-text", "disabled"], style),
        rule(&["variant:prominent-glass", "disabled"], style),
    ])
}));
fn clear_glass(f: Js) -> Reply {
    let id = "button.glass-clear-swiftui-regular";
    Ok(array_of([
        rule(
            &["variant:glass", "has:clear"],
            glass_paint(f, "glassClear", id, true)?,
        ),
        rule(
            &["variant:glass", "has:clear", "disabled"],
            glass_paint(f, "glassClearDisabled", &format!("{id}-disabled"), false)?,
        ),
    ]))
}
operation!(appkit_clear_glass, |f| clear_glass(f));
