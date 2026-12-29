//! Report any file change around a load measurement, even one undone before it ends.
//! Only for generated fixtures: probes are written to a sibling of the project.
use crate::Result;
use std::path::Path;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::{
    fs::{self, OpenOptions},
    thread,
    time::{Duration, Instant},
};

/// Runs `run` while nothing below the parent of `project` may change except `edit`,
/// which must change.
pub fn observe<T>(
    project: &Path,
    edit: Option<&Path>,
    run: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let parent = crate::files::parent(project);
    let probes = tempfile::Builder::new()
        .prefix("signals-")
        .tempdir_in(parent)?;
    let mut tree = system::Tree::watch(parent)?;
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

/// Make a file and remove it again. Returns when its event is overdue.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn touch(probe: &Path) -> Result<Instant> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(probe)?;
    fs::remove_file(probe)?;
    Ok(Instant::now() + Duration::from_secs(5))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn pause(end: Instant) -> Result {
    if Instant::now() >= end {
        return Err("Missing transient filesystem probe".into());
    }
    thread::sleep(Duration::from_millis(10));
    Ok(())
}

#[cfg(target_os = "linux")]
mod system {
    use super::{pause, touch};
    use crate::{Result, files};
    use rustix::{
        fd::OwnedFd,
        fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags},
        io::Errno,
    };
    use std::{
        collections::HashMap,
        ffi::OsStr,
        mem::MaybeUninit,
        os::unix::ffi::OsStrExt,
        path::{Path, PathBuf},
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
            let end = touch(probe)?;
            let mut changed = Vec::new();
            loop {
                changed.extend(self.drain()?);
                if changed.iter().any(|path| path == probe) {
                    changed.retain(|path| path != probe);
                    return Ok(changed);
                }
                pause(end)?;
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::{pause, touch};
    use crate::{Result, files};
    use rustix::{
        buffer::spare_capacity,
        event::kqueue::{Event, EventFilter, EventFlags, VnodeEvents, kevent, kqueue},
        fd::{AsRawFd, OwnedFd, RawFd},
        process::{Resource, Rlimit, getrlimit, setrlimit},
    };
    use std::{
        collections::HashMap,
        fs::File,
        path::{Path, PathBuf},
        ptr,
        time::Duration,
    };

    /// Files one process may open at most on macOS (`OPEN_MAX`).
    const OPEN: u64 = 10_240;

    /// One registration per folder and file. A folder reports that an entry appeared in it
    /// or left it, also when it is gone again, but not which one: the path is the folder.
    pub struct Tree {
        queue: OwnedFd,
        nodes: HashMap<RawFd, (PathBuf, File)>,
    }

    impl Tree {
        pub fn watch(root: &Path) -> Result<Self> {
            // Every registration holds an open file, and the usual limit is 256.
            let limit = getrlimit(Resource::Nofile);
            if limit.current.is_some_and(|current| current < OPEN) {
                setrlimit(
                    Resource::Nofile,
                    Rlimit {
                        current: Some(limit.maximum.map_or(OPEN, |most| most.min(OPEN))),
                        maximum: limit.maximum,
                    },
                )?;
            }
            let mut tree = Self {
                queue: kqueue()?,
                nodes: HashMap::new(),
            };
            let mut pending = vec![(root.to_owned(), true)];
            while let Some((path, folder)) = pending.pop() {
                tree.add(&path)?;
                if folder {
                    for (name, kind) in files::list(&path)? {
                        if kind.is_dir() || kind.is_file() {
                            pending.push((path.join(name), kind.is_dir()));
                        }
                    }
                }
            }
            Ok(tree)
        }

        fn add(&mut self, path: &Path) -> Result {
            let file = File::open(path)?;
            let vnode = file.as_raw_fd();
            let flags = VnodeEvents::DELETE
                | VnodeEvents::WRITE
                | VnodeEvents::EXTEND
                | VnodeEvents::ATTRIBUTES
                | VnodeEvents::RENAME
                | VnodeEvents::LINK
                | VnodeEvents::REVOKE;
            self.nodes.insert(vnode, (path.to_owned(), file));
            let change = Event::new(
                EventFilter::Vnode { vnode, flags },
                EventFlags::ADD | EventFlags::CLEAR,
                ptr::null_mut(),
            );
            // Whatever changed before the last registration is outside the window.
            self.poll(&[change])?;
            Ok(())
        }

        fn poll(&self, changes: &[Event]) -> Result<Vec<PathBuf>> {
            let mut events: Vec<Event> = Vec::with_capacity(256);
            // SAFETY: every registered descriptor belongs to a file in `nodes`, which
            // lives as long as the queue.
            unsafe {
                kevent(
                    &self.queue,
                    changes,
                    spare_capacity(&mut events),
                    Some(Duration::ZERO),
                )?;
            }
            let mut changed = Vec::new();
            for event in events {
                if event.flags().contains(EventFlags::ERROR) {
                    let code = i32::try_from(event.data())?;
                    return Err(std::io::Error::from_raw_os_error(code).into());
                }
                let EventFilter::Vnode { vnode, .. } = event.filter() else {
                    return Err("Filesystem event outside the watched input".into());
                };
                let node = self.nodes.get(&vnode);
                let (path, _) = node.ok_or("Filesystem event outside the watched input")?;
                changed.push(path.clone());
            }
            Ok(changed)
        }

        fn drain(&self) -> Result<Vec<PathBuf>> {
            let mut changed = Vec::new();
            loop {
                let more = self.poll(&[])?;
                if more.is_empty() {
                    return Ok(changed);
                }
                changed.extend(more);
            }
        }

        /// Make a file and remove it again. Returns what changed before it, once the queue
        /// has shown that such a transient file is seen.
        pub fn probe(&mut self, probe: &Path) -> Result<Vec<PathBuf>> {
            let folder = files::parent(probe);
            let mut changed = self.drain()?;
            let end = touch(probe)?;
            loop {
                let mut later = self.drain()?;
                let count = later.len();
                later.retain(|path| path != folder);
                let seen = later.len() < count;
                changed.extend(later);
                if seen {
                    return Ok(changed);
                }
                pause(end)?;
            }
        }
    }
}

/// Elsewhere a file that is gone again could pass unseen.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod system {
    use crate::Result;
    use std::path::{Path, PathBuf};

    pub struct Tree;

    impl Tree {
        pub fn watch(_: &Path) -> Result<Self> {
            Err("--observe-inputs runs on Linux and macOS only".into())
        }

        pub fn probe(&mut self, _: &Path) -> Result<Vec<PathBuf>> {
            Err("--observe-inputs runs on Linux and macOS only".into())
        }
    }
}
