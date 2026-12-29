use super::{checker, manifest, report};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    process::Command,
    sync::Arc,
    time::Duration,
};

#[test]
fn a_finding_needs_a_measured_rectangle_from_its_own_node() {
    let tree = [
        json!({"id":"a","rect":{"x":0,"y":3.5,"width":60,"height":10}}),
        json!({"id":"b","rect":{"x":25,"y":3.5,"width":60,"height":10}}),
    ];
    let mut reply = json!({
        "findings":[{"rule":"color","summary":"Changed","severity":"warning",
            "nodeId":"a","rect":{"x":0.0,"y":3.5,"width":60,"height":10},
            "measured":null,"expected":null,"specRef":"body"}],
        "unverified":["no font"]
    });
    report::validate(&reply, &tree).expect("integer-valued JSON floats also match");
    for (key, invalid) in [
        ("severity", json!("fatal")),
        ("summary", json!("\u{feff} \t")),
        ("rule", json!("")),
        ("specRef", Value::Null),
        ("nodeId", json!("b")),
        ("rect", tree[1]["rect"].clone()),
        ("rect", json!({"x":0,"y":3.5,"width":60})),
    ] {
        let mut changed = reply.clone();
        changed["findings"][0][key] = invalid;
        assert!(report::validate(&changed, &tree).is_err(), "{key}");
    }
    for bad in [
        json!({}),
        json!({"findings":false}),
        json!({"findings":[null]}),
        json!({"findings":[],"unverified":null}),
        json!({"findings":[],"unverified":["  "]}),
    ] {
        assert!(report::validate(&bad, &tree).is_err(), "{bad}");
    }
    reply["findings"][0]
        .as_object_mut()
        .expect("finding")
        .remove("expected");
    assert!(report::validate(&reply, &tree).is_err());
}

#[cfg(unix)]
#[test]
fn config_rejects_a_plugin_or_spec_symlink_outside_the_manifest_root() {
    let tmp = tempfile::tempdir().expect("temp");
    let project = tmp.path().join("project");
    fs::create_dir(&project).expect("project");
    fs::write(tmp.path().join("outside"), "outside").expect("other file");
    fs::write(project.join("inside"), "inside").expect("local file");
    std::os::unix::fs::symlink("../outside", project.join("link")).expect("link");
    let manifest = project.join("dui.json");
    for (plugin, spec) in [("inside", "link"), ("link", "inside")] {
        let contents = json!({"plugins":["inside", plugin],"designSpec":spec});
        fs::write(&manifest, contents.to_string()).expect("manifest");
        assert!(manifest::load(&manifest).is_err());
    }
}

#[cfg(unix)]
#[test]
fn dot_segments_are_resolved_before_symlinks() {
    let tmp = tempfile::tempdir().expect("temp");
    let root = tmp.path().canonicalize().expect("project");
    fs::create_dir_all(root.join("nested/subdir")).expect("nested");
    std::os::unix::fs::symlink("nested/subdir", root.join("alias")).expect("alias");
    for dir in [root.clone(), root.join("nested")] {
        fs::write(dir.join("check"), "checker").expect("plugin");
        fs::write(dir.join("spec"), dir.display().to_string()).expect("spec");
    }
    let path = root.join("dui.json");
    let contents = json!({"plugins":["alias/../check"], "designSpec":"alias/../spec"});
    fs::write(&path, contents.to_string()).expect("manifest");
    let config = manifest::load(&path).expect("load");
    assert_eq!(config.plugins[0].path, root.join("check"));
    assert_eq!(config.spec["content"], root.display().to_string());
}

#[test]
fn bound_the_input_and_output_exchange_even_when_a_plugin_blocks() {
    const MODE: &str = "DUI_TEST_DESIGN_PLUGIN_CHILD";
    if let Ok(mode) = env::var(MODE) {
        match mode.as_str() {
            "oversize" => {
                let _ = io::stdout().write_all(&vec![b'x'; 256 * 1024]);
            }
            "wait" => std::thread::sleep(Duration::from_secs(15)),
            "partial" => {}
            _ => panic!("unknown test case"),
        }
        return;
    }
    let run = |mode: &str, timeout| {
        let mut command = Command::new(env::current_exe().expect("test executable"));
        command.env(MODE, mode).args([
            "--exact",
            "design_audit::tests::bound_the_input_and_output_exchange_even_when_a_plugin_blocks",
            "--nocapture",
        ]);
        checker::invoke(
            &mut command,
            Arc::from(vec![0; if mode == "oversize" { 0 } else { 1024 * 1024 }]),
            timeout,
            32 * 1024,
        )
        .expect_err("child must be interrupted")
    };
    assert_eq!(
        run("partial", Duration::from_secs(10)).kind(),
        io::ErrorKind::BrokenPipe
    );
    assert!(
        run("oversize", Duration::from_secs(10))
            .to_string()
            .contains("output limit")
    );
    assert_eq!(
        run("wait", Duration::from_millis(250)).kind(),
        io::ErrorKind::TimedOut
    );
}
