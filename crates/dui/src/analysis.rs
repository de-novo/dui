//! Turns compiler facts and a manifest into captured, judged and stored screen states.
//!
//! `source_facts` reads the facts and `exercise` resolves a manifest for one run. `capture_run` plans
//! and captures the states of each `scenario_case` and writes the run's report through `json_store`.
//! `cell_intent`, `screen_assertions`, `locales`, `overlays`, `slot_options`, `mock_diagnostics`,
//! `thumbnails` and `timing` each answer one question for it and do not know the run.

mod capture_run;
mod cell_intent;
mod exercise;
mod json_store;
mod locales;
mod mock_diagnostics;
mod overlays;
mod route_states;
mod scenario_case;
mod screen_assertions;
mod slot_options;
mod source_facts;
mod thumbnails;
mod timing;

#[cfg(test)]
pub(crate) use capture_run::execute_with;
pub use exercise::exercise;
pub(crate) use exercise::{ResolvedManifest, exercise_manifest, exercise_with_renderer};
pub(crate) use json_store::{store, store_serialized};
pub(crate) use locales::resolve_locales;
pub(crate) use route_states::plan_routes;
pub(crate) use scenario_case::{apply_generated, linked_spec, state_id};
pub use source_facts::{analyze, analyze_with_oracle};
