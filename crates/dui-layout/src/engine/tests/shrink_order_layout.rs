//! Rows and columns without room for all of their items, as Compose measures them:
//! `compose.squeezed` in `fixtures/native-motion/samples.json`.
use super::*;
use serde::Deserialize;
use sm::StyleProperty as P;

#[derive(Deserialize)]
struct Samples {
    compose: Compose,
}

#[derive(Deserialize)]
struct Compose {
    squeezed: Vec<Squeezed>,
}

/// A line of 100 with its children, and where each begins and how long it is.
#[derive(Deserialize)]
struct Squeezed {
    line: String,
    #[serde(default)]
    scrolls: bool,
    between: f64,
    place: String,
    children: Vec<Along>,
    placed: Vec<[f64; 2]>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Along {
    Size(f64),
    Share { weight: f64 },
    Word(String),
}

fn percent(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Percent,
    }
}

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn styled(id: &str, styles: Vec<(P, sm::StyleValue)>, children: Vec<sm::Node>) -> sm::Element {
    let mut out = element(id, "div", children);
    let styles = styles.into_iter();
    out.style
        .extend(styles.map(|(property, value)| declaration(property, value)));
    out
}

fn item(id: String, along: &Along, size: P) -> sm::Node {
    let styles = match along {
        Along::Size(value) => vec![(size, px(*value))],
        Along::Share { weight } => vec![(P::Grow, number(*weight)), (P::FlexBasis, px(0.0))],
        Along::Word(word) => {
            assert_eq!(word, "fill");
            vec![(size, percent(100.0))]
        }
    };
    sm::Node::Element(styled(&id, styles, Vec::new()))
}

fn line(direction: &str, more: Vec<(P, sm::StyleValue)>, children: Vec<sm::Node>) -> sm::Element {
    let mut styles = vec![
        (P::Display, keyword("flex")),
        (P::Direction, keyword(direction)),
        (P::ShrinkOrder, keyword("last-first")),
    ];
    styles.extend(more);
    styled("line", styles, children)
}

fn laid_out(root: sm::Element) -> BoxTree {
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 390.0,
        height: 844.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let root = styled("root", Vec::new(), vec![sm::Node::Element(root)]);
    layout_model(
        &test_model(root),
        &input,
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("layout")
}

/// Where the items begin in the line and how long they are, in whole pixels as in Compose.
fn along(tree: &BoxTree, across: bool, count: usize) -> Vec<[f64; 2]> {
    let line = box_by_id(tree, "line");
    let items = (0..count).map(|index| box_by_id(tree, &format!("item-{index}")));
    items
        .map(|item| {
            if across {
                [item.x - line.x, item.width]
            } else {
                [item.y - line.y, item.height]
            }
        })
        .map(|ends| ends.map(f64::round))
        .collect()
}

#[test]
fn the_last_items_give_way_first_as_in_compose() {
    let samples = include_str!("../../../../../fixtures/native-motion/samples.json");
    let samples: Samples = serde_json::from_str(samples).expect("samples");
    assert!(!samples.compose.squeezed.is_empty());
    for row in &samples.compose.squeezed {
        let across = row.line == "row";
        let size = if across { P::Width } else { P::Height };
        let children = row.children.iter().enumerate();
        let children = children.map(|(index, along)| item(format!("item-{index}"), along, size));
        let overflow = if row.scrolls { "scroll" } else { "visible" };
        let styles = vec![
            (P::OverflowY, keyword(overflow)),
            (P::Width, px(100.0)),
            (P::Height, px(100.0)),
            (P::Gap, px(row.between)),
            (P::JustifyContent, keyword(&row.place)),
        ];
        let tree = laid_out(line(&row.line, styles, children.collect()));
        let found = along(&tree, across, row.children.len());
        assert_eq!(found, row.placed, "{} {}", row.line, row.between);
    }
}

#[test]
fn margins_belong_to_an_item_and_padding_is_no_room() {
    let bar = |index: usize, more: Vec<(P, sm::StyleValue)>| {
        let mut styles = vec![(P::Height, px(40.0))];
        styles.extend(more);
        sm::Node::Element(styled(&format!("item-{index}"), styles, Vec::new()))
    };
    let children = vec![
        bar(0, vec![(P::MarginBottom, px(-10.0))]),
        bar(1, vec![(P::MarginTop, px(6.0))]),
        bar(2, Vec::new()),
    ];
    let styles = vec![(P::Height, px(100.0)), (P::PaddingTop, px(20.0))];
    let sizes = [(P::BoxSizing, keyword("border-box"))];
    let tree = laid_out(line("column", [styles, sizes.into()].concat(), children));
    // 80 of room: 30, 6 + 40, and 4 for the last one.
    let expected = [[20.0, 40.0], [56.0, 40.0], [96.0, 4.0]];
    assert_eq!(along(&tree, false, 3), expected);
}

#[test]
fn a_box_that_gives_way_leaves_less_room_for_its_own_items() {
    let bar =
        |id: &str, height| sm::Node::Element(styled(id, vec![(P::Height, px(height))], Vec::new()));
    let mut inner = line(
        "column",
        Vec::new(),
        vec![bar("item-1", 30.0), bar("item-2", 30.0)],
    );
    inner.id = "inner".into();
    let children = vec![bar("item-0", 60.0), sm::Node::Element(inner)];
    let tree = laid_out(line("column", vec![(P::Height, px(100.0))], children));
    let expected = [[0.0, 60.0], [60.0, 30.0], [90.0, 10.0]];
    assert_eq!(along(&tree, false, 3), expected);
}

#[test]
fn the_order_is_read_from_the_parent_and_from_a_token() {
    let bars = || {
        let bar = |index| item(format!("item-{index}"), &Along::Size(70.0), P::Width);
        vec![bar(0), bar(1)]
    };
    let token = |value: &str| sm::StyleValue::Token {
        token: "order".to_owned(),
        resolved: Some(Box::new(keyword(value))),
    };
    let placed = |outer: sm::StyleValue, own: sm::StyleValue| {
        let styles = vec![(P::Width, px(100.0)), (P::ShrinkOrder, own)];
        let row = sm::Node::Element(line("row", styles, bars()));
        let tree = laid_out(styled("outer", vec![(P::ShrinkOrder, outer)], vec![row]));
        along(&tree, true, 2)
    };
    let in_order = [[0.0, 70.0], [70.0, 30.0]];
    let together = [[0.0, 50.0], [50.0, 50.0]];
    for (outer, own, expected) in [
        (keyword("together"), token("last-first"), in_order),
        (keyword("last-first"), keyword("inherit"), in_order),
        (token("last-first"), token("inherit"), in_order),
        (keyword("together"), keyword("inherit"), together),
        (keyword("last-first"), keyword("together"), together),
    ] {
        assert_eq!(placed(outer, own), expected);
    }
}
