//! Owns the expansion of one round between an execution and its layout.

use super::super::{
    container_fixed_point::{
        ContainerFixedPointExpansion, expand_container_query_fixed_point_with,
    },
    step_times::Step,
};
use crate::{archive_text::FontSession, failure, served_fonts::FontServer};
use dui_core::source_model::{Component, SourceModel};
use dui_expand::{ExpandError, ExpandOptions, ExpandedModel};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

/// What one execution gave to expand.
pub(super) struct RoundInput<'a> {
    pub(super) model: &'a SourceModel,
    pub(super) model_path: &'a Path,
    pub(super) options: &'a ExpandOptions,
    /// The running server that the page comes from.
    pub(super) server: Option<FontServer>,
}

/// Whether an observer of the page still waits for its first entry.
///
/// A pending callback cannot have changed the attributes used to calculate its own first entry.
/// Such a page is measured as it is, and only the final round is expanded with the public
/// observer uncertainty guard.
pub(super) fn has_pending_observer(reads: &Value) -> bool {
    let mut rows = reads["reads"].as_array().into_iter().flatten();
    rows.any(|read| read["api"] == "IntersectionObserver" && read["status"] == "unknown")
}

/// One round's expansion, kept apart from the component props that image measurement changes.
pub(super) struct RoundExpansion {
    pub(super) fixed_point: ContainerFixedPointExpansion,
    /// The components to publish. `None` when a pending observer forces a new expansion.
    published: Option<Vec<Component>>,
}

impl RoundExpansion {
    /// Expands `input`, starting with the sizes of the query `containers` that are known.
    pub(super) fn of(
        fonts: &mut FontSession<'_>,
        input: &RoundInput<'_>,
        reads: &Value,
        containers: &BTreeMap<String, f64>,
    ) -> Result<Self, ExpandError> {
        let pending_observer = has_pending_observer(reads);
        let mut fixed_point = expand_container_query_fixed_point_with(
            fonts,
            input.model,
            input.options,
            if pending_observer {
                dui_expand::expand_for_layout_feedback
            } else {
                dui_expand::expand_model
            },
            containers,
        )?;
        // Only component props can change during image measurement. Keep
        // the public tree separate without copying the CSS or other metadata.
        // Pending observers always re-expand before publishing.
        let published = (!pending_observer).then(|| fixed_point.expanded.model.components.clone());
        fixed_point.times.time(Step::Images, || {
            crate::expand_image_assets::annotate_intrinsic_dimensions(
                &mut fixed_point.expanded.model,
                input.model_path,
            );
        });
        // Sizes of images that became known change the layout.
        if published.as_ref() != Some(&fixed_point.expanded.model.components) {
            fixed_point.layout = None;
        }
        Ok(Self {
            fixed_point,
            published,
        })
    }

    /// Whether it was made for a page whose observers wait like this.
    pub(super) fn was_made_for(&self, pending_observer: bool) -> bool {
        self.published.is_none() == pending_observer
    }

    /// The model of a page that runs again. None while an observer of it waits: its model is made
    /// for measuring only.
    pub(super) fn so_far(&self) -> Option<ExpandedModel> {
        let components = self.published.as_ref()?;
        let mut expanded = self.fixed_point.expanded.clone();
        expanded.model.components.clone_from(components);
        Some(expanded)
    }

    /// The model to publish. `changed` says that `input` is no longer what was expanded.
    pub(super) fn publish(
        self,
        input: &RoundInput<'_>,
        changed: bool,
    ) -> Result<ExpandedModel, (u8, Value)> {
        let mut expanded = self.fixed_point.expanded;
        if !changed && let Some(components) = self.published {
            expanded.model.components = components;
            return Ok(expanded);
        }
        drop(expanded);
        let mut fonts = FontSession::executing(input.model_path).asking(input.server.clone());
        expand_container_query_fixed_point_with(
            &mut fonts,
            input.model,
            input.options,
            dui_expand::expand_model,
            &self.fixed_point.sizes_by_place,
        )
        .map(|fixed_point| fixed_point.expanded)
        .map_err(|error| failure(3, &error.to_string()))
    }
}
