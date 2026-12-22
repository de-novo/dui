//! Staging and archive verification for occurrence-specific document-ancestry evidence.
//!
//! The shell accepts only an explicit build element mapping. It resolves source byte ranges
//! to unique source elements, proves a static element-only path in one component, proves the
//! direct parent relationship in the emitted HTML tree, and binds the exact build id, input
//! digests, output path and output bytes. Any failed step leaves the model without the proof.

use dui_core::{
    html_parser::{HtmlDocument, HtmlNodeKind, HtmlRecovery, parse_with_recovery},
    source_model as sm,
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const ARTIFACT_MAX_BYTES: u64 = 1024 * 1024;
const ARTIFACT_MAX_PROOFS: usize = 256;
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Artifact {
    version: u32,
    kind: String,
    identity: String,
    app: String,
    build: ArtifactBuild,
    proofs: Vec<ArtifactProof>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactBuild {
    id_sha256: String,
    output: ArtifactOutput,
    inputs: Vec<ArtifactInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactOutput {
    path: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactInput {
    path: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactProof {
    route: String,
    initial_state: String,
    parent: ArtifactEndpoint,
    child: ArtifactEndpoint,
    document_path: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactEndpoint {
    source: ArtifactSource,
    document: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactSource {
    file: String,
    start: u32,
    end: u32,
    line: Option<u32>,
    column: Option<u32>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum StaticNodeKind {
    Element,
    Other,
}

#[derive(Clone, Copy)]
struct StaticNodeInfo<'a> {
    kind: StaticNodeKind,
    parent: Option<&'a str>,
    element: Option<&'a sm::Element>,
}

fn retain_static_node<'a>(
    node: &'a sm::Node,
    parent: Option<&'a str>,
    out: &mut BTreeMap<&'a str, StaticNodeInfo<'a>>,
) {
    let (kind, element) = match node {
        sm::Node::Element(element) => (StaticNodeKind::Element, Some(element)),
        sm::Node::Fragment(_)
        | sm::Node::Layer(_)
        | sm::Node::Instance(_)
        | sm::Node::Text(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Placeholder(_) => (StaticNodeKind::Other, None),
    };
    out.insert(
        node.id(),
        StaticNodeInfo {
            kind,
            parent,
            element,
        },
    );
    let id = node.id();
    match node {
        sm::Node::Element(element) => {
            for child in &element.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &layer.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &instance.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    retain_static_node(child, Some(id), out);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &list.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &function.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &create.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn collect_elements<'a>(node: &'a sm::Node, out: &mut Vec<&'a sm::Element>) {
    if let sm::Node::Element(element) = node {
        out.push(element);
    }
    match node {
        sm::Node::Element(element) => {
            for child in &element.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &layer.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &instance.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_elements(child, out);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &list.children {
                collect_elements(child, out);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &function.children {
                collect_elements(child, out);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &create.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn resolve_source_element<'a>(
    model: &'a sm::SourceModel,
    source: &ArtifactSource,
) -> Result<&'a sm::Element, String> {
    let mut matches = Vec::new();
    for component in &model.components {
        let mut elements = Vec::new();
        collect_elements(&component.root, &mut elements);
        matches.extend(elements.into_iter().filter(|element| {
            element.location.file == source.file
                && element.location.start == source.start
                && element.location.end == source.end
                && source.line.is_none_or(|line| element.location.line == line)
                && source
                    .column
                    .is_none_or(|column| element.location.column == column)
        }));
    }
    match matches.as_slice() {
        [element] => Ok(*element),
        [] => Err(format!(
            "build element mapping source {}:{}..{} does not match a source element",
            source.file, source.start, source.end
        )),
        _ => Err(format!(
            "build element mapping source {}:{}..{} matches multiple source elements",
            source.file, source.start, source.end
        )),
    }
}

fn static_element_chain<'a>(
    infos: &BTreeMap<&'a str, StaticNodeInfo<'a>>,
    root: &str,
    leaf: &'a str,
) -> Option<Vec<&'a str>> {
    let mut chain = vec![leaf];
    let mut current = leaf;
    while current != root {
        let info = infos.get(current)?;
        let parent = info.parent?;
        if infos.get(parent)?.kind != StaticNodeKind::Element {
            return None;
        }
        chain.push(parent);
        current = parent;
    }
    chain.reverse();
    Some(chain)
}

fn intrinsic_document_endpoint(element: &sm::Element) -> bool {
    element.module.is_none()
        && element
            .tag
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        && element
            .tag
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn inert_external_component(element: &sm::Element) -> bool {
    element.module.is_some()
        && element.package.is_none()
        && element.role.is_none()
        && element.role_provenance.is_none()
        && element.prop_sources.is_empty()
        && element.props.is_empty()
        && element.class_evidence.is_none()
        && element.style.is_empty()
        && element.unresolved_style.is_empty()
        && element.unmodeled_style.is_empty()
        && element.generated_text.is_none()
        && element.generated_boxes.is_none()
        && element.children.len() == 1
}

fn document_xpaths(document: &HtmlDocument) -> BTreeMap<String, usize> {
    fn child_paths(document: &HtmlDocument, index: usize, path: &str) -> Vec<(usize, String)> {
        let mut ordinals: BTreeMap<&str, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for child in &document.nodes[index].children {
            let Some(tag) = document.nodes[*child].tag() else {
                continue;
            };
            let ordinal = ordinals.entry(tag).or_insert(0);
            *ordinal += 1;
            out.push((*child, format!("{path}/{tag}[{ordinal}]")));
        }
        out
    }

    let mut out = BTreeMap::new();
    let Some((root, _)) = document
        .nodes
        .iter()
        .enumerate()
        .find(|(_, node)| matches!(node.kind, HtmlNodeKind::Document))
    else {
        return out;
    };
    let mut pending: Vec<(usize, String)> =
        child_paths(document, root, "").into_iter().rev().collect();
    while let Some((index, path)) = pending.pop() {
        out.insert(path.clone(), index);
        pending.extend(child_paths(document, index, &path).into_iter().rev());
    }
    out
}

fn document_parents(document: &HtmlDocument) -> BTreeMap<usize, usize> {
    let mut parents = BTreeMap::new();
    for (index, node) in document.nodes.iter().enumerate() {
        for child in &node.children {
            parents.insert(*child, index);
        }
    }
    parents
}

fn direct_document_xpath(parent: &str, child: &str) -> bool {
    child.len() > parent.len()
        && child.starts_with(parent)
        && child[parent.len()..].starts_with('/')
        && !child[parent.len() + 1..].contains('/')
}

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
