//! Request the exact live dimensions required by the existing Compose placement reader.
use super::*;

#[unsafe(no_mangle)]
pub extern "C" fn compose_view() -> u32 {
    result(run_compose(&string_value(Js(1)), Js(2)))
}
fn size(value: Js, what: &str) -> Outcome {
    let extent = |key: &str| number(value.field(key), text(&format!("the {key} of {what}")));
    Ok(object([
        ("width", extent("width")?),
        ("height", extent("height")?),
    ]))
}
fn run_compose(name: &str, c: Js) -> Outcome {
    let rule = c.field("rule");
    let read = c.field("read");
    let last = || at(read, length(read) - 1);
    let like = |args: &[Js]| call(c.field("like"), args);
    let given = |key: Js| call(c.field("given"), &[key]);
    let around = |key: &str, why: &str| call(c.field("around"), &[rule.field(key), text(why)]);
    let display = |value: Js| call(Js(3), &[text(name), value]);
    let placed = |rows: Js, original: Js| call(Js(4), &[rows, c.field("like"), original]);
    let select = |kind: &str, value: Js| call(Js(5), &[text(kind), value]);
    let gives_key = || rule.field("gives");
    match name {
        "fitInside" | "fitOutside" => {
            let input = size(
                around("size", "the laid-out size of the element")?,
                "the element",
            )?;
            let v = last().field("value");
            set(
                input,
                text("rulers"),
                or(v.field("rulers").field("value"), v),
            );
            set(input, text("gives"), gives_key());
            placed(display(input)?, NONE)
        }
        "alignPlace" => {
            let fact = last();
            let input = object([
                ("input", fact.field("value")),
                ("path", fact.field("path")),
                ("direction", fact.field("direction")),
                ("gives", gives_key()),
            ]);
            loop {
                let plan = display(input)?;
                let side = plan.field("measure");
                if !truth(side) {
                    return placed(plan, NONE);
                }
                let extent = |key: &str| {
                    number(
                        get(
                            around(key, "the sizes of the box and of its content")?,
                            side,
                        ),
                        side,
                    )
                };
                set(
                    input,
                    side,
                    object([("room", extent("room")?), ("own", extent("own")?)]),
                )
            }
        }
        "pages" => {
            let fact = last();
            let v = fact.field("value");
            let rest = call(Js(6), &[v])?;
            placed(
                display(object([
                    ("page", rest.field("pageSize")),
                    ("path", fact.field("path")),
                    ("gives", gives_key()),
                ]))?,
                rest.field("rest"),
            )
        }
        "windowBlur" => {
            if rule.yes("switch") && !equal(given(rule.field("switch"))?, boolean(true)) {
                return Ok(fresh());
            }
            if !equal(
                around("isOn", "whether the device blurs behind windows")?,
                boolean(true),
            ) {
                return Ok(fresh());
            }
            let radius = each(read)
                .rev()
                .find(|f| string_value(f.field("path")).ends_with("adius"))
                .ok_or_else(|| missing("The facts do not include the radius of the blur"))?;
            let amount = number(radius.field("value"), radius.field("path"))?;
            let blur = select("blur", object([("radius", amount)]))?;
            let extra = model(
                "backdropBlur",
                "length",
                blur,
                radius.field("unit"),
                rule.field("on"),
            );
            Ok(gives(like(&[text("model"), NONE, extra])?))
        }
        "windowWidth" => {
            let enabled = equal(given(text("usePlatformDefaultWidth"))?, boolean(true));
            let width = if enabled {
                around("widest", "the usual width of such a window on the device")?
            } else {
                NONE
            };
            placed(
                display(object([
                    ("enabled", boolean(enabled)),
                    ("widest", width),
                    ("name", rule.field("widest")),
                    ("gives", gives_key()),
                    ("on", rule.field("on")),
                ]))?,
                NONE,
            )
        }
        "popupPlace" => {
            let find = |clip| {
                each(read)
                    .rev()
                    .find(|f| string_value(f.field("path")).ends_with(".clippingEnabled") == clip)
                    .unwrap_or(NONE)
                    .field("value")
            };
            let point = find(false).field("result");
            if !truth(point) {
                return Err(missing(
                    "The place of the popup is code of the app, and the facts do not include the point it returns",
                ));
            }
            let input = object([
                ("x", number(point.field("x"), text("x"))?),
                ("y", number(point.field("y"), text("y"))?),
            ]);
            if !equal(find(true), boolean(false)) {
                set(
                    input,
                    text("screen"),
                    size(around("screen", "the size of the screen")?, "the screen")?,
                );
                set(
                    input,
                    text("popup"),
                    size(
                        around("popup", "the laid-out size of the popup")?,
                        "the popup",
                    )?,
                );
            }
            set(input, text("gives"), gives_key());
            placed(display(input)?, NONE)
        }
        "layoutResult" => {
            let fact = last();
            placed(
                display(object([
                    ("result", fact.field("value").field("result")),
                    ("path", fact.field("path")),
                    ("gives", gives_key()),
                    ("on", rule.field("on")),
                ]))?,
                NONE,
            )
        }
        "tabPlace" => {
            let v = last().field("value");
            let args = fresh();
            if v != NONE && !null(v) {
                for key in v.fields() {
                    let item = get(v, key);
                    set(args, key, or(item.field("value"), item))
                }
            }
            let input = object([
                ("tab", or(args.field("currentTabPosition"), NONE)),
                ("index", args.field("selectedTabIndex")),
                ("name", rule.field("tab")),
                (
                    "matchContent",
                    boolean(equal(args.field("matchContentSize"), boolean(true))),
                ),
                ("gives", gives_key()),
            ]);
            let out = display(input)?;
            if !out.yes("measure") {
                return placed(out, NONE);
            }
            let tab = call(
                c.field("around"),
                &[out.field("measure"), text("the place of the selected tab")],
            )?;
            set(input, text("tab"), or(tab, Js(7)));
            placed(display(input)?, NONE)
        }
        "parallax" => {
            let shape = last().field("value").field("shape").field("value");
            let orientation = around("orientation", "the axis on which the carousel scrolls")?;
            let dims = size(around("size", "the laid-out size of the item")?, "the item")?;
            let info = around("item", "how the carousel cuts and moves the item")?;
            let measured = |key: &str| number(info.field(key), text(key));
            let out = select(
                "carousel",
                object([
                    ("orientation", orientation),
                    ("width", dims.field("width")),
                    ("height", dims.field("height")),
                    ("start", measured("maskStart")?),
                    ("end", measured("maskEnd")?),
                    ("moved", measured("parallax")?),
                    ("shape", shape),
                ]),
            )?;
            let outline = object([
                ("shape", text("Outline")),
                ("outline", out.field("outline")),
            ]);
            let clip = like(&[
                gives_key().field("clip"),
                object([("shape", wrap(outline))]),
            ])?;
            let offset = like(&[
                gives_key().field("offset"),
                out.field("offset"),
                object([("on", text("content"))]),
            ])?;
            Ok(object([("gives", list(&[clip, offset]))]))
        }
        "laterFacts" => {
            let facts = last().field("value").field("facts");
            if !is_array(facts) {
                return Err(missing(&format!(
                    "{} is code of the app, and the facts do not include the properties it sets",
                    string_value(last().field("path"))
                )));
            }
            let rows = array();
            for fact in each(facts) {
                let extra = fresh();
                for key in ["unit", "state"] {
                    if fact.yes(key) {
                        set(extra, text(key), fact.field(key))
                    }
                }
                set(extra, text("rule"), rule.field("by"));
                append(
                    rows,
                    like(&[fact.field("path"), fact.field("value"), extra])?,
                );
            }
            Ok(object([("last", rows)]))
        }
        _ => Err(missing("Unknown Compose placement")),
    }
}
