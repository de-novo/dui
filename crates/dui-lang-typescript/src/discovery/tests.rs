use super::{DiscoveryOptions, discover_typescript_compiler};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn discover(root: &Path, declarations: &[&Path], allow_six: bool) -> Value {
    discover_typescript_compiler(
        root,
        DiscoveryOptions {
            dependency_roots: declarations,
            allow_typescript6: allow_six,
        },
    )
    .expect("package resolution")
}

fn manifest(dir: &Path, contents: &str) {
    fs::create_dir_all(dir).expect("create fixture directory");
    fs::write(dir.join("package.json"), contents).expect("write manifest");
}

fn install(root: &Path, name: &str, version: &str) {
    manifest(
        &root.join("node_modules").join(name),
        &json!({"name": "typescript", "version": version}).to_string(),
    );
}

#[test]
fn invalid_scoped_name_is_rejected_before_resolution() {
    let tmp = tempfile::tempdir().expect("fixture");
    let root = tmp.path();
    install(root, "typescript", "6.0.3");
    manifest(
        root,
        r#"{"dependencies":{"@scope/compiler/extra":"npm:typescript@7"}}"#,
    );
    install(root, "@scope/compiler/extra", "7.0.1");

    let result = discover(root, &[], false);
    assert_eq!(result["status"], "unavailable");
    assert_eq!(result.get("compiler"), Some(&Value::Null));
    assert!(result.get("compilerProvenance").is_none());
    let alias = &result["candidates"][1];
    assert_eq!(alias["status"], "rejected");
    assert_eq!(alias.get("directory"), Some(&Value::Null));
    assert!(alias.get("provenance").is_none());
    assert_eq!(
        alias["reason"],
        r#"dependency name "@scope/compiler/extra" is not a safe npm package name"#
    );
}

#[test]
fn direct_six_fallback_clears_rejection_but_preserves_alias_failure() {
    let tmp = tempfile::tempdir().expect("fixture");
    let root = tmp.path();
    install(root, "typescript", "6.0.3");
    manifest(root, r#"{"dependencies":{"alias":"npm:typescript@7"}}"#);
    install(root, "alias", "7.01.2");

    let strict = discover(root, &[], false);
    assert_eq!(strict["status"], "unavailable");
    assert_eq!(strict["candidates"][0]["stableTypeScript6"], true);
    assert_eq!(strict["candidates"][0]["status"], "rejected");

    let compat = discover(root, &[], true);
    assert_eq!(compat["status"], "selected");
    assert_eq!(compat["compiler"], compat["candidates"][0]);
    assert_eq!(compat["compiler"]["status"], "selected");
    assert_eq!(compat["compiler"].get("reason"), Some(&Value::Null));
    assert_eq!(compat["candidates"][1]["status"], "rejected");
    assert_eq!(compat["diagnostics"], json!([strict["diagnostics"][1]]));
    assert_eq!(
        compat["compiler"]["provenance"]["resolution"],
        "typescript-package"
    );

    install(root, "alias", "7.1.2");
    let upgraded = discover(root, &[], true);
    assert_eq!(upgraded["compiler"]["specifier"], "alias");
    assert_eq!(upgraded["candidates"][0]["status"], "rejected");
}

#[test]
fn malformed_local_manifest_shadows_hoisted_package_but_empty_file_does_not() {
    let tmp = tempfile::tempdir().expect("fixture");
    let root = tmp.path();
    let app = root.join("app");
    install(root, "typescript", "6.0.3");
    install(root, "@tools/ts", "7.2.0");
    manifest(
        root,
        r#"{"optionalDependencies":{"@tools/ts":"npm:typescript@7"}}"#,
    );
    manifest(&app, "{");
    let local = app.join("node_modules/@tools/ts");
    manifest(&local, "{");

    let bad = discover(&app, &[&app, root], false);
    assert_eq!(bad["status"], "unavailable");
    let alias = &bad["candidates"][1];
    assert_eq!(alias["status"], "rejected");
    assert_eq!(alias["directory"], json!(local));
    assert_eq!(alias.get("manifest"), Some(&Value::Null));
    assert_eq!(
        alias["provenance"]["packageManifest"],
        json!(local.join("package.json"))
    );
    assert!(
        alias["reason"]
            .as_str()
            .is_some_and(|s| { s.starts_with("installed package manifest cannot be read:") })
    );

    manifest(&local, "");
    let good = discover(&app, &[&app, root], false);
    let dir = root.join("node_modules/@tools/ts");
    assert_eq!(good["status"], "selected");
    assert_eq!(good["compiler"]["directory"], json!(dir));
    assert_eq!(good["compilerProvenance"], good["compiler"]["provenance"]);
    assert_eq!(
        good["compilerProvenance"]["dependencyField"],
        "optionalDependencies"
    );
    assert_eq!(
        good["compilerProvenance"]["declaringManifest"],
        json!(root.join("package.json"))
    );
}

#[test]
fn declaration_order_controls_provenance_and_resolution_root_controls_install() {
    let tmp = tempfile::tempdir().expect("fixture");
    let root = tmp.path();
    let app = root.join("app");
    install(root, "typescript", "6.0.3");
    install(root, "compiler", "7.0.1");
    install(&app, "compiler", "7.2.3");
    manifest(
        root,
        r#"{"dependencies":{"compiler":"npm:typescript@7.0.1"}}"#,
    );
    manifest(
        &app,
        r#"{"devDependencies":{"compiler":"npm:typescript@7.2.3"}}"#,
    );

    for (base, version) in [(app.as_path(), "7.2.3"), (root, "7.0.1")] {
        let result = discover(base, &[&app, root, &app], true);
        assert_eq!(result["status"], "selected");
        assert_eq!(
            result["candidates"].as_array().expect("candidates").len(),
            2
        );
        let provenance = &result["compilerProvenance"];
        assert_eq!(provenance["packageVersion"], version);
        assert_eq!(
            provenance["packageDirectory"],
            json!(base.join("node_modules/compiler"))
        );
        assert_eq!(
            provenance["declaringManifest"],
            json!(app.join("package.json"))
        );
        assert_eq!(provenance["dependencySpec"], "npm:typescript@7.2.3");
        assert_eq!(provenance["dependencyField"], "devDependencies");
    }
}

#[test]
fn unrelated_utf16_metadata_does_not_hide_a_declared_or_installed_compiler() {
    let temp = tempfile::tempdir().expect("fixture");
    let root = temp.path();
    install(root, "typescript", "6.0.3");
    manifest(
        root,
        r#"{"description":"\ud800","\udfff":true,"dependencies":{"\ud800":"other","other":"\udfff","chosen":"npm:typescript@7"}}"#,
    );
    let package = root.join("node_modules/chosen");
    manifest(
        &package,
        r#"{"extra":["\udfff"],"\ud800":true,"name":"typescript","version":"7.1.2","bin":{"tsc":"./bin/tsc"},"exports":null}"#,
    );
    let selected = discover(root, &[], true);
    assert_eq!(selected["compiler"]["specifier"], "chosen");
    assert_eq!(
        selected["compiler"]["manifest"],
        json!({"name":"typescript","version":"7.1.2","bin":{"tsc":"./bin/tsc"},"exports":null})
    );

    // Syntax errors anywhere in the file must still invalidate that install.
    manifest(
        &package,
        r#"{"extra":["\q"],"name":"typescript","version":"7.1.2"}"#,
    );
    let invalid = discover(root, &[], false);
    assert_eq!(invalid["status"], "unavailable");
    assert_eq!(invalid["candidates"][1]["status"], "rejected");
}

#[test]
fn drive_relative_aliases_are_rejected_before_lookup() {
    let temp = tempfile::tempdir().expect("fixture");
    let root = temp.path();
    install(root, "typescript", "6.0.3");
    manifest(
        root,
        r#"{"dependencies":{"C:ts":"npm:typescript@7","@scope/c:ts":"npm:typescript@7"}}"#,
    );
    let result = discover(root, &[], false);
    assert_eq!(result["status"], "unavailable");
    for index in [1, 2] {
        let candidate = &result["candidates"][index];
        assert_eq!(candidate["status"], "rejected");
        assert_eq!(candidate.get("directory"), Some(&Value::Null));
        assert!(
            candidate["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("safe npm package name"))
        );
    }
}

#[test]
fn evidence_exposes_only_the_requested_candidate_summary() {
    let temp = tempfile::tempdir().expect("project");
    install(temp.path(), "typescript", "7.1.2");
    let result = discover(temp.path(), &[], false);
    let summary = super::evidence(&result, true);
    assert_eq!(summary["candidates"][0]["version"], "7.1.2");
    assert!(summary["candidates"][0].get("manifest").is_none());
    assert!(super::evidence(&result, false).get("candidates").is_none());
}

#[test]
fn loader_selects_each_subpath_independently_and_omits_the_manifest() {
    let mut result = json!({"compiler":{"directory":"/work/node_modules/alias","version":"7.1.2","manifest":{"exports":{"./unstable/sync":{},"./sync":{},"./unstable/ast":{}}}}});
    let value = super::loader(&result);
    assert_eq!(
        value,
        json!({"directory":"/work/node_modules/alias","version":"7.1.2","api":{"sync":"typescript/sync","ast":"typescript/unstable/ast"}})
    );
    result["compiler"]["manifest"]["exports"] = json!({});
    assert_eq!(
        super::loader(&result)["api"],
        json!({"sync":null,"ast":null})
    );
    assert!(super::loader(&json!({"compiler":null})).is_null());
}
