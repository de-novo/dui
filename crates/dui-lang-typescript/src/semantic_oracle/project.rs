//! A snapshot can be reused only in the absence of a refresh. The host knows
//! whether an earlier queued open actually produced a live snapshot.
use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Project {
    extra: BTreeSet<String>,
    /// Whether a snapshot takes the changes itself.
    pub(super) snapshots: bool,
}

impl Project {
    pub(super) fn prepare(&self, request: &mut Value) -> Vec<String> {
        if !request["refresh"].is_null() {
            let changes = request["refresh"].take();
            request["update"] = if self.snapshots {
                json!({"fileNotifications":changes,"ensurePrograms":true})
            } else {
                json!({"fileChanges":changes})
            };
        }
        let paths = request["openFiles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|path| !self.extra.contains(*path))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !paths.is_empty() {
            request["openFiles"] = json!(paths);
        } else if let Some(object) = request.as_object_mut() {
            object.remove("openFiles");
        }
        paths
    }

    fn missing(paths: Vec<String>, membership: &Value) -> Result<Vec<String>, String> {
        let Some(rows) = membership
            .as_array()
            .filter(|rows| rows.len() == paths.len() && rows.iter().all(Value::is_boolean))
        else {
            return Err("compiler service returned invalid file membership".into());
        };
        Ok(paths
            .into_iter()
            .zip(rows)
            .filter_map(|(path, present)| (present == false).then_some(path))
            .collect())
    }
}

impl TypeScriptSemanticSession {
    pub(super) fn open_extra(
        &mut self,
        id: u64,
        paths: Vec<String>,
        raw: &Value,
        deadline: Instant,
    ) -> Result<(), String> {
        if paths.is_empty() || raw.get("error").is_some() {
            return Ok(());
        }
        let missing = Project::missing(paths, &raw["value"])?;
        if !missing.is_empty() {
            self.send(&json!({"op":"extra","id":id,"params":{"openFiles":missing}}))?;
            let reply = self.receive_response(id, deadline)?;
            if let Some(error) = reply["error"].as_str() {
                return Err(error.to_owned());
            }
            self.project.extra.extend(missing);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_successful_extra_opens_are_skipped_and_refresh_keeps_both_api_shapes() {
        let mut project = Project::default();
        let request = json!({"refresh":{"changed":["one"]},"openFiles":["one","two","two","old"]});
        project.extra.insert("old".into());
        let mut frame = request.clone();
        let paths = project.prepare(&mut frame);
        assert_eq!(frame["update"], json!({"fileChanges":{"changed":["one"]}}));
        project.snapshots = true;
        let mut frame = request;
        assert_eq!(project.prepare(&mut frame), paths);
        assert_eq!(
            frame["update"],
            json!({"fileNotifications":{"changed":["one"]},"ensurePrograms":true})
        );
        assert!(Project::missing(paths.clone(), &json!([false])).is_err());
        assert_eq!(
            Project::missing(paths, &json!([true, false, false])).expect("membership"),
            ["two", "two"]
        );
        let mut reuse = json!({"refresh":null});
        assert!(project.prepare(&mut reuse).is_empty());
        assert!(reuse.get("update").is_none());
    }
}
