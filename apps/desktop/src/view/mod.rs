//! The desktop window: one view over the saved runs, drawn by the parts in this folder.
mod camera;
mod cards;
mod detail;
mod diff;
mod inspector;
mod keys;
#[cfg(test)]
mod layout_tests;
mod link_bar;
mod live;
#[cfg(test)]
mod live_parts_tests;
mod modals;
mod open;
mod overview;
mod paint;
mod preparing;
#[cfg(test)]
mod preparing_tests;
mod rail;
#[cfg(test)]
mod save_frames_tests;
mod screen_search;
mod state;
mod summary;
mod title_bar;
mod title_room;
mod travel;
#[cfg(test)]
mod travel_tests;
#[cfg(test)]
mod viewer_links_tests;
mod widgets;

use crate::{
    i18n::UiLang,
    model_card::{CardModel, RunModel},
    options::ViewMode,
    store::{DesktopWorkspace, DiffCellEntry, ImageCache, RunItem, RunRenderTrees},
    tokens::{self, Palette},
};
use gpui_kit::{
    Context, Div, Entity, FocusHandle, Pixels, Point, Render, Window, WindowTextSystem,
    component::input::InputState, div, prelude::*, px,
};
use std::{collections::BTreeMap, path::PathBuf, rc::Rc};
use title_room::TitlePart;

/// Windows narrower than this use the phone layout of the shell.
const NARROW_WINDOW_PX: f32 = 720.0;

const INSPECTOR_WIDTH: f32 = 332.0;

#[derive(Clone, Debug, Eq, PartialEq)]
enum CommentTargetChoice {
    Screen,
    Cell,
    Transition(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CanvasDiffVisualMode {
    Render,
    After,
    Before,
    Overlay,
}

pub struct DuiDesktopView {
    dui_home: PathBuf,
    workspace: DesktopWorkspace,
    images: ImageCache,
    selected_run: usize,
    compare_run: Option<usize>,
    selected_screen: usize,
    hovered_screen: Option<usize>,
    selected_width: u32,
    selected_cell: usize,
    full_1x_detail: bool,
    view_mode: ViewMode,
    rail_collapsed: bool,
    picker_open: bool,
    options_open: bool,
    dark_mode: bool,
    lang: UiLang,
    // 2D infinite canvas camera
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    auto_fit: bool,
    dragging: bool,
    drag_moved: bool,
    drag_last: Point<Pixels>,
    viewport_w: f32,
    viewport_h: f32,
    // Comment composer
    focus_handle: FocusHandle,
    search_trigger: FocusHandle,
    comment_input: Entity<InputState>,
    comment_target: CommentTargetChoice,
    error_message: Option<String>,
    // Cached diff entries for current (before, after) pair
    diff_cache_key: Option<(usize, usize)>,
    diff_entries: Vec<DiffCellEntry>,
    // 2D Canvas inline diff controls (matching `apps/canvas`)
    canvas_diff_enabled: bool,
    // Model-painted cards (#1611): run models and laid-out cards, cached per viewport.
    run_models: BTreeMap<String, RunModel>,
    model_cards: BTreeMap<preparing::CardKey, CardModel>,
    /// The models and cards that are not there yet.
    preparing: preparing::Preparing,
    /// The run whose screens come from the developer's running server (`--live`).
    live: Option<live::Live>,
    // The window's text system, which lays out every card and shares its fonts.
    card_text: Rc<WindowTextSystem>,
    /// The device pixels in a CSS pixel that the cards are laid out for.
    card_scale: f32,
    // `--capture` PNGs are opt-in verification evidence, never the default card.
    show_capture_evidence: bool,
    canvas_diff_changed_only: bool,
    canvas_diff_mode: CanvasDiffVisualMode,
    /// The parts of the title bar that have room in this frame.
    title_parts: Vec<TitlePart>,
    // Element Inspector render-tree state (matching `apps/canvas` #106)
    render_trees_run: Option<usize>,
    render_trees: RunRenderTrees,
    selected_element_id: Option<String>,
    travel: travel::Travel,
}

fn route_short_name(path: &str) -> String {
    if let Some((_, slug)) = path.split_once("#overlay:") {
        let label = slug.replace('-', " ");
        return format!("◫ {}", if label.is_empty() { "modal" } else { &label });
    }
    let clean = path.split('?').next().unwrap_or(path);
    let parts: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return path.to_owned();
    }
    let start = parts.len().saturating_sub(2);
    parts[start..].join("/")
}

fn short_run_id(id: &str) -> &str {
    id.split('-').next_back().unwrap_or(id)
}

/// The run's branch, unless it is the main one, and its short number.
fn run_version(run: &RunItem) -> String {
    let short = short_run_id(&run.id);
    match run.branch.as_deref() {
        Some(branch) if !branch.is_empty() && branch != "main" => format!("{branch} · {short}"),
        _ => short.to_owned(),
    }
}

impl DuiDesktopView {
    fn pal(&self) -> Palette {
        tokens::palette(self.dark_mode)
    }

    /// The stage of the current view beside the rail. The map takes the whole window and
    /// runs on under the rail and the inspector. In a narrow window the open rail lies over
    /// everything like a drawer.
    fn render_body(&mut self, cx: &mut Context<Self>) -> Div {
        let rail = div().absolute().top_0().bottom_0().left_0();
        let rail = rail.child(self.render_workspace_rail(cx));
        let beside_rail = div().flex_shrink_0().w(px(self.rail_room()));
        let body = div().relative().flex_1().w_full().overflow_hidden();
        let focus_active = match self.view_mode {
            ViewMode::Diff => {
                let stage = self.render_diff_stage(cx);
                return body
                    .flex()
                    .flex_row()
                    .child(beside_rail)
                    .child(stage)
                    .child(rail);
            }
            ViewMode::Detail if self.full_1x_detail => {
                let stage = self.render_detail_stage(cx);
                return body
                    .flex()
                    .flex_row()
                    .child(beside_rail)
                    .child(stage)
                    .child(rail);
            }
            ViewMode::Detail => true,
            ViewMode::Overview => false,
        };
        let map = self.render_overview_stage(focus_active, cx);
        let selected = self
            .active_run()
            .cloned()
            .zip(self.active_screen().cloned());
        let inspector_width = self.inspector_width();
        // The inspector of a narrow window covers the map.
        let link_bar = (focus_active && !(self.narrow() && inspector_width > 0.0))
            .then(|| self.link_bar(cx))
            .flatten();
        // A narrow window has no room for the bar beside the zoom buttons, which are over it.
        let beside = if self.narrow() { 12.0 } else { 56.0 };
        let link_bar = link_bar.map(|bar| {
            div()
                .absolute()
                .left(px(self.rail_room() + beside))
                .right(px(inspector_width + beside.min(28.0)))
                .bottom(px(12.0))
                .flex()
                .justify_center()
                .child(bar)
        });
        let inspector = selected
            .filter(|_| focus_active && inspector_width > 0.0)
            .map(|(run, screen)| self.render_floating_inspector(&run, &screen, cx));
        let right = || div().absolute().top_0().bottom_0().right_0();
        body.child(map)
            .children(link_bar)
            .children(inspector.map(|inspector| right().child(inspector)))
            .child(rail)
    }
}

impl Render for DuiDesktopView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Cards hand their rasterised pictures back to the window once per frame.
        dui_render_gpui::begin_frame(window);
        // On a screen with other pixels, text in whole device pixels has other widths.
        if self.card_scale != window.scale_factor() {
            self.card_scale = window.scale_factor();
            self.model_cards.clear();
            self.preparing.start_anew();
            if let Some(live) = &mut self.live {
                live.forget_cards();
            }
        }
        self.begin_live_frame(cx);
        self.travel.begin_frame();
        self.preparing.begin_frame();
        let p = self.pal();
        self.fit_window(window);
        self.fit_title(cx);
        let title_bar = self.render_title_bar(cx);
        let body = self.render_body(cx);
        self.prepare_cards(window, cx);
        let waiting = self.waiting_line();
        let picker = self.picker_open.then(|| self.render_work_picker_modal(cx));
        let options = self.options_open.then(|| self.render_map_options_modal(cx));
        div()
            .id("dui-desktop-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .text_color(p.foreground)
            .child(title_bar)
            .child(body)
            .children(waiting)
            .children(picker)
            .children(options)
    }
}
