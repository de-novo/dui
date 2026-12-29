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
    pub(super) batches: Vec<(PathBuf, Vec<&'a Value>)>,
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

use super::{binding::*, regions::Positions};
use std::collections::BTreeSet;

// Buffer.subarray truncates numbers and counts negative indices from the end.
fn index(value: &Value, len: usize) -> usize {
    let offset = value.as_f64().unwrap_or_default().trunc();
    if offset < 0.0 {
        len.saturating_sub((-offset) as usize)
    } else {
        (offset as usize).min(len)
    }
}
struct Identifier(BTreeMap<char, (bool, bool)>);
impl Identifier {
    fn new(api: &Api<'_>, ranges: &[std::borrow::Cow<'_, str>]) -> Self {
        let chars: BTreeSet<_> = ranges
            .iter()
            .flat_map(|r| r.chars())
            .filter(|c| !c.is_ascii())
            .collect();
        if chars.is_empty() {
            return Self(BTreeMap::new());
        }
        // Use the project's JS runtime Unicode version for ID_Start/ID_Continue.
        let flags = api.call("unicode", 0, json!({"args":chars}));
        Self(
            chars
                .into_iter()
                .enumerate()
                .map(|(i, c)| (c, (flags[i][0] == true, flags[i][1] == true)))
                .collect(),
        )
    }
    fn part(&self, c: char) -> bool {
        c == '$' || c == '_' || c.is_ascii_alphanumeric() || self.0.get(&c).is_some_and(|f| f.1)
    }
    fn direct(&self, range: &str) -> bool {
        let mut chars = range.chars();
        chars.next().is_some_and(|c| {
            c == '$' || c.is_ascii_alphabetic() || self.0.get(&c).is_some_and(|f| f.0)
        }) && chars.all(|c| self.part(c))
    }
    fn offset(&self, range: &str, needle: &str) -> Option<usize> {
        if needle.is_empty() {
            return None;
        }
        let mut start = 0;
        while let Some(at) = range[start..].find(needle).map(|n| n + start) {
            // codePointAt(at - 1) sees just a low surrogate after astral characters.
            let before = range[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.len_utf16() == 1 && self.part(c));
            let after = range[at + needle.len()..]
                .chars()
                .next()
                .is_some_and(|c| self.part(c));
            if !before && !after {
                return Some(at);
            }
            start = at + needle.chars().next()?.len_utf8();
        }
        None
    }
}

impl Plan<'_> {
    pub fn query(&self, api: &Api<'_>) -> Vec<Value> {
        let mut results = Vec::new();
        for (file, rows) in &self.batches {
            let Some(data) = file.is_file().then(|| std::fs::read(file).ok()).flatten() else {
                results.resize(results.len() + rows.len(), Value::Null);
                continue;
            };
            let map = Positions::new(&String::from_utf8_lossy(&data), &[]);
            let ranges: Vec<_> = rows
                .iter()
                .map(|q| {
                    let start = index(&q["start"], data.len());
                    let end = index(&q["end"], data.len()).max(start);
                    String::from_utf8_lossy(&data[start..end])
                })
                .collect();
            let ids = Identifier::new(api, &ranges);
            let mut positions = Vec::new();
            let mut direct = Vec::new();
            for (q, range) in rows.iter().zip(ranges) {
                let offset = ids.offset(&range, name(&q["name"]));
                direct.push(offset.is_some() || (!q["name"].is_string() && ids.direct(&range)));
                positions.push(map.position(
                    q["start"].as_f64().unwrap_or_default() + offset.unwrap_or_default() as f64,
                ));
            }
            let path = file.to_string_lossy();
            let types = api
                .try_call("positions", 0, json!({"path":path,"args":positions}))
                .unwrap_or_else(|_| {
                    Value::Array(
                        positions
                            .iter()
                            .map(|pos| {
                                api.try_call("atPosition", 0, json!({"path":path,"arg":pos}))
                                    .unwrap_or(Value::Null)
                            })
                            .collect(),
                    )
                });
            for (i, q) in rows.iter().enumerate() {
                let mut t = id(&types[i]);
                if !direct[i]
                    && q["slotKind"] == "prop"
                    && !name(&q["name"]).is_empty()
                    && api.has(&api.type_info(t), "Object")
                {
                    let props = api.get("properties", t);
                    if let Some(p) = list(&props).iter().find(|p| p["name"] == q["name"]) {
                        let property = id(&api.optional("ofSymbol", id(&p["ref"])));
                        if property != 0 {
                            t = property;
                        }
                    }
                }
                let mut answer = json!({"targetIdentifier":direct[i]});
                if t != 0 {
                    answer["type"] = api.get("typeText", t);
                    answer["shape"] = api.shape(t, 0, &[]);
                }
                results.push(answer);
            }
        }
        results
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

#[cfg(test)]
mod identifier_tests {
    use super::*;
    #[test]
    fn name_ranges_follow_js_identifier_and_byte_offset_rules() {
        let ids = Identifier(BTreeMap::from([
            ('한', (true, true)),
            ('🦀', (false, false)),
        ]));
        assert_eq!(
            ids.offset("한name _name name2 $name 🦀name", "name"),
            Some("한name _name name2 $name 🦀".len())
        );
        assert!(ids.direct("$한_a"));
        assert!(!ids.direct("_private"));
        assert_eq!(index(&json!(-2.8), 7), 5);
        assert_eq!(index(&json!(-0.5), 7), 0);
        assert_eq!(index(&json!(22), 7), 7);
    }
}
