use super::{ledger, load, loaded, module, never_requested, only_image, png};
use serde_json::{Value, json};

fn selected(report: &Value, name: &str, width: u32, height: u32) {
    let image = only_image(report);
    loaded(image, width, height);
    assert_eq!(
        image["currentSrc"],
        format!("https://generated.example/{name}")
    );
}

fn request_count(report: &Value) -> usize {
    ledger(report)
        .filter(|entry| entry["type"] == "img")
        .count()
}

#[test]
fn detached_srcset_selects_one_density() {
    let script = r#"
    const image = new Image();
    image.srcset = '/one.png 1x, /two.png 2x';
  "#;
    let report = load(
        script,
        &[("one.png", png(12, 13)), ("two.png", png(24, 26))],
    );
    let image = only_image(&report);
    assert_eq!(image["connected"], false);
    assert_eq!(image["srcset"], "/one.png 1x, /two.png 2x");
    selected(&report, "one.png", 12, 13);
    assert_eq!(request_count(&report), 1);
    never_requested(&report, "two.png");
}

#[test]
fn src_supplies_default_density() {
    let script = r#"
    const image = new Image();
    image.src = '/one.png';
    image.srcset = '/two.png 2x';
  "#;
    let report = load(
        script,
        &[("one.png", png(10, 11)), ("two.png", png(20, 22))],
    );
    selected(&report, "one.png", 10, 11);
    assert_eq!(request_count(&report), 1);
    never_requested(&report, "two.png");
}

#[test]
fn bare_candidate_wins_over_src() {
    let script = r#"
    const image = new Image();
    image.src = '/fallback.png';
    image.srcset = '/primary.png';
  "#;
    let report = load(
        script,
        &[("primary.png", png(14, 15)), ("fallback.png", png(28, 30))],
    );
    selected(&report, "primary.png", 14, 15);
}

#[test]
fn invalid_candidate_leaves_src_available() {
    let script = r#"
    const image = new Image();
    image.src = '/fallback.png';
    image.srcset = '/bad.png 1.x';
  "#;
    let report = load(script, &[("fallback.png", png(16, 17))]);
    selected(&report, "fallback.png", 16, 17);
    never_requested(&report, "bad.png");
}

#[test]
fn width_descriptors_use_known_size() {
    let script = r#"
    const image = new Image();
    image.sizes = '300px';
    image.srcset = '/small.png 300w, /large.png 600w';
  "#;
    let report = load(
        script,
        &[("small.png", png(30, 31)), ("large.png", png(60, 62))],
    );
    selected(&report, "small.png", 30, 31);
    assert_eq!(request_count(&report), 1);
    never_requested(&report, "large.png");
}

#[test]
fn unknown_length_leaves_selection_pending() {
    let script = r#"
    const image = new Image();
    image.sizes = '10ch';
    image.srcset = '/small.png 300w';
  "#;
    let report = load(script, &[("small.png", png(3, 4))]);
    let image = only_image(&report);
    assert_eq!(image["status"], "pending");
    assert_eq!(image["reason"], "srcset-selection-unknown");
    assert_eq!(image["currentSrc"], "");
    assert_eq!(request_count(&report), 0);
}

#[test]
fn detached_lazy_image_waits_for_connection() {
    let script = r#"
    const image = new Image();
    image.setAttribute('loading', 'lazy');
    image.src = '/red.png';
  "#;
    let report = load(script, &[("red.png", png(5, 4))]);
    let image = only_image(&report);
    assert_eq!(image["status"], "pending");
    assert_eq!(image["reason"], "not-connected");
    assert_eq!(image["complete"], false);
    assert_eq!(image["currentSrc"], "");
    assert_eq!(request_count(&report), 0);
}

#[test]
fn media_condition_changes_selection_and_density() {
    let script = r#"
    const image = new Image();
    image.sizes = '(max-width: 500px) 200px, 400px';
    image.srcset = '/small.png 200w, /large.png 800w';
  "#;
    let files = [("small.png", png(20, 21)), ("large.png", png(80, 82))];
    let narrow = module("", script, &files, 400, json!({}));
    selected(&narrow, "small.png", 20, 21);
    let wide = module("", script, &files, 1024, json!({}));
    selected(&wide, "large.png", 40, 41);
}
