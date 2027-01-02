//! Read unselected files through the bundled document worker.
mod support;

use serde_json::json;

#[test]
fn an_unselected_file_list_belongs_to_one_input() {
    let observed = support::observe(
        r#"
const a = document.createElement("input");
const b = document.createElement("input");
document.body.append(a, b);
const plain = a.files === null;
a.type = "file";
b.type = "file";
const files = a.files;
const same = a.files === files;
a.type = "text";
const text = a.files === null;
a.type = "file";
const again = a.files;
return [plain, files instanceof FileList, files.length, files.item(0) === null, same,
  b.files instanceof FileList, b.files.length, b.files !== files, text, again !== files,
  again.length, a.files === again];
"#,
    );
    assert_eq!(
        observed,
        json!([
            true, true, 0, true, true, true, 0, true, true, true, 0, true
        ])
    );
}
