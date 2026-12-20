use serde_json::Value;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiffKind {
    Added,
    Changed,
    Removed,
}

impl DiffKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Changed => "changed",
            Self::Removed => "removed",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "added" => Some(Self::Added),
            "changed" => Some(Self::Changed),
            "removed" => Some(Self::Removed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenderChange {
    pub kind: String,
    pub id: String,
    pub tag: String,
    pub summary: String,
    pub before_text: Option<String>,
    pub after_text: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellDiff {
    pub kind: DiffKind,
    pub path: String,
    pub state: String,
    pub width: u32,
    pub locale: Option<String>,
    pub status_from: Option<String>,
    pub status_to: Option<String>,
    pub changed_files: Vec<String>,
    pub diff_pixels: Option<u64>,
    pub diff_ratio: Option<f64>,
    pub render_changes: Vec<RenderChange>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScreenDiff {
    pub path: String,
    pub cells: Vec<CellDiff>,
}

impl ScreenDiff {
    pub fn primary_kind(&self) -> Option<DiffKind> {
        if self.cells.iter().any(|c| c.kind == DiffKind::Changed) {
            Some(DiffKind::Changed)
        } else if self.cells.iter().any(|c| c.kind == DiffKind::Added) {
            Some(DiffKind::Added)
        } else if self.cells.iter().any(|c| c.kind == DiffKind::Removed) {
            Some(DiffKind::Removed)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DiffSummary {
    pub total_changed: usize,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub screens_affected: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffReport {
    pub before_run: String,
    pub after_run: String,
    pub summary: DiffSummary,
    pub screens: Vec<ScreenDiff>,
}

impl DiffReport {
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Self::from_value(&value)
    }

    pub fn from_value(raw: &Value) -> Result<Self, String> {
        let summary_val = raw
            .get("summary")
            .and_then(Value::as_object)
            .ok_or("Invalid diff: missing summary")?;
        let raw_screens = raw
            .get("screens")
            .and_then(Value::as_array)
            .ok_or("Invalid diff: missing screens")?;
        let num = |obj: &serde_json::Map<String, Value>, k: &str| {
            obj.get(k).and_then(Value::as_u64).unwrap_or(0) as usize
        };
        let summary = DiffSummary {
            total_changed: num(summary_val, "totalChanged"),
            added: num(summary_val, "added"),
            removed: num(summary_val, "removed"),
            changed: num(summary_val, "changed"),
            unchanged: num(summary_val, "unchanged"),
            screens_affected: num(summary_val, "screensAffected"),
        };
        let mut screens = Vec::new();
        for screen in raw_screens {
            let Some(cells_arr) = screen.get("cells").and_then(Value::as_array) else {
                continue;
            };
            let screen_path = screen
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("/")
                .to_owned();
            let mut cells = Vec::new();
            for cell in cells_arr {
                let Some(kind) = cell
                    .get("kind")
                    .and_then(Value::as_str)
                    .and_then(DiffKind::parse)
                else {
                    continue;
                };
                let status_from = cell
                    .get("statusChange")
                    .and_then(|s| s.get("from"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let status_to = cell
                    .get("statusChange")
                    .and_then(|s| s.get("to"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let changed_files = cell
                    .get("changedFiles")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let diff_pixels = cell
                    .get("pixelDiff")
                    .and_then(|p| p.get("diffPixels"))
                    .and_then(Value::as_u64);
                let diff_ratio = cell
                    .get("pixelDiff")
                    .and_then(|p| p.get("diffRatio"))
                    .and_then(Value::as_f64);
                let render_changes = cell
                    .get("renderDiff")
                    .and_then(|rd| rd.get("changes"))
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|item| {
                                Some(RenderChange {
                                    kind: item.get("kind")?.as_str()?.to_owned(),
                                    id: item.get("id")?.as_str()?.to_owned(),
                                    tag: item.get("tag")?.as_str()?.to_owned(),
                                    summary: item.get("summary")?.as_str()?.to_owned(),
                                    before_text: item
                                        .get("beforeText")
                                        .and_then(Value::as_str)
                                        .map(str::to_owned),
                                    after_text: item
                                        .get("afterText")
                                        .and_then(Value::as_str)
                                        .map(str::to_owned),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                cells.push(CellDiff {
                    kind,
                    path: cell
                        .get("path")
                        .and_then(Value::as_str)
                        .unwrap_or(&screen_path)
                        .to_owned(),
                    state: cell
                        .get("state")
                        .and_then(Value::as_str)
                        .unwrap_or("default")
                        .to_owned(),
                    width: cell.get("width").and_then(Value::as_u64).unwrap_or(0) as u32,
                    locale: cell
                        .get("locale")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    status_from,
                    status_to,
                    changed_files,
                    diff_pixels,
                    diff_ratio,
                    render_changes,
                });
            }
            screens.push(ScreenDiff {
                path: screen_path,
                cells,
            });
        }
        Ok(Self {
            before_run: raw
                .get("beforeRunKey")
                .and_then(Value::as_str)
                .unwrap_or("baseline")
                .to_owned(),
            after_run: raw
                .get("afterRunKey")
                .and_then(Value::as_str)
                .unwrap_or("current")
                .to_owned(),
            summary,
            screens,
        })
    }

    pub fn for_route(&self, route: &str) -> Option<&ScreenDiff> {
        self.screens.iter().find(|s| s.path == route)
    }

    pub fn kind_for_route(&self, route: &str) -> Option<DiffKind> {
        self.for_route(route).and_then(ScreenDiff::primary_kind)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommentStatus {
    Open,
    Resolved,
}

impl CommentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommentKind {
    Screen,
    State,
    Cell,
    Transition,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommentLocation {
    pub kind: CommentKind,
    pub path: Option<String>,
    pub state_id: Option<String>,
    pub width: Option<u32>,
    pub to: Option<String>,
    pub source: Option<String>,
}

impl CommentLocation {
    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        match self.kind {
            CommentKind::Transition => {
                if let (Some(from), Some(to)) = (self.path.as_deref(), self.to.as_deref()) {
                    parts.push(format!("{from} -> {to}"));
                } else if let Some(path) = self.path.as_deref() {
                    parts.push(path.to_owned());
                }
            }
            CommentKind::Screen | CommentKind::State | CommentKind::Cell => {
                if let Some(path) = self.path.as_deref() {
                    parts.push(path.to_owned());
                }
                if let Some(state) = self.state_id.as_deref() {
                    parts.push(format!("state:{state}"));
                }
                if let Some(width) = self.width {
                    parts.push(format!("{width}px"));
                }
            }
        }
        if let Some(source) = self.source.as_deref() {
            parts.push(source.to_owned());
        }
        if parts.is_empty() {
            "archive".into()
        } else {
            parts.join(" · ")
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewComment {
    pub id: String,
    pub author: String,
    pub body: String,
    pub status: CommentStatus,
    pub location: CommentLocation,
}

impl ReviewComment {
    pub fn matches_route(&self, route: &str) -> bool {
        self.location.path.as_deref() == Some(route)
            || (self.location.kind == CommentKind::Transition
                && self.location.to.as_deref() == Some(route))
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CommentList {
    pub comments: Vec<ReviewComment>,
}

impl CommentList {
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Self::from_value(&value)
    }

    pub fn from_value(raw: &Value) -> Result<Self, String> {
        let array = if let Some(arr) = raw.as_array() {
            arr
        } else if let Some(arr) = raw.get("comments").and_then(Value::as_array) {
            arr
        } else {
            return Err("Invalid comments payload: expected array or { comments: [...] }".into());
        };
        let mut comments = Vec::new();
        for item in array {
            let (Some(id), Some(author), Some(body), Some(status_str)) = (
                item.get("id").and_then(Value::as_str),
                item.get("author").and_then(Value::as_str),
                item.get("body").and_then(Value::as_str),
                item.get("status").and_then(Value::as_str),
            ) else {
                continue;
            };
            let status = match status_str {
                "open" => CommentStatus::Open,
                "resolved" => CommentStatus::Resolved,
                _ => continue,
            };
            let loc = item.get("location").unwrap_or(&Value::Null);
            let kind = match loc.get("kind").and_then(Value::as_str) {
                Some("state") => CommentKind::State,
                Some("cell") => CommentKind::Cell,
                Some("transition") => CommentKind::Transition,
                _ => CommentKind::Screen,
            };
            comments.push(ReviewComment {
                id: id.to_owned(),
                author: author.to_owned(),
                body: body.to_owned(),
                status,
                location: CommentLocation {
                    kind,
                    path: loc
                        .get("path")
                        .and_then(Value::as_str)
                        .or_else(|| item.get("path").and_then(Value::as_str))
                        .map(str::to_owned),
                    state_id: loc
                        .get("stateId")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    width: loc.get("width").and_then(Value::as_u64).map(|n| n as u32),
                    to: loc.get("to").and_then(Value::as_str).map(str::to_owned),
                    source: loc
                        .get("source")
                        .and_then(Value::as_str)
                        .or_else(|| item.get("source").and_then(Value::as_str))
                        .map(str::to_owned),
                },
            });
        }
        Ok(Self { comments })
    }

    pub fn len(&self) -> usize {
        self.comments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.comments.is_empty()
    }

    pub fn for_route(&self, route: &str) -> Vec<&ReviewComment> {
        self.comments
            .iter()
            .filter(|c| c.matches_route(route))
            .collect()
    }

    pub fn open_count(&self) -> usize {
        self.comments
            .iter()
            .filter(|c| c.status == CommentStatus::Open)
            .count()
    }

    pub fn resolved_count(&self) -> usize {
        self.comments.len().saturating_sub(self.open_count())
    }

    pub fn open_count_for_route(&self, route: &str) -> usize {
        self.comments
            .iter()
            .filter(|c| c.status == CommentStatus::Open && c.matches_route(route))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_diff_report_without_requesting_images() {
        let diff = DiffReport::parse(
            r#"{
              "beforeRunKey": "baseline",
              "afterRunKey": "current",
              "summary": { "totalChanged": 2, "added": 1, "removed": 0, "changed": 1, "unchanged": 1, "screensAffected": 2 },
              "screens": [
                {
                  "path": "/collection.html",
                  "cells": [{
                    "kind": "changed",
                    "path": "/collection.html",
                    "state": "default",
                    "width": 390,
                    "changedFiles": ["collection.html"],
                    "renderDiff": {
                      "added": 0, "removed": 0, "textChanged": 1, "layoutMoved": 0, "styleChanged": 0, "visualOnly": false,
                      "changes": [{
                        "kind": "text-changed", "id": "h1", "tag": "h1",
                        "beforeText": "Bay 1", "afterText": "Bay 2",
                        "summary": "Heading updated"
                      }]
                    }
                  }]
                }
              ]
            }"#,
        )
        .expect("diff");
        assert_eq!(diff.summary.total_changed, 2);
        assert_eq!(
            diff.kind_for_route("/collection.html"),
            Some(DiffKind::Changed)
        );
        assert_eq!(diff.kind_for_route("/missing"), None);
        let screen = diff.for_route("/collection.html").expect("screen diff");
        assert_eq!(screen.cells[0].render_changes.len(), 1);
        assert_eq!(
            screen.cells[0].render_changes[0].after_text.as_deref(),
            Some("Bay 2")
        );
    }

    #[test]
    fn parses_comments_and_formats_copyable_locations() {
        let list = CommentList::parse(
            r#"{
              "comments": [
                {
                  "id": "c1",
                  "author": "reviewer",
                  "body": "Check mobile button spacing",
                  "status": "open",
                  "location": { "kind": "cell", "path": "/orders", "stateId": "error", "width": 390, "source": "App.tsx:24:7" }
                },
                {
                  "id": "c2",
                  "author": "designer",
                  "body": "Transition verified",
                  "status": "resolved",
                  "location": { "kind": "transition", "path": "/", "to": "/collection.html" }
                }
              ]
            }"#,
        )
        .expect("comments");
        assert_eq!(list.open_count(), 1);
        assert_eq!(list.resolved_count(), 1);
        assert_eq!(list.open_count_for_route("/orders"), 1);
        assert_eq!(list.for_route("/collection.html").len(), 1);
        assert_eq!(
            list.comments[0].location.display(),
            "/orders · state:error · 390px · App.tsx:24:7"
        );
        assert_eq!(list.comments[1].location.display(), "/ -> /collection.html");
    }

    #[test]
    fn handles_empty_and_malformed_diff_and_comments_honestly() {
        assert!(DiffReport::parse("{}").is_err());
        assert!(DiffReport::parse("not json").is_err());
        assert!(CommentList::parse("{}").is_err());
        let empty = CommentList::parse(r#"{"comments":[]}"#).expect("empty comments");
        assert!(empty.is_empty());
        assert_eq!(empty.open_count(), 0);
        assert_eq!(empty.resolved_count(), 0);
        assert!(empty.for_route("/orders").is_empty());
    }
}
