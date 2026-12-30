//! What the buttons and keys of the viewer do.

use super::{Action, InspectorFocus, InspectorTab, Viewer};
use gpui::*;

impl InspectorFocus {
    /// Use last frame’s control centers. On desktop the GPUI root can
    /// move focus before a Tab key reaches the viewer.
    pub(super) fn begin_frame(&mut self, window: &Window) {
        let focused = self.current(window);
        if self.focused != focused {
            if let Some(index) = focused {
                let y = self.controls[index].1.get();
                let bounds = self.scroll.bounds();
                let top = bounds.top() + px(40.);
                let bottom = bounds.bottom() - px(84.);
                if top < bottom {
                    let mut offset = self.scroll.offset();
                    offset.y += y.clamp(top, bottom) - y;
                    self.scroll.set_offset(offset);
                }
            }
            self.focused = focused;
        }
        self.visible = 0;
    }

    fn current(&self, window: &Window) -> Option<usize> {
        self.controls[..self.visible]
            .iter()
            .position(|(handle, _)| handle.is_focused(window))
    }
}

impl Action {
    fn supersedes_state_request(&self) -> bool {
        self.edits_preview()
            || matches!(
                self,
                Self::Viewport
                    | Self::Project(_)
                    | Self::SelectScreen(_)
                    | Self::Step(_)
                    | Self::Follow
                    | Self::Back
                    | Self::Forward
                    | Self::Close
            )
    }

    fn edits_preview(&self) -> bool {
        matches!(
            self,
            Self::Overlay(_)
                | Self::Slot(_)
                | Self::SlotValue(..)
                | Self::ListCount(..)
                | Self::ApplyValueSet(_)
        )
    }
}

impl Viewer {
    pub(super) fn action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.archive.is_replay()
            && (action.edits_preview()
                || matches!(
                    action,
                    Action::State(_)
                        | Action::Viewport
                        | Action::Tab(InspectorTab::Diff | InspectorTab::Comments)
                ))
        {
            return;
        }
        if action.edits_preview() || matches!(action, Action::Viewport) {
            self.built_selection = self.built_selection.wrapping_add(1);
        }
        if action.supersedes_state_request() && self.pending_state.take().is_some() {
            self.generation += 1;
        }
        if action.edits_preview()
            && !matches!(action, Action::ApplyValueSet(_))
            && let Some(index) = self.selected
        {
            self.restore_preview(index);
        }
        if !matches!(
            action,
            Action::SlotValue(..)
                | Action::ListCount(..)
                | Action::SaveValueSet(_)
                | Action::ApplyValueSet(_)
                | Action::State(_)
                | Action::SelectScreen(_)
                | Action::ReplaySource
                | Action::TryAgain
                | Action::Overlay(_)
        ) {
            window.focus(&self.focus, cx);
        }
        match action {
            Action::ToggleRail => {
                self.rail_compact = Some(!self.compact(window));
            }
            Action::ToggleInspector => {
                self.inspector_open = !self.inspector_open;
            }
            Action::ToggleOverview => self.toggle_overview(window),
            Action::ActualSize => self
                .camera
                .zoom_at(self.area.center(), 1. / self.camera.zoom),
            Action::Zoom(f) => self.camera.zoom_at(self.area.center(), f),
            Action::Fit => {
                self.close(window);
                self.archive.close_gaps();
                self.apply_filter(window);
            }
            Action::Viewport => {
                if self.loading_project.is_some() {
                    return;
                }
                self.change_viewport(window, cx);
            }
            Action::Theme => {
                self.env.toggle_preview_scheme();
                self.archive.layout(&self.env, window, None);
            }
            Action::Filter => self.toggle_filter(window),
            Action::Close => self.close(window),
            Action::Slot(index) => {
                if let Some(i) = self.selected
                    && let Some(choice) = self.archive.cards[i].choices.get_mut(index)
                {
                    choice.cycle();
                    self.archive.cards[i].edited_inputs = true;
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::SlotValue(slot_index, value_index) => {
                if let Some(i) = self.selected
                    && let Some(choice) = self.archive.cards[i].choices.get_mut(slot_index)
                {
                    choice.set_index(value_index);
                    self.archive.cards[i].edited_inputs = true;
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::ListCount(list_index, count) => {
                if let Some(i) = self.selected
                    && self.archive.cards[i].set_list_count(list_index, count)
                {
                    self.archive.cards[i].edited_inputs = true;
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::SaveValueSet(name) => self.save_value_set(name.as_deref()),
            Action::ApplyValueSet(id_or_name) => self.apply_value_set(&id_or_name, window, cx),
            Action::DeleteValueSet(id_or_name) => self.delete_value_set(&id_or_name),
            Action::State(index) => {
                if let Some(i) = self.selected {
                    self.choose_state(i, index, None, window, cx);
                }
            }
            Action::Overlay(overlay) => {
                if let Some(i) = self.selected {
                    self.archive.cards[i].select_overlay(overlay);
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::Project(index) => {
                self.switch_project(index, window, cx);
                if self.small(window) {
                    self.rail_compact = Some(true);
                }
            }
            Action::Tab(tab) => self.open_tab(tab, window),
            Action::SelectScreen(index) => self.select_screen(index, window),
            Action::Follow => self.follow_link(window, cx),
            Action::Back => self.travel(false, window, cx),
            Action::Forward => self.travel(true, window, cx),
            Action::Link(step) => self.step_link(step, window),
            Action::ClickMode => self.travel.follows = !self.travel.follows,
            Action::TryAgain => self.tries += 1,
            Action::ReplaySource => {
                if let Some(replay) = self.archive.replay.as_mut() {
                    replay.source_open = !replay.source_open;
                }
            }
            Action::CopyLocation(loc) => {
                self.comment_source = Some(loc);
            }
            Action::Step(step) => self.step(step, window),
        }
        cx.notify();
    }

    fn toggle_overview(&mut self, window: &Window) {
        if let Some(index) = self.selected {
            if self.camera.fitted {
                self.focus_card(index, window);
            } else {
                self.fit(window);
            }
        }
    }

    /// Switches between the phone and the desktop viewport.
    fn change_viewport(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projects[self.active_project].entry.built_execution {
            self.live.clear();
            self.archive.restore_previews();
        }
        let target = if self.env.width == super::PHONE_VIEWPORT.0 as f32 {
            super::DESKTOP_VIEWPORT
        } else {
            super::PHONE_VIEWPORT
        };
        if self.archive.deferred.contains(&target) {
            self.pending_size = Some(target);
            self.request_project(target, window, cx);
            return;
        }
        (self.env.width, self.env.height) = (target.0 as f32, target.1 as f32);
        self.archive.layout(&self.env, window, None);
        let selected = self.selected;
        self.close(window);
        self.arrange(window);
        if let Some(i) = selected {
            self.select(i, window);
        }
    }

    fn toggle_filter(&mut self, window: &mut Window) {
        if self.searching || !self.filter.is_empty() {
            self.filter.clear();
            self.searching = false;
            self.apply_filter(window);
        } else {
            self.close(window);
            self.searching = true;
        }
    }

    fn save_value_set(&mut self, name: Option<&str>) {
        if let Some(i) = self.selected
            && self.reload_sets()
        {
            let project = self.active_project_key();
            let route = self.archive.cards[i].route.clone();
            let mut next_index = 1;
            while self
                .value_sets
                .get(&project, &route, &format!("set-{next_index}"))
                .is_some()
            {
                next_index += 1;
            }
            let set = self.archive.cards[i].capture_value_set(name, next_index);
            self.value_sets.save(&project, &route, set);
            self.persist_sets();
        }
    }

    fn apply_value_set(&mut self, id_or_name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.selected {
            let project = self.active_project_key();
            let route = &self.archive.cards[i].route;
            if let Some(set) = self.value_sets.get(&project, route, id_or_name).cloned() {
                if let Some(index) = self.archive.cards[i]
                    .states
                    .iter()
                    .position(|s| Some(&s.id) == set.state.as_ref())
                {
                    self.choose_state(i, index, Some(set), window, cx);
                } else {
                    self.restore_preview(i);
                    self.archive.cards[i].apply_value_set(&set);
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
        }
    }

    fn delete_value_set(&mut self, id_or_name: &str) {
        if let Some(i) = self.selected
            && self.reload_sets()
        {
            let project = self.active_project_key();
            let route = self.archive.cards[i].route.clone();
            if self.value_sets.delete(&project, &route, id_or_name) {
                self.persist_sets();
            }
        }
    }

    fn open_tab(&mut self, tab: InspectorTab, window: &mut Window) {
        self.tab = tab;
        self.comment_source = None;
        let first = self.shown().next();
        if self.selected.is_none()
            && let Some((_, first)) = first
        {
            self.select(first, window);
        }
        self.inspector_open = true;
    }

    pub(super) fn select_screen(&mut self, index: usize, window: &mut Window) {
        if !self.visible.contains(&index) {
            self.filter.clear();
            self.visible = self.archive.places();
            self.arrange(window);
        }
        self.select(index, window);
    }

    /// Selects the screen `step` places after the selected one.
    fn step(&mut self, step: isize, window: &mut Window) {
        let shown: Vec<usize> = self.shown().map(|(_, card)| card).collect();
        if !shown.is_empty() {
            let pos = self
                .selected
                .and_then(|id| shown.iter().position(|i| *i == id));
            let next = pos.map_or(if step < 0 { shown.len() - 1 } else { 0 }, |i| {
                (i as isize + step).rem_euclid(shown.len() as isize) as usize
            });
            self.select(shown[next], window);
        }
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stroke = &event.keystroke;
        if stroke.modifiers.platform || stroke.modifiers.control || stroke.modifiers.alt {
            return;
        }
        let key = stroke.key.as_str();
        if self.searching {
            if !self.search_key(stroke) {
                return;
            }
            self.apply_filter(window);
            cx.notify();
        } else {
            if self.selected.is_some() && !self.inspector_open && key == "tab" {
                self.action(Action::Tab(InspectorTab::Inspect), window, cx);
                return;
            }
            if self.inspecting()
                && self.tab == InspectorTab::Inspect
                && self.inspector_key(stroke, window, cx)
            {
                return;
            }
            let Some(action) = self.key_action(stroke) else {
                return;
            };
            self.action(action, window, cx);
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    /// Moves the focus between the controls of the inspector; whether the key is used up.
    fn inspector_key(
        &self,
        stroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = stroke.key.as_str();
        let nav = self.inspector_focus.borrow();
        let controls = &nav.controls[..nav.visible];
        let current = nav.current(window);
        if key == "tab" && !controls.is_empty() {
            let n = controls.len();
            let index = if stroke.modifiers.shift {
                (current.unwrap_or(0) + n - 1) % n
            } else {
                current.map_or(0, |i| (i + 1) % n)
            };
            window.focus(&controls[index].0, cx);
            cx.stop_propagation();
            window.prevent_default();
            cx.notify();
            return true;
        }
        // GPUI dispatches the focused pill's click on key release.
        current.is_some() && matches!(key, "enter" | "space")
    }

    /// Edits the search text; whether the key belongs to it.
    fn search_key(&mut self, stroke: &Keystroke) -> bool {
        let key = stroke.key.as_str();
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
                    return false;
                }
            }
        }
        true
    }

    fn key_action(&self, stroke: &Keystroke) -> Option<Action> {
        let key = stroke.key.as_str();
        Some(match key {
            "+" | "=" => Action::Zoom(1.25),
            "-" => Action::Zoom(0.8),
            "0" => Action::Fit,
            "b" => Action::ToggleRail,
            "m" if self.selected.is_some() => Action::ToggleOverview,
            "i" if self.selected.is_some() => Action::ToggleInspector,
            "tab" if stroke.modifiers.shift => Action::Step(-1),
            "l" if self.selected.is_some() => {
                Action::Link(if stroke.modifiers.shift { -1 } else { 1 })
            }
            "enter" if self.travel.link.is_some() => Action::Follow,
            "backspace" if stroke.modifiers.shift => Action::Forward,
            "backspace" => Action::Back,
            "right" | "tab" | "enter" => Action::Step(1),
            "left" => Action::Step(-1),
            "up" => Action::Step(-(self.camera.columns as isize)),
            "down" => Action::Step(self.camera.columns as isize),
            "escape" if self.selected.is_some() => Action::Close,
            "escape" if !self.filter.is_empty() => Action::Filter,
            "/" => Action::Filter,
            "v" => Action::Viewport,
            "t" => Action::Theme,
            "p" if self.has_projects() => {
                Action::Project((self.active_project + 1) % self.projects.len())
            }
            "1" => Action::Tab(InspectorTab::Inspect),
            "2" => Action::Tab(InspectorTab::Diff),
            "3" => Action::Tab(InspectorTab::Comments),
            "s" => {
                if let Some(i) = self.selected
                    && !self.archive.cards[i].states.is_empty()
                {
                    let next = (self.archive.cards[i].active_state + 1)
                        % self.archive.cards[i].states.len();
                    Action::State(next)
                } else {
                    Action::Slot(0)
                }
            }
            "o" => {
                if let Some(i) = self.selected
                    && !self.archive.cards[i].overlays.is_empty()
                {
                    let card = &self.archive.cards[i];
                    let next = match card.active_overlay {
                        None => Some(0),
                        Some(idx) if idx + 1 < card.overlays.len() => Some(idx + 1),
                        Some(_) => None,
                    };
                    Action::Overlay(next)
                } else {
                    return None;
                }
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Action;
    #[test]
    fn newer_edits_cancel_a_pending_archived_state() {
        use crate::viewer::value_sets::ListCount;
        for action in [
            Action::Slot(0),
            Action::SlotValue(0, 1),
            Action::ListCount(0, ListCount::Many),
            Action::Overlay(Some(1)),
            Action::ApplyValueSet("preset".into()),
        ] {
            assert!(action.supersedes_state_request());
        }
        assert!(!Action::Zoom(1.).supersedes_state_request());
    }
}
