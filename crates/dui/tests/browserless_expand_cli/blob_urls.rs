//! Object URL lifetime in a built client executed by the CLI.

use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::{run_expand_with_size, write_fixture};
use std::fs;

#[test]
fn revocation_preserves_started_blob_fetch_but_rejects_fresh_lookup() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const result = main.appendChild(document.createElement('p'));
result.id = 'blob-result';
(async () => {
  const blob = new Blob([new Uint8Array([0, 255, 65])], {type: 'application/octet-stream'});
  const url = URL.createObjectURL(blob);
  const started = fetch(url);
  URL.revokeObjectURL(url);
  const response = await started;
  const bytes = new Uint8Array(await response.arrayBuffer());
  const fresh = await fetch(url).then(() => 'resolved', error => error.name);
  result.textContent = [response.status, response.headers.get('content-type'),
    bytes.join(','), fresh].join(' ');
})().catch(error => { result.textContent = 'unexpected ' + error.name; });
"#,
    );

    for (width, height) in [(390, 844), (1440, 920)] {
        let mut urls = Vec::new();
        for run in [1, 2] {
            let out = root.join(format!("expanded-{width}-{run}.json"));
            let report = root.join(format!("report-{width}-{run}.json"));
            let (response, stderr) = run_expand_with_size(
                root,
                &out,
                width,
                height,
                &[
                    "--execute",
                    "--execution-report",
                    report.to_str().expect("report path"),
                ],
            );
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response}"
            );
            let expanded = fs::read_to_string(out).expect("expanded model");
            assert_eq!(
                expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "blob-result")
                    .expect("blob result"),
                "200 application/octet-stream 0,255,65 TypeError"
            );

            let execution = report_json(&report);
            assert_eq!(execution["errors"], serde_json::json!([]));
            let network = &execution["network"];
            let answer = network["answered"]
                .as_array()
                .expect("answered requests")
                .iter()
                .find(|row| row["source"] == "blob")
                .expect("blob response");
            assert_eq!(answer["status"], 200);
            assert_eq!(answer["bytes"], 3);
            let url = answer["url"].as_str().expect("object URL");
            assert!(url.starts_with("blob:"), "{url}");
            urls.push(url.to_owned());
            assert!(answer.get("file").is_none());
            assert_eq!(network["failed"].as_array().expect("failures").len(), 1);
            assert_eq!(network["pending"], serde_json::json!([]));
        }
        assert_eq!(urls[0], urls[1]);
    }
}
