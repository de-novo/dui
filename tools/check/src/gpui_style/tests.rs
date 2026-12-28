//! Negative checks use the recorded inputs and captures. Never supply synthetic
//! pictures to the host ledger.
use super::*;

fn archive() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(ARCHIVE)
        .join("overlap/390x844")
}

#[test]
fn border_ink_or_stale_provenance_cannot_replace_the_order_control() -> Result {
    let dir = archive();
    let source = fs::read(dir.join("style.json"))?;
    let model: Value = serde_json::from_slice(&fs::read(dir.join("base.json"))?)?;
    let expected = binding::remove_order(model.clone(), &source, "frame")?;
    let control: Value = serde_json::from_slice(&fs::read(dir.join("without-order.json"))?)?;
    assert_eq!(expected, control);
    assert!(binding::remove_order(control, &source, "frame").is_err());
    assert!(binding::remove_order(model.clone(), b"[]", "frame").is_err());
    let mut wrong = model;
    let style = wrong
        .pointer_mut("/components/0/root/children/0/children/0/style")
        .and_then(Value::as_array_mut)
        .ok_or("missing frame style")?;
    let marker = style
        .iter_mut()
        .find(|d| d["property"] == "foregroundLayers")
        .ok_or("no order")?;
    marker["value"]["value"] = json!("none");
    assert!(binding::remove_order(wrong, &source, "frame").is_err());
    Ok(())
}

#[test]
fn intact_border_and_later_sibling_are_both_required() -> Result {
    let read = |name: &str| pixels::decode(&fs::read(archive().join(name))?, 390, 844);
    let base = read("native/base.png")?;
    let control = read("dui/without-order.png")?;
    let clear = read("native/omit-frame-border_color.png")?;
    let earlier = read("native/omit-later-background.png")?;
    pixels::order(390, &base, &control, &clear, &earlier)?;
    for bad in [&base, &clear, &read("native/omit-frame-border_widths.png")?] {
        assert!(pixels::order(390, &base, bad, &clear, &earlier).is_err());
    }
    assert!(pixels::order(390, &base, &control, &clear, &base).is_err());
    let mut changed = base.clone();
    changed[3] -= 3;
    assert!(pixels::compare(&base, &changed).is_err());
    Ok(())
}

#[test]
fn prepaint_bounds_and_reports_cannot_drift() -> Result {
    let load = |name: &str| -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(archive().join(name))?)?)
    };
    let base = load("dui/base.png.json")?;
    let control = load("dui/without-order.png.json")?;
    let mut bounds = load("native/base.json")?;
    binding::geometry(&bounds, &base, &control)?;
    bounds["frame"][0] = json!(0);
    assert!(binding::geometry(&bounds, &base, &control).is_err());
    assert!(binding::geometry(&bounds, &base, &Value::Null).is_err());
    Ok(())
}

#[test]
fn archive_identifies_the_recording_host_independently_of_the_checker() -> Result {
    for (key, label) in [("linux", "Linux"), ("macos", "macOS")] {
        let platform: Platform = serde_json::from_value(json!(key))?;
        assert_eq!(serde_json::to_value(platform)?, json!(key));
        assert_eq!(
            platform.source(),
            format!("GPUI 0.3.0 Style on {label} at 1x, 390x844 and 1440x920")
        );
    }
    for unknown in [Value::Null, json!("unknown")] {
        assert!(serde_json::from_value::<Platform>(unknown).is_err());
    }
    Ok(())
}
