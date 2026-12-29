use super::*;

#[test]
fn compares_at_the_closed_tolerances_and_preserves_unrenderable_details() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    for side in ["dui", "chrome"] {
        fs::create_dir(root.join(side))?;
    }
    let names = ["z.json", "a.json", "b.json", "X.json"].map(String::from);
    for name in &names {
        fs::write(
            root.join("dui").join(format!("{name}.png.json")),
            r#"{"unrenderable":[{"property":"fill","reason":"missing mask"}]}"#,
        )?;
        fs::write(root.join("chrome").join(format!("{name}.png.json")), "[]")?;
    }
    fs::write(
        root.join("dui/z.json.png.json"),
        r#"{"error":"model failed"}"#,
    )?;
    fs::write(
        root.join("chrome/a.json.png.json"),
        r#"["no ink","offscreen"]"#,
    )?;
    for (name, color) in [("a.json", 24), ("b.json", 25)] {
        let rgba = [color, 0, 0, 255].repeat(8);
        image::write(&root.join("dui").join(format!("{name}.png")), 4, 2, &rgba)?;
        image::write(
            &root.join("chrome").join(format!("{name}.png")),
            4,
            2,
            &[0, 0, 0, 255].repeat(8),
        )?;
    }
    let rows = rows(root, &names, 24, 8)?;
    assert_eq!(
        rows.iter()
            .map(|r| (&*r.name, r.pixels, r.equal))
            .collect::<Vec<_>>(),
        [
            ("a.json", 0, true),
            ("b.json", 8, true),
            ("X.json", -1, false),
            ("z.json", -1, false)
        ]
    );
    assert_eq!(
        totals(&rows),
        [
            "1 pictures hold a value that Chrome cannot draw",
            "1 of 3 pictures are equal to Chrome's"
        ]
    );
    let lines = lines(&rows);
    assert_eq!(
        lines[0],
        "a\tnot drawn by the web renderer: no ink; offscreen"
    );
    assert!(lines[1].ends_with("(reported: fill: missing mask)"));
    assert_eq!(lines[2], "z\tdui: model failed");
    let lower = compare(root, "b.json", 24, 7)?;
    assert!(!lower.equal);
    assert_eq!(lower.text, "8 pixels in 4x2 at 0,0");
    assert!(serde_json::to_value(lower)?.get("undrawn").is_none());
    Ok(())
}

#[test]
fn missing_report_is_not_an_equality_verdict() -> Result<()> {
    let dir = tempfile::tempdir()?;
    assert!(compare(dir.path(), "missing.json", 24, 8).is_err());
    Ok(())
}

#[test]
fn cell_and_picture_names_sort_together() {
    let mut names = [
        "z.json",
        "x@pictures.json",
        "Z.json",
        "x--test.json",
        "x.json",
        "x1.json",
    ];
    names.sort_by(|a, b| order(a, b));
    assert_eq!(
        names,
        [
            "x--test.json",
            "x.json",
            "x@pictures.json",
            "x1.json",
            "z.json",
            "Z.json"
        ]
    );
}
