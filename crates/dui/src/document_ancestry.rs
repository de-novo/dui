//! Staging and archive verification for occurrence-specific document-ancestry evidence.
//!
//! The shell accepts only an explicit build element mapping. It resolves source byte ranges
//! to unique source elements, proves a static element-only path in one component, proves the
//! direct parent relationship in the emitted HTML tree, and binds the exact build id, input
//! digests, output path and output bytes. Any failed step leaves the model without the proof.

mod emitted_document;
mod mapping_artifact;
mod shell_validation;
mod source_elements;

use dui_core::source_model as sm;
use serde_json::Value;
use sha2::{Digest, Sha256};
use shell_validation::ARTIFACT_MAX_BYTES;
pub(crate) use shell_validation::validate_shell_artifact;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const ARCHIVED_DOCUMENT_MAX_BYTES: u64 = 64 * 1024 * 1024;

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn hash_file(path: &Path, max_bytes: u64) -> Option<String> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return None;
    }
    fs::read(path).ok().map(|bytes| sha256_hex(&bytes))
}

fn archive_relative_path(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.contains('\\')
        && !value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

fn lowercase_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn project_relative(project: &Path, path: &Path) -> Option<String> {
    let project = project.canonicalize().ok()?;
    let path = path.canonicalize().ok()?;
    let relative = path.strip_prefix(project).ok()?;
    let text = relative.to_string_lossy().replace('\\', "/");
    if text.is_empty() {
        Some(".".into())
    } else {
        Some(text)
    }
}

pub(crate) fn artifact_path_for_html(html: &Path) -> Option<PathBuf> {
    let mut name = html.file_name()?.to_os_string();
    name.push(".ancestry.json");
    Some(html.with_file_name(name))
}

fn execution_route_shell<'a>(
    inputs: &'a Value,
    route: &str,
) -> Option<&'a serde_json::Map<String, Value>> {
    inputs
        .get("states")?
        .get("default")?
        .get("execution")?
        .get("routeShells")?
        .get(route)?
        .as_object()
}

fn archived_shell_hash(archive: &Path, entry: &serde_json::Map<String, Value>) -> Option<String> {
    if let Some(digest) = entry.get("documentSha256").and_then(Value::as_str) {
        if !lowercase_sha256(digest) {
            return None;
        }
        return hash_file(
            &archive.join(format!("asset-{digest}.bin")),
            8 * 1024 * 1024,
        );
    }
    let html = entry.get("html").and_then(Value::as_str)?;
    if !archive_relative_path(html) {
        return None;
    }
    hash_file(&archive.join(html), ARCHIVED_DOCUMENT_MAX_BYTES)
}

/// Whether every proof input is still exactly the current extraction input set. The proof
/// binds the complete set, not only files on the endpoint path, so adding, removing or editing
/// any extraction input invalidates the evidence even when the endpoint chain is unchanged.
pub(crate) fn proof_inputs_match_model(
    proof: &sm::DocumentAncestryProof,
    model: &sm::SourceModel,
) -> bool {
    if proof.build.inputs.len() != model.files.len() {
        return false;
    }
    let files: BTreeMap<&str, &str> = model
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.sha256.as_str()))
        .collect();
    let mut inputs = BTreeSet::new();
    proof.build.inputs.iter().all(|input| {
        inputs.insert(input.path.as_str())
            && files.get(input.path.as_str()).copied() == Some(input.sha256.as_str())
    }) && inputs.len() == proof.build.inputs.len()
}

/// Carry verified archive evidence into a freshly extracted hot-reload model only while its
/// complete extraction input set is byte-identical. Fresh extraction cannot see the build
/// mapping artifact; copying the proof in the exact-input case avoids losing already verified
/// evidence, while any edit or file-set change naturally drops it again.
pub(crate) fn carry_forward_document_ancestry(
    previous: &sm::SourceModel,
    current: &mut sm::SourceModel,
) {
    if !current.document_ancestry.is_empty() || previous.document_ancestry.is_empty() {
        return;
    }
    current.document_ancestry = previous
        .document_ancestry
        .iter()
        .filter(|proof| proof_inputs_match_model(proof, current))
        .cloned()
        .collect();
}

/// Drop proofs whose archived initial document or mapping bytes no longer match the digests
/// bound into the model. This is deliberately conservative: missing route evidence, a wrong
/// route, changed bytes or malformed metadata all keep the external boundary represented.
pub(crate) fn verify_archived_proofs(
    model: &mut sm::SourceModel,
    archive: &Path,
    inputs: Option<&Value>,
) {
    if model.document_ancestry.is_empty() {
        return;
    }
    let mut retained = Vec::new();
    let mut rejected = Vec::new();
    for proof in std::mem::take(&mut model.document_ancestry) {
        let reason = (|| {
            let Some(inputs) = inputs else {
                return Err("source inputs are missing".to_owned());
            };
            let Some(entry) = execution_route_shell(inputs, &proof.route) else {
                return Err("route shell evidence is missing".to_owned());
            };
            if entry.get("routeShell").and_then(Value::as_bool) != Some(true) {
                return Err("route shell evidence is not marked as an emitted document".into());
            }
            if entry
                .get("documentSha256")
                .and_then(Value::as_str)
                .is_some_and(|digest| digest != proof.document_sha256)
            {
                return Err("recorded document digest differs from the proof".into());
            }
            if archived_shell_hash(archive, entry).as_deref()
                != Some(proof.document_sha256.as_str())
            {
                return Err("archived document bytes are missing or changed".into());
            }
            let ancestry = entry.get("documentAncestry").and_then(Value::as_object);
            let Some(ancestry) = ancestry else {
                return Err("archived ancestry mapping metadata is missing".into());
            };
            if ancestry.get("status").and_then(Value::as_str) != Some("proven") {
                return Err("archived ancestry mapping is not proven".into());
            }
            if ancestry.get("mappingSha256").and_then(Value::as_str)
                != Some(proof.build.mapping_sha256.as_str())
            {
                return Err("archived ancestry mapping digest differs from the proof".into());
            }
            let Some(mapping) = ancestry.get("mapping").and_then(Value::as_str) else {
                return Err("archived ancestry mapping path is missing".into());
            };
            if !archive_relative_path(mapping) {
                return Err("archived ancestry mapping path is not archive-relative".into());
            }
            if hash_file(&archive.join(mapping), ARTIFACT_MAX_BYTES).as_deref()
                != Some(proof.build.mapping_sha256.as_str())
            {
                return Err("archived ancestry mapping bytes are missing or changed".into());
            }
            Ok(())
        })();
        match reason {
            Ok(()) => retained.push(proof),
            Err(reason) => rejected.push((proof.route.clone(), reason)),
        }
    }
    model.document_ancestry = retained;
    for (route, reason) in rejected {
        model.diagnostics.push(sm::Diagnostic {
            code: "document-ancestry-unverified".into(),
            message: format!("route {route}: document ancestry evidence was not used: {reason}"),
            location: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    const ONE: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    fn model(files: Vec<Value>, proofs: Vec<Value>) -> sm::SourceModel {
        serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":files,
            "screens":[],
            "components":[],
            "documentAncestry":proofs,
        }))
        .expect("test model")
    }

    fn file(path: &str, sha256: &str) -> Value {
        json!({"path":path,"language":"typescript","sha256":sha256})
    }

    fn proof(input_sha256: &str) -> Value {
        json!({
            "identity":"build-element-mapping",
            "app":".",
            "route":"/",
            "initialState":"default",
            "output":"dist/index.html",
            "documentSha256":ZERO,
            "build":{
                "idSha256":ZERO,
                "mappingSha256":ZERO,
                "inputs":[{"path":"src/test.tsx","sha256":input_sha256}],
            },
            "parent":{"element":"body","document":"/html[1]/body[1]"},
            "child":{"element":"div","document":"/html[1]/body[1]/div[1]"},
            "sourceInstancePath":["body","div"],
            "documentPath":["/html[1]/body[1]","/html[1]/body[1]/div[1]"],
        })
    }

    #[test]
    fn hot_reload_carries_proof_only_for_the_exact_input_set() {
        let previous = model(vec![file("src/test.tsx", ZERO)], vec![proof(ZERO)]);
        let mut unchanged = model(vec![file("src/test.tsx", ZERO)], vec![]);
        carry_forward_document_ancestry(&previous, &mut unchanged);
        assert_eq!(unchanged.document_ancestry.len(), 1);

        for mut current in [
            model(vec![file("src/test.tsx", ONE)], vec![]),
            model(
                vec![file("src/test.tsx", ZERO), file("src/unrelated.tsx", ZERO)],
                vec![],
            ),
            model(vec![], vec![]),
        ] {
            carry_forward_document_ancestry(&previous, &mut current);
            assert!(
                current.document_ancestry.is_empty(),
                "changed, added or missing extraction inputs must drop the proof"
            );
        }
    }
}
