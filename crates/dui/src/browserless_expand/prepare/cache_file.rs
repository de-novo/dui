//! Owns the small files under `~/.dui/cache` that one execution leaves for the next. They only save
//! work: whoever reads one checks it, and a file that cannot be read or written costs that work.

use super::super::hashing::sha256_hex;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{fs, path::PathBuf};

/// The place of the entry for `key` in `folder`.
pub(super) fn place(folder: &str, key: &Value) -> Option<PathBuf> {
    let name = sha256_hex(&serde_json::to_vec(key).ok()?);
    Some(
        PathBuf::from(std::env::var_os("HOME")?)
            .join(".dui/cache")
            .join(folder)
            .join(format!("{name}.json")),
    )
}

pub(super) fn read<T: DeserializeOwned>(place: &PathBuf) -> Option<T> {
    serde_json::from_slice(&fs::read(place).ok()?).ok()
}

pub(super) fn write(place: &PathBuf, entry: &impl Serialize) {
    let (Some(folder), Ok(bytes)) = (place.parent(), serde_json::to_vec(entry)) else {
        return;
    };
    let temporary = place.with_extension(format!("tmp-{}", std::process::id()));
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&temporary, bytes))
        .and_then(|()| fs::rename(&temporary, place))
        .unwrap_or_default();
}

pub(super) fn remove(place: &PathBuf) {
    fs::remove_file(place).unwrap_or_default();
}
