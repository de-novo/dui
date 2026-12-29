//! Render into a private directory. Publish only complete comparisons, and
//! replace only a previous run whose files still match its inventory.
use super::{Path, PathBuf, Result, fs};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use tempfile::TempDir;

const RECORD: &str = ".dui-gpui-pictures.json";
const FOLDERS: [&str; 3] = ["models", "dui", "chrome"];
const LISTS: [&str; 6] = [
    "dui.tsv",
    "chrome.tsv",
    "dui.tsv.0",
    "dui.tsv.1",
    "dui.tsv.2",
    "dui.tsv.3",
];
type Inventory = BTreeMap<PathBuf, String>;

fn files(out: &Path) -> Result<Inventory> {
    let mut contents = Inventory::new();
    let mut record = |path: PathBuf| -> Result<()> {
        if !path.symlink_metadata()?.is_file() {
            return Err(format!("unexpected comparison output: {}", path.display()).into());
        }
        let mut hash = Sha256::new();
        std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
        contents.insert(
            path.strip_prefix(out)?.into(),
            format!("{:x}", hash.finalize()),
        );
        Ok(())
    };
    for name in FOLDERS {
        let dir = out.join(name);
        if dir.is_symlink() {
            return Err(format!("unexpected directory link: {}", dir.display()).into());
        }
        if dir.try_exists()? {
            for entry in fs::read_dir(dir)? {
                record(entry?.path())?;
            }
        }
    }
    for name in LISTS {
        let file = out.join(name);
        if file.is_symlink() || file.try_exists()? {
            record(file)?;
        }
    }
    Ok(contents)
}

fn validate(out: &Path) -> Result<()> {
    let manifest = out.join(RECORD);
    if out.is_symlink() || manifest.is_symlink() {
        return Err("linked picture output or manifest".into());
    }
    let expected: Inventory = if manifest.try_exists()? {
        if !manifest.is_file() {
            return Err("invalid picture inventory".into());
        }
        serde_json::from_reader(fs::File::open(manifest)?)?
    } else {
        Inventory::new()
    };
    if files(out)? != expected {
        return Err(format!(
            "untracked or changed pictures in {}. Choose a fresh --out directory",
            out.display()
        )
        .into());
    }
    Ok(())
}

// Explicit reports can live beside the generated pictures, never inside
// them. Resolve the existing parent to catch aliases and paths using "..".
pub fn report_path(out: &Path, path: &Path) -> Result<PathBuf> {
    if path.is_symlink() || (path.try_exists()? && !path.is_file()) {
        return Err(format!("expected a report file: {}", path.display()).into());
    }
    let parent = path
        .parent()
        .ok_or("report has no parent")?
        .canonicalize()?;
    let target = parent.join(path.file_name().ok_or("missing report name")?);
    if let Ok(path) = target.strip_prefix(out.canonicalize()?)
        && let Some(first) = path.iter().next().and_then(|part| part.to_str())
        && FOLDERS
            .into_iter()
            .chain(LISTS)
            .chain([RECORD])
            .any(|name| first.eq_ignore_ascii_case(name))
    {
        return Err(format!(
            "report would overwrite comparison evidence: {}",
            target.display()
        )
        .into());
    }
    Ok(target)
}

// The filesystem decides whether two report names alias each other. Check
// existing files by identity, and try new names inside a private sibling
// directory so neither destination needs to be created or truncated.
pub fn same_report(a: &Path, b: &Path) -> Result<bool> {
    if a == b {
        return Ok(true);
    }
    #[cfg(unix)]
    if a.try_exists()? && b.try_exists()? {
        use std::os::unix::fs::MetadataExt;
        let (a, b) = (fs::metadata(a)?, fs::metadata(b)?);
        return Ok((a.dev(), a.ino()) == (b.dev(), b.ino()));
    }
    if a.parent() != b.parent() {
        return Ok(false);
    }
    let dir = tempfile::tempdir_in(a.parent().ok_or("missing report parent")?)?;
    let probe = |path: &Path| -> Result<PathBuf> {
        Ok(dir
            .path()
            .join(path.file_name().ok_or("missing report name")?))
    };
    fs::File::create_new(probe(a)?)?;
    Ok(probe(b)?.try_exists()?)
}

pub fn stage(out: &Path) -> Result<TempDir> {
    fs::create_dir_all(out)?;
    validate(out)?;
    Ok(tempfile::Builder::new()
        .prefix(".drawing-")
        .tempdir_in(out)?)
}

pub fn publish(out: &Path, work: &TempDir) -> Result<()> {
    let staged = work.path();
    // Keep the saved jobs usable after their results move into place.
    let from = staged.to_str().ok_or("non-UTF-8 staging path")?;
    let to = out.to_str().ok_or("non-UTF-8 output path")?;
    for name in LISTS {
        let path = staged.join(name);
        if path.is_symlink() {
            return Err("linked picture job list".into());
        }
        if path.try_exists()? {
            let jobs = fs::read_to_string(&path)?;
            fs::write(path, jobs.replace(from, to))?;
        }
    }
    let manifest = serde_json::to_vec(&files(staged)?)?;
    fs::write(staged.join(RECORD), manifest)?;
    // Also check for edits during rendering. The inventory supplies no paths
    // to rename or delete. Only the fixed names below ever move.
    validate(out)?;
    let old = tempfile::Builder::new()
        .prefix(".previous-")
        .tempdir_in(out)?;
    let mut moved = Vec::new();
    let mut relocate = |from: PathBuf, to: PathBuf| -> std::io::Result<()> {
        if from.try_exists()? {
            fs::rename(&from, &to)?;
            moved.push((from, to));
        }
        Ok(())
    };
    for name in FOLDERS.into_iter().chain(LISTS).chain([RECORD]) {
        let change = relocate(out.join(name), old.path().join(name))
            .and_then(|_| relocate(staged.join(name), out.join(name)));
        if let Err(error) = change {
            for (from, to) in moved.into_iter().rev() {
                if let Err(rollback) = fs::rename(to, from) {
                    let saved = old.keep();
                    return Err(format!("{error}. Could not restore {saved:?}: {rollback}").into());
                }
            }
            return Err(error.into());
        }
    }
    Ok(())
}
