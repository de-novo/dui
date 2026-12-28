//! Bind all paths to the same archive and the union of files consumed by workers.
//! Even an asset first needed by a later action must predate this search.
use crate::browserless_expand::build_evidence::{self, Hashes};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::NamedTempFile;

const STALE: &str = "exploration-stale: the model, build or inputs changed during replay";

pub(super) struct Revision {
    started: SystemTime,
    snapshot: PathBuf,
    project: PathBuf,
    files: Hashes,
}

impl Revision {
    pub(super) fn new(model: &Path, sha: &str) -> Result<Self, &'static str> {
        let started = SystemTime::now();
        let snapshot = model
            .with_file_name("snapshot.json")
            .canonicalize()
            .map_err(|_| STALE)?;
        let bytes = fs::read(&snapshot).map_err(|_| STALE)?;
        let info: Value = serde_json::from_slice(&bytes).map_err(|_| STALE)?;
        let project = PathBuf::from(info["projectRoot"].as_str().ok_or(STALE)?);
        let model = model.canonicalize().map_err(|_| STALE)?;
        let files = Hashes::from([
            (model.to_str().ok_or(STALE)?.into(), sha.to_owned()),
            (
                snapshot.to_str().ok_or(STALE)?.into(),
                format!("{:x}", Sha256::digest(bytes)),
            ),
        ]);
        let revision = Self {
            started,
            snapshot,
            project,
            files,
        };
        revision.verify()?;
        Ok(revision)
    }

    /// Do not let a concurrent search replace the selected graph while restoring it.
    pub(super) fn pin_graph(&mut self, path: &Path, bytes: &[u8]) -> Result<(), &'static str> {
        let name = path.to_str().ok_or(STALE)?;
        if self.files.contains_key(name) {
            return Err("the graph must be separate from the archive inputs");
        }
        self.files
            .insert(name.into(), format!("{:x}", Sha256::digest(bytes)));
        Ok(())
    }

    pub(super) fn include(&mut self, deps: Hashes) -> Result<String, &'static str> {
        let consumed = self.digest(&deps);
        for (name, digest) in deps {
            if let Some(previous) = self.files.get(&name) {
                if *previous != digest {
                    return Err(STALE);
                }
                continue;
            }
            let modified = fs::metadata(&name)
                .and_then(|m| m.modified())
                .map_err(|_| STALE)?;
            if modified > self.started {
                return Err(STALE);
            }
            self.files.insert(name, digest);
        }
        Ok(consumed)
    }

    pub(super) fn verify(&self) -> Result<(), &'static str> {
        if !build_evidence::current(&self.files) {
            return Err(STALE);
        }
        Ok(())
    }

    /// Archive creation times and absolute working directories are not build inputs.
    pub(super) fn id(&self) -> String {
        self.digest(&self.files)
    }

    fn digest(&self, files: &Hashes) -> String {
        let mut members = Vec::new();
        for (file, digest) in files {
            let path = Path::new(file);
            if path == self.snapshot {
                continue;
            }
            let name = path
                .strip_prefix(&self.project)
                .unwrap_or_else(|_| path.file_name().map(Path::new).unwrap_or(path));
            members.push((name, digest));
        }
        members.sort_unstable();
        let mut hash = Sha256::new();
        for (name, digest) in members {
            hash.update(name.as_os_str().as_encoded_bytes());
            hash.update([0]);
            hash.update(digest.as_bytes());
        }
        format!("{:x}", hash.finalize())
    }

    /// Final identity check after serialization and before the atomic replacement.
    pub(super) fn publish(
        &self,
        output: &Path,
        document: &impl serde::Serialize,
        inputs: &Path,
        check_inputs: impl FnOnce() -> bool,
    ) -> Result<(), &'static str> {
        if let Ok(path) = output.canonicalize()
            && (path.to_str().is_some_and(|p| self.files.contains_key(p))
                || inputs.canonicalize().is_ok_and(|input| input == path))
        {
            return Err("the replay output would overwrite an input");
        }
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let io = "could not write the replay output";
        fs::create_dir_all(parent).map_err(|_| io)?;
        let mut temporary = NamedTempFile::new_in(parent).map_err(|_| io)?;
        {
            use std::io::{BufWriter, Write};
            let mut writer = BufWriter::with_capacity(128 * 1024, temporary.as_file_mut());
            serde_json::to_writer_pretty(&mut writer, document).map_err(|_| io)?;
            writer.flush().map_err(|_| io)?;
        }
        if !check_inputs() {
            return Err(STALE);
        }
        self.verify()?;
        temporary.persist(output).map_err(|_| io)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn save_during_replay_keeps_the_previous_report() {
        let dir = tempfile::tempdir().expect("archive");
        let model = dir.path().join("source-model.json");
        let client = dir.path().join("client.js");
        let output = dir.path().join("report.json");
        fs::write(&model, "{}").expect("model");
        fs::write(&client, "before").expect("build");
        fs::write(&output, "old report").expect("previous");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":dir.path()}).to_string(),
        )
        .expect("snapshot");
        let mut guard =
            Revision::new(&model, &format!("{:x}", Sha256::digest(b"{}"))).expect("revision");
        guard
            .include(Hashes::from([(
                client.to_str().expect("path").into(),
                format!("{:x}", Sha256::digest(b"before")),
            )]))
            .expect("include build");
        assert_eq!(
            guard.publish(&output, &json!({}), &model, || false),
            Err(STALE)
        );
        fs::write(client, "after").expect("save");
        assert_eq!(
            guard.publish(&output, &json!({}), &model, || true),
            Err(STALE)
        );
        assert_eq!(fs::read_to_string(output).expect("read"), "old report");
    }
}
