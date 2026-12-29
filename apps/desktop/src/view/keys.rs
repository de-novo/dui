//! Keyboard shortcuts of the window.
use super::DuiDesktopView;
use crate::options::ViewMode;
use gpui_kit::{Context, Focusable as _, KeyDownEvent, Window};

impl DuiDesktopView {
    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composer = self.comment_input.read(cx).focus_handle(cx);
        if composer.is_focused(window) {
            return;
        }
        let held = &event.keystroke.modifiers;
        let on_map = self.view_mode != ViewMode::Diff;
        match event.keystroke.key.as_str() {
            "k" if (held.platform || held.control)
                && !held.alt
                && !held.shift
                && !self.options_open
                && !self.picker_open
                && on_map
                && !self.full_1x_detail =>
            {
                self.open_screen_search(window, cx);
                cx.stop_propagation();
                return;
            }
            // Only the view itself has these keys, not a button or a text field on it.
            "l" | "enter" | "backspace"
                if on_map
                    && !(held.platform || held.control || held.alt)
                    && self.focus_handle.is_focused(window) =>
            {
                match (event.keystroke.key.as_str(), held.shift) {
                    ("l", true) => self.step_link(-1),
                    ("l", false) => self.step_link(1),
                    ("enter", _) => self.follow_link(),
                    (_, true) => self.travel(true),
                    (_, false) => self.travel(false),
                }
            }
            "escape" => self.step_back(),
            "+" | "=" if on_map => self.adjust_zoom(1.25),
            "-" if on_map => self.adjust_zoom(0.8),
            "0" if on_map => self.zoom_one_to_one(),
            "!" if on_map => self.fit_map(),
            "1" if held.shift && on_map => self.fit_map(),
            _ => return,
        }
        cx.notify();
    }

    /// Close what is on top: a dialog, the 1:1 preview, then the detail view.
    fn step_back(&mut self) {
        if self.picker_open || self.options_open {
            self.close_dialogs();
        } else if self.full_1x_detail {
            self.full_1x_detail = false;
        } else if self.view_mode == ViewMode::Detail {
            self.view_mode = ViewMode::Overview;
        }
    }
}
