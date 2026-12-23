//! The native title bar strip: the run on show, the review and diff pills, the capture width,
//! the theme and the map options.
use super::{
    DuiDesktopView, run_version,
    widgets::{Framed, act_here, pill, row, small, square},
};
use crate::i18n;
use gpui_kit::{
    Context, Div, MouseButton, Stateful,
    base::StyledExt,
    component::{TitleBar, label::Label},
    div,
    prelude::*,
};

impl DuiDesktopView {
    pub(super) fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal();
        TitleBar::new()
            .bg(p.sidebar)
            .border_color(p.sidebar_line)
            .child(self.title_run(cx))
            .child(self.title_pills(cx))
            .child(self.title_controls(cx))
    }

    fn title_run(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let sign = if self.rail_collapsed { "▸" } else { "◧" };
        let wordmark = Label::new("dui")
            .text_sm()
            .font_bold()
            .text_color(p.sidebar_foreground);
        let run_button = self.active_run().map(|run| {
            let name = format!("{} · {}", run.project_name, run_version(run));
            row()
                .id("titlebar-workspace-btn")
                .px_2()
                .py_0p5()
                .rounded_md()
                .glass(&p)
                .cursor_pointer()
                .gap_1()
                .on_mouse_down(MouseButton::Left, act_here(cx, Self::toggle_picker))
                .child(small(name, p.foreground).font_medium())
                .child(small("↕", p.muted_foreground))
        });
        row()
            .gap_2()
            .child(
                square("titlebar-rail-toggle", 24.0)
                    .on_mouse_down(MouseButton::Left, act_here(cx, Self::toggle_rail))
                    .child(small(sign, p.sidebar_muted)),
            )
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .child(wordmark)
                    .child(Label::new(".").text_sm().font_bold().text_color(p.primary)),
            )
            .children(run_button)
    }

    fn title_pills(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let evidence = self.show_capture_evidence;
        let evidence_label = i18n::strings(self.lang).capture_evidence;
        row()
            .gap_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.render_audit_pill())
            // The narrow top bar keeps its existing controls; `--capture-evidence` still applies.
            .when(!self.narrow(), |el| {
                let label = evidence_label;
                let id = "capture-evidence-toggle";
                el.child(
                    pill(id, label, evidence, p.muted_foreground, &p).on_mouse_down(
                        MouseButton::Left,
                        act_here(cx, |this| {
                            this.show_capture_evidence = !this.show_capture_evidence;
                        }),
                    ),
                )
            })
            .child(self.render_canvas_diff_bar(cx))
    }

    /// The number of open review comments, as `apps/canvas` showed it in `.audit-summary-pill`.
    fn render_audit_pill(&self) -> Stateful<Div> {
        let p = self.pal();
        let open = self.active_run().map_or(0, |run| {
            let comments = self.workspace.comments.iter();
            comments
                .filter(|c| c.project_id == run.project_id && c.status == "open")
                .count()
        });
        if open == 0 {
            return div().id("audit-pill-empty");
        }
        row()
            .id("desktop-audit-pill")
            .px_3()
            .py_1()
            .rounded_full()
            .framed(p.glass_line, p.glass)
            .shadow_md()
            .gap_3()
            .child(small(self.lang.open_comments(open), p.primary).font_semibold())
    }

    fn title_controls(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let theme = square("titlebar-theme-btn", 24.0)
            .glass(&p)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.toggle_theme(Some(window), cx);
                }),
            )
            .child(small(self.theme_sign(), p.muted_foreground));
        let options = row()
            .id("titlebar-options-btn")
            .px_2()
            .py_0p5()
            .rounded_md()
            .glass(&p)
            .cursor_pointer()
            .gap_1()
            .on_mouse_down(MouseButton::Left, act_here(cx, Self::toggle_options))
            .child(small("⊶", p.muted_foreground))
            .child(small(tr.map_options, p.foreground));
        row()
            .gap_1p5()
            .pr_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(self.width_switch(cx))
            .child(theme)
            .child(options)
    }

    /// The run's first capture widths, one click each.
    fn width_switch(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.pal();
        let widths = self.active_run()?.widths();
        if widths.is_empty() {
            return None;
        }
        let buttons = widths.into_iter().take(4).map(|w| {
            let active = w == self.selected_width;
            let text = if active {
                p.background
            } else {
                p.muted_foreground
            };
            div()
                .id(format!("titlebar-width-{w}"))
                .px_1p5()
                .py_0p5()
                .rounded_sm()
                .cursor_pointer()
                .when(active, |el| el.bg(p.foreground))
                .on_mouse_down(
                    MouseButton::Left,
                    act_here(cx, move |this| this.choose_width(w)),
                )
                .child(small(format!("{w}px"), text).font_medium())
        });
        let frame = row().gap_0p5().p_0p5().rounded_md().glass(&p);
        Some(frame.children(buttons))
    }
}
