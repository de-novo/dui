//! Pin the containing directory and never follow a link under the selected root.
use rustix::fs::{AtFlags, Mode, OFlags, open, openat, renameat, unlinkat};
use std::{
    fs::{File, Metadata},
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};

pub(super) const LIMIT: u64 = 2 * 1024 * 1024;
const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);

pub(super) struct Target<'a> {
    root: &'a Path,
    entry: &'a str,
    dir: File,
    name: &'a str,
    file: File,
    meta: Metadata,
}

impl<'a> Target<'a> {
    pub fn open(root: &'a Path, entry: &'a str) -> io::Result<Self> {
        let mut parts = entry.split('/');
        let name = parts
            .next_back()
            .ok_or_else(|| io::Error::other("missing name"))?;
        if Path::new(name).extension().is_none_or(|ext| ext != "tsx") {
            return Err(io::Error::other("expected a relative TSX entry"));
        }
        let mut dir: File = open(root, READ | OFlags::DIRECTORY, Mode::empty())?.into();
        for part in parts {
            if matches!(part, "" | "." | ".." | ".git" | ".dui" | "node_modules") {
                return Err(io::Error::other("invalid project path"));
            }
            dir = openat(&dir, part, READ | OFlags::DIRECTORY, Mode::empty())?.into();
        }
        let file: File = openat(&dir, name, READ, Mode::empty())?.into();
        let meta = file.metadata()?;
        if !meta.is_file() || meta.nlink() != 1 || meta.len() > LIMIT {
            return Err(io::Error::other(
                "expected a single regular file up to 2 MiB",
            ));
        }
        if meta.permissions().readonly() {
            return Err(io::Error::other("read-only source"));
        }
        // Atomic publication replaces the inode. Refuse metadata we cannot carry
        // over, including attributes added after preview or during mapping.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let mut names = [0u8; 4096];
            let len = rustix::fs::flistxattr(&file, &mut names[..])?;
            // macOS assigns provenance itself when creating a new file.
            let has_metadata = names[..len].split(|b| *b == 0).any(|name| {
                !name.is_empty() && !(cfg!(target_os = "macos") && name == b"com.apple.provenance")
            });
            if has_metadata {
                return Err(io::Error::other("source has extended attributes"));
            }
        }
        Ok(Self {
            root,
            entry,
            dir,
            name,
            file,
            meta,
        })
    }

    pub fn identity(&self) -> (u64, u64, u32, u32, u32) {
        (
            self.meta.dev(),
            self.meta.ino(),
            self.meta.uid(),
            self.meta.gid(),
            self.meta.mode(),
        )
    }

    pub fn read(&self) -> io::Result<String> {
        let mut text = String::new();
        (&self.file).take(LIMIT + 1).read_to_string(&mut text)?;
        if text.len() as u64 != self.meta.len() {
            return Err(io::Error::other("source size changed"));
        }
        Ok(text)
    }

    pub fn recheck(&self, original: &str) -> io::Result<()> {
        let current = Self::open(self.root, self.entry)?;
        if current.identity() != self.identity() || current.read()? != original {
            return Err(io::Error::other("source changed during edit"));
        }
        Ok(())
    }

    // Return the locked new inode so another cooperating writer cannot change
    // it between publication and verification. Editors may ignore advisory locks.
    pub fn replace(self, original: &str, next: &str) -> io::Result<Self> {
        self.file.try_lock()?;
        self.recheck(original)?;
        let temp = format!(".dui-edit-{}-{}", std::process::id(), self.meta.ino());
        let staged: File = openat(
            &self.dir,
            temp.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?
        .into();
        let publish = || -> io::Result<Metadata> {
            staged.try_lock()?;
            let owner = staged.metadata()?;
            if owner.uid() != self.meta.uid() || owner.gid() != self.meta.gid() {
                return Err(io::Error::other("replacement would change owner or group"));
            }
            (&staged).write_all(next.as_bytes())?;
            staged.set_permissions(self.meta.permissions())?;
            staged.sync_all()?;
            let meta = staged.metadata()?;
            let named: File = openat(&self.dir, temp.as_str(), READ, Mode::empty())?.into();
            let actual = named.metadata()?;
            if actual.dev() != meta.dev()
                || actual.ino() != meta.ino()
                || actual.nlink() != 1
                || actual.uid() != self.meta.uid()
                || actual.gid() != self.meta.gid()
                || actual.mode() != self.meta.mode()
            {
                return Err(io::Error::other("staged file changed"));
            }
            self.recheck(original)?;
            renameat(&self.dir, temp.as_str(), &self.dir, self.name)?;
            Ok(meta)
        };
        let meta = publish().inspect_err(|_| {
            let _ = unlinkat(&self.dir, temp.as_str(), AtFlags::empty());
        })?;
        Ok(Self {
            file: staged,
            meta,
            ..self
        })
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::Target;
    use rustix::fs::{XattrFlags, fsetxattr};
    use std::fs;

    #[test]
    fn metadata_added_after_preview_prevents_publication() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("App.tsx");
        fs::write(&path, "original").expect("source");
        let target = Target::open(dir.path(), "App.tsx").expect("open");
        fsetxattr(&target.file, "user.dui-test", b"keep", XattrFlags::CREATE).expect("xattr");
        assert!(target.replace("original", "updated").is_err());
        assert!(Target::open(dir.path(), "App.tsx").is_err());
        assert_eq!(fs::read_to_string(path).expect("unchanged"), "original");
    }
}
