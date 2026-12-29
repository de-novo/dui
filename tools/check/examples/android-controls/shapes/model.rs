use super::*;
fn length(p: &str, n: i32) -> V {
    declare(p, json!({"kind":"length","value":n,"unit":"dp"}))
}
fn pixels(p: &str, n: i32) -> V {
    declare(p, json!({"kind":"length","value":n,"unit":"px"}))
}
fn color(p: &str) -> V {
    declare(p, json!({"kind":"color","value":"#204080ff"}))
}
fn element(id: &str, w: i32, h: i32) -> V {
    json!({"id":id,"kind":"element","tag":"div","location":location(),"children":[],
"style":[length("width",w),length("height",h),keyword("boxSizing","border-box")]})
}
fn clip(node: &mut V, c: &Case) -> Result<()> {
    let style = styles(node)?;
    style.extend([
        keyword("position", "relative"),
        keyword("overflowX", "clip"),
        keyword("overflowY", "clip"),
    ]);
    if c.kind == "round" {
        for corner in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
            style.push(length(&format!("border{corner}Radius"), 16));
        }
    }
    let mut children = vec![];
    let mut add = |x, y, w, h| -> Result<()> {
        let mut chip = element(&format!("chip{}", children.len()), w, h);
        styles(&mut chip)?.extend([
            keyword("position", "absolute"),
            length("left", x),
            length("top", y),
            color("background"),
        ]);
        children.push(chip);
        Ok(())
    };
    if c.kind == "field" {
        add(0, 0, c.width, c.height)?;
    } else {
        for i in [0, 6, 15] {
            for x in [i, c.width - i - 3] {
                for y in [i, c.height - i - 3] {
                    add(x, y, 3, 3)?;
                }
            }
        }
    }
    node["children"] = V::Array(children);
    Ok(())
}
pub(super) fn document(c: &Case, screen: Screen) -> Result<V> {
    let mut node = element("layout.0", c.width, c.height);
    let z = screen.2 as i32;
    if c.marker() {
        // Stock BulletSpan defaults are in device pixels at both densities.
        styles(&mut node)?.extend([
            keyword("display", "list-item"),
            keyword("listStyleType", "disc"),
            keyword("listStylePosition", "outside"),
            length("paddingStart", 32),
            keyword("whiteSpace", "pre"),
            length("lineHeight", 32),
            color("color"),
            pixels("listMarkerSize", 8 / z),
            if c.kind == "size" {
                length("listMarkerGap", 6)
            } else {
                pixels("listMarkerGap", 2 / z)
            },
        ]);
    } else if c.stroke() {
        styles(&mut node)?.extend([
            keyword("borderStyle", "dashed"),
            length("borderWidth", 2),
            color("borderColor"),
            if c.kind == "gap" {
                length("borderDashLength", 7)
            } else {
                length("borderDashGap", 3)
            },
            pixels(c.property, 0),
        ]);
    } else {
        clip(&mut node, c)?;
    }
    if c.amount >= 0 {
        styles(&mut node)?.push(length(c.property, c.amount));
    }
    let xml = serde_json::to_string(c)?;
    let raw = serde_json::value::to_raw_value(&Wire(&node))?;
    let inputs = Inputs::from([(c.name.clone(), entry(&xml, &raw)?)]);
    let mut doc = context(super::super::model::model(&inputs, &c.name, screen)?)?;
    if c.marker() {
        field_mut(&mut doc)["children"] = json!([{"kind":"text","id":"spacer","location":location(),"parts":[{"kind":"literal","value":" "}]}]);
    }
    Ok(doc)
}
fn matches(d: &V, p: &str, form: &str) -> bool {
    if d["property"] != p {
        return false;
    }
    let v = &d["value"];
    match v["kind"].as_str() {
        Some("length") => form.strip_prefix("length:") == v["unit"].as_str(),
        Some("keyword") => v["value"] == form,
        Some(kind) => kind == form,
        None => false,
    }
}
pub(super) fn has(node: &V, p: &str, form: &str) -> bool {
    node["style"]
        .as_array()
        .is_some_and(|a| a.iter().any(|d| matches(d, p, form)))
        || node["children"]
            .as_array()
            .is_some_and(|a| a.iter().any(|child| has(child, p, form)))
}
pub(super) fn remove(doc: &V, p: &str, form: &str) -> V {
    fn visit(node: &mut V, p: &str, form: &str) {
        if let Some(style) = node.get_mut("style").and_then(V::as_array_mut) {
            style.retain(|d| !matches(d, p, form));
        }
        if let Some(children) = node.get_mut("children").and_then(V::as_array_mut) {
            for child in children {
                visit(child, p, form);
            }
        }
    }
    let mut copy = doc.clone();
    visit(&mut copy["components"][0]["root"], p, form);
    copy
}
