//! SDK values of Apple views that something around the element chooses.
use super::*;
fn api_of(value: Js) -> Js {
    let api = value.field("api");
    if is_string(api) {
        api
    } else {
        js_string(value)
    }
}
fn describe(handles: Js, style: Js) -> Js {
    let index = numeric(f64::from(length(handles)));
    append(handles, style);
    object([
        ("index", index),
        ("api", style.field("api")),
        ("nested", boolean(style.field("args").yes("self"))),
    ])
}
fn shape_style(input: Js) -> Outcome {
    let rule = input.field("rule");
    let around = input.field("around");
    let handles = array();
    let receiver = member(input.field("args"), "self")?;
    let receiver = if is_array(receiver) {
        receiver
    } else {
        receiver.unwrapped()
    };
    let request = object([
        ("rule", rule),
        ("name", input.field("name")),
        ("path", member(input.field("fact"), "path")?),
        (
            "receiver",
            if truth(receiver) {
                describe(handles, receiver)
            } else {
                NONE
            },
        ),
    ]);
    loop {
        let out = appearance(text("role"), request)?;
        if out.yes("error") {
            return Err(missing(out.field("error")));
        }
        let reason = out.field("reason");
        if out.is("ask", "foreground") {
            let source = pair(around, rule.field("foreground"), reason)?;
            let styles = written::foreground(source);
            let styles = if absent(styles) {
                builtins::nil()
            } else {
                mapped(styles, "styles", "map", |_, v| Ok(describe(handles, v)))?
            };
            set(request, text("foreground"), styles)
        } else if out.is("ask", "replacement") {
            let place = get(rule.field("only"), out.field("name")).field("around");
            let source = pair(around, place, reason)?;
            let style = if null(source) {
                source
            } else {
                describe(handles, source)
            };
            set(request, text("replacement"), style)
        } else if out.is("ask", "prominence") {
            let key = rule.field("prominence");
            let value = if out.yes("optional") {
                single(around.field("ifGiven"), key)?
            } else {
                pair(around, key, reason)?
            };
            let role = ask("role", [("api", api_of(value))])?;
            set(request, text("prominence"), role)
        } else {
            return Ok(written::style(out, handles));
        }
    }
}
/// `Color.primary` and `Color.secondary`, which only a prominent background changes.
fn label_on_ground(input: Js) -> Outcome {
    let rule = input.field("rule");
    let given = input.field("around").field("ifGiven");
    let api = api_of(single(given, rule.field("prominence"))?);
    Ok(written::label(rule, ask("label", [("api", api)])?))
}
/// The same names in another type or framework.
fn same_style(input: Js) -> Outcome {
    let owner = js_string(input.field("rule").field("of"));
    let name = js_string(input.field("name"));
    let api = ask("style", [("owner", owner), ("name", name)])?;
    Ok(object([("api", api), ("args", input.field("args"))]))
}
pub(super) fn apple() -> Js {
    object([
        ("shapeStyle", bind("views.choose.shapeStyle", NONE)),
        ("labelOnGround", bind("views.choose.labelOnGround", NONE)),
        ("sameStyle", bind("views.choose.sameStyle", NONE)),
    ])
}
pub(super) fn apply(name: &str, input: Js) -> Outcome {
    match name {
        "shapeStyle" => shape_style(input),
        "labelOnGround" => label_on_ground(input),
        "sameStyle" => same_style(input),
        _ => Err(builtins::failure("Error", "Unknown choice")),
    }
}
