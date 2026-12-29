//! The native title bar strip: the run on show, the review and diff pills, the capture width,
//! the theme and the map options. What does not fit is left to the map options.
use super::{
    DuiDesktopView, run_version,
    title_room::{BAR_START, RUN_NAME, TitlePart},
    widgets::{Framed, Seen, act, button_named, pill, row, short, sign, small, square},
};
use crate::{i18n, store::RunItem};
use gpui_kit::{
    Context, Div, MouseButton, TestSupportExt,
    base::StyledExt,
    component::{TitleBar, label::Label},
    div,
    prelude::*,
    px,
};

impl DuiDesktopView {
    pub(super) fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal();
        TitleBar::new()
            .bg(p.sidebar)
            .border_color(p.sidebar_line)
            .pl(px(BAR_START))
            .child(
                row()
                    .w(px(self.title_room()))
                    .justify_between()
                    .gap_2()
                    .child(self.title_run(cx))
                    .child(self.title_pills(cx))
                    .child(self.title_controls(cx)),
            )
    }

    pub(super) fn run_title(&self, run: &RunItem) -> String {
        format!("{} · {}", run.project_name, run_version(run))
    }

    fn title_run(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let (fold, fold_name) = if self.rail_collapsed {
            ("▸", tr.expand_rail)
        } else {
            ("◧", tr.collapse_rail)
        };
        let wordmark = Label::new("dui")
            .text_sm()
            .font_bold()
            .text_color(p.sidebar_foreground);
        let run_button = self.active_run().map(|run| {
            let name = self.run_title(run);
            let button = row()
                .id("titlebar-workspace-btn")
                .min_w_0()
                .px_2()
                .py_0p5()
                .rounded_md()
                .glass(&p)
                .gap_1()
                .child(
                    short(name.clone(), p.foreground)
                        .font_medium()
                        .max_w(px(RUN_NAME)),
                )
                .child(sign("↕", p.muted_foreground));
            let name = format!("{}: {name}", tr.select_workspace);
            button_named(button, name, act(cx, Self::toggle_picker))
        });
        let rail = square("titlebar-rail-toggle", 24.0).child(sign(fold, p.sidebar_muted));
        row()
            .min_w_0()
            .gap_2()
            .child(button_named(rail, fold_name, act(cx, Self::toggle_rail)))
            // The rail beside it carries the wordmark too.
            .when(!self.narrow(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_baseline()
                        .child(wordmark)
                        .child(Label::new(".").text_sm().font_bold().text_color(p.primary)),
                )
            })
            .children(run_button)
    }

    fn title_pills(&self, cx: &mut Context<Self>) -> Div {
        row()
            .flex_shrink_0()
            .gap_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(self.comment_count())
            .when(self.title_shows(TitlePart::Evidence), |el| {
                let (label, on) = self.evidence_switch();
                let look = pill(
                    "capture-evidence-toggle",
                    label,
                    on,
                    self.pal().muted_foreground,
                    &self.pal(),
                );
                el.child(button_named(look, label, act(cx, Self::toggle_evidence)))
            })
            .when(self.title_shows(TitlePart::Compare), |el| {
                el.children(self.render_canvas_diff_bar(cx))
            })
    }

    pub(super) fn evidence_switch(&self) -> (&'static str, bool) {
        let label = i18n::strings(self.lang).capture_evidence;
        (label, self.show_capture_evidence)
    }

    pub(super) fn open_comments(&self) -> usize {
        self.active_run().map_or(0, |run| {
            let comments = self.workspace.comments.iter();
            comments
                .filter(|c| c.project_id == run.project_id && c.status == "open")
                .count()
        })
    }

    /// The number of open review comments, as `apps/canvas` showed it in `.audit-summary-pill`.
    fn comment_count(&self) -> Option<Seen<Div>> {
        let p = self.pal();
        let open = self.open_comments();
        let words = self.title_shows(TitlePart::CommentWords);
        let text = if words {
            self.lang.open_comments(open)
        } else {
            format!("● {open}")
        };
        (open > 0).then(|| {
            row()
                .id("desktop-audit-pill")
                .map(|el| if words { el.px_3() } else { el.px_2() })
                .py_1()
                .rounded_full()
                .framed(p.glass_line, p.glass)
                .shadow_md()
                .child(small(text, p.primary).font_semibold())
                .test_support()
        })
    }

    fn title_controls(&self, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let theme = self.title_shows(TitlePart::Theme).then(|| {
            let look = square("titlebar-theme-btn", 24.0)
                .glass(&p)
                .child(sign(self.theme_sign(), p.muted_foreground));
            button_named(
                look,
                self.theme_name(),
                cx.listener(|this, _, window, cx| this.toggle_theme(Some(window), cx)),
            )
        });
        let options = row()
            .id("titlebar-options-btn")
            .flex_shrink_0()
            .px_2()
            .py_0p5()
            .rounded_md()
            .glass(&p)
            .gap_1()
            .child(sign("⊶", p.muted_foreground))
            .child(small(tr.map_options, p.foreground));
        let options = button_named(options, tr.map_options, act(cx, Self::toggle_options));
        row()
            .flex_shrink_0()
            .gap_1p5()
            .children(self.width_switch(cx))
            .children(theme)
            .child(options)
    }

    /// The run's first capture widths, one click each.
    fn width_switch(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.pal();
        let widths = self.active_run()?.width_choices(self.selected_width);
        if widths.is_empty() || !self.title_shows(TitlePart::Widths) {
            return None;
        }
        let buttons = widths.into_iter().take(4).map(|w| {
            let active = w == self.selected_width;
            let text = if active {
                p.background
            } else {
                p.muted_foreground
            };
            let look = div()
                .id(format!("titlebar-width-{w}"))
                .px_1p5()
                .py_0p5()
                .rounded_sm()
                .when(active, |el| el.bg(p.foreground))
                .child(small(format!("{w}px"), text).font_medium());
            button_named(
                look,
                format!("{w}px"),
                act(cx, move |this| this.choose_width(w)),
            )
        });
        let frame = row().gap_0p5().p_0p5().rounded_md().glass(&p);
        Some(frame.children(buttons))
    }
}
