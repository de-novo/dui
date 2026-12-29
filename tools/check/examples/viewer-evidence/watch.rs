//! Report any file change around a load measurement, even one undone before it ends.
//! Only for generated fixtures: probes are written to a sibling of the project.
use crate::Result;
use std::path::Path;

/// Runs `run` while nothing below the parent of `project` may change except `edit`,
/// which must change.
#[cfg(target_os = "linux")]
pub fn observe<T>(
    project: &Path,
    edit: Option<&Path>,
    run: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let parent = crate::files::parent(project);
    let probes = tempfile::Builder::new()
        .prefix("signals-")
        .tempdir_in(parent)?;
    let mut tree = linux::Tree::watch(parent)?;
    tree.probe(&probes.path().join("start"))?;
    let result = run()?;
    let changed = tree.probe(&probes.path().join("end"))?;
    if changed.iter().any(|path| Some(path.as_path()) != edit) {
        return Err("Unexpected filesystem event in viewer input window".into());
    }
    if edit.is_some() && changed.is_empty() {
        return Err("Missing intended fixture edit".into());
    }
    Ok(result)
}

/// Without a kernel event queue for each folder, a file that is gone again would pass.
#[cfg(not(target_os = "linux"))]
pub fn observe<T>(_: &Path, _: Option<&Path>, _: impl FnOnce() -> Result<T>) -> Result<T> {
    Err("--observe-inputs needs inotify, so it runs on Linux only".into())
}

#[cfg(target_os = "linux")]
mod linux {
    use crate::{Result, files};
    use rustix::{
        fd::OwnedFd,
        fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags},
        io::Errno,
    };
    use std::{
        collections::HashMap,
        ffi::OsStr,
        fs::{self, OpenOptions},
        mem::MaybeUninit,
        os::unix::ffi::OsStrExt,
        path::{Path, PathBuf},
        thread,
        time::{Duration, Instant},
    };

    /// One watch per folder. A folder made later has none, but its creation is reported.
    pub struct Tree {
        queue: OwnedFd,
        folders: HashMap<i32, PathBuf>,
    }

    impl Tree {
        pub fn watch(root: &Path) -> Result<Self> {
            let mut tree = Self {
                queue: inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?,
                folders: HashMap::new(),
            };
            let mut pending = vec![root.to_owned()];
            while let Some(folder) = pending.pop() {
                let changes = WatchFlags::ATTRIB
                    | WatchFlags::CREATE
                    | WatchFlags::MODIFY
                    | WatchFlags::DELETE
                    | WatchFlags::DELETE_SELF
                    | WatchFlags::MOVE_SELF
                    | WatchFlags::MOVED_FROM
                    | WatchFlags::MOVED_TO;
                let id = inotify::add_watch(&tree.queue, &folder, changes)?;
                for (name, kind) in files::list(&folder)? {
                    if kind.is_dir() {
                        pending.push(folder.join(name));
                    }
                }
                tree.folders.insert(id, folder);
            }
            Ok(tree)
        }

        fn drain(&self) -> Result<Vec<PathBuf>> {
            let mut buffer = [MaybeUninit::uninit(); 16 * 1024];
            let mut reader = Reader::new(&self.queue, &mut buffer);
            let mut changed = Vec::new();
            loop {
                let event = match reader.next() {
                    Ok(event) => event,
                    Err(Errno::AGAIN) => return Ok(changed),
                    Err(error) => return Err(error.into()),
                };
                if event.events().contains(ReadFlags::QUEUE_OVERFLOW) {
                    return Err("Lost filesystem events in viewer input window".into());
                }
                let folder = self.folders.get(&event.wd());
                let folder = folder.ok_or("Filesystem event outside the watched input")?;
                let name = event.file_name().map(|name| name.to_bytes());
                changed.push(folder.join(OsStr::from_bytes(name.unwrap_or_default())));
            }
        }

        /// Make a file and remove it again. Returns what changed before it, once the queue
        /// has shown that such a transient file is seen.
        pub fn probe(&mut self, probe: &Path) -> Result<Vec<PathBuf>> {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(probe)?;
            fs::remove_file(probe)?;
            let end = Instant::now() + Duration::from_secs(5);
            let mut changed = Vec::new();
            loop {
                changed.extend(self.drain()?);
                if changed.iter().any(|path| path == probe) {
                    changed.retain(|path| path != probe);
                    return Ok(changed);
                }
                if Instant::now() >= end {
                    return Err("Missing transient filesystem probe".into());
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}
