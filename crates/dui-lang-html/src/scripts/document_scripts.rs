//! Owns finding the scripts a document runs, with their source and order.

use crate::{
    dom::Dom,
    paths::{normalize_relative, project_relative, safe_project_path},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Clone)]
pub(super) struct ScriptInput {
    pub(super) project_path: String,
    pub(super) source: String,
    pub(super) defer: bool,
    pub(super) async_script: bool,
    pub(super) cutoff: usize,
    pub(super) location: m::Location,
}

pub(super) struct CollectedScripts {
    pub(super) inputs: Vec<ScriptInput>,
    pub(super) unproven: Option<String>,
}

pub(crate) fn script_type(attrs: &BTreeMap<String, Value>) -> bool {
    let Some(ty) = attrs.get("type").and_then(Value::as_str) else {
        return true;
    };
    let ty = ty.trim().to_ascii_lowercase();
    matches!(
        ty.as_str(),
        "" | "text/javascript"
            | "application/javascript"
            | "module"
            | "text/ecmascript"
            | "application/ecmascript"
    )
}

pub(super) fn collect_scripts(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> CollectedScripts {
    let mut out = Vec::new();
    let mut unproven = None;
    for node in &dom.nodes {
        if node.tag.as_deref() != Some("script") || !script_type(&node.attrs) {
            continue;
        }
        let defer = node.attrs.contains_key("defer")
            || node
                .attrs
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|ty| ty.trim().eq_ignore_ascii_case("module"));
        let async_script = node.attrs.contains_key("async");
        let mut source = None;
        let mut script_path = dom.path.clone();
        if let Some(src) = node.attrs.get("src").and_then(Value::as_str) {
            if let Some(relative) = normalize_relative(&dom.site_path, src) {
                script_path = project_relative(site_prefix, &relative);
                match safe_project_path(site_root, &relative)
                    .and_then(|path| fs::read_to_string(path).ok())
                {
                    Some(text) => source = Some(text),
                    None => {
                        unproven = Some(format!(
                            "local script `{src}` could not be resolved inside the project"
                        ));
                        diagnostics.push(m::Diagnostic {
                            code: "missing-script".into(),
                            message: format!(
                                "local script `{src}` could not be resolved inside the project"
                            ),
                            location: Some(node.location.clone()),
                        });
                    }
                }
            }
        } else if let Some((start, end)) = node.raw_text_range {
            source = Some(dom.src[start..end].to_owned());
        }
        let Some(source) = source else {
            continue;
        };
        if async_script {
            diagnostics.push(m::Diagnostic {
                code: "unbounded-async-script".into(),
                message: "async script execution order is not deterministic; its DOM effects stay unproven".into(),
                location: Some(node.location.clone()),
            });
        }
        out.push(ScriptInput {
            project_path: script_path,
            source,
            defer: defer || async_script,
            async_script,
            cutoff: if defer || async_script {
                usize::MAX
            } else {
                node.location.start as usize
            },
            location: node.location.clone(),
        });
    }
    out.sort_by_key(|script| script.location.start);
    CollectedScripts {
        inputs: out,
        unproven,
    }
}
