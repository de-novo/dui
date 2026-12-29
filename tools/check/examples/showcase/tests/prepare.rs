use super::{fixture::Checkout, refused};
use crate::{
    catalog::{Kind, Project},
    files,
    prepare::{build_digest, checkout, prepare, verify},
};
use std::fs;

#[test]
fn a_clean_pin_keeps_its_dependencies_and_resolves_the_app_root() {
    let app = Checkout::new();
    app.put("node_modules/installed/index.js", "module.exports = {}");
    let original = verify(&app.spec, &app.root).expect("build");
    assert_eq!(original.checkout, app.root);
    assert_eq!(original.project_root, app.root.join("apps/main"));
    assert_eq!(original.build_root, app.root.join("apps/main/dist"));
    assert_eq!(original.tracked_changes, 0);
    assert_eq!(original.tracked_diff_sha256, None);
    // The install command fails. Existing packages must skip it.
    let rebuilt = prepare(&app.spec, app.root.parent().expect("cache")).expect("rebuild");
    assert_ne!(rebuilt.digest, original.digest);
    assert_eq!(
        rebuilt.digest,
        verify(&app.spec, &app.root).expect("build").digest
    );
    fs::remove_dir_all(app.root.join("node_modules")).expect("packages");
    refused(
        prepare(&app.spec, app.root.parent().expect("cache")),
        "node failed",
    );
}

/// Hashes recorded in published evidence depend on this exact format.
#[test]
fn the_build_digest_format_is_stable() {
    let app = Checkout::new();
    app.put("apps/main/dist/a/z.txt", "z");
    app.put("apps/main/dist/a.txt", "a");
    let line = |name: &str, text: &str| format!("[\"{name}\",\"{}\"]\n", files::hex(text));
    let expected = [
        line("dist/a/z.txt", "z"),
        line("dist/a.txt", "a"),
        line("dist/index.html", "<!doctype html>"),
    ]
    .concat();
    assert_eq!(
        build_digest(&app.spec, &app.root.join("apps/main")).expect("digest"),
        files::hex(expected)
    );
}

#[test]
fn a_wrong_revision_origin_build_or_license_cannot_verify() {
    let app = Checkout::new();
    let check = || verify(&app.spec, &app.root);
    let other = Project {
        commit: "0".repeat(40),
        ..app.spec.clone()
    };
    refused(verify(&other, &app.root), "pin");
    refused(
        verify(&app.spec, &app.root.join("apps")),
        "Git checkout root",
    );
    let origin = |url: &str| app.git(&["remote", "set-url", "origin", url]);
    origin("https://github.com/another/sample.git");
    refused(check(), "pin");
    origin(&app.spec.repo);
    app.put("apps/main/dist/index.html", "");
    refused(check(), "incomplete");
    app.remove("apps/main/dist/index.html");
    refused(check(), "incomplete");
    app.put("LICENSE", "MIT License\nchanged");
    refused(check(), "license");
    app.remove("LICENSE");
    refused(check(), "license");
}

#[test]
fn a_source_change_is_reported_by_hash_and_blocks_a_build() {
    let app = Checkout::new();
    let cache = app.cache.path();
    app.put("untracked.txt", "uncommitted");
    refused(checkout(&app.spec, cache), "unmodified");
    app.remove("untracked.txt");
    app.put("apps/main/source.txt", "local change");
    let built = verify(&app.spec, &app.root).expect("build");
    assert_eq!(built.tracked_changes, 1);
    assert!(
        built
            .tracked_diff_sha256
            .is_some_and(|digest| files::is_digest(&digest))
    );
    refused(prepare(&app.spec, cache), "unmodified");
    assert_eq!(
        fs::read_to_string(app.root.join("apps/main/dist/index.html")).expect("page"),
        "<!doctype html>"
    );
}

#[test]
fn the_digest_covers_bytes_names_and_public_assets_but_no_server_cache() {
    let app = Checkout::new();
    let next = Project {
        kind: Kind::NextStart,
        static_subdir: ".next".into(),
        ..app.spec.clone()
    };
    app.put("apps/main/.next/static/a.js", "first");
    app.put("apps/main/.next/server/page.js", "page");
    app.put("apps/main/.next/BUILD_ID", "id");
    let root = app.root.join("apps/main");
    let digest = || build_digest(&next, &root).expect("digest");
    let first = verify(&next, &app.root).expect("build").digest;
    app.put("apps/main/.next/server/route-cache/temp", "changed");
    app.put("apps/main/.next/cache/temp", "changed");
    assert_eq!(digest(), first);
    app.put("apps/main/.next/server/cache/temp", "kept");
    let nested = digest();
    assert_ne!(nested, first);
    app.put("apps/main/public/image.png", "one");
    let second = digest();
    assert_ne!(second, nested);
    app.put("apps/main/public/image.png", "two");
    let third = digest();
    assert_ne!(third, second);
    fs::rename(root.join("public/image.png"), root.join("public/other.png")).expect("rename");
    assert_ne!(digest(), third);
}

#[cfg(unix)]
#[test]
fn linked_assets_and_linked_directories_are_refused() {
    use std::os::unix::fs::symlink;
    let app = Checkout::new();
    symlink("../../source.txt", app.root.join("apps/main/dist/asset")).expect("link");
    refused(verify(&app.spec, &app.root), "link");
    symlink("apps", app.root.join("alias")).expect("link");
    let alias = Project {
        subdir: "alias/main".into(),
        ..app.spec.clone()
    };
    refused(verify(&alias, &app.root), "directory");
}
