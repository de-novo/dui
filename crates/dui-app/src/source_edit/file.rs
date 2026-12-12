//! Pin the containing directory and never follow a link under the selected root.
use rustix::fs::{AtFlags, Mode, OFlags, open, openat, renameat, unlinkat};
use std::{
    fs::{File, Metadata},
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};

const LIMIT: u64 = 2 * 1024 * 1024;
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
        Ok(Self {
            root,
            entry,
            dir,
            name,
            file,
            meta,
        })
    }

    pub fn identity(&self) -> (u64, u64) {
        (self.meta.dev(), self.meta.ino())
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
        if current.identity() != self.identity()
            || current.meta.mode() != self.meta.mode()
            || current.read()? != original
        {
            return Err(io::Error::other("source changed during edit"));
        }
        Ok(())
    }

    // Return the locked new inode so another cooperating writer cannot change
    // it between publication and verification. Editors may ignore advisory locks.
    pub fn replace(self, original: &str, next: &str) -> io::Result<Self> {
        if next.len() as u64 > LIMIT || self.meta.permissions().readonly() {
            return Err(io::Error::other("read-only or oversized source"));
        }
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
            (&staged).write_all(next.as_bytes())?;
            staged.set_permissions(self.meta.permissions())?;
            staged.sync_all()?;
            let meta = staged.metadata()?;
            let named: File = openat(&self.dir, temp.as_str(), READ, Mode::empty())?.into();
            let actual = named.metadata()?;
            if actual.dev() != meta.dev() || actual.ino() != meta.ino() || actual.nlink() != 1 {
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
