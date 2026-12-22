//! Owns the decision whether an executed tree may replace the mapped component root.

use super::{
    asset_prefix::valid_asset_prefix,
    component_proof::{
        MountProofTarget, conflicting_component_marker, entry_mount_proof,
        execution_tree_has_root_proof, intrinsic_dom_tag, location_end_line,
    },
    dialog,
    document_proof::{
        document_root_proof, execution_completed_without_fatal_error, static_document_root_proof,
        validate_static_document_execution,
    },
    routes::{bound_screens_for_url, settled_route_from_execution, settled_url_matches_route},
    shadow_evidence::validate_shadow_boundaries,
};
use dui_core::source_model::{Node, SourceModel};
use serde_json::{Value, json};
use std::path::Path;

pub(super) struct ExecutedTreeValidation {
    pub(super) static_document: bool,
    pub(super) allow_static_module_scripts: bool,
    pub(super) route_shell: bool,
}

pub(super) fn validate_executed_tree(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    project: Option<&Path>,
    base_url: &str,
    validation: ExecutedTreeValidation,
) -> Result<Option<Value>, String> {
    let ExecutedTreeValidation {
        static_document,
        allow_static_module_scripts,
        route_shell,
    } = validation;
    validate_shadow_boundaries(execution)?;
    if static_document {
        validate_static_document_execution(execution, allow_static_module_scripts)?;
    } else {
        if !execution_completed_without_fatal_error(execution) {
            let reason = execution
                .pointer("/moduleError/message")
                .and_then(Value::as_str)
                .unwrap_or("client module evaluation failed");
            return Err(format!("execution-failed: {reason}"));
        }
        let mount = execution
            .get("mount")
            .and_then(Value::as_object)
            .ok_or_else(|| "execution-output-invalid: missing client mount evidence".to_owned())?;
        let initial_markup_replaced = mount
            .get("initialShellMarkupReplaced")
            .and_then(Value::as_bool)
            == Some(true);
        let server_markup = mount.get("shellHasServerMarkup").and_then(Value::as_bool)
            == Some(true)
            && !initial_markup_replaced;
        if server_markup && mount.get("inlineScriptDataCount").and_then(Value::as_u64) == Some(0) {
            return Err(
                "execution-input-missing: the server-rendered shell has no serialized boot-data contract"
                    .to_owned(),
            );
        }
        if !server_markup && mount.get("clientMounted").and_then(Value::as_bool) != Some(true) {
            return Err(
                "execution-mount-unproven: the client produced no mounted body element or text mutation"
                    .to_owned(),
            );
        }
    }
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return Err(format!(
            "component {component} does not exist in the source model"
        ));
    };
    let is_placeholder_component = matches!(&component_model.root, Node::Placeholder(_));
    let (root_tag, proof_location) = match &component_model.root {
        Node::Element(root) => (intrinsic_dom_tag(root), &root.location),
        _ => (None, &component_model.location),
    };
    let end_line = location_end_line(project, proof_location);
    let tree = execution
        .get("tree")
        .ok_or_else(|| "execution output has no settled DOM tree".to_owned())?;
    let (requested_route, bound_screens) = bound_screens_for_url(model, component, base_url);
    let route_shell_proven = route_shell
        && settled_url_matches_route(execution, base_url)
        && execution.get("mount").is_some_and(|mount| {
            mount.get("shellHasServerMarkup").and_then(Value::as_bool) == Some(true)
                && mount
                    .get("initialShellMarkupReplaced")
                    .and_then(Value::as_bool)
                    != Some(true)
        })
        && !bound_screens.is_empty();
    if static_document {
        if let Some(prefix) = execution
            .pointer("/input/sitePrefix")
            .and_then(Value::as_str)
        {
            let route = execution
                .pointer("/routing/retainedMappedRoute")
                .and_then(Value::as_str);
            let mounted = url::Url::parse(base_url).ok();
            if !valid_asset_prefix(prefix)
                || execution["settledUrl"] != base_url
                || execution.pointer("/routing/documentBinding/matched") != Some(&Value::Bool(true))
                || execution.pointer("/routing/documentBinding/retainedBody")
                    != Some(&Value::Bool(true))
                || !route.is_some_and(|path| {
                    mounted.as_ref().is_some_and(|url| {
                        url.path().strip_prefix(prefix) == path.strip_prefix('/')
                    }) && model
                        .screens
                        .iter()
                        .any(|s| s.component == component && s.route.as_deref() == Some(path))
                })
            {
                return Err("execution-proof-missing: mounted static document did not retain its original body and address".into());
            }
        }
        if let Some(binding) = dialog::binding(model, component) {
            if static_document_root_proof(tree, Some("html"))
                && dialog::settled(execution, &binding).is_some()
                && execution["settledUrl"] == base_url
            {
                return Ok(None);
            }
            return Err(
                "execution-proof-missing: mapped trigger did not open its shipped dialog".into(),
            );
        }
        if static_document_root_proof(tree, root_tag) {
            return Ok(None);
        }
        return Err(
            "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance"
                .to_owned(),
        );
    }
    let document_proven = document_root_proof(
        execution,
        tree,
        model,
        component,
        proof_location,
        project,
        base_url,
    );
    if !document_proven && execution.pointer("/input/sitePrefix").is_some() {
        return Err("execution-proof-missing: the deployed document did not retain its mapped route and content".to_owned());
    }
    if route_shell_proven
        || document_proven
        || execution_tree_has_root_proof(
            tree,
            model,
            component,
            root_tag,
            proof_location,
            end_line,
            project,
        )
    {
        return Ok(None);
    }
    if is_placeholder_component
        && !bound_screens.is_empty()
        && !settled_url_matches_route(execution, base_url)
    {
        let expected = requested_route.as_deref().unwrap_or(base_url);
        let actual =
            settled_route_from_execution(execution).unwrap_or_else(|| "unknown".to_owned());
        return Err(format!(
            "execution-route-mismatch: requested route {expected} settled at {actual}"
        ));
    }
    let mounted = entry_mount_proof(
        execution,
        tree,
        model,
        &MountProofTarget {
            component_id: component,
            tag: root_tag,
            location: proof_location,
            end_line,
        },
        project,
        base_url,
    );
    if !mounted {
        return Err(
            "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance"
                .to_owned(),
        );
    }
    if is_placeholder_component {
        let Some(expected_route) = requested_route else {
            return Err(
                "execution-route-mismatch: requested URL does not identify a valid route"
                    .to_owned(),
            );
        };
        if bound_screens.is_empty() {
            return Err(format!(
                "execution-route-mismatch: route {expected_route} is not bound to component {component}"
            ));
        }
        let settled_route = settled_route_from_execution(execution);
        if !settled_url_matches_route(execution, base_url) {
            let actual = settled_route.as_deref().unwrap_or("unknown");
            return Err(format!(
                "execution-route-mismatch: requested route {expected_route} settled at {actual}"
            ));
        }
        if let Some(wrong_marker) = conflicting_component_marker(tree, model, component) {
            return Err(format!(
                "execution-route-mismatch: route {expected_route} rendered component marker {wrong_marker} instead of {component}"
            ));
        }
        let settled_url = execution
            .get("settledUrl")
            .and_then(Value::as_str)
            .or_else(|| execution.pointer("/location/href").and_then(Value::as_str))
            .unwrap_or(base_url);
        let observed_mode = execution
            .pointer("/routing/observedMode")
            .and_then(Value::as_str)
            .unwrap_or("unresolved");
        let routing_mode = if observed_mode == "hash" || observed_mode == "path" {
            observed_mode
        } else {
            "unresolved"
        };
        let pending_requests = execution
            .pointer("/network/pending")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or_default();
        return Ok(Some(json!({
            "kind": "executed-route",
            "component": component,
            "expectedRoute": expected_route,
            "requestedUrl": base_url,
            "settledRoute": settled_route.unwrap_or(expected_route),
            "settledUrl": settled_url,
            "routingMode": routing_mode,
            "routingEvidence": execution.get("routing").cloned().unwrap_or(Value::Null),
            "pendingRequests": pending_requests,
        })));
    }
    Ok(None)
}
