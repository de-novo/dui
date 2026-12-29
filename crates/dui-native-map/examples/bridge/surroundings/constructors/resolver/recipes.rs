//! Route known constructors and preserve references selected by the SDK plan.
use super::*;
#[derive(Clone, Copy)]
enum Recipe {
    Construct,
    Record,
    Shape,
    Font,
}
fn category(name: &str) -> Option<Recipe> {
    Some(match name {
        "rgb" | "gray" | "hsb" | "timesAlpha" | "withAlpha" | "prominence" | "mix"
        | "byAppearance" | "gradientColors" | "gradientStops" | "ownGradient"
        | "linearGradient" | "radialGradient" | "ellipticalGradient" | "angularGradient"
        | "angle" | "rect" | "affine" | "affineTranslate" | "affineRotate" | "affineScale"
        | "affineConcat" | "affineInvert" | "matrix" | "matrixTranslate" | "matrixScale"
        | "matrixRotate" | "matrixConcat" | "matrixInvert" | "matrixProjection" | "matrixFrom" => {
            Recipe::Construct
        }
        "same" | "record" | "textTab" | "uniform" | "passed" | "buttonBorder" | "glassTint"
        | "gridFlexible" | "meshGradient" | "imagePaint" => Recipe::Record,
        "symbolConfiguration"
        | "insetByCorners"
        | "capsuleCorners"
        | "containerRelative"
        | "shape"
        | "cornerSet" => Recipe::Shape,
        "textStyle" | "systemFont" | "fontWith" | "boldFont" | "scaleFont" | "descriptorFont"
        | "namedFont" | "fontTraits" | "fontAttributes" | "fontAttribute" | "scaledFont"
        | "scaledValue" | "scaledMetric" => Recipe::Font,
        _ => return None,
    })
}
pub(super) fn catalog() -> Outcome {
    let rows = request("entries", builtins::nil())?;
    let mut seen = std::collections::BTreeSet::new();
    for row in entries(rows) {
        let key = at(row, 0);
        let recipe = at(row, 1).field("make");
        if !seen.insert(string_value(key)) {
            return Err(builtins::raised(
                "Error",
                add(text("Duplicate native value "), key),
            ));
        }
        if truth(recipe) && category(&string_value(recipe)).is_none() {
            return Err(builtins::raised(
                "Error",
                add(text("Unknown value recipe "), recipe),
            ));
        }
    }
    Ok(rows)
}
fn construct(recipe: Js, args: Js, context: Js) -> Outcome {
    let types = fresh();
    for k in args.fields() {
        define(types, k, tag(get(args, k).field("value"))?)
    }
    let stops = args.field("stops").field("value");
    let stop_types = if is_array(stops) {
        let out = array();
        for stop in entries(stops) {
            append(out, tag(stop)?)
        }
        out
    } else {
        NONE
    };
    let receiver = context
        .field("written")
        .field("self")
        .field("value")
        .field("api");
    let env = context.field("environment");
    let value = object([
        ("args", args),
        ("types", types),
        ("stopTypes", stop_types),
        ("receiver", receiver),
        ("labels", context.field("labels")),
        ("shares", context.field("shares")),
        ("environment", appearance(env)),
    ]);
    let result = builtins::wire(object([("recipe", recipe), ("value", value)]))?;
    if !truth(result) {
        return Ok(NONE);
    }
    if result.yes("reason") {
        return issue(result.field("reason"));
    }
    if result.yes("parameter") {
        return Ok(get(args, result.field("parameter")));
    }
    if result.yes("api") {
        return arg(
            wrap(object([("api", result.field("api"))])),
            context.field("platform"),
            env,
            0,
        );
    }
    let value = result.field("value");
    if result.is("source", "gradient") {
        set(
            value,
            text("colors"),
            args.field("gradient").field("value").field("colors"),
        )
    }
    if result.is("source", "colors") {
        set(value, text("colors"), args.field("colors").field("value"))
    }
    if result.is("source", "stops") {
        let colors = array();
        for stop in entries(stops) {
            append(colors, stop.field("color").field("value"))
        }
        set(value, text("colors"), colors)
    }
    typed(result.field("kind"), value, NONE)
}
fn record_value(name: Js, args: Js, c: Js) -> Outcome {
    let border = c.field("environment").field("buttonBorderShape");
    let options = object([("type", c.field("type")), ("members", c.field("members"))]);
    let receiver = args.field("self").field("value");
    let result = request(
        "make",
        object([
            ("make", name),
            ("args", args),
            ("options", options),
            ("receiver", tag(receiver)?),
            (
                "border",
                if absent(border) {
                    border
                } else {
                    boolean(true)
                },
            ),
        ]),
    )?;
    if !truth(result) {
        return Ok(NONE);
    }
    if result.yes("reason") {
        return issue(result.field("reason"));
    }
    if result.yes("border") || result.yes("api") {
        let v = if result.yes("border") {
            border
        } else {
            object([("api", result.field("api"))])
        };
        return arg(wrap(v), c.field("platform"), fresh(), 0);
    }
    let item = args.field("value");
    if result.field("copy") != NONE {
        return Ok(if result.yes("copy") {
            spread(fresh(), item)
        } else {
            item
        });
    }
    let value = if result.yes("record") {
        args
    } else if result.yes("members") {
        let out = fresh();
        for k in entries(result.field("members")) {
            define(out, k, item)
        }
        out
    } else if result.yes("member") {
        let out = fresh();
        define(out, result.field("member"), args);
        out
    } else if result.yes("tint") {
        spread(receiver, object([("tint", args.field("color"))]))
    } else if result.yes("image") {
        let mut part = result.field("part");
        if absent(part) {
            part = args.field("sourceRect").field("value")
        }
        return typed(
            text("imagePaint"),
            object([
                ("image", get(args, result.field("image")).field("value")),
                ("part", part),
                ("scale", result.field("scale")),
            ]),
            NONE,
        );
    } else {
        let v = result.field("value");
        if result.yes("colors") {
            set(
                v,
                text("colors"),
                get(args, result.field("colors")).field("value"),
            );
            let background = args.field("background").field("value");
            set(
                v,
                text("background"),
                if absent(background) {
                    v.field("background")
                } else {
                    background
                },
            )
        }
        v
    };
    typed(result.field("kind"), value, NONE)
}
pub(super) fn make(name: Js, args: Js, context: Js) -> Outcome {
    let key = string_value(name);
    match category(&key) {
        Some(Recipe::Construct) => construct(name, args, context),
        Some(Recipe::Record) => record_value(name, args, context),
        Some(Recipe::Shape) => shapes::apply(&key, args, context),
        Some(Recipe::Font) => fonts::apply(name, args, context),
        None => Ok(NONE),
    }
}
