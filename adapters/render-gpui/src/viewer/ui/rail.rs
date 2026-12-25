//! The rail with the projects of the workspace.

use super::{Palette, glass, mark};
use crate::viewer::{Action, INSET, ProjectBundle, TOP, Viewer};
use gpui::{prelude::*, *};

impl Viewer {
    pub(super) fn workspace_rail(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let compact = self.compact(window);
        let p = Palette::new(self.dark());
        let mut projects = div()
            .id("projects")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.));
        for (index, project) in self.projects.iter().enumerate() {
            projects = projects.child(self.project_row(index, project, compact, cx));
        }
        glass(self.dark())
            .absolute()
            .left(px(INSET))
            .top(px(TOP))
            .bottom(px(INSET))
            .w(px(self.rail_width(window)))
            // Over the cards of a small window nothing shines through the open rail.
            .when(self.small(window) && !compact, |s| s.bg(rgb(p.surface)))
            .p(px(5.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(42.))
                    .flex_none()
                    .when(compact, |s| s.justify_center())
                    .when(!compact, |s| s.pl(px(10.)))
                    .child(mark(compact)),
            )
            .child(projects)
            .when(!compact, |mut s| {
                for fact in self.rail_facts() {
                    s = s.child(
                        div()
                            .pl(px(10.))
                            .text_size(px(12.))
                            .text_color(rgb(p.secondary))
                            .child(fact),
                    );
                }
                s
            })
            .child(
                self.button(
                    "rail-toggle",
                    if compact {
                        "›"
                    } else {
                        "‹   Collapse rail"
                    },
                    Action::ToggleRail,
                    cx,
                )
                .min_w_0()
                .px(px(3.))
                .h(px(38.))
                .text_size(px(if compact { 22. } else { 12. })),
            )
    }

    fn project_row(
        &self,
        index: usize,
        project: &ProjectBundle,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let active = index == self.active_project;
        let entry = &project.entry;
        let row = div()
            .id(("project", index))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .min_h(px(40.))
            .py(px(6.))
            .when(compact, |s| s.justify_center())
            .when(!compact, |s| s.px(px(9.)))
            .when(active, |s| {
                s.bg(rgba(if self.dark() { 0xffffff15 } else { 0x19191910 }))
            })
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(p.muted)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.action(Action::Project(index), window, cx)
            }));
        let badge = div()
            .size(px(25.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .font_weight(FontWeight::BOLD)
            .bg(rgb(if active { p.accent } else { p.muted }))
            .text_color(rgb(if active { 0x21170f } else { p.secondary }))
            .child(format!("{:02}", index + 1));
        if compact {
            return row.child(badge);
        }
        let detail = [entry.branch.as_deref(), entry.version.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        row.child(badge).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(if active {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .child(entry.name.clone()),
                )
                .when(!detail.is_empty(), |s| {
                    s.child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(rgb(p.secondary))
                            .child(detail),
                    )
                }),
        )
    }

    /// What the wide rail says about the open project.
    fn rail_facts(&self) -> Vec<String> {
        let mut facts = vec![format!("{} screens", self.shown().count())];
        if let Some(server) = &self.live_server {
            facts.push(format!("From {server}"));
        }
        if let Some(diff) = &self.archive.diff {
            facts.push(format!(
                "{} changed · {} added",
                diff.summary.changed, diff.summary.added
            ));
        }
        if !self.archive.comments.is_empty() {
            facts.push(format!(
                "{} open comments",
                self.archive.comments.open_count()
            ));
        }
        facts
    }
}
