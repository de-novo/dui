//! How the desktop reaches the `dui` that follows the developer's running server for it.

use crate::model_card::{ModelLoad, RunDocument, RunModel};
use dui_render_gpui::viewer::{
    Archive, ProjectEntry, ProjectManifest,
    live::{LiveQuery, LiveSource},
    validate_relative_path,
};
use futures_channel::oneshot;
use std::{
    fs,
    path::Path,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

/// The images and fonts of the followed screens, under the names their models give them.
pub struct Desk {
    port: u16,
    files: tempfile::TempDir,
}

impl Desk {
    pub fn new(port: u16) -> Result<Self, String> {
        let files = tempfile::tempdir().map_err(|error| error.to_string())?;
        Ok(Self { port, files })
    }

    /// The run that the server is for, also when it cannot be followed.
    pub async fn followed(&self) -> Result<ProjectEntry, String> {
        let manifest = ProjectManifest::parse(&self.text("/archive/runs.json").await?)?;
        let mut runs = manifest.projects.into_iter();
        runs.find(|run| run.follows_server || run.cannot_follow.is_some())
            .ok_or_else(|| "no run follows the server".to_owned())
    }

    /// The bytes at an absolute path. The request blocks a thread of its own, so the window
    /// never waits.
    async fn bytes(&self, path: String) -> Result<Vec<u8>, String> {
        let (sender, answer) = oneshot::channel();
        let port = self.port;
        thread::spawn(move || {
            let bytes = dui_loopback::get(dui_loopback::Server::own(port), &path, "empty");
            // The window may have closed meanwhile.
            let _ = sender.send(bytes.map(|answer| answer.body).map_err(|e| e.to_string()));
        });
        answer.await.map_err(|error| error.to_string())?
    }

    /// A file next to `archive`, from the folder when a picture before this one had it: the
    /// name says what is in it.
    async fn file(&self, archive: &str, name: &str, limit: usize) -> Option<Vec<u8>> {
        validate_relative_path(name).ok()?;
        let kept = self.files.path().join(name);
        if let Ok(bytes) = fs::read(&kept) {
            return Some(bytes);
        }
        let (folder, _) = archive.rsplit_once('/')?;
        let bytes = self
            .bytes(format!("/archive/{folder}/{name}"))
            .await
            .ok()
            .filter(|bytes| bytes.len() <= limit)?;
        fs::create_dir_all(kept.parent().unwrap_or(Path::new("."))).ok()?;
        fs::write(&kept, &bytes).ok()?;
        Some(bytes)
    }
}

impl LiveSource for Desk {
    type Picture = RunModel;

    async fn text(&self, path: &str) -> Result<String, String> {
        String::from_utf8(self.bytes(path.to_owned()).await?).map_err(|error| error.to_string())
    }

    async fn picture(&self, query: &LiveQuery, _: u64, model: &str) -> Result<RunModel, String> {
        // The map viewer knows which files a model names; the card reads them from the folder.
        let (screens, document) = Archive::read_live_document(model, async |name, limit| {
            self.file(&query.entry.archive, name, limit).await
        })
        .await?;
        Ok(RunModel {
            expanded: ModelLoad::Loaded(RunDocument::from_document(&screens, document).into()),
            source: ModelLoad::Missing.into(),
            dir: Some(self.files.path().to_owned()),
        })
    }

    fn now_ms() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |time| time.as_secs_f64() * 1000.0)
    }
}
