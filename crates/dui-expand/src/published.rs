//! Reduces the model to the one expanded screen and records what the expansion proved.

use crate::cascade::web_document_input;
use crate::document_defaults::RootFontSize;
use crate::expander::state::Expander;
use crate::options::{InputValues, Viewport};
use crate::static_media::refine_static_font_screen_evidence;
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn expanded_edge_target(values: &[Option<Value>]) -> sm::Expr {
    if let Some(first) = values.first()
        && first.is_some()
        && values.iter().all(|value| value == first)
        && let Some(value) = first
    {
        return sm::Expr::Literal {
            value: value.clone(),
        };
    }
    sm::Expr::Opaque {
        text: "unproven edge target".into(),
        reads: vec![],
    }
}

/// Gives motion and edges the ids of the expanded tree.
fn follow_expanded_ids(output: &mut sm::SourceModel, id_map: &BTreeMap<String, String>) {
    let targets = output.motion.iter_mut().map(|motion| &mut motion.target);
    let sources = output.edges.iter_mut().map(|edge| &mut edge.from);
    for id in targets.chain(sources) {
        if let Some(mapped) = id_map.get(id) {
            id.clone_from(mapped);
        }
    }
}

/// Keeps the screens of the component and what belongs to them.
pub(crate) fn keep_component_screens(
    output: &mut sm::SourceModel,
    component: &str,
    viewport: Option<Viewport>,
    id_map: &BTreeMap<String, String>,
    edge_target_values: &BTreeMap<String, Vec<Option<Value>>>,
) {
    for edge in &mut output.edges {
        if let Some(values) = edge_target_values.get(&edge.id)
            && let sm::EdgeTarget::Opaque { expr } = &mut edge.to
        {
            *expr = expanded_edge_target(values);
        }
    }
    follow_expanded_ids(output, id_map);
    output
        .screens
        .retain(|screen| screen.component == component);
    for screen in &mut output.screens {
        screen.layout_chain.clear();
    }
    let screens: BTreeSet<String> = output
        .screens
        .iter()
        .map(|screen| screen.id.clone())
        .collect();
    if let Some(document_style) = &mut output.document_style {
        refine_static_font_screen_evidence(document_style, viewport);
        keep_screen_styles(document_style, component, &output.screens);
        if document_style.is_empty() {
            output.document_style = None;
        }
    }
    let expanded: BTreeSet<&String> = id_map.values().collect();
    output
        .motion
        .retain(|motion| expanded.contains(&motion.target));
    output.edges.retain(|edge| {
        expanded.contains(&edge.from)
            && match &edge.to {
                sm::EdgeTarget::Screen { screen } => screens.contains(screen),
                sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => true,
            }
    });
}

fn keep_screen_styles(
    document_style: &mut sm::DocumentStyle,
    component: &str,
    screens: &[sm::Screen],
) {
    document_style
        .display_classes
        .retain(|owner, _| owner == "*" || owner == component);
    document_style
        .style_evidence
        .retain(|evidence| screens.iter().any(|screen| screen.id == evidence.screen));
    // Schema-v1 models written before screen-scoped style evidence existed already
    // carry document-level external stylesheet facts. Those sheets are not part of the
    // author cascade, so expose them through the same additive incomplete-evidence
    // marker rather than silently dropping the evidence during expansion.
    let external_stylesheets = document_style.external_stylesheets.clone();
    for screen in screens {
        for href in &external_stylesheets {
            document_style.record_style_evidence(
                &screen.id,
                Some(sm::StyleEvidenceKind::StylesheetLink),
                Some(sm::UnreadableStylesheet {
                    href: href.clone(),
                    reason: "external stylesheet rules are unavailable without fetching".into(),
                }),
            );
        }
    }
}

/// Records the colour scheme and the root font size of the document, with where they come from.
pub(crate) fn record_document_defaults(
    output: &mut sm::SourceModel,
    notes: &mut Vec<String>,
    color_scheme: Option<sm::ColorScheme>,
    root_font_size: Option<RootFontSize>,
) {
    if let Some(color_scheme) = color_scheme {
        let document_style = output.document_style.get_or_insert_with(Default::default);
        document_style.color_scheme = Some(color_scheme);
        notes.push(format!(
            "document color scheme proven from documentStyle.root: {}",
            match color_scheme {
                sm::ColorScheme::Light => "light",
                sm::ColorScheme::Dark => "dark",
            }
        ));
    }
    let Some(root_font_size) = root_font_size else {
        // A model may already have been expanded at a different viewport.
        // Its recorded result is not an input to the current cascade.
        if let Some(document) = &mut output.document_style {
            document.root_font_size = None;
            if document.is_empty() {
                output.document_style = None;
            }
        }
        notes.push(
            "document root font size is unproven; renderers use their visible 16px fallback"
                .to_owned(),
        );
        return;
    };
    let document_style = output.document_style.get_or_insert_with(Default::default);
    document_style.root_font_size = Some(sm::Length {
        value: root_font_size.px(),
        unit: sm::LengthUnit::Px,
    });
    notes.push(match root_font_size {
        RootFontSize::Explicit(px) => format!("root font size uses the explicit {px}px override"),
        RootFontSize::Document(px) => {
            format!("root font size proven from documentStyle.root: {px}px")
        }
        RootFontSize::Executed(px) => {
            format!("root font size proven from the executed html element: {px}px")
        }
    });
}

/// Lists the user agent sheets as source files, because declarations point into them.
pub(crate) fn add_user_agent_files(output: &mut sm::SourceModel, model: &sm::SourceModel) {
    let missing =
        |files: &[sm::SourceFile], path: &str| !files.iter().any(|file| file.path == path);
    let html = dui_css::ua::html_user_agent_source_file();
    if !web_document_input(model) || !missing(&output.files, &html.path) {
        return;
    }
    output.files.push(html);
    for file in [
        dui_css::ua::svg_user_agent_source_file(),
        dui_css::ua::mathml_user_agent_source_file(),
        dui_css::ua::chromium_ua_baseline_source_file(),
    ] {
        if missing(&output.files, &file.path) {
            output.files.push(file);
        }
    }
    output
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
}

/// Records the environment the screen was expanded in, and the values that were mocked.
pub(crate) fn record_inputs(
    output: &mut sm::SourceModel,
    expander: &mut Expander<'_>,
    values: &InputValues,
) {
    output.viewport_values = expander.viewport_values.clone();
    let environment = sm::ExpansionEnvironment {
        language: values.environment.language.clone(),
        language_source: values.environment.language_source,
        font_minimums: values.environment.font_minimums,
        scrollbar: values.environment.scrollbar,
        safe_area: values.environment.safe_area,
    };
    expander.report.environment = environment.clone();
    output.environment = Some(environment);
    let mocked = |provenance: Option<&String>| {
        provenance
            .filter(|provenance| provenance.starts_with("mock:"))
            .cloned()
    };
    for (slot, value) in &values.slots {
        if let Some(provenance) = mocked(values.slot_provenance.get(slot)) {
            output.mock_values.push(sm::MockValue {
                slot: Some(slot.clone()),
                expression: None,
                value: value.clone(),
                provenance,
            });
        }
    }
    for (expression, value) in &values.expressions {
        if let Some(provenance) = mocked(values.expression_provenance.get(expression)) {
            output.mock_values.push(sm::MockValue {
                slot: None,
                expression: Some(expression.clone()),
                value: value.clone(),
                provenance,
            });
        }
    }
    output.mock_values.sort_by(|left, right| {
        left.slot
            .cmp(&right.slot)
            .then(left.expression.cmp(&right.expression))
    });
}
