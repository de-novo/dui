//! Siblings cross a foreground border. Offsets and overflow change which edges they cover.
use super::scene::{Field::*, Node, leaf};
use gpui::{
    FlexDirection::Column,
    Overflow::{Clip, Hidden, Visible},
    Position::{Absolute, Relative},
};

pub const PROBES: &[(&str, &str)] = &[
    ("frame", "border_widths"),
    ("frame", "border_color"),
    ("inside", "margin"),
    ("later", "margin"),
    ("later", "background"),
    ("fade", "opacity"),
    ("pin", "position"),
    ("pin", "inset"),
    ("shift", "inset"),
    ("badge", "position"),
    ("badge", "inset"),
    ("clip-x", "overflow"),
    ("clip-y", "overflow"),
    ("clip-both", "overflow"),
    ("clip-both", "border_color"),
    ("smaller", "max_size"),
    ("larger", "min_size"),
    ("rigid", "flex_shrink"),
    ("basis", "flex_basis"),
];

fn band(id: &'static str, children: Vec<Node>) -> Node {
    Node {
        id,
        fields: vec![Size(334, 124), Flex, ItemsCenter],
        children,
    }
}

fn ordinary() -> Node {
    let mut frame = leaf(
        "frame",
        vec![
            Size(198, 108),
            Border([5, 12, 8, 4]),
            BorderColor(0x193755ff),
            Background(0xc6deefff),
        ],
    );
    frame.children.push(leaf(
        "inside",
        vec![
            Size(152, 65),
            Margin([14, 0, 0, 64]),
            Background(0x138783ff),
        ],
    ));
    let later = leaf(
        "later",
        vec![
            Size(146, 48),
            Margin([0, 0, 0, -36]),
            Background(0xe38128ff),
        ],
    );
    band("cross", vec![frame, later])
}

fn positioned() -> Node {
    let mut frame = leaf(
        "fade",
        vec![
            Size(192, 108),
            Flex,
            Position(Relative),
            Border([8, 6, 4, 12]),
            BorderColor(0x193755ff),
            Background(0x7a4098ff),
            Opacity(0.7),
        ],
    );
    frame.children = vec![
        leaf(
            "shift",
            vec![
                Size(112, 48),
                Position(Relative),
                Inset([Some(8), None, None, Some(10)]),
                Background(0x174675ff),
            ],
        ),
        leaf(
            "pin",
            vec![
                Size(128, 65),
                Position(Absolute),
                Inset([None, Some(-18), Some(14), None]),
                Background(0x108374ff),
            ],
        ),
    ];
    let later = leaf(
        "stripe",
        vec![
            Size(152, 58),
            Position(Relative),
            Margin([0, 0, 0, -26]),
            Background(0xcb2866be),
        ],
    );
    let badge = leaf(
        "badge",
        vec![
            Size(78, 36),
            Position(Absolute),
            Inset([Some(10), Some(20), None, None]),
            Background(0xffb336ff),
        ],
    );
    let mut row = band("offsets", vec![frame, later, badge]);
    row.fields.push(Position(Relative));
    row
}

fn clipped() -> Node {
    let children = [
        ("clip-x", "x", Clip, Visible),
        ("clip-y", "y", Visible, Hidden),
        ("clip-both", "both", Hidden, Hidden),
    ]
    .into_iter()
    .map(|(id, child, x, y)| {
        let mut frame = leaf(
            id,
            vec![
                Size(92, 98),
                Position(Relative),
                Border([6, 10, 8, 4]),
                BorderColor(0x24395db0),
                Background(0xc6deefff),
                Corners([17, 8, 16, 12]),
                Overflow(x, y),
            ],
        );
        frame.children.push(leaf(
            child,
            vec![
                Size(122, 132),
                Position(Absolute),
                Inset([Some(-23), None, None, Some(-18)]),
                Background(0x16827aff),
            ],
        ));
        frame
    })
    .collect();
    let mut row = band("clips", children);
    row.fields.push(Gap(28, 0));
    row
}

fn limits() -> Node {
    let mut row = band(
        "limits",
        vec![
            leaf(
                "smaller",
                vec![Size(100, 116), Max(52, 82), Background(0x3f5d92ff)],
            ),
            leaf(
                "larger",
                vec![Size(30, 42), Min(62, 92), Background(0xffaf32ff)],
            ),
            leaf(
                "rigid",
                vec![Size(110, 76), Shrink(0.0), Background(0xc9376eff)],
            ),
            leaf(
                "basis",
                vec![Size(56, 62), Basis(108), Background(0x16827aff)],
            ),
        ],
    );
    row.fields.push(Gap(8, 0));
    row
}

pub fn scene(w: i32, h: i32) -> Node {
    Node {
        id: "page",
        fields: vec![
            Size(w, h),
            Flex,
            Direction(Column),
            Gap(0, 44),
            ItemsCenter,
            Padding([30, 0, 0, 0]),
            Background(0xeef3f8ff),
        ],
        children: vec![ordinary(), positioned(), clipped(), limits()],
    }
}
