//! The desktop window: one view over the saved runs, drawn by the parts in this folder.
mod camera;
mod cards;
mod diff;
mod inspector;
mod keys;
mod modals;
mod open;
mod overview;
mod paint;
mod rail;
mod screen_search;
mod state;
mod summary;
mod title_bar;
mod widgets;

use crate::{
    i18n::{self, UiLang},
    model_card::{CardModel, RunModel},
    options::ViewMode,
    store::{DesktopWorkspace, DiffCellEntry, ImageCache, RunItem, RunRenderTrees},
    tokens::{self, Palette},
};
use gpui_kit::{
    Bounds, Context, Div, Entity, FocusHandle, MouseButton, PathBuilder, Pixels, Point, Render,
    Window, WindowTextSystem,
    base::StyledExt,
    canvas,
    component::{input::InputState, label::Label},
    div, point,
    prelude::*,
    px,
};
use std::{collections::BTreeMap, path::PathBuf, rc::Rc};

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
    neighbor_page: usize,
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
    model_cards: BTreeMap<(String, String, u32, u32), CardModel>,
    // The window's text system, which lays out every card and shares its fonts.
    card_text: Rc<WindowTextSystem>,
    // `--capture` PNGs are opt-in verification evidence, never the default card.
    show_capture_evidence: bool,
    canvas_diff_changed_only: bool,
    canvas_diff_mode: CanvasDiffVisualMode,
    // Element Inspector render-tree state (matching `apps/canvas` #106)
    render_trees_run: Option<usize>,
    render_trees: RunRenderTrees,
    selected_element_id: Option<String>,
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
    /// runs on under the rail and the inspector.
    fn render_body(&mut self, cx: &mut Context<Self>) -> Div {
        let rail = self.render_workspace_rail(cx);
        let body = div().relative().flex_1().w_full().overflow_hidden();
        let focus_active = match self.view_mode {
            ViewMode::Diff => {
                let stage = self.render_diff_stage(cx);
                return body.flex().flex_row().child(rail).child(stage);
            }
            ViewMode::Detail if self.full_1x_detail => {
                let stage = self.render_detail_stage(cx);
                return body.flex().flex_row().child(rail).child(stage);
            }
            ViewMode::Detail => true,
            ViewMode::Overview => false,
        };
        let map = self.render_overview_stage(focus_active, cx);
        let selected = self
            .active_run()
            .cloned()
            .zip(self.active_screen().cloned());
        let inspector = selected
            .filter(|_| focus_active)
            .map(|(run, screen)| self.render_floating_inspector(&run, &screen, cx));
        let side = || div().absolute().top_0().bottom_0();
        body.child(map)
            .child(side().left_0().child(rail))
            .children(inspector.map(|inspector| side().right_0().child(inspector)))
    }

    /// Screen Neighborhood + Floating Glass Right Inspector matching `/tmp/obora-dui-detail.png` 1:1.
    fn render_detail_stage(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let Some(run) = self.active_run().cloned() else {
            return div()
                .id("detail-empty")
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Label::new(tr.workspace_empty).text_color(p.muted_foreground));
        };
        let Some(screen) = run.screens.get(self.selected_screen).cloned() else {
            return div().id("detail-no-screen").flex_1().h_full();
        };

        let active_cell = self.active_cell().cloned();

        // Connected partner screens (outgoing + incoming)
        let mut partner_indices: Vec<usize> = Vec::new();
        for edge in &screen.outgoing {
            if let Some(idx) = run.screens.iter().position(|s| s.path == edge.to_path)
                && idx != self.selected_screen
                && !partner_indices.contains(&idx)
            {
                partner_indices.push(idx);
            }
        }
        for (idx, other) in run.screens.iter().enumerate() {
            if idx != self.selected_screen
                && !partner_indices.contains(&idx)
                && other.outgoing.iter().any(|e| e.to_path == screen.path)
            {
                partner_indices.push(idx);
            }
        }

        let total_partners = partner_indices.len();
        let per_page = 2usize;
        let max_page = total_partners.saturating_sub(1) / per_page;
        if self.neighbor_page > max_page {
            self.neighbor_page = 0;
        }
        let page_start = self.neighbor_page * per_page;
        let visible_partners: Vec<usize> = partner_indices
            .iter()
            .skip(page_start)
            .take(per_page)
            .copied()
            .collect();

        let partner_w = 300.0_f32;
        let partner_h = 188.0_f32;
        let mut partner_imgs: Vec<(usize, String, gpui_kit::AnyElement)> = Vec::new();
        for &p_idx in &visible_partners {
            let ps = &run.screens[p_idx];
            let visual =
                self.card_visual(&run, ps, partner_w, partner_h, partner_h / partner_w, false);
            partner_imgs.push((p_idx, ps.path.clone(), visual));
        }

        let grid_color = p.map_grid;
        let link_color = p.map_link;
        let partner_count = partner_imgs.len();
        let full_1x = self.full_1x_detail;

        // Dot grid + orthogonal connectors between main card and right partner cards
        let bg_canvas = canvas(
            |_bounds, _window, _cx| {},
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx| {
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                let bw = f32::from(bounds.size.width);
                let bh = f32::from(bounds.size.height);

                let spacing = 20.0_f32;
                let mut gx = 10.0_f32;
                while gx < bw {
                    let mut gy = 10.0_f32;
                    while gy < bh {
                        let mut dot = PathBuilder::fill();
                        dot.add_polygon(
                            &[
                                point(px(ox + gx), px(oy + gy)),
                                point(px(ox + gx + 1.4), px(oy + gy)),
                                point(px(ox + gx + 1.4), px(oy + gy + 1.4)),
                                point(px(ox + gx), px(oy + gy + 1.4)),
                            ],
                            true,
                        );
                        if let Ok(path) = dot.build() {
                            window.paint_path(path, grid_color);
                        }
                        gy += spacing;
                    }
                    gx += spacing;
                }

                if !full_1x && partner_count > 0 {
                    // Clean orthogonal connector from focused card center-right to partner stack
                    let mid_y = oy + bh * 0.5;
                    let left_x = ox + (bw * 0.48).min(520.0);
                    let right_x = left_x + 76.0;
                    let fork_x = (left_x + right_x) * 0.5;
                    let targets: Vec<f32> = if partner_count == 1 {
                        vec![mid_y]
                    } else {
                        vec![mid_y - 135.0, mid_y + 135.0]
                    };
                    for ty in targets {
                        let mut pb = PathBuilder::stroke(px(1.5));
                        pb.move_to(point(px(left_x), px(mid_y)));
                        pb.line_to(point(px(fork_x), px(mid_y)));
                        pb.line_to(point(px(fork_x), px(ty)));
                        pb.line_to(point(px(right_x), px(ty)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, link_color);
                        }
                    }
                }
            },
        )
        .size_full();

        let center_content = if full_1x {
            // Inspect at 1:1: the model card at its logical viewport, content height shown.
            let width = self.card_viewport_width(&screen);
            let default_h = ((width as f32) * 0.625).round().max(1.0) as u32;
            let full_preview = match self.model_card(&run, &screen, width, default_h) {
                CardModel::Painted(painted) if !self.show_capture_evidence => {
                    let card = &painted.card;
                    // Never wider than the centre column, so the card is not clipped; the
                    // detail inspector stays open beside the 1:1 preview.
                    let avail = (self.viewport_w
                        - self.rail_width()
                        - self.full_1x_inspector_width()
                        - if self.narrow() { 48.0 } else { 128.0 })
                    .max(240.0);
                    let w = card.env.width.min(1280.0).min(avail);
                    let scale = w / card.env.width.max(1.0);
                    // Room below the screen for the status badge, so it never covers content.
                    let badge_room = if painted.unverified.is_empty() {
                        0.0
                    } else {
                        36.0
                    };
                    let h = (card.content_height() * scale).min(2400.0) + badge_room;
                    let visual = self.card_visual(
                        &run,
                        &screen,
                        w,
                        h,
                        default_h as f32 / width as f32,
                        false,
                    );
                    div()
                        .id("full-1x-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .p_6()
                        .flex()
                        .justify_center()
                        .items_start()
                        .child(
                            div()
                                .p_2()
                                .rounded_xl()
                                .border_1()
                                .border_color(p.capture_rim)
                                .bg(p.capture_surface)
                                .shadow_lg()
                                .child(visual),
                        )
                }
                CardModel::Painted(_) | CardModel::Unrenderable(_) => {
                    let visual = self.card_visual(&run, &screen, 640.0, 400.0, 0.625, false);
                    div()
                        .id("full-1x-empty")
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(visual)
                }
            };
            div().absolute().inset_0().child(full_preview)
        } else {
            let focus_w = if active_cell.as_ref().is_some_and(|c| c.width_px <= 480) {
                320.0_f32
            } else {
                440.0_f32
            };
            let focus_h = if active_cell.as_ref().is_some_and(|c| c.width_px <= 480) {
                460.0_f32
            } else {
                275.0_f32
            };
            let focus_visual =
                self.card_visual(&run, &screen, focus_w, focus_h, focus_h / focus_w, false);
            let focus_card = div()
                .id("neighborhood-focus-card")
                .w(px(focus_w + 20.0))
                .p(px(10.0))
                .rounded_xl()
                .border_1()
                .border_color(p.capture_rim)
                .bg(p.capture_surface)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_2()
                .child(focus_visual)
                .child(
                    Label::new(route_short_name(&screen.path))
                        .text_sm()
                        .font_semibold()
                        .text_color(p.foreground),
                );

            let mut partners_col = div().flex().flex_col().gap_5();
            for (p_idx, p_path, p_visual) in partner_imgs {
                let pw = partner_w;
                partners_col = partners_col.child(
                    div()
                        .id(format!("neighbor-partner-{p_idx}"))
                        .w(px(pw + 16.0))
                        .p(px(8.0))
                        .rounded_xl()
                        .border_1()
                        .border_color(p.capture_rim)
                        .bg(p.capture_surface)
                        .shadow_md()
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.selected_screen = p_idx;
                                this.sync_cell_to_width();
                                this.neighbor_page = 0;
                                this.comment_target = CommentTargetChoice::Screen;
                                cx.notify();
                            }),
                        )
                        .child(p_visual)
                        .child(
                            Label::new(route_short_name(&p_path))
                                .text_xs()
                                .font_semibold()
                                .text_color(p.foreground),
                        ),
                );
            }

            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(76.0))
                .child(focus_card)
                .when(total_partners > 0, |el| el.child(partners_col))
        };

        // Bottom-left pagination bar matching `/tmp/obora-dui-detail.png` (`Connected screens · 1–2 of 3 < >`)
        let pagination = if total_partners > 0 && !full_1x {
            let from_n = page_start + 1;
            let to_n = (page_start + visible_partners.len()).min(total_partners);
            div()
                .id("neighborhood-pagination")
                .absolute()
                .left(px(16.0))
                .bottom(px(16.0))
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Label::new(format!(
                        "{} · {from_n}–{to_n} of {total_partners}",
                        tr.connected_screens
                    ))
                    .text_xs()
                    .text_color(p.muted_foreground),
                )
                .child(
                    div()
                        .id("neighbor-prev")
                        .w(px(24.0))
                        .h(px(24.0))
                        .rounded_md()
                        .border_1()
                        .border_color(p.glass_line)
                        .bg(p.glass)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.neighbor_page = this.neighbor_page.saturating_sub(1);
                                cx.notify();
                            }),
                        )
                        .child(Label::new("‹").text_xs().text_color(p.foreground)),
                )
                .child(
                    div()
                        .id("neighbor-next")
                        .w(px(24.0))
                        .h(px(24.0))
                        .rounded_md()
                        .border_1()
                        .border_color(p.glass_line)
                        .bg(p.glass)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if this.neighbor_page < max_page {
                                    this.neighbor_page += 1;
                                }
                                cx.notify();
                            }),
                        )
                        .child(Label::new("›").text_xs().text_color(p.foreground)),
                )
        } else {
            div().id("neighborhood-pagination-empty")
        };

        let map_options_btn = div()
            .id("detail-map-options-btn")
            .absolute()
            .right(px(16.0))
            .bottom(px(14.0))
            .px_3()
            .py_2()
            .rounded_lg()
            .border_1()
            .border_color(p.glass_line)
            .bg(p.glass)
            .shadow_md()
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.options_open = !this.options_open;
                    this.picker_open = false;
                    cx.notify();
                }),
            )
            .child(Label::new("⊶").text_xs().text_color(p.muted_foreground))
            .child(
                Label::new(tr.map_options)
                    .text_xs()
                    .text_color(p.foreground),
            );

        let neighborhood_area = div()
            .id("detail-neighborhood-area")
            .relative()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(bg_canvas)
            .child(center_content)
            .child(pagination)
            .child(map_options_btn);

        let inspector = (self.full_1x_inspector_width() > 0.0 || !full_1x)
            .then(|| self.render_floating_inspector(&run, &screen, cx));

        div()
            .id("desktop-detail-layout")
            .relative()
            .flex_1()
            .h_full()
            .flex()
            .flex_row()
            .child(neighborhood_area)
            .children(inspector)
    }
}

impl Render for DuiDesktopView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Cards hand their rasterised pictures back to the window once per frame.
        dui_render_gpui::begin_frame(window);
        let p = self.pal();
        self.fit_window(window);
        let title_bar = self.render_title_bar(cx);
        let body = self.render_body(cx);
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
            .children(picker)
            .children(options)
    }
}
