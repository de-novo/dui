//! Owns resolving what the options select: the component, its route, and its input values.

use super::arguments::ExpandArguments;
use crate::{
    browserless_expand::{ExecuteOptions, normalize_route_path},
    cli::options::Failure,
    os_platform, os_scrollbar,
    ports::failure,
    source_inputs,
};
use dui_core::source_model::{LanguageSource, RedirectResolution, SourceModel, resolve_redirect};
use dui_expand::InputValues;
use serde_json::Value;
use std::{fs, path::Path};

/// Returns the selected component. Selecting a screen or a redirect also selects its route.
pub(super) fn select_component(
    model: &SourceModel,
    arguments: &mut ExpandArguments<'_>,
) -> Result<String, Failure> {
    let screen = match (arguments.component.take(), arguments.screen.take()) {
        (Some(_), Some(_)) => {
            return Err(failure(2, "--screen cannot be combined with --component"));
        }
        (Some(component), None) => return Ok(component),
        (None, Some(screen)) => screen,
        (None, None) => {
            return Err(failure(2, "expand requires --component ID or --screen ID"));
        }
    };
    if let Some(edge) = model.redirect_edges.iter().find(|edge| edge.id == screen) {
        select_redirect(model, &screen, &edge.from, &mut arguments.execute)
    } else {
        select_screen(model, &screen, &mut arguments.execute)
    }
}

/// A declared redirect is not a screen: executing it requests the redirect source and proves
/// the target screen the declared chain reaches.
fn select_redirect(
    model: &SourceModel,
    id: &str,
    from: &str,
    execute: &mut ExecuteOptions,
) -> Result<String, Failure> {
    let target = match resolve_redirect(model, from) {
        RedirectResolution::Screen { screen, .. } => screen,
        RedirectResolution::Unknown { reason, .. } => {
            return Err(failure(2, &format!("redirect {id}: {reason}")));
        }
        RedirectResolution::NotRedirect => return Err(missing_screen(id)),
    };
    select_route(execute, from, &format!("redirect {id} route {from}"))?;
    Ok(model
        .screens
        .iter()
        .find(|screen| screen.id == target)
        .map(|screen| screen.component.clone())
        .unwrap_or_default())
}

fn select_screen(
    model: &SourceModel,
    id: &str,
    execute: &mut ExecuteOptions,
) -> Result<String, Failure> {
    let mut matches = model.screens.iter().filter(|screen| screen.id == id);
    let (Some(screen), None) = (matches.next(), matches.next()) else {
        return Err(missing_screen(id));
    };
    if let Some(route) = screen.route.as_deref() {
        let owner = format!("screen {id} route {}", normalize_route_path(route));
        select_route(execute, route, &owner)?;
    }
    Ok(screen.component.clone())
}

fn missing_screen(id: &str) -> Failure {
    failure(
        2,
        &format!("screen {id} does not exist in the source model"),
    )
}

fn select_route(execute: &mut ExecuteOptions, route: &str, owner: &str) -> Result<(), Failure> {
    let route = normalize_route_path(route);
    if let Some(requested) = execute.route.as_deref()
        && normalize_route_path(requested) != route
    {
        return Err(failure(
            2,
            &format!("--execute-route {requested} conflicts with {owner}"),
        ));
    }
    execute.route = Some(route);
    Ok(())
}

/// Reads the given inputs file, or the one archived beside the model.
pub(super) fn read_inputs(
    given: Option<&Path>,
    model_path: &Path,
) -> Result<Option<Value>, Failure> {
    let archived = model_path.with_file_name(source_inputs::ARCHIVE_FILE);
    let path = match given {
        Some(path) => path,
        None if archived.is_file() => &archived,
        None => return Ok(None),
    };
    let bytes = fs::read(path).map_err(|e| failure(2, &e.to_string()))?;
    let mut inputs = serde_json::from_slice(&bytes).map_err(|e| failure(2, &e.to_string()))?;
    if given.is_some() {
        source_inputs::check_given_answers(&inputs)?;
    }
    source_inputs::hydrate_archive_assets(path, &mut inputs)?;
    Ok(Some(inputs))
}

/// Applies the options and the host over the values of the selected state.
pub(super) fn select_environment(
    model: &SourceModel,
    values: &mut InputValues,
    arguments: &mut ExpandArguments<'_>,
    os_language: impl FnOnce() -> Option<String>,
) {
    let environment = &mut values.environment;
    if let Some(language) = arguments.language.take() {
        environment.language = Some(language);
        environment.language_source = LanguageSource::Cli;
    } else if environment.language_source != LanguageSource::State {
        environment.language = os_language();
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
    let given = arguments.scrollbar.take();
    environment.scrollbar = given
        .or(environment.scrollbar)
        .or_else(|| os_scrollbar::of_pages(model));
    environment.operating_system = (arguments.operating_system)
        .or(environment.operating_system)
        .or_else(|| os_platform::of_pages(model));
    environment.resources.extend(arguments.resources.drain(..));
}
