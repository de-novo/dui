use super::{
    fixture::{self, LICENSE},
    refused, with,
};
use crate::{
    VIEWPORTS,
    catalog::{self, Project},
    files, pack, pixels, repository,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PHONE: [u32; 2] = VIEWPORTS[0];

fn spec() -> Project {
    Project {
        route: "/demo".into(),
        ..fixture::spec()
    }
}

/// The two sides of one captured screen.
fn sides(spec: &Project) -> [Value; 2] {
    let common = json!({
        "key": spec.key,
        "commit": spec.commit,
        "route": spec.route,
        "width": 390,
        "height": 844,
        "locale": "en-US",
        "colorScheme": "light",
        "reducedMotion": true,
        "buildSha256": files::hex("build"),
        "initialHtmlSha256": files::hex("document"),
    });
    [
        with(
            &common,
            &json!({"status": "captured", "nodes": 24, "visible": 18}),
        ),
        with(
            &common,
            &json!({"status": "rendered", "source": "project-map", "mode": "execute", "visible": 9}),
        ),
    ]
}

#[test]
fn both_sides_must_identify_the_same_route_screen_document_and_build() {
    let spec = spec();
    let [a, b] = sides(&spec);
    pack::matches(&spec, PHONE, &a, &b).expect("pair");
    for change in [
        json!({"key": "other"}),
        json!({"commit": "b".repeat(40)}),
        json!({"route": "/"}),
        json!({"width": 391}),
        json!({"height": 843}),
        json!({"locale": "ko-KR"}),
        json!({"colorScheme": "dark"}),
        json!({"reducedMotion": false}),
        json!({"buildSha256": files::hex("other")}),
        json!({"initialHtmlSha256": files::hex("other")}),
    ] {
        assert!(
            pack::matches(&spec, PHONE, &with(&a, &change), &b).is_err(),
            "{change}"
        );
        assert!(
            pack::matches(&spec, PHONE, &a, &with(&b, &change)).is_err(),
            "{change}"
        );
    }
    for field in ["buildSha256", "initialHtmlSha256"] {
        for value in [Value::Null, "bad".into()] {
            let change = json!({field: value});
            refused(
                pack::matches(&spec, PHONE, &with(&a, &change), &with(&b, &change)),
                "SHA-256",
            );
        }
    }
}

#[test]
fn charts_reject_unavailable_and_static_reconstructions() {
    let charts = Project {
        chart_count: Some(1),
        ..spec()
    };
    let [a, b] = sides(&charts);
    pack::matches(&charts, PHONE, &a, &b).expect("chart");
    for change in [
        json!({"mode": "static"}),
        json!({"status": "unrenderable", "reason": "empty-reconstruction"}),
    ] {
        refused(
            pack::matches(&charts, PHONE, &a, &with(&b, &change)),
            "Charts require",
        );
    }
}

#[test]
fn a_result_needs_provenance_or_an_explanation() {
    let spec = spec();
    let [a, b] = sides(&spec);
    for change in [
        json!({"source": "served-document", "mode": "static"}),
        json!({"status": "unrenderable", "reason": "unmapped-route", "mode": null}),
    ] {
        pack::matches(&spec, PHONE, &a, &with(&b, &change)).expect("explained");
    }
    for change in [
        json!({"status": "unavailable"}),
        json!({"nodes": 9}),
        json!({"visible": 2}),
        json!({"nodes": -1}),
        json!({"nodes": 10.5}),
    ] {
        assert!(
            pack::matches(&spec, PHONE, &with(&a, &change), &b).is_err(),
            "{change}"
        );
    }
    for change in [
        json!({"source": null}),
        json!({"source": "browser"}),
        json!({"mode": "capture"}),
        json!({"visible": 1}),
        json!({"status": "unknown"}),
        json!({"status": "unrenderable", "reason": ""}),
    ] {
        assert!(
            pack::matches(&spec, PHONE, &a, &with(&b, &change)).is_err(),
            "{change}"
        );
    }
}

/// A half-white screen, so size and digest checks need no browser.
fn screen([width, height]: [u32; 2], shade: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    let row: Vec<_> = (0..width)
        .map(|x| if x < width / 2 { 255 } else { shade })
        .collect();
    writer
        .write_image_data(&row.repeat(height as usize))
        .expect("pixels");
    writer.finish().expect("image");
    bytes
}

struct Pack {
    dir: PathBuf,
    data: Value,
}

impl Pack {
    fn new(root: &Path, spec: &Project) -> Self {
        let dir = root.join(&spec.key);
        fs::create_dir_all(&dir).expect("directory");
        fs::write(dir.join("LICENSE"), LICENSE).expect("license");
        let frames: Vec<_> = VIEWPORTS
            .into_iter()
            .map(|size| {
                let [width, height] = size;
                let original = format!("original-{width}.png");
                let image = format!("dui-{width}.png");
                let (reference, result) = (screen(size, 0), screen(size, 80));
                fs::write(dir.join(&original), &reference).expect("original");
                fs::write(dir.join(&image), &result).expect("result");
                json!({
                    "width": width,
                    "height": height,
                    "original": original,
                    "originalSha256": files::hex(&reference),
                    "nodes": 24,
                    "visible": 18,
                    "buildSha256": files::hex("build"),
                    "initialHtmlSha256": files::hex("document"),
                    "reconstruction": {
                        "source": "project-map",
                        "image": image,
                        "imageSha256": files::hex(&result),
                        "modelSha256": files::hex("model"),
                        "rendererSha256": files::hex("renderer"),
                        "duiVersion": "0.2.0",
                        "mode": "execute",
                        "changedPixels": width * height / 2,
                        "unknownLayoutReads": 0,
                        "unresolved": 0,
                        "placeholders": 0,
                        "sourceComponents": 1,
                        "sourceScreens": 1,
                        "sourceSlots": 1,
                    },
                })
            })
            .collect();
        let pack = Self {
            dir,
            data: json!({
                "name": spec.name,
                "project": spec.project,
                "stack": spec.stack,
                "route": spec.route,
                "commit": spec.commit,
                "locale": "en-US",
                "colorScheme": "light",
                "reducedMotion": true,
                "trackedChanges": 0,
                "trackedDiffSha256": null,
                "frames": frames,
            }),
        };
        pack.save(&pack.data);
        pack
    }

    fn save(&self, data: &Value) {
        fs::write(self.dir.join("comparison.json"), data.to_string()).expect("comparison");
    }

    fn check(&self, spec: &Project) -> crate::Result<Value> {
        Ok(serde_json::to_value(pack::check(spec, &self.dir)?)?)
    }
}

#[test]
fn stale_metadata_invalid_counts_and_private_fields_are_refused() {
    let root = tempfile::tempdir().expect("directory");
    let spec = spec();
    let pack = Pack::new(root.path(), &spec);
    assert_eq!(pack.check(&spec).expect("pack"), pack.data);
    // A matching digest outside the pack cannot authorize a noncanonical path.
    for name in ["original-1440.png", "dui-390.png"] {
        fs::copy(pack.dir.join(name), root.path().join(name)).expect("copy");
    }
    let rejects = |place: &str, change: Value| {
        let mut copy = pack.data.clone();
        let target = copy.pointer_mut(place).expect("place");
        *target = with(target, &change);
        pack.save(&copy);
        assert!(pack.check(&spec).is_err(), "{place} {change}");
    };
    for change in [
        json!({"route": "/"}),
        json!({"locale": "ko-KR"}),
        json!({"trackedChanges": 1}),
        json!({"trackedDiffSha256": files::hex("diff")}),
        json!({"rawHtml": "private"}),
    ] {
        rejects("", change);
    }
    let frames = pack.data["frames"].as_array().expect("frames");
    for frames in [
        vec![frames[1].clone(), frames[0].clone()],
        vec![frames[0].clone()],
        vec![],
    ] {
        rejects("", json!({"frames": frames}));
    }
    for change in [
        json!({"buildSha256": files::hex("different")}),
        json!({"initialHtmlSha256": "bad"}),
        json!({"visible": 25}),
        json!({"original": "../original-1440.png"}),
        json!({"reconstruction": null}),
        json!({"reconstruction": null, "reason": "Not a code"}),
        json!({"rawHtml": "private"}),
    ] {
        rejects("/frames/1", change);
    }
    for change in [
        json!({"source": "capture"}),
        json!({"image": "../dui-390.png"}),
        json!({"modelSha256": "bad"}),
        json!({"mode": "capture"}),
        json!({"duiVersion": "1 0"}),
        json!({"changedPixels": 390 * 844 + 1}),
        json!({"unknownLayoutReads": -1}),
        json!({"sourceScreens": 0.5}),
        json!({"rawModel": "private"}),
    ] {
        rejects("/frames/0/reconstruction", change);
    }
    for (place, field) in [("", "trackedDiffSha256"), ("/frames/0", "reconstruction")] {
        let mut copy = pack.data.clone();
        copy.pointer_mut(place)
            .and_then(Value::as_object_mut)
            .expect("place")
            .remove(field);
        pack.save(&copy);
        refused(pack.check(&spec), field);
    }
}

#[test]
fn tampered_swapped_or_resized_files_fail_verification() {
    let root = tempfile::tempdir().expect("directory");
    let spec = spec();
    let mut pack = Pack::new(root.path(), &spec);
    for name in ["LICENSE", "original-390.png", "dui-1440.png"] {
        let file = pack.dir.join(name);
        let contents = fs::read(&file).expect("file");
        fs::remove_file(&file).expect("file");
        assert!(pack.check(&spec).is_err(), "missing {name}");
        fs::write(&file, [&contents[..], b"changed"].concat()).expect("file");
        assert!(pack.check(&spec).is_err(), "changed {name}");
        fs::write(&file, contents).expect("file");
    }
    pack.check(&spec).expect("restored pack");
    let original = pack.dir.join("original-390.png");
    fs::copy(pack.dir.join("dui-390.png"), &original).expect("swap");
    refused(pack.check(&spec), "differs from its digest");
    let wrong = screen([392, 844], 0);
    fs::write(&original, &wrong).expect("resize");
    pack.data["frames"][0]["originalSha256"] = files::hex(&wrong).into();
    pack.save(&pack.data);
    refused(pack.check(&spec), "is not a 390×844 PNG");
}

#[test]
fn installation_keeps_maps_and_publishes_only_listed_files() {
    let root = tempfile::tempdir().expect("directory");
    let archive = root.path().join("archive");
    let spec = spec();
    let mapped = Project {
        key: "mapped".into(),
        name: "Mapped".into(),
        archive: serde_json::from_value(json!({"kind": "static-build", "maxRoutes": 2})).ok(),
        ..spec.clone()
    };
    let existing = Pack::new(root.path(), &mapped);
    let mut extra = Pack::new(root.path(), &spec);
    extra.data["frames"][1]["reconstruction"] = Value::Null;
    extra.data["frames"][1]["reason"] = "unmapped-route".into();
    extra.save(&extra.data);
    fs::write(extra.dir.join("initial.html"), "private").expect("private file");
    let graph = archive.join("mapped/graph.json");
    fs::create_dir_all(graph.parent().expect("parent")).expect("directory");
    fs::write(&graph, "original map").expect("graph");
    let run = json!({
        "key": "mapped",
        "liveAvailable": true,
        "projectId": "original",
        "diffWith": ["baseline"],
    });
    let compared = with(&run, &json!({"comparison": existing.data}));
    let mut runs = vec![run];
    let catalog = [mapped, spec];
    let install = |runs: &mut Vec<Value>, specs| pack::install(&archive, runs, root.path(), specs);
    install(&mut runs, &catalog[..1]).expect("filtered install");
    assert_eq!(runs, [compared.clone()]);
    assert!(!archive.join("sample").exists());
    for _ in 0..2 {
        install(&mut runs, &catalog).expect("install");
    }
    assert_eq!(runs.len(), 2);
    assert_eq!(fs::read_to_string(&graph).expect("graph"), "original map");
    assert_eq!(runs[0], compared);
    assert_eq!(
        runs[1],
        json!({
            "key": "sample",
            "projectId": "oss-sample",
            "project": "Sample",
            "branch": "Test",
            "version": "aaaaaaaa",
            "diffWith": [],
            "liveAvailable": false,
            "comparisonOnly": true,
            "comparison": extra.data,
        })
    );
    let mut names: Vec<_> = fs::read_dir(archive.join("sample"))
        .expect("pack")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "LICENSE",
            "comparison.json",
            "dui-390.png",
            "original-1440.png",
            "original-390.png"
        ]
    );
    refused(
        install(&mut Vec::new(), &catalog),
        "Missing multi-route archive",
    );
}

/// The recorded counts came from Chrome's decoder. The native one must agree on every pair.
#[test]
fn recorded_pixel_counts_match_the_native_decoder() {
    let mut compared = 0;
    for spec in catalog::comparisons().expect("catalog") {
        let dir = repository().join("fixtures/showcase").join(&spec.key);
        let pack = serde_json::to_value(pack::check(&spec, &dir).expect("pack")).expect("json");
        let text = fs::read_to_string(dir.join("comparison.json")).expect("comparison");
        let typed = pack::check(&spec, &dir).expect("pack");
        assert_eq!(
            files::pretty(&typed).expect("json"),
            text,
            "{} changes when saved again",
            spec.key
        );
        for frame in pack["frames"].as_array().expect("frames") {
            let read = |name: &Value| fs::read(dir.join(name.as_str().expect("name")));
            let original = read(&frame["original"]).expect("original");
            let reconstruction = &frame["reconstruction"];
            let result = reconstruction
                .is_object()
                .then(|| read(&reconstruction["image"]).expect("result"));
            assert_eq!(
                pixels::measure(&original, result.as_deref()).expect("pixels"),
                reconstruction["changedPixels"].as_u64().unwrap_or(0),
                "{} {}",
                spec.key,
                frame["width"]
            );
            compared += 1;
        }
    }
    assert!(compared >= 20, "{compared}");
}

#[test]
fn blank_transparent_and_differently_sized_screens_are_refused() {
    let size = [100, 100];
    let page = screen(size, 0);
    assert_eq!(pixels::measure(&page, None).expect("screen"), 0);
    assert_eq!(
        pixels::measure(&page, Some(&screen(size, 12))).expect("tolerance"),
        0
    );
    assert_eq!(
        pixels::measure(&page, Some(&screen(size, 13))).expect("difference"),
        5000
    );
    refused(pixels::measure(&screen(size, 250), None), "Empty viewport");
    refused(
        pixels::measure(&page, Some(&screen([50, 200], 0))),
        "Different viewport sizes",
    );
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&[0, 0, 0, 255, 255, 255, 255, 254]))
        .expect("image");
    refused(pixels::measure(&bytes, None), "Expected opaque viewport");
}

#[test]
fn an_invalid_run_entry_is_refused_before_an_archive_changes() {
    let archive = tempfile::tempdir().expect("archive");
    let root = repository().join("fixtures/showcase");
    let catalog = catalog::comparisons().expect("catalog");
    for entry in [Value::Null, json!([]), "run".into()] {
        refused(
            pack::install(archive.path(), &mut vec![entry], &root, &catalog),
            "invalid entry",
        );
        assert_eq!(archive.path().read_dir().expect("archive").count(), 0);
    }
}
