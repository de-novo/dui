//! The pieces the parts of the window share.
use super::DuiDesktopView;
use crate::tokens::Palette;
use gpui_kit::{
    App, ClickEvent, Context, Div, ElementId, Hsla, MouseButton, Role, SharedString, Stateful,
    TestSupportExt, Window,
    base::{ObservedElement, StyledExt},
    component::{
        button::{Button, ButtonVariants as _},
        label::Label,
    },
    div,
    prelude::*,
    px,
};

/// An event handler that changes the view and draws it again.
pub(super) fn act<E: 'static>(
    cx: &Context<DuiDesktopView>,
    change: impl Fn(&mut DuiDesktopView) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    cx.listener(move |this, _: &E, _, cx| {
        change(this);
        cx.notify();
    })
}

/// An element the tests can find.
pub(super) type Seen<E> = ObservedElement<Stateful<E>>;

/// Make `el` a button that a screen reader calls `name`. The press ends here, so a button on
/// the map or the title bar moves neither.
pub(super) fn button_named(
    el: Stateful<Div>,
    name: impl Into<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Seen<Div> {
    el.role(Role::Button)
        .aria_label(name)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(press)
        .test_support()
}

/// Text in the size of nearly every label.
#[track_caller]
pub(super) fn small(text: impl Into<SharedString>, color: Hsla) -> Label {
    Label::new(text).text_xs().text_color(color)
}

pub(super) fn row() -> Div {
    div().flex().items_center()
}

pub(super) fn column() -> Div {
    div().flex().flex_col()
}

pub(super) trait Framed: Styled + Sized {
    fn framed(self, line: Hsla, fill: Hsla) -> Self {
        self.border_1().border_color(line).bg(fill)
    }

    /// The frame of a control on a glass panel.
    fn glass(self, p: &Palette) -> Self {
        self.framed(p.glass_line, p.glass_surface)
    }

    fn centered(self) -> Self {
        self.flex().items_center().justify_center()
    }
}

impl<T: Styled> Framed for T {}

/// Text on one line that ends in an ellipsis where its room ends.
#[track_caller]
pub(super) fn short(text: impl Into<SharedString>, color: Hsla) -> Label {
    small(text, color).min_w_0().truncate()
}

/// A sign on a button. The button's name says what it means, so it is no label of its own.
pub(super) fn sign(text: &'static str, color: Hsla) -> Seen<Div> {
    div()
        .id(text)
        .text_xs()
        .text_color(color)
        .child(text)
        .test_support()
}

/// A square that holds one sign.
pub(super) fn square(id: impl Into<ElementId>, side: f32) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(side))
        .h(px(side))
        .flex_shrink_0()
        .rounded_md()
        .centered()
}

/// The look of a round button that is filled while `on`, and `idle` is its text color
/// otherwise.
pub(super) fn pill(
    id: &'static str,
    label: impl Into<SharedString>,
    on: bool,
    idle: Hsla,
    p: &Palette,
) -> Stateful<Div> {
    let (line, fill, text) = if on {
        (p.primary, p.primary, p.primary_foreground)
    } else {
        (p.glass_line, p.glass_surface, idle)
    };
    div()
        .id(id)
        .flex_shrink_0()
        .px_2()
        .py_0p5()
        .rounded_full()
        .framed(line, fill)
        .child(short(label, text).font_semibold())
}

/// A button of a group in which `on` marks the current choice.
pub(super) fn choice(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Button {
    let button = Button::new(id).label(label).max_w_full();
    if on {
        button.primary()
    } else {
        button.outline()
    }
}

/// A line across a panel.
pub(super) fn hairline(p: &Palette) -> Div {
    div().h(px(1.0)).w_full().bg(p.glass_line)
}

/// A stage that only says why there is nothing to show.
pub(super) fn empty_stage(id: &'static str, text: &'static str, p: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .h_full()
        .centered()
        .child(Label::new(text).text_color(p.muted_foreground))
}
