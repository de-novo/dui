//! The report about the viewer that its page or test reads after each paint.

use super::{
    Rect, Viewer,
    archive::Card,
    evidence::ReviewComment,
    live,
    paint::{Painted, find},
};
use gpui::Window;
use serde_json::{Value, json};

impl Viewer {
    /// The desktop snapshot waits for the chosen visit's own frame.
    pub fn replay_selection(&self) -> Option<Value> {
        let replay = self.archive.replay.as_ref()?;
        let mut state = self.selection()?;
        state["visit"] = json!(replay.graph.configurations.get(self.selected?)?);
        state["deliveries"] = json!(replay.deliveries.get(self.selected?)?);
        state["revision"] = json!(replay.graph.revision);
        state["sourceOpen"] = json!(replay.source_open);
        Some(state)
    }

    fn selection(&self) -> Option<serde_json::Value> {
        let card = &self.archive.cards[self.selected?];
        let mut source = self.comment_source.clone().or_else(|| self.source_of(card));
        let mut text = String::new();
        if let Ok(frame) = &card.frame {
            let root = &frame.layout.tree.root;
            let node = self
                .node
                .as_ref()
                .and_then(|id| find(root, id))
                .unwrap_or(root);
            if self.comment_source.is_none()
                && let Some(loc) = frame
                    .context
                    .nodes
                    .get(&node.id)
                    .and_then(|n| super::archive::location(&n["location"]))
            {
                source = Some(loc);
            }
            for fragment in node.text_lines.iter().filter(|f| !f.list_marker) {
                text.push_str(&fragment.text);
            }
        }
        if let Some(replay) = &self.archive.replay {
            use dui_core::state_machine::viewer::SourceProof;
            source = match &replay.source {
                SourceProof::Verified { location, .. } => Some(format!(
                    "{}:{}:{}",
                    location.file, location.line, location.column
                )),
                SourceProof::Missing | SourceProof::Unsupported | SourceProof::Stale => None,
            };
        }
        Some(json!({
            "name": card.name,
            "route": card.route,
            "source": source,
            "text": text,
            "error": card.frame.as_ref().err(),
            "waiting": card.waits,
            "state": card.active_state_label(),
            "overlay": card.active_overlay_name()
        }))
    }

    pub(super) fn status_report(
        &self,
        painted: &Painted,
        selected: Option<Rect>,
        window: &Window,
    ) -> Value {
        let probe = self
            .archive
            .cards
            .iter()
            .find_map(|card| card.frame.as_ref().ok())
            .map(|f| &f.layout);
        let selected_card = self.selected.map(|i| &self.archive.cards[i]);
        let screen_comments = selected_card
            .map(|c| self.archive.comments.for_route(&c.route))
            .unwrap_or_default();
        let truncation = selected_card
            .and_then(|c| c.state_truncation.as_ref())
            .or(self.archive.source_inputs_truncation.as_ref());
        let mut status = json!({
            "selection": self.selection(),
            "probeMissing": probe.map(|p| p.probe_missing),
            "missingByProbe": probe.map(|p| &p.missing_by_probe),
            "ready": self.error.is_none() && self.loading_project.is_none() && self.pending_state.is_none(),
            "loading": self.loading_project.is_some() || self.pending_state.is_some(),
            "error": self.error,
            "renderer": "gpui",
            "layoutMode": "shared",
            "width": f32::from(window.viewport_size().width),
            "height": f32::from(window.viewport_size().height),
            "cards": self.archive.cards.len(),
            "painted": painted.screens,
            "visible": self.shown().count(),
            "edges": self.archive.edges.len(),
            "unresolved": painted.unresolved,
            "unrenderable": painted.unrenderable,
            "theme": self.env.color_scheme,
            "viewport": [self.env.width, self.env.height],
            "zoom": self.camera.zoom,
            "pan": [f32::from(self.camera.origin.x), f32::from(self.camera.origin.y)],
            "selected": self.selected,
            "selectedBounds": selected.map(|r| [f32::from(r.origin.x), f32::from(r.origin.y), f32::from(r.size.width), f32::from(r.size.height)]),
            "node": self.node,
            "filter": self.filter,
            "slots": selected_card.map(|c| c.choices.iter().map(|s| &s.current).collect::<Vec<_>>()),
            "projects": self.project_entries(),
            "activeProject": self.projects[self.active_project].entry.key,
            "tab": self.tab.as_str(),
            "state": selected_card.and_then(|c| c.active_state_label()),
            "states": selected_card.map(|c| c.states.iter().map(|s| &s.id).collect::<Vec<_>>()),
            "stateBudgetTruncated": truncation.is_some(),
            "omittedStateCount": truncation.map_or(0, |t| t.omitted_count),
            "overlay": selected_card.and_then(|c| c.active_overlay_name()),
            "overlays": selected_card.map(|c| c.overlays.iter().map(|o| &o.name).collect::<Vec<_>>()),
            "hasDiff": self.archive.diff.is_some(),
            "diffSummary": self.diff_summary(),
            "commentCount": self.archive.comments.len(),
            "openComments": self.archive.comments.open_count(),
            "screenComments": screen_comments.len(),
            "screenThreads": screen_comments.iter().copied().map(thread).collect::<Vec<_>>(),
            "writableComments": self.writable_comments(),
        });
        if let Some(obj) = status.as_object_mut() {
            obj.insert("railCompact".into(), json!(self.compact(window)));
            obj.insert("railWidth".into(), json!(self.rail_width(window)));
            obj.insert("inspectorOpen".into(), json!(self.inspecting()));
            obj.insert("slotDetails".into(), json!(selected_card.map(slot_details)));
            obj.insert("lists".into(), json!(selected_card.map(list_details)));
            let sets = self.selected.map(|i| self.saved_value_sets(i));
            obj.insert("savedValueSets".into(), json!(sets));
            let active = self.selected.and_then(|i| self.active_value_set(i));
            obj.insert("activeValueSet".into(), json!(active));
            obj.insert("links".into(), self.link_report());
            obj.insert("live".into(), self.live_report());
            let note = self.routes_note().as_ref().map(live::RoutesNote::text);
            obj.insert("routesNote".into(), json!(note));
            let entry = &self.projects[self.active_project].entry;
            if self.all_reports && entry.follows_server && !entry.built_execution {
                obj.insert("mapPlaces".into(), self.map_places());
                obj.insert("mapFrames".into(), self.map_frames());
                obj.insert("mapLinks".into(), self.map_links());
                obj.insert("selectedLines".into(), json!(self.selected_lines()));
            }
            let in_view = self.archive.in_view().iter();
            let in_view: Vec<_> = in_view.map(|&i| self.archive.cards[i].id()).collect();
            obj.insert("inView".into(), json!(in_view));
            obj.insert(
                "pendingCard".into(),
                json!(painted.pending_card.map(|i| &self.archive.cards[i].route)),
            );
            // Screens that do not show their exact picture yet.
            obj.insert("inexact".into(), json!(painted.pace.inexact()));
            // Those of them that show nothing but their canvas.
            obj.insert("blank".into(), json!(painted.pace.blank()));
            obj.insert("waiting".into(), json!(painted.waiting));
            obj.insert("reported".into(), json!(painted.reported));
            // A count alone cannot distinguish a known substitution from
            // a new paint failure. Never copy a large style value into status.
            if let Some(issue) = painted
                .first_unsupported
                .as_ref()
                .and_then(|report| report.unrenderable.first())
                && issue.property.len() + issue.text.len() + issue.reason.len() <= 512
            {
                obj.insert("firstUnrenderable".into(), json!(issue));
            }
            if let Some(replay) = &self.archive.replay {
                obj.insert("replay".into(),json!({
                    "revision": replay.graph.revision,
                    "selection": self.selected.map(|i|&replay.graph.configurations[i]),
                    "deliveries": self.selected.and_then(|i| replay.deliveries.get(i)),
                    "transitions": replay.graph.transitions.len(), "sourceOpen": replay.source_open,
                    "source": replay.source,
                }));
            }
            obj.insert("memory".into(), json!(crate::memory::held()));
        }
        status
    }

    /// Full diagnostics only. A previous picture can outlive a viewport
    /// switch. Record what was actually laid out alongside the requested size.
    fn map_frames(&self) -> Value {
        let frames = self.shown().filter_map(|(_, index)| {
            let card = &self.archive.cards[index];
            let frame = card.frame.as_ref().ok()?;
            let viewport = &frame.layout.tree.viewport;
            Some((
                card.id().to_owned(),
                json!([viewport.width, viewport.height]),
            ))
        });
        Value::Object(frames.collect())
    }

    fn map_links(&self) -> Value {
        let cards = &self.archive.cards;
        self.archive
            .edges
            .iter()
            .map(|&(from, to)| json!([cards[from].id(), cards[to].id()]))
            .collect()
    }

    /// Short excerpt of the selected frame's laid-out text. The root of
    /// a document can have no text fragments of its own.
    fn selected_lines(&self) -> Option<String> {
        let frame = self.archive.cards[self.selected?].frame.as_ref().ok()?;
        let mut stack = vec![&frame.layout.tree.root];
        let mut lines = String::new();
        let mut remaining = 2048;
        while let Some(node) = stack.pop() {
            for fragment in node.text_lines.iter().filter(|line| !line.list_marker) {
                for ch in fragment.text.chars().chain(std::iter::once(' ')) {
                    if remaining == 0 {
                        return Some(lines);
                    }
                    lines.push(ch);
                    remaining -= 1;
                }
            }
            stack.extend(node.children.iter().rev());
        }
        Some(lines)
    }

    fn project_entries(&self) -> Vec<Value> {
        self.projects
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                json!({
                    "key": p.entry.key,
                    "name": p.entry.name,
                    "active": idx == self.active_project
                })
            })
            .collect()
    }

    fn diff_summary(&self) -> Option<Value> {
        self.archive.diff.as_ref().map(|d| {
            json!({
                "totalChanged": d.summary.total_changed,
                "changed": d.summary.changed,
                "unchanged": d.summary.unchanged,
                "added": d.summary.added,
                "removed": d.summary.removed,
                "screensAffected": d.summary.screens_affected
            })
        })
    }

    fn saved_value_sets(&self, i: usize) -> Vec<Value> {
        let card = &self.archive.cards[i];
        self.screen_value_sets(i)
            .iter()
            .map(|set| {
                json!({
                    "id": set.id,
                    "name": set.name,
                    "active": card.matches_value_set(set),
                    "state": set.state,
                    "overlay": set.overlay,
                    "slots": set.slots,
                    "listCounts": set.list_counts,
                })
            })
            .collect::<Vec<_>>()
    }

    fn active_value_set(&self, i: usize) -> Option<String> {
        let card = &self.archive.cards[i];
        self.screen_value_sets(i)
            .iter()
            .find(|set| card.matches_value_set(set))
            .map(|set| set.id.clone())
    }
}

/// A comment thread. Native comment controls resolve or reopen it by its id.
fn thread(c: &ReviewComment) -> Value {
    json!({
        "id": c.id,
        "author": c.author,
        "body": c.body,
        "status": c.status.label(),
    })
}

fn slot_details(c: &Card) -> Vec<Value> {
    c.choices
        .iter()
        .map(|choice| {
            json!({
                "id": choice.id,
                "name": choice.name,
                "kind": choice.kind.as_str(),
                "current": choice.current,
                "values": choice.values(),
            })
        })
        .collect::<Vec<_>>()
}

fn list_details(c: &Card) -> Vec<Value> {
    c.lists
        .iter()
        .map(|list| {
            json!({
                "id": list.id,
                "name": list.name,
                "count": list.count.label(),
                "itemCount": list.item_count(c.states.get(c.active_state)),
                "userOverride": list.user_override,
                "schemaKnown": list.schema_known,
            })
        })
        .collect::<Vec<_>>()
}
