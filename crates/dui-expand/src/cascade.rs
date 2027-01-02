//! Pure per-instance evaluation of additive built-CSS cascade evidence.

mod alignment;
mod animation_override;
mod animation_values;
mod apply;
mod axis_gap;
mod background;
mod border_image;
mod build_tree;
mod cache;
mod calc;
mod candidates;
mod chromium_select;
mod clip;
mod collect;
mod color;
mod composed;
mod container;
mod contribution;
mod corner_radius;
mod counter_words;
mod counters;
mod css_wide;
mod current_color;
mod custom_properties;
mod decide;
mod decide_simple;
mod declaration_projection;
mod declaration_shapes;
mod directionality;
mod document_facts;
mod document_font;
mod element_context;
mod element_ctx;
mod element_facts;
mod element_tree;
mod evidence;
mod fill;
mod fill_geometry;
mod fingerprint;
mod font_shaping;
mod font_size;
mod font_weight;
mod generated;
mod generated_tags;
mod grid_areas;
mod grid_placement;
mod html_hints;
mod identity;
mod inherit;
mod inherited_keyword;
pub(crate) mod inline;
mod inline_competition;
mod inline_evidence;
mod length_text;
mod line_clamp;
mod line_widths;
mod logical_competition;
mod logical_competitors;
mod longhand;
mod marker;
mod mask;
mod mathml_hints;
mod media;
mod merged;
mod namespace;
mod page_gutter;
mod page_initial;
mod precedence;
mod prefixed_axes;
mod presentation;
mod property_names;
mod rendered_state;
pub(crate) mod report;
mod rule_lookup;
mod rule_state;
mod scroll_marker_groups;
mod selection_box;
mod selectors;
mod settled_animation;
mod shadow;
mod source_index;
mod style_evidence;
mod subject_index;
mod substituted_value;
mod substitution;
mod system_color;
mod target_current;
mod text_align;
mod text_decoration;
mod touched;
mod transform;
mod unknown_sheets;
mod unmodeled;
mod user_agent;
mod value_text;
mod vector_inheritance;
mod vector_paint;
mod white_space;
mod writing_mode;
mod writing_pass;
mod writing_proof;

pub(crate) use animation_override::shorthand_or_logical_overlap;
pub use container::condition::UNPROVEN_CONTAINER_WIDTH;
pub(crate) use css_wide::css_initial_value;
pub(crate) use document_font::DocumentFont;
pub(crate) use evidence::Tri;
pub(crate) use font_shaping::resolve::font_shaping_model_properties_for_css_property;
pub(crate) use generated::detach_boxes as detach_generated_boxes;
pub(crate) use generated::plain_element;
pub(crate) use inherit::properties::is_inherited_property;
pub(crate) use line_widths::{border_width_keyword_value, outline_width_keyword_value};
pub(crate) use logical_competitors::logical_competitors;
pub(crate) use media::media_state;
pub(crate) use page_gutter::PageGutter;
pub(crate) use precedence::cascade_layer_order_position;
pub use presentation::is_misspelled_svg_presentation_attribute;
pub(crate) use property_names::{
    model_properties_for_css_property, model_property_for_css_property, style_css_property,
};
pub use report::{BuiltCssCascadeReport, BuiltCssUndecidedContainerRule};
pub(crate) use style_evidence::web_document_input;
pub(crate) use unmodeled::is_handled_css_property;
pub(crate) use writing_pass::horizontal_ltr_target;

use crate::options::Viewport;
use axis_gap::canonicalize_axis_gap_declarations;
use chromium_select::apply_chromium_select_control_values;
use dui_core::source_model as sm;
use merged::{MergedTableCascadeOptions, decide_with_merged_table};
use std::collections::BTreeMap;
use style_evidence::{
    mark_style_evidence_missing, mark_time_dependent, screen_style_evidence_missing,
};
use unknown_sheets::applicable_unknown_sheets;

/// The initial size and any already proven root basis for this expansion.
/// Only the former can resolve the document element's own font-size.
#[derive(Clone, Copy)]
pub(crate) struct FontDefaults {
    pub(crate) initial: f64,
    pub(crate) root: Option<f64>,
    pub(crate) minimums: Option<sm::FontSizeMinimums>,
}

impl FontDefaults {
    fn rem_basis(self) -> f64 {
        self.root.unwrap_or(self.initial)
    }
}

pub(crate) struct CascadeOptions<'a> {
    pub(crate) component: &'a str,
    pub(crate) viewport: Option<Viewport>,
    pub(crate) fonts: FontDefaults,
    pub(crate) color_scheme: Option<sm::ColorScheme>,
    pub(crate) dom_facts: &'a BTreeMap<String, crate::dom_facts::DomFacts>,
    pub(crate) settled_execution: bool,
    pub(crate) before_observer_delivery: bool,
    pub(crate) scrollbar: Option<sm::ScrollbarEnvironment>,
    pub(crate) proven_container_inline_sizes: &'a BTreeMap<String, f64>,
}

/// What deciding a page tells the rest of its expansion.
pub(crate) struct DecidedPage {
    pub(crate) report: BuiltCssCascadeReport,
    pub(crate) font: Option<DocumentFont>,
    /// The gutter that viewport lengths leave out.
    pub(crate) viewport_gutter: PageGutter,
}

pub(crate) fn decide_built_css_cascade(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    options: CascadeOptions<'_>,
) -> DecidedPage {
    let CascadeOptions {
        component,
        viewport,
        fonts,
        color_scheme,
        dom_facts,
        settled_execution,
        before_observer_delivery,
        scrollbar,
        proven_container_inline_sizes,
    } = options;
    let web_input = web_document_input(source_model);
    if source_model.built_css_cascade.is_none() && !web_input {
        inline::settle_without_sheets(root);
        return DecidedPage {
            report: BuiltCssCascadeReport::default(),
            font: None,
            viewport_gutter: page_gutter::of_decided(root, viewport, color_scheme, scrollbar),
        };
    }
    let mut merged_table =
        source_model
            .built_css_cascade
            .clone()
            .unwrap_or_else(|| sm::BuiltCssCascade {
                version: 1,
                support_baseline: None,
                layers: Vec::new(),
                rules: Vec::new(),
                registered_properties: Vec::new(),
                keyframes: Vec::new(),
                candidate_sets: Vec::new(),
                match_limits: Vec::new(),
                unknown_sheets: Vec::new(),
            });
    if web_input {
        merged_table.rules.extend(
            dui_css::ua::html_user_agent_cascade()
                .model
                .rules
                .iter()
                .cloned(),
        );
    }
    canonicalize_axis_gap_declarations(root);
    let missing_evidence =
        web_input && screen_style_evidence_missing(root, source_model, component);
    let unknown_sheet_count = (!missing_evidence)
        .then(|| applicable_unknown_sheets(&merged_table, viewport, color_scheme).len());
    let mut page = decide_with_merged_table(
        root,
        source_model,
        merged_table,
        MergedTableCascadeOptions {
            complete_web_input: web_input && !missing_evidence,
            viewport,
            fonts,
            color_scheme,
            dom_facts,
            settled_execution: settled_execution && !before_observer_delivery,
            scrollbar,
            proven_container_inline_sizes,
        },
    );
    let report = &mut page.report;
    report.unknown_sheet_count = unknown_sheet_count;
    if web_input {
        apply_chromium_select_control_values(root);
    }
    if missing_evidence {
        report.style_evidence_missing = mark_style_evidence_missing(root);
    }
    if settled_execution {
        report.time_dependent = mark_time_dependent(root);
    }
    page
}

#[cfg(test)]
mod tests;
