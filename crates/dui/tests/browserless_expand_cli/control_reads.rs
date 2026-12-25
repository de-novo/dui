//! Sizes of form controls.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{
    element_with_id, expanded_root, find_element_by_class, find_element_by_tag, report_json,
    style_entries,
};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use crate::runtime_fixture::runtime_style_script;

#[test]
fn native_textarea_height_read_is_finite_while_width_reads_stay_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.control { display: block; appearance: auto; font-size: 10px; line-height: normal; padding: 8px; border: 1px solid; margin: 0; box-sizing: content-box; aspect-ratio: auto; } .inline-control { appearance: auto; font-size: 10px; line-height: normal; padding: 8px; border: 1px solid; margin: 0; box-sizing: content-box; aspect-ratio: auto; } .probe { display: block; height: 10px; margin: 0; }';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const field = document.createElement('textarea');
field.className = 'control';
field.setAttribute('rows', '4');
const inline = document.createElement('textarea');
inline.className = 'inline-control';
inline.setAttribute('rows', '3');
const probe = document.createElement('div');
probe.className = 'probe';
root.append(field, inline, probe);
document.body.appendChild(root);
field.setAttribute('data-metrics', [field.offsetHeight, field.offsetWidth, field.getBoundingClientRect().width].join(','));
inline.setAttribute('data-metrics', [inline.offsetHeight, inline.offsetWidth].join(','));
"#,
    );
    let out = directory.path().join("control-height.json");
    let report = directory.path().join("control-height-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    let by_api_and_control = |api: &str, index: usize| {
        reads
            .iter()
            .find(|read| {
                read["api"] == api
                    && read["xpath"]
                        .as_str()
                        .is_some_and(|xpath| xpath.ends_with(&format!("textarea[{index}]")))
            })
            .unwrap_or_else(|| panic!("missing {api} for textarea[{index}]: {reads:?}"))
    };
    // Chrome 161, 10px/normal, with the same packaged Roboto Mono. Each
    // row is 13px (12px with macOS Menlo), plus 18px padding and borders.
    assert_eq!(
        by_api_and_control("offsetHeight", 1)["answer"],
        70,
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("offsetHeight", 1)["status"],
        "known",
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("offsetWidth", 1)["status"],
        "unknown",
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("offsetWidth", 1)["metricUnavailable"],
        true,
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("getBoundingClientRect", 1)["status"],
        "unknown",
        "{reads:?}"
    );
    let inline_height = by_api_and_control("offsetHeight", 2);
    assert_eq!(inline_height["answer"], 57, "{reads:?}");
    assert_eq!(inline_height["status"], "known", "{reads:?}");
    let inline_width = by_api_and_control("offsetWidth", 2);
    assert_eq!(inline_width["status"], "unknown", "{reads:?}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let field = find_element_by_class(&root, "control").expect("control");
    assert_eq!(
        field["props"]["data-metrics"]["value"], "70,NaN,NaN",
        "{field}"
    );
    let inline = find_element_by_class(&root, "inline-control").expect("inline control");
    assert_eq!(
        inline["props"]["data-metrics"]["value"], "57,NaN",
        "{inline}"
    );
    let rounds = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("layout rounds");
    assert!(
        rounds
            .iter()
            .any(|round| round["unresolvedMeasurementEvidence"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|row| row["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|reason| {
                        reason.as_str().is_some_and(|text| {
                            text.contains("control-average-char-width-unproven")
                        })
                    }))),
        "{report}"
    );
}

#[test]
fn textarea_rows_inside_atomic_inline_flex_keep_only_height_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.atomic { display: inline-flex; align-items: flex-start; margin: 0; } .control { appearance: auto; font-size: 10px; line-height: normal; padding: 8px; border: 1px solid; margin: 0; box-sizing: content-box; aspect-ratio: auto; }';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const atomic = document.createElement('div');
atomic.className = 'atomic';
const field = document.createElement('textarea');
field.className = 'control';
field.setAttribute('rows', '2');
atomic.appendChild(field);
root.appendChild(atomic);
document.body.appendChild(root);
field.setAttribute('data-metrics', [field.offsetHeight, field.offsetWidth, field.getBoundingClientRect().width, atomic.offsetWidth, atomic.getBoundingClientRect().width].join(','));
"#,
    );
    let out = directory.path().join("atomic-control-height.json");
    let report = directory.path().join("atomic-control-height-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    let by_api_and_xpath = |api: &str, suffix: &str| {
        reads
            .iter()
            .find(|read| {
                read["api"] == api
                    && read["xpath"]
                        .as_str()
                        .is_some_and(|xpath| xpath.ends_with(suffix))
            })
            .unwrap_or_else(|| panic!("missing {api} for {suffix}: {reads:?}"))
    };
    let height = by_api_and_xpath("offsetHeight", "textarea[1]");
    assert_eq!(height["status"], "known", "{reads:?}");
    assert_eq!(height["answer"], 44, "{reads:?}");
    for (api, suffix) in [
        ("offsetWidth", "textarea[1]"),
        ("getBoundingClientRect", "textarea[1]"),
        ("offsetWidth", "div[1]"),
        ("getBoundingClientRect", "div[1]"),
    ] {
        assert_eq!(
            by_api_and_xpath(api, suffix)["status"],
            "unknown",
            "{api} {suffix}: {reads:?}"
        );
    }
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let field = find_element_by_class(&root, "control").expect("control");
    assert_eq!(
        field["props"]["data-metrics"]["value"], "44,NaN,NaN,NaN,NaN",
        "{field}"
    );
    let rounds = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("layout rounds");
    assert!(
        rounds
            .iter()
            .any(|round| round["unresolvedMeasurementEvidence"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|row| row["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|reason| {
                        reason.as_str().is_some_and(|text| {
                            text.contains("control-average-char-width-unproven")
                        })
                    }))),
        "{report}"
    );
}

#[test]
fn native_select_overflow_replaces_inline_metadata_only_for_adjusted_controls() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const group = document.createElement('div');
for (const id of ['native', 'important', 'list', 'custom', 'single', 'many', 'present']) {
  const control = document.createElement('select');
  control.id = id;
  if (id === 'list') control.setAttribute('multiple', '');
  if (id === 'present') control.setAttribute('multiple', 'false');
  if (id === 'single') control.setAttribute('size', '1');
  if (id === 'many') control.setAttribute('size', '3');
  control.setAttribute('style', (id === 'custom' ? 'appearance:none;' : '') +
    'overflow: hidden' + (id === 'important' ? ' !important' : '') + ';');
  group.appendChild(control);
}
window.__duiTarget = group;
"#,
        ),
    );
    let out = directory.path().join("select.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    for id in [
        "native",
        "important",
        "list",
        "custom",
        "single",
        "many",
        "present",
    ] {
        let control = element_with_id(&root, id).expect("select");
        for axis in ["overflowX", "overflowY"] {
            let entries = style_entries(control, axis);
            assert_eq!(entries.len(), 1, "{id} {entries:?}");
            let style = entries[0];
            if matches!(id, "native" | "important" | "single") {
                assert_eq!(style["value"]["value"], "clip", "{id} {style}");
                assert_eq!(style["from"]["syntax"], "userAgent", "{id} {style}");
                assert!(style.get("important").is_none());
                assert!(style.get("cascade").is_none());
            } else {
                assert_eq!(style["value"]["value"], "hidden", "{id} {style}");
                assert_eq!(style["from"]["syntax"], "inline");
                assert_eq!(style["important"], false);
            }
        }
    }
}

#[test]
fn fit_minimum_takes_the_measured_width_of_the_label() {
    let mut letter_width = None;
    // The widths in letters of the monospace font, as Chrome gives them. `None` fills the row.
    for (width, extra, text, letters) in [
        (40, "", "Several words", Some(13.0)),
        (240, "", "Several words", None),
        (40, "white-space:normal", "Several words", Some(7.0)),
        (40, "width:20px", "Several words", Some(13.0)),
        (40, "max-width:20px", "Several words", Some(13.0)),
        (40, "overflow:hidden", "Several words", Some(13.0)),
        (40, "aspect-ratio:2", "Several words", Some(13.0)),
        (40, "", "Several <span>words</span>", Some(12.0)),
        (40, "position:absolute", "Several words", Some(13.0)),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{display:flex;width:{width}px}}
div{{display:inline-flex;min-width:fit-content;white-space:nowrap;flex:1;font:16px/20px monospace;{extra}}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main = document.querySelector('main');
main.innerHTML = '<div>{text}</div>';
main.dataset.width = main.firstChild.offsetWidth;
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let expanded = expanded_root(&out, "index.html#document");
        let label = find_element_by_tag(&expanded, "div").expect("label");
        let style = style_entries(label, "minWidth");
        assert_eq!(
            style.last().expect("minimum")["value"]["value"],
            "fit",
            "{style:?}"
        );
        let read = &report["measurementReads"]["reads"][0];
        assert_eq!(read["status"], "known", "{width} {extra} {text} {read}");
        let used = read["answer"].as_f64().expect("finite");
        match letters {
            Some(letters) => {
                let letter = *letter_width.get_or_insert(used / letters);
                assert!(
                    (used - letters * letter).abs() <= 1.0,
                    "{width} {extra} {text}: {used} is not {letters} letters of {letter}"
                );
                assert!(used > 40.0, "{used}");
            }
            None => assert_eq!(used, 240.0),
        }
    }
}
