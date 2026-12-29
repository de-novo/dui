//! Resolve inherited screen state before splitting class-specific arguments
//! from the remaining shared ones.
use super::*;
fn kind_of(platform: Js, v: Js) -> Outcome {
    let mut kind = v.field("control").field("kind");
    let t = v.field("type");
    if absent(kind) {
        kind = call("catalog.rules", &[platform, t])?
            .field("exact")
            .field("$control")
            .field("kind")
    }
    if absent(kind) {
        kind = call("catalog.binding", &[platform, t])?.field("kind")
    }
    Ok(kind)
}
pub(super) struct Prepared {
    pub node: Js,
    pub primary: Js,
    pub rest: Js,
    pub read: Js,
    pub prepared: Js,
    pub rules: Js,
    pub look: Js,
    pub names: Js,
    pub texts: Js,
}
pub(super) fn prepare(item: Js, parent: Js, screen: Js, location: Js) -> Result<Prepared, Js> {
    let platform = parent.field("platform");
    let names = builtins::bound("catalog.name", &[platform]);
    let theme = call("moments.tint", &[platform, item, parent.field("theme")])?;
    let rules = call("catalog.changes", &[platform])?;
    let still = call(
        "tree.context",
        &[
            platform,
            call(
                "moments.withStoppedValues",
                &[rules.field("animations"), item],
            )?,
        ],
    )?;
    let route = rules.field("routeBars");
    let routed = call("device.route", &[route, still, names])?;
    let input = spread(
        object([
            ("platform", platform),
            ("apple", parent.field("apple")),
            ("theme", theme),
        ]),
        routed,
    );
    set(input, text("location"), location);
    let words = rules.field("words");
    let environment = parent.field("environment");
    let spoken = call("words.withLanguage", &[input, environment, words])?;
    let placed = write(
        call("widgets.place", &[spoken, environment, platform])?,
        "speaker",
        NONE,
    );
    let speaker = call(
        "words.speakerAt",
        &[placed.field("environment"), screen, words],
    )?;
    set(placed, text("speaker"), speaker);
    let implied = call(
        "device.bar",
        &[route, call("device.parts", &[rules, placed])?, names],
    )?;
    let whole = call(
        "tables.parts",
        &[single(speaker.field("complete"), implied)?],
    )?;
    let complete = call("tree.arrange", &[platform, whole, theme])?;
    let inline = call(
        "texts.withInlineContent",
        &[rules.field("inlineContent"), complete, names],
    )?;
    let colored = call(
        "content.withContentColors",
        &[
            rules.field("contentColors"),
            inline,
            object([("around", parent.field("texts")), ("nameOf", names)]),
        ],
    )?;
    let icons = call(
        "icons.withIcons",
        &[
            rules.field("icons"),
            colored.field("node"),
            object([("around", parent.field("icons")), ("nameOf", names)]),
        ],
    )?;
    let decorated = icons.field("node");
    let kind = kind_of(decorated.field("platform"), decorated)?;
    let node = call("flutter.styles", &[decorated, kind])?;
    let prepared = call("widgets.prepare", &[write(node, "kind", kind)])?;
    let named = spread(
        node,
        object([("kind", kind), ("arguments", prepared.field("arguments"))]),
    );
    let primary = call(
        "content.readContent",
        &[named, text("class"), prepared.field("class")],
    )?;
    let drawn = fallback(primary.field("symbol"), || primary.field("image"));
    let control = primary.field("control");
    let mut given = node.field("control");
    if absent(given) {
        given = if truth(control) {
            call("widgets.entry", &[control, parent])?
        } else {
            control
        }
    }
    let rest = primary.field("rest");
    let read = if truth(given) {
        let mut look = fallback(control.field("look"), || parent.field("look"));
        if absent(look) {
            look = call("catalog.look", &[node.field("platform")])?
        }
        object([
            ("control", spread(object([("look", look)]), given)),
            ("slots", fallback(node.field("slots"), fresh)),
            ("unresolved", keys(rest)),
        ])
    } else if truth(drawn) {
        NONE
    } else {
        fallback(prepared.field("read"), || NONE)
    };
    let others = if truth(read) {
        let out = fresh();
        for name in entries(read.field("unresolved")) {
            define(out, name, get(rest, name))
        }
        out
    } else {
        rest
    };
    let shared = if truth(given) || truth(drawn) {
        NONE
    } else {
        prepared.field("shared")
    };
    let rest = call(
        "content.readContent",
        &[
            spread(
                named,
                object([
                    ("arguments", others),
                    ("kind", read.field("control").field("kind")),
                ]),
            ),
            text("shared"),
            shared,
        ],
    )?;
    Ok(Prepared {
        node,
        primary,
        rest,
        read,
        prepared,
        rules,
        look: icons.field("look"),
        names,
        texts: colored.field("texts"),
    })
}
