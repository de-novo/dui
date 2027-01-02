//! Shared platform-neutral layout for expanded source models.
//!
//! The library is pure: callers pass model values, viewport values and a text measurer.
//! It performs no file, network, process, clock, environment, or random input access.

pub mod containing_block;
pub mod controls;
mod corner_radii;
mod depth;
mod depth_alignment;
pub mod drawing_text;
mod edge_cutout;
mod effects;
mod engine;
pub mod font_matching;
mod gap_cells;
mod gaps;
pub mod invisible_marks;
mod length_sum;
pub mod letter_case;
pub mod math_font;
mod math_italic;
pub mod math_sign;
mod measure;
mod motion;
pub mod shaped_text;
pub use motion::svg_offset_transform;
mod particle_view;
mod pixel_snapping;
mod popover_arrow;
mod repeated_copies;
mod style;
mod subtree_fit;
mod svg_instance;
mod svg_style;
mod symbols;
pub use symbols::outline_scale;
pub mod transform;
pub mod turns;
mod wheel;

pub use edge_cutout::{CutoutEdge, EdgeCutout};
pub use engine::{
    BlockEllipsisAnchor, BorderSide, BoxArea, BoxNode, BoxTree,
    CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN, CollapsedBorder, DateTimeIcon, EdgeFade, EdgeSizes,
    GlyphTurn, IndicatorRect, InlineBoxFragment, InsetExpressions, LayoutError, LayoutFacts,
    LayoutInput, LayoutMeasurer, LengthUnits, LengthUnitsById, ListMarkerSymbol, NodeLayoutFacts,
    ResolvedInsets, ScrollIndicator, ScrollIndicators, ScrollPosition, SelectionBox, SelectionEnd,
    Size2, TextLineFragment, TextSelectionBoxes, TurningFacts, broken_image_id, control_text_id,
    date_time_icon, default_display, field_line, fieldset_content_id, layout_model,
    layout_model_at_page_scroll, layout_model_for_paint, layout_model_with_facts,
    layout_model_with_inline_containment, layout_model_with_units, layout_model_without_open_bars,
    list_line_height, mask_text, resolved_text_style, scrolled, text_selection_boxes,
};
pub use gap_cells::GapCell;
pub use gaps::{GapAxis, GapSegment};
pub use measure::{
    DeterministicTextMeasurer, FontMetrics, FontSynthesis, GlyphShape, MetricsRounding, TextFont,
    TextMeasure, TextMeasurer, TextStyle, UprightForm, WholeUnit, inline_leading_metrics,
    is_word_separator, measure_with_advances, measure_with_advances_and_normal_metrics,
    word_spacing_advance,
};
pub use pixel_snapping::PixelSnapping;
pub use popover_arrow::{ARROW_BASE, ARROW_HEIGHT, ArrowEdge, PopoverArrow};
pub use repeated_copies::CopyTint;
pub use style::{
    inherited, paint_length_px, property_affects_geometry, px_expression, unresolved_entry_property,
};
pub use svg_instance::{SvgGroup, SvgInstanceIssue, SvgInstances};
pub use svg_style::{
    SvgObjectBox, SvgStyle, SvgTransformInput, activated_by, filters_in_linear_light,
    is_svg_content_tag, only_affects_vectors, svg_attribute_name, svg_object_box, svg_style,
    svg_transform,
};
pub use transform::BoxTransform;
