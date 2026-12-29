use super::registrations;
use serde_json::json;
use std::{fs, path::Path};

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture directory");
    fs::write(path, contents).expect("fixture file");
}

fn check(root: &Path, artifact: &Path, expected: &[&str]) {
    let mut actual = registrations(root, artifact)
        .expect("scan maps")
        .into_iter()
        .map(|entry| (entry.relative, entry.absolute))
        .collect::<Vec<_>>();
    let mut expected = expected
        .iter()
        .map(|name| {
            (
                name.to_string(),
                root.join(name).canonicalize().expect("real source"),
            )
        })
        .collect::<Vec<_>>();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected);
}

#[test]
fn scans_only_js_maps_through_depth_four() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let artifact = root.join("dist");
    for (map, name) in [
        ("root.js.map", "root.ts"),
        ("a/b/c/d/four.js.map", "four.jsx"),
        ("a/b/c/d/e/five.js.map", "five.ts"),
        ("style.css.map", "style.js"),
        ("chunk.JS.map", "chunk.ts"),
        ("module.mjs.map", "module.ts"),
    ] {
        let source = root.join(name);
        write(&source, "");
        write(
            &artifact.join(map),
            &json!({"sources":[source]}).to_string(),
        );
    }
    check(root, &artifact, &["root.ts", "four.jsx"]);
}

#[test]
fn checks_case_sensitive_extensions_before_stripping_queries_and_fragments() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let artifact = root.join("dist");
    let accepted = [
        "a.ts", "b.tsx", "c.mts", "d.cts", "e.mjs", "f.cjs", "g.js", "h.jsx",
    ];
    for name in accepted
        .into_iter()
        .chain(["upper.TSX", "fragment.ts", "style.css"])
    {
        write(&root.join(name), "");
    }
    write(
        &artifact.join("chunks/main.js.map"),
        &json!({"sources":[
            "../../a.ts?raw#part", "../../b.tsx", "../../c.mts", "../../d.cts",
            "../../e.mjs", "../../f.cjs", "../../g.js", "../../h.jsx",
            "../../upper.TSX", "../../fragment.ts#part", "../../style.css?raw"
        ]})
        .to_string(),
    );
    check(root, &artifact, &accepted);
}

#[cfg(unix)]
#[test]
fn filters_real_paths_under_the_canonical_project_root() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().expect("project");
    let root = dir.path().join("app");
    let artifact = dir.path().join("dist");
    let alias = dir.path().join("alias");
    for name in [
        "src/page.ts",
        "node_modules/pkg/index.js",
        "src/node_modules_extra/view.js",
        "../app-other/out.ts",
    ] {
        write(&root.join(name), "");
    }
    symlink(&root, &alias).expect("project alias");
    symlink("src/page.ts", root.join("in.ts")).expect("internal link");
    symlink("../app-other/out.ts", root.join("out.ts")).expect("external link");
    symlink("node_modules/pkg/index.js", root.join("pkg.js")).expect("dependency link");
    write(
        &artifact.join("main.js.map"),
        &json!({"sources":[
            "../alias/in.ts", "../app/out.ts", "../app-other/out.ts", "../app/pkg.js",
            "../app/node_modules/pkg/index.js", "../app/src/node_modules_extra/view.js"
        ]})
        .to_string(),
    );
    check(
        &alias,
        &artifact,
        &["src/page.ts", "src/node_modules_extra/view.js"],
    );
}

#[cfg(unix)]
#[test]
fn accepts_lowercase_file_urls_and_deduplicates_across_maps() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let artifact = root.join("dist");
    for name in [
        "src/page.ts",
        "src/url only.js",
        "src/upper.js",
        "src/remote.js",
    ] {
        write(&root.join(name), "");
    }
    let base = root.display();
    write(
        &artifact.join("main.js.map"),
        &json!({"sources":[
            "../src/page.ts", "./../src//page.ts", "../src/page.ts?raw",
            format!("file://{base}/src/url%20only.js"),
            format!("FILE://{base}/src/upper.js"),
            format!("https://example.invalid{base}/src/remote.js")
        ]})
        .to_string(),
    );
    write(
        &artifact.join("chunk.js.map"),
        &json!({"sources":[
            format!("file://{base}/src/page.ts"), root.join("src/page.ts")
        ]})
        .to_string(),
    );
    check(root, &artifact, &["src/page.ts", "src/url only.js"]);
}

#[test]
fn malformed_escapes_or_invalid_utf8_preserve_the_entire_source() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let artifact = root.join("dist");
    let names = ["valid name.ts", "bad%20%ZZ.ts", "invalid%20%FF.js"];
    for name in names {
        write(&root.join(name), "");
    }
    write(
        &artifact.join("main.js.map"),
        &json!({"sources":[
            "../valid%20name.ts", "../bad%20%ZZ.ts", "../invalid%20%FF.js"
        ]})
        .to_string(),
    );
    check(root, &artifact, &names);
}

#[test]
fn missing_paths_and_invalid_maps_do_not_hide_valid_sources() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let artifact = root.join("dist");
    check(root, &artifact, &[]);
    write(&root.join("page.js"), "");
    write(&artifact.join("broken.js.map"), "{");
    write(
        &artifact.join("wrong.js.map"),
        r#"{"sources":"../page.js"}"#,
    );
    write(
        &artifact.join("valid.js.map"),
        &json!({"sources":[
            null, 42, "", "\0virtual.ts", "../missing.ts", "../page.js"
        ]})
        .to_string(),
    );
    check(&root.join("missing"), &artifact, &[]);
    check(root, &artifact, &["page.js"]);
}

#[test]
fn the_last_sources_key_wins_and_the_build_tool_resolves_script_directories() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let artifact = root.join("dist");
    write(&root.join("folder.js/index.js"), "");
    write(&root.join("other.ts"), "");
    write(
        &artifact.join("last.js.map"),
        r#"{"sources":["../other.ts"],"sources":["../folder.js"]}"#,
    );
    write(
        &artifact.join("empty.js.map"),
        r#"{"sources":["../other.ts"],"sources":false}"#,
    );
    write(
        &artifact.join("invalid-first.js.map"),
        r#"{"sources":false,"sources":["../folder.js/index.js"]}"#,
    );
    check(root, &artifact, &["folder.js", "folder.js/index.js"]);
}

#[test]
fn query_and_fragment_removal_stop_at_line_boundaries() {
    use super::paths::script_path;
    for newline in ["\n", "\r", "\u{2028}", "\u{2029}"] {
        let name = format!("a?query{newline}.ts");
        assert_eq!(script_path(&name), Some(name.as_str()));
        let name = format!("a#part{newline}.tsx");
        assert_eq!(script_path(&format!("{name}?x")), Some(name.as_str()));
        assert_eq!(script_path(&format!("a.js?x{newline}ignored")), None);
    }
}

#[test]
fn oversized_individual_map_rejects_the_plan_after_a_valid_map() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let artifact = root.join("dist");
    write(&root.join("a.ts"), "");
    write(&artifact.join("a.js.map"), r#"{"sources":["../a.ts"]}"#);
    check(root, &artifact, &["a.ts"]);

    fs::File::create(artifact.join("b.js.map"))
        .expect("sparse map")
        .set_len(super::MAP_BYTES + 1)
        .expect("extend map");
    assert_eq!(
        registrations(root, &artifact).expect_err("discard earlier registrations"),
        "probe source map byte limit exceeded"
    );
}

#[test]
fn cumulative_limits_accept_exactly_two_maps_and_reject_one_unit_more() {
    use super::{ENTRY_LIMIT, OUTPUT_BYTES, SOURCE_LIMIT, Scan, TOTAL_BYTES};

    let dir = tempfile::tempdir().expect("project");
    let root = dir.path().canonicalize().expect("canonical root");
    let artifact = root.join("dist");
    for name in ["a", "b"] {
        write(&root.join(format!("{name}.ts")), "");
        write(
            &artifact.join(format!("{name}.js.map")),
            &json!({"sources":[format!("../{name}.ts")]}).to_string(),
        );
    }
    let plan = registrations(&root, &artifact).expect("unlimited scan");
    assert_eq!(plan.len(), 2);
    let response = serde_json::to_vec(&plan).expect("serialized plan").len();
    let bytes = 2 * fs::metadata(artifact.join("a.js.map")).expect("map").len();
    let scan = |mut scan: Scan| {
        scan.directory(&root, &artifact, 0)?;
        Ok::<_, String>(scan.files)
    };
    let boundary = || Scan {
        entries: ENTRY_LIMIT - 2,
        bytes: TOTAL_BYTES - bytes,
        sources: SOURCE_LIMIT - 2,
        output: OUTPUT_BYTES - response,
        ..Scan::default()
    };
    assert_eq!(scan(boundary()), Ok(plan));
    for (seed, reason) in [
        (
            Scan {
                entries: ENTRY_LIMIT - 1,
                ..boundary()
            },
            "probe artifact entry limit exceeded",
        ),
        (
            Scan {
                bytes: TOTAL_BYTES - bytes + 1,
                ..boundary()
            },
            "probe source map byte limit exceeded",
        ),
        (
            Scan {
                sources: SOURCE_LIMIT - 1,
                ..boundary()
            },
            "probe source count limit exceeded",
        ),
        (
            Scan {
                output: OUTPUT_BYTES - response + 1,
                ..boundary()
            },
            "probe registration byte limit exceeded",
        ),
    ] {
        assert_eq!(scan(seed).expect_err("reject entire scan"), reason);
    }
}
