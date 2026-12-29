//! The document around a screen: its ancestry, its resources and how it was executed.

use super::super::*;
use super::{Mutation, reference, rust_errors};
use serde_json::{Value, json};

fn document_ancestry_model() -> Value {
    let zero = "0".repeat(64);
    let location = || json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1});
    let element = |id: &str, tag: &str, module: Option<&str>, children: Vec<Value>| {
        let mut node = json!({
            "kind":"element","id":id,"tag":tag,"props":{},"style":[],
            "children":children,"location":location(),
        });
        if let Some(module) = module {
            node["module"] = json!(module);
        }
        node
    };
    let main = element(
        "main",
        "main",
        None,
        vec![json!({
            "kind":"text","id":"text","parts":[{"kind":"literal","value":"Details"}],
            "location":location(),
        })],
    );
    let div = element("div", "div", None, vec![main]);
    let gamma = element("gamma", "Gamma", Some("boundary-package"), vec![div]);
    let beta = element("beta", "Beta", Some("boundary-package"), vec![gamma]);
    let alpha = element("alpha", "Alpha", Some("boundary-package"), vec![beta]);
    let body = element("body", "body", None, vec![alpha]);
    let html = element("html", "html", None, vec![body]);
    json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":zero}],
        "screens":[{
            "id":"route:/","name":"root","route":"/","component":"root",
            "origin":"syntax","location":location(),
        }],
        "components":[{
            "id":"root","name":"root","location":location(),"root":html,
        }],
        "documentAncestry":[{
            "identity":"build-element-mapping",
            "app":".",
            "route":"/",
            "initialState":"default",
            "output":"dist/index.html",
            "documentSha256":zero,
            "build":{
                "idSha256":zero,
                "mappingSha256":zero,
                "inputs":[{"path":"src/test.tsx","sha256":zero}],
            },
            "parent":{"element":"body","document":"/html[1]/body[1]"},
            "child":{"element":"div","document":"/html[1]/body[1]/div[1]"},
            "sourceInstancePath":["html","body","alpha","beta","gamma","div"],
            "documentPath":["/html[1]/body[1]","/html[1]/body[1]/div[1]"],
        }],
    })
}

#[test]
fn document_ancestry_requires_exact_static_path_inert_boundaries_and_reader_support() {
    let document = document_ancestry_model();
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("document ancestry evidence validates");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::DocumentAncestry)
    );
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("base reader must reject document ancestry evidence");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("DocumentAncestry"))
    );

    for (name, mutate) in [
        (
            "wrong static path",
            Box::new(|document: &mut Value| {
                document["documentAncestry"][0]["sourceInstancePath"] =
                    json!(["html", "body", "beta", "gamma", "div"]);
            }) as Mutation,
        ),
        (
            "external endpoint",
            Box::new(|document: &mut Value| {
                document["components"][0]["root"]["children"][0]["module"] =
                    json!("boundary-package");
            }) as Mutation,
        ),
        (
            "effectful intermediate",
            Box::new(|document: &mut Value| {
                document["components"][0]["root"]["children"][0]["children"][0]["props"]["data-effect"] =
                    json!({"kind":"literal","value":"effect"});
            }) as Mutation,
        ),
        (
            "indirect document edge",
            Box::new(|document: &mut Value| {
                document["documentAncestry"][0]["child"]["document"] =
                    json!("/html[1]/body[1]/aside[1]/div[1]");
                document["documentAncestry"][0]["documentPath"][1] =
                    json!("/html[1]/body[1]/aside[1]/div[1]");
            }) as Mutation,
        ),
        (
            "template route scope",
            Box::new(|document: &mut Value| {
                document["documentAncestry"][0]["route"] = json!("/posts/:id");
            }) as Mutation,
        ),
    ] {
        let mut invalid = document.clone();
        mutate(&mut invalid);
        let errors = rust_errors(&invalid);
        assert!(
            !errors.is_empty(),
            "{name} must reject document ancestry evidence"
        );
    }
}

#[test]
fn remote_resource_request_origin_must_be_an_http_origin() {
    let entry = |origin: Option<&str>| {
        let zero = "0".repeat(64);
        let mut resource = json!({
            "url": "https://cdn.example.test/face.ttf",
            "finalUrl": "https://cdn.example.test/face.ttf",
            "kind": "font",
            "sha256": zero,
            "bytes": 10,
            "fetchedAt": "2026-12-19T00:00:00Z",
            "asset": format!("remote-{zero}"),
        });
        if let Some(origin) = origin {
            resource["requestOrigin"] = json!(origin);
        }
        resource
    };
    let with_entry = |origin: Option<&str>| {
        let mut document = reference();
        document["executedDocument"] = json!({
            "url": "https://app.example.test/",
            "servedRoot": ".",
            "remoteResources": [entry(origin)],
        });
        document
    };
    for origin in [
        None,
        Some("https://dui.local"),
        Some("https://dui.local:8443"),
        Some("http://dui.local"),
        Some("https://[::1]:443"),
    ] {
        assert!(
            rust_errors(&with_entry(origin)).is_empty(),
            "{origin:?} must validate"
        );
    }
    for origin in [
        Some(""),
        Some("https://"),
        Some("ftp://dui.local"),
        Some("https://dui.local/"),
        Some("https://dui.local/path"),
        Some("https://dui.local?x=1"),
        Some("https://dui.local#x"),
        Some("https://user@dui.local"),
        Some("https://dui.local:abc"),
        Some("https://:443"),
    ] {
        let errors = rust_errors(&with_entry(origin));
        assert!(
            errors.iter().any(|error| error.contains("requestOrigin")),
            "{origin:?} must fail at requestOrigin: {errors:?}"
        );
    }
}

#[test]
fn font_size_evidence_and_expansion_environment_validate_and_negotiate() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .push(json!({
            "property":"fontSize",
            "value":{"kind":"length","value":0.25,"unit":"em"},
            "fontSizeEvidence":{"specifiedPx":4.0,"computedPx":6.0,"absolutelySized":false},
            "from":{"syntax":"stylesheet","text":"font-size:.25em","location":location}
        }));
    document["environment"] = json!({
        "language":"en-US",
        "languageSource":"cli",
        "fontMinimums":{"hardPx":0,"logicalPx":6},
        "scrollbar":{"type":"classic","autoThickness":15.0,"thinThickness":11.0}
    });
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("font evidence model is valid");
    let required = model.required_features();
    assert!(required.contains(&ReaderFeature::FontSizeEvidence));
    assert!(required.contains(&ReaderFeature::ExpansionEnvironment));
    assert!(
        SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base()).is_err(),
        "base readers must reject the additive evidence and environment"
    );
    let roundtrip =
        SourceModel::from_json(&model.to_json().expect("serialize")).expect("roundtrip");
    assert_eq!(roundtrip, model);

    let mut wrong_property = document.clone();
    wrong_property["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .last_mut()
        .expect("font declaration")["property"] = json!("lineHeight");
    assert!(
        rust_errors(&wrong_property)
            .iter()
            .any(|error| error.contains("only valid on a fontSize declaration")),
        "wrong-property evidence must be rejected"
    );

    for thickness in [0.0, -1.0] {
        let mut invalid = document.clone();
        invalid["environment"]["scrollbar"]["autoThickness"] = json!(thickness);
        assert!(
            rust_errors(&invalid)
                .iter()
                .any(|error| error.contains("autoThickness")),
            "non-positive thickness must be rejected"
        );
    }

    for evidence in [
        json!({"specifiedPx":0.0,"computedPx":6.0,"absolutelySized":false}),
        json!({"specifiedPx":7.0,"computedPx":6.0,"absolutelySized":false}),
    ] {
        let mut invalid = document.clone();
        invalid["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style")
            .last_mut()
            .expect("font declaration")["fontSizeEvidence"] = evidence;
        assert!(
            !rust_errors(&invalid).is_empty(),
            "inconsistent evidence must be rejected"
        );
    }
}

#[test]
fn executed_document_determinism_validates_and_rejects_malformed_inputs() {
    let mut valid = reference();
    valid["executedDocument"] = json!({
        "url": "https://app.example.test/",
        "servedRoot": "file:///app/",
        "determinism": {
            "schemaVersion": 1,
            "fixedNow": 1735689600000_i64,
            "seed": 7743330_u32,
            "locale": "en-US",
            "timezone": "UTC",
            "clockReads": 2,
            "randomReads": 4,
            "unseeded": ["RSA-PSS generateKey"]
        }
    });
    assert!(
        rust_errors(&valid).is_empty(),
        "valid executedDocument.determinism must pass: {:?}",
        rust_errors(&valid)
    );

    for (label, bad_det) in [
        (
            "zero schemaVersion",
            json!({"schemaVersion": 0, "fixedNow": 0, "seed": 1, "locale": "en-US", "timezone": "UTC"}),
        ),
        (
            "empty locale",
            json!({"schemaVersion": 1, "fixedNow": 0, "seed": 1, "locale": "", "timezone": "UTC"}),
        ),
        (
            "unnamed operation",
            json!({"schemaVersion": 1, "fixedNow": 0, "seed": 1, "locale": "en-US", "timezone": "UTC", "unseeded": [""]}),
        ),
        (
            "empty timezone",
            json!({"schemaVersion": 1, "fixedNow": 0, "seed": 1, "locale": "en-US", "timezone": ""}),
        ),
    ] {
        let mut invalid = reference();
        invalid["executedDocument"] = json!({
            "url": "https://app.example.test/",
            "servedRoot": "file:///app/",
            "determinism": bad_det
        });
        assert!(
            !rust_errors(&invalid).is_empty(),
            "invalid executedDocument.determinism ({label}) must fail validation"
        );
    }
}

#[test]
fn a_font_file_the_archive_does_not_ship_keeps_its_path() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    let face = |source: Value| {
        json!({"fontFaces": [{
            "id": "font:a", "family": "Inter", "sources": [source],
            "origin": "syntax", "location": location,
        }]})
    };
    document["documentStyle"] =
        face(json!({"kind": "unavailable", "path": "fonts/inter.woff2", "format": "woff2"}));
    let model = SourceModel::from_json(&document.to_string()).expect("a withheld font is valid");
    let again = SourceModel::from_json(&model.to_json().expect("serialize")).expect("roundtrip");
    assert_eq!(again, model);
    for (source, wanted) in [
        (
            json!({"kind": "unavailable", "path": "../inter.woff2"}),
            "must be a project-relative path",
        ),
        (
            json!({"kind": "external", "url": "fonts/inter.woff2"}),
            "must be an external HTTP URL",
        ),
    ] {
        document["documentStyle"] = face(source);
        let errors = rust_errors(&document);
        assert!(
            errors.iter().any(|error| error.contains(wanted)),
            "{errors:#?}"
        );
    }
}

#[test]
fn executed_action_evidence_uses_only_references_and_verified_outcomes() {
    let mut model = reference();
    model["executedDocument"] = json!({
        "url":"https://app.example.test/",
        "servedRoot":"file:///app/",
        "replay":{"id":"orders","initialState":"guest","steps":[
            {"kind":"click","targetId":"more","outcome":"unchanged","effects":{"markup":false,"focus":false,"control":false,"requests":false}},
            {"kind":"focus","targetId":"query","outcome":"missing"},
            {"kind":"input","targetId":"query","sampleId":"fruit","outcome":"unvisited"}
        ]}
    });
    assert!(rust_errors(&model).is_empty(), "{:?}", rust_errors(&model));
    let typed: SourceModel = serde_json::from_value(model.clone()).expect("model");
    let copy = serde_json::to_value(typed).expect("model JSON");
    assert_eq!(
        model["executedDocument"]["replay"],
        copy["executedDocument"]["replay"]
    );
    let mut forged = model.clone();
    forged["executedDocument"]["replay"]["steps"][0]["effects"]["focus"] = json!(true);
    assert!(!rust_errors(&forged).is_empty());
    model["executedDocument"]["replay"]["steps"][2]["value"] = json!("private");
    assert!(serde_json::from_value::<SourceModel>(model).is_err());
}
