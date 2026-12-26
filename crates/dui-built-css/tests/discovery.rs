use dui_built_css::{cascade_model, discover};
use std::{fs, path::Path};

fn write(root: &Path, file: &str, content: &str) {
    let path = root.join("dist").join(file);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write");
}

fn bundle(root: &Path) {
    let a = ".card{color:red}";
    let b = ".card{color:blue}";
    write(root, "other/z.css", a);
    write(root, "other/y.css", b);
    write(root, "other/combined.css", &format!("{a}{b}"));
    write(root, "live/c.css", ".card{color:green}");
    write(root, "extra.css", "#card{color:black!important}");
}

fn origins(root: &Path) -> Vec<String> {
    cascade_model(root)
        .expect("parse")
        .expect("built css")
        .cascade
        .rules
        .into_iter()
        .filter_map(|rule| {
            rule.declarations
                .first()
                .map(|decl| decl.from.location.file.clone())
        })
        .collect()
}

#[test]
fn redundant_data_markers_preserve_the_linked_subset() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    write(
        root,
        "index.html",
        r#"<!doctype html><link rel="stylesheet" href="/live/c.css"><main data-x data-x></main>"#,
    );
    assert_eq!(origins(root), ["dist/live/c.css"]);
}

#[test]
fn linked_bundle_and_independent_sheet_follow_document_order() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    write(
        root,
        "index.html",
        r#"<!doctype html><link rel="stylesheet" href="/other/combined.css"><link rel="stylesheet" href="/live/c.css">"#,
    );
    assert_eq!(
        origins(root),
        ["dist/other/z.css", "dist/other/y.css", "dist/live/c.css"]
    );
    let input = discover(root).expect("input");
    assert_eq!(input.stylesheet_containers.len(), 2);
    assert!(input.files.iter().all(|file| !file.order_tied));
}

#[test]
fn mounted_document_does_not_use_another_outputs_bundle() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    write(root, "live/a.css", ".card{color:gold}");
    write(
        root,
        "pages/page.html",
        r#"<!doctype html><link rel="stylesheet" href="/mount/live/c.css"><link rel="stylesheet" href="/mount/live/a.css">"#,
    );
    assert_eq!(origins(root), ["dist/live/c.css", "dist/live/a.css"]);
}

#[test]
fn conflicting_orders_tie_instead_of_using_document_names() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    let combined = r#"<link rel="stylesheet" href="/other/combined.css">"#;
    let independent = r#"<link rel="stylesheet" href="/live/c.css">"#;
    write(
        root,
        "one.html",
        &format!("<!doctype html>{combined}{independent}"),
    );
    write(
        root,
        "two.html",
        &format!("<!doctype html>{independent}{combined}"),
    );
    let first = cascade_model(root).expect("read").expect("cascade");
    let second = cascade_model(root).expect("read").expect("cascade");
    assert_eq!(first.cascade, second.cascade);
    assert_eq!(first.diagnostics, second.diagnostics);
    assert_eq!(first.cascade.rules.len(), 3);
    assert!(
        first
            .cascade
            .rules
            .windows(2)
            .all(|pair| pair[0].source_order == pair[1].source_order)
    );
    assert!(
        first
            .diagnostics
            .iter()
            .any(|d| d.code == "unproven-built-css-order")
    );
}

#[test]
fn ambiguous_or_conditional_links_do_not_promote_an_unrelated_bundle() {
    for link in [
        r#"href="/mount/live/c.css""#,
        r#"href="/live/c.css" media="(min-width: 60em)""#,
        r#"href="/absent.css""#,
    ] {
        let dir = tempfile::tempdir().expect("temp");
        let root = dir.path();
        bundle(root);
        write(root, "mount/live/c.css", "#card{color:pink}");
        write(
            root,
            "index.html",
            &format!(r#"<!doctype html><link rel="stylesheet" {link}>"#),
        );
        let model = cascade_model(root).expect("read").expect("cascade");
        assert!(model.cascade.rules.is_empty(), "{link}");
        assert_eq!(model.cascade.unknown_sheets.len(), 1);
        assert!(
            model
                .diagnostics
                .iter()
                .any(|d| d.code == "unproven-built-css-applicability")
        );
    }
}

#[test]
fn directly_linked_parts_follow_the_document_without_loading_the_rest() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    write(
        root,
        "index.html",
        r#"<!doctype html><link rel="stylesheet" href="/other/y.css"><link rel="stylesheet" href="/live/c.css">"#,
    );
    assert_eq!(origins(root), ["dist/other/y.css", "dist/live/c.css"]);
    let input = discover(root).expect("input");
    assert_eq!(input.stylesheet_containers.len(), 1);
    assert_eq!(
        input.stylesheet_containers[0].stylesheet,
        Path::new("dist/other/y.css")
    );
}

#[test]
fn nested_bundle_keeps_exact_artifact_hashes_and_dependency_order() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    let first = ".card{color:red}/*# sourceMappingURL=source.map*/";
    let combined =
        ".card{color:red}.card{color:blue}.card{color:green}/*# sourceMappingURL=all.map*/";
    write(root, "other/z.css", first);
    write(root, "all.css", combined);
    write(
        root,
        "index.html",
        r#"<!doctype html><link rel="stylesheet" href="/all.css">"#,
    );
    write(root, "lazy.css", ".card{color:purple}");
    write(
        root,
        ".vite/manifest.json",
        r#"{"chunk":{"css":["lazy.css"]}}"#,
    );
    assert_eq!(
        origins(root),
        [
            "dist/other/z.css",
            "dist/other/y.css",
            "dist/live/c.css",
            "dist/lazy.css"
        ]
    );
    let input = discover(root).expect("discovery");
    let proof = input
        .stylesheet_containers
        .iter()
        .find(|row| {
            row.artifact == Path::new("dist/all.css")
                && row.stylesheet == Path::new("dist/other/z.css")
        })
        .expect("transitive containment");
    assert_eq!(
        proof.artifact_sha256,
        format!("{:x}", Sha256::digest(combined))
    );
    assert_eq!(
        proof.stylesheet_sha256,
        format!("{:x}", Sha256::digest(first))
    );
}

#[test]
fn relinked_constituent_does_not_give_its_sibling_a_false_win() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    bundle(root);
    write(
        root,
        "index.html",
        r#"<!doctype html><link rel="stylesheet" href="/other/combined.css"><link rel="stylesheet" href="/other/z.css"><link rel="stylesheet" href="/live/c.css">"#,
    );
    // The combined artifact expands to Z, Y. Linking Z again puts it on both sides
    // of Y. No single rank per file represents that order, but C is still last.
    let input = discover(root).expect("input");
    assert_eq!(input.files.len(), 3);
    assert!(input.files[..2].iter().all(|file| file.order_tied));
    assert_eq!(input.files[2].path, Path::new("dist/live/c.css"));
    assert!(!input.files[2].order_tied);
    assert!(input.files[2].order_group > input.files[1].order_group);
}

#[test]
fn linked_compiled_sheet_yields_typed_lengths_and_keeps_the_emitted_origin() {
    use dui_core::source_model::{LengthUnit, StyleSyntax, StyleValue};
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    fs::create_dir(root.join("src")).expect("source folder");
    fs::write(root.join("src/styles.css"), ".panel{width:9in!important}").expect("source CSS");
    write(
        root,
        "index.html",
        r#"<link rel="stylesheet" href="/assets/site.css">"#,
    );
    write(
        root,
        "assets/site.css",
        ".panel{width:.5IN;padding:.25in .635cm 6.35mm 25.4Q;gap:1pc 2pc}",
    );
    let evidence = cascade_model(root).expect("parse").expect("compiled sheet");
    let [rule] = evidence.cascade.rules.as_slice() else {
        panic!("only the linked rule")
    };
    let declarations = &rule.declarations;
    let mut actual = std::collections::BTreeMap::new();
    for declaration in declarations {
        assert_eq!(declaration.from.location.file, "dist/assets/site.css");
        assert_eq!(declaration.from.syntax, StyleSyntax::Stylesheet);
        for longhand in &declaration.longhands {
            let StyleValue::Length {
                unit: LengthUnit::Px,
                value,
            } = longhand.value
            else {
                panic!("missing absolute length {longhand:?}");
            };
            assert!(
                actual
                    .insert(longhand.css_property.as_str(), value)
                    .is_none()
            );
        }
    }
    assert_eq!(
        actual,
        std::collections::BTreeMap::from([
            ("width", 48.),
            ("padding-top", 24.),
            ("padding-right", 24.),
            ("padding-bottom", 24.),
            ("padding-left", 24.),
            ("row-gap", 16.),
            ("column-gap", 32.),
        ])
    );
}
