#[test]
fn executed_image_requires_matching_served_bytes_and_dependency() {
    let site = tempfile::tempdir().expect("site");
    let output = tempfile::tempdir().expect("output");
    let mut images = super::ExecutedImages::new(&output.path().join("expanded.json"));
    let file = site.path().join("product.svg");
    let bytes = b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/>";
    std::fs::write(&file, bytes).expect("image");
    let digest = format!("{:x}", sha2::Sha256::digest(bytes));
    let files = std::collections::BTreeMap::from([(
        file.canonicalize()
            .expect("canonical")
            .to_string_lossy()
            .into_owned(),
        digest.clone(),
    )]);
    let copy = |images: &mut super::ExecutedImages, url: &str| {
        images.copy_loaded(site.path(), url, &files)
    };
    assert!(
        images
            .copy_loaded(site.path(), "/product.svg", &Default::default())
            .is_none()
    );
    for path in [
        "//product.svg",
        "https://example.org/product.svg",
        "/../product.svg",
        "/product.svg?x",
    ] {
        assert!(copy(&mut images, path).is_none());
    }
    let name = copy(&mut images, "/product.svg").expect("copied");
    assert_eq!(name, format!("asset-{digest}.svg"));
    assert_eq!(
        std::fs::read(output.path().join(name)).expect("sibling"),
        bytes
    );
    std::fs::write(&file, b"<svg/>").expect("changed");
    assert!(copy(&mut images, "/product.svg").is_none());
}

#[test]
fn an_executed_image_has_the_type_of_its_bytes_not_of_its_name() {
    let png = png(270, 270);
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec();
    for (name, bytes, shown) in [
        ("avatar.jpg", &png, Some("png")),
        ("avatar.png", &png, Some("png")),
        ("text.jpg", &b"not an image".to_vec(), None),
        // A browser takes a vector image only by its name.
        ("vector.jpg", &svg, None),
        ("raster.svg", &png, None),
    ] {
        let site = tempfile::tempdir().expect("site");
        let output = tempfile::tempdir().expect("output");
        let mut images = super::ExecutedImages::new(&output.path().join("expanded.json"));
        let file = site.path().join(name);
        std::fs::write(&file, bytes).expect("image");
        let path = file.canonicalize().expect("canonical");
        let digest = format!("{:x}", sha2::Sha256::digest(bytes));
        let files = [(path.to_string_lossy().into_owned(), digest.clone())].into();
        assert_eq!(
            images.copy_loaded(site.path(), &format!("/{name}"), &files),
            shown.map(|extension| format!("asset-{digest}.{extension}")),
            "{name}"
        );
    }
}

#[test]
fn executed_css_images_are_read_from_the_served_output() {
    // `.icon::before { content: url(dot.png) }` and `list-style-image: url(dot.png)` on
    // an executed page: the runtime loads no CSS image, so the bytes come from the
    // served output.
    let site = tempfile::tempdir().expect("site");
    let output = tempfile::tempdir().expect("output");
    let mut images = super::ExecutedImages::new(&output.path().join("expanded.json"));
    let bytes = b"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'/>";
    std::fs::write(site.path().join("dot.svg"), bytes).expect("image");
    let digest = format!("{:x}", sha2::Sha256::digest(bytes));
    let location = serde_json::json!({"file":"a.css","line":1,"column":1,"start":0,"end":0});
    let image = serde_json::json!({"kind":"image","paint":{"kind":"image",
        "reference":{"kind":"project","path":"dot.svg"}}});
    let mut node: super::Node = serde_json::from_value(serde_json::json!({
        "kind":"element","id":"li","tag":"li","location":location,
        "marker":{"position":{"kind":"outside"},
            "content":{"kind":"image","image":image},
            "font":{"kind":"unresolved","reason":"test"},"location":location},
        "generatedBoxes":{"before":{"kind":"element","id":"li::before","tag":"dui:before",
            "location":location,"children":[{"kind":"element","id":"li::before/image-0",
            "tag":"img","location":location,
            "props":{"src":{"kind":"literal","value":"dot.svg"}}}]}},
    }))
    .expect("node");
    images.css_images(&mut node, site.path());
    let value = serde_json::to_value(&node).expect("value");
    let asset = format!("asset-{digest}.svg");
    assert_eq!(
        value.pointer("/marker/content/image/paint/reference/asset"),
        Some(&serde_json::json!(asset))
    );
    assert_eq!(
        value.pointer("/generatedBoxes/before/children/0/props/assetSrc/value"),
        Some(&serde_json::json!(asset))
    );
    assert!(output.path().join(&asset).is_file());
}

#[test]
fn gif_and_webp_headers_give_natural_dimensions() {
    let sides = |extension, bytes: &[u8]| {
        intrinsic_dimensions(extension, bytes).map(|size| (size.width, size.height))
    };
    assert_eq!(
        sides("gif", b"GIF89a\x03\x00\x02\x00\x00\x00\x00;"),
        Some((3, 2))
    );
    let mut extended = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x30\0\0\0".to_vec();
    extended.extend_from_slice(&[0x3f, 0x01, 0x00, 0x3f, 0x01, 0x00]);
    assert_eq!(sides("webp", &extended), Some((320, 320)));
    let mut lossless = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f".to_vec();
    // width 17 and height 9, each stored minus one in 14 bits.
    let bits: u32 = 16 | (8 << 14);
    lossless.extend_from_slice(&bits.to_le_bytes());
    lossless.resize(30, 0);
    assert_eq!(sides("webp", &lossless), Some((17, 9)));
    let mut lossy = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0\x9d\x01\x2a".to_vec();
    lossy.extend_from_slice(&40u16.to_le_bytes());
    lossy.extend_from_slice(&30u16.to_le_bytes());
    assert_eq!(sides("webp", &lossy), Some((40, 30)));
    assert_eq!(sides("webp", b"RIFF\0\0\0\0WEBPVP8X"), None);
}

#[test]
fn a_quarter_turn_in_the_exif_data_swaps_the_natural_sides() {
    // A 40×20 image. Chrome 151 gives naturalWidth 20 and naturalHeight 40 for the
    // orientations 5 to 8 of JPEG and PNG, and ignores the Exif data of WebP.
    let exif = |orientation: u8, little: bool| -> Vec<u8> {
        let mut out = Vec::new();
        if little {
            out.extend_from_slice(b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
            out.extend_from_slice(&[orientation, 0, 0, 0]);
        } else {
            out.extend_from_slice(b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
            out.extend_from_slice(&[0, orientation, 0, 0]);
        }
        out.extend_from_slice(&[0; 4]);
        out
    };
    let png = |exif: &[u8]| {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x28\0\0\0\x14\x08\x02\0\0\0".to_vec();
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(exif.len() as u32).to_be_bytes());
        out.extend_from_slice(b"eXIf");
        out.extend_from_slice(exif);
        out.extend_from_slice(b"\0\0\0\0\0\0\0\0IDAT\0\0\0\0");
        out
    };
    let jpeg = |exif: &[u8]| {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xe1];
        out.extend_from_slice(&(exif.len() as u16 + 8).to_be_bytes());
        out.extend_from_slice(b"Exif\0\0");
        out.extend_from_slice(exif);
        out.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 20, 0, 40, 1, 1, 0x11, 0]);
        out
    };
    for orientation in 1..=8 {
        let (width, height) = if orientation >= 5 { (20, 40) } else { (40, 20) };
        for little in [true, false] {
            let exif = exif(orientation, little);
            for (extension, bytes) in [("png", png(&exif)), ("jpg", jpeg(&exif))] {
                assert_eq!(
                    intrinsic_dimensions(extension, &bytes),
                    Some(NaturalSize {
                        width,
                        height,
                        orientation: u16::from(orientation),
                    }),
                    "{extension} {orientation}"
                );
            }
        }
    }
    // Broken data is no orientation.
    for exif in [
        &b""[..],
        b"II*\0",
        b"II*\0\xff\xff\xff\xff",
        b"XX*\0\x08\0\0\0",
    ] {
        let size = intrinsic_dimensions("png", &png(exif)).expect("size");
        assert_eq!((size.width, size.orientation), (40, 1));
    }
}

#[test]
fn svg_intrinsic_evidence_follows_css_images_sizing_rules() {
    let svg = |attrs: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attrs}></svg>"#);
    let both = svg_intrinsic_evidence(svg(r#"width="4" height="8""#).as_bytes());
    assert_eq!(both.width, Some(4.0));
    assert_eq!(both.height, Some(8.0));
    assert_eq!(both.ratio, Some(0.5));
    // Absolute CSS units convert at 96px per inch (CSS Values 4 §5.2).
    let units = svg_intrinsic_evidence(svg(r#"width="1in" height="72pt""#).as_bytes());
    assert_eq!(units.width, Some(96.0));
    assert_eq!(units.height, Some(96.0));
    // A viewBox alone gives the intrinsic ratio but no concrete axis.
    let ratio_only = svg_intrinsic_evidence(svg(r#"viewBox="0 0 10 20""#).as_bytes());
    assert_eq!(ratio_only.width, None);
    assert_eq!(ratio_only.ratio, Some(0.5));
    // The ratio of a viewBox wins over that of the two sides.
    let differs =
        svg_intrinsic_evidence(svg(r#"width="4" height="8" viewBox="0 0 3 1""#).as_bytes());
    assert_eq!(
        (differs.width, differs.height, differs.ratio),
        (Some(4.0), Some(8.0), Some(3.0))
    );
    // One axis plus the ratio determines the concrete size exactly.
    let partial = svg_intrinsic_evidence(svg(r#"width="5" viewBox="0 0 1 2""#).as_bytes());
    assert_eq!(partial.width, Some(5.0));
    assert_eq!(partial.height, None);
    assert_eq!(partial.ratio, Some(0.5));
    // Percentages are not intrinsic lengths, and a missing ratio keeps them
    // indistinguishable from absent attributes: no evidence.
    for attrs in [
        r#"width="100%" height="20""#,
        r#"width="4""#,
        r#"height="4""#,
        r#"width="100%" viewBox="0 0 x 2""#,
    ] {
        assert_eq!(
            svg_intrinsic_evidence(svg(attrs).as_bytes()),
            CssImageEvidence::default(),
            "{attrs}"
        );
    }
    assert_eq!(
        svg_intrinsic_evidence(b"<html></html>"),
        CssImageEvidence::default()
    );
}

use super::*;
use serde_json::json;

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes.extend_from_slice(&0u32.to_be_bytes());
    bytes
}

fn model(src: &str) -> Value {
    json!({"components":[{"root":{"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":src}},"children":[]}}]})
}

#[test]
fn feedback_matches_published_image_props_without_writing_assets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("public");
    fs::create_dir(&project).expect("project");
    fs::write(project.join("image.png"), png(31, 17)).expect("image");
    let served = url::Url::from_directory_path(&project).expect("served root");
    let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
    let mut wire = json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"},
        "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
        "edges":[], "diagnostics":[], "mockValues":[],
        "executedDocument":{"url":"https://example.test/","servedRoot":served.as_str()},
        "components":[{"id":"x","name":"X","location":location,
            "root":{"kind":"fragment","id":"root","location":location,"children":[
                {"kind":"element","id":"image","tag":"img","location":location,"props":{
                    (crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP):{"kind":"literal","value":"/image.png"},
                    "alt":{"kind":"literal","value":"sample"}}},
                {"kind":"element","id":"broken","tag":"div","location":location,"props":{
                    "assetSrc":{"kind":"literal","value":"missing.png"}}}
            ]}}]
    });
    let mut typed: SourceModel = serde_json::from_value(wire.clone()).expect("typed model");
    let path = dir.path().join("source-model.json");
    let mut document = Document::new(typed.clone()).expect("document");
    annotate_intrinsic_dimensions(&mut typed, &path);
    assert_eq!(fs::read_dir(dir.path()).expect("archive").count(), 1);
    let measured = serde_json::to_value(&typed).expect("feedback");
    let children = &measured["components"][0]["root"]["children"];
    assert_eq!(children[0]["props"]["intrinsicWidth"]["value"], 31);
    assert_eq!(children[0]["props"]["intrinsicHeight"]["value"], 17);
    assert!(children[1]["props"].get("assetSrc").is_none());
    let out = dir.path().join("out.json");
    let streamed = materialize_output(&mut document, &path, Some(&out));
    let stream_json = serde_json::to_value(&document).expect("materialized");
    // Both first writes must start with an empty archive.
    let reference = tempfile::tempdir().expect("reference");
    let published = materialize_expanded_model(
        &mut wire,
        &reference.path().join("source-model.json"),
        Some(&reference.path().join("out.json")),
    );
    assert_eq!(stream_json["components"], wire["components"]);
    assert_eq!(streamed.copied, 1);
    let repeated = materialize_expanded_model(&mut wire, &path, Some(&out));
    assert_eq!(repeated.copied, 0);
    assert_eq!(
        (streamed.linked, streamed.copied, streamed.bytes),
        (published.linked, published.copied, published.bytes)
    );
    assert_eq!(
        typed,
        serde_json::from_value::<SourceModel>(wire).expect("published")
    );
}

#[test]
fn published_output_carries_marker_and_generated_content_images() {
    // `ul { list-style-image: url(dot.png) }` and `.icon::before { content: url(...) }`
    // must reach `dui expand` output with copied bytes and natural sizes, or layout
    // drops the marker and the image box.
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("images")).expect("project");
    fs::write(project.join("images/dot.png"), png(20, 10)).expect("png");
    fs::write(
        dir.path().join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
    let image = json!({"kind":"image","paint":{"kind":"image","reference":{"kind":"project","path":"images/dot.png"}}});
    let marker = json!({"position":{"kind":"outside"},
        "content":{"kind":"image","image":image},
        "font":{"kind":"unresolved","reason":"test"},
        "location":location});
    let generated_image = json!({"kind":"element","id":"icon::before/image-0","tag":"img",
        "location":location,
        "props":{"src":{"kind":"literal","value":"images/dot.png"}}});
    let before = json!({"kind":"element","id":"icon::before",
        "tag":"dui:before","location":location,"children":[generated_image]});
    let wire = json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"},
        "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
        "edges":[], "diagnostics":[], "mockValues":[],
        "components":[{"id":"x","name":"X","location":location,
            "root":{"kind":"fragment","id":"root","location":location,"children":[
                {"kind":"element","id":"item","tag":"li","location":location,
                    "marker":marker},
                {"kind":"element","id":"icon","tag":"i","location":location,
                    "generatedBoxes":{"before":before}}
            ]}}]
    });
    let typed: SourceModel = serde_json::from_value(wire).expect("typed model");
    let path = dir.path().join("source-model.json");
    let mut document = Document::new(typed).expect("document");
    let outcome = materialize_output(&mut document, &path, None);
    assert_eq!(outcome.linked, 2);
    let published = serde_json::to_value(&document).expect("published");
    let children = &published["components"][0]["root"]["children"];
    let marker = &children[0]["marker"]["content"]["image"];
    assert_eq!(marker["intrinsicWidth"], 20.0, "{marker}");
    assert_eq!(marker["intrinsicHeight"], 10.0, "{marker}");
    let reference = &marker["paint"]["reference"];
    assert_eq!(reference["kind"], "asset", "{reference}");
    let asset = reference["asset"].as_str().expect("asset name");
    assert!(dir.path().join(asset).is_file());
    let props = &children[1]["generatedBoxes"]["before"]["children"][0]["props"];
    assert_eq!(props["assetSrc"]["value"], asset, "{props}");
    assert_eq!(props["intrinsicWidth"]["value"], 20, "{props}");
    // The published model is still a valid model.
    serde_json::from_value::<SourceModel>(published).expect("valid published model");
}

#[test]
fn materializes_a_contained_png_and_links_content_addressed_bytes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("images")).expect("project");
    fs::write(project.join("images/a.png"), png(17, 11)).expect("png");
    fs::write(
        dir.path().join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let model_path = dir.path().join("source-model.json");
    let out = dir.path().join("expanded.json");
    let mut value = model("./images/a.png");
    let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
    assert_eq!(outcome.linked, 1);
    let props = &value["components"][0]["root"]["props"];
    let asset = props["assetSrc"]["value"].as_str().expect("asset");
    assert!(asset.starts_with("asset-"), "{asset}");
    assert!(dir.path().join(asset).is_file());
    assert_eq!(props["intrinsicWidth"]["value"], 17);
    assert_eq!(props["intrinsicHeight"]["value"], 11);
}

#[test]
fn list_marker_images_gain_intrinsic_evidence_without_copying_bytes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("images")).expect("project");
    fs::write(project.join("images/dot.png"), png(6, 6)).expect("png");
    fs::write(
        project.join("images/icon.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="8"></svg>"#,
    )
    .expect("svg");
    fs::write(
        dir.path().join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let model_path = dir.path().join("source-model.json");
    let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
    let image_style = |path: &str| {
        json!({
            "property":"listStyleImage",
            "value":{"kind":"image","paint":{"kind":"image","reference":{"kind":"project","path":path}}},
            "from":{"syntax":"stylesheet","text":format!("list-style-image: url({path})"),"location":location}
        })
    };
    let wire = json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"},
        "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
        "edges":[], "diagnostics":[], "mockValues":[],
        "components":[{"id":"x","name":"X","location":location,
            "root":{"kind":"fragment","id":"root","location":location,"children":[
                {"kind":"element","id":"png-item","tag":"li","location":location,
                    "style":[image_style("images/dot.png")]},
                {"kind":"element","id":"svg-item","tag":"li","location":location,
                    "style":[image_style("images/icon.svg")]},
                {"kind":"element","id":"missing-item","tag":"li","location":location,
                    "style":[image_style("images/missing.png")]}
            ]}}]
    });
    let mut typed: SourceModel = serde_json::from_value(wire).expect("typed model");
    annotate_intrinsic_dimensions(&mut typed, &model_path);
    assert_eq!(
        fs::read_dir(dir.path())
            .expect("archive")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("asset-"))
            .count(),
        0,
        "feedback must not copy asset bytes"
    );
    let measured = serde_json::to_value(&typed).expect("feedback");
    let children = &measured["components"][0]["root"]["children"];
    let png_value = &children[0]["style"][0]["value"];
    assert_eq!(png_value["intrinsicWidth"], 6.0, "{png_value}");
    assert_eq!(png_value["intrinsicHeight"], 6.0, "{png_value}");
    assert_eq!(png_value["intrinsicRatio"], 1.0, "{png_value}");
    let svg_value = &children[1]["style"][0]["value"];
    assert_eq!(svg_value["intrinsicWidth"], 4.0, "{svg_value}");
    assert_eq!(svg_value["intrinsicHeight"], 8.0, "{svg_value}");
    let missing_value = &children[2]["style"][0]["value"];
    assert!(
        missing_value.get("intrinsicWidth").is_none(),
        "missing bytes are not negative evidence: {missing_value}"
    );
}

#[test]
fn marker_images_and_generated_content_images_gain_intrinsic_evidence() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("images")).expect("project");
    fs::write(project.join("images/dot.png"), png(20, 10)).expect("png");
    fs::write(
        dir.path().join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let model_path = dir.path().join("source-model.json");
    let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
    let image = json!({"kind":"image","paint":{"kind":"image","reference":{"kind":"project","path":"images/dot.png"}}});
    let wire = json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"},
        "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
        "edges":[], "diagnostics":[], "mockValues":[],
        "components":[{"id":"x","name":"X","location":location,
            "root":{"kind":"element","id":"item","tag":"li","location":location,
                "marker":{"position":{"kind":"outside"},
                    "content":{"kind":"image","image":image},
                    "font":{"kind":"unresolved","reason":"test"},
                    "location":location},
                "generatedBoxes":{"before":{"kind":"element","id":"item::before",
                    "tag":"dui:before","location":location,"children":[
                        {"kind":"element","id":"item::before/image-0","tag":"img",
                            "location":location,
                            "props":{"src":{"kind":"literal","value":"images/dot.png"}}}
                    ]}}
            }}]
    });
    let mut typed: SourceModel = serde_json::from_value(wire).expect("typed model");
    annotate_intrinsic_dimensions(&mut typed, &model_path);
    let measured = serde_json::to_value(&typed).expect("feedback");
    let root = &measured["components"][0]["root"];
    let marker = &root["marker"]["content"]["image"];
    assert_eq!(marker["intrinsicWidth"], 20.0, "{marker}");
    assert_eq!(marker["intrinsicHeight"], 10.0, "{marker}");
    let props = &root["generatedBoxes"]["before"]["children"][0]["props"];
    assert_eq!(props["intrinsicWidth"]["value"], 20, "{props}");
    assert_eq!(props["intrinsicHeight"]["value"], 10, "{props}");
}

#[test]
fn execution_materialization_writes_only_the_caller_owned_cache() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    let archive = dir.path().join("archive");
    let cache = dir.path().join("execution-cache");
    fs::create_dir_all(&project).expect("project");
    fs::create_dir_all(&archive).expect("archive");
    fs::create_dir_all(&cache).expect("cache");
    fs::write(project.join("pixel.png"), png(13, 7)).expect("png");
    fs::write(
        archive.join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let model_path = archive.join("source-model.json");
    let mut value = model("pixel.png");
    let outcome = materialize_expanded_model_into(&mut value, &model_path, &cache);
    assert_eq!(outcome.linked, 1);
    let props = &value["components"][0]["root"]["props"];
    let asset = props["assetSrc"]["value"].as_str().expect("asset");
    assert!(cache.join(asset).is_file());
    assert!(!archive.join(asset).exists());
    assert_eq!(props["intrinsicWidth"]["value"], 13);
    assert_eq!(props["intrinsicHeight"]["value"], 7);
}

#[test]
fn refuses_traversal_remote_and_wrong_magic_sources() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(&project).expect("project");
    fs::write(project.join("fake.png"), b"not an image").expect("fake");
    fs::write(
        dir.path().join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let model_path = dir.path().join("source-model.json");
    for src in [
        "../outside.png",
        "https://example.invalid/a.png",
        "fake.png",
    ] {
        let mut value = model(src);
        let outcome = materialize_expanded_model(&mut value, &model_path, None);
        assert_eq!(outcome.linked, 0, "{src}");
        assert!(
            value["components"][0]["root"]["props"]
                .get("assetSrc")
                .is_none()
        );
    }
}
#[test]
fn accepts_the_individual_byte_bound_and_rejects_one_byte_beyond_it() {
    for (byte_len, expected) in [
        (MAX_IMAGE_BYTES as usize, 1),
        (MAX_IMAGE_BYTES as usize + 1, 0),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(&project).expect("project");
        let mut bytes = png(31, 29);
        bytes.resize(byte_len, 0);
        fs::write(project.join("bounded.png"), bytes).expect("png");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        let mut value = model("bounded.png");
        let outcome = materialize_expanded_model(&mut value, &model_path, None);
        assert_eq!(outcome.linked, expected, "{byte_len}");
        assert_eq!(
            value["components"][0]["root"]["props"]
                .get("assetSrc")
                .is_some(),
            expected == 1,
            "{byte_len}"
        );
    }
}

#[test]
fn enforces_the_total_unique_image_byte_bound() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(&project).expect("project");
    let image_len = 7 * 1024 * 1024;
    let mut srcs = Vec::new();
    for index in 0..5u32 {
        let name = format!("image-{index}.png");
        let mut bytes = png(40 + index, 41 + index);
        bytes.resize(image_len, index as u8);
        fs::write(project.join(&name), bytes).expect("png");
        srcs.push(name);
    }
    fs::write(
        dir.path().join("snapshot.json"),
        json!({"projectRoot":project}).to_string(),
    )
    .expect("snapshot");
    let model_path = dir.path().join("source-model.json");
    let children = srcs
        .iter()
        .map(|src| {
            json!({"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":src}},"children":[]})
        })
        .collect::<Vec<_>>();
    let mut value = json!({"components":[{"root":{"kind":"element","tag":"div","props":{},"children":children}}]});
    let outcome = materialize_expanded_model(&mut value, &model_path, None);
    assert_eq!(outcome.linked, 4);
    assert_eq!(outcome.bytes, 4 * image_len as u64);
    assert!(outcome.bytes <= MAX_TOTAL_BYTES);
    let children = value["components"][0]["root"]["children"]
        .as_array()
        .expect("children");
    for child in &children[..4] {
        assert!(child["props"].get("assetSrc").is_some(), "{child}");
    }
    assert!(
        children[4]["props"].get("assetSrc").is_none(),
        "the image that crosses the 32 MiB total bound must stay unmaterialized"
    );
}

#[test]
fn rejects_an_archived_asset_beyond_the_individual_byte_bound() {
    let dir = tempfile::tempdir().expect("tempdir");
    let archive = dir.path().join("archive");
    let output = dir.path().join("out");
    fs::create_dir_all(&archive).expect("archive");
    fs::create_dir_all(&output).expect("output");
    let mut bytes = png(23, 19);
    bytes.resize(MAX_IMAGE_BYTES as usize + 1, 0);
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let asset = format!("asset-{digest}.png");
    fs::write(archive.join(&asset), &bytes).expect("archive asset");
    let model_path = archive.join("source-model.json");
    let out = output.join("expanded.json");
    let mut value = json!({"components":[{"root":{"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":asset}},"children":[]}}]});
    let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
    assert_eq!(outcome.linked, 0);
    assert_eq!(outcome.copied, 0);
    assert!(!output.join(&asset).exists());
    assert!(
        value["components"][0]["root"]["props"]
            .get("assetSrc")
            .is_none()
    );
}

#[test]
fn copies_a_valid_archived_asset_beside_the_expanded_model() {
    let dir = tempfile::tempdir().expect("tempdir");
    let archive = dir.path().join("archive");
    let output = dir.path().join("out");
    fs::create_dir_all(&archive).expect("archive");
    fs::create_dir_all(&output).expect("output");
    let bytes = png(23, 19);
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let asset = format!("asset-{digest}.png");
    fs::write(archive.join(&asset), &bytes).expect("archive asset");
    let model_path = archive.join("source-model.json");
    let out = output.join("expanded.json");
    let mut value = json!({"components":[{"root":{"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":asset}},"children":[]}}]});
    let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
    assert_eq!(outcome.linked, 1);
    assert_eq!(outcome.copied, 1);
    assert_eq!(fs::read(output.join(&asset)).expect("copied asset"), bytes);
    let props = &value["components"][0]["root"]["props"];
    assert_eq!(props["assetSrc"]["value"], asset);
    assert_eq!(props["intrinsicWidth"]["value"], 23);
    assert_eq!(props["intrinsicHeight"]["value"], 19);
}

#[test]
fn drops_an_archived_asset_whose_bytes_do_not_match_the_content_digest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let archive = dir.path().join("archive");
    let output = dir.path().join("out");
    fs::create_dir_all(&archive).expect("archive");
    fs::create_dir_all(&output).expect("output");
    let asset = format!("asset-{}.png", "0".repeat(64));
    fs::write(archive.join(&asset), png(23, 19)).expect("archive asset");
    let model_path = archive.join("source-model.json");
    let out = output.join("expanded.json");
    let mut value = json!({"components":[{"root":{"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":asset}},"children":[]}}]});
    let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
    assert_eq!(outcome.linked, 0);
    assert_eq!(outcome.copied, 0);
    assert!(!output.join(&asset).exists());
    assert!(
        value["components"][0]["root"]["props"]
            .get("assetSrc")
            .is_none()
    );
}
