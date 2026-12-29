//! Saves changes in a source file and puts the file back.

use crate::plan::Change;
use std::{error::Error, fs, path::Path, path::PathBuf};

pub struct Saved<'a> {
    path: PathBuf,
    original: String,
    change: &'a Change,
}

impl<'a> Saved<'a> {
    pub fn open(app: &Path, change: &'a Change) -> Result<Self, Box<dyn Error>> {
        let path = app.join(&change.file);
        let original = fs::read_to_string(&path)?;
        let places = original.matches(&change.find).count();
        if places != 1 {
            let file = path.display();
            return Err(format!("{file} has {places} places like {:?}", change.find).into());
        }
        Ok(Self {
            path,
            original,
            change,
        })
    }

    pub fn line(&self) -> usize {
        self.original
            .split_once(&self.change.find)
            .map_or(1, |(before, _)| {
                before.bytes().filter(|b| *b == b'\n').count() + 1
            })
    }

    pub fn save(&self, value: &str) -> Result<(), Box<dyn Error>> {
        let place = self.change.replace.replace("{}", value);
        self.write(&self.original.replace(&self.change.find, &place))
    }

    /// Saves the file with a line that no compiler takes; the number of that line.
    pub fn break_syntax(&self) -> Result<usize, Box<dyn Error>> {
        self.write(&format!(
            "{}\nconst broken = (;\n",
            self.original.trim_end()
        ))?;
        Ok(self.original.trim_end().lines().count() + 1)
    }

    pub fn restore(&self) -> Result<(), Box<dyn Error>> {
        self.write(&self.original)
    }

    /// As editors save: another file takes the place of the old one, never half written.
    fn write(&self, text: &str) -> Result<(), Box<dyn Error>> {
        let name = self.path.file_name().ok_or("the change names no file")?;
        let beside = self
            .path
            .with_file_name(format!(".{}.saving", name.to_string_lossy()));
        fs::write(&beside, text)?;
        fs::rename(&beside, &self.path)?;
        Ok(())
    }
}

impl Drop for Saved<'_> {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
