//! Capture two iOS screens through stand-ins for `simctl` and the accessibility tree command.
use super::{Case, Result, Value, hosts, json, mobile, path};

pub(super) fn check(c: &Case) -> Result<Value> {
    let simctl = hosts::install(c, "mock-simctl")?;
    let tree = hosts::install(c, "mock-ios-tree")?;
    let app = mobile::Mobile {
        manifest: json!({
            "host": "ios",
            "bundleId": "com.example.shop",
            "path": "/home",
            "deepLink": "app://home",
            "widths": [393],
            "settleMs": 0,
            "deterministicStatusBar": true,
            "scenarios": [{"path":"/checkout","deepLink":"app://checkout"}],
        }),
        source: "CheckoutView.swift",
        before: "let payLabel = \"Pay $29\"\n",
        after: "let payLabel = \"Pay $39\"\n",
        env: &[
            ("DUI_SIMCTL", path(&simctl)),
            ("DUI_IOS_TREE_CMD", path(&tree)),
        ],
        missing: &[("DUI_SIMCTL", "/nonexistent/simctl")],
        surface: "ios-mobile",
        reason: "no-ios-simulator",
    };
    let (summary, checkout) = mobile::check(c, &app)?;
    let device = &checkout["observation"]["ios"];
    assert_eq!(device["udid"], "SIM-IPHONE-16-PRO");
    assert_eq!(device["deviceName"], "iPhone 16 Pro");
    Ok(summary)
}
