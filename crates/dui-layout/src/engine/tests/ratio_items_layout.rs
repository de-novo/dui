//! Flex items with an aspect ratio, with the sizes that Chrome 161 gives them:
//! `tests/fixtures/ratio-items.html` writes `ratio-items.json`.
use super::*;
use serde::Deserialize;
use serde_json::{Map, Value};
use sm::StyleProperty as P;

/// What is in the item: a box, or two that can go below each other.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Content {
    One([f64; 2]),
    Two([[f64; 2]; 2]),
}

impl Content {
    fn node(&self) -> sm::Node {
        let wrapping = vec![(P::Display, keyword("flex")), (P::Wrap, keyword("wrap"))];
        match *self {
            Self::One(size) => sized("content", size, &[]),
            Self::Two([first, second]) => {
                let children = vec![sized("first", first, &[]), sized("second", second, &[])];
                sm::Node::Element(boxed("content", wrapping, children))
            }
        }
    }
}

#[derive(Deserialize)]
struct Row {
    line: String,
    #[serde(rename = "box")]
    container: Map<String, Value>,
    item: Map<String, Value>,
    content: Option<Content>,
    stiff: [f64; 2],
    size: [f64; 2],
    /// Where the item and the box after it are, in the containers added later.
    places: Option<[[f64; 2]; 2]>,
}

fn boxed(id: &str, styles: Vec<(P, sm::StyleValue)>, children: Vec<sm::Node>) -> sm::Element {
    let mut out = element(id, "div", children);
    let styles = styles.into_iter();
    out.style
        .extend(styles.map(|(property, value)| declaration(property, value)));
    out
}

fn sized(id: &str, [width, height]: [f64; 2], more: &[(P, sm::StyleValue)]) -> sm::Node {
    let mut styles = vec![(P::Width, px(width)), (P::Height, px(height))];
    styles.extend(more.iter().cloned());
    sm::Node::Element(boxed(id, styles, Vec::new()))
}

fn styles(source: &Map<String, Value>) -> Vec<(P, sm::StyleValue)> {
    let mut styles = Vec::new();
    for (name, value) in source {
        let value = match value.as_f64() {
            Some(value) if name == "aspectRatio" || name == "grow" => {
                sm::StyleValue::Number { value }
            }
            Some(value) => px(value),
            None => keyword(value.as_str().expect("a keyword")),
        };
        if name == "overflow" {
            styles.extend([(P::OverflowX, value.clone()), (P::OverflowY, value)]);
        } else {
            let property = serde_json::from_value(Value::from(name.as_str())).expect("a property");
            styles.push((property, value));
        }
    }
    styles
}

fn screen(row: &Row) -> sm::Element {
    let content = row.content.as_ref().map(Content::node);
    let item = boxed("item", styles(&row.item), content.into_iter().collect());
    let stiff = [(P::Shrink, sm::StyleValue::Number { value: 0.0 })];
    let stiff = sized("stiff", row.stiff, &stiff);
    let column = row.line.to_lowercase().ends_with("column");
    let height = column.then(|| px(120.0));
    let mut line = vec![
        (P::Display, keyword("flex")),
        (P::Direction, keyword(if column { "column" } else { "row" })),
        (P::Width, px(200.0)),
    ];
    line.extend(height.map(|height| (P::Height, height)));
    line.extend(styles(&row.container));
    let line = boxed("line", line, vec![sm::Node::Element(item), stiff]);
    boxed("root", Vec::new(), vec![sm::Node::Element(line)])
}

#[test]
fn a_flex_item_with_a_ratio_has_the_size_that_chrome_gives_it() {
    let rows = include_str!("../../../tests/fixtures/ratio-items.json");
    let rows: Vec<Row> = serde_json::from_str(rows).expect("fixture");
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 390.0,
        height: 844.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut wrong = Vec::new();
    for row in &rows {
        let model = test_model(screen(row));
        let tree = layout_model(&model, &input, &mut DeterministicTextMeasurer::default());
        let tree = tree.expect("layout");
        let item = box_by_id(&tree, "item");
        let near = |a: f64, b: f64| (a - b).abs() < 0.02;
        let stiff = box_by_id(&tree, "stiff");
        let places = [[item.x, item.y], [stiff.x, stiff.y]];
        let placed = (row.places.iter().flatten().flatten())
            .zip(places.iter().flatten())
            .all(|(wanted, place)| near(*wanted, *place));
        if !placed || !near(item.width, row.size[0]) || !near(item.height, row.size[1]) {
            let [container, item_style] =
                [&row.container, &row.item].map(|it| serde_json::to_string(it).expect("json"));
            wrong.push(format!(
                "{} {container} {item_style} {:?} {:?}: {} x {} at {places:?}, not {:?} at {:?}",
                row.line, row.content, row.stiff, item.width, item.height, row.size, row.places
            ));
        }
    }
    let count = format!("{} of {}", wrong.len(), rows.len());
    assert!(wrong.is_empty(), "{count}\n{}", wrong.join("\n"));
}

/// A picture beside a text: a square between the upper and lower edge of its row, and in its
/// middle an icon with a share of its height. The sizes are the ones of Chrome 161.
#[test]
fn an_item_takes_its_share_of_a_square_between_two_edges() {
    let ratio = || (P::AspectRatio, sm::StyleValue::Number { value: 1.0 });
    let flex = || (P::Display, keyword("flex"));
    let share = sm::StyleValue::Length {
        value: 56.25,
        unit: sm::LengthUnit::Percent,
    };
    let icon = boxed("icon", vec![(P::Height, share), ratio()], Vec::new());
    let picture = vec![
        flex(),
        (P::AlignItems, keyword("center")),
        (P::JustifyContent, keyword("center")),
        (P::Position, keyword("absolute")),
        (P::Top, px(0.0)),
        (P::Bottom, px(0.0)),
        (P::Right, px(0.0)),
        ratio(),
    ];
    let picture = boxed("picture", picture, vec![sm::Node::Element(icon)]);
    let row = vec![
        (P::Position, keyword("relative")),
        (P::Width, px(94.0)),
        (P::Height, px(26.0)),
    ];
    let row = boxed("row", row, vec![sm::Node::Element(picture)]);
    let root = boxed("root", Vec::new(), vec![sm::Node::Element(row)]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 390.0,
        height: 844.0,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let model = test_model(root);
    let tree = layout_model(&model, &input, &mut DeterministicTextMeasurer::default());
    let tree = tree.expect("layout");
    for (id, side) in [("picture", 26.0), ("icon", 14.625)] {
        let item = box_by_id(&tree, id);
        let near = |size: f64| (size - side).abs() < 0.02;
        assert!(near(item.width) && near(item.height), "{id}: {item:?}");
    }
}
