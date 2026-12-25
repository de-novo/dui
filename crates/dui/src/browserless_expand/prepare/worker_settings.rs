//! Owns the settings dui itself adds to the worker input, apart from the state's own data.

use super::{
    super::request::{ExecuteOptions, ExecuteTimeSelection},
    client_entry::ClientEntry,
    stop::Stop,
};
use crate::remote_resources::RemoteDocumentResources;
use dui_core::source_model as sm;
use serde_json::{Map, Value, json};

/// Replaces the reserved `_dui*` fields with what was proven about the document. They are
/// selected by dui, never by boot data.
pub(super) fn bind_document(
    worker_state: &mut Value,
    entry: &mut ClientEntry,
    dialog: Option<Value>,
    asset_prefix: Option<&str>,
    static_files: bool,
) -> Result<(), Stop> {
    let Some(fields) = worker_state.as_object_mut() else {
        return Ok(());
    };
    if dialog.is_some() && entry.static_scripts.is_none() {
        return Err(Stop::fallback(
            "execution-input-missing: dialog requires its mapped document",
        ));
    }
    replace_field(fields, "_duiDialog", dialog);
    fields.remove("_duiRecordedScripts");
    fields.remove("_duiDeferredScripts");
    if let Some(scripts) = &entry.static_scripts {
        if scripts.recorded > 0 {
            fields.insert("_duiRecordedScripts".into(), json!(scripts.recorded));
        }
        if scripts.deferred > 0 {
            fields.insert("_duiDeferredScripts".into(), json!(scripts.deferred));
        }
    }
    replace_field(fields, "_duiMappedDocument", entry.mapped_document.take());
    replace_field(
        fields,
        "_duiAssetPrefix",
        asset_prefix.map(|prefix| json!(prefix)),
    );
    replace_field(
        fields,
        "_duiStaticFiles",
        static_files.then_some(Value::Bool(true)),
    );
    Ok(())
}

fn replace_field(fields: &mut Map<String, Value>, name: &str, value: Option<Value>) {
    fields.remove(name);
    if let Some(value) = value {
        fields.insert(name.into(), value);
    }
}

/// Selects the clock, frame and media facts of the run. Executed branches and the CSS
/// cascade use the same media facts, and all of them are part of the execution cache key.
pub(super) fn select_environment(
    worker_state: &mut Value,
    options: &ExecuteOptions,
    archived_route: Option<&str>,
    media: dui_expand::MediaEnvironment,
    color_scheme: sm::ColorScheme,
) {
    if let Some(path) = archived_route {
        worker_state["archivedRoute"] = json!(path);
    }
    if options.virtual_clock {
        worker_state["virtualClock"] = Value::Bool(true);
    }
    worker_state["canvasFrame"] = Value::Bool(true);
    worker_state["media"] = json!({
        "prefers-color-scheme": color_scheme,
        "hover": media.hover,
        "pointer": media.pointer,
        "prefers-reduced-motion": media.prefers_reduced_motion,
        "prefers-contrast": media.prefers_contrast,
        "forced-colors": media.forced_colors,
    });
    match options.execute_time {
        ExecuteTimeSelection::Shown => {
            worker_state["executionTime"] = json!({"selection":"shown"});
        }
        ExecuteTimeSelection::Combined => {}
        ExecuteTimeSelection::Settle => {
            worker_state["executionTime"] = json!({"selection":"settle"});
        }
        ExecuteTimeSelection::TimeMs(time_ms) => {
            worker_state["executionTime"] = json!({"selection":"time","timeMs":time_ms});
        }
    }
}

pub(super) fn add_document_resources(
    worker_state: &mut Value,
    remote: &RemoteDocumentResources,
    options: &ExecuteOptions,
) {
    let Some(environment) = worker_state
        .get_mut("environment")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if !remote.worker.is_empty() {
        environment.insert(
            "remoteResources".into(),
            Value::Object(remote.worker.clone()),
        );
    }
    add_host_facts(environment, options);
}

/// The language and the operating system that the page is told.
fn add_host_facts(environment: &mut Map<String, Value>, options: &ExecuteOptions) {
    if let Some(language) = &options.language {
        environment.insert("language".into(), Value::String(language.clone()));
    }
    if let Some(system) = options.operating_system {
        environment.insert("system".into(), crate::os_platform::page_facts(system));
    }
}
