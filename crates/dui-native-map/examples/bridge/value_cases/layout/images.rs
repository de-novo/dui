use super::*;
fn image(id: &str, picture: &str, facts: &[Js]) -> Js {
    object([
        ("id", text(id)),
        ("view", text("UIImageView")),
        ("picture", text(picture)),
        ("facts", list(facts)),
    ])
}
fn scale() -> Js {
    fact("UIKit.UIImage.scale", numeric(2.))
}
pub(in super::super) fn cases(colors: Js) -> Js {
    let exact = |w, h, items: &[Js]| {
        let case = place(colors, w, h, items);
        store(case, "exact", boolean(true));
        case
    };
    let aligned = |sized| {
        let insets = object(
            [("top", 4.), ("left", 6.), ("bottom", 2.), ("right", 8.)]
                .map(|(key, value)| (key, dp(numeric(value)))),
        );
        let mut facts = vec![
            scale(),
            fact("UIKit.UIImage.withAlignmentRectInsets(_:)", insets),
        ];
        if sized {
            facts.push(fact(
                "UIKit.NSLayoutDimension.constraint(equalToConstant:)",
                object([
                    ("self", wrap(text("heightAnchor"))),
                    ("c", dp(numeric(24.))),
                ]),
            ))
        }
        facts.extend([edge("leading", 16.), edge("top", 16.)]);
        exact(
            100.,
            100.,
            &[
                image("outer", "mark", &facts),
                image(
                    "beside",
                    "blue",
                    &[
                        scale(),
                        eq("leading", "#outer", "trailing", 0.),
                        eq("top", "#outer", "top", 0.),
                    ],
                ),
                image(
                    "below",
                    "red",
                    &[
                        scale(),
                        eq("leading", "#outer", "leading", 0.),
                        eq("top", "#outer", "bottom", 0.),
                    ],
                ),
            ],
        )
    };
    let alone = |name, n, extra: &[Js]| {
        let mut facts = vec![edge("leading", 8.), edge("top", 8.), scale()];
        facts.extend(extra);
        exact(n, n, &[image("picture", name, &facts)])
    };
    let mode = |v| fact("UIKit.UIImage.renderingMode", text(v));
    let out = object([
        ("image-aligned", aligned(false)),
        ("image-aligned-sized", aligned(true)),
        ("image-scale", alone("stripes", 112., &[])),
        (
            "image-template",
            alone(
                "mark",
                56.,
                &[
                    mode("alwaysTemplate"),
                    fact("UIKit.UIImageView.tintColor", colors.field("RED")),
                ],
            ),
        ),
        (
            "image-tinted",
            alone(
                "mark",
                56.,
                &[fact(
                    "UIKit.UIImage.withTintColor(_:)",
                    colors.field("BLUE"),
                )],
            ),
        ),
        (
            "image-original",
            alone("mark", 56., &[mode("alwaysOriginal")]),
        ),
    ]);
    for (key, h, call, n) in [
        ("hugs", 120., "ContentHugging", 251.),
        ("shrinks", 72., "ContentCompressionResistance", 740.),
    ] {
        for suffix in ["", "-second"] {
            let mut upper = vec![scale(), edge("leading", 8.), edge("top", 8.)];
            let mut lower = vec![
                scale(),
                edge("leading", 8.),
                eq("top", "#upper", "bottom", 8.),
                edge("bottom", -8.),
            ];
            let target = if suffix.is_empty() {
                &mut upper
            } else {
                &mut lower
            };
            target.push(keeps(call, n, "vertical"));
            store(
                out,
                &format!("constraint-{key}-height{suffix}"),
                exact(
                    60.,
                    h,
                    &[
                        image("upper", "blue", &upper),
                        image("lower", "red", &lower),
                    ],
                ),
            )
        }
    }
    out
}
