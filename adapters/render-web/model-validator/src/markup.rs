//! The reference markup of a scene: each element with the CSS of its winning values.
use crate::{
    Result,
    css::{Values, amount, is, js, kebab, pixels, word},
    reference::declaration_css,
    rows::{self, Case},
    scene::{SceneNode, decl, keyword, length},
};
use serde_json::{Map, Value};

/// The inherited properties, in the order the reference writes them.
const INHERITED: [&str; 37] = [
    "borderCollapse",
    "color",
    "fontFeatures",
    "fontVariationAxes",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "listStyleType",
    "listStylePosition",
    "blockEllipsis",
    "overflowWrap",
    "textAlign",
    "textTransform",
    "tabSize",
    "textIndent",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textDecorationSkipInk",
    "lineBreakStrategy",
    "visibility",
    "whiteSpace",
    "wordBreak",
    "writingDirection",
    "writingMode",
    // SVG 2 section 13 property tables: the vector paint family inherits.
    "fillPaint",
    "fillOpacity",
    "strokePaint",
    "strokeWidth",
    "strokeLineCap",
    "strokeLineJoin",
    "strokeMiterlimit",
    "strokeDashArray",
    "strokeDashOffset",
    "strokeOpacity",
];

pub fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn attr_escape(text: &str) -> String {
    html_escape(text).replace('\'', "&#39;")
}

/// What a declared value means on an element: the value of a token, the parent's value for
/// `inherit`, and nothing for a value that is not resolved.
fn resolve(property: &str, value: &Value, parent: &Values) -> Option<Value> {
    if value["kind"] == "unresolved" {
        return None;
    }
    if value["kind"] == "token" {
        return value.get("resolved").cloned();
    }
    if word(Some(value)) != Some("inherit") {
        return Some(value.clone());
    }
    let inherited = parent.get(property);
    // A script level written as a step would step again on this element.
    if property == "mathDepth" && is(inherited, "keyword") {
        return Some(value.clone());
    }
    inherited.cloned()
}

/// The winning values of an element.
pub fn node_values(node: &SceneNode, parent: &Values) -> Values {
    let mut values = Map::new();
    for property in INHERITED {
        if let Some(value) = parent.get(property) {
            values.insert(property.to_owned(), value.clone());
        }
    }
    for entry in &node.style {
        if let Some(value) = resolve(&entry.property, &entry.value, parent) {
            values.insert(entry.property.clone(), value);
        } else if INHERITED.contains(&entry.property.as_str()) {
            values.shift_remove(&entry.property);
        }
    }
    values
}

/// The HTML element of a node: the standard one of its role, or else its own.
pub fn reference_tag(node: &SceneNode) -> &str {
    match node.role.as_deref() {
        Some("container" | "scroll") => "div",
        Some("text") => "span",
        Some("image") => "img",
        Some("button") => "button",
        Some("textField") => "input",
        Some("list") => "ul",
        Some("listItem") => "li",
        Some("link") => "a",
        _ => &node.tag,
    }
}

fn attributes(node: &SceneNode, own: &Attributes) -> String {
    let mut out: Vec<String> = own
        .iter()
        .map(|(name, value)| format!("{name}=\"{}\"", attr_escape(value)))
        .collect();
    for (name, value) in &node.props {
        let facts = ["assetSrc", "intrinsicWidth", "intrinsicHeight"];
        if own.iter().any(|(taken, _)| taken == name)
            || name.starts_with("on")
            || facts.contains(&name.as_str())
        {
            continue;
        }
        match value {
            Value::Bool(true) => out.push(name.clone()),
            Value::Bool(false) | Value::Null => {}
            Value::String(text) => out.push(format!("{name}=\"{}\"", attr_escape(text))),
            Value::Number(_) | Value::Array(_) | Value::Object(_) => {
                out.push(format!("{name}=\"{}\"", attr_escape(&value.to_string())));
            }
        }
    }
    for (tag, name, initial) in [("img", "alt", ""), ("a", "href", "#")] {
        if reference_tag(node) == tag && !out.iter().any(|own| own.starts_with(name)) {
            out.push(format!("{name}=\"{initial}\""));
        }
    }
    out.iter().map(|own| format!(" {own}")).collect()
}

/// Flutter `BoxFit.fitWidth` and `fitHeight` scale the content uniformly until one side meets
/// the box's, centred. That scale is CSS's `contain` where it is the smaller of the two side
/// ratios and `cover` where it is the larger (CSS Images 3 §5.5), from the box's pixel size
/// and the image's natural size. Any other value stays as it is.
fn fit_by_axis(node: &SceneNode, values: &Values, value: Value) -> Value {
    let across = match word(Some(&value)) {
        Some("fit-width") => true,
        Some("fit-height") => false,
        _ => return value,
    };
    let ratio = |side: &str, natural: &str| {
        pixels(values.get(side))
            .zip(node.props.get(natural).and_then(Value::as_f64))
            .map(|(size, natural)| size / natural)
            .filter(|ratio| *ratio > 0.0)
    };
    let sides = ratio("width", "intrinsicWidth").zip(ratio("height", "intrinsicHeight"));
    let Some((width, height)) = sides else {
        return value;
    };
    let own = if across { width } else { height };
    keyword(if own <= width.min(height) {
        "contain"
    } else {
        "cover"
    })
}

type Attributes = Vec<(String, String)>;

/// The winning values of an element, its reference CSS and the markup attributes its table
/// rows draw with.
struct NodeCss {
    values: Values,
    css: Vec<String>,
    attributes: Attributes,
}

fn node_css(node: &SceneNode, parent: &Values) -> Result<NodeCss> {
    let values = node_values(node, parent);
    let tag = reference_tag(node);
    let mut css = Vec::new();
    let mut attributes: Attributes = Vec::new();
    let mut declared = Vec::new();
    for entry in &node.style {
        let property = entry.property.as_str();
        let Some(mut value) = resolve(property, &entry.value, parent) else {
            continue;
        };
        declared.push(property);
        let row = rows::find(property)?;
        if row.is_some_and(|row| row.own_text_only) && node.text.is_none() {
            continue;
        }
        if property == "replacedContentFit" {
            value = fit_by_axis(node, &values, value);
        }
        css.extend(declaration_css(property, &value, &values, tag)?);
        let drawn = row.and_then(|row| row.attributes.as_ref());
        for (name, value) in drawn.map_or_else(Vec::new, |of| of(&values[property])) {
            attributes.retain(|(taken, _)| *taken != name);
            attributes.push((name, value));
        }
    }
    for property in INHERITED {
        if let Some(value) = values
            .get(property)
            .filter(|_| !declared.contains(&property))
        {
            css.extend(declaration_css(property, value, &values, tag)?);
        }
    }
    // Table rows whose drawing places the children of the element that declares them.
    for (property, value) in parent {
        if let Some(of_child) = rows::find(property)?.and_then(|row| row.child_css.as_ref()) {
            let case = Case {
                value,
                values: parent,
                tag,
            };
            css.extend(of_child(&case, &values));
        }
    }
    Ok(NodeCss {
        values,
        css,
        attributes,
    })
}

fn own_px(node: &SceneNode, property: &str) -> Option<f64> {
    pixels(node.declared(property))
}

/// Puts CSS before the rest of an element's own style.
fn style_first(html: &str, css: &str) -> String {
    html.replacen("style=\"", &format!("style=\"{css}; "), 1)
}

/// The positioned block the reference draws for a grid with `gridAutoFlow: row-lanes` (items
/// stack down columns) or `column-lanes` (items stack along rows), from the scene's pixel
/// lanes, gaps, padding and item lengths. Each item goes to the lane that ends first, the
/// earlier lane of two that end alike, one gap behind the item before it, and fills its lane
/// across. The grid is as long as its longest lane, and as wide or high as its lanes across.
fn lane_grid(
    node: &SceneNode,
    values: &Values,
    children: &mut [String],
    css: &mut Vec<String>,
) -> Result<()> {
    let down = match word(values.get("gridAutoFlow")) {
        Some("row-lanes") => true,
        Some("column-lanes") => false,
        _ => return Ok(()),
    };
    let pick = |down_name, along_name| if down { down_name } else { along_name };
    let tracks = values
        .get(pick("gridTemplateColumns", "gridTemplateRows"))
        .and_then(|value| value["tracks"].as_array())
        .ok_or("lane grid references need lanes")?;
    if tracks.iter().any(|track| track["unit"] != "px") {
        return Err("lane grid references need pixel lanes".into());
    }
    let sizes: Vec<f64> = tracks.iter().map(amount).collect();
    let across = own_px(node, pick("columnGap", "rowGap")).unwrap_or(0.0);
    let gap = own_px(node, pick("rowGap", "columnGap")).unwrap_or(0.0);
    let left = own_px(node, "paddingStart").unwrap_or(0.0);
    let top = own_px(node, "paddingTop").unwrap_or(0.0);
    let mut lanes = Vec::new();
    let mut offset = 0.0;
    for size in &sizes {
        // The offset of the lane, its size, and where its items end.
        lanes.push((offset, *size, 0.0));
        offset += size + across;
    }
    let mut longest = 0_f64;
    for (child, html) in node.children.iter().zip(children) {
        let along = own_px(child, pick("height", "width"))
            .ok_or("lane grid references need pixel item lengths")?;
        let (offset, size, end) = lanes
            .iter_mut()
            .min_by(|(_, _, left), (_, _, right)| left.total_cmp(right))
            .ok_or("lane grid references need lanes")?;
        let start = *end;
        *end = start + along + gap;
        longest = longest.max(start + along);
        let (x, y, width, height) = if down {
            (*offset, start, *size, along)
        } else {
            (start, *offset, along, *size)
        };
        let place = format!(
            "position: absolute; left: {}px; top: {}px; width: {}px; height: {}px",
            js(left + x),
            js(top + y),
            js(width),
            js(height)
        );
        *html = style_first(html, &place);
    }
    css.extend(["display: block", "position: relative"].map(str::to_owned));
    if down {
        css.push(format!("height: {}px", js(longest)));
    } else {
        css.push(format!("height: {}px", js(offset - across)));
        css.push(format!("min-width: {}px", js(longest)));
    }
    Ok(())
}

/// A table with `tableLayout: grow` as an automatic table whose cells declare the widths of
/// their columns: each column as wide as its widest cell asks for (the declared pixel width of
/// the cell's blocks, its side borders and paddings), and the table's width less its border
/// spacing and those widths shared by the largest `grow` of the column's cells.
fn grow_table(node: &SceneNode) -> Result<Option<SceneNode>> {
    if node.tag != "table" || word(node.declared("tableLayout")) != Some("grow") {
        return Ok(None);
    }
    let needs = || "growing table references need full rows, a pixel width and border spacing";
    let spacing = node
        .declared("borderSpacing")
        .and_then(|value| value["horizontal"]["value"].as_f64())
        .ok_or_else(needs)?;
    let width = own_px(node, "width").ok_or_else(needs)?;
    let edges = |cell: &SceneNode| {
        let own = |property: &str| own_px(cell, property).unwrap_or(0.0);
        own("paddingStart") + own("paddingEnd") + 2.0 * own("borderWidth")
    };
    let count = node.children.first().ok_or_else(needs)?.children.len();
    if node.children.iter().any(|row| row.children.len() != count) {
        return Err(needs().into());
    }
    let largest = |of: &dyn Fn(&SceneNode) -> f64| -> Vec<f64> {
        (0..count)
            .map(|column| {
                let cells = node.children.iter().map(|row| of(&row.children[column]));
                cells.fold(0.0, f64::max)
            })
            .collect()
    };
    let wanted = largest(&|cell| {
        let blocks = cell
            .children
            .iter()
            .filter_map(|block| own_px(block, "width"));
        blocks.fold(0.0, f64::max) + edges(cell)
    });
    let shares = largest(&|cell| {
        cell.declared("grow")
            .filter(|grow| grow["kind"] == "number")
            .map_or(0.0, amount)
    });
    #[expect(clippy::cast_precision_loss, reason = "a table has few columns")]
    let room = width - spacing * (count as f64 + 1.0) - wanted.iter().sum::<f64>();
    let shared: f64 = shares.iter().sum();
    if room <= 0.0 || shared <= 0.0 {
        return Err("growing table references need room to share".into());
    }
    let mut table = node.clone();
    for row in &mut table.children {
        for (column, cell) in row.children.iter_mut().enumerate() {
            let own = wanted[column] + (room * shares[column]) / shared - edges(cell);
            cell.style.push(decl("width", length(own, "px")));
        }
    }
    Ok(Some(table))
}

/// `::first-letter` and `::first-line` rules for an element's generated boxes, written from
/// their own reference CSS, and the name the rules select. It is a hash of the CSS, so the
/// reference and the baseline, which share one page, never match each other's rules.
fn pseudo_rules(node: &SceneNode, values: &Values) -> Result<Option<(String, String)>> {
    let mut rules = Vec::new();
    for side in ["firstLetter", "firstLine"] {
        let own = node.generated_boxes.iter().find(|(name, _)| *name == side);
        if let Some((_, own)) = own {
            let css = node_css(own, values)?.css.join("; ");
            rules.push(format!("::{}{{{css}}}", kebab(side)));
        }
    }
    if rules.is_empty() {
        return Ok(None);
    }
    // The 32-bit FNV-1a hash.
    let hash = rules
        .concat()
        .encode_utf16()
        .fold(0x811c_9dc5_u32, |hash, unit| {
            (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
        });
    let name = format!("p{hash:x}");
    let rules: String = rules
        .iter()
        .map(|rule| format!("[data-dui-reference-pseudo=\"{name}\"]{rule}"))
        .collect();
    let rules = rules.replace('<', "\\3c ");
    Ok(Some((name, format!("<style>{rules}</style>"))))
}

fn node_html(node: &SceneNode, parent: &Values) -> Result<String> {
    let grown = grow_table(node)?;
    let node = grown.as_ref().unwrap_or(node);
    let NodeCss {
        values,
        mut css,
        attributes: mut own,
    } = node_css(node, parent)?;
    let pseudo = pseudo_rules(node, &values)?;
    if let Some((name, _)) = &pseudo {
        own.push(("data-dui-reference-pseudo".to_owned(), name.clone()));
    }
    let pseudo = pseudo.map_or_else(String::new, |(_, rules)| rules);
    let overlay = word(values.get("direction")) == Some("overlay");
    let mut children = Vec::new();
    for child in &node.children {
        let html = node_html(child, &values)?;
        children.push(if overlay {
            style_first(&html, "grid-area: 1/1")
        } else {
            html
        });
    }
    lane_grid(node, &values, &mut children, &mut css)?;
    let style = if css.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", attr_escape(&css.join("; ")))
    };
    let tag = reference_tag(node);
    let open = format!("{pseudo}<{tag}{}{style}>", attributes(node, &own));
    if ["img", "input", "br"].contains(&tag) {
        return Ok(open);
    }
    let mut text = node.text.as_deref().map_or_else(String::new, html_escape);
    let mut after = String::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut on_text = false;
    for entry in &node.style {
        let property = entry.property.as_str();
        if seen.contains(&property) {
            continue;
        }
        seen.push(property);
        let Some(row) = rows::find(property)? else {
            continue;
        };
        let own = values.get(property);
        let case = Case {
            value: own.unwrap_or(&Value::Null),
            values: &values,
            tag,
        };
        // A table row that draws on the glyphs writes the element's own text.
        if let Some(html) = row.text_html.as_ref().filter(|_| !on_text) {
            on_text = true;
            if node.text.is_some() {
                text = html(&text, &case);
            }
        }
        // Table rows drawn with a box over the content (a foreground layer).
        if let Some(html) = row.append_html.as_ref().filter(|_| own.is_some()) {
            after += &html(&case);
        }
    }
    Ok(format!("{open}{text}{}{after}</{tag}>", children.concat()))
}

pub fn scene_html(scene: &SceneNode) -> Result<String> {
    node_html(scene, &Map::new())
}

fn element_ids<'a>(node: &'a SceneNode, out: &mut Vec<&'a str>) {
    let id = node.props.get("id").and_then(Value::as_str);
    out.extend(id.filter(|id| !out.contains(id)));
    for child in &node.children {
        element_ids(child, out);
    }
}

/// The markup of a scene as one of the stages of a page. The target, the reference and the
/// baseline share the page, where `url(#id)` and `#id` name the first element with that id.
/// Each stage therefore gets ids of its own, and so do its references to them. It also loads
/// the test fonts itself, under families of its own.
pub fn stage_html(scene: &SceneNode, stage: &str) -> Result<String> {
    let mut html = scene_html(scene)?;
    let mut ids = Vec::new();
    element_ids(scene, &mut ids);
    for id in ids {
        for (before, after) in [("id=\"", "\""), ("url(#", ")"), ("href=\"#", "\"")] {
            html = html.replace(
                &format!("{before}{id}{after}"),
                &format!("{before}{id}-{stage}{after}"),
            );
        }
    }
    if scene.fonts.is_empty() {
        return Ok(html);
    }
    let mut faces = String::new();
    for font in &scene.fonts {
        let own = format!("{}Reference", font.family);
        faces += &format!(
            "@font-face{{font-family:{own};src:url(data:font/ttf;base64,{}) format(\"truetype\")}}",
            font.base64
        );
        html = html.replace(&font.family, &own);
    }
    Ok(format!("<style>{faces}</style>{html}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::div, style};
    use serde_json::json;

    /// An inherited value reaches the child, and a value that is not resolved leaves the
    /// element without one.
    #[test]
    fn an_unresolved_value_is_not_the_inherited_one() -> Result<()> {
        let unresolved = json!({ "kind": "unresolved", "reason": "missing token" });
        let scene = div(style! { overflowWrap: "break-word" }).with([
            div(Vec::new()),
            div(style! { overflowWrap: unresolved }),
            div(style! { overflowWrap: "anywhere" }),
        ]);
        assert_eq!(
            scene_html(&scene)?,
            "<div style=\"overflow-wrap: break-word\">\
             <div style=\"overflow-wrap: break-word\"></div>\
             <div></div>\
             <div style=\"overflow-wrap: anywhere\"></div></div>"
        );
        Ok(())
    }
}
