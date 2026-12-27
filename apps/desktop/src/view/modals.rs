//! The two dialogs over the window: the run picker and the map options.
use super::{
    DuiDesktopView, short_run_id,
    title_room::TitlePart,
    widgets::{Framed, Seen, act, choice, column, hairline, row, short, small},
};
use crate::{i18n, store::ProjectGroup, tokens::Palette};
use gpui_kit::{
    Context, Div, MouseButton, Stateful, TestSupportExt,
    base::StyledExt,
    component::{
        button::{Button, ButtonVariants as _},
        label::Label,
    },
    div,
    prelude::*,
    px, relative,
};

/// The dimmed window behind a dialog. A click on it closes the dialog.
fn backdrop(id: &'static str, p: &Palette, cx: &Context<DuiDesktopView>) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(p.scrim)
        .centered()
        .on_mouse_down(MouseButton::Left, act(cx, DuiDesktopView::close_dialogs))
}

/// A dialog of a width, or as wide as the window leaves it. What it cannot show at once
/// scrolls.
fn panel(id: &'static str, width: f32, p: &Palette) -> Stateful<Div> {
    column()
        .id(id)
        .w(px(width))
        .max_w(relative(0.92))
        .max_h(relative(0.92))
        .overflow_y_scroll()
        .p_4()
        .rounded_xl()
        .framed(p.glass_line, p.card)
        .shadow_lg()
        .gap_3()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

fn heading(title: &'static str, p: &Palette, controls: impl IntoElement) -> Div {
    let title = Label::new(title)
        .text_sm()
        .font_semibold()
        .text_color(p.foreground);
    row()
        .flex_wrap()
        .justify_between()
        .gap_2()
        .child(title)
        .child(controls)
}

impl DuiDesktopView {
    pub(super) fn render_work_picker_modal(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let groups = self.workspace.project_groups();
        let list = column()
            .id("work-picker-scroll")
            .max_h(px(420.0))
            .overflow_y_scroll()
            .gap_3()
            .children(groups.iter().map(|group| self.picker_group(group, cx)));
        let controls = row()
            .gap_2()
            .child(
                Button::new("picker-open-diff")
                    .label(tr.compare_captures)
                    .outline()
                    .on_click(act(cx, Self::open_diff)),
            )
            .child(
                Button::new("picker-refresh")
                    .label(tr.refresh)
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
            );
        backdrop("work-picker-backdrop", &p, cx).child(
            panel("work-picker-dialog", 460.0, &p)
                .child(heading(tr.select_workspace, &p, controls))
                .child(list)
                .test_support(),
        )
    }

    fn picker_group(&self, group: &ProjectGroup, cx: &mut Context<Self>) -> Div {
        let title = format!("{} ({})", group.project_name, group.run_indices.len());
        let runs = group.run_indices.iter().take(8);
        column()
            .gap_1()
            .child(
                short(title.clone(), self.pal().muted_foreground)
                    .id(title)
                    .font_semibold(),
            )
            .children(runs.map(|&idx| self.picker_run(idx, cx)))
    }

    fn picker_run(&self, idx: usize, cx: &mut Context<Self>) -> Seen<Div> {
        let p = self.pal();
        let run = &self.workspace.runs[idx];
        let (total, verified, _, _) = run.counts();
        let branch = run.branch.as_deref().unwrap_or("main");
        let name = format!("{} · {branch}", short_run_id(&run.id));
        let counts = format!(
            "{} · {verified}/{total}",
            self.lang.screens(run.screens.len())
        );
        let line = if idx == self.selected_run {
            p.primary
        } else {
            p.glass_line
        };
        row()
            .id(format!("picker-run-{idx}"))
            .w_full()
            .px_3()
            .py_2()
            .rounded_md()
            .framed(line, p.glass_surface)
            .cursor_pointer()
            .justify_between()
            .gap_2()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.select_run(idx, cx)),
            )
            .child(short(name, p.foreground).font_semibold())
            .child(small(counts, p.muted_foreground).flex_shrink_0())
            .test_support()
    }

    pub(super) fn render_map_options_modal(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let widths = self
            .active_run()
            .map_or_else(|| vec![1280], |run| run.width_choices(self.selected_width));
        let has_widths = !widths.is_empty();
        let width_buttons = widths.into_iter().map(|w| {
            choice(
                format!("opt-width-{w}"),
                format!("{w} px"),
                w == self.selected_width,
            )
            .on_click(act(cx, move |this| {
                this.options_open = false;
                this.choose_width(w);
            }))
        });
        let width_row = div().flex().flex_wrap().gap_2().children(width_buttons);
        let close = Button::new("opt-close")
            .label(tr.close)
            .ghost()
            .on_click(act(cx, Self::close_dialogs));
        let evidence = (!self.title_shows(TitlePart::Evidence)).then(|| {
            let (label, on) = self.evidence_switch();
            let evidence = choice("capture-evidence-toggle", label, on);
            row().child(evidence.on_click(act(cx, Self::toggle_evidence)))
        });
        let compare = self.compare_options(cx);
        let has_view = evidence.is_some() || compare.is_some();
        let actions = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("opt-compare")
                    .label(tr.compare_captures)
                    .outline()
                    .on_click(act(cx, Self::open_diff)),
            )
            .child(
                Button::new("opt-refresh")
                    .label(tr.refresh)
                    .outline()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.options_open = false;
                        this.reload(cx);
                    })),
            );
        backdrop("map-options-backdrop", &p, cx).child(
            panel("map-options-dialog", 340.0, &p)
                .child(heading(tr.map_options, &p, close))
                .when(has_widths, |panel| {
                    panel
                        .child(small(tr.widths, p.muted_foreground))
                        .child(width_row)
                        .child(hairline(&p))
                })
                .children(compare)
                .children(evidence)
                .when(has_view, |panel| panel.child(hairline(&p)))
                .child(actions)
                .test_support(),
        )
    }
}
