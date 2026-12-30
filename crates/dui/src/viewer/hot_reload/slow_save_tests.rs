//! What becomes of a save whose writer is held up between emptying the file and writing it.

use super::{ArchivedMap, HotSession, test_support::model};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write as _,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

fn page(text: &str) -> String {
    format!(
        "import {{ Part }} from './Part';\n\
         export default function Page() {{ return <p>{text}<Part /></p>; }}"
    )
}

/// The next revision, or none within `limit`.
fn after(session: &HotSession, revision: &Value, limit: Duration) -> Option<Value> {
    let until = Instant::now() + limit;
    while Instant::now() < until {
        let state = session.response(revision.as_u64(), None, false);
        let state = serde_json::to_value(state).expect("state");
        if state["revision"] != *revision && state["watch"]["status"] == "ready" {
            return Some(state);
        }
        thread::sleep(Duration::from_millis(5));
    }
    None
}

#[test]
fn a_save_whose_writer_is_held_up_makes_one_revision() {
    let folder = tempfile::tempdir().expect("project");
    let file = folder.path().join("Page.tsx");
    let part = "export function Part() { return <b>Part</b>; }";
    fs::write(folder.path().join("Part.tsx"), part).expect("part");
    fs::write(&file, page("one")).expect("page");
    let session = HotSession::start(
        folder.path().to_owned(),
        vec![PathBuf::from("Page.tsx")],
        model(vec![], vec![]),
        ArchivedMap {
            nodes: Vec::new(),
            edges: Vec::new(),
            discovery: Value::Null,
        },
        None,
        false,
    );
    let long = Duration::from_secs(10);
    let first = after(&session, &json!(0), long).expect("the first model");

    let mut writer = File::create(&file).expect("an emptied file");
    thread::sleep(Duration::from_millis(300));
    writer.write_all(page("two").as_bytes()).expect("saved");
    drop(writer);
    let saved = after(&session, &first["revision"], long).expect("the save");
    assert_eq!(saved["patch"]["changedFiles"], json!(["Page.tsx"]));
    assert!(saved["patch"].to_string().contains("\"two\""));
    let extra = after(&session, &saved["revision"], Duration::from_millis(500));
    assert_eq!(extra, None);

    // A page that was meant to be empty is still shown as that.
    fs::write(&file, "").expect("emptied");
    let emptied = after(&session, &saved["revision"], long).expect("the empty page");
    assert!(
        !emptied["patch"]["components"]
            .to_string()
            .contains("\"two\"")
    );
}
