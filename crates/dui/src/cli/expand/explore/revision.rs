//! Bind all paths to the same archive and the union of files consumed by workers.
//! Disk inputs must predate the search. The local server's answers are
//! checked across workers and requested once more before publication.
mod paths;
pub(super) use paths::{Check, Proof};

use super::PrepareModelRequest;
use crate::{
    browserless_expand::build_evidence::{self, Hashes},
    served_inputs::{ServedInput, ServedInputs, digest},
    served_page::server_at,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::NamedTempFile;
use url::{Position, Url};

const STALE: &str = "exploration-stale: the model, build or inputs changed during replay";

pub(super) struct Revision {
    started: SystemTime,
    snapshot: PathBuf,
    project: PathBuf,
    app: Option<PathBuf>,
    files: Hashes,
    copies: Hashes,
    server: Option<Server>,
    cache_reads: crate::remote_resources::CacheReads,
}

/// The server writes into a new private directory on every invocation. Its
/// identity is the requested document and the bytes at each (URL, destination).
struct Server {
    document: Url,
    directory: PathBuf,
    answers: ServedInputs,
    timeout_ms: Option<u64>,
}

impl Server {
    /// Never take a URL from a saved graph. Only verify resources observed
    /// by this invocation, against the origin the developer selected.
    fn verify(&self) -> Result<(), &'static str> {
        let limits = super::server_limits(self.timeout_ms);
        for (input, expected) in &self.answers {
            if expected.is_none() || *expected != self.hash(input, limits) {
                return Err(STALE);
            }
        }
        Ok(())
    }
}

impl Revision {
    pub(super) fn open(request: &PrepareModelRequest<'_>) -> Result<Self, &'static str> {
        let mut revision = Self::new(request.model_path, request.model_sha256.ok_or(STALE)?)?;
        if request.options.served {
            let options = request.options;
            let document =
                Url::parse(options.base_url.as_deref().ok_or(STALE)?).map_err(|_| STALE)?;
            let directory = options
                .artifact_root
                .as_ref()
                .ok_or(STALE)?
                .canonicalize()
                .map_err(|_| STALE)?;
            let html = fs::read(options.html.as_ref().ok_or(STALE)?).map_err(|_| STALE)?;
            let input = ServedInput {
                url: document.to_string(),
                destination: "document".into(),
            };
            revision.server = Some(Server {
                document,
                directory,
                timeout_ms: options.timeout_ms,
                answers: ServedInputs::from([(input, Some(digest(&html)))]),
            });
        }
        Ok(revision)
    }

    pub(super) fn new(model: &Path, sha: &str) -> Result<Self, &'static str> {
        let started = SystemTime::now();
        let snapshot = model
            .with_file_name("snapshot.json")
            .canonicalize()
            .map_err(|_| STALE)?;
        let bytes = fs::read(&snapshot).map_err(|_| STALE)?;
        let info: Value = serde_json::from_slice(&bytes).map_err(|_| STALE)?;
        let primary = Path::new(info["projectRoot"].as_str().ok_or(STALE)?);
        if !primary.is_absolute() {
            return Err(STALE);
        }
        let project = crate::archive::snapshot_tree(primary, &info)
            .ok_or(STALE)?
            .to_owned();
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
            app: crate::archive::snapshot_app_root(&project, &info),
            project,
            files,
            server: None,
            cache_reads: Default::default(),
            copies: Hashes::new(),
        };
        revision.verify()?;
        Ok(revision)
    }

    /// The source reference travels separately from the verified model.
    /// Only a checked path from this project's versioned file list is pinned.
    pub(super) fn pin_source(&mut self, path: &str, hash: &str) -> Result<(), &'static str> {
        self.pin_hashes(&Hashes::from([(path.into(), hash.into())]))
    }
    pub(super) fn app_root(&self) -> Option<&Path> {
        self.app.as_deref()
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

    /// What the server answered the paths of this search.
    pub(super) fn answered(&self) -> Vec<ServedInput> {
        let answers = self.server.iter().flat_map(|server| server.answers.keys());
        answers.cloned().collect()
    }

    /// Whether the server answered an earlier path of this search in another way.
    pub(super) fn contradicts(&self, asked: &ServedInputs) -> bool {
        let Some(server) = &self.server else {
            return false;
        };
        asked.iter().any(|(input, answer)| {
            let before = server.answers.get(input);
            before.is_some_and(|before| before != answer)
        })
    }

    fn include_files(&mut self, deps: &Hashes, answers: &ServedInputs) -> Result<(), &'static str> {
        if let Some(server) = &mut self.server {
            if answers.is_empty() {
                return Err("exploration-stale: missing evidence for the served page");
            }
            for (input, answer) in answers {
                let url = Url::parse(&input.url).map_err(|_| STALE)?;
                let is_known = url.scheme() == "file" || url.origin() == server.document.origin();
                if !is_known
                    || answer.is_none()
                    || server
                        .answers
                        .insert(input.clone(), answer.clone())
                        .is_some_and(|old| old != *answer)
                {
                    return Err(STALE);
                }
            }
        }
        self.pin_hashes(deps)
    }

    fn pin_hashes(&mut self, deps: &Hashes) -> Result<(), &'static str> {
        for (name, digest) in deps {
            if let Some(previous) = self.files.get(name) {
                if previous != digest {
                    return Err(STALE);
                }
                continue;
            }
            let modified = fs::metadata(name)
                .and_then(|m| m.modified())
                .map_err(|_| STALE)?;
            if modified > self.started {
                return Err(STALE);
            }
            self.files.insert(name.clone(), digest.clone());
        }
        Ok(())
    }

    pub(super) fn verify(&self) -> Result<(), &'static str> {
        if !build_evidence::current(&self.files) {
            return Err(STALE);
        }
        Ok(())
    }

    /// Archive creation times and absolute working directories are not build inputs.
    pub(super) fn id(&self) -> String {
        if let Some(server) = &self.server {
            let mut files = self.files.clone();
            files.extend(self.copies.iter().map(|(name, hash)| {
                (
                    server.directory.join(name).to_string_lossy().into_owned(),
                    hash.clone(),
                )
            }));
            self.digest(&files, Some(&server.answers), &self.cache_reads)
        } else {
            self.digest(&self.files, None, &self.cache_reads)
        }
    }

    fn digest(
        &self,
        files: &Hashes,
        served: Option<&ServedInputs>,
        cache_reads: &crate::remote_resources::CacheReads,
    ) -> String {
        let mut members = Vec::new();
        for (file, digest) in files {
            let path = Path::new(file);
            if path == self.snapshot {
                continue;
            }
            let name = self
                .server
                .as_ref()
                .and_then(|server| path.strip_prefix(&server.directory).ok())
                .or_else(|| path.strip_prefix(&self.project).ok())
                .unwrap_or_else(|| path.file_name().map(Path::new).unwrap_or(path));
            members.push((name, digest));
        }
        members.sort_unstable();
        let mut hash = Sha256::new();
        for (name, digest) in members {
            hash.update(name.as_os_str().as_encoded_bytes());
            hash.update([0]);
            hash.update(digest.as_bytes());
        }
        if let Some(answers) = served.filter(|map| !map.is_empty()) {
            hash.update(b"\0served\0");
            let project = Url::from_file_path(&self.project).ok();
            let project = project.as_ref().map_or("", Url::as_str);
            for (input, answer) in answers {
                for field in [
                    input.url.strip_prefix(project).unwrap_or(&input.url),
                    input.destination.as_str(),
                    answer.as_deref().unwrap_or_default(),
                ] {
                    hash.update((field.len() as u64).to_be_bytes());
                    hash.update(field.as_bytes());
                }
            }
        }
        cache_reads.update(&mut hash);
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
        if let Some(server) = &self.server {
            server.verify()?;
        }
        if !check_inputs() || !self.cache_reads.current() {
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
            .include(
                Hashes::from([(
                    client.to_str().expect("path").into(),
                    format!("{:x}", Sha256::digest(b"before")),
                )]),
                ServedInputs::new(),
                Default::default(),
            )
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
