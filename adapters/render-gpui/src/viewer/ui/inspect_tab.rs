//! The states, values and styles of a screen or one of its elements.

use super::{
    Palette, heading,
    issue_lines::{Known, Line, Tone, counted, issue_lines},
};
use crate::{
    LengthValue, RValue,
    viewer::{
        Action, Viewer,
        archive::{Card, Choice, Frame, ListControl, MockedData, SourceInputTruncation, location},
        paint::find,
        value_sets::{ListCount, SavedValueSet},
    },
};
use gpui::{prelude::*, *};

fn style_value(value: &RValue) -> String {
    match value {
        RValue::Length(LengthValue::Px(n)) => format!("{n}px"),
        RValue::Length(LengthValue::Fraction(n)) => format!("{}%", n * 100.),
        RValue::Calculation(calculation) => format!("{calculation:?}"),
        RValue::Number(n) => n.to_string(),
        RValue::Color(n) => format!("#{n:08x}"),
        RValue::Keyword(s) => s.clone(),
        RValue::TextShadows(layers) if layers.is_empty() => "none".into(),
        RValue::TextShadows(layers) => layers
            .iter()
            .rev()
            .map(|layer| {
                let color = layer
                    .color
                    .map_or_else(|| "currentColor".to_owned(), |c| format!("#{c:08x}"));
                format!("{}px {}px {}px {color}", layer.x, layer.y, layer.blur)
            })
            .collect::<Vec<_>>()
            .join(", "),
        RValue::Tracks(v)
        | RValue::Transforms(v)
        | RValue::Position(v)
        | RValue::Image(v)
        | RValue::FillLayers(v)
        | RValue::NineSlice(v) => v.to_string(),
    }
}

/// The notice of the states that did not fit the budget.
fn truncation_notice(truncation: &SourceInputTruncation) -> String {
    let preview: Vec<&str> = truncation
        .omitted
        .iter()
        .take(4)
        .map(|entry| entry.state.as_str())
        .collect();
    let mut notice = format!(
        "State budget truncated · {} variant{} omitted",
        truncation.omitted_count,
        if truncation.omitted_count == 1 {
            ""
        } else {
            "s"
        },
    );
    if !preview.is_empty() {
        notice.push_str(&format!(" ({}", preview.join(", ")));
        let extra = truncation.omitted_count.saturating_sub(preview.len());
        if extra > 0 {
            notice.push_str(&format!(", +{extra} more"));
        }
        notice.push(')');
    }
    notice
}

/// Lists the mocked data of a screen with the origin of each value.
fn mocked_section(data: &[MockedData], p: &Palette) -> Option<Div> {
    let row = |entry: &MockedData| {
        p.notice(11., entry.what.clone())
            .child(div().child(format!("from: {}", entry.from)))
    };
    (!data.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(heading("Mock data", p.secondary))
            .children(data.iter().map(row))
    })
}

/// Lists what the execution noted beside the picture, such as the errors that the page went on after.
fn notes_section(title: &'static str, notes: &[&str], p: &Palette) -> Option<Div> {
    let rows = notes.iter().map(|note| p.notice(11., (*note).to_owned()));
    (!notes.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(heading(title, p.secondary))
            .children(rows)
    })
}

impl Viewer {
    pub(super) fn inspect_body(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
        i: usize,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let mut body = div()
            .id(("details", i))
            .track_scroll(&self.inspector_focus.borrow().scroll)
            .flex()
            .flex_col()
            .gap(px(if self.small(window) { 6. } else { 10. }))
            .p(px(14.))
            .overflow_y_scroll();
        if let Some(replay) = &self.archive.replay {
            body = self.replay_details(body, replay, i, cx);
            return match &card.frame {
                Ok(frame) => self.node_details(body, card, frame),
                Err(message) => body.child(message.clone()),
            };
        }
        if let Some((title, reason)) = self.live_reason(card) {
            let reason: Vec<&str> = reason.iter().map(String::as_str).collect();
            body = body.children(notes_section(title, &reason, &p));
        }
        if self.can_try_again(card) {
            body = body.child(self.pill("try-again", "Try again", false, Action::TryAgain, cx));
        }
        body = body.children(notes_section("Not found", &card.not_found(), &p));
        body = body.children(notes_section("Unverified", &card.unverified(), &p));
        body = body.children(notes_section("Page errors", &card.page_errors(), &p));
        body = body.children(mocked_section(&card.mocked_data(), &p));
        if !card.states.is_empty() {
            body = body
                .child(heading("Declared states", p.secondary))
                .child(self.state_pills(card, cx));
        }
        let truncation = card.state_truncation.as_ref().or_else(|| {
            (!card.states.is_empty())
                .then_some(self.archive.source_inputs_truncation.as_ref())
                .flatten()
        });
        if let Some(truncation) = truncation {
            body = body.child(p.notice(11., truncation_notice(truncation)));
        }
        if !card.overlays.is_empty() {
            body = body
                .child(heading("Declared overlays", p.secondary))
                .child(self.overlay_pills(card, cx));
        }
        if !card.choices.is_empty() {
            body = body.child(heading("Slots & state", p.secondary));
            for (index, choice) in card.choices.iter().enumerate() {
                body = body.child(self.choice_row(index, choice, cx));
            }
        }
        if !card.lists.is_empty() {
            body = body.child(heading("List counts", p.secondary));
            for (index, list) in card.lists.iter().enumerate() {
                body = body.child(self.list_row(index, list, cx));
            }
        }
        if card.has_interactive_controls() {
            body = self.value_sets(body, card, i, cx);
        }
        if !card.has_controls() {
            body = body.child(p.notice(
                12.,
                "No declared states, slots, lists, or overlays".to_owned(),
            ));
        }
        body = body.child(
            div()
                .text_size(px(12.))
                .text_color(rgb(p.secondary))
                .child(format!(
                    "{} × {}  ·  Approximate",
                    self.env.width, self.env.height
                )),
        );
        if let Some(doubt) = self.live_doubt(card) {
            body = body.child(p.notice(11., doubt));
        }
        let requests = self.live_requests(card);
        if !requests.is_empty() {
            body = body
                .child(heading("Asked from the running server", p.secondary))
                .children(
                    counted(requests, "times")
                        .into_iter()
                        .map(|url| p.notice(11., url)),
                );
        }
        match &card.frame {
            Err(error) => body.child(error.clone()).children(self.source_of(card)),
            Ok(frame) => self.node_details(body, card, frame),
        }
    }

    fn state_pills(&self, card: &Card, cx: &mut Context<Self>) -> Div {
        let mut pills = div().flex().flex_wrap().gap(px(6.));
        for (idx, state) in card.states.iter().enumerate() {
            let label = if state.is_measured {
                format!("measured: {}", state.label)
            } else if state.is_mock {
                format!("mock: {}", state.label)
            } else {
                state.label.clone()
            };
            pills = pills.child(self.pill(
                ("state", idx),
                label,
                idx == card.active_state,
                Action::State(idx),
                cx,
            ));
        }
        pills
    }

    fn overlay_pills(&self, card: &Card, cx: &mut Context<Self>) -> Div {
        let mut pills = div().flex().flex_wrap().gap(px(6.)).child(self.pill(
            "overlay-base",
            "Base screen",
            card.active_overlay.is_none(),
            Action::Overlay(None),
            cx,
        ));
        for (idx, overlay) in card.overlays.iter().enumerate() {
            pills = pills.child(self.pill(
                ("overlay", idx),
                overlay.name.clone(),
                card.active_overlay == Some(idx),
                Action::Overlay(Some(idx)),
                cx,
            ));
        }
        pills
    }

    fn choice_row(&self, index: usize, choice: &Choice, cx: &mut Context<Self>) -> Div {
        let p = Palette::new(self.dark());
        let mut pills = div().flex().flex_wrap().gap(px(6.));
        for (val_idx, value) in choice.values().iter().enumerate() {
            let active = choice.current.as_ref() == Some(value);
            pills = pills.child(self.pill(
                ("slot-val", index * 100 + val_idx),
                Choice::display_value(value),
                active,
                Action::SlotValue(index, val_idx),
                cx,
            ));
        }
        let kind_badge = if choice.current.is_none() {
            "unproven"
        } else {
            choice.kind.as_str()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(choice.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(p.secondary))
                            .child(kind_badge),
                    ),
            )
            .child(pills)
    }

    fn list_row(&self, index: usize, list: &ListControl, cx: &mut Context<Self>) -> Div {
        let mut counts = div().flex().gap(px(6.));
        for (ci, count) in ListCount::ALL.iter().copied().enumerate() {
            counts = counts.child(self.pill(
                ("list-count", index * 4 + ci),
                count.label(),
                list.count == count,
                Action::ListCount(index, count),
                cx,
            ));
        }
        let label = if list.schema_known {
            list.name.clone()
        } else {
            format!("{} · placeholder", list.name)
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(counts)
    }

    /// The saved value sets of the screen, and the button that saves one.
    fn value_sets(
        &self,
        mut body: Stateful<Div>,
        card: &Card,
        i: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let saved_sets = self.screen_value_sets(i);
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(heading("Saved value sets", p.secondary))
                .child(self.pill(
                    "save-value-set",
                    "+ Save set",
                    false,
                    Action::SaveValueSet(None),
                    cx,
                )),
        );
        if self.storage_error {
            body = body.child(
                div()
                    .text_size(px(12.))
                    .child("Preset storage unavailable. Changes could not be saved."),
            );
        } else if saved_sets.is_empty() {
            body = body.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(p.secondary))
                    .child("Save toggles as reusable sets (local only)"),
            );
        } else {
            let mut set_list = div().flex().flex_col().gap(px(6.));
            for (set_idx, set) in saved_sets.iter().enumerate() {
                set_list = set_list.child(self.value_set_row(
                    set_idx,
                    set,
                    card.matches_value_set(set),
                    cx,
                ));
            }
            body = body.child(set_list);
        }
        body
    }

    fn value_set_row(
        &self,
        set_idx: usize,
        set: &SavedValueSet,
        active: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                self.pill(
                    ("value-set", set_idx),
                    set.name.clone(),
                    active,
                    Action::ApplyValueSet(set.id.clone()),
                    cx,
                )
                .flex_1()
                .min_w_0(),
            )
            .child(self.pill(
                ("value-set-del", set_idx),
                "×",
                false,
                Action::DeleteValueSet(set.id.clone()),
                cx,
            ))
    }

    /// The box, source, problems and styles of the selected element, or of the whole screen.
    fn node_details(&self, mut body: Stateful<Div>, card: &Card, frame: &Frame) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let root = &frame.layout.tree.root;
        let node = self
            .node
            .as_ref()
            .and_then(|id| find(root, id))
            .unwrap_or(root);
        let source = frame
            .context
            .nodes
            .get(&node.id)
            .and_then(|n| location(&n["location"]))
            .or_else(|| self.source_of(card));
        body = body
            .child(div().font_weight(FontWeight::BOLD).child(node.id.clone()))
            .child(format!(
                "x {:.1}    y {:.1}    ·    {:.1} × {:.1}",
                node.x, node.y, node.width, node.height
            ))
            .children(source.map(|source| div().text_color(rgb(p.secondary)).child(source)));
        if let Some(link) = self.travel.link.as_ref().and_then(|id| self.leads_to(id)) {
            body = body
                .child(heading("Link", p.secondary))
                .child(p.notice(12., self.destination_label(&link)))
                .children(link.address_note().map(|text| p.notice(12., text)));
        }
        let departures = self.departure_lines();
        if !departures.is_empty() {
            let lines = departures.into_iter().map(|line| p.notice(12., line));
            body = body
                .child(heading("Where replays left this screen", p.secondary))
                .children(lines);
        }
        for Line { text, tone } in self.node_issues(card, frame, &node.unresolved) {
            let line = div().child(text);
            body = body.child(match tone {
                Tone::Plain => line,
                Tone::Heading => line.font_weight(FontWeight::BOLD),
                Tone::Earlier => line.text_color(rgb(p.secondary)),
            });
        }
        body = body.child(div().font_weight(FontWeight::BOLD).child("Resolved styles"));
        if let Some(styles) = frame.context.styles.get(&node.id) {
            for (key, value) in styles {
                body = body.child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(8.))
                        .child(key.clone())
                        .child(style_value(value)),
                );
            }
        }
        body
    }

    /// What layout, the report and the painter could not show.
    fn node_issues(&self, card: &Card, frame: &Frame, unresolved: &[String]) -> Vec<Line> {
        let failures = self.paint_failures.borrow();
        let failures = self
            .selected
            .and_then(|i| failures.get(&(self.generation, i)))
            .map_or(&[][..], Vec::as_slice);
        let report = match frame.known_report() {
            Some(report) => Known::Made(report),
            None => Known::Updating(self.archive.earlier_report(card.id())),
        };
        let mut lines = issue_lines(unresolved, &report, failures);
        if card.local_faces.unavailable {
            lines.push(Line {
                tone: Tone::Plain,
                text:
                    "A local font could not be loaded. The viewer used a fallback for that family."
                        .into(),
            });
        }
        lines
    }
}
