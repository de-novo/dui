//! The cells with a scene of their own: conditions, roles, layers, motion, the
//! `text-decoration` shorthand, and the values the adapter draws as a labelled placeholder.
use crate::{
    Result,
    cells::Cell,
    drawn::{Drawn, VIEWS, View, input, region_equal, regions_differ},
    fixture::{inline_source, location, model},
    markup::scene_html,
    scene::{Decl, SceneNode, color, decl, div, length, number_value},
    scenes::{TEXT, box_scene, list_scene, overflow_scene, text_scene},
    style,
    unproven::percent_without_base,
};
use serde_json::{Value, json};

const BLUE: &str = "#0000ff";
const RED: &str = "#ff0000";

/// The spec of a cell whose views differ in nothing but their size.
fn spec(cell: &Cell, view: View) -> Value {
    let input = view.input.clone();
    let views: Vec<Value> = VIEWS
        .into_iter()
        .map(|size| {
            View {
                assertions: view.assertions.clone(),
                ..view
            }
            .at(size)
        })
        .collect();
    json!({ "cell": cell.id, "input": input, "views": views })
}

/// A box whose declared value the adapter cannot draw: it shows the labelled placeholder.
fn placeholder(cell: &Cell, value: Value, mut scene: SceneNode, mapping: &str) -> Result<Drawn> {
    let property = cell.property.as_deref().unwrap_or("width");
    scene.target_mut()?.style.push(decl(property, value));
    let painted = |color: &str| json!({ "type": "rectColor", "color": color });
    let view = View {
        input: &input(&[]),
        reference: "",
        baseline: "",
        actions: &[],
        assertions: vec![painted("#d97706"), painted("#fff7ed")],
    };
    Ok(Drawn {
        model: model(&scene, None),
        spec: spec(cell, view),
        mapping: mapping.to_owned(),
    })
}

/// For the outline properties the unresolved fixture carries the exact `auto` value the
/// cascade produces: the platform focus-ring appearance and accent color are unproven, so
/// `auto` must stay unresolved rather than be guessed (CSS Basic User Interface 4 §4.3-4.4).
fn unresolved(cell: &Cell) -> Result<Drawn> {
    let property = cell.property.as_deref().unwrap_or_default();
    let (text, reason) = match property {
        "outlineStyle" => (
            "auto".to_owned(),
            "outline-style auto draws the platform-dependent focus ring whose appearance is not proven",
        ),
        "outlineColor" => (
            "auto".to_owned(),
            "outline-color auto computes to currentColor unless outline-style is auto; the platform accent color is not proven",
        ),
        _ => (format!("{property}: unresolved fixture"), "cell fixture"),
    };
    let value = json!({ "kind": "unresolved", "text": text, "reason": reason });
    let scene = match property {
        "listStyleType" | "listStylePosition" | "listStyleImage" => list_scene(),
        "textDecorationThickness" => text_scene(style! { textDecorationLine: "underline" }, TEXT),
        _ => box_scene(Vec::new(), Vec::new(), false),
    };
    placeholder(
        cell,
        value,
        scene,
        "adapter draws an explicit labelled unresolved placeholder",
    )
}

fn decoration(cell: &Cell) -> Result<Drawn> {
    let (shorthand, line, style, color, thickness) = match cell.id.rsplit('=').next() {
        Some("full") => (
            "underline overline wavy #0080ff 0.125em",
            "underline overline",
            "wavy",
            "#0080ff",
            "0.125em",
        ),
        Some("line-only") => ("underline", "underline", "solid", "#111111", "auto"),
        Some("none") => ("none", "none", "solid", "#111111", "auto"),
        _ => return Err(format!("{}: unknown shorthand", cell.id).into()),
    };
    let longhands: Vec<Decl> = style! {
        textDecorationLine: line, textDecorationStyle: style, textDecorationColor: color,
        textDecorationThickness: thickness,
    }
    .into_iter()
    .map(|entry| Decl {
        source: Some(format!("text-decoration:{shorthand};")),
        ..entry
    })
    .collect();
    let reference = text_scene(style! { textDecoration: shorthand }, TEXT);
    let baseline = if shorthand == "none" {
        style! { textDecorationLine: "underline" }
    } else {
        Vec::new()
    };
    let view = View {
        input: &input(&[("unresolvedLabels", json!(false))]),
        reference: &scene_html(&reference)?,
        baseline: &scene_html(&text_scene(baseline, TEXT))?,
        actions: &[],
        assertions: vec![region_equal(), regions_differ()],
    };
    Ok(Drawn {
        model: model(&text_scene(longhands, TEXT), None),
        spec: spec(cell, view),
        mapping: "CSS input decomposes the text-decoration shorthand into modeled longhands; the adapter paints those longhands and leaves font-dependent thickness unresolved".to_owned(),
    })
}

fn condition(cell: &Cell) -> Result<Drawn> {
    let kind = cell.id.trim_start_matches("when.");
    let slot = "src/Fixture.tsx#enabled";
    let when = match kind {
        "minWidth" | "maxWidth" => json!({ kind: { "value": 500, "unit": "px" } }),
        "interaction" => json!({ kind: "hover" }),
        "colorScheme" => json!({ kind: "dark" }),
        _ => json!({ "expr": { "kind": "slot", "slot": slot }, "equals": true }),
    };
    let mut inactive = box_scene(Vec::new(), style! { background: RED }, false);
    if kind == "interaction" {
        "button".clone_into(&mut inactive.target_mut()?.tag);
    }
    let mut scene = inactive.clone();
    scene.target_mut()?.style.push(Decl {
        when: Some(when),
        ..decl("background", color(BLUE))
    });
    let mut model = model(&scene, None);
    if kind == "expr" {
        model["components"][0]["slots"] = json!([{
            "id": slot,
            "name": "enabled",
            "kind": "local",
            "type": { "kind": "boolean" },
            "initial": { "kind": "literal", "value": true },
            "origin": "syntax",
            "location": location(),
        }]);
    }
    let (own, actions) = match kind {
        "colorScheme" => (
            input(&[("colorScheme", json!("dark"))]),
            vec![json!({
                "type": "setEmulatedMedia", "name": "prefers-color-scheme", "value": "dark",
            })],
        ),
        "interaction" => (
            input(&[]),
            vec![json!({ "type": "mouseMove", "x": 10, "y": 15 })],
        ),
        _ => (input(&[]), Vec::new()),
    };
    let (active, inactive) = (scene_html(&scene)?, scene_html(&inactive)?);
    let views: Vec<Value> = VIEWS
        .into_iter()
        .map(|size| {
            let holds = match kind {
                "minWidth" => size.0 >= 500,
                "maxWidth" => size.0 <= 500,
                _ => true,
            };
            let (reference, fill) = if holds {
                (&active, BLUE)
            } else {
                (&inactive, RED)
            };
            let pixel = json!({ "type": "pixel", "x": 70, "y": 45, "color": fill, "tolerance": 2 });
            View {
                input: &own,
                reference,
                baseline: &inactive,
                actions: &actions,
                assertions: vec![region_equal(), pixel],
            }
            .at(size)
        })
        .collect();
    Ok(Drawn {
        model,
        spec: json!({ "cell": cell.id, "input": own, "views": views }),
        mapping: "adapter evaluates the source-model condition and applies the declaration only when it holds".to_owned(),
    })
}

fn role_scene(role: &str) -> Result<SceneNode> {
    if role == "listItem" {
        let mut root = div(style! {
            width: "160px", height: "100px", fontSize: "20px", fontFamily: "serif",
        })
        .id("root")
        .with([div(style! { background: "#dddddd", width: "100px" })
            .id("target")
            .target()
            .text("List item")]);
        root.role = Some("list".to_owned());
        return Ok(root);
    }
    if role == "scroll" {
        let mut scene = overflow_scene(style! { overflowY: "scroll" });
        "span".clone_into(&mut scene.target_mut()?.tag);
        return Ok(scene);
    }
    let mut scene = box_scene(Vec::new(), Vec::new(), false);
    let target = scene.target_mut()?;
    let mut prop = |name: &str, value: &str| {
        target.props.insert(name.to_owned(), json!(value));
    };
    match role {
        "text" => target.text = Some("Role text".to_owned()),
        "image" => {
            let image = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='80' height='50'%3E%3Crect width='80' height='50' fill='%230000ff'/%3E%3C/svg%3E";
            prop("src", image);
            prop("assetSrc", image);
            prop("alt", "");
        }
        "textField" => prop("value", "Ag"),
        "list" => {
            let item = |id: &str, text: &str| div(Vec::new()).id(id).text(text);
            target
                .children
                .extend([item("item-a", "one"), item("item-b", "two")]);
        }
        "link" => {
            prop("href", "https://example.invalid/");
            target.text = Some("Link text".to_owned());
        }
        "container" => "span".clone_into(&mut target.tag),
        _ => {}
    }
    Ok(scene)
}

fn role(cell: &Cell) -> Result<Drawn> {
    let role = cell.id.trim_start_matches("role.");
    let plain = role_scene(role)?;
    let mut scene = plain.clone();
    scene.target_mut()?.role = Some(role.to_owned());
    let own = if role == "image" {
        input(&[("assetBaseUrl", json!("https://fixture.invalid/"))])
    } else {
        input(&[])
    };
    let view = View {
        input: &own,
        reference: &scene_html(&scene)?,
        baseline: &scene_html(&plain)?,
        actions: &[],
        assertions: vec![region_equal()],
    };
    Ok(Drawn {
        model: model(&scene, None),
        spec: spec(cell, view),
        mapping: "adapter maps the neutral role to the corresponding standard HTML element"
            .to_owned(),
    })
}

/// Two nested layers around a box, which no element of a scene stands for.
fn layer(cell: &Cell) -> Drawn {
    let styled = |style: Vec<Decl>| -> Vec<Value> {
        style
            .into_iter()
            .map(|entry| {
                json!({
                    "property": entry.property,
                    "value": entry.value,
                    "from": inline_source(&format!("{}: fixture", entry.property)),
                })
            })
            .collect()
    };
    let layer = |id: &str, style: Vec<Decl>, child: Value| {
        json!({
            "kind": "layer",
            "id": id,
            "location": location(),
            "style": styled(style),
            "from": inline_source("layer fixture"),
            "children": [child],
        })
    };
    let element = |id: &str, style: Vec<Decl>, children: &[Value]| {
        json!({
            "kind": "element",
            "id": id,
            "tag": "div",
            "location": location(),
            "style": styled(style),
            "props": {},
            "children": children,
        })
    };
    let child = element(
        "child",
        style! { width: "20px", height: "20px", background: BLUE },
        &[],
    );
    let inner = style! { background: RED, width: "40px", height: "40px" };
    let outer = style! { paddingTop: "10px", paddingStart: "10px" };
    let layers = layer("outer", outer, layer("inner", inner, child));
    let mut model = model(&div(Vec::new()).id("unused"), None);
    model["components"][0]["root"] = element(
        "root",
        style! { width: "160px", height: "100px", background: "#ffffff" },
        &[layers],
    );
    let nested = |outer: &str, inner: &str| {
        format!(
            "<div style=\"width: 160px; height: 100px; background-color: #ffffff\">\
             <div style=\"{outer}\"><div style=\"{inner}\">\
             <div style=\"width: 20px; height: 20px; background-color: #0000ff\"></div>\
             </div></div></div>"
        )
    };
    let padding = "padding-top: 10px; padding-left: 10px";
    let fill = "background-color: #ff0000; width: 40px; height: 40px";
    let view = View {
        input: &input(&[]),
        reference: &nested(padding, fill),
        baseline: &nested(fill, padding),
        actions: &[],
        assertions: vec![region_equal()],
    };
    Drawn {
        model,
        spec: spec(cell, view),
        mapping: "adapter renders nested layer nodes as nested boxes in model order".to_owned(),
    }
}

/// The progress of an easing at half its time (CSS Easing 1 §2).
fn half_way(easing: &str) -> f64 {
    let [x1, y1, x2, y2] = match easing {
        "ease" => [0.25, 0.1, 0.25, 1.0],
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        "cubicBezier" => CUBIC_BEZIER,
        _ => return 0.5,
    };
    let curve = |t: f64, first: f64, second: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * first + 3.0 * u * t * t * second + t * t * t
    };
    let (mut low, mut high, mut t) = (0.0, 1.0, 0.5);
    for _ in 0..40 {
        t = f64::midpoint(low, high);
        if curve(t, x1, x2) < 0.5 {
            low = t;
        } else {
            high = t;
        }
    }
    curve(t, y1, y2)
}

const CUBIC_BEZIER: [f64; 4] = [0.2, 0.0, 0.0, 1.0];

fn motion(cell: &Cell) -> Result<Drawn> {
    let trigger = cell.id.strip_prefix("motion.trigger.");
    let easing = cell.id.strip_prefix("motion.easing.").unwrap_or("linear");
    let trigger = trigger.unwrap_or("presence");
    let mut scene = box_scene(
        Vec::new(),
        style! { width: "20px", height: "30px", background: BLUE },
        false,
    );
    let target = scene.target_mut()?;
    target.text = Some(String::new());
    if trigger == "scroll" {
        target.style.push(decl("overflowY", "scroll"));
        target
            .children
            .push(div(style! { height: "120px" }).id("tall"));
    }
    let mut model = model(&scene, None);
    model["motion"] = json!([{
        "id": "motion-cell",
        "target": "target",
        "property": "width",
        "trigger": match trigger {
            "state" => json!({ "kind": trigger, "condition": { "interaction": "hover" } }),
            "presence" => json!({ "kind": trigger, "phase": "enter" }),
            _ => json!({ "kind": trigger }),
        },
        "from": length(20, "px"),
        "to": length(100, "px"),
        "durationMs": 1000,
        "easing": if easing == "cubicBezier" {
            json!({ "kind": easing, "points": CUBIC_BEZIER.map(number_value) })
        } else {
            json!({ "kind": easing })
        },
        "location": location(),
    }]);
    let mut reference = scene.clone();
    let moved = reference.target_mut()?;
    moved.style.retain(|entry| entry.property != "width");
    let width = 20.0 + 80.0 * half_way(easing);
    moved.style.push(decl("width", length(width, "px")));
    let mouse = |kind: &str| json!({ "type": kind, "x": 10, "y": 15 });
    let mut actions = match trigger {
        "state" => vec![mouse("mouseMove")],
        "gesture" => vec![mouse("mouseDown"), mouse("mouseUp")],
        "scroll" => vec![
            json!({
                "type": "evaluate",
                "expression":
                    r#"document.querySelector('[data-dui-node=\"target\"]').scrollTop = 20"#,
            }),
            json!({ "type": "waitFrame" }),
        ],
        _ => Vec::new(),
    };
    actions.push(json!({ "type": "setMotionTime", "id": "motion-cell", "time": 500 }));
    let view = View {
        input: &input(&[]),
        reference: &scene_html(&reference)?,
        baseline: &scene_html(&scene)?,
        actions: &actions,
        assertions: vec![region_equal()],
    };
    Ok(Drawn {
        model,
        spec: spec(cell, view),
        mapping: "adapter implements the motion trigger with Web Animations and fixture-controlled animation time".to_owned(),
    })
}

/// The cell, if it has a scene of its own.
pub fn draw(cell: &Cell) -> Result<Option<Drawn>> {
    if percent_without_base(cell) {
        return placeholder(
            cell,
            length(30, "percent"),
            box_scene(Vec::new(), Vec::new(), false),
            "adapter reports a percentage the property has no base for and draws a labelled placeholder",
        )
        .map(Some);
    }
    Ok(Some(match cell.group {
        "style" if cell.kind() == "unresolved" => unresolved(cell)?,
        "input" => decoration(cell)?,
        "when" => condition(cell)?,
        "role" => role(cell)?,
        "node" => layer(cell),
        "motion.trigger" | "motion.easing" => motion(cell)?,
        _ => return Ok(None),
    }))
}
