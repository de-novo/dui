use super::{html, pictures, run};
use dui_ports::BrowserlessExecutionJob;
use serde_json::{Value, json};
use std::process::Command;

const MADE_UP: &str = "the address comes from a mocked answer, so no file is expected for it";
const NO_FILE: &str = "no file in the served build answers this path";

fn people(script: &str, state: Value) -> Value {
    let page = format!(
        r#"<!doctype html><html><body><script>
    function avatar(src) {{
      const image = document.createElement('img');
      image.addEventListener('error', () => {{ image.replaceWith('G'); }});
      image.src = src;
      document.body.append(image);
    }}
    {script}
    </script></body></html>"#
    );
    run(
        &page,
        &[],
        BrowserlessExecutionJob {
            document_scripts: true,
            state,
            ..Default::default()
        },
    )
}

#[test]
fn static_missing_file_shows_initial() {
    let report = people(
        "avatar(undefined + '?size=25x25')",
        json!({"_duiStaticFiles":true}),
    );
    assert!(
        html(&report)
            .split_once("<body>")
            .expect("body")
            .1
            .contains("G</body>")
    );
    assert!(!html(&report).contains("<img"));
    assert_eq!(pictures(&report, "pending").count(), 0);
    let failed: Vec<_> = pictures(&report, "failed").collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["reason"], NO_FILE);
    assert!(
        failed[0]["url"]
            .as_str()
            .expect("URL")
            .ends_with("undefined?size=25x25")
    );
}

#[test]
fn server_build_keeps_missing_image_pending() {
    let report = people("avatar('/uploads/one.png')", json!({}));
    assert!(html(&report).contains("<img"));
    assert_eq!(pictures(&report, "failed").count(), 0);
    assert_eq!(pictures(&report, "pending").count(), 1);
}

#[test]
fn remote_image_stays_pending_even_for_static_build() {
    let report = people(
        "avatar('https://media.example/one.png')",
        json!({"_duiStaticFiles":true}),
    );
    assert_eq!(pictures(&report, "failed").count(), 0);
    assert_eq!(pictures(&report, "pending").count(), 1);
}

#[test]
fn only_addresses_derived_from_mocked_answer_stay_pending() {
    let body = json!({"people": [{"picture": "/faces/one.png"}, {"id": 7}]});
    let state = json!({
        "_duiStaticFiles": true,
        "environment": {"resources": {"/api/people": {"body": body}}}
    });
    let report = people(
        r#"fetch('/api/people').then((answer) => answer.json()).then(({ people: [one, two] }) => {
      avatar(one.picture + '?size=25');
      avatar('/faces/' + two.id + '.png');
      avatar('/faces/70.png');
    })"#,
        state,
    );
    let pending: Vec<_> = pictures(&report, "pending")
        .map(|e| (&e["url"], &e["reason"]))
        .collect();
    assert_eq!(
        pending,
        [
            (
                &json!("https://dui.local/faces/one.png?size=25"),
                &json!(MADE_UP)
            ),
            (&json!("https://dui.local/faces/7.png"), &json!(MADE_UP))
        ]
    );
    let failed: Vec<_> = pictures(&report, "failed").map(|e| &e["url"]).collect();
    assert_eq!(failed, [&json!("https://dui.local/faces/70.png")]);
}

#[test]
fn address_values_match_only_whole_parts() {
    let cases = json!([
        ["/faces/7.png", "7"],
        ["/faces/70-7.png", "7"],
        ["/faces/70.png", "7"],
        ["/faces/one.png", "/faces/one.png"],
        ["/undefined", "fin"]
    ]);
    let result = Command::new("node")
        .args([
            "--input-type=module",
            "--eval",
            r#"
        import { namesValue } from "../../adapters/browserless-execute/images/address-values.mts";
        console.log(JSON.stringify(JSON.parse(process.argv[1]).map(pair => namesValue(...pair))));
    "#,
        ])
        .arg(cases.to_string())
        .output()
        .expect("run address matcher");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<[bool; 5]>(&result.stdout).expect("matches"),
        [true, true, false, true, false]
    );
}
