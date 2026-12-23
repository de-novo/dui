//! The floating glass rail on the left: the run on show, the language and the theme.
use super::{
    DuiDesktopView, run_version,
    widgets::{Framed, act, column, row, small},
};
use crate::i18n;
use gpui_kit::{
    Context, Div, MouseButton, Stateful, base::StyledExt, component::label::Label, div, prelude::*,
    px,
};

impl DuiDesktopView {
    pub(super) fn render_workspace_rail(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let theme = if self.dark_mode {
            tr.theme_dark
        } else {
            tr.theme_light
        };
        let fold = if self.rail_collapsed { "▸" } else { "◧" };
        let language = self
            .rail_row("rail-lang-switch", "🌐", self.lang.display_name(), true)
            .on_mouse_down(
                MouseButton::Left,
                act(cx, |this| this.lang = this.lang.next()),
            );
        let theme = self
            .rail_row("rail-theme-switch", self.theme_sign(), theme, true)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.toggle_theme(None, cx)),
            );
        let collapse = self
            .rail_row("rail-collapse-toggle", fold, tr.collapse_rail, false)
            .on_mouse_down(MouseButton::Left, act(cx, Self::toggle_rail));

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
                    .size_full()
                    .p_2()
                    .rounded_xl()
                    .framed(p.sidebar_line, p.sidebar)
                    .shadow_md()
                    .gap_1()
                    .child(self.rail_wordmark())
                    .child(self.rail_run(cx))
                    .child(div().flex_1())
                    .child(language)
                    .child(div().h(px(16.0)))
                    .child(theme)
                    .child(collapse),
            )
    }

    fn rail_wordmark(&self) -> Div {
        let p = self.pal();
        let name = if self.rail_collapsed { "d" } else { "dui" };
        div()
            .flex()
            .items_baseline()
            .px_2()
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
    fn rail_run(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.pal();
        let line = |id| div().id(id).w_full().px_2().py_2().rounded_md();
        let Some(run) = self.active_run() else {
            let text = i18n::strings(self.lang).select_workspace;
            return line("rail-workspace-empty").child(small(text, p.sidebar_muted));
        };
        let open = !self.rail_collapsed;
        let names = open.then(|| {
            column()
                .overflow_hidden()
                .child(
                    Label::new(run.project_name.clone())
                        .text_sm()
                        .font_semibold()
                        .text_color(p.sidebar_foreground),
                )
                .child(small(run_version(run), p.sidebar_muted))
        });
        line("rail-workspace-switch")
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .on_mouse_down(MouseButton::Left, act(cx, Self::toggle_picker))
            .child(
                row()
                    .gap_2()
                    .overflow_hidden()
                    .child(Label::new("📁").text_sm().text_color(p.sidebar_muted))
                    .children(names),
            )
            .when(open, |el| el.child(small("↕", p.sidebar_muted)))
    }

    /// A line at the foot of the rail. A collapsed rail keeps only its sign.
    fn rail_row(
        &self,
        id: &'static str,
        sign: &'static str,
        name: &'static str,
        opens: bool,
    ) -> Stateful<Div> {
        let color = self.pal().sidebar_muted;
        let open = !self.rail_collapsed;
        row()
            .id(id)
            .w_full()
            .px_2()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .justify_between()
            .child(
                row()
                    .gap_2()
                    .child(small(sign, color))
                    .when(open, |el| el.child(small(name, color))),
            )
            .when(open && opens, |el| el.child(small("⌄", color)))
    }
}
