//! Fonts of a built sheet and the source they come from.

use super::{extract_fixture, write};
use dui_core::source_model as m;

#[test]
fn exact_concatenation_links_constituent_font_evidence_to_the_loaded_artifact() {
    let dir = tempfile::tempdir().expect("temp");
    let font_face =
        "@font-face{font-family:Contained Proof;src:url(font.woff2) format(\"woff2\")}\n";
    let plain = ".card{color:#0000ff}\n";
    write(dir.path(), "dist/assets/part-one.css", font_face);
    write(dir.path(), "dist/assets/part-two.css", plain);
    write(
        dir.path(),
        "dist/assets/bundle.css",
        &format!("{font_face}{plain}"),
    );
    write(dir.path(), "dist/assets/font.woff2", "wOF2fixture");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/bundle.css"></head><body></body></html>"#,
    );

    let model = extract_fixture(dir.path());
    let document = model.document_style.as_ref().expect("document style");
    assert_eq!(document.stylesheet_containers.len(), 2);
    let proof = document
        .stylesheet_containers
        .iter()
        .find(|proof| proof.stylesheet == "dist/assets/part-one.css")
        .expect("part-one containment proof");
    assert_eq!(proof.artifact, "dist/assets/bundle.css");
    assert_eq!(proof.artifact_sha256.len(), 64);
    assert_eq!(proof.stylesheet_sha256.len(), 64);
    assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
    let face = &document.font_faces[0];
    assert_eq!(face.stylesheet.as_deref(), Some("dist/assets/part-one.css"));
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&m::FontFaceScreenApplicability::Applies),
        "the linked combined artifact represents its proven constituent"
    );
    assert!(
        document
            .font_faces
            .iter()
            .all(|face| face.stylesheet.as_deref() != Some("dist/assets/bundle.css")),
        "the redundant combined artifact must not duplicate constituent font faces"
    );
}

#[test]
fn exact_font_rule_and_asset_inclusion_links_compiler_transformed_output() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/assets/part.css",
        "@font-face {\n  font-family: Transform Proof;\n  font-style: normal;\n  font-weight: 400;\n  font-display: swap;\n  unicode-range: U+00-FF, U+100-1FF;\n  src: url(\"font.woff2\") format(\"woff2\");\n}\n.original-class { color: red; }\n",
    );
    write(
        dir.path(),
        "dist/assets/bundle.css",
        "@font-face{font-family:Transform Proof;font-style:normal;font-weight:400;font-display:swap;unicode-range:U+00-FF,U+100-1FF;src:url(font.woff2) format(\"woff2\")}.compiled_class{color:red}",
    );
    write(dir.path(), "dist/assets/font.woff2", "wOF2fixture");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/bundle.css"></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    let face = model
        .document_style
        .as_ref()
        .and_then(|document| document.font_faces.first())
        .expect("font face");
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&m::FontFaceScreenApplicability::Applies),
        "the linked artifact reproduces the face rule and identical asset bytes"
    );
}

#[test]
fn generated_nested_html_uses_the_mounted_font_output_once() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        ".next/dev/static/chunks/part.css",
        "@font-face {\n  font-family: Nested Proof;\n  font-style: normal;\n  font-weight: 400;\n  font-display: swap;\n  unicode-range: U+00-FF, U+100-1FF;\n  src: url(\"../media/font.woff2\") format(\"woff2\");\n}\n",
    );
    write(
        dir.path(),
        ".next/static/chunks/bundle.css",
        "@font-face{font-family:Nested Proof;font-style:normal;font-weight:400;font-display:swap;unicode-range:U+00-FF,U+100-1FF;src:url(../media/font.woff2) format(\"woff2\")}",
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/plain.css",
        ".plain{color:#000000}\n",
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/root-of-the-server.css",
        "@font-face {\n  font-family: Nested Proof;\n  font-style: normal;\n  font-weight: 400;\n  font-display: swap;\n  unicode-range: U+00-FF, U+100-1FF;\n  src: url(\"../media/font.woff2\") format(\"woff2\");\n}\n.plain{color:#000000}\n",
    );
    write(
        dir.path(),
        ".next/dev/static/media/font.woff2",
        "wOF2fixture",
    );
    write(dir.path(), ".next/static/media/font.woff2", "wOF2fixture");
    write(
        dir.path(),
        ".next/server/app/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/_next/static/chunks/bundle.css"></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    let document = model.document_style.as_ref().expect("document style");
    let face = document
        .font_faces
        .iter()
        .find(|face| face.stylesheet.as_deref() == Some(".next/static/chunks/bundle.css"))
        .expect("the linked artifact owns the face");
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&m::FontFaceScreenApplicability::Applies),
        "the generated document's mounted artifact reproduces the face and asset: {face:#?}"
    );
    assert_eq!(
        document.font_faces.len(),
        1,
        "the unlinked copy must not duplicate the linked font face"
    );
    assert!(
        document.style_evidence.is_empty(),
        "unrepresented compiler output must not become static cascade evidence"
    );
}

#[test]
fn generated_html_and_its_independent_link_are_both_retained() {
    let dir = tempfile::tempdir().expect("temp");
    let first = ".a{color:#ff0000}\n";
    let second = ".b{color:#0000ff}\n";
    write(
        dir.path(),
        ".next/dev/static/chunks/first.single.css",
        &format!("{first}/*# sourceMappingURL=first.single.css.map*/"),
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/second.single.css",
        &format!("{second}/*# sourceMappingURL=second.single.css.map*/"),
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/root-of-the-server.css",
        &format!("{first}{second}/*# sourceMappingURL=root-of-the-server.css.map*/"),
    );
    write(
        dir.path(),
        ".next/static/chunks/linked.css",
        ".linked{color:#00ff00}\n",
    );
    write(
        dir.path(),
        ".next/server/app/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/_next/static/chunks/linked.css"></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    let cascade = model.built_css_cascade.as_ref().expect("linked cascade");
    assert_eq!(cascade.rules.len(), 1);
    assert_eq!(
        cascade.rules[0].declarations[0].from.location.file,
        ".next/static/chunks/linked.css"
    );
    m::validate(&model).expect("valid provenance");
    assert!(
        model
            .files
            .iter()
            .any(|file| file.path == ".next/server/app/index.html"),
        "the generated document is owner evidence: {:?}",
        model
            .files
            .iter()
            .map(|file| &file.path)
            .collect::<Vec<_>>()
    );
}
