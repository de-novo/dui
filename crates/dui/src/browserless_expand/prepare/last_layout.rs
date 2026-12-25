//! Owns the styles and the layout of the run before, for a run that comes to the same page. A run
//! that confirms the answers of the one before it ends most often with the very same model.

use super::round_expansion::RoundExpansion;
use dui_core::source_model::SourceModel;
use std::collections::BTreeSet;

/// Everything that decides the styles and the layout of a run, beside the options of the page.
pub(super) struct LastLayout {
    round: u32,
    model: SourceModel,
    /// The digests of the font files that the page loaded itself.
    fonts: BTreeSet<String>,
    expansion: RoundExpansion,
}

impl LastLayout {
    /// `expansion` is what `model` and `fonts` came to in `round`.
    pub(super) fn new(
        round: u32,
        model: SourceModel,
        fonts: BTreeSet<String>,
        expansion: RoundExpansion,
    ) -> Self {
        Self {
            round,
            model,
            fonts,
            expansion,
        }
    }

    /// The round and its expansion, when another expansion of `model` would be the same.
    pub(super) fn of_same_page(
        self,
        model: &SourceModel,
        fonts: &BTreeSet<String>,
        pending_observer: bool,
    ) -> Option<(u32, RoundExpansion)> {
        // The next expansion starts from the container sizes that this one found. Only where it
        // was made with those sizes itself would it come out the same.
        let same = self.expansion.fixed_point.converged
            && self.expansion.was_made_for(pending_observer)
            && self.fonts == *fonts
            && self.model == *model;
        eprintln!(
            "DP round {} same {same} converged {} pending {} fonts {} model {} components {}",
            self.round,
            self.expansion.fixed_point.converged,
            self.expansion.was_made_for(pending_observer),
            self.fonts == *fonts,
            self.model == *model,
            self.model.components == model.components
        );
        same.then_some((self.round, self.expansion))
    }
}
