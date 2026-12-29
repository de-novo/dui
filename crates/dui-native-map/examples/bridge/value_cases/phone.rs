//! Phone-only inputs and runtime metadata for the same SDK calls.
use super::*;
fn paint(color: Js) -> Js {
    fact("UIKit.UIView.backgroundColor", color)
}
fn effect(value: Js) -> Js {
    fact("UIKit.UIVisualEffectView.effect", value)
}
fn materials(target: Js, colors: Js) {
    let (white, red) = (colors.field("WHITE"), colors.field("RED"));
    let background = [red, colors.field("GREEN"), colors.field("BLUE"), white];
    let foreground = [white, rgba([0, 0, 0, 255]), red, rgba([255, 255, 255, 128])];
    let over = |blur: &str, extra: Js| {
        let mut blocks = Vec::new();
        for (i, color) in background.into_iter().enumerate() {
            blocks.push(view(
                "UIView",
                [i as f64 * 40., 0., 40., 120.],
                &[paint(color)],
                NONE,
            ))
        }
        let material = effect(object([("blurEffect.style", wrap(text(blur)))]));
        blocks.push(view(
            "UIVisualEffectView",
            [20., 20., 120., 80.],
            &[material],
            extra,
        ));
        let root = view(
            "UIView",
            [0., 0., 160., 120.],
            &[paint(white)],
            children(&blocks),
        );
        object([
            ("size", size(160., 120.)),
            ("scenes", list(&[text("light"), text("dark")])),
            ("root", root),
        ])
    };
    for (key, blur) in [
        ("ultra-thin", "systemUltraThinMaterial"),
        ("thin", "systemThinMaterial"),
        ("regular", "systemMaterial"),
        ("thick", "systemThickMaterial"),
        ("chrome", "systemChromeMaterial"),
    ] {
        store(target, &format!("material-{key}"), over(blur, NONE))
    }
    for style in [
        "label",
        "secondaryLabel",
        "tertiaryLabel",
        "quaternaryLabel",
        "fill",
        "secondaryFill",
        "tertiaryFill",
        "separator",
    ] {
        let name = style
            .chars()
            .fold(String::from("vibrant-"), |mut name, ch| {
                if ch.is_ascii_uppercase() {
                    name.push('-')
                }
                name.push(ch.to_ascii_lowercase());
                name
            });
        let mut blocks = Vec::new();
        for (i, color) in foreground.into_iter().enumerate() {
            blocks.push(view(
                "UIView",
                [10., 4. + i as f64 * 19., 100., 15.],
                &[paint(color)],
                NONE,
            ))
        }
        let blur = "systemMaterial";
        let v = effect(object([
            ("vibrancyEffect.style", wrap(text(style))),
            ("vibrancyEffect.effect.style", wrap(text(blur))),
        ]));
        let inner = view(
            "UIVisualEffectView",
            [0., 0., 120., 80.],
            &[v],
            children(&blocks),
        );
        store(target, &name, over(blur, children(&[inner])))
    }
}
fn sides(t: f64, l: f64, b: f64, r: f64) -> Js {
    object([
        ("top", dp(numeric(t))),
        ("left", dp(numeric(l))),
        ("bottom", dp(numeric(b))),
        ("right", dp(numeric(r))),
    ])
}
fn popovers(target: Js, blue: Js) {
    let even = sides(10., 10., 10., 10.);
    for (key, direction, x, y, margins) in [
        ("up", "up", 130., 40., even),
        ("down", "down", 130., 160., even),
        ("left", "left", 40., 100., even),
        ("right", "right", 220., 100., even),
        ("arrow-small", "up", 130., 40., even),
        ("margin-left", "up", 50., 40., sides(10., 40., 10., 10.)),
        ("margin-right", "up", 210., 40., sides(10., 10., 10., 40.)),
        ("margin-top", "left", 40., 50., sides(40., 10., 10., 10.)),
        (
            "margin-bottom",
            "left",
            40.,
            170.,
            sides(10., 10., 40., 10.),
        ),
    ] {
        let (base, height) = if key == "arrow-small" {
            (20., 8.)
        } else {
            (30., 18.)
        };
        let content = object([("width", dp(numeric(120.))), ("height", dp(numeric(60.)))]);
        let facts = list(&[
            paint(blue),
            fact("UIKit.UIViewController.preferredContentSize", content),
            fact(
                "UIKit.UIPopoverPresentationController.permittedArrowDirections",
                text(direction),
            ),
            fact(
                "UIKit.UIPopoverPresentationController.popoverLayoutMargins",
                margins,
            ),
            fact(
                "UIKit.UIPopoverPresentationController.canOverlapSourceViewRect",
                boolean(true),
            ),
            distance("UIKit.UIPopoverBackgroundViewMethods.arrowBase()", base),
            distance("UIKit.UIPopoverBackgroundViewMethods.arrowHeight()", height),
            fact(
                "UIKit.UIPopoverBackgroundViewMethods.contentViewInsets()",
                sides(6., 6., 6., 6.),
            ),
        ]);
        let popover = object([("view", text("UIView")), ("facts", facts)]);
        let anchor = view("UIView", [x, y, 40., 20.], &[], NONE);
        let extra = object([("children", list(&[anchor])), ("popover", list(&[popover]))]);
        let root = view("UIView", [0., 0., 300., 240.], &[], extra);
        store(
            target,
            &format!("popover-{key}"),
            object([("size", size(300., 240.)), ("root", root)]),
        )
    }
}
fn runtime(node: Js, env: Js) -> Js {
    let out = copy(node);
    let original = node.field("facts");
    let facts = array();
    for i in 0..length(original) {
        let row = at(original, i);
        let more = spread(object([("environment", env)]), at(row, 3));
        append(facts, list(&[at(row, 0), at(row, 1), at(row, 2), more]))
    }
    store(out, "facts", facts);
    if node.yes("children") {
        let nested = node.field("children");
        let children = array();
        for i in 0..length(nested) {
            append(children, runtime(at(nested, i), env))
        }
        store(out, "children", children)
    }
    out
}
fn difference(name: &str, bars: Js) -> Option<Js> {
    match name {
        "text-letterpress" => Some(text(
            "dui does not draw the dark upper edge of pressed letters.",
        )),
        "constraint-hugging"
        | "constraint-hugging-last"
        | "constraint-resistance"
        | "constraint-resistance-last"
        | "constraint-glyph-start"
        | "constraint-wrapped"
        | "constraint-baseline"
        | "constraint-last-baseline" => Some(text(
            "An iPhone puts the baseline of a label on a whole point, and dui on the device pixel under its place.",
        )),
        "text-struck-words" => Some(text(
            "The line through words is one point thick on an iPhone and one and a half in dui.",
        )),
        "redacted-lines" => Some(bars.field("what")),
        _ => None,
    }
}
pub(super) fn cases(uikit: Js, colors: Js, system: Js, bars: Js) -> Js {
    let system = object(["os", "catalyst", "idiom"].map(|k| (k, system.field(k))));
    let env = object([("system", system)]);
    let original = copy(uikit);
    materials(original, colors);
    popovers(original, colors.field("BLUE"));
    let out = fresh();
    for key in original.fields() {
        let source = get(original, key);
        let item = fresh();
        for field in source.fields() {
            if !equal(field, text("gap")) {
                set(item, field, get(source, field))
            }
        }
        store(item, "root", runtime(source.field("root"), env));
        if let Some(what) = difference(&collection::string_value(key), bars) {
            store(item, "gap", gap(what))
        }
        set(out, key, item)
    }
    out
}

// The input audit reads the popovers before phone metadata is attached.
#[unsafe(no_mangle)]
pub extern "C" fn case_popovers() -> u32 {
    let out = fresh();
    popovers(out, Js(1));
    out.0
}
