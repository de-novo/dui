//! Extract schema-v1 models from a TSX entry and its reachable imports.

pub mod bootstrap;
mod built_css;
mod canvas_camera;
mod cascade_sets;
mod catalog;
mod catalog_preview;
mod class_initial_state;
mod class_view;
mod compiled_display;
mod component_body;
mod constants;
mod context_values;
mod css_source;
mod declared_types;
mod dependencies;
mod derived_values;
mod diagnostics;
pub mod discovery;
mod document_mount;
mod entries;
mod external_store;
mod extraction;
mod fingerprints;
mod fonts;
mod hash_routes;
mod hook_record;
mod hook_scalar;
mod image;
mod initial_media_query;
pub mod instrument;
mod jsx_locals;
mod measurement;
mod message_namespace;
mod module_exports;
mod module_state;
mod mutation;
mod parse_cache;
mod phase_log;
mod provider;
mod pure;
mod query_samples;
mod query_views;
mod registry_package;
mod render;
mod render_scope;
mod root_classes;
pub mod route_outlets;
mod routes;
pub mod semantic_oracle;
pub mod semantic_overlay;
mod session_reads;
mod slots;
mod source_edit;
mod source_loading;
mod static_selection;
mod style;
mod symbols;
mod syntax;
mod tables;
mod url_params;
mod validation;
mod workspace_package;
mod workspace_scope;

pub use compiled_display::attach as attach_next_display_styles;
pub use entries::{
    WatchedEntries, extract_entries, extract_entries_incremental, extract_entries_watched,
    extract_entries_watched_with_oracle, extract_entries_watched_with_oracle_and_defaults,
    extract_entries_with_oracle, extract_entries_with_oracle_and_defaults,
};
pub use extraction::{
    extract, extract_at_width, extract_in_context, extract_in_context_with_oracle,
    extract_incremental, extract_incremental_watched, extract_incremental_watched_with_oracle,
    extract_incremental_watched_with_oracle_and_defaults, extract_with_css, extract_with_oracle,
};
pub use fonts::{SheetFonts, cached_font_bytes, fonts_in_public, fonts_of_loaded_sheets};
pub use message_namespace::trace_message_source;
pub use module_exports::{ModuleDefaultExport, ModuleDefaultExports, ModuleDefaultRedirect};
pub(crate) use mutation::{declaration_is_immutable, local_is_mutated};
pub use parse_cache::{LoadStats, ParseCache};
pub use phase_log::set_extract_phase_log;
pub use source_edit::jsx_text_range;
pub use validation::validate_or_degrade_components;
pub use workspace_scope::source_workspace;
