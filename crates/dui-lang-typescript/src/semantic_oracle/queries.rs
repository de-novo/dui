//! Plan one batch per resolved file, preserving request order within a file.
//! Never canonicalize through symlinks or require the queried file to exist.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

const LIMIT: usize = 2048;

pub(super) fn resolve(root: &Path, file: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for component in root.join(file).components() {
        match component {
            Component::ParentDir => {
                path.pop();
            }
            Component::CurDir => {}
            other => path.push(other),
        }
    }
    path
}

pub(super) fn refresh(root: &Path, changed: &[PathBuf], invalidate_all: bool) -> Value {
    if invalidate_all {
        json!({"invalidateAll":true})
    } else if changed.is_empty() {
        Value::Null
    } else {
        let files: Vec<_> = changed
            .iter()
            .map(|file| {
                resolve(root, &file.to_string_lossy())
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        json!({"changed":files})
    }
}

pub(super) struct Plan<'a> {
    batches: Vec<(PathBuf, Vec<&'a Value>)>,
}

impl<'a> Plan<'a> {
    pub(super) fn new(root: &Path, queries: &'a [Value]) -> Self {
        let mut files = BTreeMap::<PathBuf, Vec<&Value>>::new();
        for (file, query) in queries
            .iter()
            .filter_map(|row| {
                row.get("id")?.as_str()?;
                row.get("start")?.as_f64()?;
                row.get("end")?.as_f64()?;
                Some((row.get("file")?.as_str()?, row))
            })
            .take(LIMIT)
        {
            files.entry(resolve(root, file)).or_default().push(query);
        }
        let mut batches: Vec<_> = files.into_iter().collect();
        // Array.sort on Map entries compared UTF-16 strings, including the
        // comma between path and rows (significant for path prefixes).
        batches.sort_by_cached_key(|(file, rows)| {
            let mut key = file.to_string_lossy().into_owned();
            for _ in rows {
                key.push_str(",[object Object]");
            }
            key.encode_utf16().collect::<Vec<_>>()
        });
        Self { batches }
    }

    pub(super) fn request(&self) -> Vec<Value> {
        self.batches
            .iter()
            .map(|(file, rows)| {
                let ranges: Vec<_> = rows
                    .iter()
                    .map(|row| {
                        json!({
                            "start":row["start"], "end":row["end"], "name":row["name"],
                            "prop":row["slotKind"] == "prop",
                        })
                    })
                    .collect();
                json!({"file":file.to_string_lossy(), "ranges":ranges})
            })
            .collect()
    }

    pub(super) fn apply(self, response: &mut Value) -> Result<(), String> {
        let answers = response
            .get_mut("inputTypes")
            .and_then(Value::as_array_mut)
            .ok_or("compiler query response missing inputTypes")?;
        let expected: usize = self.batches.iter().map(|(_, rows)| rows.len()).sum();
        if answers.len() != expected {
            return Err(format!(
                "compiler returned {} answers for {expected} queries",
                answers.len()
            ));
        }
        let queries = self.batches.into_iter().flat_map(|(_, rows)| rows);
        for (answer, query) in answers.iter_mut().zip(queries) {
            let mut row = query.clone();
            let checked = answer.get("type").is_some_and(Value::is_string);
            row["targetIdentifier"] = json!(answer["targetIdentifier"] == true);
            if checked {
                row["type"] = answer["type"].take();
                row["shape"] = answer["shape"].take();
                row["evidence"] = json!("checked");
            } else {
                row["type"] = json!("unknown");
                row["shape"] = json!({"kind":"unknown"});
                row["evidence"] = json!("unavailable");
            }
            *answer = row;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_refresh_supersedes_changes_and_no_change_reuses_the_snapshot() {
        let root = Path::new("app");
        let changed = [PathBuf::from("src/../file.ts"), PathBuf::from("file.ts")];
        assert_eq!(refresh(root, &[], false), Value::Null);
        assert_eq!(refresh(root, &changed, true), json!({"invalidateAll":true}));
        assert_eq!(
            refresh(root, &changed, false),
            json!({"changed":[root.join("file.ts"),root.join("file.ts")]})
        );
    }
}
