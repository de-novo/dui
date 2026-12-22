//! Images, fonts and data of other hosts, replayed from the cache.

use crate::expanded::{expanded_root, find_element_by_tag, read_expanded, report_json};
use crate::fixture::{
    html_entry_target_script, run_html_entry_expand, successful_script, write_fixture,
    write_html_entry_execution_fixture,
};
use crate::remote_fixture::{
    REMOTE_FONT, REMOTE_RUNTIME_FALLBACK, REMOTE_RUNTIME_PRIMARY, REMOTE_SHEET, generated_sfnt,
    run_expand_offline_with_home, runtime_remote_fallback_script, seed_remote_cache,
    write_remote_stylesheet_fixture,
};
use crate::runtime_fixture::runtime_style_script;
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn executed_image_bytes_come_from_the_served_build_output_through_the_document_base() {
    let directory = tempfile::tempdir().expect("tempdir");
    let image = "const picture = document.createElement('img');\npicture.setAttribute('src', 'pic.gif');\npicture.setAttribute('alt', 'served');\nmount.appendChild(picture);";
    write_html_entry_execution_fixture(directory.path(), &html_entry_target_script(image));
    let dist = directory.path().join("html-entry-project/dist");
    fs::write(
        dist.join("index.html"),
        r#"<!doctype html><html lang="en"><head><title>Built document</title><base href="/assets/"><link rel="stylesheet" href="/assets/app.css"><script type="module" src="/assets/app.js"></script></head><body><div id="root"></div></body></html>"#,
    )
    .expect("built document with a base URL");
    // A 3x2 GIF header. It exists only in the served build output, so the relative `src`
    // resolves to it only through the document's `<base href>`.
    fs::write(
        dist.join("assets/pic.gif"),
        b"GIF89a\x03\x00\x02\x00\x00\x00\x00;",
    )
    .expect("served image");
    let out = directory.path().join("served-image.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let root = expanded_root(&out, "index.html#document");
    let image = find_element_by_tag(&root, "img").expect("executed image");
    let props = &image["props"];
    assert_eq!(props["src"]["value"], "pic.gif", "{image}");
    assert_eq!(
        props["data-dui-image-path"]["value"], "/assets/pic.gif",
        "{image}"
    );
    let asset = props["assetSrc"]["value"].as_str().unwrap_or_default();
    assert!(
        asset.starts_with("asset-") && asset.ends_with(".gif"),
        "the served bytes are materialized: {image}"
    );
    assert!(out.with_file_name(asset).is_file(), "{asset}");
    assert_eq!(props["intrinsicWidth"]["value"], 3, "{image}");
    assert_eq!(props["intrinsicHeight"]["value"], 2, "{image}");
}

const RUNTIME_REMOTE_FONTFACE: &str = "https://cdn.example.test/runtime-fontface.ttf";

const RUNTIME_MISSING_FONTFACE: &str = "https://cdn.example.test/runtime-fontface-missing.ttf";

fn remote_resource_urls(model: &Value) -> Vec<String> {
    model["executedDocument"]["remoteResources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|resource| resource["url"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn runtime_remote_provenance_replay_and_execution_cache_are_exact() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &runtime_remote_fallback_script());
    let cache = directory.path().join("remote-cache");
    let primary_sha = seed_remote_cache(
        &cache,
        REMOTE_RUNTIME_PRIMARY,
        "application/json",
        br#"{"primary":true}"#,
    );
    let fallback_sha = seed_remote_cache(
        &cache,
        REMOTE_RUNTIME_FALLBACK,
        "application/json",
        br#"{"fallback":true}"#,
    );
    let home = directory.path().join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let report = directory.path().join("execution-report.json");
    let first = directory.path().join("runtime-remote-1.json");
    let (response, stderr) = run_expand_offline_with_home(
        directory.path(),
        &first,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");

    let model = read_expanded(&first);
    let urls = remote_resource_urls(&model);
    assert_eq!(urls, vec![REMOTE_RUNTIME_PRIMARY.to_owned()], "{urls:?}");
    assert!(
        !urls.iter().any(|url| url == REMOTE_RUNTIME_FALLBACK),
        "the fallback response stays in the cache but out of final-round provenance"
    );
    assert!(
        directory
            .path()
            .join(format!("remote-{primary_sha}"))
            .exists(),
        "the consumed response body is materialized"
    );
    assert!(
        !directory
            .path()
            .join(format!("remote-{fallback_sha}"))
            .exists(),
        "an unconsumed fallback body is not copied beside the model"
    );
    let report_json: Value =
        serde_json::from_slice(&fs::read(&report).expect("execution report")).expect("report json");
    let rounds = report_json["metrics"]["runtimeResourceRounds"]
        .as_array()
        .expect("runtime round evidence");
    assert_eq!(rounds.len(), 2, "{rounds:?}");
    assert!(
        rounds.iter().all(|round| round["cpuMs"].as_u64().is_some()),
        "every runtime round reports its own executor CPU time: {rounds:?}"
    );

    let first_bytes = fs::read(&first).expect("first expanded bytes");
    let second = directory.path().join("runtime-remote-2.json");
    let (response, stderr) =
        run_expand_offline_with_home(directory.path(), &second, &cache, &home, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        first_bytes,
        fs::read(&second).expect("second expanded bytes"),
        "offline cache replay is byte-identical for the same executor input"
    );

    let empty_cache = directory.path().join("empty-cache");
    fs::create_dir_all(&empty_cache).expect("empty cache");
    let missing = directory.path().join("runtime-remote-missing.json");
    let (response, stderr) =
        run_expand_offline_with_home(directory.path(), &missing, &empty_cache, &home, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let missing_model = read_expanded(&missing);
    assert!(
        !remote_resource_urls(&missing_model)
            .iter()
            .any(|url| url == REMOTE_RUNTIME_PRIMARY),
        "an executed-expansion cache hit must not skip the remote input read"
    );
}

#[test]
fn execution_without_eligible_remote_requests_runs_exactly_one_runtime_round() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), successful_script());
    let home = directory.path().join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let cache = directory.path().join("empty-cache");
    fs::create_dir_all(&cache).expect("empty cache");
    let report = directory.path().join("one-round-report.json");
    let out = directory.path().join("one-round.json");
    let (response, stderr) = run_expand_offline_with_home(
        directory.path(),
        &out,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report_json: Value =
        serde_json::from_slice(&fs::read(&report).expect("execution report")).expect("report json");
    let rounds = report_json["metrics"]["runtimeResourceRounds"]
        .as_array()
        .expect("runtime round evidence");
    assert_eq!(rounds.len(), 1, "{rounds:?}");
}

fn runtime_fontface_script(binary: &[u8]) -> String {
    let byte_list = binary
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",");
    r#"
const remote = new FontFace('Runtime Remote', 'url("__REMOTE__") format("truetype")', {
  display: 'swap', style: 'normal', weight: '400',
});
const binary = new FontFace('Runtime Binary', new Uint8Array([__BINARY_BYTES__]).buffer, {
  display: 'swap', style: 'normal', weight: '400',
});
const missing = new FontFace('Runtime Missing', 'url("__MISSING__") format("truetype")', {
  display: 'swap', style: 'normal', weight: '400',
});
for (const face of [remote, binary, missing]) document.fonts.add(face);
const fontCheck = (font, text) => {
  try { return String(document.fonts.check(font, text)); } catch { return 'syntax-error'; }
};
const before = [
  fontCheck('400 10px "Runtime Remote"', 'r'),
  fontCheck('400 10px "Runtime Binary"', 'b'),
  fontCheck('400 10px "Runtime Missing"', 'm'),
  fontCheck('10px "No Such Family"', 'x'),
].join(',');
const target = document.createElement('div');
for (const [id, family, text] of [
  ['runtime-remote-text', 'Runtime Remote', 'remote text'],
  ['runtime-binary-text', 'Runtime Binary', 'binary text'],
  ['runtime-missing-text', 'Runtime Missing', 'missing text'],
]) {
  const span = document.createElement('span');
  span.id = id;
  span.style.fontFamily = `"${family}", sans-serif`;
  span.style.fontSize = '10px';
  span.style.fontWeight = '400';
  span.textContent = text;
  target.appendChild(span);
}
const summary = document.createElement('p');
summary.id = 'runtime-font-summary';
target.appendChild(summary);
window.__duiTarget = target;
Promise.all([remote, binary, missing].map((face) => face.load().then(() => true, () => false)))
  .then(([remoteLoaded, binaryLoaded, missingLoaded]) => {
    const after = [
      fontCheck('400 10px "Runtime Remote"', 'r'),
      fontCheck('400 10px "Runtime Binary"', 'b'),
      fontCheck('400 10px "Runtime Missing"', 'm'),
      fontCheck('10px "No Such Family"', 'x'),
    ].join(',');
    summary.textContent = `before=${before} remote=${remoteLoaded}/${remote.status} binary=${binaryLoaded}/${binary.status} missing=${missingLoaded}/${missing.status} after=${after}`;
  });
"#
    .replace("__BINARY_BYTES__", &byte_list)
    .replace("__REMOTE__", RUNTIME_REMOTE_FONTFACE)
    .replace("__MISSING__", RUNTIME_MISSING_FONTFACE)
}

fn document_font_face<'a>(model: &'a Value, family: &str) -> &'a Value {
    model["documentStyle"]["fontFaces"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|face| face["family"] == family)
        .expect("runtime font face")
}

#[test]
fn runtime_fontface_url_binary_and_cache_miss_become_model_evidence() {
    use sha2::{Digest, Sha256};
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    let remote_font = generated_sfnt(500);
    let binary_font = generated_sfnt(300);
    write_fixture(
        root,
        &runtime_style_script(&runtime_fontface_script(&binary_font)),
    );
    let cache = root.join("remote-cache");
    let remote_sha = seed_remote_cache(&cache, RUNTIME_REMOTE_FONTFACE, "font/ttf", &remote_font);
    let binary_sha = format!("{:x}", Sha256::digest(&binary_font));
    let home = root.join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let report = root.join("runtime-fontface-report.json");
    let out = root.join("runtime-fontface.json");
    let (response, stderr) = run_expand_offline_with_home(
        root,
        &out,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let raw = report_json(&report);
    let rounds = raw["metrics"]["runtimeResourceRounds"]
        .as_array()
        .expect("runtime resource rounds");
    assert_eq!(rounds.len(), 2, "{rounds:?}");
    let evidence_faces = raw["fontFaces"].as_array().expect("worker font evidence");
    assert_eq!(evidence_faces.len(), 3, "{evidence_faces:?}");
    assert!(
        evidence_faces.iter().all(|face| face["inFontSet"] == true),
        "{evidence_faces:?}"
    );
    let missing_evidence = evidence_faces
        .iter()
        .find(|face| face["family"] == "Runtime Missing")
        .expect("missing face evidence");
    assert_eq!(missing_evidence["status"], "error", "{missing_evidence}");
    assert_eq!(
        missing_evidence["load"]["errorName"], "NetworkError",
        "{missing_evidence}"
    );

    let expanded_text = fs::read_to_string(&out).expect("expanded text");
    assert!(
        expanded_text.contains(
            "before=false,false,false,true remote=true/loaded binary=true/loaded missing=false/error after=true,true,false,true"
        ),
        "{expanded_text}"
    );
    let expanded = read_expanded(&out);
    let remote_face = document_font_face(&expanded, "Runtime Remote");
    assert_eq!(
        remote_face["screenEvidence"]["status"], "applies",
        "{remote_face}"
    );
    assert_eq!(
        remote_face["sources"][0]["kind"], "external",
        "{remote_face}"
    );
    assert_eq!(
        remote_face["sources"][0]["sha256"], remote_sha,
        "{remote_face}"
    );
    assert_eq!(
        remote_face["sources"][0]["bytes"],
        remote_font.len() as u64,
        "{remote_face}"
    );
    let remote_asset = remote_face["sources"][0]["asset"]
        .as_str()
        .expect("remote asset");
    assert_eq!(
        fs::read(out.parent().expect("output directory").join(remote_asset))
            .expect("materialized remote runtime font"),
        remote_font
    );

    let binary_face = document_font_face(&expanded, "Runtime Binary");
    assert_eq!(
        binary_face["screenEvidence"]["status"], "applies",
        "{binary_face}"
    );
    assert_eq!(binary_face["sources"][0]["kind"], "asset", "{binary_face}");
    assert_eq!(
        binary_face["sources"][0]["sha256"], binary_sha,
        "{binary_face}"
    );
    let binary_asset = binary_face["sources"][0]["asset"]
        .as_str()
        .expect("binary asset");
    assert_eq!(
        fs::read(out.parent().expect("output directory").join(binary_asset))
            .expect("materialized binary runtime font"),
        binary_font
    );

    let missing_face = document_font_face(&expanded, "Runtime Missing");
    assert_eq!(
        missing_face["screenEvidence"]["status"], "unknown",
        "{missing_face}"
    );
    assert_eq!(
        missing_face["sources"][0]["kind"], "external",
        "{missing_face}"
    );
    assert!(
        missing_face["sources"][0]["asset"].is_null(),
        "{missing_face}"
    );
    assert!(
        missing_face["screenEvidence"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("NetworkError") && reason.contains("offline")),
        "{missing_face}"
    );
    assert!(
        remote_resource_urls(&expanded)
            .iter()
            .any(|url| url == RUNTIME_REMOTE_FONTFACE),
        "{}",
        expanded["executedDocument"]["remoteResources"]
    );

    let tree = root.join("runtime-fontface-tree.json");
    let layout = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("layout-boxes")
        .arg(&out)
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--tree-out")
        .arg(&tree)
        .output()
        .expect("layout boxes runs");
    assert!(
        layout.status.success(),
        "layout failed: {}",
        String::from_utf8_lossy(&layout.stderr)
    );
    let layout: Value = serde_json::from_slice(&layout.stdout).expect("layout json");
    assert!(
        layout["fontAdvances"]["archivedRuns"]
            .as_u64()
            .is_some_and(|count| count >= 2),
        "{layout}"
    );
    assert!(
        layout["fontAdvances"]["verifiedAssets"]
            .as_u64()
            .is_some_and(|count| count >= 2),
        "{layout}"
    );
}

/// Runtime FontFace unicode-range descriptors parse per the CSS Syntax Level 3 <urange>
/// production and the CSS Fonts validation rules, covering every token form real input
/// produces (including the u <number-token> <number-token> form of U+2013-2014, which a
/// CSS parser library without unicode-range tokenization rejects) and rejecting invalid
/// input through the spec's SyntaxError path. Coverage is proven through document.fonts
/// check(): a covering but unloaded face answers false, a non-covering one true.
#[test]
fn runtime_fontface_unicode_range_forms_follow_the_spec() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    let script = r#"
const target = document.createElement('div');
const summary = document.createElement('p');
summary.id = 'urange-summary';
target.appendChild(summary);
window.__duiTarget = target;
const results = [];
const source = 'url("https://cdn.example.test/urange-probe.ttf")';
const probe = (label, unicodeRange, inside, outside) => {
  const face = new FontFace(`Probe ${label}`, source, { unicodeRange });
  face.loaded.catch(() => {});
  document.fonts.add(face);
  const font = `10px "Probe ${label}"`;
  const inCheck = document.fonts.check(font, String.fromCharCode(inside));
  const outCheck = outside === null ? '-' : String(document.fonts.check(font, String.fromCharCode(outside)));
  results.push(`${label}:${face.status}/${inCheck}/${outCheck}`);
};
probe('number-number', 'U+2013-2014', 0x2013, 0x2015);
probe('number-dimension', 'U+20-7e', 0x41, 0x7f);
probe('lowercase', 'u+1e00-1eff', 0x1e40, 0x1f00);
probe('wildcard', 'U+4??', 0x4ff, 0x500);
probe('wildcard-open', 'U+???', 0xabc, 0x1000);
probe('full', 'U+0-10FFFF', 0xfffd, null);
probe('single', 'U+A5', 0xa5, 0xa6);
probe('comma-list', 'U+20-7e,U+a1-a6,U+a8,U+2013-2014,U+2018-201a,U+2026,U+20ac,U+2122', 0x2014, 0x2015);
for (const [label, unicodeRange] of [
  ['over-max', 'U+110000'],
  ['reversed', 'U+30-20'],
  ['seven-digits', 'U+1234567'],
  ['wildcard-beyond', 'U+??????'],
  ['empty', ''],
  ['trailing-comma', 'U+20,'],
]) {
  const face = new FontFace(`Bad ${label}`, source, { unicodeRange });
  face.loaded.catch(() => {});
  results.push(`${label}:${face.status}`);
}
const setterFace = new FontFace('Probe Setter', source);
setterFace.loaded.catch(() => {});
let setterResult;
try {
  setterFace.unicodeRange = 'U+110000';
  setterResult = 'no-throw';
} catch (error) {
  setterResult = error.name;
}
setterFace.unicodeRange = 'U+20-7e';
results.push(`setter:${setterResult}/${setterFace.unicodeRange}`);
const realWorld = new FontFace(
  'Probe Realworld',
  'url("https://cdn.example.test/rw.woff2") format("woff2") tech(variations), local("Probe Local")',
  {
    weight: '100 900',
    style: 'oblique 10deg 20deg',
    width: '75% 100%',
    featureSettings: '"liga" 0, "smcp"',
    variationSettings: '"wght" 700, "wdth" 75',
    display: 'swap',
    ascentOverride: '90%',
    descentOverride: 'normal 25%',
    lineGapOverride: 'normal 100%',
    sizeAdjust: '75.5%',
  },
);
realWorld.loaded.catch(() => {});
results.push(`realworld:${realWorld.status}`);
summary.textContent = results.join(' ');
"#;
    write_fixture(root, &runtime_style_script(script));
    let cache = root.join("remote-cache");
    fs::create_dir_all(&cache).expect("cache");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let report = root.join("urange-report.json");
    let out = root.join("urange.json");
    let (response, stderr) = run_expand_offline_with_home(
        root,
        &out,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded_text = fs::read_to_string(&out).expect("expanded text");
    for expected in [
        "number-number:unloaded/false/true",
        "number-dimension:unloaded/false/true",
        "lowercase:unloaded/false/true",
        "wildcard:unloaded/false/true",
        "wildcard-open:unloaded/false/true",
        "full:unloaded/false/-",
        "single:unloaded/false/true",
        "comma-list:unloaded/false/true",
        "over-max:error",
        "reversed:error",
        "seven-digits:error",
        "wildcard-beyond:error",
        "empty:error",
        "trailing-comma:error",
        "setter:SyntaxError/U+20-7e",
        "realworld:unloaded",
    ] {
        assert!(
            expanded_text.contains(expected),
            "{expected} in {expanded_text}"
        );
    }
    let raw = report_json(&report);
    let evidence_faces = raw["fontFaces"].as_array().expect("worker font evidence");
    let comma_face = evidence_faces
        .iter()
        .find(|face| face["family"] == "Probe comma-list")
        .expect("comma list face evidence");
    assert_eq!(comma_face["status"], "unloaded", "{comma_face}");
    assert_eq!(
        comma_face["unicodeRange"],
        "U+20-7e, U+a1-a6, U+a8, U+2013-2014, U+2018-201a, U+2026, U+20ac, U+2122",
        "{comma_face}"
    );
}

#[test]
fn remote_font_binding_tracks_font_only_changes_across_executions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write_remote_stylesheet_fixture(root);
    let home = root.join("home");
    let cache = root.join("remote-cache");
    let sheet_sha = seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/css",
        b"@font-face{font-family:Probe;src:url(files/remote.woff2) format('woff2')}",
    );
    for (index, tag) in [1u8, 1, 2, 0].into_iter().enumerate() {
        // Same route, archive, CSS and URL throughout. Only the recorded font changes.
        let mut bytes = [tag; 68];
        if tag != 0 {
            bytes[..4].copy_from_slice(b"wOF2");
        }
        let digest = seed_remote_cache(&cache, REMOTE_FONT, "font/woff2", &bytes);
        let out = root.join(format!("attempt-{index}/output.json"));
        let (result, stderr) = run_expand_offline_with_home(root, &out, &cache, &home, &[]);
        assert_eq!(
            result["execution"]["status"], "executed",
            "{stderr} {result}"
        );
        let model = read_expanded(&out);
        let face = model["documentStyle"]["fontFaces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| f["family"] == "Probe");
        let asset = format!("asset-{digest}.woff2");
        let file = out.with_file_name(&asset);
        if tag == 0 {
            assert!(face.is_none());
            assert!(!file.exists());
        } else {
            let face = face.expect("screen-bound face");
            assert_eq!(face["screenEvidence"]["status"], "applies");
            assert_eq!(face["stylesheetSha256"], sheet_sha);
            assert_eq!(face["sources"][0]["asset"], asset);
            assert_eq!(fs::read(file).expect("output asset"), bytes);
            assert!(!root.join("model").join(asset).exists());
        }
    }
}
