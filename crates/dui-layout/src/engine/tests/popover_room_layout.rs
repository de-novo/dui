//! The room of a UIKit popover against what the iPad shows
//! (`fixtures/native-popovers/uikit.json`). The box here is the popover without its
//! arrow, which is the margin toward the source. Without `canOverlapSourceViewRect` it is
//! at most as large as the room on its side; across, up to the middle of the source.
use super::*;
use serde::Deserialize;
use sm::StyleProperty as P;

const ARROW: f64 = 13.0;

#[derive(Deserialize)]
struct Recorded {
    window: [f64; 4],
    room: Room,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Room {
    top: f64,
    bottom: f64,
    left: f64,
    right: f64,
}

#[derive(Debug, Deserialize)]
struct Row {
    source: [f64; 4],
    size: [f64; 2],
    overlap: bool,
    arrow: String,
    frame: [f64; 4],
}

fn styled(id: &str, style: Vec<(P, sm::StyleValue)>, children: Vec<sm::Node>) -> sm::Element {
    let mut node = element(id, "div", children);
    node.style = (style.into_iter())
        .map(|(property, value)| declaration(property, value))
        .collect();
    node
}

/// The most room, as `canOverlapSourceViewRect: false` converts.
fn most() -> [(P, sm::StyleValue); 2] {
    let value = |value: serde_json::Value| serde_json::from_value(value).expect("a style value");
    let dimension = |value: f64, unit: &str| serde_json::json!({ "kind": "dimension", "value": value, "unit": unit });
    let half = serde_json::json!({ "kind": "product", "factors": [
        { "kind": "number", "value": 0.5 }, { "kind": "anchor", "size": true, "side": "width" }
    ] });
    let room = |more: &[serde_json::Value]| {
        let mut terms = vec![dimension(100.0, "percent"), dimension(-ARROW, "px")];
        terms.extend_from_slice(more);
        value(serde_json::json!({
            "kind": "lengthExpression", "expression": { "kind": "sum", "terms": terms }
        }))
    };
    [(P::MaxWidth, room(&[half])), (P::MaxHeight, room(&[]))]
}

fn place(recorded: &Recorded, row: &Row) -> [f64; 4] {
    let [x, y, width, height] = row.source;
    let source = styled(
        "source",
        vec![
            (P::Position, keyword("absolute")),
            (P::Left, px(x)),
            (P::Top, px(y)),
            (P::Width, px(width)),
            (P::Height, px(height)),
            (P::AnchorName, keyword("--source")),
        ],
        Vec::new(),
    );
    let (side, toward) = match row.arrow.as_str() {
        "up" => ("bottom", P::MarginTop),
        "down" => ("top", P::MarginBottom),
        "left" => ("right", P::MarginStart),
        _ => ("left", P::MarginEnd),
    };
    let room = &recorded.room;
    let mut style = vec![
        (P::Position, keyword("absolute")),
        (P::PlacementAnchor, keyword("--source")),
        (P::AnchorPlacement, keyword(side)),
        (P::PlacementFallbacks, keyword("none")),
        (P::PlacementMarginTop, px(room.top)),
        (P::PlacementMarginBottom, px(room.bottom)),
        (P::PlacementMarginLeft, px(room.left)),
        (P::PlacementMarginRight, px(room.right)),
        (P::Width, px(row.size[0])),
        (P::Height, px(row.size[1])),
        (toward, px(ARROW)),
    ];
    if !row.overlap {
        style.extend(most());
    }
    let popover = styled("popover", style, Vec::new());
    let window = styled(
        "window",
        vec![
            (P::Position, keyword("relative")),
            (P::Width, px(recorded.window[2])),
            (P::Height, px(recorded.window[3])),
        ],
        vec![sm::Node::Element(source), sm::Node::Element(popover)],
    );
    let tree = layout_test_tree(window);
    let window = box_by_id(&tree, "window");
    let popover = box_by_id(&tree, "popover");
    let mut frame = [
        popover.x - window.x,
        popover.y - window.y,
        popover.width,
        popover.height,
    ];
    let (start, size, grows) = match row.arrow.as_str() {
        "up" => (1, 3, true),
        "down" => (1, 3, false),
        "left" => (0, 2, true),
        _ => (0, 2, false),
    };
    frame[size] += ARROW;
    if grows {
        frame[start] -= ARROW;
    }
    frame
}

#[test]
fn a_popover_keeps_to_the_room_on_its_side_unless_it_may_overlap_its_source() {
    let recorded: Recorded = serde_json::from_str(include_str!(
        "../../../../../fixtures/native-popovers/uikit.json"
    ))
    .expect("recorded popovers");
    let wrong: Vec<String> = (recorded.rows.iter())
        .filter_map(|row| {
            let found = place(&recorded, row);
            let near = (found.iter().zip(row.frame)).all(|(a, b)| (a - b).abs() <= 1.0);
            (!near).then(|| format!("{found:?}, not {row:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}
