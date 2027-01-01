//! The panels and buttons around the map, and what they share.

mod comments_tab;
mod diff_tab;
mod inspect_tab;
mod issue_lines;
mod link_bar;
mod map;
mod rail;
mod replay;
pub(super) use link_bar::LINK_BAR;

use super::{Action, INSET, InspectorTab, PANEL, TOP, Viewer, evidence::DiffKind};
use gpui::{prelude::*, *};

pub(super) struct Palette {
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub link: u32,
    pub accent: u32,
    pub added: u32,
    pub removed: u32,
    pub info: u32,
    pub surface: u32,
    background: u32,
    secondary: u32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                text: 0xf1f1f1,
                muted: 0x303030,
                border: 0x444444,
                link: 0xbdbdbd,
                accent: 0xef803f,
                added: 0x4ade80,
                removed: 0xf87171,
                info: 0x60a5fa,
                surface: 0x202020,
                background: 0x171717,
                secondary: 0xbdbdbd,
            }
        } else {
            Self {
                text: 0x191919,
                muted: 0xeeeeee,
                border: 0xd4d4d4,
                link: 0x717171,
                accent: 0xef803f,
                added: 0x16a34a,
                removed: 0xdc2626,
                info: 0x2563eb,
                surface: 0xffffff,
                background: 0xf8f8f8,
                secondary: 0x565656,
            }
        }
    }

    pub fn diff_color(&self, kind: DiffKind) -> u32 {
        match kind {
            DiffKind::Changed => self.accent,
            DiffKind::Added => self.added,
            DiffKind::Removed => self.removed,
        }
    }

    fn notice(&self, text_size: f32, text: String) -> Div {
        div()
            .text_size(px(text_size))
            .text_color(rgb(self.secondary))
            .p(px(8.))
            .rounded(px(6.))
            .bg(rgb(self.muted))
            .child(text)
    }
}

fn glass(dark: bool) -> Div {
    div()
        .occlude()
        .rounded(px(12.))
        .border_1()
        .border_color(rgba(if dark { 0xffffff21 } else { 0x19191920 }))
        .bg(rgba(if dark { 0x202020ed } else { 0xfdfdfdeb }))
        .shadow_md()
}

fn mark(compact: bool) -> Div {
    div()
        .flex()
        .items_center()
        .text_size(px(21.))
        .font_weight(FontWeight::BOLD)
        .child(if compact { "d" } else { "dui" })
        .child(div().text_color(rgb(0xef803f)).child("."))
}

/// A bold title over a part of the inspector.
fn heading(text: &'static str, color: u32) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(color))
        .child(text)
}

impl Viewer {
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        div()
            .id(id)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .h(px(44.))
            .min_w(px(44.))
            .px(px(12.))
            .rounded(px(6.))
            .bg(rgb(p.muted))
            .hover(move |s| s.bg(rgb(p.border)))
            .on_click(
                cx.listener(move |this, _, window, cx| this.action(action.clone(), window, cx)),
            )
            .child(label.into())
    }

    fn pill(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::new(self.dark());
        let mut button = div();
        let inspector = matches!(
            action,
            Action::SlotValue(..)
                | Action::ListCount(..)
                | Action::SaveValueSet(_)
                | Action::ApplyValueSet(_)
                | Action::DeleteValueSet(_)
                | Action::State(_)
                | Action::Overlay(_)
                | Action::SelectScreen(_)
                | Action::ReplaySource
                | Action::TryAgain
        );
        if inspector {
            let mut nav = self.inspector_focus.borrow_mut();
            let index = nav.visible;
            nav.visible += 1;
            if nav.controls.len() == index {
                // The desktop GPUI root handles Tab before key events reach the viewer.
                nav.controls
                    .push((cx.focus_handle().tab_stop(true), Default::default()));
            }
            let center = nav.controls[index].1.clone();
            button = button.on_children_prepainted(move |children, _, _| {
                if let Some(label) = children.first() {
                    center.set(label.center().y);
                }
            });
        }
        button
            .id(id)
            .when(inspector, |button| {
                let nav = self.inspector_focus.borrow();
                button
                    .track_focus(&nav.controls[nav.visible - 1].0)
                    .focus(|style| style.border_2().border_color(rgb(p.text)))
            })
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .h(px(30.))
            .px(px(10.))
            .rounded(px(6.))
            .text_size(px(12.))
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .bg(rgb(if active { p.accent } else { p.muted }))
            .text_color(rgb(if active { 0x21170f } else { p.text }))
            .hover(move |s| s.bg(rgb(if active { p.accent } else { p.border })))
            .on_click(
                cx.listener(move |this, _, window, cx| this.action(action.clone(), window, cx)),
            )
            .child(label.into())
    }

    fn tool(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.button(id, label, action, cx)
            .min_w(px(34.))
            .h(px(34.))
            .px(px(6.))
            .text_size(px(13.))
            .bg(rgba(0x00000000))
    }

    fn inspector(&self, window: &Window, cx: &mut Context<Self>, i: usize) -> impl IntoElement {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let diff_label = match &self.archive.diff {
            Some(diff) => format!("Diff · {}", diff.summary.changed + diff.summary.added),
            None => "Diff".into(),
        };
        let comments_label = if self.archive.comments.is_empty() {
            "Comments".into()
        } else {
            format!("Comments · {}", self.archive.comments.len())
        };
        let tabs = div()
            .flex()
            .flex_none()
            .gap(px(6.))
            .px(px(14.))
            .pb(px(8.))
            .border_b_1()
            .border_color(rgb(p.border))
            .child(self.pill(
                "tab-inspect",
                "Inspect",
                self.tab == InspectorTab::Inspect,
                Action::Tab(InspectorTab::Inspect),
                cx,
            ))
            .child(self.pill(
                "tab-diff",
                diff_label,
                self.tab == InspectorTab::Diff,
                Action::Tab(InspectorTab::Diff),
                cx,
            ))
            .child(self.pill(
                "tab-comments",
                comments_label,
                self.tab == InspectorTab::Comments,
                Action::Tab(InspectorTab::Comments),
                cx,
            ));

        let body = match self.tab {
            InspectorTab::Inspect => self.inspect_body(window, cx, i),
            InspectorTab::Diff => self.diff_body(cx, i),
            InspectorTab::Comments => self.comments_body(cx, i),
        };

        glass(self.dark())
            .absolute()
            .right(px(INSET))
            .bottom(px(if self.small(window) { 60. } else { INSET }))
            .overflow_hidden()
            .flex()
            .flex_col()
            .when(self.small(window), |s| {
                // The sheet lies over the map, which must not shine through its text.
                s.left(px(INSET))
                    .h(self.sheet_height(window))
                    .bg(rgb(p.surface))
            })
            .when(!self.small(window), |s| s.w(px(PANEL)).top(px(TOP)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .p(px(8.))
                    .pl(px(14.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(18.))
                                    .child(card.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(rgb(p.secondary))
                                    .child(card.route.clone()),
                            ),
                    )
                    .child(
                        self.button("close", "Hide", Action::ToggleInspector, cx)
                            .flex_none(),
                    ),
            )
            .when(!self.archive.is_replay(), |s| s.child(tabs))
            .child(body.flex_1())
            .when(cfg!(target_family = "wasm"), |s| {
                // Leave room for the native DOM controls that sit over the panel.
                let composer = self.tab == InspectorTab::Comments && self.writable_comments();
                s.child(div().flex_none().h(px(if composer { 176. } else { 60. })))
            })
    }
}
