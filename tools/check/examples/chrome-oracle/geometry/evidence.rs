//! What boxes from `dui layout-boxes` leave open, read from the model.
//!
//! The web renderer writes this evidence into its own boxes; those keep what they have.
use super::{Value, js, json};
use crate::{
    alignment::Node,
    audit::{
        color,
        compare::family_names,
        style::{Declarations, Screen},
    },
};
use std::collections::BTreeSet;

const INSETS: [&str; 4] = ["top", "right", "bottom", "left"];

fn reason(value: &Value) -> Option<String> {
    (value["kind"] == "unresolved").then(|| super::fallback(&value["reason"], "unresolved"))
}

/// Why the place of the box is an approximation: its position is not resolved, or one of its
/// insets is not and it is not static.
fn positioning(styles: &Declarations<'_>) -> Option<Value> {
    let open = |name| reason(&styles.get(name)?["value"]);
    let insets: Vec<_> = INSETS
        .into_iter()
        .filter_map(|name| Some((name, open(name)?)))
        .collect();
    let names = insets.iter().map(|(name, _)| *name);
    let plural = if insets.len() == 1 { "" } else { "s" };
    let detail = insets
        .iter()
        .map(|(name, reason)| format!("{name} ({reason})"))
        .collect::<Vec<_>>()
        .join(", ");
    let result = |reason: String, approximation: &str, properties: Vec<&str>| {
        Some(json!({
            "status": "unverified",
            "reason": reason,
            "approximation": approximation,
            "properties": properties
        }))
    };
    if let Some(position) = open("position") {
        let also = if insets.is_empty() {
            String::new()
        } else {
            format!("; inset input{plural} {detail} also unresolved")
        };
        return result(
            format!(
                "box position is unknown because position is unresolved ({position}){also}; normal-flow layout is only an unverified approximation"
            ),
            "normal-flow",
            std::iter::once("position").chain(names).collect(),
        );
    }
    let scheme = js::lower(&styles.get("position")?["value"]["value"]);
    if insets.is_empty() || !matches!(&*scheme, "relative" | "absolute" | "fixed" | "sticky") {
        return None;
    }
    result(
        format!(
            "box position is unknown because position {scheme} depends on unresolved inset input{plural} {detail}; the proven scheme is preserved and unresolved inset inputs are left unset; the painted position is only an unverified approximation"
        ),
        "proven-scheme",
        names.collect(),
    )
}

/// The families of the document whose faces may or may not apply to the screen.
fn open_families(model: &Value) -> BTreeSet<String> {
    js::items(&model["documentStyle"]["fontFaces"])
        .iter()
        .filter(|face| {
            !matches!(
                face["screenEvidence"]["status"].as_str(),
                Some("applies" | "does-not-apply")
            )
        })
        .filter_map(|face| face["family"].as_str())
        .flat_map(family_names)
        .collect()
}

/// The families of the page's own font faces, without those that do not apply to the screen.
fn page_families(model: &Value) -> BTreeSet<String> {
    js::items(&model["documentStyle"]["fontFaces"])
        .iter()
        .filter(|face| face["screenEvidence"]["status"] != "does-not-apply")
        .filter_map(|face| face["family"].as_str())
        .flat_map(family_names)
        .collect()
}

/// The fonts of the lines of a box whose first family the page does not bring. Chrome takes
/// them from the machine, and `dui layout-boxes` from the fonts of the viewer.
fn machine_fonts(item: &Value, page: &BTreeSet<String>) -> BTreeSet<String> {
    js::items(&item["textLines"])
        .iter()
        .filter(|line| !js::text(&line["text"]).trim().is_empty())
        .filter_map(|line| line["style"]["font"]["family"].as_str())
        .filter(|list| (family_names(list).first()).is_none_or(|first| !page.contains(first)))
        .map(str::to_owned)
        .collect()
}

fn font_unknown(screen: &Screen<'_>, node: usize, open: &BTreeSet<String>) -> bool {
    let family = screen
        .chain(node)
        .filter_map(|at| Some(&screen.styles(at).get("fontFamily")?["value"]))
        .find(|value| value["value"] != "inherit");
    family.is_some_and(|value| {
        value["kind"] == "keyword"
            && family_names(value["value"].as_str().unwrap_or_default())
                .iter()
                .any(|name| open.contains(name))
    })
}

fn without_fragment(url: &str) -> &str {
    url.split('#').next().unwrap_or_default()
}

/// Why the box shows a placeholder and not its content.
fn placeholder(model: &Value, node: &Value, inside_svg: bool) -> Option<String> {
    let prop = |name: &str| js::literal(&node["props"][name])?.as_str();
    if node["tag"] == "img" || node["role"] == "image" {
        let recorded = |source: &str| {
            js::items(&model["executedDocument"]["remoteResources"])
                .iter()
                .filter(|entry| entry["asset"].is_string())
                .filter_map(|entry| entry["url"].as_str())
                .any(|url| without_fragment(url) == without_fragment(source))
        };
        let kept = prop("assetSrc").is_some_and(|asset| !asset.is_empty())
            || prop("src").is_some_and(recorded);
        return (!kept).then(|| "image bytes were not materialized".to_owned());
    }
    if node["tag"] == "canvas"
        && node["drawing"].is_null()
        && prop("data-dui-canvas-status") == Some("unrenderable")
    {
        let reason = prop("data-dui-canvas-reason").unwrap_or("the drawing is not recorded");
        return Some(format!("unrenderable ({reason})"));
    }
    let boundary = node["module"].as_str().is_some_and(|name| !name.is_empty())
        && !js::truthy(&node["role"])
        && js::items(&node["children"]).is_empty()
        && !inside_svg;
    boundary.then(|| "package component implementation is not described".to_owned())
}

/// Elements a browser gives a background of its own.
const CONTROLS: [&str; 7] = [
    "button", "input", "select", "textarea", "progress", "meter", "dialog",
];

/// The background color of the model when it is plain, or why it cannot be compared.
fn background(node: &Value, styles: &Declarations<'_>) -> Value {
    let gap = |reason: &str| json!({"source": "model", "gap": reason});
    let open = js::items(&node["unresolvedStyle"])
        .iter()
        .filter_map(|entry| entry["cssProperty"].as_str())
        .any(|name| name.starts_with("background"));
    if open {
        return gap("the background is not resolved");
    }
    if let Some(layers) = styles.get("fillLayers").map(|layers| &layers["value"]) {
        if layers["kind"] != "fillLayers" {
            return gap("the background is not resolved");
        }
        if !js::items(&layers["layers"]).is_empty() {
            return gap("background images and gradients are not compared");
        }
    }
    let channels = match styles.get("background").map(|color| &color["value"]) {
        None if CONTROLS.contains(&&*js::lower(&node["tag"])) => {
            return gap("the background is the browser's own");
        }
        None => Some([0.; 4]),
        Some(value) if value["value"] == "transparent" => Some([0.; 4]),
        Some(value) if value["kind"] == "color" => color::parse(&js::text(&value["value"])),
        Some(_) => None,
    };
    let Some([r, g, b, a]) = channels else {
        return gap("the background is not a resolved plain color");
    };
    let [r, g, b] = [r, g, b].map(|channel| js::number_text(js::round(channel * 255.)));
    let color = format!("rgba({r}, {g}, {b}, {})", js::number_text(a));
    json!({"source": "model", "image": "none", "color": color})
}

/// Adds the evidence that a box of the screen does not carry.
pub fn add(boxes: &mut Value, model: &Value, chrome: &Value, nodes: &[Node<'_>]) {
    let screen = Screen::new(model, chrome, nodes);
    let open = open_families(model);
    let page = page_families(model);
    let ids: std::collections::HashMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (js::text(&node.value["id"]), i))
        .collect();
    let Some(boxes) = boxes.as_array_mut() else {
        return;
    };
    for item in boxes {
        let Some(&i) = ids.get(&js::text(&item["id"])) else {
            continue;
        };
        let machine = machine_fonts(item, &page);
        if !machine.is_empty() {
            item["machineFonts"] = json!(machine);
        }
        // The web renderer records the background it painted, and the rest with it.
        if !item["background"].is_null() {
            continue;
        }
        let node = nodes[i].value;
        let styles = screen.styles(i);
        item["background"] = background(node, &styles);
        if let Some(positioning) = positioning(&styles) {
            item["positioning"] = positioning;
        }
        if font_unknown(&screen, i, &open) {
            item["fontEvidence"] = "unknown".into();
        }
        let inside_svg = screen
            .chain(i)
            .skip(1)
            .any(|at| js::lower(&nodes[at].value["tag"]) == "svg");
        if let Some(reason) = placeholder(model, node, inside_svg) {
            item["rendererPlaceholder"] = true.into();
            item["rendererPlaceholderReason"] = reason.into();
        }
    }
}
