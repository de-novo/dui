//! Owns the model file that draws one executed component, with its images and fonts beside it.

use super::execution::ExecutionWork;
use crate::{
    browserless_expand::{self, ExecutionPreparation},
    expand_image_assets, source_inputs,
};
use dui_core::source_model::SourceModel;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

type ArchiveInputs = (Option<Value>, Option<[u8; 32]>);

pub(super) const CHANGED_INPUTS: &str = "execution-input-missing: archive changed while queued";

pub(super) fn archive_inputs(work: &ExecutionWork) -> Result<ArchiveInputs, &'static str> {
    let path = work.archive_root.join(source_inputs::ARCHIVE_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok((None, None)),
        Err(_) => return Err("execution-input-missing: unreadable sourceInputs"),
    };
    let mut inputs = serde_json::from_slice::<Value>(&bytes)
        .map_err(|_| "execution-input-missing: invalid sourceInputs")?;
    source_inputs::hydrate_archive_assets(&path, &mut inputs)
        .map_err(|_| "execution-input-missing: invalid archive assets")?;
    let mut digest = Sha256::new();
    serde_json::to_writer(&mut digest, &inputs)
        .map_err(|_| "execution-input-missing: invalid archive data")?;
    Ok((Some(inputs), Some(digest.finalize().into())))
}

/// The declared inputs of the archive and the options that draw the selected state.
pub(super) fn expansion_request(
    work: &ExecutionWork,
) -> Result<(Option<Value>, dui_expand::ExpandOptions), &'static str> {
    use dui_core::source_model::LanguageSource;
    // A queued request was already bound to readable inputs. A partial
    // write must not turn a temporary read failure into a cached fallback.
    let (inputs, hash) = archive_inputs(work).map_err(|_| CHANGED_INPUTS)?;
    if hash != work.inputs_hash {
        return Err(CHANGED_INPUTS);
    }
    let inputs = source_inputs::with_generated_state(inputs, work.state.as_deref());
    let mut values = source_inputs::selected_values(inputs.as_ref(), work.state.as_deref())
        .map_err(|_| "execution-input-missing: invalid or missing selected state")?;
    let environment = &mut values.environment;
    if environment.language_source != LanguageSource::State {
        environment.language = work.host_language.clone();
        environment.language_source = if environment.language.is_some() {
            LanguageSource::Os
        } else {
            LanguageSource::Unknown
        };
    }
    if environment.font_minimums.is_none() {
        environment.font_minimums = dui_expand::chromium_font_size_minimums(
            std::env::consts::OS,
            environment.language.as_deref(),
        );
    }
    environment.scrollbar = environment.scrollbar.or(work.host_scrollbar);
    let options = dui_expand::ExpandOptions {
        component: work.component.clone(),
        values,
        viewport: Some(dui_expand::Viewport {
            width: work.width,
            height: work.height,
            initial_font_size: 16.0,
            color_scheme: None,
            media: dui_expand::MediaEnvironment::default(),
        }),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    };
    Ok((inputs, options))
}

/// The prepared model drawn with the selected values, as JSON.
fn expanded_model(
    prepared: Option<browserless_expand::PreparedExpansion>,
    model: &SourceModel,
    model_path: &Path,
    options: &dui_expand::ExpandOptions,
) -> Option<Value> {
    let expanded = match prepared {
        Some(browserless_expand::PreparedExpansion::Cached { model, .. }) => return Some(model),
        Some(browserless_expand::PreparedExpansion::Expanded(expanded)) => *expanded,
        None => {
            let mut fonts = crate::archive_text::FontSession::executing(model_path);
            browserless_expand::expand_container_query_fixed_point(&mut fonts, model, options)
                .ok()?
                .expanded
        }
    };
    // The report is as large as the model; it goes before the JSON is made.
    drop(expanded.report);
    serde_json::to_value(expanded.model).ok()
}

pub(super) struct ExecutedCard {
    pub(super) model: Value,
    pub(super) images: expand_image_assets::MaterializeOutcome,
    /// Why the card shows the static model instead.
    pub(super) failure: Option<String>,
    pub(super) evidence: Option<Value>,
}

/// Labels what was prepared and writes the files it names into `asset_root`.
pub(super) fn executed_card(
    preparation: ExecutionPreparation<'_>,
    model_path: &Path,
    asset_root: &Path,
    options: &dui_expand::ExpandOptions,
) -> Result<ExecutedCard, String> {
    let ExecutionPreparation {
        model: source,
        evidence,
        failure,
        expanded,
        runtime_fonts,
        ..
    } = preparation;
    let expanded = expanded_model(expanded, &source, model_path, options);
    drop(source);
    let mut model =
        expanded.ok_or("expansion-unavailable: the static expansion could not be produced")?;
    match failure.as_deref() {
        Some(reason) => browserless_expand::label_fallback(&mut model, reason),
        None => browserless_expand::label_success(&mut model, evidence.as_ref()),
    }
    let images =
        expand_image_assets::materialize_expanded_model_into(&mut model, model_path, asset_root);
    if failure.is_none() {
        // A page inside a frame names its own fonts.
        for page in crate::expanded_json::models_of(&model) {
            crate::expand_font_assets::copy_project_fonts(page, model_path, asset_root);
            if page.pointer("/executedDocument/remoteResources").is_none() {
                continue;
            }
            crate::expand_font_assets::materialize_font_assets_with_runtime(
                page,
                model_path,
                Some(&asset_root.join("expanded.json")),
                &runtime_fonts,
            );
        }
    }
    Ok(ExecutedCard {
        model,
        images,
        failure,
        evidence,
    })
}
