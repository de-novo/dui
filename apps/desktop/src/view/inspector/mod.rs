//! The floating glass panel about the selected screen: its widths, what changed, what the
//! capture recorded, its links and the review comments.
mod change;
mod comments;
mod element;
mod evidence;

use super::{
    DuiDesktopView, INSPECTOR_WIDTH, route_short_name,
    widgets::{Framed, Seen, act, button_named, column, hairline, row, short, sign, small, square},
};
use crate::{
    i18n::{self, Strings},
    options::ViewMode,
    store::{CellItem, RunItem, ScreenItem},
    tokens::Palette,
};
use gpui_kit::{
    Context, Div, MouseButton, Stateful, TestSupportExt,
    base::StyledExt,
    component::{button::Button, label::Label},
    div,
    prelude::*,
    px,
};

/// The most links the panel lists.
const MOST_LINKS: usize = 6;

fn status_name(kind: &str, tr: &Strings) -> &'static str {
    match kind {
        "verified" => tr.verified,
        "unrenderable" => tr.unrenderable,
        _ => tr.unverified,
    }
}

/// A box of one topic in the panel.
fn topic(id: &'static str, p: &Palette) -> Stateful<Div> {
    column().id(id).p_2().rounded_md().glass(p)
}

/// A line of the panel that can be clicked.
fn line(id: String, p: &Palette) -> Seen<Div> {
    row()
        .id(id)
        .w_full()
        .px_3()
        .py_2()
        .rounded_md()
        .glass(p)
        .cursor_pointer()
        .justify_between()
        .gap_2()
        .test_support()
}

impl DuiDesktopView {
    pub(super) fn render_floating_inspector(
        &self,
        run: &RunItem,
        screen: &ScreenItem,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let comments = self.screen_comments(run, screen);
        let comments_title = format!("{} ({})", tr.review_comments, comments.len());
        let error = self.error_message.clone();
        let panel = column()
            .id("desktop-inspector")
            .size_full()
            .p_4()
            .rounded_xl()
            .framed(p.glass_line, if self.narrow() { p.card } else { p.glass })
            .shadow_lg()
            .overflow_y_scroll()
            .gap_3()
            .child(self.inspector_header(screen, cx))
            .when(!screen.cells.is_empty(), |panel| {
                self.inspector_widths(panel, screen, cx)
            })
            .children(self.change_box(screen))
            .children(self.evidence_box(screen))
            .children(self.element_box(screen, cx))
            .child(hairline(&p))
            .child(small(tr.links, p.muted_foreground))
            .child(self.inspector_links(run, screen, cx))
            .child(hairline(&p))
            .child(small(comments_title, p.muted_foreground))
            .child(self.comment_targets(screen, cx))
            .child(self.comment_composer(cx))
            .children(error.map(|error| small(error, p.primary)))
            .child(self.comment_list(&comments, cx))
            .test_support();
        div()
            .id("floating-inspector-wrapper")
            .w(px(INSPECTOR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .p_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(panel)
    }

    fn inspector_header(&self, screen: &ScreenItem, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let source = screen.native_source.as_ref().map(|origin| {
            let place = match origin.line {
                Some(line) => format!("{}:{line}", origin.source),
                None => origin.source.clone(),
            };
            small(place, p.muted_foreground)
        });
        let title = Label::new(route_short_name(&screen.path))
            .text_base()
            .font_bold()
            .text_color(p.foreground);
        let names = column()
            .min_w_0()
            .gap_1()
            .child(title)
            .child(small(screen.path.clone(), p.muted_foreground))
            .children(source)
            .child(small(i18n::strings(self.lang).archive, p.muted_foreground));
        let close =
            square("inspector-close-btn", 28.0).child(sign("✕", p.muted_foreground).text_sm());
        let close = button_named(
            close,
            i18n::strings(self.lang).close,
            act(cx, |this| {
                this.full_1x_detail = false;
                this.view_mode = ViewMode::Overview;
            }),
        );
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap_2()
            .child(names)
            .child(close)
    }

    fn inspector_widths(
        &self,
        panel: Stateful<Div>,
        screen: &ScreenItem,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let full = if self.full_1x_detail {
            tr.back_to_overview
        } else {
            tr.inspect_1x
        };
        let title = if screen.cells.len() > 2 {
            tr.states_and_widths
        } else {
            tr.widths
        };
        let cells = screen.cells.iter().enumerate();
        panel
            .child(
                Button::new("inspector-1x-toggle")
                    .label(full)
                    .outline()
                    .on_click(act(cx, |this| this.full_1x_detail = !this.full_1x_detail)),
            )
            .child(hairline(&p))
            .child(small(title, p.muted_foreground))
            .child(
                column()
                    .gap_2()
                    .children(cells.map(|(idx, cell)| self.width_line(idx, cell, cx))),
            )
    }

    fn width_line(&self, idx: usize, cell: &CellItem, cx: &mut Context<Self>) -> Seen<Div> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let status = if cell.status_kind == "verified" && cell.screen_evidence.is_some() {
            tr.capture_verified
        } else {
            status_name(&cell.status_kind, tr)
        };
        let width = cell.width_px;
        line(format!("insp-cell-{idx}"), &p)
            .when(idx == self.selected_cell, |el| {
                el.border_color(p.foreground)
            })
            .on_mouse_down(
                MouseButton::Left,
                act(cx, move |this| {
                    this.selected_cell = idx;
                    if this.selected_width != width {
                        this.selected_width = width;
                        this.fit_map();
                    }
                }),
            )
            .child(small(format!("{width} px"), p.foreground).font_semibold())
            .child(short(status, p.muted_foreground))
    }

    fn inspector_links(&self, run: &RunItem, screen: &ScreenItem, cx: &mut Context<Self>) -> Div {
        let p = self.pal();
        let links = column().gap_2();
        if screen.outgoing.is_empty() {
            let text = i18n::strings(self.lang).no_links;
            return links.child(small(text, p.muted_foreground));
        }
        let edges = screen.outgoing.iter().take(MOST_LINKS).enumerate();
        links.children(edges.map(|(idx, edge)| {
            let target = run.screens.iter().position(|s| s.path == edge.to_path);
            line(format!("insp-edge-{idx}"), &p)
                .child(short(format!("↗ {}", edge.to_path), p.foreground))
                .when_some(target, |el, target| {
                    el.on_mouse_down(
                        MouseButton::Left,
                        act(cx, move |this| this.show_screen(target)),
                    )
                })
        }))
    }
}
