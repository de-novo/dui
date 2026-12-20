//! A single GPUI view shared by the desktop and WebAssembly entry points.
mod archive;
mod camera;
#[path = "../../fixtures/map.rs"]
mod fixture;
mod paint;
mod ui;
pub use fixture::demo;

use crate::RenderEnv;
pub use archive::Archive;
use camera::{Camera, Pos, Rect};
use gpui::{prelude::*, *};
use serde_json::Value;

const BAR: f32 = 64.;
const PANEL: f32 = 320.;

#[derive(Clone, Copy)]
enum Action {
    Zoom(f32),
    Fit,
    Viewport,
    Theme,
    Filter,
    Close,
    Slot(usize),
    Step(isize),
}

pub struct Viewer {
    archive: Archive,
    error: Option<String>,
    env: RenderEnv,
    focus: FocusHandle,
    camera: Camera,
    overview: Option<Camera>,
    area: Rect,
    visible: Vec<usize>,
    selected: Option<usize>,
    node: Option<String>,
    drag: Option<(Pos, Pos)>,
    filter: String,
    searching: bool,
    status: fn(Value),
}

impl Viewer {
    pub fn new(
        input: Result<Archive, String>,
        status: fn(Value),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (mut archive, error) = match input {
            Ok(data) => (data, None),
            Err(message) => (Archive::default(), Some(message)),
        };
        let env = RenderEnv::default();
        archive.layout(&env, window, None);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            visible: (0..archive.cards.len()).collect(),
            archive,
            error,
            env,
            focus,
            camera: Camera::default(),
            overview: None,
            area: Rect::default(),
            selected: None,
            node: None,
            drag: None,
            filter: String::new(),
            searching: false,
            status,
        }
    }

    #[cfg(target_family = "wasm")]
    pub fn web_input(
        &mut self,
        command: &str,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            "filter" => {
                if self.filter != value {
                    self.filter = value;
                    self.apply_filter(window);
                    cx.notify();
                }
            }
            "theme" => self.action(Action::Theme, window, cx),
            "viewport" => self.action(Action::Viewport, window, cx),
            _ => {}
        }
    }

    fn viewport(&self) -> Size<Pixels> {
        size(px(self.env.width), px(self.env.height))
    }
    fn small(&self, window: &Window) -> bool {
        window.viewport_size().width < px(760.)
    }
    fn map_area(&self, window: &Window) -> Rect {
        let mut space = window.viewport_size();
        space.height -= px(2. * BAR);
        if self.selected.is_some() {
            if self.small(window) {
                space.height -= self.sheet_height(window)
            } else {
                space.width -= px(PANEL)
            }
        }
        space.height = space.height.max(px(1.));
        Rect {
            origin: point(px(0.), px(BAR)),
            size: space,
        }
    }
    fn sheet_height(&self, window: &Window) -> Pixels {
        (window.viewport_size().height * 0.37).min(px(PANEL))
    }
    fn fit(&mut self, window: &Window) {
        self.area = self.map_area(window);
        let links: std::collections::BTreeSet<_> = self.archive.edges.iter().copied().collect();
        let linked: Vec<_> = self
            .visible
            .windows(2)
            .map(|ids| links.contains(&(ids[0], ids[1])) || links.contains(&(ids[1], ids[0])))
            .collect();
        self.camera = Camera::fit(self.area, self.viewport(), self.visible.len(), &linked);
    }

    fn select(&mut self, i: usize, window: &Window) {
        if self.selected.is_none() {
            self.overview = Some(self.camera);
        }
        self.selected = Some(i);
        self.node = None;
        self.searching = false;
        self.area = self.map_area(window);
        let target = Camera::fit(self.area, self.viewport(), 1, &[]);
        self.camera.zoom = target.zoom;
        self.camera.pitch = self.env.width * target.zoom * 1.32;
        self.camera.label_band = target.label_band;
        self.camera.fitted = false;
        if let Some(pos) = self.visible.iter().position(|id| *id == i) {
            let rect = self.camera.rect(pos, self.viewport());
            self.camera.origin += self.area.center() - rect.center() - point(px(0.), px(10.));
        }
    }

    fn close(&mut self, window: &Window) {
        self.selected = None;
        self.node = None;
        self.area = self.map_area(window);
        if let Some(saved) = self.overview.take() {
            self.camera = saved;
        }
        if self.camera.fitted {
            self.fit(window);
        }
    }

    fn apply_filter(&mut self, window: &Window) {
        self.close(window);
        let query = self.filter.to_lowercase();
        self.visible = self
            .archive
            .cards
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                (c.name.to_lowercase().contains(&query) || c.route.to_lowercase().contains(&query))
                    .then_some(i)
            })
            .collect();
        self.fit(window);
    }

    fn action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        match action {
            Action::Zoom(f) => self.camera.zoom_at(self.area.center(), f),
            Action::Fit => {
                self.close(window);
                self.fit(window);
            }
            Action::Viewport | Action::Theme => {
                if matches!(action, Action::Theme) {
                    self.env.color_scheme = if self.dark() { "light" } else { "dark" }.into();
                } else {
                    (self.env.width, self.env.height) = if self.env.width == 390. {
                        (1440., 920.)
                    } else {
                        (390., 844.)
                    };
                }
                self.archive.layout(&self.env, window, None);
                if matches!(action, Action::Viewport) {
                    let selected = self.selected;
                    self.close(window);
                    self.fit(window);
                    if let Some(i) = selected {
                        self.select(i, window);
                    }
                }
            }
            Action::Filter => {
                if self.searching || !self.filter.is_empty() {
                    self.filter.clear();
                    self.searching = false;
                    self.apply_filter(window);
                } else {
                    self.close(window);
                    self.searching = true;
                }
            }
            Action::Close => self.close(window),
            Action::Slot(index) => {
                if let Some(i) = self.selected
                    && let Some(choice) = self.archive.cards[i].choices.get_mut(index)
                {
                    choice.cycle();
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::Step(step) => {
                if !self.visible.is_empty() {
                    let pos = self
                        .selected
                        .and_then(|id| self.visible.iter().position(|i| *i == id));
                    let next = pos.map_or(if step < 0 { self.visible.len() - 1 } else { 0 }, |i| {
                        (i as isize + step).rem_euclid(self.visible.len() as isize) as usize
                    });
                    self.select(self.visible[next], window);
                }
            }
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.platform || stroke.modifiers.control || stroke.modifiers.alt {
            return;
        }
        let key = stroke.key.as_str();
        if self.searching {
            match key {
                "escape" => {
                    self.filter.clear();
                    self.searching = false;
                }
                "enter" => self.searching = false,
                "backspace" => {
                    self.filter.pop();
                }
                "space" => self.filter.push(' '),
                _ => {
                    if let Some(text) = &stroke.key_char {
                        self.filter.push_str(text)
                    } else if key.chars().count() == 1 {
                        self.filter.push_str(key)
                    } else {
                        return;
                    }
                }
            }
            self.apply_filter(window);
            cx.notify();
        } else {
            let action = match key {
                "+" | "=" => Action::Zoom(1.25),
                "-" => Action::Zoom(0.8),
                "0" => Action::Fit,
                "tab" if stroke.modifiers.shift => Action::Step(-1),
                "right" | "tab" | "enter" => Action::Step(1),
                "left" => Action::Step(-1),
                "up" => Action::Step(-(self.camera.columns as isize)),
                "down" => Action::Step(self.camera.columns as isize),
                "escape" if self.selected.is_some() => Action::Close,
                "escape" if !self.filter.is_empty() => Action::Filter,
                "/" => Action::Filter,
                "v" => Action::Viewport,
                "t" => Action::Theme,
                "s" => Action::Slot(0),
                _ => return,
            };
            self.action(action, window, cx);
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((start, _)) = self.drag.take() else {
            return;
        };
        if (event.position - start).magnitude() > 4. {
            return;
        }
        let hit = self.visible.iter().enumerate().find_map(|(pos, i)| {
            let rect = self.camera.rect(pos, self.viewport());
            rect.contains(&event.position).then_some((*i, rect))
        });
        if let Some((i, rect)) = hit {
            let local = (event.position - rect.origin) * (1. / self.camera.zoom);
            if self.selected != Some(i) {
                self.select(i, window);
            }
            if let Ok(frame) = &self.archive.cards[i].frame {
                self.node = paint::hit(&frame.layout.tree.root, local).map(|n| n.id.clone());
            }
        } else {
            self.close(window);
        }
        cx.notify();
    }

    fn dark(&self) -> bool {
        self.env.color_scheme == "dark"
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn demo_is_a_valid_archive() {
        let m = dui_core::source_model::SourceModel::from_json(&super::demo()).expect("fixture");
        assert_eq!(m.screens.len(), 40);
        assert_eq!(m.screen_edges().len(), 32);
    }
}
