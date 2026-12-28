//! Signed month offsets through a mapped document and its expanded controls.
use crate::document_fixture::run_document_app_expand_size;
use crate::expanded::{element_with_id, expanded_root};
use std::{fs, path::Path, process::Command};

#[test]
fn negative_month_numbers_survive_form_serialization_and_expansion() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let app = root.join("doc-app/dist");
    fs::create_dir_all(&app).expect("build");
    fs::write(
        app.join("index.html"),
        r#"<!doctype html><form>
<input id="prior" type="month" name="prior" value="2001-03">
<input id="end" type="month" name="end" value="2001-03">
<input id="start" type="month" name="start" value="2001-03">
</form><script>
const form = document.querySelector("form");
form.elements.prior.valueAsNumber = -13;
form.elements.start.valueAsNumber = -12;
form.elements.end.valueAsNumber = -1;
const entries = new FormData(form);
function record(field) {
  field.dataset.entry = entries.get(field.name);
  field.dataset.number = String(field.valueAsNumber);
  field.dataset.utc = field.valueAsDate.toISOString();
}
record(form.elements.prior);
record(form.elements.start);
record(form.elements.end);
</script>"#,
    )
    .expect("document");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", root.join("home"))
        .env("DUI_OFFLINE", "1")
        .arg("map")
        .arg(&app)
        .output()
        .expect("dui map");
    assert!(output.status.success(), "{output:?}");
    let map: serde_json::Value = serde_json::from_slice(&output.stdout).expect("map response");
    let model = Path::new(map["output"].as_str().expect("map directory"));
    fs::create_dir(root.join("doc-model")).expect("expand fixture");
    for file in ["source-model.json", "snapshot.json"] {
        fs::copy(model.join(file), root.join("doc-model").join(file)).expect("mapped fixture");
    }

    let component = "index.html#document";
    for (width, height) in [(390.0, 844.0), (1440.0, 920.0)] {
        let out = root.join(format!("expanded-{width}.json"));
        let (response, stderr) =
            run_document_app_expand_size(root, component, width, height, &out, &[]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let tree = expanded_root(&out, component);
        for (id, number, month) in [
            ("prior", "-13", "1968-12"),
            ("start", "-12", "1969-01"),
            ("end", "-1", "1969-12"),
        ] {
            let props = &element_with_id(&tree, id).expect("month input")["props"];
            assert_eq!(props["data-entry"]["value"], month);
            assert_eq!(props["data-dui-control-value"]["value"], month);
            assert_eq!(props["data-number"]["value"], number);
            assert_eq!(
                props["data-utc"]["value"],
                format!("{month}-01T00:00:00.000Z")
            );
        }
    }
}
