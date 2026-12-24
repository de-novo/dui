//! Validates the element mapping of a route document and turns it into model evidence.

use super::{
    emitted_document::EmittedDocument,
    hash_file,
    mapping_artifact::{Artifact, ArtifactInput, ArtifactProof},
    project_relative, sha256_hex,
    source_elements::{
        StaticNodes, inert_external_component, intrinsic_document_endpoint, resolve_source_element,
        static_element_chain, static_nodes,
    },
};
use dui_core::source_model as sm;
use std::{collections::BTreeSet, fs, path::Path};

pub(super) const ARTIFACT_MAX_BYTES: u64 = 1024 * 1024;
const ARTIFACT_MAX_PROOFS: usize = 256;

/// Validate one build-produced element-mapping artifact for a staged route shell and convert
/// it to model evidence. The returned digest binds the exact artifact bytes subsequently copied
/// into the archive. Errors are evidence-boundary failures, not project failures.
pub(crate) fn validate_shell_artifact(
    project: &Path,
    app: &Path,
    model: &sm::SourceModel,
    route: &str,
    shell_html: &Path,
    artifact: &Path,
) -> Result<(Vec<sm::DocumentAncestryProof>, String), String> {
    let (artifact, mapping_sha256) = read_artifact(artifact)?;
    let html = matching_document(&artifact, project, app, model, shell_html)?;
    let shell = Shell {
        mapping_sha256: &mapping_sha256,
        document: EmittedDocument::parse(&html)?,
        components: model
            .components
            .iter()
            .map(|component| (component, static_nodes(component)))
            .collect(),
        moving_nodes: moving_nodes(model),
        artifact: &artifact,
        model,
    };
    let mut proofs = artifact
        .proofs
        .iter()
        .filter(|proof| proof.route == route)
        .map(|proof| shell.convert(proof))
        .collect::<Result<Vec<_>, _>>()?;
    if proofs.is_empty() {
        return Err(format!(
            "document ancestry mapping has no proof for route {route} in this emitted document"
        ));
    }
    fn endpoints(proof: &sm::DocumentAncestryProof) -> [&String; 3] {
        [&proof.route, &proof.parent.element, &proof.child.element]
    }
    proofs.sort_by(|left, right| endpoints(left).cmp(&endpoints(right)));
    if proofs
        .windows(2)
        .any(|pair| endpoints(&pair[0]) == endpoints(&pair[1]))
    {
        return Err("document ancestry mapping contains duplicate endpoint evidence".into());
    }
    Ok((proofs, mapping_sha256))
}

fn read_artifact(path: &Path) -> Result<(Artifact, String), String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > ARTIFACT_MAX_BYTES {
        return Err("document ancestry mapping is missing or exceeds the bounded size".into());
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let artifact: Artifact = serde_json::from_slice(&bytes)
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
    Ok((artifact, sha256_hex(&bytes)))
}

/// The text of the route document, when the mapping is about exactly this application, output,
/// build and extraction input.
fn matching_document(
    artifact: &Artifact,
    project: &Path,
    app: &Path,
    model: &sm::SourceModel,
    shell_html: &Path,
) -> Result<String, String> {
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
    let html = fs::read(shell_html).map_err(|error| error.to_string())?;
    if artifact.build.output.sha256 != sha256_hex(&html) {
        return Err("document ancestry mapping does not match the emitted document bytes".into());
    }
    let Some(build_id_sha256) = hash_file(&app.join(".next/BUILD_ID"), 1024 * 1024) else {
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
    String::from_utf8(html).map_err(|_| "route document is not UTF-8 HTML".to_owned())
}

fn exact_inputs_match(model: &sm::SourceModel, inputs: &[ArtifactInput]) -> bool {
    model.files.len() == inputs.len()
        && model
            .files
            .iter()
            .zip(inputs)
            .all(|(file, input)| file.path == input.path && file.sha256 == input.sha256)
}

/// Nodes that an edge, a motion or an animation refers to.
fn moving_nodes(model: &sm::SourceModel) -> BTreeSet<&str> {
    let edges = model.edges.iter().map(|edge| edge.from.as_str());
    let motions = model.motion.iter().map(|motion| motion.target.as_str());
    let animations = model.animations.iter().map(|each| each.target.as_str());
    edges.chain(motions).chain(animations).collect()
}

/// A route document with the mapping and the model that its proofs are checked against.
struct Shell<'a> {
    artifact: &'a Artifact,
    mapping_sha256: &'a str,
    model: &'a sm::SourceModel,
    document: EmittedDocument,
    components: Vec<(&'a sm::Component, StaticNodes<'a>)>,
    moving_nodes: BTreeSet<&'a str>,
}

impl Shell<'_> {
    fn convert(&self, proof: &ArtifactProof) -> Result<sm::DocumentAncestryProof, String> {
        if proof.initial_state.is_empty() {
            return Err("document ancestry proof has no initial-state scope".into());
        }
        let (parent_document, child_document) = self.document.direct_edge(proof)?;
        let parent = resolve_source_element(self.model, &proof.parent.source)?;
        let child = resolve_source_element(self.model, &proof.child.source)?;
        if !intrinsic_document_endpoint(parent) || !intrinsic_document_endpoint(child) {
            return Err("document ancestry endpoints must resolve to intrinsic elements".into());
        }
        if self.document.tag(parent_document) != Some(parent.tag.as_str())
            || self.document.tag(child_document) != Some(child.tag.as_str())
        {
            return Err(
                "document ancestry endpoint tags differ between source and document".into(),
            );
        }
        let path = self.source_path(parent, child)?;
        let build = &self.artifact.build;
        Ok(sm::DocumentAncestryProof {
            identity: sm::DocumentAncestryIdentity::BuildElementMapping,
            app: self.artifact.app.clone(),
            route: proof.route.clone(),
            initial_state: proof.initial_state.clone(),
            output: build.output.path.clone(),
            document_sha256: build.output.sha256.clone(),
            build: sm::DocumentAncestryBuild {
                id_sha256: build.id_sha256.clone(),
                mapping_sha256: self.mapping_sha256.to_owned(),
                inputs: build
                    .inputs
                    .iter()
                    .map(|input| sm::DocumentAncestryBuildInput {
                        path: input.path.clone(),
                        sha256: input.sha256.clone(),
                    })
                    .collect(),
            },
            parent: sm::DocumentAncestryEndpoint {
                element: parent.id.clone(),
                document: proof.parent.document.clone(),
            },
            child: sm::DocumentAncestryEndpoint {
                element: child.id.clone(),
                document: proof.child.document.clone(),
            },
            source_instance_path: path.iter().map(|id| (*id).to_owned()).collect(),
            document_path: proof.document_path.clone(),
        })
    }

    /// The elements from the component's root to the child. Between the parent and the child
    /// only components may stand that add no element and have no effect.
    fn source_path<'b>(
        &'b self,
        parent: &sm::Element,
        child: &'b sm::Element,
    ) -> Result<Vec<&'b str>, String> {
        let (component, nodes) = self.owner(parent, child)?;
        let Some(path) = static_element_chain(nodes, component.root.id(), &child.id) else {
            return Err(
                "document ancestry child has no statically present element-only source path".into(),
            );
        };
        let Some(parent_index) = path.iter().position(|id| *id == parent.id) else {
            return Err(
                "document ancestry parent is outside the child's static source path".into(),
            );
        };
        let Some((_, between)) = path[parent_index + 1..].split_last() else {
            return Err("document ancestry parent must precede the child".into());
        };
        for id in between {
            let Some(element) = nodes.get(id).and_then(|node| node.element) else {
                return Err("document ancestry source path contains a non-element boundary".into());
            };
            if !inert_external_component(element) {
                return Err(
                    "document ancestry crosses an intrinsic wrapper or effectful component boundary"
                        .into(),
                );
            }
            if self.moving_nodes.contains(id) {
                return Err(
                    "document ancestry crosses a boundary with edge or motion semantics".into(),
                );
            }
        }
        Ok(path)
    }

    /// The one component that contains both elements.
    fn owner(
        &self,
        parent: &sm::Element,
        child: &sm::Element,
    ) -> Result<&(&sm::Component, StaticNodes<'_>), String> {
        let has = |nodes: &StaticNodes<'_>, element: &sm::Element| {
            nodes.contains_key(element.id.as_str())
        };
        let mut owners = self
            .components
            .iter()
            .filter(|(_, nodes)| has(nodes, parent) || has(nodes, child));
        let Some(owner) = owners.next() else {
            return Err(
                "document ancestry endpoints do not belong to the component library".into(),
            );
        };
        if owners.next().is_some() {
            return Err("document ancestry endpoints span component definitions".into());
        }
        if !has(&owner.1, parent) || !has(&owner.1, child) {
            return Err(
                "document ancestry endpoints must belong to one component definition".into(),
            );
        }
        Ok(owner)
    }
}
