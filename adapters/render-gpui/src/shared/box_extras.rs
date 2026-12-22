//! Box styles the painter draws as a rule, or reports with the reason it cannot.
//!
//! - `emptyCells: hide` (CSS 2.2 §17.6.1.1): a table cell with no content draws nothing of
//!   its own in the separated-borders model: no background, border, shadow or outline.
//!   Whether it has content is a question to the model, as layout makes no box for an empty
//!   inline element. Whether a row of such cells keeps its height is layout's decision; the
//!   painter only leaves them blank.
//! - `elevation` and its colors: the platform shadow comes from the platform's light
//!   source and shadow renderer, which no specification gives as formulas.
//! - `resizeHandle`: every box that scrolls or hides its overflow shows the handle
//!   (CSS UI 4 §4.1). The specification leaves its look open; the painter draws the two
//!   diagonal lines browsers draw.
//! - `boxDecorationBreak: clone`: every line fragment needs its own borders and padding
//!   in layout, which inline layout does not reserve yet.

use super::{SharedPaintContext, Values, edges, frame, inset, keyword};
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Hsla, Window, point, px, rgba};

pub(super) const ELEVATION: &str = "the elevation shadow comes from the platform's light source and shadow renderer, which are not specified as formulas";

pub(super) const CLONE: &str = "box-decoration-break: clone needs layout to give every line fragment its own borders and padding";

/// Whether one of these properties is drawn, and why not. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    Some(match property {
        "emptyCells" => Ok(()),
        "elevation" | "elevationAmbientColor" | "elevationSpotColor" => {
            let raised = values
                .get("elevation")
                .and_then(crate::px_length_value)
                .is_some_and(|elevation| elevation > 0.0);
            if raised { Err(ELEVATION) } else { Ok(()) }
        }
        "resizeHandle" => Ok(()),
        "boxDecorationBreak" => match keyword(values, property) {
            Some("clone") => Err(CLONE),
            Some(_) | None => Ok(()),
        },
        _ => return None,
    })
}

/// Whether the box shows a resize handle. `resize` applies to boxes that scroll.
fn resizable(values: &Values) -> bool {
    let mode = |axis| keyword(values, axis).or_else(|| keyword(values, "overflow"));
    keyword(values, "resizeHandle").is_some_and(|axes| axes != "none")
        && ["overflowX", "overflowY"]
            .iter()
            .any(|axis| matches!(mode(axis), Some("hidden" | "scroll" | "auto")))
}

/// A row of device pixels: `(x, y, width)`.
type Row = (i32, i32, i32);

/// The device pixels of one diagonal line of the handle, as rows from the corner outwards.
/// `from` is its upper end and `length` its extent on both axes. A pixel is on the line when
/// its middle is.
fn handle_line(from: (i32, i32), length: i32, width: i32) -> Vec<Row> {
    let half = f64::from(width) / 2.0;
    let mut rows = Vec::new();
    for y in from.1 - width..=from.1 + length + width {
        let on = |x: i32| {
            // Along the line and across it, both measured from the upper end.
            let (dx, dy) = (f64::from(from.0 - x) - 0.5, f64::from(y - from.1) + 0.5);
            let along = dx + dy;
            let across = (dy - dx).abs() * std::f64::consts::FRAC_1_SQRT_2;
            (0.0..f64::from(2 * length)).contains(&along) && across < half
        };
        let columns: Vec<i32> = (from.0 - length - width..=from.0 + width)
            .filter(|&x| on(x))
            .collect();
        if let (Some(first), Some(last)) = (columns.first(), columns.last()) {
            rows.push((*first, y, last - first + 1));
        }
    }
    rows
}

/// The handle's lines in device pixels: `(rows, light)`. Distances count from the corner of
/// the padding box to the left and up; `device` is the device scale.
fn handle(device: f32) -> Vec<(Vec<Row>, bool)> {
    let at = |css: f32| (css * device).round() as i32;
    let width = (device.ceil() as i32).max(1);
    // The lines cut a 15px square from the middle of its sides, and half way to its corner.
    let side = at(15.0);
    let mut out = Vec::new();
    for start in [0, side * 3 / 4 - side / 2] {
        let length = side - 1 - side / 2 - start;
        let from = (-at(2.0), -at(9.0) + start);
        out.push((handle_line(from, length, width), false));
        // The light line keeps the dark one visible on a dark background.
        out.push((
            handle_line((from.0, from.1 + width), length - width, width),
            true,
        ));
    }
    out
}

/// Draws the resize handle of a box over its content.
pub(super) fn paint_resize_handle(
    node: &BoxNode,
    values: &Values,
    (opacity, scale): (f32, f32),
    window: &mut Window,
) {
    if !resizable(values) {
        return;
    }
    let (padding, _) = inset(frame(node), Default::default(), edges(node.border));
    let device = window.scale_factor();
    let left = keyword(values, "writingDirection") == Some("rtl");
    let edge = if left {
        padding.left()
    } else {
        padding.right()
    };
    let pixel = |at: gpui::Pixels| (f32::from(at) * device).round() as i32;
    let (x0, y0) = (pixel(edge), pixel(padding.bottom()));
    // A small box shows the part of the handle that is inside its border.
    let paint = |window: &mut Window| {
        for (rows, light) in handle(device * scale) {
            let color = if light { 0xffffff99 } else { 0x00000099 };
            let ink = super::with_opacity(Hsla::from(rgba(color)), opacity);
            for (x, y, width) in rows {
                let x = if left { -x - width } else { x };
                let at = |x: i32, y: i32| point(px(x as f32 / device), px(y as f32 / device));
                let row = Bounds::from_corners(at(x0 + x, y0 + y), at(x0 + x + width, y0 + y + 1));
                crate::transform::fill_rect(window, row, Corners::default(), ink);
            }
        }
    };
    super::with_clip(window, padding, Default::default(), paint);
}

/// Whether a box is an empty table cell that draws nothing of its own.
pub(super) fn hidden_empty_cell(
    node: &BoxNode,
    values: &Values,
    context: &SharedPaintContext,
) -> bool {
    let cell = match keyword(values, "display") {
        Some(display) => display == "table-cell",
        None => matches!(node.tag.as_deref(), Some("td" | "th")),
    };
    cell && keyword(values, "emptyCells") == Some("hide")
        && keyword(values, "borderCollapse") != Some("collapse")
        // Text that does not collapse has a line.
        && node.text_lines.is_empty()
        && node.inline_ellipses.is_empty()
        && !holds_element(&node.id, context)
}

/// The cells of a table row or a group of rows with separate borders. Its background is seen
/// in its cells and not between them (CSS 2.1 §17.5.1). False when a part is not a cell or, in
/// a group, not a row.
fn cells_of<'n>(
    node: &'n BoxNode,
    display: &impl Fn(&BoxNode) -> Option<&'static str>,
    group: bool,
    out: &mut Vec<&'n BoxNode>,
) -> bool {
    node.children.iter().all(|child| match display(child) {
        Some("table-cell") => {
            out.push(child);
            true
        }
        Some("table-row") => group && cells_of(child, display, false, out),
        Some(_) | None => false,
    })
}

impl super::SharedPainter<'_> {
    /// The places where the background of a row or a group of rows is seen. Nothing for any
    /// other box, or when a part of the row is not a cell.
    pub(super) fn cells_of_row(&self, node: &BoxNode, values: &Values) -> Option<Vec<super::Rect>> {
        let group = match keyword(values, "display")? {
            "table-row" => false,
            "table-row-group" | "table-header-group" | "table-footer-group" => true,
            _ => return None,
        };
        if keyword(values, "borderCollapse") == Some("collapse") {
            return None;
        }
        let display = |child: &BoxNode| {
            let values = self.values(child);
            let display = keyword(&values, "display");
            ["table-cell", "table-row"]
                .into_iter()
                .find(|part| display == Some(*part))
        };
        let mut cells = Vec::new();
        cells_of(node, &display, group, &mut cells).then(|| {
            cells
                .into_iter()
                .map(|cell| {
                    // A cell with borders stands on whole pixels.
                    let place = super::frame(cell);
                    let (from, to) = (place.origin, place.bottom_right());
                    Bounds::from_corners(
                        point(from.x.round(), from.y.round()),
                        point(to.x.round(), to.y.round()),
                    )
                })
                .collect()
        })
    }
}

/// Whether an element of the model has a child element with a box in its flow. Floats
/// count, even when they are empty; children out of the flow do not.
fn holds_element(id: &str, context: &SharedPaintContext) -> bool {
    context
        .parents
        .iter()
        .filter(|(_, parent)| *parent == id)
        .any(|(child, _)| {
            // Text has no tag.
            if context
                .nodes
                .get(child)
                .is_none_or(|node| node.get("tag").is_none())
            {
                return false;
            }
            let value = |name| {
                context
                    .styles
                    .get(child)
                    .and_then(|values| keyword(values, name))
            };
            match value("display") {
                Some("none") => false,
                // Its children stand in for it (CSS Display 3 §2.5).
                Some("contents") => holds_element(child, context),
                Some(_) | None => !matches!(value("position"), Some("absolute" | "fixed")),
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;
    use serde_json::Value;

    #[test]
    fn the_resize_handle_has_the_lines_browsers_draw() {
        // Chrome, `width: 30px; height: 20px; overflow: hidden; resize: both` on `#eee`,
        // the darkened and the lightened pixels of some rows from the corner.
        let rows = |device: f32, y: i32, light: bool| {
            let mut spans: Vec<_> = handle(device)
                .into_iter()
                .filter(|(_, l)| *l == light)
                .flat_map(|(rows, _)| rows)
                .filter(|row| row.1 == y)
                .map(|(x, _, width)| (x, width))
                .collect();
            spans.sort_unstable();
            spans
        };
        assert_eq!(rows(1.0, -9, false), [(-3, 1)]);
        assert_eq!(rows(1.0, -5, false), [(-7, 1), (-3, 1)]);
        assert_eq!(rows(1.0, -3, false), [(-9, 1), (-5, 1)]);
        assert_eq!(rows(1.0, -3, true), [(-8, 1), (-4, 1)]);
        assert!(rows(1.0, -2, false).is_empty());
        assert_eq!(rows(2.0, -19, false), [(-5, 1)]);
        assert_eq!(rows(2.0, -18, false), [(-6, 3)]);
        assert_eq!(rows(2.0, -12, false), [(-12, 3), (-5, 1)]);
        assert_eq!(rows(2.0, -11, false), [(-13, 3), (-6, 3)]);
        assert_eq!(rows(2.0, -20, false), []);
    }

    #[test]
    fn only_rows_of_cells_show_their_background_in_cells() {
        // CSS 2.1 §17.5.1. A group with other content keeps its own background, as Chrome
        // draws it for `display: table-row-group` on a box with text.
        let node = |id: &str, children: serde_json::Value| {
            serde_json::json!({"id": id, "kind": "element", "tag": "div",
                "x": 0, "y": 0, "width": 10, "height": 10, "children": children})
        };
        let count = |children: serde_json::Value| {
            let group: BoxNode = serde_json::from_value(node("group", children)).expect("box");
            let display = |child: &BoxNode| match child.id.as_str() {
                "cell" => Some("table-cell"),
                "row" => Some("table-row"),
                _ => None,
            };
            let mut cells = Vec::new();
            cells_of(&group, &display, true, &mut cells).then_some(cells.len())
        };
        let none = || serde_json::json!([]);
        let cell = || node("cell", none());
        let row = node("row", serde_json::json!([cell(), cell()]));
        assert_eq!(count(serde_json::json!([row])), Some(2));
        assert_eq!(count(serde_json::json!([node("other", none())])), None);
    }

    fn hidden(content: serde_json::Value, declarations: &[(&str, &str)]) -> bool {
        let style: Vec<_> = [("emptyCells", "hide")]
            .iter()
            .chain(declarations)
            .map(|(name, value)| {
                serde_json::json!({"property": name, "value": {"kind": "keyword", "value": value}})
            })
            .collect();
        let root = serde_json::json!({
            "id": "td", "kind": "element", "tag": "td", "style": style, "children": content});
        let model = serde_json::json!({"components": [{"id": "c", "root": root}]});
        let context = crate::shared::shared_paint_context(&model, &crate::RenderEnv::default())
            .expect("context");
        // Layout makes no box for any of these.
        let node = serde_json::from_value(serde_json::json!({
            "id": "td", "kind": "element", "tag": "td",
            "x": 0, "y": 0, "width": 10, "height": 10}))
        .expect("box");
        hidden_empty_cell(&node, &context.styles["td"], &context)
    }

    fn child(tag: &str, declarations: &[(&str, &str)], content: serde_json::Value) -> Value {
        let style: Vec<_> = declarations
            .iter()
            .map(|(name, value)| {
                serde_json::json!({"property": name, "value": {"kind": "keyword", "value": value}})
            })
            .collect();
        serde_json::json!({
            "id": format!("{tag}{}", declarations.len()), "kind": "element", "tag": tag,
            "style": style, "children": content})
    }

    #[test]
    fn a_cell_is_empty_by_its_content_not_by_its_boxes() {
        use serde_json::json;
        // Regression: an empty span or a br counted as no content. Chrome's results.
        assert!(hidden(json!([]), &[]));
        assert!(hidden(
            json!([{"id": "t", "kind": "text", "content": {"kind": "literal", "value": "  "}}]),
            &[]
        ));
        assert!(!hidden(json!([child("span", &[], json!([]))]), &[]));
        assert!(!hidden(json!([child("br", &[], json!([]))]), &[]));
        let absolute = child("b", &[("position", "absolute")], json!([]));
        assert!(hidden(json!([absolute]), &[]));
        let gone = child("div", &[("display", "none")], json!([]));
        assert!(hidden(json!([gone]), &[]));
        let contents = |content| child("i", &[("display", "contents")], content);
        assert!(hidden(json!([contents(json!([]))]), &[]));
        assert!(!hidden(
            json!([contents(json!([child("span", &[], json!([]))]))]),
            &[]
        ));
        // An element counts even when everything in it is out of the flow.
        assert!(!hidden(json!([child("span", &[], json!([absolute]))]), &[]));
        // Only separated borders hide cells, and only cells are hidden.
        assert!(!hidden(json!([]), &[("borderCollapse", "collapse")]));
        assert!(!hidden(json!([]), &[("display", "block")]));
    }

    #[test]
    fn text_in_a_cell_counts_when_it_has_a_line() {
        use serde_json::json;
        let at = json!({"file": "a", "line": 1, "column": 1, "start": 0, "end": 0});
        let hidden = |text: &str, white_space: &str| {
            let keyword = |name: &str, value: &str| {
                json!({"property": name, "value": {"kind": "keyword", "value": value},
                "from": {"syntax": "stylesheet", "text": "", "location": at}})
            };
            let cell = json!({"id": "td", "kind": "element", "tag": "td", "location": at,
                "style": [keyword("display", "table-cell"), keyword("emptyCells", "hide"),
                    keyword("whiteSpace", white_space)],
                "children": [{"id": "t", "kind": "text", "location": at,
                    "parts": [{"kind": "literal", "value": text}]}]});
            let row = json!({"id": "tr", "kind": "element", "tag": "tr", "location": at,
                "style": [keyword("display", "table-row")], "children": [cell]});
            let root = json!({"id": "table", "kind": "element", "tag": "table", "location": at,
                "style": [keyword("display", "table")], "children": [row]});
            let model = json!({"schemaVersion": 1, "files": [],
                "extractor": {"name": "t", "version": "1"},
                "components": [{"id": "c", "name": "C", "location": at, "root": root}]});
            let source = serde_json::from_value(model.clone()).expect("model");
            let input = dui_layout::LayoutInput {
                component: "c".into(),
                width: 200.0,
                height: 100.0,
                root_font_size: None,
                font_scale: None,
                zoom: None,
                color_scheme: None,
            };
            let mut measurer = dui_layout::DeterministicTextMeasurer::default();
            let tree = dui_layout::layout_model(&source, &input, &mut measurer).expect("layout");
            let tree = serde_json::to_value(&tree).expect("tree");
            fn find<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
                if node["id"] == id {
                    return Some(node);
                }
                node["children"]
                    .as_array()?
                    .iter()
                    .find_map(|n| find(n, id))
            }
            let node = serde_json::from_value(find(&tree["root"], "td").expect("cell").clone())
                .expect("box");
            let context = crate::shared::shared_paint_context(&model, &crate::RenderEnv::default())
                .expect("context");
            hidden_empty_cell(&node, &context.styles["td"], &context)
        };
        // Chrome's results: white space alone is content only where it is preserved.
        assert!(hidden("  ", "normal"));
        assert!(!hidden("  ", "pre"));
        assert!(!hidden("\u{a0}", "normal"));
        assert!(!hidden("a", "normal"));
    }

    #[test]
    fn platform_drawn_styles_are_reported() {
        let mut values = Values::new();
        assert_eq!(support(&values, "elevation"), Some(Ok(())));
        values.insert(
            "elevation".into(),
            RValue::Length(crate::LengthValue::Px(4.0)),
        );
        assert_eq!(support(&values, "elevationSpotColor"), Some(Err(ELEVATION)));
        values.insert("resizeHandle".into(), RValue::Keyword("both".into()));
        assert_eq!(support(&values, "resizeHandle"), Some(Ok(())));
        // `resize` does not apply to a box that shows its overflow.
        assert!(!resizable(&values));
        values.insert("overflow".into(), RValue::Keyword("hidden".into()));
        assert!(resizable(&values));
        values.insert("boxDecorationBreak".into(), RValue::Keyword("clone".into()));
        assert_eq!(support(&values, "boxDecorationBreak"), Some(Err(CLONE)));
        assert_eq!(support(&values, "color"), None);
    }
}
