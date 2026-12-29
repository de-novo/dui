//! Geometry and write evidence as returned by the shipped document worker.
use super::{run_prepared_fixture, run_timer_fixture};
use serde_json::json;

#[test]
fn only_unquoted_non_finite_lengths_are_correlated_with_a_read() {
    let report = run_timer_fixture(
        r#"
const box = document.body.appendChild(document.createElement("div"));
for (const value of ['prefixNaNpx', 'NaNpx!', '"NaNrem"', 'NaNpx/2', "url('Infinityem')", "NaN", "12px"]) {
  box.style.setProperty('--other', value);
}
box.style.setProperty('--before', 'NaNpx');
const width = box.getBoundingClientRect().width;
box.style.setProperty('--after', 'calc(3rem, +inFiniTyvh)');
box.style.setProperty('--last', '-NaN%');
box.style.setProperty('--' + 'x'.repeat(127), 'NaNpx');
box.style.setProperty('--long', 'NaNpx ' + ' '.repeat(2043));
"#,
    );
    let evidence = &report["measurementReads"]["nonFiniteDimensions"];
    let writes = evidence["writes"].as_array().expect("writes");
    assert_eq!(writes.len(), 3, "{evidence}");
    let names = writes
        .iter()
        .map(|row| row["property"].as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, [Some("--before"), Some("--after"), Some("--last")]);
    assert!(writes[0]["precedingNonFiniteRead"].is_null());
    assert_eq!(writes[1]["afterRead"], 1);
    assert_eq!(writes[1]["precedingNonFiniteRead"], 1);
    assert_eq!(writes[2]["snapshotXpath"], "/html[1]/body[1]/div[1]");
    assert_eq!(evidence["truncated"], 0);
}

#[test]
fn writes_past_the_limit_count_without_retaining_styles_or_app_values() {
    let report = run_timer_fixture(
        r#"
const style=document.body.style;
for (let i=0; i<38; i++) style.setProperty('--measure-'+i, 'NaNvw');
"#,
    );
    let evidence = &report["measurementReads"]["nonFiniteDimensions"];
    assert_eq!(evidence["writes"].as_array().expect("sample").len(), 32);
    assert_eq!(evidence["truncated"], 6);
    assert_eq!(evidence["writes"][31]["property"], "--measure-31");
    assert!(evidence["writes"][31].get("value").is_none());
}

#[test]
fn translated_boxes_scaled_boxes_and_unresolved_transforms_remain_distinct() {
    let mut lookups = Vec::new();
    let mut boxes = json!({});
    for index in 1..=4 {
        let path = format!("/html[1]/body[1]/div[{index}]");
        lookups.push(json!({"xpath":path,"settledXpath":path}));
        boxes[path] = json!({"x":2,"y":3,"width":20,"height":7,"visualX":5,"visualY":6,
          "visualWidth":40,"visualHeight":14,"visualStatus":if index==4 {"unresolved"} else {"known"}});
    }
    let report = run_prepared_fixture(
        r#"
const values = [];
for (const transform of ['matrix(1,0,0,1,5,6)', 'matrix(2,0,0,2,0,0)', 'rotate(15deg)', 'scale(2)']) {
  const element=document.body.appendChild(document.createElement('div'));
  element.setAttribute('transform', transform);
  const rect=element.getBoundingClientRect();
  values.push(rect.x, rect.width);
}
document.body.dataset.rectangles=values.join(',');
"#,
        json!({"environment":{"resources":{}}}),
        &[],
        None,
        Some(json!({
            "round":3,"boxes":boxes,"lookups":lookups
        })),
    );
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("2,20,5,40,5,40,NaN,NaN"), "{html}");
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 1);
}
