//! The full comparison of two runs: each changed screen before, after and overlaid.
use crate::{
    i18n,
    options::ViewMode,
    store::DiffCellEntry,
    view::{
        DuiDesktopView, short_run_id,
        widgets::{Framed, act, choice, column, empty_stage, row, small},
    },
};
use gpui_kit::{
    Context, Div, ImageSource, RenderImage, Stateful,
    base::StyledExt,
    component::{button::Button, label::Label},
    div, img,
    prelude::*,
    px,
};
use std::{path::PathBuf, sync::Arc};

/// The most changed screens the comparison lists.
const MOST_CHANGES: usize = 12;
/// The most earlier runs offered to compare with.
const MOST_PEERS: usize = 3;

impl DuiDesktopView {
    pub(in crate::view) fn render_diff_stage(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let Some(run) = self.active_run() else {
            return empty_stage("desktop-diff-empty", tr.workspace_empty, &p);
        };
        let project = run.project_id.clone();
        let runs = self.workspace.runs.iter().enumerate();
        let peers: Vec<usize> = runs
            .filter(|(idx, run)| *idx != self.selected_run && run.project_id == project)
            .map(|(idx, _)| idx)
            .collect();
        if peers.is_empty() {
            return empty_stage("desktop-diff-need-two", tr.need_two_runs, &p);
        }
        self.ensure_diff_loaded();
        let entries = self.diff_entries.clone();
        let list = column()
            .id("desktop-diff-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p_3()
            .gap_3();
        let list = if entries.is_empty() {
            let text = Label::new(tr.no_changes).text_sm();
            list.child(
                div()
                    .p_6()
                    .rounded_xl()
                    .framed(p.glass_line, p.glass)
                    .child(text.text_color(p.muted_foreground)),
            )
        } else {
            let shown = entries.iter().take(MOST_CHANGES).enumerate();
            list.children(shown.map(|(idx, entry)| self.diff_card(idx, entry)))
        };
        column()
            .id("desktop-diff-stage")
            .flex_1()
            .h_full()
            .child(self.diff_header(&peers, entries.len(), cx))
            .child(list)
    }

    fn run_name(&self, idx: usize) -> String {
        let run = &self.workspace.runs[idx];
        format!("{} · {}", run.project_name, short_run_id(&run.id))
    }

    fn diff_header(&self, peers: &[usize], changed: usize, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let back = Button::new("diff-back-overview")
            .label(format!("← {}", tr.back_to_overview))
            .outline()
            .on_click(act(cx, |this| this.view_mode = ViewMode::Overview));
        let title = Label::new(tr.diff_title)
            .text_sm()
            .font_semibold()
            .text_color(p.foreground);
        let befores = peers.iter().take(MOST_PEERS).map(|&idx| {
            choice(
                format!("diff-before-{idx}"),
                self.run_name(idx),
                self.compare_run == Some(idx),
            )
            .on_click(act(cx, move |this| this.compare_with(idx)))
        });
        let before = column()
            .gap_1()
            .child(small(tr.before_capture, p.muted_foreground))
            .child(row().gap_1().children(befores));
        let run = self.run_name(self.selected_run);
        let after = column()
            .gap_1()
            .child(small(tr.after_capture, p.muted_foreground))
            .child(small(run, p.foreground).font_semibold());
        row()
            .mx_3()
            .mt_2()
            .px_4()
            .py_3()
            .rounded_xl()
            .framed(p.glass_line, p.glass)
            .justify_between()
            .gap_3()
            .child(row().gap_3().child(back).child(title))
            .child(row().gap_3().child(before).child(after))
            .child(small(format!("{changed} changed"), p.muted_foreground))
    }

    fn diff_card(&mut self, idx: usize, entry: &DiffCellEntry) -> Stateful<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let mut picture = |blob: &Option<PathBuf>| {
            let path = blob.as_deref()?;
            self.images.get_or_decode(path)
        };
        let before = picture(&entry.before_blob);
        let after = picture(&entry.after_blob);
        let mut facts = format!("{} · {} px · {}", entry.path, entry.width_px, entry.kind);
        if let (Some(pixels), Some(percent)) = (entry.changed_pixels, entry.diff_percent) {
            facts += &format!(" · {pixels} px ({percent:.2}%)");
        }
        column()
            .id(format!("diff-card-{idx}"))
            .p_4()
            .rounded_xl()
            .framed(p.glass_line, p.glass)
            .gap_3()
            .child(small(facts, p.foreground).font_semibold())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(self.diff_picture(tr.before, before, false))
                    .child(self.diff_picture(tr.after, after, false))
                    .child(self.diff_picture(tr.overlay, entry.overlay.clone(), true)),
            )
    }

    /// One side of a changed screen, or a dash where the run has no picture of it.
    fn diff_picture(
        &self,
        title: &'static str,
        image: Option<Arc<RenderImage>>,
        marked: bool,
    ) -> Div {
        const WIDTH: f32 = 260.0;
        const HEIGHT: f32 = 176.0;
        let p = self.pal();
        let frame = |line| {
            div()
                .w(px(WIDTH))
                .h(px(HEIGHT))
                .rounded_md()
                .framed(line, p.card)
        };
        let body = match image {
            Some(image) => frame(if marked { p.primary } else { p.border })
                .overflow_hidden()
                .child(img(ImageSource::Render(image)).w(px(WIDTH)).h(px(HEIGHT))),
            None => frame(p.glass_line)
                .centered()
                .child(small("—", p.muted_foreground)),
        };
        column()
            .gap_1()
            .child(small(title, p.muted_foreground))
            .child(body)
    }
}
