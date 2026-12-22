//! The boxes of shapes inside an SVG element.

use super::{
    model_text::{find_model_node_by_id, flatten_fragment_nodes, literal_expr, number_prop},
    output::BoxNode,
};
use dui_core::source_model as sm;

#[derive(Clone, Copy)]
struct SvgTransform {
    scale: f64,
    tx: f64,
    ty: f64,
}

fn svg_points(text: &str) -> Vec<(f64, f64)> {
    let numbers: Vec<f64> = text
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter_map(|part| part.parse::<f64>().ok())
        .collect();
    numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

#[derive(Clone, Copy)]
enum PathToken {
    Command(char),
    Number(f64),
}

fn path_tokens(data: &str) -> Vec<PathToken> {
    let mut tokens = Vec::new();
    let mut chars = data.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_ascii_alphabetic() {
            tokens.push(PathToken::Command(ch));
            continue;
        }
        if !(ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.')) {
            continue;
        }
        let mut text = String::from(ch);
        while let Some(next) = chars.next_if(|next| {
            next.is_ascii_digit()
                || *next == '.'
                || (matches!(next, '-' | '+') && text.ends_with(['e', 'E']))
                || (matches!(next, 'e' | 'E') && !text.contains(['e', 'E']))
        }) {
            text.push(next);
        }
        if let Ok(number) = text.parse::<f64>() {
            tokens.push(PathToken::Number(number));
        }
    }
    tokens
}

/// Follows the commands of a path and collects its points with the control points.
struct PathWalk<'a> {
    tokens: &'a [PathToken],
    points: Vec<(f64, f64)>,
    at: (f64, f64),
    start: (f64, f64),
}

impl PathWalk<'_> {
    /// The numbers of the next command. `None` when another command comes before the last.
    fn numbers(&mut self, count: usize) -> Option<Vec<f64>> {
        let (numbers, rest) = self.tokens.split_at_checked(count)?;
        self.tokens = rest;
        numbers
            .iter()
            .map(|token| match token {
                PathToken::Number(value) => Some(*value),
                PathToken::Command(_) => None,
            })
            .collect()
    }

    /// Draws one command. Points of a relative one count from where it starts.
    fn draw(&mut self, command: char, values: &[f64]) {
        let from = self.at;
        let to = |from: f64, value: f64| {
            if command.is_ascii_lowercase() {
                from + value
            } else {
                value
            }
        };
        match command.to_ascii_uppercase() {
            'H' => self.at.0 = to(from.0, values[0]),
            'V' => self.at.1 = to(from.1, values[0]),
            'A' => self.at = (to(from.0, values[5]), to(from.1, values[6])),
            _ => {
                let points = values.as_chunks::<2>().0.iter();
                self.points
                    .extend(points.map(|[x, y]| (to(from.0, *x), to(from.1, *y))));
                self.at = self.points.last().copied().unwrap_or(self.at);
                return;
            }
        }
        self.points.push(self.at);
    }

    /// Follows the path to its end or to the first thing that is not a command. `None` when a
    /// command lacks a number.
    fn walk(&mut self) -> Option<()> {
        let mut repeated: Option<char> = None;
        while let Some(token) = self.tokens.first() {
            if let PathToken::Command(next) = token {
                repeated = Some(*next);
                self.tokens = &self.tokens[1..];
            }
            let Some(command) = repeated else { break };
            let count = match command.to_ascii_uppercase() {
                'Z' => {
                    self.at = self.start;
                    repeated = None;
                    continue;
                }
                'M' | 'L' | 'T' => 2,
                'H' | 'V' => 1,
                'S' | 'Q' => 4,
                'C' => 6,
                'A' => 7,
                _ => break,
            };
            if count > self.tokens.len() {
                break;
            }
            let values = self.numbers(count)?;
            self.draw(command, &values);
            // More points after a move are lines.
            match command {
                'M' => (self.start, repeated) = (self.at, Some('L')),
                'm' => (self.start, repeated) = (self.at, Some('l')),
                _ => {}
            }
        }
        Some(())
    }
}

fn svg_path_bounds(data: &str) -> Option<(f64, f64, f64, f64)> {
    let tokens = path_tokens(data);
    let mut walk = PathWalk {
        tokens: &tokens,
        points: Vec::new(),
        at: (0.0, 0.0),
        start: (0.0, 0.0),
    };
    walk.walk()?;
    let points = walk.points;
    let min_x = points.iter().map(|point| point.0).reduce(f64::min)?;
    let max_x = points.iter().map(|point| point.0).reduce(f64::max)?;
    let min_y = points.iter().map(|point| point.1).reduce(f64::min)?;
    let max_y = points.iter().map(|point| point.1).reduce(f64::max)?;
    Some((min_x, min_y, max_x - min_x, max_y - min_y))
}

fn svg_shape_local_bounds(element: &sm::Element) -> Option<(f64, f64, f64, f64)> {
    // A typed geometry winner replaces the attribute of the same name (SVG 2 §8). The
    // attribute itself is already the lowest-priority input of that winner.
    fn winner(element: &sm::Element, name: &str) -> Option<f64> {
        use sm::StyleProperty as P;
        let property = match name {
            "x" => P::ShapeX,
            "y" => P::ShapeY,
            "cx" => P::ShapeCenterX,
            "cy" => P::ShapeCenterY,
            "r" => P::ShapeRadius,
            "rx" => P::ShapeRadiusX,
            "ry" => P::ShapeRadiusY,
            _ => return None,
        };
        element
            .style
            .iter()
            .rev()
            .find(|declaration| declaration.property == property && declaration.when.is_none())
            .and_then(|declaration| match &declaration.value {
                sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                } => Some(*value),
                _ => None,
            })
    }
    fn prop(element: &sm::Element, name: &str, fallback: f64) -> f64 {
        winner(element, name)
            .or_else(|| number_prop(element, name))
            .or_else(|| number_prop(element, &name.replace('_', "-")))
            .unwrap_or(fallback)
    }
    match element.tag.as_str() {
        "rect" => Some((
            prop(element, "x", 0.0),
            prop(element, "y", 0.0),
            prop(element, "width", 0.0),
            prop(element, "height", 0.0),
        )),
        "circle" => {
            let radius = prop(element, "r", 0.0);
            Some((
                prop(element, "cx", 0.0) - radius,
                prop(element, "cy", 0.0) - radius,
                radius * 2.0,
                radius * 2.0,
            ))
        }
        "ellipse" => {
            let rx = prop(element, "rx", 0.0);
            let ry = prop(element, "ry", 0.0);
            Some((
                prop(element, "cx", 0.0) - rx,
                prop(element, "cy", 0.0) - ry,
                rx * 2.0,
                ry * 2.0,
            ))
        }
        "line" => {
            let x1 = prop(element, "x1", 0.0);
            let y1 = prop(element, "y1", 0.0);
            let x2 = prop(element, "x2", 0.0);
            let y2 = prop(element, "y2", 0.0);
            Some((x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs()))
        }
        "polygon" | "polyline" => {
            let text = element.props.get("points").and_then(literal_expr)?;
            let points = svg_points(&text);
            let min_x = points.iter().map(|point| point.0).reduce(f64::min)?;
            let max_x = points.iter().map(|point| point.0).reduce(f64::max)?;
            let min_y = points.iter().map(|point| point.1).reduce(f64::min)?;
            let max_y = points.iter().map(|point| point.1).reduce(f64::max)?;
            Some((min_x, min_y, max_x - min_x, max_y - min_y))
        }
        "path" => svg_path_bounds(&element.props.get("d").and_then(literal_expr)?),
        _ => None,
    }
}

fn svg_transform(element: &sm::Element, width: f64, height: f64) -> SvgTransform {
    let fallback_width = number_prop(element, "width").unwrap_or(width.max(1.0));
    let fallback_height = number_prop(element, "height").unwrap_or(height.max(1.0));
    let view_box = element
        .props
        .get("viewBox")
        .and_then(literal_expr)
        .and_then(|text| {
            let parts: Vec<f64> = text
                .split_whitespace()
                .filter_map(|part| part.parse().ok())
                .collect();
            (parts.len() == 4).then(|| (parts[0], parts[1], parts[2], parts[3]))
        })
        .unwrap_or((0.0, 0.0, fallback_width, fallback_height));
    let scale = (width / view_box.2.max(0.0001)).min(height / view_box.3.max(0.0001));
    SvgTransform {
        scale,
        tx: (width - view_box.2 * scale) / 2.0 - view_box.0 * scale,
        ty: (height - view_box.3 * scale) / 2.0 - view_box.1 * scale,
    }
}

fn apply_svg_child_geometry(
    element: &sm::Element,
    box_node: &mut BoxNode,
    svg_x: f64,
    svg_y: f64,
    transform: SvgTransform,
) {
    if let Some((x, y, width, height)) = svg_shape_local_bounds(element) {
        box_node.x = svg_x + x * transform.scale + transform.tx;
        box_node.y = svg_y + y * transform.scale + transform.ty;
        box_node.width = width * transform.scale;
        box_node.height = height * transform.scale;
    }
    for child_box in &mut box_node.children {
        if let Some(child_element) = element.visual_children().iter().find_map(|child| {
            if let sm::Node::Element(candidate) = child
                && candidate.id == child_box.id
            {
                Some(candidate)
            } else {
                None
            }
        }) {
            apply_svg_child_geometry(child_element, child_box, svg_x, svg_y, transform);
        }
    }
}

fn apply_svg_geometry_children(box_children: &mut [BoxNode], model_children: &[&sm::Node]) {
    for child_box in box_children {
        if child_box.kind == "anonymous-block" || child_box.kind == "fragment" {
            apply_svg_geometry_children(&mut child_box.children, model_children);
            continue;
        }
        if let Some(child_node) = find_model_node_by_id(model_children, &child_box.id) {
            apply_svg_geometry(child_box, child_node);
        }
    }
}

pub(super) fn apply_svg_geometry(box_node: &mut BoxNode, node: &sm::Node) {
    match node {
        sm::Node::Fragment(_) => {
            let mut flat = Vec::new();
            flatten_fragment_nodes(node, &mut flat);
            if let Some(matched) = find_model_node_by_id(&flat, &box_node.id) {
                apply_svg_geometry(box_node, matched);
            } else {
                apply_svg_geometry_children(&mut box_node.children, &flat);
            }
        }
        sm::Node::Element(element) if element.id == box_node.id => {
            if element.tag == "svg" {
                let transform = svg_transform(element, box_node.width, box_node.height);
                for child_box in &mut box_node.children {
                    if let Some(child_element) =
                        element.visual_children().iter().find_map(|child| {
                            if let sm::Node::Element(candidate) = child
                                && candidate.id == child_box.id
                            {
                                Some(candidate)
                            } else {
                                None
                            }
                        })
                    {
                        apply_svg_child_geometry(
                            child_element,
                            child_box,
                            box_node.x,
                            box_node.y,
                            transform,
                        );
                    }
                }
            }
            let mut flat = Vec::new();
            for child in element.visual_children() {
                flatten_fragment_nodes(child, &mut flat);
            }
            apply_svg_geometry_children(&mut box_node.children, &flat);
        }
        sm::Node::Element(element) => {
            let mut flat = Vec::new();
            for child in element.visual_children() {
                flatten_fragment_nodes(child, &mut flat);
            }
            if let Some(matched) = find_model_node_by_id(&flat, &box_node.id) {
                apply_svg_geometry(box_node, matched);
            } else {
                apply_svg_geometry_children(&mut box_node.children, &flat);
            }
        }
        sm::Node::Layer(layer) => {
            let mut flat = Vec::new();
            for child in &layer.children {
                flatten_fragment_nodes(child, &mut flat);
            }
            apply_svg_geometry_children(&mut box_node.children, &flat);
        }
        sm::Node::Text(_)
        | sm::Node::Placeholder(_)
        | sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{svg_path_bounds, svg_shape_local_bounds};
    use dui_core::source_model as sm;

    #[test]
    fn typed_vector_geometry_replaces_the_attribute_in_shape_bounds() {
        let shape: sm::Element = serde_json::from_value(serde_json::json!({
            "id": "dot", "tag": "circle",
            "props": {"cx": {"kind":"literal","value":"10"}, "cy": {"kind":"literal","value":"10"},
                "r": {"kind":"literal","value":"4"}},
            "style": [{"property":"shapeRadius","value":{"kind":"length","value":6,"unit":"px"},
                "from":{"syntax":"stylesheet","text":"r:6px","location":
                    {"file":"a.css","line":1,"column":1,"start":0,"end":5}}}],
            "location": {"file":"a.tsx","line":1,"column":1,"start":0,"end":5}
        }))
        .expect("element");
        assert_eq!(svg_shape_local_bounds(&shape), Some((4.0, 4.0, 12.0, 12.0)));
    }

    #[test]
    fn svg_path_bounds_follow_relative_lucide_commands() {
        assert_eq!(svg_path_bounds("m6 9 6 6 6-6"), Some((6.0, 9.0, 12.0, 6.0)));
    }
}
