//! Compares the features a model needs with those a reader has.

use super::scan::FeatureScan;
use crate::source_model::model::SourceModel;
use crate::source_model::reader::{ReaderCapabilities, ReaderFeature};
use crate::source_model::validate::error::ModelError;
use std::collections::BTreeSet;

/// Additive features used by a model, with the first JSON pointer where each appears.
pub fn required_features(model: &SourceModel) -> BTreeSet<ReaderFeature> {
    let mut scan = FeatureScan::default();
    scan.model(model);
    scan.uses.keys().copied().collect()
}

/// Rejects additive v1 features a reader did not declare. This is a negotiation error,
/// separate from schema and semantic validation.
pub fn validate_reader_capabilities(
    model: &SourceModel,
    capabilities: &ReaderCapabilities,
) -> Result<(), Vec<ModelError>> {
    let mut scan = FeatureScan::default();
    scan.model(model);
    let errors: Vec<ModelError> = scan
        .uses
        .iter()
        .filter(|(feature, _)| !capabilities.supports(**feature))
        .map(|(feature, pointer)| ModelError {
            pointer: pointer.clone(),
            message: format!("unsupported additive feature {feature:?} for this reader"),
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
