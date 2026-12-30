//! The images of one executed output, shared by its states.

use super::paths::{parent_directory, served_image_path, served_root_path};
use super::remote::RemoteImages;
use super::style_images::materialize_css_images;
use super::{FilesRead, MaterializeOutcome, Materializer, read_image};
use dui_core::source_model as sm;
use dui_core::source_model::{Node, SourceModel};
use dui_lang_html::shown_image_type;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Share one bounded image budget across the executed screens in a viewport.
/// The combined document cannot retain any one screen's served directory.
pub(crate) struct ExecutedImages(Materializer);

impl ExecutedImages {
    pub(crate) fn new(output: &Path) -> Self {
        let destination = parent_directory(output).unwrap_or_default();
        Self(Materializer {
            project: None,
            served_root: None,
            page: None,
            archive: destination.clone(),
            project_destinations: vec![destination],
            archive_destinations: Vec::new(),
            by_digest: BTreeSet::new(),
            validated_archive_assets: BTreeMap::new(),
            total: 0,
            written: BTreeSet::new(),
            written_names: BTreeSet::new(),
            svg_bytes: BTreeMap::new(),
            remote: RemoteImages::default(),
            files: FilesRead::default(),
        })
    }

    pub(crate) fn attach(
        &mut self,
        model: &mut SourceModel,
        dependencies: &BTreeMap<String, String>,
    ) {
        // The pages of a running server have no folder.
        let root = (model.executed_document.as_ref())
            .and_then(|document| served_root_path(&document.served_root));
        self.0.remote = RemoteImages::of(model.executed_document.as_ref());
        self.0.page = (model.executed_document.as_ref())
            .and_then(|document| url::Url::parse(&document.url).ok());
        for component in &mut model.components {
            self.visit(&mut component.root, root.as_deref(), dependencies);
            if let Some(root) = &root {
                self.css_images(&mut component.root, root);
            }
        }
    }

    /// See [`materialize_css_images`]. A tree that does not read back keeps its images.
    pub(super) fn css_images(&mut self, node: &mut Node, served_root: &Path) {
        let Ok(mut value) = serde_json::to_value(&*node) else {
            return;
        };
        self.0.served_root = Some(served_root.to_path_buf());
        materialize_css_images(&mut value, &mut self.0, &mut MaterializeOutcome::default());
        self.0.served_root = None;
        if let Ok(updated) = serde_json::from_value(value) {
            *node = updated;
        }
    }

    fn visit(
        &mut self,
        node: &mut Node,
        root: Option<&Path>,
        dependencies: &BTreeMap<String, String>,
    ) {
        if let Node::Element(element) = node
            && element.tag == "img"
        {
            let prop = |key: &str| match element.props.get(key) {
                Some(sm::Expr::Literal { value }) => value.as_str(),
                _ => None,
            };
            let served = prop(crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP);
            let remote = prop(crate::browserless_expand::EXECUTED_IMAGE_URL_PROP);
            let kept = prop(crate::browserless_expand::EXECUTED_IMAGE_DIGEST_PROP);
            let loaded = prop("data-dui-image-status") == Some("loaded");
            let asset = if loaded {
                kept.and_then(|digest| Some(self.0.materialize_kept(digest)?.0))
                    .or_else(|| self.copy_loaded(root?, served?, dependencies))
                    .or_else(|| Some(self.0.materialize_remote(remote?)?.0))
            } else {
                None
            };
            if let Some(asset) = asset {
                element.props.insert(
                    "assetSrc".into(),
                    sm::Expr::Literal {
                        value: Value::String(asset),
                    },
                );
            }
        }
        if !matches!(node, Node::Branch(_)) {
            for child in node.children_mut() {
                self.visit(child, root, dependencies)
            }
        }
    }

    pub(super) fn copy_loaded(
        &mut self,
        root: &Path,
        url: &str,
        dependencies: &BTreeMap<String, String>,
    ) -> Option<String> {
        if url.starts_with("//") || url.contains('\\') {
            return None;
        }
        let (path, extension) = served_image_path(root, url)?;
        let digest = dependencies.get(path.to_str()?)?;
        let bytes = read_image(&path)?;
        if format!("{:x}", Sha256::digest(&bytes)) != *digest {
            return None;
        }
        let extension = shown_image_type(extension, &bytes)?;
        self.0.validate_image(digest, extension, &bytes)?;
        let asset = format!("asset-{digest}.{extension}");
        self.0
            .write_asset(&self.0.project_destinations.clone(), &asset, &bytes)?;
        Some(asset)
    }
}
