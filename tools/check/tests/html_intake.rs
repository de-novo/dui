//! Replay frozen HTML intake reports without following archived paths or launching a viewer.
//! This verifies the records, not the pixels or today's GPUI behavior.
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const SUMMARY: &str = include_str!("../../../.github/pr-evidence/html-intake/summary.json");
const CRITICAL: &str = include_str!("../../../.github/pr-evidence/html-intake/critical.json");
const PAGES: [(&str, &str); 4] = [
    ("index", "/"),
    ("architecture", "/architecture.html"),
    ("cli", "/cli.html"),
    ("examples", "/examples.html"),
];
const OVERLAY: &str = "/examples.html#overlay:manifest-dialog";

#[derive(Deserialize)]
struct Summary {
    baseline: Run,
    current: Run,
    visual: Visual,
}
#[derive(Deserialize)]
struct Run {
    facts: Facts,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    routes: Vec<String>,
    node_labels: Vec<String>,
    img: u64,
    table: u64,
    dialog: u64,
    present: u64,
    assets: Vec<String>,
}
#[derive(Deserialize)]
struct Visual {
    routes: BTreeMap<String, Capture>,
}
#[derive(Deserialize)]
struct Capture {
    pixel: Pixel,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pixel {
    comparable: bool,
    width: u64,
    height: u64,
    mismatched_pixels: u64,
    pixel_ratio: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    expected: Content,
    actual: Content,
    missing_headings: Vec<String>,
    tables_equal: bool,
    matching_pixel_fraction: f64,
}
#[derive(Deserialize)]
struct Content {
    headings: Vec<String>,
    tables: Vec<Vec<Vec<String>>>,
}

fn replay(summary: &str, critical: &str) -> Result<(), String> {
    let report: Summary = serde_json::from_str(summary).map_err(|e| format!("summary {e}"))?;
    let records: BTreeMap<String, Record> =
        serde_json::from_str(critical).map_err(|e| format!("critical {e}"))?;
    let routes = PAGES.map(|(_, route)| route);
    let expected: BTreeSet<_> = routes.into_iter().chain([OVERLAY]).collect();
    for (name, run) in [("baseline", report.baseline), ("current", report.current)] {
        let facts = run.facts;
        for (field, values) in [("routes", facts.routes), ("graph", facts.node_labels)] {
            if values.len() != expected.len()
                || values.iter().map(String::as_str).collect::<BTreeSet<_>>() != expected
            {
                return Err(format!("{name} {field}"));
            }
        }
        if facts.img < 3 || facts.table < 3 || facts.dialog == 0 || facts.present == 0 {
            return Err(format!("{name} model"));
        }
        let assets: BTreeSet<_> = facts
            .assets
            .iter()
            .filter(|s| s.starts_with("asset-"))
            .collect();
        if assets.len() < 4 {
            return Err(format!("{name} assets"));
        }
    }
    // Only the critical report contains the two overlay comparisons.
    if report.visual.routes.len() != 8 || records.len() != 10 {
        return Err("unexpected capture count".into());
    }
    for (device, width, height) in [("desktop", 1440, 920), ("mobile", 390, 844)] {
        for (slug, route) in PAGES.into_iter().chain([("overlay", OVERLAY)]) {
            let key = format!("{device}:{slug}");
            let record = records.get(&key).ok_or_else(|| key.clone())?;
            let missing: Vec<_> = record
                .expected
                .headings
                .iter()
                .filter(|heading| !record.actual.headings.contains(heading))
                .cloned()
                .collect();
            if missing != record.missing_headings
                || !missing.is_empty()
                || record.tables_equal != (record.expected.tables == record.actual.tables)
                || !record.tables_equal
                || !(0.0..=1.0).contains(&record.matching_pixel_fraction)
            {
                return Err(format!("{key} critical"));
            }
            if route == OVERLAY {
                continue;
            }
            let capture = report
                .visual
                .routes
                .get(&format!("{device}:{route}"))
                .ok_or_else(|| key.clone())?;
            let p = &capture.pixel;
            let area = width * height;
            if !p.comparable
                || (p.width, p.height) != (width, height)
                || p.mismatched_pixels > area
                || (p.pixel_ratio - (1.0 - p.mismatched_pixels as f64 / area as f64)).abs()
                    > f64::EPSILON
                || (p.pixel_ratio - record.matching_pixel_fraction).abs() > f64::EPSILON
            {
                return Err(format!("{key} pixels"));
            }
        }
    }
    Ok(())
}

#[test]
fn html_intake_validate_html_intake() {
    replay(SUMMARY, CRITICAL).expect("frozen reports agree");
}

#[test]
fn html_intake_validate_html_intake_bad_inputs() {
    for input in ["", "{", "{}", "null"] {
        assert!(replay(input, CRITICAL).is_err());
        assert!(replay(SUMMARY, input).is_err());
    }
}

#[test]
fn html_intake_validate_html_intake_corruption() {
    use serde_json::{Value, json};
    for (path, value, reason) in [
        ("/baseline/facts/routes/4", json!("/"), "baseline routes"),
        (
            "/current/facts/nodeLabels/0",
            json!("/else"),
            "current graph",
        ),
        (
            "/current/facts/assets",
            json!(vec!["asset-a"; 4]),
            "current assets",
        ),
        ("/baseline/facts/present", json!(0), "baseline model"),
        (
            "/visual/routes/mobile:~1/pixel/width",
            json!(1440),
            "mobile:index pixels",
        ),
        (
            "/visual/routes/desktop:~1/pixel/mismatchedPixels",
            json!(u64::MAX),
            "desktop:index pixels",
        ),
    ] {
        let mut data: Value = serde_json::from_str(SUMMARY).expect("summary");
        *data.pointer_mut(path).expect("existing field") = value;
        assert_eq!(replay(&data.to_string(), CRITICAL), Err(reason.into()));
    }
    for (path, value, reason) in [
        (
            "/mobile:overlay/missingHeadings",
            json!(["missing"]),
            "mobile:overlay critical",
        ),
        (
            "/desktop:cli/actual/tables",
            json!([]),
            "desktop:cli critical",
        ),
        (
            "/mobile:index/matchingPixelFraction",
            json!(0.0),
            "mobile:index pixels",
        ),
    ] {
        let mut data: Value = serde_json::from_str(CRITICAL).expect("critical");
        *data.pointer_mut(path).expect("existing field") = value;
        assert_eq!(replay(SUMMARY, &data.to_string()), Err(reason.into()));
    }
}
