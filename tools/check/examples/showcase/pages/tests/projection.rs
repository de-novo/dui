use super::super::{MODELS, projection};
use crate::{Result, files, repository};
use serde_json::{Value, json};
use std::fs;

#[test]
fn inert_script_identity_is_preserved_and_errors_hide_private_names() -> Result {
    let mut m = json!({"arms":[{"template":{"tag":"SCRIPT","id":"s","props":{"src":"local.js"},"propSources":{},"children":[{"text":"payload"}]}}],"props":{"title":"title","dangerouslySetInnerHTML":{"__html":"payload"}}});
    assert!(projection::check(&m, &[]).is_err());
    projection::project(&mut m, false)?;
    projection::check(&m, &[])?;
    assert_eq!(
        m,
        json!({"arms":[{"template":{"tag":"SCRIPT","id":"s"}}],"props":{"title":"title"}})
    );
    for k in ["props", "propSources", "attributes", "children", "text"] {
        assert!(projection::check(&json!([{"tag":"script",(k):{}}]), &[]).is_err());
    }
    for k in [
        "executedDocument",
        "bootstrapJs",
        "artifactRoot",
        "routeShells",
        "__html",
        "dangerouslySetInnerHTML",
    ] {
        assert!(projection::check(&json!({"nested":[{(k):{}}]}), &[]).is_err());
    }
    for s in [
        "file:///local",
        "/tmp/run",
        "/private/run",
        "/var/folders/a",
        "<script src='x'>",
        "asset /build/home/a",
    ] {
        assert!(projection::check(&json!({"nested":[s]}), &["/build/home".into()]).is_err());
    }
    let capture = |node: Value| json!({"cells":[{"renderTree":[node]}]});
    let good = capture(json!({"tag":"code","text":"<script>","attributes":{}}));
    projection::check(&serde_json::from_str(&good.to_string())?, &[])?;
    assert!(projection::check(&good, &["script".into()]).is_err());
    for node in [
        json!({"tag":"script","text":"<script>"}),
        json!({"tag":"div","text":"<script>"}),
        json!({"tag":"code","text":"<script>run()</script>"}),
        json!({"tag":"code","text":"<script src='local.js'>"}),
        json!({"tag":"code","text":"<script>","attributes":{"title":"<script>"}}),
        json!({"tag":"code","text":"<script>","children":[{"tag":"script","props":{}}]}),
        json!({"tag":"code","text":"/tmp/private"}),
    ] {
        assert!(projection::check(&capture(node), &[]).is_err());
    }
    let private = capture(
        json!({"tag":"code","text":"<script>","attributes":{"/private/key":"/tmp/secret"}}),
    );
    assert_eq!(
        projection::check(&private, &[])
            .expect_err("private path")
            .to_string(),
        "Private path or script in Pages model at $.cells[].renderTree[].attributes.*"
    );
    Ok(())
}
#[test]
fn only_a_complete_literal_in_a_code_element_is_inert() -> Result {
    let part = json!({"kind":"literal","value":"<script>"});
    let text = json!({"kind":"text","parts":[part]});
    let code = json!({"kind":"element","tag":"code","children":[text]});
    let model =
        |node: &Value| json!({"components":[{"root":{"kind":"fragment","children":[node]}}]});
    let mut good = model(&code);
    projection::project(&mut good, false)?;
    assert_eq!(good, model(&code));
    projection::check(&good, &[])?;
    assert!(projection::check(&good, &["script".into()]).is_err());
    for (path, value) in [
        ("/kind", json!("instance")),
        ("/tag", json!("div")),
        ("/tag", json!("script")),
        ("/children", json!([text, text])),
        ("/children", json!([[text]])),
        ("/children/0/kind", json!("expression")),
        (
            "/children/0/parts",
            json!([part,{"kind":"literal","value":"run()"}]),
        ),
        ("/children/0/parts/0/kind", json!("binding")),
        ("/children/0/parts/0/value", json!("<script>run()</script>")),
        ("/children/0/parts/0/value", json!("file:///private")),
    ] {
        let mut bad = code.clone();
        *bad.pointer_mut(path).ok_or("Missing code field")? = value;
        assert!(projection::check(&model(&bad), &[]).is_err(), "{path}");
    }
    let mut bad = code.clone();
    bad["props"] = json!({"title":"<script>"});
    assert!(projection::check(&model(&bad), &[]).is_err());
    assert!(projection::check(&model(&json!({"props":{"code":code}})), &[]).is_err());
    Ok(())
}

#[test]
fn fonts_keep_declared_addresses_and_one_diagnostic_per_face() -> Result {
    let local = json!({"kind":"local","name":"Inter"});
    let linked = json!({"kind":"external","url":"https://fonts.example/unfetched.woff2"});
    let loc = json!({"file":"app.css","line":1,"column":1});
    let mut m = json!({"documentStyle":{"fontFaces":[{"location":loc,"sources":[local,{"kind":"asset","path":"fonts/inter.woff2","format":"woff2","asset":"asset.woff2","bytes":4,"sha256":"abc"},{"kind":"external","url":"https://fonts.example/inter.woff2","retrievedUrl":"https://cdn.example/inter.woff2","license":"OFL-1.1","asset":"asset.woff2","sha256":"abc","bytes":4}]},{"sources":[linked]}]}});
    projection::project(&mut m, false)?;
    let once = m.clone();
    projection::project(&mut m, false)?;
    assert_eq!(m, once);
    assert_eq!(
        m["documentStyle"]["fontFaces"][0]["sources"],
        json!([local,{"kind":"unavailable","path":"fonts/inter.woff2","format":"woff2"},{"kind":"external","url":"https://fonts.example/inter.woff2","license":"OFL-1.1"}])
    );
    assert_eq!(
        m["documentStyle"]["fontFaces"][1]["sources"],
        json!([linked])
    );
    assert_eq!(
        m["diagnostics"],
        json!([{"code":"archive-font-unavailable","message":"Font unavailable because this archive does not ship the file.","location":loc}])
    );
    Ok(())
}

fn products() -> Result<(tempfile::TempDir, Value)> {
    let dir = tempfile::tempdir()?;
    let dest = dir.path().join("locale-products");
    fs::create_dir(&dest)?;
    let mut nodes = vec![];
    for name in ["tea.svg", "rice.svg"] {
        let bytes = files::read(
            &repository()
                .join("examples/locale-products/public")
                .join(name),
        )?;
        let asset = format!("asset-{}.svg", files::hex(&bytes));
        fs::write(dir.path().join(&asset), bytes)?;
        nodes.push(json!({"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":format!("/{name}")},"assetSrc":{"kind":"literal","value":asset}}}));
    }
    let model = json!({"components":nodes});
    for name in MODELS {
        fs::write(dest.join(name), model.to_string())?;
    }
    Ok((dir, model))
}
fn asset(m: &Value, i: usize) -> &str {
    super::super::text(&m["components"][i]["props"]["assetSrc"], "value")
}

#[test]
fn only_approved_images_ship_and_geometry_survives_omission() -> Result {
    let (dir, mut m) = products()?;
    let root = dir.path();
    let dest = root.join("locale-products");
    fs::write(root.join("asset-private.svg"), "private")?;
    projection::stage(root, &dest)?;
    assert_eq!(fs::read_dir(&dest)?.count(), 4);
    for i in 0..2 {
        assert_eq!(
            fs::read(root.join(asset(&m, i)))?,
            fs::read(dest.join(asset(&m, i)))?
        );
    }
    let original = m.clone();
    projection::project(&mut m, true)?;
    assert_eq!(m, original);
    m["components"][0]["props"]["assetSrc"]["value"] = asset(&original, 1).into();
    assert!(projection::project(&mut m, true).is_err());
    m["components"][0]["props"]["src"]["value"] = "/missing.png".into();
    projection::project(&mut m, true)?;
    assert!(m["components"][0]["props"].get("assetSrc").is_none());
    let mut node = original["components"][0].clone();
    node["props"]["width"] = json!({"kind":"literal","value":90});
    node["location"] = json!({"file":"example.tsx","line":1,"column":1});
    let mut doc = json!({"components":[{"template":{"children":[node]}}]});
    for _ in 0..2 {
        projection::project(&mut doc, false)?;
    }
    assert_eq!(
        doc["components"][0]["template"]["children"][0]["props"],
        json!({"src":node["props"]["src"],"width":node["props"]["width"]})
    );
    assert_eq!(
        doc["diagnostics"],
        json!([{"code":"archive-image-unavailable","message":"Image unavailable because this archive does not ship the asset.","location":node["location"]}])
    );
    Ok(())
}

#[test]
fn both_models_must_reference_both_exact_images_before_any_write() -> Result {
    let (dir, m) = products()?;
    let root = dir.path();
    let dest = root.join("locale-products");
    for name in MODELS {
        let path = dest.join(name);
        for bad in [
            format!("../{}", asset(&m, 0)),
            "https://example.org/image.svg".into(),
            format!("asset-{}.svg", "b".repeat(64)),
            asset(&m, 1).into(),
        ] {
            let mut changed = m.clone();
            changed["components"][0]["props"]["assetSrc"]["value"] = bad.into();
            fs::write(&path, changed.to_string())?;
            assert!(
                projection::stage(root, &dest)
                    .expect_err("wrong reference")
                    .to_string()
                    .contains("Unexpected product image")
            );
        }
        fs::write(&path, json!([m["components"][1]]).to_string())?;
        assert!(
            projection::stage(root, &dest)
                .expect_err("missing image")
                .to_string()
                .contains("Missing product image")
        );
        fs::write(&path, m.to_string())?;
    }
    assert_eq!(fs::read_dir(dest)?.count(), 2);
    Ok(())
}

#[cfg(unix)]
#[test]
fn reject_altered_missing_linked_or_existing_images_before_copy() -> Result {
    use std::os::unix::fs::symlink;
    let (dir, m) = products()?;
    let root = dir.path();
    let dest = root.join("locale-products");
    let path = root.join(asset(&m, 1));
    let other = root.join("original");
    let bytes = fs::read(&path)?;
    fs::write(&path, vec![0; bytes.len()])?;
    let reject = || {
        projection::stage(root, &dest)
            .expect_err("invalid file")
            .to_string()
    };
    assert!(reject().contains("digest mismatch"));
    fs::remove_file(&path)?;
    assert!(!reject().is_empty());
    fs::write(&other, &bytes)?;
    symlink(&other, &path)?;
    assert!(!reject().is_empty());
    fs::remove_file(&path)?;
    fs::hard_link(&other, &path)?;
    assert!(reject().contains("Invalid product illustration"));
    fs::remove_file(&path)?;
    fs::write(&path, &bytes)?;
    symlink(&other, dest.join(asset(&m, 1)))?;
    assert!(reject().contains("destination already exists"));
    assert!(!dest.join(asset(&m, 0)).exists());
    Ok(())
}
#[test]
fn public_manifest_drops_only_local_fixture_and_rejects_duplicates() -> Result {
    let (dir, _) = products()?;
    let root = dir.path();
    fs::create_dir(root.join("dispatch"))?;
    let runs = json!([{"key":"workspace"},{"key":"dispatch"}]);
    assert!(projection::runs(root, &json!([{"key":"locale-products"}])).is_err());
    assert!(root.join("locale-products").exists());
    fs::write(root.join("runs.json"), runs.to_string())?;
    assert!(super::super::archive::manifest(root).is_err());
    projection::runs(root, &runs)?;
    assert!(root.join("dispatch").is_dir());
    assert_eq!(json!(super::super::archive::manifest(root)?), runs);
    for bad in [
        json!([]),
        json!([{"key":"a"},{"key":"a"}]),
        json!([{"key":"../x"}]),
        json!([{"key":"locale-products"}]),
    ] {
        fs::write(root.join("runs.json"), bad.to_string())?;
        assert!(super::super::archive::manifest(root).is_err());
    }
    Ok(())
}
