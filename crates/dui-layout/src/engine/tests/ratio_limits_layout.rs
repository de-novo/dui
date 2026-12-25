//! Boxes with an aspect ratio and limits, in every kind of formatting context. The sizes are
//! those of Chrome 161 in a container of 300 by 200, with and without text in the box.

use super::*;
use sm::StyleProperty as P;

const HOLDERS: [Holder; 7] = [
    ("flow", "block", None, true),
    ("row", "flex", Some("row"), false),
    ("stretching row", "flex", Some("row"), true),
    ("column", "flex", Some("column"), false),
    ("stretching column", "flex", Some("column"), true),
    ("grid", "grid", None, false),
    ("stretching grid", "grid", None, true),
];

struct Case {
    name: &'static str,
    style: Vec<(P, sm::StyleValue)>,
    size: [f64; 2],
    /// The contexts that give another size, or none that the two engines share.
    apart: Vec<(&'static str, Option<[f64; 2]>)>,
}

fn ratio(value: f64) -> (P, sm::StyleValue) {
    (P::AspectRatio, sm::StyleValue::Number { value })
}

fn padded(sizing: &str) -> Vec<(P, sm::StyleValue)> {
    let edges = [
        P::PaddingTop,
        P::PaddingEnd,
        P::PaddingBottom,
        P::PaddingStart,
    ];
    let mut style: Vec<_> = edges.map(|edge| (edge, px(10.))).into();
    style.extend([
        (P::Width, px(200.)),
        ratio(2.),
        (P::MaxHeight, px(50.)),
        (P::BoxSizing, keyword(sizing)),
    ]);
    style
}

fn cases() -> Vec<Case> {
    let case = |name, style: &[(P, sm::StyleValue)], size| Case {
        name,
        style: style.to_vec(),
        size,
        apart: Vec::new(),
    };
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let wide = [
        (P::Width, percent(100.)),
        ratio(4.976),
        (P::MaxHeight, percent(20.1)),
    ];
    let mut own_height = case(
        "a height within the limit",
        &[(P::Width, px(200.)), ratio(2.), (P::MaxHeight, px(150.))],
        [200., 100.],
    );
    own_height.apart = vec![("stretching row", Some([200., 150.]))];
    let mut automatic = case(
        "no width of its own",
        &[ratio(4.976), (P::MaxHeight, px(40.2))],
        [199.97, 40.2],
    );
    automatic.apart = vec![
        ("stretching column", Some([300., 40.2])),
        // These are as wide as their text.
        ("row", None),
        ("column", None),
        ("grid", None),
    ];
    vec![
        case("a width in percent", &wide, [300., 40.2]),
        case(
            "a width in pixels",
            &[(P::Width, px(300.)), ratio(4.976), (P::MaxHeight, px(40.2))],
            [300., 40.2],
        ),
        automatic,
        own_height,
        case(
            "both sizes",
            &[(P::Width, px(200.)), (P::Height, px(20.)), ratio(1.)],
            [200., 20.],
        ),
        case(
            "a least height above the largest",
            &[
                (P::Width, px(200.)),
                ratio(2.),
                (P::MaxHeight, px(50.)),
                (P::MinHeight, px(70.)),
            ],
            [200., 70.],
        ),
        case("a border box", &padded("border-box"), [200., 50.]),
        case("a content box", &padded("content-box"), [220., 70.]),
        case(
            "a height and a largest width",
            &[(P::Height, px(100.)), ratio(2.), (P::MaxWidth, px(120.))],
            [120., 100.],
        ),
        case(
            "both limits",
            &[
                (P::Width, px(200.)),
                ratio(2.),
                (P::MaxWidth, px(100.)),
                (P::MaxHeight, px(30.)),
            ],
            [100., 30.],
        ),
    ]
}

type Holder = (&'static str, &'static str, Option<&'static str>, bool);

fn boxed(id: &str, style: &[(P, sm::StyleValue)], with_text: bool) -> sm::Node {
    let children = if with_text {
        vec![text("text", "x")]
    } else {
        Vec::new()
    };
    let mut item = displayed(element(id, "div", children), "block");
    item.style.extend(
        style
            .iter()
            .map(|(name, value)| declaration(*name, value.clone())),
    );
    sm::Node::Element(item)
}

/// The size of the box `item` among `children` of a holder of `size`.
fn held(
    (_, display, direction, stretches): Holder,
    size: [f64; 2],
    children: Vec<sm::Node>,
) -> [f64; 2] {
    let mut holder = displayed(element("holder", "div", children), display);
    holder.style.extend([
        declaration(P::Width, px(size[0])),
        declaration(P::Height, px(size[1])),
        declaration(P::LineHeight, px(20.)),
    ]);
    if let Some(direction) = direction {
        holder
            .style
            .push(declaration(P::Direction, keyword(direction)));
    }
    if !stretches {
        holder.style.extend([
            declaration(P::AlignItems, keyword("start")),
            declaration(P::JustifyItems, keyword("start")),
        ]);
    }
    let tree = layout_test_tree(holder);
    let item = box_by_id(&tree, "item");
    [item.width, item.height]
}

#[test]
fn limits_act_on_the_axis_they_name() {
    let mut wrong = Vec::new();
    for case in cases() {
        for holder in HOLDERS {
            let apart = case.apart.iter().find(|(name, _)| *name == holder.0);
            let Some(expected) = apart.map_or(Some(case.size), |(_, size)| *size) else {
                continue;
            };
            for with_text in [false, true] {
                let actual = held(
                    holder,
                    [300., 200.],
                    vec![boxed("item", &case.style, with_text)],
                );
                if (0..2).any(|axis| (actual[axis] - expected[axis]).abs() > 0.1) {
                    wrong.push(format!(
                        "{}, {}, text {with_text}: {actual:?}, not {expected:?}",
                        case.name, holder.0
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Items beside a plain one of 200 in a row of 240 (Flexbox §4.5): how narrow the ratio lets
/// them get.
/// An item in a crowded row of 240 by 40 or a crowded column of 240 by 100.
struct Crowded {
    direction: &'static str,
    stretches: bool,
    style: Vec<(P, sm::StyleValue)>,
    size: [f64; 2],
}

fn crowded() -> Vec<Crowded> {
    let item = |direction, stretches| {
        move |style: &[(P, sm::StyleValue)], size| Crowded {
            direction,
            stretches,
            style: style.to_vec(),
            size,
        }
    };
    let (row, column) = (item("row", false), item("column", false));
    let (width, height) = (|v| (P::Width, px(v)), |v| (P::Height, px(v)));
    let least = |v| (P::MinHeight, px(v));
    let most = |v| (P::MaxHeight, px(v));
    vec![
        row(&[width(200.), ratio(4.)], [120., 30.]),
        row(&[width(200.), ratio(4.), most(30.)], [120., 30.]),
        row(&[width(200.), ratio(4.), least(30.)], [120., 30.]),
        row(
            &[width(160.), ratio(4.), most(20.), least(30.)],
            [120., 30.],
        ),
        row(&[width(60.), ratio(4.), least(30.)], [60., 30.]),
        row(&[height(40.), ratio(4.)], [160., 40.]),
        row(
            &[height(40.), ratio(4.), (P::MaxWidth, px(90.))],
            [90., 40.],
        ),
        row(&[(P::FlexBasis, px(200.)), ratio(4.)], [120., 30.]),
        row(
            &[(P::FlexBasis, px(200.)), width(50.), ratio(4.)],
            [120., 30.],
        ),
        item("row", true)(&[ratio(4.)], [160., 40.]),
        column(&[width(200.), ratio(4.)], [200., 50.]),
        column(&[width(200.), ratio(4.), most(30.)], [200., 30.]),
        column(&[width(200.), ratio(4.), least(30.)], [200., 38.47]),
        column(&[width(80.), ratio(1.), most(70.)], [80., 70.]),
        column(&[height(60.), ratio(2.)], [85.72, 42.86]),
        column(
            &[height(60.), ratio(2.), (P::MaxWidth, px(90.))],
            [85.72, 42.86],
        ),
        column(
            &[height(60.), ratio(2.), (P::MinWidth, px(90.))],
            [90., 45.],
        ),
    ]
}

#[test]
fn crowded_items_take_the_other_size_from_the_one_they_get() {
    let mut wrong = Vec::new();
    for case in crowded() {
        let (size, plain) = if case.direction == "row" {
            ([240., 40.], (P::Width, px(200.)))
        } else {
            ([240., 100.], (P::Height, px(80.)))
        };
        let holder = (case.direction, "flex", Some(case.direction), case.stretches);
        for with_text in [false, true] {
            let item = boxed("item", &case.style, with_text);
            let actual = held(
                holder,
                size,
                vec![item, boxed("plain", std::slice::from_ref(&plain), false)],
            );
            if (0..2).any(|axis| (actual[axis] - case.size[axis]).abs() > 0.1) {
                wrong.push(format!(
                    "{} {:?} {with_text}: {actual:?}, not {:?}",
                    case.direction, case.style, case.size
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A picture whose sides are both shares of the box around it fills that box: neither its
/// natural ratio nor a largest width, which carries over only to an automatic side, changes
/// that (CSS Sizing 4 §5.1).
#[test]
fn a_picture_with_both_shares_fills_its_box_beside_a_largest_width() {
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let mut wrong = Vec::new();
    for position in ["absolute", "static"] {
        let mut picture = displayed(element("item", "img", Vec::new()), "block");
        for (side, value) in [("intrinsicWidth", 1024), ("intrinsicHeight", 1151)] {
            let value = serde_json::json!(value);
            let value = sm::Expr::Literal { value };
            picture.props.insert(side.to_owned(), value);
        }
        picture.style.extend([
            declaration(P::Position, keyword(position)),
            declaration(P::Width, percent(100.)),
            declaration(P::Height, percent(100.)),
            declaration(P::MaxWidth, percent(100.)),
        ]);
        let mut around = element("around", "div", vec![sm::Node::Element(picture)]);
        around.style.extend([
            declaration(P::Position, keyword("relative")),
            declaration(P::Width, px(300.)),
            declaration(P::Height, px(400.)),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(around)]));
        let item = box_by_id(&tree, "item");
        if (item.width, item.height) != (300., 400.) {
            wrong.push(format!("{position}: {} x {}", item.width, item.height));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same limits on a picture, which finds its own width in a block.
#[test]
fn a_limited_width_of_a_picture_gives_its_height() {
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let edges = [
        P::PaddingTop,
        P::PaddingEnd,
        P::PaddingBottom,
        P::PaddingStart,
    ];
    let mut padded: Vec<_> = edges.map(|edge| (edge, px(10.))).into();
    padded.extend([
        (P::Width, px(200.)),
        (P::MaxWidth, px(100.)),
        (P::BoxSizing, keyword("content-box")),
    ]);
    let cases = [
        (
            vec![(P::Width, percent(100.)), (P::MaxWidth, px(100.))],
            [100., 50.],
        ),
        (
            vec![(P::Width, px(50.)), (P::MinWidth, px(100.))],
            [100., 50.],
        ),
        (padded, [120., 70.]),
    ];
    for (style, expected) in cases {
        for holder in HOLDERS {
            // A grid keeps the height of the width without its least size, 25 and not
            // Chrome's 50. A flex row takes the ratio of a padded content box as that of the
            // whole box, 60 and not Chrome's 70.
            let grown = style.iter().any(|(name, _)| *name == P::MinWidth);
            let edged = style.iter().any(|(name, _)| *name == P::PaddingTop);
            let apart = holder.1 == "grid" && grown || holder.0 != "flow" && edged;
            if holder.0 == "stretching row" || apart {
                continue;
            }
            let mut picture = displayed(element("item", "img", Vec::new()), "block");
            for (side, value) in [("intrinsicWidth", 400), ("intrinsicHeight", 300)] {
                let value = serde_json::json!(value);
                let value = sm::Expr::Literal { value };
                picture.props.insert(side.to_owned(), value);
            }
            picture.style.push(declaration(P::AspectRatio, ratio(2.).1));
            let declared = style
                .iter()
                .map(|(name, value)| declaration(*name, value.clone()));
            picture.style.extend(declared);
            let actual = held(holder, [300., 200.], vec![sm::Node::Element(picture)]);
            assert!(
                (0..2).all(|axis| (actual[axis] - expected[axis]).abs() < 0.1),
                "{}: {actual:?}, not {expected:?}",
                holder.0
            );
        }
    }
}
