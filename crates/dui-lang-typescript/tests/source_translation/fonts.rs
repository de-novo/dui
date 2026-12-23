//! Font faces and their files.

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

#[test]
fn bundled_font_faces_are_extracted_with_bounded_local_assets() {
    let dir = tempfile::tempdir().expect("temp project");
    let assets = dir.path().join("dist/assets/fonts");
    fs::create_dir_all(&assets).expect("font dir");
    let font = [b"wOF2".as_slice(), &[7u8; 128]].concat();
    fs::write(assets.join("demo.woff2"), &font).expect("font");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#"@font-face{font-family:'Demo Sans';src:url('./fonts/demo.woff2') format('woff2'),url('https://fonts.example.com/demo.woff2') format('woff2');font-weight:400 900;font-style:normal;font-display:swap}
:root{--demo-font:'Demo Sans',ui-sans-serif,system-ui,sans-serif}
html{font-family:var(--demo-font,'Demo Sans',sans-serif)}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("dist/index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/index.css"></head><body><div id="root"></div></body></html>"#,
    )
    .expect("built html");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let document = model.document_style.expect("document style");
    assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
    let face = &document.font_faces[0];
    assert_eq!(face.family, "Demo Sans");
    assert_eq!(face.weight.as_deref(), Some("400 900"));
    assert_eq!(face.display.as_deref(), Some("swap"));
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| evidence.status),
        Some(m::FontFaceScreenApplicability::Applies),
        "an unconditional entry stylesheet is screen evidence: {face:#?}"
    );
    let root_family = document
        .root
        .as_ref()
        .and_then(|root| {
            root.style
                .iter()
                .find(|declaration| declaration.property == m::StyleProperty::FontFamily)
        })
        .expect("document root font family");
    assert_eq!(
        root_family.value,
        m::StyleValue::Keyword {
            value: "'Demo Sans',ui-sans-serif,system-ui,sans-serif".into(),
        },
        "@font-face descriptors must not obscure the document fallback list"
    );
    assert!(
        document.body.is_none(),
        "@font-face descriptors are not body element declarations: {:#?}",
        document.body
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(main) = &app.root else {
        panic!("App root must remain an element")
    };
    assert!(
        main.style
            .iter()
            .all(|declaration| declaration.property != m::StyleProperty::FontFamily),
        "the document font is inherited context, not a main element declaration: {:#?}",
        main.style
    );
    let mut kinds = face.sources.iter().map(|source| match source {
        m::FontSource::Asset {
            path,
            asset,
            sha256,
            bytes,
            format,
            ..
        } => {
            assert_eq!(path, "dist/assets/fonts/demo.woff2");
            assert_eq!(*bytes, font.len() as u64);
            assert_eq!(sha256.len(), 64);
            assert_eq!(asset, &format!("asset-{sha256}.woff2"));
            assert_eq!(format.as_deref(), Some("woff2"));
            "asset"
        }
        m::FontSource::External { url, format, .. } => {
            assert_eq!(url, "https://fonts.example.com/demo.woff2");
            assert_eq!(format.as_deref(), Some("woff2"));
            "external"
        }
        m::FontSource::Local { .. } => "local",
        m::FontSource::Unavailable { .. } => "unavailable",
    });
    assert_eq!(kinds.next(), Some("asset"));
    assert_eq!(kinds.next(), Some("external"));
    assert_eq!(kinds.next(), None);
}

#[test]
fn cached_public_remote_fonts_are_materialized_without_network() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("font cache");
    // SAFETY: this test process never restores or mutates the variable concurrently; the
    // extraction tests either have no remote font or tolerate a cache miss.
    unsafe { std::env::set_var("DUI_REMOTE_CACHE", cache.path()) };
    let url = "https://fonts.example.test/demo.woff2";
    let font = [b"wOF2".as_slice(), &[9u8; 256]].concat();
    let sha256 = format!("{:x}", Sha256::digest(&font));
    dui_built_css::remote::store(
        cache.path(),
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some("font/woff2".into()),
            access_control_allow_origin: Some("*".into()),
            request_origin: Some(dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: sha256.clone(),
            bytes: font.clone(),
            fetched_at: "2026-12-08T00:00:00Z".into(),
            replayed: false,
        },
    )
    .expect("cache entry");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        format!(r#"@font-face{{font-family:'Remote Demo';src:url('{url}') format('woff2');font-display:swap}}"#),
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let face = &model.document_style.expect("document").font_faces[0];
    let m::FontSource::External {
        asset: Some(asset),
        sha256: Some(model_sha),
        bytes: Some(bytes),
        retrieved_url: Some(retrieved),
        ..
    } = &face.sources[0]
    else {
        panic!(
            "cached remote font must become a complete materialized source: {:#?}",
            face.sources
        )
    };
    assert_eq!(asset, &format!("asset-{sha256}.woff2"));
    assert_eq!(model_sha, &sha256);
    assert_eq!(*bytes, font.len() as u64);
    assert_eq!(retrieved, url);
}

#[test]
fn default_document_font_provider_class_is_source_proven() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#".font-inter{font-family:Inter,"sans-serif"}.font-manrope{font-family:Manrope,"sans-serif"}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("fonts.ts"),
        "export const fonts = ['inter', 'manrope'] as const
",
    )
    .expect("fonts");
    fs::write(
        dir.path().join("font-provider.tsx"),
        r#"import { useEffect, useState } from 'react'
import { fonts } from './fonts'
export function FontProvider() {
  const [font, setFont] = useState(() => fonts[0])
  useEffect(() => {
    const root = document.documentElement
    root.classList.add(`font-${font}`)
  }, [font])
  return null
}
"#,
    )
    .expect("provider");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import './font-provider'
export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = model
        .document_style
        .and_then(|document| document.root)
        .expect("document root");
    let family = root
        .style
        .iter()
        .find(|declaration| declaration.property == m::StyleProperty::FontFamily)
        .expect("font family");
    assert_eq!(
        family.value,
        m::StyleValue::Keyword {
            value: "Inter,\"sans-serif\"".into()
        },
        "{:#?}",
        root.style
    );
}

#[test]
fn invalid_local_fonts_stay_out_of_the_model_and_report_a_diagnostic() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/not-a-font.woff2"),
        b"not a font",
    )
    .expect("font");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#"@font-face{font-family:'Broken';src:url('./not-a-font.woff2') format('woff2')}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .document_style
            .as_ref()
            .is_none_or(|document| document.font_faces.is_empty())
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unsupported-font-resource"),
        "{:#?}",
        model.diagnostics
    );
}
