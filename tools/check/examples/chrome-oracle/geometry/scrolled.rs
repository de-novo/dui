//! A record of a scrolled page gives the same report with boxes from `dui layout-boxes` as
//! with boxes from the web renderer. `fixtures/scrolled-page/README.md` says how the saved
//! files were made.
use super::*;
use std::path::Path;

fn report(boxes: &str) -> Result<Value> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scrolled-page");
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("report.json");
    let mut args = vec!["--component".to_owned(), "page".to_owned()];
    for (flag, path) in [
        ("--model", folder.join("model.json")),
        ("--chrome", folder.join("chrome.json")),
        ("--boxes", folder.join(boxes)),
        ("--out", out.clone()),
    ] {
        args.extend([flag.to_owned(), path.display().to_string()]);
    }
    assert_eq!(run(&args, &mut Vec::new())?, 0);
    audit::read_json(&out.display().to_string())
}

/// Equal but for the last digits of a number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a
            .as_f64()
            .zip(b.as_f64())
            .is_some_and(|(a, b)| (a - b).abs() < 0.02),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

#[test]
fn a_scrolled_record_gives_the_result_of_the_web_renderer() -> Result {
    let (mut web, mut layout) = (report("web-boxes.json")?, report("layout-boxes.json")?);
    assert_eq!(audit::read_json(&chrome_path())?["scroll"]["y"], 300);
    assert_eq!(web["alignment"], layout["alignment"]);
    let mut gaps = Vec::new();
    for (web, layout) in rows(&mut web).iter_mut().zip(rows(&mut layout)) {
        let id = web["nodeId"].clone();
        let (painted, modeled) = (web["background"].take(), layout["background"].take());
        if modeled["comparable"] == false {
            gaps.push(json!([id, modeled["reason"]]));
        } else {
            assert_eq!(painted["equal"], modeled["equal"], "{id}");
        }
        assert!(same(web, layout), "{id}\n{web:#}\n{layout:#}");
    }
    assert_eq!(
        json!(gaps),
        json!([[
            "picture",
            "background images and gradients are not compared"
        ]])
    );
    for part in [
        "positioningSources",
        "positioningExclusions",
        "relativeRows",
        "relativeExclusions",
    ] {
        assert!(same(&web[part], &layout[part]), "{part}");
    }
    // The model turns one box in another order than the page, and only that one is elsewhere.
    let apart: Vec<_> = rows(&mut layout)
        .iter()
        .filter(|row| row["maxAbsDelta"].as_f64().is_some_and(|px| px > 0.02))
        .map(|row| row["nodeId"].clone())
        .collect();
    assert_eq!(json!(apart), json!(["turned", "in-turned"]));
    assert_eq!(layout["positioningExclusions"][0]["nodeId"], "open-inset");
    Ok(())
}

fn chrome_path() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/scrolled-page/chrome.json")
        .display()
        .to_string()
}

fn rows(report: &mut Value) -> &mut Vec<Value> {
    report["rows"].as_array_mut().expect("rows")
}
