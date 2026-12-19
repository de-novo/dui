//! Extract a static HTML entry into a browserless-execution input archive:
//! the schema-v1 source model, its media and font assets, a snapshot pointer
//! and empty default inputs in one output directory. The archive is the input
//! of `dui expand MODEL --execute` for static documents, including the
//! chrome-facts fixtures under crates/dui/tests/fixtures/chrome-facts/.
//!
//! Usage: html-archive PROJECT ENTRY OUT_DIR

use dui_core::source_model::FontSource;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

fn copy_asset(project: &Path, out: &Path, path: &str, asset: &str, sha256: &str, bytes: u64) {
    let data = fs::read(project.join(path)).expect("read asset");
    assert_eq!(data.len() as u64, bytes, "asset byte count changed: {path}");
    assert_eq!(
        format!("{:x}", Sha256::digest(&data)),
        sha256,
        "asset digest changed: {path}"
    );
    fs::write(out.join(asset), &data).expect("write asset");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let project = args.next().expect("project directory");
    let entry = args.next().expect("project-relative HTML entry");
    let out = args.next().expect("output directory");
    assert!(
        args.next().is_none(),
        "usage: html-archive PROJECT ENTRY OUT_DIR"
    );
    let project = fs::canonicalize(project).expect("canonical project");
    let out = Path::new(&out).to_path_buf();
    fs::create_dir_all(&out).expect("output directory");

    let extraction = dui_lang_html::extract_with_assets(&project, Path::new(&entry))
        .expect("static HTML extraction");
    let model = extraction.model;
    for asset in &extraction.assets {
        copy_asset(
            &project,
            &out,
            &asset.path,
            &asset.asset,
            &asset.sha256,
            asset.bytes,
        );
    }
    let mut fonts = std::collections::BTreeSet::new();
    for face in model
        .document_style
        .as_ref()
        .into_iter()
        .flat_map(|document| {
            document.font_faces.iter().chain(
                document
                    .page_styles
                    .iter()
                    .flat_map(|pages| &pages.groups)
                    .flat_map(|group| &group.font_faces),
            )
        })
    {
        for source in &face.sources {
            if let FontSource::Asset {
                path,
                asset,
                sha256,
                bytes,
                ..
            } = source
                && fonts.insert(asset.clone())
            {
                copy_asset(&project, &out, path, asset, sha256, *bytes);
            }
        }
    }
    fs::write(
        out.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("write source model");
    fs::write(
        out.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({ "projectRoot": project })).expect("snapshot json"),
    )
    .expect("write snapshot");
    fs::write(
        out.join("inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": { "default": { "expressions": {}, "slots": {} } }
        }))
        .expect("inputs json"),
    )
    .expect("write inputs");
}
