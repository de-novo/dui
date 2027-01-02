//! Executes a selected component's built client in the browserless runtime and turns the proven
//! result into an expanded source model.
//!
//! `prepare` drives the work. The modules below it are listed from the caller's request down to
//! the facts they rest on, and dependencies only point down the list:
//!
//! - request and result: `request`, `verification`
//! - what is executed: `selected_state`, `artifacts`, `html_scripts`, `asset_prefix`, `mapped_page`,
//!   `static_document`, `dialog`, `routes`, `server_document`, `build_evidence`
//! - repeated executions: `runtime_rounds`, `observed_redirect`, `session_retry`, `rectangle_retry`,
//!   `session_material`, `navigation`, `pending_requests`
//! - one execution: `probe`, `probe_context`, `execution_evidence`, `session_evidence`
//! - proof of the executed tree: `tree_validation`, `document_proof`, `component_proof`,
//!   `shipped_identity`, `shadow_evidence`
//! - the resulting model: `executed_model`, `node_conversion`, `canvas_drawing`, `shadow_conversion`,
//!   `static_evidence`, `added_elements`, `evidence_props`, `runtime_stylesheets`, `font_faces`, `loaded_fonts`,
//!   `remote_fonts`, `runtime_fonts`, `sheet_media`
//! - geometry answers: `live_snapshots`, `measurement_feedback`, `measurement_reads`,
//!   `container_fixed_point`, `visual_rects`, `canvas_sizes`, `grid_preview`, `model_queries`
//! - reuse: `expansion_cache`, `execution_dependencies`, `exact_json`, `hashing`, `evidence_values`

mod action_replay;
mod added_elements;
mod artifacts;
mod asset_prefix;
mod backend_requests;
pub(crate) mod build_evidence;
mod canvas_compositing;
mod canvas_drawing;
mod canvas_sizes;
mod component_proof;
mod container_fixed_point;
mod dialog;
mod document_proof;
mod evidence_props;
mod evidence_values;
mod exact_json;
mod executed_model;
mod execution_dependencies;
mod execution_evidence;
mod expansion_cache;
mod font_faces;
mod font_rule;
mod grid_preview;
mod hashing;
mod html_scripts;
mod live_snapshots;
mod loaded_fonts;
mod mapped_page;
mod measurement_feedback;
mod measurement_reads;
mod model_queries;
mod navigation;
mod node_conversion;
mod observed_redirect;
mod page_errors;
mod page_layout;
mod page_rects;
mod pending_requests;
mod placed_files;
mod prepare;
mod probe;
mod probe_context;
mod rectangle_retry;
mod remote_fonts;
mod replay_departure;
mod replay_page;
mod request;
mod routes;
mod runtime_fonts;
mod runtime_rounds;
mod runtime_stylesheets;
mod scroll_places;
mod selected_state;
mod served_pictures;
mod server_document;
mod session_evidence;
mod session_material;
mod session_retry;
mod shadow_conversion;
mod shadow_evidence;
mod sheet_media;
mod shipped_identity;
mod shown_state;
mod static_document;
mod static_evidence;
mod step_times;
#[cfg(test)]
mod test_support;
mod time_diagnostics;
mod tree_validation;
mod unproven_size;
mod verification;
mod verification_codes;
mod visible;
mod visual_rects;

pub(crate) use asset_prefix::valid_asset_prefix;
pub(crate) use container_fixed_point::expand_container_query_fixed_point;
pub(crate) use evidence_props::{
    EXECUTED_ASSET_PREFIX_PROP, EXECUTED_IMAGE_DIGEST_PROP, EXECUTED_IMAGE_PATH_PROP,
    EXECUTED_IMAGE_URL_PROP,
};
pub(crate) use page_errors::has_failed;
pub(crate) use page_rects::shown_rects;
pub use prepare::{KeptDocument, ServedStep, Unconfirmed, prepare_model, served_model};
pub(crate) use prepare::{StaysOpen, build_changed, load_served_model};
pub(crate) use request::screen_limits;
pub use request::{
    ExecuteOptions, ExecuteTimeSelection, ExecutionPreparation, PrepareModelRequest,
    PreparedExpansion,
};
pub(crate) use routes::{normalize_route_path, served_address};
pub(crate) use runtime_stylesheets::KnownStylesheets;
pub(crate) use selected_state::{layered_values, selected_state_name};
pub(crate) use unproven_size::UNPROVEN_SIZE;
pub use verification::{executed_verification, label_fallback, label_success};
