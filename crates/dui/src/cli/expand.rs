//! Owns the `expand` command.

mod all_screens;
mod arguments;
mod explore;
mod follow;
mod moments;
mod output;
mod selection;

use crate::{
    archive_text,
    browserless_expand::{self, PrepareModelRequest, PreparedExpansion},
    document_ancestry, os_language,
    ports::{Reply, failure},
    source_inputs,
};
use all_screens::expand_all_screens;
use arguments::ExpandArguments;
use dui_core::source_model::SourceModel;
use dui_expand::{ExpandOptions, Viewport};
use output::{ExecutionOutcome, ExpansionOutput, failed_execution_summary};
use selection::{read_inputs, select_component, select_environment};
use serde_json::{Value, json};
use sha2::Digest;
use std::{ffi::OsString, fs, path::Path};

pub(super) fn expand_command(tail: &[OsString]) -> Reply {
    if tail.first().is_some_and(|arg| arg == "--all-screens") {
        expand_all_screens(tail)
    } else {
        expand_command_with_os_language(tail, os_language::preferred_language)
    }
}

fn expand_command_with_os_language(
    tail: &[OsString],
    os_language: impl FnOnce() -> Option<String>,
) -> Reply {
    let (model_path, arguments) = ExpandArguments::parse(tail)?;
    if arguments.explore && arguments.follow {
        return explore::refresh::watch(tail, os_language());
    }
    expand_once(model_path, arguments, os_language, None)
}

fn expand_once(
    model_path: &Path,
    mut arguments: ExpandArguments<'_>,
    os_language: impl FnOnce() -> Option<String>,
    refresh: Option<&mut explore::refresh::Session>,
) -> Reply {
    let model_bytes = fs::read(model_path).map_err(|e| failure(2, &e.to_string()))?;
    let mut model: SourceModel =
        serde_json::from_slice(&model_bytes).map_err(|e| failure(2, &e.to_string()))?;
    let component = select_component(&model, &mut arguments)?;
    let inputs = read_inputs(arguments.inputs, model_path)?;
    document_ancestry::verify_archived_proofs(
        &mut model,
        model_path.parent().unwrap_or_else(|| Path::new(".")),
        inputs.as_ref(),
    );
    let inputs = source_inputs::with_generated_state(inputs, arguments.state.as_deref());
    let mut values = source_inputs::selected_values(inputs.as_ref(), arguments.state.as_deref())
        .map_err(|reason| failure(2, &reason))?;
    select_environment(&model, &mut values, &mut arguments, os_language);
    arguments.execute.language = values.environment.language.clone();
    let page = follow::open_page(&mut arguments)?;
    let options = expand_options(component, values, &arguments);
    let is_executed = arguments.execute.enabled;
    let model_sha256 = is_executed.then(|| format!("{:x}", sha2::Sha256::digest(&model_bytes)));
    drop(model_bytes);
    let request = PrepareModelRequest {
        model_path,
        component: &options.component,
        inputs: inputs.as_ref(),
        state: arguments.state.as_deref(),
        width: arguments.width,
        height: arguments.height,
        model_sha256: model_sha256.as_deref(),
        options: &arguments.execute,
        expand_options: is_executed.then_some(&options),
    };
    if arguments.explore {
        return explore::run(&model, &request, &arguments, refresh);
    }
    if let (Some(path), Some(id)) = (arguments.replay, arguments.replay_id) {
        return explore::restore::run(&model, &request, &arguments, path, id);
    }
    if arguments.follow && page.is_some() {
        return follow::follow(&model, &request, &arguments);
    }
    let mut preparation = browserless_expand::prepare_model(&model, &request)?;
    // Offline proof collection needs the execution evidence, never the
    // substitute model. Leave existing outputs untouched on rejection.
    if arguments.omit_static_fallback
        && let Some(reason) = preparation.failure.as_deref()
    {
        return Ok(json!({
            "status": "execution-failed",
            "component": options.component,
            "output": null,
            "execution": failed_execution_summary(reason, preparation.evidence.as_ref(), "omitted"),
        }));
    }
    let mut frames = Vec::new();
    let prepared = if arguments.frame.is_set() {
        let mut options = options.clone();
        options.settled_execution = is_executed && preparation.failure.is_none();
        frames = moments::expand(
            (model_path, &preparation.model),
            &options,
            inputs.as_ref(),
            &arguments.frame,
        )?;
        None
    } else if let Some(prepared) = preparation.expanded.take() {
        Some(prepared)
    } else {
        Some(expand_statically(model_path, &preparation.model, &options)?)
    };
    let execution = ExecutionOutcome {
        enabled: is_executed,
        failure: preparation.failure,
        evidence: preparation.evidence,
        runtime_fonts: preparation.runtime_fonts,
    };
    // Static and cached preparations borrow the input until expansion.
    drop(preparation.model);
    drop(model);
    let Some(prepared) = prepared else {
        return moments::write(
            frames,
            &options.component,
            model_path,
            &arguments,
            &execution,
        );
    };
    ExpansionOutput::new(prepared, &arguments)?.write(
        &options.component,
        model_path,
        (arguments.out, &arguments),
        &execution,
    )
}

fn expand_options(
    component: String,
    values: dui_expand::InputValues,
    arguments: &ExpandArguments<'_>,
) -> ExpandOptions {
    ExpandOptions {
        component,
        values,
        viewport: arguments.width.map(|width| Viewport {
            width,
            height: arguments.height,
            // --font-size overrides the document basis, not the initial
            // size used to resolve the root element's own declaration.
            initial_font_size: 16.0,
            color_scheme: None,
            media: arguments.execute.media,
        }),
        root_font_size: arguments.font_size,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    }
}

fn expand_statically(
    model_path: &Path,
    model: &SourceModel,
    options: &ExpandOptions,
) -> Result<PreparedExpansion, (u8, Value)> {
    let mut fonts = archive_text::FontSession::executing(model_path);
    let expansion =
        browserless_expand::expand_container_query_fixed_point(&mut fonts, model, options)
            .map_err(|e| failure(3, &e.to_string()))?;
    Ok(PreparedExpansion::Expanded(Box::new(expansion.expanded)))
}

#[cfg(test)]
mod tests {
    use crate::cli::run_with;
    use std::path::Path;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        std::fs::write(file, text).expect(path);
    }

    #[test]
    fn consuming_expansion_preserves_derived_json_for_mixed_trees() {
        use dui_core::source_model::{Fragment, Node};
        let dir = tempfile::tempdir().expect("fixture");
        write(
            dir.path(),
            "src/App.tsx",
            r#"
            export function Aside() { return <aside />; }
            export default function Screen() {
                return <main><section><strong>Content</strong></section><hr /></main>;
            }
        "#,
        );
        let mut model =
            dui_lang_typescript::extract_with_css(dir.path(), Path::new("src/App.tsx"), None)
                .expect("extract");
        assert!(model.components.len() >= 2);
        let location = model.components[0].location.clone();
        let empty = Node::Fragment(Fragment {
            provides: None,
            id: "empty".into(),
            children: vec![],
            location: location.clone(),
        });
        let original = model.components[0].root.clone();
        model.components[0].root = Node::Fragment(Fragment {
            provides: None,
            id: "outer".into(),
            children: vec![original, empty],
            location,
        });
        let expected = serde_json::to_value(&model).expect("derived");
        let stream = crate::expanded_json::Document::new(model).expect("stream");
        let actual = serde_json::to_value(&stream).expect("consuming");
        assert_eq!(
            serde_json::to_vec_pretty(&stream).expect("stream bytes"),
            serde_json::to_vec_pretty(&expected).expect("original bytes")
        );
        assert_eq!(actual, expected);
        assert_eq!(
            actual["components"][0]["root"]["children"][1]["children"],
            serde_json::json!([])
        );
    }

    #[test]
    fn cascade_report_is_opt_in_and_does_not_change_expand_output() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        write(
            dir.path(),
            "src/App.tsx",
            r#"
export default function Screen({flag}: any) {
  return <div className={flag ? "fixed" : "fixed tint"}>Copy</div>;
}
"#,
        );
        write(
            dir.path(),
            "built.css",
            ".fixed { position: fixed; }
.tint { color: rgb(1, 2, 3); }
",
        );
        let model = dui_lang_typescript::extract_with_css(
            dir.path(),
            Path::new("src/App.tsx"),
            Some(Path::new("built.css")),
        )
        .expect("extract");
        let component = model.components[0].id.clone();
        let model_path = dir.path().join("model.json");
        std::fs::write(&model_path, model.to_json().expect("model json")).expect("write model");
        let out = dir.path().join("expanded.json");
        let report = dir.path().join("cascade-report.json");
        let args = |extra: &[&str]| {
            let mut args = vec![
                "expand".into(),
                model_path.clone().into_os_string(),
                "--component".into(),
                component.clone().into(),
                "--width".into(),
                "1440".into(),
                "--height".into(),
                "920".into(),
                "--out".into(),
                out.clone().into_os_string(),
            ];
            args.extend(extra.iter().map(std::ffi::OsString::from));
            args
        };
        let before = run_with(args(&[])).expect("expand without report");
        let bytes = std::fs::read(&out).expect("streamed model");
        let mut stdout_args = args(&[]);
        stdout_args.truncate(stdout_args.len() - 2);
        let stdout = run_with(stdout_args).expect("expand to stdout");
        assert_eq!(
            stdout["__rawStdout"]
                .as_str()
                .expect("raw model")
                .as_bytes(),
            bytes
        );
        assert!(!report.exists());
        let after = run_with(args(&[
            "--cascade-report",
            report.to_str().expect("report path"),
        ]))
        .expect("expand with report");
        assert_eq!(before, after, "the opt-in report must not change stdout");
        assert_eq!(std::fs::read(&out).expect("model with report"), bytes);
        let report_json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&report).expect("cascade report"))
                .expect("report json");
        let original_report = std::fs::read(&report).expect("cascade");
        std::fs::remove_file(&report).expect("clear cascade");
        let compact = run_with(args(&[
            "--omit-expansion-report",
            "--cascade-report",
            report.to_str().expect("report path"),
        ]))
        .expect("compact model with cascade");
        assert!(compact.get("report").is_none());
        assert_eq!(std::fs::read(&out).expect("compact model"), bytes);
        assert_eq!(
            std::fs::read(&report).expect("compact cascade"),
            original_report
        );
        let rows = report_json["rows"].as_array().expect("rows");
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| {
            row["nodeId"].is_string()
                && row["property"].is_string()
                && row["cssProperty"].is_string()
                && row["outcome"].is_string()
        }));
    }

    #[test]
    fn expansion_cli_copies_archived_assets_and_rejects_digest_mismatch() {
        use sha2::{Digest, Sha256};

        let location =
            serde_json::json!({"file":"index.html","line":1,"column":1,"start":0,"end":1});
        let png = {
            let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
            bytes.extend_from_slice(&13u32.to_be_bytes());
            bytes.extend_from_slice(b"IHDR");
            bytes.extend_from_slice(&29u32.to_be_bytes());
            bytes.extend_from_slice(&17u32.to_be_bytes());
            bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
            bytes.extend_from_slice(&0u32.to_be_bytes());
            bytes
        };
        for valid in [true, false] {
            let dir = tempfile::tempdir().expect("temporary fixture");
            let archive = dir.path().join("archive");
            std::fs::create_dir_all(&archive).expect("archive");
            let digest = if valid {
                format!("{:x}", Sha256::digest(&png))
            } else {
                "0".repeat(64)
            };
            let asset = format!("asset-{digest}.png");
            std::fs::write(archive.join(&asset), &png).expect("asset");
            let model = serde_json::json!({
                "schemaVersion":1,
                "extractor":{"name":"test","version":"0"},
                "files":[{"path":"index.html","language":"html","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
                "components":[{
                    "id":"root",
                    "name":"root",
                    "location":location,
                    "root":{
                        "kind":"element",
                        "id":"root@0",
                        "tag":"img",
                        "props":{"assetSrc":{"kind":"literal","value":asset}},
                        "children":[],
                        "location":location
                    }
                }]
            });
            let model_path = archive.join("source-model.json");
            std::fs::write(&model_path, serde_json::to_vec(&model).expect("model"))
                .expect("write model");
            let out = dir.path().join("out").join("expanded.json");
            let reply = run_with(vec![
                "expand".into(),
                model_path.into_os_string(),
                "--component".into(),
                "root".into(),
                "--out".into(),
                out.clone().into_os_string(),
            ])
            .expect("expand");
            let expanded: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&out).expect("expanded")).expect("json");
            let props = &expanded["components"][0]["root"]["props"];
            if valid {
                assert_eq!(props["assetSrc"]["value"], asset);
                assert_eq!(props["intrinsicWidth"]["value"], 29);
                assert_eq!(props["intrinsicHeight"]["value"], 17);
                assert_eq!(
                    std::fs::read(out.parent().expect("out dir").join(&asset)).expect("copied"),
                    png
                );
                assert_eq!(reply["materializedImages"]["linked"], 1);
                assert_eq!(reply["materializedImages"]["copied"], 1);
            } else {
                assert!(props.get("assetSrc").is_none(), "{expanded}");
                assert!(!out.parent().expect("out dir").join(&asset).exists());
                assert_eq!(reply["materializedImages"]["linked"], 0);
                assert_eq!(reply["materializedImages"]["copied"], 0);
            }
        }
    }

    #[test]
    fn expansion_cli_selects_language_and_resource_availability() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        let location =
            serde_json::json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1});
        let model = serde_json::json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{
                "id":"root",
                "name":"root",
                "location":location,
                "root":{
                    "kind":"element",
                    "id":"root@0",
                    "tag":"div",
                    "children":[{
                        "kind":"text",
                        "id":"root@1",
                        "parts":[
                            {"kind":"environment","fact":"language"},
                            {"kind":"literal","value":"/"},
                            {"kind":"environment","fact":"resourceAvailability","resource":"https://cdn.example/security.js"}
                        ],
                        "location":location
                    }],
                    "location":location
                }
            }]
        });
        let model_path = dir.path().join("model.json");
        std::fs::write(&model_path, serde_json::to_vec(&model).expect("model")).expect("write");
        let out = dir.path().join("expanded.json");
        run_with(vec![
            "expand".into(),
            model_path.into_os_string(),
            "--component".into(),
            "root".into(),
            "--language".into(),
            "ko-KR".into(),
            "--resource-availability".into(),
            "https://cdn.example/security.js=failed".into(),
            "--out".into(),
            out.clone().into_os_string(),
        ])
        .expect("expand");
        let expanded = std::fs::read_to_string(&out).expect("expanded");
        assert!(expanded.contains("ko-KR"), "{expanded}");
        assert!(expanded.contains("failed"), "{expanded}");

        let bad = run_with(vec![
            "expand".into(),
            dir.path().join("model.json").into_os_string(),
            "--component".into(),
            "root".into(),
            "--language".into(),
            "not a tag".into(),
        ])
        .expect_err("invalid language");
        assert_eq!(bad.0, 2);
    }

    fn write_minimal_language_fixture(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let location =
            serde_json::json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1});
        let model = serde_json::json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{"id":"root","name":"root","location":location,"root":{"kind":"element","id":"root@0","tag":"div","children":[],"location":location}}]
        });
        let model_path = dir.join("model.json");
        std::fs::write(&model_path, serde_json::to_vec(&model).expect("model")).expect("write");
        let inputs_path = dir.join("inputs.json");
        (model_path, inputs_path)
    }

    #[test]
    fn all_screens_environment_and_execution_are_independent() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        let (model, _) = write_minimal_language_fixture(dir.path());
        let mut source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&model).expect("read")).expect("model");
        source["screens"] = serde_json::json!([{"id":"home","name":"Home","component":"root","route":"/","origin":"syntax","location":source["components"][0]["location"]}]);
        std::fs::write(&model, source.to_string()).expect("fixture");
        let out = dir.path().join("all.json");
        let run = |flags: &[&str]| {
            let mut args = vec![
                "--all-screens".into(),
                model.clone().into_os_string(),
                "--width".into(),
                "390".into(),
                "--height".into(),
                "844".into(),
                "--out".into(),
                out.clone().into_os_string(),
            ];
            args.extend(flags.iter().map(std::ffi::OsString::from));
            super::expand_command(&args)
        };
        let read = || {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&out).expect("archive"))
                .expect("model")
        };
        let of_this_computer =
            serde_json::to_value(crate::os_scrollbar::environment()).expect("scroll bars");
        assert_eq!(
            run(&["--no-execute"]).expect("static"),
            serde_json::json!({"status":"ok","screens":1})
        );
        assert_eq!(read()["environment"]["scrollbar"], of_this_computer);
        assert!(
            run(&["--no-execute", "--scrollbar", "overlay"])
                .expect("overlay")
                .get("execution")
                .is_none()
        );
        assert_eq!(read()["environment"]["scrollbar"]["type"], "overlay");
        assert_eq!(
            run(&["--execute"]).expect("fallback")["execution"]["staticFallback"],
            1
        );
        assert_eq!(read()["environment"]["scrollbar"], of_this_computer);
        assert_eq!(read()["diagnostics"][0]["code"], "execution-failed");
        assert_eq!(run(&[]).expect("default")["execution"]["staticFallback"], 1);
        assert!(
            read()["diagnostics"][0]["message"]
                .as_str()
                .is_some_and(|s| s.ends_with("(input-missing)"))
        );
        assert_eq!(
            run(&["--execute", "--execute-timeout-ms", "20000"]).expect("timeout")["execution"]["staticFallback"],
            1
        );
        assert!(run(&["--execute-timeout-ms"]).is_err());
        assert!(run(&["--execute-timeout-ms", "soon"]).is_err());
        assert!(run(&["--no-execute", "--execute"]).is_err());
        assert!(run(&["--execute", "--no-execute"]).is_err());
        assert!(run(&["--no-execute", "--no-execute"]).is_err());
        let mut shared = source["screens"][0].clone();
        shared["id"] = serde_json::json!("other");
        shared["route"] = serde_json::json!("/other");
        source["screens"]
            .as_array_mut()
            .expect("screens")
            .push(shared);
        std::fs::write(&model, source.to_string()).expect("shared");
        assert_eq!(
            run(&[]).expect("shared fallback")["execution"]["staticFallback"],
            2
        );
        assert!(
            read()["diagnostics"][0]["message"]
                .as_str()
                .is_some_and(|s| s.ends_with("(shared-component)"))
        );
        source["screens"]
            .as_array_mut()
            .expect("screens")
            .truncate(1);
        source["files"][0]["language"] = serde_json::json!("swift");
        std::fs::write(&model, source.to_string()).expect("native");
        assert!(run(&[]).expect("native static").get("execution").is_none());
        assert!(run(&["--execute", "--execute"]).is_err());
        assert!(read()["environment"]["scrollbar"].is_null(), "no page");
        assert!(run(&["--scrollbar", "both"]).is_err());
        assert!(run(&["--scrollbar", "overlay", "--scrollbar", "overlay"]).is_err());
    }

    fn expand_language_fixture(
        model_path: &Path,
        inputs_path: Option<&Path>,
        language: Option<&str>,
        os: Option<&str>,
        out: &Path,
    ) -> serde_json::Value {
        let mut args = vec![
            model_path.as_os_str().to_os_string(),
            "--component".into(),
            "root".into(),
        ];
        if let Some(inputs) = inputs_path {
            args.push("--inputs".into());
            args.push(inputs.as_os_str().to_os_string());
        }
        if let Some(language) = language {
            args.push("--language".into());
            args.push(language.into());
        }
        args.push("--out".into());
        args.push(out.as_os_str().to_os_string());
        super::expand_command_with_os_language(&args, || os.map(str::to_owned)).expect("expansion");
        serde_json::from_str(&std::fs::read_to_string(out).expect("expanded")).expect("json")
    }

    #[test]
    fn language_precedence_and_explicit_output_are_stable() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        let (model, inputs) = write_minimal_language_fixture(dir.path());
        std::fs::write(
            &inputs,
            br#"{"defaultState":"default","states":{"default":{"environment":{"language":"fr-FR"}}}}"#,
        )
        .expect("inputs");
        let out = |name: &str| dir.path().join(name);

        let state =
            expand_language_fixture(&model, Some(&inputs), None, Some("ko"), &out("state.json"));
        assert_eq!(state["environment"]["language"], "fr-FR");
        assert_eq!(state["environment"]["languageSource"], "state");

        let cli_ko_os = expand_language_fixture(
            &model,
            Some(&inputs),
            Some("de-DE"),
            Some("ko"),
            &out("cli-a.json"),
        );
        let cli_en_os = expand_language_fixture(
            &model,
            Some(&inputs),
            Some("de-DE"),
            Some("en-US"),
            &out("cli-b.json"),
        );
        assert_eq!(cli_ko_os["environment"]["languageSource"], "cli");
        assert_eq!(cli_ko_os, cli_en_os);

        let cli_ko_host_en = expand_language_fixture(
            &model,
            None,
            Some("ko-KR"),
            Some("en-US"),
            &out("cli-ko.json"),
        );
        assert_eq!(
            cli_ko_host_en["environment"]["fontMinimums"]["logicalPx"],
            serde_json::json!(10),
            "the resolved expansion language, not the host fallback, selects Chromium resources: {cli_ko_host_en}"
        );

        let os = expand_language_fixture(&model, None, None, Some("ko"), &out("os.json"));
        assert_eq!(os["environment"]["language"], "ko");
        assert_eq!(os["environment"]["languageSource"], "os");
        assert_eq!(
            os["environment"]["fontMinimums"]["logicalPx"],
            serde_json::json!(10)
        );

        let unknown = expand_language_fixture(&model, None, None, None, &out("unknown.json"));
        assert_eq!(unknown["environment"]["language"], serde_json::Value::Null);
        assert_eq!(unknown["environment"]["languageSource"], "unknown");

        std::fs::write(
            &inputs,
            br#"{"defaultState":"default","states":{"default":{"environment":{"language":null}}}}"#,
        )
        .expect("null inputs");
        let null_state =
            expand_language_fixture(&model, Some(&inputs), None, Some("ko"), &out("null.json"));
        assert_eq!(
            null_state["environment"]["language"],
            serde_json::Value::Null
        );
        assert_ne!(
            null_state["environment"]["fontMinimums"]["logicalPx"],
            serde_json::json!(10),
            "an explicit unknown language must not inherit the host Korean resource override: {null_state}"
        );
    }
}
