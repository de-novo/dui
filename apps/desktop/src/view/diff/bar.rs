//! The compare controls in the title bar, as `apps/canvas` had them in `.canvas-diff-bar`.
use crate::{
    i18n,
    view::{
        CanvasDiffVisualMode, DuiDesktopView, short_run_id,
        state::peer_run,
        widgets::{Framed, act_here, pill, row, small},
    },
};
use gpui_kit::{Context, Div, MouseButton, Stateful, base::StyledExt, div, prelude::*};

/// The run the bar compares with, and the one its arrows go to.
struct Peer {
    idx: usize,
    label: String,
    next: Option<usize>,
}

impl DuiDesktopView {
    fn diff_peer(&self) -> Option<Peer> {
        let runs = &self.workspace.runs;
        let others: Vec<usize> = (0..runs.len())
            .filter(|idx| *idx != self.selected_run)
            .collect();
        let idx = self
            .compare_run
            .filter(|idx| others.contains(idx))
            .or_else(|| peer_run(runs, self.selected_run))
            .or(others.first().copied())?;
        let run = &runs[idx];
        let branch = run.branch.as_deref().unwrap_or("—");
        let at = others.iter().position(|other| *other == idx)?;
        Some(Peer {
            idx,
            label: format!(
                "{} · {branch} · {}",
                run.project_name,
                short_run_id(&run.id)
            ),
            next: (others.len() > 1).then(|| others[(at + 1) % others.len()]),
        })
    }

    pub(in crate::view) fn render_canvas_diff_bar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.active_run().is_none() {
            return div().id("canvas-diff-bar-empty");
        }
        let Some(peer) = self.diff_peer() else {
            return div().id("canvas-diff-bar-single");
        };
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let enabled = self.canvas_diff_enabled;
        let state = if enabled { &peer.label } else { tr.compare_off };
        let toggle = pill(
            "canvas-diff-toggle-btn",
            format!("{}: {state}", tr.compare),
            enabled,
            p.foreground,
            &p,
        )
        .on_mouse_down(
            MouseButton::Left,
            act_here(cx, move |this| this.toggle_canvas_diff(peer.idx)),
        );
        let line = if enabled { p.primary } else { p.glass_line };
        row()
            .id("desktop-canvas-diff-bar")
            .px_3()
            .py_1()
            .rounded_full()
            .framed(line, p.glass)
            .shadow_md()
            .gap_2()
            .child(toggle)
            .when(enabled, |bar| self.diff_controls(bar, peer.next, cx))
    }

    fn diff_controls(
        &self,
        bar: Stateful<Div>,
        next: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let cycle = next.map(|next| {
            div()
                .id("canvas-diff-cycle-run")
                .px_2()
                .py_0p5()
                .rounded_full()
                .glass(&p)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    act_here(cx, move |this| this.compare_with(next)),
                )
                .child(small("⇄", p.foreground))
        });
        let changed_only = pill(
            "canvas-diff-changed-only-btn",
            tr.changed_only,
            self.canvas_diff_changed_only,
            p.muted_foreground,
            &p,
        )
        .on_mouse_down(
            MouseButton::Left,
            act_here(cx, |this| {
                this.canvas_diff_changed_only = !this.canvas_diff_changed_only;
            }),
        );
        bar.children(cycle)
            .child(changed_only)
            .child(self.diff_modes(cx))
            .child(small(self.diff_counts(), p.primary).font_semibold())
    }

    fn diff_modes(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let modes = [
            (
                "canvas-diff-mode-render",
                CanvasDiffVisualMode::Render,
                tr.diff_elements,
            ),
            (
                "canvas-diff-mode-after",
                CanvasDiffVisualMode::After,
                tr.diff_after,
            ),
            (
                "canvas-diff-mode-before",
                CanvasDiffVisualMode::Before,
                tr.diff_before,
            ),
            (
                "canvas-diff-mode-overlay",
                CanvasDiffVisualMode::Overlay,
                tr.diff_pixels,
            ),
        ];
        row().gap_1().children(modes.map(|(id, mode, label)| {
            let on = self.canvas_diff_mode == mode;
            pill(id, label, on, p.muted_foreground, &p).on_mouse_down(
                MouseButton::Left,
                act_here(cx, move |this| {
                    this.canvas_diff_mode = mode;
                    if mode == CanvasDiffVisualMode::Overlay {
                        this.ensure_diff_loaded();
                    }
                }),
            )
        }))
    }

    fn diff_counts(&self) -> String {
        if self.diff_entries.is_empty() {
            return i18n::strings(self.lang).no_ui_changes.to_owned();
        }
        let count = |kind| self.diff_entries.iter().filter(|e| e.kind == kind).count();
        self.lang
            .diff_counts(count("changed"), count("added"), count("removed"))
    }
}
