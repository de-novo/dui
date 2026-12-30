//! Remembers the files that a layout took a size from, to tell later whether one of them is
//! another one by now.

use super::paths::{project_image_path, served_image_path};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Where a file was looked for. A place without a file counts too, because one can come.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Place {
    /// A picture of the project, by its folder and the path in the page.
    Project(PathBuf, String),
    /// A picture of the served output, by its folder and the path of the address.
    Served(PathBuf, String),
    File(PathBuf),
}

impl Place {
    fn find(&self) -> Option<(PathBuf, &'static str)> {
        match self {
            Self::Project(root, path) => project_image_path(root, path),
            Self::Served(root, path) => served_image_path(root, path),
            Self::File(file) => file.is_file().then(|| (file.clone(), "")),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp {
    file: PathBuf,
    /// Nothing when the system does not say.
    state: Option<(u64, SystemTime)>,
}

impl Stamp {
    fn of(file: &Path) -> Self {
        let facts = fs::metadata(file).ok();
        Self {
            file: file.to_owned(),
            state: facts.and_then(|facts| Some((facts.len(), facts.modified().ok()?))),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FilesRead(BTreeMap<Place, Option<Stamp>>);

impl FilesRead {
    /// The file at `place` and its type, remembered as it is before anybody reads it.
    pub(super) fn find(&mut self, place: Place) -> Option<(PathBuf, &'static str)> {
        let found = place.find();
        let stamp = || found.as_ref().map(|(file, _)| Stamp::of(file));
        self.0.entry(place).or_insert_with(stamp);
        found
    }

    pub(crate) fn remember(&mut self, file: PathBuf) {
        self.find(Place::File(file));
    }

    /// Adds those of another layout. False when a file was another one for it.
    pub(crate) fn add(&mut self, other: Self) -> bool {
        other.0.into_iter().all(|(place, stamp)| {
            let known = self.0.entry(place).or_insert_with(|| stamp.clone());
            *known == stamp
        })
    }

    /// Whether every place has the same file as before. One that the system says nothing about
    /// may have changed.
    pub(crate) fn are_unchanged(&self) -> bool {
        self.0.iter().all(|(place, before)| {
            let now = place.find().map(|(file, _)| Stamp::of(&file));
            now == *before && now.is_none_or(|stamp| stamp.state.is_some())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_written_removed_or_comes_is_a_change() {
        let folder = tempfile::tempdir().expect("a folder");
        let root = folder.path();
        fs::create_dir(root.join("public")).expect("the public folder");
        let picture = root.join("public/a.png");
        let font = root.join("a.woff2");
        fs::write(&picture, "small").expect("a picture");
        fs::write(&font, "font").expect("a font");
        let read = || {
            let mut files = FilesRead::default();
            files.find(Place::Project(root.to_owned(), "/a.png".into()));
            files.find(Place::Served(root.to_owned(), "/b.png".into()));
            files.remember(font.clone());
            files
        };
        let before = read();
        assert!(before.are_unchanged());
        assert!(before.clone().add(read()));

        fs::write(&picture, "larger").expect("the picture");
        assert!(!before.are_unchanged());
        assert!(!before.clone().add(read()), "two layouts saw two pictures");

        // A picture of the same length, which the page finds in the same place.
        let before = read();
        let later = SystemTime::now() + std::time::Duration::from_secs(2);
        let file = fs::File::options().write(true).open(&picture);
        file.and_then(|file| file.set_modified(later))
            .expect("a time");
        assert!(!before.are_unchanged());

        let before = read();
        fs::write(root.join("b.png"), "new").expect("a picture that was missing");
        assert!(!before.are_unchanged());

        let before = read();
        fs::remove_file(&font).expect("the font");
        assert!(!before.are_unchanged());
        assert!(read().are_unchanged());
    }
}
