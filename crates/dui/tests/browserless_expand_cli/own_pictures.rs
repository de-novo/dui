//! Pictures on the application's own address that are no file of its build.

use crate::expanded::{
    expanded_root, expanded_text, find_element_by_tag, literal_prop, report_json,
};
use crate::fixture::{run_expand, write_fixture};
use serde_json::{Value, json};
use std::{fs, path::Path};

const COMPONENT: &str = "src/routes/login.tsx#LoginCard";

/// A customer without a picture, whose initials appear when the picture fails.
const AVATAR: &str = r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const customer = {};
const avatar = document.createElement('img');
avatar.addEventListener('error', () => avatar.replaceWith('GM'));
avatar.src = customer.avatar + '?size=25x25';
main.append(avatar);
document.body.append(main);
"#;

fn expanded(root: &Path) -> Value {
    let out = root.join("own-pictures.json");
    let (response, stderr) = run_expand(root, &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    expanded_root(&out, COMPONENT)
}

#[test]
fn a_static_build_has_no_picture_beside_its_files() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), AVATAR);
    let root = expanded(directory.path());
    assert!(find_element_by_tag(&root, "img").is_none(), "{root}");
    let body = find_element_by_tag(&root, "body").expect("body");
    assert_eq!(expanded_text(body), "GM", "{root}");
}

#[test]
fn a_build_with_its_own_server_may_have_the_picture() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), AVATAR);
    // What each route gets from the built server is recorded only when the build has one.
    let path = directory.path().join("inputs.json");
    let mut inputs = report_json(&path);
    inputs["states"]["default"]["execution"]["routeShells"] =
        json!({"/demo": {"html": "dist/index.html"}});
    fs::write(&path, inputs.to_string()).expect("inputs");
    let root = expanded(directory.path());
    let image = find_element_by_tag(&root, "img").expect("open picture");
    assert_eq!(
        literal_prop(image, "data-dui-image-status"),
        Some("pending")
    );
}
