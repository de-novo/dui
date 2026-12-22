//! Owns asking the project's compiler about slot types.

use super::timing::log_map_timing;
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub(crate) fn semantic_memory_cap_bytes() -> u64 {
    std::env::var("DUI_TS_ORACLE_MEMORY_MB")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(1024)
        .saturating_mul(1024 * 1024)
}

pub(crate) fn semantic_timeout() -> Duration {
    Duration::from_millis(
        std::env::var("DUI_TS_ORACLE_TIMEOUT_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(120_000),
    )
}

fn semantic_tsconfig(project: &Path) -> PathBuf {
    if project.join("tsconfig.app.json").is_file() {
        project.join("tsconfig.app.json")
    } else {
        project.join("tsconfig.json")
    }
}

pub(crate) fn start_semantic_service(
    project: &Path,
) -> Option<Box<dyn dui_ports::TypeOracleSession>> {
    use dui_ports::TypeOracle;
    dui_lang_typescript::semantic_oracle::TypeScriptSemanticOracle
        .type_service(
            project,
            &semantic_tsconfig(project),
            semantic_memory_cap_bytes(),
            semantic_timeout(),
        )
        .ok()
        .flatten()
}

pub(crate) fn semantic_queries(model: &SourceModel, source_root: &Path) -> Vec<Value> {
    crate::source_inputs::semantic_type_queries(model)
        .into_iter()
        .map(|mut query| {
            if let Some(file) = query.get("file").and_then(Value::as_str) {
                let path = if Path::new(file).is_absolute() {
                    Path::new(file).to_path_buf()
                } else {
                    source_root.join(file)
                };
                query["file"] = json!(path.to_string_lossy().replace('\\', "/"));
            }
            query
        })
        .collect()
}

pub(crate) fn query_semantic_service(
    service: &mut Box<dyn dui_ports::TypeOracleSession>,
    queries: &[Value],
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<Option<Value>, String> {
    if queries.is_empty() {
        return Ok(None);
    }
    match service.health() {
        Ok(health) if health.ok => {}
        Ok(_) => return Err("compiler service reported unhealthy".into()),
        Err(reason) => return Err(reason),
    }
    let value = service.query_types(queries, changed_files, invalidate_all)?;
    if value.get("status").and_then(Value::as_str) == Some("ok") {
        Ok(Some(value))
    } else {
        Err(value
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("compiler service returned non-ok status")
            .to_owned())
    }
}

pub(crate) fn query_semantic_overlay_once(
    service: Option<Box<dyn dui_ports::TypeOracleSession>>,
    source_root: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, String> {
    let queries = semantic_queries(model, source_root);
    let Some(mut service) = service else {
        return Ok(None);
    };
    let query_started = std::time::Instant::now();
    let result = query_semantic_service(&mut service, &queries, &[], false);
    let answered = result
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .and_then(|value| value.get("inputTypes"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    log_map_timing(json!({
        "kind":"map-semantic",
        "queryMs":query_started.elapsed().as_secs_f64()*1000.0,
        "queries":queries.len(),
        "answered":answered,
    }));
    result
}

pub(crate) fn apply_semantic_overlay_with_service(
    service: Option<Box<dyn dui_ports::TypeOracleSession>>,
    source_root: &Path,
    model: &mut SourceModel,
) -> Option<Value> {
    let oracle = match query_semantic_overlay_once(service, source_root, model) {
        Ok(oracle) => oracle,
        Err(reason) => {
            model.diagnostics.push(dui_core::source_model::Diagnostic {
                code: "compiler-overlay-unavailable".into(),
                message: if reason.trim().is_empty() {
                    "compiler semantic overlay failed".into()
                } else {
                    reason
                },
                location: None,
            });
            None
        }
    };
    let overlay_started = std::time::Instant::now();
    if let Some(oracle) = &oracle {
        let overlay = dui_lang_typescript::semantic_overlay::apply_semantic_overlay(model, oracle);
        if overlay.typed_slots > 0 {
            eprintln!(
                "typescript semantic overlay: {} slot types, {} singleton values, {} item schemas",
                overlay.typed_slots, overlay.singleton_values, overlay.item_schemas
            );
        }
    }
    log_map_timing(json!({
        "kind":"map-overlay",
        "overlayMs":overlay_started.elapsed().as_secs_f64()*1000.0,
    }));
    oracle
}

#[cfg(test)]
mod tests {
    use super::{
        apply_semantic_overlay_with_service, query_semantic_service, semantic_memory_cap_bytes,
        start_semantic_service,
    };
    use crate::tsx_map::test_support::write_file;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    struct FailedHealthService;

    impl dui_ports::TypeOracleSession for FailedHealthService {
        fn query_types(&mut self, _: &[Value], _: &[PathBuf], _: bool) -> Result<Value, String> {
            Ok(json!({"status":"ok","inputTypes":[]}))
        }

        fn health(&mut self) -> Result<dui_ports::TypeOracleHealth, String> {
            Ok(dui_ports::TypeOracleHealth {
                ok: false,
                memory_bytes: 0,
                compiler: None,
                capabilities: Vec::new(),
            })
        }
    }

    #[test]
    fn unhealthy_semantic_service_falls_back_to_syntax_evidence() {
        let mut service: Box<dyn dui_ports::TypeOracleSession> = Box::new(FailedHealthService);
        let err = query_semantic_service(&mut service, &[json!({"id":"x"})], &[], false)
            .expect_err("unhealthy service must report failure reason");
        assert!(err.contains("unhealthy"), "unexpected reason: {err}");
    }

    struct StubObjectOverlayService;

    impl dui_ports::TypeOracleSession for StubObjectOverlayService {
        fn query_types(
            &mut self,
            queries: &[Value],
            _: &[PathBuf],
            _: bool,
        ) -> Result<Value, String> {
            let rows = queries
                .iter()
                .map(|query| {
                    let id = query["id"].as_str().unwrap_or_default();
                    json!({
                        "id": id,
                        "evidence": "checked",
                        "shape": {
                            "kind": "object",
                            "fields": [
                                {"name": "ready", "optional": false, "shape": {"kind": "boolean"}},
                                {"name": "label", "optional": true, "shape": {"kind": "string"}}
                            ]
                        }
                    })
                })
                .collect::<Vec<_>>();
            Ok(json!({"status": "ok", "inputTypes": rows}))
        }

        fn health(&mut self) -> Result<dui_ports::TypeOracleHealth, String> {
            Ok(dui_ports::TypeOracleHealth {
                ok: true,
                memory_bytes: 1024,
                compiler: Some("7.0.0".into()),
                capabilities: Vec::new(),
            })
        }
    }

    struct FailingMemoryCapService {
        fail_inspect: bool,
    }

    impl dui_ports::TypeOracleSession for FailingMemoryCapService {
        fn query_types(&mut self, _: &[Value], _: &[PathBuf], _: bool) -> Result<Value, String> {
            Err("compiler service memory cap exceeded: 1100000000 > 1073741824".into())
        }

        fn inspect_files(
            &mut self,
            requests: &[dui_ports::CompilerFileRequest],
            _: &[PathBuf],
            _: bool,
        ) -> Result<Vec<dui_ports::CompilerFileFacts>, String> {
            if self.fail_inspect {
                Err("compiler service memory cap exceeded: 1100000000 > 1073741824".into())
            } else {
                Ok(vec![
                    dui_ports::CompilerFileFacts::default();
                    requests.len()
                ])
            }
        }

        fn health(&mut self) -> Result<dui_ports::TypeOracleHealth, String> {
            Ok(dui_ports::TypeOracleHealth {
                ok: true,
                memory_bytes: 1024,
                compiler: Some("7.0.0".into()),
                capabilities: Vec::new(),
            })
        }
    }

    #[test]
    fn compiler_item_schema_survives_alongside_merged_duplicate_interface_and_loss_emits_diagnostic()
     {
        let dir = tempfile::tempdir().expect("tempdir");
        write_file(
            dir.path(),
            "model.ts",
            "export interface PanelConfig { title: string; }\nexport interface PanelConfig { title: string; compact: boolean; }\n",
        );
        write_file(
            dir.path(),
            "App.tsx",
            r#"import type { PanelConfig } from "./model";
declare function usePanelState(): { ready: boolean; label?: string };
export default function App(_props: { config?: PanelConfig }) {
  const panel = usePanelState();
  return <section>{panel.ready ? panel.label : "loading"}</section>;
}
"#,
        );
        let root = dir.path().canonicalize().expect("canonical root");
        let mut cache = dui_lang_typescript::ParseCache::for_source_root(&root, &root);
        let (base_model, _) = dui_lang_typescript::extract_incremental_watched_with_oracle(
            &root,
            Path::new("App.tsx"),
            &mut cache,
            true,
            None,
            &[],
            false,
        )
        .expect("extract");

        // Working semantic overlay keeps compiler-derived item schemas alongside merged interfaces.
        let mut with_overlay = base_model.clone();
        let oracle = apply_semantic_overlay_with_service(
            Some(Box::new(StubObjectOverlayService)),
            &root,
            &mut with_overlay,
        );
        assert!(oracle.is_some(), "expected compiler overlay response");
        dui_core::source_model::validate(&with_overlay).expect("valid merged + overlay model");
        let merged: Vec<_> = with_overlay
            .item_schemas
            .iter()
            .filter(|schema| schema.id == "model.ts#PanelConfig")
            .collect();
        assert_eq!(merged.len(), 1, "duplicate interface must merge into one");
        let merged_fields: Vec<&str> = merged[0]
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(merged_fields, vec!["title", "compact"]);
        let compiler_schemas: Vec<_> = with_overlay
            .item_schemas
            .iter()
            .filter(|schema| schema.id.starts_with("compiler:"))
            .collect();
        assert!(
            !compiler_schemas.is_empty(),
            "compiler-derived item schema must survive alongside merged duplicate interface"
        );
        assert!(
            !with_overlay
                .diagnostics
                .iter()
                .any(|diag| diag.code == "compiler-overlay-unavailable"),
            "unexpected overlay failure diagnostic: {:?}",
            with_overlay.diagnostics
        );

        // Failing semantic overlay must emit an explicit diagnostic instead of dropping silently.
        let mut failed_overlay = base_model;
        let failed = apply_semantic_overlay_with_service(
            Some(Box::new(FailingMemoryCapService {
                fail_inspect: false,
            })),
            &root,
            &mut failed_overlay,
        );
        assert!(failed.is_none());
        assert!(
            !failed_overlay
                .item_schemas
                .iter()
                .any(|schema| schema.id.starts_with("compiler:")),
            "failed overlay must not invent compiler schemas"
        );
        assert!(
            failed_overlay.diagnostics.iter().any(|diag| {
                diag.code == "compiler-overlay-unavailable"
                    && diag.message.contains("memory cap exceeded")
            }),
            "expected explicit compiler-overlay-unavailable diagnostic, got {:?}",
            failed_overlay.diagnostics
        );

        // Failing inspect_files during extraction must also emit an explicit diagnostic.
        let mut failing_inspect = FailingMemoryCapService { fail_inspect: true };
        let mut inspect_cache = dui_lang_typescript::ParseCache::for_source_root(&root, &root);
        let (inspect_failed_model, _) =
            dui_lang_typescript::extract_incremental_watched_with_oracle(
                &root,
                Path::new("App.tsx"),
                &mut inspect_cache,
                true,
                Some(&mut failing_inspect),
                &[],
                false,
            )
            .expect("extract falls back non-fatally");
        assert!(
            inspect_failed_model.diagnostics.iter().any(|diag| {
                diag.code == "compiler-oracle-unavailable"
                    && diag.message.contains("memory cap exceeded")
            }),
            "expected explicit compiler-oracle-unavailable diagnostic, got {:?}",
            inspect_failed_model.diagnostics
        );
    }

    #[test]
    fn semantic_memory_cap_defaults_to_one_gibibyte_and_keeps_override() {
        let key = "DUI_TS_ORACLE_MEMORY_MB";
        let previous = std::env::var_os(key);
        unsafe {
            std::env::remove_var(key);
        }
        assert_eq!(semantic_memory_cap_bytes(), 1024 * 1024 * 1024);
        unsafe {
            std::env::set_var(key, "768");
        }
        assert_eq!(semantic_memory_cap_bytes(), 768 * 1024 * 1024);
        if let Some(previous) = previous {
            unsafe {
                std::env::set_var(key, previous);
            }
        } else {
            unsafe {
                std::env::remove_var(key);
            }
        }
    }

    #[test]
    fn missing_project_compiler_is_unavailable_not_a_map_error() {
        let dir = tempfile::tempdir().expect("project");
        assert!(start_semantic_service(dir.path()).is_none());
    }
}
