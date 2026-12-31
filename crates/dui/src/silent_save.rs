//! A saved file of the project that the developer's running server said nothing about. A server
//! that has to be restarted for a change does not say so, so this names what was seen: the save
//! and the silence.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime},
};
use url::Url;

/// How often to look for saved files.
pub(crate) const LOOK: Duration = Duration::from_secs(1);
/// How long a server may take to its first word. A later word still takes the note away.
const PATIENCE: Duration = Duration::from_secs(3);

/// Watches the files that git does not ignore. An installed dependency is not among them.
pub(crate) struct SaveWatch {
    root: PathBuf,
    files: ProjectFiles,
    looked: Instant,
    save: Option<Save>,
    /// The newest save, whoever heard of it. Until somebody asks for it.
    saved: Option<Saved>,
}

/// When a file was saved, as far as a look now and then can tell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Saved {
    /// The file was still the old one at this time.
    pub(crate) after: Instant,
    pub(crate) before: Instant,
}

/// A saved file that the page did not hear of.
#[derive(Debug, PartialEq)]
pub(crate) enum Unheard {
    /// The page is not open yet, so nobody could tell it.
    Opening(String),
    /// The page is open, and the server says nothing.
    Silent(String),
}

/// What is known of the page that shows the project.
#[derive(Clone, Copy, Default)]
pub(crate) struct Shown {
    /// When the server said its last word to it.
    pub(crate) last_word: Option<Instant>,
    /// Everything that its picture is made of was read after this.
    pub(crate) read_after: Option<Instant>,
    /// It is still being opened.
    pub(crate) is_opening: bool,
}

/// The newest save without an answer.
struct Save {
    file: String,
    /// It was saved before this.
    seen: Instant,
    /// The file was still the old one at this time.
    after: Instant,
    /// Since when an answer can be expected.
    waits: Instant,
}

impl SaveWatch {
    /// Nothing when `root` is not in a git repository.
    pub(crate) fn open(root: &Path, now: Instant) -> Option<Self> {
        let root = root.canonicalize().ok()?;
        Some(Self {
            files: ProjectFiles::read(&root)?,
            root,
            looked: now,
            save: None,
            saved: None,
        })
    }

    /// The file that the page did not hear of and that its picture does not have.
    pub(crate) fn look(&mut self, now: Instant, shown: Shown) -> Option<Unheard> {
        if let Some(file) = self.files.newest_save() {
            self.saved = Some(Saved {
                after: self.looked,
                before: now,
            });
            self.save = Some(Save {
                file,
                seen: now,
                after: self.looked,
                waits: now,
            });
        }
        self.looked = now;
        self.save.take_if(|save| {
            shown.last_word.is_some_and(|word| word >= save.after)
                || shown.read_after.is_some_and(|read| read >= save.seen)
        });
        let save = self.save.as_mut()?;
        if shown.is_opening {
            save.waits = now;
            return Some(Unheard::Opening(save.file.clone()));
        }
        (now.duration_since(save.waits) >= PATIENCE).then(|| Unheard::Silent(save.file.clone()))
    }

    /// When the save came that the last looks found. Told once for each.
    pub(crate) fn take_save(&mut self) -> Option<Saved> {
        self.saved.take()
    }

    /// One line about `file`, for a page of the application in `project` that loaded `urls`.
    pub(crate) fn note<'a>(
        &self,
        file: &str,
        project: &Path,
        urls: impl IntoIterator<Item = &'a str>,
    ) -> String {
        if self.is_loaded(file, project, urls) {
            format!("{file} was saved and this page loaded it, but the server sent nothing.")
        } else {
            format!(
                "{file} was saved, the server sent nothing. Restart it if the picture should change."
            )
        }
    }

    /// Whether an address names the file: below the application's folder, or by its whole path.
    /// A file that is only a part of a served bundle has no address of its own.
    fn is_loaded<'a>(
        &self,
        file: &str,
        project: &Path,
        urls: impl IntoIterator<Item = &'a str>,
    ) -> bool {
        let address = |path: &Path| Url::from_file_path(path).ok();
        let Some(whole) = address(&self.root.join(file)) else {
            return false;
        };
        let project = project.canonicalize().ok().and_then(|path| address(&path));
        let below = project
            .as_ref()
            .and_then(|project| whole.path().strip_prefix(project.path()));
        urls.into_iter()
            .filter_map(|url| Url::parse(url).ok())
            .any(|url| {
                url.path().ends_with(whole.path())
                    || below.is_some_and(|below| below.starts_with('/') && url.path() == below)
            })
    }
}

/// When a file or folder was changed last, and its length.
type Stamp = (SystemTime, u64);

/// The files of a project that git does not ignore, as they were at the last look.
pub(crate) struct ProjectFiles {
    root: PathBuf,
    stamps: BTreeMap<String, Stamp>,
    /// A file that comes or goes changes its folder.
    folders: BTreeMap<PathBuf, Option<Stamp>>,
}

impl ProjectFiles {
    /// Nothing when `root` is not in a git repository.
    pub(crate) fn open(root: &Path) -> Option<Self> {
        Self::read(&root.canonicalize().ok()?)
    }

    /// Whether a file was saved since the last call.
    pub(crate) fn has_save(&mut self) -> bool {
        self.newest_save().is_some()
    }

    fn read(root: &Path) -> Option<Self> {
        let names = names(root)?;
        let folders = names
            .iter()
            .flat_map(|name| Path::new(name).ancestors().skip(1))
            .chain([Path::new("")])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|folder| root.join(folder))
            .map(|folder| (folder.clone(), stamp(&folder)))
            .collect();
        let stamps = names
            .into_iter()
            .filter_map(|name| Some((name.clone(), stamp(&root.join(name))?)))
            .collect();
        Some(Self {
            root: root.to_owned(),
            stamps,
            folders,
        })
    }

    /// The file that was saved last since the last call, new ones included.
    fn newest_save(&mut self) -> Option<String> {
        let root = &self.root;
        let now = if self
            .folders
            .iter()
            .any(|(folder, before)| stamp(folder) != *before)
        {
            Self::read(root)?
        } else {
            let names = self.stamps.keys();
            Self {
                root: root.clone(),
                stamps: names
                    .filter_map(|name| Some((name.clone(), stamp(&root.join(name))?)))
                    .collect(),
                folders: std::mem::take(&mut self.folders),
            }
        };
        let before = std::mem::replace(self, now);
        self.stamps
            .iter()
            .filter(|(name, stamp)| before.stamps.get(*name) != Some(stamp))
            .max_by_key(|(_, stamp)| **stamp)
            .map(|(name, _)| name.clone())
    }
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Every file below `root` that git tracks or would offer to add, without what dui writes itself.
fn names(root: &Path) -> Option<Vec<String>> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--cached", "--others"])
        .args(["--exclude-standard", "--exclude=.dui/"])
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .split_terminator('\0')
            .map(str::to_owned)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = LOOK;

    /// A repository with an application, a package beside it and an ignored folder.
    fn repository() -> tempfile::TempDir {
        let folder = tempfile::tempdir().expect("folder");
        let git = Command::new("git")
            .arg("-C")
            .arg(folder.path())
            .args(["init", "--quiet"])
            .status();
        assert!(git.expect("git").success());
        for (name, text) in [
            (".gitignore", "installed/\n"),
            ("app/tool.config", "1"),
            ("app/src/a page.ts", "1"),
            ("package/src/b.ts", "1"),
            ("installed/c.js", "1"),
        ] {
            save(folder.path(), name, text);
        }
        folder
    }

    fn save(root: &Path, name: &str, text: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        fs::write(path, text).expect("file");
    }

    /// A page that is open and heard `last_word`.
    fn open(last_word: Option<Instant>) -> Shown {
        Shown {
            last_word,
            ..Shown::default()
        }
    }

    fn opening(read_after: Option<Instant>) -> Shown {
        Shown {
            read_after,
            is_opening: true,
            ..Shown::default()
        }
    }

    fn watch(root: &Path, start: Instant) -> SaveWatch {
        SaveWatch::open(root, start).expect("repository")
    }

    #[test]
    fn a_save_without_a_word_is_named_after_a_while_and_until_the_next_word() {
        let folder = repository();
        let start = Instant::now();
        let mut watch = watch(folder.path(), start);
        let early = Some(start - SECOND);
        assert_eq!(watch.look(start + SECOND, open(early)), None);
        save(folder.path(), "app/tool.config", "22");
        assert_eq!(watch.look(start + SECOND * 2, open(early)), None);
        assert_eq!(watch.look(start + SECOND * 4, open(early)), None);
        let silent = || Some(Unheard::Silent("app/tool.config".to_owned()));
        assert_eq!(watch.look(start + SECOND * 5, open(early)), silent());
        assert_eq!(watch.look(start + SECOND * 60, open(early)), silent());
        let word = Some(start + SECOND * 60);
        assert_eq!(watch.look(start + SECOND * 61, open(word)), None);
        assert_eq!(watch.look(start + SECOND * 90, open(word)), None);
    }

    #[test]
    fn a_server_is_not_blamed_for_a_save_before_the_page_was_open() {
        let folder = repository();
        let start = Instant::now();
        let mut watch = watch(folder.path(), start);
        save(folder.path(), "app/tool.config", "22");
        let file = || "app/tool.config".to_owned();
        for second in [1, 2, 60] {
            let now = start + SECOND * second;
            let unheard = watch.look(now, opening(None));
            assert_eq!(unheard, Some(Unheard::Opening(file())));
        }
        // The page is open, and the server has its time to answer.
        assert_eq!(watch.look(start + SECOND * 62, open(None)), None);
        let silent = watch.look(start + SECOND * 63, open(None));
        assert_eq!(silent, Some(Unheard::Silent(file())));
    }

    #[test]
    fn a_picture_whose_files_were_read_after_the_save_was_seen_has_it() {
        let folder = repository();
        let start = Instant::now();
        let mut watch = watch(folder.path(), start);
        save(folder.path(), "app/tool.config", "22");
        // It can have read the file before the save, which came at some time before the look.
        let early = opening(Some(start + SECOND / 2));
        let unheard = watch.look(start + SECOND, early);
        assert!(matches!(unheard, Some(Unheard::Opening(_))));
        let late = opening(Some(start + SECOND));
        assert_eq!(watch.look(start + SECOND * 2, late), None);
    }

    #[test]
    fn a_word_between_the_save_and_the_look_is_an_answer() {
        let folder = repository();
        let start = Instant::now();
        let mut watch = watch(folder.path(), start);
        save(folder.path(), "app/tool.config", "22");
        let word = Some(start + SECOND / 2);
        assert_eq!(watch.look(start + SECOND, open(word)), None);
        assert_eq!(watch.look(start + SECOND * 30, open(word)), None);
    }

    #[test]
    fn only_the_newest_file_is_named_and_none_that_git_ignores_or_dui_writes() {
        let folder = repository();
        let start = Instant::now();
        let mut watch = watch(folder.path(), start);
        save(folder.path(), "installed/c.js", "22");
        save(folder.path(), "app/.dui/state.json", "22");
        fs::remove_file(folder.path().join("package/src/b.ts")).expect("removed");
        watch.look(start + SECOND, open(None));
        assert_eq!(watch.look(start + SECOND * 9, open(None)), None);
        save(folder.path(), "app/tool.config", "22");
        watch.look(start + SECOND * 10, open(None));
        save(folder.path(), "app/new.config", "1");
        watch.look(start + SECOND * 11, open(None));
        let named = watch.look(start + SECOND * 20, open(None));
        assert_eq!(named, Some(Unheard::Silent("app/new.config".to_owned())));
    }

    #[test]
    fn a_file_that_the_page_loaded_is_said_to_be_one() {
        let folder = repository();
        let root = folder.path().canonicalize().expect("root");
        let watch = watch(&root, Instant::now());
        let package = format!("http://127.0.0.1:1/any{}/package/src/b.ts", root.display());
        let urls = ["http://127.0.0.1:1/src/a%20page.ts?t=5", package.as_str()];
        let note = |file: &str| watch.note(file, &root.join("app"), urls);
        for loaded in ["app/src/a page.ts", "package/src/b.ts"] {
            assert!(note(loaded).contains("this page loaded it"), "{loaded}");
        }
        assert_eq!(
            note("app/tool.config"),
            "app/tool.config was saved, the server sent nothing. Restart it if the picture should change."
        );
        assert!(!note("src/a page.ts").contains("loaded"));
    }

    #[test]
    fn a_folder_without_git_is_not_watched() {
        let folder = tempfile::tempdir().expect("folder");
        assert!(SaveWatch::open(folder.path(), Instant::now()).is_none());
    }
}
