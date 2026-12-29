use super::*;
use tempfile::tempdir;

#[test]
fn ordered_sets_collisions_and_filters() -> Result<()> {
    let tmp = tempdir()?;
    let repo = tmp.path();
    let fixtures = repo.join("adapters/render-web/fixtures");
    for dir in ["cells", "cell-sets", "pictures"] {
        fs::create_dir_all(fixtures.join(dir))?;
    }
    fs::write(fixtures.join("cells/a.json"), "{}")?;
    fs::write(fixtures.join("cells/manifest.json"), "invalid")?;
    fs::write(fixtures.join("cells/a.assert.json"), "invalid")?;
    fs::write(
        fixtures.join("cell-sets/a.json"),
        r#"{"cells":{"z=x:y":{"model":{}},"a":{"model":{}}}}"#,
    )?;
    fs::write(
        fixtures.join("pictures/a.json"),
        r#"{"models":{"":{},"a":{}}}"#,
    )?;
    fs::write(fixtures.join("pictures/b.json"), r#"{"models":{"😀":{}}}"#)?;
    let result = prepare(repo, &repo.join("out"), None, None, None)?;
    assert_eq!(
        result
            .iter()
            .map(|(n, o)| (n.as_str(), o.as_str()))
            .collect::<Vec<_>>(),
        [
            ("a.json", "cells"),
            ("z--x@y.json", "cell-sets"),
            ("a@cell-sets.json", "cell-sets"),
            ("a@pictures.json", "pictures"),
            ("😀.json", "pictures"),
            (".json", "pictures")
        ]
    );
    let selected = prepare(
        repo,
        &repo.join("selected"),
        None,
        Some(&["x@y".into()]),
        None,
    )?;
    assert_eq!(selected, [("z--x@y.json".into(), "cell-sets".into())]);
    Ok(())
}

#[test]
fn root_defaults_and_provenance() -> Result<()> {
    let mut model = json!({"components":[{"root":{"location":{"line":3},"style":[
        {"property":"fontSize","value":{"kind":"length","unit":"px","value":18}},
        {"property":"fontSize","when":{},"value":{"kind":"length","unit":"px","value":20}}
    ]}},{"root":{"style":[{"property":"fontFamily"},{"property":"lineHeight"}]}}]});
    defaults(&mut model, Some(22.5))?;
    let style = &model["components"][0]["root"]["style"];
    assert_eq!(style[0]["property"], "lineHeight");
    assert_eq!(style[0]["value"]["value"], 22.5);
    assert_eq!(style[1]["value"]["value"], "Arial");
    assert_eq!(
        style[1]["from"],
        json!({"syntax":"inline","text":"comparison default","location":{"line":3}})
    );
    assert_eq!(
        model["components"][1]["root"]["style"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        model["documentStyle"],
        json!({"rootFontSize":{"value":18,"unit":"px"},"colorScheme":"light"})
    );
    Ok(())
}

#[test]
fn images_and_font_assets() -> Result<()> {
    let tmp = tempdir()?;
    let repo = tmp.path();
    let fixtures = repo.join("adapters/render-web/fixtures");
    let cells = fixtures.join("cells");
    fs::create_dir_all(&cells)?;
    fs::create_dir_all(fixtures.join("cell-fonts"))?;
    fs::write(fixtures.join("cell-fonts/font.ttf"), "abc")?;
    fs::write(cells.join("asset-present.ttf"), "existing")?;
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let model = json!({"documentStyle":{"fontFaces":[{"sources":[
        {"kind":"asset","asset":"asset-present.ttf","sha256":hash},
        {"kind":"asset","asset":"asset-new.ttf","sha256":hash}
    ]}]},"nodes":[
        {"props":{"assetSrc":{"value":"data:image/png;base64,YWJj"}}},
        {"props":{"assetSrc":{"value":"data:image/svg+xml,%61b%63"}}},
        {"props":{"assetSrc":{"value":"data:image/jpeg,abc"}}}
    ]});
    fs::write(cells.join("file.json"), model.to_string())?;
    prepare(repo, repo, None, None, None)?;
    let dir = repo.join("models");
    let loaded: Value = serde_json::from_slice(&fs::read(dir.join("file.json"))?)?;
    for (index, ext) in ["png", "svg", "jpeg"].iter().enumerate() {
        let name = format!("asset-ba7816bf8f01cfea.{ext}");
        assert_eq!(loaded["nodes"][index]["props"]["assetSrc"]["value"], name);
        assert_eq!(fs::read(dir.join(name))?, b"abc");
    }
    assert_eq!(fs::read(dir.join("asset-present.ttf"))?, b"existing");
    assert_eq!(fs::read(dir.join("asset-new.ttf"))?, b"abc");
    Ok(())
}

#[test]
fn rejects_invalid_inputs_and_escaping_names() -> Result<()> {
    let tmp = tempdir()?;
    let repo = tmp.path();
    let dir = repo.join("pictures");
    fs::create_dir(&dir)?;
    for (i, input) in [
        r#"{"models":{"../escape":{}}}"#,
        r#"{"models":{"bad":{"components":1}}}"#,
        r#"{"models":{"bad":{"props":{"assetSrc":{"value":"data:image/png,%ZZ"}}}}}"#,
        "{}",
        "{",
    ]
    .iter()
    .enumerate()
    {
        fs::write(dir.join("set.json"), input)?;
        let out = repo.join(i.to_string());
        assert!(prepare(repo, &out, Some(std::slice::from_ref(&dir)), None, None).is_err());
        assert!(!out.join("escape.json").exists());
    }
    Ok(())
}
