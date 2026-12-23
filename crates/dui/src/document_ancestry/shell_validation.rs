//! Validates the element mapping of a route document and turns it into model evidence.

use super::{
    emitted_document::{direct_document_xpath, document_parents, document_xpaths},
    hash_file,
    mapping_artifact::{Artifact, ArtifactInput},
    project_relative, sha256_hex,
    source_elements::{
        inert_external_component, intrinsic_document_endpoint, resolve_source_element,
        retain_static_node, static_element_chain,
    },
};
use dui_core::{
    html_parser::{HtmlRecovery, parse_with_recovery},
    source_model as sm,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(super) const ARTIFACT_MAX_BYTES: u64 = 1024 * 1024;
const ARTIFACT_MAX_PROOFS: usize = 256;

fn exact_inputs_match(model: &sm::SourceModel, inputs: &[ArtifactInput]) -> bool {
    model.files.len() == inputs.len()
        && model
            .files
            .iter()
            .zip(inputs)
            .all(|(file, input)| file.path == input.path && file.sha256 == input.sha256)
}

/// Validate one build-produced element-mapping artifact for a staged route shell and convert
/// it to model evidence. `mapping_sha256` binds the exact artifact bytes subsequently copied
/// into the archive. Errors are evidence-boundary failures, not project failures.
pub(crate) fn validate_shell_artifact(
    project: &Path,
    app: &Path,
    model: &sm::SourceModel,
    route: &str,
    shell_html: &Path,
    artifact: &Path,
) -> Result<(Vec<sm::DocumentAncestryProof>, String), String> {
    let metadata = fs::symlink_metadata(artifact).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > ARTIFACT_MAX_BYTES {
        return Err("document ancestry mapping is missing or exceeds the bounded size".into());
    }
    let artifact_bytes = fs::read(artifact).map_err(|error| error.to_string())?;
    let mapping_sha256 = sha256_hex(&artifact_bytes);
    let artifact: Artifact = serde_json::from_slice(&artifact_bytes)
        .map_err(|error| format!("document ancestry mapping is not valid JSON: {error}"))?;
    if artifact.version != 1
        || artifact.kind != "document-ancestry-proof"
        || artifact.identity != "build-element-mapping"
    {
        return Err(
            "document ancestry mapping has an unsupported version, kind or identity".into(),
        );
    }
    if artifact.proofs.len() > ARTIFACT_MAX_PROOFS {
        return Err("document ancestry mapping exceeds the bounded proof count".into());
    }
    let expected_app = project_relative(project, app)
        .ok_or_else(|| "application root is outside the project".to_owned())?;
    if artifact.app != expected_app {
        return Err("document ancestry mapping is scoped to a different application".into());
    }
    let output = project_relative(project, shell_html)
        .ok_or_else(|| "route document is outside the project".to_owned())?;
    if artifact.build.output.path != output {
        return Err("document ancestry mapping is scoped to a different emitted output".into());
    }
    let html_bytes = fs::read(shell_html).map_err(|error| error.to_string())?;
    let document_sha256 = sha256_hex(&html_bytes);
    if artifact.build.output.sha256 != document_sha256 {
        return Err("document ancestry mapping does not match the emitted document bytes".into());
    }
    let build_id_path = app.join(".next/BUILD_ID");
    let Some(build_id_sha256) = hash_file(&build_id_path, 1024 * 1024) else {
        return Err("document ancestry build identifier is unavailable".into());
    };
    if artifact.build.id_sha256 != build_id_sha256 {
        return Err("document ancestry mapping belongs to a different build".into());
    }
    if !exact_inputs_match(model, &artifact.build.inputs) {
        return Err(
            "document ancestry mapping inputs are not exactly the extraction input digests".into(),
        );
    }
    let html =
        String::from_utf8(html_bytes).map_err(|_| "route document is not UTF-8 HTML".to_owned())?;
    let (document, recovery) = parse_with_recovery(&html);
    if !matches!(
        recovery,
        HtmlRecovery::None | HtmlRecovery::RedundantDataAttributes
    ) {
        return Err(
            "route document requires structural recovery, so no ancestry proof is complete".into(),
        );
    }
    let xpaths = document_xpaths(&document);
    let parents = document_parents(&document);
    let mut component_infos = Vec::new();
    for component in &model.components {
        let mut infos = BTreeMap::new();
        retain_static_node(&component.root, None, &mut infos);
        component_infos.push((component, infos));
    }
    let edge_or_motion: BTreeSet<&str> = model
        .edges
        .iter()
        .map(|edge| edge.from.as_str())
        .chain(model.motion.iter().map(|motion| motion.target.as_str()))
        .chain(
            model
                .animations
                .iter()
                .map(|animation| animation.target.as_str()),
        )
        .collect();
    let mut converted = Vec::new();
    for proof in artifact.proofs.iter().filter(|proof| proof.route == route) {
        if proof.initial_state.is_empty() {
            return Err("document ancestry proof has no initial-state scope".into());
        }
        if proof.document_path.len() != 2
            || proof.document_path[0] != proof.parent.document
            || proof.document_path[1] != proof.child.document
            || !direct_document_xpath(&proof.parent.document, &proof.child.document)
        {
            return Err("document ancestry proof does not assert one direct document edge".into());
        }
        let parent_document = xpaths.get(proof.parent.document.as_str()).copied();
        let child_document = xpaths.get(proof.child.document.as_str()).copied();
        let (Some(parent_document), Some(child_document)) = (parent_document, child_document)
        else {
            return Err(
                "document ancestry endpoint occurrence is absent from the emitted document".into(),
            );
        };
        if parents.get(&child_document).copied() != Some(parent_document) {
            return Err("document ancestry endpoints are not direct parent and child in the emitted document".into());
        }
        let parent_source = resolve_source_element(model, &proof.parent.source)?;
        let child_source = resolve_source_element(model, &proof.child.source)?;
        if !intrinsic_document_endpoint(parent_source) || !intrinsic_document_endpoint(child_source)
        {
            return Err("document ancestry endpoints must resolve to intrinsic elements".into());
        }
        if document.nodes[parent_document].tag() != Some(parent_source.tag.as_str())
            || document.nodes[child_document].tag() != Some(child_source.tag.as_str())
        {
            return Err(
                "document ancestry endpoint tags differ between source and document".into(),
            );
        }
        let mut selected = None;
        for (component, infos) in &component_infos {
            if infos.contains_key(parent_source.id.as_str())
                || infos.contains_key(child_source.id.as_str())
            {
                if selected.is_some() {
                    return Err("document ancestry endpoints span component definitions".into());
                }
                selected = Some((*component, infos));
            }
        }
        let Some((component, infos)) = selected else {
            return Err(
                "document ancestry endpoints do not belong to the component library".into(),
            );
        };
        if !infos.contains_key(parent_source.id.as_str())
            || !infos.contains_key(child_source.id.as_str())
        {
            return Err(
                "document ancestry endpoints must belong to one component definition".into(),
            );
        }
        let Some(chain) = static_element_chain(infos, component.root.id(), &child_source.id) else {
            return Err(
                "document ancestry child has no statically present element-only source path".into(),
            );
        };
        let Some(parent_index) = chain.iter().position(|id| *id == parent_source.id.as_str())
        else {
            return Err(
                "document ancestry parent is outside the child's static source path".into(),
            );
        };
        if parent_index + 1 >= chain.len() {
            return Err("document ancestry parent must precede the child".into());
        }
        for (chain_index, id) in chain.iter().enumerate().skip(parent_index + 1) {
            if chain_index + 1 == chain.len() {
                break;
            }
            let Some(element) = infos.get(id).and_then(|info| info.element) else {
                return Err("document ancestry source path contains a non-element boundary".into());
            };
            if !inert_external_component(element) {
                return Err(
                    "document ancestry crosses an intrinsic wrapper or effectful component boundary"
                        .into(),
                );
            }
            if edge_or_motion.contains(*id) {
                return Err(
                    "document ancestry crosses a boundary with edge or motion semantics".into(),
                );
            }
        }
        converted.push(sm::DocumentAncestryProof {
            identity: sm::DocumentAncestryIdentity::BuildElementMapping,
            app: artifact.app.clone(),
            route: proof.route.clone(),
            initial_state: proof.initial_state.clone(),
            output: output.clone(),
            document_sha256: document_sha256.clone(),
            build: sm::DocumentAncestryBuild {
                id_sha256: artifact.build.id_sha256.clone(),
                mapping_sha256: mapping_sha256.clone(),
                inputs: artifact
                    .build
                    .inputs
                    .iter()
                    .map(|input| sm::DocumentAncestryBuildInput {
                        path: input.path.clone(),
                        sha256: input.sha256.clone(),
                    })
                    .collect(),
            },
            parent: sm::DocumentAncestryEndpoint {
                element: parent_source.id.clone(),
                document: proof.parent.document.clone(),
            },
            child: sm::DocumentAncestryEndpoint {
                element: child_source.id.clone(),
                document: proof.child.document.clone(),
            },
            source_instance_path: chain.iter().map(|id| (*id).to_owned()).collect(),
            document_path: proof.document_path.clone(),
        });
    }
    if converted.is_empty() {
        return Err(format!(
            "document ancestry mapping has no proof for route {route} in this emitted document"
        ));
    }
    converted.sort_by(|left, right| {
        (&left.route, &left.parent.element, &left.child.element).cmp(&(
            &right.route,
            &right.parent.element,
            &right.child.element,
        ))
    });
    if converted.windows(2).any(|pair| {
        let [left, right] = pair else {
            return false;
        };
        left.route == right.route
            && left.parent.element == right.parent.element
            && left.child.element == right.child.element
    }) {
        return Err("document ancestry mapping contains duplicate endpoint evidence".into());
    }
    Ok((converted, mapping_sha256))
}
