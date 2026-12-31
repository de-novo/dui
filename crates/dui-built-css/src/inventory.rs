//! The stylesheets a build output contains, and how the build's addresses name them.

use super::{
    build_files::css_files,
    concatenation::{concatenation_proof, expand_artifact, without_source_map_comment},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// Hidden framework build directories are output locations only.
const BUILD_DIRECTORIES: [&str; 3] = ["dist", "build", ".next"];

/// Every stylesheet of the first build directory that has any. Stylesheets are named by their
/// index in `paths`.
pub(crate) struct Inventory<'a> {
    pub(crate) project: &'a Path,
    pub(crate) build_root: PathBuf,
    /// Project-relative paths.
    pub(crate) paths: Vec<PathBuf>,
    /// Digests of the exact bytes on disk; `None` for a file that cannot be read.
    pub(crate) digests: Vec<Option<String>>,
    /// The parts of each combined stylesheet, in order.
    pub(crate) parts: BTreeMap<usize, Vec<usize>>,
    by_path: BTreeMap<PathBuf, usize>,
    /// `None` when several stylesheets have the digest.
    by_digest: BTreeMap<String, Option<usize>>,
}

/// The stylesheets in the build directories that have exactly the bytes of one of `digests`, by
/// digest. The files of an earlier build stay beside the ones in use; the content tells them apart.
pub fn stylesheets_with_digests(
    project: &Path,
    digests: &BTreeSet<String>,
) -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    let roots = BUILD_DIRECTORIES.iter().map(|name| project.join(name));
    for file in roots.flat_map(|root| css_files(&root)) {
        if found.len() == digests.len() {
            break;
        }
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if digests.contains(&digest)
            && let Ok(path) = file.strip_prefix(project)
        {
            found.entry(digest).or_insert_with(|| path.to_path_buf());
        }
    }
    found
}

impl<'a> Inventory<'a> {
    pub(crate) fn read(project: &'a Path) -> Option<Self> {
        let (build_root, files) = BUILD_DIRECTORIES.iter().find_map(|name| {
            let root = project.join(name);
            if !root.is_dir() {
                return None;
            }
            let files = css_files(&root);
            (!files.is_empty()).then_some((root, files))
        })?;
        let paths: Vec<_> = files
            .iter()
            .map(|path| path.strip_prefix(project).map(Path::to_path_buf))
            .collect::<Result<_, _>>()
            .ok()?;
        let mut inventory = Self {
            project,
            build_root,
            digests: vec![None; paths.len()],
            by_path: paths.iter().cloned().zip(0..).collect(),
            paths,
            parts: BTreeMap::new(),
            by_digest: BTreeMap::new(),
        };
        if files.len() > 1 {
            inventory.compare_contents(&files);
        }
        Some(inventory)
    }

    fn compare_contents(&mut self, files: &[PathBuf]) {
        // Hash the original bytes, including source-map comments. Normalize only for tiling.
        let (contents, digests): (Vec<_>, Vec<_>) = files
            .iter()
            .map(|path| {
                let Ok(mut bytes) = fs::read(path) else {
                    return (Vec::new(), None);
                };
                let digest = format!("{:x}", Sha256::digest(&bytes));
                bytes.truncate(without_source_map_comment(&bytes).len());
                (bytes, Some(digest))
            })
            .unzip();
        self.parts = concatenation_proof(&contents);
        for (index, digest) in digests.iter().enumerate() {
            if let Some(digest) = digest {
                self.by_digest
                    .entry(digest.clone())
                    .and_modify(|candidate| *candidate = None)
                    .or_insert(Some(index));
            }
        }
        self.digests = digests;
    }

    pub(crate) fn has_combined(&self) -> bool {
        !self.parts.is_empty()
    }

    /// The stylesheet at a project-relative path, or the only one with the same bytes.
    pub(crate) fn find(&self, path: &Path) -> Option<usize> {
        if let Some(index) = self.by_path.get(path) {
            return Some(*index);
        }
        let bytes = fs::read(self.project.join(path)).ok()?;
        self.by_digest
            .get(format!("{:x}", Sha256::digest(&bytes)).as_str())
            .copied()
            .flatten()
    }

    /// Adds a stylesheet, or the parts of a combined one at the position where it was named.
    pub(crate) fn add_parts(&self, index: usize, out: &mut Vec<usize>) {
        expand_artifact(index, &self.parts, out);
    }
}
