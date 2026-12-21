use super::{
    Action, BAR, InspectorTab, PANEL, PROJECT_BAR, Viewer,
    archive::{Choice, location},
    evidence::{CommentStatus, DiffKind},
    paint::find,
    value_sets::ListCount,
};
use crate::{LengthValue, RValue};
use gpui::{prelude::*, *};

pub(super) struct Palette {
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub link: u32,
    pub accent: u32,
    pub added: u32,
    pub removed: u32,
    pub info: u32,
    surface: u32,
    background: u32,
    secondary: u32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                text: 0xf1f1f1,
                muted: 0x303030,
                border: 0x444444,
                link: 0xbdbdbd,
                accent: 0xef803f,
                added: 0x4ade80,
                removed: 0xf87171,
                info: 0x60a5fa,
                surface: 0x202020,
                background: 0x171717,
                secondary: 0xbdbdbd,
            }
        } else {
            Self {
                text: 0x191919,
                muted: 0xeeeeee,
                border: 0xd4d4d4,
                link: 0x717171,
                accent: 0xef803f,
                added: 0x16a34a,
                removed: 0xdc2626,
                info: 0x2563eb,
                surface: 0xffffff,
                background: 0xf8f8f8,
                secondary: 0x565656,
            }
        }
    }

    pub fn diff_color(&self, kind: DiffKind) -> u32 {
        match kind {
            DiffKind::Changed => self.accent,
            DiffKind::Added => self.added,
            DiffKind::Removed => self.removed,
        }
    }
}

fn style_value(value: &RValue) -> String {
    match value {
        RValue::Length(LengthValue::Px(n)) => format!("{n}px"),
        RValue::Length(LengthValue::Fraction(n)) => format!("{}%", n * 100.),
        RValue::Number(n) => n.to_string(),
        RValue::Color(n) => format!("#{n:08x}"),
        RValue::Keyword(s) => s.clone(),
        RValue::Tracks(v) | RValue::Transforms(v) | RValue::Position(v) | RValue::FillLayers(v) => {
            v.to_string()
        }
    }
}

fn compact_project_label(name: &str, small: bool) -> String {
    if !small {
        return name.to_owned();
    }
    name.split(" · ").next().unwrap_or(name).to_owned()
}

impl Viewer {
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        div()
            .id(id)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .h(px(44.))
            .min_w(px(44.))
            .px(px(12.))
            .rounded(px(6.))
            .bg(rgb(p.muted))
            .hover(move |s| s.bg(rgb(p.border)))
            .on_click(
                cx.listener(move |this, _, window, cx| this.action(action.clone(), window, cx)),
            )
            .child(label.into())
    }

    fn pill(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let mut button = div();
        let inspector = matches!(
            action,
            Action::SlotValue(..)
                | Action::ListCount(..)
                | Action::SaveValueSet(_)
                | Action::ApplyValueSet(_)
                | Action::DeleteValueSet(_)
                | Action::State(_)
                | Action::Overlay(_)
        );
        if inspector {
            let mut nav = self.inspector_focus.borrow_mut();
            let index = nav.visible;
            nav.visible += 1;
            if nav.controls.len() == index {
                nav.controls.push((cx.focus_handle(), Default::default()));
            }
            let center = nav.controls[index].1.clone();
            button = button.on_children_prepainted(move |children, _, _| {
                if let Some(label) = children.first() {
                    center.set(label.center().y);
                }
            });
        }
        button
            .id(id)
            .when(inspector, |button| {
                let nav = self.inspector_focus.borrow();
                button
                    .track_focus(&nav.controls[nav.visible - 1].0)
                    .focus(|style| style.border_2().border_color(rgb(p.text)))
            })
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .h(px(30.))
            .px(px(10.))
            .rounded(px(6.))
            .text_size(px(12.))
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .bg(rgb(if active { p.accent } else { p.muted }))
            .text_color(rgb(if active { 0x21170f } else { p.text }))
            .hover(move |s| s.bg(rgb(if active { p.accent } else { p.border })))
            .on_click(
                cx.listener(move |this, _, window, cx| this.action(action.clone(), window, cx)),
            )
            .child(label.into())
    }

    fn project_bar(&self, small: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark());
        let mut row = div()
            .absolute()
            .top(px(BAR))
            .left_0()
            .w_full()
            .h(px(PROJECT_BAR))
            .px(px(if small { 8. } else { 20. }))
            .gap(px(6.))
            .flex()
            .items_center()
            .bg(rgb(p.surface))
            .border_b_1()
            .border_color(rgb(p.border));
        if !small {
            row = row.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.secondary))
                    .mr(px(4.))
                    .child("Project"),
            );
        }
        // Keep every project reachable on narrow displays and large manifests.
        let count = self.projects.len();
        if count > if small { 3 } else { 5 } {
            let i = self.active_project;
            let name = compact_project_label(&self.projects[i].entry.name, small);
            return row
                .child(self.pill(
                    "previous-project",
                    "Previous",
                    false,
                    Action::Project((i + count - 1) % count),
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_center()
                        .text_size(px(13.))
                        .child(format!("{} / {count}   {name}", i + 1)),
                )
                .child(self.pill(
                    "next-project",
                    "Next",
                    false,
                    Action::Project((i + 1) % count),
                    cx,
                ));
        }
        for (idx, project) in self.projects.iter().enumerate() {
            let active = idx == self.active_project;
            let label = compact_project_label(&project.entry.name, small);
            row = row.child(self.pill(("project", idx), label, active, Action::Project(idx), cx));
        }
        if !small {
            let mut badges = Vec::new();
            if let Some(diff) = &self.archive.diff {
                badges.push(format!(
                    "{} changed · {} added",
                    diff.summary.changed, diff.summary.added
                ));
            }
            if !self.archive.comments.is_empty() {
                badges.push(format!(
                    "{} open comments",
                    self.archive.comments.open_count()
                ));
            }
            if !badges.is_empty() {
                row = row.child(
                    div()
                        .flex_1()
                        .text_right()
                        .text_size(px(12.))
                        .text_color(rgb(p.secondary))
                        .child(badges.join("   ·   ")),
                );
            }
        }
        row
    }

    fn inspect_body(&self, window: &Window, cx: &mut Context<Self>, i: usize) -> Stateful<Div> {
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

        if !card.states.is_empty() {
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
            body = body
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.secondary))
                        .child("Declared states"),
                )
                .child(pills);
        }

        let truncation = card.state_truncation.as_ref().or_else(|| {
            (!card.states.is_empty())
                .then_some(self.archive.source_inputs_truncation.as_ref())
                .flatten()
        });
        if let Some(truncation) = truncation {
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
            body = body.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(p.secondary))
                    .p(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(p.muted))
                    .child(notice),
            );
        }

        if !card.overlays.is_empty() {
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
            body = body
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.secondary))
                        .child("Declared overlays"),
                )
                .child(pills);
        }

        if !card.choices.is_empty() {
            body = body.child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.secondary))
                    .child("Slots & state"),
            );
            for (index, choice) in card.choices.iter().enumerate() {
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
                body = body.child(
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
                        .child(pills),
                );
            }
        }

        if !card.lists.is_empty() {
            body = body.child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.secondary))
                    .child("List counts"),
            );
            for (index, list) in card.lists.iter().enumerate() {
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
                body = body.child(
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
                        .child(counts),
                );
            }
        }

        if card.has_interactive_controls() {
            let saved_sets = self.screen_value_sets(i);
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.secondary))
                            .child("Saved value sets"),
                    )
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
                    let active = card.matches_value_set(set);
                    set_list = set_list.child(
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
                            )),
                    );
                }
                body = body.child(set_list);
            }
        }

        if !card.has_controls() {
            body = body.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.secondary))
                    .p(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(p.muted))
                    .child("No declared states, slots, lists, or overlays"),
            );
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
        match &card.frame {
            Err(error) => body = body.child(error.clone()).child(card.source.clone()),
            Ok(frame) => {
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
                    .unwrap_or_else(|| card.source.clone());
                body = body
                    .child(div().font_weight(FontWeight::BOLD).child(node.id.clone()))
                    .child(format!(
                        "x {:.1}    y {:.1}    ·    {:.1} × {:.1}",
                        node.x, node.y, node.width, node.height
                    ))
                    .child(div().text_color(rgb(p.secondary)).child(source));
                for reason in &node.unresolved {
                    body = body.child(format!("Unresolved · {reason}"));
                }
                for issue in frame
                    .report
                    .unrenderable
                    .iter()
                    .chain(&frame.report.unresolved)
                {
                    body = body.child(format!(
                        "{} · {} · {}",
                        if issue.unrenderable {
                            "Unrenderable"
                        } else {
                            "Unresolved"
                        },
                        issue.property,
                        issue.reason
                    ));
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
            }
        }
        body
    }

    fn diff_body(&self, cx: &mut Context<Self>, i: usize) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let mut body = div()
            .id(("diff-panel", i))
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .overflow_y_scroll();

        let Some(diff) = &self.archive.diff else {
            return body
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child("No diff evidence"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(p.secondary))
                        .child("This archive has no diff.json comparison report."),
                );
        };

        let header_runs = format!("{} → {}", diff.before_run, diff.after_run);
        body = body
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.secondary))
                    .child(header_runs),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(6.))
                    .bg(rgb(p.muted))
                    .text_size(px(12.))
                    .child(format!(
                        "{} changed · {} added · {} removed · {} unchanged",
                        diff.summary.changed,
                        diff.summary.added,
                        diff.summary.removed,
                        diff.summary.unchanged
                    )),
            );

        let screen_diff = diff.for_route(&card.route);
        body = body.child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_size(px(13.))
                .child(format!("Current screen · {}", card.route)),
        );
        if let Some(screen) = screen_diff
            && !screen.cells.is_empty()
        {
            for cell in &screen.cells {
                let mut entry = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.diff_color(cell.kind)))
                                    .child(cell.kind.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(p.secondary))
                                    .child(format!("{} · {}px", cell.state, cell.width)),
                            ),
                    );
                let mut metrics = Vec::new();
                if let Some(ratio) = cell.diff_ratio {
                    metrics.push(format!("{:.1}% diff", ratio * 100.));
                }
                if let Some(px_count) = cell.diff_pixels {
                    metrics.push(format!("{px_count} px"));
                }
                if !cell.render_changes.is_empty() {
                    metrics.push(format!("{} render changes", cell.render_changes.len()));
                }
                if !metrics.is_empty() {
                    entry = entry.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.secondary))
                            .child(metrics.join(" · ")),
                    );
                }
                if let (Some(from), Some(to)) = (&cell.status_from, &cell.status_to) {
                    entry = entry.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.secondary))
                            .child(format!("Status: {from} → {to}")),
                    );
                }
                for change in &cell.render_changes {
                    let detail = match (&change.before_text, &change.after_text) {
                        (Some(b), Some(a)) => format!("“{b}” → “{a}”"),
                        _ => change.summary.clone(),
                    };
                    entry = entry.child(
                        div()
                            .text_size(px(12.))
                            .p(px(6.))
                            .rounded(px(4.))
                            .bg(rgb(p.muted))
                            .child(detail),
                    );
                }
                body = body.child(entry);
            }
        } else {
            body = body.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(p.secondary))
                    .child("Unchanged in this diff."),
            );
        }

        body = body.child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_size(px(13.))
                .mt(px(4.))
                .child("Changed screens"),
        );
        for (idx, screen) in diff.screens.iter().enumerate() {
            let Some(kind) = screen.primary_kind() else {
                continue;
            };
            let target_idx = self
                .archive
                .cards
                .iter()
                .position(|c| c.route == screen.path);
            let mut row = div()
                .id(("diff-row", idx))
                .flex()
                .justify_between()
                .items_center()
                .px(px(10.))
                .py(px(8.))
                .rounded(px(6.))
                .bg(rgb(p.muted))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .child(screen.path.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.diff_color(kind)))
                        .child(kind.label()),
                );
            if let Some(screen_idx) = target_idx {
                row = row
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(p.border)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.action(Action::SelectScreen(screen_idx), window, cx)
                    }));
            }
            body = body.child(row);
        }
        body
    }

    fn comments_body(&self, cx: &mut Context<Self>, i: usize) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let mut body = div()
            .id(("comments-panel", i))
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .overflow_y_scroll();

        if self.archive.comments.is_empty() {
            return body
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child("No review comments"),
                )
                .child(div().text_size(px(13.)).text_color(rgb(p.secondary)).child(
                    if self.writable_comments() {
                        "Add the first comment for this screen with the comment box below."
                    } else {
                        "This archive has no comments.json review threads."
                    },
                ));
        }

        let open = self.archive.comments.open_count();
        let resolved = self.archive.comments.resolved_count();
        body = body.child(
            div()
                .p(px(10.))
                .rounded(px(6.))
                .bg(rgb(p.muted))
                .text_size(px(12.))
                .child(format!("{open} open · {resolved} resolved")),
        );

        let screen_comments = self.archive.comments.for_route(&card.route);
        let other_comments: Vec<_> = self
            .archive
            .comments
            .comments
            .iter()
            .filter(|c| !c.matches_route(&card.route))
            .collect();

        let render_comment =
            |idx: usize, comment: &super::evidence::ReviewComment, cx: &mut Context<Self>| {
                let status_color = match comment.status {
                    CommentStatus::Open => p.accent,
                    CommentStatus::Resolved => p.added,
                };
                let loc_display = comment.location.display();
                let copy_target = comment
                    .location
                    .source
                    .clone()
                    .unwrap_or_else(|| loc_display.clone());
                let is_selected = self.comment_source.as_deref() == Some(copy_target.as_str());
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(13.))
                                    .child(comment.author.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(status_color))
                                    .child(comment.status.label()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(p.secondary))
                            .child(loc_display),
                    )
                    .child(div().text_size(px(13.)).child(comment.body.clone()))
                    .child(self.pill(
                        ("cmt-loc", idx),
                        format!("Copy · {copy_target}"),
                        is_selected,
                        Action::CopyLocation(copy_target),
                        cx,
                    ))
            };

        if !screen_comments.is_empty() {
            body = body.child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(13.))
                    .child("This screen"),
            );
            for (idx, comment) in screen_comments.iter().enumerate() {
                body = body.child(render_comment(idx, comment, cx));
            }
        }

        if !other_comments.is_empty() {
            body = body.child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(13.))
                    .mt(px(4.))
                    .child("Other screens"),
            );
            for (idx, comment) in other_comments.iter().enumerate() {
                body = body.child(render_comment(1000 + idx, comment, cx));
            }
        }

        body
    }

    fn inspector(&self, window: &Window, cx: &mut Context<Self>, i: usize) -> impl IntoElement {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let diff_label = match &self.archive.diff {
            Some(diff) => format!("Diff · {}", diff.summary.changed + diff.summary.added),
            None => "Diff".into(),
        };
        let comments_label = if self.archive.comments.is_empty() {
            "Comments".into()
        } else {
            format!("Comments · {}", self.archive.comments.len())
        };
        let tabs = div()
            .flex()
            .flex_none()
            .gap(px(6.))
            .px(px(14.))
            .pb(px(8.))
            .border_b_1()
            .border_color(rgb(p.border))
            .child(self.pill(
                "tab-inspect",
                "Inspect",
                self.tab == InspectorTab::Inspect,
                Action::Tab(InspectorTab::Inspect),
                cx,
            ))
            .child(self.pill(
                "tab-diff",
                diff_label,
                self.tab == InspectorTab::Diff,
                Action::Tab(InspectorTab::Diff),
                cx,
            ))
            .child(self.pill(
                "tab-comments",
                comments_label,
                self.tab == InspectorTab::Comments,
                Action::Tab(InspectorTab::Comments),
                cx,
            ));

        let body = match self.tab {
            InspectorTab::Inspect => self.inspect_body(window, cx, i),
            InspectorTab::Diff => self.diff_body(cx, i),
            InspectorTab::Comments => self.comments_body(cx, i),
        };

        div()
            .absolute()
            .right_0()
            .bottom(px(BAR))
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.border))
            .when(self.small(window), |s| {
                s.w_full().h(self.sheet_height(window))
            })
            .when(!self.small(window), |s| {
                s.w(px(PANEL)).top(px(self.top_inset()))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .p(px(8.))
                    .pl(px(14.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(18.))
                                    .child(card.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(rgb(p.secondary))
                                    .child(card.route.clone()),
                            ),
                    )
                    .child(self.button("close", "Close", Action::Close, cx).flex_none()),
            )
            .child(tabs)
            .child(body.flex_1())
            .when(cfg!(target_family = "wasm"), |s| {
                // Leave room for the native DOM controls that sit over the panel.
                let composer = self.tab == InspectorTab::Comments && self.writable_comments();
                s.child(div().flex_none().h(px(if composer { 176. } else { 60. })))
            })
    }
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inspector_focus.get_mut().visible = 0;
        let small = self.small(window);
        let p = Palette::new(self.dark());
        if self.area != self.map_area(window) {
            self.area = self.map_area(window);
            if self.camera.fitted || self.camera.columns == 0 {
                self.fit(window);
            } else if let Some(i) = self.selected {
                self.select(i, window);
            }
        }
        let entity = cx.entity();
        let top = self.top_inset();
        let map = div()
            .absolute()
            .top(px(top))
            .left_0()
            .w(self.area.size.width)
            .h(self.area.size.height)
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.drag = Some((e.position, this.camera.origin));
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some((start, origin)) = this.drag
                    && (e.position - start).magnitude() > 4.
                {
                    this.camera.origin = origin + (e.position - start);
                    this.camera.fitted = false;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let delta = e.delta.pixel_delta(px(20.));
                let horizontal = if e.modifiers.shift && delta.x == px(0.) {
                    delta.y
                } else {
                    delta.x
                };
                if horizontal != px(0.)
                    && let Some(i) = this.selected
                    && let Some(pos) = this.visible.iter().position(|id| *id == i)
                    && let Ok(frame) = &this.archive.cards[i].frame
                {
                    let rect = this.camera.rect(pos, this.viewport());
                    if frame.context.scroll_card(
                        &frame.layout.tree.root,
                        rect,
                        this.camera.zoom,
                        e.position,
                        horizontal,
                    ) {
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                }
                if e.modifiers.shift || delta.x != px(0.) || e.source == ScrollSource::Touch {
                    this.camera.origin += delta;
                    this.camera.fitted = false;
                } else {
                    this.camera.zoom_at(
                        e.position,
                        (f32::from(delta.y) * 0.002).clamp(-1., 1.).exp(),
                    );
                }
                cx.notify();
            }))
            .on_pinch(cx.listener(|this, e: &PinchEvent, _, cx| {
                this.camera.zoom_at(e.position, 1. + e.delta);
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        entity.update(cx, |viewer, cx| viewer.paint(window, cx))
                    },
                )
                .size_full(),
            );
        let bar = || {
            div()
                .absolute()
                .left_0()
                .w_full()
                .h(px(BAR))
                .px(px(if small { 8. } else { 20. }))
                .gap(px(8.))
                .flex()
                .items_center()
                .bg(rgb(p.surface))
                .border_color(rgb(p.border))
        };
        let filter = if self.searching {
            format!("{}|", self.filter)
        } else if self.filter.is_empty() {
            if small {
                "Find".into()
            } else {
                "Find screen   /".into()
            }
        } else {
            format!("{} ×", self.filter)
        };
        let header = bar()
            .top_0()
            .border_b_1()
            .child(
                div()
                    .rounded(px(6.))
                    .p(px(8.))
                    .bg(rgb(p.accent))
                    .text_color(rgb(0x21170f))
                    .font_weight(FontWeight::BOLD)
                    .child("dui"),
            )
            .when(!small, |s| {
                s.child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .child("Screen map"),
                )
            })
            .child(div().flex_1().text_color(rgb(p.secondary)).child(format!(
                "{}{}",
                self.visible.len(),
                if small { "" } else { " screens" }
            )))
            .when(!cfg!(target_family = "wasm"), |s| {
                s.child(
                    self.button("find", filter, Action::Filter, cx)
                        .max_w(px(if small { 92. } else { 220. }))
                        .truncate()
                        .when(self.searching, |s| s.border_2().border_color(rgb(p.accent))),
                )
                .child(self.button(
                    "viewport",
                    format!("{}×{}", self.env.width, self.env.height),
                    Action::Viewport,
                    cx,
                ))
                .child(self.button(
                    "theme",
                    if self.dark() { "Light" } else { "Dark" },
                    Action::Theme,
                    cx,
                ))
            });
        let footer = bar()
            .bottom_0()
            .border_t_1()
            .justify_center()
            .when(!small, |s| {
                s.child(
                    div()
                        .flex_1()
                        .text_color(rgb(p.secondary))
                        .child("Approximate   /   dui-layout"),
                )
            })
            .child(
                self.button("prev", "‹", Action::Step(-1), cx)
                    .text_size(px(20.)),
            )
            .child(
                self.button("next", "›", Action::Step(1), cx)
                    .text_size(px(20.)),
            )
            .child(
                self.button("out", "−", Action::Zoom(0.8), cx)
                    .text_size(px(20.)),
            )
            .child(
                div()
                    .w(px(48.))
                    .text_center()
                    .child(format!("{:.0}%", self.camera.zoom * 100.)),
            )
            .child(
                self.button("in", "+", Action::Zoom(1.25), cx)
                    .text_size(px(20.)),
            )
            .child(self.button("fit", "Fit", Action::Fit, cx))
            .when(!small, |s| {
                s.child(
                    div()
                        .flex_1()
                        .text_right()
                        .text_color(rgb(p.secondary))
                        .child("Drag to pan   ·   Scroll to zoom"),
                )
            });
        let message = self
            .error
            .as_ref()
            .map(|e| format!("Archive unavailable · {e}"))
            .or_else(|| {
                self.loading_project.map(|idx| {
                    let name = self
                        .projects
                        .get(idx)
                        .map(|p| p.entry.name.as_str())
                        .unwrap_or("project");
                    format!("Loading {name}…")
                })
            })
            .or_else(|| {
                self.visible.is_empty().then(|| {
                    if self.filter.is_empty() {
                        "No screens in archive".into()
                    } else {
                        "No matching screens".into()
                    }
                })
            });
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .overflow_hidden()
            .relative()
            .font_family(if cfg!(target_family = "wasm") {
                "Roboto"
            } else {
                ".SystemUIFont"
            })
            .bg(rgb(p.background))
            .text_color(rgb(p.text))
            .text_size(px(14.))
            .child(map)
            .when_some(message, |s, m| {
                s.child(
                    div()
                        .absolute()
                        .top_1_2()
                        .w_full()
                        .px(px(20.))
                        .text_center()
                        .child(m),
                )
            })
            .when_some(self.selected, |s, i| s.child(self.inspector(window, cx, i)))
            .when(self.has_projects(), |s| {
                s.child(self.project_bar(small, cx))
            })
            .child(header)
            .child(footer)
    }
}
