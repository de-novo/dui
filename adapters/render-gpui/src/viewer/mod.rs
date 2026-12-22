//! A single GPUI view shared by the desktop and WebAssembly entry points.
mod archive;
mod camera;
pub mod evidence;
#[path = "../../fixtures/map.rs"]
mod fixture;
mod images;
mod launch;
mod load;
pub mod manifest;
mod page_font_files;
mod paint;
mod ui;
pub mod value_sets;
pub use fixture::demo;
pub use launch::{LaunchOptions, is_safe_key};

use crate::RenderEnv;
pub use archive::{Archive, ChoiceKind, ListControl, SourceInputs, StateRequest};
use camera::{Camera, Pos, Rect};
pub use evidence::{CommentList, DiffReport};
use gpui::{prelude::*, *};
pub use manifest::{ProjectEntry, ProjectManifest, validate_relative_path};
use serde_json::Value;
use std::collections::BTreeMap;
pub use value_sets::{ListCount, SavedValueSet, ValueSetStore};

const TOP: f32 = 56.;
const INSET: f32 = 10.;
const PANEL: f32 = 340.;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InspectorTab {
    Inspect,
    Diff,
    Comments,
}

impl InspectorTab {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inspect => "inspect",
            Self::Diff => "diff",
            Self::Comments => "comments",
        }
    }
}

pub struct ProjectBundle {
    pub entry: ProjectEntry,
    pub archive: Result<Archive, String>,
    pub loaded: bool,
}

struct PendingState {
    screen: usize,
    index: usize,
    request: StateRequest,
    preset: Option<value_sets::SavedValueSet>,
}

type ProjectLoader = Box<
    dyn Fn(
        usize,
        u64,
        (u32, u32),
        Option<StateRequest>,
        ProjectEntry,
        &mut Window,
        &mut Context<Viewer>,
    ),
>;

/// Built-in multi-project showcase bundled for default web and desktop `--map` launches:
/// 1. City Guide (40-screen multi-locale stress map — active by default)
/// 2. Workspace · TSX (real `dui map` TSX expansion with declared states, diff, comments & unverified card)
/// 3. Dispatch · HTML+CSS (real `dui map examples/dispatch` with declared `<dialog>` overlay, diff & comments)
pub fn builtin_showcase() -> Vec<ProjectBundle> {
    let city = ProjectBundle {
        entry: ProjectEntry {
            key: "city-guide".into(),
            name: "City Guide · 40".into(),
            branch: Some("main".into()),
            version: Some("demo".into()),
            archive: "builtin:demo".into(),
            source_inputs: None,
            diff: None,
            comments: None,
            writable_comments: false,
        },
        archive: Archive::read(&demo()),
        loaded: true,
    };

    let workspace_archive = (|| -> Result<Archive, String> {
        let overview: Value = serde_json::from_str(include_str!(
            "../../fixtures/showcase/workspace/overview.json"
        ))
        .map_err(|e| e.to_string())?;
        let model = Archive::read(include_str!(
            "../../fixtures/showcase/workspace/source-model.json"
        ));
        let models = BTreeMap::from([("source-model.json".into(), model)]);
        let mut archive = Archive::from_run(&overview, &models)?;
        let inputs = SourceInputs::parse(include_str!(
            "../../fixtures/showcase/workspace/source-inputs.json"
        ))?;
        archive.attach_source_inputs(&inputs);
        let diff = DiffReport::parse(include_str!("../../fixtures/showcase/workspace/diff.json"))?;
        archive.attach_diff(diff);
        let comments = CommentList::parse(include_str!(
            "../../fixtures/showcase/workspace/comments.json"
        ))?;
        archive.attach_comments(comments);
        Ok(archive)
    })();
    let workspace = ProjectBundle {
        entry: ProjectEntry {
            key: "workspace".into(),
            name: "Workspace · TSX".into(),
            branch: Some("main".into()),
            version: Some("tsx".into()),
            archive: "showcase/workspace/overview.json".into(),
            source_inputs: Some("showcase/workspace/source-inputs.json".into()),
            diff: Some("showcase/workspace/diff.json".into()),
            comments: Some("showcase/workspace/comments.json".into()),
            writable_comments: false,
        },
        archive: workspace_archive,
        loaded: true,
    };

    let dispatch_archive = (|| -> Result<Archive, String> {
        let graph: Value =
            serde_json::from_str(include_str!("../../fixtures/showcase/dispatch/graph.json"))
                .map_err(|e| e.to_string())?;
        let model = Archive::read(include_str!(
            "../../fixtures/showcase/dispatch/source-model.json"
        ));
        let models = BTreeMap::from([("source-model.json".into(), model)]);
        let mut archive = Archive::from_run(&graph, &models)?;
        let diff = DiffReport::parse(include_str!("../../fixtures/showcase/dispatch/diff.json"))?;
        archive.attach_diff(diff);
        let comments = CommentList::parse(include_str!(
            "../../fixtures/showcase/dispatch/comments.json"
        ))?;
        archive.attach_comments(comments);
        Ok(archive)
    })();
    let dispatch = ProjectBundle {
        entry: ProjectEntry {
            key: "dispatch".into(),
            name: "Dispatch · HTML".into(),
            branch: Some("main".into()),
            version: Some("html".into()),
            archive: "showcase/dispatch/graph.json".into(),
            source_inputs: None,
            diff: Some("showcase/dispatch/diff.json".into()),
            comments: Some("showcase/dispatch/comments.json".into()),
            writable_comments: false,
        },
        archive: dispatch_archive,
        loaded: true,
    };

    vec![city, workspace, dispatch]
}

#[derive(Clone)]
enum Action {
    ToggleRail,
    ToggleInspector,
    ToggleOverview,
    ActualSize,
    Zoom(f32),
    Fit,
    Viewport,
    Theme,
    Filter,
    Close,
    Slot(usize),
    SlotValue(usize, usize),
    ListCount(usize, ListCount),
    SaveValueSet(Option<String>),
    ApplyValueSet(String),
    DeleteValueSet(String),
    Step(isize),
    Project(usize),
    Tab(InspectorTab),
    State(usize),
    Overlay(Option<usize>),
    SelectScreen(usize),
    CopyLocation(String),
}

#[derive(Default)]
struct InspectorFocus {
    controls: Vec<(FocusHandle, std::rc::Rc<std::cell::Cell<Pixels>>)>,
    visible: usize,
    scroll: ScrollHandle,
}

pub struct Viewer {
    rail_compact: Option<bool>,
    inspector_open: bool,
    inspector_focus: std::cell::RefCell<InspectorFocus>,
    projects: Vec<ProjectBundle>,
    active_project: usize,
    loading_project: Option<usize>,
    generation: u64,
    pending_size: Option<(u32, u32)>,
    pending_state: Option<PendingState>,
    project_loader: Option<ProjectLoader>,
    archive: Archive,
    value_sets: ValueSetStore,
    single_archive: bool,
    storage_error: bool,
    error: Option<String>,
    env: RenderEnv,
    focus: FocusHandle,
    camera: Camera,
    overview: Option<Camera>,
    area: Rect,
    visible: Vec<usize>,
    selected: Option<usize>,
    node: Option<String>,
    tab: InspectorTab,
    comment_source: Option<String>,
    drag: Option<(Pos, Pos)>,
    filter: String,
    searching: bool,
    status: fn(Value),
    /// What the renderer could not draw on each card the last time it was painted, by
    /// archive generation and card.
    paint_failures: std::cell::RefCell<BTreeMap<(u64, usize), Vec<crate::raster::Failure>>>,
}

impl Viewer {
    pub fn new(
        input: Result<(Archive, String), String>,
        status: fn(Value),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (input, scope) = match input {
            Ok((archive, scope)) => (Ok(archive), scope),
            Err(error) => (Err(error), "unavailable".into()),
        };
        let single = ProjectBundle {
            entry: ProjectEntry {
                key: scope,
                name: "Archive".into(),
                branch: None,
                version: None,
                archive: "archive".into(),
                source_inputs: None,
                diff: None,
                comments: None,
                writable_comments: false,
            },
            archive: input,
            loaded: true,
        };
        let mut viewer = Self::new_workspace(vec![single], 0, status, window, cx);
        viewer.single_archive = true;
        viewer
    }

    pub fn new_workspace(
        mut projects: Vec<ProjectBundle>,
        active: usize,
        status: fn(Value),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if projects.is_empty() {
            projects.push(ProjectBundle {
                entry: ProjectEntry {
                    key: "empty".into(),
                    name: "Empty".into(),
                    branch: None,
                    version: None,
                    archive: "empty".into(),
                    source_inputs: None,
                    diff: None,
                    comments: None,
                    writable_comments: false,
                },
                archive: Err("No projects in manifest".into()),
                loaded: true,
            });
        }
        let active_project = active.min(projects.len() - 1);
        let initial = std::mem::replace(
            &mut projects[active_project].archive,
            Ok(Archive::default()),
        );
        let (mut archive, error) = match initial {
            Ok(data) => (data, None),
            Err(message) => (Archive::default(), Some(message)),
        };
        let mut env = RenderEnv::default();
        if let Some((w, h)) = archive.active_viewport {
            env.width = w as f32;
            env.height = h as f32;
        }
        archive.layout(&env, window, None);
        let value_sets = ValueSetStore::load_default();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            rail_compact: None,
            inspector_open: false,
            visible: (0..archive.cards.len()).collect(),
            projects,
            active_project,
            loading_project: None,
            generation: 0,
            pending_size: None,
            pending_state: None,
            project_loader: None,
            archive,
            single_archive: false,
            storage_error: value_sets.is_err(),
            value_sets: value_sets.unwrap_or_default(),
            error,
            env,
            focus,
            inspector_focus: Default::default(),
            camera: Camera::default(),
            overview: None,
            area: Rect::default(),
            selected: None,
            node: None,
            tab: InspectorTab::Inspect,
            comment_source: None,
            drag: None,
            filter: String::new(),
            searching: false,
            status,
            paint_failures: Default::default(),
        }
    }

    /// Apply deep-link options after the first layout: compare mode selects the
    /// first visible screen and opens the `Diff` tab.
    pub fn apply_launch(
        &mut self,
        options: &LaunchOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = options.initial_tab() {
            self.action(Action::Tab(tab), window, cx);
        }
    }

    /// Whether the active project accepts comment writes (`dui open` only).
    pub fn writable_comments(&self) -> bool {
        self.projects[self.active_project].entry.writable_comments
    }

    /// Replace the active project's comments with a freshly fetched list.
    /// Returns whether anything changed.
    pub fn replace_comments(&mut self, raw: &str) -> bool {
        match CommentList::parse(raw) {
            Ok(list) if list != self.archive.comments => {
                self.archive.attach_comments(list);
                true
            }
            Ok(_) | Err(_) => false,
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
            "comments" => {
                if self.writable_comments() && self.replace_comments(&value) {
                    cx.notify();
                }
            }
            "theme" => self.action(Action::Theme, window, cx),
            "viewport" => self.action(Action::Viewport, window, cx),
            "project" => {
                let target = self
                    .projects
                    .iter()
                    .position(|p| p.entry.key == value)
                    .or_else(|| value.parse::<usize>().ok());
                if let Some(index) = target {
                    self.action(Action::Project(index), window, cx);
                }
            }
            "tab" => {
                let tab = match value.as_str() {
                    "inspect" => Some(InspectorTab::Inspect),
                    "diff" => Some(InspectorTab::Diff),
                    "comments" => Some(InspectorTab::Comments),
                    _ => None,
                };
                if let Some(tab) = tab {
                    self.action(Action::Tab(tab), window, cx);
                }
            }
            "state" => {
                if let Some(i) = self.selected {
                    let target = self.archive.cards[i]
                        .states
                        .iter()
                        .position(|s| s.id == value || s.label == value)
                        .or_else(|| value.parse::<usize>().ok());
                    if let Some(idx) = target {
                        self.action(Action::State(idx), window, cx);
                    }
                }
            }
            "overlay" => {
                if let Some(i) = self.selected {
                    if value.is_empty() || value == "none" || value == "base" {
                        self.action(Action::Overlay(None), window, cx);
                    } else {
                        let target = self.archive.cards[i]
                            .overlays
                            .iter()
                            .position(|o| o.name == value || o.id == value)
                            .or_else(|| value.parse::<usize>().ok());
                        if let Some(idx) = target {
                            self.action(Action::Overlay(Some(idx)), window, cx);
                        }
                    }
                }
            }
            "select" => {
                let target = self
                    .archive
                    .cards
                    .iter()
                    .position(|c| c.route == value || c.name == value)
                    .or_else(|| value.parse::<usize>().ok());
                if let Some(idx) = target {
                    self.action(Action::SelectScreen(idx), window, cx);
                }
            }
            "slot" => {
                if let Some(i) = self.selected {
                    if let Some((slot_key, raw_val)) = value.split_once('=') {
                        let key = slot_key.trim();
                        let target = self.archive.cards[i]
                            .choices
                            .iter()
                            .position(|c| c.id == key || c.name == key)
                            .or_else(|| key.parse::<usize>().ok());
                        if let Some(slot_idx) = target
                            && self.archive.cards[i].choices[slot_idx].set_str(raw_val)
                        {
                            self.archive.layout(&self.env, window, Some(i));
                            cx.notify();
                        }
                    } else {
                        let key = value.trim();
                        let target = self.archive.cards[i]
                            .choices
                            .iter()
                            .position(|c| c.id == key || c.name == key)
                            .or_else(|| key.parse::<usize>().ok());
                        if let Some(slot_idx) = target {
                            self.action(Action::Slot(slot_idx), window, cx);
                        }
                    }
                }
            }
            "list" => {
                if let Some(i) = self.selected
                    && let Some((list_key, raw_count)) = value.split_once('=')
                    && let Some(count) = ListCount::parse(raw_count)
                {
                    let key = list_key.trim();
                    let target = self.archive.cards[i]
                        .lists
                        .iter()
                        .position(|l| l.id == key || l.name == key)
                        .or_else(|| key.parse::<usize>().ok());
                    if let Some(list_idx) = target {
                        self.action(Action::ListCount(list_idx, count), window, cx);
                    }
                }
            }
            "saveSet" => {
                let name = (!value.trim().is_empty()).then_some(value);
                self.action(Action::SaveValueSet(name), window, cx);
            }
            "applySet" => {
                if !value.trim().is_empty() {
                    self.action(Action::ApplyValueSet(value), window, cx);
                }
            }
            "deleteSet" => {
                if !value.trim().is_empty() {
                    self.action(Action::DeleteValueSet(value), window, cx);
                }
            }
            "reloadSets" => {
                self.reload_sets();
                cx.notify();
            }
            _ => {}
        }
    }

    fn reload_sets(&mut self) -> bool {
        let result = ValueSetStore::load_default();
        self.storage_error = result.is_err();
        self.value_sets = result.unwrap_or_default();
        !self.storage_error
    }

    fn persist_sets(&mut self) {
        if self.value_sets.persist_default().is_err() {
            self.reload_sets();
            self.storage_error = true;
        }
    }

    fn active_project_key(&self) -> String {
        let kind = if self.single_archive {
            "archive"
        } else {
            "manifest"
        };
        format!("{kind}:{}", self.projects[self.active_project].entry.key)
    }

    pub(super) fn screen_value_sets(&self, i: usize) -> &[SavedValueSet] {
        self.value_sets
            .for_screen(&self.active_project_key(), &self.archive.cards[i].route)
    }

    fn has_projects(&self) -> bool {
        self.projects.len() > 1
    }

    fn compact(&self, window: &Window) -> bool {
        self.rail_compact.unwrap_or_else(|| self.small(window))
    }

    fn rail_width(&self, window: &Window) -> f32 {
        if self.compact(window) { 48. } else { 196. }
    }

    fn inspecting(&self) -> bool {
        self.selected.is_some() && self.inspector_open
    }

    fn viewport(&self) -> Size<Pixels> {
        size(px(self.env.width), px(self.env.height))
    }

    fn small(&self, window: &Window) -> bool {
        window.viewport_size().width < px(760.)
    }

    fn map_area(&self, window: &Window) -> Rect {
        let small = self.small(window);
        let focus = self.selected.is_some();
        let left = if small && focus {
            0.
        } else if small {
            114.
        } else {
            self.rail_width(window) + 70.
        };
        let right = if small && focus {
            0.
        } else if !small && self.inspecting() {
            PANEL + 18.
        } else {
            8.
        };
        let bottom = if small && focus {
            60. + if self.inspecting() {
                f32::from(self.sheet_height(window))
            } else {
                0.
            }
        } else {
            INSET
        };
        let screen = window.viewport_size();
        Rect {
            origin: point(px(left), px(TOP)),
            size: size(
                (screen.width - px(left + right)).max(px(1.)),
                (screen.height - px(TOP + bottom)).max(px(1.)),
            ),
        }
    }

    fn sheet_height(&self, window: &Window) -> Pixels {
        let height = window.viewport_size().height;
        // The native comment composer sits over the sheet; keep the list readable.
        if cfg!(target_family = "wasm")
            && self.tab == InspectorTab::Comments
            && self.writable_comments()
        {
            (height * 0.62).min(px(540.))
        } else {
            (height * 0.42).min(px(360.))
        }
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

    pub fn set_project_loader(
        &mut self,
        loader: impl Fn(
            usize,
            u64,
            (u32, u32),
            Option<StateRequest>,
            ProjectEntry,
            &mut Window,
            &mut Context<Self>,
        ) + 'static,
    ) {
        self.project_loader = Some(Box::new(loader));
    }

    fn request_project(&mut self, size: (u32, u32), window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active_project;
        if let Some(loader) = self.project_loader.take() {
            self.generation += 1;
            self.loading_project = Some(index);
            loader(
                index,
                self.generation,
                size,
                None,
                self.projects[index].entry.clone(),
                window,
                cx,
            );
            self.project_loader = Some(loader);
        } else {
            self.error = Some("Project archive not loaded".into());
        }
    }

    fn choose_state(
        &mut self,
        screen: usize,
        index: usize,
        preset: Option<value_sets::SavedValueSet>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.loading_project.is_some() {
            return;
        }
        self.pending_state = None;
        self.generation += 1;
        self.error = None;
        match self.archive.cards[screen].state_request(index) {
            Ok(Some(request)) => {
                let Some(loader) = self.project_loader.as_ref() else {
                    self.error = Some("State model unavailable".into());
                    return;
                };
                self.pending_state = Some(PendingState {
                    screen,
                    index,
                    request: request.clone(),
                    preset,
                });
                loader(
                    self.active_project,
                    self.generation,
                    (self.env.width as u32, self.env.height as u32),
                    Some(request),
                    self.projects[self.active_project].entry.clone(),
                    window,
                    cx,
                );
            }
            Ok(None) => {
                let card = &mut self.archive.cards[screen];
                card.select_state(index);
                if let Some(set) = preset {
                    card.apply_value_set(&set);
                }
                self.archive.layout(&self.env, window, Some(screen));
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn finish_project_load(
        &mut self,
        index: usize,
        generation: u64,
        result: Result<Archive, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation
            || index >= self.projects.len()
            || self.active_project != index
        {
            return;
        }
        if let Some(pending) = self.pending_state.take() {
            if self.selected == Some(pending.screen) {
                match result.and_then(|a| {
                    self.archive.cards[pending.screen].store_state(&pending.request, a)
                }) {
                    Ok(()) => {
                        self.choose_state(pending.screen, pending.index, pending.preset, window, cx)
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            cx.notify();
            return;
        }
        self.loading_project = None;
        if let Some(size) = self.pending_size.take() {
            let loaded = result.and_then(|archive| {
                if archive.active_viewport != Some(size) {
                    return Err("Viewport response mismatch".into());
                }
                self.archive.add_viewport(size, Some(archive))
            });
            match loaded {
                Ok(()) => {
                    self.archive.deferred.remove(&size);
                    self.error = None;
                    self.action(Action::Viewport, window, cx);
                }
                Err(reason) => self.error = Some(reason),
            }
            cx.notify();
            return;
        }
        let result = if self.projects[index].loaded {
            let size = (self.env.width as u32, self.env.height as u32);
            result.and_then(|variant| {
                if variant.active_viewport != Some(size) {
                    return Err("Viewport response mismatch".into());
                }
                let cached = self.projects[index]
                    .archive
                    .as_mut()
                    .map_err(|e| e.clone())?;
                cached.add_viewport(size, Some(variant))?;
                cached.deferred.remove(&size);
                Ok(std::mem::take(cached))
            })
        } else {
            result
        };
        self.projects[index].loaded = true;
        match result {
            Ok(mut archive) => {
                archive.layout(&self.env, window, None);
                self.archive = archive;
                self.error = None;
            }
            Err(err) => {
                self.archive = Archive::default();
                self.error = Some(err);
            }
        }
        self.visible = (0..self.archive.cards.len()).collect();
        self.fit(window);
        cx.notify();
    }

    fn switch_project(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.projects.len() || index == self.active_project {
            return;
        }
        self.generation += 1;
        if self.pending_size.take().is_some() {
            self.loading_project = None;
        }
        if self.loading_project != Some(self.active_project) {
            let evict = self.project_loader.is_some()
                && self.projects[self.active_project].entry.archive != "builtin:demo"
                && self.archive.cards.len() > 8;
            if evict {
                self.archive = Archive::default();
                self.error = None;
                self.projects[self.active_project].archive = Ok(Archive::default());
                self.projects[self.active_project].loaded = false;
            } else {
                let prev = match self.error.take() {
                    Some(err) if self.archive.cards.is_empty() => Err(err),
                    _ => Ok(std::mem::take(&mut self.archive)),
                };
                self.projects[self.active_project].archive = prev;
                self.projects[self.active_project].loaded = true;
            }
        } else {
            self.archive = Archive::default();
            self.error = None;
        }
        self.active_project = index;
        self.loading_project = None;
        self.filter.clear();
        self.searching = false;
        self.selected = None;
        self.node = None;
        self.comment_source = None;
        self.overview = None;
        self.tab = InspectorTab::Inspect;
        if !self.projects[index].loaded {
            self.archive = Archive::default();
            self.error = None;
            self.visible.clear();
            self.request_project((self.env.width as u32, self.env.height as u32), window, cx);
            return;
        }
        let next = std::mem::replace(
            &mut self.projects[self.active_project].archive,
            Ok(Archive::default()),
        );
        match next {
            Ok(mut archive) => {
                let size = (self.env.width as u32, self.env.height as u32);
                if archive.deferred.contains(&size) {
                    self.projects[index].archive = Ok(archive);
                    self.archive = Archive::default();
                    self.visible.clear();
                    self.request_project(size, window, cx);
                    return;
                }
                archive.layout(&self.env, window, None);
                self.archive = archive;
                self.error = None;
            }
            Err(err) => {
                self.archive = Archive::default();
                self.error = Some(err);
            }
        }
        self.visible = (0..self.archive.cards.len()).collect();
        self.fit(window);
    }

    fn select(&mut self, i: usize, window: &Window) {
        if i >= self.archive.cards.len() {
            return;
        }
        // Deep links select before the first frame has fitted the map.
        if self.camera.columns == 0 {
            self.fit(window);
        }
        if self.selected.is_none() {
            self.overview = Some(self.camera);
            self.inspector_open = !self.small(window);
        }
        self.selected = Some(i);
        self.node = None;
        self.comment_source = None;
        self.searching = false;
        self.focus_card(i, window);
    }

    fn focus_card(&mut self, i: usize, window: &Window) {
        self.area = self.map_area(window);
        self.camera.zoom = Camera::focus_zoom(self.area, self.viewport());
        self.camera.pitch = self.env.width * self.camera.zoom * 1.32;
        self.camera.label_band = 32.;
        self.camera.fitted = false;
        if let Some(pos) = self.visible.iter().position(|id| *id == i) {
            let rect = self.camera.rect(pos, self.viewport());
            self.camera.origin += self.area.center() - rect.center() - point(px(0.), px(10.));
        }
    }

    fn close(&mut self, window: &Window) {
        self.selected = None;
        self.node = None;
        self.comment_source = None;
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
        if matches!(
            action,
            Action::Viewport
                | Action::Project(_)
                | Action::SelectScreen(_)
                | Action::Step(_)
                | Action::Close
        ) && self.pending_state.take().is_some()
        {
            self.generation += 1;
        }
        if !matches!(
            action,
            Action::SlotValue(..)
                | Action::ListCount(..)
                | Action::SaveValueSet(_)
                | Action::ApplyValueSet(_)
                | Action::State(_)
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
            Action::ToggleOverview => {
                if let Some(index) = self.selected {
                    if self.camera.fitted {
                        self.focus_card(index, window);
                    } else {
                        self.fit(window);
                    }
                }
            }
            Action::ActualSize => self
                .camera
                .zoom_at(self.area.center(), 1. / self.camera.zoom),
            Action::Zoom(f) => self.camera.zoom_at(self.area.center(), f),
            Action::Fit => {
                self.close(window);
                self.fit(window);
            }
            Action::Viewport | Action::Theme => {
                if matches!(action, Action::Theme) {
                    self.env.color_scheme = if self.dark() { "light" } else { "dark" }.into();
                } else {
                    if self.loading_project.is_some() {
                        return;
                    }
                    let target = if self.env.width == 390. {
                        (1440, 920)
                    } else {
                        (390, 844)
                    };
                    if self.archive.deferred.contains(&target) {
                        self.pending_size = Some(target);
                        self.request_project(target, window, cx);
                        cx.notify();
                        return;
                    }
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
            Action::SlotValue(slot_index, value_index) => {
                if let Some(i) = self.selected
                    && let Some(choice) = self.archive.cards[i].choices.get_mut(slot_index)
                {
                    choice.set_index(value_index);
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::ListCount(list_index, count) => {
                if let Some(i) = self.selected
                    && self.archive.cards[i].set_list_count(list_index, count)
                {
                    self.archive.layout(&self.env, window, Some(i));
                }
            }
            Action::SaveValueSet(name) => {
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
                    let set = self.archive.cards[i].capture_value_set(name.as_deref(), next_index);
                    self.value_sets.save(&project, &route, set);
                    self.persist_sets();
                }
            }
            Action::ApplyValueSet(id_or_name) => {
                if let Some(i) = self.selected {
                    let project = self.active_project_key();
                    let route = &self.archive.cards[i].route;
                    if let Some(set) = self.value_sets.get(&project, route, &id_or_name).cloned() {
                        if let Some(index) = self.archive.cards[i]
                            .states
                            .iter()
                            .position(|s| Some(&s.id) == set.state.as_ref())
                        {
                            self.choose_state(i, index, Some(set), window, cx);
                        } else {
                            self.archive.cards[i].apply_value_set(&set);
                            self.archive.layout(&self.env, window, Some(i));
                        }
                    }
                }
            }
            Action::DeleteValueSet(id_or_name) => {
                if let Some(i) = self.selected
                    && self.reload_sets()
                {
                    let project = self.active_project_key();
                    let route = self.archive.cards[i].route.clone();
                    if self.value_sets.delete(&project, &route, &id_or_name) {
                        self.persist_sets();
                    }
                }
            }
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
            Action::Tab(tab) => {
                self.tab = tab;
                self.comment_source = None;
                if self.selected.is_none()
                    && let Some(&first) = self.visible.first()
                {
                    self.select(first, window);
                }
                self.inspector_open = true;
            }
            Action::SelectScreen(index) => {
                if !self.visible.contains(&index) {
                    self.filter.clear();
                    self.visible = (0..self.archive.cards.len()).collect();
                    self.fit(window);
                }
                self.select(index, window);
            }
            Action::CopyLocation(loc) => {
                self.comment_source = Some(loc);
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
        if !self.searching && self.selected.is_some() && !self.inspector_open && key == "tab" {
            self.action(Action::Tab(InspectorTab::Inspect), window, cx);
            return;
        }
        if !self.searching && self.inspecting() && self.tab == InspectorTab::Inspect {
            let nav = self.inspector_focus.borrow();
            let controls = &nav.controls[..nav.visible];
            let current = controls
                .iter()
                .position(|(handle, _)| handle.is_focused(window));
            if key == "tab" && !controls.is_empty() {
                let n = controls.len();
                let index = if stroke.modifiers.shift {
                    (current.unwrap_or(0) + n - 1) % n
                } else {
                    current.map_or(0, |i| (i + 1) % n)
                };
                let (handle, center) = &controls[index];
                let bounds = nav.scroll.bounds();
                let y = center.get();
                let top = bounds.top() + px(40.);
                let bottom = bounds.bottom() - px(26.);
                if top < bottom {
                    let mut offset = nav.scroll.offset();
                    offset.y += y.clamp(top, bottom) - y;
                    nav.scroll.set_offset(offset);
                }
                window.focus(handle, cx);
                cx.notify();
                return;
            }
            // GPUI dispatches the focused pill's click on key release.
            if current.is_some() && matches!(key, "enter" | "space") {
                return;
            }
        }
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
                "b" => Action::ToggleRail,
                "m" if self.selected.is_some() => Action::ToggleOverview,
                "i" if self.selected.is_some() => Action::ToggleInspector,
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
                        return;
                    }
                }
                _ => return,
            };
            self.action(action, window, cx);
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    fn card_rects(&self) -> impl Fn(usize) -> Rect + use<> {
        let camera = self.camera;
        let viewport = self.viewport();
        let focus = self.selected.filter(|_| !camera.fitted).and_then(|i| {
            let frame = self.archive.cards[i].frame.as_ref().ok()?;
            let pos = self.visible.iter().position(|id| *id == i)?;
            Some((pos, paint::bounds(&frame.layout.tree.root).bottom()))
        });
        move |pos| match focus {
            Some((selected, height)) => camera.focused_rect(pos, viewport, selected, height),
            None => camera.rect(pos, viewport),
        }
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((start, _)) = self.drag.take() else {
            return;
        };
        if (event.position - start).magnitude() > 4. {
            return;
        }
        let rect_at = self.card_rects();
        let hit = self.visible.iter().enumerate().find_map(|(pos, i)| {
            let rect = rect_at(pos);
            self.camera
                .frame(rect)
                .contains(&event.position)
                .then_some((*i, rect))
        });
        if let Some((i, rect)) = hit {
            let local = (event.position - rect.origin) * (1. / self.camera.zoom);
            if self.selected != Some(i) || self.camera.fitted {
                self.select(i, window);
            }
            if let Ok(frame) = &self.archive.cards[i].frame {
                self.node = frame
                    .context
                    .hit(&frame.context.scrolled_root(&frame.layout.tree.root), local)
                    .map(|n| n.id.clone());
                self.comment_source = None;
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

    #[test]
    fn builtin_showcase_loads_all_three_projects_with_evidence() {
        let bundles = super::builtin_showcase();
        assert_eq!(bundles.len(), 3);

        // 1. City Guide (40 screens, no diff/comments)
        let city = bundles[0].archive.as_ref().expect("city guide");
        assert_eq!(city.cards.len(), 40);
        assert!(city.diff.is_none());
        assert!(city.comments.is_empty());

        // 2. Workspace TSX (real dui map expansion + unverified billing card)
        let ws = bundles[1].archive.as_ref().expect("workspace");
        assert_eq!(ws.cards.len(), 5);
        let orders = ws
            .cards
            .iter()
            .find(|c| c.route == "/orders")
            .expect("orders screen");
        assert!(orders.states.len() >= 4);
        assert_eq!(orders.active_state_label(), Some("default"));
        let billing = ws
            .cards
            .iter()
            .find(|c| c.route == "/billing")
            .expect("billing screen");
        assert!(
            billing
                .frame
                .as_ref()
                .is_err_and(|e| e.contains("unverified · not-rendered"))
        );
        let diff = ws.diff.as_ref().expect("workspace diff");
        assert_eq!(diff.summary.changed, 2);
        assert_eq!(diff.summary.added, 1);
        assert_eq!(ws.comments.len(), 3);

        // 3. Dispatch HTML+CSS (real dui map examples/dispatch with declared dialog overlay)
        let disp = bundles[2].archive.as_ref().expect("dispatch");
        assert_eq!(disp.cards.len(), 3);
        let collection = disp
            .cards
            .iter()
            .find(|c| c.route == "/collection.html")
            .expect("collection screen");
        assert_eq!(collection.overlays.len(), 1);
        assert_eq!(collection.overlays[0].name, "instructions");
        assert!(disp.diff.is_some());
        assert_eq!(disp.comments.len(), 2);
    }

    #[test]
    fn real_showcase_state_and_overlay_switching_projects_real_ui() {
        let env = crate::RenderEnv::default();
        let mut bundles = super::builtin_showcase();

        // Workspace: /orders switches between declared states; /overview invents none.
        let ws = bundles[1].archive.as_mut().expect("workspace");
        let overview = ws
            .cards
            .iter()
            .find(|c| c.route == "/overview")
            .expect("overview");
        assert!(!overview.has_controls());

        let orders = ws
            .cards
            .iter_mut()
            .find(|c| c.route == "/orders")
            .expect("orders");
        let ready_json = orders.model(&env).to_string();
        assert!(ready_json.contains("Active shipments"));
        assert!(!ready_json.contains("No orders queued"));

        let empty_idx = orders
            .states
            .iter()
            .position(|s| s.id == "empty")
            .expect("empty state");
        orders.select_state(empty_idx);
        let empty_json = orders.model(&env).to_string();
        assert!(empty_json.contains("No orders queued"));
        assert!(!empty_json.contains("Active shipments"));

        let filter_idx = orders
            .states
            .iter()
            .position(|s| s.id == "filter-open")
            .expect("filter-open state");
        orders.select_state(filter_idx);
        let filter_json = orders.model(&env).to_string();
        assert!(filter_json.contains("Region filter active"));
        assert!(filter_json.contains("서울 물류센터"));

        // Dispatch: /collection.html toggles its declared <dialog id="instructions"> overlay.
        let disp = bundles[2].archive.as_mut().expect("dispatch");
        let collection = disp
            .cards
            .iter_mut()
            .find(|c| c.route == "/collection.html")
            .expect("collection");
        let base_json = collection.model(&env).to_string();
        assert!(!base_json.contains("dui:overlay-host"));
        collection.select_overlay(Some(0));
        let overlay_json = collection.model(&env).to_string();
        assert!(overlay_json.contains("dui:overlay-host"));
        assert!(overlay_json.contains("instructions"));
        collection.select_overlay(None);
        assert!(
            !collection
                .model(&env)
                .to_string()
                .contains("dui:overlay-host")
        );
    }
}
