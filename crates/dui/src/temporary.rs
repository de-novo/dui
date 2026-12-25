//! One folder for all temporary files of this process. It goes with the process; after a kill or
//! a crash, the next start of dui removes it.
//!
//! The process holds a lock on the file `owner` in its folder. The system frees the lock when the
//! process ends in any way, so a lock that can be had means that the owner is gone. A folder
//! without that sign is left alone.

use crate::interrupt::{self, Guard};
use std::{
    fs::{self, File},
    io,
    path::Path,
    thread,
};
use tempfile::TempDir;

const PREFIX: &str = "dui-";
const OWNER: &str = "owner";

/// The folder of this process, as long as this is held.
pub(crate) struct Folder {
    _owner: Option<File>,
    _folder: TempDir,
    _guard: Guard,
}

/// Puts all temporary files that this process makes from now on into one folder. Nothing when there
/// is no such folder; each then lies by itself.
pub(crate) fn hold_folders() -> Option<Folder> {
    let all = tempfile::env::temp_dir();
    let folder = tempfile::Builder::new().prefix(PREFIX).tempdir().ok()?;
    let guard = interrupt::remove_on_interrupt(folder.path());
    let owner = own(folder.path()).ok();
    tempfile::env::override_temp_dir(folder.path()).ok()?;
    // Many files can be left. An end of the process in the middle leaves the rest to the next one.
    thread::spawn(move || remove_abandoned(&all));
    Some(Folder {
        _owner: owner,
        _folder: folder,
        _guard: guard,
    })
}

/// Marks `folder` as in use. The file gets its name when it is locked already, so nobody finds it
/// without the lock.
fn own(folder: &Path) -> io::Result<File> {
    let unlocked = folder.join("owner-to-be");
    let file = File::create_new(&unlocked)?;
    file.try_lock()?;
    fs::rename(unlocked, folder.join(OWNER))?;
    Ok(file)
}

/// Removes the folders in `all` whose process is gone.
fn remove_abandoned(all: &Path) {
    let folders = all.read_dir().into_iter().flatten().flatten();
    for folder in folders {
        let is_ours = folder.file_name().to_string_lossy().starts_with(PREFIX);
        // A link is no folder here.
        if is_ours && folder.file_type().is_ok_and(|kind| kind.is_dir()) {
            // What cannot be removed now stays for the next start.
            let _ = remove_if_abandoned(&folder.path());
        }
    }
}

fn remove_if_abandoned(folder: &Path) -> io::Result<()> {
    let sign = folder.join(OWNER);
    if !sign.symlink_metadata()?.is_file() {
        return Ok(());
    }
    let owner = File::open(&sign)?;
    owner.try_lock()?;
    // The sign goes last: without it nobody would remove the rest.
    for entry in folder.read_dir()? {
        let entry = entry?;
        if entry.file_name() == OWNER {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    fs::remove_dir_all(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(all: &Path, name: &str) -> std::path::PathBuf {
        let folder = all.join(name);
        fs::create_dir_all(folder.join("page")).expect("folder");
        fs::write(folder.join("page/index.html"), "page").expect("file");
        folder
    }

    #[test]
    fn only_a_folder_whose_owner_is_gone_is_removed() {
        let all = tempfile::tempdir().expect("temporary folder");
        let all = all.path();
        let living = folder(all, "dui-living");
        let _owner = own(&living).expect("lock");
        let abandoned = folder(all, "dui-abandoned");
        drop(own(&abandoned).expect("lock"));
        let unsigned = folder(all, "dui-unsigned");
        // It ended before it held the lock.
        let begun = folder(all, "dui-begun");
        fs::write(begun.join("owner-to-be"), "").expect("file");
        let foreign = folder(all, "other");
        drop(own(&foreign).expect("lock"));
        let signed_by_a_folder = folder(all, "dui-folder");
        fs::create_dir(signed_by_a_folder.join(OWNER)).expect("folder");

        remove_abandoned(all);
        assert!(!abandoned.exists());
        for kept in [living, unsigned, begun, foreign, signed_by_a_folder] {
            assert!(kept.join("page/index.html").exists(), "{}", kept.display());
        }
    }
}
