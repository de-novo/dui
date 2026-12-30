//! Turns one parsed document into its routes, screens and dialogs.

use super::{
    dom::{Dom, element_text_attr, find_first},
    elements::{Build, slug},
    media_assets::MediaAsset,
    paths::route_for_file,
    scripts,
};
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

fn document_element_facts(dom: &Dom, index: usize, closed: bool) -> m::DocumentElementFacts {
    let node = &dom.nodes[index];
    let mut attributes = BTreeMap::new();
    for (name, value) in &node.attrs {
        let value = match value {
            Value::String(text) => Some(text.clone()),
            Value::Bool(true) => Some(String::new()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        };
        if let Some(value) = value {
            attributes.insert(name.clone(), value);
        }
    }
    let classes = attributes
        .get("class")
        .map(|class| {
            class
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    m::DocumentElementFacts {
        tag: node.tag.clone().unwrap_or_default(),
        closed,
        classes,
        attributes,
        location: node.location.clone(),
    }
}

pub(super) fn document_style(
    build: &Build<'_>,
    html: Option<usize>,
    body: Option<usize>,
) -> Option<m::DocumentStyle> {
    let one = |index| {
        let (style, _) = build.style(index);
        (!style.is_empty()).then_some(m::DocumentElementStyle { style })
    };
    let mount_ancestors = match (html, body) {
        (Some(html), Some(body)) => vec![
            document_element_facts(build.dom, html, true),
            document_element_facts(build.dom, body, true),
        ],
        _ => vec![],
    };
    let root = html.and_then(one);
    let body = body.and_then(one);
    if root.is_none() && body.is_none() && mount_ancestors.is_empty() {
        None
    } else {
        Some(m::DocumentStyle {
            display_classes: Default::default(),
            root,
            body,
            root_font_size: None,
            color_scheme: None,
            external_stylesheets: vec![],
            remote_resources: vec![],
            page_styles: None,
            style_evidence: vec![],
            font_faces: vec![],
            font_palette_values: vec![],
            stylesheet_containers: vec![],
            mount_ancestors,
        })
    }
}

/// The dialogs that are not on the page until something opens them. A dialog with `open` is
/// shown in its place in the page (HTML, "the dialog element").
fn collect_dialogs(dom: &Dom) -> Vec<usize> {
    dom.nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.tag.as_deref() == Some("dialog"))
        .filter(|(_, node)| !node.attrs.contains_key("open"))
        .map(|(index, _)| index)
        .collect()
}

/// The closed dialogs with their ids and the names of their screens. Ids that give the same
/// name, or none because they have no ASCII letter or digit, are told apart by their place.
fn named_dialogs(dom: &Dom) -> Vec<(usize, String, String)> {
    let mut names = BTreeSet::new();
    collect_dialogs(dom)
        .into_iter()
        .map(|index| {
            let place = dom.nodes[index].offset_key();
            let id =
                element_text_attr(dom, index, "id").unwrap_or_else(|| format!("dialog-{place}"));
            let mut name = slug(&id);
            if name.is_empty() {
                name = "dialog".into();
            }
            while !names.insert(name.clone()) {
                name = format!("{name}-{place}");
            }
            (index, id, name)
        })
        .collect()
}

fn dialog_trigger_edges(
    dom: &Dom,
    dialogs: &[(usize, String, String)],
    route: &str,
) -> Vec<m::Edge> {
    let mut out = Vec::new();
    for node in &dom.nodes {
        if node.tag.is_none() {
            continue;
        }
        for attr in ["aria-controls", "commandfor", "popovertarget"] {
            let Some(ids) = node.attrs.get(attr).and_then(Value::as_str) else {
                continue;
            };
            for id in ids.split_ascii_whitespace() {
                if let Some((_, _, slugged)) =
                    dialogs.iter().find(|(_, dialog_id, _)| dialog_id == id)
                {
                    out.push(m::Edge {
                        id: format!("present-{}-{}", dom.path, node.offset_key()),
                        from: format!("{}#e{}", dom.path, node.offset_key()),
                        kind: m::EdgeKind::Present,
                        to: m::EdgeTarget::Screen {
                            screen: format!("route:{route}#overlay:{slugged}"),
                        },
                        address: None,
                        origin: m::Origin::Syntax,
                        location: node.location.clone(),
                    });
                }
            }
        }
    }
    out
}

fn document_title(dom: &Dom) -> Option<String> {
    let title = dom
        .nodes
        .iter()
        .find(|node| node.tag.as_deref() == Some("title"))?;
    dom.nodes[*title.children.first()?].text.clone()
}

/// The component and the overlay screen of one dialog.
fn dialog_overlay(
    build: &mut Build<'_>,
    route: &str,
    (index, id, slugged): &(usize, String, String),
) -> Option<(m::Component, m::Screen)> {
    let root = build.convert(*index)?;
    let dom = build.dom;
    let location = &dom.nodes[*index].location;
    let component_id = format!("{}#dialog-{}", dom.path, slugged);
    let title = element_text_attr(dom, *index, "aria-label").unwrap_or_else(|| id.clone());
    let overlay_route = format!("{route}#overlay:{slugged}");
    let component = m::Component {
        id: component_id.clone(),
        name: title.clone(),
        location: location.clone(),
        slots: vec![],
        root,
    };
    let screen = m::Screen {
        route_template: None,
        id: format!("route:{overlay_route}"),
        name: title,
        route: Some(overlay_route),
        component: component_id,
        layout_chain: Vec::new(),
        ends_at: None,
        shown_state: None,
        departures: Vec::new(),
        origin: m::Origin::Syntax,
        location: location.clone(),
    };
    Some((component, screen))
}

pub(super) fn extract_document(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    cascade: Option<&m::BuiltCssCascade>,
    candidate_set_id: &str,
    assets: &mut BTreeMap<String, MediaAsset>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> (
    Vec<m::Screen>,
    Vec<m::Component>,
    Vec<m::Edge>,
    Option<m::DocumentStyle>,
    bool,
) {
    let body = find_first(dom, "body");
    let html = find_first(dom, "html");
    let route = route_for_file(&dom.site_path);
    let dialogs = named_dialogs(dom);
    let script_facts =
        scripts::analyze_first_visit_scripts(site_root, site_prefix, dom, diagnostics);
    let script_has_unproven_effects = script_facts.has_unproven_effects;
    let mut build = Build {
        site_root,
        site_prefix,
        dom,
        cascade,
        candidate_set_id,
        assets,
        diagnostics,
        edges: vec![],
        skip_dialogs: dialogs.iter().map(|(index, _, _)| *index).collect(),
        overlay_mode: false,
        script_facts,
    };
    let document = document_style(&build, html, body);
    let root_index = html.or(body).unwrap_or(0);
    let root = build.convert(root_index).unwrap_or_else(|| {
        m::Node::Placeholder(m::Placeholder {
            id: format!("{}#missing-body", dom.path),
            reason: "HTML document body unavailable".into(),
            subject: None,
            location: dom.nodes[root_index].location.clone(),
        })
    });
    let component_id = format!("{}#document", dom.path);
    let component = m::Component {
        id: component_id.clone(),
        name: document_title(dom).unwrap_or_else(|| route.clone()),
        location: dom.nodes[root_index].location.clone(),
        slots: vec![],
        root,
    };
    let mut screens = vec![m::Screen {
        route_template: None,
        id: format!("route:{route}"),
        name: component.name.clone(),
        route: Some(route.clone()),
        component: component_id.clone(),
        layout_chain: Vec::new(),
        ends_at: None,
        shown_state: None,
        departures: Vec::new(),
        origin: m::Origin::Syntax,
        location: dom.nodes[root_index].location.clone(),
    }];
    let mut components = vec![component];
    build.overlay_mode = true;
    for dialog in &dialogs {
        // A dialog inside this one stays closed until it is opened itself.
        build.skip_dialogs.remove(&dialog.0);
        if let Some((component, screen)) = dialog_overlay(&mut build, &route, dialog) {
            components.push(component);
            screens.push(screen);
        }
        build.skip_dialogs.insert(dialog.0);
    }
    let mut edges = build.edges;
    edges.extend(dialog_trigger_edges(dom, &dialogs, &route));
    (
        screens,
        components,
        edges,
        document,
        script_has_unproven_effects,
    )
}
