use super::super::expand::{self, Dui};
use crate::{Result, files, repository};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

#[test]
fn both_sizes_execute_every_screen_within_a_deadline() {
    let path = Path::new("model.json");
    for (size, width) in crate::VIEWPORTS.into_iter().zip(["390", "1440"]) {
        let dui = Dui {
            binary: Path::new("dui"),
            home: "/home/a",
        };
        let command = dui.expansion(path, Path::new("out.json"), size);
        let args: Vec<_> = command.get_args().filter_map(|arg| arg.to_str()).collect();
        assert!(args.contains(&"--execute") && args.contains(&"--all-screens"));
        assert!(args.windows(2).any(|pair| pair == ["--width", width]));
    }
    for (screens, seconds) in [(1, 300), (5, 450), (10, 900), (100, 900)] {
        assert_eq!(expand::deadline(screens), Duration::from_secs(seconds));
    }
}

#[test]
fn execution_counts_must_cover_every_screen() {
    let counts = |executed: i64, unverified: i64, fallback: i64| json!({"execution":{"executed":executed,"unverified":unverified,"staticFallback":fallback}});
    for good in [counts(0, 0, 1), counts(1, 0, 0), counts(1, 1, 0)] {
        assert!(expand::diagnostics(&good, 1).is_ok(), "{good}");
    }
    for bad in [
        json!({"screens":1}),
        json!({"execution":{"executed":1,"unverified":0}}),
        counts(0, 1, 1),
        counts(1, 0, 1),
        counts(0, 0, 0),
        counts(1, -1, 0),
    ] {
        assert!(expand::diagnostics(&bad, 1).is_err(), "{bad}");
    }
}

#[test]
fn state_owners_exclude_private_inputs_and_reject_substitution() -> Result {
    let dir = repository().join("adapters/render-gpui/fixtures");
    let private: Value = files::json(&dir.join("workspace/dui.json"))?;
    let public = files::json(&dir.join("showcase/workspace/source-inputs.json"))?;
    let screens = ["Orders", "Settings"]
        .map(|id| json!({"id":id,"component":format!("App.tsx#{id}"),"route":format!("/{id}")}));
    let owners = |s: &[Value]| -> Result<Value> {
        Ok(json!(expand::owners(s, &public, &private["sourceInputs"])?))
    };
    let result = owners(&screens)?;
    assert!(!result.to_string().contains("sessionStorage"));
    assert_eq!(
        result,
        json!([
            ["compact", screens[1]],
            ["empty", screens[0]],
            ["error", screens[0]],
            ["filter-open", screens[0]]
        ])
    );
    assert!(owners(&screens[1..]).is_err());
    assert!(owners(&[screens[0].clone(), screens[1].clone(), screens[0].clone()]).is_err());
    let original = json!({"screens":[screens[0]],"diagnostics":[{"code":"browserless-execution","message":"Orders: executed"}]});
    expand::state_screen(&screens[0], &original)?;
    for (path, value) in [
        ("/screens", json!(screens)),
        ("/screens/0/route", json!("/wrong")),
        ("/diagnostics", json!([])),
        ("/diagnostics/0/code", json!("execution-failed")),
    ] {
        let mut m = original.clone();
        *m.pointer_mut(path).ok_or("Missing state field")? = value;
        assert!(expand::state_screen(&screens[0], &m).is_err());
    }
    Ok(())
}

#[test]
fn apps_requires_every_executed_root_and_exact_integration_list() -> Result {
    let screens:Vec<_>=(0..12).map(|i|json!({"component":i.to_string(),"route":if i==0{"/apps".into()}else{format!("/{i}")}})).collect();
    let filter = json!({"props":{"role":{"value":"combobox"},"aria-expanded":{"value":"false"}}});
    let parts:Vec<_>=(0..16).map(|i|json!({"kind":"literal","value":if i==0{"Here's a list of your apps for the integration!"}else{"Connect"}})).collect();
    let components:Vec<_>=screens.iter().map(|s|json!({"id":s["component"],"root":{"location":{"file":"browserless-dom-abc.json"},"children":[filter,filter,{"parts":parts}]}})).collect();
    let original = json!({"screens":screens,"components":components});
    expand::apps(&original)?;
    for (path, value, msg) in [
        (
            "/components/1/root/location/file",
            json!("static.tsx"),
            "static fallback",
        ),
        (
            "/components/0/root/children/0/props/aria-expanded/value",
            json!("true"),
            "filters",
        ),
        (
            "/components/0/root/children/2/parts",
            json!([parts[0]]),
            "integrations",
        ),
    ] {
        let mut m = original.clone();
        *m.pointer_mut(path).ok_or("Missing field")? = value;
        assert!(
            expand::apps(&m)
                .expect_err("bad apps")
                .to_string()
                .contains(msg)
        );
    }
    Ok(())
}
