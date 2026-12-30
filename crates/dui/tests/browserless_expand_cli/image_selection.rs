//! Responsive image selection through the built client, execution report and expanded model.

use crate::expanded::{
    element_with_id, expanded_root, expanded_text, find_element_by_tag, literal_prop, report_json,
};
use crate::fixture::{run_expand_with_size, write_fixture};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{fs, path::Path};

// Generated lossless (19×11) and lossy (37×23) WebPs from image-loading.test.mjs.
const SMALL: &str = "UklGRh4AAABXRUJQVlA4TBEAAAAvEoACAAdQ2lIUpf+BiOh/AAA=";
const LARGE: &str = "UklGRkoAAABXRUJQVlA4ID4AAABQAwCdASolABcAPpFGnkslo6KhpWgAsBIJZwDO3oAAK/fDcAD+15X/9izlsC8f/+YJ/Lr5dcq9XQEIgAAAAA==";
const WIDTHS: &str = "/small.webp 19w, /large.webp 37w";

fn project(sources: &str) -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const image = new Image();
const result = document.createElement('p');
let loads = 0;
let errors = 0;
function show() {
  result.textContent = [loads, errors, image.currentSrc, image.naturalWidth, image.naturalHeight].join('|');
}
image.onload = () => { loads++; show(); };
image.onerror = () => { errors++; show(); };
__SOURCES__
main.append(image, result);
document.body.append(main);
setTimeout(show, 10);
"#;
    write_fixture(directory.path(), &script.replace("__SOURCES__", sources));
    let dist = directory.path().join("project/dist");
    for (name, encoded) in [("small.webp", SMALL), ("large.webp", LARGE)] {
        fs::write(dist.join(name), STANDARD.decode(encoded).expect("WebP")).expect("local image");
    }
    directory
}

fn execute(root: &Path, width: u32, height: u32) -> (Value, Value) {
    let out = root.join(format!("expanded-{width}.json"));
    let path = root.join(format!("report-{width}.json"));
    let (response, stderr) = run_expand_with_size(
        root,
        &out,
        width,
        height,
        &[
            "--execute",
            "--execution-report",
            path.to_str().expect("report path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let images = report["images"].as_array().expect("image evidence");
    assert_eq!(images.len(), 1, "{images:?}");
    assert_eq!(images[0]["connected"], true);
    (
        expanded_root(&out, "src/routes/login.tsx#LoginCard"),
        report,
    )
}

fn image_requests<'a>(report: &'a Value, kind: &str) -> Vec<&'a Value> {
    report["network"][kind]
        .as_array()
        .expect("network ledger")
        .iter()
        .filter(|row| row["type"] == "img")
        .collect()
}

fn loaded(root: &Path, tree: &Value, report: &Value, path: &str, width: u32, height: u32) {
    let url = format!("https://dui.local{path}");
    let image = &report["images"][0];
    assert_eq!(image["status"], "loaded", "{image}");
    assert_eq!(image["complete"], true);
    assert_eq!(image["currentSrc"], url);
    assert_eq!(image["url"], url);
    assert_eq!(image["naturalWidth"], width);
    assert_eq!(image["naturalHeight"], height);
    let result = find_element_by_tag(tree, "p").expect("page observation");
    assert_eq!(expanded_text(result), format!("1|0|{url}|{width}|{height}"));

    let answered = image_requests(report, "answered");
    assert_eq!(answered.len(), 1, "{answered:?}");
    assert_eq!(answered[0]["source"], "local-file");
    assert_eq!(answered[0]["url"], path);
    for kind in ["pending", "failed"] {
        assert!(
            image_requests(report, kind).is_empty(),
            "{}",
            report["network"]
        );
    }

    let node = find_element_by_tag(tree, "img").expect("executed image");
    assert_eq!(literal_prop(node, "data-dui-image-status"), Some("loaded"));
    assert_eq!(literal_prop(node, "data-dui-image-path"), Some(path));
    // Model literals can round-trip as integers or floating-point numbers.
    for (prop, expected) in [("intrinsicWidth", width), ("intrinsicHeight", height)] {
        assert_eq!(
            node["props"][prop]["value"].as_f64(),
            Some(f64::from(expected)),
            "{node}"
        );
    }
    let asset = literal_prop(node, "assetSrc").expect("materialized image");
    assert_eq!(
        fs::read(root.join(asset)).expect("expanded asset"),
        fs::read(root.join("project/dist").join(path.trim_start_matches('/')))
            .expect("chosen WebP")
    );
}

#[test]
fn sizes_selects_a_different_local_image_in_the_same_build_at_each_viewport() {
    let directory = project(&format!(
        "image.sizes = '(max-width: 500px) 19px, 37px'; image.srcset = '{WIDTHS}';"
    ));
    let root = directory.path();
    let (tree, report) = execute(root, 390, 844);
    loaded(root, &tree, &report, "/small.webp", 19, 11);
    let (tree, report) = execute(root, 1440, 920);
    loaded(root, &tree, &report, "/large.webp", 37, 23);
}

#[test]
fn src_supplies_the_default_density_when_srcset_only_offers_double_density() {
    let directory = project("image.src = '/small.webp'; image.srcset = '/large.webp 2x';");
    let root = directory.path();
    let (tree, report) = execute(root, 390, 844);
    loaded(root, &tree, &report, "/small.webp", 19, 11);
}

#[test]
fn an_unproven_source_size_leaves_selection_pending_without_requesting_either_file() {
    let directory = project(&format!("image.sizes = '10ch'; image.srcset = '{WIDTHS}';"));
    let (tree, report) = execute(directory.path(), 390, 844);
    let image = &report["images"][0];
    assert_eq!(image["srcset"], WIDTHS);
    assert_eq!(image["status"], "pending", "{image}");
    assert_eq!(image["reason"], "srcset-selection-unknown");
    assert_eq!(image["complete"], false);
    assert_eq!(image["currentSrc"], "");
    assert_eq!(image["naturalWidth"], 0);
    assert_eq!(image["naturalHeight"], 0);
    for kind in ["answered", "pending", "failed"] {
        assert!(
            image_requests(&report, kind).is_empty(),
            "{}",
            report["network"]
        );
    }
    let result = find_element_by_tag(&tree, "p").expect("page observation");
    assert_eq!(expanded_text(result), "0|0||0|0");
    let node = find_element_by_tag(&tree, "img").expect("pending image");
    assert_eq!(literal_prop(node, "data-dui-image-status"), Some("pending"));
    assert_eq!(
        literal_prop(node, "data-dui-image-reason"),
        Some("srcset-selection-unknown")
    );
    for key in [
        "assetSrc",
        "data-dui-image-path",
        "intrinsicWidth",
        "intrinsicHeight",
    ] {
        assert!(node["props"].get(key).is_none(), "{node}");
    }
}

#[test]
fn unreadable_raster_data_fires_error_rejects_decode_and_never_materializes_dimensions() {
    let directory = project(
        r#"
image.src = 'data:image/gif;base64,R0lGOTBhAQACAA==';
image.decode().then(() => main.title = 'decoded', error => main.title = error.name);
"#,
    );
    let (tree, report) = execute(directory.path(), 390, 844);
    let state = &report["images"][0];
    assert_eq!(state["status"], "failed", "{state}");
    assert_eq!(state["complete"], true);
    assert_eq!(state["naturalWidth"], 0);
    assert_eq!(state["naturalHeight"], 0);
    let result = find_element_by_tag(&tree, "p").expect("observation");
    assert!(
        expanded_text(result).starts_with("0|1|data:image/gif;"),
        "{result}"
    );
    let main = find_element_by_tag(&tree, "main").expect("root");
    assert_eq!(literal_prop(main, "title"), Some("EncodingError"));
    let image = find_element_by_tag(&tree, "img").expect("failed image");
    assert_eq!(literal_prop(image, "data-dui-image-status"), Some("failed"));
    assert!(image["props"].get("assetSrc").is_none(), "{image}");
    assert_eq!(image_requests(&report, "answered").len(), 1);
    assert!(image_requests(&report, "failed").is_empty());
}

#[test]
fn host_picture_inspection_does_not_invoke_a_page_override() {
    let directory = project(
        r#"
image.matches = () => { throw new Error("page-only matches") };
image.src='/small.webp';
"#,
    );
    let (tree, report) = execute(directory.path(), 390, 844);
    loaded(directory.path(), &tree, &report, "/small.webp", 19, 11);
}

#[test]
fn a_single_double_density_candidate_preserves_css_pixels_when_the_file_is_copied() {
    let directory = project("image.srcset = '/large.webp 2x';");
    for (width, height) in [(390, 844), (1440, 920)] {
        let (tree, report) = execute(directory.path(), width, height);
        loaded(directory.path(), &tree, &report, "/large.webp", 18, 11);
    }
}

#[test]
fn a_pending_choice_cannot_materialize_the_unused_fallback() {
    let directory = project(&format!(
        "image.src = '/small.webp'; image.sizes = '10ch'; image.srcset = '{WIDTHS}';"
    ));
    let (tree, report) = execute(directory.path(), 390, 844);
    assert_eq!(report["images"][0]["reason"], "srcset-selection-unknown");
    let node = find_element_by_tag(&tree, "img").expect("pending image");
    for name in [
        "assetSrc",
        "intrinsicWidth",
        "intrinsicHeight",
        "data-dui-image-path",
    ] {
        assert!(node["props"].get(name).is_none(), "{name}: {node}");
    }
    for kind in ["pending", "answered", "failed"] {
        assert!(image_requests(&report, kind).is_empty(), "{report}");
    }
}

#[test]
fn page_attributes_cannot_substitute_a_different_file_or_status_for_the_chosen_candidate() {
    let directory = project(
        r#"
image.setAttribute("data-dui-image-status","pending");
image.setAttribute("data-dui-image-path","/small.webp");
image.src="/large.webp";
"#,
    );
    let (tree, report) = execute(directory.path(), 390, 844);
    loaded(directory.path(), &tree, &report, "/large.webp", 37, 23);
}

#[test]
fn svg_axis_and_view_box_survive_density_correction_and_materialization() {
    let directory = project("image.srcset = '/aspect.svg 2x';");
    fs::write(
        directory.path().join("project/dist/aspect.svg"),
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="200" viewBox="0 0 100 50"/>"#,
    )
    .expect("sized SVG");
    for (width, height) in [(390, 844), (1440, 920)] {
        let (tree, report) = execute(directory.path(), width, height);
        loaded(directory.path(), &tree, &report, "/aspect.svg", 100, 50);
    }
}

#[test]
fn ratio_only_svg_uses_a_css_viewport_and_zero_is_a_measured_side() {
    for (attributes, width, height) in [
        ("viewBox='0 0 48 32'", 225, 150),
        ("width='0' height='80'", 0, 40),
        ("height='60'", 300, 30),
    ] {
        let directory = project("image.srcset = '/viewport.svg 2x';");
        fs::write(
            directory.path().join("project/dist/viewport.svg"),
            format!("<svg xmlns='http://www.w3.org/2000/svg' {attributes}/>"),
        )
        .expect("SVG");
        let (tree, report) = execute(directory.path(), 390, 844);
        loaded(
            directory.path(),
            &tree,
            &report,
            "/viewport.svg",
            width,
            height,
        );
    }
}

/// A landing page of the Astro theme Payflo has its hero and its cards in elements that an
/// entrance animation moves, with `loading=lazy` on their pictures.
#[test]
fn a_page_at_rest_has_the_lazy_pictures_that_a_scroll_to_its_end_loads() {
    let directory = project(
        r#"
const style = document.createElement('style');
style.textContent = '@keyframes in{to{transform:none}}.in{transform:translateY(40px);animation:in .8s forwards}';
document.head.append(style);
image.src = '/small.webp';
main.innerHTML = `
  <div class="in"><img id="moving" loading="lazy" src="/large.webp"></div>
  <div style="height:9000px"></div>
  <img id="below" loading="lazy" src="/large.webp">
  <img id="invisible" loading="lazy" src="/large.webp" style="visibility:hidden">
  <div style="display:none"><img id="no-box" loading="lazy" src="/large.webp"></div>`;
for (const lazy of main.querySelectorAll('img')) {
  lazy.onload = () => { lazy.title = `loaded ${lazy.naturalWidth}`; };
}
"#,
    );
    let root = directory.path();
    let out = root.join("lazy.json");
    let path = root.join("lazy-report.json");
    let arguments = [
        "--execute",
        "--execution-report",
        path.to_str().expect("path"),
    ];
    let (response, stderr) = run_expand_with_size(root, &out, 390, 844, &arguments);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    for (id, loads) in [
        ("moving", true),
        ("below", true),
        ("invisible", true),
        ("no-box", false),
    ] {
        let image = element_with_id(&tree, id).expect("picture");
        assert_eq!(
            literal_prop(image, "title"),
            loads.then_some("loaded 37"),
            "{id}"
        );
        assert_eq!(literal_prop(image, "assetSrc").is_some(), loads, "{id}");
    }
}
