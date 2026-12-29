//! SwiftUI modifier order, shared stack styles and concentric UIKit corners.
use super::*;
pub(super) fn modifier(path: &str, value: Js) -> Js {
    fact(&format!("SwiftUICore.View.{path}"), value)
}
pub(super) fn ink(blue: Js) -> Js {
    object([("style.color", wrap(blue))])
}
pub(super) fn title() -> Js {
    object([("api", text("SwiftUICore.Font.title"))])
}
pub(super) fn hosted(w: f64, h: f64, child: Js) -> Js {
    object([
        ("size", size(w, h)),
        (
            "root",
            view("SwiftUI", [0., 0., w, h], &[], children(&[child])),
        ),
    ])
}
pub(super) fn stack(extra: &[Js], items: &[Js]) -> Js {
    let mut facts = vec![fact(
        "SwiftUICore.HStack.init(alignment:spacing:content:)",
        object([
            ("alignment", wrap(text("center"))),
            ("spacing", dp(numeric(8.))),
        ]),
    )];
    facts.extend(extra);
    object([
        ("view", text("HStack")),
        ("facts", list(&facts)),
        ("children", list(items)),
    ])
}
fn corner(call: &str, key: &str, n: f64) -> Js {
    let radius = object([
        ("api", text(&format!("UIKit.UICornerRadius.{call}"))),
        ("args", object([(key, dp(numeric(n)))])),
    ]);
    let conf = object([
        ("api", text("UIKit.UICornerConfiguration.corners(radius:)")),
        ("args", object([("radius", wrap(radius))])),
    ]);
    fact(
        "UIKit.UIView.cornerConfiguration",
        object([("configuration", wrap(conf))]),
    )
}
pub(super) fn stacks(colors: Js) -> Js {
    let blue = colors.field("BLUE");
    let font = title();
    let style = ink(blue);
    let row = |width, labels: &[(&str, f64)]| {
        let items = labels
            .iter()
            .map(|&(s, rank)| {
                let mut facts = vec![
                    modifier("font(_:)", font),
                    modifier("foregroundStyle(_:)", style),
                    modifier("lineLimit(_:)", numeric(1.)),
                ];
                if rank > 0. {
                    facts.push(modifier("layoutPriority(_:)", numeric(rank)))
                }
                object([
                    ("view", text("Text")),
                    ("text", text(s)),
                    ("facts", list(&facts)),
                ])
            })
            .collect::<Vec<_>>();
        hosted(width, 40., stack(&[], &items))
    };
    let nested = |frame, min| {
        let inner = view(
            "UIView",
            frame,
            &[
                paint(colors.field("GREEN")),
                corner("containerConcentric(minimum:)", "minimum", min),
            ],
            NONE,
        );
        let root = view(
            "UIView",
            [4., 4., 88., 72.],
            &[paint(blue), corner("fixed(_:)", "radius", 24.)],
            children(&[inner]),
        );
        object([("size", size(96., 80.)), ("root", root)])
    };
    object([
        (
            "space-first",
            row(280., &[("Harbour lights", 1.), ("Another label", 0.)]),
        ),
        (
            "space-second",
            row(280., &[("Harbour lights", 0.), ("Another label", 1.)]),
        ),
        (
            "space-ranks",
            row(
                290.,
                &[("A first label", 0.), ("Lantern", 2.), ("Bridge", 1.)],
            ),
        ),
        ("corners-even", nested([8., 8., 72., 56.], 0.)),
        ("corners-uneven", nested([16., 8., 64., 48.], 0.)),
        ("corners-least", nested([20., 20., 48., 32.], 6.)),
    ])
}
fn symbol(name: &str, colors: &[Js], path: &str, option: Js, value: Js) -> Js {
    let style = if colors.len() == 1 {
        ink(colors[0])
    } else {
        let out = fresh();
        for (key, &color) in ["primary.color", "secondary.color", "tertiary.color"]
            .into_iter()
            .zip(colors)
        {
            store(out, key, wrap(color))
        }
        out
    };
    let facts = list(&[
        modifier("font(_:)", object([("size", dp(numeric(40.)))])),
        modifier(
            &format!("foregroundStyle({})", "_:".repeat(colors.len())),
            style,
        ),
        modifier(path, option),
    ]);
    hosted(
        72.,
        72.,
        object([
            ("view", text("Image")),
            ("symbol", object([("name", text(name)), ("value", value)])),
            ("facts", facts),
        ]),
    )
}
pub(super) fn symbols(colors: Js) -> Js {
    let (blue, red, green) = (
        colors.field("BLUE"),
        colors.field("RED"),
        colors.field("GREEN"),
    );
    let out = fresh();
    for form in [
        "circle",
        "square",
        "fill",
        "slash",
        "circle-fill",
        "square-fill",
        "circle-fill-slash",
    ] {
        let name = if form.contains("slash") {
            "bell"
        } else {
            "heart"
        };
        store(
            out,
            &format!("symbol-form-{form}"),
            symbol(
                name,
                &[blue],
                "symbolVariant(_:)",
                list(&form.split('-').map(text).collect::<Vec<_>>()),
                NONE,
            ),
        );
    }
    for scale in ["small", "medium", "large"] {
        store(
            out,
            &format!("symbol-scale-{scale}"),
            symbol("star.fill", &[blue], "imageScale(_:)", text(scale), NONE),
        )
    }
    for (key, name, palette, mode) in [
        (
            "monochrome",
            "exclamationmark.triangle.fill",
            &[red][..],
            "monochrome",
        ),
        (
            "hierarchical",
            "person.3.sequence.fill",
            &[blue],
            "hierarchical",
        ),
        (
            "multicolor",
            "externaldrive.fill.badge.plus",
            &[blue],
            "multicolor",
        ),
        (
            "palette",
            "person.crop.circle.badge.plus",
            &[red, blue],
            "palette",
        ),
        (
            "palette-three",
            "person.3.sequence.fill",
            &[red, blue, green],
            "palette",
        ),
    ] {
        store(
            out,
            &format!("symbol-{key}"),
            symbol(name, palette, "symbolRenderingMode(_:)", text(mode), NONE),
        )
    }
    for mode in ["flat", "gradient"] {
        store(
            out,
            &format!("symbol-{mode}"),
            symbol(
                "circle.fill",
                &[blue],
                "symbolColorRenderingMode(_:)",
                text(mode),
                NONE,
            ),
        )
    }
    for (mode, name) in [("color", "wifi"), ("draw", "thermometer.high")] {
        store(
            out,
            &format!("symbol-value-{mode}"),
            symbol(
                name,
                &[blue],
                "symbolVariableValueMode(_:)",
                text(mode),
                numeric(0.4),
            ),
        )
    }
    out
}
