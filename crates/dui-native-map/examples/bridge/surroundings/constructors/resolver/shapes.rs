//! Preparation returns paths into original arguments. Restore the selected
//! members without copying their SDK tags or app callbacks through JSON.
use super::*;
fn is(arg: Js, kind: &str) -> Result<bool, Js> {
    Ok(equal(tag(arg.field("value"))?, text(kind)))
}
fn prepare(key: &str, value: Js) -> Outcome {
    pair(port("prepareValue"), text(key), value)
}
fn symbol(args: Js, context: Js) -> Outcome {
    let mut styled = args.field("font");
    if absent(styled) {
        let style = args.field("textStyle");
        styled = if truth(style) {
            fonts::apply(text("textStyle"), object([("style", style)]), context)?
        } else {
            style
        };
    }
    let font = styled.field("value");
    if truth(marked(font)?) {
        return Ok(styled);
    }
    let kind = "symbolConfiguration";
    let fields = prepare(
        "symbol",
        object([
            ("args", args),
            ("self", boolean(is(args.field("self"), kind)?)),
            ("other", boolean(is(args.field("other"), kind)?)),
            ("font", if is(styled, "font")? { font } else { NONE }),
        ]),
    )?;
    if !truth(fields) {
        return Ok(NONE);
    }
    let out = fresh();
    for k in fields.fields() {
        let f = get(fields, k);
        let item = if f.yes("base") {
            get(get(args, f.field("base")).field("value"), f.field("member"))
        } else if f.yes("font") {
            get(font, f.field("font"))
        } else if f.yes("source") {
            get(args, f.field("source"))
        } else if f.field("palette") != NONE {
            wrap(get(
                args.field("paletteColors").field("value"),
                f.field("palette"),
            ))
        } else {
            f
        };
        set(out, k, item)
    }
    pair(port("typed"), text(kind), out)
}
pub(super) fn apply(name: &str, args: Js, context: Js) -> Outcome {
    let (action, input) = match name {
        "symbolConfiguration" => return symbol(args, context),
        "insetByCorners" => ("insets", args),
        "capsuleCorners" => ("capsule", args),
        "containerRelative" => (
            "container",
            object([(
                "container",
                context.field("environment").field("containerShape"),
            )]),
        ),
        "shape" => (
            "shape",
            object([
                ("args", args),
                ("shape", context.field("shape")),
                (
                    "radii",
                    boolean(is(args.field("cornerRadii"), "cornerRadii")?),
                ),
            ]),
        ),
        "cornerSet" => {
            let styles = fresh();
            for k in args.fields() {
                define(
                    styles,
                    k,
                    boolean(is(
                        get(args, k).field("value").field("minimum"),
                        "cornerStyle",
                    )?),
                )
            }
            (
                "corners",
                object([
                    ("args", args),
                    ("corners", context.field("corners")),
                    ("physical", context.field("physical")),
                    ("styles", styles),
                ]),
            )
        }
        _ => return Ok(NONE),
    };
    let result = prepare(action, input)?;
    if !truth(result) {
        return Ok(NONE);
    }
    if result.yes("reason") {
        return issue(result.field("reason"));
    }
    let value = result.field("value");
    for k in value.fields() {
        let path = get(value, k).field("source");
        if truth(path) {
            set(value, k, entries(path).fold(args, get))
        }
    }
    pair(port("typed"), result.field("kind"), value)
}
