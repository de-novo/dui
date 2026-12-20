use super::{Action, BAR, PANEL, Viewer, archive::location, paint::find};
use crate::{LengthValue, RValue};
use gpui::{prelude::*, *};

pub(super) struct Palette {
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub link: u32,
    pub accent: u32,
    surface: u32,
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
                surface: 0xffffff,
                background: 0xf8f8f8,
                secondary: 0x565656,
            }
        }
    }
}

fn style_value(value: &RValue) -> String {
    match value {
        RValue::Length(LengthValue::Px(n)) => format!("{n}px"),
        RValue::Length(LengthValue::Fraction(n)) => format!("{}%", n * 100.),
        RValue::Number(n) => n.to_string(),
        RValue::Color(n) => format!("#{n:08x}"),
        RValue::Keyword(s) => s.clone(),
        RValue::Tracks(v) | RValue::Transforms(v) | RValue::Position(v) | RValue::FillLayers(v) => {
            v.to_string()
        }
    }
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
            .on_click(cx.listener(move |this, _, window, cx| this.action(action, window, cx)))
            .child(label.into())
    }

    fn inspector(&self, window: &Window, cx: &mut Context<Self>, i: usize) -> impl IntoElement {
        let p = Palette::new(self.dark());
        let card = &self.archive.cards[i];
        let mut body = div()
            .id(("details", i))
            .flex()
            .flex_col()
            .gap(px(if self.small(window) { 8. } else { 12. }))
            .p(px(16.))
            .overflow_y_scroll();
        for (index, choice) in card.choices.iter().enumerate() {
            let label = choice.current.as_ref().map_or_else(
                || "Unknown".into(),
                |v| v.as_str().map_or_else(|| v.to_string(), str::to_owned),
            );
            body = body.child(
                self.button(
                    ("slot", index),
                    format!("{}   /   {label}   ›", choice.name),
                    Action::Slot(index),
                    cx,
                )
                .flex_none(),
            );
        }
        body = body.child(format!(
            "{} × {}  ·  Approximate",
            self.env.width, self.env.height
        ));
        match &card.frame {
            Err(error) => body = body.child(error.clone()).child(card.source.clone()),
            Ok(frame) => {
                let root = &frame.layout.tree.root;
                let node = self
                    .node
                    .as_ref()
                    .and_then(|id| find(root, id))
                    .unwrap_or(root);
                let source = frame
                    .context
                    .nodes
                    .get(&node.id)
                    .and_then(|n| location(&n["location"]))
                    .unwrap_or_else(|| card.source.clone());
                body = body
                    .child(div().font_weight(FontWeight::BOLD).child(node.id.clone()))
                    .child(format!(
                        "x {:.1}    y {:.1}    ·    {:.1} × {:.1}",
                        node.x, node.y, node.width, node.height
                    ))
                    .child(div().text_color(rgb(p.secondary)).child(source));
                for reason in &node.unresolved {
                    body = body.child(format!("Unresolved · {reason}"));
                }
                for issue in frame
                    .report
                    .unrenderable
                    .iter()
                    .chain(&frame.report.unresolved)
                {
                    body = body.child(format!(
                        "{} · {} · {}",
                        if issue.unrenderable {
                            "Unrenderable"
                        } else {
                            "Unresolved"
                        },
                        issue.property,
                        issue.reason
                    ));
                }
                body = body.child(div().font_weight(FontWeight::BOLD).child("Resolved styles"));
                if let Some(styles) = frame.context.styles.get(&node.id) {
                    for (key, value) in styles {
                        body = body.child(
                            div()
                                .flex()
                                .justify_between()
                                .gap(px(8.))
                                .child(key.clone())
                                .child(style_value(value)),
                        );
                    }
                }
            }
        }
        div()
            .absolute()
            .right_0()
            .bottom(px(BAR))
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.border))
            .when(self.small(window), |s| {
                s.w_full().h(self.sheet_height(window))
            })
            .when(!self.small(window), |s| s.w(px(PANEL)).top(px(BAR)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .p(px(8.))
                    .pl(px(16.))
                    .gap(px(8.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(20.))
                            .child(card.name.clone()),
                    )
                    .child(self.button("close", "Close", Action::Close, cx).flex_none()),
            )
            .child(body)
            .when(cfg!(target_family = "wasm"), |s| {
                s.child(div().flex_none().h(px(60.)))
            })
    }
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let small = self.small(window);
        let p = Palette::new(self.dark());
        if self.area != self.map_area(window) {
            self.area = self.map_area(window);
            if self.camera.fitted || self.camera.columns == 0 {
                self.fit(window);
            } else if let Some(i) = self.selected {
                self.select(i, window);
            }
        }
        let entity = cx.entity();
        let map = div()
            .absolute()
            .top(px(BAR))
            .left_0()
            .w(self.area.size.width)
            .h(self.area.size.height)
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.drag = Some((e.position, this.camera.origin));
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some((start, origin)) = this.drag
                    && (e.position - start).magnitude() > 4.
                {
                    this.camera.origin = origin + (e.position - start);
                    this.camera.fitted = false;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let delta = e.delta.pixel_delta(px(20.));
                if e.modifiers.shift || delta.x != px(0.) || e.source == ScrollSource::Touch {
                    this.camera.origin += delta;
                    this.camera.fitted = false;
                } else {
                    this.camera.zoom_at(
                        e.position,
                        (f32::from(delta.y) * 0.002).clamp(-1., 1.).exp(),
                    );
                }
                cx.notify();
            }))
            .on_pinch(cx.listener(|this, e: &PinchEvent, _, cx| {
                this.camera.zoom_at(e.position, 1. + e.delta);
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        entity.update(cx, |viewer, cx| viewer.paint(window, cx))
                    },
                )
                .size_full(),
            );
        let bar = || {
            div()
                .absolute()
                .left_0()
                .w_full()
                .h(px(BAR))
                .px(px(if small { 8. } else { 20. }))
                .gap(px(8.))
                .flex()
                .items_center()
                .bg(rgb(p.surface))
                .border_color(rgb(p.border))
        };
        let filter = if self.searching {
            format!("{}|", self.filter)
        } else if self.filter.is_empty() {
            if small {
                "Find".into()
            } else {
                "Find screen   /".into()
            }
        } else {
            format!("{} ×", self.filter)
        };
        let header = bar()
            .top_0()
            .border_b_1()
            .child(
                div()
                    .rounded(px(6.))
                    .p(px(8.))
                    .bg(rgb(p.accent))
                    .text_color(rgb(0x21170f))
                    .font_weight(FontWeight::BOLD)
                    .child("dui"),
            )
            .when(!small, |s| {
                s.child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .child("Screen map"),
                )
            })
            .child(div().flex_1().text_color(rgb(p.secondary)).child(format!(
                "{}{}",
                self.visible.len(),
                if small { "" } else { " screens" }
            )))
            .when(!cfg!(target_family = "wasm"), |s| {
                s.child(
                    self.button("find", filter, Action::Filter, cx)
                        .max_w(px(if small { 92. } else { 220. }))
                        .truncate()
                        .when(self.searching, |s| s.border_2().border_color(rgb(p.accent))),
                )
                .child(self.button(
                    "viewport",
                    format!("{}×{}", self.env.width, self.env.height),
                    Action::Viewport,
                    cx,
                ))
                .child(self.button(
                    "theme",
                    if self.dark() { "Light" } else { "Dark" },
                    Action::Theme,
                    cx,
                ))
            });
        let footer = bar()
            .bottom_0()
            .border_t_1()
            .justify_center()
            .when(!small, |s| {
                s.child(
                    div()
                        .flex_1()
                        .text_color(rgb(p.secondary))
                        .child("Approximate   /   dui-layout"),
                )
            })
            .child(
                self.button("prev", "‹", Action::Step(-1), cx)
                    .text_size(px(20.)),
            )
            .child(
                self.button("next", "›", Action::Step(1), cx)
                    .text_size(px(20.)),
            )
            .child(
                self.button("out", "−", Action::Zoom(0.8), cx)
                    .text_size(px(20.)),
            )
            .child(
                div()
                    .w(px(48.))
                    .text_center()
                    .child(format!("{:.0}%", self.camera.zoom * 100.)),
            )
            .child(
                self.button("in", "+", Action::Zoom(1.25), cx)
                    .text_size(px(20.)),
            )
            .child(self.button("fit", "Fit", Action::Fit, cx))
            .when(!small, |s| {
                s.child(
                    div()
                        .flex_1()
                        .text_right()
                        .text_color(rgb(p.secondary))
                        .child("Drag to pan   ·   Scroll to zoom"),
                )
            });
        let message = self
            .error
            .as_ref()
            .map(|e| format!("Archive unavailable · {e}"))
            .or_else(|| {
                self.visible.is_empty().then(|| {
                    if self.filter.is_empty() {
                        "No screens in archive".into()
                    } else {
                        "No matching screens".into()
                    }
                })
            });
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .overflow_hidden()
            .relative()
            .font_family(if cfg!(target_family = "wasm") {
                "Roboto"
            } else {
                ".SystemUIFont"
            })
            .bg(rgb(p.background))
            .text_color(rgb(p.text))
            .text_size(px(14.))
            .child(map)
            .when_some(message, |s, m| {
                s.child(
                    div()
                        .absolute()
                        .top_1_2()
                        .w_full()
                        .px(px(20.))
                        .text_center()
                        .child(m),
                )
            })
            .when_some(self.selected, |s, i| s.child(self.inspector(window, cx, i)))
            .child(header)
            .child(footer)
    }
}
