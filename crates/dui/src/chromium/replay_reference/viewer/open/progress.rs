//! Read the viewer's own draw acknowledgements, including the selected local build.
use super::{Value, json};

// Selecting a card on a narrow screen can leave a tab selected behind a
// closed inspector. A numbered shortcut must expose the chosen panel.
pub(in super::super) fn tab_open(status: &Value, name: &str) -> bool {
    status["inspectorOpen"] == true && status["tab"] == name
}

pub(super) fn revision<'a>(status: &'a Value, route: &str) -> Option<&'a Value> {
    let id = format!("route:{route}");
    status["live"]
        .as_array()?
        .iter()
        .find(|entry| entry["screen"] == id)
}

/// A saved preview can be ready before the client has executed. Once the
/// server advertises live execution, require this screen's acknowledged frame.
pub(super) fn painted(status: &Value, run: &Value, route: &str, previous: Option<u64>) -> bool {
    if status["renderer"] != "gpui"
        || status["activeProject"] != run["key"]
        || status["inexact"] != 0
        || status["blank"] != 0
        || !status["pendingCard"].is_null()
        || !status["selection"]["error"].is_null()
    {
        return false;
    }
    if run["builtExecution"] != true || run["followsServer"] != true {
        return true;
    }
    revision(status, route).is_some_and(|item| {
        item["condition"] == "current"
            && item["number"]
                .as_u64()
                .is_some_and(|n| item["painted"].as_u64() == Some(n) && previous != Some(n))
    })
}

/// A run predating the current build cannot acquire an executed picture
/// without a new map. Do not spend the timeout on its saved preview.
pub(super) fn unbuilt<'a>(status: &'a Value, run: &Value) -> Option<&'a str> {
    // A saved preview still receives freshness notices with --no-execute.
    if run["builtExecution"] != true {
        return None;
    }
    let route = status["selection"]["route"].as_str().unwrap_or("/orders");
    let item = revision(status, route)?;
    (item["condition"] == "unbuilt")
        .then(|| item["reason"].as_str().unwrap_or("map the project again"))
}

pub(in super::super) fn summary(status: &Value) -> Value {
    let mut last = json!({});
    for key in [
        "ready",
        "renderer",
        "cards",
        "painted",
        "visible",
        "loading",
        "inexact",
        "blank",
        "waiting",
        "hasDiff",
        "selected",
        "state",
        "tab",
        "inspectorOpen",
        "theme",
        "pendingCard",
    ] {
        last[key] = status[key].clone();
    }
    let route = status["selection"]["route"].as_str().unwrap_or("/orders");
    last["route"] = json!(route);
    if let Some(item) = revision(status, route) {
        last["live"] = json!({
            "condition":item["condition"],"revision":item["number"],"painted":item["painted"],"reason":item["reason"]
        });
    }
    last
}

#[test]
fn a_selected_tab_does_not_prove_its_panel_is_visible() {
    let mut status = json!({"tab":"diff"});
    assert!(!tab_open(&status, "diff"));
    status["inspectorOpen"] = json!(false);
    assert!(!tab_open(&status, "diff"));
    status["inspectorOpen"] = json!(true);
    assert!(!tab_open(&status, "comments"));
    assert!(tab_open(&status, "diff"));
}

#[test]
fn a_preview_or_an_old_picture_cannot_prove_the_selected_built_state() {
    let mut run = json!({"key":"fixture","builtExecution":true,"followsServer":true});
    let mut status = json!({"renderer":"gpui","activeProject":"fixture","blank":0,"inexact":0,
        "live":[{"screen":"route:/orders","condition":"current","number":3,"painted":2}]});
    assert!(!painted(&status, &run, "/orders", None));
    status["live"][0]["painted"] = json!(3);
    assert!(painted(&status, &run, "/orders", Some(2)));
    assert!(!painted(&status, &run, "/orders", Some(3)));
    assert!(!painted(&status, &run, "/orders/detail", None));
    status["live"][0]["condition"] = json!("loading");
    assert!(!painted(&status, &run, "/orders", None));
    assert!(unbuilt(&status, &run).is_none());
    status["live"][0]["condition"] = json!("unbuilt");
    status["live"][0]["reason"] = json!("map again");
    assert_eq!(unbuilt(&status, &run), Some("map again"));
    assert!(!painted(&status, &run, "/orders", None));
    let saved = json!({"key":"fixture","followsServer":true});
    assert!(unbuilt(&status, &saved).is_none());
    assert!(painted(&status, &saved, "/orders", None));
    status["live"] = json!([]);
    assert!(!painted(&status, &run, "/orders", None));
    run["builtExecution"] = json!(false);
    assert!(painted(&status, &run, "/orders", None));
    status["inexact"] = json!(1);
    assert!(!painted(&status, &run, "/orders", None));
    status["inexact"] = json!(0);
    status["activeProject"] = json!("stale");
    assert!(!painted(&status, &run, "/orders", None));
}
