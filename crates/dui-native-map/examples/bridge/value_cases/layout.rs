//! Auto Layout anchors shared by image, label and container inputs.
use super::*;
mod images;
pub(super) use images::cases as images;
fn anchor(item: &str, attr: &str) -> Js {
    wrap(object([
        ("item", text(item)),
        ("attribute", text(&format!("{attr}Anchor"))),
    ]))
}
fn tie(relation: &str, own: &str, item: &str, attr: &str, c: f64, priority: Js) -> Js {
    let args = object([
        ("self", wrap(text(&format!("{own}Anchor")))),
        ("anchor", anchor(item, attr)),
        ("c", dp(numeric(c))),
    ]);
    if priority != NONE {
        store(args, "priority", wrap(priority))
    }
    fact(
        &format!("UIKit.NSLayoutAnchor.constraint({relation}:constant:)"),
        args,
    )
}
fn eq(own: &str, item: &str, attr: &str, c: f64) -> Js {
    tie("equalTo", own, item, attr, c, NONE)
}
fn edge(name: &str, offset: f64) -> Js {
    eq(name, "superview", name, offset)
}
fn keeps(call: &str, priority: f64, axis: &str) -> Js {
    fact(
        &format!("UIKit.UIView.set{call}Priority(_:for:)"),
        object([
            ("priority", wrap(numeric(priority))),
            ("axis", wrap(text(axis))),
        ]),
    )
}
fn place(colors: Js, w: f64, h: f64, items: &[Js]) -> Js {
    object([
        ("size", size(w, h)),
        (
            "root",
            view(
                "UIView",
                [0., 0., w, h],
                &[paint(colors.field("GREY"))],
                children(items),
            ),
        ),
    ])
}
fn block(id: &str, color: Js, extra: &[Js]) -> Js {
    let mut facts = vec![paint(color)];
    facts.extend(extra);
    object([
        ("id", text(id)),
        ("view", text("UIView")),
        ("facts", list(&facts)),
    ])
}
fn label(id: &str, s: &str, pt: f64, white: Js, extra: &[Js]) -> Js {
    let mut facts = vec![
        font(pt, "Helvetica Neue"),
        fact("UIKit.UILabel.textColor", white),
        fact("UIKit.UILabel.lineBreakMode", text("byTruncatingTail")),
        fact(
            "UIKit.UILabel.allowsDefaultTighteningForTruncation",
            boolean(false),
        ),
    ];
    facts.extend(extra);
    object([
        ("id", text(id)),
        ("view", text("UILabel")),
        ("text", text(s)),
        ("facts", list(&facts)),
    ])
}
fn lines(n: f64) -> Js {
    fact("UIKit.UILabel.numberOfLines", numeric(n))
}
fn times(own: &str, item: &str, attr: &str, m: f64, c: f64) -> Js {
    fact(
        "UIKit.NSLayoutDimension.constraint(equalTo:multiplier:constant:)",
        object([
            ("self", wrap(text(&format!("{own}Anchor")))),
            ("anchor", anchor(item, attr)),
            ("m", wrap(numeric(m))),
            ("c", dp(numeric(c))),
        ]),
    )
}
fn made(first: &str, attr: &str, other: Js, other_attr: &str, c: f64, priority: Option<f64>) -> Js {
    let args = object([
        ("view1", wrap(text(first))),
        ("attr1", wrap(text(attr))),
        ("relation", wrap(text("equal"))),
        ("view2", wrap(other)),
        ("attr2", wrap(text(other_attr))),
        ("multiplier", wrap(numeric(1.))),
        ("c", dp(numeric(c))),
    ]);
    if let Some(p) = priority {
        store(args, "priority", wrap(numeric(p)))
    }
    fact(
        "UIKit.NSLayoutConstraint.init(item:attribute:relatedBy:toItem:attribute:multiplier:constant:)",
        args,
    )
}
fn format_line(names: &[&str], format: &str, opts: &[&str]) -> Js {
    let views = fresh();
    for name in names {
        store(views, name, text(&format!("#{name}")))
    }
    fact(
        "UIKit.NSLayoutConstraint.constraints(withVisualFormat:options:metrics:views:)",
        object([
            ("format", wrap(text(format))),
            ("opts", wrap(strings(opts))),
            ("metrics", wrap(object([("gap", numeric(10.))]))),
            ("views", wrap(views)),
        ]),
    )
}
fn later(colors: Js, null: Js) -> Js {
    let pin = |item, to, at, c| {
        object([
            (
                "api",
                text("UIKit.NSLayoutAnchor.constraint(equalTo:constant:)"),
            ),
            (
                "args",
                object([
                    ("self", anchor(item, "top")),
                    ("anchor", anchor(to, at)),
                    ("c", dp(numeric(c))),
                ]),
            ),
        ])
    };
    let space = pin("#bar", "#title", "bottom", 6.);
    store(space, "id", text("space"));
    let listed = fact(
        "UIKit.UIView.addConstraints(_:)",
        object([(
            "constraints",
            wrap(list(&[pin("#title", "self", "top", 8.), space])),
        )]),
    );
    let tall = |item, c, id| {
        list(&[
            text("UIKit.NSLayoutDimension.constraint(equalToConstant:)"),
            object([("self", anchor(item, "height")), ("c", dp(numeric(c)))]),
            null,
            object([("id", text(id))]),
        ])
    };
    let update = |member: &str, v, id| {
        list(&[
            text(&format!("UIKit.NSLayoutConstraint.{member}")),
            v,
            null,
            object([("of", text(id))]),
        ])
    };
    let format = |s| format_line(&["title", "bar"], s, &[]);
    let facts = [
        paint(colors.field("GREY")),
        format("H:|-gap-[title]-20-|"),
        format("H:[title]-(-60)-[bar(40)]"),
        listed,
        tall("#bar", 10., "thin"),
        tall("#bar", 24., "thick"),
        tall("#title", 44., "height"),
        update("constant", numeric(20.), "height"),
        update("constant", numeric(14.), "space"),
        update("isActive", boolean(false), "thin"),
    ];
    let items = [
        block("title", colors.field("BLUE"), &[]),
        block("bar", colors.field("RED"), &[]),
    ];
    object([
        ("size", size(160., 90.)),
        ("tree", boolean(true)),
        (
            "root",
            view("UIView", [0., 0., 160., 90.], &facts, children(&items)),
        ),
    ])
}
fn resized(colors: Js, w: f64, h: f64) -> Js {
    let masked = |color, frame, mask: &[&str]| {
        view(
            "UIView",
            frame,
            &[
                paint(colors.field(color)),
                fact("UIKit.UIView.autoresizingMask", strings(mask)),
            ],
            NONE,
        )
    };
    let result = place(
        colors,
        w,
        h,
        &[
            masked(
                "BLUE",
                [10., 10., 30., 20.],
                &["flexibleWidth", "flexibleBottomMargin"],
            ),
            masked(
                "GREEN",
                [50., 10., 40., 20.],
                &["flexibleLeftMargin", "flexibleHeight"],
            ),
            masked(
                "RED",
                [20., 40., 60., 10.],
                &[
                    "flexibleLeftMargin",
                    "flexibleRightMargin",
                    "flexibleTopMargin",
                ],
            ),
        ],
    );
    store(result.field("root"), "designed", size(100., 60.));
    result
}
pub(super) fn cases(colors: Js, null: Js) -> Js {
    let [blue, green, red, white] = ["BLUE", "GREEN", "RED", "WHITE"].map(|k| colors.field(k));
    let scene = |w, h, items: &[Js]| place(colors, w, h, items);
    let out = fresh();
    let add = |key: &str, v| store(out, &format!("constraint-{key}"), v);
    add(
        "edges",
        scene(
            120.,
            80.,
            &[block(
                "inner",
                blue,
                &[
                    edge("leading", 10.),
                    edge("trailing", -20.),
                    edge("top", 6.),
                    edge("bottom", -14.),
                ],
            )],
        ),
    );
    add(
        "shares",
        scene(
            160.,
            60.,
            &[
                block(
                    "one",
                    blue,
                    &[edge("leading", 8.), edge("top", 8.), edge("bottom", -8.)],
                ),
                block(
                    "two",
                    green,
                    &[
                        eq("leading", "#one", "trailing", 8.),
                        edge("trailing", -8.),
                        eq("top", "#one", "top", 0.),
                        times("width", "#one", "width", 2., 0.),
                        times("height", "self", "width", 0.25, 4.),
                    ],
                ),
            ],
        ),
    );
    add(
        "limits",
        scene(
            160.,
            60.,
            &[
                block(
                    "one",
                    blue,
                    &[
                        edge("centerX", 0.),
                        edge("top", 8.),
                        edge("height", -44.),
                        tie(
                            "lessThanOrEqualTo",
                            "width",
                            "superview",
                            "width",
                            -100.,
                            NONE,
                        ),
                        made("self", "width", null, "notAnAttribute", 140., Some(750.)),
                    ],
                ),
                block(
                    "two",
                    red,
                    &[
                        tie(
                            "greaterThanOrEqualTo",
                            "leading",
                            "#one",
                            "leading",
                            10.,
                            NONE,
                        ),
                        tie(
                            "equalTo",
                            "leading",
                            "superview",
                            "leading",
                            0.,
                            text("defaultLow"),
                        ),
                        edge("trailing", -4.),
                        eq("top", "#one", "bottom", 8.),
                        made("superview", "bottom", text("self"), "bottom", 8., None),
                    ],
                ),
            ],
        ),
    );
    for (key, w, call, a, b) in [
        ("hugging", 240., "ContentHugging", 252., 251.),
        (
            "resistance",
            140.,
            "ContentCompressionResistance",
            751.,
            749.,
        ),
    ] {
        for (suffix, first, second) in [("", a, b), ("-last", b, a)] {
            add(
                &format!("{key}{suffix}"),
                scene(
                    w,
                    40.,
                    &[
                        label(
                            "name",
                            "Harbour",
                            20.,
                            white,
                            &[
                                paint(blue),
                                lines(1.),
                                edge("leading", 8.),
                                edge("top", 8.),
                                keeps(call, first, "horizontal"),
                            ],
                        ),
                        label(
                            "price",
                            "Harbour",
                            20.,
                            white,
                            &[
                                paint(green),
                                lines(1.),
                                eq("leading", "#name", "trailing", 7.5),
                                edge("trailing", -8.5),
                                eq("top", "#name", "top", 0.),
                                keeps(call, second, "horizontal"),
                            ],
                        ),
                    ],
                ),
            );
        }
    }
    let format = |s, opts: &[&str]| format_line(&["one", "two", "three"], s, opts);
    let facts = [
        paint(colors.field("GREY")),
        format(
            "H:|-gap-[one(>=30,==40@700)]-[two(one)]-4-[three]-gap-|",
            &["alignAllTop", "alignAllBottom"],
        ),
        format("V:|-8-[one(gap)]-(>=20)-|", &[]),
        format("V:[one(30@900)]", &[]),
    ];
    let items = [
        block("one", blue, &[]),
        block("two", green, &[]),
        block("three", red, &[]),
    ];
    add(
        "formats",
        object([
            ("size", size(160., 80.)),
            (
                "root",
                view("UIView", [0., 0., 160., 80.], &facts, children(&items)),
            ),
        ]),
    );
    let half = scene(
        80.,
        40.,
        &[block(
            "half",
            blue,
            &[
                edge("leading", 10.5),
                eq("trailing", "superview", "leading", 60.5),
                edge("top", 8.),
                eq("bottom", "superview", "top", 28.),
            ],
        )],
    );
    store(half, "exact", boolean(true));
    store(
        half,
        "gap",
        object([
            ("of", text("host")),
            (
                "what",
                text(
                    "Mac Catalyst puts the origin of a frame on a whole point, also where a half point is a whole device pixel. An iPhone puts it on the half point.",
                ),
            ),
        ]),
    );
    add("half-point", half);
    let glyph = scene(
        120.,
        40.,
        &[label(
            "name",
            "Lantern",
            20.,
            white,
            &[paint(blue), lines(1.), edge("leading", 8.), edge("top", 8.)],
        )],
    );
    store(
        glyph,
        "gap",
        gap(text(
            "dui places a glyph up to a quarter of a device pixel to the left of where UIKit draws it.",
        )),
    );
    add("glyph-start", glyph);
    add("later", later(colors, null));
    add("mask-grown", resized(colors, 170., 90.));
    add("mask-shrunk", resized(colors, 86., 54.));
    add(
        "wrapped",
        scene(
            180.,
            100.,
            &[
                label(
                    "name",
                    "The harbour lights go out one after another",
                    17.,
                    white,
                    &[
                        paint(blue),
                        lines(0.),
                        edge("leading", 8.),
                        edge("top", 8.),
                        edge("trailing", -30.),
                    ],
                ),
                block(
                    "rule",
                    red,
                    &[
                        edge("leading", 8.),
                        eq("top", "#name", "bottom", 6.),
                        eq("trailing", "#name", "trailing", 0.),
                        edge("bottom", -4.),
                    ],
                ),
            ],
        ),
    );
    for (key, h, s, n, base) in [
        ("baseline", 60., "Harbour", 1., "firstBaseline"),
        ("last-baseline", 80., "Harbour lights", 0., "lastBaseline"),
    ] {
        add(
            key,
            scene(
                180.,
                h,
                &[
                    label(
                        "name",
                        s,
                        24.,
                        white,
                        &[
                            paint(blue),
                            lines(n),
                            edge("leading", 8.),
                            edge("top", 8.),
                            eq("trailing", "superview", "leading", 96.),
                        ],
                    ),
                    label(
                        "note",
                        "Lantern",
                        17.,
                        white,
                        &[
                            paint(green),
                            lines(1.),
                            eq("leading", "#name", "trailing", 8.),
                            eq(base, "#name", base, 0.),
                        ],
                    ),
                ],
            ),
        );
    }
    out
}
