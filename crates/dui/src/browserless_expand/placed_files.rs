//! The files of the project in which an execution places its elements. Reading the source names
//! only what it follows; a page is also made of components that it reaches in other ways.

use dui_core::source_model::{Language, SourceFile};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Component, Path},
};

pub(super) struct PlacedFiles<'a> {
    project: Option<&'a Path>,
    model: &'a [SourceFile],
    /// The other files that were asked for; none for what is no source of the project.
    others: BTreeMap<String, Option<SourceFile>>,
}

impl<'a> PlacedFiles<'a> {
    pub(super) fn new(project: Option<&'a Path>, model: &'a [SourceFile]) -> Self {
        Self {
            project,
            model,
            others: BTreeMap::new(),
        }
    }

    pub(super) fn project(&self) -> Option<&'a Path> {
        self.project
    }

    /// Whether the model can place something in the file `path`, relative to the project.
    pub(super) fn holds(&mut self, path: &str) -> bool {
        if self.model.iter().any(|file| file.path == path) {
            return true;
        }
        if !self.others.contains_key(path) {
            let file = self.project.and_then(|project| source(project, path));
            self.others.insert(path.to_owned(), file);
        }
        self.others.get(path).is_some_and(Option::is_some)
    }

    /// Those that the model does not name yet, by path.
    pub(super) fn added(self) -> impl Iterator<Item = SourceFile> {
        self.others.into_values().flatten()
    }
}

/// The source file `path` of `project` itself: not of a package it uses, and nothing outside.
fn source(project: &Path, path: &str) -> Option<SourceFile> {
    let relative = Path::new(path);
    let is_own = relative
        .components()
        .all(|part| matches!(part, Component::Normal(name) if name != "node_modules"));
    let language = language(relative)?;
    let project = project.canonicalize().ok()?;
    let file = project.join(relative).canonicalize().ok()?;
    if !is_own || !file.starts_with(&project) {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    Some(SourceFile {
        path: path.to_owned(),
        language,
        sha256: format!("{:x}", Sha256::digest(bytes)),
        imports: Vec::new(),
    })
}

fn language(path: &Path) -> Option<Language> {
    match path.extension()?.to_str()? {
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Language::Typescript),
        "vue" => Some(Language::Vue),
        "svelte" => Some(Language::Svelte),
        "html" => Some(Language::Html),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_place_is_in_a_source_of_the_project_and_nowhere_else() {
        let root = tempfile::tempdir().expect("directory");
        let project = root.path().join("app");
        fs::create_dir_all(project.join("src")).expect("sources");
        fs::create_dir_all(project.join("node_modules/ui")).expect("packages");
        for file in [
            "src/App.tsx",
            "src/Card.vue",
            "src/a.css",
            "node_modules/ui/index.js",
        ] {
            fs::write(project.join(file), "x").expect("file");
        }
        fs::write(root.path().join("other.ts"), "x").expect("file");
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.path().join("other.ts"), project.join("src/out.ts"))
            .expect("link");
        let known = [SourceFile {
            path: "src/gone.tsx".into(),
            language: Language::Typescript,
            sha256: "0".repeat(64),
            imports: Vec::new(),
        }];
        let mut files = PlacedFiles::new(Some(&project), &known);
        for own in ["src/gone.tsx", "src/App.tsx", "src/Card.vue"] {
            assert!(files.holds(own), "{own}");
        }
        let outside = root.path().join("other.ts");
        for other in [
            "src/a.css",
            "src/none.ts",
            "src/out.ts",
            "node_modules/ui/index.js",
            "../other.ts",
            outside.to_str().expect("path"),
        ] {
            assert!(!files.holds(other), "{other}");
        }
        let added: Vec<_> = files.added().collect();
        let paths: Vec<_> = added.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["src/App.tsx", "src/Card.vue"]);
        assert_eq!(added[0].sha256, format!("{:x}", Sha256::digest("x")));
    }

    #[test]
    fn without_the_project_only_the_files_of_the_model_are_known() {
        let mut files = PlacedFiles::new(None, &[]);
        assert!(!files.holds("src/App.tsx"));
        assert_eq!(files.added().count(), 0);
    }
}
