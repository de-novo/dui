//! What is selected, and the actions that change it.
use super::{CanvasDiffVisualMode, CommentTargetChoice, DuiDesktopView};
use crate::{
    i18n,
    options::ViewMode,
    store::{
        self, CellItem, NewCommentAnchor, RunItem, RunRenderTrees, ScreenItem,
        load_run_render_trees,
    },
    tokens,
};
use gpui_kit::{Context, SharedString, Window, component::Theme};

/// The first other run of the same project.
pub(super) fn peer_run(runs: &[RunItem], idx: usize) -> Option<usize> {
    let project = &runs.get(idx)?.project_id;
    let mut others = runs.iter().enumerate();
    others
        .find(|(i, r)| *i != idx && r.project_id == *project)
        .map(|(i, _)| i)
}

impl DuiDesktopView {
    pub(super) fn sync_cell_to_width(&mut self) {
        let Some(screen) = self.active_screen() else {
            self.selected_cell = 0;
            return;
        };
        let found = screen
            .cells
            .iter()
            .position(|c| c.width_px == self.selected_width);
        let fallback_width = screen.cells.first().map(|c| c.width_px);
        if let Some(idx) = found {
            self.selected_cell = idx;
        } else {
            self.selected_cell = 0;
            if let Some(w) = fallback_width {
                self.selected_width = w;
            }
        }
    }

    pub(super) fn active_run(&self) -> Option<&RunItem> {
        self.workspace.runs.get(self.selected_run)
    }

    pub(super) fn active_screen(&self) -> Option<&ScreenItem> {
        self.active_run()?.screens.get(self.selected_screen)
    }

    pub(super) fn active_cell(&self) -> Option<&CellItem> {
        let screen = self.active_screen()?;
        screen
            .cells
            .get(self.selected_cell)
            .or_else(|| {
                screen
                    .cells
                    .iter()
                    .find(|c| c.width_px == self.selected_width)
            })
            .or_else(|| screen.cells.first())
    }

    pub(super) fn select_run(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.selected_run = idx;
        self.travel.reset();
        self.render_trees_run = None;
        self.ensure_render_trees();
        self.selected_screen = 0;
        self.selected_cell = 0;
        self.full_1x_detail = false;
        self.picker_open = false;
        self.comment_target = CommentTargetChoice::Screen;
        if let Some(run) = self.workspace.runs.get(idx) {
            let widths = run.widths();
            if !widths.contains(&self.selected_width) {
                self.selected_width = widths.into_iter().max().unwrap_or(1280);
            }
            self.compare_run = peer_run(&self.workspace.runs, idx);
        }
        self.sync_cell_to_width();
        self.diff_cache_key = None;
        self.fit_map();
        if self.view_mode == ViewMode::Diff {
            self.ensure_diff_loaded();
        }
        cx.notify();
    }

    pub(super) fn toggle_picker(&mut self) {
        self.picker_open = !self.picker_open;
        self.options_open = false;
    }

    pub(super) fn toggle_options(&mut self) {
        self.options_open = !self.options_open;
        self.picker_open = false;
    }

    pub(super) fn close_dialogs(&mut self) {
        self.picker_open = false;
        self.options_open = false;
    }

    pub(super) fn toggle_rail(&mut self) {
        self.rail_collapsed = !self.rail_collapsed;
    }

    pub(super) fn toggle_theme(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        Theme::change(tokens::theme_mode(self.dark_mode), window, cx);
        cx.notify();
    }

    pub(super) fn toggle_evidence(&mut self) {
        self.show_capture_evidence = !self.show_capture_evidence;
    }

    pub(super) fn toggle_changed_only(&mut self) {
        self.canvas_diff_changed_only = !self.canvas_diff_changed_only;
    }

    pub(super) fn show_diff_as(&mut self, mode: CanvasDiffVisualMode) {
        self.canvas_diff_mode = mode;
        if mode == CanvasDiffVisualMode::Overlay {
            self.ensure_diff_loaded();
        }
    }

    pub(super) fn theme_name(&self) -> &'static str {
        let tr = i18n::strings(self.lang);
        if self.dark_mode {
            tr.theme_dark
        } else {
            tr.theme_light
        }
    }

    pub(super) fn theme_sign(&self) -> &'static str {
        if self.dark_mode { "☾" } else { "☀" }
    }

    pub(super) fn choose_width(&mut self, width: u32) {
        self.selected_width = width;
        self.sync_cell_to_width();
        self.fit_map();
    }

    pub(super) fn open_diff(&mut self) {
        self.close_dialogs();
        self.view_mode = ViewMode::Diff;
        self.ensure_diff_loaded();
    }

    pub(super) fn toggle_canvas_diff(&mut self, peer: usize) {
        self.canvas_diff_enabled = !self.canvas_diff_enabled;
        if self.canvas_diff_enabled {
            self.compare_run = Some(peer);
            self.ensure_diff_loaded();
        }
    }

    pub(super) fn compare_with(&mut self, run: usize) {
        self.compare_run = Some(run);
        self.diff_cache_key = None;
        self.ensure_diff_loaded();
    }

    pub(super) fn ensure_diff_loaded(&mut self) {
        let Some(before_idx) = self.compare_run else {
            self.diff_entries.clear();
            self.diff_cache_key = None;
            return;
        };
        let want_pixels = self.view_mode == ViewMode::Diff
            || self.canvas_diff_mode == CanvasDiffVisualMode::Overlay;
        let key = (before_idx, self.selected_run);
        if self.diff_cache_key == Some(key) {
            if want_pixels {
                store::hydrate_pixel_diffs(&mut self.diff_entries);
            }
            return;
        }
        if let (Some(before), Some(after)) = (
            self.workspace.runs.get(before_idx),
            self.workspace.runs.get(self.selected_run),
        ) {
            self.diff_entries = store::compute_run_diff(before, after, want_pixels);
            self.diff_cache_key = Some(key);
        }
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        match store::load_workspace(&self.dui_home) {
            Ok(ws) => {
                self.workspace = ws;
                self.run_models.clear();
                self.model_cards.clear();
                self.preparing.start_anew();
                if self.selected_run >= self.workspace.runs.len() {
                    self.selected_run = 0;
                }
                if let Some(run) = self.workspace.runs.get(self.selected_run)
                    && self.selected_screen >= run.screens.len()
                {
                    self.selected_screen = 0;
                }
                self.sync_cell_to_width();
                self.render_trees_run = None;
                self.ensure_render_trees();
                self.diff_cache_key = None;
                if self.view_mode == ViewMode::Diff {
                    self.ensure_diff_loaded();
                }
                self.error_message = None;
            }
            Err(err) => self.error_message = Some(err),
        }
        cx.notify();
    }

    pub(super) fn post_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw_text: SharedString = self.comment_input.read(cx).value();
        let trimmed = raw_text.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let (Some(run), Some(screen)) = (self.active_run(), self.active_screen()) else {
            return;
        };
        let project_id = run.project_id.clone();
        let run_id = run.id.clone();
        let screen_path = screen.path.clone();
        let screen_anchor = || NewCommentAnchor::Screen {
            id: screen.id.clone(),
            path: screen.path.clone(),
        };
        let anchor = match &self.comment_target {
            CommentTargetChoice::Screen => screen_anchor(),
            CommentTargetChoice::Cell => {
                if let Some(cell) = self.active_cell() {
                    NewCommentAnchor::Cell {
                        path: screen_path,
                        cell_id: cell.id.clone(),
                        width_px: cell.width_px,
                    }
                } else {
                    screen_anchor()
                }
            }
            CommentTargetChoice::Transition(to_path) => NewCommentAnchor::Transition {
                from_path: screen_path,
                to_path: to_path.clone(),
            },
        };
        match store::add_comment(
            &self.dui_home,
            &project_id,
            &run_id,
            anchor,
            "reviewer",
            &trimmed,
        ) {
            Ok(_) => {
                self.comment_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.reload(cx);
            }
            Err(err) => {
                self.error_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(super) fn toggle_comment(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        match store::toggle_comment_status(&self.dui_home, comment_id) {
            Ok(_) => self.reload(cx),
            Err(err) => {
                self.error_message = Some(err);
                cx.notify();
            }
        }
    }

    /// Select another screen without leaving the current view.
    pub(super) fn show_screen(&mut self, index: usize) {
        if self.selected_screen != index {
            self.travel.deselect();
        }
        self.selected_screen = index;
        self.sync_cell_to_width();
        self.comment_target = CommentTargetChoice::Screen;
    }

    pub(super) fn open_map_screen(&mut self, index: usize, cx: &mut Context<Self>) {
        // A press on the uncovered card can be the start of a click on one of its links.
        if index != self.selected_screen || !self.has_links() {
            self.travel.uncovers_map = false;
        }
        self.show_screen(index);
        self.full_1x_detail = false;
        self.view_mode = ViewMode::Detail;
        cx.notify();
    }

    pub(super) fn ensure_render_trees(&mut self) {
        if self.render_trees_run == Some(self.selected_run) {
            return;
        }
        if let Some(run) = self.workspace.runs.get(self.selected_run) {
            self.render_trees = load_run_render_trees(run);
            self.render_trees_run = Some(self.selected_run);
        } else {
            self.render_trees = RunRenderTrees::default();
            self.render_trees_run = None;
        }
        self.selected_element_id = None;
    }
}
