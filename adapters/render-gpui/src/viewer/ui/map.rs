//! The map with the screens and the tools over it.

use super::{Palette, glass, mark};
use crate::viewer::{Action, INSET, Viewer};
use gpui::{prelude::*, *};

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inspector_focus.get_mut().begin_frame(window);
        self.archive.follow_screen(&self.env, window);
        let small = self.small(window);
        let p = Palette::new(self.dark());
        self.follow_area(window);
        self.draw_waiting(window, cx);
        let phone_focus = small && self.selected.is_some();
        let map = self.map_layer(cx);
        let header = self.header(window, cx);
        let tools = self.map_tools(window, cx);
        let link_bar = self.link_bar(window, cx);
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
            .when_some(self.message(), |s, m| {
                s.child(
                    div()
                        .absolute()
                        .left(self.area.origin.x)
                        .top(self.area.origin.y)
                        .w(self.area.size.width)
                        .h(self.area.size.height)
                        .flex()
                        .items_center()
                        .justify_center()
                        .px(px(12.))
                        .text_center()
                        .child(div().w_full().max_w(px(560.)).child(m)),
                )
            })
            .when(!phone_focus, |s| s.child(self.workspace_rail(window, cx)))
            .child(header)
            .when(!cfg!(target_family = "wasm") && small, |s| {
                let corner = glass(self.dark())
                    .absolute()
                    .top(px(8.))
                    .right(px(INSET))
                    .flex()
                    .p(px(3.));
                s.child(self.screen_tools(corner, cx))
            })
            .child(tools)
            .children(link_bar)
            .when_some(self.selected.filter(|_| self.inspector_open), |s, i| {
                s.child(self.inspector(window, cx, i))
            })
    }
}

impl Viewer {
    /// Fits the map to its area when the window or a panel changed it.
    fn follow_area(&mut self, window: &Window) {
        if self.area == self.map_area(window) {
            return;
        }
        let old = self.area;
        self.area = self.map_area(window);
        if self.camera.fitted || self.camera.columns == 0 {
            let previous = self.camera;
            self.arrange(window);
            self.camera.retain_larger_fit(previous, old, self.area);
        } else if let Some(i) = self.selected {
            self.focus_card(i, window);
        }
    }

    fn map_layer(&self, cx: &mut Context<Self>) -> Div {
        let entity = cx.entity();
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .when(self.click_goes(), |map| map.cursor_pointer())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.drag = Some((e.position, this.camera.origin));
                }),
            )
            .on_mouse_move(cx.listener(Self::dragged))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .on_scroll(cx.listener(Self::scrolled))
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
            )
    }

    fn dragged(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if e.dragging()
            && let Some((start, origin)) = self.drag
            && (e.position - start).magnitude() > 4.
        {
            self.camera.origin = origin + (e.position - start);
            self.camera.fitted = false;
            cx.notify();
        }
        self.hover((!e.dragging()).then_some(e.position), cx);
    }

    fn scrolled(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = e.delta.pixel_delta(px(20.));
        let horizontal = if e.modifiers.shift && delta.x == px(0.) {
            delta.y
        } else {
            delta.x
        };
        if horizontal != px(0.)
            && let Some(i) = self.selected
            && let Some(pos) = self.visible.iter().position(|id| *id == i)
            && let Ok(frame) = &self.archive.cards[i].frame
        {
            let rect = self.card_rects()(pos);
            if frame.context.scroll_card(
                &frame.layout.tree.root,
                rect,
                self.camera.zoom,
                e.position,
                horizontal,
            ) {
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        if e.modifiers.shift || delta.x != px(0.) || e.source == ScrollSource::Touch {
            self.camera.origin += delta;
            self.camera.fitted = false;
        } else {
            self.camera.zoom_at(
                e.position,
                (f32::from(delta.y) * 0.002).clamp(-1., 1.).exp(),
            );
        }
        cx.notify();
    }

    fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let small = self.small(window);
        let focus = self.selected.is_some();
        let title = &self.projects[self.active_project].entry.name;
        glass(self.dark())
            .absolute()
            .left(px(INSET))
            .top(px(8.))
            .h(px(40.))
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(5.))
            .max_w(
                (window.viewport_size().width - px(if small { 174. } else { 440. })).max(px(130.)),
            )
            .when(!small, |s| {
                s.child(mark(false)).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .px(px(8.))
                        .text_size(px(13.))
                        .child(title.clone()),
                )
            })
            .when(small && !focus, |s| {
                s.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .px(px(4.))
                        .text_size(px(12.))
                        .child(title.clone()),
                )
            })
            .when(focus, |s| {
                s.child(self.tool("map", "Map", Action::Close, cx))
            })
            .child(
                self.tool("prev", "‹", Action::Step(-1), cx)
                    .text_size(px(20.)),
            )
            .child(
                self.tool("next", "›", Action::Step(1), cx)
                    .text_size(px(20.)),
            )
            .when(focus && !self.inspecting(), |s| {
                s.child(self.tool("inspect", "Inspect", Action::ToggleInspector, cx))
            })
            .when(
                focus && self.inspecting() && !(small && self.archive.is_replay()),
                |s| {
                    s.child(self.tool(
                        "overview",
                        if self.camera.fitted {
                            "Focus"
                        } else {
                            "Overview"
                        },
                        Action::ToggleOverview,
                        cx,
                    ))
                },
            )
            .when(!cfg!(target_family = "wasm") && !small, |s| {
                self.screen_tools(s, cx)
            })
    }

    /// The viewport and theme buttons, which a web page has outside the map.
    fn screen_tools(&self, bar: Div, cx: &mut Context<Self>) -> Div {
        let dimensions = format!("{}×{}", self.env.width, self.env.height);
        let bar = if self.archive.is_replay() {
            bar.items_center()
                .child(div().px(px(10.)).text_size(px(13.)).child(dimensions))
        } else {
            bar.child(self.tool("viewport", dimensions, Action::Viewport, cx))
        };
        bar.child(self.tool(
            "theme",
            if self.dark() { "Light" } else { "Dark" },
            Action::Theme,
            cx,
        ))
    }

    fn map_tools(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = Palette::new(self.dark());
        let phone_focus = self.small(window) && self.selected.is_some();
        glass(self.dark())
            .absolute()
            .bottom(px(INSET))
            .flex()
            .p(px(3.))
            .gap(px(2.))
            .when(!phone_focus, |s| {
                s.left(px(self.rail_width(window) + 18.)).flex_col()
            })
            .when(phone_focus, |s| s.left(px(INSET)).flex_row().items_center())
            .child(
                self.tool("in", "+", Action::Zoom(1.25), cx)
                    .text_size(px(19.)),
            )
            .child(
                self.tool("out", "−", Action::Zoom(0.8), cx)
                    .text_size(px(19.)),
            )
            .child(self.tool("fit", "Fit", Action::Fit, cx))
            .child(self.tool("actual", "1:1", Action::ActualSize, cx))
            .child(
                div()
                    .flex()
                    .justify_center()
                    .items_center()
                    .text_color(rgb(p.secondary))
                    .text_size(px(11.))
                    .h(px(26.))
                    .child(format!("{:.0}%", self.camera.zoom * 100.)),
            )
            .when(!cfg!(target_family = "wasm"), |s| {
                s.child(self.tool(
                    "find",
                    if self.searching {
                        format!("{}|", self.filter)
                    } else {
                        "Find".into()
                    },
                    Action::Filter,
                    cx,
                ))
            })
    }

    /// What the map says in place of its screens.
    fn message(&self) -> Option<String> {
        self.error
            .as_ref()
            .map(|e| format!("Archive unavailable · {e}"))
            .or_else(|| {
                self.loading_project.map(|idx| {
                    let name = self
                        .projects
                        .get(idx)
                        .map(|p| p.entry.name.as_str())
                        .unwrap_or("project");
                    format!("Loading {name}…")
                })
            })
            .or_else(|| {
                self.shown().next().is_none().then(|| {
                    if self.filter.is_empty() {
                        no_screens(self.archive.routes_failed.as_deref())
                    } else {
                        "No matching screens".into()
                    }
                })
            })
    }
}

/// The most characters of a reason on the map. A reason can end with the raw answer of the router
/// run, and `dui map` prints all of it.
const REASON_LENGTH: usize = 240;

fn no_screens(reason: Option<&str>) -> String {
    let Some(reason) = reason else {
        return "No screens in archive".into();
    };
    let shown = match reason.char_indices().nth(REASON_LENGTH) {
        Some((end, _)) => {
            let words = &reason[..end];
            let whole = words.rfind(' ').map_or(words, |space| &words[..space]);
            format!("{whole}…")
        }
        None => reason.to_owned(),
    };
    format!("No screens in archive · {shown}")
}

#[cfg(test)]
mod tests {
    use super::no_screens;
    use crate::viewer::archive::Archive;
    use serde_json::json;
    use std::rc::Rc;

    #[test]
    fn an_empty_map_says_why_the_router_did_not_run() {
        let reason =
            "missing generated source: src/routeTree.gen.ts. Run the project's build once.";
        let of = |discovery| {
            let index = json!({"nodes": [], "edges": [], "screenDiscovery": discovery}).to_string();
            let read = async |_: &str| Ok(index.clone());
            let browser = Archive::load_in_turns("graph.json", None, read, Rc::new(|_| panic!()));
            let browser = gpui::block_on(browser).expect("browser");
            let desktop = gpui::block_on(Archive::load("graph.json", read)).expect("desktop");
            assert_eq!(browser.routes_failed, desktop.routes_failed);
            no_screens(browser.routes_failed.as_deref())
        };
        assert_eq!(
            of(json!({"routeExecution": {"executed": false, "reason": reason}})),
            format!("No screens in archive · {reason}")
        );
        for silent in [
            json!(null),
            json!({"routeExecution": {"executed": true, "reason": null}}),
        ] {
            assert_eq!(of(silent), "No screens in archive");
        }
    }

    #[test]
    fn a_long_reason_ends_after_a_whole_word() {
        let shown = no_screens(Some(&"écrans perdus ".repeat(40)));
        assert!(
            shown.ends_with(" écrans…") || shown.ends_with(" perdus…"),
            "{shown}"
        );
        assert!(shown.chars().count() < 270, "{shown}");
    }
}
