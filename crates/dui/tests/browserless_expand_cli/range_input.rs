//! Live range values and their provenance after built client execution.

use crate::expanded::{element_with_id, expanded_root, report_json};
use crate::fixture::{run_expand_with_size, write_fixture};
use serde_json::json;

#[test]
fn range_reset_and_stepped_clone_reach_the_expanded_model() {
    const COMPONENT: &str = "src/routes/login.tsx#LoginCard";
    let dir = tempfile::tempdir().expect("range fixture");
    write_fixture(
        dir.path(),
        r#"
const main = document.createElement("main");
main.setAttribute("data-dui-component", "src/routes/login.tsx#LoginCard");
main.innerHTML = '<form><input id="level" name="level" type="range" min="-1" max="1" step="0.1"></form>';
document.body.append(main);
const form = main.querySelector("form");
const level = form.elements.level;
const midpoint = level.valueAsNumber;
level.value = "-0.15";
const rounded = new FormData(form).get("level");
level.stepDown(2);
const copy = level.cloneNode();
copy.id = "copy";
main.append(copy);
form.reset();
level.dataset.readings = [midpoint, rounded, copy.valueAsNumber, level.value].join("|");
"#,
    );

    for (width, height) in [(390, 844), (1440, 920)] {
        let out = dir.path().join(format!("expanded-{width}.json"));
        let report = dir.path().join(format!("execution-{width}.json"));
        let (response, stderr) = run_expand_with_size(
            dir.path(),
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
            "{width}×{height}: {response} {stderr}"
        );
        let facts = report_json(&report);
        assert_eq!(facts["input"]["width"], width);
        assert_eq!(facts["input"]["height"], height);
        assert_eq!(facts["errors"], json!([]));
        assert_eq!(facts["network"]["pending"], json!([]));
        assert_eq!(facts["network"]["failed"], json!([]));

        let root = expanded_root(&out, COMPONENT);
        let level = element_with_id(&root, "level").expect("reset range");
        assert_eq!(level["props"]["data-readings"]["value"], "0|-0.1|-0.3|0");
        for (id, value, source) in [("level", "0", "markup"), ("copy", "-0.3", "property")] {
            let props = &element_with_id(&root, id).expect("range input")["props"];
            assert_eq!(props["data-dui-control-value"]["value"], value, "{id}");
            assert_eq!(
                props["data-dui-control-value-source"]["value"], source,
                "{id}"
            );
        }
    }
}
