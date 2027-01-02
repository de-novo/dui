//! The layout engine: from a source model to a tree of placed boxes.
//!
//! `layout_pass` runs one layout. It builds the solver tree (`tree_build`, with `inline` for text
//! and `box_style` for the solver styles), solves it (`solver`), and repeats while resolved
//! percentages (`percentages`), container units (`container_units`), floats (`float_lines`) or used
//! sizes (`reflow`) change the result. `box_tree` then places the boxes and `facts` reports what is
//! proven. An atomic inline box is a layout of its own, so `atomic_inline` calls `layout_pass`.

mod after_layout;
mod anchor;
mod atomic_baseline;
mod atomic_inline;
mod balance;
mod baseline_group;
mod bidi;
mod box_rules;
mod box_style;
mod box_tree;
mod clone_edges;
mod column_constraints;
mod constraint_layout;
mod container_units;
mod containment;
mod content_box;
mod content_rows;
mod controls;
mod decoration_area;
mod document_scope;
mod element_style;
mod facts;
mod fitted_rows;
mod fitting_alternative;
mod fixed;
mod flex_shares;
mod flexible_rows;
mod float_beside_line;
mod float_image_shape;
mod float_lines;
mod float_shape;
mod font_leading;
mod font_metric_evidence;
mod font_size;
mod generated_content;
mod glyph_space;
mod gradient_alpha;
mod grid_tracks;
mod html_boxes;
mod hugging_text;
mod hyphenation;
mod image_crop;
mod image_resolution;
mod initial_letter;
mod ink_width;
mod inline;
mod inline_align;
mod intrinsic_limits;
mod lane_grid;
mod later_copies;
mod layout_pass;
mod leaf_baselines;
mod leaf_context;
mod line_clamp;
mod line_height_mode;
mod line_height_multiple;
mod line_strut;
mod list_marker;
mod list_marker_box;
mod list_marker_shape;
mod margin_trim;
mod marker_image;
mod marker_text;
mod math;
mod max_items_per_line;
mod model_text;
mod multicol;
mod native_bullet;
mod native_sizes;
mod natural_ratio;
mod optical_insets;
mod optical_size;
mod orthogonal;
mod out_of_flow;
mod output;
mod percentage_tracks;
mod percentage_widths;
mod percentages;
mod phrases;
mod placed_children;
mod placement;
mod pretty;
mod quarter_turns;
mod ratio_items;
mod ratio_leaf;
mod reasons;
mod reflow;
mod relative_offset;
mod replaced;
mod root_sizing;
mod ruby;
mod safe_area;
mod scroll;
mod scrollbar_layout;
mod scrollbar_placement;
mod shaping;
mod shared_style;
mod shrink_order;
mod size_steps;
mod slot_placement;
mod small_caps;
mod solver;
mod split_inline;
mod static_position;
mod style_values;
mod svg_geometry;
mod tab_stops;
mod table;
#[cfg(test)]
mod tests;
mod text_box_edge;
mod text_fit;
mod text_rules;
mod text_scale;
mod text_selection;
mod text_style;
mod text_width_rounding;
mod tightening;
mod transforms;
mod tree_build;
mod tree_shift;
mod truncation;
mod units;
mod vertical_reach;
mod words;
mod writing_mode;
mod zoom;

use crate::{
    measure::TextMeasurer,
    turns::{finish, turn},
};
pub use controls::CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN;
pub use controls::{DateTimeIcon, date_time_icon, list_line_height};
use dui_core::source_model as sm;
pub use element_style::default_display;
pub use html_boxes::{broken_image_id, control_text_id, fieldset_content_id};
pub use line_height_mode::field_line;
pub use orthogonal::GlyphTurn;
pub use output::{
    BlockEllipsisAnchor, BoxNode, BoxTree, EdgeSizes, InlineBoxFragment, InsetExpressions,
    LayoutError, LayoutFacts, LayoutInput, LayoutMeasurer, ListMarkerSymbol, NodeLayoutFacts,
    ResolvedInsets, Size2, TextLineFragment, TurningFacts,
};
use root_sizing::PageState;
pub(crate) use ruby::Role as RubyRole;
pub use scroll::{
    EdgeFade, IndicatorRect, ScrollIndicator, ScrollIndicators, ScrollPosition, scrolled,
};
use std::collections::BTreeSet;
pub use table::{BorderSide, BoxArea, CollapsedBorder};
pub use text_rules::mask_text;
pub use text_selection::{SelectionBox, SelectionEnd, TextSelectionBoxes, text_selection_boxes};
pub(crate) use text_style::first_font_layout_metrics;
pub use text_style::resolved_text_style;
pub use units::{LengthUnits, LengthUnitsById};

pub fn layout_model(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<BoxTree, LayoutError> {
    layout_model_with_facts(model, input, measurer).map(|(tree, _)| tree)
}

/// [`layout_model`] plus the per-node [`LayoutFacts`] of the same layout.
pub fn layout_model_with_facts(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    layout_with(model, input, measurer, &BTreeSet::new())
}

/// [`layout_model_with_facts`] with the page scrolled to `page`, or to its end when that is
/// nearer: `scroll_shift` then also holds how far each box moved. It compares a layout with a
/// record of a scrolled browser page; the viewers move their pages themselves.
pub fn layout_model_at_page_scroll(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    page: ScrollPosition,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    finish(layout_in_turns(
        model,
        input,
        measurer,
        &BTreeSet::new(),
        PageState {
            scroll: page,
            ..PageState::default()
        },
    ))
}

/// [`layout_model`] plus the relative units of every element of the component, which a painter
/// turns the lengths of radii, outlines, shadows and strokes into pixels with. In turns: see
/// [`crate::turns`].
pub async fn layout_model_with_units(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxTree, LengthUnitsById), LayoutError> {
    let (tree, units, _) = layout_model_for_paint(model, input, measurer).await?;
    Ok((tree, units))
}

/// The same layout with its sparse record of successful inset calculations.
/// The report can distinguish these from expressions awaiting a containing block.
pub async fn layout_model_for_paint(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxTree, LengthUnitsById, ResolvedInsets), LayoutError> {
    let (tree, facts) = layout_in_turns(
        model,
        input,
        measurer,
        &BTreeSet::new(),
        PageState::default(),
    )
    .await?;
    turn().await;
    let units = units::length_units(model, input, &facts, measurer);
    let insets = facts
        .into_iter()
        .filter_map(|(id, fact)| Some((id, fact.resolved_insets?)))
        .collect();
    Ok((tree, units, insets))
}

/// Lay out auto-width grids with proven horizontal inline-size containment.
/// The caller supplies only active containment with independent query evidence.
/// Unsupported or non-converging boundaries retain ordinary layout and no proof.
pub fn layout_model_with_inline_containment(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    contained_layout(model, input, measurer, ids, PageState::default())
}

/// [`layout_model_with_inline_containment`], taking every vertical scrollbar that waits for the
/// contents of its box as absent, as a browser does before it knows them. The result is a guess:
/// what it proves counts only when a layout without this assumption proves the same.
pub fn layout_model_without_open_bars(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    let page = PageState {
        no_open_bars: true,
        ..PageState::default()
    };
    contained_layout(model, input, measurer, ids, page)
}

fn contained_layout(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    page: PageState,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    match finish(layout_in_turns(model, input, measurer, ids, page)) {
        Err(_) if !ids.is_empty() => finish(layout_in_turns(
            model,
            input,
            measurer,
            &BTreeSet::new(),
            page,
        )),
        result => result,
    }
}

fn layout_with(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    finish(layout_in_turns(
        model,
        input,
        measurer,
        ids,
        PageState::default(),
    ))
}

async fn layout_in_turns(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    page: PageState,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    if later_copies::present(model) {
        return later_copies::layout(model, &mut |model| {
            finish(native_sizes::layout(model, input, measurer, ids, page))
                .map(|layout| layout.with_transforms(model))
        });
    }
    let layout = native_sizes::layout(model, input, measurer, ids, page).await?;
    turn().await;
    Ok(layout.with_transforms(model))
}
