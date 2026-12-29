//! Inputs shared by the SDK measurement hosts and the model converter.
//! These describe what the app sets, never a drawing or a verdict.
use super::*;
mod appkit;
mod controls;
mod layers;
mod layout;
mod phone;
mod swift;
mod texts;

fn rgba(bytes: [u8; 4]) -> Js {
    list(&bytes.map(|n| numeric(f64::from(n))))
}
#[unsafe(no_mangle)]
pub extern "C" fn case_colors() -> u32 {
    object([
        ("BLUE", rgba([0, 96, 224, 255])),
        ("RED", rgba([216, 48, 40, 255])),
        ("GREEN", rgba([32, 144, 72, 255])),
        ("GREY", rgba([120, 120, 128, 255])),
        ("WHITE", rgba([255, 255, 255, 255])),
    ])
    .0
}
fn dp(value: Js) -> Js {
    object([("value", value), ("unit", text("dp"))])
}
fn rect([x, y, width, height]: [Js; 4]) -> Js {
    object([
        ("x", dp(x)),
        ("y", dp(y)),
        ("width", dp(width)),
        ("height", dp(height)),
    ])
}
fn size(w: f64, h: f64) -> Js {
    list(&[numeric(w), numeric(h)])
}
fn fact(path: &str, value: Js) -> Js {
    list(&[text(path), value])
}
fn distance(path: &str, n: f64) -> Js {
    list(&[text(path), numeric(n), text("dp")])
}
fn store(target: Js, name: &str, value: Js) {
    set(target, text(name), value)
}
fn framed(path: &str, kind: Js, frame: [Js; 4], facts: Js, extra: Js) -> Js {
    let all = list(&[fact(path, rect(frame))]);
    collection::extend(all, facts);
    spread(object([("view", kind), ("facts", all)]), extra)
}
fn view(kind: &str, frame: [f64; 4], facts: &[Js], extra: Js) -> Js {
    framed(
        "UIKit.UIView.frame",
        text(kind),
        frame.map(numeric),
        list(facts),
        extra,
    )
}
fn children(values: &[Js]) -> Js {
    object([("children", list(values))])
}
fn gap(what: Js) -> Js {
    object([("of", text("dui")), ("what", what)])
}

#[unsafe(no_mangle)]
pub extern "C" fn case_dp() -> u32 {
    dp(Js(1)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn case_rect() -> u32 {
    rect([Js(1), Js(2), Js(3), Js(4)]).0
}
#[unsafe(no_mangle)]
pub extern "C" fn case_view() -> u32 {
    input_frame("UIKit.UIView.frame")
}
#[unsafe(no_mangle)]
pub extern "C" fn case_layer() -> u32 {
    input_frame("QuartzCore.CALayer.frame")
}
fn input_frame(path: &str) -> u32 {
    framed(
        path,
        Js(1),
        [0, 1, 2, 3].map(|i| at(Js(2), i)),
        Js(3),
        Js(4),
    )
    .0
}
#[unsafe(no_mangle)]
pub extern "C" fn value_inputs() -> u32 {
    let (colors, system, null) = (Js(1), Js(2), Js(3));
    let uikit = layers::cases(colors);
    let texts = texts::cases(colors);
    let stacks = swift::stacks(colors);
    for group in [
        texts,
        swift::symbols(colors),
        stacks,
        layout::cases(colors, null),
        layout::images(colors),
        controls::cases(colors),
    ] {
        for key in group.fields() {
            set(uikit, key, get(group, key))
        }
    }
    let bars = uikit.field("redacted-lines").field("gap");
    let cases = object([
        ("uikit", uikit),
        ("appkit", appkit::cases(colors)),
        ("iphone", phone::cases(uikit, colors, system, bars)),
    ]);
    object([("cases", cases), ("texts", texts), ("stacks", stacks)]).0
}
fn paint(color: Js) -> Js {
    fact("UIKit.UIView.backgroundColor", color)
}
fn strings(items: &[&str]) -> Js {
    list(&items.iter().map(|s| text(s)).collect::<Vec<_>>())
}
fn font(pt: f64, name: &str) -> Js {
    fact(
        "UIKit.UILabel.font",
        object([
            ("pointSize", dp(numeric(pt))),
            ("familyName", wrap(text(name))),
        ]),
    )
}
