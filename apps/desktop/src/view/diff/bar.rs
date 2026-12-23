//! The compare controls, as `apps/canvas` had them in `.canvas-diff-bar`: in the title bar as
//! far as they fit, and in the map options otherwise.
use crate::{
    i18n::{self, Strings},
    view::{
        CanvasDiffVisualMode, DuiDesktopView, short_run_id,
        state::peer_run,
        title_room::{PEER_NAME, TitlePart},
        widgets::{Framed, Seen, act, button_named, choice, column, pill, row, sign, small},
    },
};
use gpui_kit::{
    Context, Div, SharedString, TestSupportExt, base::StyledExt, component::button::Button, div,
    prelude::*, px,
};

/// The run the bar compares with, and the one its arrows go to.
pub(in crate::view) struct Peer {
    idx: usize,
    label: String,
    pub next: Option<usize>,
}

pub(in crate::view) struct DiffMode {
    id: &'static str,
    mode: CanvasDiffVisualMode,
    pub label: &'static str,
}

pub(in crate::view) fn diff_modes(tr: &Strings) -> [DiffMode; 4] {
    [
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
    ]
    .map(|(id, mode, label)| DiffMode { id, mode, label })
}

/// A button for a comparison control: round in the title bar, a plain one in a dialog.
struct Control {
    id: &'static str,
    label: SharedString,
    on: bool,
}

impl DuiDesktopView {
    pub(in crate::view) fn diff_peer(&self) -> Option<Peer> {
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

    pub(in crate::view) fn compare_title(&self, peer: &Peer) -> String {
        let tr = i18n::strings(self.lang);
        let state = if self.canvas_diff_enabled {
            &peer.label
        } else {
            tr.compare_off
        };
        format!("{}: {state}", tr.compare)
    }

    fn compare_switch(&self, peer: &Peer) -> Control {
        Control {
            id: "canvas-diff-toggle-btn",
            label: self.compare_title(peer).into(),
            on: self.canvas_diff_enabled,
        }
    }

    fn changed_only_switch(&self) -> Control {
        Control {
            id: "canvas-diff-changed-only-btn",
            label: i18n::strings(self.lang).changed_only.into(),
            on: self.canvas_diff_changed_only,
        }
    }

    fn mode_switch(&self, mode: &DiffMode) -> Control {
        Control {
            id: mode.id,
            label: mode.label.into(),
            on: self.canvas_diff_mode == mode.mode,
        }
    }

    fn round(
        &self,
        control: Control,
        cx: &Context<Self>,
        change: impl Fn(&mut Self) + 'static,
    ) -> Seen<Div> {
        let p = self.pal();
        let idle = if control.id == "canvas-diff-toggle-btn" {
            p.foreground
        } else {
            p.muted_foreground
        };
        let look = pill(control.id, control.label.clone(), control.on, idle, &p);
        let look = look.max_w(px(PEER_NAME + 18.0));
        button_named(look, control.label, act(cx, change))
    }

    pub(in crate::view) fn render_canvas_diff_bar(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<Seen<Div>> {
        let peer = self.diff_peer()?;
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let enabled = self.canvas_diff_enabled;
        let line = if enabled { p.primary } else { p.glass_line };
        let run = peer.idx;
        let toggle = self.round(self.compare_switch(&peer), cx, move |this| {
            this.toggle_canvas_diff(run);
        });
        let bar = row()
            .id("desktop-canvas-diff-bar")
            .px_3()
            .py_0p5()
            .rounded_full()
            .framed(line, p.glass)
            .shadow_md()
            .gap_2()
            .child(toggle);
        if !enabled {
            return Some(bar.test_support());
        }
        let cycle = peer.next.map(|next| {
            let look = div()
                .id("canvas-diff-cycle-run")
                .px_2()
                .py_0p5()
                .rounded_full()
                .glass(&p)
                .child(sign("⇄", p.foreground));
            let press = act(cx, move |this| this.compare_with(next));
            button_named(look, tr.compare_next, press)
        });
        let changed_only = self
            .title_shows(TitlePart::ChangedOnly)
            .then(|| self.round(self.changed_only_switch(), cx, Self::toggle_changed_only));
        let modes = self.title_shows(TitlePart::CompareModes).then(|| {
            row().gap_1().children(diff_modes(tr).map(|mode| {
                self.round(self.mode_switch(&mode), cx, move |this| {
                    this.show_diff_as(mode.mode);
                })
            }))
        });
        let counts = self
            .title_shows(TitlePart::CompareCounts)
            .then(|| small(self.diff_counts(), p.primary).font_semibold());
        Some(
            bar.children(cycle)
                .children(changed_only)
                .children(modes)
                .children(counts)
                .test_support(),
        )
    }

    /// The compare controls the title bar has no room for, or nothing.
    pub(in crate::view) fn compare_options(&self, cx: &mut Context<Self>) -> Option<Div> {
        let peer = self.diff_peer()?;
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let missing = |part| !self.title_shows(part);
        let enabled = self.canvas_diff_enabled;
        let button = |control: Control| choice(control.id, control.label, control.on);
        let wrap = || div().flex().flex_wrap().gap_2();
        let mut switches = Vec::new();
        if missing(TitlePart::Compare) {
            let run = peer.idx;
            let toggle = button(self.compare_switch(&peer));
            switches.push(toggle.on_click(act(cx, move |this| this.toggle_canvas_diff(run))));
            if let Some(next) = peer.next.filter(|_| enabled) {
                let cycle = Button::new("canvas-diff-cycle-run").label(tr.compare_next);
                let press = act(cx, move |this| this.compare_with(next));
                switches.push(cycle.outline().max_w_full().on_click(press));
            }
        }
        if enabled && missing(TitlePart::ChangedOnly) {
            let only = button(self.changed_only_switch());
            switches.push(only.on_click(act(cx, Self::toggle_changed_only)));
        }
        let modes = (enabled && missing(TitlePart::CompareModes)).then(|| {
            wrap().children(diff_modes(tr).map(|mode| {
                button(self.mode_switch(&mode))
                    .on_click(act(cx, move |this| this.show_diff_as(mode.mode)))
            }))
        });
        let counts = (enabled && missing(TitlePart::CompareCounts))
            .then(|| small(self.diff_counts(), p.primary).font_semibold());
        if switches.is_empty() && modes.is_none() && counts.is_none() {
            return None;
        }
        Some(
            column()
                .gap_2()
                .child(small(tr.compare, p.muted_foreground))
                .when(!switches.is_empty(), |el| {
                    el.child(wrap().children(switches))
                })
                .children(modes)
                .children(counts),
        )
    }

    pub(in crate::view) fn diff_counts(&self) -> String {
        if self.diff_entries.is_empty() {
            return i18n::strings(self.lang).no_ui_changes.to_owned();
        }
        let count = |kind| self.diff_entries.iter().filter(|e| e.kind == kind).count();
        self.lang
            .diff_counts(count("changed"), count("added"), count("removed"))
    }
}
