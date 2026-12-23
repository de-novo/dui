//! The floating glass rail on the left: the run on show, the language and the theme.
use super::{
    DuiDesktopView, run_version,
    widgets::{Framed, Seen, act, button_named, column, row, short, sign, small},
};
use crate::i18n;
use gpui_kit::{
    Context, Div, MouseButton, Stateful, TestSupportExt, base::StyledExt, component::label::Label,
    div, prelude::*, px,
};

impl DuiDesktopView {
    pub(super) fn render_workspace_rail(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let (fold, fold_name) = if self.rail_collapsed {
            ("▸", tr.expand_rail)
        } else {
            ("◧", tr.collapse_rail)
        };
        let name = self.lang.display_name();
        let look = self.rail_row("rail-lang-switch", "🌐", name, true);
        let language = button_named(look, name, act(cx, |this| this.lang = this.lang.next()));
        let name = self.theme_name();
        let look = self.rail_row("rail-theme-switch", self.theme_sign(), name, true);
        let theme = button_named(
            look,
            name,
            cx.listener(|this, _, _, cx| this.toggle_theme(None, cx)),
        );
        let look = self.rail_row("rail-collapse-toggle", fold, fold_name, false);
        let collapse = button_named(look, fold_name, act(cx, Self::toggle_rail));

        // Over other text the rail lets nothing shine through.
        let drawer = self.narrow() && !self.rail_collapsed;
        let fill = if drawer { p.card } else { p.sidebar };
        div()
            .id("workspace-rail")
            .w(px(self.rail_width()))
            .h_full()
            .flex_shrink_0()
            .p_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                column()
                    .id("rail-panel")
                    .size_full()
                    .py_2()
                    .map(|el| {
                        if self.rail_collapsed {
                            el.px_1()
                        } else {
                            el.px_2()
                        }
                    })
                    .rounded_xl()
                    .framed(p.sidebar_line, fill)
                    .shadow_md()
                    .gap_1()
                    .child(self.rail_wordmark())
                    .child(self.rail_run(cx))
                    .child(div().flex_1())
                    .child(language)
                    .child(div().h(px(16.0)))
                    .child(theme)
                    .child(collapse)
                    .test_support(),
            )
    }

    fn rail_wordmark(&self) -> Div {
        let p = self.pal();
        let name = if self.rail_collapsed { "d" } else { "dui" };
        div()
            .flex()
            .items_baseline()
            .map(|el| {
                if self.rail_collapsed {
                    el.justify_center()
                } else {
                    el.px_2()
                }
            })
            .pt_2()
            .pb_3()
            .child(
                Label::new(name)
                    .text_xl()
                    .font_bold()
                    .text_color(p.sidebar_foreground),
            )
            .child(Label::new(".").text_xl().font_bold().text_color(p.primary))
    }

    /// The run on show, which opens the run picker.
    fn rail_run(&self, cx: &mut Context<Self>) -> Seen<Div> {
        let p = self.pal();
        let line = |id| self.rail_line(row().id(id).w_full().py_2().rounded_md());
        let Some(run) = self.active_run() else {
            let text = i18n::strings(self.lang).select_workspace;
            let text = (!self.rail_collapsed).then(|| small(text, p.sidebar_muted));
            return line("rail-workspace-empty").children(text).test_support();
        };
        let open = !self.rail_collapsed;
        let names = open.then(|| {
            column()
                .min_w_0()
                .child(
                    Label::new(run.project_name.clone())
                        .truncate()
                        .text_sm()
                        .font_semibold()
                        .text_color(p.sidebar_foreground),
                )
                .child(short(run_version(run), p.sidebar_muted))
        });
        let look = line("rail-workspace-switch")
            .gap_2()
            .child(
                row()
                    .min_w_0()
                    .gap_2()
                    .child(sign("📁", p.sidebar_muted).text_sm())
                    .children(names),
            )
            .when(open, |el| el.child(sign("↕", p.sidebar_muted)));
        let name = i18n::strings(self.lang).select_workspace;
        let name = format!("{name}: {}", self.run_title(run));
        button_named(look, name, act(cx, Self::toggle_picker))
    }

    /// Spreads a line over the open rail, or centers its sign in the folded one.
    fn rail_line<E: Styled>(&self, line: E) -> E {
        if self.rail_collapsed {
            line.justify_center()
        } else {
            line.px_2().justify_between()
        }
    }

    /// A line at the foot of the rail. A collapsed rail keeps only its sign.
    fn rail_row(
        &self,
        id: &'static str,
        mark: &'static str,
        name: &'static str,
        opens: bool,
    ) -> Stateful<Div> {
        let color = self.pal().sidebar_muted;
        let open = !self.rail_collapsed;
        self.rail_line(row().id(id).w_full().py_2().rounded_md())
            .child(
                row()
                    .min_w_0()
                    .gap_2()
                    .child(sign(mark, color))
                    .when(open, |el| el.child(short(name, color))),
            )
            .when(open && opens, |el| el.child(sign("⌄", color)))
    }
}
