//! What changed on a screen between two runs.

use super::Palette;
use crate::viewer::{
    Action, Viewer,
    evidence::{CellDiff, DiffKind, ScreenDiff},
};
use gpui::{prelude::*, *};

impl Viewer {
    pub(super) fn diff_body(&self, cx: &mut Context<Self>, i: usize) -> Stateful<Div> {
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
                body = body.child(diff_cell(&p, cell));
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
            body = body.child(self.changed_screen(idx, screen, kind, cx));
        }
        body
    }

    /// The row of a changed screen, which opens the screen when the archive has it.
    fn changed_screen(
        &self,
        idx: usize,
        screen: &ScreenDiff,
        kind: DiffKind,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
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
        row
    }
}

/// The changes of a screen in one state and width.
fn diff_cell(p: &Palette, cell: &CellDiff) -> Div {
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
    entry
}
