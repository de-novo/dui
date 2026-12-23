//! Edits against a fresh extraction, and what is read again.

use super::{TOKENS, color_value, expect_color, paper_theme, project, screen, write};
use dui_core::source_model::StyleProperty as P;
use dui_lang_typescript::{ParseCache, extract, extract_incremental};
use std::fs;
use std::path::Path;

#[test]
fn imported_css_edits_match_a_fresh_extraction() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    project(root, &paper_theme(""), TOKENS);
    let entry = root.join("src/App.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    let initial_background = color_value(
        initial
            .document_style
            .as_ref()
            .and_then(|document| document.body.as_ref())
            .expect("body"),
        P::Background,
    )
    .clone();
    write(
        root,
        "src/tokens.css",
        ":root {\n  --surface: #102030;\n  --ink: #f7f4ee;\n}\n",
    );
    let (updated, stats) = extract_incremental(root, &entry, &mut cache).expect("updated");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(updated, fresh);
    assert_ne!(
        color_value(
            updated
                .document_style
                .as_ref()
                .and_then(|document| document.body.as_ref())
                .expect("body"),
            P::Background,
        ),
        &initial_background
    );
    assert!(
        stats.parsed.iter().any(|path| path == "src/tokens.css"),
        "imported stylesheet must be reparsed: {:?}",
        stats.parsed
    );
    expect_color(
        updated
            .document_style
            .as_ref()
            .unwrap()
            .body
            .as_ref()
            .unwrap(),
        P::Background,
        "#102030",
    );
}

#[test]
fn unchanged_sheets_reuse_document_style_and_css_edits_match_cold() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let mut imports = String::new();
    for index in 0..32 {
        write(
            root,
            &format!("src/extra-{index}.css"),
            &format!(
                ".extra-{index} {{ color: #112233; background-color: #445566; }}\n:root {{ --extra-{index}: #010203; }}\n"
            ),
        );
        imports.push_str(&format!("@import \"./extra-{index}.css\";\n"));
    }
    write(root, "src/tokens.css", TOKENS);
    write(root, "src/app.css", &paper_theme(&imports));
    write(
        root,
        "src/App.tsx",
        &screen("./app.css", "<main>Paper</main>"),
    );
    let entry = root.join("src/App.tsx");
    let log_path = root.join("phases.jsonl");
    struct StopLog;
    impl Drop for StopLog {
        fn drop(&mut self) {
            dui_lang_typescript::set_extract_phase_log(None);
        }
    }
    let _stop = StopLog;
    dui_lang_typescript::set_extract_phase_log(Some(log_path.clone()));

    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    write(
        root,
        "src/App.tsx",
        &screen("./app.css", "<main>Paper edited</main>"),
    );
    let (edited, stats) = extract_incremental(root, &entry, &mut cache).expect("edited");
    assert_eq!(edited.document_style, initial.document_style);
    assert!(
        stats.parsed.iter().any(|path| path == "src/App.tsx"),
        "the text edit must be parsed: {:?}",
        stats.parsed
    );
    assert!(
        stats.reused.iter().any(|path| path == "src/tokens.css"),
        "unchanged sheets stay parsed: {:?}",
        stats.reused
    );
    let cold_text = extract(root, &entry).expect("cold text");
    assert_eq!(cold_text.document_style, edited.document_style);

    write(
        root,
        "src/tokens.css",
        ":root {\n  --surface: #102030;\n  --ink: #f7f4ee;\n}\n",
    );
    let (css_warm, _) = extract_incremental(root, &entry, &mut cache).expect("css warm");
    let css_cold = extract(root, &entry).expect("css cold");
    assert_eq!(css_warm.document_style, css_cold.document_style);
    expect_color(
        css_warm
            .document_style
            .as_ref()
            .and_then(|document| document.body.as_ref())
            .expect("body"),
        P::Background,
        "#102030",
    );

    let log = fs::read_to_string(&log_path).expect("phase log");
    let supplement = phase_ms(&log, "document_style_supplement");
    let totals = phase_ms(&log, "document_style");
    assert!(
        supplement.len() >= 5,
        "expected five document walks, got {supplement:?}\n{log}"
    );
    let cached_text = supplement[1];
    let uncached_text = supplement[2];
    eprintln!(
        "document_style_ms initial={} cached_text={} uncached_text={} css_warm={} css_cold={}",
        totals.first().copied().unwrap_or(0.0),
        totals.get(1).copied().unwrap_or(0.0),
        totals.get(2).copied().unwrap_or(0.0),
        totals.get(3).copied().unwrap_or(0.0),
        totals.get(4).copied().unwrap_or(0.0),
    );
    eprintln!(
        "document_style_supplement_ms initial={} cached_text={cached_text} uncached_text={uncached_text} css_warm={} css_cold={}",
        supplement.first().copied().unwrap_or(0.0),
        supplement[3],
        supplement[4]
    );
    assert!(
        cached_text < uncached_text,
        "unchanged sheets still solved the cascade: cached {cached_text} ms, cold {uncached_text} ms"
    );
}

fn phase_ms(log: &str, phase: &str) -> Vec<f64> {
    let needle = format!("\"phase\":\"{phase}\"");
    log.lines()
        .filter_map(|line| {
            if !line.contains(&needle) {
                return None;
            }
            let marker = "\"ms\":";
            let start = line.find(marker)? + marker.len();
            let rest = &line[start..];
            let end = rest.find([',', '}']).unwrap_or(rest.len());
            rest[..end].parse().ok()
        })
        .collect()
}

#[test]
fn document_links_are_read_once_per_extraction() {
    let dir = tempfile::tempdir().expect("tempdir");
    project(dir.path(), &paper_theme(""), TOKENS);
    write(
        dir.path(),
        "index.html",
        "<html><head><link rel=\"stylesheet\" href=\"./print.css\"></head><body></body></html>",
    );
    let log = dir.path().join("phases.jsonl");
    dui_lang_typescript::set_extract_phase_log(Some(log.clone()));
    let extracted = extract(dir.path(), Path::new("src/App.tsx"));
    dui_lang_typescript::set_extract_phase_log(None);
    extracted.expect("extract");
    let phases = fs::read_to_string(log).expect("phases");
    assert_eq!(
        phases.matches("\"external_stylesheet_scan\"").count(),
        1,
        "{phases}"
    );
}
