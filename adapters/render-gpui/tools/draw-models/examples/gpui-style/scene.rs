//! Resolved GPUI Style fields shared by the two input paths. All lengths are pixels.
use gpui::FlexDirection;

#[derive(Clone, Copy, Debug)]
pub enum Field {
    Size(i32, i32),
    Min(i32, i32),
    Max(i32, i32),
    Position(gpui::Position),
    Inset([Option<i32>; 4]),
    Overflow(gpui::Overflow, gpui::Overflow),
    Shrink(f32),
    Basis(i32),
    Flex,
    Direction(FlexDirection),
    ItemsCenter,
    SelfCenter,
    JustifyCenter,
    Grow(f32),
    Gap(i32, i32),
    // Edges clockwise from top. Corners clockwise from top left.
    Padding([i32; 4]),
    Margin([i32; 4]),
    Border([i32; 4]),
    BorderColor(u32),
    Corners([i32; 4]),
    Background(u32),
    Opacity(f32),
}

#[derive(Clone)]
pub struct Node {
    pub id: &'static str,
    pub fields: Vec<Field>,
    pub children: Vec<Node>,
}

pub(super) fn leaf(id: &'static str, fields: Vec<Field>) -> Node {
    Node {
        id,
        fields,
        children: vec![],
    }
}

pub fn scene(w: i32, h: i32) -> Node {
    use Field::*;
    use FlexDirection::*;
    let mut row = leaf(
        "reverse",
        vec![
            Size(w - 48, 154),
            Flex,
            Direction(RowReverse),
            Gap(18, 12),
            ItemsCenter,
            Padding([12, 23, 16, 15]),
            Border([4, 7, 6, 3]),
            BorderColor(0x224c68ff),
            Background(0xd3e7f5ff),
            Corners([24, 8, 20, 4]),
        ],
    );
    row.children = vec![
        leaf(
            "amber",
            vec![Size(56, 80), Background(0xd5701aff), Margin([4, 3, 12, 7])],
        ),
        leaf("teal", vec![Size(60, 48), Background(0x008481ff), Grow(1.)]),
        leaf("navy", vec![Size(48, 62), Background(0x244060ff)]),
    ];
    let mut column = leaf(
        "column",
        vec![
            Size(298, 222),
            Flex,
            Direction(ColumnReverse),
            JustifyCenter,
            Gap(9, 14),
            Padding([12, 18, 6, 12]),
            Background(0x1f335aff),
            SelfCenter,
        ],
    );
    column.children = vec![
        leaf(
            "mint",
            vec![Size(182, 46), Background(0x78d4beff), SelfCenter],
        ),
        leaf("gold", vec![Size(110, 74), Background(0xffbe46ff)]),
    ];
    let mut alpha = leaf(
        "layers",
        vec![
            Size(288, 136),
            Background(0x673592d0),
            Opacity(0.5),
            Padding([22, 14, 8, 32]),
            Corners([12, 27, 4, 20]),
        ],
    );
    alpha
        .children
        .push(leaf("overlap", vec![Size(160, 80), Background(0xd62954ff)]));
    Node {
        id: "page",
        fields: vec![
            Size(w, h),
            Background(0xeef3f8ff),
            Flex,
            Direction(Column),
            Gap(8, 24),
            Padding([24; 4]),
        ],
        children: vec![row, column, alpha],
    }
}
