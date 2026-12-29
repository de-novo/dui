//! Capture one screen in three languages and report the faults of each (#12).
use super::{Case, Path, Result, Value, array, find, fs, json, path, read, string};

pub(super) fn check(c: &Case) -> Result<Value> {
    c.toggle()?;
    fs::write(c.site.join("main.tsx"), include_str!("locales/main.tsx"))?;
    fs::create_dir(c.site.join("locales"))?;
    for (name, messages) in [
        (
            "en",
            json!({"title":"Settings","subtitle":"Manage preferences","action":"Save"}),
        ),
        // German has no subtitle, and its action is wider than the button.
        (
            "de",
            json!({"title":"Einstellungen","action":"Einstellungen speichern und synchronisieren"}),
        ),
        (
            "ar",
            json!({"title":"الإعدادات","subtitle":"إدارة التفضيلات","action":"حفظ"}),
        ),
    ] {
        fs::write(
            c.site.join(format!("locales/{name}.json")),
            messages.to_string(),
        )?;
    }
    let manifest = c.manifest(json!({
        "tsconfig": "tsconfig.json",
        "path": "/",
        "widths": [375],
        "locales": ["en", "de", "ar"],
        "readySelector": "[data-testid=settings-screen]",
    }))?;
    let run = c.run(&["run", path(&c.site), path(&manifest)])?;
    let report = read(Path::new(string(&run["output"])).join("report.json"))?;
    let locales = &report["locales"];
    assert_eq!(
        locales.as_object().map(|all| all.len()),
        Some(3),
        "{locales}"
    );
    for (name, missing) in [
        ("en", json!([])),
        ("de", json!(["subtitle"])),
        ("ar", json!([])),
    ] {
        assert_eq!(locales[name]["cells"], 1, "{name}");
        assert_eq!(locales[name]["missingKeys"], missing, "{name}");
    }
    let audit = |name: &str| &find(&report["cells"], "locale", name)["localeAudit"];
    assert_eq!(audit("en")["overflows"], json!([]));
    assert_eq!(locales["en"]["overflowCount"], 0);
    let wide = &audit("de")["overflows"];
    let button = r#"[data-testid="save-action"]"#;
    assert!(
        array(wide).iter().any(|o| o["selector"] == button),
        "{wide}"
    );
    assert!(locales["de"]["overflowCount"].as_u64() >= Some(1));
    // The page never sets a direction, so Arabic is rendered from left to right.
    let direction = &audit("ar")["rtlMismatch"];
    assert_eq!(direction["expected"], "rtl");
    assert_eq!(direction["observed"], "ltr");
    assert_eq!(locales["ar"]["rtlMismatches"], 1);
    Ok(json!({"ok":true,"locales":locales}))
}
