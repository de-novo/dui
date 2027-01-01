//! The view's first state, from the saved runs and the command line.
use super::{CanvasDiffVisualMode, CommentTargetChoice, DuiDesktopView, state::peer_run};
use crate::{
    i18n,
    options::{LaunchOptions, ViewMode},
    store::{self, CellItem, DesktopWorkspace, ImageCache, RunItem, RunRenderTrees, ScreenItem},
};
use gpui_kit::{AppContext, Context, Window, component::input::InputState, point, px};
use std::collections::BTreeMap;

/// The run asked for, else the first of the project asked for, else the first with a picture.
fn first_run(runs: &[RunItem], opts: &LaunchOptions) -> usize {
    let found = if let Some(id) = &opts.run_id {
        runs.iter()
            .position(|r| r.id == *id || r.id.ends_with(id.as_str()))
    } else if let Some(project) = &opts.project {
        runs.iter()
            .position(|r| r.project_id == *project || r.project_name == *project)
    } else {
        let captured = |cell: &CellItem| cell.status_kind == "verified" && cell.blob_path.is_some();
        let shown = |s: &ScreenItem| s.native_source.is_some() || s.cells.iter().any(captured);
        runs.iter().position(|r| r.screens.iter().any(shown))
    };
    found.unwrap_or(0)
}

fn first_screen(run: Option<&RunItem>, path: Option<&str>) -> usize {
    let found = run.zip(path).and_then(|(run, target)| {
        let screens = &run.screens;
        screens
            .iter()
            .position(|s| s.path == target)
            .or_else(|| screens.iter().position(|s| s.path.ends_with(target)))
    });
    found.unwrap_or(0)
}

fn first_width(run: Option<&RunItem>, wanted: Option<u32>) -> u32 {
    run.and_then(|run| {
        let widths = run.widths();
        let mut cells = run.screens.iter().flat_map(|s| &s.cells);
        let captured = cells.any(|c| c.width_px > 0);
        wanted
            .filter(|w| !captured || widths.contains(w))
            .or_else(|| widths.into_iter().max())
    })
    .unwrap_or(1280)
}

impl DuiDesktopView {
    pub fn new(opts: LaunchOptions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace =
            store::load_workspace(&opts.dui_home).unwrap_or_else(|_| DesktopWorkspace {
                dui_home: opts.dui_home.clone(),
                db_path: opts.dui_home.join("dui.db"),
                runs: Vec::new(),
                comments: Vec::new(),
            });
        let selected_run = first_run(&workspace.runs, &opts);
        let run = workspace.runs.get(selected_run);
        let selected_screen = first_screen(run, opts.screen_path.as_deref());
        let selected_width = first_width(run, opts.card_width);
        let compare_run = peer_run(&workspace.runs, selected_run);

        let placeholder = i18n::strings(opts.lang).comment_placeholder;
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let comment_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));

        let mut this = Self {
            dui_home: opts.dui_home,
            workspace,
            images: ImageCache::default(),
            selected_run,
            compare_run,
            selected_screen,
            hovered_screen: None,
            selected_width,
            selected_cell: 0,
            full_1x_detail: opts.full_1x && opts.view == ViewMode::Detail,
            view_mode: opts.view,
            rail_collapsed: false,
            picker_open: false,
            options_open: false,
            dark_mode: opts.dark,
            lang: opts.lang,
            pan_x: 32.0,
            pan_y: 32.0,
            zoom: 0.12,
            auto_fit: true,
            dragging: false,
            drag_moved: false,
            drag_last: point(px(0.0), px(0.0)),
            viewport_w: 0.0,
            viewport_h: 0.0,
            focus_handle,
            search_trigger: cx.focus_handle().tab_stop(true),
            comment_input,
            comment_target: CommentTargetChoice::Screen,
            error_message: None,
            diff_cache_key: None,
            diff_entries: Vec::new(),
            canvas_diff_enabled: opts.canvas_diff,
            run_models: BTreeMap::new(),
            model_cards: BTreeMap::new(),
            preparing: Default::default(),
            live: None,
            card_text: window.text_system().clone(),
            card_scale: window.scale_factor(),
            show_capture_evidence: opts.capture_evidence,
            canvas_diff_changed_only: false,
            canvas_diff_mode: CanvasDiffVisualMode::Render,
            title_parts: Vec::new(),
            render_trees_run: None,
            render_trees: RunRenderTrees::default(),
            selected_element_id: None,
            travel: Default::default(),
        };
        this.ensure_render_trees();
        this.sync_cell_to_width();
        if this.view_mode == ViewMode::Diff || this.canvas_diff_enabled {
            this.ensure_diff_loaded();
        }
        if let Some(port) = opts.live {
            Self::follow_server(port, window, cx);
        }
        this
    }
}
