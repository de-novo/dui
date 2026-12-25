//! Owns the answers derived for the requests that a run made.

use super::shape_values::{object_shape_value, scalar_shape_value};
use super::{GraphqlProofMap, ObservedGraphqlRequest, ObservedRequest};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn normalized_absolute_url(url: &str) -> Option<String> {
    let mut parsed = url::Url::parse(url).ok()?;
    parsed.set_fragment(None);
    Some(parsed.to_string())
}

fn compiler_url_matches_request(compiler_url: &str, request: &ObservedRequest) -> bool {
    if let Some(absolute) = normalized_absolute_url(compiler_url) {
        return absolute == request.absolute_url;
    }
    if !request.same_origin {
        return false;
    }
    let key = compiler_url.split('#').next().unwrap_or(compiler_url);
    key == request.url
}

fn response_body_from_shape(shape: &Value) -> Option<Value> {
    object_shape_value(shape, 0, 0).or_else(|| scalar_shape_value(shape))
}

fn unproven_request_reason(request: &ObservedRequest, detail: impl AsRef<str>) -> String {
    format!(
        "{} {}: response-shape-unproven: {}",
        request.method,
        request.url,
        detail.as_ref()
    )
}

#[derive(Clone)]
struct CompilerProof {
    shape: Value,
    body: Value,
    provenance: String,
}

#[derive(Default)]
struct CompilerProofGroup {
    proofs: Vec<CompilerProof>,
    deficient: Vec<String>,
}

impl CompilerProofGroup {
    /// Adds what one fetch of the source proves about the response, or why it proves nothing.
    fn add(&mut self, read: &dui_core::source_model::FetchRead) {
        let at = format!("{}:{}", read.location.file, read.location.line);
        let Some(shape) = read.response_shape.as_ref() else {
            self.deficient.push(format!(
                "fetch JSON body consumer type is not proven at {at}"
            ));
            return;
        };
        let Some(body) = response_body_from_shape(shape) else {
            self.deficient.push(format!(
                "fetch JSON body type cannot produce deterministic data at {at}"
            ));
            return;
        };
        if !self.proofs.iter().any(|existing| existing.shape == *shape) {
            self.proofs.push(CompilerProof {
                shape: shape.clone(),
                body,
                provenance: format!("mock: compiler fetch JSON body type at {at}"),
            });
        }
    }
}

struct ResponseVariant {
    method: String,
    graphql: Option<ObservedGraphqlRequest>,
    body: Value,
    provenance: String,
}

impl ResponseVariant {
    fn entry(&self) -> Value {
        let mut request = Map::new();
        request.insert("method".into(), json!(self.method));
        if let Some(graphql) = &self.graphql {
            request.insert(
                "graphql".into(),
                json!({
                    "query": graphql.query,
                    "operationName": graphql.operation_name,
                }),
            );
        }
        json!({
            "body": self.body,
            "contentType": "application/json",
            "provenance": self.provenance,
            "request": Value::Object(request),
        })
    }
}

fn insert_response_variant(
    variants: &mut BTreeMap<String, Vec<ResponseVariant>>,
    key: &str,
    variant: ResponseVariant,
) {
    let rows = variants.entry(key.to_owned()).or_default();
    if rows
        .iter()
        .any(|existing| existing.method == variant.method && existing.graphql == variant.graphql)
    {
        return;
    }
    rows.push(variant);
}

fn compiler_proof_groups(
    model: &SourceModel,
    observed_requests: &[ObservedRequest],
) -> BTreeMap<(String, String), CompilerProofGroup> {
    let mut groups = BTreeMap::<(String, String), CompilerProofGroup>::new();
    for read in &model.fetch_reads {
        let Some(compiler_url) = read.url.as_deref() else {
            continue;
        };
        let method = read.method.as_deref().unwrap_or("GET").to_ascii_uppercase();
        for request in observed_requests.iter().filter(|request| {
            request.method.eq_ignore_ascii_case(&method)
                && compiler_url_matches_request(compiler_url, request)
        }) {
            groups
                .entry((request.url.clone(), method.clone()))
                .or_default()
                .add(read);
        }
    }
    groups
}

/// The answers proven so far for the observed requests.
struct ResponseDerivation<'a> {
    requests: &'a [ObservedRequest],
    graphql_proofs: &'a GraphqlProofMap,
    variants: BTreeMap<String, Vec<ResponseVariant>>,
    answered: BTreeSet<usize>,
    /// A deficient or conflicting compiler fact is not a verdict of its own: the same request
    /// can still carry a valid GraphQL proof. These details are reported only when no proof
    /// of either kind answers the request.
    compiler_failures: BTreeMap<usize, String>,
}

impl ResponseDerivation<'_> {
    fn answer_by_compiler(&mut self, url: &str, method: &str, mut group: CompilerProofGroup) {
        let matching = self
            .requests
            .iter()
            .enumerate()
            .filter(|(_, request)| {
                request.url == url && request.method.eq_ignore_ascii_case(method)
            })
            .map(|(index, _)| index);
        if group.proofs.len() > 1 {
            let detail = "conflicting compiler-proven response shapes".to_owned();
            self.compiler_failures
                .extend(matching.map(|index| (index, detail.clone())));
        } else if let Some(proof) = group.proofs.pop() {
            self.answered.extend(matching);
            insert_response_variant(
                &mut self.variants,
                url,
                ResponseVariant {
                    method: method.to_owned(),
                    graphql: None,
                    body: proof.body,
                    provenance: proof.provenance,
                },
            );
        } else {
            let detail = group
                .deficient
                .into_iter()
                .next()
                .unwrap_or_else(|| "no compiler-proven typed fetch response".to_owned());
            self.compiler_failures
                .extend(matching.map(|index| (index, detail.clone())));
        }
    }

    /// Answer a request no compiler fact answered, or say why it stays open.
    fn answer_open_request(&mut self, index: usize) -> Result<(), String> {
        let request = &self.requests[index];
        let Some(graphql) = request.graphql.as_ref() else {
            return Err(self.compiler_failures.remove(&index).unwrap_or_else(|| {
                match request.graphql_body.as_deref() {
                    Some(evidence) => format!(
                        "no compiler-proven typed fetch response; the observed body is not a valid GraphQL operation document ({evidence})"
                    ),
                    None => "no compiler-proven typed fetch response or GraphQL operation document proof"
                        .to_owned(),
                }
            }));
        };
        let proof = self
            .graphql_proofs
            .get(&(request.method.clone(), graphql.clone()))
            .ok_or("GraphQL response shape proof was not evaluated")?
            .as_ref()
            .map_err(|reason| format!("GraphQL response shape is unproven: {reason}"))?;
        let body = response_body_from_shape(&proof.shape)
            .ok_or("GraphQL response shape cannot produce deterministic data")?;
        insert_response_variant(
            &mut self.variants,
            &request.url,
            ResponseVariant {
                method: request.method.clone(),
                graphql: Some(graphql.clone()),
                body,
                provenance: format!(
                    "mock: GraphQL operation response shape validated against {} schema at {}",
                    proof.schema_kind, proof.schema_path
                ),
            },
        );
        Ok(())
    }

    /// The answers by URL, and where each came from.
    fn resources(self) -> (BTreeMap<String, Value>, BTreeMap<String, String>) {
        let mut resources = BTreeMap::new();
        let mut provenance = BTreeMap::new();
        for (url, rows) in self.variants {
            let texts = rows
                .iter()
                .map(|row| row.provenance.as_str())
                .collect::<BTreeSet<_>>();
            provenance.insert(
                url.clone(),
                texts.into_iter().collect::<Vec<_>>().join("; "),
            );
            let entry = match rows.as_slice() {
                [row] => row.entry(),
                rows => Value::Array(rows.iter().map(ResponseVariant::entry).collect()),
            };
            resources.insert(url, entry);
        }
        (resources, provenance)
    }
}

/// Derive response bodies only for requests observed during execution and only when a
/// response-body shape is proven. A compiler fetch fact proves a shape by observed method
/// and URL, including non-GET and cross-origin requests. A GraphQL proof applies only to
/// the exact observed operation document. Unobserved facts never create traffic answers;
/// observed requests without one proven shape stay pending and are reported unresolved.
pub fn derive_response_mocks(
    model: &SourceModel,
    observed_requests: &[ObservedRequest],
    graphql_proofs: &GraphqlProofMap,
) -> (
    BTreeMap<String, Value>,
    BTreeMap<String, String>,
    Vec<String>,
) {
    let mut derivation = ResponseDerivation {
        requests: observed_requests,
        graphql_proofs,
        variants: BTreeMap::new(),
        answered: BTreeSet::new(),
        compiler_failures: BTreeMap::new(),
    };
    for ((url, method), group) in compiler_proof_groups(model, observed_requests) {
        derivation.answer_by_compiler(&url, &method, group);
    }
    let mut unresolved = BTreeSet::new();
    for (index, request) in observed_requests.iter().enumerate() {
        if !derivation.answered.contains(&index)
            && let Err(detail) = derivation.answer_open_request(index)
        {
            unresolved.insert(unproven_request_reason(request, detail));
        }
    }
    let (resources, provenance) = derivation.resources();
    (resources, provenance, unresolved.into_iter().collect())
}
