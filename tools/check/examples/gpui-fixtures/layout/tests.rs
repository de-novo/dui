use super::*;

fn rect(id: &str, width: f64, height: f64) -> Bounds {
    Bounds {
        id: id.into(),
        width,
        height,
    }
}

#[test]
fn wrap_and_maximum_keep_the_one_pixel_tolerance() {
    let wrap = |w, h| check("layout-wrap-390.json", &[rect("node:wrap-target", w, h)]);
    assert!(wrap(389.0, 22.1).is_ok());
    assert!(wrap(391.0, 72.0).is_ok());
    assert!(wrap(390.0, 22.0).is_err());
    assert!(wrap(388.9, 72.0).is_err());
    let maximum = |w| check("layout-max-width.json", &[rect("node:max-target", w, 40.0)]);
    assert!(maximum(241.0).is_ok());
    assert!(maximum(238.9).is_err());
}

#[test]
fn incomplete_or_ambiguous_bounds_cannot_prove_a_layout() {
    for invalid in [
        r#"{}"#,
        r#"[{"id":"node:max-target","height":4}]"#,
        r#"[{"id":"node:max-target","height":4,"width":"240"}]"#,
        r#"[{"id":"node:max-target","height":4,"width":1e500}]"#,
    ] {
        assert!(serde_json::from_str::<Vec<Bounds>>(invalid).is_err());
    }
    assert!(check("layout-max-width.json", &[]).is_err());
    let duplicate = [
        rect("node:max-target", 180.0, 4.0),
        rect("node:max-target", 240.0, 4.0),
    ];
    assert!(check("layout-max-width.json", &duplicate).is_err());
    for link in ["node:inherited-link", "node:ua-link"] {
        assert!(check("fallback-inheritance.json", &[rect(link, 80.0, 17.0)]).is_err());
    }
}

#[test]
fn spawn_failure_names_the_binary() -> std::io::Result<()> {
    let root = tempfile::tempdir()?;
    let binary = root.path().join("missing-gpui");
    let error = verify(root.path(), &binary, Duration::from_secs(1)).expect_err("no binary");
    assert!(error.contains("missing-gpui"), "{error}");
    Ok(())
}
