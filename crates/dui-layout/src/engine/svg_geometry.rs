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

fn svg_path_bounds(data: &str) -> Option<(f64, f64, f64, f64)> {
    #[derive(Clone, Copy)]
    enum Token {
        Command(char),
        Number(f64),
    }
    let mut tokens = Vec::new();
    let mut chars = data.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() || ch == ',' {
            continue;
        }
        if ch.is_ascii_alphabetic() {
            tokens.push(Token::Command(ch));
            continue;
        }
        if ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.' {
            let mut text = String::from(ch);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_digit()
                    || next == '.'
                    || ((next == '-' || next == '+')
                        && matches!(text.chars().last(), Some('e' | 'E')))
                    || ((next == 'e' || next == 'E') && !text.contains(['e', 'E']))
                {
                    text.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            if let Ok(number) = text.parse::<f64>() {
                tokens.push(Token::Number(number));
            }
        }
    }
    fn number(tokens: &[Token], index: &mut usize) -> Option<f64> {
        match tokens.get(*index) {
            Some(Token::Number(value)) => {
                *index += 1;
                Some(*value)
            }
            _ => None,
        }
    }
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut index = 0usize;
    let mut command: Option<char> = None;
    let mut x = 0.0;
    let mut y = 0.0;
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    while index < tokens.len() {
        if let Some(Token::Command(next)) = tokens.get(index) {
            command = Some(*next);
            index += 1;
        }
        let Some(cmd) = command else { break };
        let relative = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        if upper == 'Z' {
            x = start_x;
            y = start_y;
            command = None;
            continue;
        }
        let arity = match upper {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'S' | 'Q' => 4,
            'C' => 6,
            'A' => 7,
            _ => break,
        };
        if index + arity > tokens.len() {
            break;
        }
        match upper {
            'M' | 'L' | 'T' => {
                let dx = number(&tokens, &mut index)?;
                let dy = number(&tokens, &mut index)?;
                let nx = if relative { x + dx } else { dx };
                let ny = if relative { y + dy } else { dy };
                points.push((nx, ny));
                x = nx;
                y = ny;
                if upper == 'M' {
                    start_x = x;
                    start_y = y;
                    command = Some(if relative { 'l' } else { 'L' });
                } else {
                    command = Some(cmd);
                }
            }
            'H' => {
                let dx = number(&tokens, &mut index)?;
                x = if relative { x + dx } else { dx };
                points.push((x, y));
                command = Some(cmd);
            }
            'V' => {
                let dy = number(&tokens, &mut index)?;
                y = if relative { y + dy } else { dy };
                points.push((x, y));
                command = Some(cmd);
            }
            'S' | 'Q' | 'C' | 'A' => {
                let values: Option<Vec<f64>> = (0..arity).try_fold(Vec::new(), |mut values, _| {
                    number(&tokens, &mut index).map(|value| {
                        values.push(value);
                        values
                    })
                });
                let values = values?;
                if upper == 'A' {
                    let nx = if relative { x + values[5] } else { values[5] };
                    let ny = if relative { y + values[6] } else { values[6] };
                    points.push((nx, ny));
                    x = nx;
                    y = ny;
                } else {
                    let pair_count = if upper == 'C' { 3 } else { 2 };
                    for pair in 0..pair_count {
                        let dx = values[pair * 2];
                        let dy = values[pair * 2 + 1];
                        let nx = if relative { x + dx } else { dx };
                        let ny = if relative { y + dy } else { dy };
                        points.push((nx, ny));
                        if pair + 1 == pair_count {
                            x = nx;
                            y = ny;
                        }
                    }
                }
                command = Some(cmd);
            }
            _ => break,
        }
    }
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
