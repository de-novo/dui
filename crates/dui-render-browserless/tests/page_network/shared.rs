//! Compare each fetch case to the same expected outcomes used by dui-core.
use super::*;
use std::collections::BTreeMap;
fn expected_headers(rows: &Value) -> Value {
    let mut headers = BTreeMap::<String, Vec<&str>>::new();
    for row in rows.as_array().expect("headers") {
        headers
            .entry(row[0].as_str().expect("name").to_ascii_lowercase())
            .or_default()
            .push(row[1].as_str().expect("value").trim());
    }
    json!(
        headers
            .into_iter()
            .map(|(name, values)| [name, values.join(", ")])
            .collect::<Vec<_>>()
    )
}
#[test]
fn fetch_cases_in_the_document() {
    let table: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/page-requests/cases.json"
    ))
    .expect("request cases");
    let mut checked = 0;
    for case in table["cases"].as_array().expect("cases") {
        let name = &case["name"];
        let req = &case["request"];
        if req["destination"].as_str().unwrap_or("fetch") != "fetch" {
            continue;
        }
        checked += 1;
        let mut init = json!({"method":req["method"].as_str().unwrap_or("GET"),"mode":req["mode"].as_str().unwrap_or("cors")});
        if let Some(body) = req.get("body") {
            init["body"] = body.clone();
        }
        let script = format!(
            r#"
 fetch({}, {init}).then(async response => {{
   const {{ status, statusText, type }}=response;
   document.body.dataset.result=JSON.stringify({{status,statusText,type,headers:[...response.headers],body:await response.text()}});
 }},()=>{{document.body.dataset.result=JSON.stringify("failed");}});
 "#,
            req["url"]
        );
        let result = run(&script, json!({"environment":case["state"]}), &[]);
        let actual = observed(&result);
        let outcome = &case["outcome"];
        let net = &result["network"];
        if let Some(answer) = outcome.get("answer") {
            assert_eq!(net["answered"][0]["source"], "declared", "{name}");
            let mut seen = actual.unwrap_or_else(|| panic!("missing answer: {name}"));
            if answer["opaque"] == true {
                assert_eq!(
                    json!([seen["type"], seen["status"], seen["body"]]),
                    json!(["opaque", 0, ""]),
                    "{name}"
                );
            } else {
                seen.as_object_mut().expect("response").remove("type");
                assert_eq!(
                    seen,
                    json!({"status":answer["status"],"statusText":answer["statusText"].as_str().unwrap_or(""),"headers":expected_headers(&answer["headers"]),"body":answer["body"].as_str().unwrap_or("")}),
                    "{name}"
                );
            }
        } else {
            let waiting = json!("waiting");
            let ending = if outcome == "not-stated" {
                case.get("unanswered").unwrap_or(&waiting)
            } else {
                outcome
            };
            if ending == "waiting" {
                assert_eq!(actual, None, "{name}");
                assert_eq!(count(&result, "pending"), 1, "{name}");
            } else {
                assert_eq!(actual, Some(json!("failed")), "{name}");
                assert_eq!(net["failed"][0]["source"], ending["failed"], "{name}");
            }
        }
    }
    assert!(checked > 0);
}
