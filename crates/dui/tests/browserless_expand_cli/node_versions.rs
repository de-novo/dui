//! What a user sees when dui does not support the installed Node.
#![cfg(unix)]

use crate::blank_pages::Site;
use serde_json::Value;
use std::{fs, os::unix::fs::PermissionsExt as _};

const NEEDED: &str =
    "execution-unavailable: Node 22.20 or newer, or 24.4 or newer, is required, and ";

#[test]
fn an_unsupported_node_keeps_the_static_page_and_says_what_is_needed() {
    let script = "document.title = 'Ready';";
    let site = Site::of(&[("orders", "", "<p>Three open orders</p>", script)]);
    for (name, version, found) in [
        (
            "old",
            Some("v22.19.0"),
            "`node --version` says \"v22.19.0\"",
        ),
        (
            "old-lts",
            Some("v24.3.0"),
            "`node --version` says \"v24.3.0\"",
        ),
        (
            "odd",
            Some("v23.11.1"),
            "`node --version` says \"v23.11.1\"",
        ),
        (
            "unreadable",
            Some("nightly"),
            "`node --version` says \"nightly\"",
        ),
        ("silent", Some(""), "`node --version` says \"\""),
        ("missing", None, "node did not start: "),
    ] {
        let bin = site.directory.path().join(name);
        fs::create_dir(&bin).expect("bin");
        if let Some(version) = version {
            let node = bin.join("node");
            fs::write(&node, format!("#!/bin/sh\necho {version}\n")).expect("node");
            fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).expect("node");
        }
        let check = |execution: &Value, model: &str| {
            assert_eq!(
                execution["status"], "execution-failed",
                "{name}: {execution}"
            );
            let reason = execution["reason"].as_str().expect("reason");
            let said = reason.strip_prefix(NEEDED).unwrap_or_default();
            assert!(said.starts_with(found), "{name}: {reason}");
            assert!(model.contains("Three open orders"), "{name}: {model}");
        };
        let out = site.directory.path().join(format!("{name}.json"));
        let mut dui = site.dui();
        dui.env("PATH", &bin)
            .arg("expand")
            .arg(site.archive.join("source-model.json"))
            .args(["--component", "orders.html#document", "--execute", "--out"])
            .arg(&out);
        let output = dui.output().expect("expand");
        let answer: Value = serde_json::from_slice(&output.stdout).expect("answer");
        let model = fs::read_to_string(out).expect("the static model");
        check(&answer["execution"], &model);

        let mut dui = site.dui();
        dui.env("PATH", &bin);
        let card = site.viewer_of(dui).card("orders", (390, 844));
        assert_eq!(card["execution"]["result"], "static", "{name}: {card}");
        check(&card["execution"], &card["model"].to_string());
    }
}
