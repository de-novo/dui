//! Digests, JSON files and the few path rules every command shares.
use crate::Result;
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

pub(crate) fn hex(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn is_digest(value: &str) -> bool {
    is_hex(value, 64)
}

pub(crate) fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()).into())
}

pub(crate) fn digest(path: &Path) -> Result<String> {
    Ok(hex(read(path)?))
}

pub(crate) fn json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&read(path)?)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

pub(crate) fn pretty(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

/// Writes a whole number without a fraction, as JavaScript does: `16`, not `16.0`. Some readers
/// show a number as it is written.
struct Whole;
impl serde_json::ser::Formatter for Whole {
    fn write_f64<W: io::Write + ?Sized>(&mut self, out: &mut W, value: f64) -> io::Result<()> {
        if value == 0.0 {
            out.write_all(b"0")
        } else if value.fract() == 0.0 && value.abs() < 1e21 {
            write!(out, "{value:.0}")
        } else {
            serde_json::ser::CompactFormatter.write_f64(out, value)
        }
    }
}

/// The bytes of a published JSON file.
pub(crate) fn compact(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes, Whole,
    ))?;
    Ok(bytes)
}

/// A regular file, never a link to one.
pub(crate) fn is_plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|info| info.is_file())
}

pub(crate) fn remove(path: &Path) -> Result {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {error}", path.display()).into())
        }
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Copies a tree with the links it contains resolved, as an application copy needs its bytes.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The width and height in a PNG header.
pub(crate) fn png_size(bytes: &[u8]) -> Option<[u32; 2]> {
    let header = bytes.get(..24)?;
    let side = |at: usize| {
        header
            .get(at..at + 4)?
            .try_into()
            .ok()
            .map(u32::from_be_bytes)
    };
    header
        .starts_with(b"\x89PNG\r\n\x1a\n")
        .then_some([side(16)?, side(20)?])
}
