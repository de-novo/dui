#![cfg_attr(test, recursion_limit = "256")]
//! Schema-v1 expanded-model rendering for the GPUI fixture harness.
//!
//! The renderer consumes the artifact produced by `dui expand`: instances, branches,
//! lists, outlets and invocations have already been rewritten. A renderer never sees a
//! refinement envelope here, and every unresolved or unsupported paint feature is either
//! explicit in `RenderReport` or visible as an out-of-flow marker.

use gpui::App;
use std::collections::{BTreeMap, BTreeSet};

mod blend;
mod calculation;
pub mod card;
mod card_images;
mod color_filter;
mod decoration;
mod edge_extend;
mod edge_stretch;
mod effect_group;
mod effect_limits;
mod effects;
mod emphasis;
mod fill_layers;
mod font_files;
mod font_size;
mod glyph_hinting;
mod glyph_outline;
mod glyph_paint;
pub mod glyph_smoothing;
mod glyph_tone;
mod gradient;
mod group_opacity;
mod hyphenation;
mod image_part;
mod inline_svg;
mod installed_fonts;
mod layer_picture;
pub mod memory;
mod minify;
mod nearest;
mod page_fonts;
mod paint_order;
mod pen;
mod placement_limits;
mod raster;
mod settled;
mod shared;
mod skip_ink;
mod squeezed;
mod style_issues;
mod svg_baselines;
mod svg_glyphs;
mod svg_written;
mod symbol;
mod text_limits;
mod text_shadow;
mod top_layer;
pub use raster::EffectFailureHandler;
mod transform;
mod turns;
mod vector_image;
mod vertical_text;
mod viewer_scroll;
mod warp_raster;
pub use text_shadow::ShadowFailureHandler;

/// Register the rasterizer from the same platform that creates the window.
pub fn run_application(start: impl FnOnce(&mut App) + 'static) {
    #[cfg(not(target_family = "wasm"))]
    let platform = gpui_platform::current_platform(false);
    // As in single_threaded_web, disable the background web worker pool.
    #[cfg(target_family = "wasm")]
    let platform: std::rc::Rc<dyn gpui::Platform> =
        std::rc::Rc::new(gpui_platform_web::WebPlatform::new(false));
    let fonts = platform.text_system();
    gpui::Application::with_platform(platform).run(move |cx| {
        register_text_system(cx, fonts);
        start(cx);
    });
}

/// Hand over the platform text system that shapes the text of the app's windows. Line gaps,
/// ink skipping, shadows and strokes read the fonts from it, so an app that is not started
/// with [`run_application`] calls this before it lays out or paints a model.
pub fn register_text_system(cx: &mut App, fonts: std::sync::Arc<dyn gpui::PlatformTextSystem>) {
    text_shadow::install(cx, fonts);
}

mod colour;
mod computed_style;
mod dark_page;
mod document;
mod dot_pattern;
mod fill_geometry;
mod length_sum;
mod model_in_turns;
mod model_nodes;
mod paint_images;
mod report;
mod ripple;
mod shadow_list;
mod svg_files;
mod values;
pub mod viewer;
pub use card::{
    ArchiveFiles, Card, Pace, Unfinished, UnfinishedReport, begin_frame, card_env, screen_model,
};
pub(crate) use colour::{hsla, parse_color, parse_fill_color};
#[cfg(test)]
pub(crate) use computed_style::compute_style;
pub(crate) use computed_style::{
    ComputedStyle, apply_ua_defaults, collect_tokens, compute_style_in, compute_wanted_style,
    condition_applies, document_inherited_values, eval_expr, is_inherited, is_link, length_px,
    resolve_style_value, simple_inherited,
};
pub use document::{
    RenderEnv, canvas_background, proven_document_color_scheme, render_env_for_model,
    resolve_document_color_scheme,
};
pub(crate) use document::{expanded_root_font_size, model_root};
pub(crate) use dot_pattern::dot_pattern_spec;
pub(crate) use fill_geometry::{
    fill_area, fill_axis_position, fill_insets_for_box, fill_length_px,
};
pub use font_files::weight_faces;
pub use inline_svg::page_references::PageReferences;
#[cfg(not(target_family = "wasm"))]
pub use installed_fonts::know_font_files;
pub use model_in_turns::free_left;
#[cfg(not(target_family = "wasm"))]
pub(crate) use model_nodes::proven_image_path;
pub(crate) use model_nodes::{
    descendant_text, drawn_children, literal_prop, selected_option_text, string_prop, text_content,
};
pub use page_fonts::registered_font_bytes;
pub(crate) use paint_images::{
    decode_raster, fill_image_bytes, fill_paint_image, image_with_opacity, orient_paint_images,
    render_image,
};
pub use report::{LayoutBox, RenderIssue, RenderReport, analyze_model};
pub(crate) use report::{
    css_paint_noop, decoration_detail_relevant, issue, simple_style_shows_nothing, unsupported,
};
pub(crate) use shadow_list::parse_box_shadow;
pub use shared::{
    GlyphCoverage, LayoutEvidenceBox, PaintedText, SharedLayout, SharedPaintContext, flatten_boxes,
    flatten_layout_evidence, layout_shared, painted_texts, render_shared_tree, report_layout,
    shared_component_paint_context, shared_paint_context, weighed,
};
#[cfg(test)]
pub(crate) use svg_files::serialized_inline_svg;
#[cfg(target_family = "wasm")]
pub use svg_files::set_svg_fallback;
pub(crate) use svg_files::{
    serialize_svg_with, serialized_inline_svg_in_box, svg_attribute_of, svg_declaration,
    svg_declarations, svg_options, svg_viewbox, xml_escape,
};
pub(crate) use values::{
    LengthValue, RValue, as_length, gpui_absolute, pixels_f32, px_length_value, uniform_edge_value,
    zero_length,
};

#[cfg(test)]
mod test_support;
pub use dui_layout::turns as wip_turns;
thread_local! { pub static WIP_TEXT: [std::cell::Cell<f64>; 5] = const { [const { std::cell::Cell::new(0.0) }; 5] }; }

thread_local! { pub static WIP_PARTS: std::cell::RefCell<std::collections::BTreeMap<&'static str, (u32, f64)>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) }; }
pub fn wip_time<T>(name: &'static str, work: impl FnOnce() -> T) -> T {
    let began = web_time::Instant::now();
    let out = work();
    let took = began.elapsed().as_secs_f64() * 1e3;
    WIP_PARTS.with_borrow_mut(|parts| {
        let part = parts.entry(name).or_default();
        *part = (part.0 + 1, part.1 + took);
    });
    out
}
