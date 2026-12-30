//! Count the worker processes of an exploration.
use super::App;
use std::{env, fs, os::unix::fs::PermissionsExt};

impl App {
    /// Notes each worker process that an exploration starts. Read the count with `workers`. The
    /// question for the version of Node starts no worker.
    pub(crate) fn count_workers(&mut self) {
        let node = env::split_paths(&self.path)
            .map(|folder| folder.join("node"))
            .find(|file| file.is_file())
            .expect("node");
        let folder = self.root.path().join("counted");
        fs::create_dir(&folder).expect("program folder");
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = --version ] || echo started >> '{}'\nexec '{}' \"$@\"\n",
            self.root.path().join("workers").display(),
            node.display()
        );
        let shim = folder.join("node");
        fs::write(&shim, script).expect("counting program");
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).expect("executable");
        let folders = std::iter::once(folder).chain(env::split_paths(&self.path));
        self.path = env::join_paths(folders).expect("search path");
    }

    /// The number of worker processes since the last call.
    pub(crate) fn workers(&self) -> usize {
        let file = self.root.path().join("workers");
        let count = fs::read_to_string(&file).map_or(0, |text| text.lines().count());
        fs::write(&file, "").expect("reset");
        count
    }
}
