use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn selected(name: &str) -> bool {
    name.ends_with(".json")
        && !name.ends_with(".assert.json")
        && !matches!(
            name,
            "manifest.json"
                | "package.json"
                | "package-lock.json"
                | "picture-verdicts.json"
                | "platform-verdicts.json"
        )
}

fn metadata(relative: &Path) -> bool {
    relative == Path::new("workspace/dui.json")
        || (relative.starts_with("showcase")
            && matches!(
                relative.file_name().and_then(|name| name.to_str()),
                Some(
                    "projects.json"
                        | "runs.json"
                        | "graph.json"
                        | "overview.json"
                        | "comments.json"
                        | "diff.json"
                        | "source-inputs.json"
                )
            ))
}

fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = fs::read_dir(directory)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), files)?;
        } else if selected(&entry.file_name().to_string_lossy()) {
            files.push(entry.path());
        }
    }
    Ok(())
}

pub(super) fn validate(fixtures: &Path, validator: &Path) -> Result<usize, String> {
    let mut files = Vec::new();
    collect(fixtures, &mut files).map_err(|error| format!("{}: {error}", fixtures.display()))?;
    let mut failures = Vec::new();
    for file in &files {
        let relative = file
            .strip_prefix(fixtures)
            .map_err(|error| error.to_string())?;
        let mut command = Command::new(validator);
        if metadata(relative) {
            command.arg("--viewer-metadata");
        }
        match command.arg(file).output() {
            Ok(output) if output.status.success() => {}
            Ok(output) => failures.push(format!(
                "{} ({}):\n{}\n{}",
                relative.display(),
                output.status,
                String::from_utf8_lossy(&output.stdout).trim_end(),
                String::from_utf8_lossy(&output.stderr).trim_end()
            )),
            Err(error) => failures.push(format!(
                "{}: could not run {}: {error}",
                relative.display(),
                validator.display()
            )),
        }
    }
    if failures.is_empty() {
        Ok(files.len())
    } else {
        Err(failures.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_is_scoped_to_archive_paths() {
        assert!(metadata(Path::new("workspace/dui.json")));
        for name in [
            "projects",
            "runs",
            "graph",
            "overview",
            "comments",
            "diff",
            "source-inputs",
        ] {
            assert!(metadata(
                &Path::new("showcase/a/b").join(format!("{name}.json"))
            ));
        }
        for path in [
            "workspace/a/dui.json",
            "showcase/dui.json",
            "showcase-old/projects.json",
            "other/showcase/runs.json",
            "graph.json",
        ] {
            assert!(!metadata(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn selects_nested_fixtures_in_directory_order() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let nested = root.join("showcase/run");
        fs::create_dir_all(&nested)?;
        for name in [
            "model.json",
            "manifest.json",
            "model.assert.json",
            "package.json",
            "package-lock.json",
            "picture-verdicts.json",
            "platform-verdicts.json",
            "preview.png",
            "graph.json",
        ] {
            fs::write(nested.join(name), [])?;
        }
        fs::write(root.join("z.json"), [])?;
        let mut files = Vec::new();
        collect(root, &mut files)?;
        assert_eq!(
            files,
            [
                nested.join("graph.json"),
                nested.join("model.json"),
                root.join("z.json"),
            ]
        );
        Ok(())
    }
}
