//! The outside files that one run of a screen read, for the next run of it to begin with.
use super::{
    RemoteDocumentResources, records_read_by_execution,
    runtime::{is_initial_remote_resource, is_runtime_kind, read_requests},
};
use dui_built_css::remote;
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A file of another address that a page read while it ran.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OutsideFile {
    pub url: String,
    pub kind: sm::RemoteResourceKind,
}

/// The files that the run with `output` read beyond those of its document.
pub fn outside_files_read(
    records: &[sm::RemoteResource],
    output: &Value,
    initial_records: &[sm::RemoteResource],
) -> Vec<OutsideFile> {
    records_read_by_execution(records, output, initial_records)
        .into_iter()
        .filter(|record| {
            is_runtime_kind(record.kind) && !is_initial_remote_resource(record, initial_records)
        })
        .map(|record| OutsideFile {
            url: record.url,
            kind: record.kind,
        })
        .collect()
}

/// What the cache holds of `files`, by the rules for a request of the page itself. The network is
/// asked for nothing; the page asks for what is missing here.
pub fn held_outside_files(
    files: &[OutsideFile],
    served: bool,
    base_url: &str,
    worker_state: &Value,
    initial_records: &[sm::RemoteResource],
) -> RemoteDocumentResources {
    let pending: Vec<_> = files
        .iter()
        .map(|file| json!({"type": file.kind, "url": file.url}))
        .collect();
    let mut held = read_requests(
        &pending,
        served,
        base_url,
        worker_state,
        (initial_records, initial_records),
        &|wanted, take| {
            for (index, one) in wanted.iter().enumerate() {
                let held = remote::held(one.url, one.max_bytes, one.mode);
                if !take(index, held.ok_or_else(|| "not in the cache".to_owned())) {
                    return;
                }
            }
        },
    );
    held.unavailable.clear();
    for answers in [&mut held.worker, &mut held.font_worker] {
        answers.retain(|_, entry| entry["status"] == "fetched");
    }
    held
}
