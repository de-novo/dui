use super::*;

#[test]
fn elapsed_matches_json_number_format() -> Result {
    for (seconds, expected) in [
        (0.0, "0"),
        (1.0, "1"),
        (1.2, "1.2"),
        (70.974, "70.97"),
        (70.976, "70.98"),
        (9.999, "10"),
    ] {
        assert_eq!(elapsed_number(seconds)?.to_string(), expected);
    }
    Ok(())
}

#[test]
fn report_preserves_names_and_order() -> Result {
    let report = Report {
        command: "build".into(),
        elapsed_seconds: elapsed_number(1.25)?,
        wasm: Wasm {
            file: "viewer.wasm".into(),
            bytes: 42,
            gzip_bytes: 31,
        },
    };
    assert_eq!(
        serde_json::to_string(&report)?,
        r#"{"command":"build","elapsedSeconds":1.25,"wasm":{"file":"viewer.wasm","bytes":42,"gzipBytes":31}}"#
    );
    Ok(())
}

#[test]
fn gzip_round_trips_the_reported_module() -> Result {
    use std::io::Read;
    let compressed = gzip(sample::MODULE)?;
    let mut decoded = Vec::new();
    flate2::read::GzDecoder::new(compressed.as_slice()).read_to_end(&mut decoded)?;
    assert_eq!(decoded, sample::MODULE);
    assert_eq!(gzip(b"")?.len(), 20);
    Ok(())
}

#[test]
fn accepts_only_known_outputs_and_flags() -> Result {
    assert_eq!(options(&[], None)?.0, Output::Report);
    assert!(options(&[], None)?.1.ends_with(&["--public-url", "./"]));
    assert_eq!(options(&["--pages".into()], None)?.0, Output::Pages);
    assert_eq!(options(&["--viewer".into()], None)?.0, Output::Viewer);
    for flags in [
        options(&[], Some("true"))?.1,
        options(&["--offline".into()], None)?.1,
        options(&["--offline".into(), "--pages".into()], None)?.1,
        options(&["--viewer".into(), "--offline".into()], None)?.1,
    ] {
        assert!(flags.ends_with(&["--public-url", "./", "--offline"]));
    }
    assert!(options(&["--dist".into()], None).is_err());
    assert!(options(&["--offline".into(), "--offline".into()], None).is_err());
    assert!(options(&["--pages".into(), "--viewer".into()], None).is_err());
    Ok(())
}

#[test]
fn staged_output_and_rollback() -> Result {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let old = root.join("target/web/index.html");
    fs::create_dir_all(root.join("target/web"))?;
    fs::write(&old, "old")?;
    let stage = root.join("target/stage");
    let fresh = stage.join("web");
    let publish_viewer = || publish(root, &stage, Output::Report, BUILD_ARGS, 1.0);
    assert!(publish_viewer().is_err());
    fs::create_dir_all(fresh.join("nested"))?;
    let wasm = "dui-render-gpui-web-b2_bg.wasm";
    let bytes = sample::MODULE;
    fs::write(fresh.join("nested").join(wasm), bytes)?;
    fs::write(fresh.join("other.wasm"), bytes)?;
    assert!(publish_viewer().is_err());
    let index = [
        sample::LINKS,
        r#"<script type="module">
import init, * as bindings from './dui-render-gpui-web-a1.js';
const wasm = await init({ module_or_path: './dui-render-gpui-web-b2_bg.wasm' });
</script>"#,
    ]
    .concat();
    fs::write(fresh.join("index.html"), &index)?;
    assert!(publish_viewer().is_err());
    fs::write(fresh.join("dui-render-gpui-web-a1.js"), sample::GLUE)?;
    assert!(publish_viewer().is_err());
    fs::write(fresh.join(wasm), "broken")?;
    assert!(publish_viewer().is_err());
    fs::write(fresh.join(wasm), bytes)?;
    fs::write(fresh.join("index.html"), index.replace("./", "/"))?;
    assert!(publish_viewer().is_err());
    assert_eq!(fs::read_to_string(&old)?, "old");
    fs::write(fresh.join("index.html"), &index)?;
    let without_snippet = sample::GLUE.split_once('\n').expect("snippet import").1;
    let js = fresh.join("dui-render-gpui-web-a1.js");
    let old_glue = fs::read(&js)?;
    fs::write(&js, without_snippet)?;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha384};
    let digest = |bytes: &[u8]| STANDARD.encode(Sha384::digest(bytes));
    let direct = index.replace(&digest(&old_glue), &digest(without_snippet.as_bytes()));
    let link = regex::Regex::new(r#"<link [^>]*href="\./snippets/[^>]+>"#)?;
    fs::write(
        fresh.join("index.html"),
        link.replace_all(&direct, "").as_bytes(),
    )?;
    viewer(&fresh)?;
    fs::write(&js, old_glue)?;
    fs::write(fresh.join("index.html"), &index)?;
    let bridge = fresh.join("snippets/fixture/bridge.js");
    fs::create_dir_all(bridge.parent().expect("snippet directory"))?;
    fs::write(&bridge, "stale")?;
    assert!(publish_viewer().is_err());
    fs::write(&bridge, sample::BRIDGE)?;
    viewer(&fresh)?;
    let evidence = root.join("evidence/web-build.json");
    fs::create_dir_all(&evidence)?;
    assert!(publish_viewer().is_err());
    assert_eq!(fs::read_to_string(&old)?, "old");
    fs::remove_dir(&evidence)?;
    publish_viewer()?;
    assert_eq!(fs::read_to_string(old)?, index);
    let report: serde_json::Value = serde_json::from_slice(&fs::read(evidence)?)?;
    assert_eq!(
        report["wasm"]["file"],
        root.join("target/web")
            .join(wasm)
            .to_string_lossy()
            .as_ref()
    );
    Ok(())
}

fn with_matching_integrity(glue: &str, wasm: &[u8]) -> Result<bool> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha384};
    let digest = |bytes: &[u8]| STANDARD.encode(Sha384::digest(bytes));
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let links = sample::LINKS
        .replace(&digest(sample::GLUE.as_bytes()), &digest(glue.as_bytes()))
        .replace(&digest(sample::MODULE), &digest(wasm));
    let html = format!(
        r#"{links}<script type="module">
import init, * as bindings from './dui-render-gpui-web-a1.js';
const wasm = await init({{ module_or_path: './dui-render-gpui-web-b2_bg.wasm' }});
</script>"#
    );
    fs::write(dir.join("index.html"), html)?;
    fs::write(dir.join("dui-render-gpui-web-a1.js"), glue)?;
    fs::write(dir.join("dui-render-gpui-web-b2_bg.wasm"), wasm)?;
    fs::create_dir_all(dir.join("snippets/fixture"))?;
    fs::write(dir.join("snippets/fixture/bridge.js"), sample::BRIDGE)?;
    Ok(viewer(dir).is_ok())
}

#[test]
fn matching_digests_do_not_make_undefined_exports_a_viewer() -> Result {
    assert!(with_matching_integrity(sample::GLUE, sample::MODULE)?);
    let missing = "export { initSync, __wbg_init as default };";
    assert!(!with_matching_integrity(missing, sample::MODULE)?);
    assert!(!with_matching_integrity(
        &sample::GLUE.replace("function initSync(", "function other("),
        sample::MODULE
    )?);
    assert!(!with_matching_integrity(
        &sample::GLUE.replace("async function __wbg_init(", "async function other("),
        sample::MODULE
    )?);
    assert!(!with_matching_integrity(
        sample::GLUE.split_once('\n').expect("bridge import").1,
        sample::MODULE
    )?);
    Ok(())
}

#[test]
fn matching_digests_do_not_make_malformed_wasm_a_viewer() -> Result {
    let mut bad = sample::MODULE.to_vec();
    bad[8] = 0xff;
    assert!(!with_matching_integrity(sample::GLUE, &bad)?);
    let mut reordered = sample::MODULE.to_vec();
    reordered[18..].rotate_left(22);
    assert!(!with_matching_integrity(sample::GLUE, &reordered)?);
    let truncated = &sample::MODULE[..sample::MODULE.len() - 1];
    assert!(!with_matching_integrity(sample::GLUE, truncated)?);
    let mut non_export = sample::MODULE.to_vec();
    non_export[18] = 0;
    assert!(!with_matching_integrity(sample::GLUE, &non_export)?);
    Ok(())
}
