//! Owns the expansion of one round between an execution and its layout.

use super::super::{
    container_fixed_point::{
        ContainerFixedPointExpansion, expand_container_query_fixed_point_with,
        layout_proven_container_sizes,
    },
    step_times::{Step, StepTimes},
};
use crate::{archive_text::FontSession, failure};
use dui_core::source_model::{Component, SourceModel};
use dui_expand::{ExpandError, ExpandOptions, ExpandedModel};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, path::Path, time::Instant};

/// What one execution gave to expand.
pub(super) struct RoundInput<'a> {
    pub(super) model: &'a SourceModel,
    pub(super) model_path: &'a Path,
    pub(super) options: &'a ExpandOptions,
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

/// What the measuring of a page has to leave open.
#[derive(Clone, Copy)]
pub(super) struct MeasuredFor {
    pub(super) pending_observer: bool,
    /// Late timers changed elements of the page that is shown after its last change.
    pub(super) late_changes: bool,
}

/// What there is to publish when the measuring ends.
enum Published {
    /// The components of the measured page, before the measuring of its images.
    Measured(Vec<Component>),
    /// The page without its marks of late changes.
    WithoutMarks(Box<ExpandedModel>),
    /// A pending observer forces a new expansion.
    Again,
}

/// One round's expansion, kept apart from the component props that image measurement changes.
pub(super) struct RoundExpansion {
    pub(super) fixed_point: ContainerFixedPointExpansion,
    published: Published,
}

impl RoundExpansion {
    /// Expands `input`, starting with the sizes of the query `containers` that are known.
    pub(super) fn of(
        fonts: &mut FontSession<'_>,
        input: &RoundInput<'_>,
        measured_for: MeasuredFor,
        containers: &BTreeMap<String, f64>,
    ) -> Result<Self, ExpandError> {
        let pending_observer = measured_for.pending_observer;
        let mut spent = StepTimes::default();
        let apart = if measured_for.late_changes && !pending_observer {
            expand_late_changed(fonts, input, containers, &mut spent)?
        } else {
            None
        };
        let (mut fixed_point, without_marks) = match apart {
            Some((fixed_point, published)) => (fixed_point, Some(published)),
            None => {
                let expand = if pending_observer {
                    dui_expand::expand_for_layout_feedback
                } else {
                    dui_expand::expand_model
                };
                let (model, options) = (input.model, input.options);
                let fixed_point = expand_container_query_fixed_point_with(
                    fonts, model, options, &expand, containers,
                )?;
                (fixed_point, None)
            }
        };
        fixed_point.times.take_in(spent);
        // Only component props can change during image measurement. Keep
        // the public tree separate without copying the CSS or other metadata.
        let components = fixed_point.expanded.model.components.clone();
        fixed_point.times.time(Step::Images, || {
            crate::expand_image_assets::annotate_intrinsic_dimensions(
                &mut fixed_point.expanded.model,
                input.model_path,
            );
        });
        // Sizes of images that became known change the layout.
        if components != fixed_point.expanded.model.components {
            fixed_point.layout = None;
        }
        let published = match without_marks {
            Some(expanded) => Published::WithoutMarks(expanded),
            None if pending_observer => Published::Again,
            None => Published::Measured(components),
        };
        Ok(Self {
            fixed_point,
            published,
        })
    }

    /// Whether it was made for a page whose observers wait like this.
    pub(super) fn was_made_for(&self, pending_observer: bool) -> bool {
        matches!(self.published, Published::Again) == pending_observer
    }

    /// The model to publish. `changed` says that `input` lost its marks of late changes since it
    /// was expanded.
    pub(super) fn publish(
        self,
        input: &RoundInput<'_>,
        changed: bool,
    ) -> Result<ExpandedModel, (u8, Value)> {
        match self.published {
            Published::Measured(components) if !changed => {
                let mut expanded = self.fixed_point.expanded;
                expanded.model.components = components;
                return Ok(expanded);
            }
            Published::WithoutMarks(expanded) if changed => return Ok(*expanded),
            Published::Measured(_) | Published::WithoutMarks(_) | Published::Again => {}
        }
        let sizes = self.fixed_point.proven_container_inline_sizes;
        drop(self.fixed_point.expanded);
        let mut fonts = FontSession::executing(input.model_path);
        expand_container_query_fixed_point_with(
            &mut fonts,
            input.model,
            input.options,
            &dui_expand::expand_model,
            &sizes,
        )
        .map(|fixed_point| fixed_point.expanded)
        .map_err(|error| failure(3, &error.to_string()))
    }
}

/// Decides the styles of a page with late changes once: for the page to publish, and for the
/// marked one that is measured. `None` when the two do not prove the same container sizes, since
/// the styles then differ in more than what the marks take back.
fn expand_late_changed(
    fonts: &mut FontSession<'_>,
    input: &RoundInput<'_>,
    containers: &BTreeMap<String, f64>,
    spent: &mut StepTimes,
) -> Result<Option<(ContainerFixedPointExpansion, Box<ExpandedModel>)>, ExpandError> {
    let options = input.options;
    let marked = RefCell::new(None);
    let expand = |model: &SourceModel, options: &ExpandOptions| {
        let page = dui_expand::expand_late_changed(model, options)?;
        marked.replace(page.measured);
        Ok(page.published)
    };
    let mut fixed_point =
        expand_container_query_fixed_point_with(fonts, input.model, options, &expand, containers)?;
    let marked = marked.take();
    let settled = fixed_point.converged && fixed_point.layout_error.is_none();
    let Some(marked) = marked.filter(|_| settled) else {
        spent.take_in(fixed_point.times);
        return Ok(None);
    };
    let published = std::mem::replace(&mut fixed_point.expanded, marked);
    let laid_out = fixed_point.layout.take().is_some();
    let Some(viewport) = options.viewport.filter(|_| laid_out) else {
        // No container query asked for a layout.
        return Ok(Some((fixed_point, Box::new(published))));
    };
    let since = Instant::now();
    let proven = layout_proven_container_sizes(
        fonts,
        &fixed_point.expanded.model,
        &options.component,
        viewport.width,
        viewport.height.unwrap_or_default(),
        options.root_font_size,
        Some(&fixed_point.expanded.report.built_css_cascade),
    );
    fixed_point.times.add(Step::Layout, since);
    match proven {
        Ok((sizes, layout)) if sizes == fixed_point.proven_container_inline_sizes => {
            fixed_point.layout = Some(layout);
            Ok(Some((fixed_point, Box::new(published))))
        }
        Ok(_) | Err(_) => {
            spent.take_in(fixed_point.times);
            Ok(None)
        }
    }
}
