//! Exercise the bundled document worker, including its network evidence.
use super::run_resource_fixture;
use serde_json::{Value, json};

const DIGEST: &str = "1ae044afddd9b669f0a5f2fba4ed038f3c6fbfec20185ae8224c6bdeeba9558f";
const MISSING: &[u8] = b"<!doctype html><title>Not found</title>";
const REMOTE: &str = "https://fonts.example/missing.woff2";

fn refused(url: &str, source: &str, environment: Value) {
    let result = run_resource_fixture(
        &format!(
            r#"new FontFace('Missing', 'url({url}) format("woff2")').load().catch(() => {{}});"#
        ),
        environment,
        &[("missing.woff2", MISSING)],
    );
    let requests = |key: &str| {
        result["network"][key]
            .as_array()
            .expect("ledger")
            .iter()
            .filter(|entry| entry["type"] == "font")
            .collect::<Vec<_>>()
    };
    assert!(requests("answered").is_empty());
    let failed = requests("failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["source"], source);
    assert_eq!(failed[0]["sha256"], DIGEST);
    assert!(
        failed[0]["reason"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    );
    if url == REMOTE {
        assert_eq!(failed[0]["finalUrl"], REMOTE)
    }
}

#[test]
fn a_served_file_that_is_no_font_is_recorded_as_refused() {
    refused("/missing.woff2", "local-file", json!({}));
}

#[test]
fn a_recorded_response_that_is_no_font_is_recorded_as_refused() {
    refused(
        REMOTE,
        "remote-resource",
        json!({"remoteFontResources":{(REMOTE):{
            "status":"fetched","requestOrigin":"https://dui.local","accessControlAllowOrigin":"*",
            "bodyBase64":"PCFkb2N0eXBlIGh0bWw+PHRpdGxlPk5vdCBmb3VuZDwvdGl0bGU+","sha256":DIGEST,"finalUrl":REMOTE
        }}}),
    );
}

#[test]
fn compressed_fonts_are_checked_before_selection_and_pending_stops_fallback() {
    let report = run_resource_fixture(
        r#"
        const add=(name,src)=>new FontFace(name,src).load().catch(()=>{});
        add("First",'local(Missing),url(/bad.woff2),url(/one.woff) format("woff")');
        add("Second",'url(/two.woff2) format("woff2")');
        add("Mismatch",'url(/two.woff2) format("woff")');
        add("Held",'url(https://fonts.example/later),url(/one.woff)');
    "#,
        json!({}),
        &[
            (
                "bad.woff2",
                include_bytes!(
                    "../../../../adapters/render-gpui/fixtures/page-fonts/fonts/DuiTestBroken.woff2"
                ),
            ),
            (
                "one.woff",
                include_bytes!(
                    "../../../../adapters/render-gpui/fixtures/page-fonts/fonts/DuiTestSans-Regular.woff"
                ),
            ),
            (
                "two.woff2",
                include_bytes!(
                    "../../../../adapters/render-gpui/fixtures/page-fonts/fonts/DuiTestSans-Regular.woff2"
                ),
            ),
        ],
    );
    let faces = report["fontFaces"].as_array().expect("font evidence");
    assert_eq!(faces.len(), 4);
    let first = &faces[0]["load"];
    assert_eq!(first["attempts"][0]["outcome"], "unavailable");
    assert_eq!(first["attempts"][1]["outcome"], "failure");
    assert_eq!(first["source"]["format"], "woff");
    assert_eq!(faces[1]["load"]["source"]["format"], "woff2");
    assert_eq!(faces[2]["load"]["errorName"], "NetworkError");
    assert_eq!(
        faces[2]["load"]["reason"],
        "the font data does not match its format hint"
    );
    assert_eq!(faces[3]["status"], "loading");
    assert_eq!(faces[3]["load"]["attempts"][0]["outcome"], "pending");
    assert_eq!(
        faces[3]["load"]["attempts"]
            .as_array()
            .expect("attempts")
            .len(),
        1
    );
}

#[test]
fn source_hints_caps_and_repeated_network_observations_survive_loading() {
    let report = run_resource_fixture(
        r#"
const make = (name, input) => {
  const face = new FontFace(name, input);
  document.fonts.add(face);
  face.load().catch(() => {});
};
make('One','local(Unavailable), url(/missing.woff2) format("woff2") tech(variations)');
make('Two','url(/missing.woff2) format("woff2")');
make('Three','url(/missing.woff2) format("woff2")');
make('Many', Array.from({length:18}, (_,i) => 'local(Name'+i+')').join(','));
"#,
        json!({}),
        &[("missing.woff2", MISSING)],
    );
    let faces = report["fontFaces"].as_array().expect("font evidence");
    assert_eq!(faces.len(), 4);
    assert_eq!(
        faces[0]["parsedSources"],
        json!([{"kind":"local","family":"Unavailable"},
            {"kind":"url","url":"/missing.woff2","format":"woff2","tech":["variations"]}])
    );
    let sources = faces[3]["parsedSources"]
        .as_array()
        .expect("capped sources");
    assert_eq!(sources.len(), 16);
    assert_eq!(sources[15]["family"], "Name15");
    let refused = report["network"]["failed"]
        .as_array()
        .expect("network evidence")
        .iter()
        .filter(|entry| entry["type"] == "font")
        .collect::<Vec<_>>();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["sha256"], DIGEST);
}

#[test]
fn shorthand_selects_the_live_face_and_keeps_syntax_errors() {
    let observed = super::evaluate(
        r#"
const face = new FontFace('Visits', 'local(Absent)', { style: 'italic', weight: '700', stretch: 'condensed' });
document.fonts.add(face);
const wanted = 'italic small-caps 700 condensed 16px Visits';
const seen = [document.fonts.check(wanted,'M'),document.fonts.check('16px Unrelated','M')];
for (const attempt of [
  () => document.fonts.check('invalid'),
  () => document.fonts.load('invalid'),
  () => new FontFace('Empty', '').loaded
]) {
  try { await attempt(); seen.push('accepted'); }
  catch (error) { seen.push(error.name); }
}
return seen;"#,
    );
    assert_eq!(
        observed,
        json!([false, true, "SyntaxError", "SyntaxError", "SyntaxError"])
    );
}
