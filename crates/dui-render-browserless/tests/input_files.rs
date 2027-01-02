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

#[test]
fn moving_and_assigning_an_empty_file_list_preserves_its_identity() {
    let observed = support::observe(
        r#"
const form = document.createElement("form");
form.innerHTML = '<input type=file name=upload><input type=file><input type=text>';
document.body.appendChild(form);
const source = form.children[0];
const target = form.children[1];
const text = form.children[2];
const list = source.files;
source.remove();
const detached = source.files === list;
form.appendChild(source);
form.reset();
const attached = source.files === list;
source.type = "text";
source.type = "file";
const restored = source.files === list;
const own = target.files;
target.files = list;
target.files = null;
target.files = undefined;
text.files = list;
function refuses(value) {
  try { target.files = value; } catch (error) { return error.name === "TypeError"; }
  return false;
}
const invalid = [refuses([]), refuses(source)];
source.type = "text";
const cleared = source.files === null;
source.type = "file";
return [detached, attached, restored, own !== list, text.files === null, invalid,
  cleared, source.files !== list, target.files === list, target.files.length];
"#,
    );
    assert_eq!(
        observed,
        json!([
            true,
            true,
            true,
            true,
            true,
            [true, true],
            true,
            true,
            true,
            0
        ])
    );
}
