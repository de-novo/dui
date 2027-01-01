//! Evidence for failed copies only. Follow instances forward, then carry visibility
//! and paint requests back from consumers. A shared target can have many callers.
use super::super::{SvgScope, blank_text, is_resource, paints_a_box, resolved_value};
use super::{Index, dom_id};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
enum Need {
    Content,
    Fill,
    Stroke,
    MarkerStart,
    MarkerMid,
    MarkerEnd,
}

enum Paint {
    Inherit,
    Local(String),
    Other,
}

fn fragment(value: &str) -> Option<String> {
    let url = value.trim().strip_prefix("url(")?.split_once(')')?.0;
    url.trim()
        .trim_matches(['"', '\''])
        .strip_prefix('#')
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

fn presentation(node: &Value, name: &str) -> Option<Value> {
    crate::literal_prop(node, "style")
        .and_then(|style| style.get(name).cloned())
        .or_else(|| crate::literal_prop(node, name))
}

fn paint(node: &Value, declarations: &[&Value], name: &str, property: &str) -> Paint {
    if let Some(winner) = declarations
        .iter()
        .rev()
        .copied()
        .find(|d| d["property"] == property && d["provenance"] != "inherited")
    {
        // A typed paint wins over presentation attributes. Never interpret
        // unresolved declaration source text as a paint server.
        return match resolved_value(winner).and_then(|v| v["value"].as_str()) {
            Some("inherit" | "unset") => Paint::Inherit,
            _ => Paint::Other,
        };
    }
    let Some(value) = presentation(node, name) else {
        return Paint::Inherit;
    };
    match value.as_str().map(str::trim) {
        Some("inherit" | "unset") => Paint::Inherit,
        Some(value) => fragment(value).map_or(Paint::Other, Paint::Local),
        None => Paint::Other,
    }
}

fn href(node: &Value) -> Option<String> {
    let value = ["href", "xlink:href", "xlinkHref"]
        .into_iter()
        .find_map(|name| crate::literal_prop(node, name))?;
    value.as_str()?.trim().strip_prefix('#').map(str::to_owned)
}

struct Visit {
    callers: Vec<usize>,
    owner: Option<String>,
    fill: Paint,
    stroke: Paint,
    start: Paint,
    mid: Paint,
    end: Paint,
    resources: BTreeSet<String>,
    seen: [bool; 6],
    passing: Vec<Need>,
}

// A resource definition is not an instance. Only enter it through a
// consumed resource link (or a symbol through use).
fn definition(node: &Value) -> bool {
    let tag = node["tag"].as_str().unwrap_or_default();
    is_resource(tag) || matches!(tag, "defs" | "marker")
}

fn is_shape(tag: &str) -> bool {
    matches!(
        tag,
        "rect" | "circle" | "ellipse" | "polygon" | "polyline" | "path" | "line"
    )
}

pub(in crate::inline_svg) fn visible_references(
    drawing: &Value,
    env: &crate::RenderEnv,
    scope: SvgScope<'_>,
) -> BTreeSet<String> {
    let mut index = Index::default();
    index.add(drawing, None, false);
    for copy in env.page_references.used_by(drawing) {
        index.add(copy, None, false);
    }
    let mut visible = BTreeSet::new();
    let mut reached: BTreeMap<_, Option<usize>> = BTreeMap::new();
    let mut activated = BTreeSet::new();
    let mut visits: Vec<Visit> = Vec::new();
    let mut pending = vec![(drawing, scope, false, None::<usize>, None::<&str>)];
    let mut needs: Vec<(usize, Need)> = Vec::new();
    while !pending.is_empty() || !needs.is_empty() {
        while let Some((node, parent, instance, caller, text_path)) = pending.pop() {
            let key = (
                std::ptr::from_ref(node),
                parent.invisible,
                instance,
                text_path,
            );
            if let Some(&prior) = reached.get(&key) {
                if let (Some(caller), Some(prior)) = (caller, prior) {
                    let visit: &mut Visit = &mut visits[prior];
                    visit.callers.push(caller);
                    // A resource discovered later can add another caller after
                    // the shared subtree has already proved what it needs.
                    needs.extend(visit.passing.iter().map(|&n| (caller, n)));
                }
                continue;
            }
            let (mut declarations, font_size) = crate::svg_files::svg_declarations(node, env);
            if instance {
                declarations.retain(|d| d["provenance"] != "inherited");
            }
            let sight = parent.seen_as(node, &declarations, env);
            let tag = node["tag"].as_str().unwrap_or_default();
            if sight.unseen
                || matches!(
                    tag,
                    "defs" | "title" | "desc" | "metadata" | "style" | "script"
                )
            {
                reached.insert(key, None);
                continue;
            }
            let at = visits.len();
            reached.insert(key, Some(at));
            let mut links = crate::svg_files::notice_links(node, &declarations, font_size, env);
            // An explicit none must stop this position even though it has no URL.
            let mut marker = |name: &str| match links.remove(name).as_deref().map(str::trim) {
                None | Some("inherit" | "unset") => Paint::Inherit,
                Some(value) => fragment(value).map_or(Paint::Other, Paint::Local),
            };
            visits.push(Visit {
                callers: caller.into_iter().collect(),
                owner: if instance { dom_id(node) } else { None },
                fill: paint(node, &declarations, "fill", "fillPaint"),
                stroke: paint(node, &declarations, "stroke", "strokePaint"),
                start: marker("marker-start"),
                mid: marker("marker-mid"),
                end: marker("marker-end"),
                resources: links.values().filter_map(|text| fragment(text)).collect(),
                seen: [false; 6],
                passing: Vec::new(),
            });
            if tag == "use" {
                if let Some(id) = href(node)
                    && let Some(target) = index.first.get(&id)
                    && (!definition(target.element) || target.element["tag"] == "symbol")
                {
                    pending.push((target.element, sight, true, Some(at), None));
                }
                continue;
            }
            if !sight.invisible {
                if is_shape(tag) || (node["kind"] == "text" && !blank_text(node)) {
                    if let Some(id) = text_path {
                        visible.insert(id.to_owned());
                    }
                    needs.push((at, Need::Content));
                    if tag != "line" {
                        needs.push((at, Need::Fill));
                    }
                    needs.push((at, Need::Stroke));
                    if matches!(tag, "path" | "polygon" | "polyline" | "line") {
                        needs.push((at, Need::MarkerStart));
                        needs.push((at, Need::MarkerEnd));
                        if !matches!(visits[at].mid, Paint::Other)
                            && super::marker_vertices::middle(node, &declarations, font_size, env)
                                != Some(false)
                        {
                            needs.push((at, Need::MarkerMid));
                        }
                    }
                } else if matches!(tag, "image" | "feImage")
                    || (tag == "foreignObject" && paints_a_box(node))
                {
                    needs.push((at, Need::Content));
                }
            }
            if matches!(
                tag,
                "linearGradient" | "radialGradient" | "pattern" | "feImage" | "image"
            ) {
                visits[at].resources.extend(href(node));
                if definition(node) {
                    needs.push((at, Need::Content));
                }
            }
            pending.extend(
                crate::drawn_children(node)
                    .filter(|child| !definition(child))
                    .map(|child| {
                        // Only a direct textPath child of text starts a path run.
                        // Its visible glyphs use geometry, never the shape's paint.
                        let path = if tag == "text" && child["tag"] == "textPath" {
                            href(child)
                                .and_then(|id| index.first.get_key_value(&id))
                                .filter(|(_, target)| {
                                    is_shape(target.element["tag"].as_str().unwrap_or_default())
                                })
                                .map(|(id, _)| id.as_str())
                        } else if child["kind"] == "text"
                            || matches!(child["tag"].as_str(), Some("tspan" | "a"))
                        {
                            text_path
                        } else {
                            None
                        };
                        (child, sight, instance, Some(at), path)
                    }),
            );
        }
        while let Some((at, need)) = needs.pop() {
            let visit = &mut visits[at];
            if std::mem::replace(&mut visit.seen[need as usize], true) {
                continue;
            }
            if matches!(need, Need::Content) {
                visible.extend(visit.owner.iter().cloned());
            }
            let mut consume = |id: &String| {
                visible.insert(id.clone());
                if activated.insert(id.clone())
                    && let Some(target) = index.first.get(id)
                {
                    pending.push((
                        target.element,
                        SvgScope {
                            invisible: false,
                            ..scope
                        },
                        false,
                        None,
                        None,
                    ));
                }
            };
            let request = match need {
                Need::Content => {
                    for id in &visit.resources {
                        consume(id);
                    }
                    None
                }
                Need::Fill => Some(&visit.fill),
                Need::Stroke => Some(&visit.stroke),
                Need::MarkerStart => Some(&visit.start),
                Need::MarkerMid => Some(&visit.mid),
                Need::MarkerEnd => Some(&visit.end),
            };
            match request {
                None | Some(Paint::Inherit) => {}
                Some(Paint::Local(id)) => {
                    consume(id);
                    continue;
                }
                Some(Paint::Other) => continue,
            }
            visit.passing.push(need);
            needs.extend(visit.callers.iter().map(|&caller| (caller, need)));
        }
    }
    visible
}
