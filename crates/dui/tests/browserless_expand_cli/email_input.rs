//! Multiple email validation and submission through the built client.

use crate::expanded::{expanded_root, find_element_by_tag};
use crate::fixture::{run_expand_with_size, write_fixture};
use serde_json::{Value, json};

#[test]
fn multiple_email_submits_only_a_complete_address_list() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const form = document.createElement('form');
const input = document.createElement('input');
input.type = 'email';
input.name = 'to';
input.multiple = true;
form.append(input);
main.append(form);
document.body.append(main);
const submissions = [];
form.addEventListener('submit', event => {
    event.preventDefault();
    submissions.push(new FormData(form).get('to'));
});
const rows = [];
for (const raw of [' a@b, \t', 'a@b, \t ,c@d', ' a@b , c@d ']) {
    input.value = raw;
    form.requestSubmit();
    rows.push([input.value, input.validity.typeMismatch, input.validity.valid,
        form.checkValidity(), submissions.length]);
}
input.setAttribute('data-observed', JSON.stringify([rows, submissions]));
"#,
    );

    for (width, height) in [(390, 844), (1440, 920)] {
        let out = root.join(format!("email-{width}.json"));
        let (response, stderr) = run_expand_with_size(root, &out, width, height, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{width}x{height}: {stderr} {response}"
        );
        let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let input = find_element_by_tag(&tree, "input").expect("materialized email input");
        let props = &input["props"];
        assert_eq!(props["type"]["value"], "email", "{input}");
        let observed: Value = serde_json::from_str(
            props["data-observed"]["value"]
                .as_str()
                .expect("email observations"),
        )
        .expect("observation JSON");
        assert_eq!(
            observed,
            json!([
                [
                    ["a@b,", true, false, false, 0],
                    ["a@b,,c@d", true, false, false, 0],
                    ["a@b,c@d", false, true, true, 1]
                ],
                ["a@b,c@d"]
            ]),
            "{width}x{height}"
        );
    }
}
