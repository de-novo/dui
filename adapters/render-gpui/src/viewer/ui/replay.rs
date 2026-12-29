//! A replay uses the map's existing selection, Inspect sheet and tab order.
use super::{Action, Palette, Viewer, heading};
use crate::viewer::archive::Replay;
use dui_core::state_machine::recorded::delivery::Source;
use dui_core::state_machine::viewer::{GapKind, SampleOrigin, SourceProof};
use gpui::{prelude::*, *};

fn fact(label: &'static str, value: String, p: &Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(heading(label, p.secondary))
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(p.text))
                .child(value),
        )
}

impl Viewer {
    pub(super) fn replay_details(
        &self,
        mut body: Stateful<Div>,
        replay: &Replay,
        i: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let graph = &replay.graph;
        let current = &graph.configurations[i];
        let one_path = graph
            .configurations
            .iter()
            .all(|v| v.id.replay == current.id.replay);
        let mut steps = div().flex().flex_wrap().flex_none().gap(px(5.));
        for (index, visit) in graph.configurations.iter().enumerate() {
            steps = steps.child(self.pill(
                ("visit", index),
                if one_path {
                    format!("Visit {}", visit.id.visit)
                } else {
                    format!("{} · {}", visit.id.replay, visit.id.visit)
                },
                i == index,
                Action::SelectScreen(index),
                cx,
            ));
        }
        body = body.child(heading("Recorded visits", p.text)).child(steps);
        let edge = graph.transitions.iter().find(|edge| edge.to == current.id);
        if let Some(step) = edge {
            body = body.child(fact(
                "Transition",
                format!(
                    "{}   ·   Visit {} → {}",
                    step.action, step.from.visit, step.to.visit
                ),
                &p,
            ));
        } else {
            body = body.child(fact("Visit", "Initial screen".into(), &p));
        }
        let actions = &current.available_actions;
        body = body.child(fact(
            "Next actions",
            if actions.is_empty() {
                "None observed".into()
            } else {
                actions.join(", ")
            },
            &p,
        ));
        if let Some(Some(batch)) = replay.deliveries.get(i) {
            let mut lines = vec![format!(
                "{} ms · {} delivered · {} cancelled",
                batch.time_ms, batch.delivered, batch.cancelled
            )];
            if let Some(event) = &batch.last {
                let source = match event.task.source {
                    Source::Fetch => "Fetch",
                    Source::EventSource => "EventSource",
                    Source::WebSocket => "WebSocket",
                    Source::Timeout => "Timeout",
                    Source::Interval => "Interval",
                };
                lines.push(format!(
                    "Last delivery · {source} {} at {} ms",
                    event.task.channel, event.time_ms
                ));
            }
            if batch.queued != 0 || batch.unclaimed != 0 {
                lines.push(format!(
                    "{} queued · {} unclaimed",
                    batch.queued, batch.unclaimed
                ));
            }
            body = body.child(fact("Scheduled events", lines.join("\n"), &p));
        }
        let observations = current
            .regions
            .iter()
            .map(|s| {
                let path = s
                    .active_path
                    .as_ref()
                    .map(|path| path.join(" / "))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Unknown".into());
                format!("{} · {path}", s.region)
            })
            .collect::<Vec<_>>();
        if !observations.is_empty() {
            body = body.child(fact("Observed state", observations.join("\n"), &p));
        }

        if let Some(step) = edge {
            let guard = step.guard.as_deref().unwrap_or("Unknown");
            let effects = step
                .effects
                .as_ref()
                .map(|e| {
                    if e.is_empty() {
                        "None observed".into()
                    } else {
                        e.join(", ")
                    }
                })
                .unwrap_or_else(|| "Unknown".into());
            body = body.child(fact(
                "Guard and effects",
                format!("Guard · {guard}\nEffects · {effects}"),
                &p,
            ));
        }
        match &replay.source {
            SourceProof::Verified { location, .. } => {
                body = body.child(fact(
                    "Component source",
                    format!("{}:{}:{}", location.file, location.line, location.column),
                    &p,
                ));
                if let Some(line) = &replay.excerpt {
                    body = body.child(
                        self.pill(
                            "replay-source",
                            if replay.source_open {
                                "Hide source"
                            } else {
                                "Open source"
                            },
                            replay.source_open,
                            Action::ReplaySource,
                            cx,
                        )
                        .flex_none(),
                    );
                    if replay.source_open {
                        body = body.child(p.notice(12., line.clone()).flex_none());
                    }
                } else {
                    body=body.child(p.notice(12.,"Source text omitted. Record with --replay-source to include this line.".into()));
                }
            }
            SourceProof::Missing => {
                body = body.child(fact("Component source", "Missing source".into(), &p))
            }
            SourceProof::Stale => {
                body = body.child(fact(
                    "Component source",
                    "Source changed since mapping".into(),
                    &p,
                ))
            }
            SourceProof::Unsupported => {
                body = body.child(fact(
                    "Component source",
                    "Unsupported source location".into(),
                    &p,
                ))
            }
        }
        if let Some(step) = edge {
            let mut evidence = vec![format!("{} → {}", step.step, current.observation)];
            if let Some(sample) = &step.sample_ref {
                let origin = match step.sample_origin {
                    Some(SampleOrigin::Declared) => "Declared sample",
                    Some(SampleOrigin::Generated) => "Generated sample",
                    None => "Sample",
                };
                evidence.push(format!("{origin} · {sample}"));
            }
            for input in &step.inputs {
                evidence.push(format!("{} · {}", input.origin, input.sample));
            }
            let observed = match (step.markup_changed, step.available_actions_changed) {
                (true, true) => "Markup and available actions changed",
                (false, true) => "Available actions changed",
                (true, false) => "Markup changed",
                (false, false) => "Markup and available actions unchanged",
            };
            evidence.push(observed.into());
            body = body.child(fact("Recorded evidence", evidence.join("\n"), &p));
        } else {
            body = body.child(fact("Recorded evidence", current.observation.clone(), &p));
        }
        for pending in graph.gaps.iter().filter(|gap| gap.at == current.id) {
            body = body.child(fact(
                match pending.kind {
                    GapKind::Unvisited => "Unvisited",
                    GapKind::Disabled => "Blocked · disabled",
                    GapKind::Failed => "Failed",
                    GapKind::MissingResponse => "Blocked · missing response",
                },
                if pending.kind == GapKind::Failed {
                    format!("{} · {}", pending.action, pending.reason)
                } else {
                    pending.action.clone()
                },
                &p,
            ));
        }
        for gap in graph.unresolved.iter().filter(|gap| gap.at == current.id) {
            body = body.child(fact("Unresolved", gap.reason.clone(), &p));
        }
        for (label, branches) in [("Failed", &graph.failed), ("Unvisited", &graph.unvisited)] {
            let choices = branches
                .iter()
                .filter(|b| b.at == current.id)
                .map(|b| format!("{} · {}", b.label(), b.reason))
                .collect::<Vec<_>>();
            if !choices.is_empty() {
                body = body.child(fact(label, choices.join("\n"), &p));
            }
        }
        if !graph.candidates.is_empty() {
            let declared = graph
                .candidates
                .iter()
                .map(|item| format!("{} · {}", item.description, item.origin))
                .collect::<Vec<_>>();
            body = body.child(fact("Source candidates", declared.join("\n"), &p));
        }
        body.child(fact(
            "Recorded revision",
            graph.revision.chars().take(12).collect(),
            &p,
        ))
    }
}
