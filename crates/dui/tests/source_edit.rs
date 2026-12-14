//! Reproduce with cargo test -p dui --test source_edit --locked -- --nocapture
#![cfg(all(unix, feature = "source-edit"))]

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::{MetadataExt, symlink},
    path::Path,
    process::{Command, Stdio},
};

const ORIGINAL: &str =
    "// Ready ☀\r\nexport function App() { return <main><h1>Ready</h1><p>Control</p></main> }\r\n";
const UPDATED: &str = "// Ready ☀\r\nexport function App() { return <main><h1>Complete</h1><p>Control</p></main> }\r\n";

fn command(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dui"));
    cmd.current_dir(root)
        .env("HOME", root.join("home"))
        .env("DUI_CHROMIUM", root.join("no-browser"))
        .env("DUI_OFFLINE", "1");
    cmd
}

fn preview() -> Value {
    json!({"op":"preview","project":".","entry":"src/App.tsx","before":"Ready","after":"Complete"})
}

fn edit(root: &Path, request: &Value, success: bool) -> Value {
    let output = command(root)
        .args(["source-edit", &request.to_string()])
        .output()
        .expect("edit");
    assert_eq!(output.status.success(), success, "{output:?}");
    serde_json::from_slice(&output.stdout).expect("reply")
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir(dir.path().join("src")).expect("src");
    fs::write(dir.path().join("src/App.tsx"), ORIGINAL).expect("fixture");
    dir
}

fn mapped_model(root: &Path) -> Value {
    let output = command(root)
        .args(["map", ".", "--entry", "src/App.tsx"])
        .output()
        .expect("map");
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(report.get("browser"), Some(&Value::Null));
    let archive = Path::new(report["output"].as_str().expect("archive"));
    serde_json::from_slice(&fs::read(archive.join("source-model.json")).expect("read model"))
        .expect("model")
}

fn map(root: &Path) -> Value {
    let model = mapped_model(root);
    let children = &model["components"][0]["root"]["children"];
    let values = json!([
        children[0]["children"][0]["parts"][0]["value"],
        children[1]["children"][0]["parts"][0]["value"]
    ]);
    println!("fresh map browser=null {values}");
    values
}

fn apply_mcp(root: &Path, request: &Value) -> Value {
    let mut child = command(root)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("mcp");
    let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"source_edit","arguments":request}});
    writeln!(child.stdin.take().expect("stdin"), "{call}").expect("send");
    let output = child.wait_with_output().expect("mcp reply");
    let reply: Value = serde_json::from_slice(&output.stdout).expect("rpc");
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    let applied: Value = serde_json::from_str(
        reply["result"]["content"][0]["text"]
            .as_str()
            .expect("content"),
    )
    .expect("result");
    assert_eq!(applied["status"], "applied");
    applied
}

#[test]
fn cli_preview_mcp_apply_and_independent_maps() {
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/App.tsx");
    let inode = fs::metadata(&path).expect("meta").ino();
    let mut request = preview();
    let result = edit(root, &request, true);
    assert_eq!(result["written"], false);
    assert_eq!(
        result["source"]["location"]["start"],
        ORIGINAL.find("Ready</").expect("range")
    );
    assert_eq!(fs::read(&path).expect("preview"), ORIGINAL.as_bytes());
    assert_eq!(fs::metadata(&path).expect("meta").ino(), inode);
    assert!(!root.join("home").exists());
    assert_eq!(map(root), json!(["Ready", "Control"]));
    request["op"] = json!("apply");
    request["token"] = result["token"].clone();
    let applied = apply_mcp(root, &request);
    assert_eq!(applied["remap"]["sha256"], result["nextSha256"]);
    assert_eq!(applied["remap"]["text"], "Complete");
    assert_eq!(fs::read(&path).expect("apply"), UPDATED.as_bytes());
    println!(
        "-{}\n+{}",
        ORIGINAL.lines().nth(1).expect("old"),
        UPDATED.lines().nth(1).expect("new")
    );
    assert_eq!(map(root), json!(["Complete", "Control"]));
    edit(root, &request, false);
    assert_eq!(fs::read(&path).expect("retry"), UPDATED.as_bytes());
}

#[test]
fn stale_ambiguous_dynamic_and_busy_targets_are_untouched() {
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/App.tsx");
    let mut request = preview();
    let result = edit(root, &request, true);
    request["op"] = json!("apply");
    edit(root, &request, false);
    request["token"] = result["token"].clone();
    request["after"] = json!("Different");
    edit(root, &request, false);
    request["after"] = json!("Complete");
    let guard = fs::File::open(&path).expect("lock file");
    guard.try_lock().expect("lock");
    edit(root, &request, false);
    drop(guard);
    assert_eq!(fs::read(&path).expect("busy"), ORIGINAL.as_bytes());
    let changed = format!("{ORIGINAL}// concurrent edit\n");
    fs::write(&path, &changed).expect("external edit");
    let inode = fs::metadata(&path).expect("meta").ino();
    let refused = edit(root, &request, false);
    println!("stale apply {refused}");
    assert_eq!(refused["written"], false);
    assert_eq!(refused["reason"], "stale preview or changed request");
    assert_eq!(fs::read(&path).expect("stale"), changed.as_bytes());
    assert_eq!(fs::metadata(&path).expect("meta").ino(), inode);
    for content in [
        "<p>Ready</p><p>Ready</p>",
        "<p>{'Ready'}</p>",
        "<p>Ready{value}</p>",
        "<p>Ready</p><",
    ] {
        let src = format!("export function App() {{ return <main>{content}</main> }}");
        fs::write(&path, &src).expect("fixture");
        edit(root, &preview(), false);
        edit(root, &request, false);
        assert_eq!(fs::read(&path).expect("refusal"), src.as_bytes());
    }
    assert_eq!(fs::read_dir(root.join("src")).expect("entries").count(), 1);
}

#[test]
fn refuse_links_traversal_and_markup() {
    let dir = fixture();
    let root = dir.path();
    let other = fixture();
    let outside = other.path().join("src/App.tsx");
    symlink(other.path().join("src"), root.join("alias")).expect("dir link");
    symlink(&outside, root.join("link.tsx")).expect("file link");
    fs::hard_link(&outside, root.join("other.tsx")).expect("hard link");
    for entry in [
        "alias/App.tsx",
        "link.tsx",
        "other.tsx",
        "src/../src/App.tsx",
        outside.to_str().expect("path"),
    ] {
        let mut request = preview();
        request["entry"] = json!(entry);
        edit(root, &request, false);
    }
    for after in ["{fn()}", "<i/>", "&amp;", "Ready", " Ready"] {
        let mut request = preview();
        request["after"] = json!(after);
        edit(root, &request, false);
    }
    assert_eq!(fs::read(outside).expect("control"), ORIGINAL.as_bytes());
}

#[test]
fn concurrent_cli_applies_publish_only_one_reviewed_version() {
    let dir = fixture();
    let root = dir.path();
    let mut children = Vec::new();
    for after in ["Complete", "완료"] {
        let mut request = preview();
        request["after"] = json!(after);
        request["token"] = edit(root, &request, true)["token"].clone();
        request["op"] = json!("apply");
        children.push(request);
    }
    let running: Vec<_> = children
        .iter()
        .map(|request| {
            command(root)
                .args(["source-edit", &request.to_string()])
                .stdout(Stdio::piped())
                .spawn()
                .expect("apply")
        })
        .collect();
    let mut written = Vec::new();
    for child in running {
        let output = child.wait_with_output().expect("reply");
        let result: Value = serde_json::from_slice(&output.stdout).expect("result");
        assert_eq!(result["written"], output.status.success(), "{result}");
        if output.status.success() {
            written.push(
                result["remap"]["text"]
                    .as_str()
                    .expect("verified")
                    .to_string(),
            );
        }
    }
    assert_eq!(written.len(), 1);
    assert_eq!(
        fs::read_to_string(root.join("src/App.tsx")).expect("source"),
        UPDATED.replace("Complete", &written[0])
    );
    assert_eq!(fs::read_dir(root.join("src")).expect("entries").count(), 1);
}

#[test]
fn distinguish_a_change_during_mapping_from_a_failed_post_write_remap() {
    use std::cell::Cell;
    for fail_after_write in [false, true] {
        let dir = fixture();
        let root = dir.path();
        let path = root.join("src/App.tsx");
        let mut request = preview();
        request["project"] = json!(root);
        let token = edit(root, &request, true)["token"].clone();
        request["op"] = json!("apply");
        request["token"] = token;
        let calls = Cell::new(0);
        let (_, error) = dui_app::source_edit::run(
            &request,
            dui_lang_typescript::jsx_text_range,
            |project, entry| {
                calls.set(calls.get() + 1);
                if calls.get() == 2 {
                    return Err("remap unavailable".into());
                }
                let model = dui_lang_typescript::extract_with_css(project, entry, None)?;
                if !fail_after_write {
                    fs::write(&path, "concurrent change").expect("external write");
                }
                Ok(model)
            },
        )
        .expect_err("must not report success");
        assert_eq!(error["written"], fail_after_write);
        if fail_after_write {
            assert_eq!(error["status"], "unverified");
            assert_eq!(error["reason"], "remap unavailable");
            assert_eq!(fs::read(&path).expect("written"), UPDATED.as_bytes());
        } else {
            assert_eq!(calls.get(), 1);
            assert_eq!(fs::read(&path).expect("preserved"), b"concurrent change");
        }
    }
}

#[test]
fn preview_refuses_read_only_files_and_oversized_results() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/App.tsx");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).expect("read only");
    let refused = edit(root, &preview(), false);
    assert_eq!(refused["written"], false);
    assert_eq!(refused["reason"], "read-only source");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("restore");
    let mut source = ORIGINAL.to_owned();
    source.push_str(&" ".repeat(2 * 1024 * 1024 - source.len()));
    fs::write(&path, &source).expect("at size limit");
    let refused = edit(root, &preview(), false);
    assert_eq!(refused["written"], false);
    assert_eq!(refused["reason"], "replacement exceeds 2 MiB");
    assert_eq!(fs::read_to_string(path).expect("unchanged"), source);
}

fn mapped_target(model: &Value, index: usize) -> Value {
    let loc = &model["components"][0]["root"]["children"][index]["children"][0]["location"];
    assert_eq!(loc["file"], "src/App.tsx");
    let file = model["files"]
        .as_array()
        .expect("files")
        .iter()
        .find(|f| f["path"] == loc["file"])
        .expect("mapped entry");
    json!({"sha256":file["sha256"], "start":loc["start"], "end":loc["end"]})
}

#[test]
fn plain_korean_sentences_round_trip_without_accepting_markup_or_controls() {
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/App.tsx");
    let original = ORIGINAL.replace(">Ready<", ">준비됐나요?<");
    fs::write(&path, &original).expect("fixture");
    let mut request = preview();
    request["before"] = json!("준비됐나요?");
    for bad in [
        "<b>네</b>",
        "{ok}",
        "&amp;",
        "네\u{7}",
        "네\u{202e}!",
        "네\n확인",
        " 네",
        "네 ",
    ] {
        request["after"] = json!(bad);
        assert_eq!(edit(root, &request, false)["written"], false, "{bad:?}");
    }
    request["after"] = json!("네, 준비됐어요!");
    let mut targeted = request.clone();
    targeted["target"] = Value::Null;
    assert_eq!(edit(root, &targeted, false)["written"], false);
    targeted["target"] = mapped_target(&mapped_model(root), 0);
    let token = edit(root, &targeted, true)["token"].clone();
    let plan = edit(root, &request, true);
    request["op"] = json!("apply");
    request["token"] = token;
    // The same bytes and a unique label must not let an apply drop its target.
    assert_eq!(edit(root, &request, false)["written"], false);
    assert_eq!(fs::read(&path).expect("untouched"), original.as_bytes());
    request["token"] = plan["token"].clone();
    assert_eq!(edit(root, &request, true)["status"], "applied");
    assert_eq!(map(root), json!(["네, 준비됐어요!", "Control"]));
}

#[test]
fn only_the_selected_occurrence_of_a_repeated_label_changes() {
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/App.tsx");
    let original = ORIGINAL.replace("Ready", "저장").replace("Control", "저장");
    fs::write(&path, &original).expect("fixture");
    let inode = fs::metadata(&path).expect("metadata").ino();
    let model = mapped_model(root);
    let second = mapped_target(&model, 1);
    let start = original.rfind("저장").expect("second label");
    assert_eq!(second["start"], start);
    assert_eq!(second["end"], start + "저장".len());
    let mut request = preview();
    request["before"] = json!("저장");
    request["after"] = json!("변경사항 저장");
    assert_eq!(edit(root, &request, false)["written"], false);
    let comment = original.find("저장").expect("comment");
    for bad in [
        json!({"start":start, "end":start+"저장".len()}),
        json!({"sha256":second["sha256"], "start":start+1, "end":second["end"]}),
        json!({"sha256":second["sha256"], "start":comment, "end":comment+"저장".len()}),
        json!({"sha256":"0".repeat(64), "start":start, "end":second["end"]}),
    ] {
        request["target"] = bad;
        assert_eq!(edit(root, &request, false)["written"], false, "{request}");
    }
    request["target"] = second.clone();
    let plan = edit(root, &request, true);
    assert_eq!(plan["source"]["location"]["start"], start);
    request["op"] = json!("apply");
    request["token"] = plan["token"].clone();
    request["target"] = mapped_target(&model, 0);
    assert_eq!(edit(root, &request, false)["written"], false);
    assert_eq!(fs::read(&path).expect("untouched"), original.as_bytes());
    assert_eq!(fs::metadata(&path).expect("metadata").ino(), inode);
    request["target"] = second;
    let applied = apply_mcp(root, &request);
    assert_eq!(applied["remap"]["sha256"], plan["nextSha256"]);
    assert_eq!(
        fs::read_to_string(path).expect("updated"),
        original.replace("<p>저장", "<p>변경사항 저장")
    );
    assert_eq!(map(root), json!(["저장", "변경사항 저장"]));
}

#[test]
fn preview_and_apply_reject_permission_changes_even_if_text_is_identical() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/App.tsx");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("permissions");
    let mut request = preview();
    request["project"] = json!(root);
    let token = edit(root, &request, true)["token"].clone();
    let (_, error) = dui_app::source_edit::run(
        &request,
        dui_lang_typescript::jsx_text_range,
        |project, entry| {
            let model = dui_lang_typescript::extract_with_css(project, entry, None)?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("changed mode");
            Ok(model)
        },
    )
    .expect_err("no token after metadata changes");
    assert_eq!(error["written"], false);
    request["op"] = json!("apply");
    request["token"] = token;
    assert_eq!(edit(root, &request, false)["written"], false);
    assert_eq!(fs::read(&path).expect("unchanged"), ORIGINAL.as_bytes());
    assert_eq!(fs::metadata(&path).expect("mode").mode() & 0o777, 0o640);
}
