//! Input identity is a host concern. The worker reports the bytes it consumed,
//! not a set of paths the host should trust or expose to a viewer client.
use super::hashing::{file_sha256, sha256_hex};
use crate::served_inputs::{ServedFacts, ServedInput, ServedInputs};
use dui_core::source_model::SourceModel;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

pub(crate) type Hashes = BTreeMap<String, String>;
const MAX_FILES: usize = 8192;

fn relative_file(base: &Path, relative: &str) -> Option<PathBuf> {
    if relative.len() > 4096
        || relative.contains(['\\', ':'])
        || relative.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return None;
    }
    let path = base.join(relative);
    (path.canonicalize().ok()? == path && path.is_file()).then_some(path)
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

pub(crate) fn current(files: &Hashes) -> bool {
    files.iter().all(|(name, digest)| {
        let path = Path::new(name);
        path.canonicalize().is_ok_and(|real| real == path)
            && path.is_file()
            && file_sha256(path).as_ref() == Some(digest)
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Producer {
    version: u32,
    sources: Vec<Binding>,
    artifacts: Vec<Binding>,
    inputs_sha256: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    path: String,
    sha256: String,
}

pub(super) struct Evidence {
    pub snapshot_hash: String,
    pub pinned: Hashes,
    outputs: Option<Hashes>,
    // All layout, routing and resource retries share this set. Once the
    // same file produces conflicting bytes, no later retry may undo it.
    reads: Mutex<Option<Hashes>>,
    /// One served exploration must see the same bytes across layout rounds,
    /// lazy imports and the independent second execution.
    served: Mutex<Option<ServedInputs>>,
    asked: Mutex<Asked>,
}

/// What a running server answered the runs of one explored path, also those that failed.
#[derive(Clone, Default)]
pub(super) struct Asked {
    pub inputs: ServedInputs,
    /// To which two runs had different answers.
    pub changed: Vec<ServedInput>,
}

/// The files one execution was allowed to read.
pub(super) struct ExecutedFiles<'a> {
    pub artifact_root: &'a Path,
    pub html: &'a Path,
    pub bootstrap_js: Option<&'a Path>,
}

impl Evidence {
    pub fn new(
        snapshot: &Path,
        snapshot_hash: String,
        producer: Option<&Value>,
        model: &SourceModel,
        project: &Path,
        artifact: &Path,
        inputs: Option<&Value>,
    ) -> Option<Arc<Self>> {
        let mut pinned = Hashes::new();
        pinned.insert(
            snapshot.canonicalize().ok()?.to_str()?.to_owned(),
            snapshot_hash.clone(),
        );
        let mut result = Self {
            snapshot_hash,
            pinned,
            outputs: None,
            reads: Mutex::new(Some(Hashes::new())),
            served: Mutex::new(Some(ServedInputs::new())),
            asked: Mutex::default(),
        };
        if let Some(value) = producer {
            let proof: Producer = serde_json::from_value(value.clone()).ok()?;
            if proof.version != 1
                || proof.sources.is_empty()
                || proof.artifacts.is_empty()
                || proof.sources.len() != model.files.len()
                || proof.sources.len() + proof.artifacts.len() > MAX_FILES
                || proof.inputs_sha256
                    != inputs
                        .map(|v| serde_json::to_vec(v).map(|b| sha256_hex(&b)))
                        .transpose()
                        .ok()?
            {
                return None;
            }
            let project = project.canonicalize().ok()?;
            let artifact = artifact.canonicalize().ok()?;
            let mut sources: BTreeMap<_, _> = model
                .files
                .iter()
                .map(|f| (f.path.as_str(), f.sha256.as_str()))
                .collect();
            let mut budget = 256u64 * 1024 * 1024;
            for f in proof.sources {
                if sources.remove(f.path.as_str()) != Some(f.sha256.as_str()) {
                    return None;
                }
                let file = relative_file(&project, &f.path)?;
                budget = budget.checked_sub(fs::metadata(&file).ok()?.len())?;
                result.pinned.insert(file.to_str()?.to_owned(), f.sha256);
            }
            let mut outputs = Hashes::new();
            for f in proof.artifacts {
                let file = relative_file(&artifact, &f.path)?;
                budget = budget.checked_sub(fs::metadata(&file).ok()?.len())?;
                let path = file.to_str()?.to_owned();
                if !valid_digest(&f.sha256)
                    || outputs.insert(path.clone(), f.sha256.clone()).is_some()
                    || result
                        .pinned
                        .insert(path, f.sha256.clone())
                        .is_some_and(|old| old != f.sha256)
                {
                    return None;
                }
            }
            result.outputs = Some(outputs);
        }
        current(&result.pinned).then(|| Arc::new(result))
    }

    pub fn note_asked(&self, output: &Value) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        for (input, answer) in ServedFacts::of(output).inputs {
            let before = asked.inputs.insert(input.clone(), answer.clone());
            if before.is_some_and(|before| before != answer) {
                asked.changed.push(input);
            }
        }
    }

    pub fn asked(&self) -> Asked {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }

    pub fn record_served(&self, output: &Value, document: &str) -> Option<()> {
        let mut lock = self.served.lock().ok()?;
        let mut seen = lock.take()?;
        let facts = ServedFacts::of(output);
        if facts.message.is_some()
            || !facts.failed.is_empty()
            || !facts
                .inputs
                .keys()
                .any(|k| k.is_document() && k.url == document)
        {
            return None;
        }
        for (input, hash) in facts.inputs {
            let hash = hash?;
            if !valid_digest(&hash)
                || seen
                    .insert(input, Some(hash.clone()))
                    .is_some_and(|old| old.as_ref() != Some(&hash))
                || seen.len() > MAX_FILES
            {
                return None;
            }
        }
        *lock = Some(seen);
        Some(())
    }

    pub fn served_inputs(&self) -> Option<ServedInputs> {
        self.served.lock().ok()?.clone()
    }

    pub fn record(&self, executed: &ExecutedFiles<'_>, payload: Option<Value>) -> bool {
        let Ok(mut guard) = self.reads.lock() else {
            return false;
        };
        let Some(mut reads) = guard.take() else {
            return false;
        };
        if Self::append(executed, payload, &mut reads).is_none() {
            return false;
        }
        *guard = Some(reads);
        true
    }

    /// Notes only what this execution read: a running server may answer another one otherwise.
    pub fn record_alone(&self, executed: &ExecutedFiles<'_>, payload: Option<Value>) -> bool {
        let mut reads = Hashes::new();
        if Self::append(executed, payload, &mut reads).is_none() {
            return false;
        }
        let Ok(mut guard) = self.reads.lock() else {
            return false;
        };
        *guard = Some(reads);
        true
    }

    fn append(
        executed: &ExecutedFiles<'_>,
        payload: Option<Value>,
        reads: &mut Hashes,
    ) -> Option<()> {
        let payload = payload?;
        let rows = payload.as_array()?;
        if rows.len() > MAX_FILES {
            return None;
        }
        let root = executed.artifact_root.canonicalize().ok()?;
        let mut html = false;
        for row in rows {
            let relative = row.get("relative")?.as_str()?;
            let path = match row.get("kind")?.as_str()? {
                "html" if relative.is_empty() && !html => {
                    html = true;
                    executed.html.canonicalize().ok()?
                }
                "bootstrap" if relative.is_empty() => executed.bootstrap_js?.canonicalize().ok()?,
                "asset" => relative_file(&root, relative)?,
                _ => return None,
            };
            let path = path.to_str()?;
            let hash = row.get("sha256")?.as_str()?;
            if !valid_digest(hash)
                || reads
                    .insert(path.to_owned(), hash.to_owned())
                    .is_some_and(|old| old != hash)
                || reads.len() > MAX_FILES
            {
                return None;
            }
        }
        html.then_some(())
    }

    pub fn verified(&self) -> Option<(Hashes, Value)> {
        let files = self.reads.lock().ok()?.as_ref()?.clone();
        if files.is_empty() || !current(&self.pinned) {
            return None;
        }
        // Declared artifacts were just checked against disk as part of the
        // producer manifest. Compare the runtime digests without reading twice.
        let matched = match &self.outputs {
            Some(outputs) => files.iter().all(|(k, v)| outputs.get(k) == Some(v)),
            None => current(&files),
        };
        if !matched {
            return None;
        }
        let summary = json!({"runtimeFiles":files.len(),"producerBound":self.outputs.is_some()});
        Some((files, summary))
    }
}
