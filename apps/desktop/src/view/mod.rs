//! The desktop window: one view over the saved runs, drawn by the parts in this folder.
mod camera;
mod cards;
mod diff;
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
    store::{
        self, DesktopWorkspace, DiffCellEntry, ImageCache, RunItem, RunRenderTrees, ScreenItem,
    },
    tokens::{self, Palette},
};
use gpui_kit::{
    Bounds, Context, Entity, FocusHandle, Hsla, ImageSource, MouseButton, PathBuilder, Pixels,
    Point, Render, RenderImage, Window, WindowTextSystem,
    base::StyledExt,
    canvas,
    component::{
        TITLE_BAR_HEIGHT,
        button::{Button, ButtonVariants as _},
        input::{Input, InputState},
        label::Label,
    },
    div, img, point,
    prelude::*,
    px,
};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf, rc::Rc, sync::Arc};

/// Windows narrower than this use the phone layout of the shell.
const NARROW_WINDOW_PX: f32 = 720.0;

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

    /// Floating right glass ScreenInspector matching `/tmp/obora-dui-detail.png` 1:1.
    fn render_floating_inspector(
        &self,
        run: &RunItem,
        screen: &ScreenItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);

        let status_label = |kind: &str| match kind {
            "verified" => tr.verified,
            "unrenderable" => tr.unrenderable,
            _ => tr.unverified,
        };

        let mut cells_col = div().flex().flex_col().gap_2();
        for (c_idx, entry) in screen.cells.iter().enumerate() {
            let active = c_idx == self.selected_cell;
            let entry_w = entry.width_px;
            let st_text = if entry.status_kind == "verified" && entry.screen_evidence.is_some() {
                tr.capture_verified
            } else {
                status_label(&entry.status_kind)
            };
            cells_col = cells_col.child(
                div()
                    .id(format!("insp-cell-{c_idx}"))
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(if active { p.foreground } else { p.glass_line })
                    .bg(p.glass_surface)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            let width_changed = this.selected_width != entry_w;
                            this.selected_cell = c_idx;
                            this.selected_width = entry_w;
                            if width_changed {
                                this.fit_map();
                            }
                            cx.notify();
                        }),
                    )
                    .child(
                        Label::new(format!("{} px", entry.width_px))
                            .text_xs()
                            .font_semibold()
                            .text_color(p.foreground),
                    )
                    .child(Label::new(st_text).text_xs().text_color(p.muted_foreground)),
            );
        }

        let mut links_col = div().flex().flex_col().gap_2();
        if screen.outgoing.is_empty() {
            links_col = links_col.child(
                Label::new(tr.no_links)
                    .text_xs()
                    .text_color(p.muted_foreground),
            );
        } else {
            for (e_idx, edge) in screen.outgoing.iter().take(6).enumerate() {
                let target_idx = run.screens.iter().position(|s| s.path == edge.to_path);
                let row = div()
                    .id(format!("insp-edge-{e_idx}"))
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(p.glass_line)
                    .bg(p.glass_surface)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .overflow_hidden()
                    .child(
                        Label::new(format!("↗ {}", edge.to_path))
                            .text_xs()
                            .text_color(p.foreground),
                    )
                    .when_some(target_idx, |el, t_idx| {
                        el.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.selected_screen = t_idx;
                                this.sync_cell_to_width();
                                this.neighbor_page = 0;
                                this.comment_target = CommentTargetChoice::Screen;
                                cx.notify();
                            }),
                        )
                    });
                links_col = links_col.child(row);
            }
        }

        // Comment target pills
        let active_w = self.active_cell().map(|cell| cell.width_px);
        let mut target_bar = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(
                Button::new("cmt-target-screen")
                    .label(tr.target_screen)
                    .when(self.comment_target == CommentTargetChoice::Screen, |b| {
                        b.primary()
                    })
                    .when(self.comment_target != CommentTargetChoice::Screen, |b| {
                        b.outline()
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.comment_target = CommentTargetChoice::Screen;
                        cx.notify();
                    })),
            )
            .when_some(active_w, |bar, active_w| {
                bar.child(
                    Button::new("cmt-target-cell")
                        .label(format!("{} {active_w}px", tr.target_width))
                        .when(self.comment_target == CommentTargetChoice::Cell, |b| {
                            b.primary()
                        })
                        .when(self.comment_target != CommentTargetChoice::Cell, |b| {
                            b.outline()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.comment_target = CommentTargetChoice::Cell;
                            cx.notify();
                        })),
                )
            });
        if let Some(first_edge) = screen.outgoing.first() {
            let to = first_edge.to_path.clone();
            let active = self.comment_target == CommentTargetChoice::Transition(to.clone());
            target_bar = target_bar.child(
                Button::new("cmt-target-transition")
                    .label(format!(
                        "{} → {}",
                        tr.target_transition,
                        route_short_name(&to)
                    ))
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.comment_target = CommentTargetChoice::Transition(to.clone());
                        cx.notify();
                    })),
            );
        }

        let matching_comments: Vec<_> = self
            .workspace
            .comments
            .iter()
            .filter(|c| {
                c.project_id == run.project_id
                    && c.screen_id.as_ref().map_or_else(
                        || {
                            c.screen_path
                                .as_ref()
                                .is_none_or(|path| path == &screen.path)
                        },
                        |id| id == &screen.id,
                    )
            })
            .cloned()
            .collect();

        let mut comments_col = div().flex().flex_col().gap_2();
        if matching_comments.is_empty() {
            comments_col = comments_col.child(
                Label::new(tr.no_comments)
                    .text_xs()
                    .text_color(p.muted_foreground),
            );
        } else {
            for (idx, c) in matching_comments.iter().enumerate() {
                let cid = c.id.clone();
                let is_open = c.status == "open";
                comments_col = comments_col.child(
                    div()
                        .id(format!("desktop-comment-{idx}"))
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(p.glass_line)
                        .bg(p.glass_surface)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    Label::new(format!("{} · {}", c.target_label, c.status))
                                        .text_xs()
                                        .text_color(p.muted_foreground),
                                )
                                .child(
                                    Button::new(format!("toggle-comment-{idx}"))
                                        .label(if is_open { tr.resolve } else { tr.reopen })
                                        .outline()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_comment(cid.clone(), cx);
                                        })),
                                ),
                        )
                        .child(
                            Label::new(c.body.clone())
                                .text_xs()
                                .text_color(p.foreground),
                        )
                        .child(
                            Label::new(c.author.clone())
                                .text_xs()
                                .text_color(p.muted_foreground),
                        ),
                );
            }
        }

        let title = route_short_name(&screen.path);
        let multiple_states = screen.cells.len() > 2;
        let active_cell = self.active_cell().cloned();

        let screen_diff_entry = if self.canvas_diff_enabled {
            self.diff_entries
                .iter()
                .find(|e| e.path == screen.path && e.width_px == self.selected_width)
                .or_else(|| self.diff_entries.iter().find(|e| e.path == screen.path))
                .cloned()
        } else {
            None
        };
        let inspector_diff_box = screen_diff_entry.map(|d| {
            let before_ri = d
                .before_blob
                .as_deref()
                .and_then(store::decode_png_to_render_image);
            let after_ri = d
                .after_blob
                .as_deref()
                .and_then(store::decode_png_to_render_image);
            let overlay_ri = d.overlay.clone();
            let ratio_text = d
                .diff_percent
                .filter(|v| *v > 0.0)
                .map(|v| format!("{v:.1}% px"))
                .unwrap_or_default();
            let kind_text = match (self.lang, d.kind.as_str()) {
                (UiLang::Ko, "added") => "추가됨",
                (UiLang::Ko, "removed") => "삭제됨",
                (UiLang::Ko, _) => "변경됨",
                (UiLang::ZhCn, "added") => "新增",
                (UiLang::ZhCn, "removed") => "已删除",
                (UiLang::ZhCn, _) => "已变更",
                (UiLang::En, "added") => "Added",
                (UiLang::En, "removed") => "Removed",
                (UiLang::En, _) => "Changed",
            };
            let mut thumbs = div().flex().items_center().gap_2();
            if let Some(ri) = before_ri {
                thumbs = thumbs.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            Label::new(tr.before)
                                .text_xs()
                                .text_color(p.muted_foreground),
                        )
                        .child(
                            div()
                                .h(px(64.0))
                                .rounded_sm()
                                .overflow_hidden()
                                .border_1()
                                .border_color(p.glass_line)
                                .child(img(ImageSource::Render(ri)).w_full().h_full()),
                        ),
                );
            }
            if let Some(ri) = after_ri {
                thumbs = thumbs.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            Label::new(tr.after)
                                .text_xs()
                                .text_color(p.muted_foreground),
                        )
                        .child(
                            div()
                                .h(px(64.0))
                                .rounded_sm()
                                .overflow_hidden()
                                .border_1()
                                .border_color(p.glass_line)
                                .child(img(ImageSource::Render(ri)).w_full().h_full()),
                        ),
                );
            }
            if let Some(ri) = overlay_ri {
                thumbs = thumbs.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            Label::new(match self.lang {
                                UiLang::Ko => "오버레이",
                                UiLang::ZhCn => "差异叠加",
                                UiLang::En => "Overlay",
                            })
                            .text_xs()
                            .text_color(p.muted_foreground),
                        )
                        .child(
                            div()
                                .h(px(64.0))
                                .rounded_sm()
                                .overflow_hidden()
                                .border_1()
                                .border_color(p.primary)
                                .child(img(ImageSource::Render(ri)).w_full().h_full()),
                        ),
                );
            }
            let mut render_changes_col = div().flex().flex_col().gap_1();
            let has_render_changes = d
                .render_diff
                .as_ref()
                .is_some_and(|rd| !rd.changes.is_empty());
            if let Some(rd) = &d.render_diff {
                for chg in rd.changes.iter().take(6) {
                    let accent = match chg.kind {
                        dui_core::diff::RenderChangeKind::Added => {
                            Hsla::from(gpui_kit::rgb(0x2f9e66))
                        }
                        dui_core::diff::RenderChangeKind::Removed => {
                            Hsla::from(gpui_kit::rgb(0xd94848))
                        }
                        dui_core::diff::RenderChangeKind::TextChanged
                        | dui_core::diff::RenderChangeKind::LayoutMoved
                        | dui_core::diff::RenderChangeKind::StyleChanged => p.primary,
                    };
                    render_changes_col = render_changes_col.child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .border_l_2()
                            .border_color(accent)
                            .bg(p.background)
                            .child(
                                Label::new(chg.summary.clone())
                                    .text_xs()
                                    .text_color(p.foreground),
                            ),
                    );
                }
            }
            div()
                .id("inspector-inline-diff")
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(p.primary)
                .bg(p.glass_surface)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            Label::new(kind_text)
                                .text_xs()
                                .font_bold()
                                .text_color(p.primary),
                        )
                        .when(!ratio_text.is_empty(), |el| {
                            el.child(
                                Label::new(ratio_text)
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(p.foreground),
                            )
                        }),
                )
                .child(thumbs)
                .when(has_render_changes, |el| el.child(render_changes_col))
        });

        let render_nodes = self
            .render_trees
            .trees_by_screen_width
            .get(&(screen.path.clone(), self.selected_width))
            .cloned()
            .unwrap_or_default();
        let selected_node = self
            .selected_element_id
            .as_deref()
            .and_then(|id| render_nodes.iter().find(|n| n.id == id))
            .or_else(|| render_nodes.first())
            .cloned();

        let element_inspector_box = selected_node.map(|node| {
            let (title, bm_label, attr_label) = match self.lang {
                UiLang::Ko => ("요소 인스펙터", "박스 모델", "속성"),
                UiLang::ZhCn => ("元素检查器", "盒模型", "属性"),
                UiLang::En => ("Element inspector", "Box model", "Attributes"),
            };
            let bm = node.box_model.clone().unwrap_or_default();
            let content_w = (node.rect.width
                - bm.padding.left
                - bm.padding.right
                - bm.border.left
                - bm.border.right)
                .max(0);
            let content_h = (node.rect.height
                - bm.padding.top
                - bm.padding.bottom
                - bm.border.top
                - bm.border.bottom)
                .max(0);

            let mut pills_row = div().flex().flex_wrap().gap_1();
            for item in render_nodes.iter().take(12) {
                let is_active = item.id == node.id;
                let item_id = item.id.clone();
                pills_row = pills_row.child(
                    div()
                        .id(format!("el-pick-{}", item.id))
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(if is_active { p.primary } else { p.glass_line })
                        .bg(if is_active { p.primary } else { p.background })
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.selected_element_id = Some(item_id.clone());
                                cx.notify();
                            }),
                        )
                        .child(
                            Label::new(format!(
                                "{} ({}×{})",
                                item.id, item.rect.width, item.rect.height
                            ))
                            .text_xs()
                            .text_color(if is_active {
                                p.primary_foreground
                            } else {
                                p.foreground
                            }),
                        ),
                );
            }

            let mut props_col = div().flex().flex_col().gap_0p5();
            if let Some(gap) = &bm.gap {
                props_col = props_col.child(
                    Label::new(format!("gap: {gap}"))
                        .text_xs()
                        .text_color(p.muted_foreground),
                );
            }
            if let Some(radius) = &bm.border_radius {
                props_col = props_col.child(
                    Label::new(format!("border-radius: {radius}"))
                        .text_xs()
                        .text_color(p.muted_foreground),
                );
            }
            for (k, v) in node.style.iter().take(6) {
                props_col = props_col.child(
                    Label::new(format!("{k}: {v}"))
                        .text_xs()
                        .text_color(p.muted_foreground),
                );
            }
            let visible_attrs: Vec<_> = node
                .attributes
                .iter()
                .filter(|(k, _)| !k.starts_with("data-dui-"))
                .take(4)
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            if !visible_attrs.is_empty() {
                props_col = props_col.child(
                    Label::new(format!("{attr_label}: {}", visible_attrs.join(" · ")))
                        .text_xs()
                        .text_color(p.foreground),
                );
            }

            let margin_bg = Hsla {
                a: 0.16,
                ..Hsla::from(gpui_kit::rgb(0xf59e0b))
            };
            let padding_bg = Hsla {
                a: 0.16,
                ..Hsla::from(gpui_kit::rgb(0x10b981))
            };
            let content_bg = Hsla {
                a: 0.20,
                ..Hsla::from(gpui_kit::rgb(0x3b82f6))
            };

            div()
                .id("desktop-element-inspector")
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(p.glass_line)
                .bg(p.glass_surface)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            Label::new(format!("{title} ({})", render_nodes.len()))
                                .text_xs()
                                .font_semibold()
                                .text_color(p.foreground),
                        )
                        .child(
                            Label::new(format!(
                                "{}×{} px · ({}, {})",
                                node.rect.width, node.rect.height, node.rect.x, node.rect.y
                            ))
                            .text_xs()
                            .text_color(p.muted_foreground),
                        ),
                )
                .child(pills_row)
                // Nested DevTools Box-Model diagram (Margin -> Padding -> Content)
                .child(
                    div()
                        .p_1p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(Hsla::from(gpui_kit::rgb(0xf59e0b)))
                        .bg(margin_bg)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            Label::new(format!(
                                "{bm_label} · margin {} {} {} {}",
                                bm.margin.top, bm.margin.right, bm.margin.bottom, bm.margin.left
                            ))
                            .text_xs()
                            .text_color(p.foreground),
                        )
                        .child(
                            div()
                                .p_1p5()
                                .rounded_sm()
                                .border_1()
                                .border_color(Hsla::from(gpui_kit::rgb(0x10b981)))
                                .bg(padding_bg)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    Label::new(format!(
                                        "padding {} {} {} {}",
                                        bm.padding.top,
                                        bm.padding.right,
                                        bm.padding.bottom,
                                        bm.padding.left
                                    ))
                                    .text_xs()
                                    .text_color(p.foreground),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(Hsla::from(gpui_kit::rgb(0x3b82f6)))
                                        .bg(content_bg)
                                        .flex()
                                        .justify_center()
                                        .child(
                                            Label::new(format!(
                                                "{} · {content_w} × {content_h} px",
                                                node.id
                                            ))
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(p.foreground),
                                        ),
                                ),
                        ),
                )
                .child(props_col)
        });

        let diagnostic_box = active_cell.as_ref().and_then(|c| {
            let show_reason = c.status_kind != "verified";
            let path_diff = c
                .observed_path
                .as_deref()
                .filter(|obs| !obs.is_empty() && *obs != screen.path);
            if !show_reason
                && c.http_errors.is_empty()
                && path_diff.is_none()
                && c.screen_evidence.is_none()
            {
                return None;
            }
            let mut box_el = div()
                .id("inspector-cell-diagnostics")
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(if show_reason { p.primary } else { p.glass_line })
                .bg(p.glass_surface)
                .flex()
                .flex_col()
                .gap_1();
            if show_reason {
                let reason_text = c.reason.as_deref().unwrap_or("missing-evidence");
                box_el = box_el.child(
                    Label::new(format!("{} · {reason_text}", status_label(&c.status_kind)))
                        .text_xs()
                        .font_semibold()
                        .text_color(p.primary),
                );
            }
            if let Some(ev) = &c.screen_evidence {
                let unknown = tr.not_observed;
                let matched = |value: &Value| match value.as_bool() {
                    Some(true) => tr.matched,
                    Some(false) => tr.unmatched,
                    None => unknown,
                };
                let source = if ev["selectorSource"] == "project" {
                    tr.project_condition
                } else {
                    tr.default_readiness
                };
                for line in [
                    format!(
                        "{} · {}",
                        tr.screen_evidence,
                        status_label(ev["screenStatus"].as_str().unwrap_or("unverified"))
                    ),
                    format!(
                        "{} → {} · {}",
                        screen.path,
                        ev["observedPath"].as_str().unwrap_or(unknown),
                        matched(&ev["routeMatches"])
                    ),
                    format!(
                        "HTTP {}",
                        ev["documentStatus"]
                            .as_u64()
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| unknown.into())
                    ),
                    format!(
                        "{source} · {} · {}",
                        ev["selector"].as_str().unwrap_or(unknown),
                        matched(&ev["selectorMatched"])
                    ),
                ] {
                    box_el = box_el.child(Label::new(line).text_xs().text_color(p.foreground));
                }
                if let Some(canonical) = ev["canonicalPath"].as_str() {
                    box_el = box_el.child(
                        Label::new(format!(
                            "rel=canonical · {canonical} · {}",
                            matched(&ev["canonicalMatches"])
                        ))
                        .text_xs(),
                    );
                }
                if ev["selectorSource"] == "project" {
                    box_el = box_el.child(
                        Label::new(format!(
                            "{} · {}",
                            tr.visible_match,
                            matched(&ev["selectorVisible"])
                        ))
                        .text_xs(),
                    );
                }
                if ev["settled"] == false {
                    box_el = box_el.child(Label::new(tr.did_not_settle).text_xs());
                }
                if let Some(heading) = ev["heading"].as_str() {
                    box_el = box_el.child(
                        Label::new(format!("{} · {heading}", tr.observed_heading))
                            .text_xs()
                            .text_color(p.foreground),
                    );
                }
            }
            for err_line in &c.http_errors {
                box_el = box_el.child(
                    Label::new(err_line.clone())
                        .text_xs()
                        .text_color(p.foreground),
                );
            }
            if let Some(obs) = path_diff {
                box_el = box_el.child(
                    Label::new(format!("URL: {obs}"))
                        .text_xs()
                        .text_color(p.muted_foreground),
                );
            }
            Some(box_el)
        });

        // Floating glass panel (margin: 10px, rounded-xl) matching `apps/canvas` ScreenInspector 1:1
        div()
            .id("floating-inspector-wrapper")
            .w(px(332.0))
            .h_full()
            .flex_shrink_0()
            .p_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("desktop-inspector")
                    .size_full()
                    .p_4()
                    .rounded_xl()
                    .border_1()
                    .border_color(p.glass_line)
                    .bg(p.glass)
                    .shadow_lg()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        Label::new(title)
                                            .text_base()
                                            .font_bold()
                                            .text_color(p.foreground),
                                    )
                                    .child(
                                        Label::new(screen.path.clone())
                                            .text_xs()
                                            .text_color(p.muted_foreground),
                                    )
                                    .when_some(screen.native_source.as_ref(), |header, origin| {
                                        let location = match origin.line {
                                            Some(line) => format!("{}:{line}", origin.source),
                                            None => origin.source.clone(),
                                        };
                                        header.child(
                                            Label::new(location)
                                                .text_xs()
                                                .text_color(p.muted_foreground),
                                        )
                                    })
                                    .child(
                                        Label::new(tr.archive)
                                            .text_xs()
                                            .text_color(p.muted_foreground),
                                    ),
                            )
                            .child(
                                div()
                                    .id("inspector-close-btn")
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded_md()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.full_1x_detail = false;
                                            this.view_mode = ViewMode::Overview;
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        Label::new("✕").text_sm().text_color(p.muted_foreground),
                                    ),
                            ),
                    )
                    .when(!screen.cells.is_empty(), |panel| {
                        panel
                            .child(
                                Button::new("inspector-1x-toggle")
                                    .label(if self.full_1x_detail {
                                        tr.back_to_overview
                                    } else {
                                        tr.inspect_1x
                                    })
                                    .outline()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.full_1x_detail = !this.full_1x_detail;
                                        cx.notify();
                                    })),
                            )
                            .child(div().h(px(1.0)).w_full().bg(p.glass_line))
                            .child(
                                Label::new(if multiple_states {
                                    tr.states_and_widths
                                } else {
                                    tr.widths
                                })
                                .text_xs()
                                .text_color(p.muted_foreground),
                            )
                            .child(cells_col)
                    })
                    .when_some(inspector_diff_box, |el, diff_box| el.child(diff_box))
                    .when_some(diagnostic_box, |el, diag| el.child(diag))
                    .when_some(element_inspector_box, |el, el_box| el.child(el_box))
                    .child(div().h(px(1.0)).w_full().bg(p.glass_line))
                    .child(
                        Label::new(tr.links)
                            .text_xs()
                            .text_color(p.muted_foreground),
                    )
                    .child(links_col)
                    .child(div().h(px(1.0)).w_full().bg(p.glass_line))
                    .child(
                        Label::new(format!(
                            "{} ({})",
                            tr.review_comments,
                            matching_comments.len()
                        ))
                        .text_xs()
                        .text_color(p.muted_foreground),
                    )
                    .child(target_bar)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.comment_input)))
                            .child(
                                Button::new("post-comment")
                                    .label(tr.post)
                                    .primary()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.post_comment(window, cx);
                                    })),
                            ),
                    )
                    .when_some(self.error_message.clone(), |el, err| {
                        el.child(Label::new(err).text_xs().text_color(p.primary))
                    })
                    .child(comments_col),
            )
    }

    /// Live session preview + typed state editor matching `apps/canvas` LiveStage & LiveInspector.
    fn render_diff_stage(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal();
        let tr = i18n::strings(self.lang);
        let Some(after_run) = self.active_run().cloned() else {
            return div()
                .id("desktop-diff-empty")
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Label::new(tr.workspace_empty).text_color(p.muted_foreground));
        };

        let peer_runs: Vec<(usize, String)> = self
            .workspace
            .runs
            .iter()
            .enumerate()
            .filter(|(i, r)| *i != self.selected_run && r.project_id == after_run.project_id)
            .map(|(i, r)| (i, format!("{} · {}", r.project_name, short_run_id(&r.id))))
            .collect();

        if peer_runs.is_empty() {
            return div()
                .id("desktop-diff-need-two")
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Label::new(tr.need_two_runs).text_color(p.muted_foreground));
        }

        self.ensure_diff_loaded();
        let entries = self.diff_entries.clone();

        let mut before_pills = div().flex().items_center().gap_1();
        for (idx, label) in peer_runs.into_iter().take(3) {
            let active = self.compare_run == Some(idx);
            before_pills = before_pills.child(
                Button::new(format!("diff-before-{idx}"))
                    .label(label)
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.compare_run = Some(idx);
                        this.diff_cache_key = None;
                        this.ensure_diff_loaded();
                        cx.notify();
                    })),
            );
        }

        let header = div()
            .mx_3()
            .mt_2()
            .px_4()
            .py_3()
            .rounded_xl()
            .border_1()
            .border_color(p.glass_line)
            .bg(p.glass)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Button::new("diff-back-overview")
                            .label(format!("← {}", tr.back_to_overview))
                            .outline()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.view_mode = ViewMode::Overview;
                                cx.notify();
                            })),
                    )
                    .child(
                        Label::new(tr.diff_title)
                            .text_sm()
                            .font_semibold()
                            .text_color(p.foreground),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                Label::new(tr.before_capture)
                                    .text_xs()
                                    .text_color(p.muted_foreground),
                            )
                            .child(before_pills),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                Label::new(tr.after_capture)
                                    .text_xs()
                                    .text_color(p.muted_foreground),
                            )
                            .child(
                                Label::new(format!(
                                    "{} · {}",
                                    after_run.project_name,
                                    short_run_id(&after_run.id)
                                ))
                                .text_xs()
                                .font_semibold()
                                .text_color(p.foreground),
                            ),
                    ),
            )
            .child(
                Label::new(format!("{} changed", entries.len()))
                    .text_xs()
                    .text_color(p.muted_foreground),
            );

        let mut cards = div()
            .id("desktop-diff-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_3();

        if entries.is_empty() {
            cards = cards.child(
                div()
                    .p_6()
                    .rounded_xl()
                    .border_1()
                    .border_color(p.glass_line)
                    .bg(p.glass)
                    .child(
                        Label::new(tr.no_changes)
                            .text_sm()
                            .text_color(p.muted_foreground),
                    ),
            );
        } else {
            for (idx, entry) in entries.iter().take(12).enumerate() {
                let before_img = entry
                    .before_blob
                    .as_deref()
                    .and_then(|path| self.images.get_or_decode(path));
                let after_img = entry
                    .after_blob
                    .as_deref()
                    .and_then(|path| self.images.get_or_decode(path));

                let meta = match (entry.changed_pixels, entry.diff_percent) {
                    (Some(px_cnt), Some(pct)) => format!(
                        "{} · {} px · {} · {px_cnt} px ({pct:.2}%)",
                        entry.path, entry.width_px, entry.kind
                    ),
                    _ => format!("{} · {} px · {}", entry.path, entry.width_px, entry.kind),
                };

                let thumb = |title: &str, ri: Option<Arc<RenderImage>>, accent_border: bool| {
                    let body = if let Some(image) = ri {
                        div()
                            .w(px(260.0))
                            .h(px(176.0))
                            .overflow_hidden()
                            .rounded_md()
                            .border_1()
                            .border_color(if accent_border { p.primary } else { p.border })
                            .bg(p.card)
                            .child(img(ImageSource::Render(image)).w(px(260.0)).h(px(176.0)))
                    } else {
                        div()
                            .w(px(260.0))
                            .h(px(176.0))
                            .rounded_md()
                            .border_1()
                            .border_color(p.glass_line)
                            .bg(p.card)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Label::new("—").text_xs().text_color(p.muted_foreground))
                    };
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            Label::new(title.to_owned())
                                .text_xs()
                                .text_color(p.muted_foreground),
                        )
                        .child(body)
                };

                cards = cards.child(
                    div()
                        .id(format!("diff-card-{idx}"))
                        .p_4()
                        .rounded_xl()
                        .border_1()
                        .border_color(p.glass_line)
                        .bg(p.glass)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            Label::new(meta)
                                .text_xs()
                                .font_semibold()
                                .text_color(p.foreground),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(thumb(tr.before, before_img, false))
                                .child(thumb(tr.after, after_img, false))
                                .child(thumb(tr.overlay, entry.overlay.clone(), true)),
                        ),
                );
            }
        }

        div()
            .id("desktop-diff-stage")
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .child(header)
            .child(cards)
    }
}

impl Render for DuiDesktopView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Cards hand their rasterised pictures back to the window once per frame.
        dui_render_gpui::begin_frame(window);
        let p = self.pal();
        let win_bounds = window.viewport_size();
        let width = f32::from(win_bounds.width);
        let height = f32::from(win_bounds.height - TITLE_BAR_HEIGHT);
        if (width, height) != (self.viewport_w, self.viewport_h) {
            let was_narrow = self.narrow();
            self.viewport_w = width;
            if self.narrow() && !was_narrow {
                self.rail_collapsed = true;
            }
            self.viewport_h = height;
            if self.auto_fit {
                self.fit_map();
            }
        }

        let title_bar = self.render_title_bar(cx);
        let rail = self.render_workspace_rail(cx);
        let picker_modal = self.picker_open.then(|| self.render_work_picker_modal(cx));
        let options_modal = self.options_open.then(|| self.render_map_options_modal(cx));

        let is_full_bleed_map = matches!(self.view_mode, ViewMode::Overview)
            || (self.view_mode == ViewMode::Detail && !self.full_1x_detail);

        let mut body = div().relative().flex_1().w_full().overflow_hidden();

        if is_full_bleed_map {
            let focus_active = self.view_mode == ViewMode::Detail;
            let map = self.render_overview_stage(focus_active, cx);
            let floating_rail = div().absolute().top_0().bottom_0().left_0().child(rail);
            body = body.child(map).child(floating_rail);
            if focus_active
                && let (Some(run), Some(screen)) =
                    (self.active_run().cloned(), self.active_screen().cloned())
            {
                let insp = self.render_floating_inspector(&run, &screen, cx);
                body = body.child(div().absolute().top_0().bottom_0().right_0().child(insp));
            }
        } else {
            body = body.flex().flex_row().child(rail);
            body = match self.view_mode {
                ViewMode::Detail => body.child(self.render_detail_stage(cx)),
                ViewMode::Diff => body.child(self.render_diff_stage(cx)),
                ViewMode::Overview => body.child(self.render_overview_stage(false, cx)),
            };
        }

        let mut root = div()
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
            .child(body);

        if let Some(modal) = picker_modal {
            root = root.child(modal);
        }
        if let Some(modal) = options_modal {
            root = root.child(modal);
        }
        root
    }
}
